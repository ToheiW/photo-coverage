import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const gotoMock = vi.fn<(url: string) => Promise<void>>();

vi.mock("$app/navigation", () => ({
  goto: (url: string) => gotoMock(url),
}));

vi.mock("$app/state", () => ({
  page: {
    url: new URL("http://localhost/activities"),
  },
}));

vi.mock("$lib/api", () => ({
  api: {
    listSemesters: vi.fn().mockResolvedValue([
      {
        id: 1,
        name: "Spring 2026",
        startDate: null,
        endDate: null,
        activityCount: 3,
      },
    ]),
    getSelectedSemester: vi.fn().mockResolvedValue(1),
    getOrphanActivityCount: vi.fn().mockResolvedValue(0),
    setSelectedSemester: vi.fn().mockResolvedValue(undefined),
    createSemester: vi.fn(),
    updateSemester: vi.fn(),
    deleteSemester: vi.fn(),
    assignOrphanActivities: vi.fn(),
  },
  errorMessage: (cause: unknown) =>
    cause instanceof Error ? cause.message : String(cause),
}));

import { semesters } from "$lib/semesters.svelte";
import LayoutFixture from "./layout.test.svelte";

beforeEach(() => {
  gotoMock.mockReset().mockResolvedValue(undefined);
  semesters.semesters = [
    {
      id: 1,
      name: "Spring 2026",
      startDate: null,
      endDate: null,
      activityCount: 3,
    },
  ];
  semesters.selectedId = 1;
  semesters.loaded = true;
  semesters.error = null;
  semesters.orphanCount = 0;
});

afterEach(() => {
  cleanup();
});

describe("Root layout keyboard shortcuts", () => {
  it("opens the Keyboard shortcuts modal from the top-bar ? button, lists all shortcuts, and closes on Escape", async () => {
    render(LayoutFixture);

    const helpButton = screen.getByRole("button", { name: "Keyboard shortcuts" });
    helpButton.focus();
    await fireEvent.click(helpButton);

    const dialog = screen.getByRole("dialog", { name: "Keyboard shortcuts" });
    expect(dialog).toBeTruthy();

    // Navigation, search/creation, Roster, Lightbox, and Review queue shortcuts
    expect(within(dialog).getByText(/⌘1/)).toBeTruthy();
    expect(within(dialog).getByText(/⌘4/)).toBeTruthy();
    expect(within(dialog).getByText("⌘N")).toBeTruthy();
    expect(within(dialog).getByText("⌘F")).toBeTruthy();
    expect(within(dialog).getByText("M")).toBeTruthy();
    expect(within(dialog).getByText("←")).toBeTruthy();
    expect(within(dialog).getByText("→")).toBeTruthy();
    expect(within(dialog).getByText("Space")).toBeTruthy();
    expect(within(dialog).getByText("Esc")).toBeTruthy();
    expect(within(dialog).getByText("1–3")).toBeTruthy();
    expect(within(dialog).getByText(/Review queue/i)).toBeTruthy();

    await fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Keyboard shortcuts" })).toBeNull();
    expect(document.activeElement).toBe(helpButton);
  });

  it("opens the Keyboard shortcuts modal when pressing ? outside inputs and dialogs, and closes via Close button", async () => {
    render(LayoutFixture);

    await fireEvent.keyDown(window, { key: "?", shiftKey: true });
    expect(screen.getByRole("dialog", { name: "Keyboard shortcuts" })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog", { name: "Keyboard shortcuts" })).toBeNull();
  });

  it("ignores ? while typing in an input, textarea, or select, or while a dialog is already open", async () => {
    render(LayoutFixture);

    for (const tag of ["input", "textarea", "select"] as const) {
      const el = document.createElement(tag);
      document.body.appendChild(el);
      try {
        await fireEvent.keyDown(el, { key: "?", shiftKey: true });
      } finally {
        el.remove();
      }
    }
    expect(screen.queryByRole("dialog", { name: "Keyboard shortcuts" })).toBeNull();

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "?", shiftKey: true });
      expect(screen.queryByRole("dialog", { name: "Keyboard shortcuts" })).toBeNull();
    } finally {
      dialog.remove();
    }
  });
});
