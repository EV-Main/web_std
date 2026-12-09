//! Who a person is to a service, and what an account control shows of them (docs/ARCHITECTURE.md,
//! "The `accounts` library"). The protocol that proves it is `ops::accounts`; this is what both
//! ends of a page read.

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// A platform people sign in with. Closed: each speaks its own protocol in `ops::accounts`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Provider {
	GitHub,
	Google,
}

impl Provider {
	pub const ALL: [Self; 2] = [Self::GitHub, Self::Google];

	/// Its name in a path, a query and a row: `github`, `google`.
	pub fn as_str(self) -> &'static str {
		match self {
			Self::GitHub => "github",
			Self::Google => "google",
		}
	}

	/// As a person reads it.
	pub fn title(self) -> &'static str {
		match self {
			Self::GitHub => "GitHub",
			Self::Google => "Google",
		}
	}
}

impl fmt::Display for Provider {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(self.as_str())
	}
}

impl FromStr for Provider {
	type Err = UnknownProvider;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		Self::ALL.into_iter().find(|p| p.as_str() == s).ok_or_else(|| UnknownProvider(s.to_owned()))
	}
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownProvider(pub String);

impl fmt::Display for UnknownProvider {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{:?} names no provider", self.0)
	}
}

impl std::error::Error for UnknownProvider {}

/// What a provider vouched for of a person, and nothing it did not.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Identity {
	pub provider: Provider,
	/// The provider's id for them, which a rename does not move.
	pub subject: String,
	/// Their handle there, where the provider has one (GitHub).
	pub login: Option<String>,
	pub name: Option<String>,
	/// `None` where the provider named none, or may not be asked (a GitHub App without email access).
	pub email: Option<Mailbox>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Mailbox {
	pub address: String,
	/// The provider says it confirmed the person reads it.
	pub verified: bool,
}

/// Where a kept grant to act as a person stands. An expiry is read, not written: a grant past its
/// refresh token's end is `Broken(Expired)` whatever its row says.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase", tag = "state", content = "reason")]
pub enum ConnectionState {
	/// It signs them in and grants nothing: no grant was ever kept.
	Linked,
	Active,
	Broken(Broken),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "lowercase")]
pub enum Broken {
	/// The provider refused its refresh: the person took the grant back.
	Revoked,
	/// Its refresh token lapsed unused.
	Expired,
}

impl Broken {
	pub fn as_str(self) -> &'static str {
		match self {
			Self::Revoked => "revoked",
			Self::Expired => "expired",
		}
	}
}

impl FromStr for Broken {
	type Err = String;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		match s {
			"revoked" => Ok(Self::Revoked),
			"expired" => Ok(Self::Expired),
			other => Err(format!("{other:?} is no reason a grant broke")),
		}
	}
}

/// What an account control renders.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "kind")]
pub enum AccountView {
	SignedOut {
		/// A sign-in per provider the service offers.
		sign_in: Vec<Offer>,
	},
	SignedIn(SignedIn),
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct SignedIn {
	pub name: Option<String>,
	/// How they are told apart: `@login` or an address.
	pub handle: String,
	/// The account center, where there is one.
	pub manage: Option<String>,
	pub connections: Vec<Connection>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct Connection {
	pub provider: Provider,
	pub login: Option<String>,
	#[cfg_attr(feature = "ts_gen", ts(flatten))]
	#[serde(flatten)]
	pub state: ConnectionState,
	/// Where the person manages it on the provider (what it may reach).
	pub manage: Option<String>,
	/// Where it is connected anew, when it is not usable.
	pub connect: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[cfg_attr(feature = "ts_gen", derive(ts_rs::TS))]
pub struct Offer {
	pub provider: Provider,
	pub href: String,
}
