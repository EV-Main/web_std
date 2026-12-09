//! Cookie sessions: an opaque id in an HttpOnly cookie, what it holds kept server-side under it until
//! its end. A session's renewal runs one at a time and writes ahead of itself, so one whose answer
//! never arrived is replayed by the next instead of read as theft upstream.

use std::marker::PhantomData;

use axum::http::HeaderMap;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
	Error,
	flight::Flights,
	secret::{now, random, same},
	store::{Kind, Store},
};

/// How a session refuses a request another site made the browser send.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Csrf {
	/// A readable token cookie, echoed back in a header (or a form's field) and matched against
	/// the session's copy. For a client that can attach one to every request that acts.
	DoubleSubmit,
	/// The session cookie is `SameSite=Strict`: another site's request carries none. For a client
	/// that cannot attach a header (a page whose calls are made by its framework); a page landed on
	/// from another site reads as signed out until its next request.
	StrictCookie,
}

/// The names and attributes of a service's cookies: `__Host-<base>_<what>` when served over https,
/// bare otherwise, since the prefix wants `Secure`.
pub struct Cookies {
	pub session: String,
	pub csrf: String,
	pub transaction: String,
	/// The header a [`Csrf::DoubleSubmit`] token is echoed in.
	pub csrf_header: String,
	base: &'static str,
	secure: bool,
	mode: Csrf,
}

impl Cookies {
	pub fn new(base: &'static str, secure: bool, mode: Csrf) -> Self {
		let mut cookies = Self {
			session: String::new(),
			csrf: String::new(),
			transaction: String::new(),
			csrf_header: format!("x-{base}-csrf"),
			base,
			secure,
			mode,
		};
		cookies.session = cookies.name("session");
		cookies.csrf = cookies.name("csrf");
		cookies.transaction = cookies.name("oauth_tx");
		cookies
	}

	/// A cookie of the service's own beside these.
	pub fn name(&self, what: &str) -> String {
		let prefix = if self.secure { "__Host-" } else { "" };
		format!("{prefix}{}_{what}", self.base)
	}

	/// HttpOnly, `Lax`: sent on a top-level navigation from another site, as a provider's callback is.
	pub fn server(&self, name: String, value: String, max_age: i64) -> Cookie<'static> {
		self.build(name, value, max_age, true, SameSite::Lax)
	}

	/// Readable by the page's script, which echoes it as the double-submit header.
	pub fn readable(&self, name: String, value: String, max_age: i64) -> Cookie<'static> {
		self.build(name, value, max_age, false, SameSite::Lax)
	}

	pub fn removal(&self, name: String, http_only: bool) -> Cookie<'static> {
		self.build(name, String::new(), 0, http_only, SameSite::Lax)
	}

	fn session_cookie(&self, value: String, max_age: i64) -> Cookie<'static> {
		let site = match self.mode {
			Csrf::DoubleSubmit => SameSite::Lax,
			Csrf::StrictCookie => SameSite::Strict,
		};
		self.build(self.session.clone(), value, max_age, true, site)
	}

	fn build(&self, name: String, value: String, max_age: i64, http_only: bool, site: SameSite) -> Cookie<'static> {
		let mut c = Cookie::new(name, value);
		c.set_path("/");
		c.set_http_only(http_only);
		c.set_secure(self.secure);
		c.set_same_site(site);
		c.set_max_age(cookie::time::Duration::seconds(max_age));
		c
	}
}

/// A live session.
pub struct Session<P> {
	pub payload: P,
	pub csrf: String,
	/// Unix seconds.
	pub expires_at: i64,
	next: Option<String>,
}
impl<P> Session<P> {
	/// A renewal went out and its answer was never stored: which secret is live upstream is unknown
	/// until the next renewal replays it.
	pub fn unsettled(&self) -> bool {
		self.next.is_some()
	}

	pub fn remaining_secs(&self) -> i64 {
		(self.expires_at - now()).max(0)
	}
}

/// A session just opened: what the browser is handed.
pub struct Opened {
	pub id: String,
	pub csrf: String,
	pub expires_at: i64,
}

/// What a renewal came to.
pub enum Renewed<P> {
	Stored {
		payload: P,
		expires_at: i64,
	},
	/// Upstream refused the session: it is over.
	Ended,
	/// Upstream could not be asked; what is held stands and the next renewal replays it.
	Unsettled,
}

#[derive(Debug, Eq, PartialEq)]
pub enum CsrfOutcome {
	Ok,
	/// Nobody is signed in to check a token against: no session cookie, or one the store no longer
	/// holds. Telling it from [`Self::Mismatch`] sends a person to sign in rather than to reload.
	NoSession,
	/// Somebody is signed in and the token does not match.
	Mismatch,
}

pub struct Sessions<P, S> {
	store: S,
	flights: Flights<String>,
	pub cookies: Cookies,
	payload: PhantomData<fn() -> P>,
}
impl<P: Serialize + DeserializeOwned + Send + Sync, S: Store> Sessions<P, S> {
	/// `flights` holds each session's renewals and updates one at a time: across processes, it must be
	/// shared by all.
	pub fn new(store: S, flights: Flights<String>, cookies: Cookies) -> Self {
		Self {
			store,
			flights,
			cookies,
			payload: PhantomData,
		}
	}

	pub async fn open(&self, payload: P, expires_at: i64) -> Result<Opened, Error> {
		let opened = Opened {
			id: random(32),
			csrf: random(32),
			expires_at,
		};
		let stored = Stored {
			payload,
			csrf: opened.csrf.clone(),
			expires_at,
			next: None,
		};
		self.store.put(Kind::Session, &opened.id, serde_json::to_vec(&stored)?, expires_at).await?;
		Ok(opened)
	}

	pub async fn read(&self, id: &str) -> Result<Option<Session<P>>, Error> {
		let Some(bytes) = self.store.get(Kind::Session, id).await? else { return Ok(None) };
		let stored: Stored<P> = serde_json::from_slice(&bytes)?;
		Ok(Some(Session {
			payload: stored.payload,
			csrf: stored.csrf,
			expires_at: stored.expires_at,
			next: stored.next,
		}))
	}

	async fn save(&self, id: &str, session: &Session<P>) -> Result<(), Error> {
		let stored = Stored {
			payload: &session.payload,
			csrf: session.csrf.clone(),
			expires_at: session.expires_at,
			next: session.next.clone(),
		};
		Ok(self.store.put(Kind::Session, id, serde_json::to_vec(&stored)?, session.expires_at).await?)
	}

	/// `f` over the session, saved after it, with no renewal or other update of it in between.
	/// `None`: there is no such session.
	pub async fn update<T>(&self, id: &str, f: impl AsyncFnOnce(&mut Session<P>) -> T) -> Result<Option<T>, Error> {
		self.flights
			.run(id.to_owned(), async {
				let Some(mut session) = self.read(id).await? else { return Ok(None) };
				let out = f(&mut session).await;
				self.save(id, &session).await?;
				Ok(Some(out))
			})
			.await?
	}

	/// Renew the session when `due` says so, or a renewal is unsettled: `renew` is given what it holds
	/// and the secret to rotate to, written before it is called.
	pub async fn renew(&self, id: &str, due: impl FnOnce(&Session<P>) -> bool, renew: impl AsyncFnOnce(&P, &str) -> Result<Renewed<P>, Error>) -> Result<Option<Session<P>>, Error> {
		self.flights
			.run(id.to_owned(), async {
				let Some(mut session) = self.read(id).await? else { return Ok(None) };
				if !due(&session) && session.next.is_none() {
					return Ok(Some(session));
				}
				let next = match &session.next {
					Some(next) => next.clone(),
					None => {
						let next = random(32);
						session.next = Some(next.clone());
						self.save(id, &session).await?;
						next
					}
				};
				match renew(&session.payload, &next).await? {
					Renewed::Stored { payload, expires_at } => {
						session.payload = payload;
						session.expires_at = expires_at;
						session.next = None;
						self.save(id, &session).await?;
						Ok(Some(session))
					}
					Renewed::Ended => {
						self.store.remove(Kind::Session, id).await?;
						Ok(None)
					}
					Renewed::Unsettled => Ok(Some(session)),
				}
			})
			.await?
	}

	/// End the session, answering what it held.
	pub async fn close(&self, id: &str) -> Result<Option<Session<P>>, Error> {
		self.flights
			.run(id.to_owned(), async {
				let session = self.read(id).await?;
				self.store.remove(Kind::Session, id).await?;
				Ok(session)
			})
			.await?
	}

	/// The browser's cookies for a session just opened.
	pub fn issue(&self, jar: CookieJar, opened: &Opened) -> CookieJar {
		let max_age = (opened.expires_at - now()).max(0);
		jar.add(self.cookies.session_cookie(opened.id.clone(), max_age))
			.add(self.cookies.readable(self.cookies.csrf.clone(), opened.csrf.clone(), max_age))
	}

	pub fn clear(&self, jar: CookieJar) -> CookieJar {
		jar.add(self.cookies.removal(self.cookies.session.clone(), true))
			.add(self.cookies.removal(self.cookies.csrf.clone(), false))
	}

	/// The session id the browser presents.
	pub fn id<'j>(&self, jar: &'j CookieJar) -> Option<&'j str> {
		jar.get(&self.cookies.session).map(|c| c.value())
	}

	/// The double-submit check of a request that acts: the token echoed in the header.
	pub async fn csrf(&self, jar: &CookieJar, headers: &HeaderMap) -> Result<CsrfOutcome, Error> {
		self.csrf_of(jar, headers.get(&self.cookies.csrf_header).and_then(|v| v.to_str().ok())).await
	}

	/// [`Self::csrf`] for a token presented another way, a plain form's field.
	///
	/// The token is matched against the readable cookie and the session's copy, both in constant
	/// time, before anything of the session is read beyond its cookie: a request that fails the
	/// double-submit never touches session state.
	pub async fn csrf_of(&self, jar: &CookieJar, presented: Option<&str>) -> Result<CsrfOutcome, Error> {
		let Some(id) = self.id(jar) else { return Ok(CsrfOutcome::NoSession) };
		let (Some(cookie), Some(presented)) = (jar.get(&self.cookies.csrf), presented) else {
			return Ok(CsrfOutcome::Mismatch);
		};
		if !same(cookie.value(), presented) {
			return Ok(CsrfOutcome::Mismatch);
		}
		Ok(match self.read(id).await? {
			Some(session) if same(&session.csrf, presented) => CsrfOutcome::Ok,
			None => CsrfOutcome::NoSession,
			Some(_) => CsrfOutcome::Mismatch,
		})
	}
}

#[derive(Deserialize, Serialize)]
struct Stored<P> {
	payload: P,
	csrf: String,
	expires_at: i64,
	/// The secret a renewal not yet stored goes to, written ahead of it.
	next: Option<String>,
}
