import * as React from "react";
import { cn } from "../../lib/cn";

export type NavDotTone = "primary" | "positive" | "warn" | "error";

const DOT_TONE: Record<NavDotTone, string> = {
  primary: "bg-primary-ink",
  positive: "bg-positive",
  warn: "bg-accent-warn",
  error: "bg-accent-error",
};

export interface NavDotProps extends Omit<React.ComponentProps<"span">, "children"> {
  tone?: NavDotTone;
  /** Spoken text; without one the dot is decoration and hidden from AT. */
  label?: string;
  /** Pin to an icon's top-right corner (parent `relative`), as the tab bar does. */
  corner?: boolean;
}

/** A presence dot — "something here", no figure. */
export function NavDot({ tone = "primary", label, corner = false, className, ...props }: NavDotProps) {
  return (
    <span
      data-slot="nav-dot"
      aria-hidden={label === undefined ? true : undefined}
      className={cn(
        "inline-block size-2 shrink-0 rounded-full",
        DOT_TONE[tone],
        corner && "absolute -right-1 -top-0.5",
        className,
      )}
      {...props}
    >
      {label !== undefined && <span className="sr-only">{label}</span>}
    </span>
  );
}
