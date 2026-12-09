import * as React from "react";
import { describe, expect, it, vi } from "vitest";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { dispatchKeymap } from "@evinvest/mfe";
import { KeymapProvider, type Leaf, type PageKeymap, useBinding, useKeymap } from "../src/components/shell/keymap";

function Bind({ on, label, run, where }: { on: string; label: string; run: Leaf["run"]; where?: "leader" | "root" }) {
  useBinding({ on: { key: on }, id: label, run: { label, run } }, where);
  return null;
}

function Go({ home }: { home: () => void }) {
  useBinding({ on: { key: "g" }, label: "go", children: [{ on: { key: "h" }, id: "go.home", run: { label: "Home", run: home } }] });
  return null;
}

const press = (init: KeyboardEventInit, target: EventTarget = document.body, realm: typeof globalThis = globalThis) => {
  const e = new realm.KeyboardEvent("keydown", { bubbles: true, cancelable: true, ...init });
  act(() => {
    target.dispatchEvent(e);
  });
  return e;
};
const focusFrame = (frame: HTMLIFrameElement, from: Window) =>
  act(() => {
    frame.focus();
    from.dispatchEvent(new FocusEvent("blur"));
  });
const pressInto = (w: Window & typeof globalThis) => (init: KeyboardEventInit) => press(init, w.document.body, w);
const leader = () => press({ key: "s", code: "KeyS", altKey: true });
const hint = () => document.querySelector('[data-slot="key-hint"]');

describe("KeymapProvider", () => {
  it("opens the leader's hint, runs a leaf, and keeps the browser from both keys", () => {
    const run = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={run} />
      </KeymapProvider>,
    );
    expect(leader().defaultPrevented).toBe(true);
    expect(hint()).toHaveTextContent("Alt+s");
    expect(hint()).toHaveTextContent("Assistant");
    expect(press({ key: "a", code: "KeyA" }).defaultPrevented).toBe(true);
    expect(run).toHaveBeenCalledTimes(1);
    expect(hint()).toBeNull();
    press({ key: "a", code: "KeyA" });
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("reaches the leader on a Russian layout, and a nested scope", () => {
    const home = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Go home={home} />
      </KeymapProvider>,
    );
    press({ key: "ы", code: "KeyS", altKey: true });
    press({ key: "п", code: "KeyG" });
    expect(hint()).toHaveTextContent("Alt+s g");
    press({ key: "р", code: "KeyH" });
    expect(home).toHaveBeenCalledTimes(1);
  });

  it("opens the leader from a field and keeps its next key from it; a root leaf stays the field's", () => {
    const run = vi.fn();
    const undo = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={run} />
        <Bind on="Z" label="Undo" run={undo} where="root" />
        <textarea />
      </KeymapProvider>,
    );
    const field = screen.getByRole("textbox");
    expect(press({ key: "Z", code: "KeyZ", shiftKey: true }, field).defaultPrevented).toBe(false);
    expect(undo).not.toHaveBeenCalled();
    expect(press({ key: "ß", code: "KeyS", altKey: true }, field).defaultPrevented).toBe(true);
    expect(hint()).toHaveTextContent("Assistant");
    expect(press({ key: "a", code: "KeyA" }, field).defaultPrevented).toBe(true);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("lists exactly the bound leaves in the help, which ? opens and Esc closes", () => {
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={() => {}} />
        <Bind on="l" label="Copy link" run={null} />
        <Bind on="y" label="Redo" run={() => {}} where="root" />
      </KeymapProvider>,
    );
    leader();
    press({ key: "?", code: "Slash", shiftKey: true });
    const rows = [...document.querySelectorAll('[data-slot="key-help-row"]')].map(r => r.textContent);
    expect(rows).toEqual(["AssistantAlt+s a", "KeybindsAlt+s ?", "Redoy"]);
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(document.querySelector('[data-slot="key-help"]')).toBeNull();
  });

  it("drops a binding with the component that contributed it, and runs its latest closure", () => {
    const first = vi.fn();
    const second = vi.fn();
    const tree = (run: () => void, mounted: boolean) => (
      <KeymapProvider leader={{ key: "s", alt: true }}>{mounted && <Bind on="a" label="Assistant" run={run} />}</KeymapProvider>
    );
    const view = render(tree(first, true));
    view.rerender(tree(second, true));
    leader();
    press({ key: "a", code: "KeyA" });
    expect([first.mock.calls.length, second.mock.calls.length]).toEqual([0, 1]);
    view.rerender(tree(second, false));
    leader();
    expect(press({ key: "a", code: "KeyA" }).defaultPrevented).toBe(false);
  });

  it("goes ahead of the page's own handlers, which get only what it leaves", () => {
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={() => {}} />
      </KeymapProvider>,
    );
    const seen: string[] = [];
    const own = (e: KeyboardEvent) => seen.push(e.key);
    document.addEventListener("keydown", own, { capture: true });
    leader();
    press({ key: "a", code: "KeyA" });
    press({ key: "x", code: "KeyX" });
    document.removeEventListener("keydown", own, { capture: true });
    expect(seen).toEqual(["x"]);
  });

  it("hears a same-origin frame while it holds focus: its own keys first, the rest to the frame", () => {
    const run = vi.fn();
    const undo = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={run} />
        <Bind on="Z" label="Undo" run={undo} where="root" />
        <iframe title="framed" />
      </KeymapProvider>,
    );
    const frame = screen.getByTitle<HTMLIFrameElement>("framed");
    const inner = frame.contentWindow! as Window & typeof globalThis;
    const seen: string[] = [];
    inner.document.addEventListener("keydown", e => seen.push(e.key));
    focusFrame(frame, window);
    const pressIn = pressInto(inner);
    expect(pressIn({ key: "s", code: "KeyS", altKey: true }).defaultPrevented).toBe(true);
    expect(hint()).toHaveTextContent("Assistant");
    pressIn({ key: "a", code: "KeyA" });
    expect(run).toHaveBeenCalledTimes(1);
    expect(pressIn({ key: "x", code: "KeyX" }).defaultPrevented).toBe(false);
    expect(pressIn({ key: "Z", code: "KeyZ", shiftKey: true }).defaultPrevented).toBe(false);
    expect(undo).not.toHaveBeenCalled();
    expect(seen).toEqual(["x", "Z"]);
    act(() => {
      window.dispatchEvent(new FocusEvent("focus"));
    });
    pressIn({ key: "s", code: "KeyS", altKey: true });
    expect(seen).toEqual(["x", "Z", "s"]);
  });

  it("keeps hearing a focused frame while bindings come and go", () => {
    const run = vi.fn();
    const tree = (mounted: boolean) => (
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={run} />
        {mounted && <Bind on="b" label="Other" run={() => {}} />}
        <iframe title="framed" />
      </KeymapProvider>
    );
    const view = render(tree(false));
    const frame = screen.getByTitle<HTMLIFrameElement>("framed");
    focusFrame(frame, window);
    view.rerender(tree(true));
    const pressIn = pressInto(frame.contentWindow! as Window & typeof globalThis);
    pressIn({ key: "s", code: "KeyS", altKey: true });
    pressIn({ key: "a", code: "KeyA" });
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("follows focus into a frame nested in a frame", () => {
    const run = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Bind on="a" label="Assistant" run={run} />
        <iframe title="outer" />
      </KeymapProvider>,
    );
    const outer = screen.getByTitle<HTMLIFrameElement>("outer");
    const outerWin = outer.contentWindow! as Window & typeof globalThis;
    const nested = outerWin.document.body.appendChild(outerWin.document.createElement("iframe"));
    focusFrame(outer, window);
    focusFrame(nested, outerWin);
    const pressIn = pressInto(nested.contentWindow! as Window & typeof globalThis);
    pressIn({ key: "s", code: "KeyS", altKey: true });
    pressIn({ key: "a", code: "KeyA" });
    expect(run).toHaveBeenCalledTimes(1);
  });

  it("binds an element's keys under the scope its host assigns, while it is connected and until it aborts", () => {
    const leads = vi.fn();
    render(
      <KeymapProvider leader={{ key: "s", alt: true }} elements={{ "mfe-sites": { on: { key: "x" }, label: "Sites" } }}>
        <Bind on="a" label="Assistant" run={() => {}} />
      </KeymapProvider>,
    );
    const element = document.body.appendChild(document.createElement("mfe-sites"));
    const inner = element.appendChild(document.createElement("div"));
    const contributed = new AbortController();
    act(() => dispatchKeymap(inner, { on: { key: "l" }, id: "leads", run: { label: "Leads", run: leads } }, contributed.signal));
    leader();
    expect(hint()).toHaveTextContent("Sites");
    press({ key: "x", code: "KeyX" });
    expect(hint()).toHaveTextContent("Alt+s x");
    press({ key: "l", code: "KeyL" });
    expect(leads).toHaveBeenCalledTimes(1);

    element.remove();
    leader();
    expect(hint()).not.toHaveTextContent("Sites");
    press({ key: "Escape", code: "Escape" });
    document.body.appendChild(element);
    leader();
    press({ key: "x", code: "KeyX" });
    press({ key: "l", code: "KeyL" });
    expect(leads).toHaveBeenCalledTimes(2);

    act(() => contributed.abort());
    leader();
    expect(hint()).not.toHaveTextContent("Sites");
    element.remove();
  });

  it("refuses an element's keys when its host assigns it no scope", () => {
    const errors: unknown[] = [];
    const onError = (e: ErrorEvent) => {
      errors.push(e.error);
      e.preventDefault();
    };
    window.addEventListener("error", onError);
    vi.spyOn(console, "error").mockImplementation(() => {});
    render(<KeymapProvider leader={{ key: "s", alt: true }}>{null}</KeymapProvider>);
    const element = document.body.appendChild(document.createElement("mfe-stray"));
    act(() => dispatchKeymap(element, { on: { key: "l" }, id: "leads", run: { label: "Leads", run: () => {} } }, new AbortController().signal));
    window.removeEventListener("error", onError);
    vi.restoreAllMocks();
    element.remove();
    expect(String(errors[0])).toMatch(/<mfe-stray>/);
  });

  it("refuses two bindings on one chord", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    expect(() =>
      render(
        <KeymapProvider leader={{ key: "s", alt: true }}>
          <Bind on="a" label="One" run={() => {}} />
          <Bind on="a" label="Two" run={() => {}} />
        </KeymapProvider>,
      ),
    ).toThrow(/twice/);
    vi.restoreAllMocks();
  });

  it("refuses one id on two leaves", () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    expect(() =>
      render(
        <KeymapProvider leader={{ key: "s", alt: true }}>
          <Bind on="a" label="One" run={() => {}} />
          <Bind on="b" label="One" run={() => {}} where="root" />
        </KeymapProvider>,
      ),
    ).toThrow(/names two leaves/);
    vi.restoreAllMocks();
  });

  it("lists what is bound now by id, an element's under its tag, and runs one as its keys would", () => {
    const leads = vi.fn();
    let keymap: PageKeymap | undefined;
    const Probe = () => {
      keymap = useKeymap();
      return null;
    };
    render(
      <KeymapProvider leader={{ key: "s", alt: true }} elements={{ "mfe-sites": { on: { key: "x" }, label: "Sites" } }}>
        <Bind on="a" label="Assistant" run={() => {}} />
        <Bind on="l" label="Copy link" run={null} />
        <Probe />
      </KeymapProvider>,
    );
    const element = document.body.appendChild(document.createElement("mfe-sites"));
    act(() => dispatchKeymap(element, { on: { key: "l" }, id: "leads", run: { label: "Leads", run: leads } }, new AbortController().signal));
    expect([...keymap!.bound.values()]).toEqual([
      { id: "Assistant", sequence: "Alt+s a", label: "Assistant" },
      { id: "mfe-sites/leads", sequence: "Alt+s x l", label: "Leads" },
      { id: "key-help", sequence: "Alt+s ?", label: "Keybinds" },
    ]);
    leader();
    act(() => keymap!.run("mfe-sites/leads"));
    expect(leads).toHaveBeenCalledTimes(1);
    expect(hint()).toBeNull();
    expect(() => keymap!.run("Copy link")).toThrow(/Copy link/);
    element.remove();
  });
});

describe("KeymapProvider layers", () => {
  it("binds within a ref'd element: its Ctrl+B acts from a field inside it and shadows the root's, which holds outside it", () => {
    const local = vi.fn();
    const root = vi.fn();
    const cut = vi.fn();
    function Board() {
      useBinding({ on: { key: "b", ctrl: true }, id: "board", run: { label: "Board", run: root } }, "root");
      return null;
    }
    function Composer() {
      const ref = React.useRef<HTMLDivElement>(null);
      useBinding({ on: { key: "b", ctrl: true }, id: "bold", run: { label: "Bold", run: local } }, ref);
      useBinding({ on: { key: "x" }, id: "cut", run: { label: "Cut", run: cut } }, ref);
      return (
        <div ref={ref}>
          <textarea aria-label="inside" />
          <button type="button">in</button>
        </div>
      );
    }
    render(
      <KeymapProvider leader={{ key: "s", alt: true }}>
        <Board />
        <Composer />
        <button type="button">outside</button>
      </KeymapProvider>,
    );
    const field = screen.getByRole("textbox", { name: "inside" });
    const outside = screen.getByRole("button", { name: "outside" });
    expect(press({ key: "b", code: "KeyB", ctrlKey: true }, field).defaultPrevented).toBe(true);
    expect([local.mock.calls.length, root.mock.calls.length]).toEqual([1, 0]);
    expect(press({ key: "b", code: "KeyB", ctrlKey: true }, outside).defaultPrevented).toBe(true);
    expect([local.mock.calls.length, root.mock.calls.length]).toEqual([1, 1]);
    expect(press({ key: "x", code: "KeyX" }, field).defaultPrevented).toBe(false);
    expect(press({ key: "x", code: "KeyX" }, outside).defaultPrevented).toBe(false);
    expect(cut).not.toHaveBeenCalled();
    expect(press({ key: "x", code: "KeyX" }, screen.getByRole("button", { name: "in" })).defaultPrevented).toBe(true);
    expect(cut).toHaveBeenCalledTimes(1);
  });
});
