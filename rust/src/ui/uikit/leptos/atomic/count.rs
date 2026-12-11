use leptos::prelude::*;

use crate::{
	cn,
	ui::uikit::leptos::{COUNT, COUNT_CORNER, COUNT_INLINE, COUNT_MAX, Slot, Tone},
};

/// How many an owner holds: a nav row's unread, a tab's, a section's rows. Draws
/// nothing for `0`.
///
/// The figure is `aria-hidden` and the spoken count rides in an `sr-only` span:
/// text, unlike an `aria-label` on a span, joins the name of the link around it
/// ("Notifications, 150 new").
#[component]
pub fn Count(
	#[prop(into)] count: Signal<usize>,
	#[prop(default = COUNT_MAX)] max: usize,
	/// The spoken text, given the real count, which the cap throws away. Without one, the count.
	#[prop(optional)]
	label: Option<Callback<usize, String>>,
	#[prop(optional)] tone: Tone,
	/// On a glyph's corner (its parent `relative`).
	#[prop(optional)]
	corner: bool,
	#[prop(optional, into)] class: String,
) -> impl IntoView {
	let cls = cn!(COUNT, tone.as_class(), if corner { COUNT_CORNER } else { COUNT_INLINE }, class);
	move || {
		let n = count.get();
		(n > 0).then(|| {
			let shown = if n > max { format!("{max}+") } else { n.to_string() };
			let spoken = label.map_or_else(|| n.to_string(), |say| say.run(n));
			view! {
				<span class=cls.clone() data-slot=Slot::Count.as_str()>
					<span aria-hidden="true">{shown}</span>
					<span class="sr-only">{spoken}</span>
				</span>
			}
		})
	}
}
