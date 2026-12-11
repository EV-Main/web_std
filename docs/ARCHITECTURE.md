# Architecture

`EV-Main/web_std` is the organisation's shared library for web products and the
services behind them: a UI kit, the product and ops plumbing every service
repeats, and the I/O-free domain vocabulary under both. Each library is one
thing in two languages. The Rust crate is the source of truth; the TypeScript
packages mirror its _semantics_ idiomatically.

Access is one-way: anything in the org may depend on web_std; web_std depends
on no product repo. What is specific to one business (Service-Arb's landing
machinery is `EV-Service-Arb/sites_tools`) lives with that business.

## Layout

```
web_std/
├── Cargo.toml       thin virtual workspace — anchors the crate at the repo root
├── theme.css · ev.css · tokens.css · motion.css   the design tokens, one copy for both languages
├── rust/
│   ├── src/         crate ev_lib: one library per Cargo feature, grouped by scope (below)
│   ├── classes/     crate ev_lib_classes: the kit's renderer-neutral data, token sheets
│   ├── gen/         crate ev_lib_gen: `nix run .#gen`
│   ├── uikit-viewer/  the Dioxus gallery app
│   └── tests/
├── ts/<pkg>/        one npm package per directory, flat (release tooling globs one level)
├── docs/            this file · .readme_assets/ (README.md is generated)
└── flake.nix        v_flakes dev shell + generated CI / README / configs
```

The shared tooling drives `cargo` from the repo root, so a **thin virtual
workspace** at `./Cargo.toml` anchors the crate there while its sources stay in
`rust/`.

```toml
ev_lib = { version = "0.31", default-features = false, features = ["architecture"] }
```

## Scopes

```
                    ┌────────────────────────────────┐
                    │ ui                             │
                    │  uikit: core · dioxus · leptos │   ts: uikit, marketing, mfe, keymap
                    │    └─▶ keymap                  │
                    │  active: mfe                   │
                    └───────────────┬────────────────┘
 ┌───────────────────────────┐      │     ┌─────────────────────────────────────┐
 │ product                   │      │     │ ops                                 │
 │  analytics · experiments  │      │     │  settings(+drift) · error_monitoring │
 └─────────────┬─────────────┘      │     │  otel · alerts · api · sqlite       │
               │                    │     │  views                              │
               │                    │     └─────────────────┬───────────────────┘
               ▼                    ▼                       ▼     ts: analytics, experiments,
                                                                      settings, error-monitoring, api, views
           ┌──────────────────────────────────────────────────┐
           │ kernel   architecture · i18n · types · accounts  │   ts: architecture, i18n
           └──────────────────────────────────────────────────┘
 codegen   ts_gen — build-time only, reached by no scope
 tooling   ts: figma-render — test-time only, no Rust twin
```

Scopes are modules of the one crate, not crates: `lib.rs` re-exports every
library under its flat feature name (`ev_lib::settings`, `ev_lib::uikit_dioxus`),
so the grouping is internal. Inside the crate, paths name the scope
(`crate::kernel::i18n`).

### Invariants

- **Edges only run down the drawing.** `product`, `ops` and `ui` may import
  `kernel`; nothing imports sideways or up. `ui` never imports `ops`: a page
  reports through what it is handed, not through a service's plumbing.
  `rust/tests/it/scopes.rs` fails on any other `crate::<scope>` edge.
- **`codegen` is build-time only.** No runtime scope imports it; consumers
  enable `ts_gen` in their own `gen` binary only.

## Component map

```
                         ┌───────────────────────── repo root ─────────────────────────┐
                         │ theme.css + ev.css ──concat──▶ tokens.css      motion.css   │
                         │ (hand-edited design tokens, the shared contract)             │
                         └───────────────┬─────────────────────────────────────────────┘
                                         │ read by
┌─ crate ev_lib_classes ─┐               │
│ class tables + consts, │               │
│ word sets (Side, …),   │               │
│ Labels defaults, copy, │               │
│ Icon table, timings,   │               │
│ cn!/fuse, CLASS_INVEN- │               │
│ TORY, TOKENS_CSS       │               │
└───────┬────────────────┘               │
        │ used by                        │
        ▼                                ▼
┌──────────────────── crate ev_lib (one library per Cargo feature) ────────────────────┐
│                                                                                      │
│  kernel (I/O-free, zero-dep)       ui                     product / ops (wasm-safe)  │
│  ┌──────────────┐          ┌───────────────────┐   ┌───────────┐ ┌────────────────┐ │
│  │ architecture │          │ uikit core: no DOM│   │ analytics │ │error_monitoring│ │
│  │ Id, Entity,  │          │ ├ dioxus port     │   │ (PostHog) │ │ (Sentry)       │ │
│  │ Repository,  │          │ └ leptos port     │   └───────────┘ └───────┬────────┘ │
│  │ UnitOfWork ✗─┼─Gateway  └───────────────────┘   ┌───────────┐         │ used by │
│  │ DomainEvent, │          (Gateway can't be       │experiments│ ┌───────▼──────┐  │
│  │ Specification│           enrolled in UoW)       │ ─sink▶    │ │ otel (native)│  │
│  └──────────────┘                                  │ no import │ └──────────────┘  │
│  ┌───────┐ ┌───────────────┐                       │ of        │ ┌──────────────┐  │
│  │ types │ │ i18n          │◀──┐ requires          │ analytics │ │ alerts       │  │
│  │ Phone,│ │ locales, t!,  │   │                   └───────────┘ │ (native,     │  │
│  │ Email │ │ ICU fmt,policy│ ┌─┴────────────┐ ┌──────────────┐   │  Discord)    │  │
│  └───────┘ └───────────────┘ │ mfe (wasm)   │                  └──────────────┘  │
│                              │ mfe! remotes │                  ┌──────────────┐    │
│                              └──────────────┘                  │ settings     │    │
│  ┌───────────────────────────────────┐                         │ settings!    │    │
│  │ codegen/ts_gen: Ts::{Const,Value, │                         │ (+drift)     │    │
│  │ Table,Union,Types} via serde+ts-rs│                         └──────────────┘    │
│  └─────────────┬─────────────────────┘                                             │
└────────────────┼────────────────────────────────────────────────────────────────────┘
                 ▼
┌─ crate ev_lib_gen (`nix run .#gen`, re-run by pre-commit hook) ──┐
│  build.rs:   every `pub const` of ev_lib_classes, per module ─┐  │
│  uikit():    tables, unions, Labels defaults, icons, ts-rs ───┴▶ │
│              ts/uikit/src/generated/*.ts                         │
│  shared():   i18n/{locales,policy}, mfe/manifest,                │
│              experiments/contract, settings/contract,            │
│              analytics/host                                      │
│              ─▶ ts/<pkg>/src/generated/*.ts                      │
│  css:        tokens/theme/ev ─▶ rust/classes/css + ts/uikit/styles
│  inventory:  ─▶ rust/classes/uikit-classes.txt                   │
└──────────────────────────────────────────────────────────────────┘
  uikit-viewer (Dioxus web app) ─uses─▶ ev_lib[uikit_dioxus,wasm]   ≙ ts/uikit/example
  tests/fixtures/<pkg>/*.json: vectors both languages' suites read
```

What of `ts/` is hand-written rather than generated, and why:
[`ts/README.md`](../ts/README.md#what-is-not-generated).

## The `architecture` kernel

Generic DDD building blocks every bounded context implements. Deliberately
I/O-free and `wasm32`-safe; concrete adapters (sqlx, an external ledger, …) live
in the consuming service.

| Trait / type (Rust)           | TypeScript form                   | Role                                                                             | Object-safe (Rust)?  |
| ----------------------------- | --------------------------------- | -------------------------------------------------------------------------------- | -------------------- |
| `Id<Tag, U>` / `Identifier`   | branded primitive `Id<Tag, U>`    | typed identity — a `TransferId` can't be passed where an `AccountId` is expected | no (always concrete) |
| `Entity` / `AggregateRoot`    | `interface`                       | stable identity; the transactional consistency boundary                          | no                   |
| `Repository` / `Reader`       | `interface` (phantom-bound)       | marker ports tying a port to one aggregate (CRUD lives on the leaf)              | yes                  |
| `Gateway`                     | `interface` (marker)              | anti-corruption boundary to an external transactional system                     | yes                  |
| `UnitOfWork`                  | `interface` (`Promise`)           | one atomic transaction; `commit`/`rollback` are terminal                         | yes                  |
| `DomainEvent` / `EmitsEvents` | discriminated union / `interface` | past-tense facts; defined, not yet wired (future outbox)                         | no                   |
| `Specification<T>`            | `interface` + combinators         | composable in-memory predicate                                                   | yes (core method)    |

## Consistency boundaries — Repository vs Gateway

Two independent consistency boundaries, encoded in the type system:

- A `UnitOfWork` is exactly one SQL (e.g. Postgres) transaction; repositories
  enroll in it.
- A `Gateway` is an external system (a ledger, a payment API). It is **never** a
  `Repository` and is **unreachable** from a `UnitOfWork` (there is no
  `UnitOfWork::gateway()`), so the type system forbids enrolling it in a local
  transaction. It owns its own identity, invariants, and atomicity.

Any operation spanning both is an explicit application-layer saga, not an atomic
transaction. The intended future mechanism is a `DomainEvent` written to an
outbox **inside the same `UnitOfWork`** as the state change — which is why
`DomainEvent` exists but is unwired today.

## The `uikit` library

A **dep-light** UI kit — 63 shadcn-semantics components — shipped as two Rust
ports over one core, `uikit_dioxus` (`ev_lib::uikit_dioxus`) and `uikit_leptos`
(`ev_lib::uikit_leptos`), and as the TS package `@evinvest/uikit` (React). It is
the kit consolidated out of the EV-invest apps (`cabinet`'s Dioxus components and
`landing`'s React bricks), so every app depends on one versioned source.

```
ev_lib_classes      class strings · variants · word sets · Labels defaults · copy · icons
      │             · cn!/fuse · tokens.css · CLASS_INVENTORY — everything TS needs too
      │
ev_lib::uikit       crate-private core, compiled when either port is on; no dioxus,
      │             no leptos, no web_sys. One plain struct per stateful component,
      │             `&mut self` methods over plain values (KeyInput, now_ms, Placement),
      │             read back as view data
  ┌───┴──────────────────────┐
uikit_dioxus             uikit_leptos       one reactive cell per instance + glue:
feature `uikit_dioxus`   feature `uikit_leptos`   events → core inputs, view data → markup
```

The core is `pub(crate)`: both ports live in this crate, so it never joins the
public interface. A port re-exports only the types a caller has to name to build
a prop (the `ev_lib_classes` variants, `Side`, `DismissReason`, `FormControlContext`,
…). The two features may be on together; neither pulls in the other's framework —
`wasm` reaches Dioxus only through the weak `dioxus?/web`. The Leptos port never
enables `ssr`, `hydrate` or `csr`; the consumer's own `leptos` picks one.

Unlike the kernel, `uikit` is **not** zero-dep and **not** I/O-free — a UI kit
inherently carries a renderer and styling helpers. What it keeps from the repo's
discipline:

- **Dep-light:** no `@radix-ui`, no `class-variance-authority`, no icon/charting/
  date/toast libraries. Variants are `enum`+`match` (Rust) / `as const` maps (TS)
  fused by the `cn!`/`cn` helper; overlay behaviour is hand-rolled; icons are
  inline SVG, each site's own frame around the shapes of one
  `ev_lib_classes::Icon` table.
- **Rust core, two Rust ports, TS mirror:** behaviour lives once, in the core;
  each Rust port is glue over it and renders the same markup from its own
  template (nothing in Rust can share a view across Dioxus and Leptos, so
  `rust/tests/it/parity.rs` is what holds them together). The TS port mirrors the
  semantics; canonical Tailwind class strings are identical per element across
  all three. Variants are the **superset** of the two original sources.
- **`tokens.css` is the contract:** the design tokens (CSS custom properties +
  Tailwind `@theme inline`) live once at the repo root. `nix run .#gen`
  flattens them into both languages — `ts/uikit/styles/` for npm and
  `rust/classes/css/` for the crate, the latter because Tailwind can neither
  scan nor `@import` a crates.io checkout. Every component class references a
  token; a consumer must `@import` the sheet.
- **Nothing derived is hand-written or copied:** `nix run .#gen` is the only
  producer of the TS class tables, word sets, Labels defaults, copy and icon
  table, the Tailwind class inventory (the tables plus every literal in the
  core and both ports) and the two token sheets, and the
  `generated` pre-commit hook re-runs it and re-stages. A committed artefact
  therefore cannot disagree with its source — which matters because the failure
  is silent: Tailwind answers an undefined token by emitting no rule, so a
  drifted sheet is a colour quietly going missing on a consumer, not a build
  error.
- **An intent enum sets custom properties; a base reads them.** A variant
  emits literals (`Size::Sm` sets `--control-box` and `--control-pad` to its
  rungs) and a component base reads them on whatever axis it sizes
  (`h-(--control-box)`, `px-(--control-pad)`), so
  no component keeps its own table of the same steps and every class stays a
  literal the inventory carries. A later fuse of the same property wins.

Because there is no renderer-agnostic portal and layout measuring is host-only,
the Rust overlays/engines carry documented fidelity gaps (inline positioning
instead of portals, keyboard instead of pointer-drag, no recharts/embla/vaul) —
the full list is in [`ts/uikit/README.md`](../ts/uikit/README.md#limitations).

### Invariants

- **A command binds into the keymap; a widget's own navigation reads `KeyInput`.** Anything with an
  id, a label and a place in help (a composer's Ctrl+Enter, an editor's Ctrl+B) is a `use_binding`
  leaf, within its element when it is the element's; Roving, Select, Slider, Command, Carousel and
  `enter_sends` keep their keys, which are behaviour and not commands.
- **The core is DOM-free and framework-free.** No `dioxus`, `leptos` or `web_sys`
  under `rust/src/ui/uikit/core/`. Keys arrive as a `keymap::KeyInput` (each port has
  `From<&its event>`); anything needing a clock takes `now_ms`; document order
  is an input (`Placement`, which the port answers from its DOM). The core never
  stores elements or callbacks — it keeps ids, and the port maps id → element /
  handler and carries out the effects the core returns (focus, scroll, select).
- **Each port is a reactive cell plus glue.** One reactive cell holds a
  component instance's core state; the port turns its events into core inputs
  and renders markup from the view data, deriving per-part reads so a change
  re-renders only the parts whose state changed. Behaviour a port re-implements
  is a bug in the split.
- **Both ports render the same HTML.** `rust/tests/it/parity.rs` renders every
  gallery entry through dioxus-ssr and Leptos SSR and compares them after
  canonicalising (attribute order and spelling, comments and hydration markers,
  whitespace-only text, and ids renamed by first appearance).
- **A component exists in both ports or neither.** The same test fails on a
  gallery label present on one side only, and on a `#[component]` exported by
  one port only; every exported component appears in a gallery entry.
- **Slot names come from `ev_lib_classes::Slot`.** Both ports render `Slot::X.as_str()`; TS types `data-slot` against the generated `DataSlot`, plus the TS-only names it declares itself. `rust/tests/it/slots.rs` and `ts/uikit/test/slots.test.ts` hold it.
- **A class table names a role, never a magnitude**
  ([spec/roles.md](spec/roles.md)). A literal where the theme has a role token
  is a missing token; `rust/tests/it/roles.rs` fails on one.
- **Three layers, edges only downward** (#234). Every component sits in
  `atomic/`, `derived/` or `shell/` — the same one in the core, both ports and
  TS. `atomic` renders no other component; `derived` composes `atomic` ones
  and nests no further; `shell` is app chrome and flows, and may render any
  layer. Only rendering counts: reusing another component's class table
  (`button_classes`, `buttonVariants`) is the atomic language, as are the
  tokens, `ev_lib_classes` and TS `icons/`. Modules stay flat in the public
  API. `parity.rs` (`components_render_only_lower_layers`) and
  `ts/uikit/test/layers.test.ts` fail on an upward or sideways render.

## The `keymap` library

Scoped keybinds — the `keymap` Cargo feature (`ev_lib::keymap`) and `@evinvest/keymap`. One model
for every surface that claims keys: the uikit (`FindProvider`, the `Hotbar`, the TS `KeymapProvider`), tilers,
the apps behind a leader, and a component's own commands (an editor's Ctrl+B) in its element's layer.

```
Keymap<C> { root: [Binding], within: [[Binding]] }   Binding { on: Trigger{other, mac}, node }
                │                                    node: Run { id, command: C } | Scope { label, children } | Also { id }
                │                                    within[i]: the layer of one element
                │ Trie::new(keymap, platform, available)    a leader is a root Scope;
                ▼                                           unavailable leaves and emptied scopes drop out
Trie<C> ── key(KeyInput, inside) ─▶ Step: Pass{cancelled} · Opened · Closed · Held · Run{command, sequence}
        ├─ hint()          ─▶ Hint { prefix, rows: [{chord, label, scope}] }   the open scope, in its layer
        ├─ help(inside)    ─▶ [HelpRow { id, sequence, label }]   the inside layers' leaves, then root's not shadowed
        └─ command(id, inside) ─▶ C                               a bound leaf, by id

inside: the layers whose element holds the keydown's target (or focus), innermost first

   ┌ root ───────────────────────────────┐
   │ Ctrl+K palette   Alt+S leader …      │   target outside the editor: root decides
   │   ┌ within[0]: editor ───────────┐  │
   │   │ Ctrl+K link  Ctrl+Enter save │  │   target inside: within[0] first, its Ctrl+K
   │   │ Esc drop                     │  │   shadows the palette; the leader still opens
   │   └──────────────────────────────┘  │
   └──────────────────────────────────────┘
```

A host owns what a keymap opens beyond its scopes (tilers' help aimed at a pane, the provider's
help dialog) and calls the trie for the rest, telling it which layers hold the keydown (`inside`): which
layers are bound is the page's to know, not the keydown's, so `inside` is an argument and not a field
of `KeyInput`. A leaf's `id` is what names it to anything that
reaches it without its keys: a control showing its keycaps, an agent listing and running what is
bound (the uikit's `useKeymap`). It is not the label, which changes with the language. No deps; with `wasm` the crate reads a
`KeyboardEvent` into a `KeyInput` and the platform from `navigator`. The TS twin is hand-written:
its view types (`Hint`, `HelpRow`, `Platform`) are generated, and `tests/fixtures/keymap/` pins the
behaviour both suites run.

### Invariants

- **The page's footprint is the root, plus Esc while a scope is open.** Every other chord waits
  behind a root scope (a leader). A miss closes the open scope; a lone modifier does not; a root
  scope's chord pressed inside another restarts at it.
- **A page has one keymap.** Whatever claims keys on it — the kit, a framework the app hosts
  (tilers), the app — binds into `keymap::page` (Rust) or the provider (TS): a listener of its own
  would hear the keys the page's acted on, and act on them again.
- **The page's keymap hears a key first**, ahead of the handlers of what it hosts (an element, a
  same-origin frame while it or a frame nested in it holds focus); what it leaves reaches them
  untouched. A key from a frame counts as aimed at an editable: the frame's app keeps its root
  chords. A cross-origin frame's keys are its own.
- **A keymap has layers.** Besides the root, a layer belongs to an element and holds only while the
  keydown's target is inside it. With no scope open, the layers holding the target are tried
  innermost first, then the root; the first to bind the chord decides, so an inner chord shadows the
  same chord further out only inside its element (an editor's Ctrl+K links there and opens the
  palette elsewhere). A pending scope remembers its layer. Reaching a bare-key root scope through
  Alt is the root's alone.
- **A leader opens from anywhere, a field included, and an open scope's next key is the keymap's**
  (kept from the field, so it is not typed). **A root leaf never acts from an editable**: typing
  and text undo stay the browser's. **A local chord acts from an editable inside its element**,
  unless it is a bare printable character (no Ctrl, Alt or Meta): that types, and the key does not
  fall through to outer layers. The element's owner knows its fields, so its modified chords and
  named keys (Enter, Esc, Tab, arrows) are its own to claim. A key during IME composition never acts and closes the open
  scope. The cost: on macOS, ⌥S inside a field opens the leader instead of typing `ß`.
- **Which key was pressed:** `key` when it is one printable ASCII char (letter case from Shift
  alone, so CapsLock is ignored); else `key` when it names a key (`Escape`, `ArrowUp`); else the
  Latin letter or digit of `code` (`KeyS` → `s`). So a layout binds by the letter it shows
  (Dvorak), ЙЦУКЕН by the Latin label printed on the same key, and macOS Option chords (`ß` from
  ⌥S) reach their letter.
- **A held key runs once.** A key-repeat reaching a leaf is kept from the browser and runs nothing.
- **One undo history per page** (uikit `UndoProvider`): a linear stack of `{ label, undo, redo }`,
  run one at a time in the order pressed, on root leaves (Ctrl+Z / ⌘Z; Ctrl+Shift+Z / ⇧⌘Z and
  Ctrl+Y redo), so a field keeps its own text undo. A new entry drops the undone ones. An entry
  writes back only while the state is still the value it left, and rejects otherwise: a rejection
  drops the whole history, which no longer describes the page. Only a reversible change pushes one.
- **A keymap resolves or panics.** A chord bound twice in one scope (a leader colliding with a root
  chord among them), a chord naming no key a keydown normalizes to, one id on two leaves of the root
  or of one layer (bound or not), a layer's id naming a root leaf, or an `Also` naming no leaf of its
  own layer fails resolution. An id may
  repeat across layers: they are instances of one component (two composers on a page).
- **A leaf has one primary chord: its own.** An `Also` is one more chord to a leaf of its layer (a
  search on Ctrl+K and under the leader): it runs and hints as the leaf, and drops out with it. Help,
  what is bound by id, and a control's keycaps show the primary.
- **A key is what the layout sends.** Nothing reads `KeyboardEvent.code` but `KeyInput::normalized`
  and the two conversions into a `KeyInput`; v_flakes' clippy config denies it everywhere else.
- **Anything a key runs is reachable by id.** Every leaf declares one, stable across releases and
  languages; running a bound leaf by id does what its keys do.

## The I/O libraries — analytics, error_monitoring, experiments

Three frontend-facing libraries that, unlike the kernel, **do network I/O**.
Each is a Cargo feature on the crate and an npm package under `ts/`, mirroring the
other's semantics.

| Cargo feature      | npm package                  | Purpose                        | Network I/O? | wasm-safe? |
| ------------------ | ---------------------------- | ------------------------------ | ------------ | ---------- |
| `analytics`        | `@evinvest/analytics`        | PostHog product analytics      | yes          | yes        |
| `error_monitoring` | `@evinvest/error-monitoring` | Sentry error monitoring        | yes          | yes        |
| `experiments`      | `@evinvest/experiments`      | A/B testing (frontend-only)    | via the host | yes        |

The property taxonomy is deliberate:

- **I/O-free** is a property of the **kernel only**. The kernel ships zero
  runtime deps and touches no host.
- **wasm-safe** holds for the kernel **and** both `uikit` ports **and** these three.
- **"no I/O" is *not*** a property of these three. Network I/O is their purpose:
  `analytics` POSTs PostHog events, `error_monitoring` reports to Sentry. Asking
  them to be I/O-free would defeat them.

Doing I/O while staying wasm-safe is reconciled by **per-target dep gating**.
Native builds use `reqwest`(rustls) / the `sentry` crate; wasm builds use
pure-Rust HTTP (the `reqwest` fetch backend plus `web-sys`/`js-sys`/`wasm-bindgen`),
selected through `[target.'cfg(target_arch="wasm32")']` tables behind the `wasm`
feature. `error_monitoring`'s native `sentry` crate is native-only and is never
linked into a wasm build. `experiments` is frontend-only and reports exposure
through an **injected sink** — it never imports `analytics`, so there is no
cross-library coupling. None of this touches the kernel, which stays I/O-free.

The TS packages expose backends through subpath exports — analytics
`.`/`./react`/`./node`; error-monitoring `.`/`./react`/`./node`/`./next`;
experiments `.`/`./react`/`./next` — with the vendor SDKs as optional
`peerDependencies`.

## The `settings` library

Typed env settings — the `settings` Cargo feature (`ev_lib::settings`, a
`settings!` macro) and `@evinvest/settings` (`createSettings`). Zero runtime
deps on both sides, like the kernel — but not I/O-free: reading the process
environment is its purpose (no files, no network). Env-only by design: no
config-file layer, no hot reload (a process's environment is fixed at `exec`).
The shared semantics — SCREAMING_SNAKE naming, required-by-default,
empty-string-is-unset, the bool/list parsing rules, aggregate error reporting,
secret redaction — are pinned by `tests/fixtures/settings/contract.json`, which
both suites read.
`presets` fixes the org-canonical shared names (`POSTHOG_KEY`, `SENTRY_DSN`,
`APP_ENV`) once, on both sides.

Drift watching is the one exception to zero-dep, and so sits behind its own
native-only feature, `settings_drift` (`tokio` + `tracing`): with it `settings!`
also generates `watch_drift()`, a never-returning future that polls the k8s
Secret mounted at `$SETTINGS_DRIFT_MOUNT` and warns when it no longer matches
the boot snapshot. Core `settings` is unchanged by it. `settings!` reaches the
method through a `#[doc(hidden)]` helper macro whose two cfg'd bodies are
resolved when ev_lib compiles, so it follows ev_lib's features, not the
consumer's. Rust-only: a browser bundle has no Secret to drift from.

Secrets deliberately live **outside** the library: sops-encrypted env files
(age keys) are committed to each consuming repo and decrypted only at the
boundary — direnv/`sops exec-env` in dev shells, `SOPS_AGE_KEY` in CI — so
apps stay sops-unaware and the library never links a decryption stack. The
workflow is documented in
[`rust/src/ops/settings/GUIDE.md`](../rust/src/ops/settings/GUIDE.md#secrets-the-sops-boundary).

## The `mfe` library

Microfrontend producers — the `mfe` Cargo feature (`ev_lib::mfe`, wasm-only, Dioxus) and
`@evinvest/mfe`. `mfe!` defines a custom element whose app runs with two root contexts per element
instance: the host's locale as a `Translator`, and `Hosted`, the element it is mounted into. What
the app hands the host goes through `Hosted` as the host-contract events:

- `dispatch_keymap(binding, within, run)` — `ev:keymap`: the binding joins the page's one keymap,
  under the scope the host gives the element, or with `within` (`detail.within`, an element inside
  this one) as that element's layer, until the returned `Bound` drops (its `AbortSignal` aborts).
  The host names each leaf `<tag>/<id>`, and refuses a `within` outside the element. An element has
  no shadow root, so a keydown's `composedPath` reaches it.
- `dispatch_undo(label, undo, redo)` — `ev:undo`: an entry for the page's one undo history; an
  `Err` from either future rejects it.

A hosted element never adds a keydown listener of its own: the uikit binds its keys (`FindProvider`'s) through
`Hosted` when it is there, and into the page's own keymap (one `window` capture listener) when the
Rust app is the page. A TS element dispatches the same events (`dispatchKeymap`, `dispatchUndo`);
the host side is the uikit's `KeymapProvider` (`elements`: the scope per tag) and `UndoProvider`,
which hear them at `window` and read `detail` as untrusted, a malformed one a thrown error naming
the element.

### Invariants

- **An element claims no root chord.** Its bindings sit under the scope its host assigns its tag;
  an element with none assigned is refused, and its leaf ids sit under its tag, so two elements never collide. They are bound while the
  element is connected (a Dioxus one keeps running detached) and until its signal aborts.

## The `api` library

A service's operations as one table of routes (`ev_lib::api`, `rust/src/ops/api/README.md`): its
router and its OpenAPI document both derive from it — a route's schemas from its handler's
signature, its description from the handler's `///` (`api_docs`, a `build.rs` step), its id from the
handler's name. A refusal (`{code, error}`), the codes an operation answers (`x-errors`), its socket
(`x-socket`) and a Rust client of it (`rust_client`, `api_gen`) follow from the same signatures.

Its TS side is `@evinvest/api` ([`ts/api/README.md`](../ts/api/README.md)), generic over the `paths`
the consuming repo generates from the same document: answers checked against the document, refusals
typed by their code and held to the operation's `x-errors`, URLs from its paths (`x-socket` gives the
scheme), and reads that follow the live socket on exactly the tables their answer names (`x-sa-reads`).
It also owns both ends of the page's live relay on `window` (`ev:live*`), so a host page and the
microfrontends in it read one socket.

## The `views` library

A service's views (where a person can be on its pages) as one enum, a variant per view
(`ev_lib::views`, `#[derive(Views)]`, `rust/src/ops/views/README.md`): a path's `{param}` is a
field, every other field a query key, the variant's `///` its description, `needs` the permission
that opens it, `key` its nav letter. The derive gives each view's href and its parse, and the table
the document carries as `x-views` (`api::document(…, Some(View::table()))`), which the service's
gen writes out as `VIEWS` for `@evinvest/views` ([`ts/views/README.md`](../ts/views/README.md)).

```
#[derive(Views)] enum View ── table() ──▶ Table = x-views ─┬─ document(…, Some(table))
       │ at() / from_at()                                  ├─ Ts::Value { "VIEWS" } ─▶ @evinvest/views
       ▼                                                   └─ Table::nest(service, theirs): a host's
At { view, params } ◀── href / parse, one codec read off the table's schemas, in both languages
```

State beside every view (`#[views(carried = T)]`) is the page's: links carry none of it, the page
keeps it across moves. A typed nest takes another enum's views under its path; a foreign one
(`nest = "<service>"`) is filled by the host with that service's table, as the conductor's catalog
does. With `views_dioxus`, a `Routable` routes through one catch-all, `Routed<View>`.

### Invariants

- **A view parses its own href.** Every table is checked when first built, on a sampled value of
  every view: a service's document test gets it by building its table.
- **One codec, both languages.** Rust and TS read the same table the same way; the vectors in
  `tests/fixtures/views/` hold them to it.
- **Nothing is guessed.** A key no view or carried state has, a value of the wrong form, two views of
  one path: each is refused, not routed somewhere close.

## The `sqlite` library

Which tables a service's statements read and write, as SQLite reports them, so no live topic is
written by hand (`ev_lib::sqlite`, native-only). `sqlite::pool` gives the service's pool. While a
connection is held it has an SQLite authorizer (reads; the statement cache is off, so every
statement is authorized) and an update hook (rows changed), and its commit and rollback hooks
decide what of that stands.

- A committed write is told to the service's sink as `<service>.<table>`, one topic per table whose
  rows it changed (a trigger's and a cascade's included; a write matching no row tells nothing),
  when the connection that made it goes back to the pool or closes. A request, a background task
  and a migration are told alike, and a rolled-back write is not told. A `WITHOUT ROWID` table,
  whose rows the update hook does not see, is refused at connect.
- A GET operation's answer carries `x-sa-reads`: the topics its handler read, empty when it read
  none. The stamping begins where the gate (`api`'s `Gated`) hands over to the handler, so the
  gate's reads are never among them.
- A table a client can follow is a `main` table that is not SQLite's (`sqlite_*`) and not sqlx's
  `_sqlx_migrations`. A view is told by its tables. A temp table and a table-valued function
  (`json_each`) are not told.

### Invariants

- **No statement goes unrecorded.** A pooled connection is bound to the task that takes it, before
  it is handed over and after its queue has run. An unbound connection's statement on a table is
  refused.

## The `accounts` library

What every service with accounts would otherwise write again: `accounts` (kernel) names who a person is to a
service and what an account control shows of them; `accounts_server` (`ev_lib::accounts_server`, native) is the
protocol that proves and keeps it.

```
browser ─login/{p}─▶ SignIn ─PKCE+state+nonce─▶ provider ─code─▶ SignIn::finish ─Proven─▶ the service's directory
                     (Transaction in the Store)                                            │ who it is to the service,
                                                                                           ▼ whether its grant is kept
cookie ◀─ Sessions (id → the service's payload, csrf) ◀──────────────────────── account ◀──┤
                                                                                           ▼
tool ─401 discovery─▶ cli: Ask → Codes (one-time, replay ends what it opened) → session    Custody<P: Delegates>
                                                                                  sealed under (provider, subject, account, slot)
                                                                                  refreshed ahead, one Flight per grant, written
                                                                                  over the refresh token it spent (Grants::swap)
```

A standalone service mounts it whole (`Accounts`: routes under `/auth`, `gate` for its own); one with policy of its
own (concierge) mounts the pieces. Only a provider whose grant is kept implements `Delegates`, so only it has a
custody. The stores are a port: in-process, SQLite (a file of the service's), Redis; a service brings its own
`Grants` where its accounts live. Every page a person sees of it is one `Page`, which a service with pages of its own
draws them with too.

### Invariants

- **Protocol in the library, meaning in the service.** Who an identity is, what a session holds and who may be
  handed a token are the service's, through its directory, its payload and its own policy; nothing here decides them.
- **A token never reaches a browser.** Sessions hold an opaque id; a grant's tokens leave only to the service that
  keeps it.
- **Sealed at rest, under its binding.** A sealed value opens only with the binding it was sealed under: a blob moved
  to another row, account or slot does not open.
- **One refresh in flight per grant.** A provider rotates the refresh token: a second use breaks the grant.
- **A grant or session that does not open is an error,** never read as absent or as another state.

## Generated TypeScript — `ts_gen`

`ev_lib::ts_gen` is the machinery `ev_lib_gen` writes this repo's TS with, opened
to every repo: a downstream mirror of a Rust type or value is generated from the
Rust, never re-typed. A repo keeps one `gen` binary that lists its modules as
`Ts` exports, exposes it as `nix run .#gen` (the header every module carries),
commits the output and re-runs it from a `generated` pre-commit hook.

- **Types** go through `ts-rs`: `#[derive(TS)]` beside `Serialize`, and
  `Ts::types::<T>()` declares `T` and every type it names, as serde writes them.
  `ts-rs` keeps `u64`/`i64` as `bigint` (see Cross-language parity): a wire type
  that wants `number` says so with `#[ts(type = "number")]`.
- **Values** — the variants of an enum, a role/permission table — go through
  serde (`Ts::Value`), so their words are the wire's and the logic that computes
  them (`Role::may`) stays in Rust; TS gets the table, not a second predicate.
- **Closed word sets** — `Ts::Union` emits the array and its type together,
  from the Rust words (`as_str`), so a TS parser's `oneOf` and the type agree.

In this repo the derives a runtime type needs only for generation sit behind
`#[cfg_attr(feature = "ts_gen", …)]` (ev_lib's `ts_gen`, ev_lib_classes' own
`ts_gen`), so no runtime build carries them. Whatever the uikit TS needs is
data in `ev_lib_classes`, which `ev_lib_gen` reads without compiling either
port; its `build.rs` lists every `pub const` there, so a new class string,
timing or line of copy is one edit.

## Cross-language parity

The TS packages are not line-by-line translations; they preserve the _semantics_
of the Rust public API while reading like idiomatic TS. The full mapping and the
intentional divergences (errors, numbers, serialization) are the source of truth
in [`ts/architecture/README.md`](../ts/architecture/README.md). The load-bearing
ones:

- **Numbers** — `u64`/`u128` and anything precision-sensitive map to `bigint`,
  never `number` (an f64 loses precision past 2⁵³). Numeric ids are `bigint`.
- **Errors** — `Option<T>` → `T | undefined`; the one fallible async op
  (`UnitOfWork`) rejects its `Promise` (throws) rather than returning a `Result`.
- **Typed ids** — branded primitives, so `===` and `Map`/`Set` keys work
  natively; no `underlying()` indirection.

## Source of truth

- The **Rust crate is canonical**. When the kernel's behaviour changes, change
  Rust first, then bring the TS port back into parity. The TS README's mapping
  table is the contract between the two.
- A new library = a Rust module behind a Cargo feature **and** (if it has a TS
  consumer) a package under `ts/`. Keep the feature name and the package name in
  step, following the naming convention: **snake_case in Rust, kebab-case in TS;
  identical when single-token** (`architecture` ↔ `ts/architecture`;
  `error_monitoring` ↔ `ts/error-monitoring`).

