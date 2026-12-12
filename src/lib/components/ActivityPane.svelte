<script lang="ts">
  import { onDestroy, onMount, tick } from "svelte";
  import { fade } from "svelte/transition";
  import { goto } from "$app/navigation";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { ActivityStore } from "$lib/activity.svelte";
  import { errorMessage, type RosterEntry } from "$lib/api";
  import { onFileDrop } from "$lib/dragDrop";
  import { formatDate, isTypingTarget } from "$lib/utils";
  import {
    NO_REPORT_CATEGORY_TOOLTIP,
    REPORT_CATEGORY_TOOLTIP,
  } from "$lib/tooltipCopy";
  import Avatar from "./Avatar.svelte";
  import CoverageBadge from "./CoverageBadge.svelte";
  import DropOverlay from "./DropOverlay.svelte";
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
  let countUndo = $state<{
    studentId: number;
    name: string;
    previousCount: number;
  } | null>(null);

  const popTimers = new Map<number, ReturnType<typeof setTimeout>>();
  let focusTimer: ReturnType<typeof setTimeout> | null = null;

  onDestroy(() => {
    activity.dispose();
    for (const timer of popTimers.values()) clearTimeout(timer);
    popTimers.clear();
    if (focusTimer) clearTimeout(focusTimer);
  });

  async function showPhoto(photoId: number) {
    if (photosMode !== "tag") {
      photosMode = "tag";
      await tick();
    }
    focusPhotoId = photoId;
    if (focusTimer) clearTimeout(focusTimer);
    focusTimer = setTimeout(() => {
      if (focusPhotoId === photoId) focusPhotoId = null;
      focusTimer = null;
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

  function toggleMark(row: RosterEntry) {
    if (row.photoCount > 1) {
      countUndo = {
        studentId: row.studentId,
        name: row.name,
        previousCount: row.photoCount,
      };
      void activity.setCount(row, 0);
    } else {
      countUndo = null;
      void activity.setCount(row, row.photoCount > 0 ? 0 : 1);
    }
  }

  function undoClearedCount() {
    if (!countUndo || !activity.detail) return;
    const target = activity.detail.roster.find(
      (entry) => entry.studentId === countUndo!.studentId,
    );
    const restore = countUndo.previousCount;
    countUndo = null;
    if (target) {
      void activity.setCount(target, restore);
    }
  }

  function handleCountChange(row: RosterEntry, event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const parsed = Number(input.value);
    const clamped = Math.max(
      0,
      Math.floor(Number.isFinite(parsed) ? parsed : 0),
    );
    input.value = String(clamped);
    countUndo = null;
    void activity.setCount(row, clamped);
  }

  async function revealExportCsv() {
    if (!activity.lastExportPath) return;
    activity.exportError = "";
    try {
      await revealItemInDir(activity.lastExportPath);
    } catch (cause) {
      activity.exportError = errorMessage(cause);
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (isTypingTarget(event.target)) return;
    if (
      editOpen ||
      rosterOpen ||
      deleteOpen ||
      document.querySelector('[role="dialog"]')
    ) {
      return;
    }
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
    if (activity.importing) return;
    activity.addError = "";
    let picked: string | string[] | null;
    try {
      picked = await open({
        multiple: true,
        title: "Add photos",
        filters: [
          {
            name: "Images",
            extensions: [
              "jpg",
              "jpeg",
              "png",
              "heic",
              "heif",
              "webp",
              "bmp",
              "gif",
            ],
          },
        ],
      });
    } catch (cause) {
      activity.addError = errorMessage(cause);
      return;
    }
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

<svelte:window {onkeydown} />

<svelte:head>
  <title>
    {activity.detail
      ? `${activity.detail.activity.name} — Photo Coverage`
      : "Activity — Photo Coverage"}
  </title>
</svelte:head>

{#if activity.loading}
  <p class="muted" role="status">Loading…</p>
{:else if activity.error && !activity.detail}
  <div class="empty">
    <p role="alert">{activity.error}</p>
    <div class="empty-actions">
      <button type="button" class="btn primary" onclick={() => activity.reload()}>
        Retry
      </button>
      <a class="btn" href="/activities">Back to activities</a>
    </div>
  </div>
{:else if activity.detail}
  <div class="page-head">
    <div class="head-copy">
      <a class="back" href="/activities">← Activities</a>
      <h1>{activity.detail.activity.name}</h1>
      <p class="muted meta-line">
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
          >Uncategorised</Tooltip>
        {/if}
      </p>
      {#if activity.detail.activity.description}
        <p class="muted description">{activity.detail.activity.description}</p>
      {/if}
    </div>
    <div class="actions">
      <button class="btn" type="button" onclick={() => (editOpen = true)}>
        Edit
      </button>
      {#if activity.detail.roster.length === 0}
        <Tooltip text="Add students to this Roster before exporting Coverage." focusable>
          <button class="btn ghost" type="button" disabled>Export coverage</button>
        </Tooltip>
      {:else}
        <Tooltip text="Save this Roster and its manual photo counts as a CSV file.">
          <button
            class="btn ghost"
            type="button"
            onclick={() => activity.exportCoverage()}
            disabled={activity.exporting}
          >
            {activity.exporting ? "Exporting…" : "Export coverage"}
          </button>
        </Tooltip>
      {/if}
      <button class="btn ghost danger" type="button" onclick={() => (deleteOpen = true)}>
        Delete
      </button>
    </div>
  </div>

  {#if activity.error}
    <div class="banner-error alert-row" role="alert">
      {activity.error}
      <span class="alert-actions">
        <button
          type="button"
          class="btn small"
          onclick={() => activity.reload()}
        >
          Retry
        </button>
        <button
          type="button"
          class="alert-dismiss"
          aria-label="Dismiss error"
          onclick={() => (activity.error = "")}
        >
          ✕
        </button>
      </span>
    </div>
  {/if}
  {#if activity.exportError}
    <div class="banner-error alert-row" role="alert">
      {activity.exportError}
      <button
        type="button"
        class="alert-dismiss"
        aria-label="Dismiss error"
        onclick={() => (activity.exportError = "")}
      >
        ✕
      </button>
    </div>
  {/if}
  <StatusNotice
    message={activity.exportNotice}
    ondismiss={() => activity.dismissExportNotice()}
  >
    {#snippet actions()}
      {#if activity.lastExportPath}
        <button
          type="button"
          class="btn small"
          onclick={revealExportCsv}
        >
          Reveal in Finder
        </button>
      {/if}
    {/snippet}
  </StatusNotice>

  <div class="workspace">
    <div class="roster-rail">
      <section class="coverage card">
        <div class="coverage-top">
          <div>
            <p class="coverage-line tabular-nums">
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
        <header class="section-head roster-head">
          <div>
            <h2>Roster</h2>
            <span class="muted tabular-nums">{activity.total} students</span>
          </div>
          <button
            class="btn small ghost"
            type="button"
            onclick={() => (rosterOpen = true)}
          >
            Edit roster
          </button>
        </header>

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
          <Tooltip text="Show only students with no photos yet (shortcut: M)">
            <button
              type="button"
              class="btn small missing-toggle tabular-nums"
              class:primary={activity.onlyMissing}
              aria-pressed={activity.onlyMissing}
              onclick={() => (activity.onlyMissing = !activity.onlyMissing)}
            >
              Only missing ({activity.missing})
              <kbd class="keycap" aria-hidden="true">M</kbd>
            </button>
          </Tooltip>
        </div>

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
            <p>Everyone on this roster has a photo.</p>
            <button
              type="button"
              class="btn small"
              onclick={() => (activity.onlyMissing = false)}
            >
              Show full roster
            </button>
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
                  onclick={() => toggleMark(row)}
                >
                  {#if row.photoCount > 0}✓{/if}
                </button>
                <Avatar
                  name={row.name}
                  picturePath={row.picturePath}
                  size={34}
                  decorative
                />
                <div class="who">
                  <a class="who-name" href={`/students/${row.studentId}`}>
                    {row.name}
                  </a>
                  {#if !row.active}
                    <span class="inactive">Inactive</span>
                  {/if}
                  {#if row.faceTagCount > 0}
                    <Tooltip
                      text={`${row.faceTagCount} ${row.faceTagCount === 1 ? "face tag" : "face tags"} for ${row.name}. Manual photo count only moves when you use Sync counts from tags.`}
                      focusable
                    >
                      <span class="face-mark tabular-nums">
                        {row.faceTagCount} face
                      </span>
                    </Tooltip>
                  {/if}
                </div>
                <div class="stepper">
                  <button
                    type="button"
                    class="step"
                    aria-label={`One fewer photo of ${row.name}`}
                    disabled={row.photoCount === 0}
                    onclick={() => {
                      countUndo = null;
                      void activity.setCount(row, row.photoCount - 1);
                    }}
                  >
                    −
                  </button>
                  <input
                    class="count tabular-nums"
                    class:zero={row.photoCount === 0}
                    type="number"
                    min="0"
                    aria-label={`Photos of ${row.name}`}
                    value={row.photoCount}
                    onchange={(event) => handleCountChange(row, event)}
                  />
                  <button
                    type="button"
                    class="step"
                    aria-label={`One more photo of ${row.name}`}
                    onclick={() => {
                      countUndo = null;
                      void activity.setCount(row, row.photoCount + 1);
                    }}
                  >
                    +
                  </button>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    </div>

    <section class="photos">
      <header class="section-head">
        <div>
          <h2>Photos</h2>
          <span class="muted tabular-nums">
            {activity.detail.photos.length}
            {activity.detail.photos.length === 1 ? "file" : "files"}
            · drop more anywhere on this screen
          </span>
        </div>
        <div class="photos-tools">
          <button
            type="button"
            class="btn small"
            disabled={activity.importing}
            onclick={pickPhotos}
          >
            {activity.importing ? "Adding photos…" : "Add photos…"}
          </button>
          <div class="mode-toggle" role="group" aria-label="Photo view">
            <Tooltip text="Assign students to photos and review face suggestions.">
              <button
                type="button"
                class:on={photosMode === "tag"}
                aria-pressed={photosMode === "tag"}
                onclick={() => (photosMode = "tag")}
              >
                Tag
              </button>
            </Tooltip>
            <Tooltip text="Group photos by tagged student and select files to export. Multi-tagged photos appear in each student's group.">
              <button
                type="button"
                class:on={photosMode === "sort"}
                aria-pressed={photosMode === "sort"}
                onclick={() => (photosMode = "sort")}
              >
                Sort
              </button>
            </Tooltip>
          </div>
        </div>
      </header>

      {#if activity.addError}
        <div class="banner-error alert-row" role="alert">
          {activity.addError}
          <button
            type="button"
            class="alert-dismiss"
            aria-label="Dismiss error"
            onclick={() => (activity.addError = "")}
          >
            ✕
          </button>
        </div>
      {/if}

      {#if activity.detail.faces.job.consentedChildren > 0 && activity.detail.photos.length > 0}
        <FaceTray
          {activityId}
          faces={activity.detail.faces}
          photos={activity.detail.photos}
          onchanged={() => activity.reload()}
          onshow={showPhoto}
        />
      {:else if activity.detail.faces.job.consentedChildren === 0}
        <p class="muted face-off">
          No child has face matching enabled. Turn it on from a student's page
          in <a href="/students">Students</a> to get suggestions here.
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
  </div>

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
      {activityId}
      roster={activity.detail.roster}
      onclose={() => (rosterOpen = false)}
      onsaved={() => {
        rosterOpen = false;
        activity.reload();
      }}
    />
  {/if}

  {#if deleteOpen}
    <Modal
      title="Delete activity?"
      dismissible={!activity.deleting}
      onclose={() => {
        if (!activity.deleting) deleteOpen = false;
      }}
    >
      <p class="muted delete-copy">
        Deleting “{activity.detail.activity.name}” removes its Roster and clears
        activity tags, face data, and Report selections on its photos. All of
        its photos will be moved safely to Unassigned in your Vault and will not
        be sent to Trash.
      </p>
      <div class="delete-actions">
        <button
          type="button"
          class="btn"
          disabled={activity.deleting}
          onclick={() => (deleteOpen = false)}
        >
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

  <DropOverlay
    visible={dragging}
    title="Drop photos or folders to add them to this activity"
  />

  <Toast
    message={activity.importToast}
    duration={activity.importOriginals.length > 0 ? 0 : 6000}
    actionLabel={activity.importOriginals.length > 0
      ? activity.trashingOriginals
        ? "Moving…"
        : "Move originals to Trash"
      : undefined}
    actionDisabled={activity.trashingOriginals}
    onaction={activity.importOriginals.length > 0
      ? () => void activity.trashImportOriginals()
      : undefined}
    ondismiss={() => activity.dismissImportToast()}
  />

  <Toast
    message={countUndo
      ? `Cleared ${countUndo.name}'s photo count (${countUndo.previousCount} → 0).`
      : ""}
    duration={0}
    bottomOffset={activity.importToast
      ? "calc(var(--toast-bottom, 1.4rem) + 3.6rem)"
      : undefined}
    actionLabel="Undo"
    onaction={undoClearedCount}
    ondismiss={() => (countUndo = null)}
  />
{:else}
  <p class="muted" role="status">Loading…</p>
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

  .head-copy {
    min-width: 0;
  }

  .page-head h1 {
    margin-bottom: 0.15rem;
  }

  .meta-line {
    margin: 0;
  }

  .description {
    margin: 0.35rem 0 0;
    max-width: 68ch;
  }

  .empty-actions {
    display: flex;
    justify-content: center;
    gap: 0.5rem;
    margin-top: 0.85rem;
  }

  .alert-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.85rem;
  }

  .alert-actions {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    flex: none;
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

  .workspace {
    display: block;
  }

  @media (min-width: 1040px) {
    .workspace {
      display: grid;
      grid-template-columns: minmax(320px, 370px) minmax(0, 1fr);
      gap: 1.5rem;
      align-items: start;
    }

    .roster-rail {
      position: sticky;
      top: 4.5rem;
      max-height: calc(100dvh - 5.5rem);
      overflow-y: auto;
      padding-right: 0.15rem;
    }
  }

  .coverage {
    padding: 1.05rem 1.15rem;
    margin-bottom: 1rem;
  }

  .coverage-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.85rem;
  }

  .coverage-line {
    margin: 0;
    font-size: 1.02rem;
  }

  .coverage-line strong {
    font-size: 1.38rem;
    color: var(--accent-dark);
  }

  .coverage-note {
    margin: 0.15rem 0 0;
    font-size: 0.85rem;
  }

  .bar {
    margin-top: 0.8rem;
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
    padding: 0.35rem 1.1rem 0.65rem;
    margin-bottom: 1.5rem;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.7rem 0;
  }

  .section-head > div {
    display: flex;
    align-items: baseline;
    gap: 0.55rem;
    flex-wrap: wrap;
  }

  .roster-head {
    padding-bottom: 0.45rem;
  }

  .roster-tools {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
    padding-bottom: 0.7rem;
  }

  .missing-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
  }

  .keycap {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 1.15em;
    padding: 0 0.25rem;
    border-radius: 4px;
    font-family: inherit;
    font-size: 0.68rem;
    font-weight: 600;
    line-height: 1.35;
    background: rgba(28, 31, 26, 0.08);
    border: 1px solid rgba(28, 31, 26, 0.14);
  }

  .missing-toggle.primary .keycap {
    background: rgba(255, 255, 255, 0.2);
    border-color: rgba(255, 255, 255, 0.28);
  }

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

  .mode-toggle button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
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
    gap: 0.6rem;
    padding: 0.5rem 0.35rem;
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
    width: 28px;
    height: 28px;
    border-radius: 50%;
    border: 1.5px solid var(--border-control);
    background: transparent;
    color: #fff;
    font-size: 0.78rem;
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
    gap: 0.4rem;
    min-width: 0;
  }

  .who-name {
    font-weight: 600;
    font-size: 0.92rem;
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
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.06rem 0.42rem;
    border-radius: 999px;
    flex: none;
    white-space: nowrap;
  }

  .face-off {
    margin: 0 0 0.9rem;
    font-size: 0.82rem;
  }

  .face-off a {
    color: var(--accent-dark);
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
  }

  .inactive {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.06rem 0.42rem;
    border-radius: 999px;
    flex: none;
  }

  .stepper {
    display: flex;
    align-items: center;
    gap: 0.15rem;
    background: var(--surface-2);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 0.12rem;
    flex: none;
  }

  .step {
    width: 28px;
    height: 28px;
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
    flex: none;
    width: 44px;
    padding: 0.2rem 0.1rem;
    text-align: center;
    border-radius: 7px;
    background: #fff;
    font-weight: 600;
    font-size: 0.9rem;
    color: var(--ink);
    -moz-appearance: textfield;
    appearance: textfield;
  }

  .count.zero {
    color: var(--muted);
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
    min-width: 0;
    margin-bottom: 2rem;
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
