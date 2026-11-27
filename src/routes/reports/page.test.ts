import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ReportExportSummary,
  ReportOverview,
  ReportStudent,
  Semester,
} from "$lib/api";

const getReportOverviewMock = vi.fn<
  (semesterId: number) => Promise<ReportOverview>
>();
const listReportNoticesMock = vi.fn<() => Promise<string[]>>();
const dismissReportNoticesMock = vi.fn<() => Promise<void>>();
const exportReportsMock = vi.fn<
  (
    semesterId: number,
    folder: string,
    scope: "all" | "ready" | "done",
  ) => Promise<ReportExportSummary>
>();
const openDialogMock = vi.fn();
const revealItemInDirMock = vi.fn<(path: string) => Promise<void>>();

vi.mock("$lib/api", () => ({
  api: {
    getReportOverview: (...args: [number]) => getReportOverviewMock(...args),
    listReportNotices: () => listReportNoticesMock(),
    dismissReportNotices: () => dismissReportNoticesMock(),
    exportReports: (
      ...args: [number, string, "all" | "ready" | "done"]
    ) => exportReportsMock(...args),
    listReportPhotos: vi.fn().mockResolvedValue([]),
    setReportDone: vi.fn().mockResolvedValue(undefined),
  },
  mediaUrl: (path: string) => `preview://localhost/?p=${encodeURIComponent(path)}`,
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => openDialogMock(...args),
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: (...args: [string]) => revealItemInDirMock(...args),
}));

import { semesters } from "$lib/semesters.svelte";
import ReportsPage from "./+page.svelte";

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
  activityCount: 2,
};

function makeStudent(
  studentId: number,
  name: string,
  overrides: Partial<ReportStudent> = {},
): ReportStudent {
  return {
    studentId,
    name,
    picturePath: null,
    activities: [],
    warnings: [],
    ready: false,
    done: false,
    ...overrides,
  };
}

function makeOverview(
  semester: Semester,
  students: ReportStudent[],
): ReportOverview {
  return {
    semester,
    students,
    stats: {
      total: students.length,
      ready: students.filter((s) => s.ready).length,
      onePhoto: 0,
      done: students.filter((s) => s.done).length,
      categories: [
        { id: 1, name: "English", count: 0 },
        { id: 2, name: "IB", count: 0 },
        { id: 3, name: "Art", count: 0 },
      ],
    },
  };
}

beforeEach(() => {
  getReportOverviewMock.mockReset();
  listReportNoticesMock.mockReset().mockResolvedValue([]);
  dismissReportNoticesMock.mockReset().mockResolvedValue(undefined);
  exportReportsMock.mockReset();
  openDialogMock.mockReset();
  revealItemInDirMock.mockReset().mockResolvedValue(undefined);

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

describe("Reports page", () => {
  it("focuses search on ⌘F and filters students by name alongside status pills (All, Not Ready, Ready, Not Done) with live counts", async () => {
    const overview = makeOverview(SPRING, [
      makeStudent(1, "Ada Lovelace", { ready: true, done: true }),
      makeStudent(2, "Alan Turing", { ready: true, done: false }),
      makeStudent(3, "Grace Hopper", { ready: false, done: false }),
      makeStudent(4, "Katherine Johnson", { ready: false, done: true }),
    ]);
    getReportOverviewMock.mockResolvedValue(overview);

    render(ReportsPage);
    await screen.findByText("Ada Lovelace");

    const filterGroup = screen.getByRole("group", { name: /status filter/i });
    const allPill = within(filterGroup).getByRole("button", { name: /^all\s*\(?4\)?$/i });
    const notReadyPill = within(filterGroup).getByRole("button", {
      name: /^not ready\s*\(?2\)?$/i,
    });
    const readyPill = within(filterGroup).getByRole("button", {
      name: /^ready\s*\(?2\)?$/i,
    });
    const notDonePill = within(filterGroup).getByRole("button", {
      name: /^not done\s*\(?2\)?$/i,
    });

    expect(allPill.getAttribute("aria-pressed")).toBe("true");

    // Filter to Ready
    await fireEvent.click(readyPill);
    expect(readyPill.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("Ada Lovelace")).toBeTruthy();
    expect(screen.getByText("Alan Turing")).toBeTruthy();
    expect(screen.queryByText("Grace Hopper")).toBeNull();
    expect(screen.queryByText("Katherine Johnson")).toBeNull();

    // Filter to Not Ready
    await fireEvent.click(notReadyPill);
    expect(screen.getByText("Grace Hopper")).toBeTruthy();
    expect(screen.getByText("Katherine Johnson")).toBeTruthy();
    expect(screen.queryByText("Ada Lovelace")).toBeNull();

    // Filter to Not Done
    await fireEvent.click(notDonePill);
    expect(screen.getByText("Alan Turing")).toBeTruthy();
    expect(screen.getByText("Grace Hopper")).toBeTruthy();
    expect(screen.queryByText("Ada Lovelace")).toBeNull();
    expect(screen.queryByText("Katherine Johnson")).toBeNull();

    // Combine with student search
    const search = screen.getByRole("searchbox", {
      name: /search students/i,
    }) as HTMLInputElement;
    await fireEvent.input(search, { target: { value: "grace" } });
    expect(screen.getByText("Grace Hopper")).toBeTruthy();
    expect(screen.queryByText("Alan Turing")).toBeNull();

    // ⌘F focuses and selects search when no dialog is open
    search.blur();
    expect(document.activeElement).not.toBe(search);
    const selectSpy = vi.spyOn(search, "select");
    await fireEvent.keyDown(window, { key: "f", metaKey: true });
    expect(document.activeElement).toBe(search);
    expect(selectSpy).toHaveBeenCalledTimes(1);

    // ⌘F is ignored when a dialog is open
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

  it("renders the Used card collapsed by default with a one-line summary and toggles open/closed with aria-expanded", async () => {
    const overview = makeOverview(SPRING, [
      makeStudent(1, "Ada Lovelace", {
        activities: [
          {
            activityId: 10,
            name: "Watercolour Landscapes",
            categoryId: 3,
            categoryName: "Art",
            photoCount: 2,
          },
          {
            activityId: 11,
            name: "Reading Circle",
            categoryId: 1,
            categoryName: "English",
            photoCount: 2,
          },
        ],
      }),
      makeStudent(2, "Alan Turing", {
        activities: [
          {
            activityId: 10,
            name: "Watercolour Landscapes",
            categoryId: 3,
            categoryName: "Art",
            photoCount: 3,
          },
        ],
      }),
    ]);
    getReportOverviewMock.mockResolvedValue(overview);

    render(ReportsPage);
    await screen.findByText("Ada Lovelace");

    const toggle = screen.getByRole("button", { name: /used\s*·\s*2 activities/i });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("Ada Lovelace, Alan Turing")).toBeNull();

    // Expand Used card
    await fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("Ada Lovelace, Alan Turing")).toBeTruthy();

    // Collapse Used card
    await fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByText("Ada Lovelace, Alan Turing")).toBeNull();
  });

  it("shows Loading… on initial load, then keeps Reports visible with aria-busy='true' when switching Semesters", async () => {
    let resolveFirst!: (overview: ReportOverview) => void;
    let resolveSecond!: (overview: ReportOverview) => void;

    getReportOverviewMock
      .mockImplementationOnce(
        () =>
          new Promise<ReportOverview>((resolve) => {
            resolveFirst = resolve;
          }),
      )
      .mockImplementationOnce(
        () =>
          new Promise<ReportOverview>((resolve) => {
            resolveSecond = resolve;
          }),
      );

    render(ReportsPage);
    expect(screen.getByText("Loading…")).toBeTruthy();

    resolveFirst(makeOverview(SPRING, [makeStudent(1, "Ada Lovelace")]));
    await screen.findByText("Ada Lovelace");
    expect(screen.queryByText("Loading…")).toBeNull();

    // Switch Semester
    semesters.selectedId = FALL.id;
    await tick();

    // Previous Reports view stays visible, no Loading… flash, aria-busy="true" set
    expect(screen.queryByText("Loading…")).toBeNull();
    const ada = screen.getByText("Ada Lovelace");
    expect(ada.closest('[aria-busy="true"]')).toBeTruthy();

    // Resolve new Semester
    resolveSecond(makeOverview(FALL, [makeStudent(2, "Grace Hopper")]));
    await screen.findByText("Grace Hopper");
    expect(screen.queryByText("Ada Lovelace")).toBeNull();
    expect(document.querySelector('[aria-busy="true"]')).toBeNull();
  });

  it("includes a Reveal in Finder button in the Report export summary modal that opens the exported folder", async () => {
    const overview = makeOverview(SPRING, [
      makeStudent(1, "Ada Lovelace", {
        ready: true,
        activities: [
          {
            activityId: 10,
            name: "Watercolour Landscapes",
            categoryId: 3,
            categoryName: "Art",
            photoCount: 2,
          },
        ],
      }),
    ]);
    getReportOverviewMock.mockResolvedValue(overview);
    openDialogMock.mockResolvedValue("/Users/teacher/Desktop/Spring-Reports");
    exportReportsMock.mockResolvedValue({
      folder: "/Users/teacher/Desktop/Spring-Reports",
      copied: 2,
      missing: [],
      students: [
        {
          name: "Ada Lovelace",
          copied: 2,
          missing: [],
          warnings: [],
        },
      ],
    });

    render(ReportsPage);
    await screen.findByText("Ada Lovelace");

    await fireEvent.click(screen.getByRole("button", { name: /^export reports$/i }));
    const dialog = screen.getByRole("dialog", { name: /export reports/i });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: /choose folder and export/i }),
    );

    const summaryDialog = await screen.findByRole("dialog", {
      name: /reports exported/i,
    });
    const revealBtn = within(summaryDialog).getByRole("button", {
      name: /^reveal in finder$/i,
    });
    expect(
      within(summaryDialog).getByRole("button", { name: /^done$/i }),
    ).toBeTruthy();

    await fireEvent.click(revealBtn);
    expect(revealItemInDirMock).toHaveBeenCalledWith(
      "/Users/teacher/Desktop/Spring-Reports",
    );
  });
});
