<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    errorMessage,
    mediaUrl,
    type ExportOutcome,
    type UnassignedPhoto,
  } from "$lib/api";
  import { unassigned } from "$lib/unassigned.svelte";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "$lib/components/ActivityPickerModal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";

  let actionError = $state("");
  let notice = $state("");
  let lightboxIndex = $state<number | null>(null);
  let selectedIds = $state<Set<number>>(new Set());
  let anchorId = $state<number | null>(null);
  let pickerOpen = $state(false);
  let busy = $state(false);

  let orderedPhotos = $derived(unassigned.photos);

  let selectedOrderedIds = $derived(
    orderedPhotos
      .filter((photo) => selectedIds.has(photo.id))
      .map((photo) => photo.id),
  );

  let selectedCount = $derived(selectedOrderedIds.length);

  let lightboxItems = $derived<LightboxItem[]>(
    orderedPhotos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
    })),
  );

  $effect(() => {
    const valid = new Set(unassigned.photos.map((photo) => photo.id));
    let changed = false;
    const next = new Set<number>();
    for (const id of selectedIds) {
      if (valid.has(id)) {
        next.add(id);
      } else {
        changed = true;
      }
    }
    if (changed) {
      selectedIds = next;
    }
    if (anchorId !== null && !valid.has(anchorId)) {
      anchorId = null;
    }
  });

  function isSelected(id: number): boolean {
    return selectedIds.has(id);
  }

  function handleTileClick(photo: UnassignedPhoto, event: MouseEvent) {
    const id = photo.id;
    if (event.shiftKey && anchorId !== null) {
      const anchorIdx = orderedPhotos.findIndex(
        (entry) => entry.id === anchorId,
      );
      const targetIdx = orderedPhotos.findIndex((entry) => entry.id === id);
      if (anchorIdx >= 0 && targetIdx >= 0) {
        const start = Math.min(anchorIdx, targetIdx);
        const end = Math.max(anchorIdx, targetIdx);
        const next =
          event.metaKey || event.ctrlKey
            ? new Set(selectedIds)
            : new Set<number>();
        for (let i = start; i <= end; i += 1) {
          next.add(orderedPhotos[i].id);
        }
        selectedIds = next;
        return;
      }
    }

    if (event.metaKey || event.ctrlKey) {
      const next = new Set(selectedIds);
      if (next.has(id)) {
        next.delete(id);
        if (anchorId === id) {
          anchorId = orderedPhotos.find((entry) => next.has(entry.id))?.id ?? null;
        }
      } else {
        next.add(id);
        anchorId = id;
      }
      selectedIds = next;
      return;
    }

    selectedIds = new Set([id]);
    anchorId = id;
  }

  export function selectAll() {
    selectedIds = new Set(orderedPhotos.map((photo) => photo.id));
    anchorId = orderedPhotos[0]?.id ?? null;
  }

  export function clearSelection() {
    selectedIds = new Set();
    anchorId = null;
  }

  function openLightbox(photo: UnassignedPhoto) {
    const idx = orderedPhotos.findIndex((entry) => entry.id === photo.id);
    if (idx >= 0) lightboxIndex = idx;
  }

  function isLightboxItemSelected(lightItem: LightboxItem): boolean {
    return selectedIds.has(lightItem.id);
  }

  function toggleLightboxSelection(lightItem: LightboxItem) {
    const next = new Set(selectedIds);
    if (next.has(lightItem.id)) {
      next.delete(lightItem.id);
    } else {
      next.add(lightItem.id);
    }
    selectedIds = next;
    anchorId = lightItem.id;
  }

  async function reveal(photo: UnassignedPhoto) {
    if (!photo.exists) return;
    actionError = "";
    try {
      await revealItemInDir(photo.path);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  async function trashSingle(photo: UnassignedPhoto) {
    if (busy) return;
    busy = true;
    actionError = "";
    try {
      const trashed = await unassigned.trashPhotos([photo.id]);
      if (trashed === null) return;
      if (lightboxIndex !== null) {
        if (orderedPhotos.length === 0) {
          lightboxIndex = null;
        } else {
          lightboxIndex = Math.min(lightboxIndex, orderedPhotos.length - 1);
        }
      }
    } finally {
      busy = false;
    }
  }

  function handleLightboxTrash(lightItem: LightboxItem) {
    const match = orderedPhotos.find((entry) => entry.id === lightItem.id);
    if (match) void trashSingle(match);
  }

  async function assignSelectedToActivity(activity: PickedActivity) {
    if (selectedOrderedIds.length === 0 || busy) return;
    busy = true;
    actionError = "";
    notice = "";
    try {
      const assigned = await unassigned.assignToActivity(
        selectedOrderedIds,
        activity.id,
      );
      if (assigned !== null) {
        pickerOpen = false;
        clearSelection();
        notice = `Assigned ${assigned} ${assigned === 1 ? "photo" : "photos"} to ${activity.name}.`;
      }
    } finally {
      busy = false;
    }
  }

  function formatExportNotice(outcome: ExportOutcome): string {
    const photoWord = outcome.copied === 1 ? "photo" : "photos";
    if (outcome.copied > 0 && outcome.missing.length > 0) {
      return `Exported ${outcome.copied} ${photoWord} · ${outcome.missing.length} missing skipped.`;
    }
    if (outcome.copied > 0) {
      return `Exported ${outcome.copied} ${photoWord}.`;
    }
    if (outcome.missing.length > 0) {
      return `${outcome.missing.length} selected ${outcome.missing.length === 1 ? "file was" : "files were"} missing.`;
    }
    return "";
  }

  async function exportSelected() {
    if (selectedOrderedIds.length === 0 || busy) return;
    actionError = "";
    notice = "";
    const picked = await open({
      directory: true,
      multiple: false,
      title: "Choose export folder",
    });
    const destination = Array.isArray(picked) ? picked[0] : picked;
    if (!destination) return;

    busy = true;
    try {
      const outcome = await unassigned.exportPhotos(
        selectedOrderedIds,
        destination,
      );
      if (outcome) {
        notice = formatExportNotice(outcome);
      }
    } finally {
      busy = false;
    }
  }

  async function trashSelected() {
    if (selectedOrderedIds.length === 0 || busy) return;
    busy = true;
    actionError = "";
    notice = "";
    try {
      const trashed = await unassigned.trashPhotos(selectedOrderedIds);
      if (trashed !== null) {
        clearSelection();
        notice = `Moved ${trashed} ${trashed === 1 ? "photo" : "photos"} to Trash.`;
      }
    } finally {
      busy = false;
    }
  }
</script>

{#if unassigned.error}
  <p class="banner-error">{unassigned.error}</p>
{/if}
{#if actionError}
  <p class="banner-error">{actionError}</p>
{/if}
<StatusNotice message={notice} ondismiss={() => (notice = "")} />

{#if orderedPhotos.length > 0}
  <div class="subbar">
    <p class="muted">
      {orderedPhotos.length}
      {orderedPhotos.length === 1 ? "photo" : "photos"} waiting to be assigned.
    </p>
    <div class="subbar-actions">
      <button
        type="button"
        class="btn"
        disabled={busy || selectedCount === orderedPhotos.length}
        onclick={selectAll}
      >
        Select all
      </button>
      {#if selectedCount > 0}
        <button
          type="button"
          class="btn"
          disabled={busy}
          onclick={clearSelection}
        >
          Clear
        </button>
      {/if}
    </div>
  </div>
{/if}

{#if unassigned.loading}
  <p class="muted">Loading Unassigned photos…</p>
{:else if orderedPhotos.length === 0}
  <section class="empty card">
    <h2>No Unassigned photos</h2>
    <p class="muted">
      Photos moved out of Inbox without an activity stay safe in your Vault here
      until you assign them to an activity, export them, or move them to Trash.
    </p>
  </section>
{:else}
  <div class="pool" class:with-action-bar={selectedCount > 0}>
    <div class="grid">
      {#each orderedPhotos as photo (photo.id)}
        {@const selected = isSelected(photo.id)}
        <article class="tile card" class:selected class:missing={!photo.exists}>
          <button
            type="button"
            class="thumb-btn"
            aria-label={`Select ${photo.fileName}`}
            aria-pressed={selected}
            onclick={(event) => handleTileClick(photo, event)}
            ondblclick={() => openLightbox(photo)}
          >
            {#if photo.exists}
              <img
                src={mediaUrl(photo.path)}
                alt={photo.fileName}
                loading="lazy"
              />
            {:else}
              <div class="missing-placeholder">
                <span class="missing-badge">Missing file</span>
              </div>
            {/if}
            <span class="select-check" class:checked={selected} aria-hidden="true">
              {selected ? "✓" : ""}
            </span>
          </button>
          <div class="tile-foot">
            <span class="filename" title={photo.fileName}>{photo.fileName}</span>
            <div class="tile-actions">
              <button
                type="button"
                class="icon-btn"
                aria-label={`Preview ${photo.fileName}`}
                title="Preview full size"
                onclick={() => openLightbox(photo)}
              >
                Preview
              </button>
              <button
                type="button"
                class="icon-btn"
                aria-label={`Reveal ${photo.fileName} in Finder`}
                title={photo.exists ? "Reveal in Finder" : "File is missing"}
                disabled={!photo.exists}
                onclick={() => void reveal(photo)}
              >
                Reveal
              </button>
              <button
                type="button"
                class="icon-btn danger"
                aria-label={`Move ${photo.fileName} to Trash`}
                title="Move to Trash"
                onclick={() => void trashSingle(photo)}
              >
                Trash
              </button>
            </div>
          </div>
        </article>
      {/each}
    </div>
  </div>
{/if}

{#if selectedCount > 0}
  <div
    class="action-bar"
    role="toolbar"
    aria-label="Unassigned photo actions"
  >
    <div class="action-summary">
      <strong>
        {selectedCount} {selectedCount === 1 ? "photo" : "photos"} selected
      </strong>
      <button
        type="button"
        class="clear-link"
        disabled={busy}
        onclick={clearSelection}
      >
        Clear
      </button>
    </div>
    <div class="action-buttons">
      <button
        type="button"
        class="btn primary"
        disabled={busy}
        onclick={() => (pickerOpen = true)}
      >
        Assign to activity…
      </button>
      <button
        type="button"
        class="btn"
        disabled={busy}
        onclick={() => void exportSelected()}
      >
        Export
      </button>
      <button
        type="button"
        class="btn danger"
        disabled={busy}
        onclick={() => void trashSelected()}
      >
        Move to Trash
      </button>
    </div>
  </div>
{/if}

{#if pickerOpen}
  <ActivityPickerModal
    title="Assign to activity"
    subtitle={`Assigning ${selectedCount} ${selectedCount === 1 ? "photo" : "photos"} from Unassigned`}
    onselect={assignSelectedToActivity}
    onclose={() => (pickerOpen = false)}
  />
{/if}

{#if lightboxIndex !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxIndex}
    isSelected={isLightboxItemSelected}
    ontoggleSelect={toggleLightboxSelection}
    onclose={() => (lightboxIndex = null)}
    ontrash={handleLightboxTrash}
  />
{/if}

<style>
  .subbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  .subbar p {
    margin: 0;
    font-size: 0.9rem;
  }

  .subbar-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .empty {
    padding: 2.5rem 2rem;
    text-align: center;
  }

  .empty h2 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
  }

  .empty p {
    margin: 0 auto;
    max-width: 34rem;
    font-size: 0.92rem;
  }

  .pool.with-action-bar {
    padding-bottom: 5rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 0.9rem;
  }

  .tile {
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    border: 2px solid transparent;
    transition: border-color var(--motion-fast) var(--ease);
  }

  .tile.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .tile.missing {
    border-color: rgba(171, 67, 43, 0.35);
  }

  .tile.missing.selected {
    border-color: var(--accent);
  }

  .thumb-btn {
    position: relative;
    border: none;
    padding: 0;
    background: var(--surface-2);
    aspect-ratio: 4 / 3;
    width: 100%;
    overflow: hidden;
    cursor: pointer;
    display: block;
  }

  .thumb-btn img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .missing-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(171, 67, 43, 0.08);
    padding: 0.75rem;
  }

  .missing-badge {
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--danger);
    padding: 0.25rem 0.6rem;
    border-radius: 999px;
    background: rgba(255, 253, 249, 0.9);
    border: 1px solid rgba(171, 67, 43, 0.3);
  }

  .select-check {
    position: absolute;
    top: 0.45rem;
    left: 0.45rem;
    width: 1.35rem;
    height: 1.35rem;
    border-radius: 999px;
    border: 2px solid rgba(255, 255, 255, 0.9);
    background: rgba(28, 31, 26, 0.35);
    color: #fff;
    font-size: 0.78rem;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .select-check.checked {
    border-color: var(--accent);
    background: var(--accent);
  }

  .tile-foot {
    padding: 0.5rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .filename {
    font-size: 0.82rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tile-actions {
    display: flex;
    gap: 0.3rem;
  }

  .icon-btn {
    flex: 1;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    font-size: 0.74rem;
    font-weight: 600;
    padding: 0.25rem 0.35rem;
    border-radius: 7px;
    cursor: pointer;
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
  }

  .icon-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .icon-btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.28);
  }

  .icon-btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }

  .action-bar {
    position: sticky;
    bottom: 1rem;
    z-index: 20;
    margin-top: 1.25rem;
    padding: 0.75rem 1rem;
    border-radius: 14px;
    background: rgba(255, 253, 249, 0.96);
    backdrop-filter: blur(10px);
    border: 1px solid var(--line);
    box-shadow: 0 12px 32px rgba(28, 31, 26, 0.16);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .action-summary {
    display: inline-flex;
    align-items: center;
    gap: 0.75rem;
    font-size: 0.9rem;
  }

  .clear-link {
    border: none;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.2rem 0.35rem;
    border-radius: 6px;
  }

  .clear-link:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.06);
  }

  .action-buttons {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.32);
  }

  .btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
