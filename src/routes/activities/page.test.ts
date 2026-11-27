import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActivitySummary, Semester } from "$lib/api";

const listActivitiesMock = vi.fn<
  (semesterId?: number | null) => Promise<ActivitySummary[]>
>();
const setSelectedSemesterMock = vi.fn<(id: number | null) => Promise<void>>();

vi.mock("$lib/api", () => ({
  api: {
    listActivities: (...args: [number | null | undefined]) =>
      listActivitiesMock(...args),
    setSelectedSemester: (...args: [number | null]) =>
      setSelectedSemesterMock(...args),
  },
  mediaUrl: (path: string) => `preview://localhost/?p=${encodeURIComponent(path)}`,
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

import { semesters } from "$lib/semesters.svelte";
import ActivitiesPage from "./+page.svelte";

const SPRING: Semester = {
  id: 1,
  name: "Spring 2026",
  startDate: "2026-01-10",
  endDate: "2026-06-20",
  activityCount: 4,
};

const FALL: Semester = {
  id: 2,
  name: "Fall 2026",
  startDate: "2026-09-01",
  endDate: "2026-12-18",
  activityCount: 1,
};

function makeActivity(
  id: number,
  name: string,
  overrides: Partial<ActivitySummary> = {},
): ActivitySummary {
  return {
    id,
    name,
    description: null,
    picturePath: null,
    date: "2026-03-10",
    semesterId: SPRING.id,
    semesterName: SPRING.name,
    categoryId: null,
    categoryName: null,
    rosterCount: 10,
    photographedCount: 5,
    missingStudents: [],
    ...overrides,
  };
}

beforeEach(() => {
  listActivitiesMock.mockReset();
  setSelectedSemesterMock.mockReset().mockResolvedValue(undefined);
  semesters.semesters = [SPRING, FALL];
  semesters.selectedId = SPRING.id;
  semesters.loaded = true;
  semesters.error = null;
  semesters.orphanCount = 0;
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Activities page", () => {
  it("filters activities by name and description (case-insensitive) and focuses/selects search on ⌘F when no dialog is open", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Reading Circle", {
        description: "Quiet library storytelling",
        date: "2026-03-12",
      }),
      makeActivity(2, "Watercolour Landscapes", {
        description: "Painting hills in the studio",
        date: "2026-03-11",
      }),
      makeActivity(3, "Science Fair", {
        description: "Volcano models and poster boards",
        date: "2026-03-10",
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Reading Circle");

    const search = screen.getByRole("searchbox", {
      name: /search activities/i,
    }) as HTMLInputElement;

    // Filter by name (case-insensitive)
    await fireEvent.input(search, { target: { value: "WATERCOLOUR" } });
    expect(screen.getByText("Watercolour Landscapes")).toBeTruthy();
    expect(screen.queryByText("Reading Circle")).toBeNull();
    expect(screen.queryByText("Science Fair")).toBeNull();

    // Filter by description (case-insensitive)
    await fireEvent.input(search, { target: { value: "STORYTELLING" } });
    expect(screen.getByText("Reading Circle")).toBeTruthy();
    expect(screen.queryByText("Watercolour Landscapes")).toBeNull();

    // ⌘F focuses and selects search input
    search.blur();
    expect(document.activeElement).not.toBe(search);

    const selectSpy = vi.spyOn(search, "select");
    await fireEvent.keyDown(window, { key: "f", metaKey: true });
    expect(document.activeElement).toBe(search);
    expect(selectSpy).toHaveBeenCalledTimes(1);

    // ⌘F does nothing when a dialog is open
    search.blur();
    selectSpy.mockClear();
    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "f", metaKey: true });
      expect(document.activeElement).not.toBe(search);
      expect(selectSpy).not.toHaveBeenCalled();
    } finally {
      dialog.remove();
    }
  });

  it("filters by Category (All, English, IB, Art, No report category) alongside search and sort", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Zebra Stories", {
        categoryId: 1,
        categoryName: "English",
        description: "Animal tales",
        date: "2026-03-10",
      }),
      makeActivity(2, "Acrostic Poems", {
        categoryId: 1,
        categoryName: "English",
        description: "Animal poems",
        date: "2026-03-14",
      }),
      makeActivity(3, "Unit of Inquiry", {
        categoryId: 2,
        categoryName: "IB",
        description: "Global ecosystems",
        date: "2026-03-12",
      }),
      makeActivity(4, "Clay Pottery", {
        categoryId: 3,
        categoryName: "Art",
        description: "Sculpting bowls",
        date: "2026-03-13",
      }),
      makeActivity(5, "Sports Day", {
        categoryId: null,
        categoryName: null,
        description: "Track and field",
        date: "2026-03-15",
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Sports Day");

    const category = screen.getByRole("combobox", {
      name: /^category$/i,
    }) as HTMLSelectElement;
    const optionLabels = Array.from(category.options).map((o) => o.textContent);
    expect(optionLabels).toEqual([
      "All",
      "English",
      "IB",
      "Art",
      "No report category",
    ]);

    // Filter to IB
    await fireEvent.change(category, { target: { value: "IB" } });
    expect(screen.getByText("Unit of Inquiry")).toBeTruthy();
    expect(screen.queryByText("Zebra Stories")).toBeNull();
    expect(screen.queryByText("Sports Day")).toBeNull();

    // Filter to Art
    await fireEvent.change(category, { target: { value: "Art" } });
    expect(screen.getByText("Clay Pottery")).toBeTruthy();
    expect(screen.queryByText("Unit of Inquiry")).toBeNull();

    // Filter to No report category
    await fireEvent.change(category, { target: { value: "none" } });
    expect(screen.getByText("Sports Day")).toBeTruthy();
    expect(screen.queryByText("Clay Pottery")).toBeNull();

    // Combine Category (English) + search ("animal") + sort (Name A–Z)
    await fireEvent.change(category, { target: { value: "English" } });
    const search = screen.getByRole("searchbox", { name: /search activities/i });
    await fireEvent.input(search, { target: { value: "animal" } });
    const sort = screen.getByRole("combobox", { name: /^sort$/i });
    await fireEvent.change(sort, { target: { value: "name" } });

    const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(headings).toEqual(["Acrostic Poems", "Zebra Stories"]);

    // Back to All with no search shows everything again
    await fireEvent.input(search, { target: { value: "" } });
    await fireEvent.change(category, { target: { value: "all" } });
    expect(screen.getAllByRole("heading", { level: 2 })).toHaveLength(5);
  });

  it("renders a slim Coverage bar on each Activity card reflecting photographedCount / rosterCount and empty for an empty Roster", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Partial Coverage", {
        photographedCount: 3,
        rosterCount: 4,
      }),
      makeActivity(2, "Full Coverage", {
        photographedCount: 6,
        rosterCount: 6,
      }),
      makeActivity(3, "Empty Roster", {
        photographedCount: 0,
        rosterCount: 0,
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Partial Coverage");

    const cases = [
      ["Partial Coverage", "75", "75%"],
      ["Full Coverage", "100", "100%"],
      ["Empty Roster", "0", "0%"],
    ] as const;

    for (const [name, expectedNow, expectedWidth] of cases) {
      const card = screen.getByRole("heading", { name }).closest("a") as HTMLElement;
      const bar = within(card).getByRole("progressbar", { name: /coverage/i });
      expect(bar.getAttribute("aria-valuenow")).toBe(expectedNow);
      expect(bar.getAttribute("aria-valuemin")).toBe("0");
      expect(bar.getAttribute("aria-valuemax")).toBe("100");
      const fill = bar.firstElementChild as HTMLElement;
      expect(fill.style.width).toBe(expectedWidth);
    }
  });

  it("shows Loading… on initial load, then keeps the current list visible with aria-busy='true' when switching Semesters", async () => {
    let resolveFirst!: (rows: ActivitySummary[]) => void;
    let resolveSecond!: (rows: ActivitySummary[]) => void;

    listActivitiesMock
      .mockImplementationOnce(
        () =>
          new Promise<ActivitySummary[]>((resolve) => {
            resolveFirst = resolve;
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise<ActivitySummary[]>((resolve) => {
            resolveSecond = resolve;
          }),
      );

    render(ActivitiesPage);

    // Initial load shows Loading…
    expect(screen.getByText("Loading…")).toBeTruthy();

    resolveFirst([
      makeActivity(1, "Spring Picnic", {
        semesterId: SPRING.id,
        semesterName: SPRING.name,
      }),
    ]);
    await screen.findByText("Spring Picnic");
    expect(screen.queryByText("Loading…")).toBeNull();

    // Switch Semester
    semesters.selectedId = FALL.id;
    await tick();

    // Previous list stays visible, no Loading… flash, and container has aria-busy="true"
    expect(screen.queryByText("Loading…")).toBeNull();
    const springHeading = screen.getByText("Spring Picnic");
    const busyContainer = springHeading.closest('[aria-busy="true"]');
    expect(busyContainer).toBeTruthy();

    // Resolve new Semester's activities
    resolveSecond([
      makeActivity(2, "Autumn Harvest", {
        semesterId: FALL.id,
        semesterName: FALL.name,
      }),
    ]);
    await screen.findByText("Autumn Harvest");
    expect(screen.queryByText("Spring Picnic")).toBeNull();
    expect(document.querySelector('[aria-busy="true"]')).toBeNull();
  });
});
