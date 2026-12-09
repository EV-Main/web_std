//! A person's grant to a service, kept: sealed at rest under its binding, refreshed ahead of its end
//! with one refresh in flight per grant, written over the refresh token it replaced and nothing
//! else, and broken when the provider refuses it or it lapses. Only a provider whose grant is kept
//! ([`Delegates`]) has a custody.

use std::fmt::Display;

use super::{
	Error,
	flight::Flights,
	provider::{Delegates, Grant, Identity, Profile, Provider, RefreshError},
	seal::{Binding, Seal, Sealed},
	secret::now,
	store::StoreError,
};
pub use crate::kernel::accounts::{Broken, ConnectionState};

/// An access token with less left than this is refreshed before it is handed out, so its holder
/// can finish what it does with it.
const REFRESH_MARGIN_SECS: i64 = 600;

/// Where the grants of one provider's are kept, by account.
pub trait Grants<P: Delegates>: Send + Sync + 'static {
	/// The service's own key for an account.
	type Account: Display + Clone + Send + Sync;

	fn held(&self, account: &Self::Account) -> impl Future<Output = Result<Option<Held>, StoreError>> + Send;

	/// After a sign-in or a connect: the account's connection is active with `kept`, verified `now`.
	fn keep(&self, account: &Self::Account, kept: Kept, now: i64) -> impl Future<Output = Result<(), StoreError>> + Send;

	/// A refreshed grant, written only over `spent`, the refresh token it was refreshed from. `false`:
	/// the row moved meanwhile and nothing was written.
	fn swap(&self, account: &Self::Account, spent: &Sealed<Refresh>, kept: Kept, now: i64) -> impl Future<Output = Result<bool, StoreError>> + Send;

	/// An active connection turns broken; any other is left.
	fn break_off(&self, account: &Self::Account, reason: Broken) -> impl Future<Output = Result<(), StoreError>> + Send;
}

/// The two tokens of a grant: sealed apart, so neither opens as the other.
pub enum Access {}
pub enum Refresh {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedGrant {
	pub access: Sealed<Access>,
	pub access_expires_at: i64,
	pub refresh: Sealed<Refresh>,
	pub refresh_expires_at: i64,
}

/// A grant as its row holds it. A row that fits none of these is the store's error to raise.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Holding {
	Linked,
	Active(SealedGrant),
	Broken(Broken, SealedGrant),
}

/// An account's connection at the provider, as kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Held {
	/// The person at the provider.
	pub subject: String,
	pub login: Option<String>,
	pub name: Option<String>,
	pub holding: Holding,
	/// When the account first connected.
	pub linked_at: i64,
	/// When the provider last confirmed the grant.
	pub verified_at: Option<i64>,
}
impl Held {
	/// Where it stands at `now`: a grant past its refresh token's end is broken, whatever its row says.
	pub fn state_at(&self, now: i64) -> ConnectionState {
		match &self.holding {
			Holding::Linked => ConnectionState::Linked,
			Holding::Active(grant) if grant.refresh_expires_at <= now => ConnectionState::Broken(Broken::Expired),
			Holding::Active(_) => ConnectionState::Active,
			Holding::Broken(reason, _) => ConnectionState::Broken(*reason),
		}
	}

	pub fn grant(&self) -> Option<&SealedGrant> {
		match &self.holding {
			Holding::Linked => None,
			Holding::Active(grant) | Holding::Broken(_, grant) => Some(grant),
		}
	}
}

/// A grant to write: sealed, with whom it speaks for when that was read.
pub struct Kept {
	pub subject: String,
	pub grant: SealedGrant,
	pub profile: Option<Profile>,
}

/// What asking for a token came to.
pub enum Brokered {
	Token {
		access_token: String,
		expires_at: i64,
		held: Held,
	},
	NotConnected,
	/// It signs the person in and grants nothing.
	Linked,
	Broken(Broken),
}

pub struct Custody<P: Delegates, G: Grants<P>> {
	provider: P,
	grants: G,
	seal: Seal,
	refreshes: Flights<String>,
}
impl<P: Delegates, G: Grants<P>> Custody<P, G> {
	/// `refreshes` single-flights each grant's refresh: across processes, it must be shared by all.
	pub fn new(provider: P, grants: G, seal: Seal, refreshes: Flights<String>) -> Self {
		Self { provider, grants, seal, refreshes }
	}

	pub fn provider(&self) -> &P {
		&self.provider
	}

	pub fn grants(&self) -> &G {
		&self.grants
	}

	/// The account's connection as kept.
	pub async fn held(&self, account: &G::Account) -> Result<Option<Held>, Error> {
		Ok(self.grants.held(account).await?)
	}

	fn binding<'a, K>(&self, account: &G::Account, subject: &'a str) -> Of<'a, K> {
		Of {
			provider: P::PROVIDER,
			subject,
			account: account.to_string(),
			kind: std::marker::PhantomData,
		}
	}

	/// `grant`, sealed for the account's connection to `subject`.
	pub fn sealed(&self, account: &G::Account, subject: &str, grant: &Grant) -> SealedGrant {
		let (access, refresh) = (self.binding::<Access>(account, subject), self.binding::<Refresh>(account, subject));
		SealedGrant {
			access: self.seal.seal(&access, grant.access_token.as_bytes()),
			access_expires_at: grant.access_expires_at,
			refresh: self.seal.seal(&refresh, grant.refresh_token.as_bytes()),
			refresh_expires_at: grant.refresh_expires_at,
		}
	}

	/// After a sign-in by `identity`: the account keeps the grant it brought.
	pub async fn keep(&self, account: &G::Account, identity: &Identity, grant: &Grant) -> Result<(), Error> {
		assert_eq!(identity.provider, P::PROVIDER, "a custody keeps its own provider's grants");
		let kept = Kept {
			subject: identity.subject.clone(),
			grant: self.sealed(account, &identity.subject, grant),
			profile: identity.login.clone().map(|login| Profile { login, name: identity.name.clone() }),
		};
		Ok(self.grants.keep(account, kept, now()).await?)
	}

	/// Give a connection's grant back to the provider, once the service has let go of it. A provider
	/// out of reach is the caller's to log: a grant whose tokens nobody holds opens nothing.
	pub async fn give_back(&self, account: &G::Account, held: &Held) -> Result<(), Error> {
		let Some(grant) = held.grant() else { return Ok(()) };
		let access = self.open(account, &held.subject, &grant.access)?;
		Ok(self.provider.give_back(&access).await?)
	}

	/// An access token to act as the account at the provider, refreshed first when it is near its
	/// end or `force` asks (its holder was just refused with it).
	pub async fn token(&self, account: &G::Account, force: bool) -> Result<Brokered, Error> {
		let now = now();
		let Some(held) = self.grants.held(account).await? else {
			return Ok(Brokered::NotConnected);
		};
		let grant = match (held.state_at(now), &held.holding) {
			(ConnectionState::Linked, _) => return Ok(Brokered::Linked),
			(ConnectionState::Broken(reason), holding) => {
				if matches!(holding, Holding::Active(_)) {
					self.grants.break_off(account, reason).await?;
				}
				return Ok(Brokered::Broken(reason));
			}
			(ConnectionState::Active, Holding::Active(grant)) => grant.clone(),
			(ConnectionState::Active, _) => unreachable!("only an active holding reads active"),
		};
		if !force && grant.access_expires_at - now > REFRESH_MARGIN_SECS {
			return self.handed(account, held, &grant);
		}
		self.refreshes.run(format!("{}:{}", P::PROVIDER, held.subject), self.refresh(account, &grant)).await?
	}

	fn handed(&self, account: &G::Account, held: Held, grant: &SealedGrant) -> Result<Brokered, Error> {
		Ok(Brokered::Token {
			access_token: self.open(account, &held.subject, &grant.access)?,
			expires_at: grant.access_expires_at,
			held,
		})
	}

	/// Inside the grant's single flight. The row is read again first: a refresh that ran while this
	/// one waited has spent the token `seen` holds, and a second use would break it.
	async fn refresh(&self, account: &G::Account, seen: &SealedGrant) -> Result<Brokered, Error> {
		let now = now();
		let Some(held) = self.grants.held(account).await? else {
			return Ok(Brokered::NotConnected);
		};
		let current = match (held.state_at(now), &held.holding) {
			(ConnectionState::Active, Holding::Active(grant)) => grant.clone(),
			(ConnectionState::Linked, _) => return Ok(Brokered::Linked),
			(ConnectionState::Broken(reason), _) => return Ok(Brokered::Broken(reason)),
			(ConnectionState::Active, _) => unreachable!("only an active holding reads active"),
		};
		if current.refresh != seen.refresh {
			return self.handed(account, held, &current);
		}
		let refresh_token = self.open(account, &held.subject, &current.refresh)?;
		match self.provider.refresh(&refresh_token).await {
			Ok(refreshed) => {
				let profile = refreshed
					.profile
					.inspect_err(|e| tracing::warn!(account = %account, error = %e, "accounts: who a refreshed grant speaks for was not read; the grant is kept"))
					.ok(); // the grant is what must not be lost
				let kept = Kept {
					grant: self.sealed(account, &held.subject, &refreshed.grant),
					subject: held.subject.clone(),
					profile,
				};
				if !self.grants.swap(account, &current.refresh, kept, now).await? {
					return Err(Error::Moved);
				}
				let held = self.grants.held(account).await?.expect("written in the step before");
				let grant = held.grant().expect("a refreshed connection holds its grant").clone();
				self.handed(account, held, &grant)
			}
			Err(RefreshError::Revoked) => {
				self.grants.break_off(account, Broken::Revoked).await?;
				Ok(Brokered::Broken(Broken::Revoked))
			}
			Err(RefreshError::Unavailable(e)) => Err(Error::Provider(super::provider::ProviderError::Unavailable(e))),
		}
	}

	fn open<K: Slot>(&self, account: &G::Account, subject: &str, sealed: &Sealed<K>) -> Result<String, Error> {
		let plain = self.seal.open(&self.binding::<K>(account, subject), sealed)?;
		String::from_utf8(plain).map_err(|_| Error::Corrupt("a sealed token is not UTF-8".into()))
	}
}

trait Slot {
	const NAME: &'static [u8];
}

/// What a sealed token of a grant is bound to: provider, the person there, the account it is kept
/// for, and which token.
struct Of<'a, K> {
	provider: Provider,
	subject: &'a str,
	account: String,
	kind: std::marker::PhantomData<K>,
}
impl Slot for Access {
	const NAME: &'static [u8] = b"access";
}
impl Slot for Refresh {
	const NAME: &'static [u8] = b"refresh";
}

impl<K: Slot> Binding for Of<'_, K> {
	type Kind = K;

	fn aad(&self) -> Vec<u8> {
		[
			b"ev.accounts.grant.v1",
			self.provider.as_str().as_bytes(),
			self.subject.as_bytes(),
			self.account.as_bytes(),
			K::NAME,
		]
		.join(&b'\0')
	}
}
