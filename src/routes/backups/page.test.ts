import {
  cleanup,
  fireEvent,
  render,
  screen,
  within,
} from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  listBackups: vi.fn(),
  backupNow: vi.fn(),
  restoreBackup: vi.fn(),
  getVaultStatus: vi.fn(),
  openExistingVault: vi.fn(),
  goto: vi.fn(),
  revealItemInDir: vi.fn(),
  openDialog: vi.fn(),
}));

vi.mock("$app/navigation", () => ({
  goto: mocks.goto,
}));

vi.mock("@tauri-apps/plugin-opener", () => ({
  revealItemInDir: mocks.revealItemInDir,
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: mocks.openDialog,
}));

vi.mock("$lib/api", async () => {
  const actual = await vi.importActual<typeof import("$lib/api")>("$lib/api");
  return {
    ...actual,
    api: {
      ...actual.api,
      listBackups: mocks.listBackups,
      backupNow: mocks.backupNow,
      restoreBackup: mocks.restoreBackup,
      getVaultStatus: mocks.getVaultStatus,
      openExistingVault: mocks.openExistingVault,
    },
  };
});

import BackupsPage from "./+page.svelte";

const RESTORE_NOTICE_KEY = "photo-coverage:post-restore-notice";

beforeEach(() => {
  vi.clearAllMocks();
  sessionStorage.clear();
  mocks.goto.mockResolvedValue(undefined);
  mocks.revealItemInDir.mockResolvedValue(undefined);
  mocks.listBackups.mockResolvedValue({
    dir: "/Users/teacher/Documents/Photo Coverage Backups",
    backups: [],
  });
  mocks.getVaultStatus.mockResolvedValue({
    state: "ready",
    vaultPath: "/Users/teacher/Photo Vault",
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  sessionStorage.clear();
});

describe("Backups & Vault structure, notices, and errors", () => {
  it("renders Backups & Vault heading, status strip, and separate Vault and Database backups sections", async () => {
    render(BackupsPage);

    expect(
      await screen.findByRole("heading", { level: 1, name: "Backups & Vault" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { level: 2, name: "Vault" }),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { level: 2, name: "Database backups" }),
    ).toBeTruthy();
    expect(await screen.findByText(/All Semesters/)).toBeTruthy();
    expect(await screen.findByText(/Vault connected/)).toBeTruthy();
    expect(
      screen.getByText(/include this Vault folder in Time Machine/i),
    ).toBeTruthy();
  });

  it("shows an auto-dismissing status notice after creating a Backup snapshot", async () => {
    vi.useFakeTimers();
    const made = {
      fileName: "checklist-2026-11-27-120000.db",
      modifiedMs: Date.now(),
      sizeBytes: 42 * 1024,
    };
    mocks.backupNow.mockResolvedValue(made);
    mocks.listBackups
      .mockResolvedValueOnce({
        dir: "/Users/teacher/Documents/Photo Coverage Backups",
        backups: [],
      })
      .mockResolvedValueOnce({
        dir: "/Users/teacher/Documents/Photo Coverage Backups",
        backups: [made],
      });

    render(BackupsPage);

    const backupBtn = await screen.findByRole("button", {
      name: "Back up now",
    });
    await fireEvent.click(backupBtn);

    const dismissBtn = await screen.findByRole("button", {
      name: "Dismiss notice",
    });
    const noticeBox = dismissBtn.closest('[role="status"]');
    expect(noticeBox?.textContent).toContain("Backup saved (42 KB).");

    await vi.advanceTimersByTimeAsync(5000);
    expect(
      screen.queryByRole("button", { name: "Dismiss notice" }),
    ).toBeNull();
  });

  it("does not show a contradicting error banner if refreshing fails after backupNow succeeds", async () => {
    const made = {
      fileName: "checklist-2026-11-27-120000.db",
      modifiedMs: Date.now(),
      sizeBytes: 42 * 1024,
    };
    mocks.backupNow.mockResolvedValue(made);
    mocks.listBackups
      .mockResolvedValueOnce({
        dir: "/Users/teacher/Documents/Photo Coverage Backups",
        backups: [],
      })
      .mockRejectedValueOnce("Temporary read error");

    render(BackupsPage);

    const backupBtn = await screen.findByRole("button", {
      name: "Back up now",
    });
    await fireEvent.click(backupBtn);

    const dismissBtn = await screen.findByRole("button", {
      name: "Dismiss notice",
    });
    expect(dismissBtn.closest('[role="status"]')?.textContent).toContain(
      "Backup saved (42 KB).",
    );
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByText("Latest")).toBeTruthy();
  });

  it("keeps Backup errors persistent with role=alert and a dismiss button", async () => {
    vi.useFakeTimers();
    mocks.backupNow.mockRejectedValue("Disk full");

    render(BackupsPage);

    const backupBtn = await screen.findByRole("button", {
      name: "Back up now",
    });
    await fireEvent.click(backupBtn);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Disk full");
    expect(alert.classList.contains("banner-error")).toBe(true);

    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Disk full")).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Dismiss error" }),
    );
    expect(screen.queryByText("Disk full")).toBeNull();
  });

  it("preserves Vault path and shows a Retry error panel instead of empty state when listBackups fails", async () => {
    mocks.listBackups.mockRejectedValueOnce("Documents permission denied");

    render(BackupsPage);

    expect(await screen.findByText("/Users/teacher/Photo Vault")).toBeTruthy();
    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Could not load backups");
    expect(alert.textContent).toContain("Documents permission denied");
    expect(screen.queryByText("No backups yet.")).toBeNull();

    mocks.listBackups.mockResolvedValueOnce({
      dir: "/Users/teacher/Documents/Photo Coverage Backups",
      backups: [],
    });

    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText("No backups yet.")).toBeTruthy();
  });

  it("disables empty-state backup button while backupNow is in flight", async () => {
    let resolveBackup!: (value: {
      fileName: string;
      modifiedMs: number;
      sizeBytes: number;
    }) => void;
    mocks.backupNow.mockReturnValue(
      new Promise((resolve) => {
        resolveBackup = resolve;
      }),
    );

    render(BackupsPage);

    const firstBtn = await screen.findByRole("button", {
      name: "Make the first backup",
    });
    await fireEvent.click(firstBtn);

    const backingUpButtons = screen.getAllByRole("button", {
      name: "Backing up…",
    }) as HTMLButtonElement[];
    expect(backingUpButtons.length).toBe(2);
    for (const btn of backingUpButtons) {
      expect(btn.disabled).toBe(true);
    }

    resolveBackup({
      fileName: "checklist-2026-11-27-120000.db",
      modifiedMs: Date.now(),
      sizeBytes: 1024,
    });
  });

  it("reloads backups on Refresh button click and window focus", async () => {
    render(BackupsPage);
    await screen.findByText("No backups yet.");
    expect(mocks.listBackups).toHaveBeenCalledTimes(1);

    await fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(mocks.listBackups).toHaveBeenCalledTimes(2);

    await fireEvent.focus(window);
    expect(mocks.listBackups).toHaveBeenCalledTimes(3);
  });
});

describe("Backups page Vault controls", () => {
  it("shows the active Vault and Backups paths, disables Reveal Backups when empty, and reveals both once a backup exists", async () => {
    render(BackupsPage);

    expect(await screen.findByText("/Users/teacher/Photo Vault")).toBeTruthy();
    expect(
      screen.getByText("/Users/teacher/Documents/Photo Coverage Backups"),
    ).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Reveal Vault in Finder" }),
    );
    expect(mocks.revealItemInDir).toHaveBeenCalledWith(
      "/Users/teacher/Photo Vault",
    );

    const revealBackupsEmpty = screen.getByRole("button", {
      name: "Reveal Backups in Finder",
    }) as HTMLButtonElement;
    expect(revealBackupsEmpty.disabled).toBe(true);

    cleanup();
    mocks.listBackups.mockResolvedValueOnce({
      dir: "/Users/teacher/Documents/Photo Coverage Backups",
      backups: [
        {
          fileName: "checklist-2026-11-27-120000.db",
          modifiedMs: Date.now(),
          sizeBytes: 42 * 1024,
        },
      ],
    });

    render(BackupsPage);
    await screen.findByText("Latest");

    const revealBackupsBtn = screen.getByRole("button", {
      name: "Reveal Backups in Finder",
    }) as HTMLButtonElement;
    expect(revealBackupsBtn.disabled).toBe(false);
    await fireEvent.click(revealBackupsBtn);
    expect(mocks.revealItemInDir).toHaveBeenCalledWith(
      "/Users/teacher/Documents/Photo Coverage Backups",
    );
  });

  it("short-circuits when picking the already-active Vault folder", async () => {
    mocks.openDialog.mockResolvedValue("/Users/teacher/Photo Vault");

    render(BackupsPage);
    await screen.findByText("/Users/teacher/Photo Vault");

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate / Switch Vault…" }),
    );

    const dismissBtn = await screen.findByRole("button", {
      name: "Dismiss notice",
    });
    expect(dismissBtn.closest('[role="status"]')?.textContent).toContain(
      "That folder is already your active Vault.",
    );
    expect(mocks.openExistingVault).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("confirms before switching to a chosen Vault and reloads against it", async () => {
    mocks.openDialog.mockResolvedValue("/Users/teacher/Other Vault");
    mocks.openExistingVault.mockResolvedValue({
      state: "ready",
      vaultPath: "/Users/teacher/Other Vault",
    });

    render(BackupsPage);
    await screen.findByText("/Users/teacher/Photo Vault");

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate / Switch Vault…" }),
    );

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true, multiple: false }),
    );
    expect(mocks.openExistingVault).not.toHaveBeenCalled();

    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain("Switch to this Vault?");
    expect(dialog.textContent).toContain("/Users/teacher/Other Vault");

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Switch Vault" }),
    );

    expect(mocks.openExistingVault).toHaveBeenCalledWith(
      "/Users/teacher/Other Vault",
    );
    expect(mocks.goto).toHaveBeenCalledWith("/activities");
  });

  it("shows an inline error with Finder guidance if switching Vault fails", async () => {
    mocks.openDialog.mockResolvedValue("/Users/teacher/Not A Vault");
    mocks.openExistingVault.mockRejectedValue(
      "That folder does not contain a valid Photo Coverage Vault (vault.db).",
    );

    render(BackupsPage);
    await screen.findByText("/Users/teacher/Photo Vault");

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate / Switch Vault…" }),
    );

    const dialog = await screen.findByRole("dialog");
    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Switch Vault" }),
    );

    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain(
      "That folder does not contain a valid Photo Coverage Vault (vault.db).",
    );
    expect(alert.textContent).toContain("move your existing Vault folder in Finder");
    expect(mocks.goto).not.toHaveBeenCalled();
  });

  it("catches folder picker errors cleanly", async () => {
    mocks.openDialog.mockRejectedValue("Dialog cancelled unexpectedly");

    render(BackupsPage);
    await screen.findByText("/Users/teacher/Photo Vault");

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate / Switch Vault…" }),
    );

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Dialog cancelled unexpectedly");
  });
});

describe("Backups list and Restore flow", () => {
  it("renders Latest badge, unique Restore accessible names, and Unknown date guard for ms=0", async () => {
    const now = Date.now();
    mocks.listBackups.mockResolvedValue({
      dir: "/Users/teacher/Documents/Photo Coverage Backups",
      backups: [
        {
          fileName: "checklist-2026-11-27-161400.db",
          modifiedMs: now,
          sizeBytes: 120 * 1024,
        },
        {
          fileName: "checklist-2026-11-26-090000.db",
          modifiedMs: 0,
          sizeBytes: 118 * 1024,
        },
      ],
    });

    render(BackupsPage);

    expect(await screen.findByText("Latest")).toBeTruthy();
    expect(screen.getByText("Unknown date")).toBeTruthy();
    expect(
      screen.getByRole("button", {
        name: "Restore backup from Unknown date",
      }),
    ).toBeTruthy();
  });

  it("shows reassuring photo-safety copy, locks modal while restoring, and shows inline error on failure", async () => {
    const now = Date.now();
    mocks.listBackups.mockResolvedValue({
      dir: "/Users/teacher/Documents/Photo Coverage Backups",
      backups: [
        {
          fileName: "checklist-2026-11-27-161400.db",
          modifiedMs: now,
          sizeBytes: 120 * 1024,
        },
      ],
    });

    let rejectRestore!: (reason: string) => void;
    mocks.restoreBackup.mockReturnValue(
      new Promise((_resolve, reject) => {
        rejectRestore = reject;
      }),
    );

    render(BackupsPage);

    const restoreRowBtn = await screen.findByRole("button", {
      name: /^Restore backup from /,
    });
    await fireEvent.click(restoreRowBtn);

    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain(
      "Your classroom photos in the Vault and Inbox are never deleted.",
    );
    expect(dialog.textContent).toContain("all Semesters");
    expect(dialog.textContent).toContain("Report selections");
    expect(dialog.textContent).toContain("Analysis jobs");
    expect(within(dialog).getByRole("button", { name: "Close" })).toBeTruthy();

    await fireEvent.click(
      within(dialog).getByRole("button", { name: "Restore backup" }),
    );

    expect(within(dialog).queryByRole("button", { name: "Close" })).toBeNull();
    expect(
      (within(dialog).getByRole("button", { name: "Cancel" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);

    rejectRestore("Backup file is corrupted");

    const alert = await within(dialog).findByRole("alert");
    expect(alert.textContent).toContain("Backup file is corrupted");
    expect(within(dialog).getByRole("button", { name: "Close" })).toBeTruthy();
  });

  it("displays and clears a sticky post-restore confirmation notice from sessionStorage on mount", async () => {
    vi.useFakeTimers();
    sessionStorage.setItem(
      RESTORE_NOTICE_KEY,
      "Restored backup from Nov 27, 2026. A fresh safety backup of your previous data was taken first.",
    );

    render(BackupsPage);

    const dismissBtn = await screen.findByRole("button", {
      name: "Dismiss notice",
    });
    const status = dismissBtn.closest('[role="status"]');
    expect(status?.textContent).toContain("Restored backup from Nov 27, 2026.");
    expect(
      screen.getByRole("link", { name: "Go to Activities" }),
    ).toBeTruthy();
    expect(sessionStorage.getItem(RESTORE_NOTICE_KEY)).toBeNull();

    // Sticky notice (duration=0) does not auto-dismiss after 5s
    await vi.advanceTimersByTimeAsync(10000);
    expect(
      screen.getByRole("button", { name: "Dismiss notice" }),
    ).toBeTruthy();
  });
});
