import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  open: vi.fn(),
  revealItemInDir: vi.fn(),
  exportPhotos: vi.fn(),
  copyPhotoToClipboard: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: mocks.open,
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
      exportPhotos: mocks.exportPhotos,
      copyPhotoToClipboard: mocks.copyPhotoToClipboard,
    },
  };
});

import type { Photo, RosterEntry } from "$lib/api";
import PhotoSort from "./PhotoSort.svelte";

function makeRosterEntry(
  studentId: number,
  name: string,
): RosterEntry {
  return {
    studentId,
    name,
    picturePath: null,
    active: true,
    photoCount: 1,
    faceTagCount: 0,
  };
}

function makePhoto(
  id: number,
  fileName: string,
  studentIds: number[],
): Photo {
  const tagSources: Record<number, string> = {};
  for (const studentId of studentIds) {
    tagSources[studentId] = "manual";
  }
  return {
    id,
    activityId: 1,
    path: `/photos/${fileName}`,
    fileName,
    exists: true,
    tagSources,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("PhotoSort", () => {
  it("provides Select all / Clear buttons on each student group header and the Untagged group", async () => {
    const roster = [
      makeRosterEntry(1, "Maya Lin"),
      makeRosterEntry(2, "Noah Patel"),
    ];
    const photos = [
      makePhoto(101, "maya-1.jpg", [1]),
      makePhoto(102, "maya-2.jpg", [1]),
      makePhoto(103, "noah-1.jpg", [2]),
      makePhoto(104, "untagged-1.jpg", []),
    ];

    render(PhotoSort, { photos, roster });

    const mayaGroup = screen.getByRole("region", { name: "Maya Lin" });
    const noahGroup = screen.getByRole("region", { name: "Noah Patel" });
    const untaggedGroup = screen.getByRole("region", { name: "Untagged" });

    // Select all in Maya Lin's group
    await fireEvent.click(
      within(mayaGroup).getByRole("button", { name: "Select all for Maya Lin" }),
    );
    expect(screen.getByText("2 photos selected")).toBeTruthy();
    expect(
      within(mayaGroup).getByRole("button", { name: "Clear Maya Lin selection" }),
    ).toBeTruthy();
    expect(
      within(noahGroup).getByRole("button", { name: "Select all for Noah Patel" }),
    ).toBeTruthy();

    // Select all in Untagged group
    await fireEvent.click(
      within(untaggedGroup).getByRole("button", { name: "Select all for Untagged" }),
    );
    expect(screen.getByText("3 photos selected")).toBeTruthy();
    expect(
      within(untaggedGroup).getByRole("button", { name: "Clear Untagged selection" }),
    ).toBeTruthy();

    // Clear Maya Lin's group preserves Untagged selection
    await fireEvent.click(
      within(mayaGroup).getByRole("button", { name: "Clear Maya Lin selection" }),
    );
    expect(screen.getByText("1 photo selected")).toBeTruthy();
    expect(
      within(mayaGroup).getByRole("button", { name: "Select all for Maya Lin" }),
    ).toBeTruthy();
    expect(
      within(untaggedGroup).getByRole("button", { name: "Clear Untagged selection" }),
    ).toBeTruthy();
  });

  it("shows a Clear button in PhotoSelectionBar when one or more photos are selected", async () => {
    const roster = [
      makeRosterEntry(1, "Maya Lin"),
      makeRosterEntry(2, "Noah Patel"),
    ];
    const photos = [
      makePhoto(101, "maya-1.jpg", [1]),
      makePhoto(102, "noah-1.jpg", [2]),
    ];

    render(PhotoSort, { photos, roster });

    const initialBar = screen.getByRole("toolbar", {
      name: "Export selected photos",
    });
    expect(within(initialBar).queryByRole("button", { name: "Clear" })).toBeNull();

    // Select a photo
    const mayaThumb = screen.getByRole("button", { name: "maya-1.jpg" });
    expect(mayaThumb.getAttribute("aria-pressed")).toBe("false");
    await fireEvent.click(mayaThumb);
    expect(mayaThumb.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByText("1 photo selected")).toBeTruthy();

    const activeBar = screen.getByRole("toolbar", {
      name: "Export selected photos",
    });
    const clearBtn = within(activeBar).getByRole("button", { name: "Clear" });
    await fireEvent.click(clearBtn);

    expect(screen.getByText("Click photos to select them.")).toBeTruthy();
    expect(mayaThumb.getAttribute("aria-pressed")).toBe("false");
  });

  it("opens the lightbox via the zoom button or double-click without hijacking Space on thumbnails, and toggles export selection in place", async () => {
    const roster = [makeRosterEntry(1, "Maya Lin")];
    const photos = [
      makePhoto(101, "maya-1.jpg", [1]),
      makePhoto(102, "maya-2.jpg", [1]),
    ];

    render(PhotoSort, { photos, roster });

    // Clicking the thumbnail still toggles selection without opening the lightbox
    const firstThumb = screen.getByRole("button", { name: "maya-1.jpg" });
    await fireEvent.click(firstThumb);
    expect(screen.getByText("1 photo selected")).toBeTruthy();
    expect(screen.queryByRole("dialog")).toBeNull();

    // Clicking the zoom icon on the second photo opens the lightbox without toggling selection
    const zoomSecond = screen.getByRole("button", {
      name: "View maya-2.jpg full size",
    });
    await fireEvent.click(zoomSecond);

    const dialog = screen.getByRole("dialog", { name: "Photo viewer: maya-2.jpg" });
    expect(screen.getByText("1 photo selected")).toBeTruthy();
    expect(within(dialog).getByText("2 of 2")).toBeTruthy();

    // Toggle selection inside lightbox via button
    const selectBtn = within(dialog).getByRole("button", { name: "Select" });
    await fireEvent.click(selectBtn);
    expect(
      within(dialog).getByRole("button", { name: "Selected ✓" }),
    ).toBeTruthy();
    expect(screen.getByText("2 photos selected")).toBeTruthy();

    // Toggle selection inside lightbox via Space when dialog is focused
    dialog.focus();
    await fireEvent.keyDown(window, { key: " " });
    expect(within(dialog).getByRole("button", { name: "Select" })).toBeTruthy();
    expect(screen.getByText("1 photo selected")).toBeTruthy();

    // Toggle via Enter
    await fireEvent.keyDown(window, { key: "Enter" });
    expect(
      within(dialog).getByRole("button", { name: "Selected ✓" }),
    ).toBeTruthy();
    expect(screen.getByText("2 photos selected")).toBeTruthy();

    // Close lightbox via Escape
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();

    // Pressing Space on a focused thumbnail does not hijack into lightbox
    firstThumb.focus();
    await fireEvent.keyDown(firstThumb, { key: " " });
    expect(screen.queryByRole("dialog")).toBeNull();

    // Double-clicking the image wrapper opens the lightbox
    await fireEvent.dblClick(firstThumb.parentElement as HTMLElement);
    const reopened = screen.getByRole("dialog", {
      name: "Photo viewer: maya-1.jpg",
    });
    expect(within(reopened).getByText("1 of 2")).toBeTruthy();
    expect(
      within(reopened).getByRole("button", { name: "Selected ✓" }),
    ).toBeTruthy();
  });

  it("places photos tagged only with removed students into an Off-roster group", () => {
    const roster = [makeRosterEntry(1, "Maya Lin")];
    const photos = [
      makePhoto(101, "maya-1.jpg", [1]),
      makePhoto(102, "off-roster.jpg", [999]),
    ];

    render(PhotoSort, { photos, roster });

    const offRosterGroup = screen.getByRole("region", { name: "Off-roster" });
    expect(
      within(offRosterGroup).getByRole("button", { name: "off-roster.jpg" }),
    ).toBeTruthy();
  });

  it("shows an auto-dismissing export notice with a Reveal in Finder button for the destination folder", async () => {
    vi.useFakeTimers();
    const destination = "/Users/teacher/Exports/Maya";
    mocks.open.mockResolvedValue(destination);
    mocks.exportPhotos.mockResolvedValue({ copied: 2, missing: [] });
    mocks.revealItemInDir.mockResolvedValue(undefined);

    const roster = [makeRosterEntry(1, "Maya Lin")];
    const photos = [
      makePhoto(101, "maya-1.jpg", [1]),
      makePhoto(102, "maya-2.jpg", [1]),
    ];

    render(PhotoSort, { photos, roster });

    const mayaGroup = screen.getByRole("region", { name: "Maya Lin" });
    await fireEvent.click(
      within(mayaGroup).getByRole("button", { name: "Select all for Maya Lin" }),
    );

    await fireEvent.click(
      screen.getByRole("button", { name: "Export 2 selected" }),
    );
    await vi.advanceTimersByTimeAsync(0);

    const status = screen.getByRole("status");
    expect(status.textContent).toContain(
      "Exported 2 photos to the chosen folder.",
    );

    const revealBtn = within(status).getByRole("button", {
      name: "Reveal in Finder",
    });
    await fireEvent.click(revealBtn);
    expect(mocks.revealItemInDir).toHaveBeenCalledWith(destination);

    // Auto-dismisses after 5 seconds
    await vi.advanceTimersByTimeAsync(5000);
    expect(screen.queryByRole("status")).toBeNull();
  });
});
