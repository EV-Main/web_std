"use client";

import * as React from "react";
import { cn } from "../../lib/cn";
import { Alert, AlertDescription, AlertTitle } from "../atomic/alert";
import { Button } from "../atomic/button";
import { RefreshIcon, TriangleAlertIcon } from "./shell-icons";

export interface ResourceErrorLabels {
  /** The retry button. Default `"Try again"`. */
  retry?: string;
}

interface ResourceErrorBase extends Omit<React.ComponentProps<"div">, "title" | "children"> {
  /** What failed, already in the reader's words — the kit formats no errors. */
  message: React.ReactNode;
  labels?: ResourceErrorLabels;
}

// The two forms take different props and the union says so: an `alert` has no
// retry and an `inline` line has no heading, so asking for either is a type
// error rather than a prop that silently does nothing.
export type ResourceErrorProps = ResourceErrorBase &
  (
    | {
        /** One line under the page header — for dense screens where a block would push everything down. */
        variant?: "inline";
        title?: never;
        /** Re-run the read; makes the line the kit's `Alert`, so the button and the message read as one thing. */
        onRetry?: () => void;
        /** The retry is in flight: the button is disabled and its icon spins. */
        retrying?: boolean;
      }
    | {
        /** The kit's `Alert` with a heading — for screens that address the reader. */
        variant: "alert";
        title?: React.ReactNode;
        onRetry?: never;
        retrying?: never;
      }
  );

/**
 * What a screen shows when a read it needed never arrived. Whether there is
 * anything to report stays with the caller — only it knows whether stale data is
 * still on screen, and a failed refresh over figures the reader can see belongs
 * beside them, not in place of them.
 */
export function ResourceError({
  message,
  title,
  onRetry,
  retrying = false,
  labels = {},
  variant = "inline",
  className,
  ...rest
}: ResourceErrorProps) {
  if (variant === "inline" && onRetry === undefined)
    return (
      <div data-slot="resource-error" data-variant="inline" role="alert" className={className} {...rest}>
        <p className="flex min-w-0 items-center gap-2 text-sm text-accent-error">
          <TriangleAlertIcon className="size-4 shrink-0" /> {message}
        </p>
      </div>
    );
  return (
    <div data-slot="resource-error" data-variant={variant} className={className} {...rest}>
      <Alert tone="error">
        <TriangleAlertIcon />
        {title !== undefined && <AlertTitle>{title}</AlertTitle>}
        <AlertDescription>
          {message}
          {onRetry && (
            <Button type="button" variant="outline" size="xs" disabled={retrying} onClick={onRetry}>
              <RefreshIcon className={cn("size-4", retrying && "motion-safe:animate-spin")} />
              {labels.retry ?? "Try again"}
            </Button>
          )}
        </AlertDescription>
      </Alert>
    </div>
  );
}
