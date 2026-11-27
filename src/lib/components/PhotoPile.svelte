<script lang="ts">
  import { onDestroy } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type FaceSuggestion,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import PhotoThumb from "./PhotoThumb.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { taggedStudentIds } from "$lib/utils";

  let {
    photos,
    roster,
    suggestions = [],
    onchanged,
    focusPhotoId = null,
  }: {
    photos: Photo[];
    roster: RosterEntry[];
    suggestions?: FaceSuggestion[];
    onchanged: () => void;
    focusPhotoId?: number | null;
  } = $props();

  let flash = $state<number | null>(null);
  let flashTimer: ReturnType<typeof setTimeout> | null = null;

  let byPhoto = $derived.by(() => {
    const map = new Map<number, FaceSuggestion[]>();
    for (const suggestion of suggestions) {
      const list = map.get(suggestion.photoId) ?? [];
      list.push(suggestion);
      map.set(suggestion.photoId, list);
    }
    return map;
  });

  $effect(() => {
    const target = focusPhotoId;
    if (!target) return;
    const element = document.getElementById(`photo-${target}`);
    if (!element) return;
    element.scrollIntoView({ behavior: "smooth", block: "center" });
    flash = target;
    if (flashTimer) clearTimeout(flashTimer);
    flashTimer = setTimeout(() => {
      flash = null;
      flashTimer = null;
    }, 1400);
  });

  onDestroy(() => {
    if (flashTimer) clearTimeout(flashTimer);
  });

  let copiedId = $state<number | null>(null);
  let lightboxIndex = $state<number | null>(null);
  let message = $state("");

  let lightboxItems = $derived<LightboxItem[]>(
    photos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
      taggedNames: taggedNames(photo),
    })),
  );
  let undo = $state<{
    activityId: number;
    path: string;
    fileName: string;
    taggedIds: number[];
  } | null>(null);
  let undoing = $state(false);
  let undoTimer: ReturnType<typeof setTimeout> | null = null;

  function clearUndo() {
    if (undoTimer) clearTimeout(undoTimer);
    undoTimer = null;
    undo = null;
  }

  onDestroy(clearUndo);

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
    const snapshot = {
      activityId: photo.activityId,
      path: photo.path,
      fileName: photo.fileName,
      taggedIds: taggedStudentIds(photo),
    };
    try {
      await api.removePhoto(photo.id);
      clearUndo();
      undo = snapshot;
      undoTimer = setTimeout(() => {
        undo = null;
        undoTimer = null;
      }, 6000);
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function restoreRemoved() {
    if (!undo) return;
    const snapshot = undo;
    undoing = true;
    message = "";
    try {
      const photos = await api.addPhotos(snapshot.activityId, [snapshot.path]);
      const restored = photos.find((photo) => photo.path === snapshot.path);
      if (!restored) {
        message =
          "That file has moved or been deleted, so it could not be put back.";
        clearUndo();
        return;
      }
      if (snapshot.taggedIds.length > 0) {
        await api.setPhotoTags(restored.id, snapshot.taggedIds);
      }
      clearUndo();
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    } finally {
      undoing = false;
    }
  }

  async function tag(photo: Photo, studentId: number) {
    message = "";
    const current = taggedStudentIds(photo);
    const next = current.includes(studentId)
      ? current.filter((id) => id !== studentId)
      : [...current, studentId];
    try {
      await api.setPhotoTags(photo.id, next);
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  function taggedNames(photo: Photo): string[] {
    return roster
      .filter((entry) => photo.tagSources[entry.studentId] !== undefined)
      .map((entry) => entry.name);
  }

  async function acceptChip(chip: FaceSuggestion) {
    message = "";
    try {
      await api.acceptFace(chip.faceId, chip.studentId, "chip");
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function rejectChip(chip: FaceSuggestion) {
    message = "";
    try {
      await api.rejectFace(chip.faceId, chip.studentId);
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  function provenance(source: string | undefined): string | null {
    switch (source) {
      case "face chip":
        return "face";
      case "review queue":
        return "reviewed";
      case "backfill":
        return "backfilled";
      case "was a face tag":
        return "was a face tag";
      default:
        return null;
    }
  }

  function provenanceHelp(source: string | undefined): string {
    switch (source) {
      case "face chip":
        return "Accepted from a Clear match suggestion.";
      case "review queue":
        return "Accepted from the face Review queue.";
      case "backfill":
        return "An existing tag linked to a single detected face during analysis.";
      case "was a face tag":
        return "The tag remains, but its stored face evidence was removed or could not be reattached.";
      default:
        return "";
    }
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
    {#each photos as photo, idx (photo.id)}
      <figure
        class="tile"
        class:flash={flash === photo.id}
        id={`photo-${photo.id}`}
      >
        <div class="image-wrap">
          <PhotoThumb {photo} onclick={() => (lightboxIndex = idx)} />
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
          {#if (byPhoto.get(photo.id) ?? []).length > 0}
            <div class="suggestions">
              {#each byPhoto.get(photo.id) ?? [] as chip (chip.faceId)}
                <span class="suggestion">
                  <Tooltip text={`Tags ${chip.name} and teaches the matcher from this face; the manual photo count stays unchanged. Similarity ${Math.round(chip.score * 100)} measures resemblance, not probability.`}>
                    <button
                      type="button"
                      class="face-chip"
                      onclick={() => acceptChip(chip)}
                    >
                      {chip.name}
                      <span class="check" aria-hidden="true">✓</span>
                    </button>
                  </Tooltip>
                  <Tooltip text={`Rejects only ${chip.name} for this face. Another candidate may appear.`}>
                    <button
                      type="button"
                      class="face-reject"
                      aria-label={`Not ${chip.name}`}
                      onclick={() => rejectChip(chip)}
                    >
                      ✕
                    </button>
                  </Tooltip>
                </span>
              {/each}
            </div>
          {/if}
          <details class="tagger">
            <summary title={taggedNames(photo).join(", ")}>
              {#if taggedStudentIds(photo).length === 0}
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
                        checked={photo.tagSources[entry.studentId] !== undefined}
                        onchange={() => tag(photo, entry.studentId)}
                      />
                      <span>{entry.name}</span>
                      {#if provenance(photo.tagSources[entry.studentId])}
                        <Tooltip
                          text={provenanceHelp(photo.tagSources[entry.studentId])}
                          focusable
                          underline
                        >
                          <span class="prov">
                            {provenance(photo.tagSources[entry.studentId])}
                          </span>
                        </Tooltip>
                      {/if}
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

{#if lightboxIndex !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxIndex}
    onclose={() => (lightboxIndex = null)}
  />
{/if}

{#if undo}
  <div class="toast" role="status">
    <span>Removed {undo.fileName}.</span>
    <button
      type="button"
      class="undo"
      onclick={restoreRemoved}
      disabled={undoing}
    >
      {undoing ? "Undoing…" : "Undo"}
    </button>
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
    transform-origin: bottom center;
    transition:
      opacity var(--motion-fast) var(--ease),
      transform var(--motion-fast) var(--ease);
  }

  @starting-style {
    .tag-menu {
      opacity: 0;
      transform: translateY(4px) scale(0.99);
    }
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

  .tile.flash {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    animation: tile-flash 1.4s var(--ease);
  }

  @keyframes tile-flash {
    0%,
    100% {
      box-shadow: 0 0 0 0 rgba(47, 111, 94, 0);
    }
    20% {
      box-shadow: 0 0 0 6px rgba(47, 111, 94, 0.28);
    }
  }

  .suggestions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
    margin-bottom: 0.35rem;
  }

  .suggestion {
    display: inline-flex;
    align-items: stretch;
    border-radius: 999px;
    overflow: hidden;
    background: var(--accent-soft);
    border: 1px solid rgba(47, 111, 94, 0.35);
  }

  .face-chip {
    border: none;
    background: transparent;
    color: var(--accent-dark);
    font-size: 0.72rem;
    font-weight: 700;
    padding: 0.2rem 0.45rem 0.2rem 0.55rem;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }

  .face-chip:hover {
    background: rgba(47, 111, 94, 0.12);
  }

  .face-chip .check {
    font-size: 0.68rem;
  }

  .face-reject {
    border: none;
    border-left: 1px solid rgba(47, 111, 94, 0.25);
    background: transparent;
    color: var(--accent-dark);
    font-size: 0.62rem;
    padding: 0 0.38rem;
    cursor: pointer;
  }

  .face-reject:hover {
    background: rgba(171, 67, 43, 0.14);
    color: #8d3b25;
  }

  .prov {
    margin-left: auto;
    font-size: 0.58rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.04rem 0.3rem;
    border-radius: 999px;
    flex: none;
  }

  .pile-empty {
    padding: 2rem 1.5rem;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: 1.4rem;
    transform: translateX(-50%);
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 0.9rem;
    padding: 0.6rem 0.75rem 0.6rem 1rem;
    background: #22261f;
    color: #fff;
    border-radius: 12px;
    box-shadow: 0 10px 28px rgba(28, 31, 26, 0.3);
    font-size: 0.85rem;
    animation: toast-in var(--motion) var(--ease);
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
  }

  .undo {
    border: none;
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 0.8rem;
    font-weight: 700;
    padding: 0.28rem 0.7rem;
    border-radius: 8px;
    cursor: pointer;
  }

  .undo:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.26);
  }

  .undo:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }
</style>
