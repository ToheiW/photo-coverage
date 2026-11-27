<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    api,
    errorMessage,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import PhotoThumb from "./PhotoThumb.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { taggedStudentIds } from "$lib/utils";

  let { photos, roster }: { photos: Photo[]; roster: RosterEntry[] } = $props();

  let selected = $state<number[]>([]);
  let exporting = $state(false);
  let notice = $state("");
  let error = $state("");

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

  function isSelected(id: number): boolean {
    return selected.includes(id);
  }

  function toggle(id: number) {
    selected = isSelected(id)
      ? selected.filter((value) => value !== id)
      : [...selected, id];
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
  {#if notice}
    <p class="banner-notice">{notice}</p>
  {/if}

  <div class="groups">
    {#each groups as group (group.key)}
      <section class="group">
        <header class="group-head">
          <h3>{group.name}</h3>
          <span class="group-count">
            {group.photos.length}
            {group.photos.length === 1 ? "photo" : "photos"}
          </span>
        </header>
        <div class="grid">
          {#each group.photos as photo (photo.id)}
            <figure class="tile" class:selected={isSelected(photo.id)}>
              <div class="image-wrap">
                <PhotoThumb {photo} onclick={() => toggle(photo.id)} />
                <span class="check" aria-hidden="true">✓</span>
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
    {#if selected.length === 0}
      <Tooltip text="Select at least one photo before exporting." focusable>
        <button type="button" class="btn primary" disabled>Export selected</button>
      </Tooltip>
    {:else}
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
{/if}

<style>
  .groups {
    display: flex;
    flex-direction: column;
    gap: 1.4rem;
  }

  .group-head {
    display: flex;
    align-items: baseline;
    gap: 0.5rem;
    margin-bottom: 0.5rem;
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

  .pile-empty {
    padding: 2rem 1.5rem;
  }
</style>
