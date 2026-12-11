//! The page's search (`FindProvider`): what owners registered and every key bound now, ranked, as the
//! open dialog shows it, and its keys. The twin of find.tsx's `arrange`; tests/fixtures/find/ pins both.

use std::collections::{BTreeMap, HashSet};

use ev_lib_classes::FindLabels;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use crate::ui::keymap::KeyInput;

/// The keymap leaf that opens and closes the search: its own row is never shown.
pub(crate) const FIND_LEAF: &str = "find";

#[cfg(all(target_arch = "wasm32", feature = "wasm"))]
pub(crate) const STORE: &str = "ev-find";

const RECENT: usize = 5;
/// Rows a section shows unless narrowed to or named by the query; on an empty query, fewer.
const SHOWN: usize = 8;
const DIRECTORY: usize = 3;
const BAND: usize = 4;
const DAY_MS: f64 = 86_400_000.0;
/// A group of results, declared once by its owner. Mirrors the TS `FindSection`.
#[derive(Clone, Debug, PartialEq)]
pub struct FindSection {
	/// Stable across languages: folds and use counts are kept by it.
	pub id: String,
	pub title: String,
	/// Typed first, narrows to this section: a word followed by a space, a sign (`>`) alone.
	pub prefix: String,
	/// What ↵ does to its rows, in the footer.
	pub verb: String,
}

/// A port's `FindRow` short of its icon and what it runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowData {
	pub id: String,
	pub title: String,
	pub subtitle: Option<String>,
	pub keywords: Vec<String>,
	pub binding: Option<String>,
	pub disabled: Option<String>,
}

/// One owner's section and rows, in the order owners registered.
pub(crate) struct Entry {
	pub section: FindSection,
	pub rows: Vec<RowData>,
}

/// A leaf bound now, and the labels and keys of the scopes that hold it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bound {
	pub id: String,
	pub label: String,
	pub sequence: String,
	pub labels: Vec<String>,
	pub keys: Vec<String>,
}

/// What the page remembers between openings; the TS twin's `localStorage["ev-find"]`, same shape.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
pub(crate) struct Kept {
	/// By `<section>/<row>`: runs, and the last one's time in ms.
	pub uses: BTreeMap<String, (u64, f64)>,
	/// What was typed when a row ran, newest first.
	pub recent: Vec<String>,
	pub folded: Vec<String>,
}

impl Kept {
	pub fn toggle(&self, section: &str) -> Self {
		let mut next = self.clone();
		match next.folded.iter().position(|f| f == section) {
			Some(at) => {
				next.folded.remove(at);
			}
			None => next.folded.push(section.to_owned()),
		}
		next
	}
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Section {
	pub id: String,
	pub title: String,
	pub prefix: String,
	pub verb: String,
	order: i64,
}

/// What choosing a row does beside closing: run the owner's handler, a key's leaf, or search again.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Origin {
	Row,
	Leaf(String),
	Recent,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Item {
	/// `<section>/<row>`.
	pub key: String,
	pub section: Section,
	pub row: RowData,
	pub keys: Option<String>,
	pub origin: Origin,
	q: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
	pub section: Section,
	pub items: Vec<Item>,
	pub total: usize,
	pub folded: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct View {
	sections: Vec<Section>,
	pub narrowed: Option<Section>,
	/// The empty search, nothing narrowed: the sections laid out side by side.
	pub directory: bool,
	pub recent: Vec<Item>,
	pub band: Vec<Item>,
	pub groups: Vec<Group>,
	/// Every key ↑↓ walks, in order.
	pub flat: Vec<String>,
	pub current: Option<String>,
}

impl View {
	pub fn item(&self, key: &str) -> Option<&Item> {
		self.recent.iter().chain(&self.band).chain(self.groups.iter().flat_map(|g| &g.items)).find(|i| i.key == key)
	}

	/// Its place in `flat`, which names its element.
	pub fn index(&self, key: &str) -> usize {
		self.flat.iter().position(|k| k == key).expect("a shown row is in flat")
	}

	pub fn current_item(&self) -> Option<&Item> {
		self.current.as_deref().and_then(|k| self.item(k))
	}

	pub fn in_band(&self, key: &str) -> bool {
		self.band.iter().any(|i| i.key == key)
	}
}

pub(crate) fn fold(s: &str) -> String {
	s.nfd().filter(|c| !is_combining_mark(*c)).collect::<String>().to_lowercase()
}

/// How well a folded `term` matches a folded `text`: all of it 1, its start .85, a word's start .7, inside .5, its letters in order .2.
fn tier(term: &str, text: &str) -> f64 {
	if text == term {
		return 1.0;
	}
	if text.starts_with(term) {
		return 0.85;
	}
	if text.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(term)) {
		return 0.7;
	}
	if text.contains(term) {
		return 0.5;
	}
	// shortcut: letters in order, no edit distance; a typo that reorders letters misses
	let term: Vec<char> = term.chars().collect();
	if term.len() < 3 {
		return 0.0;
	}
	let mut i = 0;
	for c in text.chars() {
		if i < term.len() && c == term[i] {
			i += 1;
		}
	}
	if i == term.len() { 0.2 } else { 0.0 }
}

/// Every word must match the title or a keyword (worth .6: a keyword never leads alone), the weakest counts; the whole query against the title first.
fn quality(query: &str, title: &str, extra: &[String]) -> f64 {
	let whole = tier(query, title);
	if whole >= 0.85 {
		return whole;
	}
	let mut q: f64 = 1.0;
	for term in query.split_whitespace() {
		let best = extra.iter().map(|k| tier(term, k) * 0.6).fold(tier(term, title), f64::max);
		if best == 0.0 {
			return 0.0;
		}
		q = q.min(best);
	}
	whole.max(q)
}

fn is_sign(prefix: &str) -> bool {
	!prefix.chars().any(char::is_alphanumeric)
}

/// What a key in the open search did.
#[derive(Debug, PartialEq)]
pub(crate) enum Press {
	/// Not the search's: the input keeps it.
	Pass,
	/// Moved or narrowed: kept from the input.
	Held,
	/// ↵ on this row.
	Choose(String),
}

#[derive(Debug, PartialEq)]
pub(crate) enum Chosen {
	/// A disabled row: nothing runs.
	Nothing,
	/// A recent search, typed again.
	Again,
	/// Close, keep `kept`, and run it.
	Run { kept: Kept, origin: Origin },
}

/// The open search: what is typed, the section it is narrowed to, the row ↑↓ or the pointer chose.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Find {
	pub text: String,
	pub narrow: Option<String>,
	active: Option<String>,
}

impl Find {
	pub fn view(&self, entries: &[Entry], bound: &[Bound], kept: &Kept, labels: &FindLabels, now_ms: f64) -> View {
		let mut sections: Vec<Section> = Vec::new();
		let mut rows: Vec<Item> = Vec::new();
		let mut seen = HashSet::new();
		let mut add = |s: &FindSection, row: RowData, keys: Option<String>, origin: Origin| {
			let section = match sections.iter().find(|o| o.id == s.id) {
				Some(section) => section.clone(),
				None => {
					if let Some(clash) = sections.iter().find(|o| o.prefix == s.prefix) {
						panic!("Find: sections \"{}\" and \"{}\" share the prefix \"{}\"", clash.id, s.id, s.prefix);
					}
					let section = Section {
						id: s.id.clone(),
						title: s.title.clone(),
						prefix: s.prefix.clone(),
						verb: s.verb.clone(),
						order: sections.len() as i64,
					};
					sections.push(section.clone());
					section
				}
			};
			let key = format!("{}/{}", s.id, row.id);
			assert!(seen.insert(key.clone()), "Find: two rows are {key}");
			rows.push(Item {
				key,
				section,
				row,
				keys,
				origin,
				q: 1.0,
			});
		};
		let mut named = HashSet::new();
		for entry in entries {
			for row in &entry.rows {
				if let Some(b) = &row.binding {
					named.insert(b.clone());
				}
				let keys = row.binding.as_ref().and_then(|b| bound.iter().find(|l| &l.id == b)).map(|l| l.sequence.clone());
				add(&entry.section, row.clone(), keys, Origin::Row);
			}
		}
		for leaf in bound {
			if leaf.id == FIND_LEAF || named.contains(&leaf.id) {
				continue;
			}
			let section = if leaf.labels.is_empty() {
				FindSection {
					id: "keys".into(),
					title: labels.actions.clone(),
					prefix: ">".into(),
					verb: labels.run.clone(),
				}
			} else {
				FindSection {
					id: format!("keys:{}", leaf.keys.concat()),
					title: leaf.labels.join(" › "),
					prefix: leaf.keys.concat(),
					verb: labels.run.clone(),
				}
			};
			let row = RowData {
				id: leaf.id.clone(),
				title: leaf.label.clone(),
				subtitle: None,
				keywords: Vec::new(),
				binding: None,
				disabled: None,
			};
			add(&section, row, Some(leaf.sequence.clone()), Origin::Leaf(leaf.id.clone()));
		}

		let narrowed = self.narrow.as_ref().and_then(|n| sections.iter().find(|s| &s.id == n)).cloned();
		let query = fold(self.text.trim());
		let directory = query.is_empty() && narrowed.is_none();
		let boost = |key: &str| {
			kept.uses.get(key).map_or(0.0, |&(count, last)| {
				(0.03 * ((1.0 + count as f64).log2() + (1.0 - (now_ms - last) / DAY_MS / 30.0).max(0.0))).min(0.06)
			})
		};
		let mut scored: Vec<Item> = rows
			.into_iter()
			.filter(|r| narrowed.as_ref().is_none_or(|n| r.section.id == n.id))
			.map(|mut r| {
				if !query.is_empty() {
					let extra: Vec<String> = std::iter::once(r.row.subtitle.as_deref().unwrap_or(""))
						.chain(r.row.keywords.iter().map(String::as_str))
						.map(fold)
						.collect();
					r.q = quality(&query, &fold(&r.row.title), &extra);
				}
				r
			})
			.filter(|r| r.q > 0.0)
			.collect();
		let rank = |a: &Item, b: &Item| (b.q + boost(&b.key)).partial_cmp(&(a.q + boost(&a.key))).expect("scores are finite");
		if !query.is_empty() {
			scored.sort_by(rank);
		}

		let mut band: Vec<Item> = if query.is_empty() || narrowed.is_some() {
			Vec::new()
		} else {
			let mut b: Vec<Item> = scored.iter().filter(|r| r.q >= 0.5).cloned().collect();
			b.sort_by(|a, b| (b.q == 1.0).cmp(&(a.q == 1.0)).then_with(|| rank(a, b)).then_with(|| a.section.order.cmp(&b.section.order)));
			b.truncate(BAND);
			b
		};
		if !(band.len() >= 2 || band.first().is_some_and(|r| r.q == 1.0)) {
			band.clear();
		}
		let in_band: HashSet<String> = band.iter().map(|r| r.key.clone()).collect();

		let titled = |s: &Section| if query.is_empty() { 0.0 } else { tier(&query, &fold(&s.title)) };
		let folded: HashSet<&str> = kept.folded.iter().map(String::as_str).collect();
		let mut groups: Vec<Group> = sections
			.iter()
			.map(|section| {
				let all: Vec<Item> = scored.iter().filter(|r| r.section.id == section.id && !in_band.contains(&r.key)).cloned().collect();
				let limit = if narrowed.is_some() || titled(section) >= 0.5 {
					all.len()
				} else if directory {
					DIRECTORY
				} else {
					SHOWN
				};
				let total = all.len();
				Group {
					section: section.clone(),
					items: all.into_iter().take(limit).collect(),
					total,
					folded: folded.contains(section.id.as_str()),
				}
			})
			.filter(|g| g.total > 0)
			.collect();
		let lead = |g: &Group| g.items.first().map_or(0.0, |i| i.q);
		groups.sort_by(|a, b| {
			titled(&b.section)
				.partial_cmp(&titled(&a.section))
				.expect("scores are finite")
				.then_with(|| lead(b).partial_cmp(&lead(a)).expect("scores are finite"))
				.then_with(|| a.section.order.cmp(&b.section.order))
		});

		let recent_section = Section {
			id: "recent".into(),
			title: labels.recent.clone(),
			prefix: String::new(),
			verb: labels.again.clone(),
			order: -1,
		};
		let recent: Vec<Item> = if directory {
			kept.recent
				.iter()
				.map(|r| Item {
					key: format!("recent/{r}"),
					section: recent_section.clone(),
					row: RowData {
						id: r.clone(),
						title: r.clone(),
						subtitle: None,
						keywords: Vec::new(),
						binding: None,
						disabled: None,
					},
					keys: None,
					origin: Origin::Recent,
					q: 1.0,
				})
				.collect()
		} else {
			Vec::new()
		};
		let flat: Vec<&Item> = recent.iter().chain(&band).chain(groups.iter().filter(|g| !g.folded).flat_map(|g| &g.items)).collect();
		let chosen = self.active.as_ref().and_then(|a| flat.iter().find(|r| &r.key == a));
		let current = chosen
			.or_else(|| {
				if query.is_empty() {
					None
				} else {
					flat.iter().find(|r| r.row.disabled.is_none()).or(flat.first())
				}
			})
			.map(|r| r.key.clone());
		let flat = flat.into_iter().map(|r| r.key.clone()).collect();
		View {
			sections,
			narrowed,
			directory,
			recent,
			band,
			groups,
			flat,
			current,
		}
	}

	pub fn type_text(&mut self, raw: &str, view: &View) {
		self.active = None;
		if self.narrow.is_none() {
			let into = view
				.sections
				.iter()
				.filter(|s| {
					if is_sign(&s.prefix) {
						raw.starts_with(&s.prefix)
					} else {
						raw.starts_with(&format!("{} ", s.prefix))
					}
				})
				.max_by_key(|s| s.prefix.len());
			if let Some(into) = into {
				self.narrow = Some(into.id.clone());
				self.text = raw[into.prefix.len()..].trim_start().to_owned();
				return;
			}
		}
		self.text = raw.to_owned();
	}

	/// The pointer moved onto `key`.
	pub fn point(&mut self, key: &str) {
		self.active = Some(key.to_owned());
	}

	/// A section's "All N" foot.
	pub fn narrow_to(&mut self, section: &str) {
		self.narrow = Some(section.to_owned());
		self.active = None;
	}

	pub fn key(&mut self, key: &KeyInput, view: &View) -> Press {
		let at = view.current.as_ref().map(|c| view.index(c) as isize);
		let len = view.flat.len() as isize;
		let mut go = |i: isize| {
			if len > 0 {
				self.active = Some(view.flat[((i % len + len) % len) as usize].clone());
			}
		};
		match key.key.as_str() {
			"ArrowDown" => {
				go(at.map_or(0, |a| a + 1));
				Press::Held
			}
			"ArrowUp" => {
				go(at.map_or(-1, |a| a - 1));
				Press::Held
			}
			"Tab" => {
				if view.band.is_empty() {
					return Press::Pass;
				}
				let to = if view.current.as_ref().is_some_and(|c| view.in_band(c)) {
					view.flat.iter().find(|k| !view.in_band(k) && view.recent.iter().all(|r| &r.key != *k)).cloned()
				} else {
					Some(view.band[0].key.clone())
				};
				if to.is_some() {
					self.active = to;
				}
				Press::Held
			}
			"Enter" => view.current.clone().map_or(Press::Held, Press::Choose),
			"Backspace" if self.text.is_empty() && self.narrow.is_some() => {
				self.narrow = None;
				self.active = None;
				Press::Held
			}
			_ => Press::Pass,
		}
	}

	pub fn choose(&mut self, key: &str, view: &View, kept: &Kept, now_ms: f64) -> Chosen {
		let item = view.item(key).expect("a chosen row is shown");
		if item.row.disabled.is_some() {
			return Chosen::Nothing;
		}
		if item.origin == Origin::Recent {
			self.text = item.row.title.clone();
			return Chosen::Again;
		}
		let typed = self.text.trim();
		let mut next = kept.clone();
		let count = kept.uses.get(key).map_or(0, |u| u.0);
		next.uses.insert(key.to_owned(), (count + 1, now_ms));
		if !typed.is_empty() {
			let folded = fold(typed);
			next.recent = std::iter::once(typed.to_owned())
				.chain(kept.recent.iter().filter(|r| fold(r) != folded).cloned())
				.take(RECENT)
				.collect();
		}
		Chosen::Run {
			kept: next,
			origin: item.origin.clone(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[derive(serde::Deserialize)]
	struct Fixture {
		now: f64,
		entries: Vec<FixtureEntry>,
		cases: Vec<Case>,
	}

	#[derive(serde::Deserialize)]
	struct Case {
		name: String,
		#[serde(default)]
		bound: Vec<FixtureBound>,
		#[serde(default)]
		kept: Option<Kept>,
		#[serde(default)]
		typed: Vec<String>,
		#[serde(default)]
		keys: Vec<String>,
		expect: Expect,
	}

	#[derive(serde::Deserialize)]
	struct FixtureEntry {
		section: FixtureSection,
		rows: Vec<FixtureRow>,
	}

	#[derive(serde::Deserialize)]
	struct FixtureSection {
		id: String,
		title: String,
		prefix: String,
		verb: String,
	}

	#[derive(serde::Deserialize)]
	struct FixtureRow {
		id: String,
		title: String,
		subtitle: Option<String>,
		#[serde(default)]
		keywords: Vec<String>,
		binding: Option<String>,
		disabled: Option<String>,
	}

	#[derive(serde::Deserialize)]
	struct FixtureBound {
		id: String,
		label: String,
		sequence: String,
		labels: Vec<String>,
		keys: Vec<String>,
	}

	#[derive(Debug, PartialEq, serde::Deserialize)]
	struct Expect {
		narrow: Option<String>,
		text: String,
		recent: Vec<String>,
		band: Vec<String>,
		groups: Vec<ExpectGroup>,
		current: Option<String>,
	}

	#[derive(Debug, PartialEq, serde::Deserialize)]
	struct ExpectGroup {
		section: String,
		items: Vec<String>,
		total: usize,
	}

	#[test]
	fn the_fixture_ranks_as_ts_does() {
		let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../tests/fixtures/find/find.json")).expect("the fixture is checked in");
		let fixture: Fixture = serde_json::from_str(&raw).expect("the fixture parses");
		let labels = FindLabels::default();
		let entries: Vec<Entry> = fixture
			.entries
			.into_iter()
			.map(|e| Entry {
				section: FindSection {
					id: e.section.id,
					title: e.section.title,
					prefix: e.section.prefix,
					verb: e.section.verb,
				},
				rows: e
					.rows
					.into_iter()
					.map(|r| RowData {
						id: r.id,
						title: r.title,
						subtitle: r.subtitle,
						keywords: r.keywords,
						binding: r.binding,
						disabled: r.disabled,
					})
					.collect(),
			})
			.collect();
		for case in fixture.cases {
			let bound: Vec<Bound> = case
				.bound
				.into_iter()
				.map(|b| Bound {
					id: b.id,
					label: b.label,
					sequence: b.sequence,
					labels: b.labels,
					keys: b.keys,
				})
				.collect();
			let kept = case.kept.unwrap_or_default();
			let mut find = Find::default();
			for raw in &case.typed {
				let view = find.view(&entries, &bound, &kept, &labels, fixture.now);
				find.type_text(raw, &view);
			}
			for key in &case.keys {
				let view = find.view(&entries, &bound, &kept, &labels, fixture.now);
				find.key(&KeyInput::from(key.as_str()), &view);
			}
			let view = find.view(&entries, &bound, &kept, &labels, fixture.now);
			let got = Expect {
				narrow: find.narrow.clone(),
				text: find.text.clone(),
				recent: view.recent.iter().map(|i| i.key.clone()).collect(),
				band: view.band.iter().map(|i| i.key.clone()).collect(),
				groups: view
					.groups
					.iter()
					.map(|g| ExpectGroup {
						section: g.section.id.clone(),
						items: g.items.iter().map(|i| i.key.clone()).collect(),
						total: g.total,
					})
					.collect(),
				current: view.current.clone(),
			};
			assert_eq!(got, case.expect, "{}", case.name);
		}
	}
}
