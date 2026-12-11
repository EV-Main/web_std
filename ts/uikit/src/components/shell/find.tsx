"use client";

import type { Chord, HelpRow, Trigger } from "@evinvest/keymap";
import * as React from "react";
import { UiIcon } from "../../icons/ui-icons";
import { cn } from "../../lib/cn";
import { Dialog, DialogContent, DialogTitle } from "../atomic/dialog";
import { Badge } from "../atomic/badge";
import { Count } from "../atomic/count";
import { Kbd } from "../atomic/kbd";
import { COMMAND_ITEM } from "../../generated/command";
import {
  FIND,
  FIND_BAND,
  FIND_BAR,
  FIND_BAR_GLYPH,
  FIND_CONTENT,
  FIND_DIRECTORY,
  FIND_EMPTY,
  FIND_FIELD,
  FIND_FIELD_PLACEHOLDER,
  FIND_FOLD,
  FIND_FOOTER,
  FIND_HEADING,
  FIND_HINT,
  FIND_HINT_WARN,
  FIND_INPUT,
  FIND_LABELS,
  FIND_LIST,
  FIND_MORE,
  FIND_ROW,
  FIND_ROW_GLYPH,
  FIND_ROW_IDLE,
  FIND_ROW_RUNNABLE,
  FIND_ROW_SUBTITLE,
  FIND_ROW_TEXT,
  FIND_SECTION,
  FIND_SECTIONS,
} from "../../generated/find";
import { SECTION_LABEL_BASE, sectionLabelToneClasses } from "../../generated/section-label";
import { useBinding, useKeymap, useScopes, type Scoped } from "./keymap";

/** A group of results, declared once by its owner. */
export interface FindSection {
  /** Stable across languages: folds and use counts are kept by it. */
  id: string;
  title: string;
  /** Typed first, narrows to this section: a word followed by a space, a sign (`>`) alone. */
  prefix: string;
  /** What ↵ does to its rows, in the footer. */
  verb: string;
}

export interface FindRow {
  /** Unique in its section and stable: use counts are kept by it. */
  id: string;
  title: string;
  subtitle?: string;
  /** Matched besides the title, weaker. */
  keywords?: readonly string[];
  icon?: React.ReactNode;
  /** The keymap leaf doing the same: its keycaps show here, and its own row is dropped. */
  binding?: string;
  /** Why it can't run now: the footer says it in place of the verb. */
  disabled?: string;
  run: () => void;
}

export type FindLabels = { [K in keyof typeof FIND_LABELS]?: string };

export interface Entry {
  section: FindSection;
  rows: readonly FindRow[];
}

/** What owners registered; read by the open dialog alone, so a registration re-renders nothing else. */
class Registry {
  readonly entries = new Map<string, Entry>();
  #listeners = new Set<() => void>();
  #version = 0;
  put(key: string, entry: Entry) {
    const was = this.entries.get(key);
    if (was?.rows === entry.rows && JSON.stringify(was.section) === JSON.stringify(entry.section)) return;
    this.entries.set(key, entry);
    this.#changed();
  }
  drop(key: string) {
    this.entries.delete(key);
    this.#changed();
  }
  #changed() {
    this.#version++;
    for (const l of this.#listeners) l();
  }
  subscribe = (l: () => void) => {
    this.#listeners.add(l);
    return () => void this.#listeners.delete(l);
  };
  version = () => this.#version;
}

interface Context {
  registry: Registry;
  setOpen: (open: boolean) => void;
  labels: Required<FindLabels>;
}

const FindContext = React.createContext<Context | null>(null);

function useFind(hook: string): Context {
  const c = React.useContext(FindContext);
  if (c === null) throw new Error(`${hook} needs a <FindProvider> above it`);
  return c;
}

/** Contribute `section` and its rows to the page's search while the calling component is mounted. The rows' order is the owner's ranking among equal matches. */
export function useSection(section: FindSection, rows: readonly FindRow[]): void {
  const { registry } = useFind("useSection");
  const key = React.useId();
  React.useEffect(() => registry.put(key, { section, rows }));
  React.useEffect(() => () => registry.drop(key), [registry, key]);
}

export interface FindProviderProps {
  /** Opens and closes it, bound at the page's root: the chord its field shows. */
  on: Chord | Trigger;
  /** More chords to the same, each at the root or under the leader. */
  also?: readonly { on: Chord | Trigger; where: "root" | "leader" }[];
  labels?: FindLabels;
  children: React.ReactNode;
}

/**
 * The page's search: every `useSection`'s rows and every key bound now, each scope of the keymap a section.
 * Sits under the `KeymapProvider`.
 */
export function FindProvider({ on, also = [], labels = {}, children }: FindProviderProps) {
  const registry = React.useRef(new Registry()).current;
  const [open, setOpen] = React.useState(false);
  const all = { ...FIND_LABELS, ...labels };
  useBinding({ on, id: FIND_LEAF, run: { label: all.title, run: () => setOpen(o => !o) } }, "root");
  const shape = JSON.stringify(all);
  const context = React.useMemo(() => ({ registry, setOpen, labels: JSON.parse(shape) as Required<FindLabels> }), [registry, shape]);
  return (
    <FindContext.Provider value={context}>
      {also.map(a => (
        <Also key={`${a.where} ${JSON.stringify(a.on)}`} on={a.on} where={a.where} />
      ))}
      {children}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent showCloseButton={false} className={FIND_CONTENT}>
          <DialogTitle className="sr-only">{all.title}</DialogTitle>
          {open && <Find />}
        </DialogContent>
      </Dialog>
    </FindContext.Provider>
  );
}

const FIND_LEAF = "find";

function Also({ on, where }: { on: Chord | Trigger; where: "root" | "leader" }) {
  useBinding({ on, also: FIND_LEAF }, where);
  return null;
}

/** The top bar's field: a button dressed as the search, opening it, its keys beside. */
export function FindField({ className }: { className?: string }) {
  const { setOpen, labels } = useFind("FindField");
  const keys = useKeymap().bound.get(FIND_LEAF)?.sequence;
  return (
    <button type="button" data-slot="find-field" onClick={() => setOpen(true)} className={cn(FIND_FIELD, className)}>
      <UiIcon name="search" />
      <span className={FIND_FIELD_PLACEHOLDER}>{labels.placeholder}</span>
      <Kbd>{keys ?? ""}</Kbd>{/* keys land after FindProvider's binding effect: one empty keycap first */}
    </button>
  );
}

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** How well a folded `term` matches a folded `text`: all of it 1, its start .85, a word's start .7, inside .5, its letters in order .2. */
function tier(term: string, text: string): number {
  if (text === term) return 1;
  if (text.startsWith(term)) return 0.85;
  if (text.split(/[^\p{L}\p{N}]+/u).some(w => w.startsWith(term))) return 0.7;
  if (text.includes(term)) return 0.5;
  // shortcut: letters in order, no edit distance; a typo that reorders letters misses
  const letters = [...term];
  if (letters.length < 3) return 0;
  let i = 0;
  for (const c of text) if (c === letters[i]) i++;
  return i === letters.length ? 0.2 : 0;
}

/** Every word must match the title or a keyword (worth .6: a keyword never leads alone), the weakest counts; the whole query against the title first. */
function quality(query: string, title: string, extra: readonly string[]): number {
  const whole = tier(query, title);
  if (whole >= 0.85) return whole;
  let q = 1;
  for (const term of query.split(/\s+/)) {
    const best = Math.max(tier(term, title), ...extra.map(k => tier(term, k) * 0.6));
    if (best === 0) return 0;
    q = Math.min(q, best);
  }
  return Math.max(whole, q);
}

const STORE = "ev-find";
export interface Kept {
  /** By `<section>/<row>`: runs, and the last one's time in ms. */
  uses: Record<string, [number, number]>;
  /** What was typed when a row ran, newest first. */
  recent: string[];
  folded: string[];
}

function readKept(): Kept {
  const raw = localStorage.getItem(STORE);
  if (raw === null) return { uses: {}, recent: [], folded: [] };
  const v = JSON.parse(raw) as Partial<Kept>;
  if (typeof v.uses !== "object" || !Array.isArray(v.recent) || !Array.isArray(v.folded)) throw new Error(`localStorage["${STORE}"] is not {uses, recent, folded}: ${raw}`);
  return v as Kept;
}

const writeKept = (k: Kept) => localStorage.setItem(STORE, JSON.stringify(k));

const RECENT = 5;
/** Rows a section shows unless narrowed to or named by the query; on an empty query, fewer. */
const SHOWN = 8;
const DIRECTORY = 3;
const BAND = 4;

interface Section extends FindSection {
  order: number;
}

export interface Item {
  key: string;
  section: Section;
  row: FindRow;
  keys: string | undefined;
  q: number;
}

interface Group {
  section: Section;
  items: Item[];
  total: number;
}

/** The open search: what is typed, the section it is narrowed to, the row ↑↓ or the pointer chose. */
export interface State {
  text: string;
  narrow: string | null;
  active: string | null;
}

export interface Arranged {
  sections: ReadonlyMap<string, Section>;
  narrowed: Section | null;
  directory: boolean;
  recentSection: Section;
  recent: Item[];
  banded: Item[];
  inBand: ReadonlySet<string>;
  groups: Group[];
  folded: ReadonlySet<string>;
  flat: Item[];
  current: Item | undefined;
}

const isSign = (p: string) => /^[^\p{L}\p{N}]+$/u.test(p);

/** What the open search shows: the twin of the Rust core's `Find::view`, pinned by tests/fixtures/find/. */
export function arrange(
  entries: Iterable<Entry>,
  bound: ReadonlyMap<string, HelpRow>,
  scopes: ReadonlyMap<string, Scoped>,
  kept: Kept,
  labels: Required<FindLabels>,
  { text, narrow, active }: State,
  now: number,
  act: { leaf: (id: string) => void; again: (text: string) => void },
): Arranged {
  const sections = new Map<string, Section>();
  const rows: Item[] = [];
  const seen = new Set<string>();
  const named = new Set<string>();
  const add = (s: FindSection, row: FindRow, keys: string | undefined) => {
    let section = sections.get(s.id);
    if (section === undefined) {
      const clash = [...sections.values()].find(o => o.prefix === s.prefix);
      if (clash !== undefined) throw new Error(`Find: sections "${clash.id}" and "${s.id}" share the prefix "${s.prefix}"`);
      section = { ...s, order: sections.size };
      sections.set(s.id, section);
    }
    const key = `${s.id}/${row.id}`;
    if (seen.has(key)) throw new Error(`Find: two rows are ${key}`);
    seen.add(key);
    rows.push({ key, section, row, keys, q: 1 });
  };
  for (const { section, rows: rs } of entries)
    for (const row of rs) {
      if (row.binding !== undefined) named.add(row.binding);
      add(section, row, row.binding === undefined ? undefined : bound.get(row.binding)?.sequence);
    }
  for (const [leaf, help] of bound) {
    if (leaf === FIND_LEAF || named.has(leaf)) continue;
    const at = scopes.get(leaf);
    if (at === undefined) throw new Error(`bound leaf "${leaf}" is in no scope`);
    const section = at.labels.length === 0 ? { id: "keys", title: labels.actions, prefix: ">", verb: labels.run } : { id: `keys:${at.keys.join("")}`, title: at.labels.join(" › "), prefix: at.keys.join(""), verb: labels.run };
    add(section, { id: leaf, title: help.label, run: () => act.leaf(leaf) }, help.sequence);
  }

  const narrowed = narrow === null ? null : (sections.get(narrow) ?? null);
  const query = fold(text.trim());
  const directory = query === "" && narrowed === null;
  const boost = (key: string) => {
    const use = kept.uses[key];
    if (use === undefined) return 0;
    const [count, last] = use;
    return Math.min(0.06, 0.03 * (Math.log2(1 + count) + Math.max(0, 1 - (now - last) / 86_400_000 / 30)));
  };
  const scored = (narrowed === null ? rows : rows.filter(r => r.section === narrowed))
    .map(r => (query === "" ? r : { ...r, q: quality(query, fold(r.row.title), [r.row.subtitle ?? "", ...(r.row.keywords ?? [])].map(fold)) }))
    .filter(r => r.q > 0);
  const rank = (a: Item, b: Item) => b.q + boost(b.key) - (a.q + boost(a.key));
  if (query !== "") scored.sort(rank);

  const band = query === "" || narrowed !== null ? [] : scored.filter(r => r.q >= 0.5).sort((a, b) => Number(b.q === 1) - Number(a.q === 1) || rank(a, b) || a.section.order - b.section.order).slice(0, BAND);
  const banded = band.length >= 2 || band[0]?.q === 1 ? band : [];
  const inBand = new Set(banded.map(r => r.key));

  const titled = (s: Section) => (query === "" ? 0 : tier(query, fold(s.title)));
  const groups: Group[] = [...sections.values()]
    .map(section => {
      const all = scored.filter(r => r.section === section && !inBand.has(r.key));
      const limit = narrowed !== null || titled(section) >= 0.5 ? all.length : directory ? DIRECTORY : SHOWN;
      return { section, items: all.slice(0, limit), total: all.length };
    })
    .filter(g => g.total > 0)
    .sort((a, b) => titled(b.section) - titled(a.section) || (b.items[0]?.q ?? 0) - (a.items[0]?.q ?? 0) || a.section.order - b.section.order);

  const recentSection: Section = { id: "recent", title: labels.recent, prefix: "", verb: labels.again, order: -1 };
  const recent: Item[] = directory
    ? kept.recent.map(r => ({ key: `recent/${r}`, section: recentSection, row: { id: r, title: r, icon: <UiIcon name="search" className="size-4" />, run: () => act.again(r) }, keys: undefined, q: 1 }))
    : [];
  const folded = new Set(kept.folded);
  const flat = [...recent, ...banded, ...groups.flatMap(g => (folded.has(g.section.id) ? [] : g.items))];
  const chosen = active === null ? undefined : flat.find(r => r.key === active);
  const current = chosen ?? (query === "" ? undefined : (flat.find(r => r.row.disabled === undefined) ?? flat[0]));
  return { sections, narrowed, directory, recentSection, recent, banded, inBand, groups, folded, flat, current };
}

/** `raw` typed into the search: a section's prefix narrows to it. */
export function typed(raw: string, state: State, view: Arranged): State {
  if (state.narrow === null) {
    const into = [...view.sections.values()].filter(s => (isSign(s.prefix) ? raw.startsWith(s.prefix) : raw.startsWith(`${s.prefix} `))).sort((a, b) => b.prefix.length - a.prefix.length)[0];
    if (into !== undefined) return { narrow: into.id, text: raw.slice(into.prefix.length).trimStart(), active: null };
  }
  return { ...state, text: raw, active: null };
}

/** A key in the search's input: the state after it, whether the input is kept from it, and the row ↵ chose. */
export function press(key: string, state: State, view: Arranged): { state: State; held: boolean; choose?: Item } {
  const { flat, current, banded, inBand, recentSection } = view;
  const at = current === undefined ? -1 : flat.indexOf(current);
  const go = (i: number) => {
    const to = flat[(i + flat.length) % flat.length];
    return { state: to === undefined ? state : { ...state, active: to.key }, held: true };
  };
  switch (key) {
    case "ArrowDown":
      return go(at + 1);
    case "ArrowUp":
      return go(at === -1 ? -1 : at - 1);
    case "Tab": {
      if (banded.length === 0) return { state, held: false };
      const sectionsFirst = flat.find(r => !inBand.has(r.key) && r.section !== recentSection);
      const to = current !== undefined && inBand.has(current.key) ? sectionsFirst : banded[0];
      return { state: to === undefined ? state : { ...state, active: to.key }, held: true };
    }
    case "Enter":
      return current === undefined ? { state, held: true } : { state, held: true, choose: current };
    case "Backspace":
      if (state.text === "" && state.narrow !== null) return { state: { ...state, narrow: null, active: null }, held: true };
      return { state, held: false };
    default:
      return { state, held: false };
  }
}

function Find() {
  const { registry, setOpen, labels } = useFind("Find");
  React.useSyncExternalStore(registry.subscribe, registry.version, registry.version);
  const keymap = useKeymap();
  const scopes = useScopes();
  const [kept, setKept] = React.useState(readKept);
  const keep = (k: Kept) => {
    writeKept(k);
    setKept(k);
  };
  const [state, setState] = React.useState<State>({ text: "", narrow: null, active: null });
  const pointer = React.useRef<[number, number] | null>(null);
  const list = React.useRef<HTMLDivElement>(null);
  const id = React.useId();

  const view = arrange(registry.entries.values(), keymap.bound, scopes, kept, labels, state, Date.now(), {
    leaf: leaf => keymap.run(leaf),
    again: text => setState(s => ({ ...s, text })),
  });
  const { narrowed, directory, recentSection, recent, banded, groups, folded, flat, current } = view;

  React.useEffect(() => {
    if (current === undefined) return;
    list.current?.querySelector(`[data-key="${CSS.escape(current.key)}"]`)?.scrollIntoView({ block: "nearest" });
  }, [current?.key]);

  const choose = (item: Item) => {
    if (item.row.disabled !== undefined) return;
    if (item.section === recentSection) return item.row.run();
    const typedNow = state.text.trim();
    const [count] = kept.uses[item.key] ?? [0];
    keep({ ...kept, uses: { ...kept.uses, [item.key]: [count + 1, Date.now()] }, recent: typedNow === "" ? kept.recent : [typedNow, ...kept.recent.filter(r => fold(r) !== fold(typedNow))].slice(0, RECENT) });
    setOpen(false);
    item.row.run();
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    const next = press(e.key, state, view);
    if (!next.held) return;
    e.preventDefault();
    setState(next.state);
    if (next.choose !== undefined) choose(next.choose);
  };

  const toggle = (section: string) => keep({ ...kept, folded: folded.has(section) ? kept.folded.filter(f => f !== section) : [...kept.folded, section] });

  const row = (item: Item, inBandRow: boolean) => {
    const on = item === current;
    return (
      <div
        key={item.key}
        id={`${id}-${flat.indexOf(item)}`}
        role="option"
        aria-selected={on}
        aria-disabled={item.row.disabled !== undefined}
        data-selected={on}
        data-disabled={item.row.disabled !== undefined}
        data-slot="find-row"
        data-key={item.key}
        onPointerMove={e => {
          const at: [number, number] = [e.screenX, e.screenY];
          const moved = pointer.current === null || pointer.current[0] !== at[0] || pointer.current[1] !== at[1];
          pointer.current = at;
          if (moved && !on) setState(s => ({ ...s, active: item.key }));
        }}
        onClick={() => choose(item)}
        className={cn(COMMAND_ITEM, FIND_ROW, !on && FIND_ROW_IDLE, item.row.disabled === undefined && FIND_ROW_RUNNABLE)}
      >
        <span className={FIND_ROW_GLYPH}>{item.row.icon}</span>
        <span className={FIND_ROW_TEXT}>
          <span className="truncate">{item.row.title}</span>
          {item.row.subtitle !== undefined && <span className={FIND_ROW_SUBTITLE}>{item.row.subtitle}</span>}
        </span>
        {inBandRow && <Badge>{item.section.title}</Badge>}
        {item.keys !== undefined && <Kbd>{item.keys}</Kbd>}
      </div>
    );
  };

  const heading = (title: string, count?: number, section?: string) => (
    <button
      type="button"
      tabIndex={-1}
      onClick={section === undefined ? undefined : () => toggle(section)}
      className={cn(SECTION_LABEL_BASE, sectionLabelToneClasses.muted, FIND_HEADING)}
    >
      <span>{title}</span>
      {count !== undefined && <Count count={count} />}
      {section !== undefined && <UiIcon name={folded.has(section) ? "chevron-right" : "chevron-down"} className={FIND_FOLD} />}
    </button>
  );

  return (
    <div data-slot="find" className={FIND}>
      <div className={FIND_BAR}>
        <UiIcon name="search" className={FIND_BAR_GLYPH} />
        {narrowed !== null && <Badge>{narrowed.title}</Badge>}
        <input
          autoFocus
          role="combobox"
          aria-expanded
          aria-controls={`${id}-list`}
          aria-activedescendant={current === undefined ? undefined : `${id}-${flat.indexOf(current)}`}
          autoComplete="off"
          spellCheck={false}
          value={state.text}
          placeholder={labels.placeholder}
          onChange={e => setState(typed(e.target.value, state, view))}
          onKeyDown={onKeyDown}
          className={FIND_INPUT}
        />
      </div>
      <div ref={list} id={`${id}-list`} role="listbox" className={FIND_LIST}>
        {recent.length > 0 && (
          <div data-slot="find-section">
            {heading(labels.recent)}
            {recent.map(r => row(r, false))}
          </div>
        )}
        {banded.length > 0 && (
          <div data-slot="find-band" className={FIND_BAND}>
            {banded.map(r => row(r, true))}
          </div>
        )}
        <div className={cn(FIND_SECTIONS, directory && FIND_DIRECTORY)}>
          {groups.map(g => (
            <div key={g.section.id} data-slot="find-section" className={FIND_SECTION}>
              {heading(g.section.title, g.total, g.section.id)}
              {!folded.has(g.section.id) && g.items.map(r => row(r, false))}
              {!folded.has(g.section.id) && g.items.length < g.total && (
                <button type="button" tabIndex={-1} onClick={() => setState(s => ({ ...s, narrow: g.section.id, active: null }))} className={FIND_MORE}>
                  {labels.all} <span className="tabular-nums">{g.total}</span>
                  <UiIcon name="chevron-right" className="size-3.5" />
                </button>
              )}
            </div>
          ))}
        </div>
        {flat.length === 0 && groups.length === 0 && <p className={FIND_EMPTY}>{labels.empty}</p>}
      </div>
      <div data-slot="find-footer" className={FIND_FOOTER}>
        <span className={FIND_HINT}>
          <Kbd>↑↓</Kbd>
          {labels.move}
        </span>
        {current !== undefined && (
          <span className={cn(FIND_HINT, "min-w-0", current.row.disabled !== undefined && FIND_HINT_WARN)}>
            <Kbd>↵</Kbd>
            <span className="truncate">{current.row.disabled ?? current.section.verb}</span>
          </span>
        )}
        {banded.length > 0 && (
          <span className={FIND_HINT}>
            <Kbd>Tab</Kbd>
            {labels.jump}
          </span>
        )}
        <span className={cn(FIND_HINT, "ml-auto")}>
          <Kbd>esc</Kbd>
          {labels.close}
        </span>
      </div>
    </div>
  );
}
