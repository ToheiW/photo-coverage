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

  let rosterIds = $derived(new Set(roster.map((entry) => entry.studentId)));

  let candidates = $derived(
    students.filter((student) => student.active || rosterIds.has(student.id)),
  );

  onMount(async () => {
    try {
      students = await api.listStudents();
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  });

  function toggle(studentId: number) {
    selected = selected.includes(studentId)
      ? selected.filter((id) => id !== studentId)
      : [...selected, studentId];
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
    <p class="muted">Loading students…</p>
  {:else if candidates.length === 0}
    <div class="empty">
      No students yet. Add students first, then come back to build the roster.
    </div>
  {:else}
    <div class="list">
      {#each candidates as student (student.id)}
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
