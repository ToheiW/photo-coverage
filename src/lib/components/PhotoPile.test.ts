import {
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Photo, RosterEntry } from "$lib/api";

const mocks = vi.hoisted(() => ({
  revealItemInDir: vi.fn(),
  copyPhotoToClipboard: vi.fn(),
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
