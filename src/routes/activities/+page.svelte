<script module lang="ts">
  type CategoryFilter = "all" | "English" | "IB" | "Art" | "none";
  type SortMode = "date" | "name" | "missing";

  let savedQuery = "";
  let savedCategoryFilter: CategoryFilter = "all";
  let savedOnlyMissing = false;
  let savedSort: SortMode = "date";

  export function resetActivitiesBrowseState(): void {
    savedQuery = "";
    savedCategoryFilter = "all";
    savedOnlyMissing = false;
    savedSort = "date";
  }
</script>

<script lang="ts">
  import { SvelteSet } from "svelte/reactivity";
  import { goto } from "$app/navigation";
  import { api, mediaUrl, errorMessage, type ActivitySummary } from "$lib/api";
  import { consumeLaunchActivityId } from "$lib/launchPrompt";
  import { formatDate, missingCount } from "$lib/utils";
  import CoverageBadge from "$lib/components/CoverageBadge.svelte";
  import ActivityForm from "$lib/components/ActivityForm.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import { semesters } from "$lib/semesters.svelte";
  import { inbox } from "$lib/inbox.svelte";

  let activities = $state<ActivitySummary[]>([]);
  let loading = $state(true);
  let reloading = $state(false);
  let error = $state("");
  let query = $state(savedQuery);
  let categoryFilter = $state<CategoryFilter>(savedCategoryFilter);
  let onlyMissing = $state(savedOnlyMissing);
  let sort = $state<SortMode>(savedSort);
  let formOpen = $state(false);
  let searchInput = $state<HTMLInputElement | null>(null);
  let pendingLaunchActivityId = consumeLaunchActivityId();
  let launchToastActivity = $state<ActivitySummary | null>(null);
  let failedCovers = new SvelteSet<string>();
  let hasLoaded = false;
  let requestId = 0;

  $effect(() => {
    savedQuery = query;
    savedCategoryFilter = categoryFilter;
    savedOnlyMissing = onlyMissing;
    savedSort = sort;
  });

  async function resolveLaunchActivity(
    targetId: number,
    rows: ActivitySummary[],
  ): Promise<ActivitySummary | null> {
    const inView = rows.find((activity) => activity.id === targetId);
    if (inView) return inView;
    if (typeof api.getActivity !== "function") return null;
    try {
      const detail = await api.getActivity(targetId);
      return detail?.activity ?? null;
    } catch {
      return null;
    }
  }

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
          const resolved = await resolveLaunchActivity(targetId, rows);
          if (mine !== requestId) return;
          launchToastActivity = resolved;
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

  function clearFilters() {
    query = "";
    categoryFilter = "all";
    onlyMissing = false;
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

  let missingActivitiesCount = $derived(
    activities.filter((activity) => missingCount(activity) > 0).length,
  );

  let hasActiveFilters = $derived(
    query.trim().length > 0 || categoryFilter !== "all" || onlyMissing,
  );

  let visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const copy = activities.filter((a) => {
      if (onlyMissing && missingCount(a) <= 0) return false;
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

  let filterSummary = $derived.by(() => {
    const parts: string[] = [];
    const trimmed = query.trim();
    if (trimmed) parts.push(`“${trimmed}”`);
    if (categoryFilter === "none") {
      parts.push("Uncategorised");
    } else if (categoryFilter !== "all") {
      parts.push(`Category: ${categoryFilter}`);
    }
    if (onlyMissing) parts.push("Only missing");
    return parts.join(" · ");
  });

  let countSummary = $derived.by(() => {
    const total = activities.length;
    if (total === 0) return "";
    const shown = visible.length;
    const base = hasActiveFilters
      ? `Showing ${shown} of ${total} ${total === 1 ? "activity" : "activities"}`
      : `${total} ${total === 1 ? "activity" : "activities"}`;
    if (missingActivitiesCount > 0) {
      return `${base} · ${missingActivitiesCount} need photos`;
    }
    return base;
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

  function formatInlineMissing(names: string[]): string {
    if (names.length === 0) return "";
    if (names.length <= 3) return `Missing: ${names.join(", ")}`;
    return `Missing: ${names.slice(0, 3).join(", ")} +${names.length - 3}`;
  }
</script>

<svelte:window {onkeydown} />

<div class="page-head">
  <div>
    <h1>Activities</h1>
    <p class="muted tabular-nums subtitle" aria-live="polite">
      {semesters.selected?.name ?? "All semesters"}{#if !loading && countSummary}
        {" "}· {countSummary}
      {/if}{#if reloading}
        {" "}· <span class="updating">Updating…</span>
      {/if}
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
  <div class="banner-error error-row" role="alert">
    <span>{error}</span>
    <button type="button" class="btn small" onclick={() => void reload()}>
      Retry
    </button>
  </div>
{/if}

{#if loading}
  <p class="muted" role="status">Loading…</p>
{:else}
  <div
    class="content"
    class:reloading
    inert={reloading}
    aria-busy={reloading ? "true" : undefined}
  >
    {#if !error && activities.length === 0}
      <div class="empty">
        <p>
          No activities in {semesters.selected?.name ?? "any semester"} yet.
        </p>
        <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
          Create the first activity
        </button>
      </div>
    {:else if activities.length > 0}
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
        <button
          type="button"
          class="chip tabular-nums"
          class:active={onlyMissing}
          aria-pressed={onlyMissing}
          onclick={() => (onlyMissing = !onlyMissing)}
        >
          Only missing ({missingActivitiesCount})
        </button>
        <div class="controls">
          <label class="control">
            <span class="muted">Category</span>
            <select bind:value={categoryFilter}>
              <option value="all">All</option>
              <option value="English">English</option>
              <option value="IB">IB</option>
              <option value="Art">Art</option>
              <option value="none">Uncategorised</option>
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
        <div class="empty filtered-empty">
          <p>
            {#if filterSummary}
              No activities match {filterSummary}.
            {:else}
              No activities match your filters.
            {/if}
          </p>
          {#if hasActiveFilters}
            <button type="button" class="btn" onclick={clearFilters}>
              Clear filters
            </button>
          {/if}
        </div>
      {:else}
        <div class="grid">
          {#each visible as activity (activity.id)}
            {@const barWidth = coverageBarWidth(activity)}
            {@const missing = missingCount(activity)}
            {@const coverKey = `${activity.id}:${activity.picturePath ?? ""}`}
            {@const showCoverImage =
              Boolean(activity.picturePath) && !failedCovers.has(coverKey)}
            {@const inlineMissing = formatInlineMissing(
              activity.missingStudents,
            )}
            <article class="card activity-card">
              <div class="cover">
                {#if showCoverImage && activity.picturePath}
                  <img
                    src={mediaUrl(activity.picturePath)}
                    alt=""
                    loading="lazy"
                    decoding="async"
                    onerror={() => failedCovers.add(coverKey)}
                  />
                {:else}
                  <svg
                    class="glyph"
                    viewBox="0 0 24 24"
                    width="28"
                    height="28"
                    fill="none"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    aria-hidden="true"
                  >
                    <path
                      d="M4 8.5A2.5 2.5 0 0 1 6.5 6h2l1.4-1.8A1.5 1.5 0 0 1 11.1 3.6h1.8a1.5 1.5 0 0 1 1.2.6L15.5 6h2A2.5 2.5 0 0 1 20 8.5v9A2.5 2.5 0 0 1 17.5 20h-11A2.5 2.5 0 0 1 4 17.5v-9Z"
                    />
                    <circle cx="12" cy="12.5" r="3.2" />
                  </svg>
                {/if}
              </div>
              <div class="body">
                <h2 class="card-title">
                  <a class="card-link" href={`/activities/${activity.id}`}>
                    {activity.name}
                  </a>
                </h2>
                <p class="muted date">
                  {formatDate(activity.date)}{#if semesters.selectedId === null && activity.semesterName}
                    {" "}· {activity.semesterName}
                  {/if}{" "}· {activity.categoryName ?? "Uncategorised"}
                </p>
                {#if activity.description}
                  <p class="desc">{activity.description}</p>
                {/if}
                {#if missing > 0 && inlineMissing}
                  <p class="missing-names" title={activity.missingStudents.join(", ")}>
                    {inlineMissing}
                  </p>
                {/if}
                <div class="coverage-footer">
                  <div class="coverage-row">
                    {#if activity.rosterCount === 0}
                      <p class="coverage">No students on roster yet</p>
                    {:else}
                      <p class="coverage tabular-nums">
                        <strong>{activity.photographedCount}</strong> of {activity.rosterCount}
                        photographed
                      </p>
                    {/if}
                    <span class="badge-interactive">
                      <CoverageBadge
                        photographed={activity.photographedCount}
                        total={activity.rosterCount}
                        missingStudents={activity.missingStudents}
                        tooltipFocusable={true}
                      />
                    </span>
                  </div>
                  {#if activity.rosterCount > 0}
                    <div class="coverage-bar" aria-hidden="true">
                      <div
                        class:partial={missing > 0}
                        style={`width:${barWidth}%`}
                      ></div>
                    </div>
                  {/if}
                </div>
              </div>
            </article>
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
    onsaved={(id) => {
      formOpen = false;
      void goto(`/activities/${id}`);
    }}
  />
{/if}

<Toast
  message={launchToastActivity
    ? `Last opened: ${launchToastActivity.name} · ${formatDate(launchToastActivity.date)}`
    : ""}
  actionLabel="Open"
  duration={10000}
  bottomOffset={inbox.importToast || inbox.importing ? "5.2rem" : undefined}
  onaction={openLastActivity}
  ondismiss={dismissLaunchToast}
/>

<style>
  .subtitle {
    margin: 0;
  }

  .updating {
    color: var(--accent-dark);
    font-weight: 600;
  }

  .actions {
    display: flex;
    align-items: flex-end;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .error-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 1rem;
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
    max-width: 280px;
    min-height: 38px;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 38px;
    padding: 0.42rem 0.8rem;
    border: 1px solid var(--border-control);
    border-radius: 10px;
    background: var(--surface);
    color: var(--ink);
    font-size: 0.85rem;
    font-weight: 600;
    cursor: pointer;
    white-space: nowrap;
    transition:
      background var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .chip:hover {
    background: var(--surface-2);
    border-color: var(--ink);
  }

  .chip.active {
    background: var(--warn-soft);
    border-color: var(--warn);
    color: color-mix(in srgb, var(--warn) 84%, var(--ink));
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
    min-height: 38px;
    padding: 0.42rem 2rem 0.42rem 0.65rem;
    font-size: 0.85rem;
  }

  .filtered-empty p {
    margin: 0 0 0.85rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(250px, 1fr));
    gap: 1rem;
  }

  .activity-card {
    position: relative;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    transition:
      transform var(--motion) var(--ease),
      box-shadow var(--motion) var(--ease),
      border-color var(--motion) var(--ease);
  }

  .activity-card:hover {
    transform: translateY(-1px);
    border-color: var(--line-hover);
    box-shadow:
      0 2px 4px rgba(34, 38, 31, 0.06),
      0 14px 28px rgba(34, 38, 31, 0.09);
  }

  .activity-card:active {
    transform: translateY(0);
  }

  .activity-card:has(.card-link:focus-visible) {
    border-color: var(--accent);
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .cover {
    height: 96px;
    background: linear-gradient(135deg, var(--accent-soft), #f3efe4);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    flex: none;
  }

  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .glyph {
    color: var(--accent);
    opacity: 0.55;
  }

  .body {
    flex: 1;
    padding: 0.85rem 1rem 1rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-width: 0;
  }

  .card-title {
    margin: 0;
    font-size: 1rem;
    line-height: 1.3;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .card-link {
    text-decoration: none;
    color: inherit;
  }

  .card-link::after {
    content: "";
    position: absolute;
    inset: 0;
  }

  .card-link:focus-visible {
    outline: 2px solid transparent;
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

  .missing-names {
    margin: 0.2rem 0 0;
    font-size: 0.78rem;
    font-weight: 600;
    color: color-mix(in srgb, var(--warn) 84%, var(--ink));
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .coverage-footer {
    position: relative;
    z-index: 1;
    pointer-events: none;
    margin-top: auto;
    padding-top: 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .badge-interactive {
    pointer-events: auto;
  }

  .coverage-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .coverage {
    margin: 0;
    font-size: 0.8rem;
    color: var(--muted);
  }

  .coverage strong {
    color: var(--ink);
  }

  .coverage-bar {
    height: 6px;
    border-radius: 999px;
    background: #ddd6c5;
    border: 1px solid rgba(34, 38, 31, 0.14);
    overflow: hidden;
  }

  .coverage-bar > div {
    height: 100%;
    border-radius: 999px;
    background: var(--accent);
    transition: width 200ms var(--ease);
  }

  .coverage-bar > div.partial {
    background: var(--warn);
  }
</style>
