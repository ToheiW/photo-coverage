import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ActivityDetail } from "$lib/api";

const mocks = vi.hoisted(() => ({
  getActivity: vi.fn(),
  setLastActivityId: vi.fn(),
  applyTagCounts: vi.fn(),
  exportCoverage: vi.fn(),
  addPhotos: vi.fn(),
  trashImportOriginals: vi.fn(),
  deleteActivity: vi.fn(),
  startFaceAnalysis: vi.fn(),
  saveDialog: vi.fn(),
  openDialog: vi.fn(),
  goto: vi.fn(),
  revealItemInDir: vi.fn(),
  dropHandler: null as null | ((type: "enter" | "over" | "drop" | "leave", paths: string[]) => void),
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
  onFileDrop: (handler: (type: "enter" | "over" | "drop" | "leave", paths: string[]) => void) => {
    mocks.dropHandler = handler;
    return () => {
      mocks.dropHandler = null;
    };
  },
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
      trashImportOriginals: mocks.trashImportOriginals,
      deleteActivity: mocks.deleteActivity,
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
    mocks.addPhotos.mockResolvedValue({
      photos: [
        {
          id: 201,
          activityId: 1,
          tagSources: {},
          path: "/vault/assets/photos/201/a.jpg",
          fileName: "a.jpg",
          exists: true,
        },
        {
          id: 202,
          activityId: 1,
          tagSources: {},
          path: "/vault/assets/photos/202/b.png",
          fileName: "b.png",
          exists: true,
        },
      ],
      added: 2,
      duplicatesSkipped: 0,
      nonImagesSkipped: 0,
      verifiedOriginals: ["/photos/a.jpg", "/photos/b.png"],
    });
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
    expect(await screen.findByText("Added 2 photos")).toBeTruthy();
    expect(mocks.trashImportOriginals).not.toHaveBeenCalled();
  });

  it("shows structured import toast counts and moves verified originals to Trash only when clicked", async () => {
    mocks.addPhotos.mockResolvedValue({
      photos: [
        {
          id: 301,
          activityId: 1,
          tagSources: {},
          path: "/vault/assets/photos/301/one.jpg",
          fileName: "one.jpg",
          exists: true,
        },
      ],
      added: 12,
      duplicatesSkipped: 5,
      nonImagesSkipped: 2,
      verifiedOriginals: ["/Desktop/one.jpg", "/Desktop/two.jpg"],
    });
    mocks.trashImportOriginals.mockResolvedValue(2);

    render(ActivityPane, { props: { activityId: 1 } });
    await screen.findByRole("button", { name: "Add photos…" });

    // Simulate dropping a folder onto the open activity.
    mocks.dropHandler?.("drop", ["/Desktop/TripFolder"]);

    const toast = await screen.findByRole("status");
    expect(toast.textContent).toContain(
      "Added 12 photos · 5 already in Vault · 2 non-image files skipped",
    );
    expect(mocks.trashImportOriginals).not.toHaveBeenCalled();

    const trashBtn = screen.getByRole("button", {
      name: "Move originals to Trash",
    });
    await fireEvent.click(trashBtn);

    expect(mocks.trashImportOriginals).toHaveBeenCalledWith([
      "/Desktop/one.jpg",
      "/Desktop/two.jpg",
    ]);
    expect(await screen.findByText("Moved 2 originals to Trash")).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Move originals to Trash" }),
    ).toBeNull();
  });

  it("omits the Move originals to Trash button when all dropped photos were already in the Vault", async () => {
    mocks.addPhotos.mockResolvedValue({
      photos: [],
      added: 0,
      duplicatesSkipped: 4,
      nonImagesSkipped: 0,
      verifiedOriginals: [],
    });

    render(ActivityPane, { props: { activityId: 1 } });
    await screen.findByRole("button", { name: "Add photos…" });

    mocks.dropHandler?.("drop", ["/Desktop/already-imported"]);

    const toast = await screen.findByRole("status");
    expect(toast.textContent).toContain("4 already in Vault");
    expect(
      screen.queryByRole("button", { name: "Move originals to Trash" }),
    ).toBeNull();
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

describe("ActivityPane delete activity confirmation", () => {
  it("explains that the activity's photos will be moved safely to Unassigned and deletes on confirmation", async () => {
    mocks.deleteActivity.mockResolvedValue(undefined);
    render(ActivityPane, { props: { activityId: 1 } });

    const deleteBtn = await screen.findByRole("button", { name: "Delete" });
    await fireEvent.click(deleteBtn);

    const dialog = screen.getByRole("dialog", { name: "Delete activity?" });
    expect(dialog.textContent).toContain("Clay sculpting");
    expect(dialog.textContent).toContain("Unassigned");
    expect(dialog.textContent).not.toContain("Photo files on disk are left untouched.");

    await fireEvent.click(
      screen.getByRole("button", { name: "Delete activity" }),
    );

    expect(mocks.deleteActivity).toHaveBeenCalledWith(1);
    expect(mocks.goto).toHaveBeenCalledWith("/activities");
  });
});
