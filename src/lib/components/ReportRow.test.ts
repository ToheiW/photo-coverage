import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type {
  ReportActivityPhotos,
  ReportPhoto,
  ReportStudent,
} from "$lib/api";

const listReportPhotosMock = vi.fn<
  (studentId: number, semesterId: number) => Promise<ReportActivityPhotos[]>
>();
const selectReportPhotoMock = vi.fn<
  (studentId: number, photoId: number, allowMoreThanThree?: boolean) => Promise<void>
>();
const unselectReportPhotoMock = vi.fn<
  (studentId: number, photoId: number) => Promise<void>
>();
const setReportDoneMock = vi.fn<
  (studentId: number, semesterId: number, done: boolean) => Promise<void>
>();

vi.mock("$lib/api", () => ({
  api: {
    listReportPhotos: (...args: [number, number]) => listReportPhotosMock(...args),
    selectReportPhoto: (...args: [number, number, boolean?]) =>
      selectReportPhotoMock(...args),
    unselectReportPhoto: (...args: [number, number]) =>
      unselectReportPhotoMock(...args),
    setReportDone: (...args: [number, number, boolean]) =>
      setReportDoneMock(...args),
    copyPhotoToClipboard: vi.fn().mockResolvedValue(undefined),
  },
  mediaUrl: (path: string) => `preview://localhost/?p=${encodeURIComponent(path)}`,
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: vi.fn().mockResolvedValue(undefined),
}));

import ReportRow from "./ReportRow.svelte";

function makePhoto(
  id: number,
  fileName: string,
  overrides: Partial<ReportPhoto> = {},
): ReportPhoto {
  return {
    id,
    path: `/photos/${fileName}`,
    fileName,
    exists: true,
    tagged: true,
    selected: false,
    ...overrides,
  };
}

function makeStudent(overrides: Partial<ReportStudent> = {}): ReportStudent {
  return {
    studentId: 1,
    name: "Ada Lovelace",
    picturePath: null,
    done: false,
    ready: false,
    activities: [],
    warnings: [],
    ...overrides,
  };
}

beforeEach(() => {
  listReportPhotosMock.mockReset();
  selectReportPhotoMock.mockReset().mockResolvedValue(undefined);
  unselectReportPhotoMock.mockReset().mockResolvedValue(undefined);
  setReportDoneMock.mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("ReportRow", () => {
  it("toggles Report selection on thumbnail click, and opens the lightbox via zoom icon or Space where selection toggling works", async () => {
    let photos = [
      makePhoto(101, "img1.jpg", { selected: false }),
      makePhoto(102, "img2.jpg", { selected: false }),
    ];

    listReportPhotosMock.mockImplementation(async () => [
      {
        activityId: 10,
        name: "Watercolour Landscapes",
        date: "2026-03-10",
        categoryId: 3,
        categoryName: "Art",
        photos: photos.map((p) => ({ ...p })),
      },
    ]);
    selectReportPhotoMock.mockImplementation(async (_studentId, photoId) => {
      photos = photos.map((p) =>
        p.id === photoId ? { ...p, selected: true } : p,
      );
    });
    unselectReportPhotoMock.mockImplementation(async (_studentId, photoId) => {
      photos = photos.map((p) =>
        p.id === photoId ? { ...p, selected: false } : p,
      );
    });

    const onchanged = vi.fn().mockResolvedValue(undefined);
    render(ReportRow, {
      student: makeStudent(),
      semesterId: 1,
      activityUseCounts: new Map(),
      activitySort: "least-used",
      onchanged,
    });

    // Expand student row
    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    const thumb1 = await screen.findByTitle("img1.jpg");

    // Clicking thumbnail directly toggles Report selection
    await fireEvent.click(thumb1);
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 101);
    expect(screen.queryByRole("dialog", { name: /photo viewer/i })).toBeNull();

    // Clicking hover/focus-within zoom button opens lightbox without toggling selection
    selectReportPhotoMock.mockClear();
    const zoomBtn = screen.getByRole("button", { name: /inspect img2\.jpg/i });
    await fireEvent.click(zoomBtn);
    expect(selectReportPhotoMock).not.toHaveBeenCalled();

    const lightbox = screen.getByRole("dialog", { name: /photo viewer: img2\.jpg/i });
    const selectBtn = within(lightbox).getByRole("button", { name: /^select$/i });
    await fireEvent.click(selectBtn);
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 102);

    // Lightbox reflects updated selection state
    await within(lightbox).findByRole("button", { name: /selected ✓/i });

    // Close lightbox with Escape
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: /photo viewer/i })).toBeNull();

    // Pressing Space on a focused thumbnail opens the lightbox at that photo
    thumb1.focus();
    await fireEvent.keyDown(thumb1, { key: " " });
    const lightboxFromSpace = screen.getByRole("dialog", {
      name: /photo viewer: img1\.jpg/i,
    });
    expect(
      within(lightboxFromSpace).getByRole("button", { name: /selected ✓/i }),
    ).toBeTruthy();

    // Pressing Space inside the lightbox toggles selection (unselects img1.jpg)
    await fireEvent.keyDown(window, { key: " " });
    expect(unselectReportPhotoMock).toHaveBeenCalledWith(1, 101);
  });

  it("triggers the fourth-photo confirmation modal when selecting a 4th photo inside the lightbox", async () => {
    let photos = [
      makePhoto(101, "img1.jpg", { selected: true }),
      makePhoto(102, "img2.jpg", { selected: true }),
      makePhoto(103, "img3.jpg", { selected: true }),
      makePhoto(104, "img4.jpg", { selected: false }),
    ];

    listReportPhotosMock.mockImplementation(async () => [
      {
        activityId: 10,
        name: "Watercolour Landscapes",
        date: "2026-03-10",
        categoryId: 3,
        categoryName: "Art",
        photos: photos.map((p) => ({ ...p })),
      },
    ]);
    selectReportPhotoMock.mockImplementation(
      async (_studentId, photoId, allowMoreThanThree) => {
        if (!allowMoreThanThree) throw new Error("MORE_THAN_THREE");
        photos = photos.map((p) =>
          p.id === photoId ? { ...p, selected: true } : p,
        );
      },
    );

    render(ReportRow, {
      student: makeStudent(),
      semesterId: 1,
      activityUseCounts: new Map(),
      activitySort: "least-used",
      onchanged: vi.fn().mockResolvedValue(undefined),
    });

    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await screen.findByTitle("img4.jpg");

    // Open lightbox on the 4th (unselected) photo
    await fireEvent.click(
      screen.getByRole("button", { name: /inspect img4\.jpg/i }),
    );
    const lightbox = screen.getByRole("dialog", {
      name: /photo viewer: img4\.jpg/i,
    });

    // Clicking Select triggers the 4th-photo confirmation modal
    await fireEvent.click(
      within(lightbox).getByRole("button", { name: /^select$/i }),
    );
    expect(selectReportPhotoMock).not.toHaveBeenCalled();

    const confirmDialog = screen.getByRole("dialog", {
      name: /more than three photos/i,
    });
    const dialogs = screen.getAllByRole("dialog");
    expect(dialogs[dialogs.length - 1]).toBe(confirmDialog);

    // Escape closes only the confirmation modal, keeping the lightbox open
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(
      screen.queryByRole("dialog", { name: /more than three photos/i }),
    ).toBeNull();
    expect(
      screen.getByRole("dialog", { name: /photo viewer: img4\.jpg/i }),
    ).toBeTruthy();

    // Trigger again and confirm adding the fourth photo
    await fireEvent.click(
      within(lightbox).getByRole("button", { name: /^select$/i }),
    );
    const confirmAgain = screen.getByRole("dialog", {
      name: /more than three photos/i,
    });
    await fireEvent.click(
      within(confirmAgain).getByRole("button", { name: /add the fourth/i }),
    );

    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 104, true);
    await within(lightbox).findByRole("button", { name: /selected ✓/i });
  });
});
