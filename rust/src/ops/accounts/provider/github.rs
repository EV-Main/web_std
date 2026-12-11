//! A GitHub App's user-to-server flow. GitHub speaks plain OAuth2, not OpenID Connect: no id_token,
//! so the identity is read with the access token — the numeric user id (stable across renames,
//! unlike the login), the login and name, and the primary email where the App may read it. The App
//! must issue EXPIRING user tokens: an exchange without them is refused, rather than kept as a token
//! nobody can refresh or bound in time.

use serde::Deserialize;

use super::{Client, Delegates, Grant, Identity, Mailbox, Profile, Provider, ProviderError, RefreshError, Refreshed};
use crate::ops::accounts::secret::now;

#[derive(Clone)]
pub struct GitHub {
	client: Client,
	http: reqwest::Client,
	/// `https://github.com`: authorize, token, settings.
	web: String,
	/// `https://api.github.com`.
	api: String,
}

impl GitHub {
	pub fn new(client: Client) -> Self {
		Self::at(client, "https://github.com", "https://api.github.com")
	}

	/// At a stand-in's `web` and `api` (`super::super::StandIn`).
	pub fn at(client: Client, web: &str, api: &str) -> Self {
		#[expect(
			deprecated,
			reason = "ring, not aws-lc (a bundled C build, banned fleet-wide): it lacks post-quantum key exchange, which no client here needs"
		)]
		let _ = rustls::crypto::ring::default_provider().install_default(); //IGNORED_ERROR: Err is "a provider is already installed", which is all reqwest needs
		Self {
			client,
			// GitHub refuses API calls without a User-Agent.
			http: reqwest::Client::builder().user_agent("ev-accounts").build().expect("a static reqwest client builds"),
			web: web.trim_end_matches('/').to_owned(),
			api: api.trim_end_matches('/').to_owned(),
		}
	}

	/// Where the person sees and revokes what they authorized this App to do.
	pub fn authorization_page(&self) -> String {
		format!("{}/settings/connections/applications/{}", self.web, self.client.id)
	}

	/// No `scope`: a GitHub App's reach is its installations' permissions, not scopes.
	pub(super) fn authorize_url(&self, redirect_uri: &str, state: &str, challenge: &str) -> String {
		let query = form_urlencoded::Serializer::new(String::new())
			.append_pair("client_id", &self.client.id)
			.append_pair("redirect_uri", redirect_uri)
			.append_pair("state", state)
			.append_pair("code_challenge", challenge)
			.append_pair("code_challenge_method", "S256")
			.append_pair("prompt", "select_account")
			.finish();
		format!("{}/login/oauth/authorize?{query}", self.web)
	}

	pub(super) async fn exchange(&self, code: &str, verifier: &str, redirect_uri: &str) -> Result<(Identity, Grant), ProviderError> {
		let token = self
			.token_request(&[
				("client_id", &self.client.id),
				("client_secret", &self.client.secret),
				("code", code),
				("redirect_uri", redirect_uri),
				("code_verifier", verifier),
			])
			.await?;
		// a refused grant comes back 200 with `error` set (bad_verification_code, a PKCE mismatch): the person's sign-in, not an incident
		if let Some(error) = token.error {
			return Err(ProviderError::Refused(format!("github refused the code: {error}")));
		}
		let grant = token
			.grant(now())
			.ok_or_else(|| ProviderError::Unavailable("github answered no expiring user token: the GitHub App must have \"Expire user authorization tokens\" on".into()))?;
		let user: User = self.get(&grant.access_token, "/user").await?;
		let email = self.email(&grant.access_token).await?;
		Ok((
			Identity {
				provider: Provider::GitHub,
				subject: user.id.to_string(),
				login: Some(user.login),
				name: user.name.filter(|n| !n.is_empty()),
				email,
			},
			grant,
		))
	}

	/// The primary address; `None` where the App may not read addresses (GitHub answers 403) or the
	/// person has none primary.
	async fn email(&self, token: &str) -> Result<Option<Mailbox>, ProviderError> {
		let response = self
			.request(reqwest::Method::GET, token, "/user/emails")
			.send()
			.await
			.map_err(|e| unavailable("/user/emails", e))?;
		if response.status() == reqwest::StatusCode::FORBIDDEN {
			return Ok(None);
		}
		let emails: Vec<Email> = read(response, "/user/emails").await?;
		Ok(emails.into_iter().find(|e| e.primary).map(|e| Mailbox {
			address: e.email,
			verified: e.verified,
		}))
	}

	async fn token_request(&self, form: &[(&str, &str)]) -> Result<TokenResponse, ProviderError> {
		let response = self
			.http
			.post(format!("{}/login/oauth/access_token", self.web))
			.header(reqwest::header::ACCEPT, "application/json")
			.form(form)
			.send()
			.await
			.map_err(|e| unavailable("token request", e))?;
		read(response, "token endpoint").await
	}

	fn request(&self, method: reqwest::Method, token: &str, path: &str) -> reqwest::RequestBuilder {
		self.http
			.request(method, format!("{}{path}", self.api))
			.bearer_auth(token)
			.header(reqwest::header::ACCEPT, "application/vnd.github+json")
	}

	async fn get<T: for<'de> Deserialize<'de>>(&self, token: &str, path: &str) -> Result<T, ProviderError> {
		let response = self.request(reqwest::Method::GET, token, path).send().await.map_err(|e| unavailable(path, e))?;
		read(response, path).await
	}
}

impl Delegates for GitHub {
	const PROVIDER: Provider = Provider::GitHub;

	async fn refresh(&self, refresh_token: &str) -> Result<Refreshed, RefreshError> {
		let token = self
			.token_request(&[
				("client_id", &self.client.id),
				("client_secret", &self.client.secret),
				("grant_type", "refresh_token"),
				("refresh_token", refresh_token),
			])
			.await
			.map_err(|e| RefreshError::Unavailable(e.to_string()))?;
		match token.error.as_deref() {
			None => {}
			Some("bad_refresh_token" | "unauthorized") => return Err(RefreshError::Revoked),
			Some(other) => return Err(RefreshError::Unavailable(format!("github refused the refresh: {other}"))),
		}
		let grant = token
			.grant(now())
			.ok_or_else(|| RefreshError::Unavailable("github refresh answered no expiring user token".into()))?;
		let profile = self.get::<User>(&grant.access_token, "/user").await.map(|user| Profile {
			login: user.login,
			name: user.name.filter(|n| !n.is_empty()),
		});
		Ok(Refreshed { grant, profile })
	}

	async fn give_back(&self, access_token: &str) -> Result<(), ProviderError> {
		let response = self
			.http
			.delete(format!("{}/applications/{}/grant", self.api, self.client.id))
			.basic_auth(&self.client.id, Some(&self.client.secret))
			.header(reqwest::header::ACCEPT, "application/vnd.github+json")
			.json(&serde_json::json!({ "access_token": access_token }))
			.send()
			.await
			.map_err(|e| unavailable("grant revocation", e))?;
		match response.status() {
			reqwest::StatusCode::NO_CONTENT => Ok(()),
			status => Err(ProviderError::Unavailable(format!("github grant revocation returned {status}"))),
		}
	}
}

fn unavailable(what: &str, e: reqwest::Error) -> ProviderError {
	ProviderError::Unavailable(format!("github {what} failed: {e}"))
}

async fn read<T: for<'de> Deserialize<'de>>(response: reqwest::Response, what: &str) -> Result<T, ProviderError> {
	if !response.status().is_success() {
		return Err(ProviderError::Unavailable(format!("github {what} returned {}", response.status())));
	}
	response.json().await.map_err(|e| ProviderError::Unavailable(format!("malformed github {what}: {e}")))
}

#[derive(Deserialize)]
struct TokenResponse {
	access_token: Option<String>,
	expires_in: Option<i64>,
	refresh_token: Option<String>,
	refresh_token_expires_in: Option<i64>,
	error: Option<String>,
}

impl TokenResponse {
	fn grant(self, now: i64) -> Option<Grant> {
		Some(Grant {
			access_token: self.access_token?,
			access_expires_at: now + self.expires_in?,
			refresh_token: self.refresh_token?,
			refresh_expires_at: now + self.refresh_token_expires_in?,
		})
	}
}

#[derive(Deserialize)]
struct User {
	id: u64,
	login: String,
	name: Option<String>,
}

#[derive(Deserialize)]
struct Email {
	email: String,
	primary: bool,
	verified: bool,
}
