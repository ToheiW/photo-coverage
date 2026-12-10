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
  let clearedBackup = $state<number[] | null>(null);
  let loading = $state(true);
  let saving = $state(false);
  let error = $state("");
  let search = $state("");

  let rosterById = $derived(
    new Map(roster.map((entry) => [entry.studentId, entry])),
  );

  let candidates = $derived(
    students.filter((student) => student.active || rosterById.has(student.id)),
  );

  let filteredCandidates = $derived.by(() => {
    const query = search.trim().toLowerCase();
    if (!query) return candidates;
    return candidates.filter((student) =>
      student.name.toLowerCase().includes(query),
    );
  });

  let removedWithCounts = $derived.by(() => {
    const selectedSet = new Set(selected);
    return roster.filter(
      (entry) => entry.photoCount > 0 && !selectedSet.has(entry.studentId),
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
    clearedBackup = null;
    selected = selected.includes(studentId)
      ? selected.filter((id) => id !== studentId)
      : [...selected, studentId];
  }

  function selectAllActive() {
    clearedBackup = null;
    const next = new Set(selected);
    for (const student of candidates) {
      if (student.active) next.add(student.id);
    }
    selected = [...next];
  }

  function clearSelection() {
    if (selected.length === 0) return;
    clearedBackup = [...selected];
    selected = [];
  }

  function undoClear() {
    if (!clearedBackup) return;
    selected = clearedBackup;
    clearedBackup = null;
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

<Modal title="Edit roster" {onclose} width={560} dismissible={!saving}>
  <p class="muted intro">
    Everyone here was at this activity. Removing a row also removes the photo
    count recorded for it.
  </p>

  {#if loading}
    <p class="muted" role="status">Loading…</p>
  {:else if candidates.length === 0}
    <div class="empty">
      <p>No students yet. Add students first, then come back to build the roster.</p>
      <a class="btn" href="/students" onclick={onclose}>Go to Students</a>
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
        {#if clearedBackup}
          <button
            type="button"
            class="btn small"
            onclick={undoClear}
          >
            Undo clear
          </button>
        {/if}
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
          {@const existingCount = rosterById.get(student.id)?.photoCount ?? 0}
          <label class="item" class:checked={selected.includes(student.id)}>
            <input
              type="checkbox"
              checked={selected.includes(student.id)}
              onchange={() => toggle(student.id)}
            />
            <Avatar
              name={student.name}
              picturePath={student.picturePath}
              size={32}
              decorative
            />
            <span class="name">{student.name}</span>
            {#if existingCount > 0}
              <span class="count-badge tabular-nums">
                {existingCount} {existingCount === 1 ? "photo" : "photos"}
              </span>
            {/if}
            {#if !student.active}
              <span class="tag">Inactive</span>
            {/if}
          </label>
        {/each}
      </div>
    {/if}
  {/if}

  {#if removedWithCounts.length > 0}
    <p class="removal-warning" role="status">
      Saving will remove recorded photo counts for
      {removedWithCounts
        .map(
          (entry) =>
            `${entry.name} (${entry.photoCount} ${entry.photoCount === 1 ? "photo" : "photos"})`,
        )
        .join(", ")}.
    </p>
  {/if}

  {#if error}
    <div class="banner-error alert-row" role="alert">
      <span>{error}</span>
      <button
        type="button"
        class="alert-dismiss"
        aria-label="Dismiss error"
        onclick={() => (error = "")}
      >
        ✕
      </button>
    </div>
  {/if}

  <div class="actions">
    <span class="muted tabular-nums">{selected.length} selected</span>
    <div class="row">
      <button type="button" class="btn" onclick={onclose} disabled={saving}>
        Cancel
      </button>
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

  .empty p {
    margin: 0 0 0.85rem;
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

  .count-badge {
    font-size: 0.74rem;
    font-weight: 600;
    color: var(--accent-dark);
    background: rgba(47, 111, 94, 0.12);
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
    flex: none;
  }

  .tag {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.1rem 0.42rem;
    border-radius: 999px;
  }

  .removal-warning {
    margin: 0.75rem 0 0;
    padding: 0.55rem 0.75rem;
    border-radius: 9px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 0.82rem;
    font-weight: 500;
  }

  .alert-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0.75rem 0 0;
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

  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-top: 1rem;
    gap: 0.75rem;
  }
</style>
