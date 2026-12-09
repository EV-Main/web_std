import * as React from "react";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, within } from "@testing-library/react";
import { AccountMenu } from "../src/components/shell/account-menu";
import type { AccountView, Connection } from "../src/generated/account-menu";

const Glyph = () => null;

const open = (ui: React.ReactElement, name = "Account") => {
  const view = render(ui);
  fireEvent.click(view.getByRole("button", { name }));
  return { ...view, menu: view.getByRole("menu") };
};

const signedIn = (over: Partial<Extract<AccountView, { kind: "signedIn" }>> = {}): AccountView => ({
  kind: "signedIn",
  name: "Valera Admin",
  handle: "va@example.com",
  manage: null,
  connections: [],
  ...over,
});

describe("AccountMenu", () => {
  it("keeps the fixed order around the service's groups", () => {
    const { menu } = open(
      <AccountMenu
        account={signedIn({ manage: "https://id.example.com/settings" })}
        switchHref="/auth/login?prompt=select_account"
        groups={[{ id: "sa", items: [{ id: "account", href: "/account", label: "Account", description: "Account", icon: Glyph }] }]}
        onSignOut={() => {}}
      />,
    );
    const items = within(menu).getAllByRole("menuitem");
    expect(items.map(i => [i.textContent, i.getAttribute("href")])).toEqual([
      ["Manage account", "https://id.example.com/settings"],
      ["Account", "/account"],
      ["Switch account", "/auth/login?prompt=select_account"],
      ["Sign out", null],
    ]);
    expect(menu).toHaveTextContent(/^Valera Adminva@example\.com/);
  });

  it("draws initials, and offers no account center or switching it was not given", () => {
    const { getByRole, menu } = open(
      <AccountMenu account={signedIn({ name: null, handle: "@zed" })} onSignOut={() => {}} />,
    );
    expect(getByRole("button", { name: "Account" })).toHaveTextContent("Z");
    expect(within(menu).queryByText("Manage account")).toBeNull();
    expect(within(menu).queryByText("Switch account")).toBeNull();
  });

  it("signs out and closes", () => {
    const onSignOut = vi.fn();
    const { menu, queryByRole } = open(
      <AccountMenu account={signedIn({ name: "Ann" })} switchHref="/s" onSignOut={onSignOut} />,
    );
    fireEvent.click(within(menu).getByText("Sign out"));
    expect(onSignOut).toHaveBeenCalledOnce();
    expect(queryByRole("menu")).toBeNull();
  });

  it("reads as a sign-in when signed out, with an entry per offer", () => {
    const { getByRole, menu } = open(
      <AccountMenu
        account={{ kind: "signedOut", signIn: [{ provider: "github", href: "/auth/github" }, { provider: "google", href: "/auth/google" }] }}
        onSignOut={() => {}}
      />,
      "Sign in",
    );
    expect(getByRole("button", { name: "Sign in" }).querySelector('[data-slot="avatar"]')).toBeNull();
    expect(within(menu).getAllByRole("menuitem").map(i => [i.textContent, i.getAttribute("href")])).toEqual([
      ["Sign in with GitHub", "/auth/github"],
      ["Sign in with Google", "/auth/google"],
    ]);
    expect(within(menu).queryByText("Sign out")).toBeNull();
  });

  it("says why each connection can or cannot be used, and links its fix only where it cannot", () => {
    const base = { manage: "https://github.com/settings/installations/7", connect: "/auth/github" };
    const connections: Connection[] = [
      { provider: "github", login: "ada", state: "active", ...base },
      { provider: "google", login: null, state: "linked", ...base },
      { provider: "github", login: "ada", state: "broken", reason: "revoked", ...base },
      { provider: "github", login: "ada", state: "broken", reason: "expired", ...base },
    ];
    const { menu } = open(<AccountMenu account={signedIn({ connections })} onSignOut={() => {}} />);
    const rows = Array.from(menu.querySelectorAll<HTMLElement>('[data-slot="account-menu-connection"]'));
    expect(rows.map(r => r.dataset["state"])).toEqual(["active", "linked", "revoked", "expired"]);
    expect(rows[0]).toHaveTextContent("Connected as @ada");
    expect(rows[1]).toHaveTextContent("Signs you in; grants no access");
    const links = (row: HTMLElement) => within(row).getAllByRole("menuitem").map(a => [a.textContent, a.getAttribute("href")]);
    expect(links(rows[0]!)).toEqual([["Manage on GitHub", base.manage]]);
    expect(links(rows[1]!)).toEqual([["Grant access", "/auth/github"], ["Manage on Google", base.manage]]);
    expect(links(rows[2]!)[0]).toEqual(["Reconnect", "/auth/github"]);
    expect(rows[3]).toHaveTextContent("Access expired");
  });
});
