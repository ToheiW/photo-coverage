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
  import Avatar from "./Avatar.svelte";
  import Modal from "./Modal.svelte";
  import PhotoLightbox, { type LightboxItem } from "./PhotoLightbox.svelte";
  import { READY_TOOLTIP } from "$lib/tooltipCopy";

  let {
    student,
    semesterId,
    activityUseCounts,
    activitySort = $bindable(),
    collapseSignal = 0,
    onchanged,
    onExpandedChange,
    onDoneChanged,
  }: {
    student: ReportStudent;
    semesterId: number;
    activityUseCounts: ReadonlyMap<number, number>;
    activitySort: ReportActivitySort;
    collapseSignal?: number;
    onchanged: () => Promise<void>;
    onExpandedChange?: (studentId: number, expanded: boolean) => void;
    onDoneChanged?: (student: ReportStudent, done: boolean) => void;
  } = $props();

  let expanded = $state(false);
  let activities = $state<ReportActivityPhotos[]>([]);
  let loading = $state(false);
  let error = $state("");
  let activityError = $state<{ activityId: number; message: string } | null>(
    null,
  );
  let lightboxError = $state("");
  let busyPhoto = $state<number | null>(null);
  let savingDone = $state(false);
  let confirmDoneOpen = $state(false);
  let showUntagged = $state<Record<number, boolean>>({});
  let confirmPick = $state<{
    activityId: number;
    photoId: number;
    activityName: string;
    count: number;
  } | null>(null);
  let lightbox = $state<{ activityId: number; initialIndex: number } | null>(
    null,
  );

  let lastSemesterId = untrack(() => semesterId);
  $effect(() => {
    const currentSemesterId = semesterId;
    if (currentSemesterId === lastSemesterId) return;
    lastSemesterId = currentSemesterId;
    expanded = false;
    activities = [];
    loading = false;
    error = "";
    activityError = null;
    lightboxError = "";
    showUntagged = {};
    confirmPick = null;
    confirmDoneOpen = false;
    lightbox = null;
    onExpandedChange?.(student.studentId, false);
  });

  let lastCollapseSignal = untrack(() => collapseSignal);
  $effect(() => {
    const signal = collapseSignal;
    if (signal === lastCollapseSignal) return;
    lastCollapseSignal = signal;
    if (expanded) {
      expanded = false;
      onExpandedChange?.(student.studentId, false);
    }
  });

  function categoryTone(name: string): "english" | "ib" | "art" | "other" {
    const lower = name.toLowerCase();
    if (lower === "english") return "english";
    if (lower === "ib") return "ib";
    if (lower === "art") return "art";
    return "other";
  }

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
    onExpandedChange?.(student.studentId, expanded);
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

  function ineligibleReason(activity: ReportActivityPhotos): string | null {
    const chosen = student.activities;
    if (chosen.some((entry) => entry.activityId === activity.activityId)) {
      return null;
    }
    const clashing = chosen.find(
      (entry) => entry.categoryId === activity.categoryId,
    );
    if (clashing) {
      return `Category used by “${clashing.name}”`;
    }
    if (chosen.length >= 2) {
      return "2 activities selected";
    }
    return null;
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
          sort === "photos"
            ? activity.photos.filter(visibleByDefault).length
            : 0,
      }));

      ranked.sort((a, b) => {
        const newestFirst = b.activity.date.localeCompare(a.activity.date);
        const tieBreak =
          newestFirst || b.activity.activityId - a.activity.activityId;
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
    if (!photo.exists && !photo.selected) return;
    busyPhoto = photo.id;
    error = "";
    activityError = null;
    lightboxError = "";
    try {
      if (photo.selected) {
        await api.unselectReportPhoto(student.studentId, photo.id);
      } else if (selectedCount(activity) >= 3) {
        confirmPick = {
          activityId: activity.activityId,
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
          activityId: activity.activityId,
          photoId: photo.id,
          activityName: activity.name,
          count: selectedCount(activity),
        };
      } else {
        activityError = { activityId: activity.activityId, message };
        if (lightbox) {
          lightboxError = message;
        }
      }
    } finally {
      busyPhoto = null;
    }
  }

  async function confirmOverLimit() {
    if (!confirmPick) return;
    const { activityId, photoId } = confirmPick;
    confirmPick = null;
    busyPhoto = photoId;
    error = "";
    activityError = null;
    lightboxError = "";
    try {
      await api.selectReportPhoto(student.studentId, photoId, true);
      await Promise.all([onchanged(), loadPhotos()]);
    } catch (cause) {
      const message = errorMessage(cause);
      activityError = { activityId, message };
      if (lightbox) {
        lightboxError = message;
      }
    } finally {
      busyPhoto = null;
    }
  }

  async function commitDone(nextDone: boolean): Promise<boolean> {
    if (savingDone) return false;
    savingDone = true;
    error = "";
    try {
      await api.setReportDone(student.studentId, semesterId, nextDone);
      await onchanged();
      onDoneChanged?.(student, nextDone);
      return true;
    } catch (cause) {
      error = errorMessage(cause);
      return false;
    } finally {
      savingDone = false;
    }
  }

  async function handleDoneChange(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const nextDone = input.checked;
    if (savingDone) {
      input.checked = student.done;
      return;
    }
    if (nextDone && student.activities.length === 0) {
      input.checked = false;
      return;
    }
    if (nextDone && !student.ready) {
      input.checked = false;
      confirmDoneOpen = true;
      return;
    }
    const ok = await commitDone(nextDone);
    if (!ok) {
      input.checked = student.done;
    }
  }

  async function confirmNonReadyDone() {
    confirmDoneOpen = false;
    await commitDone(true);
  }

  let doneDisabled = $derived(
    savingDone || (student.activities.length === 0 && !student.done),
  );

  let gapLabel = $derived.by(() => {
    if (student.ready) return null;
    if (student.activities.length === 0) return "No selections";
    if (student.activities.length === 1) return "Needs 1 more activity";
    return null;
  });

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

  let lightboxSubtitle = $derived(
    lightboxActivity
      ? `${student.name} · ${lightboxActivity.name} (${selectedCount(lightboxActivity)} selected)`
      : undefined,
  );

  function openLightbox(activity: ReportActivityPhotos, photoId: number) {
    const photos = visible(activity);
    const initialIndex = photos.findIndex((photo) => photo.id === photoId);
    if (initialIndex === -1) return;
    lightboxError = "";
    lightbox = { activityId: activity.activityId, initialIndex };
  }

  function closeLightbox() {
    lightbox = null;
    lightboxError = "";
  }

  function onPhotoKeydown(
    event: KeyboardEvent,
    activity: ReportActivityPhotos,
    photo: ReportPhoto,
  ) {
    if (
      event.key.toLowerCase() === "i" &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey
    ) {
      event.preventDefault();
      openLightbox(activity, photo.id);
    }
  }

  function isLightboxSelected(item: LightboxItem): boolean {
    return (
      lightboxPhotos.find((photo) => photo.id === item.id)?.selected ?? false
    );
  }

  function toggleLightboxSelect(item: LightboxItem) {
    if (!lightboxActivity) return;
    const photo = lightboxPhotos.find((entry) => entry.id === item.id);
    if (!photo) return;
    void pick(lightboxActivity, photo);
  }

  function photoAriaLabel(photo: ReportPhoto): string {
    if (!photo.exists) {
      return `${photo.fileName} — file missing from Vault`;
    }
    const parts = [photo.fileName];
    if (photo.selected) parts.push("selected");
    if (!photo.tagged) parts.push("untagged");
    return parts.join(", ");
  }

  let bodyId = $derived(`report-row-body-${student.studentId}`);
</script>

<section class="student">
  <div class="head">
    <h3 class="student-heading">
      <button
        class="toggle"
        type="button"
        aria-expanded={expanded}
        aria-controls={bodyId}
        onclick={toggleExpanded}
      >
        <span class="chevron" class:open={expanded} aria-hidden="true">▸</span>
        <Avatar
          name={student.name}
          picturePath={student.picturePath}
          size={32}
          decorative
        />
        <span class="who">
          <span class="name">{student.name}</span>
          <span class="facts">
            {#if student.activities.length === 0}
              <span class="muted">No selected photos yet</span>
            {:else}
              {#each student.activities as act, index (act.activityId)}
                {#if index > 0}
                  <span class="sep" aria-hidden="true">·</span>
                {/if}
                <span class="fact-item">
                  <span
                    class="category small"
                    data-category={categoryTone(act.categoryName)}
                  >
                    {act.categoryName}
                  </span>
                  <span class="fact-name">{act.name}</span>
                  <span class="tabular-nums fact-count">{act.photoCount}</span>
                </span>
              {/each}
            {/if}
          </span>
        </span>
      </button>
    </h3>

    <div class="side">
      {#if gapLabel}
        <span class="gap">{gapLabel}</span>
      {/if}
      {#each student.warnings as warning (warning)}
        <span class="warn">{warning}</span>
      {/each}
      {#if student.ready}
        <span class="ok" title={READY_TOOLTIP}>Ready</span>
      {/if}
      <label
        class="done"
        class:disabled={doneDisabled}
        title={student.activities.length === 0 && !student.done
          ? "Select photos before marking Done."
          : "You reviewed this report. Done clears automatically if its Report selection changes."}
      >
        <input
          type="checkbox"
          checked={student.done}
          disabled={doneDisabled}
          onchange={handleDoneChange}
        />
        Done
      </label>
    </div>
  </div>

  {#if !expanded && error}
    <p class="banner-error row-error" role="alert">{error}</p>
  {/if}

  {#if expanded}
    <div id={bodyId} class="body">
      {#if error}
        <p class="banner-error" role="alert">{error}</p>
      {/if}

      <div class="body-top">
        <p class="hint muted">
          Choose two activities from different Categories, with two or three
          selected photos each.
        </p>

        {#if !loading && activities.length > 1}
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
        {/if}
      </div>

      {#if loading}
        <p class="muted" role="status">Loading photos…</p>
      {:else if activities.length === 0}
        <p class="muted empty-photos">
          No tagged photos in this Semester's English, IB or Art activities yet.
          <a class="inline-link" href="/activities">Tag photos in Activities</a>.
        </p>
      {:else}
        {#each sortedActivities as activity (activity.activityId)}
          {@const useCount = useCountFor(activity.activityId)}
          {@const reason = ineligibleReason(activity)}
          {@const untagged = untaggedCount(activity)}
          {@const selected = selectedCount(activity)}
          <div class="activity" class:ineligible={reason !== null}>
            <div class="activity-head">
              <span
                class="category"
                data-category={categoryTone(activity.categoryName)}
              >
                {activity.categoryName}
              </span>
              <span class="activity-name">{activity.name}</span>
              <span class="count tabular-nums">
                {useCount === 0
                  ? "Not yet used"
                  : `Used by ${useCount} ${useCount === 1 ? "student" : "students"}`}
              </span>
              <span class="count tabular-nums" class:low={selected === 1}>
                {selected} selected
              </span>
              {#if reason}
                <span class="ineligible-badge">{reason}</span>
              {/if}
              {#if untagged > 0}
                <button
                  class="btn ghost small"
                  type="button"
                  aria-pressed={!!showUntagged[activity.activityId]}
                  onclick={() =>
                    (showUntagged[activity.activityId] =
                      !showUntagged[activity.activityId])}
                >
                  {showUntagged[activity.activityId]
                    ? "Hide untagged"
                    : `Show ${untagged} untagged`}
                </button>
              {/if}
            </div>

            {#if activityError && activityError.activityId === activity.activityId}
              <p class="banner-error activity-alert" role="alert">
                {activityError.message}
              </p>
            {/if}

            <div class="photos">
              {#each visible(activity) as photo (photo.id)}
                <div class="photo-tile">
                  <button
                    class="photo"
                    class:selected={photo.selected}
                    class:is-missing={!photo.exists}
                    type="button"
                    title={photo.fileName}
                    aria-label={photoAriaLabel(photo)}
                    aria-pressed={photo.selected}
                    disabled={busyPhoto === photo.id ||
                      (!photo.exists && !photo.selected)}
                    onclick={() => pick(activity, photo)}
                    onkeydown={(event) => onPhotoKeydown(event, activity, photo)}
                  >
                    {#if photo.exists}
                      <img src={mediaUrl(photo.path)} alt="" />
                    {:else}
                      <span class="missing" aria-hidden="true">
                        <span class="missing-icon">⛌</span>
                        <span class="missing-label">Missing</span>
                      </span>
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
                    title="Inspect photo (I)"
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
      {/if}
    </div>
  {/if}
</section>

{#if lightbox && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightbox.initialIndex}
    subtitle={lightboxSubtitle}
    error={lightboxError || undefined}
    busy={busyPhoto !== null}
    isSelected={isLightboxSelected}
    ontoggleSelect={toggleLightboxSelect}
    onclose={closeLightbox}
  />
{/if}

{#if confirmPick}
  <Modal title="More than three photos" onclose={() => (confirmPick = null)}>
    <p class="muted">
      {student.name}'s “{confirmPick.activityName}” already has
      {confirmPick.count} selected photos. Add photo #{confirmPick.count + 1}?
      More than three photos marks this report not Ready.
    </p>
    <div class="actions">
      <button type="button" class="btn" onclick={() => (confirmPick = null)}>
        Cancel
      </button>
      <button type="button" class="btn primary" onclick={confirmOverLimit}>
        Add photo #{confirmPick.count + 1}
      </button>
    </div>
  </Modal>
{/if}

{#if confirmDoneOpen}
  <Modal
    title="Mark report as Done?"
    onclose={() => (confirmDoneOpen = false)}
  >
    <p class="muted">
      {student.name}'s report is not Ready yet. Reports need two activities from
      different Categories, with two or three selected photos each. Mark Done
      anyway?
    </p>
    <div class="actions">
      <button
        type="button"
        class="btn"
        onclick={() => (confirmDoneOpen = false)}
      >
        Cancel
      </button>
      <button type="button" class="btn primary" onclick={confirmNonReadyDone}>
        Mark Done anyway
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
    transition: background var(--motion-fast) var(--ease);
  }

  .head:hover {
    background: var(--surface-2);
  }

  .student-heading {
    margin: 0;
    flex: 1;
    min-width: 0;
    font-size: inherit;
    font-weight: inherit;
    letter-spacing: normal;
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    width: 100%;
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
    font-size: 0.9rem;
    line-height: 1;
    transition: transform var(--motion-fast) var(--ease);
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: 0.16rem;
    min-width: 0;
  }

  .name {
    font-weight: 700;
    font-size: 0.95rem;
  }

  .facts {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    font-size: 0.8rem;
    color: var(--muted);
    min-width: 0;
  }

  .fact-item {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    min-width: 0;
  }

  .fact-name {
    color: var(--ink);
  }

  .fact-count {
    font-weight: 600;
    color: var(--muted);
  }

  .sep {
    color: var(--muted);
  }

  .side {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .gap {
    background: var(--surface-2);
    border: 1px solid var(--line-hover);
    color: var(--muted);
    border-radius: 999px;
    padding: 0.14rem 0.55rem;
    font-size: 0.74rem;
    font-weight: 600;
  }

  .warn {
    background: var(--warn-soft);
    color: var(--warn);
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

  .done.disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .done input {
    width: auto;
    accent-color: var(--accent);
  }

  .row-error {
    margin: 0 0.85rem 0.65rem;
  }

  .body {
    border-top: 1px solid var(--line);
    padding: 0.85rem 0.9rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.9rem;
    background: var(--surface-2);
  }

  .body-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .sort {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    font-size: 0.84rem;
    color: var(--muted);
  }

  .sort select {
    width: auto;
    max-width: 100%;
    padding: 0.38rem 1.8rem 0.38rem 0.6rem;
    color: var(--ink);
  }

  .activity.ineligible .photos {
    opacity: 0.52;
  }

  .activity.ineligible .activity-name {
    color: var(--muted);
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
    color: var(--ink);
    background: var(--line);
    padding: 0.12rem 0.48rem;
    border-radius: 999px;
  }

  .category.small {
    font-size: 0.64rem;
    padding: 0.08rem 0.4rem;
  }

  .category[data-category="english"] {
    color: #26486b;
    background: #e5eef6;
  }

  .category[data-category="ib"] {
    color: #5b375e;
    background: #f1e8f2;
  }

  .category[data-category="art"] {
    color: #7c421e;
    background: #f7eae0;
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
    color: var(--warn);
    font-weight: 600;
  }

  .ineligible-badge {
    font-size: 0.73rem;
    font-weight: 600;
    color: var(--muted);
    background: var(--surface);
    border: 1px solid var(--line-hover);
    border-radius: 999px;
    padding: 0.1rem 0.5rem;
  }

  .activity-alert {
    margin: 0 0 0.55rem;
  }

  .photos {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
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
    transition:
      opacity var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease);
  }

  .photo:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .photo.is-missing {
    border-color: var(--line-hover);
  }

  .zoom-btn {
    position: absolute;
    left: 0.25rem;
    top: 0.25rem;
    width: 1.85rem;
    height: 1.85rem;
    border-radius: 7px;
    border: 1px solid rgba(255, 255, 255, 0.28);
    background: rgba(28, 31, 26, 0.72);
    color: #fff;
    font-size: 0.85rem;
    line-height: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    cursor: pointer;
    opacity: 0.78;
    transition:
      opacity var(--motion-fast) var(--ease),
      background var(--motion-fast) var(--ease);
  }

  .photo-tile:hover .zoom-btn,
  .photo-tile:focus-within .zoom-btn,
  .zoom-btn:focus-visible {
    opacity: 1;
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
    width: 1.3rem;
    height: 1.3rem;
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
    background: rgba(28, 31, 26, 0.72);
    color: #fff;
    font-size: 0.64rem;
    padding: 0.08rem 0.34rem;
    border-radius: 999px;
  }

  .missing {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.15rem;
    height: 100%;
    color: var(--muted);
    padding: 0.35rem;
  }

  .missing-icon {
    font-size: 1rem;
    line-height: 1;
  }

  .missing-label {
    font-size: 0.68rem;
    font-weight: 600;
  }

  .hint {
    margin: 0;
    font-size: 0.8rem;
  }

  .empty-photos {
    margin: 0;
    font-size: 0.88rem;
  }

  .inline-link {
    color: var(--accent-dark);
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }
</style>
