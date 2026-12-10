<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    errorMessage,
    type ExportOutcome,
    type UnassignedPhoto,
  } from "$lib/api";
  import { inbox } from "$lib/inbox.svelte";
  import {
    applySelectionClick,
    pruneSelection,
    toggleSelectionKey,
  } from "$lib/photoSelection";
  import { unassigned } from "$lib/unassigned.svelte";
  import { isTypingTarget } from "$lib/utils";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "$lib/components/ActivityPickerModal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import PhotoSelectionBar from "$lib/components/PhotoSelectionBar.svelte";
  import PhotoTile from "$lib/components/PhotoTile.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";

  let {
    onopenInbox,
    onselectionchange,
  }: {
    onopenInbox?: () => void;
    onselectionchange?: (state: {
      selectedCount: number;
      totalCount: number;
      busy: boolean;
    }) => void;
  } = $props();

  let actionError = $state("");
  let notice = $state("");
  let noticeActivity = $state<PickedActivity | null>(null);
  let noticeRevealPath = $state<string | null>(null);
  let lightboxIndex = $state<number | null>(null);
  let selectedIds = $state<Set<number>>(new Set());
  let anchorId = $state<number | null>(null);
  let pickerOpen = $state(false);
  let busy = $state(false);
  let exporting = $state(false);
  let confirmingBulkTrash = $state(false);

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

  $effect(() => {
    void selectedCount;
    confirmingBulkTrash = false;
  });

  $effect(() => {
    onselectionchange?.({
      selectedCount,
      totalCount: orderedPhotos.length,
      busy,
    });
  });

  $effect(() => {
    if (typeof document === "undefined") return;
    if (selectedCount > 0) {
      document.documentElement.style.setProperty("--toast-bottom", "5.5rem");
      return () => {
        document.documentElement.style.removeProperty("--toast-bottom");
      };
    }
    document.documentElement.style.removeProperty("--toast-bottom");
  });

  function setNotice(
    message: string,
    opts?: { activity?: PickedActivity | null; revealPath?: string | null },
  ) {
    notice = message;
    noticeActivity = opts?.activity ?? null;
    noticeRevealPath = opts?.revealPath ?? null;
  }

  function clearNotice() {
    notice = "";
    noticeActivity = null;
    noticeRevealPath = null;
  }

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

  function toggleTileSelection(photo: UnassignedPhoto) {
    const next = toggleSelectionKey(
      selectedIds,
      photo.id,
      orderedIds,
      anchorId,
    );
    selectedIds = next.selected;
    anchorId = next.anchor;
  }

  export function selectAll() {
    selectedIds = new Set(orderedIds);
    anchorId = orderedIds[0] ?? null;
  }

  export function clearSelection() {
    selectedIds = new Set();
    anchorId = null;
    confirmingBulkTrash = false;
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.defaultPrevented || isTypingTarget(event.target)) return;
    if (
      typeof document !== "undefined" &&
      document.querySelector('[role="dialog"]') !== null
    ) {
      return;
    }

    const key = event.key.toLowerCase();
    if ((event.metaKey || event.ctrlKey) && !event.altKey && key === "a") {
      if (orderedIds.length === 0 || busy) return;
      event.preventDefault();
      selectAll();
      return;
    }

    if (event.key === "Escape") {
      if (confirmingBulkTrash) {
        event.preventDefault();
        confirmingBulkTrash = false;
      } else if (selectedCount > 0 && !busy) {
        event.preventDefault();
        clearSelection();
      }
      return;
    }

    if (
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey &&
      key === "a" &&
      selectedCount > 0 &&
      !busy
    ) {
      event.preventDefault();
      pickerOpen = true;
    }
  }

  function openLightbox(photo: UnassignedPhoto) {
    const idx = orderedPhotos.findIndex((entry) => entry.id === photo.id);
    if (idx >= 0) lightboxIndex = idx;
  }

  function isLightboxItemSelected(lightItem: LightboxItem): boolean {
    return selectedIds.has(lightItem.id);
  }

  function toggleLightboxSelection(lightItem: LightboxItem) {
    const next = toggleSelectionKey(
      selectedIds,
      lightItem.id,
      orderedIds,
      anchorId,
    );
    selectedIds = next.selected;
    anchorId = next.anchor;
  }

  function handleLightboxAssign(lightItem: LightboxItem) {
    selectedIds = new Set([lightItem.id]);
    anchorId = lightItem.id;
    lightboxIndex = null;
    pickerOpen = true;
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

  async function revealFolder(path: string) {
    actionError = "";
    try {
      await revealItemInDir(path);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  async function trashSingle(photo: UnassignedPhoto) {
    if (busy) return;
    busy = true;
    actionError = "";
    clearNotice();
    try {
      const trashed = await unassigned.trashPhotos([photo.id]);
      if (trashed === null) return;
      setNotice(`Moved ${photo.fileName} to macOS Trash.`);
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
    clearNotice();
    try {
      const assigned = await unassigned.assignToActivity(
        selectedOrderedIds,
        activity.id,
      );
      if (assigned === null) {
        const message =
          unassigned.error || "Could not assign photos to that activity.";
        unassigned.dismissError();
        throw new Error(message);
      }
      pickerOpen = false;
      clearSelection();
      setNotice(
        `Assigned ${assigned} ${assigned === 1 ? "photo" : "photos"} to ${activity.name}.`,
        { activity },
      );
    } finally {
      busy = false;
    }
  }

  function folderDisplayName(destination: string): string {
    const parts = destination.split(/[\\/]/).filter(Boolean);
    return parts[parts.length - 1] ?? destination;
  }

  function formatExportNotice(
    outcome: ExportOutcome,
    destination: string,
  ): string {
    const folder = folderDisplayName(destination);
    const photoWord = outcome.copied === 1 ? "photo" : "photos";
    if (outcome.copied > 0 && outcome.missing.length > 0) {
      return `Exported ${outcome.copied} ${photoWord} to ${folder} · ${outcome.missing.length} missing skipped. Originals stay in Unassigned.`;
    }
    if (outcome.copied > 0) {
      return `Exported ${outcome.copied} ${photoWord} to ${folder}. Originals stay in Unassigned.`;
    }
    if (outcome.missing.length > 0) {
      return `${outcome.missing.length} selected ${outcome.missing.length === 1 ? "file was" : "files were"} missing.`;
    }
    return "";
  }

  async function exportSelected() {
    if (selectedOrderedIds.length === 0 || busy) return;
    actionError = "";
    clearNotice();
    let picked: string | string[] | null = null;
    try {
      picked = await open({
        directory: true,
        multiple: false,
        title: "Choose export folder",
      });
    } catch (cause) {
      actionError = errorMessage(cause);
      return;
    }
    const destination = Array.isArray(picked) ? picked[0] : picked;
    if (!destination) return;

    busy = true;
    exporting = true;
    try {
      const outcome = await unassigned.exportPhotos(
        selectedOrderedIds,
        destination,
      );
      if (outcome) {
        setNotice(formatExportNotice(outcome, destination), {
          revealPath: outcome.copied > 0 ? destination : null,
        });
      }
    } finally {
      exporting = false;
      busy = false;
    }
  }

  function requestTrashSelected() {
    if (selectedOrderedIds.length === 0 || busy) return;
    if (selectedOrderedIds.length > 1 && !confirmingBulkTrash) {
      confirmingBulkTrash = true;
      return;
    }
    void trashSelected();
  }

  async function trashSelected() {
    if (selectedOrderedIds.length === 0 || busy) return;
    busy = true;
    confirmingBulkTrash = false;
    actionError = "";
    clearNotice();
    try {
      const trashed = await unassigned.trashPhotos(selectedOrderedIds);
      if (trashed !== null) {
        clearSelection();
        setNotice(
          `Moved ${trashed} ${trashed === 1 ? "photo" : "photos"} to macOS Trash.`,
        );
      }
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#if unassigned.error && orderedPhotos.length > 0}
  <div class="banner-error alert-banner" role="alert">
    <span>{unassigned.error}</span>
    <button
      type="button"
      class="error-dismiss"
      aria-label="Dismiss error"
      onclick={() => unassigned.dismissError()}
    >
      ✕
    </button>
  </div>
{/if}
{#if actionError}
  <div class="banner-error alert-banner" role="alert">
    <span>{actionError}</span>
    <button
      type="button"
      class="error-dismiss"
      aria-label="Dismiss error"
      onclick={() => (actionError = "")}
    >
      ✕
    </button>
  </div>
{/if}
<StatusNotice message={notice} ondismiss={clearNotice}>
  {#snippet actions()}
    {#if noticeActivity}
      <a class="btn small" href={`/activities/${noticeActivity.id}`}>
        Open activity
      </a>
    {:else if noticeRevealPath}
      <button
        type="button"
        class="btn small"
        onclick={() => noticeRevealPath && void revealFolder(noticeRevealPath)}
      >
        Reveal in Finder
      </button>
    {/if}
  {/snippet}
</StatusNotice>

{#if unassigned.loading}
  <p class="muted" role="status">Loading Unassigned photos…</p>
{:else if unassigned.error && orderedPhotos.length === 0}
  <section class="empty error-state" role="alert">
    <h2>Couldn't load Unassigned photos</h2>
    <p class="muted">{unassigned.error}</p>
    <div class="empty-actions">
      <button
        type="button"
        class="btn primary"
        onclick={() => void unassigned.load()}
      >
        Retry
      </button>
    </div>
  </section>
{:else if orderedPhotos.length === 0}
  <section class="empty">
    <h2>No Unassigned photos</h2>
    <p class="muted">
      Photos moved out of Inbox without an activity — and photos from deleted
      activities — stay safe in your Vault here until you assign them to an
      activity, export copies, or move them to Trash.
    </p>
    {#if inbox.count > 0 && onopenInbox}
      <div class="empty-actions">
        <button type="button" class="btn primary" onclick={onopenInbox}>
          Review Inbox ({inbox.count})
        </button>
      </div>
    {/if}
  </section>
{:else}
  <div class="unassigned-shell">
    {#if selectedCount > 0}
      <div class="selection-bar-slot">
        <PhotoSelectionBar
          count={selectedCount}
          ariaLabel="Unassigned photo actions"
          disabled={busy}
          hint="Shift-click for range · ⌘A all · Esc clear"
          onclear={clearSelection}
        >
          {#if confirmingBulkTrash}
            <span class="confirm-prompt">
              Move {selectedCount} photos to macOS Trash?
            </span>
            <button
              type="button"
              class="btn danger-solid"
              disabled={busy}
              onclick={() => void trashSelected()}
            >
              Confirm move to Trash
            </button>
            <button
              type="button"
              class="btn"
              disabled={busy}
              onclick={() => (confirmingBulkTrash = false)}
            >
              Cancel
            </button>
          {:else}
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
              {exporting ? "Exporting…" : "Export copies…"}
            </button>
            <button
              type="button"
              class="btn danger"
              disabled={busy}
              onclick={requestTrashSelected}
            >
              Move to Trash
            </button>
          {/if}
        </PhotoSelectionBar>
      </div>
    {/if}

    <div class="unassigned-view" class:with-action-bar={selectedCount > 0}>
      <div class="grid">
        {#each orderedPhotos as photo (photo.id)}
          <PhotoTile
            path={photo.path}
            fileName={photo.fileName}
            exists={photo.exists}
            meta={photo.exists ? "In Vault · Unassigned" : "File missing from Vault"}
            selected={isSelected(photo.id)}
            disabled={busy}
            onselect={(event) => handleTileClick(photo, event)}
            ontoggle={() => toggleTileSelection(photo)}
            onpreview={() => openLightbox(photo)}
            onreveal={() => void reveal(photo)}
            ontrash={() => void trashSingle(photo)}
          />
        {/each}
      </div>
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
    {busy}
    isSelected={isLightboxItemSelected}
    ontoggleSelect={toggleLightboxSelection}
    actionLabel="Assign to activity…"
    onaction={handleLightboxAssign}
    onclose={() => (lightboxIndex = null)}
    ontrash={handleLightboxTrash}
  />
{/if}

<style>
  .alert-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0 0 0.75rem;
  }

  .error-dismiss {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    min-height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 0.8rem;
    cursor: pointer;
    opacity: 0.8;
  }

  .error-dismiss:hover {
    opacity: 1;
    background: rgba(171, 67, 43, 0.12);
  }

  .empty h2 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
    color: var(--ink);
  }

  .empty p {
    margin: 0 auto;
    max-width: 34rem;
    font-size: 0.92rem;
  }

  .empty-actions {
    margin-top: 1.1rem;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .unassigned-shell {
    display: flex;
    flex-direction: column;
  }

  .selection-bar-slot {
    order: 2;
    position: sticky;
    bottom: 1rem;
    z-index: 25;
  }

  .unassigned-view {
    order: 1;
  }

  .unassigned-view.with-action-bar {
    padding-bottom: 1rem;
  }

  .confirm-prompt {
    font-size: 0.86rem;
    font-weight: 600;
    color: var(--danger);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 0.9rem;
  }
</style>
