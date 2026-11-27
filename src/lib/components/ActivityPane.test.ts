import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ActivityDetail } from "$lib/api";

const mocks = vi.hoisted(() => ({
  getActivity: vi.fn(),
  setLastActivityId: vi.fn(),
  applyTagCounts: vi.fn(),
  exportCoverage: vi.fn(),
  addPhotos: vi.fn(),
  startFaceAnalysis: vi.fn(),
  saveDialog: vi.fn(),
  openDialog: vi.fn(),
  goto: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("$app/navigation", () => ({
  goto: mocks.goto,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: mocks.saveDialog,
  open: mocks.openDialog,
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: mocks.revealItemInDir,
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: () => () => {},
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      getActivity: mocks.getActivity,
      setLastActivityId: mocks.setLastActivityId,
      applyTagCounts: mocks.applyTagCounts,
      exportCoverage: mocks.exportCoverage,
      addPhotos: mocks.addPhotos,
      startFaceAnalysis: mocks.startFaceAnalysis,
    },
  };
});

import ActivityPane from "./ActivityPane.svelte";

function makeActivityDetail(): ActivityDetail {
  return {
    activity: {
      id: 1,
      name: "Clay sculpting",
      date: "2026-11-27",
      description: "",
      picturePath: null,
      semesterId: 1,
      semesterName: "Autumn 2026",
      categoryId: 1,
      categoryName: "Art",
      rosterCount: 1,
      photographedCount: 0,
      missingStudents: ["Maya Lin"],
    },
    exportName: "Clay sculpting",
    roster: [
      {
        studentId: 7,
        name: "Maya Lin",
        active: true,
        picturePath: null,
        photoCount: 0,
        faceTagCount: 0,
      },
    ],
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
  vi.clearAllMocks();
  mocks.getActivity.mockResolvedValue(makeActivityDetail());
  mocks.setLastActivityId.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("ActivityPane status notices and errors", () => {
  it("auto-dismisses the sync counts from tags notice after 5 seconds", async () => {
    vi.useFakeTimers();
    mocks.applyTagCounts.mockResolvedValue(1);

    render(ActivityPane, { props: { activityId: 1 } });

    const syncBtn = await screen.findByRole("button", {
      name: "Sync counts from tags",
    });
    await fireEvent.click(syncBtn);

    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Raised 1 count from tagged photos.");
    expect(
      screen.getByRole("button", { name: "Dismiss notice" }),
    ).toBeTruthy();

    await vi.advanceTimersByTimeAsync(5000);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("auto-dismisses the Coverage export notice after 5 seconds", async () => {
    vi.useFakeTimers();
    mocks.saveDialog.mockResolvedValue("/tmp/clay-coverage.csv");
    mocks.exportCoverage.mockResolvedValue(1);

    render(ActivityPane, { props: { activityId: 1 } });

    const exportBtn = await screen.findByRole("button", {
      name: "Export coverage",
    });
    await fireEvent.click(exportBtn);

    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Exported coverage for 1 student.");

    await vi.advanceTimersByTimeAsync(5000);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("keeps Coverage export errors persistent", async () => {
    vi.useFakeTimers();
    mocks.saveDialog.mockResolvedValue("/tmp/clay-coverage.csv");
    mocks.exportCoverage.mockRejectedValue("Permission denied");

    render(ActivityPane, { props: { activityId: 1 } });

    const exportBtn = await screen.findByRole("button", {
      name: "Export coverage",
    });
    await fireEvent.click(exportBtn);

    const errorEl = await screen.findByText("Permission denied");
    expect(errorEl.classList.contains("banner-error")).toBe(true);

    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Permission denied")).toBeTruthy();
  });
});

describe("ActivityPane Roster links and Add photos picker", () => {
  it("links student names in the Roster to each student's detail page", async () => {
    render(ActivityPane, { props: { activityId: 1 } });

    const studentLink = await screen.findByRole("link", { name: "Maya Lin" });
    expect(studentLink.getAttribute("href")).toBe("/students/7");
  });

  it("opens a multi-file image picker from Add photos… and adds the chosen files", async () => {
    const detail = makeActivityDetail();
    detail.faces.job.consentedChildren = 1;
    mocks.getActivity.mockResolvedValue(detail);
    mocks.openDialog.mockResolvedValue(["/photos/a.jpg", "/photos/b.png"]);
    mocks.addPhotos.mockResolvedValue([
      {
        id: 201,
        activityId: 1,
        tagSources: {},
        path: "/photos/a.jpg",
        fileName: "a.jpg",
        exists: true,
      },
      {
        id: 202,
        activityId: 1,
        tagSources: {},
        path: "/photos/b.png",
        fileName: "b.png",
        exists: true,
      },
    ]);
    mocks.startFaceAnalysis.mockResolvedValue({
      ...detail.faces.job,
      status: "done",
      analysed: 2,
      total: 2,
    });

    render(ActivityPane, { props: { activityId: 1 } });

    const addBtn = await screen.findByRole("button", { name: "Add photos…" });
    await fireEvent.click(addBtn);

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({
        multiple: true,
        filters: [
          expect.objectContaining({
            name: "Images",
            extensions: expect.arrayContaining(["jpg", "jpeg", "png"]),
          }),
        ],
      }),
    );
    expect(mocks.addPhotos).toHaveBeenCalledWith(1, [
      "/photos/a.jpg",
      "/photos/b.png",
    ]);
    expect(mocks.startFaceAnalysis).toHaveBeenCalledWith(1);
    expect(await screen.findByText(/2 files/)).toBeTruthy();
  });
});

describe("ActivityPane keyboard shortcuts", () => {
  it("ignores M while a dialog is open and toggles Only missing once closed", async () => {
    render(ActivityPane, { props: { activityId: 1 } });

    const onlyMissingBtn = await screen.findByRole("button", {
      name: "Only missing (1)",
    });
    expect(onlyMissingBtn.classList.contains("primary")).toBe(false);

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "m" });
      expect(onlyMissingBtn.classList.contains("primary")).toBe(false);
    } finally {
      dialog.remove();
    }

    await fireEvent.keyDown(window, { key: "m" });
    expect(onlyMissingBtn.classList.contains("primary")).toBe(true);
  });
});
