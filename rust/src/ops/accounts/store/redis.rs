use redis::aio::ConnectionManager;

use super::{Kind, Store, StoreError};

// GET and DEL in one script, not GETDEL, which older servers do not have
const TAKE: &str = "local v = redis.call('GET', KEYS[1]) if v then redis.call('DEL', KEYS[1]) end return v";

const SWAP: &str = "local v = redis.call('GET', KEYS[1]) redis.call('SET', KEYS[1], ARGV[1]) redis.call('EXPIREAT', KEYS[1], ARGV[2]) return v";
/// Shared by every process on one Redis, each value under `accounts:<kind>:<id>` until its expiry.
#[derive(Clone)]
pub struct Redis {
	conn: ConnectionManager,
}

impl Redis {
	pub fn new(conn: ConnectionManager) -> Self {
		Self { conn }
	}
}

fn key(kind: Kind, id: &str) -> String {
	format!("accounts:{}:{id}", kind.as_str())
}

impl Store for Redis {
	async fn get(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		redis::cmd("GET").arg(key(kind, id)).query_async(&mut self.conn.clone()).await.map_err(StoreError::new)
	}

	async fn put(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<(), StoreError> {
		let key = key(kind, id);
		redis::pipe()
			.atomic()
			.set(&key, value)
			.expire_at(&key, expires_at)
			.exec_async(&mut self.conn.clone())
			.await
			.map_err(StoreError::new)
	}

	async fn take(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		redis::Script::new(TAKE).key(key(kind, id)).invoke_async(&mut self.conn.clone()).await.map_err(StoreError::new)
	}

	async fn swap(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<Option<Vec<u8>>, StoreError> {
		redis::Script::new(SWAP)
			.key(key(kind, id))
			.arg(value)
			.arg(expires_at)
			.invoke_async(&mut self.conn.clone())
			.await
			.map_err(StoreError::new)
	}

	async fn remove(&self, kind: Kind, id: &str) -> Result<(), StoreError> {
		redis::cmd("DEL")
			.arg(key(kind, id))
			.query_async::<i64>(&mut self.conn.clone())
			.await
			.map(drop)
			.map_err(StoreError::new)
	}
}
