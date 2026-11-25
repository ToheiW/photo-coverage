<script lang="ts">
  import { page } from "$app/state";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type Photo,
    type StudentDetail,
  } from "$lib/api";
  import { formatDate } from "$lib/utils";
  import Avatar from "$lib/components/Avatar.svelte";
  import CoverageBadge from "$lib/components/CoverageBadge.svelte";
  import PhotoThumb from "$lib/components/PhotoThumb.svelte";
  import StudentForm from "$lib/components/StudentForm.svelte";

  let detail = $state<StudentDetail | null>(null);
  let loading = $state(true);
  let error = $state("");
  let message = $state("");
  let editOpen = $state(false);

  async function load(id: number) {
    try {
      const data = await api.getStudentDetail(id);
      if (id !== Number(page.params.id)) return;
      detail = data;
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
    void load(id);
  });

  let totalCounted = $derived(
    detail ? detail.history.reduce((sum, entry) => sum + entry.photoCount, 0) : 0,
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
</script>

{#if loading}
  <p class="muted">Loading student…</p>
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
          photos counted
        </p>
      </div>
    </div>
    <div class="actions">
      <button class="btn" type="button" onclick={() => (editOpen = true)}>
        Edit
      </button>
    </div>
  </div>

  {#if message}
    <p class="banner-error">{message}</p>
  {/if}

  {#if detail.history.length === 0}
    <div class="empty">This student has not been on an activity yet.</div>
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
              />
              <span class="count-badge">
                {entry.photoCount}
                {entry.photoCount === 1 ? "photo" : "photos"}
              </span>
            </div>
          </div>

          {#if entry.photos.length > 0}
            <div class="thumbs">
              {#each entry.photos as photo (photo.id)}
                <div class="thumb-slot">
                  <PhotoThumb {photo} onclick={() => reveal(photo)} />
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
