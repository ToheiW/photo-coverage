<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { goto } from "$app/navigation";
  import { open } from "@tauri-apps/plugin-dialog";
  import { ActivityStore } from "$lib/activity.svelte";
  import { onFileDrop } from "$lib/dragDrop";
  import { formatDate, isTypingTarget } from "$lib/utils";
  import {
    NO_REPORT_CATEGORY_TOOLTIP,
    REPORT_CATEGORY_TOOLTIP,
  } from "$lib/tooltipCopy";
  import Avatar from "./Avatar.svelte";
  import CoverageBadge from "./CoverageBadge.svelte";
  import Modal from "./Modal.svelte";
  import ActivityForm from "./ActivityForm.svelte";
  import RosterEditor from "./RosterEditor.svelte";
  import PhotoPile from "./PhotoPile.svelte";
  import PhotoSort from "./PhotoSort.svelte";
  import FaceTray from "./FaceTray.svelte";
  import StatusNotice from "./StatusNotice.svelte";
  import Toast from "./Toast.svelte";
  import Tooltip from "./Tooltip.svelte";

  let { activityId }: { activityId: number } = $props();

  // The route remounts this screen per activity id, so the store only ever
  // sees the id it was constructed with.
  // svelte-ignore state_referenced_locally
  const activity = new ActivityStore(activityId);
  activity.onCountRose(markPop);
  void activity.open();

  let editOpen = $state(false);
  let rosterOpen = $state(false);
  let deleteOpen = $state(false);
  let dragging = $state(false);
  let photosMode = $state<"tag" | "sort">("tag");
  let popped = $state<number[]>([]);
  let focusPhotoId = $state<number | null>(null);

  const popTimers = new Map<number, ReturnType<typeof setTimeout>>();

  onDestroy(() => activity.dispose());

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

  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (isTypingTarget(event.target)) return;
    if (editOpen || rosterOpen || deleteOpen || document.querySelector('[role="dialog"]')) return;
    if (event.key !== "m" && event.key !== "M") return;
    event.preventDefault();
    activity.onlyMissing = !activity.onlyMissing;
  }

  async function removeActivity() {
    if (await activity.delete()) {
      await goto("/activities");
    } else {
      deleteOpen = false;
    }
  }

  async function pickPhotos() {
    const picked = await open({
      multiple: true,
      title: "Add photos",
      filters: [
        {
          name: "Images",
          extensions: ["jpg", "jpeg", "png", "heic", "heif", "webp", "bmp", "gif"],
        },
      ],
    });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (paths.length > 0) await activity.addPhotos(paths);
  }

  onMount(() =>
    onFileDrop((type, paths) => {
      if (
        editOpen ||
        rosterOpen ||
        deleteOpen ||
        document.querySelector('[role="dialog"]')
      ) {
        dragging = false;
        return;
      }
      if (type === "enter" || type === "over") {
        dragging = true;
      } else if (type === "leave") {
        dragging = false;
      } else {
        dragging = false;
        if (paths.length > 0) void activity.addPhotos(paths);
      }
    }),
  );
</script>

<svelte:window onkeydown={onkeydown} />

{#if activity.loading}
  <p class="muted">Loading…</p>
{:else if activity.error && !activity.detail}
  <div class="empty">
    <p>{activity.error}</p>
    <a class="btn" href="/activities">Back to activities</a>
  </div>
{:else if activity.detail}
  <div class="page-head">
    <div>
      <a class="back" href="/activities">← Activities</a>
      <h1>{activity.detail.activity.name}</h1>
      <p class="muted">
        {formatDate(activity.detail.activity.date)}
        {#if activity.detail.activity.semesterName}
          · {activity.detail.activity.semesterName}
        {/if}
        {#if activity.detail.activity.categoryName}
          · <Tooltip
            text={REPORT_CATEGORY_TOOLTIP}
            focusable
            underline
          >{activity.detail.activity.categoryName}</Tooltip>
        {:else}
          · <Tooltip
            text={NO_REPORT_CATEGORY_TOOLTIP}
            focusable
            underline
          >No report category</Tooltip>
        {/if}
        {#if activity.detail.activity.description}
          · {activity.detail.activity.description}
        {/if}
      </p>
    </div>
    <div class="actions">
      {#if activity.detail.roster.length === 0}
        <Tooltip text="Add students to this Roster before exporting Coverage." focusable>
          <button class="btn" type="button" disabled>Export coverage</button>
        </Tooltip>
      {:else}
        <Tooltip text="Save this Roster and its manual photo counts as a CSV file.">
          <button
            class="btn"
            type="button"
            onclick={() => activity.exportCoverage()}
            disabled={activity.exporting}
          >
            {activity.exporting ? "Exporting…" : "Export coverage"}
          </button>
        </Tooltip>
      {/if}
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

  {#if activity.error}
    <p class="banner-error">{activity.error}</p>
  {/if}
  {#if activity.exportError}
    <p class="banner-error">{activity.exportError}</p>
  {/if}
  <StatusNotice
    message={activity.exportNotice}
    ondismiss={() => (activity.exportNotice = "")}
  />

  <section class="coverage card">
    <div class="coverage-top">
      <div>
        <p class="coverage-line">
          <strong>
            {#key activity.photographed}
              <span class="figure-value">{activity.photographed}</span>
            {/key}
          </strong>
          of {activity.total}
          <Tooltip
            text="Coverage uses the manual count. Tagged photo files change it only when Sync counts from tags is used."
            focusable
            underline
          >photographed</Tooltip>
        </p>
        <p class="muted coverage-note">
          {#if activity.total === 0}
            There is no roster for this activity yet.
          {:else if activity.missing === 0}
            Everyone on the roster has a photo.
          {:else}
            {activity.missing}
            {activity.missing === 1
              ? "student still needs"
              : "students still need"} a photo.
          {/if}
        </p>
      </div>
      <CoverageBadge
        photographed={activity.photographed}
        total={activity.total}
        missingStudents={activity.missingStudents}
      />
    </div>
    <div class="bar" aria-hidden="true">
      <div style={`width:${activity.percent}%`}></div>
    </div>
  </section>

  <section class="roster card">
    <header class="section-head">
      <div>
        <h2>Roster</h2>
        <span class="muted">{activity.total} students</span>
      </div>
      <div class="roster-tools">
        <Tooltip
          text="Sets each manual count to the higher of its current value and the number of tagged photos. Nothing changes until you press it."
          focusable={activity.detail.roster.length === 0}
        >
          <button
            type="button"
            class="btn small"
            disabled={activity.applyingTags || activity.detail.roster.length === 0}
            onclick={() => activity.syncCountsFromTags()}
          >
            {activity.applyingTags ? "Syncing…" : "Sync counts from tags"}
          </button>
        </Tooltip>
        <button
          type="button"
          class="btn small"
          class:primary={activity.onlyMissing}
          title="Show only students with no photos yet (press M)"
          onclick={() => (activity.onlyMissing = !activity.onlyMissing)}
        >
          Only missing ({activity.missing})
        </button>
      </div>
    </header>

    <StatusNotice
      message={activity.notice}
      ondismiss={() => (activity.notice = "")}
    />

    {#if activity.detail.roster.length === 0}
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
    {:else if activity.rows.length === 0}
      <div class="empty roster-empty">
        Everyone on this roster has a photo.
      </div>
    {:else}
      <ul class="people">
        {#each activity.rows as row (row.studentId)}
          <li
            class="person"
            class:photographed={row.photoCount > 0}
            class:pop={popped.includes(row.studentId)}
            in:fade={{ duration: 150 }}
            out:fade={{ duration: 120 }}
          >
            <button
              type="button"
              class="mark"
              aria-label={row.photoCount > 0
                ? `Mark ${row.name} as not photographed`
                : `Mark ${row.name} as photographed`}
              onclick={() =>
                activity.setCount(row, row.photoCount > 0 ? 0 : 1)}
            >
              {#if row.photoCount > 0}✓{/if}
            </button>
            <Avatar name={row.name} picturePath={row.picturePath} size={34} />
            <div class="who">
              <a class="who-name" href={`/students/${row.studentId}`}>{row.name}</a>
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
                onclick={() => activity.setCount(row, row.photoCount - 1)}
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
                  activity.setCount(row, Number(event.currentTarget.value))}
              />
              <button
                type="button"
                class="step"
                aria-label={`One more photo of ${row.name}`}
                onclick={() => activity.setCount(row, row.photoCount + 1)}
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
          {activity.detail.photos.length}
          {activity.detail.photos.length === 1 ? "file" : "files"}
          · drop more anywhere on this screen
        </span>
      </div>
      <div class="photos-tools">
        <button type="button" class="btn small" onclick={pickPhotos}>
          Add photos…
        </button>
        <div class="mode-toggle" role="group" aria-label="Photo view">
          <Tooltip text="Assign students to photos and review face suggestions.">
            <button
              type="button"
              class:on={photosMode === "tag"}
              onclick={() => (photosMode = "tag")}
            >
              Tag
            </button>
          </Tooltip>
          <Tooltip text="Group photos by tagged student and select files to export. Multi-tagged photos appear in each student's group.">
            <button
              type="button"
              class:on={photosMode === "sort"}
              onclick={() => (photosMode = "sort")}
            >
              Sort
            </button>
          </Tooltip>
        </div>
      </div>
    </header>

    {#if activity.addError}
      <p class="banner-error">{activity.addError}</p>
    {/if}

    {#if activity.detail.faces.job.consentedChildren > 0}
      <FaceTray
        activityId={activityId}
        faces={activity.detail.faces}
        photos={activity.detail.photos}
        onchanged={() => activity.reload()}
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
          photos={activity.detail.photos}
          roster={activity.detail.roster}
          suggestions={activity.detail.faces.suggestions}
          onchanged={() => activity.reload()}
          {focusPhotoId}
        />
      </div>
    {:else}
      <div in:fade={{ duration: 160 }}>
        <PhotoSort
          photos={activity.detail.photos}
          roster={activity.detail.roster}
        />
      </div>
    {/if}
  </section>

  {#if editOpen}
    <ActivityForm
      activity={activity.detail.activity}
      onclose={() => (editOpen = false)}
      onsaved={() => {
        editOpen = false;
        activity.reload();
      }}
    />
  {/if}

  {#if rosterOpen}
    <RosterEditor
      activityId={activityId}
      roster={activity.detail.roster}
      onclose={() => (rosterOpen = false)}
      onsaved={() => {
        rosterOpen = false;
        activity.reload();
      }}
    />
  {/if}

  {#if deleteOpen}
    <Modal title="Delete activity?" onclose={() => (deleteOpen = false)}>
      <p class="muted delete-copy">
        Deleting “{activity.detail.activity.name}” removes its Roster and clears
        activity tags, face data, and Report selections on its photos. All of
        its photos will be moved safely to Unassigned in your Vault and will not
        be sent to Trash.
      </p>
      <div class="delete-actions">
        <button type="button" class="btn" onclick={() => (deleteOpen = false)}>
          Cancel
        </button>
        <button
          type="button"
          class="btn danger-solid"
          onclick={removeActivity}
          disabled={activity.deleting}
        >
          {activity.deleting ? "Deleting…" : "Delete activity"}
        </button>
      </div>
    </Modal>
  {/if}

  {#if dragging}
    <div class="drop-overlay">
      <div class="drop-card">
        Drop photos or folders to add them to this activity
      </div>
    </div>
  {/if}

  <Toast
    message={activity.importToast}
    actionLabel={activity.importOriginals.length > 0
      ? activity.trashingOriginals
        ? "Moving…"
        : "Move originals to Trash"
      : undefined}
    onaction={activity.importOriginals.length > 0
      ? () => void activity.trashImportOriginals()
      : undefined}
    ondismiss={() => activity.dismissImportToast()}
  />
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

  .roster-tools,
  .photos-tools {
    flex: none;
    align-items: center;
    justify-content: flex-end;
  }

  .mode-toggle {
    display: flex;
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

  .mode-toggle :global([data-tooltip-trigger] + [data-tooltip-trigger]) {
    border-left: 1px solid var(--line);
  }

  .mode-toggle button.on {
    background: var(--accent-soft);
    color: var(--accent-dark);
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

  .person.pop .mark,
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

  .person.photographed .who-name {
    color: var(--muted);
  }

  .mark {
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

  .person.photographed .mark {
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
    color: inherit;
    text-decoration: none;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .who-name:hover {
    color: var(--accent-dark);
    text-decoration: underline;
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
