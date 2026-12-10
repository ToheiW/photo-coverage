<script lang="ts">
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { onDestroy } from "svelte";
  import {
    api,
    errorMessage,
    type MigratedAssetKind,
    type MigrationProgress,
    type MigrationReport,
    type VaultStatus,
  } from "$lib/api";

  type BusyAction = "create" | "open" | "migrate" | "resume" | "retry" | null;

  let {
    status,
    onready,
    onretry,
  }: {
    status: Exclude<VaultStatus, { state: "ready" }>;
    onready: (next: VaultStatus) => void;
    onretry?: () => void | Promise<void>;
  } = $props();

  let busyAction = $state<BusyAction>(null);
  let error = $state("");
  let migrating = $state(false);
  let migrationTarget = $state("");
  let progress = $state<MigrationProgress | null>(null);
  let report = $state<MigrationReport | null>(null);
  let copiedMissing = $state(false);

  const isBusy = $derived(busyAction !== null);
  const phaseAnnouncement = $derived(
    migrating
      ? progress && progress.total > 0
        ? "Copying and verifying files into your Vault."
        : "Preparing your Vault and saving a safety backup."
      : report
        ? "Vault migration complete."
        : "",
  );

  let activeUnlisten: UnlistenFn | null = null;
  let copyTimer: ReturnType<typeof setTimeout> | undefined;

  function stopProgressListener() {
    if (activeUnlisten) {
      activeUnlisten();
      activeUnlisten = null;
    }
  }

  onDestroy(() => {
    stopProgressListener();
    if (copyTimer !== undefined) clearTimeout(copyTimer);
  });

  function assetKindLabel(kind: MigratedAssetKind): string {
    switch (kind) {
      case "photo":
        return "Activity photo";
      case "student_picture":
        return "Student picture";
      case "activity_cover":
        return "Activity cover";
      case "enrolment_face":
        return "Enrolment face";
    }
  }

  async function createNewVault() {
    error = "";
    let chosen: string | string[] | null;
    try {
      chosen = await open({
        directory: true,
        multiple: false,
        title: "Choose a folder for your new Vault",
      });
    } catch (cause) {
      error = errorMessage(cause);
      return;
    }
    if (typeof chosen !== "string" || !chosen) return;
    busyAction = "create";
    try {
      const next = await api.setupVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busyAction = null;
    }
  }

  async function openExistingVault(title: string) {
    error = "";
    let chosen: string | string[] | null;
    try {
      chosen = await open({
        directory: true,
        multiple: false,
        title,
      });
    } catch (cause) {
      error = errorMessage(cause);
      return;
    }
    if (typeof chosen !== "string" || !chosen) return;
    busyAction = "open";
    try {
      const next = await api.openExistingVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busyAction = null;
    }
  }

  async function retryVault() {
    if (!onretry) return;
    error = "";
    busyAction = "retry";
    try {
      await onretry();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busyAction = null;
    }
  }

  async function runMigrationWithProgress(
    action: "migrate" | "resume",
    targetPath: string,
    runner: () => Promise<MigrationReport>,
  ) {
    error = "";
    busyAction = action;
    migrating = true;
    migrationTarget = targetPath;
    progress = null;
    report = null;

    let disposed = false;
    try {
      const unlisten = await listen<MigrationProgress>(
        "vault-migration-progress",
        (event) => {
          if (!disposed) {
            progress = event.payload;
          }
        },
      );
      activeUnlisten = unlisten;
    } catch {
      // Event subscription is best-effort; migration still runs and returns its report.
    }

    try {
      report = await runner();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      disposed = true;
      stopProgressListener();
      migrating = false;
      busyAction = null;
    }
  }

  async function startGuidedMigration() {
    error = "";
    let chosen: string | string[] | null;
    try {
      chosen = await open({
        directory: true,
        multiple: false,
        title: "Choose a folder for your migrated Vault",
      });
    } catch (cause) {
      error = errorMessage(cause);
      return;
    }
    if (typeof chosen !== "string" || !chosen) return;
    await runMigrationWithProgress("migrate", chosen, () =>
      api.runVaultMigration(chosen),
    );
  }

  async function resumeMigration() {
    if (status.state !== "needs_migration_resume") return;
    await runMigrationWithProgress("resume", status.vaultPath, () =>
      api.resumeVaultMigration(),
    );
  }

  async function copyMissingPaths() {
    if (!report || report.missingFiles.length === 0) return;
    const text = report.missingFiles
      .map((item) => `${assetKindLabel(item.kind)}: ${item.path}`)
      .join("\n");
    try {
      await navigator.clipboard.writeText(text);
      copiedMissing = true;
      if (copyTimer !== undefined) clearTimeout(copyTimer);
      copyTimer = setTimeout(() => {
        copiedMissing = false;
      }, 2500);
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  function finishMigration() {
    if (!report) return;
    onready({ state: "ready", vaultPath: report.vaultPath });
  }
</script>

<main class="gate-shell" id="main-content">
  <section class="card gate-card">
    <div class="brand-line">
      <svg
        class="brand-icon"
        width="20"
        height="20"
        viewBox="0 0 1024 1024"
        aria-hidden="true"
      >
        <rect x="56" y="56" width="912" height="912" rx="204" fill="#2f6f5e" />
        <circle
          cx="512"
          cy="512"
          r="300"
          fill="none"
          stroke="#f2ead9"
          stroke-width="32"
        />
        <path
          d="M382 524 L474 618 L656 414"
          fill="none"
          stroke="#f2ead9"
          stroke-width="84"
          stroke-linecap="round"
          stroke-linejoin="round"
        />
      </svg>
      <span>Photo Coverage</span>
    </div>

    <div class="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {phaseAnnouncement}
    </div>

    {#if migrating}
      <h1>Migrating to Vault…</h1>
      <p class="muted copy">
        Copying and verifying your records and photos into your new Vault. Your
        original files and previous records are left untouched.
      </p>
      {#if migrationTarget}
        <div class="path-group">
          <span class="path-label">Vault folder</span>
          <p class="path-box">{migrationTarget}</p>
        </div>
      {/if}
      <div class="progress-block">
        {#if progress && progress.total > 0}
          <progress
            aria-label="Vault migration progress"
            value={progress.completed}
            max={progress.total}
          ></progress>
          <p class="progress-summary">
            Migrating {progress.completed} of {progress.total} files…
          </p>
          <p class="muted progress-detail">
            {progress.migrated} migrated
            {#if progress.missing > 0}
              · {progress.missing} missing
            {/if}
          </p>
          {#if progress.currentFile}
            <p class="muted progress-file">{progress.currentFile}</p>
          {/if}
        {:else}
          <progress aria-label="Vault migration progress"></progress>
          <p class="progress-summary">
            Preparing your Vault and saving a safety backup…
          </p>
        {/if}
      </div>
    {:else if report}
      <h1>Vault migration complete</h1>
      <p class="muted copy">
        Your Vault is ready. Your previous records and original external photos
        were left untouched.
      </p>
      <div class="path-group">
        <span class="path-label">Vault folder</span>
        <p class="path-box">{report.vaultPath}</p>
      </div>

      <dl class="summary-grid">
        <div class="summary-item">
          <dt>Activity photos</dt>
          <dd>{report.photosMigrated}</dd>
        </div>
        <div class="summary-item">
          <dt>Student pictures</dt>
          <dd>{report.studentPicturesMigrated}</dd>
        </div>
        <div class="summary-item">
          <dt>Activity covers</dt>
          <dd>{report.activityCoversMigrated}</dd>
        </div>
        <div class="summary-item">
          <dt>Enrolment faces</dt>
          <dd>{report.enrolmentFacesMigrated}</dd>
        </div>
      </dl>

      {#if report.missingFiles.length > 0}
        <div class="missing-panel">
          <div class="missing-panel-head">
            <h2>
              {report.missingFiles.length} missing
              {report.missingFiles.length === 1 ? "file" : "files"} skipped
            </h2>
            <button
              type="button"
              class="btn small"
              onclick={copyMissingPaths}
            >
              {copiedMissing ? "Copied" : "Copy missing paths"}
            </button>
          </div>
          <p class="muted copy">
            These external files were already missing on disk. Migration
            finished without aborting, and they remain flagged as missing.
          </p>
          <ul class="missing-list">
            {#each report.missingFiles as item}
              <li>
                <div class="missing-head">
                  <strong>{item.fileName}</strong>
                  <span class="missing-kind">{assetKindLabel(item.kind)}</span>
                </div>
                <div class="missing-path">{item.path}</div>
              </li>
            {/each}
          </ul>
        </div>
      {:else}
        <p class="muted copy">
          All referenced files were copied and verified into your Vault.
        </p>
      {/if}

      <div class="gate-actions">
        <button class="btn primary" type="button" onclick={finishMigration}>
          Open Photo Coverage
        </button>
      </div>
    {:else if status.state === "needs_setup"}
      <h1>Set up your Vault</h1>
      <p class="muted copy">
        Choose one folder on your Mac to hold everything Photo Coverage needs:
      </p>
      <ul class="muted info-list">
        <li>
          Your records, Inbox, and classroom photos stay together in one folder
          you can back up or move.
        </li>
        <li>
          Photos you import are copied and verified—your original files are
          never altered.
        </li>
      </ul>
      <p class="hint">
        Tip: create a dedicated empty folder such as
        <code>Documents/Photo Coverage Vault</code>.
      </p>
      {#if error}
        <p class="banner-error" role="alert">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={createNewVault}
          disabled={isBusy}
        >
          {busyAction === "create" ? "Setting up…" : "Create new Vault…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={isBusy}
        >
          {busyAction === "open" ? "Opening…" : "Open existing Vault…"}
        </button>
      </div>
    {:else if status.state === "missing_vault"}
      <h1>Vault not found</h1>
      <p class="muted copy">
        Your Vault folder could not be opened. It may have been moved, renamed,
        or stored on a drive that is not connected right now. Nothing was
        deleted or overwritten.
      </p>
      <div class="path-group">
        <span class="path-label">Last known Vault folder</span>
        <p class="path-box">{status.configuredPath}</p>
      </div>
      {#if error}
        <p class="banner-error" role="alert">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={() => openExistingVault("Locate your Vault folder")}
          disabled={isBusy}
        >
          {busyAction === "open" ? "Opening…" : "Locate Vault…"}
        </button>
        {#if onretry}
          <button
            class="btn"
            type="button"
            onclick={retryVault}
            disabled={isBusy}
          >
            {busyAction === "retry" ? "Checking…" : "Try again"}
          </button>
        {/if}
      </div>
      <details class="fresh-vault">
        <summary>Start fresh with an empty Vault</summary>
        <p class="muted copy">
          This creates a blank Vault and stops looking for the folder at
          <code>{status.configuredPath}</code>. Your old folder is not deleted.
        </p>
        <div class="gate-actions">
          <button
            class="btn"
            type="button"
            onclick={createNewVault}
            disabled={isBusy}
          >
            {busyAction === "create" ? "Setting up…" : "Create new Vault…"}
          </button>
        </div>
      </details>
    {:else if status.state === "needs_migration"}
      <h1>Existing database found</h1>
      <p class="muted copy">
        Photo Coverage now keeps your records and photos together in one Vault
        folder. Choose an empty folder to copy your existing work into:
      </p>
      <ul class="muted info-list">
        <li>
          A safety backup is saved first, then your activities, student
          pictures, covers, and Enrolment faces are copied and verified.
        </li>
        <li>
          Your original photos and previous records are never modified or
          deleted.
        </li>
      </ul>
      <div class="path-group">
        <span class="path-label">Previous database</span>
        <p class="path-box">{status.legacyDbPath}</p>
      </div>
      {#if error}
        <p class="banner-error" role="alert">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={startGuidedMigration}
          disabled={isBusy}
        >
          {busyAction === "migrate"
            ? "Starting migration…"
            : "Choose Vault folder & migrate…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={isBusy}
        >
          {busyAction === "open" ? "Opening…" : "Open existing Vault…"}
        </button>
      </div>
    {:else if status.state === "needs_migration_resume"}
      <h1>Resume Vault migration</h1>
      <p class="muted copy">
        A previous migration into this Vault was interrupted with
        {status.remainingCount} remaining
        {status.remainingCount === 1 ? "file" : "files"}. Resuming copies only
        the remaining files without duplicating anything already copied.
      </p>
      <div class="path-group">
        <span class="path-label">Vault folder</span>
        <p class="path-box">{status.vaultPath}</p>
      </div>
      {#if error}
        <p class="banner-error" role="alert">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={resumeMigration}
          disabled={isBusy}
        >
          {busyAction === "resume" ? "Resuming…" : "Resume migration"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose another Vault folder")}
          disabled={isBusy}
        >
          {busyAction === "open" ? "Opening…" : "Open existing Vault…"}
        </button>
      </div>
    {/if}
  </section>
</main>

<style>
  .gate-shell {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 2rem;
  }

  .gate-card {
    width: min(580px, 100%);
    padding: 2rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .brand-line {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-weight: 700;
    font-size: 0.92rem;
    color: var(--muted);
  }

  .brand-icon {
    flex: none;
    border-radius: 5px;
  }

  h1 {
    margin: 0;
    font-size: 1.55rem;
  }

  h2 {
    margin: 0;
    font-size: 1rem;
  }

  .copy {
    margin: 0;
    line-height: 1.55;
  }

  .info-list {
    margin: 0;
    padding-left: 1.2rem;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    line-height: 1.5;
  }

  .hint {
    margin: 0;
    font-size: 0.84rem;
    color: var(--muted);
  }

  .hint code,
  .fresh-vault code {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8em;
    background: var(--surface-2);
    padding: 0.1rem 0.35rem;
    border-radius: 5px;
    border: 1px solid var(--line);
    color: var(--ink);
    word-break: break-all;
  }

  .path-group {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }

  .path-label {
    font-size: 0.74rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .path-box {
    margin: 0;
    padding: 0.65rem 0.85rem;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8rem;
    word-break: break-all;
  }

  .progress-block {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.9rem 1rem;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-2);
  }

  .progress-block progress {
    width: 100%;
    height: 0.6rem;
    accent-color: var(--accent);
  }

  .progress-summary,
  .progress-detail,
  .progress-file {
    margin: 0;
    font-size: 0.88rem;
  }

  .progress-summary,
  .progress-detail {
    font-variant-numeric: tabular-nums;
  }

  .progress-file {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.78rem;
    word-break: break-all;
  }

  .summary-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.65rem;
    margin: 0;
  }

  .summary-item {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding: 0.65rem 0.85rem;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
  }

  .summary-item dt {
    font-size: 0.86rem;
    color: var(--muted);
  }

  .summary-item dd {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 700;
    font-variant-numeric: tabular-nums;
  }

  .missing-panel {
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    padding: 0.9rem 1rem;
    border-radius: 10px;
    border: 1px solid color-mix(in srgb, var(--warn) 38%, transparent);
    background: var(--warn-soft);
  }

  .missing-panel-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .missing-panel-head h2 {
    color: var(--warn);
  }

  .missing-list {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 200px;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .missing-list li {
    padding: 0.5rem 0.65rem;
    border-radius: 6px;
    background: var(--surface);
    border: 1px solid var(--line);
  }

  .missing-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
    font-size: 0.86rem;
  }

  .missing-kind {
    font-size: 0.75rem;
    color: var(--muted);
  }

  .missing-path {
    margin-top: 0.2rem;
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.75rem;
    color: var(--muted);
    word-break: break-all;
  }

  .gate-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 0.4rem;
  }

  .fresh-vault {
    margin-top: 0.35rem;
    padding-top: 0.85rem;
    border-top: 1px solid var(--line);
  }

  .fresh-vault summary {
    cursor: pointer;
    font-size: 0.86rem;
    font-weight: 600;
    color: var(--muted);
  }

  .fresh-vault summary:hover {
    color: var(--ink);
  }

  .fresh-vault p {
    margin-top: 0.6rem;
  }
</style>
