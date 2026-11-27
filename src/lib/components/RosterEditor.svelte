<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import Avatar from "./Avatar.svelte";
  import { api, errorMessage, type RosterEntry, type Student } from "$lib/api";

  let {
    activityId,
    roster,
    onclose,
    onsaved,
  }: {
    activityId: number;
    roster: RosterEntry[];
    onclose: () => void;
    onsaved: () => void;
  } = $props();

  let students = $state<Student[]>([]);
  let selected = $state<number[]>(
    untrack(() => roster.map((entry) => entry.studentId)),
  );
  let loading = $state(true);
  let saving = $state(false);
  let error = $state("");
  let search = $state("");

  let rosterIds = $derived(new Set(roster.map((entry) => entry.studentId)));

  let candidates = $derived(
    students.filter((student) => student.active || rosterIds.has(student.id)),
  );

  let filteredCandidates = $derived.by(() => {
    const query = search.trim().toLowerCase();
    if (!query) return candidates;
    return candidates.filter((student) =>
      student.name.toLowerCase().includes(query),
    );
  });

  onMount(async () => {
    try {
      students = await api.listStudents();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  });

  let hasActiveCandidates = $derived(
    candidates.some((student) => student.active),
  );

  function toggle(studentId: number) {
    selected = selected.includes(studentId)
      ? selected.filter((id) => id !== studentId)
      : [...selected, studentId];
  }

  function selectAllActive() {
    const next = new Set(selected);
    for (const student of candidates) {
      if (student.active) next.add(student.id);
    }
    selected = [...next];
  }

  function clearSelection() {
    selected = [];
  }

  async function save() {
    saving = true;
    error = "";
    try {
      await api.setRoster(activityId, selected);
      onsaved();
    } catch (cause) {
      error = errorMessage(cause);
      saving = false;
    }
  }
</script>

<Modal title="Edit roster" {onclose} width={560}>
  <p class="muted intro">
    Everyone here was at this activity. Removing a row also removes the photo
    count recorded for it.
  </p>

  {#if loading}
    <p class="muted">Loading…</p>
  {:else if candidates.length === 0}
    <div class="empty">
      No students yet. Add students first, then come back to build the roster.
    </div>
  {:else}
    <div class="toolbar">
      <input
        type="search"
        bind:value={search}
        placeholder="Search students…"
        aria-label="Search students"
      />
      <div class="toolbar-actions">
        <button
          type="button"
          class="btn small"
          onclick={selectAllActive}
          disabled={!hasActiveCandidates}
        >
          Select all active
        </button>
        <button
          type="button"
          class="btn small ghost"
          onclick={clearSelection}
          disabled={selected.length === 0}
        >
          Clear
        </button>
      </div>
    </div>

    {#if filteredCandidates.length === 0}
      <div class="empty no-matches">
        No students match “{search.trim()}”.
      </div>
    {:else}
      <div class="list">
        {#each filteredCandidates as student (student.id)}
          <label class="item" class:checked={selected.includes(student.id)}>
            <input
              type="checkbox"
              checked={selected.includes(student.id)}
              onchange={() => toggle(student.id)}
            />
            <Avatar name={student.name} picturePath={student.picturePath} size={32} />
            <span class="name">{student.name}</span>
            {#if !student.active}
              <span class="tag">Inactive</span>
            {/if}
          </label>
        {/each}
      </div>
    {/if}
  {/if}

  {#if error}
    <p class="banner-error">{error}</p>
  {/if}

  <div class="actions">
    <span class="muted">{selected.length} selected</span>
    <div class="row">
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button
        type="button"
        class="btn primary"
        onclick={save}
        disabled={saving || loading}
      >
        {saving ? "Saving…" : "Save roster"}
      </button>
    </div>
  </div>
</Modal>

<style>
  .intro {
    margin: 0 0 0.9rem;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-bottom: 0.65rem;
  }

  .toolbar input {
    flex: 1;
    min-width: 10rem;
  }

  .toolbar-actions {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .no-matches {
    padding: 1.25rem 1rem;
  }

  .list {
    max-height: 46vh;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: 12px;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.5rem 0.75rem;
    border-bottom: 1px solid var(--line);
    cursor: pointer;
    font-size: 0.92rem;
  }

  .item:last-child {
    border-bottom: none;
  }

  .item:hover {
    background: var(--surface-2);
  }

  .item.checked {
    background: var(--accent-soft);
  }

  .item input {
    width: auto;
    accent-color: var(--accent);
  }

  .name {
    flex: 1;
  }

  .tag {
    font-size: 0.68rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.1rem 0.4rem;
    border-radius: 999px;
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 1rem;
    gap: 0.75rem;
  }

  .banner-error {
    margin: 0.75rem 0 0;
  }
</style>
