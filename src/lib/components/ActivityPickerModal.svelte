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
  let error = $state("");
  let creatingActivity = $state(false);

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

  async function pick(activity: PickedActivity) {
    if (submitting) return;
    submitting = true;
    error = "";
    try {
      await onselect(activity);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      submitting = false;
    }
  }

  function handleCreated(id: number, name?: string) {
    creatingActivity = false;
    void pick({ id, name: name?.trim() || "New activity" });
  }
</script>

<Modal {title} {onclose} width={540}>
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
        placeholder="Search activities…"
        autofocus
        bind:value={query}
      />

      <div class="filter-row">
        {#if effectiveSemesterId !== null}
          <label class="toggle">
            <input type="checkbox" bind:checked={showAllSemesters} />
            <span>
              Show all semesters
              {#if !showAllSemesters && effectiveSemesterName}
                <small class="muted">({effectiveSemesterName})</small>
              {/if}
            </span>
          </label>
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
      <p class="banner-error">{error}</p>
    {/if}

    <div class="results" role="region" aria-label="Matching activities">
      {#if loading}
        <p class="muted state-msg">Loading activities…</p>
      {:else if filteredActivities.length === 0}
        <p class="muted state-msg">
          {#if query.trim()}
            No activities match “{query.trim()}”.
          {:else if !showAllSemesters && effectiveSemesterName}
            No activities in {effectiveSemesterName} yet.
          {:else}
            No activities yet.
          {/if}
        </p>
      {:else}
        <ul class="activity-list">
          {#each filteredActivities as activity (activity.id)}
            <li>
              <button
                type="button"
                class="activity-row"
                disabled={submitting}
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
                <span class="row-coverage muted">
                  {activity.photographedCount} of {activity.rosterCount}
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
    onsaved={handleCreated}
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
    border: 1px solid var(--line);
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

  .toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.85rem;
    cursor: pointer;
    user-select: none;
  }

  .scope-note {
    font-size: 0.85rem;
  }

  .new-btn {
    padding: 0.35rem 0.75rem;
    font-size: 0.84rem;
  }

  .results {
    max-height: 300px;
    overflow-y: auto;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--surface-2);
  }

  .state-msg {
    margin: 0;
    padding: 1.5rem 1rem;
    text-align: center;
    font-size: 0.88rem;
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
  }

  .activity-row:hover:not(:disabled) {
    border-color: var(--accent);
    background: var(--accent-soft);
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

  .footer {
    display: flex;
    justify-content: flex-end;
    margin-top: 0.25rem;
  }
</style>
