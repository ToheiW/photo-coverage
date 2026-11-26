<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { goto } from "$app/navigation";
  import { save } from "@tauri-apps/plugin-dialog";
  import {
    api,
    errorMessage,
    type ActivityDetail,
    type RosterEntry,
  } from "$lib/api";
  import { onFileDrop } from "$lib/dragDrop";
  import { formatDate, isPhotographed, isTypingTarget } from "$lib/utils";
  import Avatar from "./Avatar.svelte";
  import CoverageBadge from "./CoverageBadge.svelte";
  import Modal from "./Modal.svelte";
  import ActivityForm from "./ActivityForm.svelte";
  import RosterEditor from "./RosterEditor.svelte";
  import PhotoPile from "./PhotoPile.svelte";
  import PhotoSort from "./PhotoSort.svelte";
  import FaceTray from "./FaceTray.svelte";

  let { activityId }: { activityId: number } = $props();

  let detail = $state<ActivityDetail | null>(null);
  let loading = $state(true);
  let error = $state("");
  let addError = $state("");
  let onlyMissing = $state(false);
  let editOpen = $state(false);
  let rosterOpen = $state(false);
  let deleteOpen = $state(false);
  let deleting = $state(false);
  let dragging = $state(false);
  let applyingTags = $state(false);
  let notice = $state("");
  let photosMode = $state<"tag" | "sort">("tag");
  let popped = $state<number[]>([]);
  let exporting = $state(false);
  let exportNotice = $state("");
  let exportError = $state("");
  let focusPhotoId = $state<number | null>(null);
  let opened = false;
  let faceTimer: ReturnType<typeof setTimeout> | null = null;

  const popTimers = new Map<number, ReturnType<typeof setTimeout>>();

  onDestroy(() => {
    if (faceTimer) clearTimeout(faceTimer);
  });

  function scheduleFacePoll() {
    if (faceTimer) clearTimeout(faceTimer);
    faceTimer = setTimeout(() => void pollFaces(), 800);
  }

  async function pollFaces() {
    if (!detail) return;
    try {
      const faces = await api.getFaceActivity(activityId);
      if (!detail) return;
      detail.faces = faces;
      if (faces.job.status === "running") {
        scheduleFacePoll();
      } else {
        const refreshed = await api.getActivity(activityId);
        detail = refreshed;
      }
    } catch {
      // The next reload or visit will pick the job up again.
    }
  }

  async function beginFaceWork() {
    if (!detail || detail.faces.job.consentedChildren === 0) return;
    const job = detail.faces.job;
    if (job.status === "running") {
      scheduleFacePoll();
      return;
    }
    // Compare with the photos on screen, not the stored totals: a job that
    // finished before photos were dropped in has to start again.
    if (job.status === "done" && job.analysed >= detail.photos.length) return;
    try {
      const updated = await api.startFaceAnalysis(activityId);
      if (!detail) return;
      detail.faces.job = updated;
      if (updated.status === "running") scheduleFacePoll();
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  function showPhoto(photoId: number) {
    focusPhotoId = photoId;
    setTimeout(() => {
      if (focusPhotoId === photoId) focusPhotoId = null;
    }, 1600);
  }

  function markPop(studentId: number) {
    popped = [...popped, studentId];
    const running = popTimers.get(studentId);
    if (running) clearTimeout(running);
    popTimers.set(
      studentId,
      setTimeout(() => {
        popped = popped.filter((id) => id !== studentId);
        popTimers.delete(studentId);
      }, 220),
    );
  }

  async function load(id: number) {
    try {
      const data = await api.getActivity(id);
      if (id !== activityId) return;
      detail = data;
      error = "";
      api.setLastActivityId(id).catch(() => {});
      if (!opened) {
        opened = true;
        // Give the grid a moment to fetch its previews before the analyser
        // starts competing for the same CPU and disk.
        setTimeout(() => void beginFaceWork(), 900);
      }
    } catch (cause) {
      if (id !== activityId) return;
      detail = null;
      error = errorMessage(cause);
    } finally {
      if (id === activityId) loading = false;
    }
  }

  function reload() {
    void load(activityId);
  }

  $effect(() => {
    const id = activityId;
    loading = true;
    void load(id);
  });

  let photographed = $derived(
    detail ? detail.roster.filter((row) => isPhotographed(row.photoCount)).length : 0,
  );
  let total = $derived(detail?.roster.length ?? 0);
  let missing = $derived(Math.max(0, total - photographed));
  let percent = $derived(total === 0 ? 0 : Math.round((photographed / total) * 100));

  let rows = $derived(
    detail
      ? onlyMissing
        ? detail.roster.filter((row) => !isPhotographed(row.photoCount))
        : detail.roster
      : [],
  );

  async function setCount(row: RosterEntry, value: number) {
    if (!detail) return;
    const before = row.photoCount;
    const count = Math.max(0, Math.floor(Number.isFinite(value) ? value : 0));
    row.photoCount = count;
    if (before === 0 && count > 0) markPop(row.studentId);
    try {
      await api.setPhotoCount(activityId, row.studentId, count);
    } catch (cause) {
      error = errorMessage(cause);
      reload();
    }
  }

  async function applyTags() {
    applyingTags = true;
    notice = "";
    error = "";
    try {
      const changed = await api.applyTagCounts(activityId);
      await load(activityId);
      notice =
        changed === 0
          ? "All counts already match or exceed the tagged photos."
          : `Raised ${changed} ${changed === 1 ? "count" : "counts"} from tagged photos.`;
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      applyingTags = false;
    }
  }

  async function exportCoverage() {
    if (!detail) return;
    exportNotice = "";
    exportError = "";
    const stem =
      detail.activity.name.replace(/[\\/:*?"<>|]/g, "-").trim() || "coverage";
    const destination = await save({
      title: "Save coverage as CSV",
      defaultPath: `${stem} coverage.csv`,
      filters: [{ name: "CSV", extensions: ["csv"] }],
    });
    if (typeof destination !== "string") return;

    exporting = true;
    try {
      const rows = await api.exportCoverage(activityId, destination);
      exportNotice = `Exported coverage for ${rows} ${
        rows === 1 ? "student" : "students"
      }.`;
    } catch (cause) {
      exportError = errorMessage(cause);
    } finally {
      exporting = false;
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (isTypingTarget(event.target)) return;
    if (editOpen || rosterOpen || deleteOpen) return;
    if (event.key !== "m" && event.key !== "M") return;
    event.preventDefault();
    onlyMissing = !onlyMissing;
  }

  async function addPaths(paths: string[]) {
    addError = "";
    try {
      const photos = await api.addPhotos(activityId, paths);
      if (detail) detail.photos = photos;
      void beginFaceWork();
    } catch (cause) {
      addError = errorMessage(cause);
    }
  }

  async function removeActivity() {
    if (!detail) return;
    deleting = true;
    error = "";
    try {
      await api.deleteActivity(activityId);
      await goto("/activities");
    } catch (cause) {
      error = errorMessage(cause);
      deleting = false;
      deleteOpen = false;
    }
  }

  onMount(() =>
    onFileDrop((type, paths) => {
      if (editOpen || rosterOpen || deleteOpen) return;
      if (type === "enter" || type === "over") {
        dragging = true;
      } else if (type === "leave") {
        dragging = false;
      } else {
        dragging = false;
        if (paths.length > 0) void addPaths(paths);
      }
    }),
  );
</script>

<svelte:window onkeydown={onkeydown} />

{#if loading}
  <p class="muted">Loading…</p>
{:else if error && !detail}
  <div class="empty">
    <p>{error}</p>
    <a class="btn" href="/activities">Back to activities</a>
  </div>
{:else if detail}
  <div class="page-head">
    <div>
      <a class="back" href="/activities">← Activities</a>
      <h1>{detail.activity.name}</h1>
      <p class="muted">
        {formatDate(detail.activity.date)}
        {#if detail.activity.semesterName}
          · {detail.activity.semesterName}
        {/if}
        {#if detail.activity.categoryName}
          · {detail.activity.categoryName}
        {/if}
        {#if detail.activity.description}
          · {detail.activity.description}
        {/if}
      </p>
    </div>
    <div class="actions">
      <button
        class="btn"
        type="button"
        onclick={exportCoverage}
        disabled={exporting || detail.roster.length === 0}
        title="Save this roster as a CSV file"
      >
        {exporting ? "Exporting…" : "Export coverage"}
      </button>
      <button class="btn" type="button" onclick={() => (rosterOpen = true)}>
        Edit roster
      </button>
      <button class="btn" type="button" onclick={() => (editOpen = true)}>
        Edit
      </button>
      <button class="btn danger" type="button" onclick={() => (deleteOpen = true)}>
        Delete
      </button>
    </div>
  </div>

  {#if error}
    <p class="banner-error">{error}</p>
  {/if}
  {#if exportError}
    <p class="banner-error">{exportError}</p>
  {/if}
  {#if exportNotice}
    <p class="banner-notice">{exportNotice}</p>
  {/if}

  <section class="coverage card">
    <div class="coverage-top">
      <div>
        <p class="coverage-line">
          <strong>
            {#key photographed}
              <span class="figure-value">{photographed}</span>
            {/key}
          </strong>
          of {total} photographed
        </p>
        <p class="muted coverage-note">
          {#if total === 0}
            There is no roster for this activity yet.
          {:else if missing === 0}
            Everyone on the roster has a photo.
          {:else}
            {missing}
            {missing === 1 ? "student still needs" : "students still need"} a photo.
          {/if}
        </p>
      </div>
      <CoverageBadge {photographed} total={total} />
    </div>
    <div class="bar" aria-hidden="true">
      <div style={`width:${percent}%`}></div>
    </div>
  </section>

  <section class="roster card">
    <header class="section-head">
      <div>
        <h2>Roster</h2>
        <span class="muted">{total} students</span>
      </div>
      <div class="roster-tools">
        <button
          type="button"
          class="btn small"
          title="Sets each count to the higher of its current value and the number of photos tagged to that student. Nothing changes until you press it."
          disabled={applyingTags || detail.roster.length === 0}
          onclick={applyTags}
        >
          {applyingTags ? "Syncing…" : "Sync counts from tags"}
        </button>
        <button
          type="button"
          class="btn small"
          class:primary={onlyMissing}
          title="Show only students with no photos yet (press M)"
          onclick={() => (onlyMissing = !onlyMissing)}
        >
          Only missing ({missing})
        </button>
      </div>
    </header>

    {#if notice}
      <p class="banner-notice">{notice}</p>
    {/if}

    {#if detail.roster.length === 0}
      <div class="empty roster-empty">
        <p>Nobody is on this roster yet.</p>
        <button
          class="btn"
          type="button"
          onclick={() => (rosterOpen = true)}
        >
          Add students to the roster
        </button>
      </div>
    {:else if rows.length === 0}
      <div class="empty roster-empty">
        Everyone on this roster has a photo.
      </div>
    {:else}
      <ul class="people">
        {#each rows as row (row.studentId)}
          <li
            class="person"
            class:done={row.photoCount > 0}
            class:pop={popped.includes(row.studentId)}
            in:fade={{ duration: 150 }}
            out:fade={{ duration: 120 }}
          >
            <button
              type="button"
              class="tick"
              class:on={row.photoCount > 0}
              aria-label={row.photoCount > 0
                ? `Mark ${row.name} as not photographed`
                : `Mark ${row.name} as photographed`}
              onclick={() => setCount(row, row.photoCount > 0 ? 0 : 1)}
            >
              {#if row.photoCount > 0}✓{/if}
            </button>
            <Avatar name={row.name} picturePath={row.picturePath} size={34} />
            <div class="who">
              <span class="who-name">{row.name}</span>
              {#if !row.active}
                <span class="inactive">Inactive</span>
              {/if}
              {#if row.faceTagCount > 0}
                <span
                  class="face-mark"
                  title="Face tags exist for this child. The photo count only moves when you sync."
                >
                  face
                </span>
              {/if}
            </div>
            <div class="stepper">
              <button
                type="button"
                class="step"
                aria-label={`One fewer photo of ${row.name}`}
                disabled={row.photoCount === 0}
                onclick={() => setCount(row, row.photoCount - 1)}
              >
                −
              </button>
              <input
                class="count"
                type="number"
                min="0"
                placeholder="0"
                aria-label={`Photos of ${row.name}`}
                value={row.photoCount === 0 ? "" : row.photoCount}
                onchange={(event) =>
                  setCount(row, Number(event.currentTarget.value))}
              />
              <button
                type="button"
                class="step"
                aria-label={`One more photo of ${row.name}`}
                onclick={() => setCount(row, row.photoCount + 1)}
              >
                +
              </button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </section>

  <section class="photos">
    <header class="section-head">
      <div>
        <h2>Photos</h2>
        <span class="muted">
          {detail.photos.length} {detail.photos.length === 1 ? "file" : "files"}
          · drop more anywhere on this screen
        </span>
      </div>
      <div class="mode-toggle" role="group" aria-label="Photo view">
        <button
          type="button"
          class:on={photosMode === "tag"}
          onclick={() => (photosMode = "tag")}
        >
          Tag
        </button>
        <button
          type="button"
          class:on={photosMode === "sort"}
          onclick={() => (photosMode = "sort")}
        >
          Sort
        </button>
      </div>
    </header>

    {#if addError}
      <p class="banner-error">{addError}</p>
    {/if}

    {#if detail.faces.job.consentedChildren > 0}
      <FaceTray
        activityId={activityId}
        faces={detail.faces}
        photos={detail.photos}
        onchanged={reload}
        onshow={showPhoto}
      />
    {:else}
      <p class="muted face-off">
        No child has face matching enabled. Turn it on from a student's page to
        get suggestions here.
      </p>
    {/if}

    {#if photosMode === "tag"}
      <div in:fade={{ duration: 160 }}>
        <PhotoPile
          photos={detail.photos}
          roster={detail.roster}
          suggestions={detail.faces.suggestions}
          onchanged={reload}
          {focusPhotoId}
        />
      </div>
    {:else}
      <div in:fade={{ duration: 160 }}>
        <PhotoSort photos={detail.photos} roster={detail.roster} />
      </div>
    {/if}
  </section>

  {#if editOpen}
    <ActivityForm
      activity={detail.activity}
      onclose={() => (editOpen = false)}
      onsaved={() => {
        editOpen = false;
        reload();
      }}
    />
  {/if}

  {#if rosterOpen}
    <RosterEditor
      activityId={activityId}
      roster={detail.roster}
      onclose={() => (rosterOpen = false)}
      onsaved={() => {
        rosterOpen = false;
        reload();
      }}
    />
  {/if}

  {#if deleteOpen}
    <Modal title="Delete activity?" onclose={() => (deleteOpen = false)}>
      <p class="muted delete-copy">
        Deleting “{detail.activity.name}” also removes its roster and the list of
        photos attached to it. Photo files on disk are left untouched.
      </p>
      <div class="delete-actions">
        <button type="button" class="btn" onclick={() => (deleteOpen = false)}>
          Cancel
        </button>
        <button
          type="button"
          class="btn danger-solid"
          onclick={removeActivity}
          disabled={deleting}
        >
          {deleting ? "Deleting…" : "Delete activity"}
        </button>
      </div>
    </Modal>
  {/if}

  {#if dragging}
    <div class="drop-overlay">
      <div class="drop-card">Drop photos to add them to this activity</div>
    </div>
  {/if}
{:else}
  <p class="muted">Loading…</p>
{/if}

<style>
  .back {
    display: inline-block;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
    text-decoration: none;
    margin-bottom: 0.35rem;
  }

  .back:hover {
    color: var(--ink);
  }

  .page-head h1 {
    margin-bottom: 0.15rem;
  }

  .coverage {
    padding: 1.1rem 1.25rem;
    margin-bottom: 1.25rem;
  }

  .coverage-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .coverage-line {
    margin: 0;
    font-size: 1.05rem;
  }

  .coverage-line strong {
    font-size: 1.4rem;
    color: var(--accent-dark);
  }

  .coverage-note {
    margin: 0.15rem 0 0;
  }

  .bar {
    margin-top: 0.85rem;
    height: 8px;
    border-radius: 999px;
    background: #ece7db;
    overflow: hidden;
  }

  .bar > div {
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    transition: width 200ms var(--ease);
  }

  .figure-value {
    display: inline-block;
    animation: figure-in var(--motion) var(--ease);
  }

  @keyframes figure-in {
    from {
      opacity: 0;
      transform: translateY(-2px);
    }
  }

  .roster {
    padding: 0.35rem 1.25rem 0.5rem;
    margin-bottom: 1.5rem;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.75rem 0;
  }

  .section-head > div {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .roster-tools {
    flex: none;
    justify-content: flex-end;
  }

  .mode-toggle {
    flex: none;
    align-items: stretch;
    flex-wrap: nowrap;
    gap: 0;
    border: 1px solid var(--line);
    border-radius: 9px;
    overflow: hidden;
    background: var(--surface);
  }

  .mode-toggle button {
    border: none;
    background: transparent;
    padding: 0.3rem 0.85rem;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
  }

  .mode-toggle button + button {
    border-left: 1px solid var(--line);
  }

  .mode-toggle button.on {
    background: var(--accent-soft);
    color: var(--accent-dark);
  }

  .banner-notice {
    margin: 0 0 0.5rem;
  }

  .people {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .person {
    display: flex;
    align-items: center;
    gap: 0.7rem;
    padding: 0.55rem 0.35rem;
    margin: 0 -0.35rem;
    border-top: 1px solid var(--line);
    border-radius: 8px;
    transition: background-color var(--motion-fast) var(--ease);
  }

  @media (hover: hover) {
    .person:hover {
      background: var(--surface-2);
    }
  }

  .person.pop .tick,
  .person.pop .count {
    animation: count-pop var(--motion) var(--ease);
  }

  @keyframes count-pop {
    0% {
      transform: scale(0.82);
    }
    70% {
      transform: scale(1.12);
    }
    100% {
      transform: scale(1);
    }
  }

  .person.done .who-name {
    color: var(--muted);
  }

  .tick {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border: 1.5px solid #cfc8b8;
    background: transparent;
    color: #fff;
    font-size: 0.75rem;
    line-height: 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    flex: none;
  }

  .tick.on {
    background: var(--accent);
    border-color: var(--accent);
  }

  .who {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 0.45rem;
    min-width: 0;
  }

  .who-name {
    font-weight: 600;
    font-size: 0.95rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .face-mark {
    font-size: 0.58rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.05rem 0.35rem;
    border-radius: 999px;
    flex: none;
  }

  .face-off {
    margin: 0 0 0.9rem;
    font-size: 0.8rem;
  }

  .inactive {
    font-size: 0.66rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.05rem 0.4rem;
    border-radius: 999px;
    flex: none;
  }

  .stepper {
    display: flex;
    align-items: center;
    gap: 0.2rem;
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 0.15rem;
  }

  .step {
    width: 26px;
    height: 26px;
    border: none;
    border-radius: 7px;
    background: transparent;
    font-size: 1rem;
    font-weight: 700;
    color: var(--muted);
    cursor: pointer;
  }

  .step:hover:not(:disabled) {
    background: #fff;
    color: var(--ink);
  }

  .step:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .count {
    width: 46px;
    padding: 0.2rem 0.1rem;
    text-align: center;
    border-radius: 7px;
    background: #fff;
    font-weight: 600;
    font-size: 0.9rem;
    -moz-appearance: textfield;
    appearance: textfield;
  }

  .count::-webkit-outer-spin-button,
  .count::-webkit-inner-spin-button {
    -webkit-appearance: none;
    margin: 0;
  }

  .roster-empty {
    margin-bottom: 0.75rem;
  }

  .roster-empty p {
    margin: 0 0 0.8rem;
  }

  .photos {
    margin-bottom: 2rem;
  }

  .drop-overlay {
    position: fixed;
    inset: 0;
    background: rgba(47, 111, 94, 0.16);
    border: 2px dashed var(--accent);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 40;
    pointer-events: none;
  }

  .drop-card {
    background: var(--accent);
    color: #fff;
    font-weight: 700;
    padding: 0.8rem 1.4rem;
    border-radius: 999px;
    box-shadow: var(--shadow);
  }

  .delete-copy {
    margin: 0 0 1rem;
  }

  .delete-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }
</style>
