//! Secrets a service reads back, at rest: AES-256-GCM under a key it holds, each blob bound to the
//! row and slot it was written for. The binding is the AEAD's associated data: a blob copied onto
//! another row, account or slot does not open, and one that does not open is an error, never a
//! wrong answer.

use std::{
	marker::PhantomData,
	path::{Path, PathBuf},
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::{
	aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
	rand::{SecureRandom as _, SystemRandom},
};

/// The envelope's first byte. A second key or cipher is a new version beside this one.
const VERSION: u8 = 1;

/// What a sealed value is bound to. Its [`Self::aad`] starts with the binder's own domain, so
/// two binders never open each other's blobs.
pub trait Binding {
	/// What the sealed value is: a value sealed as one kind is never opened as another.
	type Kind;

	fn aad(&self) -> Vec<u8>;
}

pub struct Seal(LessSafeKey);
impl Seal {
	/// The file holds 32 random bytes, standard base64, alone (`head -c32 /dev/urandom | base64`).
	pub fn from_file(path: &Path) -> Result<Self, SealError> {
		let raw = std::fs::read_to_string(path).map_err(|e| SealError::Unreadable(path.to_owned(), e))?;
		let bytes = STANDARD.decode(raw.trim()).map_err(|_| SealError::NotBase64(path.to_owned()))?;
		Self::from_bytes(&bytes).ok_or_else(|| SealError::Length(path.to_owned(), bytes.len()))
	}

	/// `None` unless `key` is 32 bytes.
	pub fn from_bytes(key: &[u8]) -> Option<Self> {
		Some(Self(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).ok()?)))
	}

	pub fn seal<B: Binding>(&self, binding: &B, plain: &[u8]) -> Sealed<B::Kind> {
		let mut nonce = [0u8; NONCE_LEN];
		SystemRandom::new().fill(&mut nonce).expect("the system has randomness");
		let mut sealed = plain.to_vec();
		self.0
			.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(binding.aad()), &mut sealed)
			.expect("AES-GCM seals any length a service keeps");
		Sealed::from_stored([&[VERSION][..], &nonce, &sealed].concat())
	}

	pub fn open<B: Binding>(&self, binding: &B, sealed: &Sealed<B::Kind>) -> Result<Vec<u8>, SealError> {
		let unopened = || SealError::Unopened(std::any::type_name::<B::Kind>().rsplit("::").next().expect("a type has a name"));
		let (&version, rest) = sealed.bytes.split_first().ok_or_else(unopened)?;
		if version != VERSION || rest.len() < NONCE_LEN {
			return Err(unopened());
		}
		let (nonce, ciphertext) = rest.split_at(NONCE_LEN);
		let mut buffer = ciphertext.to_vec();
		let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| unopened())?;
		let plain = self.0.open_in_place(nonce, Aad::from(binding.aad()), &mut buffer).map_err(|_| unopened())?;
		Ok(plain.to_vec())
	}
}

/// A value sealed under a binding of kind `K`, as it is kept.
pub struct Sealed<K> {
	bytes: Vec<u8>,
	kind: PhantomData<fn() -> K>,
}

impl<K> Sealed<K> {
	/// As a store read it back.
	pub fn from_stored(bytes: Vec<u8>) -> Self {
		Self { bytes, kind: PhantomData }
	}

	pub fn as_bytes(&self) -> &[u8] {
		&self.bytes
	}
}

impl<K> Clone for Sealed<K> {
	fn clone(&self) -> Self {
		Self::from_stored(self.bytes.clone())
	}
}

impl<K> PartialEq for Sealed<K> {
	fn eq(&self, other: &Self) -> bool {
		self.bytes == other.bytes
	}
}

impl<K> Eq for Sealed<K> {}

impl<K> std::fmt::Debug for Sealed<K> {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "Sealed<{}>({} bytes)", std::any::type_name::<K>(), self.bytes.len())
	}
}

#[derive(Debug, thiserror::Error)]
pub enum SealError {
	#[error("{0:?} is not readable")]
	Unreadable(PathBuf, #[source] std::io::Error),
	#[error("{0:?} does not hold standard base64")]
	NotBase64(PathBuf),
	#[error("{0:?} must hold 32 bytes, it holds {1}")]
	Length(PathBuf, usize),
	/// A blob that is not this key's under this binding: tampered, moved, or of another key.
	#[error("a sealed {0} does not open under its own binding")]
	Unopened(&'static str),
}
