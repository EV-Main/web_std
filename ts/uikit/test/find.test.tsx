import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { arrange, FindField, FindProvider, press, typed, useSection, type Kept, type State } from "../src/components/shell/find";
import { KeymapProvider, type Scoped } from "../src/components/shell/keymap";
import { FIND_LABELS } from "../src/generated/find";
import type { HelpRow } from "@evinvest/keymap";

interface Bound extends HelpRow, Scoped {}

const F = JSON.parse(readFileSync(join(import.meta.dirname, "../../../tests/fixtures/find/find.json"), "utf8")) as {
  now: number;
  entries: { section: { id: string; title: string; prefix: string; verb: string }; rows: { id: string; title: string }[] }[];
  cases: { name: string; bound?: Bound[]; kept?: Kept; typed?: string[]; keys?: string[]; expect: unknown }[];
};

describe("Find ranks as the Rust core does (tests/fixtures/find)", () => {
  const entries = F.entries.map(e => ({ section: e.section, rows: e.rows.map(r => ({ ...r, run: () => {} })) }));
  for (const c of F.cases)
    it(c.name, () => {
      const bound = new Map((c.bound ?? []).map(b => [b.id, { id: b.id, label: b.label, sequence: b.sequence }]));
      const scopes = new Map((c.bound ?? []).map(b => [b.id, { labels: b.labels, keys: b.keys }]));
      const kept = c.kept ?? { uses: {}, recent: [], folded: [] };
      const view = (s: State) => arrange(entries, bound, scopes, kept, FIND_LABELS, s, F.now, { leaf: () => {}, again: () => {} });
      let s: State = { text: "", narrow: null, active: null };
      for (const t of c.typed ?? []) s = typed(t, s, view(s));
      for (const k of c.keys ?? []) s = press(k, s, view(s)).state;
      const v = view(s);
      expect({
        narrow: s.narrow,
        text: s.text,
        recent: v.recent.map(i => i.key),
        band: v.banded.map(i => i.key),
        groups: v.groups.map(g => ({ section: g.section.id, items: g.items.map(i => i.key), total: g.total })),
        current: v.current?.key ?? null,
      }).toEqual(c.expect);
    });
});

function Owner({ run }: { run: () => void }) {
  useSection({ id: "places", title: "Places", prefix: "place", verb: "Open" }, [{ id: "1", title: "Aquafix", run }]);
  return null;
}

describe("FindField", () => {
  it("opens the search with the field's placeholder, and ↵ runs the row and closes it", () => {
    const run = vi.fn();
    Object.defineProperty(HTMLElement.prototype, "scrollIntoView", { configurable: true, value: vi.fn() }); // jsdom has none
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <FindProvider on={{ other: { key: "k", ctrl: true }, mac: { key: "k", meta: true } }} also={[{ on: { key: "/" }, where: "leader" }]}>
          <Owner run={run} />
          <FindField />
        </FindProvider>
      </KeymapProvider>,
    );
    const field = screen.getByRole("button", { name: /Search everything/ });
    expect(field).toHaveTextContent("Ctrl+k");
    fireEvent.click(field);
    const box = screen.getByRole("combobox");
    fireEvent.change(box, { target: { value: "aqua" } });
    fireEvent.keyDown(box, { key: "Enter" });
    expect(run).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("combobox")).toBeNull();
    fireEvent.keyDown(window, { key: "s", code: "KeyS", altKey: true });
    fireEvent.keyDown(window, { key: "/", code: "Slash" });
    expect(screen.getByRole("combobox")).toBeTruthy();
  });
});
