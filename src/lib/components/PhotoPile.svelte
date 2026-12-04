<script lang="ts">
  import { onDestroy, tick, untrack } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type FaceSuggestion,
    type Photo,
    type RosterEntry,
  } from "$lib/api";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "./ActivityPickerModal.svelte";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import PhotoThumb from "./PhotoThumb.svelte";
  import Toast from "./Toast.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { taggedNames, taggedStudentIds } from "$lib/utils";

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

  const TAGGER_SEARCH_THRESHOLD = 8;

  type PileFilter = "all" | "untagged" | "suggestions" | "missing";

  let filter = $state<PileFilter>("all");
  let openTaggerId = $state<number | null>(null);
  let openMenuId = $state<number | null>(null);
  let movingPhoto = $state<Photo | null>(null);
  let taggerPlacement = $state<"up" | "down">("up");
  let taggerQuery = $state("");
  let taggerSearchInput = $state<HTMLInputElement | null>(null);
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

  let untaggedCount = $derived(
    photos.filter((photo) => taggedStudentIds(photo).length === 0).length,
  );
  let suggestionsCount = $derived(
    photos.filter((photo) => (byPhoto.get(photo.id)?.length ?? 0) > 0).length,
  );
  let missingCount = $derived(photos.filter((photo) => !photo.exists).length);

  let visiblePhotos = $derived.by(() => {
    switch (filter) {
      case "untagged":
        return photos.filter((photo) => taggedStudentIds(photo).length === 0);
      case "suggestions":
        return photos.filter((photo) => (byPhoto.get(photo.id)?.length ?? 0) > 0);
      case "missing":
        return photos.filter((photo) => !photo.exists);
      default:
        return photos;
    }
  });

  let filteredRoster = $derived.by(() => {
    const query = taggerQuery.trim().toLowerCase();
    if (!query) return roster;
    return roster.filter((entry) => entry.name.toLowerCase().includes(query));
  });

  $effect(() => {
    if (
      (filter === "suggestions" && suggestionsCount === 0) ||
      (filter === "missing" && missingCount === 0)
    ) {
      filter = "all";
    }
  });

  $effect(() => {
    if (
      openTaggerId !== null &&
      !visiblePhotos.some((photo) => photo.id === openTaggerId)
    ) {
      closeTagger();
    }
    if (
      openMenuId !== null &&
      !visiblePhotos.some((photo) => photo.id === openMenuId)
    ) {
      openMenuId = null;
    }
  });

  function closeTagger() {
    openTaggerId = null;
    taggerQuery = "";
  }

  function toggleMenu(photoId: number) {
    if (openMenuId === photoId) {
      openMenuId = null;
      return;
    }
    closeTagger();
    openMenuId = photoId;
  }

  function toggleTagger(photoId: number, trigger: HTMLElement) {
    openMenuId = null;
    if (openTaggerId === photoId) {
      closeTagger();
      return;
    }
    const rect = trigger.getBoundingClientRect();
    const neededAbove = roster.length > TAGGER_SEARCH_THRESHOLD ? 240 : 200;
    const spaceBelow = window.innerHeight - rect.bottom;
    taggerPlacement =
      rect.top < neededAbove && spaceBelow >= rect.top ? "down" : "up";
    taggerQuery = "";
    openTaggerId = photoId;
    if (roster.length > TAGGER_SEARCH_THRESHOLD) {
      void tick().then(() => {
        if (openTaggerId === photoId) taggerSearchInput?.focus();
      });
    }
  }

  function handleWindowClick(event: MouseEvent) {
    if (openTaggerId !== null) {
      if (
        !(
          event.target instanceof Element &&
          event.target.closest(`[data-tagger-id="${openTaggerId}"]`)
        )
      ) {
        closeTagger();
      }
    }
    if (openMenuId !== null) {
      if (
        !(
          event.target instanceof Element &&
          event.target.closest(`[data-photo-menu-id="${openMenuId}"]`)
        )
      ) {
        openMenuId = null;
      }
    }
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (lightboxIndex !== null || movingPhoto !== null) return;
    if (event.key !== "Escape") return;
    if (openMenuId !== null) {
      event.preventDefault();
      openMenuId = null;
      return;
    }
    if (openTaggerId === null) return;
    event.preventDefault();
    closeTagger();
  }

  $effect(() => {
    const target = focusPhotoId;
    if (!target) return;

    const currentlyVisible = untrack(() =>
      visiblePhotos.some((photo) => photo.id === target),
    );
    const existsInPile = untrack(() =>
      photos.some((photo) => photo.id === target),
    );

    const scrollAndFlash = () => {
      if (focusPhotoId !== target) return;
      const element = document.getElementById(`photo-${target}`);
      if (!element) return;
      element.scrollIntoView({ behavior: "smooth", block: "center" });
      flash = target;
      if (flashTimer) clearTimeout(flashTimer);
      flashTimer = setTimeout(() => {
        flash = null;
        flashTimer = null;
      }, 1400);
    };

    if (!currentlyVisible && existsInPile) {
      filter = "all";
      void tick().then(scrollAndFlash);
    } else {
      scrollAndFlash();
    }
  });

  onDestroy(() => {
    if (flashTimer) clearTimeout(flashTimer);
  });

  let copiedId = $state<number | null>(null);
  let lightboxIndex = $state<number | null>(null);
  let message = $state("");
  let toastMessage = $state("");

  let lightboxItems = $derived<LightboxItem[]>(
    visiblePhotos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
      taggedNames: taggedNames(photo, roster),
    })),
  );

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

  function openMovePicker(photo: Photo) {
    openMenuId = null;
    message = "";
    movingPhoto = photo;
  }

  async function moveToActivity(target: PickedActivity) {
    if (!movingPhoto) return;
    const photo = movingPhoto;
    message = "";
    await api.movePhotosToActivity([photo.id], target.id);
    movingPhoto = null;
    toastMessage = `Moved ${photo.fileName} to ${target.name}.`;
    onchanged();
  }

  async function moveToUnassigned(photo: Photo) {
    openMenuId = null;
    message = "";
    try {
      await api.movePhotosToUnassigned([photo.id]);
      toastMessage = `Moved ${photo.fileName} to Unassigned.`;
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  async function moveToTrash(photo: Photo) {
    openMenuId = null;
    message = "";
    try {
      await api.trashPhoto(photo.id);
      toastMessage = `Moved ${photo.fileName} to Trash.`;
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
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

<svelte:window onclick={handleWindowClick} onkeydown={handleWindowKeydown} />

{#if message}
  <p class="banner-error">{message}</p>
{/if}

{#if photos.length === 0}
  <div class="empty pile-empty">
    No photos yet. Drop a batch anywhere on this screen to add them.
  </div>
{:else}
  <div class="filter-bar" role="group" aria-label="Filter photos">
    <button
      type="button"
      class="filter-pill"
      class:active={filter === "all"}
      aria-pressed={filter === "all"}
      onclick={() => (filter = "all")}
    >
      All ({photos.length})
    </button>
    <button
      type="button"
      class="filter-pill"
      class:active={filter === "untagged"}
      aria-pressed={filter === "untagged"}
      onclick={() => (filter = "untagged")}
    >
      Untagged ({untaggedCount})
    </button>
    {#if suggestionsCount > 0}
      <button
        type="button"
        class="filter-pill"
        class:active={filter === "suggestions"}
        aria-pressed={filter === "suggestions"}
        onclick={() => (filter = "suggestions")}
      >
        Has suggestions ({suggestionsCount})
      </button>
    {/if}
    {#if missingCount > 0}
      <button
        type="button"
        class="filter-pill"
        class:active={filter === "missing"}
        aria-pressed={filter === "missing"}
        onclick={() => (filter = "missing")}
      >
        Missing files ({missingCount})
      </button>
    {/if}
  </div>

  {#if visiblePhotos.length === 0}
    <div class="empty pile-empty">
      No photos match this filter.
    </div>
  {:else}
    <div class="grid">
      {#each visiblePhotos as photo, idx (photo.id)}
      <figure
        class="tile"
        class:flash={flash === photo.id}
        id={`photo-${photo.id}`}
      >
        <div class="media-box" data-photo-menu-id={photo.id}>
          <div class="image-wrap">
            <PhotoThumb {photo} onclick={() => (lightboxIndex = idx)} />
            <div class="overlay" class:menu-open={openMenuId === photo.id}>
              <button type="button" class="chip" onclick={() => reveal(photo)}>
                Reveal
              </button>
              <button type="button" class="chip" onclick={() => copy(photo)}>
                {copiedId === photo.id ? "Copied" : "Copy"}
              </button>
              <button
                type="button"
                class="chip more"
                aria-label={`Photo actions for ${photo.fileName}`}
                aria-haspopup="menu"
                aria-expanded={openMenuId === photo.id}
                onclick={() => toggleMenu(photo.id)}
              >
                ⋯
              </button>
            </div>
          </div>
          {#if openMenuId === photo.id}
            <div class="photo-menu" role="menu">
              <button
                type="button"
                role="menuitem"
                class="photo-menu-item"
                onclick={() => openMovePicker(photo)}
              >
                Move to activity…
              </button>
              <button
                type="button"
                role="menuitem"
                class="photo-menu-item"
                onclick={() => moveToUnassigned(photo)}
              >
                Move to Unassigned
              </button>
              <button
                type="button"
                role="menuitem"
                class="photo-menu-item danger"
                onclick={() => moveToTrash(photo)}
              >
                Move to Trash
              </button>
            </div>
          {/if}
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
          <div
            class="tagger"
            class:open={openTaggerId === photo.id}
            data-tagger-id={photo.id}
          >
            <button
              type="button"
              class="tagger-trigger"
              title={taggedNames(photo, roster).join(", ")}
              aria-expanded={openTaggerId === photo.id}
              aria-haspopup="true"
              onclick={(event) => toggleTagger(photo.id, event.currentTarget)}
            >
              {#if taggedStudentIds(photo).length === 0}
                <span class="untagged">Untagged</span>
              {:else}
                {taggedNames(photo, roster).join(", ")}
              {/if}
            </button>
            {#if openTaggerId === photo.id}
              <div
                class="tag-menu"
                class:down={taggerPlacement === "down"}
                data-placement={taggerPlacement}
              >
                {#if roster.length === 0}
                  <p class="tag-empty">Add a roster to tag students.</p>
                {:else}
                  {#if roster.length > TAGGER_SEARCH_THRESHOLD}
                    <input
                      bind:this={taggerSearchInput}
                      bind:value={taggerQuery}
                      type="search"
                      class="tag-search"
                      placeholder="Filter students…"
                      aria-label="Filter students"
                    />
                  {/if}
                  {#if filteredRoster.length === 0}
                    <p class="tag-empty">No matching students.</p>
                  {:else}
                    <ul class="tag-list">
                      {#each filteredRoster as entry (entry.studentId)}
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
                {/if}
              </div>
            {/if}
          </div>
        </figcaption>
      </figure>
    {/each}
    </div>
  {/if}
{/if}

{#if lightboxIndex !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxIndex}
    onclose={() => (lightboxIndex = null)}
  />
{/if}

{#if movingPhoto}
  <ActivityPickerModal
    title="Move to activity"
    subtitle={movingPhoto.fileName}
    excludeActivityId={movingPhoto.activityId}
    onselect={moveToActivity}
    onclose={() => (movingPhoto = null)}
  />
{/if}

<Toast message={toastMessage} ondismiss={() => (toastMessage = "")} />

<style>
  .filter-bar {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
    margin-bottom: 0.85rem;
  }

  .filter-pill {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    font-size: 0.78rem;
    font-weight: 600;
    padding: 0.28rem 0.7rem;
    border-radius: 999px;
    cursor: pointer;
    transition:
      background-color var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .filter-pill:hover {
    border-color: #cfc8b8;
    color: var(--ink);
  }

  .filter-pill.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent-dark);
  }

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

  .media-box {
    position: relative;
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
  .overlay:focus-within,
  .overlay.menu-open {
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

  .chip.more {
    padding: 0.22rem 0.48rem;
    letter-spacing: 0.04em;
  }

  .photo-menu {
    position: absolute;
    z-index: 10;
    right: 0.35rem;
    top: calc(100% - 0.15rem);
    min-width: 10.5rem;
    padding: 0.25rem;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 9px;
    box-shadow: 0 8px 22px rgba(28, 31, 26, 0.18);
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }

  .photo-menu-item {
    border: none;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 0.76rem;
    font-weight: 500;
    text-align: left;
    padding: 0.36rem 0.55rem;
    border-radius: 6px;
    cursor: pointer;
    white-space: nowrap;
  }

  .photo-menu-item:hover {
    background: #f1ece0;
  }

  .photo-menu-item.danger {
    color: var(--danger);
  }

  .photo-menu-item.danger:hover {
    background: var(--danger-soft, rgba(171, 67, 43, 0.12));
  }

  figcaption {
    position: relative;
    padding: 0.4rem;
    border-radius: 0 0 12px 12px;
  }

  .tagger-trigger {
    display: block;
    width: 100%;
    text-align: left;
    background: transparent;
    font-size: 0.75rem;
    padding: 0.28rem 0.4rem;
    border: 1px solid var(--line);
    border-radius: 7px;
    color: var(--muted);
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tagger.open .tagger-trigger {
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
    padding: 0.3rem;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 6px 18px rgba(28, 31, 26, 0.16);
    transform-origin: bottom center;
    transition:
      opacity var(--motion-fast) var(--ease),
      transform var(--motion-fast) var(--ease);
  }

  .tag-menu.down {
    bottom: auto;
    top: calc(100% + 0.2rem);
    transform-origin: top center;
  }

  @starting-style {
    .tag-menu {
      opacity: 0;
      transform: translateY(4px) scale(0.99);
    }

    .tag-menu.down {
      transform: translateY(-4px) scale(0.99);
    }
  }

  .tag-search {
    width: 100%;
    margin-bottom: 0.3rem;
    padding: 0.26rem 0.45rem;
    font-size: 0.74rem;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface-2);
    color: var(--ink);
  }

  .tag-list {
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: 11rem;
    overflow-y: auto;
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

  .tag-list input {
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
</style>
