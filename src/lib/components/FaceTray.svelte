<script lang="ts">
  import { api, mediaUrl, errorMessage, type FaceActivity, type Photo } from "$lib/api";
  import { isTypingTarget } from "$lib/utils";
  import PhotoLightbox from "./PhotoLightbox.svelte";
  import Tooltip from "./Tooltip.svelte";

  let {
    activityId,
    faces,
    photos,
    onchanged,
    onshow,
  }: {
    activityId: number;
    faces: FaceActivity;
    photos: Photo[];
    onchanged: () => void;
    onshow: (photoId: number) => void;
  } = $props();

  let busy = $state(false);
  let message = $state("");
  let dismissArmed = $state(false);
  let undoArmed = $state(false);
  let lightboxOpen = $state(false);
  let skippedIds = $state<number[]>([]);

  let orderedQueue = $derived.by(() => {
    if (skippedIds.length === 0) return faces.queue;
    const skippedSet = new Set(skippedIds);
    const front = faces.queue.filter((item) => !skippedSet.has(item.faceId));
    const back = skippedIds
      .map((id) => faces.queue.find((item) => item.faceId === id))
      .filter((item): item is (typeof faces.queue)[number] => item !== undefined);
    return [...front, ...back];
  });

  let current = $derived(orderedQueue[0] ?? null);
  let photo = $derived(
    current ? photos.find((entry) => entry.id === current.photoId) ?? null : null,
  );
  let remaining = $derived(faces.queue.length);

  let faceTagCount = $derived.by(() => {
    let count = 0;
    for (const p of photos) {
      for (const source of Object.values(p.tagSources)) {
        if (
          source === "face chip" ||
          source === "review queue" ||
          source === "backfill"
        ) {
          count += 1;
        }
      }
    }
    return count;
  });

  $effect(() => {
    const queueIds = new Set(faces.queue.map((item) => item.faceId));
    if (skippedIds.some((id) => !queueIds.has(id))) {
      skippedIds = skippedIds.filter((id) => queueIds.has(id));
    }
  });

  $effect(() => {
    current?.faceId;
    dismissArmed = false;
    undoArmed = false;
    lightboxOpen = false;
  });

  async function run(work: () => Promise<unknown>) {
    busy = true;
    message = "";
    try {
      await work();
      onchanged();
    } catch (cause) {
      message = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  function accept(faceId: number, studentId: number) {
    void run(() => api.acceptFace(faceId, studentId, "queue"));
  }

  function reject(faceId: number, studentId: number) {
    void run(() => api.rejectFace(faceId, studentId));
  }

  function skipCurrent() {
    if (!current || remaining <= 1) return;
    dismissArmed = false;
    skippedIds = [
      ...skippedIds.filter((id) => id !== current!.faceId),
      current.faceId,
    ];
  }

  function dismiss() {
    if (!current) return;
    if (!dismissArmed) {
      dismissArmed = true;
      return;
    }
    void run(() => api.dismissFace(current!.faceId));
  }

  function undoAll() {
    if (!undoArmed) {
      undoArmed = true;
      return;
    }
    void run(() => api.undoFaceTags(activityId));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && (dismissArmed || undoArmed)) {
      if (!document.querySelector('[role="dialog"]')) {
        event.preventDefault();
        dismissArmed = false;
        undoArmed = false;
        return;
      }
    }
    if (!current || !photo || busy) return;
    if (event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
    if (isTypingTarget(event.target)) return;
    if (document.querySelector('[role="dialog"]')) return;
    const index = Number(event.key) - 1;
    if (!Number.isInteger(index) || index < 0 || index > 2) return;
    const candidate = current.candidates[index];
    if (!candidate) return;
    event.preventDefault();
    accept(current.faceId, candidate.studentId);
  }
</script>

<svelte:window {onkeydown} />

<section class="tray card" aria-label="Review queue">
  <header class="tray-head">
    <div>
      <h3>Review queue</h3>
      <p class="muted tray-status tabular-nums">
        {#if faces.job.needsRescan && faces.job.status !== "running"}
          Needs re-scan after a face model update.
        {:else if faces.job.status === "running"}
          Finding faces… {faces.job.analysed} of {faces.job.total}
        {:else if faces.job.status === "paused"}
          Paused at {faces.job.analysed} of {faces.job.total}
        {:else if faces.job.status === "cancelled"}
          Stopped at {faces.job.analysed} of {faces.job.total}
        {:else if faces.job.status === "failed"}
          {faces.job.message ?? "Face analysis stopped."}
        {:else if faces.job.status === "idle"}
          Waiting to start.
        {:else if remaining > 0}
          {remaining} {remaining === 1 ? "face" : "faces"} waiting
        {:else}
          All caught up.
        {/if}
      </p>
    </div>
    <div class="tray-actions">
      {#if faces.job.needsRescan && faces.job.status !== "running"}
        <button
          type="button"
          class="btn small primary"
          disabled={busy}
          onclick={() => run(() => api.startFaceAnalysis(activityId))}
        >
          Re-scan
        </button>
      {:else if faces.job.status === "running"}
        <button
          type="button"
          class="btn small"
          disabled={busy}
          onclick={() => run(() => api.pauseFaceAnalysis(activityId))}
        >
          Pause
        </button>
        <button
          type="button"
          class="btn small"
          disabled={busy}
          onclick={() => run(() => api.cancelFaceAnalysis(activityId))}
        >
          Stop
        </button>
      {:else if faces.job.status === "paused" || faces.job.status === "cancelled" || faces.job.status === "failed"}
        <button
          type="button"
          class="btn small primary"
          disabled={busy}
          onclick={() => run(() => api.startFaceAnalysis(activityId))}
        >
          Resume
        </button>
      {:else if faces.job.status === "idle" && faces.job.consentedChildren > 0}
        <button
          type="button"
          class="btn small"
          disabled={busy}
          onclick={() => run(() => api.startFaceAnalysis(activityId))}
        >
          Start
        </button>
      {/if}
    </div>
  </header>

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

  {#if faces.job.unreadable > 0}
    <p class="unreadable tabular-nums">
      {faces.job.unreadable}
      {faces.job.unreadable === 1 ? "photo" : "photos"} could not be read.
      <button
        type="button"
        class="link"
        disabled={busy}
        onclick={() => run(() => api.retryUnreadableFaces(activityId))}
      >
        Retry
      </button>
    </p>
  {/if}

  {#if current && photo}
    <div class="review">
      <div class="frame-wrap">
        {#if photo.exists}
          <button
            type="button"
            class="frame frame-btn"
            aria-label={`Inspect ${photo.fileName}`}
            onclick={() => (lightboxOpen = true)}
          >
            <img src={mediaUrl(photo.path)} alt={photo.fileName} />
            <span
              class="box"
              style={`left:${current.box.x * 100}%;top:${current.box.y * 100}%;width:${current.box.w * 100}%;height:${current.box.h * 100}%`}
            ></span>
          </button>
        {:else}
          <div class="frame missing">Missing from Vault.</div>
        {/if}
        <button
          type="button"
          class="link"
          onclick={() => onshow(current!.photoId)}
        >
          Show this photo
        </button>
      </div>

      <div class="decide">
        <p class="muted which">Who is this?</p>
        <ul class="candidates">
          {#each current.candidates as candidate, index (candidate.studentId)}
            <li>
              <span class="candidate-name">{candidate.name}</span>
              <span class="score-help">
                <Tooltip
                  text="A resemblance comparison with the student's Reference gallery, not the probability that the match is correct."
                  focusable
                  underline
                >
                  <span class="score tabular-nums">
                    Similarity {Math.round(candidate.score * 100)}
                  </span>
                </Tooltip>
              </span>
              <Tooltip text="Adds the student tag and teaches the matcher from this face. The manual photo count stays unchanged.">
                <button
                  type="button"
                  class="btn small primary tag-btn"
                  aria-label={`Tag as ${candidate.name}`}
                  disabled={busy}
                  onclick={() => accept(current!.faceId, candidate.studentId)}
                >
                  Tag
                  {#if index < 3}
                    <kbd class="keycap" aria-hidden="true">{index + 1}</kbd>
                  {/if}
                </button>
              </Tooltip>
              <Tooltip text={`Rejects only ${candidate.name} for this face. Another candidate may appear.`}>
                <button
                  type="button"
                  class="btn small"
                  aria-label={`Reject ${candidate.name}`}
                  disabled={busy}
                  onclick={() => reject(current!.faceId, candidate.studentId)}
                >
                  Reject
                </button>
              </Tooltip>
            </li>
          {/each}
        </ul>
        <div class="decide-actions">
          <Tooltip text="Dismisses this face so it will not return in this activity, and deletes its retained embedding. Existing tags do not change.">
            <button
              type="button"
              class="btn small danger"
              disabled={busy}
              onclick={dismiss}
            >
              {dismissArmed ? "Yes, no one on this roster" : "Not on this roster"}
            </button>
          </Tooltip>
          {#if dismissArmed}
            <button
              type="button"
              class="btn small ghost"
              disabled={busy}
              onclick={() => (dismissArmed = false)}
            >
              Cancel
            </button>
          {/if}
          {#if remaining > 1}
            <button
              type="button"
              class="btn small ghost skip-btn"
              disabled={busy}
              onclick={skipCurrent}
            >
              Skip for now
            </button>
          {/if}
        </div>
      </div>
    </div>
  {:else if faces.job.status === "done" && !faces.job.needsRescan && !message}
    <p class="muted quiet">No faces are waiting for a decision.</p>
  {/if}

  {#if faceTagCount > 0}
    <footer class="tray-foot">
      <button
        type="button"
        class="link danger-link"
        disabled={busy}
        onclick={undoAll}
      >
        {undoArmed
          ? `Remove ${faceTagCount} face ${faceTagCount === 1 ? "tag" : "tags"}`
          : "Undo all face tags in this activity"}
      </button>
      {#if undoArmed}
        <button
          type="button"
          class="link"
          disabled={busy}
          onclick={() => (undoArmed = false)}
        >
          Cancel
        </button>
      {/if}
    </footer>
  {/if}
</section>

{#if lightboxOpen && current && photo}
  <PhotoLightbox
    items={[
      {
        id: photo.id,
        path: photo.path,
        fileName: photo.fileName,
        exists: photo.exists,
        box: current.box,
      },
    ]}
    {busy}
    error={message}
    onclose={() => (lightboxOpen = false)}
  >
    {#snippet footer()}
      {#if current}
        <div class="lightbox-decide">
          <span class="lightbox-prompt">Who is this?</span>
          <div class="lightbox-candidates">
            {#each current.candidates as candidate (candidate.studentId)}
              <button
                type="button"
                class="lightbox-tag-btn"
                disabled={busy}
                onclick={() => accept(current!.faceId, candidate.studentId)}
              >
                Tag {candidate.name}
              </button>
              <button
                type="button"
                class="lightbox-reject-btn"
                aria-label={`Reject ${candidate.name}`}
                disabled={busy}
                onclick={() => reject(current!.faceId, candidate.studentId)}
              >
                Reject
              </button>
            {/each}
          </div>
        </div>
      {/if}
    {/snippet}
  </PhotoLightbox>
{/if}

<style>
  .tray {
    padding: 0.9rem 1.1rem 0.8rem;
    margin-bottom: 1.25rem;
  }

  .tray-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .tray-head h3 {
    font-size: 1rem;
    margin: 0;
  }

  .tray-status {
    margin: 0.1rem 0 0;
    font-size: 0.8rem;
  }

  .tray-actions {
    display: flex;
    gap: 0.35rem;
    flex: none;
  }

  .alert-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-top: 0.65rem;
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

  .unreadable {
    margin: 0.6rem 0 0;
    font-size: 0.8rem;
    color: var(--warn);
  }

  .review {
    display: flex;
    gap: 1rem;
    margin-top: 0.8rem;
    align-items: flex-start;
    flex-wrap: wrap;
  }

  .frame-wrap {
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 0.3rem;
  }

  .frame {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 160px;
    min-height: 120px;
    max-width: 220px;
    max-height: 170px;
    border-radius: 8px;
    overflow: hidden;
    border: 1px solid var(--line);
    background: #ece7db;
  }

  .frame-btn {
    padding: 0;
    cursor: pointer;
  }

  .frame-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .frame img {
    display: block;
    max-width: 220px;
    max-height: 170px;
  }

  .frame.missing {
    padding: 1.4rem;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .box {
    position: absolute;
    border: 2px solid rgba(255, 255, 255, 0.95);
    box-shadow: 0 0 0 1.5px rgba(28, 31, 26, 0.55);
    border-radius: 3px;
    pointer-events: none;
  }

  .decide {
    flex: 1;
    min-width: 220px;
  }

  .which {
    margin: 0 0 0.35rem;
    font-size: 0.8rem;
  }

  .candidates {
    list-style: none;
    margin: 0 0 0.55rem;
    padding: 0;
  }

  .candidates li {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.3rem 0;
    border-top: 1px solid var(--line);
  }

  .candidates li:first-child {
    border-top: none;
  }

  .candidate-name {
    font-weight: 600;
    font-size: 0.88rem;
  }

  .score {
    font-size: 0.75rem;
    color: var(--muted);
  }

  .score-help {
    margin-right: auto;
  }

  .tag-btn {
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
    background: rgba(255, 255, 255, 0.2);
    border: 1px solid rgba(255, 255, 255, 0.28);
  }

  .decide-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .skip-btn {
    margin-left: auto;
  }

  .quiet {
    margin: 0.8rem 0 0;
    font-size: 0.82rem;
  }

  .tray-foot {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    margin-top: 0.7rem;
    padding-top: 0.55rem;
    border-top: 1px solid var(--line);
  }

  .link {
    border: none;
    background: none;
    padding: 0.2rem 0.25rem;
    min-height: 28px;
    color: var(--accent-dark);
    font-size: 0.8rem;
    font-weight: 600;
    text-decoration: underline;
    text-underline-offset: 2px;
    cursor: pointer;
    border-radius: 5px;
  }

  .danger-link {
    color: var(--danger-dark, #8d3b25);
  }

  .link:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .lightbox-decide {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.6rem;
    color: rgba(247, 245, 239, 0.92);
    font-size: 0.82rem;
  }

  .lightbox-prompt {
    font-weight: 600;
    color: rgba(247, 245, 239, 0.78);
  }

  .lightbox-candidates {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.4rem;
  }

  .lightbox-tag-btn,
  .lightbox-reject-btn {
    border-radius: 7px;
    padding: 0.3rem 0.65rem;
    font-size: 0.78rem;
    font-weight: 600;
    cursor: pointer;
  }

  .lightbox-tag-btn {
    border: 1px solid rgba(142, 224, 198, 0.45);
    background: var(--accent);
    color: #fff;
  }

  .lightbox-tag-btn:hover:not(:disabled) {
    background: var(--accent-dark);
  }

  .lightbox-reject-btn {
    border: 1px solid rgba(255, 255, 255, 0.24);
    background: rgba(255, 255, 255, 0.1);
    color: #f7f5ef;
  }

  .lightbox-reject-btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.2);
  }

  .lightbox-tag-btn:disabled,
  .lightbox-reject-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
