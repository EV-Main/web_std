pub const FIND_CONTENT: &str = "top-[12vh] max-w-[calc(100%-2rem)] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-180";

pub const FIND: &str = "flex max-h-[70vh] flex-col";

pub const FIND_BAR: &str = "flex h-(--control-h-xl) shrink-0 items-center gap-2 border-b border-border px-3";

pub const FIND_BAR_GLYPH: &str = "size-4 shrink-0 text-ink-soft";

pub const FIND_INPUT: &str = "h-full min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-ink-soft";

pub const FIND_LIST: &str = "min-h-0 flex-1 overflow-y-auto px-1.5 pb-1.5";

/// Fused over `COMMAND_ITEM`.
pub const FIND_ROW: &str = "min-h-(--control-h-md) gap-2.5 py-1 text-body";

pub const FIND_ROW_IDLE: &str = "text-ink-mid";

pub const FIND_ROW_RUNNABLE: &str = "cursor-pointer";

pub const FIND_ROW_GLYPH: &str = "flex size-4 shrink-0 items-center justify-center text-ink-soft [&_svg]:size-4";

pub const FIND_ROW_TEXT: &str = "flex min-w-0 flex-1 flex-col";

pub const FIND_ROW_SUBTITLE: &str = "truncate text-caption text-ink-soft";

/// Fused over the muted `SECTION_LABEL`.
pub const FIND_HEADING: &str = "flex w-full items-center gap-1.5 px-2 pt-1.5 pb-1 text-left";

pub const FIND_COUNT: &str = "text-ink-faint tabular-nums";

pub const FIND_FOLD: &str = "ml-auto size-3.5";

pub const FIND_BAND: &str = "border-b border-border-subtle pt-1.5 pb-1.5";

pub const FIND_SECTIONS: &str = "pt-1.5";

/// The empty search: its sections side by side.
pub const FIND_DIRECTORY: &str = "gap-1.5 sm:columns-2";

pub const FIND_SECTION: &str = "mb-1.5 break-inside-avoid rounded-panel border border-border-subtle p-1";

pub const FIND_MORE: &str = "flex w-full items-center gap-1 rounded-row px-2 py-1 text-left text-caption text-ink-soft hover:bg-hover hover:text-ink";

pub const FIND_EMPTY: &str = "px-2 py-6 text-center text-body-s text-ink-soft";

pub const FIND_FOOTER: &str = "flex shrink-0 items-center gap-3 border-t border-border-subtle px-2 py-1 text-caption text-ink-soft";

pub const FIND_HINT: &str = "inline-flex items-center gap-1.5";

/// The ↵ hint, saying why the row can't run.
pub const FIND_HINT_WARN: &str = "text-accent-warn";

/// A control (spec/roles.md): the slot a search is typed into, though the typing happens in the dialog it opens.
pub const FIND_FIELD: &str = "flex h-(--control-h-sm) w-55 items-center gap-2 rounded-control border border-input bg-transparent pl-2.5 pr-1.5 text-left text-body text-ink-soft shadow-xs outline-none hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring";

/// `min-w-0` with `truncate`: a long placeholder ends in an ellipsis and the keycaps stay visible.
pub const FIND_FIELD_PLACEHOLDER: &str = "min-w-0 flex-1 truncate";

/// `Find`'s own strings. English by default; a caller translates by overriding fields.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(serde::Serialize), serde(rename_all = "camelCase"))]
pub struct FindLabels {
	/// The dialog's name, and its key's label.
	pub title: String,
	pub placeholder: String,
	/// The section of the keys bound under no scope.
	pub actions: String,
	/// A key's verb.
	pub run: String,
	pub recent: String,
	/// A recent search's verb.
	pub again: String,
	pub empty: String,
	/// A section's foot when it shows only some of its rows, before their count.
	pub all: String,
	pub r#move: String,
	/// Tab, between the best matches and the sections.
	pub jump: String,
	pub close: String,
}
impl Default for FindLabels {
	fn default() -> Self {
		Self {
			title: "Search".to_owned(),
			placeholder: "Search everything".to_owned(),
			actions: "Actions".to_owned(),
			run: "Run".to_owned(),
			recent: "Recent".to_owned(),
			again: "Search again".to_owned(),
			empty: "Nothing matches".to_owned(),
			all: "All".to_owned(),
			r#move: "Move".to_owned(),
			jump: "Jump".to_owned(),
			close: "Close".to_owned(),
		}
	}
}
