use leptos::prelude::*;

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
use crate::ui::keymap::page::{Leaf, Where};
use crate::ui::{
	keymap::{Binding, Hint, Trigger},
	uikit::leptos::{KeyHelp, KeyHelpLabels, KeyHint},
};

/// `binding` is in the page's keymap `at` its place while there is one, and goes with the calling
/// owner. It is built as it binds, and binds again as `at` changes: a leaf reads what it acts on as it
/// runs.
#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub fn use_binding(binding: impl Fn() -> Binding<Leaf> + 'static, at: impl Into<Signal<Option<Where>, LocalStorage>>) {
	use crate::ui::keymap::page::bind;

	let at = at.into();
	// Dropping the binding unbinds it, so it goes with this owner.
	let bound = StoredValue::new_local(None);
	Effect::new(move |_| {
		let at = at.get();
		if bound.with_value(|b: &Option<(Where, _)>| b.as_ref().map(|(w, _)| w) != at.as_ref()) {
			bound.set_value(None);
			bound.set_value(at.map(|w| (w.clone(), bind(binding(), w))));
		}
	});
}

/// See the `wasm` build of this hook: without a page there is nothing to bind in.
#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
pub fn use_binding<L, W>(binding: impl Fn() -> Binding<L> + 'static, at: W) {
	let _ = (binding, at);
}

/// The page's which-key hint for the scope a chord has opened, and every bound key as a dialog on
/// `help`. One a page.
#[component]
pub fn PageKeys(help: Trigger, #[prop(optional)] labels: KeyHelpLabels) -> impl IntoView {
	let hint = RwSignal::new(None::<Hint>);
	let open = RwSignal::new(false);
	// Read as help opens: the dialog takes focus, and with it whatever layers held it.
	let rows = RwSignal::new(Vec::new());
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		use crate::ui::keymap::{Node, page::watch_hint};

		let watch = StoredValue::new_local(Some(watch_hint(move |h| hint.set(h))));
		on_cleanup(move || watch.set_value(None));
		let title = labels.title.clone();
		use_binding(
			move || Binding {
				on: help,
				node: Node::Run {
					id: "key-help".into(),
					command: Leaf::new(title.clone(), move || {
						rows.set(crate::ui::keymap::page::help());
						open.set(true);
					}),
				},
			},
			Some(Where::Root),
		);
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
	let _ = help;
	view! {
		{move || hint.get().map(|hint| view! { <KeyHint hint /> })}
		{move || {
			view! {
				<KeyHelp
					open=open.get()
					on_open_change=Callback::new(move |v| open.set(v))
					rows=rows.get()
					labels=labels.clone()
				/>
			}
		}}
	}
}
