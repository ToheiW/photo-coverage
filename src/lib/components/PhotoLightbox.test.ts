import {
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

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

import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";

function makeItems(): LightboxItem[] {
  return [
    {
      id: 1,
      path: "/photos/one.jpg",
      fileName: "one.jpg",
      exists: true,
    },
    {
      id: 2,
      path: "/photos/two.jpg",
      fileName: "two.jpg",
      exists: true,
    },
    {
      id: 3,
      path: "/photos/three.jpg",
      fileName: "three.jpg",
      exists: true,
    },
  ];
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("PhotoLightbox", () => {
  it("renders a portal dialog with the initial photo, filename, position, stepping controls, and close triggers", async () => {
    const onclose = vi.fn();
    render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 1,
      onclose,
    });

    const dialog = screen.getByRole("dialog");
    expect(dialog.getAttribute("aria-modal")).toBe("true");
    expect(document.body.contains(dialog)).toBe(true);

    const img = screen.getByRole("img", { name: "two.jpg" });
    expect(img.getAttribute("src")).toBe(
      `preview://localhost/?p=${encodeURIComponent("/photos/two.jpg")}`,
    );
    expect(screen.getByText("two.jpg")).toBeTruthy();
    expect(screen.getByText("2 of 3")).toBeTruthy();

    // Next via button
    await fireEvent.click(screen.getByRole("button", { name: "Next photo" }));
    expect(screen.getByText("three.jpg")).toBeTruthy();
    expect(screen.getByText("3 of 3")).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "Next photo" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);

    // Prev via ArrowLeft
    await fireEvent.keyDown(window, { key: "ArrowLeft" });
    expect(screen.getByText("two.jpg")).toBeTruthy();
    expect(screen.getByText("2 of 3")).toBeTruthy();

    // Prev via button to first item
    await fireEvent.click(screen.getByRole("button", { name: "Previous photo" }));
    expect(screen.getByText("one.jpg")).toBeTruthy();
    expect(screen.getByText("1 of 3")).toBeTruthy();
    expect(
      (
        screen.getByRole("button", {
          name: "Previous photo",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);

    // Next via ArrowRight
    await fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(screen.getByText("two.jpg")).toBeTruthy();

    // Close via Escape, backdrop click, and Close button
    await fireEvent.keyDown(window, { key: "Escape" });
    expect(onclose).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole("presentation"));
    expect(onclose).toHaveBeenCalledTimes(2);

    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onclose).toHaveBeenCalledTimes(3);
  });

  it("reveals in Finder and copies to clipboard with brief Copied feedback", async () => {
    vi.useFakeTimers();
    mocks.revealItemInDir.mockResolvedValue(undefined);
    mocks.copyPhotoToClipboard.mockResolvedValue(undefined);

    render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Reveal in Finder" }),
    );
    expect(mocks.revealItemInDir).toHaveBeenCalledWith("/photos/one.jpg");

    const copyBtn = screen.getByRole("button", { name: "Copy" });
    await fireEvent.click(copyBtn);
    expect(mocks.copyPhotoToClipboard).toHaveBeenCalledWith("/photos/one.jpg");
    expect(screen.getByRole("button", { name: "Copied" })).toBeTruthy();

    await vi.advanceTimersByTimeAsync(1600);
    expect(screen.getByRole("button", { name: "Copy" })).toBeTruthy();
  });

  it("renders a face box overlay at normalized coordinates and read-only tagged summary in the footer", async () => {
    render(PhotoLightbox, {
      items: [
        {
          id: 10,
          path: "/photos/group.jpg",
          fileName: "group.jpg",
          exists: true,
          box: { x: 0.25, y: 0.1, w: 0.2, h: 0.3 },
          taggedNames: ["Maya Lin", "Noah Patel"],
        },
        {
          id: 11,
          path: "/photos/solo.jpg",
          fileName: "solo.jpg",
          exists: true,
          taggedNames: [],
        },
      ],
      initialIndex: 0,
      onclose: vi.fn(),
    });

    const box = document.querySelector(".face-box") as HTMLElement | null;
    expect(box).not.toBeNull();
    expect(box?.style.left).toBe("25%");
    expect(box?.style.top).toBe("10%");
    expect(box?.style.width).toBe("20%");
    expect(box?.style.height).toBe("30%");
    expect(screen.getByText("Tagged:")).toBeTruthy();
    expect(screen.getByText("Maya Lin, Noah Patel")).toBeTruthy();

    await fireEvent.keyDown(window, { key: "ArrowRight" });
    expect(document.querySelector(".face-box")).toBeNull();
    expect(screen.getByText("Untagged")).toBeTruthy();
  });

  it("supports optional selection toggle via button, Space, and Enter", async () => {
    let selectedIds = new Set<number>([1]);
    const ontoggleSelect = vi.fn((item: LightboxItem) => {
      if (selectedIds.has(item.id)) {
        selectedIds.delete(item.id);
      } else {
        selectedIds.add(item.id);
      }
      selectedIds = new Set(selectedIds);
    });

    const { rerender } = render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
      isSelected: (item) => selectedIds.has(item.id),
      ontoggleSelect,
    });

    const selectedBtn = screen.getByRole("button", { name: "Selected ✓" });
    expect(selectedBtn.getAttribute("aria-pressed")).toBe("true");

    await fireEvent.click(selectedBtn);
    expect(ontoggleSelect).toHaveBeenCalledWith(
      expect.objectContaining({ id: 1 }),
    );

    await rerender({
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
      isSelected: (item: LightboxItem) => selectedIds.has(item.id),
      ontoggleSelect,
    });
    const selectBtn = screen.getByRole("button", { name: "Select" });
    expect(selectBtn.getAttribute("aria-pressed")).toBe("false");

    // Focus dialog container and toggle via Space and Enter
    const dialog = screen.getByRole("dialog");
    dialog.focus();
    await fireEvent.keyDown(window, { key: " " });
    expect(ontoggleSelect).toHaveBeenCalledTimes(2);

    await fireEvent.keyDown(window, { key: "Enter" });
    expect(ontoggleSelect).toHaveBeenCalledTimes(3);

    // Focusing another button (e.g. Close) and pressing Space/Enter does not hijack it
    const closeBtn = screen.getByRole("button", { name: "Close" });
    closeBtn.focus();
    await fireEvent.keyDown(window, { key: "Enter" });
    expect(ontoggleSelect).toHaveBeenCalledTimes(3);
  });

  it("traps Tab focus inside the dialog and restores focus to the trigger on close", async () => {
    const trigger = document.createElement("button");
    trigger.textContent = "Open photo";
    document.body.appendChild(trigger);
    trigger.focus();
    expect(document.activeElement).toBe(trigger);

    const { unmount } = render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 1,
      onclose: vi.fn(),
    });

    const dialog = screen.getByRole("dialog");
    expect(document.activeElement).toBe(dialog);

    const revealBtn = screen.getByRole("button", { name: "Reveal in Finder" });
    const nextBtn = screen.getByRole("button", { name: "Next photo" });

    nextBtn.focus();
    await fireEvent.keyDown(window, { key: "Tab" });
    expect(document.activeElement).toBe(revealBtn);

    await fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
    expect(document.activeElement).toBe(nextBtn);

    unmount();
    expect(document.activeElement).toBe(trigger);
    trigger.remove();
  });

  it("shows plain-language Vault missing copy on image error, surfaces external errors/subtitle/actions, and disables actions when busy", async () => {
    const onaction = vi.fn();
    const ontrash = vi.fn();
    const { rerender } = render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
      subtitle: "Maya Lin · Science Fair (2 selected)",
      error: "A report can only include two activities.",
      actionLabel: "Assign to activity…",
      onaction,
      ontrash,
      busy: false,
    });

    expect(
      screen.getByText("Maya Lin · Science Fair (2 selected)"),
    ).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain(
      "A report can only include two activities.",
    );

    const assignBtn = screen.getByRole("button", {
      name: "Assign to activity…",
    }) as HTMLButtonElement;
    await fireEvent.click(assignBtn);
    expect(onaction).toHaveBeenCalledWith(expect.objectContaining({ id: 1 }));

    // Trigger onerror on the img to verify broken-image recovery
    const img = screen.getByRole("img", { name: "one.jpg" });
    await fireEvent.error(img);
    expect(screen.getByText("Missing from Vault")).toBeTruthy();
    expect(
      screen.getByText(/This photo file is no longer in your Vault\./),
    ).toBeTruthy();
    expect(
      (
        screen.getByRole("button", {
          name: "Reveal in Finder",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);

    // Busy disables action and trash buttons
    await rerender({
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
      actionLabel: "Assign to activity…",
      onaction,
      ontrash,
      busy: true,
    });
    expect(
      (
        screen.getByRole("button", {
          name: "Assign to activity…",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
    expect(
      (
        screen.getByRole("button", {
          name: "Move to Trash",
        }) as HTMLButtonElement
      ).disabled,
    ).toBe(true);
  });

  it("announces navigation and copy events in a polite live region", async () => {
    mocks.copyPhotoToClipboard.mockResolvedValue(undefined);
    render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 0,
      onclose: vi.fn(),
    });

    await fireEvent.keyDown(window, { key: "ArrowRight" });
    const live = document.querySelector(
      '.sr-only[aria-live="polite"]',
    ) as HTMLElement | null;
    expect(live?.textContent?.trim()).toBe("Photo 2 of 3: two.jpg");

    await fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    expect(live?.textContent?.trim()).toBe("Copied two.jpg to clipboard.");
  });

  it("does not close when a pointer drag starts inside the lightbox and releases on the backdrop", async () => {
    const onclose = vi.fn();
    render(PhotoLightbox, {
      items: makeItems(),
      initialIndex: 0,
      onclose,
    });

    const backdrop = screen.getByRole("presentation");
    const dialog = screen.getByRole("dialog");

    // Drag starting inside the dialog and releasing on the backdrop should not dismiss.
    await fireEvent.pointerDown(dialog);
    await fireEvent.click(backdrop);
    expect(onclose).not.toHaveBeenCalled();

    // A clean click starting on the backdrop itself still closes.
    await fireEvent.pointerDown(backdrop);
    await fireEvent.click(backdrop);
    expect(onclose).toHaveBeenCalledTimes(1);
  });

  it("marks sibling elements inert while open and restores them on unmount", () => {
    const appShell = document.createElement("div");
    appShell.textContent = "App shell";
    const alreadyInert = document.createElement("div");
    alreadyInert.setAttribute("inert", "");
    document.body.append(appShell, alreadyInert);

    try {
      const { unmount } = render(PhotoLightbox, {
        items: makeItems(),
        initialIndex: 0,
        onclose: vi.fn(),
      });

      const backdrop = screen.getByRole("presentation");
      expect(backdrop.hasAttribute("inert")).toBe(false);
      expect(appShell.hasAttribute("inert")).toBe(true);
      expect(alreadyInert.hasAttribute("inert")).toBe(true);

      unmount();
      expect(appShell.hasAttribute("inert")).toBe(false);
      expect(alreadyInert.hasAttribute("inert")).toBe(true);
    } finally {
      appShell.remove();
      alreadyInert.remove();
    }
  });
});
