<script module lang="ts">
  export type ReportActivitySort =
    | "least-used"
    | "newest"
    | "oldest"
    | "name"
    | "photos";
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import {
    api,
    mediaUrl,
    errorMessage,
    type ReportActivityPhotos,
    type ReportPhoto,
    type ReportStudent,
  } from "$lib/api";
  import Modal from "./Modal.svelte";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { READY_TOOLTIP } from "$lib/tooltipCopy";

  let {
    student,
    semesterId,
    activityUseCounts,
    activitySort = $bindable(),
    onchanged,
  }: {
    student: ReportStudent;
    semesterId: number;
    activityUseCounts: ReadonlyMap<number, number>;
    activitySort: ReportActivitySort;
    onchanged: () => Promise<void>;
  } = $props();

  let expanded = $state(false);
  let activities = $state<ReportActivityPhotos[]>([]);
  let loading = $state(false);
  let error = $state("");
  let busyPhoto = $state<number | null>(null);
  let savingDone = $state(false);
  let showUntagged = $state<Record<number, boolean>>({});
  let confirmPick = $state<{
    photoId: number;
    activityName: string;
    count: number;
  } | null>(null);
  let lightbox = $state<{ activityId: number; initialIndex: number } | null>(
    null,
  );

  async function loadPhotos() {
    try {
      activities = await api.listReportPhotos(student.studentId, semesterId);
      error = "";
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  async function toggleExpanded() {
    expanded = !expanded;
    if (!expanded || loading) return;
    loading = true;
    await loadPhotos();
    loading = false;
  }

  function selectedCount(activity: ReportActivityPhotos): number {
    return activity.photos.filter((photo) => photo.selected).length;
  }

  function visibleByDefault(photo: ReportPhoto): boolean {
    return photo.tagged || photo.selected;
  }

  function visible(activity: ReportActivityPhotos): ReportPhoto[] {
    return showUntagged[activity.activityId]
      ? activity.photos
      : activity.photos.filter(visibleByDefault);
  }

  function untaggedCount(activity: ReportActivityPhotos): number {
    return activity.photos.filter((photo) => !photo.tagged).length;
  }

  function useCountFor(activityId: number): number {
    return activityUseCounts.get(activityId) ?? 0;
  }

  // Keep the order stable during photo selection. Snapshot it on open or sort change.
  let activityPositions = $derived.by(() => {
    const sort = activitySort;
    if (!expanded || loading) return new Map<number, number>();

    return untrack(() => {
      const ranked = activities.map((activity) => ({
        activity,
        useCount: useCountFor(activity.activityId),
        photoCount:
          sort === "photos" ? activity.photos.filter(visibleByDefault).length : 0,
      }));

      ranked.sort((a, b) => {
        const newestFirst = b.activity.date.localeCompare(a.activity.date);
        const tieBreak = newestFirst || b.activity.activityId - a.activity.activityId;
        switch (sort) {
          case "least-used":
            return a.useCount - b.useCount || tieBreak;
          case "newest":
            return tieBreak;
          case "oldest":
            return -newestFirst || tieBreak;
          case "name":
            return a.activity.name.localeCompare(b.activity.name) || tieBreak;
          case "photos":
            return b.photoCount - a.photoCount || tieBreak;
        }
      });

      return new Map(
        ranked.map(({ activity }, position) => [activity.activityId, position]),
      );
    });
  });

  let sortedActivities = $derived.by(() => {
    const positions = activityPositions;
    return [...activities].sort((a, b) => {
      const aPosition = positions.get(a.activityId) ?? positions.size;
      const bPosition = positions.get(b.activityId) ?? positions.size;
      return aPosition - bPosition;
    });
  });

  async function pick(activity: ReportActivityPhotos, photo: ReportPhoto) {
    if (busyPhoto !== null) return;
    busyPhoto = photo.id;
    error = "";
    try {
      if (photo.selected) {
        await api.unselectReportPhoto(student.studentId, photo.id);
      } else if (selectedCount(activity) >= 3) {
        confirmPick = {
          photoId: photo.id,
          activityName: activity.name,
          count: selectedCount(activity),
        };
        return;
      } else {
        await api.selectReportPhoto(student.studentId, photo.id);
      }
      await Promise.all([onchanged(), loadPhotos()]);
    } catch (cause) {
      const message = errorMessage(cause);
      if (message === "MORE_THAN_THREE") {
        confirmPick = {
          photoId: photo.id,
          activityName: activity.name,
          count: selectedCount(activity),
        };
      } else {
        error = message;
      }
    } finally {
      busyPhoto = null;
    }
  }

  async function confirmFourth() {
    if (!confirmPick) return;
    const photoId = confirmPick.photoId;
    confirmPick = null;
    busyPhoto = photoId;
    error = "";
    try {
      await api.selectReportPhoto(student.studentId, photoId, true);
      await Promise.all([onchanged(), loadPhotos()]);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busyPhoto = null;
    }
  }

  async function toggleDone() {
    if (savingDone) return;
    savingDone = true;
    try {
      await api.setReportDone(student.studentId, semesterId, !student.done);
      onchanged();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      savingDone = false;
    }
  }

  let summary = $derived(
    student.activities.map(
      (activity) => `${activity.categoryName} · ${activity.name} ${activity.photoCount}`,
    ),
  );

  let lightboxActivity = $derived.by(() => {
    const current = lightbox;
    if (!current) return null;
    return activities.find((a) => a.activityId === current.activityId) ?? null;
  });

  let lightboxPhotos = $derived(
    lightboxActivity ? visible(lightboxActivity) : [],
  );

  let lightboxItems = $derived<LightboxItem[]>(
    lightboxPhotos.map((photo) => ({
      id: photo.id,
      path: photo.path,
      fileName: photo.fileName,
      exists: photo.exists,
    })),
  );

  function openLightbox(activity: ReportActivityPhotos, photoId: number) {
    const photos = visible(activity);
    const initialIndex = photos.findIndex((photo) => photo.id === photoId);
    if (initialIndex === -1) return;
    lightbox = { activityId: activity.activityId, initialIndex };
  }

  function onPhotoKeydown(
    event: KeyboardEvent,
    activity: ReportActivityPhotos,
    photo: ReportPhoto,
  ) {
    if (event.key === " ") {
      event.preventDefault();
      openLightbox(activity, photo.id);
    }
  }

  function isLightboxSelected(item: LightboxItem): boolean {
    return lightboxPhotos.find((photo) => photo.id === item.id)?.selected ?? false;
  }

  function toggleLightboxSelect(item: LightboxItem) {
    if (!lightboxActivity) return;
    const photo = lightboxPhotos.find((entry) => entry.id === item.id);
    if (!photo) return;
    void pick(lightboxActivity, photo);
  }
</script>

<section class="student">
  <div class="head">
    <button
      class="toggle"
      type="button"
      aria-expanded={expanded}
      onclick={toggleExpanded}
    >
      <span class="chevron" class:open={expanded} aria-hidden="true">▸</span>
      <span class="avatar">
        {#if student.picturePath}
          <img src={mediaUrl(student.picturePath)} alt="" />
        {:else}
          {student.name.slice(0, 1)}
        {/if}
      </span>
      <span class="who">
        <span class="name">{student.name}</span>
        <span class="facts">
          {#if summary.length === 0}
            <span class="muted">No report photos yet</span>
          {:else}
            {summary.join("  ·  ")}
          {/if}
        </span>
      </span>
    </button>

    <div class="side">
      {#each student.warnings as warning (warning)}
        <span class="warn">{warning}</span>
      {/each}
      {#if student.ready}
        <Tooltip
          text={READY_TOOLTIP}
          focusable
          underline
        >
          <span class="ok">Ready</span>
        </Tooltip>
      {/if}
      <Tooltip
        text="You reviewed this report. Done clears automatically if its selections change."
        underline
      >
        <label class="done">
          <input type="checkbox" checked={student.done} onchange={toggleDone} />
          Done
        </label>
      </Tooltip>
    </div>
  </div>

  {#if expanded}
    <div class="body">
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}

      <label class="sort">
        <span>Sort by</span>
        <select bind:value={activitySort}>
          <option value="least-used">Least used</option>
          <option value="newest">Newest first</option>
          <option value="oldest">Oldest first</option>
          <option value="name">Name A–Z</option>
          <option value="photos">Most photos available</option>
        </select>
      </label>

      {#if loading}
        <p class="muted">Loading photos…</p>
      {:else if activities.length === 0}
        <p class="muted">
          No tagged photos in this semester's English, IB or Art activities yet.
          Tag photos on an activity first.
        </p>
      {:else}
        {#each sortedActivities as activity (activity.activityId)}
          {@const useCount = useCountFor(activity.activityId)}
          <div class="activity">
            <div class="activity-head">
              <span class="category">{activity.categoryName}</span>
              <span class="activity-name">{activity.name}</span>
              <Tooltip
                text={useCount === 0
                  ? "No student's report uses this activity in the current Semester."
                  : `${useCount} ${useCount === 1 ? "student uses" : "students use"} this activity in a report for the current Semester.`}
                focusable
                underline
              >
                <span class="count">
                  {useCount === 0
                    ? "Not yet used"
                    : `Already used ${useCount} ${useCount === 1 ? "time" : "times"}`}
                </span>
              </Tooltip>
              <span class="count" class:low={selectedCount(activity) === 1}>
                {selectedCount(activity)} selected
              </span>
              {#if untaggedCount(activity) > 0}
                <button
                  class="btn ghost small"
                  type="button"
                  onclick={() =>
                    (showUntagged[activity.activityId] =
                      !showUntagged[activity.activityId])}
                >
                  {showUntagged[activity.activityId]
                    ? "Tagged only"
                    : `Show all ${activity.photos.length}`}
                </button>
              {/if}
            </div>

            <div class="photos">
              {#each visible(activity) as photo (photo.id)}
                <div class="photo-tile">
                  <button
                    class="photo"
                    class:selected={photo.selected}
                    type="button"
                    title={photo.fileName}
                    disabled={busyPhoto === photo.id}
                    onclick={() => pick(activity, photo)}
                    onkeydown={(event) => onPhotoKeydown(event, activity, photo)}
                  >
                    {#if photo.exists}
                      <img src={mediaUrl(photo.path)} alt={photo.fileName} />
                    {:else}
                      <span class="missing" aria-hidden="true">⛌</span>
                    {/if}
                    {#if photo.selected}
                      <span class="tick" aria-hidden="true">✓</span>
                    {/if}
                    {#if !photo.tagged}
                      <span class="untagged">untagged</span>
                    {/if}
                  </button>
                  <button
                    class="zoom-btn"
                    type="button"
                    aria-label={`Inspect ${photo.fileName}`}
                    title="Inspect photo (Space)"
                    onclick={(event) => {
                      event.stopPropagation();
                      openLightbox(activity, photo.id);
                    }}
                  >
                    <span aria-hidden="true">⤢</span>
                  </button>
                </div>
              {/each}
            </div>
          </div>
        {/each}

        <p class="hint muted">
          Two activities from two different categories. Two or three photos
          each; a fourth asks first.
        </p>
      {/if}
    </div>
  {/if}
</section>

{#if lightbox && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightbox.initialIndex}
    isSelected={isLightboxSelected}
    ontoggleSelect={toggleLightboxSelect}
    onclose={() => (lightbox = null)}
  />
{/if}

{#if confirmPick}
  <Modal title="More than three photos" onclose={() => (confirmPick = null)}>
    <p class="muted">
      {student.name}'s “{confirmPick.activityName}” already has
      {confirmPick.count} photos. Add a fourth?
    </p>
    <div class="actions">
      <button type="button" class="btn" onclick={() => (confirmPick = null)}>
        Cancel
      </button>
      <button type="button" class="btn primary" onclick={confirmFourth}>
        Add the fourth
      </button>
    </div>
  </Modal>
{/if}

<style>
  .student {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.55rem 0.85rem;
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex: 1;
    min-width: 0;
    background: transparent;
    border: none;
    text-align: left;
    padding: 0.15rem 0;
    cursor: pointer;
    font: inherit;
    color: inherit;
  }

  .chevron {
    color: var(--muted);
    font-size: 0.75rem;
    transition: transform var(--motion-fast) var(--ease);
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .avatar {
    width: 2rem;
    height: 2rem;
    border-radius: 50%;
    background: var(--accent-soft);
    color: var(--accent-dark);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    overflow: hidden;
    flex: none;
  }

  .avatar img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    min-width: 0;
  }

  .name {
    font-weight: 700;
    font-size: 0.95rem;
  }

  .facts {
    font-size: 0.8rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .side {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .warn {
    background: #fdf1d8;
    color: #8a5a12;
    border-radius: 999px;
    padding: 0.15rem 0.55rem;
    font-size: 0.74rem;
    font-weight: 600;
  }

  .ok {
    background: var(--accent-soft);
    color: var(--accent-dark);
    border-radius: 999px;
    padding: 0.15rem 0.55rem;
    font-size: 0.74rem;
    font-weight: 700;
  }

  .done {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
    padding: 0.2rem 0.35rem;
  }

  .done input {
    width: auto;
    accent-color: var(--accent);
  }

  .body {
    border-top: 1px solid var(--line);
    padding: 0.8rem 0.9rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    background: var(--surface-2);
  }

  .sort {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    font-size: 0.85rem;
    color: var(--muted);
  }

  .sort select {
    width: auto;
    max-width: 100%;
    padding: 0.42rem 0.6rem;
    color: var(--ink);
  }

  .activity-head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-bottom: 0.45rem;
  }

  .category {
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.12rem 0.45rem;
    border-radius: 999px;
  }

  .activity-name {
    font-weight: 600;
    font-size: 0.88rem;
  }

  .count {
    font-size: 0.76rem;
    color: var(--muted);
  }

  .count.low {
    color: #8a5a12;
    font-weight: 600;
  }

  .photos {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(92px, 1fr));
    gap: 0.5rem;
  }

  .photo-tile {
    position: relative;
    aspect-ratio: 1;
  }

  .photo {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: 10px;
    overflow: hidden;
    border: 2px solid transparent;
    background: #ece7db;
    padding: 0;
    cursor: pointer;
    display: block;
  }

  .zoom-btn {
    position: absolute;
    left: 0.25rem;
    top: 0.25rem;
    width: 1.45rem;
    height: 1.45rem;
    border-radius: 6px;
    border: 1px solid rgba(255, 255, 255, 0.24);
    background: rgba(28, 31, 26, 0.76);
    color: #fff;
    font-size: 0.78rem;
    line-height: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    cursor: pointer;
    opacity: 0;
    pointer-events: none;
    transition: opacity var(--motion-fast) var(--ease);
  }

  .photo-tile:hover .zoom-btn,
  .photo-tile:focus-within .zoom-btn {
    opacity: 1;
    pointer-events: auto;
  }

  .zoom-btn:hover {
    background: rgba(28, 31, 26, 0.92);
  }

  .photo img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .photo.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 3px var(--accent-soft);
  }

  .tick {
    position: absolute;
    top: 0.25rem;
    right: 0.25rem;
    width: 1.25rem;
    height: 1.25rem;
    border-radius: 50%;
    background: var(--accent);
    color: #fff;
    font-size: 0.75rem;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .untagged {
    position: absolute;
    left: 0.25rem;
    bottom: 0.25rem;
    background: rgba(28, 31, 26, 0.6);
    color: #fff;
    font-size: 0.62rem;
    padding: 0.08rem 0.3rem;
    border-radius: 999px;
  }

  .missing {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--muted);
  }

  .hint {
    margin: 0;
    font-size: 0.78rem;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }
</style>
