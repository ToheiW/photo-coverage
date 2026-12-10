import {
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FaceSuggestion, Photo, RosterEntry } from "$lib/api";

const mocks = vi.hoisted(() => ({
  revealItemInDir: vi.fn(),
  copyPhotoToClipboard: vi.fn(),
  setPhotoTags: vi.fn(),
  listActivities: vi.fn(),
  movePhotosToActivity: vi.fn(),
  movePhotosToUnassigned: vi.fn(),
  trashPhoto: vi.fn(),
  trashPhotos: vi.fn(),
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
      copyPhotoToClipboard: mocks.copyPhotoToClipboard,
      setPhotoTags: mocks.setPhotoTags,
      listActivities: mocks.listActivities,
      movePhotosToActivity: mocks.movePhotosToActivity,
      movePhotosToUnassigned: mocks.movePhotosToUnassigned,
      trashPhoto: mocks.trashPhoto,
      trashPhotos: mocks.trashPhotos,
    },
  };
});

import PhotoPile from "./PhotoPile.svelte";

const roster: RosterEntry[] = [
  {
    studentId: 1,
    name: "Maya Lin",
    picturePath: null,
    active: true,
    photoCount: 1,
    faceTagCount: 0,
  },
  {
    studentId: 2,
    name: "Noah Patel",
    picturePath: null,
    active: true,
    photoCount: 1,
    faceTagCount: 0,
  },
];

const photos: Photo[] = [
  {
    id: 101,
    activityId: 5,
    tagSources: { 1: "manual" },
    path: "/photos/first.jpg",
    fileName: "first.jpg",
    exists: true,
  },
  {
    id: 102,
    activityId: 5,
    tagSources: { 1: "manual", 2: "face chip" },
    path: "/photos/second.jpg",
    fileName: "second.jpg",
    exists: true,
  },
];

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  cleanup();
});

describe("PhotoPile lightbox integration", () => {
  it("opens the lightbox at the clicked thumbnail with a read-only tag summary, while the hover Reveal chip still opens Finder directly", async () => {
    mocks.revealItemInDir.mockResolvedValue(undefined);
    render(PhotoPile, {
      photos,
      roster,
      onchanged: vi.fn(),
    });

    // Clicking the hover Reveal chip opens Finder directly without opening the lightbox
    const revealButtons = screen.getAllByRole("button", { name: "Reveal" });
    await fireEvent.click(revealButtons[0]);
    expect(mocks.revealItemInDir).toHaveBeenCalledWith("/photos/first.jpg");
    expect(screen.queryByRole("dialog")).toBeNull();

    // Clicking the second photo thumbnail opens the lightbox at 2 of 2 with tagged students
    const secondThumb = screen.getByRole("button", { name: "second.jpg" });
    await fireEvent.click(secondThumb);

    const dialog = screen.getByRole("dialog", { name: "Photo viewer: second.jpg" });
    expect(dialog).toBeTruthy();
    expect(screen.getByText("2 of 2")).toBeTruthy();
    expect(screen.getByText("Tagged:")).toBeTruthy();
    expect(dialog.textContent).toContain("Maya Lin, Noah Patel");

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("PhotoPile filters and Queue tray coordination", () => {
  it("shows All and Untagged with live counts, hides contextual pills when zero, filters the pile, and scopes lightbox stepping to visible photos", async () => {
    const pile: Photo[] = [
      {
        id: 101,
        activityId: 5,
        tagSources: { 1: "manual" },
        path: "/photos/tagged.jpg",
        fileName: "tagged.jpg",
        exists: true,
      },
      {
        id: 102,
        activityId: 5,
        tagSources: {},
        path: "/photos/untagged.jpg",
        fileName: "untagged.jpg",
        exists: true,
      },
    ];

    render(PhotoPile, {
      photos: pile,
      roster,
      suggestions: [],
      onchanged: vi.fn(),
    });

    expect(screen.getByRole("button", { name: "All (2)" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Untagged (1)" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Has suggestions/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /Missing files/ })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: "Untagged (1)" }));

    expect(screen.queryByRole("button", { name: "tagged.jpg" })).toBeNull();
    const untaggedThumb = screen.getByRole("button", { name: "untagged.jpg" });
    await fireEvent.click(untaggedThumb);

    expect(
      screen.getByRole("dialog", { name: "Photo viewer: untagged.jpg" }),
    ).toBeTruthy();
    expect(screen.getByText("1 of 1")).toBeTruthy();
  });

  it("shows contextual Has suggestions and Missing files pills when present and falls back to All when an active contextual filter drops to zero", async () => {
    const pile: Photo[] = [
      {
        id: 101,
        activityId: 5,
        tagSources: {},
        path: "/photos/suggested.jpg",
        fileName: "suggested.jpg",
        exists: true,
      },
      {
        id: 102,
        activityId: 5,
        tagSources: { 1: "manual" },
        path: "/photos/missing.jpg",
        fileName: "missing.jpg",
        exists: false,
      },
    ];
    const suggestions: FaceSuggestion[] = [
      {
        faceId: 9,
        photoId: 101,
        studentId: 2,
        name: "Noah Patel",
        score: 0.88,
      },
    ];

    const { rerender } = render(PhotoPile, {
      photos: pile,
      roster,
      suggestions,
      onchanged: vi.fn(),
    });

    const suggestionsPill = screen.getByRole("button", {
      name: "Has suggestions (1)",
    });
    const missingPill = screen.getByRole("button", {
      name: "Missing files (1)",
    });
    expect(suggestionsPill).toBeTruthy();
    expect(missingPill).toBeTruthy();

    await fireEvent.click(suggestionsPill);
    expect(screen.getByRole("button", { name: "suggested.jpg" })).toBeTruthy();
    expect(screen.queryByText("Missing from Vault")).toBeNull();

    // When suggestions drop to zero, active contextual filter falls back to All
    await rerender({
      photos: pile,
      roster,
      suggestions: [],
      onchanged: vi.fn(),
    });
    await tick();

    expect(screen.queryByRole("button", { name: /Has suggestions/ })).toBeNull();
    expect(screen.getByRole("button", { name: "suggested.jpg" })).toBeTruthy();
    expect(screen.getByText("Missing from Vault")).toBeTruthy();
  });

  it("resets the pile filter to All when focusPhotoId targets a photo hidden by the active filter", async () => {
    const scrollIntoView = vi.fn();
    HTMLElement.prototype.scrollIntoView = scrollIntoView;

    const pile: Photo[] = [
      {
        id: 101,
        activityId: 5,
        tagSources: { 1: "manual" },
        path: "/photos/tagged.jpg",
        fileName: "tagged.jpg",
        exists: true,
      },
      {
        id: 102,
        activityId: 5,
        tagSources: {},
        path: "/photos/untagged.jpg",
        fileName: "untagged.jpg",
        exists: true,
      },
    ];

    const { rerender } = render(PhotoPile, {
      photos: pile,
      roster,
      suggestions: [],
      onchanged: vi.fn(),
      focusPhotoId: null,
    });

    await fireEvent.click(screen.getByRole("button", { name: "Untagged (1)" }));
    expect(screen.queryByRole("button", { name: "tagged.jpg" })).toBeNull();

    // Queue tray clicks "Show this photo" for photo 101 (currently filtered out)
    await rerender({
      photos: pile,
      roster,
      suggestions: [],
      onchanged: vi.fn(),
      focusPhotoId: 101,
    });
    await tick();

    const targetFigure = document.getElementById("photo-101");
    expect(targetFigure).toBeTruthy();
    expect(targetFigure?.classList.contains("flash")).toBe(true);
    expect(scrollIntoView).toHaveBeenCalled();
    expect(
      screen
        .getByRole("button", { name: "All (2)" })
        .getAttribute("aria-pressed"),
    ).toBe("true");
  });
});

function makeRoster(count: number): RosterEntry[] {
  return Array.from({ length: count }, (_, idx) => ({
    studentId: idx + 1,
    name: `Student ${idx + 1}`,
    picturePath: null,
    active: true,
    photoCount: 0,
    faceTagCount: 0,
  }));
}

describe("PhotoPile controlled tagger popover", () => {
  it("keeps at most one tagger menu open at a time and closes on outside click or Escape", async () => {
    render(PhotoPile, {
      photos,
      roster,
      onchanged: vi.fn(),
    });

    const firstTrigger = screen.getByRole("button", { name: "Maya Lin" });
    const secondTrigger = screen.getByRole("button", {
      name: "Maya Lin, Noah Patel",
    });

    expect(firstTrigger.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("checkbox")).toBeNull();

    // Open first photo's tagger
    await fireEvent.click(firstTrigger);
    expect(firstTrigger.getAttribute("aria-expanded")).toBe("true");
    expect(secondTrigger.getAttribute("aria-expanded")).toBe("false");
    expect(screen.getAllByRole("checkbox")).toHaveLength(2);

    // Opening second photo's tagger closes the first
    await fireEvent.click(secondTrigger);
    expect(firstTrigger.getAttribute("aria-expanded")).toBe("false");
    expect(secondTrigger.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getAllByRole("checkbox")).toHaveLength(2);

    // Clicking outside closes the open tagger
    await fireEvent.click(document.body);
    expect(secondTrigger.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("checkbox")).toBeNull();

    // Re-open and close with Escape
    await fireEvent.click(firstTrigger);
    expect(firstTrigger.getAttribute("aria-expanded")).toBe("true");
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(firstTrigger.getAttribute("aria-expanded")).toBe("false");
    expect(screen.queryByRole("checkbox")).toBeNull();
  });

  it("opens downward when near the top of the viewport and upward when there is room above", async () => {
    render(PhotoPile, {
      photos,
      roster,
      onchanged: vi.fn(),
    });

    const firstTrigger = screen.getByRole("button", { name: "Maya Lin" });
    const secondTrigger = screen.getByRole("button", {
      name: "Maya Lin, Noah Patel",
    });

    vi.spyOn(firstTrigger, "getBoundingClientRect").mockReturnValue({
      top: 40,
      bottom: 68,
      left: 0,
      right: 140,
      width: 140,
      height: 28,
      x: 0,
      y: 40,
      toJSON: () => {},
    });
    vi.spyOn(secondTrigger, "getBoundingClientRect").mockReturnValue({
      top: 420,
      bottom: 448,
      left: 0,
      right: 140,
      width: 140,
      height: 28,
      x: 0,
      y: 420,
      toJSON: () => {},
    });

    await fireEvent.click(firstTrigger);
    const downMenu = document.querySelector(".tag-menu");
    expect(downMenu?.getAttribute("data-placement")).toBe("down");

    await fireEvent.click(secondTrigger);
    const upMenu = document.querySelector(".tag-menu");
    expect(upMenu?.getAttribute("data-placement")).toBe("up");
  });

  it("omits the inline student filter for rosters of 8 or fewer, and auto-focuses and filters when roster exceeds 8", async () => {
    const eightRoster = makeRoster(8);
    const { rerender } = render(PhotoPile, {
      photos: [photos[0]],
      roster: eightRoster,
      onchanged: vi.fn(),
    });

    const trigger = screen.getByRole("button", { name: "Student 1" });
    await fireEvent.click(trigger);
    expect(screen.queryByRole("searchbox", { name: "Filter students" })).toBeNull();

    // Close and rerender with 9 students
    await fireEvent.keyDown(window, { key: "Escape" });
    const nineRoster = makeRoster(9);
    nineRoster[8].name = "Zoe Alvarez";

    await rerender({
      photos: [photos[0]],
      roster: nineRoster,
      onchanged: vi.fn(),
    });

    await fireEvent.click(trigger);
    await tick();

    const searchInput = screen.getByRole("searchbox", {
      name: "Filter students",
    });
    expect(document.activeElement).toBe(searchInput);

    await fireEvent.input(searchInput, { target: { value: "zoe" } });
    const checkboxes = screen.getAllByRole("checkbox");
    expect(checkboxes).toHaveLength(1);
    expect(screen.getByLabelText("Zoe Alvarez")).toBeTruthy();
  });
});

describe("PhotoPile move, unassign, and trash actions", () => {
  it("offers Move to activity…, Move to Unassigned, and Move to Trash per photo and excludes the current activity in the picker", async () => {
    mocks.listActivities.mockResolvedValue([
      {
        id: 5,
        name: "Current Activity",
        description: null,
        picturePath: null,
        date: "2026-09-01",
        semesterId: 1,
        semesterName: "Autumn 2026",
        categoryId: 1,
        categoryName: "Art",
        rosterCount: 2,
        photographedCount: 1,
        missingStudents: ["Noah Patel"],
      },
      {
        id: 8,
        name: "Music Class",
        description: null,
        picturePath: null,
        date: "2026-09-03",
        semesterId: 1,
        semesterName: "Autumn 2026",
        categoryId: 2,
        categoryName: "IB",
        rosterCount: 3,
        photographedCount: 2,
        missingStudents: [],
      },
    ]);
    mocks.movePhotosToActivity.mockResolvedValue(1);
    const onchanged = vi.fn();

    render(PhotoPile, {
      photos,
      roster,
      onchanged,
    });

    // Old reference-only remove button is gone.
    expect(
      screen.queryByTitle("Remove from this activity (the file stays where it is)"),
    ).toBeNull();

    await fireEvent.click(
      screen.getByRole("button", { name: "Photo actions for first.jpg" }),
    );
    expect(
      screen.getByRole("menuitem", { name: "Move to activity…" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("menuitem", { name: "Move to Unassigned" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("menuitem", { name: "Move to Trash" }),
    ).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("menuitem", { name: "Move to activity…" }),
    );

    // Picker excludes current activity (id=5) and shows destination activity (id=8).
    const destBtn = await screen.findByRole("button", { name: /Music Class/ });
    expect(screen.queryByRole("button", { name: /Current Activity/ })).toBeNull();

    await fireEvent.click(destBtn);

    expect(mocks.movePhotosToActivity).toHaveBeenCalledWith([101], 8);
    expect(onchanged).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("moves a photo to Unassigned and refreshes the pile", async () => {
    mocks.movePhotosToUnassigned.mockResolvedValue(1);
    const onchanged = vi.fn();

    render(PhotoPile, {
      photos,
      roster,
      onchanged,
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Photo actions for first.jpg" }),
    );
    await fireEvent.click(
      screen.getByRole("menuitem", { name: "Move to Unassigned" }),
    );

    expect(mocks.movePhotosToUnassigned).toHaveBeenCalledWith([101]);
    expect(onchanged).toHaveBeenCalledTimes(1);
  });

  it("moves a photo to OS Trash via trashPhoto and refreshes the pile", async () => {
    mocks.trashPhoto.mockResolvedValue(undefined);
    const onchanged = vi.fn();

    render(PhotoPile, {
      photos,
      roster,
      onchanged,
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Photo actions for second.jpg" }),
    );
    await fireEvent.click(
      screen.getByRole("menuitem", { name: "Move to Trash" }),
    );

    expect(mocks.trashPhoto).toHaveBeenCalledWith(102);
    expect(onchanged).toHaveBeenCalledTimes(1);
  });

  it("shows Off-roster tag label when a photo is tagged only with a removed student", () => {
    const offRosterPhoto: Photo = {
      id: 109,
      activityId: 5,
      tagSources: { 999: "manual" },
      path: "/photos/off.jpg",
      fileName: "off.jpg",
      exists: true,
    };

    render(PhotoPile, {
      photos: [offRosterPhoto],
      roster,
      onchanged: vi.fn(),
    });

    expect(
      screen.getByRole("button", { name: "Off-roster tag" }),
    ).toBeTruthy();
  });

  it("supports bulk selection with PhotoSelectionBar two-step confirmation and syncs --toast-bottom", async () => {
    mocks.trashPhotos.mockResolvedValue(2);
    const onchanged = vi.fn();

    render(PhotoPile, {
      photos,
      roster,
      onchanged,
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Select first.jpg" }),
    );
    await fireEvent.click(
      screen.getByRole("button", { name: "Select second.jpg" }),
      { shiftKey: true },
    );

    const toolbar = screen.getByRole("toolbar", {
      name: "Selected activity photos",
    });
    expect(toolbar.textContent).toContain("2 photos selected");
    expect(
      document.documentElement.style.getPropertyValue("--toast-bottom"),
    ).toBe("5.5rem");

    // Two-step confirmation for bulk Move to Unassigned can be cancelled
    await fireEvent.click(
      screen.getByRole("button", { name: "Move to Unassigned" }),
    );
    expect(
      screen.getByRole("button", { name: "Confirm move to Unassigned" }),
    ).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    // Two-step confirmation for bulk Move to Trash (>1 photo)
    await fireEvent.click(
      screen.getByRole("button", { name: "Move to Trash" }),
    );
    expect(mocks.trashPhotos).not.toHaveBeenCalled();
    await fireEvent.click(
      screen.getByRole("button", { name: "Confirm Trash (2)" }),
    );

    expect(mocks.trashPhotos).toHaveBeenCalledWith([101, 102]);
    expect(onchanged).toHaveBeenCalledTimes(1);
    expect(
      document.documentElement.style.getPropertyValue("--toast-bottom"),
    ).toBe("");
  });

  it("snapshots lightbox photo IDs so tagging under Untagged filter does not eject the open photo", async () => {
    mocks.setPhotoTags.mockResolvedValue(undefined);
    const untagged: Photo = {
      id: 201,
      activityId: 5,
      tagSources: {},
      path: "/photos/u1.jpg",
      fileName: "u1.jpg",
      exists: true,
    };

    const { rerender } = render(PhotoPile, {
      photos: [untagged],
      roster,
      onchanged: vi.fn(),
    });

    await fireEvent.click(screen.getByRole("button", { name: "Untagged (1)" }));
    await fireEvent.click(screen.getByRole("button", { name: "u1.jpg" }));

    expect(
      screen.getByRole("dialog", { name: "Photo viewer: u1.jpg" }),
    ).toBeTruthy();

    // Simulate parent updating tagSources so the photo leaves the Untagged filter
    await rerender({
      photos: [{ ...untagged, tagSources: { 1: "manual" } }],
      roster,
      onchanged: vi.fn(),
    });
    await tick();

    // Lightbox stays open on u1.jpg with updated tag state
    const dialog = screen.getByRole("dialog", { name: "Photo viewer: u1.jpg" });
    expect(dialog).toBeTruthy();
    expect(dialog.textContent).toContain("Maya Lin");
  });

  it("disables Reveal and Copy on missing photos and shows Show all photos button on empty filter", async () => {
    const missingPhoto: Photo = {
      id: 110,
      activityId: 5,
      tagSources: { 1: "manual" },
      path: "/photos/gone.jpg",
      fileName: "gone.jpg",
      exists: false,
    };

    render(PhotoPile, {
      photos: [missingPhoto],
      roster,
      onchanged: vi.fn(),
    });

    expect(
      (screen.getByRole("button", { name: "Reveal" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    expect(
      (screen.getByRole("button", { name: "Copy" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);

    await fireEvent.click(screen.getByRole("button", { name: "Untagged (0)" }));
    const showAll = screen.getByRole("button", { name: "Show all photos" });
    await fireEvent.click(showAll);
    expect(screen.getByRole("button", { name: "gone.jpg" })).toBeTruthy();
  });
});
