<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, errorMessage, type BackupInfo } from "$lib/api";
  import Modal from "$lib/components/Modal.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";

  const RETAIN_LIMIT = 14;
  const RESTORE_NOTICE_KEY = "photo-coverage:post-restore-notice";

  let dir = $state("");
  let vaultPath = $state("");
  let backups = $state<BackupInfo[]>([]);
  let loading = $state(true);
  let refreshing = $state(false);
  let busy = $state(false);
  let switchingVault = $state(false);
  let restoring = $state(false);

  let error = $state("");
  let backupsLoadError = $state("");
  let vaultLoadError = $state("");
  let notice = $state("");
  let noticeSticky = $state(false);

  let restoreTarget = $state<BackupInfo | null>(null);
  let restoreError = $state("");

  let pendingVaultPath = $state<string | null>(null);
  let vaultSwitchError = $state("");

  const actionLocked = $derived(busy || restoring || switchingVault);
  const latestBackup = $derived(backups[0] ?? null);

  async function reload(options: { manual?: boolean } = {}) {
    if (options.manual) refreshing = true;
    try {
      const [backupsResult, vaultResult] = await Promise.allSettled([
        api.listBackups(),
        api.getVaultStatus(),
      ]);

      if (backupsResult.status === "fulfilled") {
        dir = backupsResult.value.dir;
        backups = backupsResult.value.backups;
        backupsLoadError = "";
      } else {
        backupsLoadError = errorMessage(backupsResult.reason);
      }

      if (vaultResult.status === "fulfilled") {
        vaultPath =
          vaultResult.value.state === "ready"
            ? vaultResult.value.vaultPath
            : "";
        vaultLoadError = "";
      } else {
        vaultLoadError = errorMessage(vaultResult.reason);
      }
    } finally {
      loading = false;
      refreshing = false;
    }
  }

  async function backupNow() {
    if (actionLocked) return;
    busy = true;
    error = "";
    notice = "";
    noticeSticky = false;
    try {
      const made = await api.backupNow();
      try {
        const refreshed = await api.listBackups();
        dir = refreshed.dir;
        backups = refreshed.backups;
        backupsLoadError = "";
        notice = `Backup saved (${formatSize(made.sizeBytes)}).`;
      } catch {
        backups = [
          made,
          ...backups.filter((item) => item.fileName !== made.fileName),
        ];
        notice = `Backup saved (${formatSize(made.sizeBytes)}). The list could not be refreshed automatically.`;
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  function reveal() {
    if (!dir || actionLocked) return;
    error = "";
    revealItemInDir(dir).catch((cause) => {
      error =
        backups.length === 0
          ? "Could not open the backups folder yet. Create a backup first, or check Documents permissions."
          : errorMessage(cause);
    });
  }

  function revealVault() {
    if (!vaultPath || actionLocked) return;
    error = "";
    revealItemInDir(vaultPath).catch((cause) => {
      error = errorMessage(cause);
    });
  }

  async function chooseVault() {
    if (actionLocked) return;
    error = "";
    notice = "";
    noticeSticky = false;
    vaultSwitchError = "";
    try {
      const chosen = await open({
        directory: true,
        multiple: false,
        title: "Locate a Vault folder",
      });
      if (typeof chosen !== "string" || !chosen) return;
      if (chosen === vaultPath) {
        notice = "That folder is already your active Vault.";
        noticeSticky = false;
        return;
      }
      pendingVaultPath = chosen;
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  function formatVaultSwitchError(cause: unknown): string {
    const message = errorMessage(cause);
    const lower = message.toLowerCase();
    if (
      (lower.includes("vault.db") || lower.includes("valid")) &&
      !lower.includes("finder")
    ) {
      return `${message} To move your Vault, move your existing Vault folder in Finder first, then locate it here.`;
    }
    return message;
  }

  async function confirmSwitchVault() {
    if (!pendingVaultPath || switchingVault) return;
    switchingVault = true;
    vaultSwitchError = "";
    error = "";
    try {
      await api.openExistingVault(pendingVaultPath);
      await goto("/activities");
      window.location.reload();
    } catch (cause) {
      vaultSwitchError = formatVaultSwitchError(cause);
      switchingVault = false;
    }
  }

  function openRestoreModal(backup: BackupInfo) {
    if (actionLocked) return;
    restoreError = "";
    restoreTarget = backup;
  }

  async function restore() {
    if (!restoreTarget || restoring) return;
    restoring = true;
    restoreError = "";
    error = "";
    const restoredDate = formatDate(restoreTarget.modifiedMs);
    try {
      await api.restoreBackup(restoreTarget.fileName);
      try {
        sessionStorage.setItem(
          RESTORE_NOTICE_KEY,
          `Restored backup from ${restoredDate}. A fresh safety backup of your previous data was taken first.`,
        );
      } catch {
        // Ignore storage errors in restricted contexts.
      }
      window.location.reload();
    } catch (cause) {
      restoreError = errorMessage(cause);
      restoring = false;
    }
  }

  function formatDate(ms: number): string {
    if (!ms || !Number.isFinite(ms)) return "Unknown date";
    return new Date(ms).toLocaleString(undefined, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  }

  function formatRelativeDay(ms: number): string {
    if (!ms || !Number.isFinite(ms)) return "";
    const now = new Date();
    const date = new Date(ms);
    const startOfToday = new Date(
      now.getFullYear(),
      now.getMonth(),
      now.getDate(),
    ).getTime();
    const startOfDate = new Date(
      date.getFullYear(),
      date.getMonth(),
      date.getDate(),
    ).getTime();
    const diffDays = Math.round((startOfToday - startOfDate) / 86_400_000);
    if (diffDays < 0) return "";
    if (diffDays === 0) return "Today";
    if (diffDays === 1) return "Yesterday";
    if (diffDays < 30) return `${diffDays} days ago`;
    const months = Math.floor(diffDays / 30);
    return months === 1 ? "1 month ago" : `${months} months ago`;
  }

  function formatSize(bytes: number): string {
    if (bytes >= 1024 * 1024) {
      return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }

  function canBackgroundRefresh(): boolean {
    return (
      !loading &&
      !refreshing &&
      !actionLocked &&
      !restoreTarget &&
      !pendingVaultPath
    );
  }

  function handleWindowFocus() {
    if (canBackgroundRefresh()) {
      void reload();
    }
  }

  function handleVisibilityChange() {
    if (document.visibilityState === "visible" && canBackgroundRefresh()) {
      void reload();
    }
  }

  onMount(() => {
    try {
      const postRestore = sessionStorage.getItem(RESTORE_NOTICE_KEY);
      if (postRestore) {
        sessionStorage.removeItem(RESTORE_NOTICE_KEY);
        notice = postRestore;
        noticeSticky = true;
      }
    } catch {
      // Ignore storage errors in restricted contexts.
    }
    void reload();
  });
</script>

<svelte:window onfocus={handleWindowFocus} />
<svelte:document onvisibilitychange={handleVisibilityChange} />

<header class="page-head">
  <div class="head-copy">
    <h1>Backups & Vault</h1>
    <div class="status-strip" role="status" aria-live="polite">
      {#if loading}
        <span class="status-item muted">Checking backup status…</span>
      {:else if backupsLoadError}
        <span class="status-item status-warn">Backup status unavailable</span>
      {:else if latestBackup}
        <span class="status-item status-ok tabular-nums">
          Last backup: {formatRelativeDay(latestBackup.modifiedMs)
            ? `${formatRelativeDay(latestBackup.modifiedMs)}, `
            : ""}{formatDate(latestBackup.modifiedMs)} ({backups.length} of {RETAIN_LIMIT}
          kept)
        </span>
      {:else}
        <span class="status-item status-warn tabular-nums">
          No backups yet (0 of {RETAIN_LIMIT} kept)
        </span>
      {/if}

      <span class="status-sep" aria-hidden="true">·</span>
      <span class="status-item">All Semesters</span>
      <span class="status-sep" aria-hidden="true">·</span>

      {#if loading && !vaultPath}
        <span class="status-item muted">Checking Vault…</span>
      {:else if vaultLoadError}
        <span class="status-item status-warn">Vault status unavailable</span>
      {:else if vaultPath}
        <span class="status-item status-ok">Vault connected</span>
      {:else}
        <span class="status-item muted">Vault not connected</span>
      {/if}
    </div>
  </div>
</header>

{#if error}
  <div class="banner-error alert-banner" role="alert">
    <span>{error}</span>
    <button
      type="button"
      class="error-dismiss"
      aria-label="Dismiss error"
      onclick={() => (error = "")}
    >
      ✕
    </button>
  </div>
{/if}

<StatusNotice
  message={notice}
  duration={noticeSticky ? 0 : 5000}
  ondismiss={() => {
    notice = "";
    noticeSticky = false;
  }}
>
  {#snippet actions()}
    {#if noticeSticky}
      <a class="btn small" href="/activities">Go to Activities</a>
    {/if}
  {/snippet}
</StatusNotice>

<div class="sections">
  <section class="card section-card vault-card" aria-labelledby="vault-heading">
    <div class="section-head">
      <div class="vault-info">
        <h2 id="vault-heading">Vault</h2>
        <p class="muted section-copy">
          Your Live database, Inbox, and managed photos live inside this folder.
          To back up your photos too, include this Vault folder in Time Machine
          or copy it to an external drive.
        </p>
      </div>
      <div class="actions">
        <button
          class="btn"
          type="button"
          onclick={revealVault}
          disabled={!vaultPath || actionLocked}
        >
          Reveal Vault in Finder
        </button>
        <button
          class="btn"
          type="button"
          onclick={chooseVault}
          disabled={actionLocked}
        >
          {switchingVault ? "Switching…" : "Locate / Switch Vault…"}
        </button>
      </div>
    </div>

    {#if loading && !vaultPath}
      <p class="path-box path-placeholder" role="status" aria-live="polite">
        Loading Vault location…
      </p>
    {:else if vaultLoadError}
      <div class="inline-error" role="alert">
        <span>{vaultLoadError}</span>
        <button
          class="btn small"
          type="button"
          onclick={() => void reload({ manual: true })}
          disabled={refreshing || actionLocked}
        >
          Retry
        </button>
      </div>
    {:else if vaultPath}
      <p class="path-box">{vaultPath}</p>
    {/if}

    <p class="muted vault-hint">
      To move your Vault, move the folder in Finder first, then locate it here.
    </p>
  </section>

  <section
    class="card section-card backups-section"
    aria-labelledby="backups-heading"
    aria-busy={loading}
  >
    <div class="section-head">
      <div class="section-info">
        <h2 id="backups-heading">Database backups</h2>
        <p class="muted section-copy">
          An automatic backup is taken on launch once a day (when the latest is
          24+ hours old), keeping the newest {RETAIN_LIMIT}. Backups cover all
          Semesters in your Live database — students, activities, counts, tags,
          Report selections, and Done sign-offs. Photo files and face vectors
          are not included.
        </p>
      </div>
      <div class="actions">
        <button
          class="btn"
          type="button"
          onclick={() => void reload({ manual: true })}
          disabled={loading || refreshing || actionLocked}
        >
          {refreshing ? "Refreshing…" : "Refresh"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={reveal}
          disabled={!dir || backups.length === 0 || actionLocked}
          title={backups.length === 0
            ? "Create a backup first to open the backups folder"
            : undefined}
        >
          Reveal Backups in Finder
        </button>
        <button
          class="btn primary"
          type="button"
          onclick={backupNow}
          disabled={actionLocked}
        >
          {busy ? "Backing up…" : "Back up now"}
        </button>
      </div>
    </div>

    {#if loading && !dir}
      <p class="path-box path-placeholder" role="status" aria-live="polite">
        Loading backup folder…
      </p>
    {:else if dir}
      <p class="path-box">{dir}</p>
    {/if}

    {#if loading}
      <p class="muted loading-state" role="status" aria-live="polite">
        Loading backups…
      </p>
    {:else if backupsLoadError}
      <div class="load-error" role="alert">
        <p class="load-error-title">Could not load backups</p>
        <p class="muted load-error-detail">{backupsLoadError}</p>
        <button
          class="btn"
          type="button"
          onclick={() => void reload({ manual: true })}
          disabled={refreshing || actionLocked}
        >
          {refreshing ? "Retrying…" : "Retry"}
        </button>
      </div>
    {:else if backups.length === 0}
      <div class="empty">
        <p>No backups yet.</p>
        <button
          class="btn primary"
          type="button"
          onclick={backupNow}
          disabled={actionLocked}
        >
          {busy ? "Backing up…" : "Make the first backup"}
        </button>
      </div>
    {:else}
      <ul class="list">
        {#each backups as backup, index (backup.fileName)}
          <li class="row">
            <div class="when">
              <div class="when-head">
                <span class="when-date tabular-nums">
                  {formatDate(backup.modifiedMs)}
                </span>
                {#if index === 0}
                  <span class="latest-badge">Latest</span>
                {/if}
                {#if formatRelativeDay(backup.modifiedMs)}
                  <span class="when-age muted tabular-nums">
                    {formatRelativeDay(backup.modifiedMs)}
                  </span>
                {/if}
              </div>
              <div class="when-meta muted tabular-nums">
                <span>{formatSize(backup.sizeBytes)}</span>
                <span aria-hidden="true">·</span>
                <span class="file-name">{backup.fileName}</span>
              </div>
            </div>
            <button
              class="btn restore-btn"
              type="button"
              aria-label={`Restore backup from ${formatDate(backup.modifiedMs)}`}
              onclick={() => openRestoreModal(backup)}
              disabled={actionLocked}
            >
              Restore
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
</div>

{#if restoreTarget}
  <Modal
    title="Restore this backup?"
    dismissible={!restoring}
    onclose={() => {
      if (!restoring) {
        restoreTarget = null;
        restoreError = "";
      }
    }}
  >
    <div class="backup-summary">
      <div class="backup-summary-date tabular-nums">
        {formatDate(restoreTarget.modifiedMs)}
        {#if formatRelativeDay(restoreTarget.modifiedMs)}
          <span class="muted">
            ({formatRelativeDay(restoreTarget.modifiedMs)})
          </span>
        {/if}
      </div>
      <div class="backup-summary-meta muted tabular-nums">
        {formatSize(restoreTarget.sizeBytes)} · {restoreTarget.fileName}
      </div>
    </div>

    <div class="reassurance-note">
      <strong>Your classroom photos in the Vault and Inbox are never deleted.</strong>
      <span>
        Photos added after this backup stay safe on disk; photos moved to Trash
        since then will show as missing.
      </span>
    </div>

    <p class="muted modal-copy">
      Your Live database across all Semesters — students, activities, counts,
      tags, Report selections, and Done sign-offs — will be replaced with this
      backup.
    </p>
    <p class="muted modal-copy">
      Face matching data will reset and Analysis jobs will need to run again. A
      fresh safety backup of your current data is taken first, then the app
      reloads.
    </p>

    {#if restoreError}
      <p class="banner-error modal-error" role="alert">{restoreError}</p>
    {/if}

    <div class="modal-actions">
      <button
        class="btn"
        type="button"
        onclick={() => {
          restoreTarget = null;
          restoreError = "";
        }}
        disabled={restoring}
      >
        Cancel
      </button>
      <button
        class="btn danger-solid"
        type="button"
        onclick={restore}
        disabled={restoring}
      >
        {restoring ? "Restoring…" : "Restore backup"}
      </button>
    </div>
  </Modal>
{/if}

{#if pendingVaultPath}
  <Modal
    title="Switch to this Vault?"
    dismissible={!switchingVault}
    onclose={() => {
      if (!switchingVault) {
        pendingVaultPath = null;
        vaultSwitchError = "";
      }
    }}
  >
    <p class="muted modal-copy">
      Photo Coverage will pause any active Analysis jobs, open the Live database
      and managed photos in this folder, and reload. Your current Vault folder
      stays untouched on disk.
    </p>

    <p class="path-box modal-path">{pendingVaultPath}</p>

    {#if vaultSwitchError}
      <p class="banner-error modal-error" role="alert">{vaultSwitchError}</p>
    {/if}

    <div class="modal-actions">
      <button
        class="btn"
        type="button"
        onclick={() => {
          pendingVaultPath = null;
          vaultSwitchError = "";
        }}
        disabled={switchingVault}
      >
        Cancel
      </button>
      <button
        class="btn primary"
        type="button"
        onclick={confirmSwitchVault}
        disabled={switchingVault}
      >
        {switchingVault ? "Switching…" : "Switch Vault"}
      </button>
    </div>
  </Modal>
{/if}

<style>
  .head-copy {
    flex: 1 1 320px;
    max-width: 100%;
  }

  .status-strip {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-top: 0.5rem;
    padding: 0.45rem 0.8rem;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface);
    font-size: 0.84rem;
  }

  .status-item {
    font-weight: 500;
  }

  .status-ok {
    color: var(--accent-dark);
    font-weight: 600;
  }

  .status-warn {
    color: var(--warn);
    font-weight: 600;
  }

  .status-sep {
    color: var(--muted);
  }

  .alert-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0 0 1rem;
  }

  .error-dismiss {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    min-height: 32px;
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
    padding: 0.15rem 0.35rem;
    border-radius: 6px;
  }

  .error-dismiss:hover {
    background: rgba(171, 67, 43, 0.12);
  }

  .sections {
    display: flex;
    flex-direction: column;
    gap: 1.25rem;
  }

  .section-card {
    padding: 1.15rem 1.25rem;
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .section-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .vault-info,
  .section-info {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    flex: 1 1 320px;
    min-width: 0;
    max-width: 65ch;
  }

  .section-head h2 {
    margin: 0;
    font-size: 1.05rem;
  }

  .section-copy {
    margin: 0;
    font-size: 0.86rem;
    line-height: 1.5;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .path-box {
    margin: 0;
    min-height: 2.55rem;
    padding: 0.6rem 0.85rem;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8rem;
    color: var(--ink);
    word-break: break-all;
  }

  .path-placeholder {
    color: var(--muted);
    font-family: inherit;
  }

  .vault-hint {
    margin: 0;
    font-size: 0.82rem;
  }

  .inline-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.6rem 0.85rem;
    border-radius: 8px;
    border: 1px solid var(--danger-line);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 0.85rem;
  }

  .loading-state {
    margin: 0.25rem 0 0;
    padding: 1.25rem 0;
  }

  .load-error {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.5rem;
    padding: 1rem 1.1rem;
    border-radius: 10px;
    border: 1px solid var(--danger-line);
    background: var(--danger-soft);
  }

  .load-error-title {
    margin: 0;
    font-weight: 600;
    color: var(--danger);
    font-size: 0.92rem;
  }

  .load-error-detail {
    margin: 0;
    color: var(--ink);
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 10px;
    overflow: hidden;
  }

  .list li + li {
    border-top: 1px solid var(--line);
  }

  .list .row {
    padding: 0.7rem 0.95rem;
    justify-content: space-between;
    transition: background var(--motion-fast) var(--ease);
  }

  .list .row:hover {
    background: var(--surface-2);
  }

  .when {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    min-width: 0;
  }

  .when-head {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .when-date {
    font-weight: 600;
    font-size: 0.92rem;
  }

  .latest-badge {
    display: inline-flex;
    align-items: center;
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    background: var(--accent-soft);
    border: 1px solid var(--accent-line);
    color: var(--accent-dark);
    font-size: 0.72rem;
    font-weight: 700;
    line-height: 1.3;
  }

  .when-age {
    font-size: 0.8rem;
  }

  .when-meta {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.76rem;
    min-width: 0;
  }

  .file-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .restore-btn {
    min-height: 32px;
    padding: 0.35rem 0.75rem;
    font-size: 0.84rem;
    flex: none;
  }

  .backup-summary {
    padding: 0.7rem 0.85rem;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    margin-bottom: 0.85rem;
  }

  .backup-summary-date {
    font-weight: 600;
    font-size: 0.92rem;
  }

  .backup-summary-meta {
    margin-top: 0.15rem;
    font-size: 0.78rem;
    word-break: break-all;
  }

  .reassurance-note {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.7rem 0.85rem;
    border-radius: 10px;
    border: 1px solid var(--accent-line);
    background: var(--accent-soft);
    color: var(--accent-dark);
    font-size: 0.86rem;
    line-height: 1.45;
    margin-bottom: 0.85rem;
  }

  .modal-copy {
    margin: 0 0 0.85rem;
    line-height: 1.55;
  }

  .modal-path {
    margin-bottom: 0.95rem;
  }

  .modal-error {
    margin: 0 0 0.95rem;
  }

  .modal-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
    margin-top: 0.25rem;
  }
</style>
