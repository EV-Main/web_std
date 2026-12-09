use ev_lib_classes::Icon;
use leptos::{context::Provider, prelude::*};

use crate::{
	cn,
	kernel::accounts::{AccountView, SignedIn},
	ui::uikit::{
		core::{connection_row, initials, shown_tab, sign_in_with},
		leptos::{
			ACCOUNT_MENU_ALIGN_END, ACCOUNT_MENU_CARD, ACCOUNT_MENU_CARD_AVATAR, ACCOUNT_MENU_CARD_CHEVRON, ACCOUNT_MENU_CARD_INITIAL, ACCOUNT_MENU_CARD_ITEM, ACCOUNT_MENU_CARD_NAME,
			ACCOUNT_MENU_CARD_PLAN, ACCOUNT_MENU_CARD_TEXT, ACCOUNT_MENU_CONNECTION, ACCOUNT_MENU_CONNECTION_ACTIONS, ACCOUNT_MENU_CONNECTION_LINK, ACCOUNT_MENU_CONNECTION_PROVIDER,
			ACCOUNT_MENU_CONNECTION_STATUS, ACCOUNT_MENU_CONTENT, ACCOUNT_MENU_CONTENT_PROFILE, ACCOUNT_MENU_FACE, ACCOUNT_MENU_HANDLE, ACCOUNT_MENU_INITIALS, ACCOUNT_MENU_NAME,
			ACCOUNT_MENU_ROW_LABEL, ACCOUNT_MENU_ROW_SWITCH, ACCOUNT_MENU_ROW_VALUE, ACCOUNT_MENU_SIGN_IN, ACCOUNT_MENU_TAB, ACCOUNT_MENU_TAB_SELECTED, ACCOUNT_MENU_TAB_UNSELECTED,
			ACCOUNT_MENU_TABS, ACCOUNT_MENU_TRIGGER, ACCOUNT_MENU_WHO, AccountMenuLabels, Avatar, AvatarFallback, Badge, DROPDOWN_MENU_ITEM, DropdownMenu, DropdownMenuContent,
			DropdownMenuItem, DropdownMenuLabel, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSeparator, DropdownMenuSub, DropdownMenuSubContent, DropdownMenuSubTrigger,
			DropdownMenuTrigger, MenuItemVariant, Slot, Switch,
			icon_button::Glyph,
			primitives::{Controllable, RovingFocus, RovingOrientation, icon_shapes, use_controllable, use_roving_focus, use_roving_item},
		},
	},
};

/// The wide form of an [`AccountMenu`]: tabs, a profile card, language and theme rows. Mirrors
/// the TS `AccountMenuProfile`; each row carries its own glyph where TS takes an `icons` map.
#[derive(Clone, Default)]
pub struct AccountMenuProfile {
	/// Under the name on the card, e.g. "Free".
	pub plan: Option<String>,
	/// Makes the card a menu item that runs this and closes the menu.
	pub on_open_profile: Option<Callback<()>>,
	pub tabs: Vec<AccountMenuTab>,
	/// The current tab's id, controlled.
	pub tab: MaybeProp<String>,
	pub on_tab_change: Option<Callback<String>>,
	pub language: Option<AccountMenuLanguage>,
	pub dark_theme: Option<AccountMenuDarkTheme>,
	pub color_theme: Option<AccountMenuColorTheme>,
}

#[derive(Clone)]
pub struct AccountMenuTab {
	pub id: String,
	pub label: String,
	/// Shown instead of the menu body while current; the first tab is the menu itself.
	pub content: Option<ViewFn>,
}

/// A row with its value in a badge ("EN"); picking it runs `on_select`.
#[derive(Clone)]
pub struct AccountMenuLanguage {
	pub label: String,
	pub value: Signal<String>,
	pub on_select: Option<Callback<()>>,
	pub icon: Option<ViewFn>,
}

/// A row with a switch; the menu closes after a toggle.
#[derive(Clone)]
pub struct AccountMenuDarkTheme {
	pub label: String,
	pub checked: Signal<bool>,
	pub on_checked_change: Callback<bool>,
	pub icon: Option<ViewFn>,
}

/// A submenu of radio options, `(id, label)`; the current one's label shows on the row.
#[derive(Clone)]
pub struct AccountMenuColorTheme {
	pub label: String,
	pub value: Signal<String>,
	pub options: Vec<(String, String)>,
	pub on_value_change: Callback<String>,
	pub icon: Option<ViewFn>,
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
	#[prop(optional, into)]
	switch_href: Option<String>,
	#[prop(optional, into)] groups: Option<ViewFn>,
	on_sign_out: Callback<()>,
	#[prop(optional)] profile: Option<AccountMenuProfile>,
	#[prop(optional)] labels: AccountMenuLabels,
	#[prop(optional)] default_open: bool,
	#[prop(optional, into)] class: String,
) -> impl IntoView {
	let open = RwSignal::new(default_open);
	let on_open_change = Callback::new(move |v| open.set(v));
	let first_tab = profile.as_ref().and_then(|p| p.tabs.first()).map(|t| t.id.clone()).unwrap_or_default();
	let tab = use_controllable(profile.as_ref().map(|p| p.tab).unwrap_or_default(), first_tab, profile.as_ref().and_then(|p| p.on_tab_change));
	let me = match account {
		AccountView::SignedOut { sign_in } => {
			let offers = StoredValue::new(sign_in.into_iter().map(|o| (o.href.clone(), sign_in_with(&labels, &o))).collect::<Vec<_>>());
			return view! {
				<DropdownMenu open=open on_open_change=on_open_change>
					<DropdownMenuTrigger class=cn!(ACCOUNT_MENU_SIGN_IN, class)>
						<span
							data-slot=Slot::AccountMenuTrigger.as_str()
							data-state="signed-out"
							class=ACCOUNT_MENU_FACE
						>
							{labels.sign_in}
						</span>
					</DropdownMenuTrigger>
					<DropdownMenuContent class=cn!(
						ACCOUNT_MENU_ALIGN_END, ACCOUNT_MENU_CONTENT
					)>
						{move || {
							offers
								.get_value()
								.into_iter()
								.map(|(href, label)| link(href, label, open))
								.collect_view()
						}}
					</DropdownMenuContent>
				</DropdownMenu>
			}
			.into_any();
		}
		AccountView::SignedIn(me) => me,
	};
	let letters = initials(me.name.as_deref(), &me.handle);
	let wide = profile.is_some();
	let tab_heads: Vec<(String, String)> = profile.iter().flat_map(|p| &p.tabs).map(|t| (t.id.clone(), t.label.clone())).collect();
	let content_class = cn!(ACCOUNT_MENU_ALIGN_END, if wide { ACCOUNT_MENU_CONTENT_PROFILE } else { ACCOUNT_MENU_CONTENT });
	let trigger_label = labels.trigger.clone();
	let tabs_label = labels.tabs.clone();
	let state = StoredValue::new((me, profile, labels, switch_href, groups, letters.clone()));
	let body = move || {
		let (me, profile, labels, switch_href, groups, letters) = state.get_value();
		let tabs = profile.iter().flat_map(|p| p.tabs.clone()).collect::<Vec<_>>();
		if let Some(i) = shown_tab(tabs.iter().map(|t| t.id.as_str()), &tab.get()) {
			return tabs[i].content.as_ref().map(ViewFn::run).into_any();
		}
		let SignedIn { name, handle, manage, connections } = me;
		let who = match &profile {
			Some(profile) => view! {
				{card(
					name.clone().unwrap_or_else(|| handle.clone()),
					profile.plan.clone(),
					letters.chars().take(1).collect(),
					profile.on_open_profile,
					open,
				)}
				<DropdownMenuSeparator />
			}
			.into_any(),
			None => view! {
				<DropdownMenuLabel class=ACCOUNT_MENU_WHO>
					{name.clone().map(|name| view! { <span class=ACCOUNT_MENU_NAME>{name}</span> })}
					<span class=ACCOUNT_MENU_HANDLE>{handle.clone()}</span>
				</DropdownMenuLabel>
			}
			.into_any(),
		};
		let rows = (!connections.is_empty()).then(|| {
			let rows = connections
				.iter()
				.map(|c| {
					let row = connection_row(c, &labels);
					let links = (row.fix.is_some() || row.manage.is_some()).then(|| {
						view! {
							<span class=ACCOUNT_MENU_CONNECTION_ACTIONS>
								{row
									.fix
									.into_iter()
									.chain(row.manage)
									.map(|(label, href)| {
										view! {
											<a
												role="menuitem"
												tabindex="-1"
												href=href
												class=ACCOUNT_MENU_CONNECTION_LINK
												on:click=move |_| open.set(false)
											>
												{label}
											</a>
										}
									})
									.collect_view()}
							</span>
						}
					});
					view! {
						<div
							data-slot=Slot::AccountMenuConnection.as_str()
							data-state=row.state
							class=cn!(row.tone.as_class(), ACCOUNT_MENU_CONNECTION)
						>
							<span class=ACCOUNT_MENU_CONNECTION_PROVIDER>{c.provider.title()}</span>
							<span class=ACCOUNT_MENU_CONNECTION_STATUS>{row.status}</span>
							{links}
						</div>
					}
				})
				.collect_view();
			view! {
				<DropdownMenuSeparator />
				{rows}
			}
		});
		let variant = if wide { MenuItemVariant::Destructive } else { MenuItemVariant::Neutral };
		view! {
			{who}
			{manage.map(|href| link(href, labels.manage.clone(), open))}
			{rows}
			{groups
				.map(|groups| {
					view! {
						<DropdownMenuSeparator />
						{groups.run()}
					}
				})}
			{profile.map(|profile| setting_rows(profile, open))}
			<DropdownMenuSeparator />
			{switch_href.map(|href| link(href, labels.switch_account.clone(), open))}
			<DropdownMenuItem variant=variant on_click=Callback::new(move |_| on_sign_out.run(()))>
				{labels.sign_out.clone()}
			</DropdownMenuItem>
		}
		.into_any()
	};
	view! {
		<DropdownMenu open=open on_open_change=on_open_change>
			<DropdownMenuTrigger class=cn!(ACCOUNT_MENU_TRIGGER, class) aria_label=trigger_label>
				<span
					data-slot=Slot::AccountMenuTrigger.as_str()
					data-state="signed-in"
					class=ACCOUNT_MENU_FACE
				>
					<Avatar>
						<AvatarFallback class=ACCOUNT_MENU_INITIALS>{letters}</AvatarFallback>
					</Avatar>
				</span>
			</DropdownMenuTrigger>
			<DropdownMenuContent class=content_class>
				{(!tab_heads.is_empty())
					.then(|| {
						view! { <ProfileTabs tabs=tab_heads.clone() label=tabs_label.clone() tab=tab /> }
					})} {body}
			</DropdownMenuContent>
		</DropdownMenu>
	}
	.into_any()
}

/// A full page load from the menu, as the TS `DropdownMenuItem asChild` over an `<a>`.
fn link(href: String, label: String, open: RwSignal<bool>) -> impl IntoView {
	view! {
		<a
			role="menuitem"
			tabindex="-1"
			href=href
			class=DROPDOWN_MENU_ITEM
			data-slot=Slot::DropdownMenuItem.as_str()
			data-variant=MenuItemVariant::Neutral.as_ref().to_owned()
			on:click=move |_| open.set(false)
		>
			{label}
		</a>
	}
}

fn card(name: String, plan: Option<String>, initial: String, on_open: Option<Callback<()>>, open: RwSignal<bool>) -> AnyView {
	let content = view! {
		<Avatar class=ACCOUNT_MENU_CARD_AVATAR>
			<AvatarFallback class=ACCOUNT_MENU_CARD_INITIAL>{initial}</AvatarFallback>
		</Avatar>
		<span class=ACCOUNT_MENU_CARD_TEXT>
			<span class=ACCOUNT_MENU_CARD_NAME>{name}</span>
			{plan.map(|plan| view! { <span class=ACCOUNT_MENU_CARD_PLAN>{plan}</span> })}
		</span>
		{on_open
			.is_some()
			.then(|| {
				view! { <Glyph class=ACCOUNT_MENU_CARD_CHEVRON>{icon_shapes(Icon::ChevronRight)}</Glyph> }
			})}
	};
	match on_open {
		None => view! {
			<div data-slot=Slot::AccountMenuCard.as_str() class=ACCOUNT_MENU_CARD>
				{content}
			</div>
		}
		.into_any(),
		// A menu item, so a dialog it opens is not left under the menu.
		Some(on_open) => view! {
			<div
				role="menuitem"
				tabindex="-1"
				data-slot=Slot::AccountMenuCard.as_str()
				data-variant=MenuItemVariant::Neutral.as_ref().to_owned()
				class=cn!(DROPDOWN_MENU_ITEM, ACCOUNT_MENU_CARD_ITEM)
				on:click=move |_| {
					on_open.run(());
					open.set(false);
				}
			>
				{content}
			</div>
		}
		.into_any(),
	}
}

fn setting_rows(profile: AccountMenuProfile, open: RwSignal<bool>) -> Option<impl IntoView> {
	let AccountMenuProfile {
		language, dark_theme, color_theme, ..
	} = profile;
	if language.is_none() && dark_theme.is_none() && color_theme.is_none() {
		return None;
	}
	let language = language.map(|language| {
		let on_select = language.on_select;
		view! {
			<DropdownMenuItem on_click=Callback::new(move |_| {
				if let Some(on_select) = on_select {
					on_select.run(());
				}
			})>
				{language.icon.map(|i| i.run())} <span class=ACCOUNT_MENU_ROW_LABEL>{language.label}</span>
				<Badge>{move || language.value.get()}</Badge>
			</DropdownMenuItem>
		}
	});
	let dark = dark_theme.map(|dark| {
		let checked = dark.checked;
		let change = dark.on_checked_change;
		view! {
			<div
				role="menuitemcheckbox"
				tabindex="-1"
				data-slot=Slot::DropdownMenuItem.as_str()
				data-variant=MenuItemVariant::Neutral.as_ref().to_owned()
				aria-checked=move || checked.get().to_string()
				class=DROPDOWN_MENU_ITEM
				on:click=move |_| {
					change.run(!checked.get_untracked());
					open.set(false);
				}
			>
				{dark.icon.map(|i| i.run())}
				<span class=ACCOUNT_MENU_ROW_LABEL>{dark.label}</span>
				// The row is the control: the switch stays out of the tab order and the tree.
				<span inert=true class="contents">
					<Switch checked=checked class=ACCOUNT_MENU_ROW_SWITCH />
				</span>
			</div>
		}
	});
	let color = color_theme.map(|color| {
		let value = color.value;
		let options = StoredValue::new(color.options);
		let current = move || options.with_value(|o| o.iter().find(|(id, _)| *id == value.get()).map(|(_, label)| label.clone()));
		view! {
			<DropdownMenuSub>
				<DropdownMenuSubTrigger>
					{color.icon.map(|i| i.run())} <span class=ACCOUNT_MENU_ROW_LABEL>{color.label}</span>
					{move || {
						current().map(|label| view! { <span class=ACCOUNT_MENU_ROW_VALUE>{label}</span> })
					}}
				</DropdownMenuSubTrigger>
				<DropdownMenuSubContent>
					<DropdownMenuRadioGroup value=value on_value_change=color.on_value_change>
						{options
							.get_value()
							.into_iter()
							.map(|(id, label)| {
								view! { <DropdownMenuRadioItem value=id>{label}</DropdownMenuRadioItem> }
							})
							.collect_view()}
					</DropdownMenuRadioGroup>
				</DropdownMenuSubContent>
			</DropdownMenuSub>
		}
	});
	Some(view! {
		<DropdownMenuSeparator />
		{language}
		{dark}
		{color}
	})
}

/// `menuitemradio`s in a group, not a tablist: a menu holds only items, and this way its own
/// arrow keys reach them. Left and Right stay in the row; picking one keeps the menu open.
#[component]
fn ProfileTabs(tabs: Vec<(String, String)>, label: String, tab: Controllable<String>) -> impl IntoView {
	let roving = use_roving_focus(RovingOrientation::Horizontal);
	view! {
		<div
			role="group"
			aria-label=label
			data-slot=Slot::AccountMenuTabs.as_str()
			class=ACCOUNT_MENU_TABS
		>
			<Provider value=TabState(
				tab,
				roving,
			)>
				{tabs
					.into_iter()
					.map(|(id, label)| view! { <ProfileTab id=id label=label /> })
					.collect_view()}
			</Provider>
		</div>
	}
}

#[component]
fn ProfileTab(id: String, label: String) -> impl IntoView {
	let TabState(tab, roving) = expect_context();
	let node = NodeRef::<leptos::html::Button>::new();
	use_roving_item(roving, Signal::stored(id.clone()), node);
	let key = StoredValue::new(id);
	let selected = Memo::new(move |_| key.with_value(|k| tab.get() == *k));
	view! {
		<button
			type="button"
			role="menuitemradio"
			aria-checked=move || selected.get().to_string()
			tabindex="-1"
			class=move || {
				cn!(
					ACCOUNT_MENU_TAB, if selected.get() { ACCOUNT_MENU_TAB_SELECTED } else { ACCOUNT_MENU_TAB_UNSELECTED }
				)
			}
			node_ref=node
			on:click=move |_| tab.set(key.get_value())
			on:keydown=move |e| {
				if !matches!(e.key().as_str(), "ArrowLeft" | "ArrowRight") {
					return;
				}
				if let Some(next) = roving.next(&e, &key.get_value()) {
					e.prevent_default();
					e.stop_propagation();
					roving.focus(&next);
					tab.set(next);
				}
			}
		>
			{label}
		</button>
	}
}

#[derive(Clone, Copy)]
struct TabState(Controllable<String>, RovingFocus);
