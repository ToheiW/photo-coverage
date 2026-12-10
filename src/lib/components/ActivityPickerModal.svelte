<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import ActivityForm from "./ActivityForm.svelte";
  import { api, errorMessage, type ActivitySummary } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";

  export interface PickedActivity {
    id: number;
    name: string;
  }

  let {
    title = "Assign to activity",
    subtitle = "",
    excludeActivityId = null,
    defaultSemesterId = undefined,
    onselect,
    onclose,
  }: {
    title?: string;
    subtitle?: string;
    excludeActivityId?: number | null;
    defaultSemesterId?: number | null;
    onselect: (activity: PickedActivity) => void | Promise<void>;
    onclose: () => void;
  } = $props();

  let effectiveSemesterId = $derived(
    defaultSemesterId !== undefined ? defaultSemesterId : semesters.selectedId,
  );
  let effectiveSemesterName = $derived(
    semesters.semesters.find((s) => s.id === effectiveSemesterId)?.name ?? null,
  );

  let showAllSemesters = $state(
    untrack(() => (defaultSemesterId ?? semesters.selectedId) === null),
  );
  let query = $state("");
  let activities = $state<ActivitySummary[]>([]);
  let loading = $state(true);
  let submitting = $state(false);
  let submittingId = $state<number | null>(null);
  let error = $state("");
  let creatingActivity = $state(false);
  let activeIndex = $state(0);

  let loadGeneration = 0;

  async function loadActivities(semesterId: number | null) {
    const gen = ++loadGeneration;
    loading = true;
    error = "";
    try {
      const list = await api.listActivities(semesterId);
      if (gen !== loadGeneration) return;
      activities = list;
    } catch (cause) {
      if (gen !== loadGeneration) return;
      error = errorMessage(cause);
    } finally {
      if (gen === loadGeneration) loading = false;
    }
  }

  $effect(() => {
    const targetSemester = showAllSemesters ? null : effectiveSemesterId;
    void loadActivities(targetSemester);
  });

  let filteredActivities = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    return activities.filter((activity) => {
      if (excludeActivityId !== null && activity.id === excludeActivityId) {
        return false;
      }
      if (!needle) return true;
      return (
        activity.name.toLowerCase().includes(needle) ||
        (activity.semesterName?.toLowerCase().includes(needle) ?? false) ||
        (activity.categoryName?.toLowerCase().includes(needle) ?? false) ||
        activity.date.toLowerCase().includes(needle)
      );
    });
  });

  $effect(() => {
    const len = filteredActivities.length;
    if (len === 0) {
      activeIndex = 0;
    } else if (activeIndex >= len) {
      activeIndex = len - 1;
    }
  });

  $effect(() => {
    // Reset highlighted row to top when search or scope changes.
    void query;
    void showAllSemesters;
    activeIndex = 0;
  });

  function scrollActiveIntoView(idx: number) {
    const item = filteredActivities[idx];
    if (!item || typeof document === "undefined") return;
    document
      .getElementById(`picker-activity-${item.id}`)
      ?.scrollIntoView?.({ block: "nearest" });
  }

  function handleSearchKeydown(event: KeyboardEvent) {
    if (submitting || filteredActivities.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      activeIndex = (activeIndex + 1) % filteredActivities.length;
      scrollActiveIntoView(activeIndex);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      activeIndex =
        (activeIndex - 1 + filteredActivities.length) %
        filteredActivities.length;
      scrollActiveIntoView(activeIndex);
    } else if (event.key === "Home") {
      event.preventDefault();
      activeIndex = 0;
      scrollActiveIntoView(activeIndex);
    } else if (event.key === "End") {
      event.preventDefault();
      activeIndex = filteredActivities.length - 1;
      scrollActiveIntoView(activeIndex);
    } else if (event.key === "Enter") {
      const target = filteredActivities[activeIndex];
      if (!target) return;
      event.preventDefault();
      void pick({ id: target.id, name: target.name });
    }
  }

  async function pick(activity: PickedActivity): Promise<boolean> {
    if (submitting) return false;
    submitting = true;
    submittingId = activity.id;
    error = "";
    try {
      await onselect(activity);
      return true;
    } catch (cause) {
      error = errorMessage(cause);
      return false;
    } finally {
      submitting = false;
      submittingId = null;
    }
  }

  async function handleCreated(id: number, name?: string) {
    creatingActivity = false;
    const ok = await pick({ id, name: name?.trim() || "New activity" });
    if (!ok) {
      const targetSemester = showAllSemesters ? null : effectiveSemesterId;
      void loadActivities(targetSemester);
    }
  }
  function handleClose() {
    if (submitting) return;
    onclose();
  }
</script>

<Modal {title} onclose={handleClose} dismissible={!submitting} width={540}>
  <div class="picker">
    {#if subtitle}
      <p class="subtitle muted">{subtitle}</p>
    {/if}

    <div class="controls">
      <!-- svelte-ignore a11y_autofocus -->
      <input
        type="search"
        class="search-input"
        aria-label="Search activities"
        placeholder="Search activities… (↑/↓ to choose, Enter to assign)"
        autofocus
        disabled={submitting}
        bind:value={query}
        onkeydown={handleSearchKeydown}
      />

      <div class="filter-row">
        {#if effectiveSemesterId !== null}
          <div class="scope-toggle" role="group" aria-label="Semester scope">
            <button
              type="button"
              class="scope-btn"
              class:active={!showAllSemesters}
              aria-pressed={!showAllSemesters}
              disabled={submitting}
              onclick={() => (showAllSemesters = false)}
            >
              {effectiveSemesterName ?? "Current semester"}
            </button>
            <button
              type="button"
              class="scope-btn"
              class:active={showAllSemesters}
              aria-pressed={showAllSemesters}
              disabled={submitting}
              onclick={() => (showAllSemesters = true)}
            >
              All semesters
            </button>
          </div>
        {:else}
          <span class="muted scope-note">Showing all semesters</span>
        {/if}

        <button
          type="button"
          class="btn new-btn"
          disabled={submitting}
          onclick={() => (creatingActivity = true)}
        >
          + New activity…
        </button>
      </div>
    </div>

    {#if error}
      <div class="banner-error picker-error" role="alert">
        <span>{error}</span>
        <button
          type="button"
          class="error-dismiss"
          aria-label="Dismiss error"
          onclick={() => (error = "")}
        >
          ✕
        </button>
      </div>
    {/if}

    <div class="results" role="region" aria-label="Matching activities">
      {#if loading}
        <p class="muted state-msg">Loading activities…</p>
      {:else if filteredActivities.length === 0}
        <div class="state-empty">
          <p class="muted state-msg">
            {#if query.trim()}
              No activities match “{query.trim()}”.
            {:else if !showAllSemesters && effectiveSemesterName}
              No activities in {effectiveSemesterName} yet.
            {:else}
              No activities yet.
            {/if}
          </p>
          <div class="state-actions">
            {#if !showAllSemesters && effectiveSemesterId !== null}
              <button
                type="button"
                class="btn small"
                disabled={submitting}
                onclick={() => (showAllSemesters = true)}
              >
                Show all semesters
              </button>
            {/if}
            <button
              type="button"
              class="btn small primary"
              disabled={submitting}
              onclick={() => (creatingActivity = true)}
            >
              + New activity…
            </button>
          </div>
        </div>
      {:else}
        <ul class="activity-list">
          {#each filteredActivities as activity, idx (activity.id)}
            {@const hasGaps =
              activity.rosterCount > 0 &&
              activity.photographedCount < activity.rosterCount}
            {@const isSubmittingRow = submitting && submittingId === activity.id}
            <li>
              <button
                id={`picker-activity-${activity.id}`}
                type="button"
                class="activity-row"
                class:active={idx === activeIndex}
                aria-current={idx === activeIndex ? "true" : undefined}
                disabled={submitting}
                onmouseenter={() => (activeIndex = idx)}
                onclick={() =>
                  void pick({ id: activity.id, name: activity.name })}
              >
                <span class="row-main">
                  <strong class="row-name">{activity.name}</strong>
                  <span class="row-meta muted">
                    {activity.date}
                    {#if activity.categoryName}
                      · {activity.categoryName}
                    {/if}
                    {#if showAllSemesters && activity.semesterName}
                      · {activity.semesterName}
                    {/if}
                  </span>
                </span>
                <span
                  class="row-coverage tabular-nums"
                  class:has-gaps={hasGaps && !isSubmittingRow}
                  class:muted={!hasGaps && !isSubmittingRow}
                >
                  {#if isSubmittingRow}
                    Assigning…
                  {:else}
                    {activity.photographedCount} of {activity.rosterCount} photographed
                  {/if}
                </span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    <div class="footer">
      <button type="button" class="btn" disabled={submitting} onclick={onclose}>
        Cancel
      </button>
    </div>
  </div>
</Modal>

{#if creatingActivity}
  <ActivityForm
    defaultSemesterId={effectiveSemesterId}
    onclose={() => (creatingActivity = false)}
    onsaved={(id, name) => void handleCreated(id, name)}
  />
{/if}

<style>
  .picker {
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .subtitle {
    margin: 0;
    font-size: 0.88rem;
  }

  .controls {
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
  }

  .search-input {
    width: 100%;
    padding: 0.55rem 0.75rem;
    border-radius: 10px;
    border: 1px solid var(--border-control);
    background: var(--surface);
    color: var(--ink);
    font: inherit;
  }

  .filter-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
  }

  .scope-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.2rem;
    padding: 0.2rem;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--line);
  }

  .scope-btn {
    border: none;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.82rem;
    font-weight: 600;
    padding: 0.3rem 0.65rem;
    border-radius: 7px;
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .scope-btn:hover:not(:disabled) {
    color: var(--ink);
  }

  .scope-btn.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 2px rgba(28, 31, 26, 0.08);
  }

  .scope-btn:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .scope-note {
    font-size: 0.85rem;
  }

  .new-btn {
    padding: 0.35rem 0.75rem;
    font-size: 0.84rem;
  }

  .picker-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0;
  }

  .error-dismiss {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    min-height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 0.8rem;
    cursor: pointer;
    opacity: 0.8;
  }

  .error-dismiss:hover {
    opacity: 1;
    background: rgba(171, 67, 43, 0.12);
  }

  .results {
    max-height: 300px;
    overflow-y: auto;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface-2);
  }

  .state-empty {
    padding: 1.5rem 1rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.75rem;
  }

  .state-msg {
    margin: 0;
    padding: 1.5rem 1rem;
    text-align: center;
    font-size: 0.88rem;
  }

  .state-empty .state-msg {
    padding: 0;
  }

  .state-actions {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .activity-list {
    list-style: none;
    margin: 0;
    padding: 0.35rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }

  .activity-row {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.55rem 0.7rem;
    border: 1px solid transparent;
    border-radius: 9px;
    background: var(--surface);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    font: inherit;
    transition:
      background var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease);
  }

  .activity-row:hover:not(:disabled),
  .activity-row.active:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  .activity-row:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .row-main {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    min-width: 0;
  }

  .row-name {
    font-size: 0.9rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .row-meta {
    font-size: 0.78rem;
  }

  .row-coverage {
    flex: none;
    font-size: 0.78rem;
    white-space: nowrap;
  }

  .row-coverage.has-gaps {
    color: var(--warn);
    font-weight: 600;
  }

  .footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 0.25rem;
  }
</style>
