import { cleanup, fireEvent, render, screen } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MigrationProgress, MigrationReport, VaultStatus } from "$lib/api";

const mocks = vi.hoisted(() => ({
  openDialog: vi.fn(),
  setupVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  openExistingVault: vi.fn<(path: string) => Promise<VaultStatus>>(),
  runVaultMigration: vi.fn<(path: string) => Promise<MigrationReport>>(),
  resumeVaultMigration: vi.fn<() => Promise<MigrationReport>>(),
  eventListeners: new Map<string, (event: { payload: unknown }) => void>(),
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

vi.mock("$lib/api", () => ({
  api: {
    setupVault: (path: string) => mocks.setupVault(path),
    openExistingVault: (path: string) => mocks.openExistingVault(path),
    runVaultMigration: (path: string) => mocks.runVaultMigration(path),
    resumeVaultMigration: () => mocks.resumeVaultMigration(),
  },
  errorMessage: (cause: unknown) =>
    typeof cause === "string"
      ? cause
      : cause instanceof Error
        ? cause.message
        : String(cause),
}));

import VaultGate from "./VaultGate.svelte";

beforeEach(() => {
  vi.clearAllMocks();
  mocks.eventListeners.clear();
});

afterEach(() => {
  cleanup();
});

describe("VaultGate guided legacy migration flow", () => {
  it("guides the teacher from setup through live progress to the completion summary report and enters the app", async () => {
    const onready = vi.fn();
    mocks.openDialog.mockResolvedValue("/Users/teacher/My Vault");

    let resolveMigration!: (report: MigrationReport) => void;
    mocks.runVaultMigration.mockImplementation(
      () =>
        new Promise<MigrationReport>((resolve) => {
          resolveMigration = resolve;
        }),
    );

    render(VaultGate, {
      props: {
        status: {
          state: "needs_migration",
          legacyDbPath:
            "/Users/teacher/Library/Application Support/com.scottjenkins.checklist/checklist.db",
        },
        onready,
      },
    });

    // 1. Setup screen displays legacy DB path and guided migration CTA.
    expect(
      screen.getByRole("heading", { name: "Existing database found" }),
    ).toBeTruthy();
    expect(
      screen.getByText(
        "/Users/teacher/Library/Application Support/com.scottjenkins.checklist/checklist.db",
      ),
    ).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Choose Vault folder & migrate…" }),
    );

    expect(mocks.openDialog).toHaveBeenCalledWith(
      expect.objectContaining({ directory: true, multiple: false }),
    );
    expect(mocks.runVaultMigration).toHaveBeenCalledWith(
      "/Users/teacher/My Vault",
    );

    // 2. Progress state shows initial preparation and updates as events arrive.
    expect(
      await screen.findByRole("heading", { name: "Migrating to Vault…" }),
    ).toBeTruthy();
    expect(
      screen.getAllByText(/Preparing your Vault and saving a safety backup/i)
        .length,
    ).toBeGreaterThanOrEqual(1);

    const emitProgress = mocks.eventListeners.get("vault-migration-progress");
    expect(emitProgress).toBeDefined();
    emitProgress?.({
      payload: {
        completed: 3,
        total: 5,
        migrated: 2,
        missing: 1,
        currentFile: "trip-03.heic",
      } satisfies MigrationProgress,
    });

    expect(await screen.findByText("Migrating 3 of 5 files…")).toBeTruthy();
    expect(screen.getByText(/2 migrated/)).toBeTruthy();
    expect(screen.getByText(/1 missing/)).toBeTruthy();
    expect(screen.getByText("trip-03.heic")).toBeTruthy();

    // 3. Completion summary report lists migrated counts and skipped missing files by name and path.
    resolveMigration({
      vaultPath: "/Users/teacher/My Vault",
      safetyBackupPath:
        "/Users/teacher/Library/Application Support/com.scottjenkins.checklist/pre-migration/checklist-2026-12-04.db",
      photosMigrated: 12,
      studentPicturesMigrated: 4,
      activityCoversMigrated: 2,
      enrolmentFacesMigrated: 3,
      hashesBackfilled: 12,
      missingFiles: [
        {
          kind: "photo",
          fileName: "lost-trip.jpg",
          path: "/Users/teacher/Desktop/lost-trip.jpg",
        },
        {
          kind: "enrolment_face",
          fileName: "ada-old.png",
          path: "/Users/teacher/Downloads/ada-old.png",
        },
      ],
    });

    expect(
      await screen.findByRole("heading", { name: "Vault migration complete" }),
    ).toBeTruthy();
    expect(screen.getByText("12")).toBeTruthy();
    expect(screen.getByText("4")).toBeTruthy();
    expect(screen.getByText("2")).toBeTruthy();
    expect(screen.getByText("3")).toBeTruthy();
    expect(screen.getByText("2 missing files skipped")).toBeTruthy();
    expect(screen.getByText("lost-trip.jpg")).toBeTruthy();
    expect(
      screen.getByText("/Users/teacher/Desktop/lost-trip.jpg"),
    ).toBeTruthy();
    expect(screen.getByText("ada-old.png")).toBeTruthy();
    expect(
      screen.getByText("/Users/teacher/Downloads/ada-old.png"),
    ).toBeTruthy();
    expect(onready).not.toHaveBeenCalled();

    // 4. Clicking Open Photo Coverage transitions into the ready Vault.
    await fireEvent.click(
      screen.getByRole("button", { name: "Open Photo Coverage" }),
    );
    expect(onready).toHaveBeenCalledWith({
      state: "ready",
      vaultPath: "/Users/teacher/My Vault",
    });
  });

  it("shows an inline error and returns to setup if migration fails", async () => {
    const onready = vi.fn();
    mocks.openDialog.mockResolvedValue("/Users/teacher/Existing Vault");
    mocks.runVaultMigration.mockRejectedValue(
      "That folder already contains a Vault. Choose an empty folder for migration or open the existing Vault instead.",
    );

    render(VaultGate, {
      props: {
        status: {
          state: "needs_migration",
          legacyDbPath: "/app-data/checklist.db",
        },
        onready,
      },
    });

    await fireEvent.click(
      screen.getByRole("button", { name: "Choose Vault folder & migrate…" }),
    );

    expect(
      await screen.findByText(/That folder already contains a Vault/),
    ).toBeTruthy();
    expect(
      screen.getByRole("heading", { name: "Existing database found" }),
    ).toBeTruthy();
    expect(onready).not.toHaveBeenCalled();
  });

  it("resumes an interrupted migration directly without re-picking a folder", async () => {
    const onready = vi.fn();
    mocks.resumeVaultMigration.mockResolvedValue({
      vaultPath: "/Users/teacher/My Vault",
      safetyBackupPath: null,
      photosMigrated: 3,
      studentPicturesMigrated: 1,
      activityCoversMigrated: 0,
      enrolmentFacesMigrated: 0,
      hashesBackfilled: 3,
      missingFiles: [],
    });

    render(VaultGate, {
      props: {
        status: {
          state: "needs_migration_resume",
          vaultPath: "/Users/teacher/My Vault",
          remainingCount: 4,
        },
        onready,
      },
    });

    expect(
      screen.getByRole("heading", { name: "Resume Vault migration" }),
    ).toBeTruthy();
    expect(screen.getByText(/4 remaining files/)).toBeTruthy();
    expect(screen.getByText("/Users/teacher/My Vault")).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Resume migration" }),
    );

    expect(mocks.openDialog).not.toHaveBeenCalled();
    expect(mocks.resumeVaultMigration).toHaveBeenCalledTimes(1);
    expect(
      await screen.findByRole("heading", { name: "Vault migration complete" }),
    ).toBeTruthy();
    expect(
      screen.getByText(
        "All referenced files were copied and verified into your Vault.",
      ),
    ).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Open Photo Coverage" }),
    );
    expect(onready).toHaveBeenCalledWith({
      state: "ready",
      vaultPath: "/Users/teacher/My Vault",
    });
  });

  it("offers Try again and a demoted fresh-Vault disclosure on missing_vault, and scopes busy labels per button", async () => {
    const onready = vi.fn();
    const onretry = vi.fn();
    let resolveOpen!: (status: VaultStatus) => void;
    mocks.openDialog.mockResolvedValue("/Users/teacher/Found Vault");
    mocks.openExistingVault.mockImplementation(
      () =>
        new Promise<VaultStatus>((resolve) => {
          resolveOpen = resolve;
        }),
    );

    render(VaultGate, {
      props: {
        status: {
          state: "missing_vault",
          configuredPath: "/Volumes/USB/Photo Vault",
        },
        onready,
        onretry,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onretry).toHaveBeenCalledTimes(1);

    // Create new Vault is inside the disclosure, not a primary peer action.
    const summary = screen.getByText("Start fresh with an empty Vault");
    expect(summary).toBeTruthy();

    await fireEvent.click(
      screen.getByRole("button", { name: "Locate Vault…" }),
    );
    expect(screen.getByRole("button", { name: "Opening…" })).toBeTruthy();
    // Try again keeps its own label while disabled.
    expect(
      (screen.getByRole("button", { name: "Try again" }) as HTMLButtonElement)
        .disabled,
    ).toBe(true);

    resolveOpen({ state: "ready", vaultPath: "/Users/teacher/Found Vault" });
  });
});
