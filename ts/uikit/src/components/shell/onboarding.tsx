"use client";

import * as React from "react";
import { cn } from "../../lib/cn";
import { useHoverIntent } from "../../primitives/use-hover-intent";
import { UiIcon } from "../../icons/ui-icons";
import { Popover, PopoverAnchor, PopoverContent } from "../atomic/popover";

export interface OnboardingStep {
  id: string;
  title: string;
  description: string;
  /** What the app's state says, never a tick of the user's. */
  done: boolean;
  /** Takes the user to where the step is done; the panel closes. */
  onSelect: () => void;
}

export interface OnboardingProps {
  title: string;
  description: string;
  steps: readonly OnboardingStep[];
  /** What the ring goes around: the account's avatar. */
  children: React.ReactNode;
}

const MOTION = "duration-(--ev-dur-base) ease-(--ev-ease-out) motion-reduce:transition-none";
const SHOWN = "group-data-[expanded=true]/onboarding:";
/** How long the pointer may be off both the ring and the panel before a panel hover opened closes. */
const LEAVE_MS = 200;

function Ring({ done, of, className, children }: { done: number; of: number; className: string; children?: React.ReactNode }) {
  return (
    <span className={cn("relative grid place-items-center", className)}>
      <svg viewBox="0 0 36 36" className="absolute inset-0 size-full -rotate-90" aria-hidden>
        <circle cx="18" cy="18" r="16" fill="none" strokeWidth="2.5" className="stroke-border" />
        <circle cx="18" cy="18" r="16" fill="none" strokeWidth="2.5" strokeLinecap="round" pathLength={100} strokeDasharray="100" strokeDashoffset={100 - (100 * done) / of} className={cn("stroke-primary-ink transition-[stroke-dashoffset]", MOTION)} />
      </svg>
      {children}
    </span>
  );
}

/**
 * A ring around `children` whose arc is the share of `steps` done, and nothing more. Hovered, a count slides out to its left;
 * resting on it opens the checklist, a click opens it and keeps it. The first step not done is the one the panel raises. With every step
 * done it is `children` alone.
 */
export function Onboarding({ title, description, steps, children }: OnboardingProps) {
  const [hover, setHover] = React.useState(false);
  const [open, setOpen] = React.useState<"hover" | "click" | null>(null);
  const leaving = React.useRef<ReturnType<typeof setTimeout> | null>(null);
  const stay = () => {
    if (leaving.current !== null) clearTimeout(leaving.current);
    leaving.current = null;
  };
  React.useEffect(() => stay, []);
  const leave = () => {
    stay();
    leaving.current = setTimeout(() => setOpen(o => (o === "hover" ? null : o)), LEAVE_MS);
  };
  const intent = useHoverIntent({ onOpen: () => setOpen(o => o ?? "hover"), onClose: () => {}, openDelay: 300 });

  const done = steps.filter(s => s.done).length;
  if (done === steps.length) return <>{children}</>;
  const next = steps.findIndex(s => !s.done);
  const count = `${done}/${steps.length}`;

  return (
    <Popover open={open !== null} onOpenChange={o => setOpen(o ? "click" : null)}>
      <PopoverAnchor
        data-slot="onboarding"
        data-expanded={hover || open !== null}
        className="group/onboarding relative inline-flex items-center"
        onPointerEnter={e => {
          if (e.pointerType !== "mouse") return;
          stay();
          setHover(true);
        }}
        onPointerLeave={e => {
          if (e.pointerType !== "mouse") return;
          setHover(false);
          leave();
        }}
      >
        <span aria-hidden className={cn("absolute -inset-1 rounded-full bg-secondary opacity-0 transition-opacity group-focus-within/onboarding:opacity-100", SHOWN + "opacity-100", MOTION)} />
        <Ring done={done} of={steps.length} className={cn("pointer-events-none absolute -inset-1 transition-opacity group-focus-within/onboarding:opacity-0", SHOWN + "opacity-0", MOTION)} />
        <button
          type="button"
          data-slot="onboarding-count"
          aria-label={`${title}: ${done} of ${steps.length}`}
          aria-expanded={open !== null}
          className={cn(
            "absolute -top-1 -bottom-1 right-1/2 flex items-center rounded-l-full bg-secondary pr-[calc(50%+6px)] pl-1 outline-none",
            "pointer-events-none opacity-0 [clip-path:inset(0_0_0_100%)] transition-[opacity,clip-path] focus-visible:ring-2 focus-visible:ring-ring",
            "group-focus-within/onboarding:pointer-events-auto group-focus-within/onboarding:opacity-100 group-focus-within/onboarding:[clip-path:inset(0)]",
            SHOWN + "pointer-events-auto",
            SHOWN + "opacity-100",
            SHOWN + "[clip-path:inset(0)]",
            MOTION,
          )}
          onClick={() => setOpen(o => (o === "click" ? null : "click"))}
          {...intent}
        >
          <Ring done={done} of={steps.length} className="size-7">
            <span className="font-mono text-[10px] font-semibold text-ink">{count}</span>
          </Ring>
        </button>
        <span className="relative">{children}</span>
      </PopoverAnchor>
      <PopoverContent
        data-slot="onboarding-panel"
        align="end"
        sideOffset={10}
        initialFocus="container"
        className="w-90 max-w-[calc(100vw-1rem)] p-0"
        onPointerEnter={stay}
        onPointerLeave={leave}
      >
        <div className="flex items-start gap-3 px-5 pt-5 pb-3">
          <div className="flex min-w-0 flex-1 flex-col gap-1">
            <p className="text-h2 font-semibold text-ink">{title}</p>
            <p className="text-body-s text-ink-soft">{description}</p>
          </div>
          <Ring done={done} of={steps.length} className="size-13 shrink-0">
            <span className="font-mono text-body-l font-semibold text-ink">{count}</span>
          </Ring>
        </div>
        <ol className="flex flex-col gap-0.5 px-2 pb-2">
          {steps.map((s, i) => {
            const mark = (
              <span
                aria-hidden
                className={cn(
                  "grid size-6 shrink-0 place-items-center rounded-full text-caption font-semibold",
                  s.done ? "bg-primary/20 text-primary-ink" : i === next ? "border-[1.5px] border-primary-ink text-primary-ink" : "border-[1.5px] border-border-strong text-ink-soft",
                )}
              >
                {s.done ? <UiIcon name="check" className="size-3.5" /> : i + 1}
              </span>
            );
            const body = (
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className={cn("text-body font-semibold", s.done ? "text-ink-faint" : "text-ink")}>{s.title}</span>
                <span className={cn("text-body-s", s.done ? "text-ink-faint" : "text-ink-soft")}>{s.description}</span>
              </span>
            );
            return (
              <li key={s.id} data-slot="onboarding-step" data-done={s.done} aria-current={i === next ? "step" : undefined}>
                {s.done ? (
                  <div className="flex gap-3 px-3 py-2.5">
                    {mark}
                    {body}
                  </div>
                ) : (
                  <button
                    type="button"
                    className={cn("flex w-full gap-3 rounded-row px-3 py-2.5 text-left outline-none transition-colors hover:bg-hover focus-visible:ring-2 focus-visible:ring-ring", i === next && "bg-hover")}
                    onClick={() => {
                      setOpen(null);
                      s.onSelect();
                    }}
                  >
                    {mark}
                    {body}
                    {i === next && <UiIcon name="chevron-right" className="size-4 shrink-0 self-center text-primary-ink" />}
                  </button>
                )}
              </li>
            );
          })}
        </ol>
      </PopoverContent>
    </Popover>
  );
}
