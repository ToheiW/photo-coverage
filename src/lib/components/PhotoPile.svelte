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
  import {
    pruneSelection,
    selectRange,
    toggleSelectionKey,
    type SelectionState,
  } from "$lib/photoSelection";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "./ActivityPickerModal.svelte";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import PhotoSelectionBar from "./PhotoSelectionBar.svelte";
  import PhotoThumb from "./PhotoThumb.svelte";
  import StatusNotice from "./StatusNotice.svelte";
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
  let movingPhotos = $state<Photo[]>([]);
  let taggerPlacement = $state<"up" | "down">("up");
  let taggerAlign = $state<"left" | "right">("left");
  let menuAlign = $state<"right" | "left">("right");
  let taggerQuery = $state("");
  let taggerSearchInput = $state<HTMLInputElement | null>(null);
  let taggerMenuEl = $state<HTMLElement | null>(null);
  let photoMenuEl = $state<HTMLElement | null>(null);
  let lastTaggerTrigger: HTMLElement | null = null;
  let lastMenuTrigger: HTMLElement | null = null;
  let flash = $state<number | null>(null);
  let flashTimer: ReturnType<typeof setTimeout> | null = null;
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  let selection = $state<SelectionState<number>>({
    selected: new Set(),
    anchor: null,
  });
  let bulkBusy = $state(false);
  let confirmBulkAction = $state<null | "unassigned" | "trash">(null);
  let moveNotice = $state("");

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

  let visibleIds = $derived(visiblePhotos.map((photo) => photo.id));

  let selectedPhotos = $derived(
    photos.filter((photo) => selection.selected.has(photo.id)),
  );

  let filteredRoster = $derived.by(() => {
    const query = taggerQuery.trim().toLowerCase();
    if (!query) return roster;
    return roster.filter((entry) => entry.name.toLowerCase().includes(query));
  });

  $effect(() => {
    const valid = new Set(photos.map((photo) => photo.id));
    const pruned = pruneSelection(selection, valid);
    if (pruned) selection = pruned;
  });

  $effect(() => {
    selection.selected.size;
    confirmBulkAction = null;
  });

  $effect(() => {
    if (selection.selected.size > 0) {
      document.documentElement.style.setProperty("--toast-bottom", "5.5rem");
    } else {
      document.documentElement.style.removeProperty("--toast-bottom");
    }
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

  function photoTagSummary(photo: Photo): string[] {
    const allIds = taggedStudentIds(photo);
    const names = taggedNames(photo, roster);
    const offRosterCount = allIds.length - names.length;
    if (offRosterCount > 0) {
      return [
        ...names,
        offRosterCount === 1
          ? "Off-roster tag"
          : `${offRosterCount} off-roster tags`,
      ];
    }
    return names;
  }

  function closeTagger(restoreFocus = false) {
    openTaggerId = null;
    taggerQuery = "";
    if (restoreFocus && lastTaggerTrigger?.isConnected) {
      lastTaggerTrigger.focus();
    }
  }

  function closeMenu(restoreFocus = false) {
    openMenuId = null;
    if (restoreFocus && lastMenuTrigger?.isConnected) {
      lastMenuTrigger.focus();
    }
  }

  function toggleMenu(photoId: number, trigger: HTMLElement) {
    if (openMenuId === photoId) {
      closeMenu();
      return;
    }
    closeTagger();
    lastMenuTrigger = trigger;
    const rect = trigger.getBoundingClientRect();
    menuAlign = rect.right < 200 ? "left" : "right";
    openMenuId = photoId;
    void tick().then(() => {
      if (openMenuId === photoId) {
        const first = photoMenuEl?.querySelector<HTMLButtonElement>('[role="menuitem"]');
        first?.focus();
      }
    });
  }

  function handleMenuKeydown(event: KeyboardEvent) {
    if (!photoMenuEl) return;
    const items = Array.from(
      photoMenuEl.querySelectorAll<HTMLButtonElement>('[role="menuitem"]:not(:disabled)'),
    );
    if (items.length === 0) return;
    const currentIdx = items.indexOf(document.activeElement as HTMLButtonElement);
    if (event.key === "ArrowDown") {
      event.preventDefault();
      items[(currentIdx + 1) % items.length].focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      items[(currentIdx - 1 + items.length) % items.length].focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      items[0].focus();
    } else if (event.key === "End") {
      event.preventDefault();
      items[items.length - 1].focus();
    }
  }

  function toggleTagger(photoId: number, trigger: HTMLElement) {
    openMenuId = null;
    if (openTaggerId === photoId) {
      closeTagger();
      return;
    }
    lastTaggerTrigger = trigger;
    const rect = trigger.getBoundingClientRect();
    const neededAbove = roster.length > TAGGER_SEARCH_THRESHOLD ? 240 : 200;
    const spaceBelow = window.innerHeight - rect.bottom;
    taggerPlacement =
      rect.top < neededAbove && spaceBelow >= rect.top ? "down" : "up";
    taggerAlign =
      rect.left + 220 > window.innerWidth - 12 && rect.right >= 220
        ? "right"
        : "left";
    taggerQuery = "";
    openTaggerId = photoId;
    void tick().then(() => {
      if (openTaggerId !== photoId) return;
      if (roster.length > TAGGER_SEARCH_THRESHOLD) {
        taggerSearchInput?.focus();
      } else {
        const firstInput = taggerMenuEl?.querySelector<HTMLElement>("input, button");
        firstInput?.focus();
      }
    });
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
    if (lightboxPhotoIds !== null || movingPhotos.length > 0) return;
    if (event.key !== "Escape") return;
    if (confirmBulkAction !== null) {
      event.preventDefault();
      confirmBulkAction = null;
      return;
    }
    if (openMenuId !== null) {
      event.preventDefault();
      closeMenu(true);
      return;
    }
    if (openTaggerId === null) return;
    event.preventDefault();
    closeTagger(true);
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
    if (copiedTimer) clearTimeout(copiedTimer);
    document.documentElement.style.removeProperty("--toast-bottom");
  });

  let copiedId = $state<number | null>(null);
  let lightboxPhotoIds = $state<number[] | null>(null);
  let lightboxInitialIndex = $state(0);
  let message = $state("");
  let toastMessage = $state("");

  let lightboxPhotos = $derived.by(() => {
    if (!lightboxPhotoIds) return [];
    const byId = new Map(photos.map((photo) => [photo.id, photo]));
    return lightboxPhotoIds
      .map((id) => byId.get(id))
      .filter((photo): photo is Photo => photo !== undefined);
  });

  let lightboxItems = $derived<LightboxItem[]>(
    lightboxPhotos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
      taggedNames: photoTagSummary(photo),
    })),
  );

  function openLightboxAt(index: number) {
    lightboxPhotoIds = visiblePhotos.map((photo) => photo.id);
    lightboxInitialIndex = index;
  }

  function toggleSelect(photoId: number, event?: MouseEvent) {
    if (event?.shiftKey && selection.anchor !== null) {
      selection = selectRange(visibleIds, selection, photoId, true);
    } else {
      selection = toggleSelectionKey(
        selection.selected,
        photoId,
        visibleIds,
        selection.anchor,
      );
    }
  }

  function clearSelection() {
    confirmBulkAction = null;
    selection = { selected: new Set(), anchor: null };
  }

  async function reveal(photo: Photo) {
    message = "";
    if (!photo.exists) {
      message = "This photo file is missing from your Vault.";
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
    if (!photo.exists) {
      message = "This photo file is missing from your Vault.";
      return;
    }
    try {
      await api.copyPhotoToClipboard(photo.path);
      copiedId = photo.id;
      if (copiedTimer) clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => {
        if (copiedId === photo.id) copiedId = null;
        copiedTimer = null;
      }, 1600);
    } catch (cause) {
      message = errorMessage(cause);
    }
  }

  function openMovePicker(targets: Photo[]) {
    openMenuId = null;
    message = "";
    movingPhotos = targets;
  }

  async function moveToActivity(target: PickedActivity) {
    if (movingPhotos.length === 0) return;
    const batch = movingPhotos;
    message = "";
    bulkBusy = true;
    try {
      await api.movePhotosToActivity(
        batch.map((photo) => photo.id),
        target.id,
      );
      movingPhotos = [];
      clearSelection();
      const subject =
        batch.length === 1 ? batch[0].fileName : `${batch.length} photos`;
      moveNotice = `Moved ${subject} to ${target.name}. Any Report selections on ${batch.length === 1 ? "it" : "them"} were cleared (clearing Done); tags for students on the destination Roster were kept.`;
      onchanged();
    } finally {
      bulkBusy = false;
    }
  }

  async function moveToUnassigned(targets: Photo[]) {
    openMenuId = null;
    confirmBulkAction = null;
    message = "";
    bulkBusy = true;
    try {
      await api.movePhotosToUnassigned(targets.map((photo) => photo.id));
      clearSelection();
      const subject =
        targets.length === 1 ? targets[0].fileName : `${targets.length} photos`;
      moveNotice = `Moved ${subject} to Unassigned. Student tags, face data, and any Report selections were cleared.`;
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    } finally {
      bulkBusy = false;
    }
  }

  function requestBulkUnassigned() {
    if (selectedPhotos.length === 0 || bulkBusy) return;
    if (confirmBulkAction !== "unassigned") {
      confirmBulkAction = "unassigned";
      return;
    }
    void moveToUnassigned(selectedPhotos);
  }

  function requestBulkTrash() {
    if (selectedPhotos.length === 0 || bulkBusy) return;
    if (selectedPhotos.length > 1 && confirmBulkAction !== "trash") {
      confirmBulkAction = "trash";
      return;
    }
    void trashSelected();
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

  async function trashSelected() {
    if (selectedPhotos.length === 0 || bulkBusy) return;
    confirmBulkAction = null;
    message = "";
    bulkBusy = true;
    try {
      const count = selectedPhotos.length;
      if (count === 1) {
        await api.trashPhoto(selectedPhotos[0].id);
        toastMessage = `Moved ${selectedPhotos[0].fileName} to Trash.`;
      } else {
        await api.trashPhotos(selectedPhotos.map((photo) => photo.id));
        toastMessage = `Moved ${count} photos to Trash.`;
      }
      clearSelection();
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    } finally {
      bulkBusy = false;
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
  <div class="banner-error alert-row" role="alert">
    <span>{message}</span>
    <button
      type="button"
      class="alert-dismiss"
      aria-label="Dismiss error"
      onclick={() => (message = "")}
    >
      ✕
    </button>
  </div>
{/if}

<StatusNotice
  message={moveNotice}
  duration={0}
  ondismiss={() => (moveNotice = "")}
/>

{#if photos.length === 0}
  <div class="empty pile-empty">
    No photos yet. Drop a batch anywhere on this screen to add them.
  </div>
{:else}
  <div class="filter-bar" role="group" aria-label="Filter photos">
    <button
      type="button"
      class="filter-pill tabular-nums"
      class:active={filter === "all"}
      aria-pressed={filter === "all"}
      onclick={() => (filter = "all")}
    >
      All ({photos.length})
    </button>
    <button
      type="button"
      class="filter-pill tabular-nums"
      class:active={filter === "untagged"}
      aria-pressed={filter === "untagged"}
      onclick={() => (filter = "untagged")}
    >
      Untagged ({untaggedCount})
    </button>
    {#if suggestionsCount > 0}
      <button
        type="button"
        class="filter-pill tabular-nums"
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
        class="filter-pill tabular-nums"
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
      <p>No photos match this filter.</p>
      <button type="button" class="btn small" onclick={() => (filter = "all")}>
        Show all photos
      </button>
    </div>
  {:else}
    <div class="grid">
      {#each visiblePhotos as photo, idx (photo.id)}
        {@const isSelected = selection.selected.has(photo.id)}
        {@const summary = photoTagSummary(photo)}
        <figure
          class="tile"
          class:selected={isSelected}
          class:flash={flash === photo.id}
          id={`photo-${photo.id}`}
        >
          <div class="media-box" data-photo-menu-id={photo.id}>
            <div class="image-wrap">
              <PhotoThumb
                {photo}
                ariaLabel={photo.fileName}
                onclick={() => openLightboxAt(idx)}
              />
              <button
                type="button"
                aria-pressed={isSelected}
                aria-label={`Select ${photo.fileName}`}
                class="select-check"
                class:checked={isSelected}
                onclick={(event) => {
                  event.stopPropagation();
                  toggleSelect(photo.id, event);
                }}
              >
                <span aria-hidden="true">✓</span>
              </button>
              <div class="overlay" class:menu-open={openMenuId === photo.id}>
                <button
                  type="button"
                  class="chip"
                  disabled={!photo.exists}
                  onclick={() => reveal(photo)}
                >
                  Reveal
                </button>
                <button
                  type="button"
                  class="chip"
                  disabled={!photo.exists}
                  onclick={() => copy(photo)}
                >
                  {copiedId === photo.id ? "Copied" : "Copy"}
                </button>
                <button
                  type="button"
                  class="chip more"
                  aria-label={`Photo actions for ${photo.fileName}`}
                  aria-haspopup="menu"
                  aria-expanded={openMenuId === photo.id}
                  onclick={(event) => toggleMenu(photo.id, event.currentTarget)}
                >
                  ⋯
                </button>
              </div>
            </div>
            {#if openMenuId === photo.id}
              <div
                bind:this={photoMenuEl}
                class="photo-menu"
                class:align-left={menuAlign === "left"}
                role="menu"
                tabindex="-1"
                onkeydown={handleMenuKeydown}
              >
                <button
                  type="button"
                  role="menuitem"
                  class="photo-menu-item"
                  onclick={() => openMovePicker([photo])}
                >
                  Move to activity…
                </button>
                <button
                  type="button"
                  role="menuitem"
                  class="photo-menu-item"
                  onclick={() => moveToUnassigned([photo])}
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
                        aria-label={`Reject ${chip.name}`}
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
                title={summary.join(", ")}
                aria-expanded={openTaggerId === photo.id}
                aria-haspopup="true"
                onclick={(event) => toggleTagger(photo.id, event.currentTarget)}
              >
                {#if summary.length === 0}
                  <span class="untagged">Untagged</span>
                {:else}
                  {summary.join(", ")}
                {/if}
              </button>
              {#if openTaggerId === photo.id}
                <div
                  bind:this={taggerMenuEl}
                  class="tag-menu"
                  class:down={taggerPlacement === "down"}
                  class:align-right={taggerAlign === "right"}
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
                              <span class="tag-name">{entry.name}</span>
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

    {#if selection.selected.size > 0}
      <PhotoSelectionBar
        count={selection.selected.size}
        ariaLabel="Selected activity photos"
        disabled={bulkBusy}
        hint={confirmBulkAction === "unassigned"
          ? "Clears tags, face data, and Report selections"
          : confirmBulkAction === "trash"
            ? "Moves selected photos to OS Trash"
            : "Shift-click to select a range"}
        onclear={clearSelection}
      >
        {#if confirmBulkAction === "unassigned"}
          <button
            type="button"
            class="btn small ghost"
            disabled={bulkBusy}
            onclick={() => (confirmBulkAction = null)}
          >
            Cancel
          </button>
          <button
            type="button"
            class="btn small primary"
            disabled={bulkBusy}
            onclick={requestBulkUnassigned}
          >
            Confirm move to Unassigned
          </button>
        {:else if confirmBulkAction === "trash"}
          <button
            type="button"
            class="btn small ghost"
            disabled={bulkBusy}
            onclick={() => (confirmBulkAction = null)}
          >
            Cancel
          </button>
          <button
            type="button"
            class="btn small danger-solid"
            disabled={bulkBusy}
            onclick={requestBulkTrash}
          >
            Confirm Trash ({selection.selected.size})
          </button>
        {:else}
          <button
            type="button"
            class="btn small"
            disabled={bulkBusy}
            onclick={() => openMovePicker(selectedPhotos)}
          >
            Move to activity…
          </button>
          <button
            type="button"
            class="btn small"
            disabled={bulkBusy}
            onclick={requestBulkUnassigned}
          >
            Move to Unassigned
          </button>
          <button
            type="button"
            class="btn small danger"
            disabled={bulkBusy}
            onclick={requestBulkTrash}
          >
            Move to Trash
          </button>
        {/if}
      </PhotoSelectionBar>
    {/if}
  {/if}
{/if}

{#if lightboxPhotoIds !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxInitialIndex}
    error={message || undefined}
    isSelected={(item) => selection.selected.has(item.id)}
    ontoggleSelect={(item) => toggleSelect(item.id)}
    onclose={() => (lightboxPhotoIds = null)}
  >
    {#snippet footer(item)}
      {@const currentPhoto = lightboxPhotos.find((p) => p.id === item.id)}
      {#if currentPhoto && roster.length > 0}
        <div
          class="lightbox-tagger"
          role="group"
          aria-label="Tag students in this photo"
        >
          <span class="lightbox-tagger-label">Tagged:</span>
          {#if item.taggedNames && item.taggedNames.length > 0}
            <span class="sr-only">{item.taggedNames.join(", ")}</span>
          {/if}
          <div class="lightbox-tag-chips">
            {#each roster as entry (entry.studentId)}
              {@const isTagged = currentPhoto.tagSources[entry.studentId] !== undefined}
              <button
                type="button"
                class="lightbox-tag-chip"
                class:tagged={isTagged}
                aria-pressed={isTagged}
                onclick={() => tag(currentPhoto, entry.studentId)}
              >
                {entry.name}
                {#if isTagged}<span aria-hidden="true">✓</span>{/if}
              </button>
            {/each}
          </div>
        </div>
      {/if}
    {/snippet}
  </PhotoLightbox>
{/if}

{#if movingPhotos.length > 0}
  <ActivityPickerModal
    title={movingPhotos.length === 1
      ? "Move to activity"
      : `Move ${movingPhotos.length} photos to activity`}
    subtitle={`${movingPhotos.length === 1 ? movingPhotos[0].fileName : `${movingPhotos.length} selected photos`} · Report selections will be cleared`}
    excludeActivityId={movingPhotos[0].activityId}
    onselect={moveToActivity}
    onclose={() => (movingPhotos = [])}
  />
{/if}

<Toast
  message={toastMessage}
  ondismiss={() => (toastMessage = "")}
/>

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
    border-color: var(--border-control);
    color: var(--ink);
  }

  .filter-pill.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent-dark);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(156px, 1fr));
    gap: 0.85rem;
  }

  .tile {
    margin: 0;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
    transition:
      border-color var(--motion-fast) var(--ease),
      box-shadow var(--motion-fast) var(--ease);
  }

  .tile.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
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

  .select-check {
    position: absolute;
    top: 0.35rem;
    left: 0.35rem;
    z-index: 2;
    width: 24px;
    height: 24px;
    padding: 0;
    border-radius: 50%;
    border: 1.5px solid var(--border-control);
    background: rgba(255, 253, 248, 0.9);
    color: transparent;
    font-size: 0.75rem;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    opacity: 0;
    transition: opacity 0.12s ease, background-color 0.12s ease, border-color 0.12s ease;
  }

  .tile:hover .select-check,
  .tile:focus-within .select-check,
  .select-check.checked,
  .select-check:focus-visible {
    opacity: 1;
  }

  .select-check.checked {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  .select-check:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .overlay {
    position: absolute;
    inset: auto 0.35rem 0.35rem auto;
    display: flex;
    gap: 0.25rem;
    align-items: center;
  }

  .overlay .chip:not(.more) {
    opacity: 0;
    transition: opacity 0.12s ease;
  }

  .overlay .chip.more {
    opacity: 0.82;
    transition: opacity 0.12s ease, background-color 0.12s ease;
  }

  .image-wrap:hover .overlay .chip,
  .overlay:focus-within .chip,
  .overlay.menu-open .chip {
    opacity: 1;
  }

  @media (hover: none) {
    .select-check,
    .overlay .chip {
      opacity: 1;
    }
  }

  .chip {
    border: none;
    background: rgba(28, 31, 26, 0.84);
    color: #fff;
    font-size: 0.7rem;
    font-weight: 600;
    padding: 0.24rem 0.48rem;
    min-height: 26px;
    border-radius: 7px;
    cursor: pointer;
  }

  .chip:hover:not(:disabled) {
    background: rgba(28, 31, 26, 0.96);
  }

  .chip:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .chip:focus-visible {
    outline: 2px solid #8ee0c6;
    outline-offset: -2px;
  }

  .chip.more {
    padding: 0.24rem 0.5rem;
    letter-spacing: 0.04em;
  }

  .photo-menu {
    position: absolute;
    z-index: 30;
    right: 0.35rem;
    top: calc(100% - 0.15rem);
    min-width: 11.5rem;
    padding: 0.25rem;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 9px;
    box-shadow: 0 8px 22px rgba(28, 31, 26, 0.18);
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }

  .photo-menu.align-left {
    right: auto;
    left: 0.35rem;
  }

  .photo-menu-item {
    border: none;
    background: transparent;
    color: var(--ink);
    font: inherit;
    font-size: 0.78rem;
    font-weight: 500;
    text-align: left;
    padding: 0.4rem 0.58rem;
    border-radius: 6px;
    cursor: pointer;
    white-space: nowrap;
  }

  .photo-menu-item:hover,
  .photo-menu-item:focus-visible {
    background: #f1ece0;
  }

  .photo-menu-item.danger {
    color: var(--danger);
  }

  .photo-menu-item.danger:hover,
  .photo-menu-item.danger:focus-visible {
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
    font-size: 0.76rem;
    padding: 0.3rem 0.45rem;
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
    z-index: 30;
    left: 0.4rem;
    min-width: 13.5rem;
    max-width: min(17rem, calc(100vw - 2rem));
    bottom: calc(100% + 0.2rem);
    padding: 0.35rem;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 6px 18px rgba(28, 31, 26, 0.16);
    transform-origin: bottom left;
    transition:
      opacity var(--motion-fast) var(--ease),
      transform var(--motion-fast) var(--ease);
  }

  .tag-menu.align-right {
    left: auto;
    right: 0.4rem;
    transform-origin: bottom right;
  }

  .tag-menu.down {
    bottom: auto;
    top: calc(100% + 0.2rem);
    transform-origin: top left;
  }

  .tag-menu.down.align-right {
    transform-origin: top right;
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
    padding: 0.28rem 0.45rem;
    font-size: 0.76rem;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface-2);
    color: var(--ink);
  }

  .tag-list {
    margin: 0;
    padding: 0;
    list-style: none;
    max-height: 12rem;
    overflow-y: auto;
  }

  .tag-menu label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    padding: 0.26rem 0.35rem;
    font-size: 0.78rem;
    border-radius: 5px;
    cursor: pointer;
  }

  .tag-menu label:hover {
    background: #f1ece0;
  }

  .tag-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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
    font-size: 0.76rem;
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
    font-size: 0.74rem;
    font-weight: 700;
    padding: 0.22rem 0.45rem 0.22rem 0.55rem;
    min-height: 28px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }

  .face-chip:hover {
    background: rgba(47, 111, 94, 0.12);
  }

  .face-chip:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .face-chip .check {
    font-size: 0.7rem;
  }

  .face-reject {
    border: none;
    border-left: 1px solid rgba(47, 111, 94, 0.25);
    background: transparent;
    color: var(--accent-dark);
    font-size: 0.68rem;
    min-width: 28px;
    min-height: 28px;
    padding: 0 0.4rem;
    cursor: pointer;
  }

  .face-reject:hover {
    background: rgba(171, 67, 43, 0.14);
    color: var(--danger-dark, #8d3b25);
  }

  .face-reject:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .prov {
    margin-left: auto;
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.05rem 0.38rem;
    border-radius: 999px;
    flex: none;
  }

  .pile-empty {
    padding: 2rem 1.5rem;
  }

  .pile-empty p {
    margin: 0 0 0.75rem;
  }

  .lightbox-tagger {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
    font-size: 0.8rem;
  }

  .lightbox-tagger-label {
    color: rgba(247, 245, 239, 0.76);
    font-weight: 600;
  }

  .lightbox-tag-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }

  .lightbox-tag-chip {
    border: 1px solid rgba(255, 255, 255, 0.24);
    background: rgba(255, 255, 255, 0.08);
    color: #f7f5ef;
    border-radius: 999px;
    padding: 0.22rem 0.6rem;
    font-size: 0.76rem;
    font-weight: 600;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
  }

  .lightbox-tag-chip:hover {
    background: rgba(255, 255, 255, 0.18);
  }

  .lightbox-tag-chip.tagged {
    background: var(--accent);
    border-color: rgba(142, 224, 198, 0.6);
    color: #fff;
  }
</style>
