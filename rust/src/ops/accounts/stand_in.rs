//! A GitHub for a service's suites: the App's user-to-server flow, offline. It authorizes whoever is
//! set to sign in next without asking, and serves the token, `/user`, `/user/emails` and grant
//! revocation endpoints. Knobs: who signs in, how long tokens last, a revoked grant, a renamed login.
//!
//! Nothing runs behind the suite's back: [`StandIn::bind`] hands back the server as a future the
//! suite runs beside what it tests.

use std::{
	collections::HashMap,
	sync::{Arc, Mutex, MutexGuard},
};

use axum::{
	Form, Json, Router,
	extract::{Path, Query, State},
	http::{HeaderMap, StatusCode, header},
	response::{IntoResponse, Redirect, Response},
	routing::{delete, get, post},
};
use serde::Deserialize;

use super::{
	provider::{Client, GitHub},
	secret::{now, random, s256, same},
};

const CLIENT_ID: &str = "stand-in-client";

const CLIENT_SECRET: &str = "stand-in-secret";
type Shared = State<Arc<Mutex<Held>>>;

/// A GitHub account.
#[derive(Clone, Debug)]
pub struct User {
	pub id: u64,
	pub login: String,
	pub name: Option<String>,
	/// Its primary address, verified; `None`: the App may not read addresses.
	pub email: Option<String>,
	/// Every access token issued to them, for a suite whose GitHub API knows them by it; `None`: a
	/// fresh one each time.
	pub access_token: Option<String>,
}

pub struct StandIn {
	at: String,
	state: Arc<Mutex<Held>>,
}
impl StandIn {
	/// The stand-in on a port of this computer's, and the server to run beside the suite.
	pub async fn bind() -> std::io::Result<(Self, impl Future<Output = std::io::Result<()>>)> {
		let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
		let stand_in = Self::new(format!("http://{}", listener.local_addr()?));
		let router = stand_in.router();
		Ok((stand_in, async move { axum::serve(listener, router).await }))
	}

	/// One whose [`Self::router`] the suite serves at `at` itself.
	pub fn new(at: String) -> Self {
		let state = Arc::new(Mutex::new(Held {
			users: Vec::new(),
			next: None,
			codes: HashMap::new(),
			access: HashMap::new(),
			refresh: HashMap::new(),
			// GitHub's own: 8 hours, 6 months
			access_ttl: 28_800,
			refresh_ttl: 15_897_600,
			refreshes: 0,
		}));
		Self { at, state }
	}

	pub fn router<T: Clone + Send + Sync + 'static>(&self) -> Router<T> {
		Router::new()
			.route("/login/oauth/authorize", get(authorize))
			.route("/login/oauth/access_token", post(token))
			.route("/user", get(user))
			.route("/user/emails", get(emails))
			.route("/applications/{client}/grant", delete(revoke))
			.route("/stand-in/next/{id}", post(next))
			.with_state(self.state.clone())
	}

	/// Where it answers: GitHub's web and API both.
	pub fn at(&self) -> &str {
		&self.at
	}

	pub fn client(&self) -> Client {
		Client {
			id: CLIENT_ID.to_owned(),
			secret: CLIENT_SECRET.to_owned(),
		}
	}

	pub fn github(&self) -> GitHub {
		GitHub::at(self.client(), &self.at, &self.at)
	}

	fn held(&self) -> MutexGuard<'_, Held> {
		self.state.lock().expect("no handler panics holding it")
	}

	/// `user` is known, and is who the next sign-in is.
	pub fn signs_in(&self, user: User) {
		let mut held = self.held();
		held.next = Some(user.id);
		held.users.retain(|u| u.id != user.id);
		held.users.push(user);
	}

	/// Tokens issued from now on last this long.
	pub fn ttl(&self, access_secs: i64, refresh_secs: i64) {
		let mut held = self.held();
		held.access_ttl = access_secs;
		held.refresh_ttl = refresh_secs;
	}

	/// The person takes back every grant of theirs.
	pub fn revoke(&self, id: u64) {
		let mut held = self.held();
		held.access.retain(|_, (user, _)| *user != id);
		held.refresh.retain(|_, (user, _)| *user != id);
	}

	pub fn rename(&self, id: u64, login: &str) {
		let mut held = self.held();
		let user = held.users.iter_mut().find(|u| u.id == id).expect("renamed a known user");
		user.login = login.to_owned();
	}

	/// How many refreshes it has answered with a new grant.
	pub fn refreshes(&self) -> usize {
		self.held().refreshes
	}
}

struct Held {
	users: Vec<User>,
	/// Who the next authorize signs in, by id.
	next: Option<u64>,
	codes: HashMap<String, Code>,
	/// By access token: whose, and until when.
	access: HashMap<String, (u64, i64)>,
	/// By refresh token: whose, and until when.
	refresh: HashMap<String, (u64, i64)>,
	access_ttl: i64,
	refresh_ttl: i64,
	refreshes: usize,
}

struct Code {
	user: u64,
	challenge: String,
	redirect_uri: String,
}

fn lock(state: &Mutex<Held>) -> MutexGuard<'_, Held> {
	state.lock().expect("no handler panics holding it")
}

#[derive(Deserialize)]
struct Authorize {
	client_id: String,
	redirect_uri: String,
	state: String,
	code_challenge: String,
	code_challenge_method: String,
}

async fn authorize(State(state): Shared, Query(q): Query<Authorize>) -> Response {
	if q.client_id != CLIENT_ID || q.code_challenge_method != "S256" {
		return (StatusCode::BAD_REQUEST, "not this App's authorize").into_response();
	}
	let mut held = lock(&state);
	let Some(user) = held.next else {
		return (StatusCode::CONFLICT, "nobody is set to sign in").into_response();
	};
	let code = random(16);
	held.codes.insert(
		code.clone(),
		Code {
			user,
			challenge: q.code_challenge,
			redirect_uri: q.redirect_uri.clone(),
		},
	);
	let query = form_urlencoded::Serializer::new(String::new()).append_pair("code", &code).append_pair("state", &q.state).finish();
	Redirect::to(&format!("{}?{query}", q.redirect_uri)).into_response()
}

#[derive(Deserialize)]
struct TokenForm {
	client_id: String,
	client_secret: String,
	grant_type: Option<String>,
	code: Option<String>,
	redirect_uri: Option<String>,
	code_verifier: Option<String>,
	refresh_token: Option<String>,
}

async fn token(State(state): Shared, Form(f): Form<TokenForm>) -> Response {
	let refused = |error: &str| Json(serde_json::json!({ "error": error })).into_response();
	if f.client_id != CLIENT_ID || f.client_secret != CLIENT_SECRET {
		return refused("incorrect_client_credentials");
	}
	let mut held = lock(&state);
	let user = match f.grant_type.as_deref() {
		Some("refresh_token") => {
			let presented = f.refresh_token.unwrap_or_default(); // none presented is none known
			match held.refresh.remove(&presented) {
				Some((user, until)) if until > now() => {
					held.refreshes += 1;
					user
				}
				_ => return refused("bad_refresh_token"),
			}
		}
		_ => {
			let Some(code) = f.code.and_then(|c| held.codes.remove(&c)) else {
				return refused("bad_verification_code");
			};
			let verified = f.code_verifier.is_some_and(|v| same(s256(&v), &code.challenge));
			if !verified || f.redirect_uri.as_deref() != Some(code.redirect_uri.as_str()) {
				return refused("bad_verification_code");
			}
			code.user
		}
	};
	let fixed = held.users.iter().find(|u| u.id == user).and_then(|u| u.access_token.clone());
	let (access, refresh) = (fixed.unwrap_or_else(|| format!("ghu_{}", random(16))), format!("ghr_{}", random(16)));
	let (access_ttl, refresh_ttl) = (held.access_ttl, held.refresh_ttl);
	held.access.insert(access.clone(), (user, now() + access_ttl));
	held.refresh.insert(refresh.clone(), (user, now() + refresh_ttl));
	Json(serde_json::json!({
		"access_token": access,
		"expires_in": access_ttl,
		"refresh_token": refresh,
		"refresh_token_expires_in": refresh_ttl,
		"token_type": "bearer",
	}))
	.into_response()
}

/// Whose live access token the request bears.
fn bearer(held: &Held, headers: &HeaderMap) -> Option<User> {
	let token = headers.get(header::AUTHORIZATION)?.to_str().ok()?.strip_prefix("Bearer ")?;
	let (user, until) = held.access.get(token)?;
	(*until > now()).then(|| held.users.iter().find(|u| u.id == *user).cloned()).flatten()
}

async fn user(State(state): Shared, headers: HeaderMap) -> Response {
	match bearer(&lock(&state), &headers) {
		Some(user) => Json(serde_json::json!({ "id": user.id, "login": user.login, "name": user.name })).into_response(),
		None => StatusCode::UNAUTHORIZED.into_response(),
	}
}

async fn emails(State(state): Shared, headers: HeaderMap) -> Response {
	match bearer(&lock(&state), &headers) {
		Some(User { email: Some(email), .. }) => Json(serde_json::json!([{ "email": email, "primary": true, "verified": true }])).into_response(),
		Some(User { email: None, .. }) => StatusCode::FORBIDDEN.into_response(),
		None => StatusCode::UNAUTHORIZED.into_response(),
	}
}

#[derive(Deserialize)]
struct Revoked {
	access_token: String,
}

async fn revoke(State(state): Shared, Path(client): Path<String>, Json(body): Json<Revoked>) -> StatusCode {
	if client != CLIENT_ID {
		return StatusCode::NOT_FOUND;
	}
	let mut held = lock(&state);
	let Some((user, _)) = held.access.get(&body.access_token).copied() else {
		return StatusCode::NOT_FOUND;
	};
	held.access.retain(|_, (u, _)| *u != user);
	held.refresh.retain(|_, (u, _)| *u != user);
	StatusCode::NO_CONTENT
}

/// For a suite in another process, which can't reach [`StandIn::signs_in`]: a known user, by id, is who signs in
/// next.
async fn next(State(state): Shared, Path(id): Path<u64>) -> StatusCode {
	let mut held = lock(&state);
	if !held.users.iter().any(|u| u.id == id) {
		return StatusCode::NOT_FOUND;
	}
	held.next = Some(id);
	StatusCode::NO_CONTENT
}
