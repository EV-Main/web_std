//! Where sessions, sign-ins in flight and one-time codes are kept: a small map of opaque values,
//! each gone at its expiry, with the two atomic steps their protocols need. A value that expired is
//! absent, whatever a store still holds of it.

mod memory;
#[cfg(feature = "accounts_redis")]
mod redis;
#[cfg(feature = "accounts_sqlite")]
mod sqlite;

use std::sync::Arc;

pub use memory::Memory;
#[cfg(feature = "accounts_redis")]
pub use redis::Redis;
#[cfg(feature = "accounts_sqlite")]
pub use sqlite::Sqlite;

/// Expiries are unix seconds.
pub trait Store: Send + Sync + 'static {
	fn get(&self, kind: Kind, id: &str) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;

	fn put(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> impl Future<Output = Result<(), StoreError>> + Send;

	/// The value, gone with this read: of two takes, one gets it.
	fn take(&self, kind: Kind, id: &str) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;

	/// `value` in place of what was there, which is answered: of two swaps, each sees the other's or none.
	fn swap(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send;

	fn remove(&self, kind: Kind, id: &str) -> impl Future<Output = Result<(), StoreError>> + Send;
}

/// The store's tables.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Kind {
	Session,
	/// A sign-in between its redirect out and the provider's callback.
	Transaction,
	/// A command-line tool's one-time code, by its digest.
	Code,
}

impl Kind {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Session => "session",
			Self::Transaction => "transaction",
			Self::Code => "code",
		}
	}
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct StoreError(Box<dyn std::error::Error + Send + Sync>);

impl StoreError {
	pub fn new(e: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
		Self(e.into())
	}
}

impl From<serde_json::Error> for StoreError {
	fn from(e: serde_json::Error) -> Self {
		Self::new(e)
	}
}

impl<S: Store> Store for Arc<S> {
	fn get(&self, kind: Kind, id: &str) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send {
		(**self).get(kind, id)
	}

	fn put(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> impl Future<Output = Result<(), StoreError>> + Send {
		(**self).put(kind, id, value, expires_at)
	}

	fn take(&self, kind: Kind, id: &str) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send {
		(**self).take(kind, id)
	}

	fn swap(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> impl Future<Output = Result<Option<Vec<u8>>, StoreError>> + Send {
		(**self).swap(kind, id, value, expires_at)
	}

	fn remove(&self, kind: Kind, id: &str) -> impl Future<Output = Result<(), StoreError>> + Send {
		(**self).remove(kind, id)
	}
}
