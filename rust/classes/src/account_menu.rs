/// The avatar's frame: the trigger's ring sits on the circle.
pub const ACCOUNT_MENU_TRIGGER: &str = "rounded-full outline-none focus-visible:ring-2 focus-visible:ring-ring";

/// Signed out, the trigger is a sign-in, not a face.
pub const ACCOUNT_MENU_SIGN_IN: &str = "inline-flex h-(--control-h-sm) items-center rounded-control border border-border px-3 text-body font-medium text-ink outline-none hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring";

/// The slot's wrapper inside the trigger, out of the layout.
pub const ACCOUNT_MENU_FACE: &str = "contents";

pub const ACCOUNT_MENU_INITIALS: &str = "text-xs font-medium text-ink";

pub const ACCOUNT_MENU_CONTENT: &str = "w-64";

pub const ACCOUNT_MENU_CONTENT_PROFILE: &str = "w-75";

/// The Rust ports' inline content hangs from the trigger's end; TS aligns through `align`.
pub const ACCOUNT_MENU_ALIGN_END: &str = "left-auto right-0";

pub const ACCOUNT_MENU_WHO: &str = "flex flex-col";

pub const ACCOUNT_MENU_NAME: &str = "truncate text-ink";

pub const ACCOUNT_MENU_HANDLE: &str = "truncate font-normal text-ink-soft";

/// A TS \`NavGroup\`'s label; the Rust ports take their groups as markup.
pub const ACCOUNT_MENU_GROUP_LABEL: &str = "text-xs text-ink-soft";

pub const ACCOUNT_MENU_TABS: &str = "flex border-b border-border-subtle";

pub const ACCOUNT_MENU_TAB: &str = "-mb-px h-(--control-h-sm) flex-1 border-b px-3 text-body font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring";

pub const ACCOUNT_MENU_TAB_SELECTED: &str = "border-primary text-ink";

pub const ACCOUNT_MENU_TAB_UNSELECTED: &str = "border-transparent text-ink-mid hover:text-ink";

pub const ACCOUNT_MENU_CARD: &str = "flex w-full items-center gap-2.5 p-2";

/// The card as a menu item, over the item's own row height and inset.
pub const ACCOUNT_MENU_CARD_ITEM: &str = "h-auto gap-2.5 p-2";

pub const ACCOUNT_MENU_CARD_AVATAR: &str = "size-14 shrink-0 rounded-full";

pub const ACCOUNT_MENU_CARD_INITIAL: &str = "font-serif text-h2 font-light text-ink";

pub const ACCOUNT_MENU_CARD_TEXT: &str = "flex min-w-0 flex-1 flex-col gap-0.5";

pub const ACCOUNT_MENU_CARD_NAME: &str = "truncate text-body font-medium text-ink";

pub const ACCOUNT_MENU_CARD_PLAN: &str = "text-caption text-ink-soft";

pub const ACCOUNT_MENU_CARD_CHEVRON: &str = "size-4 text-ink-soft";

pub const ACCOUNT_MENU_ROW_LABEL: &str = "flex-1";

pub const ACCOUNT_MENU_ROW_VALUE: &str = "text-body-s text-ink-soft";

/// Presentational: the row is the control.
pub const ACCOUNT_MENU_ROW_SWITCH: &str = "pointer-events-none";

/// Wears its state's [`Tone`](crate::Tone) on the status line.
pub const ACCOUNT_MENU_CONNECTION: &str = "flex flex-col gap-0.5 px-2 py-1.5 text-sm";

pub const ACCOUNT_MENU_CONNECTION_PROVIDER: &str = "font-medium text-ink";

pub const ACCOUNT_MENU_CONNECTION_STATUS: &str = "truncate text-caption text-(color:--tone-ink)";

pub const ACCOUNT_MENU_CONNECTION_ACTIONS: &str = "flex gap-3 pt-0.5";

pub const ACCOUNT_MENU_CONNECTION_LINK: &str =
	"rounded-row text-caption font-medium text-primary-ink outline-none hover:underline focus:underline focus-visible:ring-2 focus-visible:ring-ring";

/// The `AccountMenu`'s own strings. English by default; a caller translates by overriding fields.
/// `{provider}` and `{login}` are filled in where a line names them.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(serde::Serialize), serde(rename_all = "camelCase"))]
pub struct AccountMenuLabels {
	/// `aria-label` of the signed-in trigger.
	pub trigger: String,
	/// The signed-out trigger.
	pub sign_in: String,
	/// An offer's entry.
	pub sign_in_with: String,
	pub manage: String,
	pub switch_account: String,
	pub sign_out: String,
	/// Names the profile tab row for assistive tech.
	pub tabs: String,
	/// An active connection whose provider names no login.
	pub connected: String,
	pub connected_as: String,
	/// A connection that signs them in and grants nothing.
	pub linked: String,
	pub revoked: String,
	pub expired: String,
	/// The fix of a linked connection.
	pub connect: String,
	/// The fix of a broken one.
	pub reconnect: String,
	/// A connection's page on its provider.
	pub manage_connection: String,
}
impl Default for AccountMenuLabels {
	fn default() -> Self {
		Self {
			trigger: "Account".to_owned(),
			sign_in: "Sign in".to_owned(),
			sign_in_with: "Sign in with {provider}".to_owned(),
			manage: "Manage account".to_owned(),
			switch_account: "Switch account".to_owned(),
			sign_out: "Sign out".to_owned(),
			tabs: "Sections".to_owned(),
			connected: "Connected".to_owned(),
			connected_as: "Connected as @{login}".to_owned(),
			linked: "Signs you in; grants no access".to_owned(),
			revoked: "Access was revoked".to_owned(),
			expired: "Access expired".to_owned(),
			connect: "Grant access".to_owned(),
			reconnect: "Reconnect".to_owned(),
			manage_connection: "Manage on {provider}".to_owned(),
		}
	}
}
