import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ReportStats, ReportStudent } from "../api";
import ReportStatsCard from "./ReportStatsCard.svelte";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function makeStudent(
  id: number,
  name: string,
  overrides: Partial<ReportStudent> = {},
): ReportStudent {
  return {
    studentId: id,
    name,
    picturePath: null,
    done: false,
    ready: false,
    activities: [],
    warnings: [],
    ...overrides,
  };
}

async function hoverButton(button: HTMLElement) {
  const trigger = button.closest("[data-tooltip-trigger]") as HTMLElement;
  expect(trigger).toBeTruthy();
  await fireEvent.pointerEnter(trigger);
  await vi.advanceTimersByTimeAsync(400);
}

describe("ReportStatsCard", () => {
  it("exposes a labelled progressbar and clickable filter buttons without non-interactive tooltip tab stops", async () => {
    const students: ReportStudent[] = [
      makeStudent(1, "zoe", {
        ready: true,
        done: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
        ],
      }),
      makeStudent(2, "Ada", {
        ready: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 12, name: "Inquiry", categoryId: 2, categoryName: "IB", photoCount: 3 },
        ],
      }),
      makeStudent(3, "Ben", {
        activities: [
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 1 },
        ],
      }),
    ];
    const stats: ReportStats = {
      total: 3,
      ready: 2,
      onePhoto: 1,
      done: 1,
      categories: [
        { id: 1, name: "English", count: 2 },
        { id: 2, name: "IB", count: 1 },
        { id: 3, name: "Art", count: 2 },
      ],
    };

    const onselectFilter = vi.fn();
    const { container } = render(ReportStatsCard, {
      stats,
      students,
      activeFilter: { kind: "one-photo" },
      onselectFilter,
    });

    // Progressbar semantics (RP-17)
    const progress = screen.getByRole("progressbar", { name: /reports ready/i });
    expect(progress.getAttribute("aria-valuenow")).toBe("2");
    expect(progress.getAttribute("aria-valuemax")).toBe("3");
    expect(progress.getAttribute("aria-valuetext")).toBe("2 of 3 Ready");

    // No non-interactive role="term" or dotted-underline spans (RP-8)
    expect(container.querySelector('[role="term"]')).toBeNull();
    expect(container.querySelector(".underline")).toBeNull();
    expect(container.querySelector('span[tabindex="0"]')).toBeNull();

    // Active state and click callbacks (RP-11)
    const onePhotoBtn = screen.getByRole("button", { name: /1\s+with one photo/i });
    expect(onePhotoBtn.getAttribute("aria-pressed")).toBe("true");

    const readyBtn = screen.getByRole("button", { name: /2 of 3\s+ready/i });
    expect(readyBtn.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(readyBtn);
    expect(onselectFilter).toHaveBeenCalledWith({ kind: "ready" });

    const englishBtn = screen.getByRole("button", { name: /2\s+english/i });
    expect(englishBtn.getAttribute("data-category")).toBe("english");
    await fireEvent.click(englishBtn);
    expect(onselectFilter).toHaveBeenCalledWith({ kind: "category", categoryId: 1 });

    const doneBtn = screen.getByRole("button", { name: /1\s+marked done/i });
    await fireEvent.click(doneBtn);
    expect(onselectFilter).toHaveBeenCalledWith({ kind: "done" });
  });

  it("shows alphabetical student names and second-person copy in metric tooltips", async () => {
    vi.useFakeTimers();
    const students: ReportStudent[] = [
      makeStudent(1, "zoe", {
        ready: true,
        done: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
        ],
      }),
      makeStudent(2, "Ada", {
        ready: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 12, name: "Inquiry", categoryId: 2, categoryName: "IB", photoCount: 3 },
        ],
      }),
      makeStudent(3, "Ben", {
        activities: [
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 1 },
        ],
      }),
    ];
    const stats: ReportStats = {
      total: 3,
      ready: 2,
      onePhoto: 1,
      done: 1,
      categories: [
        { id: 1, name: "English", count: 2 },
        { id: 2, name: "IB", count: 1 },
        { id: 3, name: "Art", count: 2 },
      ],
    };

    render(ReportStatsCard, { stats, students, onselectFilter: vi.fn() });

    const readyBtn = screen.getByRole("button", { name: /2 of 3\s+ready/i });
    await hoverButton(readyBtn);
    expect(screen.getByRole("tooltip").textContent).toContain("Ready: Ada, zoe");
    await fireEvent.pointerLeave(readyBtn.closest("[data-tooltip-trigger]")!);
    await vi.advanceTimersByTimeAsync(200);

    const doneBtn = screen.getByRole("button", { name: /1\s+marked done/i });
    await hoverButton(doneBtn);
    const doneTip = screen.getByRole("tooltip").textContent ?? "";
    expect(doneTip).toContain("Reports you have reviewed");
    expect(doneTip).not.toContain("the teacher");
    expect(doneTip).toContain("Marked Done: zoe");
  });

  it("caps long student lists at 8 names with +N more", async () => {
    vi.useFakeTimers();
    const readyNames = [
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
    const students: ReportStudent[] = [
      ...readyNames.map((name, index) => makeStudent(index + 1, name, { ready: true })),
      makeStudent(11, "Kai", { ready: false }),
      makeStudent(12, "Liam", { ready: false }),
    ];
    const stats: ReportStats = {
      total: 12,
      ready: 10,
      onePhoto: 0,
      done: 0,
      categories: [],
    };

    render(ReportStatsCard, { stats, students, onselectFilter: vi.fn() });

    const readyBtn = screen.getByRole("button", { name: /10 of 12\s+ready/i });
    await hoverButton(readyBtn);

    expect(screen.getByRole("tooltip").textContent).toContain(
      "Ready: Ada, Ben, Chloe, Dan, Eli, Fay, Gus, Hana +2 more",
    );
  });
});
