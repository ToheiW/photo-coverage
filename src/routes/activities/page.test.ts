import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActivityDetail, ActivitySummary, Category, Semester } from "$lib/api";

const gotoMock = vi.fn<(url: string) => Promise<void>>();
const listActivitiesMock = vi.fn<
  (semesterId?: number | null) => Promise<ActivitySummary[]>
>();
const getActivityMock = vi.fn<(id: number) => Promise<ActivityDetail>>();
const createActivityMock = vi.fn<(input: unknown) => Promise<number>>();
const listCategoriesMock = vi.fn<() => Promise<Category[]>>();
const listSemestersMock = vi.fn<() => Promise<Semester[]>>();
const createSemesterMock = vi.fn<
  (name: string, startDate: string | null, endDate: string | null) => Promise<Semester>
>();
const setSelectedSemesterMock = vi.fn<(id: number | null) => Promise<void>>();

vi.mock("$app/navigation", () => ({
  goto: (...args: [string]) => gotoMock(...args),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: vi.fn().mockResolvedValue(null),
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: () => () => {},
}));

vi.mock("$lib/api", () => ({
  api: {
    listActivities: (...args: [number | null | undefined]) =>
      listActivitiesMock(...args),
    getActivity: (...args: [number]) => getActivityMock(...args),
    createActivity: (...args: [unknown]) => createActivityMock(...args),
    listCategories: () => listCategoriesMock(),
    listSemesters: () => listSemestersMock(),
    createSemester: (
      ...args: [string, string | null, string | null]
    ) => createSemesterMock(...args),
    setSelectedSemester: (...args: [number | null]) =>
      setSelectedSemesterMock(...args),
  },
  mediaUrl: (path: string) => `preview://localhost/?p=${encodeURIComponent(path)}`,
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

import { beginLaunch, resetLaunchPrompt } from "$lib/launchPrompt";
import { formatDate } from "$lib/utils";
import { semesters } from "$lib/semesters.svelte";
import { inbox } from "$lib/inbox.svelte";
import ActivitiesPage, { resetActivitiesBrowseState } from "./+page.svelte";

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

const CATEGORIES: Category[] = [
  { id: 1, name: "English" },
  { id: 2, name: "IB" },
  { id: 3, name: "Art" },
];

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

function makeDetail(activity: ActivitySummary): ActivityDetail {
  return {
    activity,
    exportName: activity.name,
    roster: [],
    photos: [],
    faces: {
      job: {
        status: "idle",
        analysed: 0,
        total: 0,
        unreadable: 0,
        message: null,
        consentedChildren: 0,
        needsRescan: false,
      },
      suggestions: [],
      queue: [],
    },
  };
}

beforeEach(() => {
  gotoMock.mockReset().mockResolvedValue(undefined);
  listActivitiesMock.mockReset();
  getActivityMock.mockReset().mockRejectedValue(new Error("Not found"));
  createActivityMock.mockReset().mockResolvedValue(42);
  listCategoriesMock.mockReset().mockResolvedValue(CATEGORIES);
  listSemestersMock.mockReset().mockResolvedValue([SPRING, FALL]);
  createSemesterMock.mockReset();
  setSelectedSemesterMock.mockReset().mockResolvedValue(undefined);
  resetLaunchPrompt();
  resetActivitiesBrowseState();
  semesters.semesters = [SPRING, FALL];
  semesters.selectedId = SPRING.id;
  semesters.loaded = true;
  semesters.error = null;
  semesters.orphanCount = 0;
  inbox.importToast = null;
  inbox.importing = false;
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

  it("filters by Category (All, English, IB, Art, Uncategorised) alongside search and sort", async () => {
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
      "Uncategorised",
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

    // Filter to Uncategorised
    await fireEvent.change(category, { target: { value: "none" } });
    expect(screen.getByText("Sports Day")).toBeTruthy();
    expect(screen.queryByText("Clay Pottery")).toBeNull();

    // Combine Category (English) + search ("animal") + sort (Name A–Z)
    await fireEvent.change(category, { target: { value: "English" } });
    const search = screen.getByRole("searchbox", { name: /search activities/i });
    await fireEvent.input(search, { target: { value: "animal" } });
    const sort = screen.getByRole("combobox", { name: /^sort$/i });
    await fireEvent.change(sort, { target: { value: "name" } });

    const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent?.trim());
    expect(headings).toEqual(["Acrostic Poems", "Zebra Stories"]);

    // Back to All with no search shows everything again
    await fireEvent.input(search, { target: { value: "" } });
    await fireEvent.change(category, { target: { value: "all" } });
    expect(screen.getAllByRole("heading", { level: 2 })).toHaveLength(5);
  });

  it("renders stretched-link article cards with decorative Coverage bars, partial warning styling, inline missing names, and clean empty-roster state", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Partial Coverage", {
        photographedCount: 3,
        rosterCount: 4,
        missingStudents: ["Maya", "Noah", "Liam", "Zoe"],
      }),
      makeActivity(2, "Full Coverage", {
        photographedCount: 6,
        rosterCount: 6,
        missingStudents: [],
      }),
      makeActivity(3, "Empty Roster", {
        photographedCount: 0,
        rosterCount: 0,
        missingStudents: [],
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Partial Coverage");

    // Partial card: article with link inside h2, decorative bar with .partial, inline missing names
    const partialCard = screen
      .getByRole("heading", { name: "Partial Coverage" })
      .closest("article") as HTMLElement;
    expect(partialCard).toBeTruthy();
    expect(
      within(partialCard).getByRole("link", { name: "Partial Coverage" }).getAttribute("href"),
    ).toBe("/activities/1");
    expect(within(partialCard).queryByRole("progressbar")).toBeNull();
    expect(within(partialCard).getByText("Missing: Maya, Noah, Liam +1")).toBeTruthy();
    const partialBar = partialCard.querySelector(".coverage-bar") as HTMLElement;
    expect(partialBar.getAttribute("aria-hidden")).toBe("true");
    const partialFill = partialBar.firstElementChild as HTMLElement;
    expect(partialFill.style.width).toBe("75%");
    expect(partialFill.classList.contains("partial")).toBe(true);
    // CoverageBadge tooltip is keyboard-focusable above stretched link (AC-3 / #45)
    const badgeTrigger = within(partialCard)
      .getByText("1 missing")
      .closest('[tabindex="0"]');
    expect(badgeTrigger).toBeTruthy();

    // Full card: 100% fill without .partial class
    const fullCard = screen
      .getByRole("heading", { name: "Full Coverage" })
      .closest("article") as HTMLElement;
    const fullFill = fullCard.querySelector(".coverage-bar > div") as HTMLElement;
    expect(fullFill.style.width).toBe("100%");
    expect(fullFill.classList.contains("partial")).toBe(false);

    // Empty roster: "No students on roster yet" and no coverage bar
    const emptyCard = screen
      .getByRole("heading", { name: "Empty Roster" })
      .closest("article") as HTMLElement;
    expect(within(emptyCard).getByText("No students on roster yet")).toBeTruthy();
    expect(emptyCard.querySelector(".coverage-bar")).toBeNull();
  });

  it("supports one-click 'Only missing' filtering, filtered empty-state reset, and persists filters across remount", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Needs Photos", {
        photographedCount: 2,
        rosterCount: 5,
        missingStudents: ["Maya", "Noah", "Liam"],
      }),
      makeActivity(2, "All Set", {
        photographedCount: 5,
        rosterCount: 5,
        missingStudents: [],
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Needs Photos");

    const onlyMissingBtn = screen.getByRole("button", {
      name: /only missing \(1\)/i,
    });
    expect(onlyMissingBtn.getAttribute("aria-pressed")).toBe("false");

    await fireEvent.click(onlyMissingBtn);
    expect(onlyMissingBtn.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("Needs Photos")).toBeTruthy();
    expect(screen.queryByText("All Set")).toBeNull();

    // Persistence across unmount/remount (AC-12)
    cleanup();
    render(ActivitiesPage);
    await screen.findByText("Needs Photos");
    expect(
      screen.getByRole("button", { name: /only missing \(1\)/i }).getAttribute("aria-pressed"),
    ).toBe("true");
    expect(screen.queryByText("All Set")).toBeNull();

    // Filtered empty state with Clear filters button (AC-11)
    const search = screen.getByRole("searchbox", { name: /search activities/i });
    await fireEvent.input(search, { target: { value: "nonexistent" } });
    expect(screen.getByText(/no activities match/i)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
    expect(screen.getByText("Needs Photos")).toBeTruthy();
    expect(screen.getByText("All Set")).toBeTruthy();
  });

  it("hides semester name on cards when a single semester is selected and shows it under All semesters", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Spring Picnic", {
        semesterId: SPRING.id,
        semesterName: SPRING.name,
        categoryId: 1,
        categoryName: "English",
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Spring Picnic");
    const singleCard = screen
      .getByRole("heading", { name: "Spring Picnic" })
      .closest("article") as HTMLElement;
    expect(singleCard.textContent).not.toContain("Spring 2026");

    semesters.selectedId = null;
    await tick();
    await screen.findByText("Spring Picnic");
    const allCard = screen
      .getByRole("heading", { name: "Spring Picnic" })
      .closest("article") as HTMLElement;
    expect(allCard.textContent).toContain("Spring 2026");
  });

  it("renders alert with Retry on initial load failure without showing empty-semester CTA", async () => {
    listActivitiesMock
      .mockRejectedValueOnce(new Error("Vault is busy"))
      .mockResolvedValueOnce([makeActivity(1, "Recovered Activity")]);

    render(ActivitiesPage);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Vault is busy");
    expect(screen.queryByText(/no activities in/i)).toBeNull();

    await fireEvent.click(within(alert).getByRole("button", { name: "Retry" }));
    await screen.findByText("Recovered Activity");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("falls back to SVG glyph when a cover image fails to load", async () => {
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Broken Cover", {
        picturePath: "assets/covers/1/missing.jpg",
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Broken Cover");

    const card = screen
      .getByRole("heading", { name: "Broken Cover" })
      .closest("article") as HTMLElement;
    const img = card.querySelector("img") as HTMLImageElement;
    expect(img).toBeTruthy();

    await fireEvent.error(img);
    expect(card.querySelector("img")).toBeNull();
    expect(card.querySelector("svg.glyph")).toBeTruthy();
  });

  it("shows Loading… with role='status' on initial load, then keeps list visible with aria-busy and inert when switching Semesters", async () => {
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

    // Initial load shows Loading… with role="status"
    expect(screen.getByRole("status").textContent).toContain("Loading…");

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

    // Previous list stays visible, no Loading… flash, container has aria-busy="true" and inert
    expect(screen.queryByText("Loading…")).toBeNull();
    expect(screen.getByText("Updating…")).toBeTruthy();
    const springHeading = screen.getByText("Spring Picnic");
    const busyContainer = springHeading.closest('[aria-busy="true"]') as HTMLElement & {
      inert?: boolean;
    };
    expect(busyContainer).toBeTruthy();
    expect(busyContainer.inert === true || busyContainer.hasAttribute("inert")).toBe(true);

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

  it("navigates to newly created activity and supports inline semester creation, validation, and discard confirmation in ActivityForm", async () => {
    listActivitiesMock.mockResolvedValue([makeActivity(1, "Existing Activity")]);
    semesters.semesters = [];
    semesters.selectedId = null;
    createSemesterMock.mockResolvedValue(SPRING);
    listSemestersMock.mockResolvedValue([SPRING]);
    createActivityMock.mockResolvedValue(77);

    render(ActivitiesPage);
    await screen.findByText("Existing Activity");

    await fireEvent.click(screen.getByRole("button", { name: "New activity" }));
    const dialog = await screen.findByRole("dialog", { name: "New activity" });

    // Submit empty form focuses Name and sets aria-invalid + role="alert"
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Create activity" }),
    );
    const nameInput = within(dialog).getByLabelText("Name") as HTMLInputElement;
    expect(nameInput.getAttribute("aria-invalid")).toBe("true");
    expect(document.activeElement).toBe(nameInput);
    expect(within(dialog).getByText("Give the activity a name.")).toBeTruthy();

    // Typing clears name error and makes form dirty
    await fireEvent.input(nameInput, { target: { value: "Science Showcase" } });
    expect(nameInput.getAttribute("aria-invalid")).toBeNull();

    // Cancel while dirty asks to confirm discard instead of silently closing
    await fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(within(dialog).getByText("Discard unsaved changes?")).toBeTruthy();
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Keep editing" }),
    );
    expect(within(dialog).queryByText("Discard unsaved changes?")).toBeNull();

    // Create semester inline when none exist (AC-5)
    const semesterInput = within(dialog).getByLabelText("Semester");
    await fireEvent.input(semesterInput, { target: { value: "Spring 2026" } });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Create semester" }),
    );
    expect(createSemesterMock).toHaveBeenCalledWith("Spring 2026", null, null);
    await within(dialog).findByRole("combobox", { name: "Semester" });

    // Category select uses Glossary copy ("Category" + "Uncategorised")
    const categorySelect = within(dialog).getByRole("combobox", {
      name: "Category",
    }) as HTMLSelectElement;
    expect(Array.from(categorySelect.options).map((o) => o.textContent)).toEqual([
      "Uncategorised",
      "English",
      "IB",
      "Art",
    ]);

    // Submit navigates directly to /activities/77 (AC-1)
    const submitBtn = within(dialog).getByRole("button", {
      name: "Create activity",
    }) as HTMLButtonElement;
    await vi.waitFor(() => expect(submitBtn.disabled).toBe(false));
    await fireEvent.click(submitBtn);
    await vi.waitFor(() => expect(createActivityMock).toHaveBeenCalled());
    expect(gotoMock).toHaveBeenCalledWith("/activities/77");
  });

  it("shows loading and inline Retry when categories fail to load in ActivityForm", async () => {
    listActivitiesMock.mockResolvedValue([makeActivity(1, "Existing Activity")]);
    listCategoriesMock
      .mockRejectedValueOnce(new Error("DB locked"))
      .mockResolvedValueOnce(CATEGORIES);

    render(ActivitiesPage);
    await screen.findByText("Existing Activity");

    await fireEvent.click(screen.getByRole("button", { name: "New activity" }));
    const dialog = await screen.findByRole("dialog", { name: "New activity" });

    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("DB locked");
    const categorySelect = within(dialog).getByRole("combobox", {
      name: "Category",
    }) as HTMLSelectElement;
    expect(categorySelect.disabled).toBe(true);

    await fireEvent.click(within(alert).getByRole("button", { name: "Retry" }));
    await vi.waitFor(() => expect(categorySelect.disabled).toBe(false));
    expect(Array.from(categorySelect.options).map((o) => o.textContent)).toEqual([
      "Uncategorised",
      "English",
      "IB",
      "Art",
    ]);
  });

  it("shows a launch toast for the last-opened activity in the selected semester and navigates on Open", async () => {
    beginLaunch(2);
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Reading Circle", { date: "2026-03-10" }),
      makeActivity(2, "Sports Day", { date: "2026-03-15" }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Sports Day");

    const toast = screen.getByRole("status");
    const expectedText = `Last opened: Sports Day · ${formatDate("2026-03-15")}`;
    expect(toast.textContent).toContain(expectedText);

    await fireEvent.click(within(toast).getByRole("button", { name: "Open" }));
    expect(gotoMock).toHaveBeenCalledWith("/activities/2");
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("shows the launch toast when All semesters is selected", async () => {
    semesters.selectedId = null;
    beginLaunch(5);
    listActivitiesMock.mockResolvedValue([
      makeActivity(5, "Autumn Harvest", {
        date: "2026-10-08",
        semesterId: FALL.id,
        semesterName: FALL.name,
      }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Autumn Harvest");

    const toast = screen.getByRole("status");
    expect(toast.textContent).toContain(
      `Last opened: Autumn Harvest · ${formatDate("2026-10-08")}`,
    );
  });

  it("fetches last-opened activity by ID when in another semester, and suppresses toast when deleted/missing", async () => {
    // 1) Activity in another semester is fetched via getActivity
    beginLaunch(99);
    listActivitiesMock.mockResolvedValue([
      makeActivity(1, "Reading Circle", { semesterId: SPRING.id }),
    ]);
    getActivityMock.mockResolvedValueOnce(
      makeDetail(
        makeActivity(99, "Fall Field Trip", {
          date: "2026-10-12",
          semesterId: FALL.id,
          semesterName: FALL.name,
        }),
      ),
    );

    render(ActivitiesPage);
    await screen.findByText("Reading Circle");
    const toast = await screen.findByRole("status");
    expect(toast.textContent).toContain(
      `Last opened: Fall Field Trip · ${formatDate("2026-10-12")}`,
    );

    // 2) Missing/deleted activity is suppressed and never resurrected on semester switch
    cleanup();
    resetLaunchPrompt();
    beginLaunch(404);
    getActivityMock.mockRejectedValueOnce(new Error("Activity not found"));
    listActivitiesMock
      .mockResolvedValueOnce([
        makeActivity(1, "Reading Circle", { semesterId: SPRING.id }),
      ])
      .mockResolvedValueOnce([
        makeActivity(404, "Ghost Trip", {
          semesterId: FALL.id,
          semesterName: FALL.name,
        }),
      ]);

    render(ActivitiesPage);
    await screen.findByText("Reading Circle");
    expect(screen.queryByRole("status")).toBeNull();

    semesters.selectedId = FALL.id;
    await tick();
    await screen.findByText("Ghost Trip");
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("dismisses the launch toast on close button, after 10 seconds, on semester switch, stacks above inbox toast, and never re-shows on remount", async () => {
    // 1) Close button dismisses and remount does not re-show, and stacks above inbox.importToast
    inbox.importToast = {
      message: "Added 2 photos to Inbox.",
      verifiedOriginals: [],
    };
    beginLaunch(2);
    listActivitiesMock.mockResolvedValue([
      makeActivity(2, "Sports Day", { date: "2026-03-15" }),
    ]);

    render(ActivitiesPage);
    await screen.findByText("Sports Day");
    const toast1 = screen.getByRole("status");
    expect(toast1.style.getPropertyValue("--toast-offset")).toBe("5.2rem");
    inbox.importToast = null;
    inbox.importing = true;
    await tick();
    expect(toast1.style.getPropertyValue("--toast-offset")).toBe("5.2rem");
    inbox.importing = false;
    await fireEvent.click(within(toast1).getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByRole("status")).toBeNull();

    cleanup();
    render(ActivitiesPage);
    await screen.findByText("Sports Day");
    expect(screen.queryByRole("status")).toBeNull();

    // 2) Auto-dismisses after 10 seconds
    cleanup();
    inbox.importToast = null;
  inbox.importing = false;
    resetLaunchPrompt();
    beginLaunch(2);
    vi.useFakeTimers();
    render(ActivitiesPage);
    await vi.advanceTimersByTimeAsync(0);
    await tick();
    expect(screen.getByRole("status")).toBeTruthy();

    await vi.advanceTimersByTimeAsync(9999);
    expect(screen.getByRole("status")).toBeTruthy();
    await vi.advanceTimersByTimeAsync(1);
    await tick();
    expect(screen.queryByRole("status")).toBeNull();
    vi.useRealTimers();

    // 3) Dismisses immediately when switching semesters
    cleanup();
    resetLaunchPrompt();
    beginLaunch(2);
    let resolveSecond!: (rows: ActivitySummary[]) => void;
    listActivitiesMock
      .mockResolvedValueOnce([
        makeActivity(2, "Sports Day", { date: "2026-03-15" }),
      ])
      .mockImplementationOnce(
        () =>
          new Promise<ActivitySummary[]>((resolve) => {
            resolveSecond = resolve;
          }),
      );

    render(ActivitiesPage);
    await screen.findByText("Sports Day");
    expect(screen.getByRole("status")).toBeTruthy();

    semesters.selectedId = FALL.id;
    await tick();
    expect(screen.queryByRole("status")).toBeNull();

    resolveSecond([]);
    await tick();
  });
});
