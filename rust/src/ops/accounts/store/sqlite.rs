use std::{path::Path, time::Duration};

use sqlx::{
	Row as _, SqlitePool,
	sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteRow},
};

use super::{Kind, Store, StoreError};
use crate::ops::accounts::{Broken, Delegates, Grants, Held, Holding, Kept, Refresh, Sealed, SealedGrant, secret::now};

/// Each step brings the file one version on, `PRAGMA user_version` counting those taken.
const SCHEMA: &[&str] = &["CREATE TABLE kv (
		kind TEXT NOT NULL,
		id TEXT NOT NULL,
		value BLOB NOT NULL,
		expires_at INTEGER NOT NULL,
		PRIMARY KEY (kind, id)
	);
	CREATE TABLE grants (
		provider TEXT NOT NULL,
		account TEXT NOT NULL,
		subject TEXT NOT NULL,
		login TEXT,
		name TEXT,
		state TEXT NOT NULL CHECK (state IN ('linked', 'active', 'broken')),
		broken_reason TEXT CHECK ((state = 'broken') = (broken_reason IS NOT NULL)),
		access BLOB,
		access_expires_at INTEGER,
		refresh BLOB,
		refresh_expires_at INTEGER,
		linked_at INTEGER NOT NULL,
		verified_at INTEGER,
		PRIMARY KEY (provider, account),
		CHECK ((state = 'linked') = (refresh IS NULL))
	);"];

/// A SQLite file of the service's own, beside its other data and never in it.
#[derive(Clone)]
pub struct Sqlite {
	pool: SqlitePool,
}
impl Sqlite {
	/// The store at `path`, made with its tables when it is new.
	pub async fn open(path: &Path) -> Result<Self, StoreError> {
		let options = SqliteConnectOptions::new()
			.filename(path)
			.create_if_missing(true)
			.journal_mode(SqliteJournalMode::Wal)
			.busy_timeout(Duration::from_secs(5));
		let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options).await.map_err(StoreError::new)?;
		let mut tx = pool.begin_with("BEGIN IMMEDIATE").await.map_err(StoreError::new)?;
		let version: i64 = sqlx::query_scalar("PRAGMA user_version").fetch_one(&mut *tx).await.map_err(StoreError::new)?;
		let taken = usize::try_from(version).map_err(StoreError::new)?;
		assert!(taken <= SCHEMA.len(), "{path:?} is of a newer schema ({taken}) than this build knows ({})", SCHEMA.len());
		for step in &SCHEMA[taken..] {
			sqlx::raw_sql(sqlx::AssertSqlSafe(*step)).execute(&mut *tx).await.map_err(StoreError::new)?;
		}
		sqlx::raw_sql(sqlx::AssertSqlSafe(format!("PRAGMA user_version = {}", SCHEMA.len())))
			.execute(&mut *tx)
			.await
			.map_err(StoreError::new)?;
		tx.commit().await.map_err(StoreError::new)?;
		Ok(Self { pool })
	}
}

impl Store for Sqlite {
	async fn get(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		sqlx::query_scalar("SELECT value FROM kv WHERE kind = ? AND id = ? AND expires_at > ?")
			.bind(kind.as_str())
			.bind(id)
			.bind(now())
			.fetch_optional(&self.pool)
			.await
			.map_err(StoreError::new)
	}

	async fn put(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<(), StoreError> {
		let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await.map_err(StoreError::new)?;
		sqlx::query("DELETE FROM kv WHERE expires_at <= ?").bind(now()).execute(&mut *tx).await.map_err(StoreError::new)?;
		sqlx::query("INSERT INTO kv (kind, id, value, expires_at) VALUES (?, ?, ?, ?) ON CONFLICT (kind, id) DO UPDATE SET value = excluded.value, expires_at = excluded.expires_at")
			.bind(kind.as_str())
			.bind(id)
			.bind(value)
			.bind(expires_at)
			.execute(&mut *tx)
			.await
			.map_err(StoreError::new)?;
		tx.commit().await.map_err(StoreError::new)
	}

	async fn take(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		sqlx::query_scalar("DELETE FROM kv WHERE kind = ? AND id = ? AND expires_at > ? RETURNING value")
			.bind(kind.as_str())
			.bind(id)
			.bind(now())
			.fetch_optional(&self.pool)
			.await
			.map_err(StoreError::new)
	}

	async fn swap(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<Option<Vec<u8>>, StoreError> {
		let mut tx = self.pool.begin_with("BEGIN IMMEDIATE").await.map_err(StoreError::new)?;
		let old: Option<Vec<u8>> = sqlx::query_scalar("SELECT value FROM kv WHERE kind = ? AND id = ? AND expires_at > ?")
			.bind(kind.as_str())
			.bind(id)
			.bind(now())
			.fetch_optional(&mut *tx)
			.await
			.map_err(StoreError::new)?;
		sqlx::query("INSERT INTO kv (kind, id, value, expires_at) VALUES (?, ?, ?, ?) ON CONFLICT (kind, id) DO UPDATE SET value = excluded.value, expires_at = excluded.expires_at")
			.bind(kind.as_str())
			.bind(id)
			.bind(value)
			.bind(expires_at)
			.execute(&mut *tx)
			.await
			.map_err(StoreError::new)?;
		tx.commit().await.map_err(StoreError::new)?;
		Ok(old)
	}

	async fn remove(&self, kind: Kind, id: &str) -> Result<(), StoreError> {
		sqlx::query("DELETE FROM kv WHERE kind = ? AND id = ?")
			.bind(kind.as_str())
			.bind(id)
			.execute(&self.pool)
			.await
			.map(drop)
			.map_err(StoreError::new)
	}
}

fn held(row: &SqliteRow) -> Result<Held, StoreError> {
	let corrupt = |what: &str| StoreError::new(format!("a grants row {what}"));
	let grant = || -> Result<SealedGrant, StoreError> {
		Ok(SealedGrant {
			access: Sealed::from_stored(
				row.try_get::<Option<Vec<u8>>, _>("access")
					.map_err(StoreError::new)?
					.ok_or_else(|| corrupt("holds no access token"))?,
			),
			access_expires_at: row
				.try_get::<Option<i64>, _>("access_expires_at")
				.map_err(StoreError::new)?
				.ok_or_else(|| corrupt("holds no access expiry"))?,
			refresh: Sealed::from_stored(
				row.try_get::<Option<Vec<u8>>, _>("refresh")
					.map_err(StoreError::new)?
					.ok_or_else(|| corrupt("holds no refresh token"))?,
			),
			refresh_expires_at: row
				.try_get::<Option<i64>, _>("refresh_expires_at")
				.map_err(StoreError::new)?
				.ok_or_else(|| corrupt("holds no refresh expiry"))?,
		})
	};
	let state: String = row.try_get("state").map_err(StoreError::new)?;
	let holding = match state.as_str() {
		"linked" => Holding::Linked,
		"active" => Holding::Active(grant()?),
		"broken" => {
			let reason: String = row.try_get("broken_reason").map_err(StoreError::new)?;
			Holding::Broken(reason.parse::<Broken>().map_err(StoreError::new)?, grant()?)
		}
		other => return Err(corrupt(&format!("is in no state: {other:?}"))),
	};
	Ok(Held {
		subject: row.try_get("subject").map_err(StoreError::new)?,
		login: row.try_get("login").map_err(StoreError::new)?,
		name: row.try_get("name").map_err(StoreError::new)?,
		holding,
		linked_at: row.try_get("linked_at").map_err(StoreError::new)?,
		verified_at: row.try_get("verified_at").map_err(StoreError::new)?,
	})
}

impl<P: Delegates> Grants<P> for Sqlite {
	type Account = String;

	async fn held(&self, account: &String) -> Result<Option<Held>, StoreError> {
		let row = sqlx::query("SELECT * FROM grants WHERE provider = ? AND account = ?")
			.bind(P::PROVIDER.as_str())
			.bind(account)
			.fetch_optional(&self.pool)
			.await
			.map_err(StoreError::new)?;
		row.as_ref().map(held).transpose()
	}

	async fn keep(&self, account: &String, kept: Kept, now: i64) -> Result<(), StoreError> {
		let (login, name) = kept.profile.map(|p| (p.login, p.name)).unzip();
		sqlx::query(
			"INSERT INTO grants (provider, account, subject, login, name, state, access, access_expires_at, refresh, refresh_expires_at, linked_at, verified_at)
			 VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7, ?8, ?9, ?10, ?10)
			 ON CONFLICT (provider, account) DO UPDATE SET
			     subject = excluded.subject,
			     login = coalesce(excluded.login, login),
			     name = CASE WHEN excluded.login IS NULL THEN name ELSE excluded.name END,
			     state = 'active', broken_reason = NULL,
			     access = excluded.access, access_expires_at = excluded.access_expires_at,
			     refresh = excluded.refresh, refresh_expires_at = excluded.refresh_expires_at,
			     verified_at = excluded.verified_at",
		)
		.bind(P::PROVIDER.as_str())
		.bind(account)
		.bind(&kept.subject)
		.bind(login)
		.bind(name.flatten())
		.bind(kept.grant.access.as_bytes())
		.bind(kept.grant.access_expires_at)
		.bind(kept.grant.refresh.as_bytes())
		.bind(kept.grant.refresh_expires_at)
		.bind(now)
		.execute(&self.pool)
		.await
		.map(drop)
		.map_err(StoreError::new)
	}

	async fn swap(&self, account: &String, spent: &Sealed<Refresh>, kept: Kept, now: i64) -> Result<bool, StoreError> {
		let (login, name) = kept.profile.map(|p| (p.login, p.name)).unzip();
		let written = sqlx::query(
			"UPDATE grants SET
			     login = coalesce(?4, login),
			     name = CASE WHEN ?4 IS NULL THEN name ELSE ?5 END,
			     access = ?6, access_expires_at = ?7, refresh = ?8, refresh_expires_at = ?9, verified_at = ?10
			 WHERE provider = ?1 AND account = ?2 AND refresh = ?3 AND state = 'active'",
		)
		.bind(P::PROVIDER.as_str())
		.bind(account)
		.bind(spent.as_bytes())
		.bind(login)
		.bind(name.flatten())
		.bind(kept.grant.access.as_bytes())
		.bind(kept.grant.access_expires_at)
		.bind(kept.grant.refresh.as_bytes())
		.bind(kept.grant.refresh_expires_at)
		.bind(now)
		.execute(&self.pool)
		.await
		.map_err(StoreError::new)?;
		Ok(written.rows_affected() == 1)
	}

	async fn break_off(&self, account: &String, reason: Broken) -> Result<(), StoreError> {
		sqlx::query("UPDATE grants SET state = 'broken', broken_reason = ? WHERE provider = ? AND account = ? AND state = 'active'")
			.bind(reason.as_str())
			.bind(P::PROVIDER.as_str())
			.bind(account)
			.execute(&self.pool)
			.await
			.map(drop)
			.map_err(StoreError::new)
	}
}
