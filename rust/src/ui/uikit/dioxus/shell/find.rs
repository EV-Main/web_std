use std::{cell::Cell, collections::HashMap, rc::Rc};

use dioxus::prelude::*;
pub use ev_lib_classes::FindLabels;
use ev_lib_classes::Icon;

pub use crate::ui::uikit::core::FindSection;
use crate::{
	cn,
	ui::{
		keymap::{Platform, Trigger},
		uikit::{
			core::{Bound, Chosen, Entry, Find, Kept, Origin, Press, RowData},
			dioxus::{
				Badge, COMMAND_ITEM, Dialog, DialogContent, DialogTitle, FIND, FIND_BAND, FIND_BAR, FIND_BAR_GLYPH, FIND_CONTENT, FIND_COUNT, FIND_DIRECTORY, FIND_EMPTY, FIND_FIELD,
				FIND_FIELD_PLACEHOLDER, FIND_FOLD, FIND_FOOTER, FIND_HEADING, FIND_HINT, FIND_HINT_WARN, FIND_INPUT, FIND_LIST, FIND_MORE, FIND_ROW, FIND_ROW_GLYPH, FIND_ROW_IDLE,
				FIND_ROW_RUNNABLE, FIND_ROW_SUBTITLE, FIND_ROW_TEXT, FIND_SECTION, FIND_SECTIONS, Kbd, SECTION_LABEL_BASE, SectionLabelTone, Slot,
				chat_message::Glyph,
				primitives::{icon_shapes, use_stable_id},
			},
			host::now_ms,
		},
	},
};

/// One result of a [`FindSection`]. Mirrors the TS `FindRow`.
#[derive(Clone, PartialEq)]
pub struct FindRow {
	/// Unique in its section and stable: use counts are kept by it.
	pub id: String,
	pub title: String,
	pub subtitle: Option<String>,
	/// Matched besides the title, weaker.
	pub keywords: Vec<String>,
	pub icon: Option<Element>,
	/// The keymap leaf doing the same: its keycaps show here, and its own row is dropped.
	pub binding: Option<String>,
	/// Why it can't run now: the footer says it in place of the verb.
	pub disabled: Option<String>,
	pub run: EventHandler<()>,
}

type Registered = Vec<(usize, FindSection, Vec<FindRow>)>;

#[derive(Clone)]
struct Ctx {
	entries: Signal<Registered>,
	open: Signal<bool>,
	labels: Signal<FindLabels>,
	on: Trigger,
	next: Rc<Cell<usize>>,
}

fn use_find(hook: &str) -> Ctx {
	try_use_context::<Ctx>().unwrap_or_else(|| panic!("{hook} needs a FindProvider above it"))
}

/// Contributes `section` and its rows to the page's search while the calling component is mounted.
/// The rows' order is the owner's ranking among equal matches. Mirrors the TS `useSection`.
pub fn use_section(section: FindSection, rows: Vec<FindRow>) {
	let ctx = use_find("use_section");
	let key = use_hook(|| {
		let key = ctx.next.get();
		ctx.next.set(key + 1);
		key
	});
	let mut entries = ctx.entries;
	use_effect(use_reactive!(|(section, rows)| {
		let mut all = entries.write();
		match all.iter_mut().find(|(k, ..)| *k == key) {
			Some(slot) => *slot = (key, section, rows),
			None => all.push((key, section, rows)),
		}
	}));
	use_drop(move || entries.write().retain(|(k, ..)| *k != key));
}

/// The page's search: every [`use_section`]'s rows and every key bound at the page's root, each
/// scope of the keymap a section. `on` opens and closes it, bound at the root: a Rust page's keymap
/// has no leader. Mirrors the TS `FindProvider`.
#[component]
pub fn FindProvider(on: Trigger, #[props(default)] labels: FindLabels, children: Element) -> Element {
	let mut open = use_signal(|| false);
	let entries = use_signal(Vec::new);
	let mut shown = use_signal(|| labels.clone());
	use_effect(use_reactive!(|labels| {
		if *shown.peek() != labels {
			shown.set(labels);
		}
	}));
	use_context_provider(|| Ctx {
		entries,
		open,
		labels: shown,
		on,
		next: Rc::new(Cell::new(0)),
	});
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		use crate::ui::{
			keymap::{Binding, Node},
			uikit::{
				core::FIND_LEAF,
				dioxus::{Leaf, Where, use_binding},
			},
		};
		let title = labels.title.clone();
		use_binding(
			move || Binding {
				on,
				node: Node::Run {
					id: FIND_LEAF.into(),
					command: Leaf::new(title.clone(), move || {
						let mut open = open;
						open.toggle();
					}),
				},
			},
			Some(Where::Root),
		);
	}
	let title_id = use_stable_id("find-title");
	rsx! {
		{children}
		Dialog { open: open(), on_open_change: move |next| open.set(next),
			DialogContent { show_close_button: false, aria_labelledby: title_id.clone(), class: FIND_CONTENT,
				DialogTitle { id: title_id, class: "sr-only", {shown.read().title.clone()} }
				FindBody {}
			}
		}
	}
}

/// The top bar's field: a button dressed as the search, opening it, its keys beside. Mirrors the TS
/// `FindField`; the keys read "Ctrl+…" on the server and the first client render, so the two agree.
#[component]
pub fn FindField(#[props(default)] class: String) -> Element {
	let ctx = use_find("FindField");
	let platform = use_platform();
	let mut open = ctx.open;
	rsx! {
		button {
			r#type: "button",
			class: cn!(FIND_FIELD, class),
			"data-slot": Slot::FindField.as_str(),
			onclick: move |_| open.set(true),
			Glyph { class: "size-4", {icon_shapes(Icon::Search)} }
			span { class: FIND_FIELD_PLACEHOLDER, {ctx.labels.read().placeholder.clone()} }
			Kbd { {ctx.on.render(platform())} }
		}
	}
}

/// Read after mount, so the server render and the first client render agree.
fn use_platform() -> Signal<Platform> {
	let platform = use_signal(|| Platform::Other);
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		let mut platform = platform;
		use_effect(move || {
			let next = Platform::current();
			if *platform.peek() != next {
				platform.set(next);
			}
		});
	}
	platform
}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn storage() -> web_sys::Storage {
	web_sys::window()
		.expect("Find runs in a browser window")
		.local_storage()
		.expect("localStorage is readable")
		.expect("the window has localStorage")
}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn read_kept() -> Kept {
	match storage().get_item(crate::ui::uikit::core::STORE).expect("localStorage is readable") {
		None => Kept::default(),
		Some(raw) => serde_json::from_str(&raw).unwrap_or_else(|e| panic!("localStorage[\"{}\"] is not {{uses, recent, folded}}: {e}: {raw}", crate::ui::uikit::core::STORE)),
	}
}

/// Without a page nothing was kept.
#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
fn read_kept() -> Kept {
	Kept::default()
}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn write_kept(kept: &Kept) {
	storage()
		.set_item(crate::ui::uikit::core::STORE, &serde_json::to_string(kept).expect("kept is plain data"))
		.expect("localStorage takes a write");
}

#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
fn write_kept(_: &Kept) {}

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
fn bound_now() -> Vec<Bound> {
	crate::ui::keymap::page::bound()
		.into_iter()
		.map(|(row, labels, keys)| Bound {
			id: row.id,
			label: row.label,
			sequence: row.sequence,
			labels,
			keys,
		})
		.collect()
}

#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
fn bound_now() -> Vec<Bound> {
	Vec::new()
}

fn run_leaf(id: &str) {
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	crate::ui::keymap::page::run(id);
	#[cfg(not(all(target_arch = "wasm32", feature = "wasm")))]
	unreachable!("a key's row is listed only where the page has a keymap: {id}");
}

fn clock() -> f64 {
	now_ms().expect("Find opens on a page, which has a clock")
}

#[component]
fn FindBody() -> Element {
	let ctx = use_context::<Ctx>();
	let labels = ctx.labels.read().clone();
	let mut kept = use_signal(read_kept);
	let mut find = use_signal(Find::default);
	let mut pointer = use_signal(|| None::<(f64, f64)>);
	let id = use_stable_id("find");
	let mut handlers: HashMap<String, (EventHandler<()>, Option<Element>)> = HashMap::new();
	let entries: Vec<Entry> = ctx
		.entries
		.read()
		.iter()
		.map(|(_, section, rows)| {
			for r in rows {
				handlers.insert(format!("{}/{}", section.id, r.id), (r.run, r.icon.clone()));
			}
			Entry {
				section: section.clone(),
				rows: rows
					.iter()
					.map(|r| RowData {
						id: r.id.clone(),
						title: r.title.clone(),
						subtitle: r.subtitle.clone(),
						keywords: r.keywords.clone(),
						binding: r.binding.clone(),
						disabled: r.disabled.clone(),
					})
					.collect(),
			}
		})
		.collect();
	let handlers = Rc::new(handlers);
	let view = Rc::new(find.read().view(&entries, &bound_now(), &kept.read(), &labels, clock()));
	let current = view.current.clone();
	let current_at = current.as_deref().map(|k| view.index(k));

	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		let id = id.clone();
		use_effect(use_reactive!(|current_at| {
			if let Some(at) = current_at {
				let row = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id(&format!("{id}-{at}")));
				if let Some(row) = row {
					let options = web_sys::ScrollIntoViewOptions::new();
					options.set_block(web_sys::ScrollLogicalPosition::Nearest);
					row.scroll_into_view_with_scroll_into_view_options(&options);
				}
			}
		}));
	}

	let choose: Rc<dyn Fn(String)> = {
		let (view, handlers) = (view.clone(), handlers.clone());
		let open = ctx.open;
		Rc::new(move |key: String| {
			let (mut find, mut kept, mut open) = (find, kept, open);
			let chosen = find.write().choose(&key, &view, &kept.read(), clock());
			if let Chosen::Run { kept: next, origin } = chosen {
				write_kept(&next);
				kept.set(next);
				open.set(false);
				match origin {
					Origin::Row => handlers.get(&key).expect("a row's run is registered with it").0.call(()),
					Origin::Leaf(leaf) => run_leaf(&leaf),
					Origin::Recent => unreachable!("a recent search is typed again, not run"),
				}
			}
		})
	};

	let row = |item: &crate::ui::uikit::core::Item, in_band: bool| {
		let on = current.as_deref() == Some(item.key.as_str());
		let disabled = item.row.disabled.is_some();
		let key = item.key.clone();
		let point = key.clone();
		let choose = choose.clone();
		let icon = match item.origin {
			Origin::Recent => Some(rsx! {
				Glyph { class: "size-4", {icon_shapes(Icon::Search)} }
			}),
			_ => handlers.get(&item.key).and_then(|(_, icon)| icon.clone()),
		};
		rsx! {
			div {
				key: "{item.key}",
				id: "{id}-{view.index(&item.key)}",
				role: "option",
				"aria-selected": on.to_string(),
				"aria-disabled": disabled.to_string(),
				"data-selected": on.to_string(),
				"data-disabled": disabled.to_string(),
				"data-slot": Slot::FindRow.as_str(),
				"data-key": "{item.key}",
				class: cn!(COMMAND_ITEM, FIND_ROW, if on { "" } else { FIND_ROW_IDLE }, if disabled { "" } else { FIND_ROW_RUNNABLE }),
				onpointermove: move |e: PointerEvent| {
					let at = e.screen_coordinates();
					let at = (at.x, at.y);
					let moved = *pointer.peek() != Some(at);
					pointer.set(Some(at));
					if moved && !on {
						find.write().point(&point);
					}
				},
				onclick: move |_| choose(key.clone()),
				span { class: FIND_ROW_GLYPH, {icon} }
				span { class: FIND_ROW_TEXT,
					span { class: "truncate", {item.row.title.clone()} }
					if let Some(subtitle) = item.row.subtitle.clone() {
						span { class: FIND_ROW_SUBTITLE, {subtitle} }
					}
				}
				if in_band {
					Badge { {item.section.title.clone()} }
				}
				if let Some(keys) = item.keys.clone() {
					Kbd { {keys} }
				}
			}
		}
	};

	let heading = |title: String, count: Option<usize>, section: Option<(String, bool)>| {
		let toggle = section.clone().map(|(s, _)| s);
		rsx! {
			button {
				r#type: "button",
				tabindex: "-1",
				class: cn!(SECTION_LABEL_BASE, SectionLabelTone::Muted.as_class(), FIND_HEADING),
				onclick: move |_| {
					if let Some(section) = &toggle {
						let next = kept.read().toggle(section);
						write_kept(&next);
						kept.set(next);
					}
				},
				span { {title} }
				if let Some(count) = count {
					span { class: FIND_COUNT, "{count}" }
				}
				if let Some((_, folded)) = section {
					Glyph { class: FIND_FOLD, {icon_shapes(if folded { Icon::ChevronRight } else { Icon::ChevronDown })} }
				}
			}
		}
	};

	let current_item = view.current_item().cloned();
	let on_key = {
		let (view, choose) = (view.clone(), choose.clone());
		move |e: KeyboardEvent| {
			let press = find.write().key(&(&e).into(), &view);
			match press {
				Press::Pass => {}
				Press::Held => e.prevent_default(),
				Press::Choose(key) => {
					e.prevent_default();
					choose(key);
				}
			}
		}
	};
	let on_input = {
		let view = view.clone();
		move |e: FormEvent| find.write().type_text(&e.value(), &view)
	};
	rsx! {
		div { "data-slot": Slot::Find.as_str(), class: FIND,
			div { class: FIND_BAR,
				Glyph { class: FIND_BAR_GLYPH, {icon_shapes(Icon::Search)} }
				if let Some(narrowed) = view.narrowed.clone() {
					Badge { {narrowed.title} }
				}
				input {
					role: "combobox",
					"aria-expanded": "true",
					"aria-controls": "{id}-list",
					"aria-activedescendant": current_at.map(|at| format!("{id}-{at}")),
					autocomplete: "off",
					spellcheck: "false",
					value: find.read().text.clone(),
					placeholder: labels.placeholder.clone(),
					class: FIND_INPUT,
					onmounted: move |e| async move {
						// Focus is best-effort: a detached input leaves focus where it was.
						let _ = e.set_focus(true).await;
					},
					oninput: on_input,
					onkeydown: on_key,
				}
			}
			div { id: "{id}-list", role: "listbox", class: FIND_LIST,
				if !view.recent.is_empty() {
					div { "data-slot": Slot::FindSection.as_str(),
						{heading(labels.recent.clone(), None, None)}
						for item in view.recent.iter() {
							{row(item, false)}
						}
					}
				}
				if !view.band.is_empty() {
					div { "data-slot": Slot::FindBand.as_str(), class: FIND_BAND,
						for item in view.band.iter() {
							{row(item, true)}
						}
					}
				}
				div { class: cn!(FIND_SECTIONS, if view.directory { FIND_DIRECTORY } else { "" }),
					for group in view.groups.iter() {
						div { key: "{group.section.id}", "data-slot": Slot::FindSection.as_str(), class: FIND_SECTION,
							{heading(group.section.title.clone(), Some(group.total), Some((group.section.id.clone(), group.folded)))}
							if !group.folded {
								for item in group.items.iter() {
									{row(item, false)}
								}
								if group.items.len() < group.total {
									button {
										r#type: "button",
										tabindex: "-1",
										class: FIND_MORE,
										onclick: {
											let section = group.section.id.clone();
											move |_| find.write().narrow_to(&section)
										},
										{labels.all.clone()}
										" "
										span { class: "tabular-nums", "{group.total}" }
										Glyph { class: "size-3.5", {icon_shapes(Icon::ChevronRight)} }
									}
								}
							}
						}
					}
				}
				if view.flat.is_empty() && view.groups.is_empty() {
					p { class: FIND_EMPTY, {labels.empty.clone()} }
				}
			}
			div { "data-slot": Slot::FindFooter.as_str(), class: FIND_FOOTER,
				span { class: FIND_HINT,
					Kbd { "↑↓" }
					{labels.r#move.clone()}
				}
				if let Some(item) = current_item {
					span { class: cn!(FIND_HINT, "min-w-0", if item.row.disabled.is_some() { FIND_HINT_WARN } else { "" }),
						Kbd { "↵" }
						span { class: "truncate", {item.row.disabled.clone().unwrap_or(item.section.verb.clone())} }
					}
				}
				if !view.band.is_empty() {
					span { class: FIND_HINT,
						Kbd { "Tab" }
						{labels.jump.clone()}
					}
				}
				span { class: cn!(FIND_HINT, "ml-auto"),
					Kbd { "esc" }
					{labels.close.clone()}
				}
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use std::sync::atomic::{AtomicUsize, Ordering};

	use super::*;
	use crate::ui::{
		keymap::Chord,
		uikit::dioxus::test_util::{Harness, render},
	};

	const SLASH: Trigger = Trigger {
		other: Chord { key: "/", .. },
		mac: Chord { key: "/", .. },
	};

	static RAN: AtomicUsize = AtomicUsize::new(0);

	#[component]
	fn Owner() -> Element {
		let row = |id: &str, title: &str, disabled: Option<&str>| FindRow {
			id: id.into(),
			title: title.into(),
			subtitle: None,
			keywords: vec!["тикер".into()],
			icon: None,
			binding: None,
			disabled: disabled.map(Into::into),
			run: EventHandler::new(|_| {
				RAN.fetch_add(1, Ordering::SeqCst);
			}),
		};
		use_section(
			FindSection {
				id: "places".into(),
				title: "Places".into(),
				prefix: "place".into(),
				verb: "Open".into(),
			},
			vec![row("1", "Aquafix", None), row("2", "Chauffage", Some("Removed"))],
		);
		rsx! {}
	}

	fn app() -> Element {
		rsx! {
			FindProvider { on: SLASH,
				Owner {}
				FindField { class: "w-72" }
			}
		}
	}

	#[test]
	fn the_field_is_a_button_with_the_placeholder_and_the_keys_and_opens_the_search() {
		let html = render(app);
		assert!(html.contains("data-slot=\"find-field\""), "{html}");
		assert!(html.contains("Search everything"), "{html}");
		assert!(html.contains("&gt;/&lt;/kbd&gt;") || html.contains(">/</kbd>"), "{html}");
		assert!(html.contains("w-72"), "{html}");
		assert!(!html.contains("role=\"dialog\""), "{html}");

		let mut h = Harness::new(app);
		let field = h.listening("click")[0];
		h.click(field);
		let html = h.html();
		assert!(html.contains("role=\"dialog\""), "{html}");
		assert!(html.contains("role=\"combobox\""), "{html}");
	}

	// One test: the counter is shared, and tests run in parallel.
	#[test]
	fn typing_narrows_enter_runs_the_row_and_closes_and_a_disabled_row_does_not_run() {
		RAN.store(0, Ordering::SeqCst);
		let mut h = Harness::new(app);
		let field = h.listening("click")[0];
		h.click(field);
		let input = h.listening("input")[0];
		h.input(input, "aqua");
		let html = h.html();
		assert!(html.contains("Aquafix"), "{html}");
		assert!(!html.contains("Chauffage"), "{html}");
		h.key(input, Key::Enter);
		assert_eq!(RAN.load(Ordering::SeqCst), 1);
		assert!(!h.html().contains("role=\"dialog\""), "{}", h.html());

		h.click(field);
		let input = *h.listening("input").last().expect("the search reopened");
		h.input(input, "chauffage");
		h.key(input, Key::Enter);
		assert_eq!(RAN.load(Ordering::SeqCst), 1, "a disabled row does not run");
		assert!(h.html().contains("Removed"), "the footer says why: {}", h.html());
	}
}
