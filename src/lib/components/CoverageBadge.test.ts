import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import CoverageBadge from "./CoverageBadge.svelte";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function hoverBadge(badge: HTMLElement) {
  await fireEvent.pointerEnter(badge.parentElement!);
  await vi.advanceTimersByTimeAsync(400);
}

describe("CoverageBadge", () => {
  it("shows missing student names in a tooltip on hover and closes on leave", async () => {
    vi.useFakeTimers();
    render(CoverageBadge, {
      photographed: 1,
      total: 3,
      missingStudents: ["Ada", "Ben"],
    });

    const badge = screen.getByText("2 missing");
    expect(badge.getAttribute("title")).toBeNull();

    await hoverBadge(badge);

    const tooltip = screen.getByRole("tooltip");
    expect(tooltip.textContent?.trim()).toBe("Missing: Ada, Ben");

    await fireEvent.pointerLeave(badge.parentElement!);
    await vi.advanceTimersByTimeAsync(200);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("caps the tooltip at 8 names and appends + N more", async () => {
    vi.useFakeTimers();
    const names = [
      "Ada",
      "Ben",
      "Chloe",
      "Dan",
      "Eli",
      "Fay",
      "Gus",
      "Hana",
      "Ian",
      "Joy",
    ];
    render(CoverageBadge, {
      photographed: 2,
      total: 12,
      missingStudents: names,
    });

    await hoverBadge(screen.getByText("10 missing"));

    expect(screen.getByRole("tooltip").textContent?.trim()).toBe(
      "Missing: Ada, Ben, Chloe, Dan, Eli, Fay, Gus, Hana +2 more",
    );
  });

  it("shows all 8 names without a tail when exactly 8 students are missing", async () => {
    vi.useFakeTimers();
    const names = ["Ada", "Ben", "Chloe", "Dan", "Eli", "Fay", "Gus", "Hana"];
    render(CoverageBadge, {
      photographed: 0,
      total: 8,
      missingStudents: names,
    });

    await hoverBadge(screen.getByText("8 missing"));

    expect(screen.getByRole("tooltip").textContent?.trim()).toBe(
      "Missing: Ada, Ben, Chloe, Dan, Eli, Fay, Gus, Hana",
    );
  });

  it("shows no tooltip or title for All photographed and No roster", async () => {
    vi.useFakeTimers();
    const { rerender } = render(CoverageBadge, {
      photographed: 5,
      total: 5,
      missingStudents: [],
    });

    const photographedBadge = screen.getByText("All photographed");
    expect(photographedBadge.getAttribute("title")).toBeNull();
    await fireEvent.pointerEnter(photographedBadge);
    await vi.advanceTimersByTimeAsync(400);
    expect(screen.queryByRole("tooltip")).toBeNull();

    await rerender({ photographed: 0, total: 0, missingStudents: [] });
    const emptyBadge = screen.getByText("No roster");
    expect(emptyBadge.getAttribute("title")).toBeNull();
    await fireEvent.pointerEnter(emptyBadge);
    await vi.advanceTimersByTimeAsync(400);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("dismisses an open missing tooltip on Escape", async () => {
    vi.useFakeTimers();
    render(CoverageBadge, {
      photographed: 2,
      total: 3,
      missingStudents: ["Ada"],
    });

    await hoverBadge(screen.getByText("1 missing"));
    expect(screen.getByRole("tooltip").textContent?.trim()).toBe("Missing: Ada");

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("exposes missing students via keyboard focus by default and can opt out with tooltipFocusable=false", async () => {
    const { rerender } = render(CoverageBadge, {
      photographed: 1,
      total: 3,
      missingStudents: ["Ada", "Ben"],
    });

    const trigger = screen.getByText("2 missing").parentElement!;
    expect(trigger.getAttribute("tabindex")).toBe("0");

    await fireEvent.focusIn(trigger);
    expect(screen.getByRole("tooltip").textContent?.trim()).toBe(
      "Missing: Ada, Ben",
    );

    await fireEvent.focusOut(trigger);
    expect(screen.queryByRole("tooltip")).toBeNull();

    await rerender({
      photographed: 1,
      total: 3,
      missingStudents: ["Ada", "Ben"],
      tooltipFocusable: false,
    });
    expect(
      screen.getByText("2 missing").parentElement!.getAttribute("tabindex"),
    ).toBeNull();
  });
});
