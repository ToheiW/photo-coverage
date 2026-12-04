<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    errorMessage,
    type ExportOutcome,
    type UnassignedPhoto,
  } from "$lib/api";
  import {
    applySelectionClick,
    pruneSelection,
    toggleSelectionKey,
  } from "$lib/photoSelection";
  import { unassigned } from "$lib/unassigned.svelte";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "$lib/components/ActivityPickerModal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import PhotoSelectionBar from "$lib/components/PhotoSelectionBar.svelte";
  import PhotoTile from "$lib/components/PhotoTile.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";

  let actionError = $state("");
  let notice = $state("");
  let lightboxIndex = $state<number | null>(null);
  let selectedIds = $state<Set<number>>(new Set());
  let anchorId = $state<number | null>(null);
  let pickerOpen = $state(false);
  let busy = $state(false);

  let orderedPhotos = $derived(unassigned.photos);
  let orderedIds = $derived(orderedPhotos.map((photo) => photo.id));

  let selectedOrderedIds = $derived(
    orderedIds.filter((id) => selectedIds.has(id)),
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
    const pruned = pruneSelection(
      { selected: selectedIds, anchor: anchorId },
      valid,
    );
    if (pruned) {
      selectedIds = pruned.selected;
      anchorId = pruned.anchor;
    }
    if (orderedPhotos.length === 0) {
      lightboxIndex = null;
    } else if (lightboxIndex !== null && lightboxIndex >= orderedPhotos.length) {
      lightboxIndex = orderedPhotos.length - 1;
    }
  });

  function isSelected(id: number): boolean {
    return selectedIds.has(id);
  }

  function handleTileClick(photo: UnassignedPhoto, event: MouseEvent) {
    const next = applySelectionClick(
      orderedIds,
      { selected: selectedIds, anchor: anchorId },
      photo.id,
      event,
    );
    selectedIds = next.selected;
    anchorId = next.anchor;
  }

  function selectAll() {
    selectedIds = new Set(orderedIds);
    anchorId = orderedIds[0] ?? null;
  }

  function clearSelection() {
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
    const next = toggleSelectionKey(selectedIds, lightItem.id);
    selectedIds = next.selected;
    anchorId = next.anchor;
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
      if (assigned === null) {
        throw new Error(
          unassigned.error || "Could not assign photos to that activity.",
        );
      }
      pickerOpen = false;
      clearSelection();
      notice = `Assigned ${assigned} ${assigned === 1 ? "photo" : "photos"} to ${activity.name}.`;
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
  <div class="unassigned-view" class:with-action-bar={selectedCount > 0}>
    <div class="grid">
      {#each orderedPhotos as photo (photo.id)}
        <PhotoTile
          path={photo.path}
          fileName={photo.fileName}
          exists={photo.exists}
          selected={isSelected(photo.id)}
          disabled={busy}
          onselect={(event) => handleTileClick(photo, event)}
          onpreview={() => openLightbox(photo)}
          onreveal={() => void reveal(photo)}
          ontrash={() => void trashSingle(photo)}
        />
      {/each}
    </div>
  </div>
{/if}

{#if selectedCount > 0}
  <PhotoSelectionBar
    count={selectedCount}
    ariaLabel="Unassigned photo actions"
    disabled={busy}
    onclear={clearSelection}
  >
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
  </PhotoSelectionBar>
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

  .unassigned-view.with-action-bar {
    padding-bottom: 5rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 0.9rem;
  }

  .btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.32);
  }

  .btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
