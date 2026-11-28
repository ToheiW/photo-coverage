<script lang="ts">
  import { goto } from "$app/navigation";
  import { api, mediaUrl, errorMessage, type ActivitySummary } from "$lib/api";
  import { consumeLaunchActivityId } from "$lib/launchPrompt";
  import { formatDate, missingCount } from "$lib/utils";
  import CoverageBadge from "$lib/components/CoverageBadge.svelte";
  import ActivityForm from "$lib/components/ActivityForm.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import { semesters } from "$lib/semesters.svelte";

  let activities = $state<ActivitySummary[]>([]);
  let loading = $state(true);
  let reloading = $state(false);
  let error = $state("");
  let query = $state("");
  let categoryFilter = $state<"all" | "English" | "IB" | "Art" | "none">("all");
  let sort = $state<"date" | "name" | "missing">("date");
  let formOpen = $state(false);
  let searchInput = $state<HTMLInputElement | null>(null);
  let pendingLaunchActivityId = consumeLaunchActivityId();
  let launchToastActivity = $state<ActivitySummary | null>(null);
  let hasLoaded = false;
  let requestId = 0;

  async function reload() {
    const mine = ++requestId;
    if (hasLoaded) {
      reloading = true;
      launchToastActivity = null;
    } else {
      loading = true;
    }
    try {
      const rows = await api.listActivities(semesters.selectedId);
      if (mine !== requestId) return;
      activities = rows;
      error = "";
      if (pendingLaunchActivityId !== null) {
        const targetId = pendingLaunchActivityId;
        pendingLaunchActivityId = null;
        if (semesters.orphanCount === 0) {
          launchToastActivity =
            rows.find((activity) => activity.id === targetId) ?? null;
        }
      }
    } catch (cause) {
      if (mine !== requestId) return;
      pendingLaunchActivityId = null;
      error = errorMessage(cause);
    } finally {
      if (mine === requestId) {
        hasLoaded = true;
        loading = false;
        reloading = false;
      }
    }
  }

  function dismissLaunchToast() {
    launchToastActivity = null;
  }

  function openLastActivity() {
    if (!launchToastActivity) return;
    const id = launchToastActivity.id;
    launchToastActivity = null;
    void goto(`/activities/${id}`);
  }

  $effect(() => {
    if (!semesters.loaded) return;
    void semesters.selectedId;
    void reload();
  });

  function onkeydown(event: KeyboardEvent) {
    if (
      formOpen ||
      document.querySelector('[role="dialog"]') ||
      !event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      event.shiftKey
    ) {
      return;
    }
    const key = event.key.toLowerCase();
    if (key === "n") {
      event.preventDefault();
      formOpen = true;
    } else if (key === "f") {
      event.preventDefault();
      searchInput?.focus();
      searchInput?.select();
    }
  }

  let visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const copy = activities.filter((a) => {
      if (categoryFilter === "none") {
        if (a.categoryId !== null || a.categoryName !== null) return false;
      } else if (categoryFilter !== "all") {
        if (a.categoryName !== categoryFilter) return false;
      }
      if (!needle) return true;
      return (
        a.name.toLowerCase().includes(needle) ||
        (a.description?.toLowerCase().includes(needle) ?? false)
      );
    });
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
  function coverageBarWidth(activity: ActivitySummary): number {
    if (activity.rosterCount <= 0) return 0;
    return Math.min(
      100,
      Math.max(
        0,
        Math.round((activity.photographedCount / activity.rosterCount) * 100),
      ),
    );
  }
</script>

<svelte:window {onkeydown} />

<div class="page-head">
  <div>
    <h1>Activities</h1>
    <p class="muted">
      {semesters.selected?.name ?? "All semesters"} · sorted by {sort === "date"
        ? "date"
        : sort === "name"
          ? "name"
          : "missing students"}.
    </p>
  </div>
  <div class="actions">
    <button
      class="btn primary"
      type="button"
      title="New activity (⌘N)"
      onclick={() => (formOpen = true)}
    >
      New activity
    </button>
  </div>
</div>

{#if error}
  <p class="banner-error">{error}</p>
{/if}

{#if loading}
  <p class="muted">Loading…</p>
{:else}
  <div class="content" class:reloading aria-busy={reloading ? "true" : undefined}>
    {#if activities.length === 0}
      <div class="empty">
        <p>
          No activities in {semesters.selected?.name ?? "any semester"} yet.
        </p>
        <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
          Create the first activity
        </button>
      </div>
    {:else}
      <div class="toolbar">
        <input
          class="search"
          type="search"
          placeholder="Search activities"
          aria-label="Search activities"
          title="Search activities (⌘F)"
          bind:this={searchInput}
          bind:value={query}
        />
        <div class="controls">
          <label class="control">
            <span class="muted">Category</span>
            <select bind:value={categoryFilter}>
              <option value="all">All</option>
              <option value="English">English</option>
              <option value="IB">IB</option>
              <option value="Art">Art</option>
              <option value="none">No report category</option>
            </select>
          </label>
          <label class="control">
            <span class="muted">Sort</span>
            <select bind:value={sort}>
              <option value="date">Date (newest first)</option>
              <option value="name">Name (A–Z)</option>
              <option value="missing">Most missing students</option>
            </select>
          </label>
        </div>
      </div>

      {#if visible.length === 0}
        <div class="empty">No activities match your filters.</div>
      {:else}
        <div class="grid">
          {#each visible as activity (activity.id)}
            {@const barWidth = coverageBarWidth(activity)}
            <a class="card card-link" href={`/activities/${activity.id}`}>
              <div class="cover">
                {#if activity.picturePath}
                  <img
                    src={mediaUrl(activity.picturePath)}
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
                    missingStudents={activity.missingStudents}
                  />
                </div>
                <p class="muted date">
                  {formatDate(activity.date)}
                  {#if activity.semesterName}
                    · {activity.semesterName}
                  {/if}
                  {#if activity.categoryName}
                    · {activity.categoryName}
                  {:else}
                    · No report category
                  {/if}
                </p>
                {#if activity.description}
                  <p class="desc">{activity.description}</p>
                {/if}
                <p class="coverage">
                  <strong>{activity.photographedCount}</strong> of {activity.rosterCount}
                  photographed
                </p>
                <div
                  class="coverage-bar"
                  role="progressbar"
                  aria-label={`Coverage: ${activity.photographedCount} of ${activity.rosterCount} photographed`}
                  aria-valuenow={barWidth}
                  aria-valuemin={0}
                  aria-valuemax={100}
                >
                  <div style={`width:${barWidth}%`}></div>
                </div>
              </div>
            </a>
          {/each}
        </div>
      {/if}
    {/if}
  </div>
{/if}

{#if formOpen}
  <ActivityForm
    defaultSemesterId={semesters.selectedId}
    onclose={() => (formOpen = false)}
    onsaved={() => {
      formOpen = false;
      reload();
    }}
  />
{/if}

<Toast
  message={launchToastActivity
    ? `Last opened: ${launchToastActivity.name} · ${formatDate(launchToastActivity.date)}`
    : ""}
  actionLabel="Open"
  onaction={openLastActivity}
  ondismiss={dismissLaunchToast}
/>

<style>
  .actions {
    display: flex;
    align-items: flex-end;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .content {
    transition: opacity var(--motion) var(--ease);
  }

  .content.reloading {
    opacity: 0.55;
    pointer-events: none;
  }

  .toolbar {
    display: flex;
    align-items: flex-end;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 1rem;
  }

  .search {
    max-width: 320px;
  }

  .controls {
    display: flex;
    align-items: flex-end;
    gap: 0.6rem;
    flex-wrap: wrap;
    margin-left: auto;
  }

  .control {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
  }

  .control span {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .control select {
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
      transform var(--motion) var(--ease),
      box-shadow var(--motion) var(--ease);
  }

  .card-link:hover {
    transform: translateY(-2px) scale(1.01);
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

  .coverage-bar {
    margin-top: 0.35rem;
    height: 6px;
    border-radius: 999px;
    background: #ece7db;
    overflow: hidden;
  }

  .coverage-bar > div {
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    transition: width 200ms var(--ease);
  }
</style>
