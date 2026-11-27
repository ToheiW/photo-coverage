<script lang="ts">
  import { page } from "$app/state";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    api,
    mediaUrl,
    errorMessage,
    type ReferenceGallery,
    type Photo,
    type Student,
    type StudentDetail,
  } from "$lib/api";
  import { formatDate, taggedNames } from "$lib/utils";
  import Avatar from "$lib/components/Avatar.svelte";
  import CoverageBadge from "$lib/components/CoverageBadge.svelte";
  import Modal from "$lib/components/Modal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import PhotoThumb from "$lib/components/PhotoThumb.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";
  import StudentForm from "$lib/components/StudentForm.svelte";
  import Tooltip from "$lib/components/Tooltip.svelte";

  let detail = $state<StudentDetail | null>(null);
  let students = $state<Student[]>([]);
  let loading = $state(true);
  let error = $state("");
  let editOpen = $state(false);
  let faceBusy = $state(false);
  let faceNotice = $state("");
  let faceError = $state("");
  let forgetOpen = $state(false);
  let lightbox = $state<{ items: LightboxItem[]; index: number } | null>(null);

  function applyGallery(gallery: ReferenceGallery) {
    if (detail) detail.face = gallery;
  }

  async function toggleConsent() {
    if (!detail || faceBusy) return;
    faceBusy = true;
    faceNotice = "";
    faceError = "";
    try {
      const enabled = !detail.face.consent;
      applyGallery(await api.setFaceConsent(detail.student.id, enabled));
      faceNotice = enabled
        ? "Face matching is on. Photos will be re-checked as activities open."
        : "Face data for this child has been removed.";
    } catch (cause) {
      faceError = errorMessage(cause);
    } finally {
      faceBusy = false;
    }
  }

  async function addEnrolment() {
    if (!detail || faceBusy) return;
    const picked = await open({
      multiple: false,
      title: "Choose a clear, front-facing photo",
      filters: [
        {
          name: "Images",
          extensions: ["jpg", "jpeg", "png", "heic", "heif", "webp", "bmp", "gif"],
        },
      ],
    });
    if (typeof picked !== "string") return;
    faceBusy = true;
    faceNotice = "";
    faceError = "";
    try {
      const before = detail.face.referenceCount;
      applyGallery(await api.addEnrolmentPhoto(detail.student.id, picked));
      faceNotice =
        detail.face.referenceCount > before
          ? "Added a reference photo. Photos will be re-checked as activities open."
          : "That face is already one of the references.";
    } catch (cause) {
      faceError = errorMessage(cause);
    } finally {
      faceBusy = false;
    }
  }

  async function removeReference(faceId: number) {
    if (!detail || faceBusy) return;
    faceBusy = true;
    faceNotice = "";
    faceError = "";
    try {
      applyGallery(await api.removeFaceReference(detail.student.id, faceId));
    } catch (cause) {
      faceError = errorMessage(cause);
    } finally {
      faceBusy = false;
    }
  }

  async function forgetFaceData() {
    if (!detail) return;
    faceBusy = true;
    faceNotice = "";
    faceError = "";
    try {
      applyGallery(await api.forgetFaceData(detail.student.id));
      forgetOpen = false;
      faceNotice = "Face data for this child has been removed.";
    } catch (cause) {
      forgetOpen = false;
      faceError = errorMessage(cause);
    } finally {
      faceBusy = false;
    }
  }

  async function load(id: number) {
    try {
      const [data, allStudents] = await Promise.all([
        api.getStudentDetail(id),
        api.listStudents().catch(() => [] as Student[]),
      ]);
      if (id !== Number(page.params.id)) return;
      detail = data;
      students = allStudents.some((s) => s.id === data.student.id)
        ? allStudents
        : [data.student, ...allStudents];
      error = "";
    } catch (cause) {
      if (id !== Number(page.params.id)) return;
      detail = null;
      error = errorMessage(cause);
    } finally {
      if (id === Number(page.params.id)) loading = false;
    }
  }

  $effect(() => {
    const id = Number(page.params.id);
    loading = true;
    faceNotice = "";
    faceError = "";
    lightbox = null;
    void load(id);
  });

  let totalCounted = $derived(
    detail ? detail.history.reduce((sum, entry) => sum + entry.photoCount, 0) : 0,
  );

  function openLightbox(photos: Photo[], index: number) {
    const people =
      students.length > 0 ? students : detail ? [detail.student] : [];
    lightbox = {
      items: photos.map((photo) => ({
        id: photo.id,
        path: photo.path,
        fileName: photo.fileName,
        exists: photo.exists,
        taggedNames: taggedNames(photo, people),
      })),
      index,
    };
  }
</script>

{#if loading}
  <p class="muted">Loading…</p>
{:else if !detail}
  <div class="empty">
    <p>{error || "That student no longer exists."}</p>
    <a class="btn" href="/students">Back to students</a>
  </div>
{:else}
  <a class="back" href="/students">← Students</a>

  <div class="page-head">
    <div class="identity">
      <Avatar
        name={detail.student.name}
        picturePath={detail.student.picturePath}
        size={72}
      />
      <div>
        <h1>{detail.student.name}</h1>
        <p class="muted">
          {#if detail.student.active}
            Active student
          {:else}
            <span class="inactive">Inactive</span>
          {/if}
          · {detail.history.length}
          {detail.history.length === 1 ? "activity" : "activities"} · {totalCounted}
          <Tooltip
            text="The sum of manual activity counts, which may differ from the number of tagged photo files."
            focusable
            underline
          >photos counted</Tooltip>
        </p>
      </div>
    </div>
    <div class="actions">
      <button class="btn" type="button" onclick={() => (editOpen = true)}>
        Edit
      </button>
    </div>
  </div>

  <section class="card face-card">
    <header class="face-head">
      <div>
        <h2>Face matching</h2>
        <p class="muted face-copy">
          Off by default. When on, this Mac stores face vectors for
          {detail.student.name} so photos can be suggested. Vectors never leave
          this Mac and never go into a backup.
        </p>
      </div>
      <label class="switch">
        <input
          type="checkbox"
          checked={detail.face.consent}
          disabled={faceBusy}
          onchange={toggleConsent}
        />
        <span>{detail.face.consent ? "On" : "Off"}</span>
      </label>
    </header>

    {#if faceError}
      <p class="banner-error face-banner" role="alert">{faceError}</p>
    {/if}
    {#if faceNotice}
      <div class="face-banner">
        <StatusNotice
          message={faceNotice}
          ondismiss={() => (faceNotice = "")}
        />
      </div>
    {/if}

    {#if detail.face.consent}
      <div class="face-body">
        <div class="refs-head">
          <Tooltip
            text="Faces in the Reference gallery used to compare and suggest this student."
            focusable
            underline
          >
            <span class="muted">
              {detail.face.referenceCount}
              {detail.face.referenceCount === 1 ? "reference" : "references"}
            </span>
          </Tooltip>
          <Tooltip text="Adds an Enrolment face directly to the Reference gallery. Use one clear, front-facing, unobstructed face.">
            <button
              type="button"
              class="btn small"
              disabled={faceBusy}
              onclick={addEnrolment}
            >
              Add a clear photo
            </button>
          </Tooltip>
        </div>

        {#if detail.face.references.length === 0}
          <p class="muted no-refs">
            No usable reference yet. Add a clear, front-facing photo so
            suggestions have something to compare against.
          </p>
        {:else}
          <ul class="refs">
            {#each detail.face.references as reference (reference.faceId)}
              <li class="ref" title={reference.fileName ?? ""}>
                {#if reference.path}
                  <img
                    src={mediaUrl(reference.path)}
                    alt=""
                    loading="lazy"
                    decoding="async"
                  />
                {:else}
                  <span class="ref-missing">?</span>
                {/if}
                {#if reference.enrolment}
                  <Tooltip
                    text="Added directly as an Enrolment face. The original photo remains in its current location."
                    focusable
                    underline
                  >
                    <span class="ref-tag">enrolment</span>
                  </Tooltip>
                {/if}
                <button
                  type="button"
                  class="ref-remove"
                  title="Stop using this face as a reference"
                  disabled={faceBusy}
                  onclick={() => removeReference(reference.faceId)}
                >
                  ✕
                </button>
              </li>
            {/each}
          </ul>
        {/if}

        <button
          type="button"
          class="btn small danger forget"
          disabled={faceBusy}
          onclick={() => (forgetOpen = true)}
        >
          Forget face data
        </button>
      </div>
    {/if}
  </section>

  {#if detail.history.length === 0}
    <div class="empty">
      <p>This student has not been on an activity yet.</p>
      <a class="btn" href="/activities">Browse activities</a>
    </div>
  {:else}
    <ul class="history">
      {#each detail.history as entry (entry.activityId)}
        <li class="card entry">
          <div class="entry-head">
            <div>
              <a class="entry-title" href={`/activities/${entry.activityId}`}>
                {entry.activityName}
              </a>
              <p class="muted entry-date">{formatDate(entry.date)}</p>
            </div>
            <div class="badges">
              <CoverageBadge
                photographed={entry.photographedCount}
                total={entry.rosterCount}
                missingStudents={entry.missingStudents}
              />
              <span class="count-badge">
                {entry.photoCount}
                {entry.photoCount === 1 ? "photo" : "photos"}
              </span>
            </div>
          </div>

          {#if entry.photos.length > 0}
            <div class="thumbs">
              {#each entry.photos as photo, idx (photo.id)}
                <div class="thumb-slot">
                  <PhotoThumb
                    {photo}
                    onclick={() => openLightbox(entry.photos, idx)}
                  />
                </div>
              {/each}
            </div>
          {:else}
            <p class="muted no-photos">
              Counted manually, but no files are tagged to this student.
            </p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

  {#if editOpen}
    <StudentForm
      student={detail.student}
      onclose={() => (editOpen = false)}
      onsaved={() => {
        editOpen = false;
        void load(Number(page.params.id));
      }}
    />
  {/if}

  {#if forgetOpen}
    <Modal title="Forget face data?" onclose={() => (forgetOpen = false)}>
      <p class="muted forget-copy">
        This removes every face vector stored for {detail.student.name}, including
        the reference gallery and enrolment photos. Their tags stay exactly as
        they are and no photo count changes.
      </p>
      <div class="forget-actions">
        <button type="button" class="btn" onclick={() => (forgetOpen = false)}>
          Cancel
        </button>
        <button
          type="button"
          class="btn danger-solid"
          disabled={faceBusy}
          onclick={forgetFaceData}
        >
          {faceBusy ? "Removing…" : "Forget face data"}
        </button>
      </div>
    </Modal>
  {/if}

  {#if lightbox}
    <PhotoLightbox
      items={lightbox.items}
      initialIndex={lightbox.index}
      onclose={() => (lightbox = null)}
    />
  {/if}
{/if}

<style>
  .back {
    display: inline-block;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--muted);
    text-decoration: none;
    margin-bottom: 0.6rem;
  }

  .back:hover {
    color: var(--ink);
  }

  .identity {
    display: flex;
    align-items: center;
    gap: 1rem;
  }

  .identity h1 {
    margin-bottom: 0.15rem;
  }

  .inactive {
    font-size: 0.68rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
  }

  .face-card {
    padding: 1rem 1.15rem;
    margin-bottom: 1.1rem;
  }

  .face-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
  }

  .face-head h2 {
    font-size: 1rem;
    margin: 0 0 0.15rem;
  }

  .face-copy {
    margin: 0;
    font-size: 0.8rem;
    max-width: 52ch;
  }

  .switch {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    font-size: 0.8rem;
    font-weight: 700;
    color: var(--muted);
    flex: none;
    cursor: pointer;
  }

  .switch input {
    width: auto;
    margin: 0;
    accent-color: var(--accent);
  }

  .switch:has(input:checked) {
    color: var(--accent-dark);
  }

  .face-banner {
    margin: 0.6rem 0 0;
  }

  .face-banner :global(.status-notice) {
    margin: 0;
  }

  .face-body {
    margin-top: 0.8rem;
    padding-top: 0.7rem;
    border-top: 1px solid var(--line);
  }

  .refs-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    font-size: 0.8rem;
  }

  .refs {
    list-style: none;
    margin: 0.55rem 0 0;
    padding: 0;
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .ref {
    position: relative;
    width: 64px;
    height: 64px;
    border-radius: 9px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: #ece7db;
    flex: none;
  }

  .ref img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .ref-missing {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 100%;
    color: var(--muted);
    font-weight: 700;
  }

  .ref-remove {
    position: absolute;
    top: 2px;
    right: 2px;
    width: 18px;
    height: 18px;
    border: none;
    border-radius: 50%;
    background: rgba(28, 31, 26, 0.78);
    color: #fff;
    font-size: 0.6rem;
    line-height: 1;
    cursor: pointer;
  }

  .ref-remove:hover {
    background: rgba(171, 67, 43, 0.95);
  }

  .ref-tag {
    position: absolute;
    left: 2px;
    bottom: 2px;
    font-size: 0.5rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    background: rgba(28, 31, 26, 0.72);
    color: #fff;
    padding: 0.05rem 0.25rem;
    border-radius: 4px;
  }

  .no-refs {
    margin: 0.55rem 0 0;
    font-size: 0.8rem;
  }

  .forget {
    margin-top: 0.8rem;
  }

  .forget-copy {
    margin: 0 0 1rem;
  }

  .forget-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  .history {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.85rem;
  }

  .entry {
    padding: 1rem 1.15rem;
  }

  .entry-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .entry-title {
    font-weight: 700;
    text-decoration: none;
    font-size: 1rem;
  }

  .entry-title:hover {
    color: var(--accent-dark);
    text-decoration: underline;
  }

  .entry-date {
    margin: 0.1rem 0 0;
  }

  .badges {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .count-badge {
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.2rem 0.6rem;
    border-radius: 999px;
    white-space: nowrap;
  }

  .thumbs {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 0.75rem;
  }

  .thumb-slot {
    width: 68px;
    height: 68px;
    border-radius: 9px;
    overflow: hidden;
    border: 1px solid var(--line);
    flex: none;
  }

  .no-photos {
    margin: 0.7rem 0 0;
    font-size: 0.82rem;
  }

  .banner-error {
    margin-bottom: 1rem;
  }
</style>
