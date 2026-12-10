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
  pageParams: { id: "7" },
  getStudentDetail: vi.fn(),
  listStudents: vi.fn(),
  listActivities: vi.fn(),
  setFaceConsent: vi.fn(),
  addEnrolmentPhoto: vi.fn(),
  removeFaceReference: vi.fn(),
  forgetFaceData: vi.fn(),
  openDialog: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("$app/state", () => ({
  page: {
    get params() {
      return mocks.pageParams;
    },
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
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
      getStudentDetail: mocks.getStudentDetail,
      listStudents: mocks.listStudents,
      listActivities: mocks.listActivities,
      setFaceConsent: mocks.setFaceConsent,
      addEnrolmentPhoto: mocks.addEnrolmentPhoto,
      removeFaceReference: mocks.removeFaceReference,
      forgetFaceData: mocks.forgetFaceData,
    },
  };
});

import StudentPage from "./+page.svelte";

function makeGallery(
  overrides: Partial<ReferenceGallery> = {},
): ReferenceGallery {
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
  mocks.pageParams = { id: "7" };
  mocks.listStudents.mockResolvedValue([]);
  mocks.listActivities.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("Student page face-matching consent, confirmation, and notices", () => {
  it("renders a face-matching confirmation as an auto-dismissing status notice", async () => {
    vi.useFakeTimers();
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({ consent: false }),
    );
    mocks.setFaceConsent.mockResolvedValue(makeGallery({ consent: true }));

    render(StudentPage);

    const toggle = await screen.findByRole("switch", {
      name: "Face matching",
    });
    expect(toggle.getAttribute("aria-checked")).toBe("false");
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

  it("requires confirmation via Forget face data modal when turning Face matching off", async () => {
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({
        consent: true,
        referenceCount: 2,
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
    mocks.forgetFaceData.mockResolvedValue(makeGallery({ consent: false }));

    render(StudentPage);

    const toggle = await screen.findByRole("switch", {
      name: "Face matching",
    });
    expect(toggle.getAttribute("aria-checked")).toBe("true");

    await fireEvent.click(toggle);

    // Must NOT call setFaceConsent(7, false) or forgetFaceData immediately
    expect(mocks.setFaceConsent).not.toHaveBeenCalled();
    expect(mocks.forgetFaceData).not.toHaveBeenCalled();

    // Confirmation modal opens with accurate ADR-0007 / Glossary copy
    const dialog = screen.getByRole("dialog", { name: "Forget face data?" });
    expect(dialog.textContent).toContain("was a face tag");
    expect(dialog.textContent).toContain("managed Enrolment faces");
    expect(dialog.textContent).not.toContain("face vectors");

    await fireEvent.click(
      screen.getByRole("button", { name: "Forget face data" }),
    );

    await waitFor(() => {
      expect(mocks.forgetFaceData).toHaveBeenCalledWith(7);
    });
    expect(screen.getByRole("status").textContent).toContain(
      "Face data for Maya Lin has been removed.",
    );
  });

  it("renders consent toggle errors as persistent .banner-error banners that do not auto-dismiss", async () => {
    vi.useFakeTimers();
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({ consent: false }),
    );
    mocks.setFaceConsent.mockRejectedValue("Database locked");

    render(StudentPage);

    const toggle = await screen.findByRole("switch", {
      name: "Face matching",
    });
    await fireEvent.click(toggle);

    const errorEl = await screen.findByText("Database locked");
    expect(errorEl.classList.contains("banner-error")).toBe(true);
    expect(screen.queryByRole("status")).toBeNull();

    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Database locked")).toBeTruthy();
  });

  it("confirms reference removal, shows busy state on enrolment, and handles errors persistently", async () => {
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

    render(StudentPage);

    // Configured face matching collapses by default; expand via Manage
    const manageBtn = await screen.findByRole("button", { name: "Manage" });
    expect(screen.getByText("1 of 20 references")).toBeTruthy();
    await fireEvent.click(manageBtn);

    // 1. Enrolment face failure
    mocks.openDialog.mockResolvedValue("/photos/blurry.jpg");
    mocks.addEnrolmentPhoto.mockRejectedValue("No clear face detected");

    const addBtn = screen.getByRole("button", { name: "Add enrolment face" });
    await fireEvent.click(addBtn);

    const enrolmentError = await screen.findByText("No clear face detected");
    expect(enrolmentError.classList.contains("banner-error")).toBe(true);

    // 2. Remove reference requires confirmation before calling API
    mocks.removeFaceReference.mockRejectedValue("Could not remove reference");
    const removeBtn = screen.getByRole("button", {
      name: "Remove enrolment face maya.jpg",
    });
    await fireEvent.click(removeBtn);
    expect(mocks.removeFaceReference).not.toHaveBeenCalled();

    const removeDialog = screen.getByRole("dialog", {
      name: "Remove enrolment face?",
    });
    expect(removeDialog.textContent).toContain("Vault");
    await fireEvent.click(screen.getByRole("button", { name: "Remove" }));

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

    // Cleared by a subsequent successful forget
    mocks.forgetFaceData.mockResolvedValue(makeGallery({ consent: false }));
    await fireEvent.click(
      screen.getByRole("switch", { name: "Face matching" }),
    );
    const confirmAgain = screen.getAllByRole("button", {
      name: "Forget face data",
    });
    await fireEvent.click(confirmAgain[confirmAgain.length - 1]);
    await waitFor(() => {
      expect(screen.queryByText("Could not forget face data")).toBeNull();
    });
    expect(screen.getByRole("status").textContent).toContain(
      "Face data for Maya Lin has been removed.",
    );
  });

  it("opens Reference gallery face in PhotoLightbox and falls back cleanly on image error", async () => {
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({
        consent: true,
        referenceCount: 1,
        references: [
          {
            faceId: 42,
            photoId: 99,
            path: "/photos/group.jpg",
            fileName: "group.jpg",
            enrolment: false,
            box: { x: 0.4, y: 0.2, w: 0.15, h: 0.2 },
          },
        ],
      }),
    );

    render(StudentPage);

    await fireEvent.click(await screen.findByRole("button", { name: "Manage" }));

    const inspectBtn = screen.getByRole("button", {
      name: "Inspect reference face group.jpg",
    });
    const img = inspectBtn.querySelector("img");
    expect(img).toBeTruthy();
    expect(img?.getAttribute("style")).toContain("object-position:");

    await fireEvent.click(inspectBtn);
    expect(
      screen.getByRole("dialog", { name: "Photo viewer: group.jpg" }),
    ).toBeTruthy();
    await fireEvent.keyDown(window, { key: "Escape" });

    // Image load failure switches tile to accessible Missing fallback
    if (img) await fireEvent.error(img);
    expect(screen.getByText("Missing")).toBeTruthy();
  });

  it("keeps the StatusNotice live region mounted and handles file-picker errors", async () => {
    mocks.getStudentDetail.mockResolvedValue(
      makeStudentDetail({ consent: true, referenceCount: 0, references: [] }),
    );
    mocks.openDialog.mockRejectedValue("Dialog cancelled unexpectedly");

    render(StudentPage);

    const addBtn = await screen.findByRole("button", {
      name: "Add enrolment face",
    });
    expect(document.querySelector('[aria-live="polite"]')).toBeTruthy();

    await fireEvent.click(addBtn);
    const err = await screen.findByText("Dialog cancelled unexpectedly");
    expect(err.classList.contains("banner-error")).toBe(true);
  });
});

describe("Student page keyboard shortcuts", () => {
  it("opens Edit on E only when no other dialog is open", async () => {
    mocks.getStudentDetail.mockResolvedValue(makeStudentDetail());
    render(StudentPage);

    await screen.findByRole("heading", { name: "Maya Lin" });

    // Simulate an external dialog (e.g., KeyboardShortcutsModal or SemesterMenu)
    const externalDialog = document.createElement("div");
    externalDialog.setAttribute("role", "dialog");
    document.body.appendChild(externalDialog);
    try {
      await fireEvent.keyDown(window, { key: "e" });
      expect(screen.queryByRole("dialog", { name: "Edit student" })).toBeNull();
    } finally {
      externalDialog.remove();
    }

    // With no dialog open, E opens Edit student
    await fireEvent.keyDown(window, { key: "e" });
    expect(screen.getByRole("dialog", { name: "Edit student" })).toBeTruthy();
  });
});

describe("Student page coverage history, navigation, and error states", () => {
  it("shows warn styling and accurate copy for 0 photos vs manually counted activities", async () => {
    const detail = makeStudentDetail();
    detail.history = [
      {
        activityId: 10,
        activityName: "Bridges",
        date: "2026-03-10",
        photoCount: 0,
        rosterCount: 10,
        photographedCount: 8,
        missingStudents: ["Maya Lin", "Noah Park"],
        photos: [],
      },
      {
        activityId: 11,
        activityName: "Clay Workshop",
        date: "2026-03-14",
        photoCount: 3,
        rosterCount: 10,
        photographedCount: 10,
        missingStudents: [],
        photos: [],
      },
    ];
    mocks.getStudentDetail.mockResolvedValue(detail);
    mocks.listActivities.mockResolvedValue([
      {
        id: 10,
        name: "Bridges",
        description: null,
        picturePath: null,
        date: "2026-03-10",
        semesterId: 1,
        semesterName: "Spring 2026",
        categoryId: 2,
        categoryName: "IB",
        rosterCount: 10,
        photographedCount: 8,
        missingStudents: ["Maya Lin", "Noah Park"],
      },
    ]);

    render(StudentPage);

    expect(
      await screen.findByRole("heading", { name: "Activity history" }),
    ).toBeTruthy();

    const notPhotographedBadge = screen.getByText("Not photographed");
    expect(notPhotographedBadge.classList.contains("missing")).toBe(true);
    expect(screen.getByText("Not photographed yet.")).toBeTruthy();
    expect(
      screen.getByText(
        "Counted manually (3 photos), with no photo files tagged to this student.",
      ),
    ).toBeTruthy();

    // Category and Semester chips from listActivities
    expect(screen.getByText("IB")).toBeTruthy();
    expect(screen.getByText("Spring 2026")).toBeTruthy();

    // Only missing filter narrows list to Bridges
    const onlyMissingBtn = screen.getByRole("button", {
      name: "Only missing (1)",
    });
    await fireEvent.click(onlyMissingBtn);
    expect(screen.getByText("Bridges")).toBeTruthy();
    expect(screen.queryByText("Clay Workshop")).toBeNull();
  });

  it("renders Previous/Next student links and Semester report link", async () => {
    const detail = makeStudentDetail();
    mocks.getStudentDetail.mockResolvedValue(detail);
    mocks.listStudents.mockResolvedValue([
      { id: 5, name: "Ava Patel", active: true, picturePath: null },
      detail.student,
      { id: 9, name: "Noah Park", active: true, picturePath: null },
    ]);

    render(StudentPage);

    const prevLink = await screen.findByRole("link", {
      name: "Previous student: Ava Patel",
    });
    expect(prevLink.getAttribute("href")).toBe("/students/5");

    const nextLink = screen.getByRole("link", {
      name: "Next student: Noah Park",
    });
    expect(nextLink.getAttribute("href")).toBe("/students/9");

    const reportLink = screen.getByRole("link", { name: "Semester report" });
    expect(reportLink.getAttribute("href")).toBe("/reports");
  });

  it("guards invalid non-numeric route ids and supports Retry on load failure", async () => {
    mocks.pageParams = { id: "abc" };
    render(StudentPage);

    const invalidAlert = await screen.findByRole("alert");
    expect(invalidAlert.textContent).toContain(
      "That student link is not valid.",
    );
    expect(mocks.getStudentDetail).not.toHaveBeenCalled();

    cleanup();

    mocks.pageParams = { id: "7" };
    mocks.getStudentDetail
      .mockRejectedValueOnce("Could not reach database")
      .mockResolvedValueOnce(makeStudentDetail());

    render(StudentPage);

    const loadAlert = await screen.findByRole("alert");
    expect(loadAlert.textContent).toContain("Could not reach database");

    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(
      await screen.findByRole("heading", { name: "Maya Lin" }),
    ).toBeTruthy();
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
      name: "Open clay-2.jpg from Clay Workshop",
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

  it("shows a read-only tagged-students summary in the lightbox footer and omits it when listStudents fails", async () => {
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
      await screen.findByRole("button", {
        name: "Open clay-1.jpg from Clay Workshop",
      }),
    );

    const dialog = screen.getByRole("dialog", {
      name: "Photo viewer: clay-1.jpg",
    });
    expect(dialog.textContent).toContain("Tagged:");
    expect(dialog.textContent).toContain("Maya Lin, Noah Park");
    expect(dialog.textContent).not.toContain("Liam Chen");

    cleanup();

    // When listStudents fails, omit incomplete Tagged: summary rather than showing only Maya
    mocks.listStudents.mockRejectedValue("Temporary error");
    render(StudentPage);

    await fireEvent.click(
      await screen.findByRole("button", {
        name: "Open clay-1.jpg from Clay Workshop",
      }),
    );

    const fallbackDialog = screen.getByRole("dialog", {
      name: "Photo viewer: clay-1.jpg",
    });
    expect(fallbackDialog.textContent).not.toContain("Tagged:");
  });
});
