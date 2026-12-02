use leptos::prelude::*;

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
use crate::ui::uikit::host::Leaf;
use crate::ui::{
	keymap::{Binding, Hint, Trigger},
	uikit::leptos::{KeyHelp, KeyHelpLabels, KeyHint},
};

/// `binding` is in the page's keymap while `enabled`, and goes with the calling owner. It is built as
/// `enabled` turns on: a leaf reads what it acts on as it runs.
#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub fn use_binding(binding: impl Fn() -> Binding<Leaf> + 'static, enabled: impl Into<Signal<bool>>) {
	use crate::ui::uikit::host::bind;

	let enabled = enabled.into();
	// Dropping the binding unbinds it, so it goes with this owner.
	let bound = StoredValue::new_local(None);
	Effect::new(move |_| {
		if !enabled.get() {
			bound.set_value(None);
		} else if bound.with_value(Option::is_none) {
			bound.set_value(Some(bind(binding())));
		}
	});
}

/// See the `wasm` build of this hook: without a page there is nothing to bind in.
#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
pub fn use_binding<L>(binding: impl Fn() -> Binding<L> + 'static, enabled: impl Into<Signal<bool>>) {
	let _ = (binding, enabled.into());
}

/// The page's which-key hint for the scope a chord has opened, and every bound key as a dialog on
/// `help`. One a page.
#[component]
pub fn PageKeys(help: Trigger, #[prop(optional)] labels: KeyHelpLabels) -> impl IntoView {
	let hint = RwSignal::new(None::<Hint>);
	let open = RwSignal::new(false);
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		use crate::ui::{keymap::Node, uikit::host::watch_hint};

		let watch = StoredValue::new_local(Some(watch_hint(move |h| hint.set(h))));
		on_cleanup(move || watch.set_value(None));
		let title = labels.title.clone();
		use_binding(
			move || Binding {
				on: help,
				node: Node::Run {
					id: "key-help".into(),
					command: Leaf::new(title.clone(), move || open.set(true)),
				},
			},
			true,
		);
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
	let _ = help;
	view! {
		{move || hint.get().map(|hint| view! { <KeyHint hint /> })}
		{move || {
			#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
			let rows = if open.get() { crate::ui::uikit::host::help() } else { Vec::new() };
			#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
			let rows = Vec::new();
			view! {
				<KeyHelp
					open=open.get()
					on_open_change=Callback::new(move |v| open.set(v))
					rows
					labels=labels.clone()
				/>
			}
		}}
	}
}
