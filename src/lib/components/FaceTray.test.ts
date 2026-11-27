import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { FaceActivity, FaceCandidate, Photo } from "$lib/api";

const acceptFaceMock = vi.fn<
  (faceId: number, studentId: number, source: "chip" | "queue") => Promise<void>
>();
const rejectFaceMock = vi.fn<
  (faceId: number, studentId: number) => Promise<void>
>();
const dismissFaceMock = vi.fn<(faceId: number) => Promise<void>>();
const undoFaceTagsMock = vi.fn<(activityId: number) => Promise<void>>();
const copyPhotoToClipboardMock = vi.fn<(path: string) => Promise<void>>();
const revealItemInDirMock = vi.fn<(path: string) => Promise<void>>();

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: (...args: [string]) => revealItemInDirMock(...args),
}));

vi.mock("$lib/api", () => ({
  api: {
    acceptFace: (...args: [number, number, "chip" | "queue"]) =>
      acceptFaceMock(...args),
    rejectFace: (...args: [number, number]) => rejectFaceMock(...args),
    dismissFace: (...args: [number]) => dismissFaceMock(...args),
    undoFaceTags: (...args: [number]) => undoFaceTagsMock(...args),
    copyPhotoToClipboard: (...args: [string]) =>
      copyPhotoToClipboardMock(...args),
  },
  mediaUrl: (path: string) =>
    `preview://localhost/?p=${encodeURIComponent(path)}`,
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

import FaceTray from "./FaceTray.svelte";

const CANDIDATES: FaceCandidate[] = [
  { studentId: 101, name: "Ava Chen", score: 0.72 },
  { studentId: 102, name: "Ben Ortiz", score: 0.68 },
  { studentId: 103, name: "Cora Patel", score: 0.64 },
];

function makePhoto(id = 10): Photo {
  return {
    id,
    activityId: 1,
    tagSources: {},
    path: `/photos/img-${id}.jpg`,
    fileName: `img-${id}.jpg`,
    exists: true,
  };
}

function makeFaces(candidates: FaceCandidate[] = CANDIDATES): FaceActivity {
  return {
    job: {
      status: "done",
      analysed: 1,
      total: 1,
      unreadable: 0,
      message: null,
      consentedChildren: 3,
      needsRescan: false,
    },
    suggestions: [],
    queue:
      candidates.length > 0
        ? [
            {
              faceId: 501,
              photoId: 10,
              box: { x: 0.1, y: 0.1, w: 0.2, h: 0.2 },
              candidates,
            },
          ]
        : [],
  };
}

beforeEach(() => {
  acceptFaceMock.mockReset().mockResolvedValue(undefined);
  rejectFaceMock.mockReset().mockResolvedValue(undefined);
  dismissFaceMock.mockReset().mockResolvedValue(undefined);
  undoFaceTagsMock.mockReset().mockResolvedValue(undefined);
  copyPhotoToClipboardMock.mockReset().mockResolvedValue(undefined);
  revealItemInDirMock.mockReset().mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
});

describe("FaceTray", () => {
  it("accepts the 1-indexed candidate when pressing 1, 2, or 3 and shows keycap hints on Tag buttons", async () => {
    const onchanged = vi.fn();
    render(FaceTray, {
      activityId: 1,
      faces: makeFaces(),
      photos: [makePhoto(10)],
      onchanged,
      onshow: vi.fn(),
    });

    const tagButtons = screen.getAllByRole("button", { name: /^Tag/ });
    expect(tagButtons).toHaveLength(3);
    expect(tagButtons[0].querySelector("kbd")?.textContent).toBe("1");
    expect(tagButtons[1].querySelector("kbd")?.textContent).toBe("2");
    expect(tagButtons[2].querySelector("kbd")?.textContent).toBe("3");

    await fireEvent.keyDown(window, { key: "2" });
    expect(acceptFaceMock).toHaveBeenCalledTimes(1);
    expect(acceptFaceMock).toHaveBeenCalledWith(501, 102, "queue");

    await fireEvent.keyDown(window, { key: "1" });
    expect(acceptFaceMock).toHaveBeenCalledTimes(2);
    expect(acceptFaceMock).toHaveBeenLastCalledWith(501, 101, "queue");

    await fireEvent.keyDown(window, { key: "3" });
    expect(acceptFaceMock).toHaveBeenCalledTimes(3);
    expect(acceptFaceMock).toHaveBeenLastCalledWith(501, 103, "queue");
  });

  it("ignores 1-3 shortcuts while typing in an input, textarea, or select", async () => {
    render(FaceTray, {
      activityId: 1,
      faces: makeFaces(),
      photos: [makePhoto(10)],
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    for (const tag of ["input", "textarea", "select"] as const) {
      const el = document.createElement(tag);
      document.body.appendChild(el);
      try {
        await fireEvent.keyDown(el, { key: "1" });
        await fireEvent.keyDown(el, { key: "2" });
        await fireEvent.keyDown(el, { key: "3" });
      } finally {
        el.remove();
      }
    }

    expect(acceptFaceMock).not.toHaveBeenCalled();
  });

  it("ignores 1-3 shortcuts while a modal or lightbox dialog is open", async () => {
    render(FaceTray, {
      activityId: 1,
      faces: makeFaces(),
      photos: [makePhoto(10)],
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "1" });
      await fireEvent.keyDown(window, { key: "2" });
      await fireEvent.keyDown(window, { key: "3" });
    } finally {
      dialog.remove();
    }

    expect(acceptFaceMock).not.toHaveBeenCalled();
  });

  it("ignores 1-3 shortcuts while a face action is already in flight", async () => {
    let resolveAccept!: () => void;
    acceptFaceMock.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          resolveAccept = resolve;
        }),
    );

    render(FaceTray, {
      activityId: 1,
      faces: makeFaces(),
      photos: [makePhoto(10)],
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    await fireEvent.keyDown(window, { key: "1" });
    expect(acceptFaceMock).toHaveBeenCalledTimes(1);

    await fireEvent.keyDown(window, { key: "2" });
    await fireEvent.keyDown(window, { key: "3" });
    expect(acceptFaceMock).toHaveBeenCalledTimes(1);

    resolveAccept();
  });

  it("ignores out-of-range keys and never triggers Not or Not on this roster via keyboard", async () => {
    render(FaceTray, {
      activityId: 1,
      faces: makeFaces([CANDIDATES[0]]),
      photos: [makePhoto(10)],
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    for (const key of ["2", "3", "n", "N", "d", "D", "Delete", "Backspace", "x"]) {
      await fireEvent.keyDown(window, { key });
    }

    expect(acceptFaceMock).not.toHaveBeenCalled();
    expect(rejectFaceMock).not.toHaveBeenCalled();
    expect(dismissFaceMock).not.toHaveBeenCalled();
    expect(undoFaceTagsMock).not.toHaveBeenCalled();
  });

  it("opens the lightbox with the full photo and candidate face box when clicking the Queue tray preview frame, blocking background shortcuts while open", async () => {
    render(FaceTray, {
      activityId: 1,
      faces: makeFaces(),
      photos: [makePhoto(10)],
      onchanged: vi.fn(),
      onshow: vi.fn(),
    });

    const previewButton = screen.getByRole("button", {
      name: "Inspect img-10.jpg",
    });
    await fireEvent.click(previewButton);

    const dialog = screen.getByRole("dialog", {
      name: "Photo viewer: img-10.jpg",
    });
    expect(dialog).toBeTruthy();

    const box = dialog.querySelector(".face-box") as HTMLElement | null;
    expect(box).not.toBeNull();
    expect(box?.style.left).toBe("10%");
    expect(box?.style.top).toBe("10%");
    expect(box?.style.width).toBe("20%");
    expect(box?.style.height).toBe("20%");

    // Background 1-3 shortcuts do not fire while the lightbox is open
    await fireEvent.keyDown(window, { key: "1" });
    expect(acceptFaceMock).not.toHaveBeenCalled();

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
