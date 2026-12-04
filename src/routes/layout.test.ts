import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { VaultStatus } from "$lib/api";

const mocks = vi.hoisted(() => ({
  goto: vi.fn<(url: string) => Promise<void>>(),
  openDialog: vi.fn(),
  getVaultStatus: vi.fn<() => Promise<VaultStatus>>(),
  setupVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  openExistingVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  listSemesters: vi.fn(),
  getSelectedSemester: vi.fn(),
  getOrphanActivityCount: vi.fn(),
  setSelectedSemester: vi.fn(),
}));

vi.mock("$app/navigation", () => ({
  goto: (url: string) => mocks.goto(url),
}));

vi.mock("$app/state", () => ({
  page: {
    url: new URL("http://localhost/activities"),
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mocks.openDialog(...args),
}));

vi.mock("$lib/api", () => ({
  api: {
    getVaultStatus: () => mocks.getVaultStatus(),
    setupVault: (path: string) => mocks.setupVault(path),
    openExistingVault: (path: string) => mocks.openExistingVault(path),
    listSemesters: () => mocks.listSemesters(),
    getSelectedSemester: () => mocks.getSelectedSemester(),
    getOrphanActivityCount: () => mocks.getOrphanActivityCount(),
    setSelectedSemester: (id: number | null) => mocks.setSelectedSemester(id),
    createSemester: vi.fn(),
    updateSemester: vi.fn(),
    deleteSemester: vi.fn(),
    assignOrphanActivities: vi.fn(),
  },
  errorMessage: (cause: unknown) =>
    typeof cause === "string"
      ? cause
      : cause instanceof Error
        ? cause.message
        : String(cause),
}));

import { semesters } from "$lib/semesters.svelte";
import LayoutFixture from "./layout.test.svelte";

beforeEach(() => {
  vi.clearAllMocks();
  mocks.goto.mockResolvedValue(undefined);
  mocks.getVaultStatus.mockResolvedValue({
    state: "ready",
    vaultPath: "/Users/teacher/My Vault",
  });
  mocks.listSemesters.mockResolvedValue([
    {
      id: 1,
      name: "Spring 2026",
      startDate: null,
      endDate: null,
      activityCount: 3,
    },
  ]);
  mocks.getSelectedSemester.mockResolvedValue("1");
  mocks.getOrphanActivityCount.mockResolvedValue(0);
  mocks.setSelectedSemester.mockResolvedValue(undefined);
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

describe("Root layout Vault startup gates", () => {
  it("shows the setup screen when no Vault is configured and transitions into the app on Create new Vault", async () => {
    mocks.getVaultStatus.mockResolvedValue({ state: "needs_setup" });
    mocks.openDialog.mockResolvedValue("/Users/teacher/New Vault");
    mocks.setupVault.mockResolvedValue({
      state: "ready",
      vaultPath: "/Users/teacher/New Vault",
    });

    render(LayoutFixture);

    expect(
      await screen.findByRole("heading", { name: "Set up your Vault" }),
    ).toBeTruthy();
    expect(screen.queryByRole("navigation")).toBeNull();
    expect(mocks.listSemesters).not.toHaveBeenCalled();

    const createBtn = screen.getByRole("button", { name: "Create new Vault…" });
    expect(
      screen.getByRole("button", { name: "Open existing Vault…" }),
    ).toBeTruthy();

    await fireEvent.click(createBtn);

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true, multiple: false }),
    );
    expect(mocks.setupVault).toHaveBeenCalledWith("/Users/teacher/New Vault");
    expect(await screen.findByRole("navigation")).toBeTruthy();
    expect(mocks.listSemesters).toHaveBeenCalled();
  });

  it("shows the Vault not found recovery screen when the configured Vault is missing and opens it via Locate Vault", async () => {
    mocks.getVaultStatus.mockResolvedValue({
      state: "missing_vault",
      configuredPath: "/Volumes/USB/Photo Vault",
    });
    mocks.openDialog.mockResolvedValue("/Users/teacher/Photo Vault");
    mocks.openExistingVault.mockResolvedValue({
      state: "ready",
      vaultPath: "/Users/teacher/Photo Vault",
    });

    render(LayoutFixture);

    expect(
      await screen.findByRole("heading", { name: "Vault not found" }),
    ).toBeTruthy();
    expect(screen.getByText("/Volumes/USB/Photo Vault")).toBeTruthy();
    expect(
      screen.getByRole("button", { name: "Create new Vault…" }),
    ).toBeTruthy();
    expect(screen.queryByRole("navigation")).toBeNull();

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate Vault…" }),
    );

    expect(mocks.openExistingVault).toHaveBeenCalledWith(
      "/Users/teacher/Photo Vault",
    );
    expect(await screen.findByRole("navigation")).toBeTruthy();
  });

  it("shows an inline error if opening a Vault fails", async () => {
    mocks.getVaultStatus.mockResolvedValue({
      state: "missing_vault",
      configuredPath: "/Volumes/USB/Photo Vault",
    });
    mocks.openDialog.mockResolvedValue("/Users/teacher/Empty");
    mocks.openExistingVault.mockRejectedValue(
      "That folder does not contain a valid Photo Coverage Vault (vault.db).",
    );

    render(LayoutFixture);

    await fireEvent.click(
      await screen.findByRole("button", { name: "Locate Vault…" }),
    );

    expect(
      await screen.findByText(
        "That folder does not contain a valid Photo Coverage Vault (vault.db).",
      ),
    ).toBeTruthy();
    expect(screen.queryByRole("navigation")).toBeNull();
  });

  it("gates the app when a legacy database needs migration without loading semesters", async () => {
    mocks.getVaultStatus.mockResolvedValue({
      state: "needs_migration",
      legacyDbPath: "/Users/teacher/Library/Application Support/com.scottjenkins.checklist/checklist.db",
    });

    render(LayoutFixture);

    expect(
      await screen.findByRole("heading", { name: "Existing database found" }),
    ).toBeTruthy();
    expect(mocks.listSemesters).not.toHaveBeenCalled();
  });
});

describe("Root layout keyboard shortcuts", () => {
  it("opens the Keyboard shortcuts modal from the top-bar ? button, lists all shortcuts, and closes on Escape", async () => {
    render(LayoutFixture);

    const helpButton = await screen.findByRole("button", {
      name: "Keyboard shortcuts",
    });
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
    expect(
      screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeNull();
    expect(document.activeElement).toBe(helpButton);
  });

  it("opens the Keyboard shortcuts modal when pressing ? outside inputs and dialogs, and closes via Close button", async () => {
    render(LayoutFixture);
    await screen.findByRole("button", { name: "Keyboard shortcuts" });

    await fireEvent.keyDown(window, { key: "?", shiftKey: true });
    expect(
      screen.getByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(
      screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeNull();
  });

  it("ignores ? while typing in an input, textarea, or select, or while a dialog is already open", async () => {
    render(LayoutFixture);
    await screen.findByRole("button", { name: "Keyboard shortcuts" });

    for (const tag of ["input", "textarea", "select"] as const) {
      const el = document.createElement(tag);
      document.body.appendChild(el);
      try {
        await fireEvent.keyDown(el, { key: "?", shiftKey: true });
      } finally {
        el.remove();
      }
    }
    expect(
      screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeNull();

    const dialog = document.createElement("div");
    dialog.setAttribute("role", "dialog");
    document.body.appendChild(dialog);
    try {
      await fireEvent.keyDown(window, { key: "?", shiftKey: true });
      expect(
        screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
      ).toBeNull();
    } finally {
      dialog.remove();
    }
  });
});
