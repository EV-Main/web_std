//! The protocol of accounts, the same for every service that has them (docs/ARCHITECTURE.md, "The
//! `accounts` library"): proving a person through a provider ([`SignIn`]), keeping their grant
//! ([`Custody`]), cookie [`Sessions`] with their CSRF check, and the sign-in of a command-line tool
//! ([`cli`]). What an account is, what its session holds and who may be handed a token stay the
//! service's: it plugs them in as a directory, a payload and its own policy. A standalone service
//! mounts all of it as one router ([`Accounts`]); one with policy of its own mounts the pieces.

pub mod cli;
mod custody;
mod flight;
mod page;
mod provider;
mod router;
mod seal;
mod secret;
mod session;
mod sign_in;
#[cfg(feature = "accounts_test")]
mod stand_in;
pub mod store;

pub use custody::{Access, Brokered, Custody, Grants, Held, Holding, Kept, Refresh, SealedGrant};
pub use flight::{FlightError, Flights};
pub use page::{Act, Page, Span};
pub use provider::{Client, Delegates, GitHub, Google, Grant, Profile, Proven, ProviderError, Providers, RefreshError, Refreshed};
pub use router::{Accounts, Config, Directory, Refusal};
pub use seal::{Binding, Seal, SealError, Sealed};
pub use secret::{Verifier, digest, is_s256, is_verifier, random, s256, same};
pub use session::{Cookies, Csrf, CsrfOutcome, Opened, Renewed, Session, Sessions};
pub use sign_in::{Callback, Failed, Finished, SignIn, Transaction, landing};
#[cfg(feature = "accounts_test")]
pub use stand_in::{StandIn, User};

pub use crate::kernel::accounts::*;

#[derive(Debug, thiserror::Error)]
pub enum Error {
	#[error(transparent)]
	Provider(#[from] ProviderError),
	#[error("accounts store")]
	Store(#[from] store::StoreError),
	#[error(transparent)]
	Seal(#[from] SealError),
	#[error(transparent)]
	Flight(#[from] FlightError),
	/// What a store holds does not read as what it was written as.
	#[error("accounts store holds what doesn't read: {0}")]
	Corrupt(String),
	/// A grant's row moved under its single-flighted refresh: the new grant is lost, and exclusion
	/// broke somewhere.
	#[error("a grant moved under its own refresh")]
	Moved,
}

impl From<serde_json::Error> for Error {
	fn from(e: serde_json::Error) -> Self {
		Self::Corrupt(e.to_string())
	}
}
