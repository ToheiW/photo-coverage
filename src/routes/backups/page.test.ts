import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  listBackups: vi.fn(),
  backupNow: vi.fn(),
  restoreBackup: vi.fn(),
  goto: vi.fn(),
  revealItemInDir: vi.fn(),
}));

vi.mock("$app/navigation", () => ({
  goto: mocks.goto,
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
      listBackups: mocks.listBackups,
      backupNow: mocks.backupNow,
      restoreBackup: mocks.restoreBackup,
    },
  };
});

import BackupsPage from "./+page.svelte";

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listBackups.mockResolvedValue({
    dir: "/Users/teacher/Backups",
    backups: [],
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
