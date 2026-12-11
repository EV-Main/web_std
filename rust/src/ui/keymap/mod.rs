//! Scoped keybinds: a root the page claims globally, layers held by elements, scopes a chord opens, a
//! which-key hint for the open one and every leaf for a help. See docs/ARCHITECTURE.md, "The `keymap` library".

use std::{collections::HashMap, fmt::Display};

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub mod page;

/// One keydown to match. `key` is what [`KeyInput`] normalizes to: a printable ASCII char, whose
/// case carries Shift (`"u"`, `"U"`, `"?"`), or a named key (`"Backspace"`). Shift is never a flag.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Chord {
	pub key: &'static str,
	pub ctrl: bool = false,
	pub alt: bool = false,
	pub meta: bool = false,
}

/// What fires a binding, per [`Platform`]: macOS takes Cmd where others take Ctrl.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Trigger {
	pub other: Chord,
	pub mac: Chord,
}

impl Trigger {
	/// As its keycaps read: `Ctrl+Shift+k` elsewhere, `⇧⌘k` on macOS; a letter lowercase, Shift spelled out.
	pub fn render(&self, platform: Platform) -> String {
		render(
			&match platform {
				Platform::Mac => self.mac,
				Platform::Other => self.other,
			},
			platform,
		)
	}
}

impl From<Chord> for Trigger {
	fn from(c: Chord) -> Self {
		Self { other: c, mac: c }
	}
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding<C> {
	pub on: Trigger,
	pub node: Node<C>,
}

/// A leaf is labelled by its command's `Display`; a scope by its own label. A leaf's `id` names it
/// across languages and to whatever runs it without its keys (an agent), unique within one keymap.
#[derive(Clone, Debug, PartialEq)]
pub enum Node<C> {
	Run {
		id: String,
		command: C,
	},
	Scope {
		label: String,
		children: Vec<Binding<C>>,
	},
	/// One more chord to the leaf `id` of its layer, whose own chord stays the primary one (help's, a keycap's).
	Also {
		id: String,
	},
}

/// Every chord the page claims without a scope open: the root, and a layer per element (`within`),
/// holding while a keydown's target is inside it. A leader is a root [`Node::Scope`].
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap<C> {
	pub root: Vec<Binding<C>>,
	pub within: Vec<Vec<Binding<C>>>,
}

impl<C> From<Vec<Binding<C>>> for Keymap<C> {
	fn from(root: Vec<Binding<C>>) -> Self {
		Self { root, within: Vec::new() }
	}
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(strum::EnumIter, strum::IntoStaticStr), strum(serialize_all = "lowercase"))]
pub enum Platform {
	Mac,
	Other,
}

/// `navigator.platform`. iPadOS reports `MacIntel`.
impl From<&str> for Platform {
	fn from(navigator_platform: &str) -> Self {
		if ["Mac", "iPhone", "iPad", "iPod"].iter().any(|p| navigator_platform.contains(p)) {
			Self::Mac
		} else {
			Self::Other
		}
	}
}

#[cfg(all(target_arch = "wasm32", any(feature = "wasm", feature = "uikit_leptos")))]
impl Platform {
	pub fn current() -> Self {
		let navigator = web_sys::window().expect("keybinds run in a browser window").navigator();
		Self::from(navigator.platform().expect("navigator.platform never throws").as_str())
	}
}

/// A raw keydown, before normalization: the DOM `KeyboardEvent` fields of the same names.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeyInput {
	pub key: String,
	pub code: String,
	pub ctrl: bool,
	pub alt: bool,
	pub meta: bool,
	pub shift: bool,
	pub repeat: bool,
	/// An IME composition is under way: the key belongs to it.
	pub composing: bool,
	/// The event's innermost target takes text, so a root leaf leaves it its typing and undo.
	/// `None` where the renderer has no DOM event path to tell (non-web Dioxus).
	pub editable: Option<bool>,
}

#[cfg(all(target_arch = "wasm32", any(feature = "wasm", feature = "uikit_leptos")))]
impl From<&web_sys::KeyboardEvent> for KeyInput {
	#[expect(clippy::disallowed_methods, reason = "normalized() reads code for a layout whose key names no Latin letter")]
	fn from(e: &web_sys::KeyboardEvent) -> Self {
		use web_sys::wasm_bindgen::JsCast;
		// `composed_path()[0]`, not `target()`: on `window`, an `<input>` inside a shadow root reports
		// as its host element.
		let editable =
			e.composed_path().get(0).dyn_into::<web_sys::Element>().is_ok_and(|el| {
				matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") || el.dyn_ref::<web_sys::HtmlElement>().is_some_and(web_sys::HtmlElement::is_content_editable)
			});
		Self {
			key: e.key(),
			code: e.code(),
			ctrl: e.ctrl_key(),
			alt: e.alt_key(),
			meta: e.meta_key(),
			shift: e.shift_key(),
			repeat: e.repeat(),
			composing: e.is_composing(),
			editable: Some(editable),
		}
	}
}

const MODIFIERS: [&str; 8] = ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "OS", "Fn"];

/// Whether a `key` names one a binding could mean: not a modifier, nor a key the layout couldn't say.
fn is_key(key: &str) -> bool {
	let mut chars = key.chars();
	match (chars.next(), chars.next()) {
		(Some(c), None) => c.is_ascii_graphic() || c == ' ',
		(Some(_), Some(_)) => key.chars().all(|c| c.is_ascii_alphanumeric()) && !MODIFIERS.contains(&key) && !["Dead", "Unidentified", "Process"].contains(&key),
		(None, _) => false,
	}
}

impl KeyInput {
	/// The [`Chord::key`] this keydown is, or `None` for one no binding can mean (a lone modifier).
	/// The printable ASCII `key` the layout produced; else a named key; else the Latin label of the
	/// physical key (`KeyS`), so ЙЦУКЕН and macOS Option chords reach the letter printed on the key.
	/// Letter case comes from Shift alone, so CapsLock is ignored.
	pub fn normalized(&self) -> Option<String> {
		let case = |c: char| if self.shift { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() };
		if is_key(&self.key) {
			let mut chars = self.key.chars();
			return Some(match (chars.next(), chars.next()) {
				(Some(c), None) => case(c).to_string(),
				_ => self.key.clone(),
			});
		}
		if MODIFIERS.contains(&self.key.as_str()) {
			return None;
		}
		let label = self.code.strip_prefix("Key").or_else(|| self.code.strip_prefix("Digit"))?;
		let mut chars = label.chars();
		match (chars.next(), chars.next()) {
			(Some(c), None) if c.is_ascii_alphanumeric() => Some(case(c).to_string()),
			_ => None,
		}
	}
}

/// The which-key popup for the scope a chord has opened.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(serde::Serialize, ts_rs::TS))]
pub struct Hint {
	pub prefix: String,
	pub rows: Vec<HintRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(serde::Serialize, ts_rs::TS))]
pub struct HintRow {
	pub chord: String,
	pub label: String,
	/// Pressing it opens another level rather than running something.
	pub scope: bool,
}

/// One bound leaf, for the help.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "ts_gen", derive(serde::Serialize, ts_rs::TS))]
pub struct HelpRow {
	pub id: String,
	pub sequence: String,
	pub label: String,
}

/// Where a keydown went.
#[derive(Clone, Debug, PartialEq)]
pub enum Step<C> {
	/// Not ours: the key goes on to the page. `cancelled` when it dropped an open scope.
	Pass { cancelled: bool },
	/// A scope opened, or re-opened from the root.
	Opened,
	/// Esc closed the open scope.
	Closed,
	/// A held key reached a leaf: kept from the browser, and nothing runs again.
	Held,
	/// The leaf reached, and the sequence that reached it.
	Run { command: C, sequence: String },
}

/// A [`Keymap`] resolved for one platform, and the path a chord has opened into it.
pub struct Trie<C> {
	/// The root, then `within` in order.
	layers: Vec<Level<C>>,
	platform: Platform,
	/// The layer `pending` descends.
	layer: usize,
	pending: Vec<usize>,
	/// The open path started at a bare-key root scope reached with Alt: Alt held on is no part of its chords.
	held_alt: bool,
}

type Level<C> = Vec<(Chord, Item<C>)>;

enum Item<C> {
	/// `primary`: reached by the leaf's own chord, not a [`Node::Also`].
	Run {
		label: String,
		id: String,
		command: C,
		primary: bool,
	},
	Scope(String, Level<C>),
}

impl<C: Clone + Display> Trie<C> {
	/// A command `available` rejects is unbound; a scope left with nothing in it, too.
	pub fn new(k: &Keymap<C>, platform: Platform, available: impl Fn(&C) -> bool) -> Self {
		fn leaves<'a, C>(bs: &'a [Binding<C>], seen: &mut HashMap<&'a str, &'a C>) {
			for b in bs {
				match &b.node {
					Node::Run { id, command } => assert!(seen.insert(id, command).is_none(), "{id:?} names two leaves"),
					Node::Scope { children, .. } => leaves(children, seen),
					Node::Also { .. } => {}
				}
			}
		}
		let layers: Vec<&Vec<Binding<C>>> = std::iter::once(&k.root).chain(&k.within).collect();
		let own: Vec<HashMap<&str, &C>> = layers
			.iter()
			.map(|bs| {
				let mut seen = HashMap::new();
				leaves(bs, &mut seen);
				seen
			})
			.collect();
		for w in &own[1..] {
			if let Some(id) = w.keys().find(|id| own[0].contains_key(*id)) {
				panic!("{id:?} names a root leaf and one within an element");
			}
		}
		let pick = |t: &Trigger| match platform {
			Platform::Mac => t.mac,
			Platform::Other => t.other,
		};
		fn level<C: Clone + Display>(bs: &[Binding<C>], own: &HashMap<&str, &C>, pick: &dyn Fn(&Trigger) -> Chord, available: &dyn Fn(&C) -> bool) -> Level<C> {
			for (i, b) in bs.iter().enumerate() {
				let c = pick(&b.on);
				assert!(is_key(c.key), "{c:?} names no key a keydown normalizes to");
				assert!(!bs[..i].iter().any(|o| pick(&o.on) == c), "{c:?} is bound twice in one scope");
			}
			bs.iter()
				.filter_map(|b| {
					let item = match &b.node {
						Node::Run { command, .. } if !available(command) => return None,
						Node::Run { id, command } => Item::Run {
							label: command.to_string(),
							id: id.clone(),
							command: command.clone(),
							primary: true,
						},
						Node::Also { id } => match own.get(id.as_str()).unwrap_or_else(|| panic!("{id:?} names no leaf of its layer")) {
							command if !available(command) => return None,
							command => Item::Run {
								label: command.to_string(),
								id: id.clone(),
								command: (*command).clone(),
								primary: false,
							},
						},
						Node::Scope { label, children } => match level(children, own, pick, available) {
							l if l.is_empty() => return None,
							l => Item::Scope(label.clone(), l),
						},
					};
					Some((pick(&b.on), item))
				})
				.collect()
		}
		Self {
			layers: layers.iter().zip(&own).map(|(bs, own)| level(bs, own, &pick, &available)).collect(),
			platform,
			layer: 0,
			pending: Vec::new(),
			held_alt: false,
		}
	}

	fn at(&self, layer: usize, path: &[usize]) -> &Level<C> {
		path.iter().fold(&self.layers[layer], |l, &i| match &l[i].1 {
			Item::Scope(_, children) => children,
			Item::Run { .. } => unreachable!("a pending path only ever descends into scopes"),
		})
	}

	/// One keydown, its target inside the `within` layers `inside` (innermost first). With no scope open
	/// the first of those layers, then the root, to bind the chord decides. A miss drops the open
	/// scope, a lone modifier doesn't; a chord opening a scope pressed inside another (a key-repeating
	/// leader) restarts at that scope instead. A bare-key root scope is reached with Alt too, and
	/// reads its scopes' bare chords through Alt still held, but for a key repeating. In an editable a
	/// root leaf and an unmodified root chord leave it its typing and undo, a local bare printable
	/// chord its typing; a modified leader and an open scope's keys act.
	pub fn key(&mut self, k: &KeyInput, inside: &[usize]) -> Step<C> {
		let open = !self.pending.is_empty();
		if k.composing {
			self.pending.clear();
			return Step::Pass { cancelled: open };
		}
		if MODIFIERS.contains(&k.key.as_str()) {
			return Step::Pass { cancelled: false };
		}
		let Some(key) = k.normalized() else {
			self.pending.clear();
			return Step::Pass { cancelled: open };
		};
		if open && key == "Escape" {
			self.pending.clear();
			return Step::Closed;
		}
		let unmodified = !(k.ctrl || k.alt || k.meta);
		let hit = |l: &Level<C>| l.iter().position(|(c, _)| c.key == key && c.ctrl == k.ctrl && c.alt == k.alt && c.meta == k.meta);
		let bare = |l: &Level<C>| l.iter().position(|(c, _)| c.key == key && !c.ctrl && !c.alt && !c.meta);
		let here = open
			.then(|| {
				let level = self.at(self.layer, &self.pending);
				let carried = self.held_alt && k.alt && !k.ctrl && !k.meta && !k.repeat;
				hit(level).or_else(|| if carried { bare(level) } else { None })
			})
			.flatten();
		let i = match here {
			Some(i) => i,
			None => {
				let fresh = inside
					.iter()
					.map(|w| w + 1)
					.chain([0])
					.find_map(|layer| hit(&self.layers[layer]).map(|i| (layer, i, false)))
					.or_else(|| {
						// A bare-key root scope is reached with Alt too: in a field the bare key types.
						(k.alt && !k.ctrl && !k.meta)
							.then(|| {
								self.layers[0]
									.iter()
									.position(|(c, item)| matches!(item, Item::Scope(..)) && c.key == key && !c.ctrl && !c.alt && !c.meta)
							})
							.flatten()
							.map(|i| (0, i, true))
					});
				self.pending.clear();
				let Some((layer, i, via_alt)) = fresh.filter(|&(layer, i, _)| !open || matches!(self.layers[layer][i].1, Item::Scope(..))) else {
					return Step::Pass { cancelled: open };
				};
				let leaf = matches!(self.layers[layer][i].1, Item::Run { .. });
				// At root a field keeps its typing (an unmodified chord, a leader's too) and its undo (a leaf);
				// within an element, only its typing.
				let fields = match layer {
					0 => leaf || unmodified,
					_ => unmodified && key.chars().count() == 1,
				};
				if fields && k.editable.expect("a page keymap listens on a browser window, whose keydowns know their target") {
					return Step::Pass { cancelled: open };
				}
				self.layer = layer;
				self.held_alt = via_alt;
				i
			}
		};
		self.pending.push(i);
		let sequence = self.sequence(&self.pending);
		let command = match &self.at(self.layer, &self.pending[..self.pending.len() - 1])[i].1 {
			Item::Scope(..) => return Step::Opened,
			Item::Run { command, .. } => command.clone(),
		};
		self.pending.clear();
		if k.repeat { Step::Held } else { Step::Run { command, sequence } }
	}

	/// Drop the open scope (the window lost focus, a press moved on). Whether one was open.
	pub fn cancel(&mut self) -> bool {
		let open = !self.pending.is_empty();
		self.pending.clear();
		open
	}

	fn sequence(&self, path: &[usize]) -> String {
		let mut out = Vec::new();
		let mut l = &self.layers[self.layer];
		for &i in path {
			out.push(render(&l[i].0, self.platform));
			if let Item::Scope(_, children) = &l[i].1 {
				l = children;
			}
		}
		out.join(" ")
	}

	/// The open scope's hint; `None` while none is open.
	pub fn hint(&self) -> Option<Hint> {
		if self.pending.is_empty() {
			return None;
		}
		let rows = self
			.at(self.layer, &self.pending)
			.iter()
			.map(|(c, item)| HintRow {
				chord: render(c, self.platform),
				label: label(item).to_owned(),
				scope: matches!(item, Item::Scope(..)),
			})
			.collect();
		Some(Hint {
			prefix: self.sequence(&self.pending),
			rows,
		})
	}

	/// Every leaf bound with focus inside the layers `inside` (innermost first), depth-first: theirs in
	/// order, then the root's, each but those under a chord a layer before it binds.
	fn bound(&self, inside: &[usize]) -> Vec<(HelpRow, &C)> {
		fn walk<'a, C>(l: &'a [(Chord, Item<C>)], prefix: &str, platform: Platform, out: &mut Vec<(HelpRow, &'a C)>) {
			for (c, item) in l {
				let chord = render(c, platform);
				let sequence = if prefix.is_empty() { chord } else { format!("{prefix} {chord}") };
				match item {
					Item::Run { primary: false, .. } => {}
					Item::Run { label, id, command, .. } => out.push((
						HelpRow {
							id: id.clone(),
							sequence,
							label: label.clone(),
						},
						command,
					)),
					Item::Scope(_, children) => walk(children, &sequence, platform, out),
				}
			}
		}
		let mut out = Vec::new();
		let mut claimed: Vec<Chord> = Vec::new();
		for layer in inside.iter().map(|w| w + 1).chain([0]) {
			let l = &self.layers[layer];
			for entry in l.iter().filter(|(c, _)| !claimed.contains(c)) {
				walk(std::slice::from_ref(entry), "", self.platform, &mut out);
			}
			claimed.extend(l.iter().map(|(c, _)| *c));
		}
		out
	}

	/// Every leaf bound with focus inside the layers `inside` (innermost first): see [`Self::key`].
	pub fn help(&self, inside: &[usize]) -> Vec<HelpRow> {
		self.bound(inside).into_iter().map(|(row, _)| row).collect()
	}

	/// What the leaf `id` runs with focus inside the layers `inside`; `None` while it is unbound there.
	pub fn command(&self, id: &str, inside: &[usize]) -> Option<&C> {
		self.bound(inside).into_iter().find_map(|(row, command)| (row.id == id).then_some(command))
	}
}

fn label<C>(item: &Item<C>) -> &str {
	match item {
		Item::Run { label, .. } | Item::Scope(label, _) => label,
	}
}

fn render(c: &Chord, platform: Platform) -> String {
	let mut chars = c.key.chars();
	let (shift, key) = match (chars.next(), chars.next()) {
		(Some(ch), None) if ch.is_ascii_alphabetic() => (ch.is_ascii_uppercase(), ch.to_ascii_lowercase().to_string()),
		(Some(' '), None) => (false, "Space".to_owned()),
		_ => (false, c.key.to_owned()),
	};
	let mods = [(c.ctrl, "Ctrl+", "⌃"), (c.alt, "Alt+", "⌥"), (shift, "Shift+", "⇧"), (c.meta, "Meta+", "⌘")];
	let mut s: String = mods
		.iter()
		.filter(|(on, ..)| *on)
		.map(|(_, other, mac)| match platform {
			Platform::Mac => *mac,
			Platform::Other => *other,
		})
		.collect();
	s.push_str(&key);
	s
}
