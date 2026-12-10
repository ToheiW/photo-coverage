import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import TooltipFixture from "./Tooltip.test.svelte";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Tooltip", () => {
  it("opens after the hover delay, stays open when hovering the popover, and closes after the grace period", async () => {
    vi.useFakeTimers();
    render(TooltipFixture);
    const trigger = screen.getByText("Ready").parentElement!;

    await fireEvent.pointerEnter(trigger);
    await vi.advanceTimersByTimeAsync(399);
    expect(screen.queryByRole("tooltip")).toBeNull();

    await vi.advanceTimersByTimeAsync(1);
    const tooltip = screen.getByRole("tooltip");
    expect(tooltip.textContent).toBe("Two activities from different Categories.");
    expect(trigger.getAttribute("aria-describedby")).toBe(tooltip.id);

    // Moving from trigger onto the popover keeps it open (WCAG 1.4.13).
    await fireEvent.pointerLeave(trigger);
    await fireEvent.pointerEnter(tooltip);
    await vi.advanceTimersByTimeAsync(200);
    expect(screen.getByRole("tooltip")).toBeTruthy();

    await fireEvent.pointerLeave(tooltip);
    await vi.advanceTimersByTimeAsync(120);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("lets Escape dismiss a tooltip opened only by hover", async () => {
    vi.useFakeTimers();
    render(TooltipFixture);
    const trigger = screen.getByText("Ready").parentElement!;

    await fireEvent.pointerEnter(trigger);
    await vi.advanceTimersByTimeAsync(400);
    expect(screen.getByRole("tooltip")).toBeTruthy();

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("does not stop Escape propagation when the tooltip is closed", async () => {
    render(TooltipFixture);
    const button = screen.getByRole("button", { name: "Export reports" });
    const windowEsc = vi.fn();
    window.addEventListener("keydown", windowEsc);

    try {
      await fireEvent.keyDown(button, { key: "Escape" });
      expect(windowEsc).toHaveBeenCalledTimes(1);
    } finally {
      window.removeEventListener("keydown", windowEsc);
    }
  });

  it("opens immediately on focus and closes with Escape or blur", async () => {
    render(TooltipFixture);
    const trigger = screen.getByText("Ready").parentElement!;

    await fireEvent.focusIn(trigger);
    expect(screen.getByRole("tooltip")).toBeTruthy();

    await fireEvent.keyDown(trigger, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();

    await fireEvent.focusIn(trigger);
    await fireEvent.focusOut(trigger, { relatedTarget: document.body });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("keeps only one explanation open", async () => {
    render(TooltipFixture);
    const ready = screen.getByText("Ready").parentElement!;
    const done = screen.getByText("Done").parentElement!;

    await fireEvent.focusIn(ready);
    await fireEvent.focusIn(done);

    expect(screen.getAllByRole("tooltip")).toHaveLength(1);
    expect(screen.getByRole("tooltip").textContent).toBe("Teacher sign-off.");
  });

  it("describes the focused control inside the trigger and omits role=group on non-underlined triggers", async () => {
    render(TooltipFixture);
    const button = screen.getByRole("button", { name: "Export reports" });
    expect(button.parentElement?.getAttribute("role")).toBeNull();

    await fireEvent.focusIn(button);
    const tooltip = screen.getByRole("tooltip");

    expect(button.getAttribute("aria-describedby")).toBe(tooltip.id);
  });
});
