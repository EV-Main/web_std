//! The secrets a sign-in is made of: random tokens, PKCE, their comparison and their digests at rest.

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
	digest::{SHA256, digest as sha256},
	rand::{SecureRandom as _, SystemRandom},
};
use subtle::ConstantTimeEq as _;

/// `bytes` of CSPRNG output, base64url without padding.
pub fn random(bytes: usize) -> String {
	let mut buf = vec![0; bytes];
	SystemRandom::new().fill(&mut buf).expect("the system has randomness");
	URL_SAFE_NO_PAD.encode(buf)
}

/// Equal, in a time that does not depend on where they differ. Their lengths are not hidden.
pub fn same(a: impl AsRef<[u8]>, b: impl AsRef<[u8]>) -> bool {
	let (a, b) = (a.as_ref(), b.as_ref());
	a.len() == b.len() && bool::from(a.ct_eq(b))
}

/// A secret at rest: its SHA-256, in hex. A plain digest and not a KDF: what it hides is CSPRNG output.
pub fn digest(secret: &str) -> String {
	sha256(&SHA256, secret.as_bytes()).as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// RFC 7636's S256: `BASE64URL(SHA256(verifier))`.
pub fn s256(verifier: &str) -> String {
	URL_SAFE_NO_PAD.encode(sha256(&SHA256, verifier.as_bytes()))
}

/// A challenge of S256's shape: base64url of 32 bytes, unpadded.
pub fn is_s256(challenge: &str) -> bool {
	challenge.len() == 43 && challenge.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A verifier of RFC 7636's shape: 43 to 128 unreserved characters.
pub fn is_verifier(verifier: &str) -> bool {
	(43..=128).contains(&verifier.len()) && verifier.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
}

/// The secret half of PKCE, kept by whoever redeems the code; only its [`Self::challenge`] travels.
#[derive(Clone, serde::Deserialize, serde::Serialize)]
pub struct Verifier(String);

impl Verifier {
	pub fn new() -> Self {
		Self(random(32))
	}

	/// One read back from where it was kept between the redirect and the callback.
	pub fn from_stored(verifier: String) -> Self {
		Self(verifier)
	}

	pub fn as_str(&self) -> &str {
		&self.0
	}

	pub fn challenge(&self) -> String {
		s256(&self.0)
	}
}

impl Default for Verifier {
	fn default() -> Self {
		Self::new()
	}
}

impl std::fmt::Debug for Verifier {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str("Verifier(<redacted>)")
	}
}

pub(super) fn now() -> i64 {
	std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("the clock is past 1970").as_secs() as i64
}
