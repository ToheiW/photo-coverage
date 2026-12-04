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

  let {
    status,
    onready,
  }: {
    status: Exclude<VaultStatus, { state: "ready" }>;
    onready: (next: VaultStatus) => void;
  } = $props();

  let busy = $state(false);
  let error = $state("");
  let migrating = $state(false);
  let migrationTarget = $state("");
  let progress = $state<MigrationProgress | null>(null);
  let report = $state<MigrationReport | null>(null);

  let activeUnlisten: UnlistenFn | null = null;

  function stopProgressListener() {
    if (activeUnlisten) {
      activeUnlisten();
      activeUnlisten = null;
    }
  }

  onDestroy(() => {
    stopProgressListener();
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
    const chosen = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder for your new Vault",
    });
    if (typeof chosen !== "string" || !chosen) return;
    busy = true;
    try {
      const next = await api.setupVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  async function openExistingVault(title: string) {
    error = "";
    const chosen = await open({
      directory: true,
      multiple: false,
      title,
    });
    if (typeof chosen !== "string" || !chosen) return;
    busy = true;
    try {
      const next = await api.openExistingVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  async function runMigrationWithProgress(
    targetPath: string,
    runner: () => Promise<MigrationReport>,
  ) {
    error = "";
    busy = true;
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
      busy = false;
    }
  }

  async function startGuidedMigration() {
    error = "";
    const chosen = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder for your migrated Vault",
    });
    if (typeof chosen !== "string" || !chosen) return;
    await runMigrationWithProgress(chosen, () => api.runVaultMigration(chosen));
  }

  async function resumeMigration() {
    if (status.state !== "needs_migration_resume") return;
    await runMigrationWithProgress(status.vaultPath, () =>
      api.resumeVaultMigration(),
    );
  }

  function finishMigration() {
    if (!report) return;
    onready({ state: "ready", vaultPath: report.vaultPath });
  }
</script>

<div class="gate-shell">
  <section class="card gate-card">
    <div class="brand-line">
      <span class="mark" aria-hidden="true">◉</span>
      <span>Photo Coverage</span>
    </div>

    {#if migrating}
      <h1>Migrating to Vault…</h1>
      <p class="muted copy">
        Copying and verifying your database and photos into the Vault. Your
        legacy database and original files are left untouched.
      </p>
      {#if migrationTarget}
        <p class="path-box">{migrationTarget}</p>
      {/if}
      <div class="progress-block" role="status" aria-live="polite">
        {#if progress && progress.total > 0}
          <progress value={progress.completed} max={progress.total}></progress>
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
          <progress></progress>
          <p class="progress-summary">
            Preparing Vault and pre-migration safety copy…
          </p>
        {/if}
      </div>
    {:else if report}
      <h1>Vault migration complete</h1>
      <p class="muted copy">
        Your Vault is ready. Your legacy Application Support database and
        original external files were left untouched.
      </p>
      <p class="path-box">{report.vaultPath}</p>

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
          <h2>
            {report.missingFiles.length} missing
            {report.missingFiles.length === 1 ? "file" : "files"} skipped
          </h2>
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
        Photo Coverage keeps your live database, Inbox, and managed photos in
        one self-contained Vault folder that you control.
      </p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={createNewVault}
          disabled={busy}
        >
          {busy ? "Setting up…" : "Create new Vault…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={busy}
        >
          Open existing Vault…
        </button>
      </div>
    {:else if status.state === "missing_vault"}
      <h1>Vault not found</h1>
      <p class="muted copy">
        The configured Vault folder could not be opened. It may have been moved,
        renamed, or stored on a drive that is not connected. No new database was
        created.
      </p>
      <p class="path-box">{status.configuredPath}</p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={() => openExistingVault("Locate your Vault folder")}
          disabled={busy}
        >
          {busy ? "Opening…" : "Locate Vault…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={createNewVault}
          disabled={busy}
        >
          Create new Vault…
        </button>
      </div>
    {:else if status.state === "needs_migration"}
      <h1>Existing database found</h1>
      <p class="muted copy">
        Choose a folder for your self-contained Vault. Photo Coverage will save
        a pre-migration safety copy, copy your database into the Vault, and copy
        and verify your activity photos, student pictures, activity covers, and
        Enrolment faces without modifying your legacy database or original
        files.
      </p>
      <p class="path-box">{status.legacyDbPath}</p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={startGuidedMigration}
          disabled={busy}
        >
          Choose Vault folder & migrate…
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={busy}
        >
          Open existing Vault…
        </button>
      </div>
    {:else if status.state === "needs_migration_resume"}
      <h1>Resume Vault migration</h1>
      <p class="muted copy">
        A previous migration into this Vault was interrupted with
        {status.remainingCount} remaining
        {status.remainingCount === 1 ? "file" : "files"}. Resuming will copy
        only the remaining legacy files without duplicating already-migrated
        photos.
      </p>
      <p class="path-box">{status.vaultPath}</p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={resumeMigration}
          disabled={busy}
        >
          Resume migration
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose another Vault folder")}
          disabled={busy}
        >
          Open existing Vault…
        </button>
      </div>
    {/if}
  </section>
</div>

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
    gap: 0.45rem;
    font-weight: 700;
    font-size: 0.92rem;
    color: var(--muted);
  }

  .mark {
    color: var(--accent);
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
  }

  .missing-panel {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.9rem 1rem;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-2);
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
</style>
