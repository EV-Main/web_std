import * as React from "react";
import { cn } from "../../lib/cn";
import { COUNT, COUNT_CORNER, COUNT_INLINE, COUNT_MAX } from "../../generated/count";
import { toneClasses, type Tone } from "../../generated/tone";

export interface CountProps extends Omit<React.ComponentProps<"span">, "children"> {
  count: number;
  /** Above this the count shows `{max}+`. */
  max?: number;
  /** The spoken text, given the real count, which the cap throws away. Without one, the count. */
  label?: (count: number) => string;
  tone?: Tone;
  /** On a glyph's corner (its parent `relative`). */
  corner?: boolean;
}

/**
 * How many an owner holds: a nav row's unread, a tab's, a section's rows. Draws
 * nothing for `0` or less.
 *
 * The figure is `aria-hidden` and the spoken count rides in an `sr-only` span:
 * text, unlike an `aria-label` on a span, joins the name of the link around it
 * ("Notifications, 150 new").
 */
export function Count({ count, max = COUNT_MAX, label, tone = "neutral", corner = false, className, ...props }: CountProps) {
  if (!(count > 0)) return null;
  return (
    <span data-slot="count" className={cn(COUNT, toneClasses[tone], corner ? COUNT_CORNER : COUNT_INLINE, className)} {...props}>
      <span aria-hidden>{count > max ? `${max}+` : count}</span>
      <span className="sr-only">{label === undefined ? count : label(count)}</span>
    </span>
  );
}
