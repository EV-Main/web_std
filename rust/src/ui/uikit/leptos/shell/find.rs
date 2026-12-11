pub use ev_lib_classes::FindLabels;
use ev_lib_classes::Icon;
use leptos::prelude::*;

pub use crate::ui::uikit::core::FindSection;
use crate::{
	cn,
	ui::{
		keymap::{Platform, Trigger},
		uikit::{
			core::{Bound, Chosen, Entry, Find, Item, Kept, Origin, Press, RowData, View},
			host::now_ms,
			leptos::{
				Badge, COMMAND_ITEM, Dialog, DialogContent, DialogTitle, FIND, FIND_BAND, FIND_BAR, FIND_BAR_GLYPH, FIND_CONTENT, FIND_COUNT, FIND_DIRECTORY, FIND_EMPTY, FIND_FIELD,
				FIND_FIELD_PLACEHOLDER, FIND_FOLD, FIND_FOOTER, FIND_HEADING, FIND_HINT, FIND_HINT_WARN, FIND_INPUT, FIND_LIST, FIND_MORE, FIND_ROW, FIND_ROW_GLYPH, FIND_ROW_IDLE,
				FIND_ROW_RUNNABLE, FIND_ROW_SUBTITLE, FIND_ROW_TEXT, FIND_SECTION, FIND_SECTIONS, Kbd, SECTION_LABEL_BASE, SectionLabelTone, Slot,
				icon_button::Glyph,
				primitives::{icon_shapes, use_stable_id},
			},
		},
	},
};

/// One result of a [`FindSection`]. Mirrors the TS `FindRow`.
#[derive(Clone)]
pub struct FindRow {
	/// Unique in its section and stable: use counts are kept by it.
	pub id: String,
	pub title: String,
	pub subtitle: Option<String>,
	/// Matched besides the title, weaker.
	pub keywords: Vec<String>,
	pub icon: Option<ViewFn>,
	/// The keymap leaf doing the same: its keycaps show here, and its own row is dropped.
	pub binding: Option<String>,
	/// Why it can't run now: the footer says it in place of the verb.
	pub disabled: Option<String>,
	pub run: Callback<()>,
}

type Registered = Vec<(usize, FindSection, Vec<FindRow>)>;

#[derive(Clone, Copy)]
struct Ctx {
	entries: RwSignal<Registered>,
	open: RwSignal<bool>,
	labels: StoredValue<FindLabels>,
	on: Trigger,
	next: StoredValue<usize>,
}

fn use_find(hook: &str) -> Ctx {
	use_context::<Ctx>().unwrap_or_else(|| panic!("{hook} needs a FindProvider above it"))
}

/// Contributes `section` and its rows to the page's search while the calling component is mounted.
/// The rows' order is the owner's ranking among equal matches. Mirrors the TS `useSection`.
pub fn use_section(section: FindSection, rows: impl Into<Signal<Vec<FindRow>>>) {
	let ctx = use_find("use_section");
	let key = ctx.next.get_value();
	ctx.next.set_value(key + 1);
	let rows = rows.into();
	Effect::new(move |_| {
		let rows = rows.get();
		let section = section.clone();
		ctx.entries.update(|all| match all.iter_mut().find(|(k, ..)| *k == key) {
			Some(slot) => *slot = (key, section, rows),
			None => all.push((key, section, rows)),
		});
	});
	on_cleanup(move || {
		// None when the provider went first, taking the registry with it.
		let _ = ctx.entries.try_update(|all| all.retain(|(k, ..)| *k != key));
	});
}

/// The page's search: every [`use_section`]'s rows and every key bound at the page's root, each
/// scope of the keymap a section. `on` opens and closes it, bound at the root: a Rust page's keymap
/// has no leader. Mirrors the TS `FindProvider`.
#[component]
pub fn FindProvider(on: Trigger, #[prop(optional)] labels: FindLabels, children: Children) -> impl IntoView {
	let open = RwSignal::new(false);
	let title = labels.title.clone();
	provide_context(Ctx {
		entries: RwSignal::new(Vec::new()),
		open,
		labels: StoredValue::new(labels),
		on,
		next: StoredValue::new(0),
	});
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		use crate::ui::{
			keymap::{Binding, Node},
			uikit::{
				core::FIND_LEAF,
				leptos::{Leaf, Where, use_binding},
			},
		};
		let title = title.clone();
		use_binding(
			move || Binding {
				on,
				node: Node::Run {
					id: FIND_LEAF.into(),
					command: Leaf::new(title.clone(), move || open.update(|o| *o = !*o)),
				},
			},
			Signal::derive_local(|| Some(Where::Root)),
		);
	}
	let title_id = use_stable_id("find-title");
	let title = StoredValue::new(title);
	view! {
		{children()}
		<Dialog
			open=Signal::derive(move || open.get())
			on_open_change=Callback::new(move |next| open.set(next))
		>
			<DialogContent show_close_button=false aria_labelledby=title_id.clone() class=FIND_CONTENT>
				<DialogTitle id=title_id.clone() class="sr-only">
					{title.get_value()}
				</DialogTitle>
				<FindBody />
			</DialogContent>
		</Dialog>
	}
}

/// The top bar's field: a button dressed as the search, opening it, its keys beside. Mirrors the TS
/// `FindField`; the keys read "Ctrl+…" on the server and the first client render, so the two agree.
#[component]
pub fn FindField(#[prop(optional, into)] class: String) -> impl IntoView {
	let ctx = use_find("FindField");
	let platform = RwSignal::new(Platform::Other);
	// Read after mount, so the server render and the first client render agree.
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	Effect::new(move |_| platform.set(Platform::current()));
	view! {
		<button
			type="button"
			class=cn!(FIND_FIELD, class)
			data-slot=Slot::FindField.as_str()
			on:click=move |_| ctx.open.set(true)
		>
			<Glyph class="size-4">{icon_shapes(Icon::Search)}</Glyph>
			<span class=FIND_FIELD_PLACEHOLDER>{ctx.labels.with_value(|l| l.placeholder.clone())}</span>
			<Kbd>{move || ctx.on.render(platform.get())}</Kbd>
		</button>
	}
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
fn FindBody() -> impl IntoView {
	let ctx = use_find("FindBody");
	let labels = ctx.labels.get_value();
	let kept = RwSignal::new(read_kept());
	let find = RwSignal::new(Find::default());
	let pointer = StoredValue::new(None::<(i32, i32)>);
	let id = use_stable_id("find");
	let view = Memo::new(move |_| {
		let entries: Vec<Entry> = ctx.entries.with(|all| {
			all.iter()
				.map(|(_, section, rows)| Entry {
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
				})
				.collect()
		});
		let labels = ctx.labels.get_value();
		find.with(|f| kept.with(|k| f.view(&entries, &bound_now(), k, &labels, clock())))
	});
	let registered = move |key: &str| {
		ctx.entries.with_untracked(|all| {
			all.iter()
				.flat_map(|(_, section, rows)| rows.iter().map(move |r| (section, r)))
				.find(|(section, r)| format!("{}/{}", section.id, r.id) == key)
				.map(|(_, r)| r.clone())
		})
	};
	let keep = move |next: Kept| {
		write_kept(&next);
		kept.set(next);
	};
	let choose = move |key: String| {
		let chosen = find
			.try_update(|f| f.choose(&key, &view.get_untracked(), &kept.get_untracked(), clock()))
			.expect("the search is open");
		if let Chosen::Run { kept: next, origin } = chosen {
			keep(next);
			ctx.open.set(false);
			match origin {
				Origin::Row => registered(&key).expect("a row's run is registered with it").run.run(()),
				Origin::Leaf(leaf) => run_leaf(&leaf),
				Origin::Recent => unreachable!("a recent search is typed again, not run"),
			}
		}
	};
	let input = NodeRef::<leptos::html::Input>::new();
	#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
	{
		Effect::new(move |_| {
			if let Some(el) = input.get() {
				// Focus is best-effort: a detached input leaves focus where it was.
				let _ = el.focus();
			}
		});
		let id = id.clone();
		Effect::new(move |_| {
			let at = view.with(|v| v.current.as_deref().map(|k| v.index(k)));
			if let Some(at) = at {
				let row = web_sys::window().and_then(|w| w.document()).and_then(|d| d.get_element_by_id(&format!("{id}-{at}")));
				if let Some(row) = row {
					let options = web_sys::ScrollIntoViewOptions::new();
					options.set_block(web_sys::ScrollLogicalPosition::Nearest);
					row.scroll_into_view_with_scroll_into_view_options(&options);
				}
			}
		});
	}

	let row = {
		let id = id.clone();
		move |v: &View, item: &Item, in_band: bool| {
			let on = v.current.as_deref() == Some(item.key.as_str());
			let disabled = item.row.disabled.is_some();
			let key = item.key.clone();
			let point = key.clone();
			let icon = match item.origin {
				Origin::Recent => Some(view! { <Glyph class="size-4">{icon_shapes(Icon::Search)}</Glyph> }.into_any()),
				_ => registered(&item.key).and_then(|r| r.icon).map(|i| i.run()),
			};
			let section_title = item.section.title.clone();
			view! {
				<div
					id=format!("{id}-{}", v.index(&item.key))
					role="option"
					aria-selected=on.to_string()
					aria-disabled=disabled.to_string()
					data-selected=on.to_string()
					data-disabled=disabled.to_string()
					data-slot=Slot::FindRow.as_str()
					data-key=item.key.clone()
					class=cn!(
						COMMAND_ITEM, FIND_ROW, if on { "" } else { FIND_ROW_IDLE }, if disabled { "" } else { FIND_ROW_RUNNABLE }
					)
					on:pointermove=move |e| {
						let at = (e.screen_x(), e.screen_y());
						let moved = pointer.get_value() != Some(at);
						pointer.set_value(Some(at));
						if moved && !on {
							find.update(|f| f.point(&point));
						}
					}
					on:click=move |_| choose(key.clone())
				>
					<span class=FIND_ROW_GLYPH>{icon}</span>
					<span class=FIND_ROW_TEXT>
						<span class="truncate">{item.row.title.clone()}</span>
						{item.row.subtitle.clone().map(|s| view! { <span class=FIND_ROW_SUBTITLE>{s}</span> })}
					</span>
					{in_band.then(|| view! { <Badge>{section_title}</Badge> })}
					{item.keys.clone().map(|k| view! { <Kbd>{k}</Kbd> })}
				</div>
			}
			.into_any()
		}
	};

	let heading = move |title: String, count: Option<usize>, section: Option<(String, bool)>| {
		let toggle = section.clone().map(|(s, _)| s);
		view! {
			<button
				type="button"
				tabindex="-1"
				class=cn!(SECTION_LABEL_BASE, SectionLabelTone::Muted.as_class(), FIND_HEADING)
				on:click=move |_| {
					if let Some(section) = &toggle {
						keep(kept.get_untracked().toggle(section));
					}
				}
			>
				<span>{title}</span>
				{count.map(|c| view! { <span class=FIND_COUNT>{c}</span> })}
				{section
					.map(|(_, folded)| {
						view! {
							<Glyph class=FIND_FOLD>
								{icon_shapes(if folded { Icon::ChevronRight } else { Icon::ChevronDown })}
							</Glyph>
						}
					})}
			</button>
		}
		.into_any()
	};

	let list = {
		let labels = labels.clone();
		move || {
			let v = view.get();
			let row = row.clone();
			view! {
				{(!v.recent.is_empty())
					.then(|| {
						view! {
							<div data-slot=Slot::FindSection
								.as_str()>
								{heading(labels.recent.clone(), None, None)}
								{v.recent.iter().map(|i| row(&v, i, false)).collect_view()}
							</div>
						}
					})}
				{(!v.band.is_empty())
					.then(|| {
						view! {
							<div data-slot=Slot::FindBand.as_str() class=FIND_BAND>
								{v.band.iter().map(|i| row(&v, i, true)).collect_view()}
							</div>
						}
					})}
				<div class=cn!(
					FIND_SECTIONS, if v.directory { FIND_DIRECTORY } else { "" }
				)>
					{v
						.groups
						.iter()
						.map(|g| {
							let section = g.section.id.clone();
							view! {
								<div data-slot=Slot::FindSection.as_str() class=FIND_SECTION>
									{heading(
										g.section.title.clone(),
										Some(g.total),
										Some((g.section.id.clone(), g.folded)),
									)}
									{(!g.folded)
										.then(|| {
											view! {
												{g.items.iter().map(|i| row(&v, i, false)).collect_view()}
												{(g.items.len() < g.total)
													.then(|| {
														view! {
															<button
																type="button"
																tabindex="-1"
																class=FIND_MORE
																on:click=move |_| find.update(|f| f.narrow_to(&section))
															>
																{labels.all.clone()}
																" "
																<span class="tabular-nums">{g.total}</span>
																<Glyph class="size-3.5">{icon_shapes(Icon::ChevronRight)}</Glyph>
															</button>
														}
													})}
											}
										})}
								</div>
							}
								.into_any()
						})
						.collect_view()}
				</div>
				{(v.flat.is_empty() && v.groups.is_empty())
					.then(|| view! { <p class=FIND_EMPTY>{labels.empty.clone()}</p> })}
			}
			.into_any()
		}
	};

	let footer = {
		let labels = labels.clone();
		move || {
			let v = view.get();
			let current = v.current_item().cloned();
			view! {
				<span class=FIND_HINT>
					<Kbd>"↑↓"</Kbd>
					{labels.r#move.clone()}
				</span>
				{current
					.map(|item| {
						view! {
							<span class=cn!(
								FIND_HINT, "min-w-0", if item.row.disabled.is_some() { FIND_HINT_WARN } else { "" }
							)>
								<Kbd>"↵"</Kbd>
								<span class="truncate">
									{item.row.disabled.clone().unwrap_or(item.section.verb.clone())}
								</span>
							</span>
						}
					})}
				{(!v.band.is_empty())
					.then(|| {
						view! {
							<span class=FIND_HINT>
								<Kbd>"Tab"</Kbd>
								{labels.jump.clone()}
							</span>
						}
					})}
				<span class=cn!(FIND_HINT, "ml-auto")>
					<Kbd>"esc"</Kbd>
					{labels.close.clone()}
				</span>
			}
			.into_any()
		}
	};

	let active = {
		let id = id.clone();
		move || view.with(|v| v.current.as_deref().map(|k| format!("{id}-{}", v.index(k))))
	};
	view! {
		<div data-slot=Slot::Find.as_str() class=FIND>
			<div class=FIND_BAR>
				<Glyph class=FIND_BAR_GLYPH>{icon_shapes(Icon::Search)}</Glyph>
				{move || view.with(|v| v.narrowed.clone()).map(|n| view! { <Badge>{n.title}</Badge> })}
				<input
					node_ref=input
					role="combobox"
					aria-expanded="true"
					aria-controls=format!("{id}-list")
					aria-activedescendant=active
					autocomplete="off"
					spellcheck="false"
					prop:value=move || find.with(|f| f.text.clone())
					placeholder=labels.placeholder.clone()
					class=FIND_INPUT
					on:input=move |e| {
						let raw = event_target_value(&e);
						find.update(|f| f.type_text(&raw, &view.get_untracked()));
					}
					on:keydown=move |e| {
						let press = find
							.try_update(|f| f.key(&(&e).into(), &view.get_untracked()))
							.expect("the search is open");
						match press {
							Press::Pass => {}
							Press::Held => e.prevent_default(),
							Press::Choose(key) => {
								e.prevent_default();
								choose(key);
							}
						}
					}
				/>
			</div>
			<div id=format!("{id}-list") role="listbox" class=FIND_LIST>
				{list}
			</div>
			<div data-slot=Slot::FindFooter.as_str() class=FIND_FOOTER>
				{footer}
			</div>
		</div>
	}
}
