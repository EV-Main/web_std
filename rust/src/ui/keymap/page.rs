//! The page's own keymap, for a Rust app that is the page: every binding bound here, as one
//! [`Trie`] heard by one `window` keydown listener in the capture phase, ahead of the page's own
//! handlers. The mirror of the TS `KeymapProvider`'s root. Whatever binds here shares it: the uikit's
//! `use_binding`, a framework of the app's (tilers), the app itself.

use std::{cell::RefCell, rc::Rc};

use web_sys::wasm_bindgen::{JsCast, closure::Closure};

#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
use super::HelpRow;
use super::{Binding, Hint, KeyInput, Keymap, Platform, Step, Trie};

type Watcher = Rc<dyn Fn(Option<Hint>)>;

/// What a bound key runs. Labelled for a host's hint and help.
#[derive(Clone)]
pub struct Leaf {
	pub(crate) label: String,
	pub(crate) run: Rc<dyn Fn()>,
}
impl Leaf {
	pub fn new(label: impl Into<String>, run: impl Fn() + 'static) -> Self {
		Self {
			label: label.into(),
			run: Rc::new(run),
		}
	}
}

impl std::fmt::Display for Leaf {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.label)
	}
}

/// A binding in the page's keymap until dropped.
pub struct PageBinding(u64);

/// `binding` among the page's: a chord another binds too, in one scope, panics as the page's keymap
/// is resolved.
pub fn bind(binding: Binding<Leaf>) -> PageBinding {
	let (id, closed) = page(|page| {
		let id = page.next;
		page.next += 1;
		page.bound.push((id, binding));
		(id, page.rebuild())
	});
	if let Some(watcher) = closed {
		watcher(None);
	}
	PageBinding(id)
}

struct Page {
	next: u64,
	bound: Vec<(u64, Binding<Leaf>)>,
	trie: Trie<Leaf>,
	watcher: Option<Watcher>,
}

impl Page {
	/// The watcher to tell, when this closed an open scope.
	fn rebuild(&mut self) -> Option<Watcher> {
		let open = self.trie.hint().is_some();
		let keymap = Keymap {
			root: self.bound.iter().map(|(_, b)| b.clone()).collect(),
		};
		self.trie = Trie::new(&keymap, Platform::current(), |_| true);
		self.watcher.clone().filter(|_| open)
	}
}

fn page<R>(f: impl FnOnce(&mut Page) -> R) -> R {
	PAGE.with_borrow_mut(|slot| {
		f(slot.get_or_insert_with(|| {
			listen();
			Page {
				next: 0,
				bound: Vec::new(),
				trie: Trie::new(&Keymap { root: Vec::new() }, Platform::current(), |_| true),
				watcher: None,
			}
		}))
	})
}

thread_local! {
	static PAGE: RefCell<Option<Page>> = const { RefCell::new(None) };
}

impl Drop for PageBinding {
	fn drop(&mut self) {
		let closed = page(|page| {
			page.bound.retain(|(id, _)| *id != self.0);
			page.rebuild()
		});
		if let Some(watcher) = closed {
			watcher(None);
		}
	}
}

/// Told the open scope's hint on every change, until dropped. One a page.
#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) struct HintWatch;

#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) fn watch_hint(watcher: impl Fn(Option<Hint>) + 'static) -> HintWatch {
	page(|page| {
		assert!(page.watcher.is_none(), "one hint watcher a page: it is the page's which-key popup");
		page.watcher = Some(Rc::new(watcher));
	});
	HintWatch
}

#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
impl Drop for HintWatch {
	fn drop(&mut self) {
		page(|page| page.watcher = None);
	}
}

/// Every leaf bound now.
#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) fn help() -> Vec<HelpRow> {
	page(|page| page.trie.help())
}

// Attached for the page's lifetime: a leaf whose run drops the last binding must not free the
// closure it runs inside.
fn listen() {
	let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
		let (step, hint, watcher) = PAGE.with_borrow_mut(|slot| {
			let page = slot.as_mut().expect("the listener is attached with the page");
			let step = page.trie.key(&KeyInput::from(&e));
			(step, page.trie.hint(), page.watcher.clone())
		});
		// After the borrow: a watcher or a leaf may bind or drop a binding.
		if let Some(watcher) = watcher.filter(|_| !matches!(step, Step::Pass { cancelled: false })) {
			watcher(hint);
		}
		if let Step::Pass { .. } = step {
			return;
		}
		e.prevent_default();
		e.stop_propagation();
		if let Step::Run { command, .. } = step {
			(command.run)();
		}
	});
	web_sys::window()
		.expect("keybinds run in a browser window")
		.add_event_listener_with_callback_and_bool("keydown", listener.as_ref().unchecked_ref(), true)
		.expect("a window takes a keydown listener");
	listener.forget();
}
