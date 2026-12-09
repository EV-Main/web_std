//! A command-line tool on the person's own computer signs in through their browser (RFC 8252, PKCE S256):
//!
//! ```text
//! tool    → a request the service refuses 401 `WWW-Authenticate: Bearer authorization_uri="<authorize>"`
//! browser → GET <authorize>?redirect_uri=http://127.0.0.1:<port>/…&state&code_challenge&code_challenge_method=S256
//!         → (signed in) a page with one button → POST → 303 redirect_uri?code&state
//! tool    → POST <authorize>/token {code, code_verifier} → {session}
//! ```
//!
//! A code opens one session, once: presented again, the session it opened is ended. Both halves are
//! here; what the session opens, and for whom a code is issued at all, is the service's.

use axum::{
	http::{HeaderValue, StatusCode, header},
	response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::{
	Error,
	secret::{Verifier, digest, is_s256, is_verifier, now, random, s256, same},
	store::{Kind, Store},
};

/// A code is redeemed within this, or never.
pub const CODE_TTL_SECS: i64 = 60;
/// Bounds the redirect and the state, so the way back from a sign-in stays a short landing.
const MAX_LEN: usize = 256;

/// What a service opens for a redeemed code, and ends when the code comes back.
pub trait Opens: Send + Sync {
	type Payload: Serialize + DeserializeOwned + Send;

	fn open(&self, payload: Self::Payload) -> impl Future<Output = Result<Opened, Error>> + Send;

	fn revoke(&self, session: &str) -> impl Future<Output = Result<(), Error>> + Send;
}

/// What a tool asks for.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Ask {
	pub redirect_uri: String,
	pub state: String,
	pub code_challenge: String,
}
impl Ask {
	pub fn is_valid(&self) -> bool {
		self.redirect_uri.len() <= MAX_LEN && is_loopback(&self.redirect_uri) && (1..=MAX_LEN).contains(&self.state.len()) && is_s256(&self.code_challenge)
	}

	/// The page at `at` asking this again, rebuilt so that nothing else rides along.
	pub fn path(&self, at: &str) -> String {
		let query = form_urlencoded::Serializer::new(String::new())
			.append_pair("redirect_uri", &self.redirect_uri)
			.append_pair("state", &self.state)
			.append_pair("code_challenge", &self.code_challenge)
			.append_pair("code_challenge_method", "S256")
			.finish();
		format!("{at}?{query}")
	}

	/// Back to the tool with `name=value` and its state.
	pub fn back(&self, name: &str, value: &str) -> String {
		let query = form_urlencoded::Serializer::new(String::new())
			.append_pair(name, value)
			.append_pair("state", &self.state)
			.finish();
		let sep = if self.redirect_uri.contains('?') { '&' } else { '?' };
		format!("{}{sep}{query}", self.redirect_uri)
	}
}

/// An ask as a tool sends it, naming its challenge's method: only S256 is taken.
#[derive(Deserialize)]
pub struct Asked {
	#[serde(flatten)]
	ask: Ask,
	code_challenge_method: String,
}

impl Asked {
	pub fn valid(self) -> Option<Ask> {
		(self.code_challenge_method == "S256" && self.ask.is_valid()).then_some(self.ask)
	}
}

/// The answer to a tool's request without a live session: where it signs in.
pub fn discovery(authorize: &str) -> Response {
	let value = HeaderValue::try_from(format!("Bearer authorization_uri=\"{authorize}\"")).expect("an authorize URL is a header value");
	(StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, value)]).into_response()
}

pub struct Opened {
	pub session: String,
	pub expires_at: i64,
}

/// What presenting a code came to.
#[derive(Debug, Eq, PartialEq)]
pub enum Redeemed {
	Opened(String),
	/// Presented again after it opened a session, which is ended.
	Replayed,
	Refused,
}

pub struct Codes<S> {
	store: S,
}
impl<S: Store> Codes<S> {
	pub fn new(store: S) -> Self {
		Self { store }
	}

	/// A one-time code for `ask`, opening a session holding `payload`.
	pub async fn issue<P: Serialize>(&self, ask: &Ask, payload: &P) -> Result<String, Error> {
		let code = random(32);
		let record = Record::Pending {
			challenge: ask.code_challenge.clone(),
			payload,
		};
		self.store.put(Kind::Code, &digest(&code), serde_json::to_vec(&record)?, now() + CODE_TTL_SECS).await?;
		Ok(code)
	}

	pub async fn redeem<O: Opens>(&self, code: &str, verifier: &str, opens: &O) -> Result<Redeemed, Error> {
		if !is_verifier(verifier) {
			return Ok(Redeemed::Refused);
		}
		let key = digest(code);
		let record = |r: &Record<O::Payload>| serde_json::to_vec(r);
		let marked = self.store.swap(Kind::Code, &key, record(&Record::Redeeming)?, now() + CODE_TTL_SECS).await?;
		let marked: Option<Record<O::Payload>> = marked.map(|bytes| serde_json::from_slice(&bytes)).transpose()?;
		match marked {
			None => {
				self.store.remove(Kind::Code, &key).await?;
				Ok(Redeemed::Refused)
			}
			Some(Record::Pending { challenge, payload }) => {
				if !same(&challenge, s256(verifier)) {
					self.store.remove(Kind::Code, &key).await?;
					return Ok(Redeemed::Refused);
				}
				let opened = opens.open(payload).await?;
				let spent = record(&Record::Spent { session: opened.session.clone() })?;
				match self.store.swap(Kind::Code, &key, spent, opened.expires_at).await? {
					Some(bytes) if matches!(serde_json::from_slice(&bytes)?, Record::<O::Payload>::Replayed) => {
						opens.revoke(&opened.session).await?;
						self.store.put(Kind::Code, &key, record(&Record::Replayed)?, opened.expires_at).await?;
						Ok(Redeemed::Replayed)
					}
					_ => Ok(Redeemed::Opened(opened.session)),
				}
			}
			// another presentation is redeeming it: it ends the session it opens, finding this mark
			Some(Record::Redeeming) => {
				self.store.put(Kind::Code, &key, record(&Record::Replayed)?, now() + CODE_TTL_SECS).await?;
				Ok(Redeemed::Replayed)
			}
			Some(Record::Spent { session }) => {
				opens.revoke(&session).await?;
				self.store.put(Kind::Code, &key, record(&Record::Replayed)?, now() + CODE_TTL_SECS).await?;
				Ok(Redeemed::Replayed)
			}
			Some(Record::Replayed) => {
				self.store.put(Kind::Code, &key, record(&Record::Replayed)?, now() + CODE_TTL_SECS).await?;
				Ok(Redeemed::Replayed)
			}
		}
	}
}

#[derive(Debug, thiserror::Error)]
pub enum CliError {
	#[error("the sign-in was refused: {0}")]
	Refused(String),
	#[error(transparent)]
	Request(#[from] reqwest::Error),
	#[error(transparent)]
	Io(#[from] std::io::Error),
}

/// Where a service's 401 says a tool signs in; `None` for one naming no such place.
pub fn authorization_uri(refused: &reqwest::Response) -> Option<String> {
	let value = refused.headers().get(reqwest::header::WWW_AUTHENTICATE)?.to_str().ok()?; // a header that isn't text names no place
	Some(value.strip_prefix("Bearer authorization_uri=\"")?.strip_suffix('"')?.to_owned())
}

/// A session got as a native app gets one (RFC 8252): the browser, sent to `authorize` by `open`,
/// comes back to a loopback port with a code, exchanged by this, which holds its verifier.
pub async fn sign_in(http: &reqwest::Client, authorize: &str, open: impl FnOnce(&str)) -> Result<String, CliError> {
	let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
	let verifier = Verifier::new();
	let ask = Ask {
		redirect_uri: format!("http://{}/signed-in", listener.local_addr()?),
		state: random(16),
		code_challenge: verifier.challenge(),
	};
	open(&ask.path(authorize));
	let code = returned(&listener, &ask.state).await?;

	#[derive(Deserialize)]
	struct Granted {
		session: String,
	}
	let granted = http
		.post(format!("{authorize}/token"))
		.json(&serde_json::json!({ "code": code, "code_verifier": verifier.as_str() }))
		.send()
		.await?;
	if !granted.status().is_success() {
		return Err(CliError::Refused(granted.text().await?));
	}
	Ok(granted.json::<Granted>().await?.session)
}

/// The address literal of this computer, any port (RFC 8252 §7.3); never `localhost`, which a
/// resolver may answer with another host. Compared as text: a URL parser reads `127.1` and
/// `0x7f000001` as the same address.
fn is_loopback(uri: &str) -> bool {
	let Some(rest) = uri.strip_prefix("http://127.0.0.1:").or_else(|| uri.strip_prefix("http://[::1]:")) else {
		return false;
	};
	let Some((port, path)) = rest.split_once('/') else {
		return false;
	};
	port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok_and(|port| port != 0) && path.bytes().all(|b| b.is_ascii_graphic() && b != b'#' && b != b'\\')
}

/// A code's life, under its digest: pending, then being redeemed, then spent, or replayed. Each step
/// is a swap, so of two presentations each sees the other's step.
#[derive(Deserialize, Serialize)]
enum Record<P> {
	Pending { challenge: String, payload: P },
	Redeeming,
	Spent { session: String },
	Replayed,
}

/// The code the browser brings back; any other request to the port is turned away.
async fn returned(listener: &tokio::net::TcpListener, state: &str) -> Result<String, CliError> {
	use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
	// a browser may ask for more than the page it was sent to
	loop {
		let (mut stream, _) = listener.accept().await?;
		let mut line = String::new();
		BufReader::new(&mut stream).read_line(&mut line).await?;
		let query = line.split(' ').nth(1).and_then(|path| path.strip_prefix("/signed-in?")).unwrap_or_default(); // any other page asks nothing
		let params: Vec<(String, String)> = form_urlencoded::parse(query.as_bytes()).into_owned().collect();
		let param = |name: &str| params.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
		let ours = param("state").is_some_and(|s| same(&s, state));
		let (status, said, outcome) = match (ours, param("code"), param("error")) {
			(true, Some(code), _) => ("200 OK", "Signed in: this tab can be closed.", Some(Ok(code))),
			(true, None, Some(error)) => ("200 OK", "Not signed in: this tab can be closed.", Some(Err(CliError::Refused(error)))),
			_ => ("404 Not Found", "", None),
		};
		let answer = format!(
			"HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}",
			said.len()
		);
		stream.write_all(answer.as_bytes()).await?;
		stream.shutdown().await?;
		if let Some(outcome) = outcome {
			return outcome;
		}
	}
}
