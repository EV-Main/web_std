"use client";

import type { Chord, Trigger } from "@evinvest/keymap";
import * as React from "react";
import { UiIcon } from "../../icons/ui-icons";
import { cn } from "../../lib/cn";
import { Dialog, DialogContent, DialogTitle } from "../atomic/dialog";
import { Kbd } from "../atomic/kbd";
import { useBinding, useKeymap, useScopes } from "./keymap";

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

export interface FindLabels {
  /** The dialog's name, and its key's label. Default `"Search"`. */
  title?: string;
  /** Default `"Search everything"`. */
  placeholder?: string;
  /** The section of the keys bound under no scope. Default `"Actions"`. */
  actions?: string;
  /** A key's verb. Default `"Run"`. */
  run?: string;
  /** Default `"Recent"`. */
  recent?: string;
  /** A recent search's verb. Default `"Search again"`. */
  again?: string;
  /** Default `"Nothing matches"`. */
  empty?: string;
  /** A section's foot when it shows only some of its rows, before their count. Default `"All"`. */
  all?: string;
  /** Default `"Move"`. */
  move?: string;
  /** Tab, between the best matches and the sections. Default `"Jump"`. */
  jump?: string;
  /** Default `"Close"`. */
  close?: string;
}

const LABELS: Required<FindLabels> = {
  title: "Search",
  placeholder: "Search everything",
  actions: "Actions",
  run: "Run",
  recent: "Recent",
  again: "Search again",
  empty: "Nothing matches",
  all: "All",
  move: "Move",
  jump: "Jump",
  close: "Close",
};

interface Entry {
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
  /** Under the leader, opens and closes it. */
  on: Chord | Trigger;
  labels?: FindLabels;
  children: React.ReactNode;
}

/**
 * The page's search: every `useSection`'s rows and every key bound now, each scope of the keymap a section.
 * Sits under the `KeymapProvider`.
 */
export function FindProvider({ on, labels = {}, children }: FindProviderProps) {
  const registry = React.useRef(new Registry()).current;
  const [open, setOpen] = React.useState(false);
  const all = { ...LABELS, ...labels };
  useBinding({ on, id: FIND, run: { label: all.title, run: () => setOpen(o => !o) } });
  const shape = JSON.stringify(all);
  const context = React.useMemo(() => ({ registry, setOpen, labels: JSON.parse(shape) as Required<FindLabels> }), [registry, shape]);
  return (
    <FindContext.Provider value={context}>
      {children}
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent showCloseButton={false} className="top-[12vh] max-w-[calc(100%-2rem)] translate-y-0 gap-0 overflow-hidden p-0 sm:max-w-180">
          <DialogTitle className="sr-only">{all.title}</DialogTitle>
          {open && <Find />}
        </DialogContent>
      </Dialog>
    </FindContext.Provider>
  );
}

const FIND = "find";

/** The top bar's field: opens the search, its keys beside. */
export function FindField({ className }: { className?: string }) {
  const { setOpen, labels } = useFind("FindField");
  const keys = useKeymap().bound.get(FIND)?.sequence;
  return (
    <button
      type="button"
      data-slot="find-field"
      onClick={() => setOpen(true)}
      className={cn("flex h-(--control-h-sm) min-w-0 items-center gap-2 rounded-control border border-border bg-transparent px-2 text-body-s text-ink-soft hover:border-border-strong hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none", className)}
    >
      <UiIcon name="search" className="size-4 shrink-0" />
      <span className="flex-1 truncate text-left">{labels.placeholder}</span>
      {keys !== undefined && <Kbd>{keys}</Kbd>}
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
  if (term.length < 3) return 0;
  let i = 0;
  for (const c of text) if (c === term[i]) i++;
  return i === term.length ? 0.2 : 0;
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
interface Kept {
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

interface Item {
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

const isSign = (p: string) => /^[^\p{L}\p{N}]+$/u.test(p);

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
  const [text, setText] = React.useState("");
  const [narrow, setNarrow] = React.useState<string | null>(null);
  const [active, setActive] = React.useState<string | null>(null);
  const pointer = React.useRef<[number, number] | null>(null);
  const list = React.useRef<HTMLDivElement>(null);
  const id = React.useId();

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
  for (const { section, rows: rs } of registry.entries.values())
    for (const row of rs) {
      if (row.binding !== undefined) named.add(row.binding);
      add(section, row, row.binding === undefined ? undefined : keymap.bound.get(row.binding)?.sequence);
    }
  for (const [leaf, help] of keymap.bound) {
    if (leaf === FIND || named.has(leaf)) continue;
    const at = scopes.get(leaf);
    if (at === undefined) throw new Error(`bound leaf "${leaf}" is in no scope`);
    const section = at.labels.length === 0 ? { id: "keys", title: labels.actions, prefix: ">", verb: labels.run } : { id: `keys:${at.keys.join("")}`, title: at.labels.join(" › "), prefix: at.keys.join(""), verb: labels.run };
    add(section, { id: leaf, title: help.label, run: () => keymap.run(leaf) }, help.sequence);
  }

  const narrowed = narrow === null ? null : (sections.get(narrow) ?? null);
  const query = fold(text.trim());
  const directory = query === "" && narrowed === null;
  const now = Date.now();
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
  const recent: Item[] =
    directory
      ? kept.recent.map(r => ({ key: `recent/${r}`, section: recentSection, row: { id: r, title: r, icon: <UiIcon name="search" className="size-4" />, run: () => setText(r) }, keys: undefined, q: 1 }))
      : [];
  const folded = new Set(kept.folded);
  const flat = [...recent, ...banded, ...groups.flatMap(g => (folded.has(g.section.id) ? [] : g.items))];
  const chosen = active === null ? undefined : flat.find(r => r.key === active);
  const current = chosen ?? (query === "" ? undefined : (flat.find(r => r.row.disabled === undefined) ?? flat[0]));

  React.useEffect(() => {
    if (current === undefined) return;
    list.current?.querySelector(`[data-key="${CSS.escape(current.key)}"]`)?.scrollIntoView({ block: "nearest" });
  }, [current?.key]);

  const choose = (item: Item) => {
    if (item.row.disabled !== undefined) return;
    if (item.section === recentSection) return item.row.run();
    const typed = text.trim();
    const [count] = kept.uses[item.key] ?? [0];
    keep({ ...kept, uses: { ...kept.uses, [item.key]: [count + 1, Date.now()] }, recent: typed === "" ? kept.recent : [typed, ...kept.recent.filter(r => fold(r) !== fold(typed))].slice(0, RECENT) });
    setOpen(false);
    item.row.run();
  };

  const type = (raw: string) => {
    setActive(null);
    if (narrow === null) {
      const into = [...sections.values()].filter(s => (isSign(s.prefix) ? raw.startsWith(s.prefix) : raw.startsWith(`${s.prefix} `))).sort((a, b) => b.prefix.length - a.prefix.length)[0];
      if (into !== undefined) {
        setNarrow(into.id);
        return setText(raw.slice(into.prefix.length).trimStart());
      }
    }
    setText(raw);
  };

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    const at = current === undefined ? -1 : flat.indexOf(current);
    const go = (i: number) => {
      const to = flat[(i + flat.length) % flat.length];
      if (to !== undefined) setActive(to.key);
    };
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        return go(at + 1);
      case "ArrowUp":
        e.preventDefault();
        return go(at === -1 ? -1 : at - 1);
      case "Tab": {
        if (banded.length === 0) return;
        e.preventDefault();
        const sectionsFirst = flat.find(r => !inBand.has(r.key) && r.section !== recentSection);
        const to = current !== undefined && inBand.has(current.key) ? sectionsFirst : banded[0];
        if (to !== undefined) setActive(to.key);
        return;
      }
      case "Enter":
        e.preventDefault();
        if (current !== undefined) choose(current);
        return;
      case "Backspace":
        if (text === "" && narrow !== null) {
          e.preventDefault();
          setNarrow(null);
          setActive(null);
        }
        return;
    }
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
        data-slot="find-row"
        data-key={item.key}
        onPointerMove={e => {
          const at: [number, number] = [e.screenX, e.screenY];
          const moved = pointer.current === null || pointer.current[0] !== at[0] || pointer.current[1] !== at[1];
          pointer.current = at;
          if (moved && !on) setActive(item.key);
        }}
        onClick={() => choose(item)}
        className={cn(
          "flex min-h-(--control-h-md) items-center gap-2.5 rounded-row px-2 py-1 text-body",
          on ? "bg-selected text-ink" : "text-ink-mid",
          item.row.disabled === undefined ? "cursor-pointer" : "cursor-default opacity-(--disabled-opacity)",
        )}
      >
        <span className="flex size-4 shrink-0 items-center justify-center text-ink-soft [&_svg]:size-4">{item.row.icon}</span>
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="truncate">{item.row.title}</span>
          {item.row.subtitle !== undefined && <span className="truncate text-caption text-ink-soft">{item.row.subtitle}</span>}
        </span>
        {inBandRow && <span className="shrink-0 rounded-chip border border-border-subtle px-1.5 text-caption text-ink-soft">{item.section.title}</span>}
        {item.keys !== undefined && <Kbd>{item.keys}</Kbd>}
      </div>
    );
  };

  const heading = (title: string, count?: number, section?: string) => (
    <button
      type="button"
      tabIndex={-1}
      onClick={section === undefined ? undefined : () => toggle(section)}
      className="flex w-full items-center gap-1.5 px-2 pt-1.5 pb-1 text-left text-caption font-medium tracking-wide text-ink-soft uppercase"
    >
      <span>{title}</span>
      {count !== undefined && <span className="text-ink-faint tabular-nums">{count}</span>}
      {section !== undefined && <UiIcon name={folded.has(section) ? "chevron-right" : "chevron-down"} className="ml-auto size-3.5" />}
    </button>
  );

  return (
    <div data-slot="find" className="flex max-h-[70vh] flex-col">
      <div className="flex h-(--control-h-xl) shrink-0 items-center gap-2 border-b border-border px-3">
        <UiIcon name="search" className="size-4 shrink-0 text-ink-soft" />
        {narrowed !== null && <span className="shrink-0 rounded-chip bg-hover px-1.5 py-0.5 text-caption text-ink">{narrowed.title}</span>}
        <input
          autoFocus
          role="combobox"
          aria-expanded
          aria-controls={`${id}-list`}
          aria-activedescendant={current === undefined ? undefined : `${id}-${flat.indexOf(current)}`}
          autoComplete="off"
          spellCheck={false}
          value={text}
          placeholder={labels.placeholder}
          onChange={e => type(e.target.value)}
          onKeyDown={onKeyDown}
          className="h-full min-w-0 flex-1 bg-transparent text-body text-ink outline-none placeholder:text-ink-soft"
        />
      </div>
      <div ref={list} id={`${id}-list`} role="listbox" className="min-h-0 flex-1 overflow-y-auto px-1.5 pb-1.5">
        {recent.length > 0 && (
          <div data-slot="find-section">
            {heading(labels.recent)}
            {recent.map(r => row(r, false))}
          </div>
        )}
        {banded.length > 0 && (
          <div data-slot="find-band" className="border-b border-border-subtle pt-1.5 pb-1.5">
            {banded.map(r => row(r, true))}
          </div>
        )}
        <div className={cn("pt-1.5", directory && "gap-1.5 sm:columns-2")}>
          {groups.map(g => (
            <div key={g.section.id} data-slot="find-section" className="mb-1.5 break-inside-avoid rounded-panel border border-border-subtle p-1">
              {heading(g.section.title, g.total, g.section.id)}
              {!folded.has(g.section.id) && g.items.map(r => row(r, false))}
              {!folded.has(g.section.id) && g.items.length < g.total && (
                <button
                  type="button"
                  tabIndex={-1}
                  onClick={() => {
                    setNarrow(g.section.id);
                    setActive(null);
                  }}
                  className="flex w-full items-center gap-1 rounded-row px-2 py-1 text-left text-caption text-ink-soft hover:bg-hover hover:text-ink"
                >
                  {labels.all} <span className="tabular-nums">{g.total}</span>
                  <UiIcon name="chevron-right" className="size-3.5" />
                </button>
              )}
            </div>
          ))}
        </div>
        {flat.length === 0 && groups.length === 0 && <p className="px-2 py-6 text-center text-body-s text-ink-soft">{labels.empty}</p>}
      </div>
      <div data-slot="find-footer" className="flex shrink-0 items-center gap-4 border-t border-border-subtle px-3 py-1.5 text-caption text-ink-soft">
        <span className="inline-flex items-center gap-1.5">
          <Kbd>↑↓</Kbd>
          {labels.move}
        </span>
        {current !== undefined && (
          <span className={cn("inline-flex min-w-0 items-center gap-1.5", current.row.disabled !== undefined && "text-accent-warn")}>
            <Kbd>↵</Kbd>
            <span className="truncate">{current.row.disabled ?? current.section.verb}</span>
          </span>
        )}
        {banded.length > 0 && (
          <span className="inline-flex items-center gap-1.5">
            <Kbd>Tab</Kbd>
            {labels.jump}
          </span>
        )}
        <span className="ml-auto inline-flex items-center gap-1.5">
          <Kbd>esc</Kbd>
          {labels.close}
        </span>
      </div>
    </div>
  );
}
