<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import PhotoThumb from "./PhotoThumb.svelte";
  import StatusNotice from "./StatusNotice.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { taggedStudentIds } from "$lib/utils";

  let { photos, roster }: { photos: Photo[]; roster: RosterEntry[] } = $props();

  let selected = $state<number[]>([]);
  let exporting = $state(false);
  let notice = $state("");
  let lastExportFolder = $state<string | null>(null);
  let error = $state("");
  let lightbox = $state<{ groupKey: string; index: number } | null>(null);

  let groups = $derived.by(() => {
    const tagged = roster
      .map((entry) => ({
        key: `student-${entry.studentId}`,
        name: entry.name,
        photos: photos.filter((photo) =>
          taggedStudentIds(photo).includes(entry.studentId),
        ),
      }))
      .filter((group) => group.photos.length > 0);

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
    if (selected.some((id) => !available.has(id))) {
      selected = selected.filter((id) => available.has(id));
    }
  });

  function taggedNames(photo: Photo): string[] {
    const ids = new Set(taggedStudentIds(photo));
    return roster.filter((entry) => ids.has(entry.studentId)).map((entry) => entry.name);
  }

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
      taggedNames: taggedNames(photo),
    }));
  });

  function openLightbox(groupKey: string, index: number) {
    lightbox = { groupKey, index };
  }

  function onThumbKeydown(
    event: KeyboardEvent,
    groupKey: string,
    index: number,
  ) {
    if (event.key === " ") {
      event.preventDefault();
      openLightbox(groupKey, index);
    }
  }

  function isSelected(id: number): boolean {
    return selected.includes(id);
  }

  function toggle(id: number) {
    selected = isSelected(id)
      ? selected.filter((value) => value !== id)
      : [...selected, id];
  }

  function allSelected(groupPhotos: Photo[]): boolean {
    return (
      groupPhotos.length > 0 &&
      groupPhotos.every((photo) => selected.includes(photo.id))
    );
  }

  function toggleGroup(groupPhotos: Photo[]) {
    if (allSelected(groupPhotos)) {
      const groupIds = new Set(groupPhotos.map((photo) => photo.id));
      selected = selected.filter((id) => !groupIds.has(id));
    } else {
      const next = new Set(selected);
      for (const photo of groupPhotos) {
        next.add(photo.id);
      }
      selected = [...next];
    }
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
    if (selected.length === 0) return;
    const folder = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder for the selected photos",
    });
    if (typeof folder !== "string") return;

    exporting = true;
    notice = "";
    lastExportFolder = null;
    error = "";
    try {
      const result = await api.exportPhotos(selected, folder);
      const count = result.copied === 1 ? "1 photo" : `${result.copied} photos`;
      notice = `Exported ${count} to the chosen folder.`;
      if (result.missing.length > 0) {
        notice += ` Skipped ${result.missing.length} missing ${
          result.missing.length === 1 ? "file" : "files"
        }: ${result.missing.join(", ")}.`;
      }
      lastExportFolder = folder;
      selected = [];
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
    <p class="banner-error">{error}</p>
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
            <span class="group-count">
              {group.photos.length}
              {group.photos.length === 1 ? "photo" : "photos"}
            </span>
          </div>
          <button
            type="button"
            class="btn ghost small"
            onclick={() => toggleGroup(group.photos)}
          >
            {allSelected(group.photos) ? "Clear" : "Select all"}
          </button>
        </header>
        <div class="grid">
          {#each group.photos as photo, photoIndex (photo.id)}
            <figure class="tile" class:selected={isSelected(photo.id)}>
              <div class="image-wrap">
                <PhotoThumb
                  {photo}
                  onclick={() => toggle(photo.id)}
                  onkeydown={(event) =>
                    onThumbKeydown(event, group.key, photoIndex)}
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

  <div class="export-bar">
    <span class="muted">
      {#if selected.length === 0}
        Click photos to select them.
      {:else}
        {selected.length}
        {selected.length === 1 ? "photo" : "photos"} selected
      {/if}
    </span>
    <div class="export-actions">
      {#if selected.length === 0}
        <Tooltip text="Select at least one photo before exporting." focusable>
          <button type="button" class="btn primary" disabled>Export selected</button>
        </Tooltip>
      {:else}
        <button
          type="button"
          class="btn ghost"
          disabled={exporting}
          onclick={() => (selected = [])}
        >
          Clear
        </button>
        <button
          type="button"
          class="btn primary"
          disabled={exporting}
          onclick={exportSelected}
        >
          {exporting ? "Exporting…" : `Export ${selected.length} selected`}
        </button>
      {/if}
    </div>
  </div>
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
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--muted);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(130px, 1fr));
    gap: 0.7rem;
  }

  .tile {
    margin: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    overflow: hidden;
    cursor: pointer;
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
    border: 1px solid var(--line);
    background: rgba(255, 253, 248, 0.88);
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
    width: 1.5rem;
    height: 1.5rem;
    padding: 0;
    border: 1px solid rgba(255, 255, 255, 0.25);
    border-radius: 6px;
    background: rgba(28, 31, 26, 0.72);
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
    background: rgba(28, 31, 26, 0.9);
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
    font-size: 0.68rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .export-bar {
    position: sticky;
    bottom: 0.75rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    margin-top: 1.25rem;
    padding: 0.7rem 0.9rem;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: var(--shadow);
  }

  .export-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .pile-empty {
    padding: 2rem 1.5rem;
  }
</style>
