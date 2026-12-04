import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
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

beforeEach(() => {
  vi.clearAllMocks();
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
});

describe("Backups page notices and errors", () => {
  it("shows an auto-dismissing status notice after creating a Backup snapshot", async () => {
    vi.useFakeTimers();
    mocks.backupNow.mockResolvedValue({
      fileName: "photo-coverage-2026-11-27.db",
      modifiedMs: Date.now(),
      sizeBytes: 42 * 1024,
    });

    render(BackupsPage);

    const backupBtn = await screen.findByRole("button", {
      name: "Back up now",
    });
    await fireEvent.click(backupBtn);

    const status = await screen.findByRole("status");
    expect(status.textContent).toContain("Backup saved (42 KB).");
    expect(
      screen.getByRole("button", { name: "Dismiss notice" }),
    ).toBeTruthy();

    await vi.advanceTimersByTimeAsync(5000);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("keeps Backup errors persistent", async () => {
    vi.useFakeTimers();
    mocks.backupNow.mockRejectedValue("Disk full");

    render(BackupsPage);

    const backupBtn = await screen.findByRole("button", {
      name: "Back up now",
    });
    await fireEvent.click(backupBtn);

    const errorEl = await screen.findByText("Disk full");
    expect(errorEl.classList.contains("banner-error")).toBe(true);

    await vi.advanceTimersByTimeAsync(10000);
    expect(screen.getByText("Disk full")).toBeTruthy();
  });
});

describe("Backups page Vault controls", () => {
  it("shows the active Vault path and reveals it in Finder", async () => {
    render(BackupsPage);

    expect(await screen.findByText("/Users/teacher/Photo Vault")).toBeTruthy();

    const revealBtn = screen.getByRole("button", {
      name: "Reveal Vault in Finder",
    });
    await fireEvent.click(revealBtn);

    expect(mocks.revealItemInDir).toHaveBeenCalledWith(
      "/Users/teacher/Photo Vault",
    );
  });

  it("switches to a chosen Vault via Change / Locate Vault… and reloads against it", async () => {
    mocks.openDialog.mockResolvedValue("/Users/teacher/Other Vault");
    mocks.openExistingVault.mockResolvedValue({
      state: "ready",
      vaultPath: "/Users/teacher/Other Vault",
    });

    render(BackupsPage);

    const changeBtn = await screen.findByRole("button", {
      name: "Change / Locate Vault…",
    });
    await fireEvent.click(changeBtn);

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true, multiple: false }),
    );
    expect(mocks.openExistingVault).toHaveBeenCalledWith(
      "/Users/teacher/Other Vault",
    );
    expect(mocks.goto).toHaveBeenCalledWith("/activities");
  });

  it("shows a persistent error if switching Vault fails", async () => {
    mocks.openDialog.mockResolvedValue("/Users/teacher/Not A Vault");
    mocks.openExistingVault.mockRejectedValue(
      "That folder does not contain a valid Photo Coverage Vault (vault.db).",
    );

    render(BackupsPage);

    const changeBtn = await screen.findByRole("button", {
      name: "Change / Locate Vault…",
    });
    await fireEvent.click(changeBtn);

    const errorEl = await screen.findByText(
      "That folder does not contain a valid Photo Coverage Vault (vault.db).",
    );
    expect(errorEl.classList.contains("banner-error")).toBe(true);
    expect(mocks.goto).not.toHaveBeenCalled();
  });
});
