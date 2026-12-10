<script lang="ts">
  import { page } from "$app/state";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    api,
    mediaUrl,
    errorMessage,
    type ActivitySummary,
    type FaceBox,
    type FaceReferenceItem,
    type ReferenceGallery,
    type Student,
    type StudentDetail,
    type StudentHistoryEntry,
  } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";
  import { formatDate, isTypingTarget, taggedNames } from "$lib/utils";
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

  const GALLERY_CAP = 20;

  let detail = $state<StudentDetail | null>(null);
  let students = $state<Student[]>([]);
  let studentsLoaded = $state(false);
  let activityMeta = $state<Map<number, ActivitySummary>>(new Map());
  let loading = $state(true);
  let error = $state("");
  let editOpen = $state(false);
  let faceAction = $state<"consent" | "enrol" | "remove" | "forget" | null>(
    null,
  );
  let faceBusy = $derived(faceAction !== null);
  let faceExpanded = $state(false);
  let faceNotice = $state("");
  let faceError = $state("");
  let forgetOpen = $state(false);
  let pendingRemoveRef = $state<FaceReferenceItem | null>(null);
  let failedRefIds = $state<Set<number>>(new Set());
  let onlyMissing = $state(false);
  let scopeToSemester = $state(false);
  let lightbox = $state<{
    items: LightboxItem[];
    index: number;
    subtitle?: string;
  } | null>(null);

  function applyGallery(gallery: ReferenceGallery) {
    if (detail) detail.face = gallery;
    failedRefIds = new Set();
  }

  function markRefFailed(faceId: number) {
    const next = new Set(failedRefIds);
    next.add(faceId);
    failedRefIds = next;
  }

  function referenceImageStyle(box: FaceBox | null | undefined): string {
    if (!box || box.w <= 0 || box.h <= 0) return "";
    const cx = Math.min(1, Math.max(0, box.x + box.w / 2)) * 100;
    const cy = Math.min(1, Math.max(0, box.y + box.h / 2)) * 100;
    const maxDim = Math.max(box.w, box.h);
    const scale = maxDim < 0.55 ? Math.min(2.6, 0.55 / maxDim) : 1;
    return `object-position:${cx.toFixed(1)}% ${cy.toFixed(1)}%;transform-origin:${cx.toFixed(1)}% ${cy.toFixed(1)}%;transform:scale(${scale.toFixed(2)})`;
  }

  async function handleConsentClick() {
    if (!detail || faceBusy) return;
    if (detail.face.consent) {
      forgetOpen = true;
      return;
    }
    faceAction = "consent";
    faceNotice = "";
    faceError = "";
    try {
      applyGallery(await api.setFaceConsent(detail.student.id, true));
      faceExpanded = true;
      faceNotice =
        "Face matching is on. Photos will be re-checked as activities open.";
    } catch (cause) {
      faceError = errorMessage(cause);
    } finally {
      faceAction = null;
    }
  }

  async function addEnrolment() {
    if (!detail || faceBusy) return;
    let picked: string | string[] | null;
    try {
      picked = await open({
        multiple: false,
        title: "Choose a clear, front-facing photo",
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
      faceError = errorMessage(cause);
      return;
    }
    if (typeof picked !== "string") return;
    faceAction = "enrol";
    faceNotice = "";
    faceError = "";
    try {
      const before = detail.face.referenceCount;
      applyGallery(await api.addEnrolmentPhoto(detail.student.id, picked));
      faceNotice =
        detail.face.referenceCount > before
          ? "Added Enrolment face to Reference gallery. Photos will be re-checked as activities open."
          : "That face is already in the Reference gallery.";
    } catch (cause) {
      faceError = errorMessage(cause);
    } finally {
      faceAction = null;
    }
  }

  async function confirmRemoveReference() {
    if (!detail || !pendingRemoveRef || faceBusy) return;
    const target = pendingRemoveRef;
    faceAction = "remove";
    faceNotice = "";
    faceError = "";
    try {
      applyGallery(
        await api.removeFaceReference(detail.student.id, target.faceId),
      );
      pendingRemoveRef = null;
      faceNotice = target.enrolment
        ? "Removed Enrolment face from Reference gallery."
        : "Removed face from Reference gallery.";
    } catch (cause) {
      pendingRemoveRef = null;
      faceError = errorMessage(cause);
    } finally {
      faceAction = null;
    }
  }

  async function forgetFaceData() {
    if (!detail || faceBusy) return;
    faceAction = "forget";
    faceNotice = "";
    faceError = "";
    try {
      applyGallery(await api.forgetFaceData(detail.student.id));
      forgetOpen = false;
      faceExpanded = false;
      faceNotice = `Face data for ${detail.student.name} has been removed.`;
    } catch (cause) {
      forgetOpen = false;
      faceError = errorMessage(cause);
    } finally {
      faceAction = null;
    }
  }

  async function load(id: number) {
    try {
      const [data, studentsResult, activitiesResult] = await Promise.all([
        api.getStudentDetail(id),
        api
          .listStudents()
          .then((list) => ({ ok: true as const, list }))
          .catch(() => ({ ok: false as const, list: [] as Student[] })),
        api.listActivities(null).catch(() => [] as ActivitySummary[]),
      ]);
      if (id !== Number(page.params.id)) return;
      detail = data;
      studentsLoaded = studentsResult.ok;
      students = studentsResult.ok
        ? studentsResult.list.some((s) => s.id === data.student.id)
          ? studentsResult.list
          : [data.student, ...studentsResult.list]
        : [data.student];
      activityMeta = new Map(activitiesResult.map((a) => [a.id, a]));
      faceExpanded = data.face.consent && data.face.referenceCount === 0;
      failedRefIds = new Set();
      error = "";
    } catch (cause) {
      if (id !== Number(page.params.id)) return;
      detail = null;
      error = errorMessage(cause);
    } finally {
      if (id === Number(page.params.id)) loading = false;
    }
  }

  function retryLoad() {
    const id = Number(page.params.id);
    if (!Number.isInteger(id) || id <= 0) return;
    loading = true;
    error = "";
    void load(id);
  }

  $effect(() => {
    const rawId = page.params.id;
    const id = Number(rawId);
    faceNotice = "";
    faceError = "";
    forgetOpen = false;
    pendingRemoveRef = null;
    lightbox = null;
    onlyMissing = false;
    scopeToSemester = false;

    if (!Number.isInteger(id) || id <= 0) {
      detail = null;
      loading = false;
      error = "That student link is not valid.";
      return;
    }

    loading = true;
    error = "";
    void load(id);
  });

  let studentIndex = $derived(
    detail && studentsLoaded
      ? students.findIndex((s) => s.id === detail!.student.id)
      : -1,
  );
  let prevStudent = $derived(
    studentIndex > 0 ? students[studentIndex - 1] : null,
  );
  let nextStudent = $derived(
    studentIndex >= 0 && studentIndex < students.length - 1
      ? students[studentIndex + 1]
      : null,
  );

  let totalCounted = $derived(
    detail ? detail.history.reduce((sum, entry) => sum + entry.photoCount, 0) : 0,
  );

  let hasSemesterMetadata = $derived(
    detail !== null &&
      semesters.selected !== null &&
      detail.history.some((entry) => activityMeta.has(entry.activityId)),
  );

  let scopedHistory = $derived.by(() => {
    if (!detail) return [];
    if (!scopeToSemester || !semesters.selected || !hasSemesterMetadata) {
      return detail.history;
    }
    const targetSemesterId = semesters.selected.id;
    return detail.history.filter(
      (entry) => activityMeta.get(entry.activityId)?.semesterId === targetSemesterId,
    );
  });

  let missingActivityCount = $derived(
    scopedHistory.filter((entry) => entry.photoCount === 0).length,
  );

  let visibleHistory = $derived(
    onlyMissing
      ? scopedHistory.filter((entry) => entry.photoCount === 0)
      : scopedHistory,
  );

  function openLightbox(entry: StudentHistoryEntry, index: number) {
    lightbox = {
      subtitle: `${entry.activityName} · ${formatDate(entry.date)}`,
      items: entry.photos.map((photo) => ({
        id: photo.id,
        path: photo.path,
        fileName: photo.fileName,
        exists: photo.exists,
        taggedNames: studentsLoaded ? taggedNames(photo, students) : undefined,
      })),
      index,
    };
  }

  function openReferenceLightbox(index: number) {
    if (!detail) return;
    lightbox = {
      subtitle: `${detail.student.name} · Reference gallery`,
      items: detail.face.references.map((ref) => ({
        id: ref.faceId,
        path: ref.path ?? "",
        fileName:
          ref.fileName ??
          (ref.enrolment ? "Enrolment face" : "Reference face"),
        exists: Boolean(ref.path) && !failedRefIds.has(ref.faceId),
        box: ref.box,
      })),
      index,
    };
  }

  function handleWindowKeyDown(event: KeyboardEvent) {
    if (
      !detail ||
      editOpen ||
      forgetOpen ||
      pendingRemoveRef !== null ||
      lightbox !== null ||
      event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      isTypingTarget(event.target) ||
      document.querySelector('[role="dialog"]') !== null
    ) {
      return;
    }
    if (event.key === "e" || event.key === "E") {
      event.preventDefault();
      editOpen = true;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeyDown} />

{#if loading}
  <p class="muted" role="status">Loading student…</p>
{:else if !detail}
  <div class="empty">
    {#if error}
      <p role="alert">{error}</p>
      <div class="empty-actions">
        {#if Number.isInteger(Number(page.params.id)) && Number(page.params.id) > 0}
          <button type="button" class="btn primary" onclick={retryLoad}>
            Retry
          </button>
        {/if}
        <a class="btn" href="/students">Back to students</a>
      </div>
    {:else}
      <p>That student no longer exists.</p>
      <a class="btn" href="/students">Back to students</a>
    {/if}
  </div>
{:else}
  <nav class="subnav" aria-label="Student navigation">
    <a class="back" href="/students">← Students</a>
    {#if prevStudent || nextStudent}
      <div class="stepper">
        {#if prevStudent}
          <a
            class="btn small ghost"
            href={`/students/${prevStudent.id}`}
            aria-label={`Previous student: ${prevStudent.name}`}
          >
            ← {prevStudent.name}
          </a>
        {/if}
        {#if nextStudent}
          <a
            class="btn small ghost"
            href={`/students/${nextStudent.id}`}
            aria-label={`Next student: ${nextStudent.name}`}
          >
            {nextStudent.name} →
          </a>
        {/if}
      </div>
    {/if}
  </nav>

  <div class="page-head">
    <div class="identity">
      <Avatar
        name={detail.student.name}
        picturePath={detail.student.picturePath}
        size={72}
        decorative
        inactive={!detail.student.active}
      />
      <div class="identity-text">
        <h1>{detail.student.name}</h1>
        <p class="muted tabular-nums">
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
      <a class="btn" href="/reports">Semester report</a>
      <button class="btn" type="button" onclick={() => (editOpen = true)}>
        Edit
      </button>
    </div>
  </div>

  <section
    class="card face-card"
    aria-labelledby="face-matching-heading"
    aria-busy={faceBusy}
  >
    <header class="face-head">
      <div class="face-title-group">
        <div class="face-title-row">
          <h2 id="face-matching-heading">Face matching</h2>
          {#if detail.face.consent}
            <span class="face-summary tabular-nums">
              {detail.face.referenceCount} of {GALLERY_CAP} references
            </span>
          {/if}
        </div>
        <p class="muted face-copy">
          Off by default. When on, this Mac stores face data for
          {detail.student.name} so clear matches can be suggested. Face data never
          leaves this Mac and never goes into a backup.
        </p>
      </div>
      <div class="face-controls">
        {#if detail.face.consent}
          <button
            type="button"
            class="btn small ghost"
            aria-expanded={faceExpanded}
            aria-controls="face-matching-panel"
            onclick={() => (faceExpanded = !faceExpanded)}
          >
            {faceExpanded ? "Hide" : "Manage"}
          </button>
        {/if}
        <button
          type="button"
          role="switch"
          class="switch-btn"
          class:on={detail.face.consent}
          aria-checked={detail.face.consent}
          aria-labelledby="face-matching-heading"
          disabled={faceBusy}
          onclick={handleConsentClick}
        >
          <span class="switch-track" aria-hidden="true">
            <span class="switch-thumb"></span>
          </span>
          <span class="switch-label">{detail.face.consent ? "On" : "Off"}</span>
        </button>
      </div>
    </header>

    {#if faceError}
      <p class="banner-error face-banner" role="alert">{faceError}</p>
    {/if}
    <div class="face-notice">
      <StatusNotice
        message={faceNotice}
        ondismiss={() => (faceNotice = "")}
      />
    </div>

    {#if detail.face.consent && faceExpanded}
      <div class="face-body" id="face-matching-panel">
        <div class="refs-head">
          <div class="refs-meta">
            <Tooltip
              text="Faces in the Reference gallery used to compare and suggest this student."
              focusable
              underline
            >
              <span class="muted tabular-nums">
                {detail.face.referenceCount} of {GALLERY_CAP} references
              </span>
            </Tooltip>
            <span class="muted refs-note">
              Accepted face tags in activities also add to the Reference gallery,
              up to {GALLERY_CAP} faces.
            </span>
          </div>
          <Tooltip
            text="Copies a clear, front-facing photo into your Vault as an Enrolment face in the Reference gallery. Your original file stays untouched."
          >
            <button
              type="button"
              class="btn small"
              disabled={faceBusy}
              onclick={addEnrolment}
            >
              {faceAction === "enrol" ? "Checking photo…" : "Add enrolment face"}
            </button>
          </Tooltip>
        </div>

        {#if detail.face.references.length === 0}
          <p class="muted no-refs">
            No references yet. Add an Enrolment face or accept a face tag in an
            activity to start building the Reference gallery.
          </p>
        {:else}
          <ul class="refs">
            {#each detail.face.references as reference, idx (reference.faceId)}
              {@const broken =
                !reference.path || failedRefIds.has(reference.faceId)}
              {@const refName =
                reference.fileName ??
                (reference.enrolment ? "Enrolment face" : "Reference face")}
              <li class="ref">
                <div class="ref-frame">
                  <button
                    type="button"
                    class="ref-thumb-btn"
                    title={refName}
                    aria-label={`Inspect ${reference.enrolment ? "enrolment face" : "reference face"} ${refName}`}
                    onclick={() => openReferenceLightbox(idx)}
                  >
                    {#if !broken && reference.path}
                      <img
                        src={mediaUrl(reference.path)}
                        alt=""
                        style={referenceImageStyle(reference.box)}
                        loading="lazy"
                        decoding="async"
                        onerror={() => markRefFailed(reference.faceId)}
                      />
                    {:else}
                      <span class="ref-missing">Missing</span>
                    {/if}
                  </button>
                  <button
                    type="button"
                    class="ref-remove"
                    title="Remove from Reference gallery"
                    aria-label={`Remove ${reference.enrolment ? "enrolment face" : "reference"} ${refName}`}
                    disabled={faceBusy}
                    onclick={() => (pendingRemoveRef = reference)}
                  >
                    ✕
                  </button>
                </div>
                {#if reference.enrolment}
                  <div class="ref-caption">
                    <Tooltip
                      text="Enrolment face copied into the Vault. Your original file stays untouched; removing or forgetting deletes only the Vault copy."
                      focusable
                      underline
                    >
                      <span class="ref-tag">Enrolment</span>
                    </Tooltip>
                  </div>
                {/if}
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

  <section class="history-section" aria-labelledby="activity-history-heading">
    <div class="section-head">
      <div class="section-title-group">
        <h2 id="activity-history-heading">Activity history</h2>
        {#if semesters.selected}
          <span class="muted scope-note">
            {scopeToSemester && hasSemesterMetadata
              ? `Showing ${semesters.selected.name}`
              : "Across all semesters"}
          </span>
        {/if}
      </div>
      {#if detail.history.length > 0}
        <div class="history-controls">
          {#if hasSemesterMetadata && semesters.selected}
            <button
              type="button"
              class="btn small"
              class:active-filter={scopeToSemester}
              aria-pressed={scopeToSemester}
              onclick={() => (scopeToSemester = !scopeToSemester)}
            >
              {scopeToSemester
                ? `Only ${semesters.selected.name}`
                : `Filter: ${semesters.selected.name}`}
            </button>
          {/if}
          {#if missingActivityCount > 0}
            <button
              type="button"
              class="btn small tabular-nums"
              class:active-filter={onlyMissing}
              aria-pressed={onlyMissing}
              onclick={() => (onlyMissing = !onlyMissing)}
            >
              Only missing ({missingActivityCount})
            </button>
          {/if}
        </div>
      {/if}
    </div>

    {#if detail.history.length === 0}
      <div class="empty">
        <p>This student has not been on an activity yet.</p>
        <a class="btn" href="/activities">Browse activities</a>
      </div>
    {:else if visibleHistory.length === 0}
      <div class="empty">
        <p>
          {onlyMissing
            ? "This student has been photographed in every shown activity."
            : "No activities for this student in the selected semester."}
        </p>
        <button
          type="button"
          class="btn"
          onclick={() => {
            onlyMissing = false;
            scopeToSemester = false;
          }}
        >
          Show all activities
        </button>
      </div>
    {:else}
      <ul class="history">
        {#each visibleHistory as entry (entry.activityId)}
          {@const meta = activityMeta.get(entry.activityId)}
          <li class="card entry" class:entry-missing={entry.photoCount === 0}>
            <div class="entry-head">
              <div class="entry-title-group">
                <div class="entry-title-row">
                  <a
                    class="entry-title"
                    href={`/activities/${entry.activityId}`}
                  >
                    {entry.activityName}
                  </a>
                  {#if meta?.categoryName}
                    <span class="meta-chip">{meta.categoryName}</span>
                  {/if}
                  {#if meta?.semesterName}
                    <span class="meta-chip semester">{meta.semesterName}</span>
                  {/if}
                </div>
                <p class="muted entry-date">{formatDate(entry.date)}</p>
              </div>
              <div class="badges">
                <span
                  class="count-badge tabular-nums"
                  class:missing={entry.photoCount === 0}
                >
                  {#if entry.photoCount === 0}
                    Not photographed
                  {:else}
                    {entry.photoCount}
                    {entry.photoCount === 1 ? "photo" : "photos"}
                  {/if}
                </span>
                <span class="activity-coverage">
                  <span class="coverage-label">Activity</span>
                  <CoverageBadge
                    photographed={entry.photographedCount}
                    total={entry.rosterCount}
                    missingStudents={entry.missingStudents}
                  />
                </span>
              </div>
            </div>

            {#if entry.photos.length > 0}
              <div class="thumbs">
                {#each entry.photos as photo, idx (photo.id)}
                  <div class="thumb-slot">
                    <PhotoThumb
                      {photo}
                      ariaLabel={`Open ${photo.fileName} from ${entry.activityName}`}
                      onclick={() => openLightbox(entry, idx)}
                    />
                  </div>
                {/each}
              </div>
              {#if entry.photoCount === 0}
                <p class="muted no-photos">
                  Manual photo count is 0 — tagged photos do not raise Coverage
                  automatically.
                </p>
              {/if}
            {:else if entry.photoCount === 0}
              <p class="muted no-photos">Not photographed yet.</p>
            {:else}
              <p class="muted no-photos">
                Counted manually ({entry.photoCount}
                {entry.photoCount === 1 ? "photo" : "photos"}), with no photo
                files tagged to this student.
              </p>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
  </section>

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
    <Modal
      title="Forget face data?"
      dismissible={!faceBusy}
      onclose={() => (forgetOpen = false)}
    >
      <p class="muted forget-copy">
        Turning off face matching permanently deletes stored biometrics, the
        Reference gallery, and managed Enrolment faces for {detail.student.name}
        from the Vault. Existing face tags stay on photos as plain tags marked
        "was a face tag", and manual photo counts never change.
      </p>
      <div class="forget-actions">
        <button
          type="button"
          class="btn"
          disabled={faceBusy}
          onclick={() => (forgetOpen = false)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="btn danger-solid"
          disabled={faceBusy}
          onclick={forgetFaceData}
        >
          {faceAction === "forget" ? "Removing…" : "Forget face data"}
        </button>
      </div>
    </Modal>
  {/if}

  {#if pendingRemoveRef}
    <Modal
      title={pendingRemoveRef.enrolment
        ? "Remove enrolment face?"
        : "Remove reference?"}
      dismissible={!faceBusy}
      onclose={() => (pendingRemoveRef = null)}
    >
      <p class="muted forget-copy">
        {#if pendingRemoveRef.enrolment}
          This permanently deletes this managed Enrolment face from your Vault
          and removes it from the Reference gallery. Your original file stays
          untouched.
        {:else}
          This removes this face from the Reference gallery. The activity photo
          and its tags are not changed.
        {/if}
      </p>
      <div class="forget-actions">
        <button
          type="button"
          class="btn"
          disabled={faceBusy}
          onclick={() => (pendingRemoveRef = null)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="btn danger-solid"
          disabled={faceBusy}
          onclick={confirmRemoveReference}
        >
          {faceAction === "remove" ? "Removing…" : "Remove"}
        </button>
      </div>
    </Modal>
  {/if}

  {#if lightbox}
    <PhotoLightbox
      items={lightbox.items}
      initialIndex={lightbox.index}
      subtitle={lightbox.subtitle}
      onclose={() => (lightbox = null)}
    />
  {/if}
{/if}

<style>
  .subnav {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.6rem;
  }

  .back {
    display: inline-block;
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--muted);
    text-decoration: none;
  }

  .back:hover {
    color: var(--ink);
  }

  .stepper {
    display: flex;
    align-items: center;
    gap: 0.35rem;
    flex-wrap: wrap;
  }

  .empty-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
    margin-top: 0.85rem;
    flex-wrap: wrap;
  }

  .identity {
    display: flex;
    align-items: center;
    gap: 1rem;
    min-width: 0;
    flex: 1;
  }

  .identity-text {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .identity h1 {
    margin-bottom: 0.15rem;
  }

  .inactive {
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
  }

  .face-card {
    padding: 0.9rem 1.15rem;
    margin-bottom: 1.5rem;
  }

  .face-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .face-title-group {
    min-width: 0;
    flex: 1;
  }

  .face-title-row {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    flex-wrap: wrap;
    margin-bottom: 0.15rem;
  }

  .face-head h2 {
    font-size: 1rem;
    margin: 0;
  }

  .face-summary {
    font-size: 0.78rem;
    font-weight: 600;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.1rem 0.5rem;
    border-radius: 999px;
  }

  .face-copy {
    margin: 0;
    font-size: 0.82rem;
    max-width: 60ch;
  }

  .face-controls {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    flex: none;
  }

  .switch-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    border: 1px solid transparent;
    background: transparent;
    padding: 0.2rem 0.35rem;
    border-radius: 999px;
    font-size: 0.82rem;
    font-weight: 700;
    color: var(--muted);
    cursor: pointer;
    flex: none;
  }

  .switch-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .switch-btn.on {
    color: var(--accent-dark);
  }

  .switch-track {
    position: relative;
    display: inline-block;
    width: 38px;
    height: 22px;
    border-radius: 999px;
    background: var(--border-control);
    transition: background var(--motion-fast) var(--ease);
  }

  .switch-btn.on .switch-track {
    background: var(--accent);
  }

  .switch-thumb {
    position: absolute;
    top: 2px;
    left: 2px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 2px rgba(34, 38, 31, 0.25);
    transition: transform var(--motion-fast) var(--ease);
  }

  .switch-btn.on .switch-thumb {
    transform: translateX(16px);
  }

  .switch-label {
    min-width: 1.5rem;
    text-align: left;
  }

  .face-banner {
    margin: 0.65rem 0 0;
  }

  .face-notice :global(.status-notice) {
    margin: 0.65rem 0 0;
  }

  .face-body {
    margin-top: 0.85rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--line);
  }

  .refs-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    font-size: 0.82rem;
  }

  .refs-meta {
    display: flex;
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }

  .refs-note {
    font-size: 0.78rem;
  }

  .refs {
    list-style: none;
    margin: 0.7rem 0 0;
    padding: 0;
    display: flex;
    gap: 0.65rem;
    flex-wrap: wrap;
  }

  .ref {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    flex: none;
  }

  .ref-frame {
    position: relative;
    width: 72px;
    height: 72px;
  }

  .ref-thumb-btn {
    width: 100%;
    height: 100%;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 9px;
    overflow: hidden;
    background: #ece7db;
    cursor: pointer;
    display: block;
  }

  .ref-thumb-btn:hover {
    border-color: var(--border-control);
  }

  .ref-thumb-btn img {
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
    font-size: 0.72rem;
    font-weight: 700;
  }

  .ref-remove {
    position: absolute;
    top: -6px;
    right: -6px;
    width: 28px;
    height: 28px;
    border: 2px solid var(--surface);
    border-radius: 50%;
    background: rgba(28, 31, 26, 0.86);
    color: #fff;
    font-size: 0.7rem;
    line-height: 1;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 0;
  }

  .ref-remove:hover:not(:disabled) {
    background: var(--danger);
  }

  .ref-remove:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .ref-caption {
    display: flex;
    justify-content: center;
  }

  .ref-tag {
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--muted);
  }

  .no-refs {
    margin: 0.6rem 0 0;
    font-size: 0.82rem;
  }

  .forget {
    margin-top: 0.85rem;
  }

  .forget-copy {
    margin: 0 0 1rem;
  }

  .forget-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
  }

  .history-section {
    display: flex;
    flex-direction: column;
    gap: 0.8rem;
  }

  .section-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .section-title-group {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .scope-note {
    font-size: 0.8rem;
  }

  .history-controls {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .active-filter {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent-dark);
  }

  .history {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .entry {
    padding: 0.9rem 1.1rem;
  }

  .entry-missing {
    background: color-mix(in srgb, var(--warn-soft) 24%, var(--surface));
  }

  .entry-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .entry-title-group {
    min-width: 0;
    flex: 1;
    overflow-wrap: anywhere;
  }

  .entry-title-row {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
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

  .meta-chip {
    font-size: 0.72rem;
    font-weight: 700;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    white-space: nowrap;
  }

  .meta-chip.semester {
    color: var(--muted);
    background: var(--surface-2);
    border: 1px solid var(--line);
    font-weight: 600;
  }

  .entry-date {
    margin: 0.1rem 0 0;
    font-size: 0.82rem;
  }

  .badges {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .activity-coverage {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
  }

  .coverage-label {
    font-size: 0.74rem;
    font-weight: 600;
    color: var(--muted);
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

  .count-badge.missing {
    background: var(--warn-soft);
    color: color-mix(in srgb, var(--warn) 84%, var(--ink));
  }

  .thumbs {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 0.7rem;
  }

  .thumb-slot {
    width: 68px;
    height: 68px;
    border-radius: 9px;
    overflow: hidden;
    border: 1px solid var(--line);
    flex: none;
  }

  .thumb-slot:has(:global(:focus-visible)) {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .no-photos {
    margin: 0.6rem 0 0;
    font-size: 0.82rem;
  }
</style>
