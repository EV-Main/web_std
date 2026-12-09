//! The providers a person signs in through: a closed set ([`Provider`]), each running authorization
//! code + PKCE (S256) and answering what it vouched for ([`Proven`]). What an identity opens is the
//! service's directory's to say, not this module's.

mod github;
mod google;

pub use github::GitHub;
pub use google::Google;

pub use crate::kernel::accounts::{Identity, Mailbox, Provider};

/// A provider whose grant to act as the person a service keeps ([`super::Custody`]).
pub trait Delegates: Send + Sync + 'static {
	const PROVIDER: Provider;

	/// Spend `refresh_token` for a new grant. The provider rotates it: the old one is spent either way.
	fn refresh(&self, refresh_token: &str) -> impl Future<Output = Result<Refreshed, RefreshError>> + Send;

	/// End the person's authorization of the service at the provider, every token of it with it.
	fn give_back(&self, access_token: &str) -> impl Future<Output = Result<(), ProviderError>> + Send;
}

/// A service's client at a provider.
#[derive(Clone)]
pub struct Client {
	pub id: String,
	pub secret: String,
}

impl std::fmt::Debug for Client {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Client").field("id", &self.id).finish_non_exhaustive()
	}
}

/// How a provider failed a sign-in.
#[derive(Clone, Debug, thiserror::Error)]
pub enum ProviderError {
	/// The provider refused this sign-in: the person's to fix, by signing in again.
	#[error("{0}")]
	Refused(String),
	/// The provider could not be asked, or answered abnormally: an incident nobody fixes by signing
	/// in again, never to be shown as a credential refused.
	#[error("{0}")]
	Unavailable(String),
}

impl ProviderError {
	pub fn is_incident(&self) -> bool {
		matches!(self, Self::Unavailable(_))
	}
}

/// What a sign-in proved: who, and from a provider whose grant a service keeps, the grant.
#[derive(Debug)]
pub enum Proven {
	GitHub { identity: Identity, grant: Grant },
	Google { identity: Identity },
}

impl Proven {
	pub fn identity(&self) -> &Identity {
		match self {
			Self::GitHub { identity, .. } | Self::Google { identity } => identity,
		}
	}
}

/// A grant to act as the person: an access token of hours, a refresh token of months. Expiries are
/// unix seconds.
#[derive(Clone)]
pub struct Grant {
	pub access_token: String,
	pub access_expires_at: i64,
	pub refresh_token: String,
	pub refresh_expires_at: i64,
}

impl std::fmt::Debug for Grant {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Grant")
			.field("access_expires_at", &self.access_expires_at)
			.field("refresh_expires_at", &self.refresh_expires_at)
			.finish_non_exhaustive()
	}
}

/// A refresh's new grant, and who it speaks for, read after it. The read may fail on its own: the
/// grant is still answered, since the old refresh token is spent and losing the new one breaks it.
pub struct Refreshed {
	pub grant: Grant,
	pub profile: Result<Profile, ProviderError>,
}

/// Who a grant speaks for, as the provider names them now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Profile {
	pub login: String,
	pub name: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
	/// The provider no longer honours the refresh token: the person took the grant back, or it was
	/// spent or lapsed.
	#[error("the provider refused the refresh token")]
	Revoked,
	#[error("{0}")]
	Unavailable(String),
}

/// The providers a service offers. One left out answers that it is not configured.
#[derive(Default)]
pub struct Providers {
	pub github: Option<GitHub>,
	pub google: Option<Google>,
}

impl Providers {
	pub fn offered(&self) -> impl Iterator<Item = Provider> + '_ {
		Provider::ALL.into_iter().filter(|p| self.offers(*p))
	}

	pub fn offers(&self, provider: Provider) -> bool {
		match provider {
			Provider::GitHub => self.github.is_some(),
			Provider::Google => self.google.is_some(),
		}
	}

	/// Where to send the browser; `None` for a provider not offered. `nonce` is bound into the answer
	/// where the protocol has one (OpenID Connect); the PKCE challenge always is.
	pub(super) fn authorize_url(&self, provider: Provider, redirect_uri: &str, state: &str, nonce: &str, challenge: &str) -> Option<String> {
		match provider {
			Provider::GitHub => self.github.as_ref().map(|g| g.authorize_url(redirect_uri, state, challenge)),
			Provider::Google => self.google.as_ref().map(|g| g.authorize_url(redirect_uri, state, nonce, challenge)),
		}
	}

	pub(super) async fn exchange(&self, provider: Provider, code: &str, verifier: &str, redirect_uri: &str, nonce: &str) -> Result<Proven, ProviderError> {
		let unoffered = || ProviderError::Unavailable(format!("{provider} is not offered"));
		match provider {
			Provider::GitHub => {
				let (identity, grant) = self.github.as_ref().ok_or_else(unoffered)?.exchange(code, verifier, redirect_uri).await?;
				Ok(Proven::GitHub { identity, grant })
			}
			Provider::Google => Ok(Proven::Google {
				identity: self.google.as_ref().ok_or_else(unoffered)?.exchange(code, verifier, redirect_uri, nonce).await?,
			}),
		}
	}
}
