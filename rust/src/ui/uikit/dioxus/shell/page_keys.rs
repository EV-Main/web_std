use dioxus::prelude::*;

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
use crate::ui::uikit::host::Leaf;
use crate::ui::{
	keymap::{Binding, Hint, Trigger},
	uikit::dioxus::{KeyHelp, KeyHelpLabels, KeyHint},
};

/// `binding` is in the page's keymap while `enabled`, and goes with the calling component; in an element
/// `mfe!` mounts, it is in the host's. It is built as `enabled` turns on: a leaf reads what it acts on as
/// it runs.
#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub fn use_binding(binding: impl Fn() -> Binding<Leaf> + 'static, enabled: bool) {
	use std::{any::Any, cell::RefCell, rc::Rc};

	use crate::ui::uikit::dioxus::primitives::use_keys;

	let keys = use_keys();
	let bound = use_hook(|| Rc::new(RefCell::new(None::<Box<dyn Any>>)));
	let build = use_hook(|| Rc::new(binding));
	{
		let bound = bound.clone();
		use_effect(use_reactive!(|enabled| {
			let mut slot = bound.borrow_mut();
			match enabled {
				false => *slot = None,
				true if slot.is_none() => *slot = Some(keys.bind(build())),
				true => {}
			}
		}));
	}
	use_drop(move || {
		bound.borrow_mut().take();
	});
}

/// See the `wasm` build of this hook: without a page there is nothing to bind in.
#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
pub fn use_binding<L>(binding: impl Fn() -> Binding<L> + 'static, enabled: bool) {
	let _ = (binding, enabled);
}

/// The page's which-key hint for the scope a chord has opened, and every bound key as a dialog on
/// `help`. One a page; in an element `mfe!` mounts, its host shows them.
#[component]
pub fn PageKeys(help: Trigger, #[props(default)] labels: KeyHelpLabels) -> Element {
	let hint = use_signal(|| None::<Hint>);
	let mut open = use_signal(|| false);
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		use std::{cell::RefCell, rc::Rc};

		use crate::ui::{keymap::Node, uikit::host::watch_hint};

		let watch = use_hook(|| {
			Rc::new(RefCell::new(Some(watch_hint(move |h| {
				let mut hint = hint;
				hint.set(h);
			}))))
		});
		use_drop(move || {
			watch.borrow_mut().take();
		});
		let title = labels.title.clone();
		use_binding(
			move || Binding {
				on: help,
				node: Node::Run {
					id: "key-help".into(),
					command: Leaf::new(title.clone(), move || {
						let mut open = open;
						open.set(true);
					}),
				},
			},
			true,
		);
	}
	#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
	let _ = help;
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	let rows = if open() { crate::ui::uikit::host::help() } else { Vec::new() };
	#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
	let rows = Vec::new();
	rsx! {
		if let Some(hint) = hint() {
			KeyHint { hint }
		}
		KeyHelp { open: open(), on_open_change: move |v| open.set(v), rows, labels }
	}
}
