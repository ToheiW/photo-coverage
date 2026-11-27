import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ReferenceGallery, StudentDetail } from "$lib/api";

const mocks = vi.hoisted(() => ({
  getStudentDetail: vi.fn(),
  listStudents: vi.fn(),
  setFaceConsent: vi.fn(),
  addEnrolmentPhoto: vi.fn(),
  removeFaceReference: vi.fn(),
  forgetFaceData: vi.fn(),
  openDialog: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("$app/state", () => ({
  page: { params: { id: "7" } },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: mocks.openDialog,
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: mocks.revealItemInDir,
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      getStudentDetail: mocks.getStudentDetail,
      listStudents: mocks.listStudents,
      setFaceConsent: mocks.setFaceConsent,
      addEnrolmentPhoto: mocks.addEnrolmentPhoto,
      removeFaceReference: mocks.removeFaceReference,
      forgetFaceData: mocks.forgetFaceData,
    },
  };
});

import StudentPage from "./+page.svelte";

function makeGallery(overrides: Partial<ReferenceGallery> = {}): ReferenceGallery {
  return {
    consent: false,
    referenceCount: 0,
    references: [],
    floor: 0.45,
    ...overrides,
  };
}

function makeStudentDetail(
  face: Partial<ReferenceGallery> = {},
): StudentDetail {
  return {
    student: {
      id: 7,
      name: "Maya Lin",
      active: true,
      picturePath: null,
    },
    history: [],
    face: makeGallery(face),
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listStudents.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Student page face-matching notices and errors", () => {
  it("renders a face-matching confirmation as an auto-dismissing status notice", async () => {
    vi.useFakeTimers();
    mocks.getStudentDetail.mockResolvedValue(makeStudentDetail({ consent: false }));
    mocks.setFaceConsent.mockResolvedValue(makeGallery({ consent: true }));

    render(StudentPage);

    const toggle = await screen.findByRole("checkbox");
    await fireEvent.click(toggle);

    const status = await screen.findByRole("status");
    expect(status.textContent).toContain(
      "Face matching is on. Photos will be re-checked as activities open.",
    );
    expect(status.classList.contains("banner-notice")).toBe(true);
    expect(
      screen.getByRole("button", { name: "Dismiss notice" }),
    ).toBeTruthy();

    await vi.advanceTimersByTimeAsync(5000);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("renders consent toggle errors as persistent .banner-error banners that do not auto-dismiss", async () => {
    vi.useFakeTimers();
    mocks.getStudentDetail.mockResolvedValue(makeStudentDetail({ consent: false }));
    mocks.setFaceConsent.mockRejectedValue("Database locked");

    render(StudentPage);

    const toggle = await screen.findByRole("checkbox");
    await fireEvent.click(toggle);

    const errorEl = await screen.findByText("Database locked");
    expect(errorEl.classList.contains("banner-error")).toBe(true);
    expect(screen.queryByRole("status")).toBeNull();

    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Database locked")).toBeTruthy();
  });

  it("renders enrolment face, remove reference, and forget face data errors as persistent .banner-error banners", async () => {
    vi.useFakeTimers();
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({
        consent: true,
        referenceCount: 1,
        references: [
          {
            faceId: 42,
            photoId: null,
            path: "/photos/maya.jpg",
            fileName: "maya.jpg",
            enrolment: true,
            box: { x: 0.2, y: 0.2, w: 0.3, h: 0.3 },
          },
        ],
      }),
    );

    // 1. Enrolment face failure
    mocks.openDialog.mockResolvedValue("/photos/blurry.jpg");
    mocks.addEnrolmentPhoto.mockRejectedValue("No clear face detected");

    render(StudentPage);

    const addBtn = await screen.findByRole("button", {
      name: "Add a clear photo",
    });
    await fireEvent.click(addBtn);

    const enrolmentError = await screen.findByText("No clear face detected");
    expect(enrolmentError.classList.contains("banner-error")).toBe(true);

    // 2. Remove reference failure
    mocks.removeFaceReference.mockRejectedValue("Could not remove reference");
    const removeBtn = screen.getByTitle("Stop using this face as a reference");
    await fireEvent.click(removeBtn);

    const removeError = await screen.findByText("Could not remove reference");
    expect(removeError.classList.contains("banner-error")).toBe(true);

    // 3. Forget face data failure
    mocks.forgetFaceData.mockRejectedValue("Could not forget face data");
    await fireEvent.click(
      screen.getByRole("button", { name: "Forget face data" }),
    );
    const confirmButtons = screen.getAllByRole("button", {
      name: "Forget face data",
    });
    await fireEvent.click(confirmButtons[confirmButtons.length - 1]);

    const forgetError = await screen.findByText("Could not forget face data");
    expect(forgetError.classList.contains("banner-error")).toBe(true);

    // Persists past 5 seconds
    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Could not forget face data")).toBeTruthy();

    // Cleared by a subsequent successful action
    mocks.setFaceConsent.mockResolvedValue(makeGallery({ consent: false }));
    await fireEvent.click(screen.getByRole("checkbox"));
    await waitFor(() => {
      expect(screen.queryByText("Could not forget face data")).toBeNull();
    });
    expect(screen.getByRole("status").textContent).toContain(
      "Face data for this child has been removed.",
    );
  });
});

describe("Student page activity history lightbox", () => {
  it("opens the lightbox stepping through the clicked activity's photos for the student", async () => {
    const detail = makeStudentDetail();
    detail.history = [
      {
        activityId: 10,
        activityName: "Clay Workshop",
        date: "2026-03-10",
        photoCount: 2,
        rosterCount: 10,
        photographedCount: 8,
        missingStudents: [],
        photos: [
          {
            id: 201,
            activityId: 10,
            tagSources: { 7: "manual" },
            path: "/photos/clay-1.jpg",
            fileName: "clay-1.jpg",
            exists: true,
          },
          {
            id: 202,
            activityId: 10,
            tagSources: { 7: "manual" },
            path: "/photos/clay-2.jpg",
            fileName: "clay-2.jpg",
            exists: true,
          },
        ],
      },
      {
        activityId: 11,
        activityName: "Garden Walk",
        date: "2026-03-14",
        photoCount: 1,
        rosterCount: 10,
        photographedCount: 9,
        missingStudents: [],
        photos: [
          {
            id: 301,
            activityId: 11,
            tagSources: { 7: "manual" },
            path: "/photos/garden-1.jpg",
            fileName: "garden-1.jpg",
            exists: true,
          },
        ],
      },
    ];
    mocks.getStudentDetail.mockResolvedValue(detail);

    render(StudentPage);

    const secondClayThumb = await screen.findByRole("button", {
      name: "clay-2.jpg",
    });
    await fireEvent.click(secondClayThumb);

    expect(
      screen.getByRole("dialog", { name: "Photo viewer: clay-2.jpg" }),
    ).toBeTruthy();
    expect(screen.getByText("2 of 2")).toBeTruthy();
    expect(mocks.revealItemInDir).not.toHaveBeenCalled();

    // Stepping backward stays within Clay Workshop's photos
    await fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(screen.getByText("clay-1.jpg")).toBeTruthy();
    expect(screen.getByText("1 of 2")).toBeTruthy();

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows a read-only tagged-students summary in the lightbox footer", async () => {
    const detail = makeStudentDetail();
    detail.history = [
      {
        activityId: 10,
        activityName: "Clay Workshop",
        date: "2026-03-10",
        photoCount: 1,
        rosterCount: 10,
        photographedCount: 8,
        missingStudents: [],
        photos: [
          {
            id: 201,
            activityId: 10,
            tagSources: { 7: "manual", 9: "face" },
            path: "/photos/clay-1.jpg",
            fileName: "clay-1.jpg",
            exists: true,
          },
        ],
      },
    ];
    mocks.getStudentDetail.mockResolvedValue(detail);
    mocks.listStudents.mockResolvedValue([
      detail.student,
      { id: 9, name: "Noah Park", active: true, picturePath: null },
      { id: 12, name: "Liam Chen", active: true, picturePath: null },
    ]);

    render(StudentPage);

    await fireEvent.click(
      await screen.findByRole("button", { name: "clay-1.jpg" }),
    );

    const dialog = screen.getByRole("dialog", {
      name: "Photo viewer: clay-1.jpg",
    });
    expect(dialog.textContent).toContain("Tagged:");
    expect(dialog.textContent).toContain("Maya Lin, Noah Park");
    expect(dialog.textContent).not.toContain("Liam Chen");
  });
});
