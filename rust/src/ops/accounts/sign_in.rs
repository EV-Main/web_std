//! The browser's half of a sign-in through a provider: the transaction kept between the redirect out
//! and the callback, bound to an HttpOnly cookie so only the browser that began it can end it, with
//! its PKCE verifier, `state` and `nonce`, and where to land after.

use axum_extra::extract::cookie::CookieJar;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
	Error,
	provider::{Proven, Provider, ProviderError, Providers},
	secret::{Verifier, now, random, same},
	session::Cookies,
	store::{Kind, Store},
};

/// A sign-in lives at most this long between its redirect out and the callback.
const TTL_SECS: i64 = 600;
/// The longest landing kept: a path is short, anything longer is a payload.
const MAX_LANDING: usize = 2048;

/// A sign-in in flight. `X` is what the service carries through it (a connect trip's account, say).
#[derive(Deserialize, Serialize)]
pub struct Transaction<X> {
	pub provider: Provider,
	state: String,
	nonce: String,
	verifier: Verifier,
	/// Where the browser lands after.
	pub landing: String,
	pub extra: X,
}

/// The query a provider calls back with.
#[derive(Deserialize)]
pub struct Callback {
	code: Option<String>,
	state: Option<String>,
	error: Option<String>,
}

/// What a callback came to. A failure carries the browser's transaction when it is known, for where
/// to land.
pub enum Finished<X> {
	Proven(Proven, Transaction<X>),
	Failed(Failed, Option<Transaction<X>>),
}

/// Why a callback proved nothing.
#[derive(Debug)]
pub enum Failed {
	/// The person said no at the provider.
	Denied,
	/// Not this browser's sign-in, a state that does not match, or one long over.
	Invalid,
	/// The provider refused the code, or could not be asked.
	Exchange(ProviderError),
}

impl Failed {
	/// As an `auth_error` the landing reads.
	pub fn reason(&self) -> &'static str {
		match self {
			Self::Denied => "denied",
			Self::Invalid => "invalid",
			Self::Exchange(_) => "exchange",
		}
	}
}

pub struct SignIn<S> {
	pub providers: Providers,
	store: S,
	/// Where a provider calls back, the provider's name appended: `https://example.com/auth/callback`.
	callbacks: String,
}

impl<S: Store> SignIn<S> {
	pub fn new(providers: Providers, store: S, callbacks: String) -> Self {
		Self {
			providers,
			store,
			callbacks: callbacks.trim_end_matches('/').to_owned(),
		}
	}

	fn redirect_uri(&self, provider: Provider) -> String {
		format!("{}/{provider}", self.callbacks)
	}

	/// The provider's page to send the browser to, its transaction's cookie set. `None`: the provider
	/// is not offered.
	pub async fn begin<X: Serialize>(&self, jar: CookieJar, cookies: &Cookies, provider: Provider, landing: String, extra: X) -> Result<Option<(CookieJar, String)>, Error> {
		let tx = Transaction {
			provider,
			state: random(16),
			nonce: random(16),
			verifier: Verifier::new(),
			landing,
			extra,
		};
		let Some(url) = self
			.providers
			.authorize_url(provider, &self.redirect_uri(provider), &tx.state, &tx.nonce, &tx.verifier.challenge())
		else {
			return Ok(None);
		};
		let id = random(32);
		self.store.put(Kind::Transaction, &id, serde_json::to_vec(&tx)?, now() + TTL_SECS).await?;
		Ok(Some((jar.add(cookies.server(cookies.transaction.clone(), id, TTL_SECS)), url)))
	}

	/// The provider called back at `/<provider>`. The transaction's cookie is cleared whatever came of it.
	pub async fn finish<X: DeserializeOwned>(&self, jar: CookieJar, cookies: &Cookies, provider: &str, callback: Callback) -> Result<(CookieJar, Finished<X>), Error> {
		let tx: Option<Transaction<X>> = match jar.get(&cookies.transaction) {
			Some(id) => match self.store.take(Kind::Transaction, id.value()).await? {
				Some(bytes) => Some(serde_json::from_slice(&bytes)?),
				None => None,
			},
			None => None,
		};
		let jar = jar.add(cookies.removal(cookies.transaction.clone(), true));
		if callback.error.is_some() {
			return Ok((jar, Finished::Failed(Failed::Denied, tx)));
		}
		let (Some(code), Some(state), Some(tx)) = (callback.code, callback.state, tx) else {
			return Ok((jar, Finished::Failed(Failed::Invalid, None)));
		};
		if provider.parse() != Ok(tx.provider) || !same(&tx.state, &state) {
			return Ok((jar, Finished::Failed(Failed::Invalid, Some(tx))));
		}
		match self
			.providers
			.exchange(tx.provider, &code, tx.verifier.as_str(), &self.redirect_uri(tx.provider), &tx.nonce)
			.await
		{
			Ok(proven) => Ok((jar, Finished::Proven(proven, tx))),
			Err(e) => Ok((jar, Finished::Failed(Failed::Exchange(e), Some(tx)))),
		}
	}
}

/// A landing kept to this origin: a path, never one a browser would read as another host.
///
/// Browsers strip TAB, CR and LF from a URL before parsing it, so `/\t/evil.example` is followed as
/// `//evil.example`, another host, while every byte check still sees a path. Whitespace, control
/// bytes and anything outside ASCII are refused before those checks rather than taught to them one
/// quirk at a time.
pub fn landing(raw: &str) -> Option<&str> {
	if raw.len() > MAX_LANDING || raw.bytes().any(|b| b <= 0x20 || b >= 0x7f) || !raw.starts_with('/') {
		return None;
	}
	let second = raw.as_bytes().get(1).copied();
	if second == Some(b'/') || raw.contains('\\') {
		return None;
	}
	Some(raw)
}
