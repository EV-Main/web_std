use std::{collections::HashMap, sync::Mutex};

use super::{Kind, Store, StoreError};
use crate::ops::accounts::{Broken, Delegates, Grants, Held, Holding, Kept, Provider, Refresh, Sealed, secret::now};

/// Sign-ins in flight are written by a route anyone may call, so they are capped: past it the one
/// nearest its end is dropped, and that sign-in starts again.
const MAX_TRANSACTIONS: usize = 10_000;

/// Each value and its expiry.
type Values = HashMap<(Kind, String), (Vec<u8>, i64)>;

/// One process's, gone with it.
#[derive(Default)]
pub struct Memory {
	values: Mutex<Values>,
	grants: Mutex<HashMap<(Provider, String), Held>>,
}
impl Memory {
	fn held(&self) -> std::sync::MutexGuard<'_, Values> {
		self.values.lock().expect("no holder of the map panics")
	}
}

impl Store for Memory {
	async fn get(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		Ok(self.held().get(&(kind, id.to_owned())).filter(|(_, at)| *at > now()).map(|(v, _)| v.clone()))
	}

	async fn put(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<(), StoreError> {
		let mut values = self.held();
		let now = now();
		values.retain(|_, (_, at)| *at > now);
		if kind == Kind::Transaction
			&& values.keys().filter(|(k, _)| *k == Kind::Transaction).count() >= MAX_TRANSACTIONS
			&& let Some(nearest) = values
				.iter()
				.filter(|((k, _), _)| *k == Kind::Transaction)
				.min_by_key(|(_, (_, at))| *at)
				.map(|(key, _)| key.clone())
		{
			values.remove(&nearest);
		}
		values.insert((kind, id.to_owned()), (value, expires_at));
		Ok(())
	}

	async fn take(&self, kind: Kind, id: &str) -> Result<Option<Vec<u8>>, StoreError> {
		Ok(self.held().remove(&(kind, id.to_owned())).filter(|(_, at)| *at > now()).map(|(v, _)| v))
	}

	async fn swap(&self, kind: Kind, id: &str, value: Vec<u8>, expires_at: i64) -> Result<Option<Vec<u8>>, StoreError> {
		let old = self.held().insert((kind, id.to_owned()), (value, expires_at));
		Ok(old.filter(|(_, at)| *at > now()).map(|(v, _)| v))
	}

	async fn remove(&self, kind: Kind, id: &str) -> Result<(), StoreError> {
		self.held().remove(&(kind, id.to_owned()));
		Ok(())
	}
}

impl<P: Delegates> Grants<P> for Memory {
	type Account = String;

	async fn held(&self, account: &String) -> Result<Option<Held>, StoreError> {
		Ok(self.grants.lock().expect("no holder of the grants panics").get(&(P::PROVIDER, account.clone())).cloned())
	}

	async fn keep(&self, account: &String, kept: Kept, now: i64) -> Result<(), StoreError> {
		let mut grants = self.grants.lock().expect("no holder of the grants panics");
		let (login, name) = kept.profile.map(|p| (Some(p.login), p.name)).unwrap_or((None, None));
		let held = grants.entry((P::PROVIDER, account.clone())).or_insert_with(|| Held {
			subject: kept.subject.clone(),
			login: None,
			name: None,
			holding: Holding::Linked,
			linked_at: now,
			verified_at: None,
		});
		held.subject = kept.subject;
		if login.is_some() {
			held.login = login;
			held.name = name;
		}
		held.holding = Holding::Active(kept.grant);
		held.verified_at = Some(now);
		Ok(())
	}

	async fn swap(&self, account: &String, spent: &Sealed<Refresh>, kept: Kept, now: i64) -> Result<bool, StoreError> {
		let mut grants = self.grants.lock().expect("no holder of the grants panics");
		let Some(held) = grants.get_mut(&(P::PROVIDER, account.clone())) else { return Ok(false) };
		if !matches!(&held.holding, Holding::Active(grant) if grant.refresh == *spent) {
			return Ok(false);
		}
		if let Some(profile) = kept.profile {
			held.login = Some(profile.login);
			held.name = profile.name;
		}
		held.holding = Holding::Active(kept.grant);
		held.verified_at = Some(now);
		Ok(true)
	}

	async fn break_off(&self, account: &String, reason: Broken) -> Result<(), StoreError> {
		let mut grants = self.grants.lock().expect("no holder of the grants panics");
		if let Some(held) = grants.get_mut(&(P::PROVIDER, account.clone()))
			&& let Holding::Active(grant) = &held.holding
		{
			held.holding = Holding::Broken(reason, grant.clone());
		}
		Ok(())
	}
}
