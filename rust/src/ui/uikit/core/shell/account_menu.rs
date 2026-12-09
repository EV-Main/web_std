use ev_lib_classes::{AccountMenuLabels, Tone};

use crate::kernel::accounts::{Broken, Connection, ConnectionState, Offer};

/// Up to two letters off the name's words, else the handle's first past its `@`.
pub(crate) fn initials(name: Option<&str>, handle: &str) -> String {
	let words: Vec<char> = name.into_iter().flat_map(str::split_whitespace).take(2).filter_map(|w| w.chars().next()).collect();
	let letters: String = if words.is_empty() {
		handle.trim_start_matches('@').chars().take(1).collect()
	} else {
		words.into_iter().collect()
	};
	letters.to_uppercase()
}

pub(crate) fn sign_in_with(labels: &AccountMenuLabels, offer: &Offer) -> String {
	labels.sign_in_with.replace("{provider}", offer.provider.title())
}

/// The tab whose content stands in for the menu body: any but the first, which is the menu itself.
pub(crate) fn shown_tab<'a>(mut ids: impl Iterator<Item = &'a str>, current: &str) -> Option<usize> {
	ids.next()?;
	ids.position(|id| id == current).map(|i| i + 1)
}

/// What a connection's row says, and how it is fixed.
pub(crate) struct ConnectionRow {
	pub state: &'static str,
	pub tone: Tone,
	pub status: String,
	/// `(label, href)` of a new grant, only where this one is not usable.
	pub fix: Option<(String, String)>,
	pub manage: Option<(String, String)>,
}

pub(crate) fn connection_row(connection: &Connection, labels: &AccountMenuLabels) -> ConnectionRow {
	let (state, tone, status, fix) = match connection.state {
		ConnectionState::Active => {
			let status = connection
				.login
				.as_deref()
				.map_or_else(|| labels.connected.clone(), |login| labels.connected_as.replace("{login}", login));
			("active", Tone::Positive, status, None)
		}
		ConnectionState::Linked => ("linked", Tone::Info, labels.linked.clone(), Some(&labels.connect)),
		ConnectionState::Broken(Broken::Revoked) => ("revoked", Tone::Error, labels.revoked.clone(), Some(&labels.reconnect)),
		ConnectionState::Broken(Broken::Expired) => ("expired", Tone::Warn, labels.expired.clone(), Some(&labels.reconnect)),
	};
	let provider = connection.provider.title();
	ConnectionRow {
		state,
		tone,
		status,
		fix: fix.zip(connection.connect.clone()).map(|(label, href)| (label.clone(), href)),
		manage: connection.manage.clone().map(|href| (labels.manage_connection.replace("{provider}", provider), href)),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::kernel::accounts::Provider;

	#[test]
	fn initials_take_two_words_or_the_handle_past_its_at() {
		assert_eq!(initials(Some("ada  king lovelace"), "@ada"), "AK");
		assert_eq!(initials(Some("  "), "@zed"), "Z");
		assert_eq!(initials(None, "яна@example.com"), "Я");
	}

	#[test]
	fn the_first_tab_is_the_menu_itself() {
		let ids = || ["profile", "notes"].into_iter();
		assert_eq!(shown_tab(ids(), "profile"), None);
		assert_eq!(shown_tab(ids(), "notes"), Some(1));
		assert_eq!(shown_tab(std::iter::empty(), ""), None);
	}

	#[test]
	fn only_an_unusable_connection_offers_its_fix() {
		let labels = AccountMenuLabels::default();
		let connection = |state| Connection {
			provider: Provider::GitHub,
			login: Some("ada".to_owned()),
			state,
			manage: Some("https://github.com/settings/installations/1".to_owned()),
			connect: Some("/auth/github".to_owned()),
		};
		let active = connection_row(&connection(ConnectionState::Active), &labels);
		assert_eq!(active.status, "Connected as @ada");
		assert!(active.fix.is_none());
		assert_eq!(active.manage.map(|m| m.0), Some("Manage on GitHub".to_owned()));
		for (state, word) in [
			(ConnectionState::Linked, "linked"),
			(ConnectionState::Broken(Broken::Revoked), "revoked"),
			(ConnectionState::Broken(Broken::Expired), "expired"),
		] {
			let row = connection_row(&connection(state), &labels);
			assert_eq!(row.state, word);
			assert_eq!(row.fix.map(|f| f.1), Some("/auth/github".to_owned()));
		}
	}
}
