<script lang="ts">
  import { onDestroy } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import {
    pruneSelection,
    selectRange,
    toggleSelectionGroup,
    toggleSelectionKey,
    type SelectionState,
  } from "$lib/photoSelection";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import PhotoSelectionBar from "./PhotoSelectionBar.svelte";
  import PhotoThumb from "./PhotoThumb.svelte";
  import StatusNotice from "./StatusNotice.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { taggedNames, taggedStudentIds } from "$lib/utils";

  let { photos, roster }: { photos: Photo[]; roster: RosterEntry[] } = $props();

  let selection = $state<SelectionState<number>>({
    selected: new Set(),
    anchor: null,
  });
  let shiftHeld = false;
  let exporting = $state(false);
  let notice = $state("");
  let lastExportFolder = $state<string | null>(null);
  let error = $state("");
  let lightbox = $state<{ groupKey: string; index: number } | null>(null);

  let selectedIds = $derived([...selection.selected]);

  let groups = $derived.by(() => {
    const rosterIds = new Set(roster.map((entry) => entry.studentId));
    const tagged = roster
      .map((entry) => ({
        key: `student-${entry.studentId}`,
        name: entry.name,
        photos: photos.filter((photo) =>
          taggedStudentIds(photo).includes(entry.studentId),
        ),
      }))
      .filter((group) => group.photos.length > 0);

    const offRoster = photos.filter((photo) => {
      const ids = taggedStudentIds(photo);
      return ids.length > 0 && ids.every((id) => !rosterIds.has(id));
    });
    if (offRoster.length > 0) {
      tagged.push({
        key: "off-roster",
        name: "Off-roster",
        photos: offRoster,
      });
    }

    const untagged = photos.filter(
      (photo) => taggedStudentIds(photo).length === 0,
    );
    if (untagged.length > 0) {
      tagged.push({ key: "untagged", name: "Untagged", photos: untagged });
    }
    return tagged;
  });

  $effect(() => {
    const available = new Set(photos.map((photo) => photo.id));
    const pruned = pruneSelection(selection, available);
    if (pruned) selection = pruned;
  });

  $effect(() => {
    if (selectedIds.length > 0) {
      document.documentElement.style.setProperty("--toast-bottom", "5.5rem");
    } else {
      document.documentElement.style.removeProperty("--toast-bottom");
    }
  });

  onDestroy(() => {
    document.documentElement.style.removeProperty("--toast-bottom");
  });

  let lightboxItems = $derived.by<LightboxItem[]>(() => {
    const active = lightbox;
    if (!active) return [];
    const group = groups.find((item) => item.key === active.groupKey);
    if (!group) return [];
    return group.photos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
      taggedNames: taggedNames(photo, roster),
    }));
  });

  function openLightbox(groupKey: string, index: number) {
    lightbox = { groupKey, index };
  }

  function isSelected(id: number): boolean {
    return selection.selected.has(id);
  }

  function toggle(id: number, groupPhotos?: Photo[]) {
    if (shiftHeld && groupPhotos && selection.anchor !== null) {
      const ordered = groupPhotos.map((photo) => photo.id);
      if (ordered.includes(selection.anchor)) {
        selection = selectRange(ordered, selection, id, true);
        shiftHeld = false;
        return;
      }
    }
    shiftHeld = false;
    selection = toggleSelectionKey(
      selection.selected,
      id,
      groupPhotos?.map((photo) => photo.id),
      selection.anchor,
    );
  }

  function allSelected(groupPhotos: Photo[]): boolean {
    return (
      groupPhotos.length > 0 &&
      groupPhotos.every((photo) => selection.selected.has(photo.id))
    );
  }

  function toggleGroup(groupPhotos: Photo[]) {
    selection = toggleSelectionGroup(
      selection.selected,
      groupPhotos.map((photo) => photo.id),
    );
  }

  function clearSelection() {
    selection = { selected: new Set(), anchor: null };
  }

  function dismissNotice() {
    notice = "";
    lastExportFolder = null;
  }

  async function revealExportFolder() {
    if (!lastExportFolder) return;
    error = "";
    try {
      await revealItemInDir(lastExportFolder);
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  async function exportSelected() {
    if (selectedIds.length === 0) return;
    error = "";
    let folder: string | string[] | null;
    try {
      folder = await open({
        directory: true,
        multiple: false,
        title: "Choose a folder for the selected photos",
      });
    } catch (cause) {
      error = errorMessage(cause);
      return;
    }
    if (typeof folder !== "string") return;

    exporting = true;
    notice = "";
    lastExportFolder = null;
    error = "";
    try {
      const result = await api.exportPhotos(selectedIds, folder);
      const count = result.copied === 1 ? "1 photo" : `${result.copied} photos`;
      notice = `Exported ${count} to the chosen folder.`;
      if (result.missing.length > 0) {
        notice += ` Skipped ${result.missing.length} missing ${
          result.missing.length === 1 ? "file" : "files"
        }: ${result.missing.join(", ")}.`;
      }
      lastExportFolder = folder;
      clearSelection();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      exporting = false;
    }
  }
</script>

{#if photos.length === 0}
  <div class="empty pile-empty">
    No photos yet. Drop a batch anywhere on this screen to add them.
  </div>
{:else}
  {#if error}
    <div class="banner-error alert-row" role="alert">
      <span>{error}</span>
      <button
        type="button"
        class="alert-dismiss"
        aria-label="Dismiss error"
        onclick={() => (error = "")}
      >
        ✕
      </button>
    </div>
  {/if}
  <StatusNotice message={notice} ondismiss={dismissNotice}>
    {#snippet actions()}
      {#if lastExportFolder}
        <button
          type="button"
          class="btn small"
          onclick={revealExportFolder}
        >
          Reveal in Finder
        </button>
      {/if}
    {/snippet}
  </StatusNotice>

  <div class="groups">
    {#each groups as group (group.key)}
      <section class="group" aria-labelledby={`sort-group-${group.key}`}>
        <header class="group-head">
          <div class="group-title">
            <h3 id={`sort-group-${group.key}`}>{group.name}</h3>
            <span class="group-count tabular-nums">
              {group.photos.length}
              {group.photos.length === 1 ? "photo" : "photos"}
            </span>
          </div>
          <button
            type="button"
            class="btn ghost small"
            aria-label={allSelected(group.photos)
              ? `Clear ${group.name} selection`
              : `Select all for ${group.name}`}
            onclick={() => toggleGroup(group.photos)}
          >
            {allSelected(group.photos) ? "Clear" : "Select all"}
          </button>
        </header>
        <div class="grid">
          {#each group.photos as photo, photoIndex (photo.id)}
            <figure class="tile" class:selected={isSelected(photo.id)}>
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="image-wrap"
                onmousedown={(event) => {
                  shiftHeld = event.shiftKey;
                }}
                ondblclick={() => openLightbox(group.key, photoIndex)}
              >
                <PhotoThumb
                  {photo}
                  ariaLabel={photo.fileName}
                  ariaPressed={isSelected(photo.id)}
                  onclick={() => toggle(photo.id, group.photos)}
                />
                <span class="check" aria-hidden="true">✓</span>
                <button
                  type="button"
                  class="zoom-btn"
                  aria-label={`View ${photo.fileName} full size`}
                  title="View full size"
                  onclick={(event) => {
                    event.stopPropagation();
                    openLightbox(group.key, photoIndex);
                  }}
                >
                  <svg
                    viewBox="0 0 16 16"
                    width="13"
                    height="13"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.75"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                  >
                    <circle cx="7" cy="7" r="4.5" />
                    <path d="M10.5 10.5 14 14" />
                  </svg>
                </button>
              </div>
              <figcaption title={photo.fileName}>{photo.fileName}</figcaption>
            </figure>
          {/each}
        </div>
      </section>
    {/each}
  </div>

  {#if selectedIds.length > 0}
    <PhotoSelectionBar
      count={selectedIds.length}
      ariaLabel="Export selected photos"
      disabled={exporting}
      hint="Shift-click to select a range"
      onclear={clearSelection}
    >
      <button
        type="button"
        class="btn primary"
        disabled={exporting}
        onclick={exportSelected}
      >
        {exporting ? "Exporting…" : `Export ${selectedIds.length} selected`}
      </button>
    </PhotoSelectionBar>
  {:else}
    <div class="export-bar" role="toolbar" aria-label="Export selected photos">
      <span class="muted">Click photos to select them.</span>
      <Tooltip text="Select at least one photo before exporting." focusable>
        <button type="button" class="btn primary" disabled>Export selected</button>
      </Tooltip>
    </div>
  {/if}
{/if}

{#if lightbox && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightbox.index}
    isSelected={(item) => isSelected(item.id)}
    ontoggleSelect={(item) => toggle(item.id)}
    onclose={() => (lightbox = null)}
  />
{/if}

<style>
  .alert-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.75rem;
  }

  .alert-dismiss {
    border: none;
    background: transparent;
    color: inherit;
    font-size: 0.8rem;
    font-weight: 700;
    min-width: 28px;
    min-height: 28px;
    border-radius: 6px;
    cursor: pointer;
    flex: none;
  }

  .alert-dismiss:hover {
    background: rgba(28, 31, 26, 0.08);
  }

  .groups {
    display: flex;
    flex-direction: column;
    gap: 1.4rem;
  }

  .group-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.5rem;
  }

  .group-title {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
  }

  .group-head h3 {
    margin: 0;
    font-size: 0.95rem;
  }

  .group-count {
    font-size: 0.76rem;
    font-weight: 600;
    color: var(--muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(134px, 1fr));
    gap: 0.7rem;
  }

  .tile {
    margin: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    transition:
      transform var(--motion) var(--ease),
      border-color var(--motion-fast) var(--ease),
      box-shadow var(--motion-fast) var(--ease);
  }

  @media (hover: hover) {
    .tile:hover {
      transform: translateY(-2px);
    }
  }

  .tile.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
    transform: scale(0.985);
  }

  .image-wrap {
    position: relative;
    aspect-ratio: 4 / 3;
    border-radius: 10px 10px 0 0;
    overflow: hidden;
  }

  .check {
    position: absolute;
    top: 0.35rem;
    left: 0.35rem;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 1.35rem;
    height: 1.35rem;
    border-radius: 50%;
    border: 1.5px solid var(--border-control);
    background: rgba(255, 253, 248, 0.9);
    color: transparent;
    font-size: 0.78rem;
    font-weight: 700;
    pointer-events: none;
  }

  .tile.selected .check {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
    animation: badge-pop var(--motion) var(--ease);
  }

  .zoom-btn {
    position: absolute;
    top: 0.35rem;
    right: 0.35rem;
    display: flex;
    align-items: center;
    justify-content: center;
    width: 1.75rem;
    height: 1.75rem;
    padding: 0;
    border: 1px solid rgba(255, 255, 255, 0.25);
    border-radius: 6px;
    background: rgba(28, 31, 26, 0.76);
    color: #fff;
    cursor: pointer;
    opacity: 0;
    transition: opacity var(--motion-fast) var(--ease);
  }

  .tile:hover .zoom-btn,
  .tile:focus-within .zoom-btn,
  .zoom-btn:focus-visible {
    opacity: 1;
  }

  .zoom-btn:hover {
    background: rgba(28, 31, 26, 0.92);
  }

  .zoom-btn:focus-visible {
    outline: 2px solid #8ee0c6;
    outline-offset: -2px;
  }

  @media (hover: none) {
    .zoom-btn {
      opacity: 1;
    }
  }

  @keyframes badge-pop {
    0% {
      transform: scale(0.5);
    }
    70% {
      transform: scale(1.12);
    }
    100% {
      transform: scale(1);
    }
  }

  figcaption {
    padding: 0.3rem 0.4rem;
    font-size: 0.72rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .export-bar {
    position: sticky;
    bottom: 1rem;
    z-index: 25;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-top: 1.25rem;
    padding: 0.7rem 0.9rem;
    background: rgba(255, 253, 249, 0.96);
    backdrop-filter: blur(10px);
    border: 1px solid var(--line);
    border-radius: 14px;
    box-shadow: var(--shadow);
  }

  .pile-empty {
    padding: 2rem 1.5rem;
  }
</style>
