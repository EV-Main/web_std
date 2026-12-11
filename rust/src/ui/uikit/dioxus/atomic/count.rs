use dioxus::prelude::*;

use crate::{
	cn,
	ui::uikit::dioxus::{COUNT, COUNT_CORNER, COUNT_INLINE, COUNT_MAX, Slot, Tone},
};

/// How many an owner holds: a nav row's unread, a tab's, a section's rows. Draws
/// nothing for `0`.
///
/// The figure is `aria-hidden` and the spoken count rides in an `sr-only` span:
/// text, unlike an `aria-label` on a span, joins the name of the link around it
/// ("Notifications, 150 new").
#[component]
pub fn Count(
	count: usize,
	#[props(default = COUNT_MAX)] max: usize,
	/// The spoken text, given the real count, which the cap throws away. Without one, the count.
	label: Option<Callback<usize, String>>,
	#[props(default)] tone: Tone,
	/// On a glyph's corner (its parent `relative`).
	#[props(default)]
	corner: bool,
	#[props(default)] class: String,
) -> Element {
	if count == 0 {
		return rsx! {};
	}
	let cls = cn!(COUNT, tone.as_class(), if corner { COUNT_CORNER } else { COUNT_INLINE }, class);
	let shown = if count > max { format!("{max}+") } else { count.to_string() };
	let spoken = label.map_or_else(|| count.to_string(), |say| say.call(count));
	rsx! {
		span { class: cls, "data-slot": Slot::Count.as_str(),
			span { "aria-hidden": "true", {shown} }
			span { class: "sr-only", {spoken} }
		}
	}
}
