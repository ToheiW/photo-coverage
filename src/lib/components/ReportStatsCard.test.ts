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

function countTriggerFor(label: string): HTMLElement | null {
  const stat = screen.getByText(label).closest(".stat") as HTMLElement;
  return stat.querySelector("strong [data-tooltip-trigger]");
}

async function hoverTrigger(element: HTMLElement) {
  const trigger = element.closest("[data-tooltip-trigger]") as HTMLElement;
  expect(trigger).toBeTruthy();
  await fireEvent.pointerEnter(trigger);
  await vi.advanceTimersByTimeAsync(400);
}

describe("ReportStatsCard", () => {
  it("shows alphabetical student names when hovering non-zero partial stat counts", async () => {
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

    render(ReportStatsCard, { stats, students });

    const readyStat = screen.getByText("Ready").closest(".stat") as HTMLElement;
    const readyCount = countTriggerFor("Ready")!;
    expect(readyCount.textContent?.trim()).toBe("2");
    expect(readyCount.classList.contains("underline")).toBe(true);
    expect(readyCount.getAttribute("tabindex")).toBe("0");
    expect(readyStat.querySelector("strong")?.textContent?.replace(/\s+/g, " ").trim()).toBe("2 of 3");

    for (const [label, expected] of [
      ["Ready", "Ready: Ada, zoe"],
      ["with one photo", "With one photo: Ben"],
      ["English", "English: Ada, zoe"],
      ["marked Done", "Marked Done: zoe"],
    ] as const) {
      const trigger = countTriggerFor(label)!;
      await hoverTrigger(trigger);
      expect(screen.getByRole("tooltip").textContent?.trim()).toBe(expected);
      await fireEvent.pointerLeave(trigger);
    }
  });

  it("omits count tooltips when count is 0 or equals total, while keeping label tooltips", async () => {
    vi.useFakeTimers();
    const students: ReportStudent[] = [
      makeStudent(1, "Ada", {
        ready: true,
        done: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
        ],
      }),
      makeStudent(2, "Ben", {
        ready: true,
        done: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
        ],
      }),
    ];
    const stats: ReportStats = {
      total: 2,
      ready: 2,
      onePhoto: 0,
      done: 2,
      categories: [
        { id: 1, name: "English", count: 2 },
        { id: 2, name: "IB", count: 0 },
        { id: 3, name: "Art", count: 2 },
      ],
    };

    render(ReportStatsCard, { stats, students });

    for (const label of ["Ready", "with one photo", "English", "IB", "Art", "marked Done"]) {
      expect(countTriggerFor(label)).toBeNull();
    }

    await hoverTrigger(screen.getByText("Ready"));
    expect(screen.getByRole("tooltip").textContent?.trim()).toContain(
      "Exactly two activities from different Categories",
    );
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

    render(ReportStatsCard, { stats, students });

    await hoverTrigger(countTriggerFor("Ready")!);

    expect(screen.getByRole("tooltip").textContent?.trim()).toBe(
      "Ready: Ada, Ben, Chloe, Dan, Eli, Fay, Gus, Hana +2 more",
    );
  });
});
