import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ReportActivityPhotos,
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
const listReportPhotosMock = vi.fn<
  (studentId: number, semesterId: number) => Promise<ReportActivityPhotos[]>
>();
const setReportDoneMock = vi.fn<
  (studentId: number, semesterId: number, done: boolean) => Promise<void>
>();
const setSelectedSemesterMock = vi.fn<(id: number | null) => Promise<void>>();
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
    listReportPhotos: (...args: [number, number]) => listReportPhotosMock(...args),
    setReportDone: (...args: [number, number, boolean]) => setReportDoneMock(...args),
    setSelectedSemester: (...args: [number | null]) =>
      setSelectedSemesterMock(...args),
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
  const onePhoto = students.filter((s) =>
    s.activities.some((a) => a.photoCount === 1),
  ).length;
  return {
    semester,
    students,
    stats: {
      total: students.length,
      ready: students.filter((s) => s.ready).length,
      onePhoto,
      done: students.filter((s) => s.done).length,
      categories: [
        {
          id: 1,
          name: "English",
          count: students.filter((s) =>
            s.activities.some((a) => a.categoryId === 1),
          ).length,
        },
        {
          id: 2,
          name: "IB",
          count: students.filter((s) =>
            s.activities.some((a) => a.categoryId === 2),
          ).length,
        },
        {
          id: 3,
          name: "Art",
          count: students.filter((s) =>
            s.activities.some((a) => a.categoryId === 3),
          ).length,
        },
      ],
    },
  };
}

beforeEach(() => {
  getReportOverviewMock.mockReset();
  listReportNoticesMock.mockReset().mockResolvedValue([]);
  dismissReportNoticesMock.mockReset().mockResolvedValue(undefined);
  exportReportsMock.mockReset();
  listReportPhotosMock.mockReset().mockResolvedValue([]);
  setReportDoneMock.mockReset().mockResolvedValue(undefined);
  setSelectedSemesterMock.mockReset().mockResolvedValue(undefined);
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
  it("focuses search on ⌘F, clears search on Esc, and filters by status pills and ReportStatsCard clicks", async () => {
    const overview = makeOverview(SPRING, [
      makeStudent(1, "Ada Lovelace", {
        ready: true,
        done: true,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
        ],
      }),
      makeStudent(2, "Alan Turing", {
        ready: true,
        done: false,
        activities: [
          { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
          { activityId: 12, name: "Inquiry", categoryId: 2, categoryName: "IB", photoCount: 2 },
        ],
      }),
      makeStudent(3, "Grace Hopper", {
        ready: false,
        done: false,
        activities: [
          { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 1 },
        ],
      }),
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
    const readyNotDonePill = within(filterGroup).getByRole("button", {
      name: /^ready, not done\s*\(?1\)?$/i,
    });
    const onePhotoPill = within(filterGroup).getByRole("button", {
      name: /^with one photo\s*\(?1\)?$/i,
    });

    expect(allPill.getAttribute("aria-pressed")).toBe("true");

    // Filter to Ready
    await fireEvent.click(readyPill);
    expect(readyPill.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("Ada Lovelace")).toBeTruthy();
    expect(screen.getByText("Alan Turing")).toBeTruthy();
    expect(screen.queryByText("Grace Hopper")).toBeNull();
    expect(screen.queryByText("Katherine Johnson")).toBeNull();

    // Filter to Ready, not Done (RP-11)
    await fireEvent.click(readyNotDonePill);
    expect(screen.getByText("Alan Turing")).toBeTruthy();
    expect(screen.queryByText("Ada Lovelace")).toBeNull();

    // Filter to With one photo (RP-11)
    await fireEvent.click(onePhotoPill);
    expect(screen.getByText("Grace Hopper")).toBeTruthy();
    expect(screen.queryByText("Alan Turing")).toBeNull();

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

    // Empty filtered state offers "Clear filters" (RP-11)
    await fireEvent.input(search, { target: { value: "zzzz" } });
    expect(screen.getByText(/no students match your filters/i)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: /clear filters/i }));
    expect(screen.getByText("Ada Lovelace")).toBeTruthy();

    // Esc clears non-empty search (RP-11)
    await fireEvent.input(search, { target: { value: "ada" } });
    expect(screen.queryByText("Alan Turing")).toBeNull();
    await fireEvent.keyDown(search, { key: "Escape" });
    expect(search.value).toBe("");
    expect(screen.getByText("Alan Turing")).toBeTruthy();

    // Clicking a Category metric in ReportStatsCard filters by Category (RP-11)
    const ibMetric = screen.getByRole("button", { name: /1\s+ib/i });
    await fireEvent.click(ibMetric);
    expect(screen.getByText("Alan Turing")).toBeTruthy();
    expect(screen.queryByText("Ada Lovelace")).toBeNull();
    await fireEvent.click(ibMetric); // toggle off
    expect(screen.getByText("Ada Lovelace")).toBeTruthy();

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

  it("renders ReportStatsCard above Used, with Used collapsed by default and aria-controls wired (RP-17, RP-19)", async () => {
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

    // ReportStatsCard appears before Used in DOM order (RP-19)
    const statsRegion = screen.getByRole("region", { name: /semester report readiness/i });
    const usedRegion = screen.getByRole("region", { name: /used activities/i });
    expect(
      statsRegion.compareDocumentPosition(usedRegion) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();

    const toggle = screen.getByRole("button", { name: /used\s*·\s*2 activities/i });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(toggle.getAttribute("aria-controls")).toBe("used-activities-list");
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

  it("shows Loading… on initial load, keeps Reports visible with aria-busy='true' when switching Semesters, and resets expanded rows (RP-1)", async () => {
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
    listReportPhotosMock.mockResolvedValue([
      {
        activityId: 10,
        name: "Spring Painting",
        date: "2026-03-10",
        categoryId: 3,
        categoryName: "Art",
        photos: [
          {
            id: 101,
            path: "/spring.jpg",
            fileName: "spring.jpg",
            exists: true,
            tagged: true,
            selected: false,
          },
        ],
      },
    ]);

    render(ReportsPage);
    expect(screen.getByText("Loading…")).toBeTruthy();

    resolveFirst(makeOverview(SPRING, [makeStudent(1, "Ada Lovelace")]));
    await screen.findByText("Ada Lovelace");
    expect(screen.queryByText("Loading…")).toBeNull();

    // Expand Ada in Spring
    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await screen.findByTitle("spring.jpg");

    // Switch Semester
    semesters.selectedId = FALL.id;
    await tick();

    // Previous Reports view stays visible, no Loading… flash, aria-busy="true" set
    expect(screen.queryByText("Loading…")).toBeNull();
    const ada = screen.getByText("Ada Lovelace");
    expect(ada.closest('[aria-busy="true"]')).toBeTruthy();

    // Resolve new Semester containing the same global studentId=1 -> expanded row must be reset (RP-1)
    resolveSecond(makeOverview(FALL, [makeStudent(1, "Ada Lovelace")]));
    await vi.waitFor(() => {
      expect(document.querySelector('[aria-busy="true"]')).toBeNull();
    });
    expect(screen.queryByTitle("spring.jpg")).toBeNull();
    expect(
      screen.getByRole("button", { name: /ada lovelace/i }).getAttribute("aria-expanded"),
    ).toBe("false");
  });

  it("handles Export modal scopes accurately, locks dismissal while exporting, uses Close in summary, and handles duplicate keys (RP-10, RP-12, RP-15, RP-16)", async () => {
    const overview = makeOverview(SPRING, [
      makeStudent(1, "Ada Lovelace", {
        ready: true,
        done: false,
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
      // 0-photo student marked done should NOT count toward "Marked Done only" (RP-12)
      makeStudent(2, "Zero Photos", {
        ready: false,
        done: true,
        activities: [],
      }),
    ]);
    getReportOverviewMock.mockResolvedValue(overview);
    listReportNoticesMock.mockResolvedValue([
      "Removed photo from Ada",
      "Removed photo from Ada",
    ]);
    openDialogMock.mockResolvedValue("/Users/teacher/Desktop/Spring-Reports");

    let resolveExport!: (summary: ReportExportSummary) => void;
    exportReportsMock.mockImplementation(
      () =>
        new Promise<ReportExportSummary>((resolve) => {
          resolveExport = resolve;
        }),
    );

    render(ReportsPage);
    await screen.findByText("Ada Lovelace");

    // Duplicate notices render cleanly inside role="status" (RP-7, RP-16)
    const statusRegion = screen.getByRole("status");
    expect(within(statusRegion).getAllByText("Removed photo from Ada")).toHaveLength(2);

    await fireEvent.click(screen.getByRole("button", { name: /^export reports$/i }));
    const dialog = screen.getByRole("dialog", { name: /export reports/i });

    // Marked Done only shows (0) and is disabled; smart-default picks Ready only (1) (RP-12)
    const doneRadio = within(dialog).getByLabelText(/marked done only \(0\)/i) as HTMLInputElement;
    expect(doneRadio.disabled).toBe(true);
    const readyRadio = within(dialog).getByLabelText(/ready only \(1\)/i) as HTMLInputElement;
    expect(readyRadio.checked).toBe(true);

    // Export hint mentions .jpg (RP-10)
    expect(dialog.textContent?.replace(/\s+/g, " ")).toContain(
      "Student Name Activity Name 1.jpg",
    );

    // Start export -> Cancel disabled and Escape blocked mid-export (RP-15)
    await fireEvent.click(
      within(dialog).getByRole("button", { name: /choose folder and export/i }),
    );
    await tick();
    const cancelBtn = within(dialog).getByRole("button", { name: /^cancel$/i }) as HTMLButtonElement;
    expect(cancelBtn.disabled).toBe(true);
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByRole("dialog", { name: /export reports/i })).toBeTruthy();

    // Resolve with duplicate student names in summary (RP-16)
    resolveExport({
      folder: "/Users/teacher/Desktop/Spring-Reports",
      copied: 4,
      missing: [],
      students: [
        { name: "Ada Lovelace", copied: 2, missing: [], warnings: [] },
        { name: "Ada Lovelace", copied: 2, missing: [], warnings: [] },
      ],
    });

    const summaryDialog = await screen.findByRole("dialog", {
      name: /reports exported/i,
    });
    expect(within(summaryDialog).getAllByText("Ada Lovelace")).toHaveLength(2);
    const revealBtn = within(summaryDialog).getByRole("button", {
      name: /^reveal in finder$/i,
    });
    // Close button renamed from "Done" to "Close" (RP-10)
    expect(
      within(summaryDialog)
        .getAllByRole("button", { name: /^close$/i })
        .some((btn) => btn.textContent?.trim() === "Close"),
    ).toBe(true);
    expect(
      within(summaryDialog).queryByRole("button", { name: /^done$/i }),
    ).toBeNull();

    await fireEvent.click(revealBtn);
    expect(revealItemInDirMock).toHaveBeenCalledWith(
      "/Users/teacher/Desktop/Spring-Reports",
    );
  });

  it("offers inline quick-select Semester buttons when All semesters is selected (RP-13)", async () => {
    semesters.selectedId = null;
    getReportOverviewMock.mockResolvedValue(makeOverview(SPRING, []));

    render(ReportsPage);
    await tick();

    const springBtn = screen.getByRole("button", { name: "Spring 2026" });
    const fallBtn = screen.getByRole("button", { name: "Fall 2026" });
    expect(springBtn).toBeTruthy();
    expect(fallBtn).toBeTruthy();

    await fireEvent.click(springBtn);
    expect(semesters.selectedId).toBe(SPRING.id);
  });

  it("retains a student row with an Undo notice when ticking Done under Not Done filter (RP-11)", async () => {
    let adaDone = false;
    getReportOverviewMock.mockImplementation(async () =>
      makeOverview(SPRING, [
        makeStudent(1, "Ada Lovelace", {
          ready: true,
          done: adaDone,
          activities: [
            { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
            { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
          ],
        }),
      ]),
    );
    setReportDoneMock.mockImplementation(async (_studentId, _semesterId, done) => {
      adaDone = done;
    });

    render(ReportsPage);
    await screen.findByText("Ada Lovelace");

    const filterGroup = screen.getByRole("group", { name: /status filter/i });
    await fireEvent.click(within(filterGroup).getByRole("button", { name: /^not done/i }));

    // Tick Done -> Ada stays visible with a calm Undo notice
    const doneCheckbox = screen.getByRole("checkbox", { name: /done/i });
    await fireEvent.click(doneCheckbox);

    const undoNotice = await screen.findByText(/marked ada lovelace as done/i);
    expect(undoNotice).toBeTruthy();
    expect(screen.getByText("Ada Lovelace")).toBeTruthy();

    // Clicking Undo reverts Done
    await fireEvent.click(screen.getByRole("button", { name: /^undo$/i }));
    expect(setReportDoneMock).toHaveBeenLastCalledWith(1, SPRING.id, false);
  });

  it("recovers from initial load failure via Retry, catches open() errors in Export, and prunes expanded rows when filtering", async () => {
    getReportOverviewMock
      .mockRejectedValueOnce(new Error("Vault busy"))
      .mockResolvedValueOnce(
        makeOverview(SPRING, [
          makeStudent(1, "Ada Lovelace", {
            ready: true,
            activities: [
              { activityId: 10, name: "Reading", categoryId: 1, categoryName: "English", photoCount: 2 },
              { activityId: 11, name: "Painting", categoryId: 3, categoryName: "Art", photoCount: 2 },
            ],
          }),
          makeStudent(2, "Alan Turing"),
        ]),
      );

    render(ReportsPage);
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Vault busy");

    await fireEvent.click(within(alert).getByRole("button", { name: /^retry$/i }));
    await screen.findByText("Ada Lovelace");

    // Expand both rows -> Collapse all appears; filter to one -> Collapse all hides
    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await fireEvent.click(screen.getByRole("button", { name: /alan turing/i }));
    expect(screen.getByRole("button", { name: /^collapse all$/i })).toBeTruthy();

    const search = screen.getByRole("searchbox", { name: /search students/i });
    await fireEvent.input(search, { target: { value: "ada" } });
    expect(screen.queryByRole("button", { name: /^collapse all$/i })).toBeNull();

    // Export dialog catches open() rejection gracefully
    openDialogMock.mockRejectedValueOnce(new Error("Dialog permission denied"));
    await fireEvent.click(screen.getByRole("button", { name: /^export reports$/i }));
    const dialog = screen.getByRole("dialog", { name: /export reports/i });
    await fireEvent.click(
      within(dialog).getByRole("button", { name: /choose folder and export/i }),
    );
    const exportAlert = await within(dialog).findByRole("alert");
    expect(exportAlert.textContent).toContain("Dialog permission denied");
  });
});
