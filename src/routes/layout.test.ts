import { cleanup, fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { InboxItem, VaultStatus } from "$lib/api";

const mocks = vi.hoisted(() => ({
  goto: vi.fn<(url: string) => Promise<void>>(),
  openDialog: vi.fn(),
  getVaultStatus: vi.fn<() => Promise<VaultStatus>>(),
  setupVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  openExistingVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  runVaultMigration: vi.fn(),
  resumeVaultMigration: vi.fn(),
  listSemesters: vi.fn(),
  getSelectedSemester: vi.fn(),
  getOrphanActivityCount: vi.fn(),
  setSelectedSemester: vi.fn(),
  listInbox: vi.fn<() => Promise<InboxItem[]>>(),
  importToInbox: vi.fn(),
  trashInboxItems: vi.fn(),
  trashImportOriginals: vi.fn(),
  takePendingDockDrops: vi.fn<() => Promise<string[]>>(),
  eventListeners: new Map<string, (event: { payload: unknown }) => void>(),
  dropHandler: null as null | ((type: "enter" | "over" | "drop" | "leave", paths: string[]) => void),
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

vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, cb: (event: { payload: unknown }) => void) => {
    mocks.eventListeners.set(name, cb);
    return Promise.resolve(() => {
      mocks.eventListeners.delete(name);
    });
  },
}));

vi.mock("$lib/dragDrop", () => ({
  onFileDrop: (handler: (type: "enter" | "over" | "drop" | "leave", paths: string[]) => void) => {
    mocks.dropHandler = handler;
    return () => {
      mocks.dropHandler = null;
    };
  },
}));

vi.mock("$lib/api", () => ({
  api: {
    getVaultStatus: () => mocks.getVaultStatus(),
    setupVault: (path: string) => mocks.setupVault(path),
    openExistingVault: (path: string) => mocks.openExistingVault(path),
    runVaultMigration: (path: string) => mocks.runVaultMigration(path),
    resumeVaultMigration: () => mocks.resumeVaultMigration(),
    listSemesters: () => mocks.listSemesters(),
    getSelectedSemester: () => mocks.getSelectedSemester(),
    getOrphanActivityCount: () => mocks.getOrphanActivityCount(),
    setSelectedSemester: (id: number | null) => mocks.setSelectedSemester(id),
    createSemester: vi.fn(),
    updateSemester: vi.fn(),
    deleteSemester: vi.fn(),
    assignOrphanActivities: vi.fn(),
    listInbox: () => mocks.listInbox(),
    importToInbox: (paths: string[]) => mocks.importToInbox(paths),
    trashInboxItems: (paths: string[]) => mocks.trashInboxItems(paths),
    trashImportOriginals: (paths: string[]) => mocks.trashImportOriginals(paths),
    takePendingDockDrops: () => mocks.takePendingDockDrops(),
  },
  errorMessage: (cause: unknown) =>
    typeof cause === "string"
      ? cause
      : cause instanceof Error
        ? cause.message
        : String(cause),
}));

import { inbox } from "$lib/inbox.svelte";
import { semesters } from "$lib/semesters.svelte";
import LayoutFixture from "./layout.test.svelte";

function makeInboxItem(name: string): InboxItem {
  return {
    relativePath: name,
    path: `/vault/inbox/${name}`,
    fileName: name,
    subfolder: null,
    modifiedMs: 1000,
    sizeBytes: 500,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.eventListeners.clear();
  mocks.dropHandler = null;
  inbox.reset();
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
  mocks.listInbox.mockResolvedValue([]);
  mocks.takePendingDockDrops.mockResolvedValue([]);
  mocks.importToInbox.mockResolvedValue({
    added: 1,
    duplicatesSkipped: 0,
    nonImagesSkipped: 0,
    verifiedOriginals: ["/Desktop/a.jpg"],
  });
  mocks.trashImportOriginals.mockResolvedValue(1);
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
    expect(
      screen.getAllByText("/Volumes/USB/Photo Vault").length,
    ).toBeGreaterThanOrEqual(1);
    expect(
      screen.getByRole("button", { name: "Try again" }),
    ).toBeTruthy();
    expect(
      screen.getByText("Start fresh with an empty Vault"),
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
      legacyDbPath:
        "/Users/teacher/Library/Application Support/com.scottjenkins.checklist/checklist.db",
    });

    render(LayoutFixture);

    expect(
      await screen.findByRole("heading", { name: "Existing database found" }),
    ).toBeTruthy();
    expect(mocks.listSemesters).not.toHaveBeenCalled();
  });

  it("does not register drop or Tauri listeners if unmounted while getVaultStatus is in flight", async () => {
    let resolveStatus!: (status: VaultStatus) => void;
    mocks.getVaultStatus.mockReturnValue(
      new Promise<VaultStatus>((resolve) => {
        resolveStatus = resolve;
      }),
    );

    const { unmount } = render(LayoutFixture);
    unmount();

    resolveStatus({
      state: "ready",
      vaultPath: "/Users/teacher/My Vault",
    });
    await Promise.resolve();
    await Promise.resolve();

    expect(mocks.dropHandler).toBeNull();
    expect(mocks.eventListeners.size).toBe(0);
    expect(mocks.listSemesters).not.toHaveBeenCalled();
    expect(mocks.listInbox).not.toHaveBeenCalled();
  });

  it("ignores getVaultStatus rejection after unmount", async () => {
    let rejectStatus!: (reason?: unknown) => void;
    mocks.getVaultStatus.mockReturnValue(
      new Promise<VaultStatus>((_, reject) => {
        rejectStatus = reject;
      }),
    );

    const { unmount } = render(LayoutFixture);
    unmount();

    rejectStatus(new Error("Vault check failed"));
    await Promise.resolve();
    await Promise.resolve();

    expect(mocks.dropHandler).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });
});

describe("Root layout Inbox badge, global drop routing, and Dock drops", () => {
  it("hides the Inbox badge when empty and updates it live when inbox-changed fires", async () => {
    render(LayoutFixture);

    const nav = await screen.findByRole("navigation", { name: "Primary" });
    const activitiesLink = within(nav).getByRole("link", { name: "Activities" });
    expect(activitiesLink.getAttribute("aria-current")).toBe("page");
    const inboxLink = within(nav).getByRole("link", { name: /Inbox/ });
    expect(within(inboxLink).queryByText(/waiting/)).toBeNull();

    // Watcher emits inbox-changed when Finder drops 2 files into <vault>/inbox/.
    mocks.listInbox.mockResolvedValue([
      makeInboxItem("a.jpg"),
      makeInboxItem("b.jpg"),
    ]);
    mocks.eventListeners.get("inbox-changed")?.({ payload: null });

    expect(await within(inboxLink).findByText("(2 photos waiting)")).toBeTruthy();
    expect(within(inboxLink).getByText("2")).toBeTruthy();
  });

  it("routes global window drops to Inbox and offers Move originals to Trash in the toast", async () => {
    mocks.importToInbox.mockResolvedValue({
      added: 2,
      duplicatesSkipped: 1,
      nonImagesSkipped: 0,
      verifiedOriginals: ["/Desktop/one.jpg", "/Desktop/two.jpg"],
    });
    mocks.listInbox
      .mockResolvedValueOnce([])
      .mockResolvedValueOnce([
        makeInboxItem("one.jpg"),
        makeInboxItem("two.jpg"),
      ]);
    mocks.trashImportOriginals.mockResolvedValue(2);

    render(LayoutFixture);
    await screen.findByRole("navigation");

    mocks.dropHandler?.("drop", ["/Desktop/FieldTrip"]);

    expect(mocks.importToInbox).toHaveBeenCalledWith(["/Desktop/FieldTrip"]);
    const toastText = await screen.findByText(
      "Added 2 photos · 1 already in Vault",
    );
    const toast = toastText.closest('[role="status"]') as HTMLElement;
    expect(toast).toBeTruthy();

    await fireEvent.click(
      within(toast).getByRole("button", { name: "Move originals to Trash" }),
    );
    expect(mocks.trashImportOriginals).toHaveBeenCalledWith([
      "/Desktop/one.jpg",
      "/Desktop/two.jpg",
    ]);
    expect(await screen.findByText("Moved 2 originals to Trash")).toBeTruthy();
  });

  it("drains cold-launch Dock drops once Vault is ready and handles warm dock-drop events", async () => {
    mocks.takePendingDockDrops.mockResolvedValue(["/Desktop/cold.jpg"]);

    render(LayoutFixture);
    await screen.findByRole("navigation");

    expect(mocks.takePendingDockDrops).toHaveBeenCalledTimes(1);
    expect(mocks.importToInbox).toHaveBeenCalledWith(["/Desktop/cold.jpg"]);

    // Warm Dock drop arrives later.
    mocks.eventListeners.get("dock-drop")?.({ payload: ["/Desktop/warm.jpg"] });
    expect(mocks.importToInbox).toHaveBeenCalledWith(["/Desktop/warm.jpg"]);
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

    // Navigation, search/creation, Inbox & Unassigned, Roster, Reports, Student detail, and Lightbox shortcuts
    expect(within(dialog).getByText(/⌘1/)).toBeTruthy();
    expect(within(dialog).getByText(/⌘5/)).toBeTruthy();
    expect(within(dialog).getByText("⌘N")).toBeTruthy();
    expect(within(dialog).getByText("⌘F")).toBeTruthy();
    expect(within(dialog).getByText("⌘A")).toBeTruthy();
    expect(within(dialog).getByText("A")).toBeTruthy();
    expect(within(dialog).getByText("M")).toBeTruthy();
    expect(within(dialog).getByText("I")).toBeTruthy();
    expect(within(dialog).getByText("E")).toBeTruthy();
    expect(within(dialog).getByText("←")).toBeTruthy();
    expect(within(dialog).getByText("→")).toBeTruthy();
    expect(within(dialog).getByText("Space")).toBeTruthy();
    expect(within(dialog).getAllByText("Esc").length).toBeGreaterThanOrEqual(2);
    expect(within(dialog).getByText("1")).toBeTruthy();
    expect(within(dialog).getByText("3")).toBeTruthy();
    expect(
      within(dialog).getAllByText(/Review queue/i).length,
    ).toBeGreaterThanOrEqual(1);
    expect(within(dialog).getByText(/Inbox & Unassigned/i)).toBeTruthy();
    expect(within(dialog).getByText(/Inspect photo/i)).toBeTruthy();
    expect(within(dialog).getByText(/Edit student/i)).toBeTruthy();
    expect(within(dialog).getByText(/Activity photos/i)).toBeTruthy();
    expect(within(dialog).getByText(/Backups & Vault/i)).toBeTruthy();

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

  it("surfaces global Inbox drop errors on non-Inbox routes with a dismiss button", async () => {
    mocks.importToInbox.mockRejectedValueOnce(new Error("Disk full while copying"));
    render(LayoutFixture);
    await screen.findByRole("navigation");

    mocks.dropHandler?.("drop", ["/tmp/a.jpg"]);
    const alert = await screen.findByRole("alert");
    expect(within(alert).getByText("Disk full while copying")).toBeTruthy();

    await fireEvent.click(within(alert).getByRole("button", { name: "Dismiss error" }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("toggles the Keyboard shortcuts modal closed when pressing ? while open", async () => {
    render(LayoutFixture);
    await screen.findByRole("button", { name: "Keyboard shortcuts" });

    await fireEvent.keyDown(window, { key: "?", shiftKey: true });
    expect(
      screen.getByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeTruthy();

    await fireEvent.keyDown(window, { key: "?", shiftKey: true });
    expect(
      screen.queryByRole("dialog", { name: "Keyboard shortcuts" }),
    ).toBeNull();
  });

  it("surfaces semesters.error as a dismissible alert and provides a skip link", async () => {
    render(LayoutFixture);
    await screen.findByRole("navigation", { name: "Primary" });

    expect(
      screen.getByRole("link", { name: "Skip to main content" }),
    ).toBeTruthy();

    semesters.error = "Could not switch semester";
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not switch semester");

    await fireEvent.click(
      within(alert).getByRole("button", { name: "Dismiss semester error" }),
    );
    expect(semesters.error).toBeNull();
  });
});
