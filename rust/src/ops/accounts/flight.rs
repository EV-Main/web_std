//! Per-key single flight: at most one section in flight per key, across every process sharing a
//! Redis when one is given. "The second waits for the first and then reads again", for what is held
//! across a network round trip and so wants no database lock: a refresh token the provider rotates
//! (a second use breaks it), a session's rotation, a billed vendor call.
//!
//! With Redis a key's turn is a lease (`SET NX PX`) renewed while its section runs and released by
//! compare-and-delete; a local mutex in front queues one process's waiters, so only the first polls
//! Redis. Without it the mutex alone is the turn: one process by construction.

use std::{collections::HashMap, fmt::Display, hash::Hash, sync::Arc, time::Duration};

use tokio::sync::Mutex;

/// Renewed every third of it, so it lapses only for a holder that died, was cancelled or lost
/// Redis. No fencing token: what a section guards (a single-use refresh token, a billed call) cannot
/// check one, so exclusion holds unless a process stalls past it.
#[cfg(feature = "accounts_redis")]
const LEASE_TTL: Duration = Duration::from_secs(5);
#[cfg(feature = "accounts_redis")]
const POLL: Duration = Duration::from_millis(50);

#[cfg(feature = "accounts_redis")]
const RENEW: &str = "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('PEXPIRE', KEYS[1], ARGV[2]) end return 0";
#[cfg(feature = "accounts_redis")]
const RELEASE: &str = "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('DEL', KEYS[1]) end return 0";

pub struct Flights<K> {
	ns: &'static str,
	/// Outlasts the longest section that finishes, and a dead holder's lease.
	wait: Duration,
	#[cfg(feature = "accounts_redis")]
	redis: Option<redis::aio::ConnectionManager>,
	locks: Mutex<HashMap<K, Arc<Mutex<()>>>>,
}
impl<K: Hash + Eq + Display> Flights<K> {
	/// One process's: its sections exclude each other.
	pub fn local(ns: &'static str, wait: Duration) -> Self {
		Self {
			ns,
			wait,
			#[cfg(feature = "accounts_redis")]
			redis: None,
			locks: Mutex::default(),
		}
	}

	/// Every process's sharing `redis`, leased under `flight:<ns>:<key>`.
	#[cfg(feature = "accounts_redis")]
	pub fn shared(ns: &'static str, wait: Duration, redis: redis::aio::ConnectionManager) -> Self {
		Self {
			redis: Some(redis),
			..Self::local(ns, wait)
		}
	}

	/// Run `section` as the key's only one in flight.
	pub async fn run<T>(&self, key: K, section: impl Future<Output = T>) -> Result<T, FlightError> {
		#[cfg(feature = "accounts_redis")]
		let lease = format!("flight:{}:{key}", self.ns);
		let lock = {
			let mut locks = self.locks.lock().await;
			// a count of one: nobody holds or awaits the key, so the map stays as large as what is in flight
			locks.retain(|_, l| Arc::strong_count(l) > 1);
			locks.entry(key).or_default().clone()
		};
		#[cfg(feature = "accounts_redis")]
		let token = super::secret::random(16);
		let _turn = tokio::time::timeout(self.wait, async {
			let turn = lock.lock_owned().await;
			#[cfg(feature = "accounts_redis")]
			if let Some(conn) = &self.redis {
				let mut conn = conn.clone();
				loop {
					let set: Option<String> = redis::cmd("SET")
						.arg(&lease)
						.arg(&token)
						.arg("NX")
						.arg("PX")
						.arg(LEASE_TTL.as_millis() as u64)
						.query_async(&mut conn)
						.await
						.map_err(|e| FlightError::Redis(self.ns, e))?;
					if set.is_some() {
						break;
					}
					tokio::time::sleep(POLL).await;
				}
			}
			Ok::<_, FlightError>(turn)
		})
		.await
		.map_err(|_| FlightError::NoTurn(self.ns, self.wait))??;

		#[cfg(feature = "accounts_redis")]
		if let Some(conn) = &self.redis {
			return self.leased(conn, &lease, &token, section).await;
		}
		Ok(section.await)
	}

	#[cfg(feature = "accounts_redis")]
	async fn leased<T>(&self, conn: &redis::aio::ConnectionManager, lease: &str, token: &str, section: impl Future<Output = T>) -> Result<T, FlightError> {
		let ns = self.ns;
		let mut renewing = conn.clone();
		let renew = async {
			loop {
				tokio::time::sleep(LEASE_TTL / 3).await;
				match redis::Script::new(RENEW)
					.key(lease)
					.arg(token)
					.arg(LEASE_TTL.as_millis() as u64)
					.invoke_async::<i64>(&mut renewing)
					.await
				{
					Ok(0) => break FlightError::LeaseLost(ns),
					Ok(_) => {}
					Err(e) => break FlightError::Redis(ns, e),
				}
			}
		};
		let out = tokio::select! {
			out = section => out,
			lost = renew => {
				tracing::error!(ns, error = ?lost, "single flight: section cancelled, its lease could not be kept");
				return Err(lost);
			}
		};
		// what the section did stands; a release that fails leaves the lease to lapse, and a lapsed one means exclusion may have broken: loud, not undone
		let mut conn = conn.clone();
		match redis::Script::new(RELEASE).key(lease).arg(token).invoke_async::<i64>(&mut conn).await {
			Ok(0) => tracing::error!(ns, "single flight: lease lapsed under its holder"),
			Ok(_) => {}
			Err(e) => tracing::error!(ns, error = ?e, "single flight: release failed, the lease lapses"),
		}
		Ok(out)
	}
}

#[derive(Debug, thiserror::Error)]
pub enum FlightError {
	#[error("single flight {0}: no turn within {1:?}")]
	NoTurn(&'static str, Duration),
	#[cfg(feature = "accounts_redis")]
	#[error("single flight {0}: redis")]
	Redis(&'static str, #[source] redis::RedisError),
	/// The section was dropped mid-flight rather than finished unexcluded.
	#[cfg(feature = "accounts_redis")]
	#[error("single flight {0}: the lease was lost")]
	LeaseLost(&'static str),
}
