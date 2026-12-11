// The TS twin of `ev_lib::keymap` (rust/src/ui/keymap/mod.rs), pinned by tests/fixtures/keymap/.

import type { HelpRow, Hint, HintRow, Platform } from "./generated/view";

export type { HelpRow, Hint, HintRow, Platform } from "./generated/view";
export { PLATFORMS } from "./generated/view";

/** One keydown to match. `key` is a printable ASCII char whose case carries Shift (`"u"`, `"U"`, `"?"`), or a named key (`"Backspace"`). */
export interface Chord {
  key: string;
  ctrl?: boolean;
  alt?: boolean;
  meta?: boolean;
}

/** What fires a binding, per platform: macOS takes Cmd where others take Ctrl. */
export interface Trigger {
  other: Chord;
  mac: Chord;
}

/** A leaf runs its command; a scope opens its children; `also` is one more chord to the leaf of its layer it names, whose own `on` stays the primary one (help's, a keycap's). A leaf's `id` names it across languages and to whatever runs it without its keys (an agent), unique within one keymap. */
export type Binding<C> = { on: Chord | Trigger } & ({ id: string; run: C } | { label: string; children: readonly Binding<C>[] } | { also: string });

/** Every chord the page claims without a scope open: the root, and a layer per element (`within`), holding while a keydown's target is inside it. A leader is a root scope. */
export interface Keymap<C> {
  root: readonly Binding<C>[];
  within?: readonly (readonly Binding<C>[])[];
}

/** A raw keydown, before normalization: the DOM `KeyboardEvent` fields of the same names. */
export interface KeyInput {
  key: string;
  code: string;
  ctrl: boolean;
  alt: boolean;
  meta: boolean;
  shift: boolean;
  repeat: boolean;
  /** An IME composition is under way: the key belongs to it. */
  composing: boolean;
  /** The event's innermost target takes text, so a root leaf leaves it its typing and undo. */
  editable: boolean;
}

export function keyInput(e: KeyboardEvent): KeyInput {
  // `composedPath()[0]`, not `target`: on `window`, an `<input>` inside a shadow root reports as its host element.
  // `nodeType`, not `instanceof`: a same-origin frame's elements are of another realm.
  const target = e.composedPath()[0] as Partial<HTMLElement> | undefined;
  const editable =
    target?.nodeType === 1 && (["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName!) || target.isContentEditable === true);
  return {
    key: e.key,
    code: e.code,
    ctrl: e.ctrlKey,
    alt: e.altKey,
    meta: e.metaKey,
    shift: e.shiftKey,
    repeat: e.repeat,
    composing: e.isComposing,
    editable,
  };
}

/** `navigator.platform`. iPadOS reports `MacIntel`. */
export function platformOf(navigatorPlatform: string): Platform {
  return ["Mac", "iPhone", "iPad", "iPod"].some(p => navigatorPlatform.includes(p)) ? "mac" : "other";
}

export function currentPlatform(): Platform {
  return platformOf(navigator.platform);
}

const MODIFIERS = ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "OS", "Fn"];

/** Whether a `key` names one a binding could mean: not a modifier, nor a key the layout couldn't say. */
function isKey(key: string): boolean {
  if (key.length === 1) return key >= " " && key <= "~";
  return /^[A-Za-z0-9]+$/.test(key) && !MODIFIERS.includes(key) && !["Dead", "Unidentified", "Process"].includes(key);
}

/**
 * The `Chord.key` this keydown is, or `undefined` for one no binding can mean (a lone modifier).
 * The printable ASCII `key` the layout produced; else a named key; else the Latin label of the
 * physical key (`KeyS`), so ЙЦУКЕН and macOS Option chords reach the letter printed on the key.
 * Letter case comes from Shift alone, so CapsLock is ignored.
 */
export function normalized(k: KeyInput): string | undefined {
  const cased = (c: string) => (k.shift ? c.toUpperCase() : c.toLowerCase());
  if (isKey(k.key)) return k.key.length === 1 ? cased(k.key) : k.key;
  if (MODIFIERS.includes(k.key)) return undefined;
  const label = /^(?:Key([A-Z])|Digit([0-9]))$/.exec(k.code);
  return label === null ? undefined : cased(label[1] ?? label[2]!);
}

/** Where a keydown went. */
export type Step<C> =
  /** Not ours: the key goes on to the page. `cancelled` when it dropped an open scope. */
  | { kind: "pass"; cancelled: boolean }
  /** A scope opened, or re-opened from the root. */
  | { kind: "opened" }
  /** Esc closed the open scope. */
  | { kind: "closed" }
  /** A held key reached a leaf: kept from the browser, and nothing runs again. */
  | { kind: "held" }
  /** The leaf reached, and the sequence that reached it. */
  | { kind: "run"; command: C; sequence: string };

function pick(on: Chord | Trigger, platform: Platform): Chord {
  return "other" in on ? (platform === "mac" ? on.mac : on.other) : on;
}

function renderChord(c: Chord, platform: Platform): string {
  const letter = /^[A-Za-z]$/.test(c.key);
  const shift = letter && c.key === c.key.toUpperCase();
  const key = letter ? c.key.toLowerCase() : c.key === " " ? "Space" : c.key;
  const mods: [boolean | undefined, string, string][] = [
    [c.ctrl, "Ctrl+", "⌃"],
    [c.alt, "Alt+", "⌥"],
    [shift, "Shift+", "⇧"],
    [c.meta, "Meta+", "⌘"],
  ];
  return mods.map(([on, other, mac]) => (on ? (platform === "mac" ? mac : other) : "")).join("") + key;
}

/** As its keycaps read: `Ctrl+Shift+k` elsewhere, `⇧⌘k` on macOS; a letter lowercase, Shift spelled out. */
export function render(on: Chord | Trigger, platform: Platform): string {
  return renderChord(pick(on, platform), platform);
}

/** `primary`: reached by the leaf's own chord, not an `also`. */
type Item<C> = { label: string } & ({ id: string; run: C; primary: boolean } | { children: Level<C> });
type Level<C> = [Chord, Item<C>][];

const same = (a: Chord, b: Chord) => a.key === b.key && !!a.ctrl === !!b.ctrl && !!a.alt === !!b.alt && !!a.meta === !!b.meta;

/** A `Keymap` resolved for one platform, and the path a chord has opened into it. */
export class Trie<C> {
  /** The root, then `within` in order. */
  readonly #layers: Level<C>[];
  readonly #platform: Platform;
  /** The layer `#pending` descends. */
  #layer = 0;
  #pending: number[] = [];
  /** The open path started at a bare-key root scope reached with Alt: Alt held on is no part of its chords. */
  #heldAlt = false;

  /** A command `available` rejects is unbound; a scope left with nothing in it, too. `label` names a command. */
  constructor(keymap: Keymap<C>, platform: Platform, available: (c: C) => boolean, label: (c: C) => string) {
    const leaves = (bs: readonly Binding<C>[], seen: Map<string, C>): Map<string, C> => {
      bs.forEach(b => {
        if ("children" in b) return leaves(b.children, seen);
        if (!("run" in b)) return;
        if (seen.has(b.id)) throw new Error(`${JSON.stringify(b.id)} names two leaves`);
        seen.set(b.id, b.run);
      });
      return seen;
    };
    const layers = [keymap.root, ...(keymap.within ?? [])];
    const own = layers.map(bs => leaves(bs, new Map()));
    const [root, ...within] = own;
    for (const w of within)
      for (const id of w.keys()) if (root!.has(id)) throw new Error(`${JSON.stringify(id)} names a root leaf and one within an element`);
    const level = (bs: readonly Binding<C>[], own: ReadonlyMap<string, C>): Level<C> => {
      bs.forEach((b, i) => {
        const c = pick(b.on, platform);
        if (!isKey(c.key)) throw new Error(`${JSON.stringify(c)} names no key a keydown normalizes to`);
        if (bs.slice(0, i).some(o => same(pick(o.on, platform), c))) throw new Error(`${JSON.stringify(c)} is bound twice in one scope`);
      });
      return bs.flatMap((b): Level<C> => {
        if ("run" in b) return available(b.run) ? [[pick(b.on, platform), { label: label(b.run), id: b.id, run: b.run, primary: true }]] : [];
        if ("also" in b) {
          const run = own.get(b.also);
          if (run === undefined) throw new Error(`${JSON.stringify(b.also)} names no leaf of its layer`);
          return available(run) ? [[pick(b.on, platform), { label: label(run), id: b.also, run, primary: false }]] : [];
        }
        const children = level(b.children, own);
        return children.length === 0 ? [] : [[pick(b.on, platform), { label: b.label, children }]];
      });
    };
    this.#layers = layers.map((bs, i) => level(bs, own[i]!));
    this.#platform = platform;
  }

  #at(layer: number, path: readonly number[]): Level<C> {
    return path.reduce((l, i) => {
      const item = l[i]![1];
      if (!("children" in item)) throw new Error("a pending path only ever descends into scopes");
      return item.children;
    }, this.#layers[layer]!);
  }

  /** One keydown, its target inside the `within` layers `inside` (innermost first). With no scope open the first of those layers, then the root, to bind the chord decides. A miss drops the open scope, a lone modifier doesn't; a chord opening a scope pressed inside another (a key-repeating leader) restarts at that scope instead. A bare-key root scope is reached with Alt too, and reads its scopes' bare chords through Alt still held, but for a key repeating. In an editable a root leaf and an unmodified root chord leave it its typing and undo, a local bare printable chord its typing; a modified leader and an open scope's keys act. */
  key(k: KeyInput, inside: readonly number[]): Step<C> {
    const open = this.#pending.length > 0;
    if (k.composing) {
      this.#pending = [];
      return { kind: "pass", cancelled: open };
    }
    if (MODIFIERS.includes(k.key)) return { kind: "pass", cancelled: false };
    const key = normalized(k);
    if (key === undefined) {
      this.#pending = [];
      return { kind: "pass", cancelled: open };
    }
    if (open && key === "Escape") {
      this.#pending = [];
      return { kind: "closed" };
    }
    const unmodified = !(k.ctrl || k.alt || k.meta);
    const hit = (l: Level<C>) => l.findIndex(([c]) => same(c, { key, ctrl: k.ctrl, alt: k.alt, meta: k.meta }));
    const bare = (l: Level<C>) => l.findIndex(([c]) => same(c, { key }));
    let i = -1;
    if (open) {
      const level = this.#at(this.#layer, this.#pending);
      i = hit(level);
      if (i < 0 && this.#heldAlt && k.alt && !k.ctrl && !k.meta && !k.repeat) i = bare(level);
    }
    if (i < 0) {
      let fresh: [number, number, boolean] | undefined;
      for (const layer of [...inside.map(w => w + 1), 0]) {
        const j = hit(this.#layers[layer]!);
        if (j >= 0) {
          fresh = [layer, j, false];
          break;
        }
      }
      // A bare-key root scope is reached with Alt too: in a field the bare key types.
      if (fresh === undefined && k.alt && !k.ctrl && !k.meta) {
        const j = this.#layers[0]!.findIndex(([c, item]) => "children" in item && same(c, { key }));
        if (j >= 0) fresh = [0, j, true];
      }
      this.#pending = [];
      if (fresh === undefined) return { kind: "pass", cancelled: open };
      const [layer, j, viaAlt] = fresh;
      const leaf = "run" in this.#layers[layer]![j]![1];
      if (open && leaf) return { kind: "pass", cancelled: open };
      // At root a field keeps its typing (an unmodified chord, a leader's too) and its undo (a leaf); within an element, only its typing.
      const fields = layer === 0 ? leaf || unmodified : unmodified && key.length === 1;
      if (fields && k.editable) return { kind: "pass", cancelled: open };
      this.#layer = layer;
      this.#heldAlt = viaAlt;
      i = j;
    }
    const parent = this.#at(this.#layer, this.#pending);
    this.#pending.push(i);
    const sequence = this.#sequence(this.#pending);
    const item = parent[i]![1];
    if ("children" in item) return { kind: "opened" };
    this.#pending = [];
    return k.repeat ? { kind: "held" } : { kind: "run", command: item.run, sequence };
  }

  /** Drop the open scope (the window lost focus, a press moved on). Whether one was open. */
  cancel(): boolean {
    const open = this.#pending.length > 0;
    this.#pending = [];
    return open;
  }

  #sequence(path: readonly number[]): string {
    const out: string[] = [];
    let l = this.#layers[this.#layer]!;
    for (const i of path) {
      const [c, item] = l[i]!;
      out.push(renderChord(c, this.#platform));
      if ("children" in item) l = item.children;
    }
    return out.join(" ");
  }

  /** The open scope's hint; `undefined` while none is open. */
  hint(): Hint | undefined {
    if (this.#pending.length === 0) return undefined;
    const rows: HintRow[] = this.#at(this.#layer, this.#pending).map(([c, item]) => ({ chord: renderChord(c, this.#platform), label: item.label, scope: "children" in item }));
    return { prefix: this.#sequence(this.#pending), rows };
  }

  /** Every leaf bound with focus inside the layers `inside` (innermost first), depth-first: theirs in order, then the root's, each but those under a chord a layer before it binds. */
  #bound(inside: readonly number[]): [HelpRow, C][] {
    const out: [HelpRow, C][] = [];
    const walk = (l: Level<C>, prefix: string) => {
      for (const [c, item] of l) {
        const chord = renderChord(c, this.#platform);
        const sequence = prefix === "" ? chord : `${prefix} ${chord}`;
        if ("children" in item) walk(item.children, sequence);
        else if (item.primary) out.push([{ id: item.id, sequence, label: item.label }, item.run]);
      }
    };
    const claimed: Chord[] = [];
    for (const layer of [...inside.map(w => w + 1), 0]) {
      const l = this.#layers[layer]!;
      walk(l.filter(([c]) => !claimed.some(o => same(o, c))), "");
      claimed.push(...l.map(([c]) => c));
    }
    return out;
  }

  /** Every leaf bound with focus inside the layers `inside` (innermost first): see `key`. */
  help(inside: readonly number[]): HelpRow[] {
    return this.#bound(inside).map(([row]) => row);
  }

  /** What the leaf `id` runs with focus inside the layers `inside`; `undefined` while it is unbound there. */
  command(id: string, inside: readonly number[]): C | undefined {
    return this.#bound(inside).find(([row]) => row.id === id)?.[1];
  }
}
