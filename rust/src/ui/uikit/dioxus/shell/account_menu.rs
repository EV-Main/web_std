use dioxus::prelude::*;
use ev_lib_classes::Icon;

use crate::{
	cn,
	kernel::accounts::{AccountView, SignedIn},
	ui::uikit::{
		core::{connection_row, initials, shown_tab, sign_in_with},
		dioxus::{
			ACCOUNT_MENU_ALIGN_END, ACCOUNT_MENU_CARD, ACCOUNT_MENU_CARD_AVATAR, ACCOUNT_MENU_CARD_CHEVRON, ACCOUNT_MENU_CARD_INITIAL, ACCOUNT_MENU_CARD_ITEM, ACCOUNT_MENU_CARD_NAME,
			ACCOUNT_MENU_CARD_PLAN, ACCOUNT_MENU_CARD_TEXT, ACCOUNT_MENU_CONNECTION, ACCOUNT_MENU_CONNECTION_ACTIONS, ACCOUNT_MENU_CONNECTION_LINK, ACCOUNT_MENU_CONNECTION_PROVIDER,
			ACCOUNT_MENU_CONNECTION_STATUS, ACCOUNT_MENU_CONTENT, ACCOUNT_MENU_CONTENT_PROFILE, ACCOUNT_MENU_FACE, ACCOUNT_MENU_HANDLE, ACCOUNT_MENU_INITIALS, ACCOUNT_MENU_NAME,
			ACCOUNT_MENU_ROW_LABEL, ACCOUNT_MENU_ROW_SWITCH, ACCOUNT_MENU_ROW_VALUE, ACCOUNT_MENU_SIGN_IN, ACCOUNT_MENU_TAB, ACCOUNT_MENU_TAB_SELECTED, ACCOUNT_MENU_TAB_UNSELECTED,
			ACCOUNT_MENU_TABS, ACCOUNT_MENU_TRIGGER, ACCOUNT_MENU_WHO, AccountMenuLabels, Avatar, AvatarFallback, Badge, DROPDOWN_MENU_ITEM, DropdownMenu, DropdownMenuContent,
			DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubContent, DropdownMenuSubTrigger,
			DropdownMenuTrigger, MenuItemVariant, Slot, Switch,
			primitives::{Controllable, RovingFocus, RovingOrientation, icon_shapes, use_controllable, use_roving_focus, use_roving_item},
		},
	},
};

/// The wide form of an [`AccountMenu`]: tabs, a profile card, language and theme rows. Mirrors
/// the TS `AccountMenuProfile`; each row carries its own glyph where TS takes an `icons` map.
#[derive(Clone, Default, PartialEq)]
pub struct AccountMenuProfile {
	/// Under the name on the card, e.g. "Free".
	pub plan: Option<String>,
	/// Makes the card a menu item that runs this and closes the menu.
	pub on_open_profile: Option<EventHandler<()>>,
	pub tabs: Vec<AccountMenuTab>,
	/// The current tab's id, controlled.
	pub tab: Option<String>,
	pub on_tab_change: Option<EventHandler<String>>,
	pub language: Option<AccountMenuLanguage>,
	pub dark_theme: Option<AccountMenuDarkTheme>,
	pub color_theme: Option<AccountMenuColorTheme>,
}

#[derive(Clone, PartialEq)]
pub struct AccountMenuTab {
	pub id: String,
	pub label: String,
	/// Shown instead of the menu body while current; the first tab is the menu itself.
	pub content: Option<Element>,
}

/// A row with its value in a badge ("EN"); picking it runs `on_select`.
#[derive(Clone, PartialEq)]
pub struct AccountMenuLanguage {
	pub label: String,
	pub value: String,
	pub on_select: Option<EventHandler<()>>,
	pub icon: Option<Element>,
}

/// A row with a switch; the menu closes after a toggle.
#[derive(Clone, PartialEq)]
pub struct AccountMenuDarkTheme {
	pub label: String,
	pub checked: bool,
	pub on_checked_change: EventHandler<bool>,
	pub icon: Option<Element>,
}

/// A submenu of radio options, `(id, label)`; the current one's label shows on the row.
#[derive(Clone, PartialEq)]
pub struct AccountMenuColorTheme {
	pub label: String,
	pub value: String,
	pub options: Vec<(String, String)>,
	pub on_value_change: EventHandler<String>,
	pub icon: Option<Element>,
}

/// Who is signed in, top right, or the way to sign in. Mirrors the TS `AccountMenu`.
///
/// The order is fixed — the account, the account center, its connections, the service's
/// groups, switching, signing out — so every service's menu reads the same. `groups` is
/// markup, where TS takes `NavGroup` data: the Rust ports have no nav model.
#[component]
pub fn AccountMenu(
	account: AccountView,
	/// The sign-in that offers the account chooser; a standalone service has none.
	switch_href: Option<String>,
	groups: Option<Element>,
	on_sign_out: EventHandler<()>,
	profile: Option<AccountMenuProfile>,
	#[props(default)] labels: AccountMenuLabels,
	#[props(default)] default_open: bool,
	#[props(default)] class: String,
) -> Element {
	let mut open = use_signal(|| default_open);
	let first_tab = profile.as_ref().and_then(|p| p.tabs.first()).map(|t| t.id.clone()).unwrap_or_default();
	let tab = use_controllable(profile.as_ref().and_then(|p| p.tab.clone()), first_tab, profile.as_ref().and_then(|p| p.on_tab_change));
	use_context_provider(|| TabState(tab));
	let me = match account {
		AccountView::SignedOut { sign_in } => {
			return rsx! {
				DropdownMenu { open: open(), on_open_change: move |v| open.set(v),
					DropdownMenuTrigger { class: cn!(ACCOUNT_MENU_SIGN_IN, class),
						span { "data-slot": Slot::AccountMenuTrigger.as_str(), "data-state": "signed-out", class: ACCOUNT_MENU_FACE, {labels.sign_in.clone()} }
					}
					DropdownMenuContent { class: cn!(ACCOUNT_MENU_ALIGN_END, ACCOUNT_MENU_CONTENT),
						for offer in sign_in {
							{link(offer.href.clone(), sign_in_with(&labels, &offer), open)}
						}
					}
				}
			};
		}
		AccountView::SignedIn(me) => me,
	};
	let SignedIn { name, handle, manage, connections } = me;
	let letters = initials(name.as_deref(), &handle);
	let wide = profile.is_some();
	let tabs = profile.as_ref().map(|p| p.tabs.clone()).unwrap_or_default();
	let current = tab.get();
	let other = shown_tab(tabs.iter().map(|t| t.id.as_str()), &current).map(|i| tabs[i].content.clone());
	let rows: Vec<_> = connections.iter().map(|c| (c.provider.title(), connection_row(c, &labels))).collect();
	let body = match other {
		Some(content) => rsx! { {content} },
		None => rsx! {
			if let Some(profile) = &profile {
				{card(name.clone().unwrap_or_else(|| handle.clone()), profile.plan.clone(), letters.chars().take(1).collect(), profile.on_open_profile, open)}
				DropdownMenuSeparator {}
			} else {
				DropdownMenuLabel { class: ACCOUNT_MENU_WHO,
					if let Some(name) = &name {
						span { class: ACCOUNT_MENU_NAME, {name.clone()} }
					}
					span { class: ACCOUNT_MENU_HANDLE, {handle.clone()} }
				}
			}
			if let Some(href) = manage {
				{link(href, labels.manage.clone(), open)}
			}
			if !rows.is_empty() {
				DropdownMenuSeparator {}
				for (provider, row) in rows {
					div {
						"data-slot": Slot::AccountMenuConnection.as_str(),
						"data-state": row.state,
						class: cn!(row.tone.as_class(), ACCOUNT_MENU_CONNECTION),
						span { class: ACCOUNT_MENU_CONNECTION_PROVIDER, {provider} }
						span { class: ACCOUNT_MENU_CONNECTION_STATUS, {row.status} }
						if row.fix.is_some() || row.manage.is_some() {
							span { class: ACCOUNT_MENU_CONNECTION_ACTIONS,
								for (label, href) in row.fix.into_iter().chain(row.manage) {
									a {
										role: "menuitem",
										tabindex: "-1",
										href,
										class: ACCOUNT_MENU_CONNECTION_LINK,
										onclick: move |_| open.set(false),
										{label}
									}
								}
							}
						}
					}
				}
			}
			if let Some(groups) = groups {
				DropdownMenuSeparator {}
				{groups}
			}
			if let Some(profile) = &profile {
				{setting_rows(profile, open)}
			}
			DropdownMenuSeparator {}
			if let Some(href) = switch_href {
				{link(href, labels.switch_account.clone(), open)}
			}
			DropdownMenuItem { variant: if wide { MenuItemVariant::Destructive } else { MenuItemVariant::Neutral }, onclick: move |_| on_sign_out.call(()), {labels.sign_out.clone()} }
		},
	};
	rsx! {
		DropdownMenu { open: open(), on_open_change: move |v| open.set(v),
			DropdownMenuTrigger { class: cn!(ACCOUNT_MENU_TRIGGER, class), aria_label: labels.trigger.clone(),
				span { "data-slot": Slot::AccountMenuTrigger.as_str(), "data-state": "signed-in", class: ACCOUNT_MENU_FACE,
					Avatar {
						AvatarFallback { class: ACCOUNT_MENU_INITIALS, {letters.clone()} }
					}
				}
			}
			DropdownMenuContent { class: cn!(ACCOUNT_MENU_ALIGN_END, if wide { ACCOUNT_MENU_CONTENT_PROFILE } else { ACCOUNT_MENU_CONTENT }),
				if !tabs.is_empty() {
					ProfileTabs { tabs: tabs.iter().map(|t| (t.id.clone(), t.label.clone())).collect::<Vec<_>>(), label: labels.tabs.clone() }
				}
				{body}
			}
		}
	}
}

/// A full page load from the menu, as the TS `DropdownMenuItem asChild` over an `<a>`.
fn link(href: String, label: String, mut open: Signal<bool>) -> Element {
	rsx! {
		a {
			role: "menuitem",
			tabindex: "-1",
			href,
			class: DROPDOWN_MENU_ITEM,
			"data-slot": Slot::DropdownMenuItem.as_str(),
			"data-variant": MenuItemVariant::Neutral.as_ref(),
			onclick: move |_| open.set(false),
			{label}
		}
	}
}

fn card(name: String, plan: Option<String>, initial: String, on_open: Option<EventHandler<()>>, mut open: Signal<bool>) -> Element {
	let content = rsx! {
		Avatar { class: ACCOUNT_MENU_CARD_AVATAR,
			AvatarFallback { class: ACCOUNT_MENU_CARD_INITIAL, {initial} }
		}
		span { class: ACCOUNT_MENU_CARD_TEXT,
			span { class: ACCOUNT_MENU_CARD_NAME, {name} }
			if let Some(plan) = plan {
				span { class: ACCOUNT_MENU_CARD_PLAN, {plan} }
			}
		}
		if on_open.is_some() {
			svg {
				class: ACCOUNT_MENU_CARD_CHEVRON,
				view_box: "0 0 24 24",
				fill: "none",
				stroke: "currentColor",
				stroke_width: "1.75",
				stroke_linecap: "round",
				stroke_linejoin: "round",
				"aria-hidden": "true",
				{icon_shapes(Icon::ChevronRight)}
			}
		}
	};
	match on_open {
		None => rsx! {
			div { "data-slot": Slot::AccountMenuCard.as_str(), class: ACCOUNT_MENU_CARD, {content} }
		},
		// A menu item, so a dialog it opens is not left under the menu.
		Some(on_open) => rsx! {
			div {
				role: "menuitem",
				tabindex: "-1",
				"data-slot": Slot::AccountMenuCard.as_str(),
				"data-variant": MenuItemVariant::Neutral.as_ref(),
				class: cn!(DROPDOWN_MENU_ITEM, ACCOUNT_MENU_CARD_ITEM),
				onclick: move |_| {
					on_open.call(());
					open.set(false);
				},
				{content}
			}
		},
	}
}

fn setting_rows(profile: &AccountMenuProfile, mut open: Signal<bool>) -> Element {
	let AccountMenuProfile {
		language, dark_theme, color_theme, ..
	} = profile.clone();
	if language.is_none() && dark_theme.is_none() && color_theme.is_none() {
		return rsx! {};
	}
	rsx! {
		DropdownMenuSeparator {}
		if let Some(language) = language {
			DropdownMenuItem {
				onclick: move |_| {
					if let Some(on_select) = language.on_select {
						on_select.call(());
					}
				},
				{language.icon}
				span { class: ACCOUNT_MENU_ROW_LABEL, {language.label} }
				Badge { {language.value} }
			}
		}
		if let Some(dark) = dark_theme {
			div {
				role: "menuitemcheckbox",
				tabindex: "-1",
				"data-slot": Slot::DropdownMenuItem.as_str(),
				"data-variant": MenuItemVariant::Neutral.as_ref(),
				"aria-checked": if dark.checked { "true" } else { "false" },
				class: DROPDOWN_MENU_ITEM,
				onclick: move |_| {
					dark.on_checked_change.call(!dark.checked);
					open.set(false);
				},
				{dark.icon}
				span { class: ACCOUNT_MENU_ROW_LABEL, {dark.label} }
				// The row is the control: the switch stays out of the tab order and the tree.
				span { "inert": "true", class: "contents",
					Switch { checked: dark.checked, class: ACCOUNT_MENU_ROW_SWITCH }
				}
			}
		}
		if let Some(color) = color_theme {
			DropdownMenuSub {
				DropdownMenuSubTrigger {
					{color.icon}
					span { class: ACCOUNT_MENU_ROW_LABEL, {color.label} }
					if let Some((_, current)) = color.options.iter().find(|(id, _)| *id == color.value) {
						span { class: ACCOUNT_MENU_ROW_VALUE, {current.clone()} }
					}
				}
				DropdownMenuSubContent {
					DropdownMenuRadioGroup { value: color.value.clone(), on_value_change: color.on_value_change,
						for (id, label) in color.options {
							DropdownMenuRadioItem { value: id, {label} }
						}
					}
				}
			}
		}
	}
}

/// `menuitemradio`s in a group, not a tablist: a menu holds only items, and this way its own
/// arrow keys reach them. Left and Right stay in the row; picking one keeps the menu open.
#[component]
fn ProfileTabs(tabs: Vec<(String, String)>, label: String) -> Element {
	let roving = use_roving_focus(RovingOrientation::Horizontal);
	use_context_provider(|| roving);
	rsx! {
		div { role: "group", "aria-label": label, "data-slot": Slot::AccountMenuTabs.as_str(), class: ACCOUNT_MENU_TABS,
			for (id, label) in tabs {
				ProfileTab { key: "{id}", id, label }
			}
		}
	}
}

#[component]
fn ProfileTab(id: String, label: String) -> Element {
	let TabState(tab) = use_context();
	let roving: RovingFocus = use_context();
	let item = use_roving_item(roving, id.clone());
	let selected = tab.get() == id;
	let click = id.clone();
	rsx! {
		button {
			r#type: "button",
			role: "menuitemradio",
			"aria-checked": if selected { "true" } else { "false" },
			tabindex: "-1",
			class: cn!(ACCOUNT_MENU_TAB, if selected { ACCOUNT_MENU_TAB_SELECTED } else { ACCOUNT_MENU_TAB_UNSELECTED }),
			onmounted: move |e: MountedEvent| roving.attach(item, e.data()),
			onclick: move |_| tab.set(click.clone()),
			onkeydown: move |e: KeyboardEvent| {
				if !matches!(e.key(), Key::ArrowLeft | Key::ArrowRight) {
					return;
				}
				if let Some(next) = roving.next(&e, &id) {
					e.prevent_default();
					e.stop_propagation();
					roving.focus(&next);
					tab.set(next);
				}
			},
			{label}
		}
	}
}

#[derive(Clone, Copy)]
struct TabState(Controllable<String>);
