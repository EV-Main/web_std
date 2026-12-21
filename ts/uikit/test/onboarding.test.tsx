import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { Onboarding, type OnboardingStep } from "../src/components/shell/onboarding";

const step = (id: string, done: boolean, onSelect = () => {}): OnboardingStep => ({ id, title: id, description: `${id}, said`, done, onSelect });

describe("Onboarding", () => {
  it("counts what is done, raises the first step not done, and takes the user there", () => {
    const go = vi.fn();
    render(
      <Onboarding title="Getting started" description="What gets you running" steps={[step("a", true), step("b", false, go), step("c", false)]}>
        <span>avatar</span>
      </Onboarding>,
    );
    const count = screen.getByRole("button", { name: "Getting started: 1 of 3" });
    fireEvent.click(count);
    const rows = document.querySelectorAll("[data-slot=onboarding-step]");
    expect([...rows].map(r => r.getAttribute("aria-current"))).toEqual([null, "step", null]);
    fireEvent.click(screen.getByRole("button", { name: /^b/ }));
    expect(go).toHaveBeenCalledOnce();
    expect(document.querySelector("[data-slot=onboarding-panel][data-state=open]")).toBeNull();
  });

  it("is its children alone once every step is done", () => {
    const { container } = render(
      <Onboarding title="Getting started" description="" steps={[step("a", true)]}>
        <span>avatar</span>
      </Onboarding>,
    );
    expect(container.innerHTML).toBe("<span>avatar</span>");
  });
});
