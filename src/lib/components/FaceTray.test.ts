import {
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { FaceActivity, Photo } from "$lib/api";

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

import FaceTray from "./FaceTray.svelte";

const photos: Photo[] = [
  {
    id: 50,
    activityId: 3,
    tagSources: {},
    path: "/photos/crowd.jpg",
    fileName: "crowd.jpg",
    exists: true,
  },
];

const faces: FaceActivity = {
  job: {
    status: "done",
    analysed: 1,
    total: 1,
    unreadable: 0,
    message: null,
    consentedChildren: 2,
    needsRescan: false,
  },
  suggestions: [],
  queue: [
    {
      faceId: 900,
      photoId: 50,
      box: { x: 0.4, y: 0.2, w: 0.15, h: 0.25 },
      candidates: [
        { studentId: 1, name: "Maya Lin", score: 0.62 },
        { studentId: 2, name: "Noah Patel", score: 0.58 },
      ],
    },
  ],
};

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  cleanup();
});

describe("FaceTray lightbox integration", () => {
  it("opens the lightbox with the full photo and candidate face box when clicking the Queue tray preview frame", async () => {
    render(FaceTray, {
      activityId: 3,
      faces,
      photos,
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    const previewButton = screen.getByRole("button", {
      name: "Inspect crowd.jpg",
    });
    await fireEvent.click(previewButton);

    const dialog = screen.getByRole("dialog", {
      name: "Photo viewer: crowd.jpg",
    });
    expect(dialog).toBeTruthy();

    const box = dialog.querySelector(".face-box") as HTMLElement | null;
    expect(box).not.toBeNull();
    expect(box?.style.left).toBe("40%");
    expect(box?.style.top).toBe("20%");
    expect(box?.style.width).toBe("15%");
    expect(box?.style.height).toBe("25%");

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
