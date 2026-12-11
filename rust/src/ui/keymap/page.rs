//! The page's own keymap, for a Rust app that is the page: every binding bound here, as one
//! [`Trie`] heard by one `window` keydown listener in the capture phase, ahead of the page's own
//! handlers. The mirror of the TS `KeymapProvider`'s root and its layers. Whatever binds here shares it: the uikit's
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

/// Where a binding holds: the page's root, or the layer of an element, while a keydown's target is
/// inside it.
#[derive(Clone, Debug, PartialEq)]
pub enum Where {
	Root,
	Within(web_sys::Element),
}

/// A binding in the page's keymap until dropped.
pub struct PageBinding(u64);

/// `binding` among the page's: a chord another binds too, in one scope, panics as the page's keymap
/// is resolved.
pub fn bind(binding: Binding<Leaf>, at: Where) -> PageBinding {
	let (id, closed) = page(|page| {
		let id = page.next;
		page.next += 1;
		page.bound.push((id, binding, at));
		(id, page.rebuild())
	});
	if let Some(watcher) = closed {
		watcher(None);
	}
	PageBinding(id)
}

struct Page {
	next: u64,
	bound: Vec<(u64, Binding<Leaf>, Where)>,
	/// The element of each of `trie`'s `within` layers.
	layers: Vec<web_sys::Element>,
	trie: Trie<Leaf>,
	watcher: Option<Watcher>,
}

impl Page {
	/// The watcher to tell, when this closed an open scope.
	fn rebuild(&mut self) -> Option<Watcher> {
		let open = self.trie.hint().is_some();
		let mut keymap = Keymap::from(Vec::new());
		self.layers.clear();
		for (_, b, at) in &self.bound {
			match at {
				Where::Root => keymap.root.push(b.clone()),
				Where::Within(el) => match self.layers.iter().position(|l| l == el) {
					Some(i) => keymap.within[i].push(b.clone()),
					None => {
						self.layers.push(el.clone());
						keymap.within.push(vec![b.clone()]);
					}
				},
			}
		}
		self.trie = Trie::new(&keymap, Platform::current(), |_| true);
		self.watcher.clone().filter(|_| open)
	}

	/// The layers whose element is among `nodes`, in their order.
	fn inside(&self, nodes: impl Iterator<Item = web_sys::wasm_bindgen::JsValue>) -> Vec<usize> {
		nodes
			.filter_map(|n| self.layers.iter().position(|l| AsRef::<web_sys::wasm_bindgen::JsValue>::as_ref(l) == &n))
			.collect()
	}
}

fn page<R>(f: impl FnOnce(&mut Page) -> R) -> R {
	PAGE.with_borrow_mut(|slot| {
		f(slot.get_or_insert_with(|| {
			listen();
			Page {
				next: 0,
				bound: Vec::new(),
				layers: Vec::new(),
				trie: Trie::new(&Keymap::from(Vec::new()), Platform::current(), |_| true),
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
			page.bound.retain(|(id, ..)| *id != self.0);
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

/// Every leaf bound where focus is now: the focused element's layers' first.
#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) fn help() -> Vec<HelpRow> {
	let document = web_sys::window().expect("keybinds run in a browser window").document().expect("a window has a document");
	let mut at = document.active_element();
	while let Some(inner) = at.as_ref().and_then(web_sys::Element::shadow_root).and_then(|r| r.active_element()) {
		at = Some(inner);
	}
	let ancestry = std::iter::successors(at.map(web_sys::Node::from), |n| {
		n.parent_node().or_else(|| n.dyn_ref::<web_sys::ShadowRoot>().map(|r| r.host().into()))
	});
	page(|page| page.trie.help(&page.inside(ancestry.map(Into::into))))
}

/// Every leaf bound at the root, with the labels and keys of the scopes that hold it: what `Find` lists.
#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) fn bound() -> Vec<(HelpRow, Vec<String>, Vec<String>)> {
	fn walk(bs: &[Binding<Leaf>], labels: &[String], keys: &[String], out: &mut std::collections::HashMap<String, (Vec<String>, Vec<String>)>) {
		for b in bs {
			match &b.node {
				super::Node::Run { id, .. } => {
					out.insert(id.clone(), (labels.to_vec(), keys.to_vec()));
				}
				super::Node::Scope { label, children } => {
					let labels = [labels, std::slice::from_ref(label)].concat();
					let keys = [keys, &[b.on.other.key.to_owned()]].concat();
					walk(children, &labels, &keys, out);
				}
				super::Node::Also { .. } => {}
			}
		}
	}
	page(|page| {
		let mut at = std::collections::HashMap::new();
		for (_, b, w) in &page.bound {
			if *w == Where::Root {
				walk(std::slice::from_ref(b), &[], &[], &mut at);
			}
		}
		page.trie
			.help(&[])
			.into_iter()
			.map(|row| {
				let (labels, keys) = at.remove(&row.id).expect("a root leaf the trie lists is in a root binding");
				(row, labels, keys)
			})
			.collect()
	})
}

/// Runs the root leaf `id` as its keys would.
#[cfg(any(feature = "uikit_dioxus", feature = "uikit_leptos"))]
pub(crate) fn run(id: &str) {
	let leaf = page(|page| page.trie.command(id, &[]).cloned()).unwrap_or_else(|| panic!("no key runs \"{id}\" now"));
	// After the borrow: the leaf may bind or drop a binding.
	(leaf.run)();
}

// Attached for the page's lifetime: a leaf whose run drops the last binding must not free the
// closure it runs inside.
fn listen() {
	let listener = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| {
		let (step, hint, watcher) = PAGE.with_borrow_mut(|slot| {
			let page = slot.as_mut().expect("the listener is attached with the page");
			let inside = page.inside(e.composed_path().iter());
			let step = page.trie.key(&KeyInput::from(&e), &inside);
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
