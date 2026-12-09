//! A standalone service's accounts, mounted whole: a sign-in through each provider it offers, the
//! sign-out, a command-line tool's sign-in, and what its account control shows. The service says only
//! who a proven identity is to it ([`Directory`]); the rest is the pieces a service with policy of its
//! own mounts by hand.
//!
//! Its sessions' cookie is `SameSite=Strict` ([`Csrf::StrictCookie`]): a page whose calls its
//! framework makes can attach no token. So a provider's callback lands the browser through a page of
//! this origin's, whose navigation carries the cookie, rather than a redirect chain begun elsewhere.

use std::{sync::Arc, time::Duration};

use axum::{
	Form, Json, Router,
	extract::{Path, Query, Request, State},
	http::{HeaderMap, StatusCode, header},
	middleware::Next,
	response::{Html, IntoResponse, Redirect, Response},
	routing::{get, post},
};
use axum_extra::extract::cookie::CookieJar;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
	Error,
	cli::{self, Ask, Asked, Codes, Opens, Redeemed},
	flight::Flights,
	provider::{Proven, Provider, Providers},
	secret::now,
	session::{Cookies, Csrf, Sessions},
	sign_in::{Callback, Finished, SignIn, landing},
	store::Store,
};
use crate::kernel::accounts::{AccountView, Offer, SignedIn};

/// Who a proven identity is to the service.
pub trait Directory: Send + Sync + 'static {
	/// What a session holds of its account.
	type Payload: Serialize + DeserializeOwned + Clone + Send + Sync + 'static;

	/// The account `proven` signs in, or why not. Keeping a grant it brought is the directory's call.
	fn admit(&self, proven: Proven) -> impl Future<Output = Result<Result<Self::Payload, Refusal>, Error>> + Send;

	/// What the account control shows of a session's account.
	fn view(&self, payload: &Self::Payload) -> impl Future<Output = Result<SignedIn, Error>> + Send;
}

pub struct Config {
	/// Where the service is served, with any path it is under and no trailing slash
	/// (`https://example.com/team/tasks`): its callbacks and the tool's sign-in page are under it, and
	/// its cookies are `Secure` when it is https.
	pub origin: String,
	pub providers: Providers,
	/// Its cookies are named `<cookies>_session` and so on: unique on its host.
	pub cookies: &'static str,
	/// How long a sign-in lasts.
	pub session_ttl: Duration,
}

/// Why a directory turned a proven identity away, as the landing's `auth_error`.
#[derive(Debug)]
pub struct Refusal(pub &'static str);

pub struct Accounts<D: Directory, S> {
	origin: String,
	/// The origin's path, `""` at its root.
	base: String,
	sign_in: SignIn<S>,
	sessions: Sessions<D::Payload, S>,
	codes: Codes<S>,
	directory: D,
	session_ttl: Duration,
}

impl<D: Directory, S: Store + Clone> Accounts<D, S> {
	pub fn new(config: Config, directory: D, store: S) -> Arc<Self> {
		let origin = config.origin.trim_end_matches('/');
		let secure = origin.starts_with("https://");
		let base = origin.split_once("://").and_then(|(_, rest)| rest.find('/').map(|at| rest[at..].to_owned())).unwrap_or_default(); // an origin with no path is served at its root
		Arc::new(Self {
			sign_in: SignIn::new(config.providers, store.clone(), format!("{origin}/auth/callback")),
			sessions: Sessions::new(
				store.clone(),
				Flights::local("session", Duration::from_secs(30)),
				Cookies::new(config.cookies, secure, Csrf::StrictCookie),
			),
			codes: Codes::new(store),
			origin: origin.to_owned(),
			base,
			directory,
			session_ttl: config.session_ttl,
		})
	}

	pub fn directory(&self) -> &D {
		&self.directory
	}

	/// The routes, under `/auth` of wherever the service is mounted.
	pub fn router<T: Clone + Send + Sync + 'static>(self: &Arc<Self>) -> Router<T> {
		Router::new()
			.route("/auth/login/{provider}", get(login::<D, S>))
			.route("/auth/callback/{provider}", get(callback::<D, S>))
			.route("/auth/logout", post(logout::<D, S>))
			.route("/auth/account", get(account::<D, S>))
			.route("/auth/cli", get(cli_page::<D, S>).post(cli_confirm::<D, S>))
			.route("/auth/cli/token", post(cli_token::<D, S>))
			.with_state(self.clone())
	}

	/// A layer over the service's routes (`axum::middleware::from_fn_with_state`): a request naming a
	/// session in `Authorization` (a tool's) that is not live is answered where the tool signs in; any
	/// other goes on.
	pub async fn gate(State(at): State<Arc<Self>>, request: Request, next: Next) -> Response {
		if request.headers().contains_key(header::AUTHORIZATION) {
			match at.signed(request.headers()).await {
				Ok(Some(_)) => {}
				Ok(None) => return cli::discovery(&format!("{}/auth/cli", at.origin)),
				Err(e) => return internal(e),
			}
		}
		next.run(request).await
	}

	/// The request's session: a tool's in `Authorization`, else the browser's cookie.
	pub async fn signed(&self, headers: &HeaderMap) -> Result<Option<D::Payload>, Error> {
		let id = match bearer(headers) {
			Some(token) => token.to_owned(),
			None => match self.sessions.id(&CookieJar::from_headers(headers)) {
				Some(id) => id.to_owned(),
				None => return Ok(None),
			},
		};
		Ok(self.sessions.read(&id).await?.map(|s| s.payload))
	}

	/// What the request's account control shows.
	pub async fn view(&self, headers: &HeaderMap) -> Result<AccountView, Error> {
		Ok(match self.signed(headers).await? {
			Some(payload) => AccountView::SignedIn(self.directory.view(&payload).await?),
			None => AccountView::SignedOut {
				sign_in: self
					.sign_in
					.providers
					.offered()
					.map(|provider| Offer {
						provider,
						href: format!("{}/auth/login/{provider}", self.base),
					})
					.collect(),
			},
		})
	}

	fn home(&self) -> String {
		format!("{}/", self.base)
	}
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
	let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?; // a header that isn't text names no session
	let (scheme, token) = value.split_once(' ')?;
	scheme.eq_ignore_ascii_case("bearer").then_some(token)
}

fn internal(e: Error) -> Response {
	tracing::error!(error = ?e, "accounts");
	(StatusCode::INTERNAL_SERVER_ERROR, "accounts are unavailable").into_response()
}

#[derive(Deserialize)]
struct LoginQuery {
	return_to: Option<String>,
}

async fn login<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, jar: CookieJar, Path(provider): Path<String>, Query(q): Query<LoginQuery>) -> Response {
	let Ok(provider) = provider.parse::<Provider>() else {
		return (StatusCode::NOT_FOUND, "no such provider").into_response();
	};
	let landing = q.return_to.as_deref().and_then(landing).map_or_else(|| at.home(), str::to_owned);
	match at.sign_in.begin(jar, &at.sessions.cookies, provider, landing, ()).await {
		Ok(Some((jar, url))) => (jar, Redirect::to(&url)).into_response(),
		Ok(None) => (StatusCode::SERVICE_UNAVAILABLE, "this sign-in is not offered").into_response(),
		Err(e) => internal(e),
	}
}

async fn callback<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, jar: CookieJar, Path(provider): Path<String>, Query(q): Query<Callback>) -> Response {
	let (jar, finished) = match at.sign_in.finish::<()>(jar, &at.sessions.cookies, &provider, q).await {
		Ok(finished) => finished,
		Err(e) => return internal(e),
	};
	let (proven, tx) = match finished {
		Finished::Proven(proven, tx) => (proven, tx),
		Finished::Failed(failed, tx) => {
			if let super::sign_in::Failed::Exchange(e) = &failed {
				match e.is_incident() {
					true => tracing::error!(provider, error = %e, "accounts: the provider could not be asked"),
					false => tracing::warn!(provider, error = %e, "accounts: the provider refused a sign-in"),
				}
			}
			return (jar, bounce(&failed_at(&tx.map_or_else(|| at.home(), |tx| tx.landing), failed.reason()))).into_response();
		}
	};
	let payload = match at.directory.admit(proven).await {
		Ok(Ok(payload)) => payload,
		Ok(Err(refusal)) => return (jar, bounce(&failed_at(&tx.landing, refusal.0))).into_response(),
		Err(e) => return internal(e),
	};
	match at.sessions.open(payload, now() + at.session_ttl.as_secs() as i64).await {
		Ok(opened) => (at.sessions.issue(jar, &opened), bounce(&tx.landing)).into_response(),
		Err(e) => internal(e),
	}
}

fn failed_at(landing: &str, reason: &str) -> String {
	let sep = if landing.contains('?') { '&' } else { '?' };
	format!("{landing}{sep}auth_error={reason}")
}

/// A page of this origin's that sends the browser on: its navigation, unlike a redirect chain begun
/// at the provider, carries a `Strict` cookie.
fn bounce(to: &str) -> Response {
	let to = escape(to);
	let page = format!("<!doctype html><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0;url={to}\"><title>Signing in</title><a href=\"{to}\">Continue</a>");
	([(header::CACHE_CONTROL, "no-store"), (header::REFERRER_POLICY, "no-referrer")], Html(page)).into_response()
}

async fn logout<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, jar: CookieJar) -> Response {
	if let Some(id) = at.sessions.id(&jar).map(str::to_owned)
		&& let Err(e) = at.sessions.close(&id).await
	{
		return internal(e);
	}
	(at.sessions.clear(jar), StatusCode::NO_CONTENT).into_response()
}

async fn account<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, headers: HeaderMap) -> Response {
	match at.view(&headers).await {
		Ok(view) => ([(header::CACHE_CONTROL, "no-store")], Json(view)).into_response(),
		Err(e) => internal(e),
	}
}

async fn cli_page<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, headers: HeaderMap, Query(asked): Query<Asked>) -> Response {
	let Some(ask) = asked.valid() else { return malformed() };
	let payload = match at.signed(&headers).await {
		Ok(Some(payload)) => payload,
		Ok(None) => return signed_out(&at, &ask),
		Err(e) => return internal(e),
	};
	let who = match at.directory.view(&payload).await {
		Ok(view) => view.handle,
		Err(e) => return internal(e),
	};
	let body = format!(
		"<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Sign in a command-line tool</title>\
		 <h1>Sign in a command-line tool</h1><p>A command-line tool on this computer asks to act as <b>{who}</b>. Continue only if you have just started it yourself.</p>\
		 <form method=\"post\" action=\"{action}\"><input type=\"hidden\" name=\"redirect_uri\" value=\"{redirect_uri}\"><input type=\"hidden\" name=\"state\" value=\"{state}\">\
		 <input type=\"hidden\" name=\"code_challenge\" value=\"{challenge}\"><button type=\"submit\">Sign in</button></form><a href=\"{cancel}\">Cancel</a>",
		who = escape(&who),
		action = escape(&format!("{}/auth/cli", at.base)),
		redirect_uri = escape(&ask.redirect_uri),
		state = escape(&ask.state),
		challenge = escape(&ask.code_challenge),
		cancel = escape(&ask.back("error", "access_denied")),
	);
	// the form's answer goes to the tool's loopback, which no single origin names: an IPv6 literal has no CSP source
	(
		[(header::CONTENT_SECURITY_POLICY, "default-src 'none'; form-action 'self' http:; frame-ancestors 'none'")],
		Html(body),
	)
		.into_response()
}

/// Signed out at the tool's page: through the sign-in and back, straight to the provider when it is the one.
fn signed_out<D: Directory, S: Store + Clone>(at: &Accounts<D, S>, ask: &Ask) -> Response {
	let back = form_urlencoded::Serializer::new(String::new())
		.append_pair("return_to", &ask.path(&format!("{}/auth/cli", at.base)))
		.finish();
	let offered: Vec<Provider> = at.sign_in.providers.offered().collect();
	match offered.as_slice() {
		[provider] => Redirect::to(&format!("{}/auth/login/{provider}?{back}", at.base)).into_response(),
		_ => {
			let links: String = offered
				.iter()
				.map(|p| format!("<li><a href=\"{}\">Sign in with {}</a>", escape(&format!("{}/auth/login/{p}?{back}", at.base)), p.title()))
				.collect();
			Html(format!(
				"<!doctype html><meta charset=\"utf-8\"><title>Sign in</title><h1>Sign in to continue</h1><ul>{links}</ul>"
			))
			.into_response()
		}
	}
}

async fn cli_confirm<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, headers: HeaderMap, Form(ask): Form<Ask>) -> Response {
	if !ask.is_valid() {
		return malformed();
	}
	let payload = match at.signed(&headers).await {
		Ok(Some(payload)) => payload,
		Ok(None) => return signed_out(&at, &ask),
		Err(e) => return internal(e),
	};
	match at.codes.issue(&ask, &payload).await {
		Ok(code) => (
			[(header::CACHE_CONTROL, "no-store"), (header::REFERRER_POLICY, "no-referrer")],
			Redirect::to(&ask.back("code", &code)),
		)
			.into_response(),
		Err(e) => internal(e),
	}
}

#[derive(Deserialize)]
struct TokenRequest {
	code: String,
	code_verifier: String,
}

/// One answer for everything wrong with what the tool sent.
async fn cli_token<D: Directory, S: Store + Clone>(State(at): State<Arc<Accounts<D, S>>>, body: Option<Json<TokenRequest>>) -> Response {
	let invalid = || (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "invalid_grant" }))).into_response();
	let Some(Json(TokenRequest { code, code_verifier })) = body else { return invalid() };
	match at.codes.redeem(&code, &code_verifier, at.as_ref()).await {
		Ok(Redeemed::Opened(session)) => ([(header::CACHE_CONTROL, "no-store")], Json(serde_json::json!({ "session": session }))).into_response(),
		Ok(Redeemed::Replayed) => {
			tracing::error!("accounts: a tool's code presented twice; the session it opened is ended");
			invalid()
		}
		Ok(Redeemed::Refused) => invalid(),
		Err(e) => internal(e),
	}
}

impl<D: Directory, S: Store + Clone> Opens for Accounts<D, S> {
	type Payload = D::Payload;

	async fn open(&self, payload: D::Payload) -> Result<cli::Opened, Error> {
		let opened = self.sessions.open(payload, now() + self.session_ttl.as_secs() as i64).await?;
		Ok(cli::Opened {
			session: opened.id,
			expires_at: opened.expires_at,
		})
	}

	async fn revoke(&self, session: &str) -> Result<(), Error> {
		self.sessions.close(session).await.map(drop)
	}
}

fn malformed() -> Response {
	(StatusCode::BAD_REQUEST, Html("This sign-in link is not valid. Please start again from the command-line tool.")).into_response()
}

fn escape(raw: &str) -> String {
	raw.chars()
		.map(|c| match c {
			'&' => "&amp;".to_owned(),
			'<' => "&lt;".to_owned(),
			'>' => "&gt;".to_owned(),
			'"' => "&quot;".to_owned(),
			'\'' => "&#39;".to_owned(),
			c => c.to_string(),
		})
		.collect()
}
