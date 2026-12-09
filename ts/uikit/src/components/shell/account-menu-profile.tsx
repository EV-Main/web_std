"use client";

import * as React from "react";
import { cn } from "../../lib/cn";
import { Avatar, AvatarFallback } from "../atomic/avatar";
import { Badge } from "../atomic/badge";
import {
  DropdownMenuItem,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
} from "../atomic/dropdown-menu";
import { Switch } from "../atomic/switch";
import { UiIcon } from "../../icons/ui-icons";
import {
  ACCOUNT_MENU_CARD,
  ACCOUNT_MENU_CARD_AVATAR,
  ACCOUNT_MENU_CARD_CHEVRON,
  ACCOUNT_MENU_CARD_INITIAL,
  ACCOUNT_MENU_CARD_ITEM,
  ACCOUNT_MENU_CARD_NAME,
  ACCOUNT_MENU_CARD_PLAN,
  ACCOUNT_MENU_CARD_TEXT,
  ACCOUNT_MENU_ROW_LABEL,
  ACCOUNT_MENU_ROW_SWITCH,
  ACCOUNT_MENU_ROW_VALUE,
  ACCOUNT_MENU_TAB,
  ACCOUNT_MENU_TAB_SELECTED,
  ACCOUNT_MENU_TAB_UNSELECTED,
  ACCOUNT_MENU_TABS,
} from "../../generated/account-menu";

export interface AccountMenuTab {
  id: string;
  label: React.ReactNode;
  /** Shown instead of the menu body when this tab is current; the first tab is always the menu itself. */
  content?: React.ReactNode;
}

export interface AccountMenuProfile {
  /** Under the name on the profile card, e.g. "Free". */
  plan?: string;
  /** Makes the card a menu item that runs this and closes the menu, e.g. to open the account settings. */
  onOpenProfile?: () => void;
  tabs?: readonly AccountMenuTab[];
  /** Current tab id (controlled). */
  tab?: string;
  onTabChange?: (id: string) => void;
  /** A row with a short value badge on the right ("EN"); picking it runs `onSelect`. */
  language?: { label: string; value: string; onSelect?: () => void };
  /** A row with a switch; the menu closes after a toggle. */
  darkTheme?: { label: string; checked: boolean; onCheckedChange: (checked: boolean) => void };
  /** A submenu of radio options; the current one's label shows on the row. */
  colorTheme?: {
    label: string;
    value: string;
    options: readonly { id: string; label: string }[];
    onValueChange: (id: string) => void;
  };
  /** Glyphs for the rows, so the kit carries no icon set. */
  icons?: { language?: React.ReactNode; darkTheme?: React.ReactNode; colorTheme?: React.ReactNode };
}

/**
 * The tabs are `menuitemradio` items in a group, not a tablist: a menu may only
 * hold items, and this way the menu's own arrow-key roving reaches them.
 * Selecting one does not close the menu.
 */
export function ProfileTabs({
  tabs,
  value,
  onChange,
  label,
}: {
  tabs: readonly AccountMenuTab[];
  value: string;
  onChange: (id: string) => void;
  label: string;
}) {
  const move = (e: React.KeyboardEvent<HTMLButtonElement>, index: number) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    // Up and Down belong to the menu; Left and Right stay in the row.
    e.stopPropagation();
    e.preventDefault();
    const target = (index + step + tabs.length) % tabs.length;
    const next = tabs[target];
    if (!next) return;
    onChange(next.id);
    e.currentTarget.parentElement?.querySelectorAll<HTMLElement>('[role="menuitemradio"]')[target]?.focus();
  };
  return (
    <div role="group" aria-label={label} data-slot="account-menu-tabs" className={ACCOUNT_MENU_TABS}>
      {tabs.map((t, i) => {
        const selected = t.id === value;
        return (
          <button
            key={t.id}
            type="button"
            role="menuitemradio"
            aria-checked={selected}
            tabIndex={-1}
            onClick={() => onChange(t.id)}
            onKeyDown={(e) => move(e, i)}
            className={cn(ACCOUNT_MENU_TAB, selected ? ACCOUNT_MENU_TAB_SELECTED : ACCOUNT_MENU_TAB_UNSELECTED)}
          >
            {t.label}
          </button>
        );
      })}
    </div>
  );
}

export function ProfileCard({
  name,
  plan,
  initials,
  onOpen,
}: {
  name: string;
  plan?: string | undefined;
  initials: string;
  onOpen?: (() => void) | undefined;
}) {
  const content = (
    <>
      <Avatar className={ACCOUNT_MENU_CARD_AVATAR}>
        <AvatarFallback className={ACCOUNT_MENU_CARD_INITIAL}>{Array.from(initials)[0]}</AvatarFallback>
      </Avatar>
      <span className={ACCOUNT_MENU_CARD_TEXT}>
        <span className={ACCOUNT_MENU_CARD_NAME}>{name}</span>
        {plan && <span className={ACCOUNT_MENU_CARD_PLAN}>{plan}</span>}
      </span>
      {onOpen && <UiIcon name="chevron-right" className={ACCOUNT_MENU_CARD_CHEVRON} />}
    </>
  );
  if (!onOpen) {
    return (
      <div data-slot="account-menu-card" className={ACCOUNT_MENU_CARD}>
        {content}
      </div>
    );
  }
  // A real menu item: it joins the arrow-key order and closes the menu, so a dialog opened from it is not left under the menu.
  return (
    <DropdownMenuItem data-slot="account-menu-card" className={ACCOUNT_MENU_CARD_ITEM} onClick={onOpen}>
      {content}
    </DropdownMenuItem>
  );
}

export function ProfileSettingRows({ profile }: { profile: AccountMenuProfile }) {
  const { language, darkTheme, colorTheme, icons } = profile;
  if (!language && !darkTheme && !colorTheme) return null;
  const currentColor = colorTheme?.options.find((o) => o.id === colorTheme.value)?.label;
  return (
    <>
      <DropdownMenuSeparator />
      {language && (
        <DropdownMenuItem onClick={() => language.onSelect?.()}>
          {icons?.language}
          <span className={ACCOUNT_MENU_ROW_LABEL}>{language.label}</span>
          <Badge>{language.value}</Badge>
        </DropdownMenuItem>
      )}
      {darkTheme && (
        <DropdownMenuItem
          role="menuitemcheckbox"
          aria-checked={darkTheme.checked}
          onClick={() => darkTheme.onCheckedChange(!darkTheme.checked)}
        >
          {icons?.darkTheme}
          <span className={ACCOUNT_MENU_ROW_LABEL}>{darkTheme.label}</span>
          {/* Presentational: the row is the control, so the switch stays out of the tab order. */}
          <Switch checked={darkTheme.checked} tabIndex={-1} aria-hidden className={ACCOUNT_MENU_ROW_SWITCH} />
        </DropdownMenuItem>
      )}
      {colorTheme && (
        <DropdownMenuSub>
          <DropdownMenuSubTrigger>
            {icons?.colorTheme}
            <span className={ACCOUNT_MENU_ROW_LABEL}>{colorTheme.label}</span>
            {currentColor && <span className={ACCOUNT_MENU_ROW_VALUE}>{currentColor}</span>}
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            <DropdownMenuRadioGroup value={colorTheme.value} onValueChange={colorTheme.onValueChange}>
              {colorTheme.options.map((o) => (
                <DropdownMenuRadioItem key={o.id} value={o.id}>
                  {o.label}
                </DropdownMenuRadioItem>
              ))}
            </DropdownMenuRadioGroup>
          </DropdownMenuSubContent>
        </DropdownMenuSub>
      )}
    </>
  );
}
