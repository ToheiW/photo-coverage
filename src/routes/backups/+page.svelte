<script lang="ts">
  import { onMount } from "svelte";
  import { goto } from "$app/navigation";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, errorMessage, type BackupInfo } from "$lib/api";
  import Modal from "$lib/components/Modal.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";
  import Tooltip from "$lib/components/Tooltip.svelte";

  let dir = $state("");
  let backups = $state<BackupInfo[]>([]);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state("");
  let notice = $state("");
  let restoreTarget = $state<BackupInfo | null>(null);
  let restoring = $state(false);

  async function reload() {
    try {
      const data = await api.listBackups();
      dir = data.dir;
      backups = data.backups;
      error = "";
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  async function backupNow() {
    busy = true;
    error = "";
    notice = "";
    try {
      const made = await api.backupNow();
      notice = `Backup saved (${formatSize(made.sizeBytes)}).`;
      await reload();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  function reveal() {
    if (!dir) return;
    revealItemInDir(dir).catch((cause) => (error = errorMessage(cause)));
  }

  async function restore() {
    if (!restoreTarget) return;
    restoring = true;
    error = "";
    try {
      await api.restoreBackup(restoreTarget.fileName);
      await goto("/activities");
      window.location.reload();
    } catch (cause) {
      error = errorMessage(cause);
      restoring = false;
      restoreTarget = null;
    }
  }

  function formatDate(ms: number): string {
    return new Date(ms).toLocaleString(undefined, {
      dateStyle: "medium",
      timeStyle: "short",
    });
  }

  function formatSize(bytes: number): string {
    if (bytes >= 1024 * 1024) {
      return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
    }
    return `${Math.max(1, Math.round(bytes / 1024))} KB`;
  }

  onMount(reload);
</script>

<div class="page-head">
  <div>
    <h1>Backups</h1>
    <p class="muted">
      A copy is saved when the app opens each day, and the last 14 are kept.
      Restoring asks first and snapshots your current data.
    </p>
    <p class="muted">
      Backups include students, activities, counts, tags and settings. Photo
      files and face vectors are not included.
    </p>
  </div>
  <div class="actions">
    <button class="btn" type="button" onclick={reveal} disabled={!dir}>
      Reveal folder
    </button>
    <Tooltip text="Saves app data only. Photo files and face vectors are not included.">
      <button
        class="btn primary"
        type="button"
        onclick={backupNow}
        disabled={busy}
      >
        {busy ? "Backing up…" : "Back up now"}
      </button>
    </Tooltip>
  </div>
</div>

{#if error}
  <p class="banner-error">{error}</p>
{/if}
<StatusNotice message={notice} ondismiss={() => (notice = "")} />

{#if dir}
  <p class="folder muted">{dir}</p>
{/if}

{#if loading}
  <p class="muted">Loading…</p>
{:else if backups.length === 0}
  <div class="empty">
    <p>No backups yet.</p>
    <button class="btn primary" type="button" onclick={backupNow}>
      Make the first backup
    </button>
  </div>
{:else}
  <ul class="card list">
    {#each backups as backup (backup.fileName)}
      <li class="row">
        <div class="when">
          <span class="when-date">{formatDate(backup.modifiedMs)}</span>
          <span class="muted">
            {backup.fileName} · {formatSize(backup.sizeBytes)}
          </span>
        </div>
        <button
          class="btn small"
          type="button"
          onclick={() => (restoreTarget = backup)}
        >
          Restore
        </button>
      </li>
    {/each}
  </ul>
{/if}

{#if restoreTarget}
  <Modal
    title="Restore this backup?"
    onclose={() => {
      if (!restoring) restoreTarget = null;
    }}
  >
    <p class="muted restore-copy">
      Everything — students, activities, counts and tags — will be replaced with
      the backup from {formatDate(restoreTarget.modifiedMs)}. Your current data
      is saved as a fresh backup first, then the app reloads.
    </p>
    <div class="restore-actions">
      <button
        class="btn"
        type="button"
        onclick={() => (restoreTarget = null)}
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

<style>
  .folder {
    margin: -0.4rem 0 1rem;
    font-size: 0.78rem;
    word-break: break-all;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
  }

  .list li + li {
    border-top: 1px solid var(--line);
  }

  .row {
    padding: 0.7rem 1rem;
    justify-content: space-between;
  }

  .when {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }

  .when-date {
    font-weight: 600;
    font-size: 0.92rem;
  }

  .when .muted {
    font-size: 0.74rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .restore-copy {
    margin: 0 0 1.2rem;
    line-height: 1.55;
  }

  .restore-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.6rem;
  }
</style>
