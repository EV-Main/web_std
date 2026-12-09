"use client";

import * as React from "react";
import { cn } from "../../lib/cn";
import { Avatar, AvatarFallback } from "../atomic/avatar";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "../atomic/dropdown-menu";
import type { NavGroup } from "./nav-model";
import { useControllableState } from "../../primitives/use-controllable-state";
import { toneClasses, type Tone } from "../../generated/tone";
import {
  ACCOUNT_MENU_CONNECTION,
  ACCOUNT_MENU_CONNECTION_ACTIONS,
  ACCOUNT_MENU_CONNECTION_LINK,
  ACCOUNT_MENU_CONNECTION_PROVIDER,
  ACCOUNT_MENU_CONNECTION_STATUS,
  ACCOUNT_MENU_CONTENT,
  ACCOUNT_MENU_CONTENT_PROFILE,
  ACCOUNT_MENU_FACE,
  ACCOUNT_MENU_GROUP_LABEL,
  ACCOUNT_MENU_HANDLE,
  ACCOUNT_MENU_INITIALS,
  ACCOUNT_MENU_LABELS,
  ACCOUNT_MENU_NAME,
  ACCOUNT_MENU_SIGN_IN,
  ACCOUNT_MENU_TRIGGER,
  ACCOUNT_MENU_WHO,
  type AccountView,
  type Connection,
  type Provider,
} from "../../generated/account-menu";
import {
  ProfileCard,
  ProfileSettingRows,
  ProfileTabs,
  type AccountMenuProfile,
  type AccountMenuTab,
} from "./account-menu-profile";

export type { AccountMenuProfile, AccountMenuTab };

/** The kit's English, overridable per field. `{provider}` and `{login}` are filled in. */
export type AccountMenuLabels = { [K in keyof typeof ACCOUNT_MENU_LABELS]?: string };
type Copy = Required<AccountMenuLabels>;

export interface AccountMenuProps {
  /** Who is signed in and what they connected, or how to sign in. */
  account: AccountView;
  /** A full page load to the sign-in that offers the account chooser; a standalone service has none. */
  switchHref?: string | undefined;
  /** The service's own entries, between the connections and switching. Draws `label`, `icon`, `external`. */
  groups?: readonly NavGroup[];
  onSignOut: () => void;
  linkComponent?: React.ElementType;
  labels?: AccountMenuLabels;
  /**
   * The wide profile form: tabs, a profile card, language and theme rows. Absent,
   * the menu is the compact one it always was.
   */
  profile?: AccountMenuProfile;
  className?: string;
}

const TITLES: Record<Provider, string> = { github: "GitHub", google: "Google" };

const initials = (name: string | null, handle: string) => {
  const words = name?.trim().split(/\s+/).filter(Boolean).slice(0, 2) ?? [];
  const letters = words.length > 0 ? words.map(w => Array.from(w)[0]) : Array.from(handle.replace(/^@+/, "")).slice(0, 1);
  return letters.join("").toUpperCase();
};

/** What a connection's row says, and how it is fixed: the fix only where it is not usable. */
function connectionRow(c: Connection, l: Copy) {
  const provider = TITLES[c.provider];
  const [state, tone, status, fix]: [string, Tone, string, string | null] =
    c.state === "active"
      ? ["active", "positive", c.login === null ? l.connected : l.connectedAs.replace("{login}", c.login), null]
      : c.state === "linked"
        ? ["linked", "info", l.linked, l.connect]
        : c.reason === "revoked"
          ? ["revoked", "error", l.revoked, l.reconnect]
          : ["expired", "warn", l.expired, l.reconnect];
  const links: [string, string][] = [];
  if (fix !== null && c.connect !== null) links.push([fix, c.connect]);
  if (c.manage !== null) links.push([l.manageConnection.replace("{provider}", provider), c.manage]);
  return { provider, state, tone, status, links };
}

/**
 * Who is signed in, top right, or the way to sign in. The order is fixed — the
 * account, the account center, its connections, the service's groups,
 * switching, signing out — so every service's menu reads the same; a service
 * adds groups and nothing else.
 */
export function AccountMenu({
  account,
  switchHref,
  groups = [],
  onSignOut,
  linkComponent,
  labels = {},
  profile,
  className,
}: AccountMenuProps) {
  const l: Copy = { ...ACCOUNT_MENU_LABELS, ...labels };
  const Link = linkComponent ?? "a";
  const tabs = profile?.tabs ?? [];
  const [tab, setTab] = useControllableState<string>({
    ...(profile?.tab !== undefined ? { value: profile.tab } : {}),
    defaultValue: tabs[0]?.id ?? "",
    ...(profile?.onTabChange ? { onChange: profile.onTabChange } : {}),
  });
  if (account.kind === "signedOut") {
    return (
      <DropdownMenu>
        <DropdownMenuTrigger className={cn(ACCOUNT_MENU_SIGN_IN, className)}>
          <span data-slot="account-menu-trigger" data-state="signed-out" className={ACCOUNT_MENU_FACE}>
            {l.signIn}
          </span>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className={ACCOUNT_MENU_CONTENT}>
          {account.signIn.map(offer => (
            <DropdownMenuItem key={offer.provider} asChild>
              <a href={offer.href}>{l.signInWith.replace("{provider}", TITLES[offer.provider])}</a>
            </DropdownMenuItem>
          ))}
        </DropdownMenuContent>
      </DropdownMenu>
    );
  }
  const letters = initials(account.name, account.handle);
  const otherTab = tabs.length > 0 && tab !== tabs[0]?.id ? tabs.find((t) => t.id === tab) : undefined;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger aria-label={l.trigger} className={cn(ACCOUNT_MENU_TRIGGER, className)}>
        <span data-slot="account-menu-trigger" data-state="signed-in" className={ACCOUNT_MENU_FACE}>
          <Avatar>
            <AvatarFallback className={ACCOUNT_MENU_INITIALS}>{letters}</AvatarFallback>
          </Avatar>
        </span>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className={profile ? ACCOUNT_MENU_CONTENT_PROFILE : ACCOUNT_MENU_CONTENT}>
        {tabs.length > 0 && <ProfileTabs tabs={tabs} value={tab} onChange={setTab} label={l.tabs} />}
        {otherTab ? (
          otherTab.content
        ) : (
          <>
            {profile ? (
              <>
                <ProfileCard
                  name={account.name || account.handle}
                  plan={profile.plan}
                  initials={letters}
                  onOpen={profile.onOpenProfile}
                />
                <DropdownMenuSeparator />
              </>
            ) : (
              <DropdownMenuLabel className={ACCOUNT_MENU_WHO}>
                {account.name && <span className={ACCOUNT_MENU_NAME}>{account.name}</span>}
                <span className={ACCOUNT_MENU_HANDLE}>{account.handle}</span>
              </DropdownMenuLabel>
            )}
            {account.manage && (
              <DropdownMenuItem asChild>
                <a href={account.manage}>{l.manage}</a>
              </DropdownMenuItem>
            )}
            {account.connections.length > 0 && <DropdownMenuSeparator />}
            {account.connections.map((c, i) => {
              const row = connectionRow(c, l);
              return (
                <div
                  key={i}
                  data-slot="account-menu-connection"
                  data-state={row.state}
                  className={cn(toneClasses[row.tone], ACCOUNT_MENU_CONNECTION)}
                >
                  <span className={ACCOUNT_MENU_CONNECTION_PROVIDER}>{row.provider}</span>
                  <span className={ACCOUNT_MENU_CONNECTION_STATUS}>{row.status}</span>
                  {row.links.length > 0 && (
                    <span className={ACCOUNT_MENU_CONNECTION_ACTIONS}>
                      {row.links.map(([label, href]) => (
                        <a key={href} role="menuitem" tabIndex={-1} href={href} className={ACCOUNT_MENU_CONNECTION_LINK}>
                          {label}
                        </a>
                      ))}
                    </span>
                  )}
                </div>
              );
            })}
            {groups.map(group => (
              <React.Fragment key={group.id}>
                <DropdownMenuSeparator />
                <DropdownMenuGroup>
                  {group.label && <DropdownMenuLabel className={ACCOUNT_MENU_GROUP_LABEL}>{group.label}</DropdownMenuLabel>}
                  {group.items.map(item => {
                    const Item = item.external ? "a" : Link;
                    const Icon = item.icon;
                    return (
                      <DropdownMenuItem key={item.id} asChild>
                        <Item href={item.href}>
                          <Icon className="size-4" />
                          {item.label}
                        </Item>
                      </DropdownMenuItem>
                    );
                  })}
                </DropdownMenuGroup>
              </React.Fragment>
            ))}
            {profile && <ProfileSettingRows profile={profile} />}
            <DropdownMenuSeparator />
            {switchHref !== undefined && (
              <DropdownMenuItem asChild>
                <a href={switchHref}>{l.switchAccount}</a>
              </DropdownMenuItem>
            )}
            <DropdownMenuItem variant={profile ? "destructive" : "neutral"} onClick={onSignOut}>
              {l.signOut}
            </DropdownMenuItem>
          </>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
