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
  it("toggles Report selection on thumbnail click with aria-pressed, and opens lightbox via zoom icon or I key (not Space)", async () => {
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

    // Collapsed row shows "No selections" gap badge (RP-5) and Done is disabled (RP-4)
    expect(screen.getByText("No selections")).toBeTruthy();
    const doneCheckbox = screen.getByRole("checkbox", { name: /done/i }) as HTMLInputElement;
    expect(doneCheckbox.disabled).toBe(true);

    // Expand student row
    const toggleBtn = screen.getByRole("button", { name: /ada lovelace/i });
    expect(toggleBtn.getAttribute("aria-controls")).toBe("report-row-body-1");
    await fireEvent.click(toggleBtn);
    const thumb1 = await screen.findByTitle("img1.jpg");
    expect(thumb1.getAttribute("aria-pressed")).toBe("false");

    // Sort by is hidden when only 1 activity exists (RP-20)
    expect(screen.queryByLabelText(/sort by/i)).toBeNull();

    // Clicking thumbnail directly toggles Report selection
    await fireEvent.click(thumb1);
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 101);
    expect(screen.queryByRole("dialog", { name: /photo viewer/i })).toBeNull();

    // Pressing Space on a focused thumbnail does NOT hijack Space to open lightbox (RP-6)
    thumb1.focus();
    await fireEvent.keyDown(thumb1, { key: " " });
    expect(screen.queryByRole("dialog", { name: /photo viewer/i })).toBeNull();

    // Clicking zoom button opens lightbox with student/activity subtitle (RP-2)
    selectReportPhotoMock.mockClear();
    const zoomBtn = screen.getByRole("button", { name: /inspect img2\.jpg/i });
    await fireEvent.click(zoomBtn);
    expect(selectReportPhotoMock).not.toHaveBeenCalled();

    const lightbox = screen.getByRole("dialog", { name: /photo viewer: img2\.jpg/i });
    expect(
      within(lightbox).getByText(/Ada Lovelace · Watercolour Landscapes \(1 selected\)/),
    ).toBeTruthy();

    const selectBtn = within(lightbox).getByRole("button", { name: /^select$/i });
    await fireEvent.click(selectBtn);
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 102);

    // Lightbox reflects updated selection state
    await within(lightbox).findByRole("button", { name: /selected ✓/i });

    // Close lightbox with Escape
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: /photo viewer/i })).toBeNull();

    // Pressing I on a focused thumbnail opens the lightbox at that photo (RP-6)
    thumb1.focus();
    await fireEvent.keyDown(thumb1, { key: "i" });
    const lightboxFromI = screen.getByRole("dialog", {
      name: /photo viewer: img1\.jpg/i,
    });
    expect(
      within(lightboxFromI).getByRole("button", { name: /selected ✓/i }),
    ).toBeTruthy();

    // Pressing Space inside the lightbox toggles selection (unselects img1.jpg)
    await fireEvent.keyDown(window, { key: " " });
    expect(unselectReportPhotoMock).toHaveBeenCalledWith(1, 101);
  });

  it("surfaces selection refusal errors inside PhotoLightbox and inline on the activity (RP-2, RP-3)", async () => {
    listReportPhotosMock.mockResolvedValue([
      {
        activityId: 20,
        name: "Clay Pottery",
        date: "2026-03-12",
        categoryId: 3,
        categoryName: "Art",
        photos: [makePhoto(201, "clay1.jpg", { selected: false })],
      },
    ]);
    selectReportPhotoMock.mockRejectedValue(
      new Error('You already have Art, "Watercolour Landscapes". Reports need two different categories.'),
    );

    render(ReportRow, {
      student: makeStudent({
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
      semesterId: 1,
      activityUseCounts: new Map(),
      activitySort: "least-used",
      onchanged: vi.fn().mockResolvedValue(undefined),
    });

    // Collapsed 1-activity row shows "Needs 1 more activity" (RP-5)
    expect(screen.getByText("Needs 1 more activity")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await screen.findByTitle("clay1.jpg");

    // Ineligible category badge is shown proactively (RP-3)
    expect(screen.getByText("Category used by “Watercolour Landscapes”")).toBeTruthy();

    // Open lightbox and attempt to select -> error renders inside lightbox (RP-2)
    await fireEvent.click(screen.getByRole("button", { name: /inspect clay1\.jpg/i }));
    const lightbox = screen.getByRole("dialog", { name: /photo viewer: clay1\.jpg/i });
    await fireEvent.click(within(lightbox).getByRole("button", { name: /^select$/i }));

    const alert = await within(lightbox).findByRole("alert");
    expect(alert.textContent).toContain("Reports need two different categories.");
  });

  it("shows dynamic ordinal confirmation copy for 4th and 5th photos (RP-14)", async () => {
    let photos = [
      makePhoto(101, "img1.jpg", { selected: true }),
      makePhoto(102, "img2.jpg", { selected: true }),
      makePhoto(103, "img3.jpg", { selected: true }),
      makePhoto(104, "img4.jpg", { selected: false }),
      makePhoto(105, "img5.jpg", { selected: false }),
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
    expect(confirmDialog.textContent).toContain("Add photo #4?");
    expect(confirmDialog.textContent).toContain("not Ready");

    // Escape closes only the confirmation modal, keeping the lightbox open
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(
      screen.queryByRole("dialog", { name: /more than three photos/i }),
    ).toBeNull();
    expect(
      screen.getByRole("dialog", { name: /photo viewer: img4\.jpg/i }),
    ).toBeTruthy();

    // Trigger again and confirm adding photo #4
    await fireEvent.click(
      within(lightbox).getByRole("button", { name: /^select$/i }),
    );
    const confirmAgain = screen.getByRole("dialog", {
      name: /more than three photos/i,
    });
    await fireEvent.click(
      within(confirmAgain).getByRole("button", { name: /add photo #4/i }),
    );
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 104, true);
    await within(lightbox).findByRole("button", { name: /selected ✓/i });

    // Close lightbox and select 5th photo -> shows "Add photo #5?"
    await fireEvent.keyDown(window, { key: "Escape" });
    await fireEvent.click(screen.getByTitle("img5.jpg"));
    const fifthDialog = screen.getByRole("dialog", {
      name: /more than three photos/i,
    });
    const fifthText = fifthDialog.textContent?.replace(/\s+/g, " ") ?? "";
    expect(fifthText).toContain("already has 4 selected photos");
    expect(fifthText).toContain("Add photo #5?");
    await fireEvent.click(
      within(fifthDialog).getByRole("button", { name: /add photo #5/i }),
    );
    expect(selectReportPhotoMock).toHaveBeenCalledWith(1, 105, true);
  });

  it("guards marking Done on non-Ready reports with confirmation, and disables missing-file selection (RP-4, RP-6, RP-20)", async () => {
    listReportPhotosMock.mockResolvedValue([
      {
        activityId: 10,
        name: "Watercolour Landscapes",
        date: "2026-03-10",
        categoryId: 3,
        categoryName: "Art",
        photos: [
          makePhoto(101, "missing.jpg", { exists: false, selected: false }),
          makePhoto(102, "untagged.jpg", { tagged: false, selected: false }),
        ],
      },
      {
        activityId: 11,
        name: "Reading Circle",
        date: "2026-03-11",
        categoryId: 1,
        categoryName: "English",
        photos: [makePhoto(103, "read1.jpg")],
      },
    ]);

    const onchanged = vi.fn().mockResolvedValue(undefined);
    render(ReportRow, {
      student: makeStudent({
        ready: false,
        activities: [
          {
            activityId: 10,
            name: "Watercolour Landscapes",
            categoryId: 3,
            categoryName: "Art",
            photoCount: 1,
          },
        ],
      }),
      semesterId: 1,
      activityUseCounts: new Map([[10, 2]]),
      activitySort: "least-used",
      onchanged,
    });

    // Ticking Done on a non-Ready student with 1 activity opens confirmation modal
    const doneCheckbox = screen.getByRole("checkbox", { name: /done/i }) as HTMLInputElement;
    expect(doneCheckbox.disabled).toBe(false);
    await fireEvent.click(doneCheckbox);
    expect(setReportDoneMock).not.toHaveBeenCalled();

    const confirmDialog = screen.getByRole("dialog", { name: /mark report as done/i });
    await fireEvent.click(
      within(confirmDialog).getByRole("button", { name: /mark done anyway/i }),
    );
    expect(setReportDoneMock).toHaveBeenCalledWith(1, 1, true);
    expect(onchanged).toHaveBeenCalledTimes(1);

    // Expand to check Sort by, untagged toggle, and missing-file tile
    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await screen.findByTitle("missing.jpg");

    expect(screen.getByLabelText(/sort by/i)).toBeTruthy();
    expect(screen.getByText("Used by 2 students")).toBeTruthy();

    const missingBtn = screen.getByRole("button", {
      name: /missing\.jpg — file missing from vault/i,
    }) as HTMLButtonElement;
    expect(missingBtn.disabled).toBe(true);

    const untaggedToggle = screen.getByRole("button", { name: /show 1 untagged/i });
    expect(untaggedToggle.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(untaggedToggle);
    expect(untaggedToggle.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByRole("button", { name: /hide untagged/i })).toBeTruthy();
  });

  it("resets expanded state when semesterId prop changes (RP-1)", async () => {
    listReportPhotosMock.mockResolvedValue([
      {
        activityId: 10,
        name: "Spring Painting",
        date: "2026-03-10",
        categoryId: 3,
        categoryName: "Art",
        photos: [makePhoto(101, "spring.jpg")],
      },
    ]);

    const { rerender } = render(ReportRow, {
      student: makeStudent(),
      semesterId: 1,
      activityUseCounts: new Map(),
      activitySort: "least-used",
      onchanged: vi.fn().mockResolvedValue(undefined),
    });

    await fireEvent.click(screen.getByRole("button", { name: /ada lovelace/i }));
    await screen.findByTitle("spring.jpg");

    await rerender({
      student: makeStudent(),
      semesterId: 2,
      activityUseCounts: new Map(),
      activitySort: "least-used",
      onchanged: vi.fn().mockResolvedValue(undefined),
    });

    expect(screen.queryByTitle("spring.jpg")).toBeNull();
    expect(
      screen.getByRole("button", { name: /ada lovelace/i }).getAttribute("aria-expanded"),
    ).toBe("false");
  });
});
