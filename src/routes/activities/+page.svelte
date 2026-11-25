<script lang="ts">
  import { onMount } from "svelte";
  import { api, assetUrl, errorMessage, type ActivitySummary } from "$lib/api";
  import { formatDate, missingCount } from "$lib/utils";
  import CoverageBadge from "$lib/components/CoverageBadge.svelte";
  import ActivityForm from "$lib/components/ActivityForm.svelte";

  let activities = $state<ActivitySummary[]>([]);
  let loading = $state(true);
  let error = $state("");
  let sort = $state<"date" | "name" | "missing">("date");
  let formOpen = $state(false);

  async function reload() {
    try {
      activities = await api.listActivities();
      error = "";
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  onMount(reload);

  let sorted = $derived.by(() => {
    const copy = [...activities];
    if (sort === "name") {
      copy.sort((a, b) => a.name.localeCompare(b.name));
    } else if (sort === "missing") {
      copy.sort(
        (a, b) =>
          missingCount(b) - missingCount(a) || b.date.localeCompare(a.date),
      );
    } else {
      copy.sort((a, b) => b.date.localeCompare(a.date) || b.id - a.id);
    }
    return copy;
  });
</script>

<div class="page-head">
  <div>
    <h1>Activities</h1>
    <p class="muted">Sorted by {sort === "date" ? "date" : sort === "name" ? "name" : "missing students"}.</p>
  </div>
  <div class="actions">
    <label class="sort">
      <span class="muted">Sort</span>
      <select bind:value={sort}>
        <option value="date">Date (newest first)</option>
        <option value="name">Name (A–Z)</option>
        <option value="missing">Most missing students</option>
      </select>
    </label>
    <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
      New activity
    </button>
  </div>
</div>

{#if error}
  <p class="banner-error">{error}</p>
{/if}

{#if loading}
  <p class="muted">Loading activities…</p>
{:else if activities.length === 0}
  <div class="empty">
    <p>No activities yet.</p>
    <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
      Create the first activity
    </button>
  </div>
{:else}
  <div class="grid">
    {#each sorted as activity (activity.id)}
      <a class="card card-link" href={`/activities/${activity.id}`}>
        <div class="cover">
          {#if activity.picturePath}
            <img
              src={assetUrl(activity.picturePath)}
              alt=""
              onerror={(event) =>
                ((event.currentTarget as HTMLImageElement).style.display = "none")}
            />
          {:else}
            <span class="glyph" aria-hidden="true">◉</span>
          {/if}
        </div>
        <div class="body">
          <div class="title-row">
            <h2>{activity.name}</h2>
            <CoverageBadge
              photographed={activity.photographedCount}
              total={activity.rosterCount}
            />
          </div>
          <p class="muted date">{formatDate(activity.date)}</p>
          {#if activity.description}
            <p class="desc">{activity.description}</p>
          {/if}
          <p class="coverage">
            <strong>{activity.photographedCount}</strong> of {activity.rosterCount}
            photographed
          </p>
        </div>
      </a>
    {/each}
  </div>
{/if}

{#if formOpen}
  <ActivityForm
    onclose={() => (formOpen = false)}
    onsaved={() => {
      formOpen = false;
      reload();
    }}
  />
{/if}

<style>
  .actions {
    display: flex;
    align-items: flex-end;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .sort {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .sort span {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .sort select {
    width: auto;
    padding: 0.42rem 0.6rem;
    font-size: 0.85rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 1rem;
  }

  .card-link {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    text-decoration: none;
    transition:
      transform 0.12s ease,
      box-shadow 0.12s ease;
  }

  .card-link:hover {
    transform: translateY(-2px);
    box-shadow: 0 2px 4px rgba(34, 38, 31, 0.06), 0 16px 32px rgba(34, 38, 31, 0.1);
  }

  .cover {
    height: 96px;
    background: linear-gradient(135deg, var(--accent-soft), #f3efe4);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .glyph {
    font-size: 1.6rem;
    color: var(--accent);
    opacity: 0.5;
  }

  .body {
    padding: 0.85rem 1rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
  }

  .title-row h2 {
    font-size: 1rem;
  }

  .date {
    margin: 0;
    font-size: 0.8rem;
  }

  .desc {
    margin: 0.15rem 0 0;
    font-size: 0.85rem;
    color: var(--muted);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .coverage {
    margin: 0.35rem 0 0;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .coverage strong {
    color: var(--ink);
  }
</style>
