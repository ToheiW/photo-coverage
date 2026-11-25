<script lang="ts">
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import PhotoThumb from "./PhotoThumb.svelte";

  let {
    photos,
    roster,
    onchanged,
  }: {
    photos: Photo[];
    roster: RosterEntry[];
    onchanged: () => void;
  } = $props();

  let copiedId = $state<number | null>(null);
  let message = $state("");

  async function reveal(photo: Photo) {
    message = "";
    if (!photo.exists) {
      message = "That file has moved or been deleted.";
      return;
    }
    try {
      await revealItemInDir(photo.path);
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function copy(photo: Photo) {
    message = "";
    try {
      await api.copyPhotoToClipboard(photo.path);
      copiedId = photo.id;
      setTimeout(() => {
        if (copiedId === photo.id) copiedId = null;
      }, 1600);
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function remove(photo: Photo) {
    message = "";
    try {
      await api.removePhoto(photo.id);
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function tag(photo: Photo, studentId: number) {
    message = "";
    const next = photo.studentIds.includes(studentId)
      ? photo.studentIds.filter((id) => id !== studentId)
      : [...photo.studentIds, studentId];
    try {
      await api.setPhotoTags(photo.id, next);
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  function taggedNames(photo: Photo): string[] {
    return roster
      .filter((entry) => photo.studentIds.includes(entry.studentId))
      .map((entry) => entry.name);
  }
</script>

{#if message}
  <p class="banner-error">{message}</p>
{/if}

{#if photos.length === 0}
  <div class="empty pile-empty">
    No photos yet. Drop a batch anywhere on this screen to add them.
  </div>
{:else}
  <div class="grid">
    {#each photos as photo (photo.id)}
      <figure class="tile">
        <div class="image-wrap">
          <PhotoThumb {photo} onclick={() => reveal(photo)} />
          <div class="overlay">
            <button type="button" class="chip" onclick={() => reveal(photo)}>
              Reveal
            </button>
            <button type="button" class="chip" onclick={() => copy(photo)}>
              {copiedId === photo.id ? "Copied" : "Copy"}
            </button>
            <button
              type="button"
              class="chip remove"
              title="Remove from this activity (the file stays where it is)"
              onclick={() => remove(photo)}
            >
              ✕
            </button>
          </div>
        </div>
        <figcaption>
          <details class="tagger">
            <summary title={taggedNames(photo).join(", ")}>
              {#if photo.studentIds.length === 0}
                <span class="untagged">Untagged</span>
              {:else}
                {taggedNames(photo).join(", ")}
              {/if}
            </summary>
            {#if roster.length === 0}
              <p class="tag-empty">Add a roster to tag students.</p>
            {:else}
              <ul class="tag-menu">
                {#each roster as entry (entry.studentId)}
                  <li>
                    <label>
                      <input
                        type="checkbox"
                        checked={photo.studentIds.includes(entry.studentId)}
                        onchange={() => tag(photo, entry.studentId)}
                      />
                      <span>{entry.name}</span>
                    </label>
                  </li>
                {/each}
              </ul>
            {/if}
          </details>
        </figcaption>
      </figure>
    {/each}
  </div>
{/if}

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 0.85rem;
  }

  .tile {
    margin: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
  }

  .image-wrap {
    position: relative;
    aspect-ratio: 4 / 3;
    background: #ece7db;
    border-radius: 12px 12px 0 0;
    overflow: hidden;
  }

  .overlay {
    position: absolute;
    inset: auto 0.35rem 0.35rem auto;
    display: flex;
    gap: 0.25rem;
    opacity: 0;
    transition: opacity 0.12s ease;
  }

  .image-wrap:hover .overlay,
  .overlay:focus-within {
    opacity: 1;
  }

  .chip {
    border: none;
    background: rgba(28, 31, 26, 0.82);
    color: #fff;
    font-size: 0.68rem;
    font-weight: 600;
    padding: 0.22rem 0.45rem;
    border-radius: 7px;
    cursor: pointer;
  }

  .chip:hover {
    background: rgba(28, 31, 26, 0.95);
  }

  .chip.remove {
    background: rgba(171, 67, 43, 0.9);
  }

  figcaption {
    position: relative;
    padding: 0.4rem;
    border-radius: 0 0 12px 12px;
  }

  .tagger summary {
    font-size: 0.75rem;
    padding: 0.28rem 0.4rem;
    border: 1px solid var(--line);
    border-radius: 7px;
    color: var(--muted);
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    list-style: none;
  }

  .tagger summary::-webkit-details-marker {
    display: none;
  }

  .tagger[open] summary {
    color: var(--ink);
    border-color: var(--ink);
  }

  .tagger .untagged {
    font-style: italic;
  }

  .tag-menu {
    position: absolute;
    z-index: 5;
    left: 0.4rem;
    right: 0.4rem;
    bottom: calc(100% + 0.2rem);
    margin: 0;
    padding: 0.3rem;
    list-style: none;
    max-height: 11rem;
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 6px 18px rgba(28, 31, 26, 0.16);
  }

  .tag-menu label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.22rem 0.3rem;
    font-size: 0.75rem;
    border-radius: 5px;
    cursor: pointer;
  }

  .tag-menu label:hover {
    background: #f1ece0;
  }

  .tag-menu input {
    width: auto;
    margin: 0;
    flex: none;
    accent-color: var(--ink);
  }

  .tag-empty {
    margin: 0;
    padding: 0.4rem;
    font-size: 0.72rem;
    color: var(--muted);
  }

  .pile-empty {
    padding: 2rem 1.5rem;
  }
</style>
