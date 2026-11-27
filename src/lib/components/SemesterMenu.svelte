<script lang="ts">
  import Modal from "./Modal.svelte";
  import Tooltip from "./Tooltip.svelte";
  import { api, errorMessage, type Semester } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";

  let open = $state(false);
  let formOpen = $state(false);
  let editing = $state<Semester | null>(null);
  let name = $state("");
  let startDate = $state("");
  let endDate = $state("");
  let saving = $state(false);
  let deleting = $state(false);
  let error = $state("");
  let menu = $state<HTMLElement | null>(null);
  let trigger = $state<HTMLButtonElement | null>(null);

  let migrationName = $state(defaultSemesterName());

  const migrationOpen = $derived(semesters.orphanCount > 0);

  function defaultSemesterName(): string {
    const today = new Date();
    const month = today.getMonth();
    const season = month <= 4 ? "Spring" : month <= 6 ? "Summer" : "Fall";
    return `${season} ${today.getFullYear()}`;
  }

  function toggle() {
    open = !open;
  }

  async function choose(id: number | null) {
    open = false;
    await semesters.select(id);
  }

  function openNew() {
    open = false;
    editing = null;
    name = "";
    startDate = "";
    endDate = "";
    error = "";
    formOpen = true;
  }

  function openEdit(semester: Semester) {
    open = false;
    editing = semester;
    name = semester.name;
    startDate = semester.startDate ?? "";
    endDate = semester.endDate ?? "";
    error = "";
    formOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) {
      error = "Give the semester a name.";
      return;
    }
    saving = true;
    error = "";
    try {
      if (editing) {
        await api.updateSemester(
          editing.id,
          name.trim(),
          startDate || null,
          endDate || null,
        );
        await semesters.refresh();
        formOpen = false;
      } else {
        const created = await api.createSemester(
          name.trim(),
          startDate || null,
          endDate || null,
        );
        await semesters.refresh();
        await semesters.select(created.id);
        formOpen = false;
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  async function remove() {
    if (!editing) return;
    deleting = true;
    error = "";
    try {
      await api.deleteSemester(editing.id);
      await semesters.refresh();
      formOpen = false;
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      deleting = false;
    }
  }

  async function assignExisting(event: SubmitEvent) {
    event.preventDefault();
    if (!migrationName.trim()) return;
    saving = true;
    error = "";
    try {
      await semesters.assignOrphans(migrationName.trim());
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  function outside(event: MouseEvent) {
    if (!open || !menu) return;
    if (!menu.contains(event.target as Node)) open = false;
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || !open) return;
    const hadFocus = menu?.contains(document.activeElement) ?? false;
    open = false;
    if (hadFocus) trigger?.focus();
  }
</script>

<svelte:window onclick={outside} {onkeydown} />

<div class="picker" bind:this={menu}>
  <Tooltip
    text={semesters.selectedId === null
      ? "All semesters is for browsing Activities. Choose one Semester to use Reports."
      : "The selected Semester scopes both Activities and Reports."}
  >
    <button
      bind:this={trigger}
      type="button"
      class="trigger"
      aria-haspopup="listbox"
      aria-expanded={open}
      onclick={toggle}
    >
      <span>{semesters.label}</span>
      <span class="chevron" aria-hidden="true">▾</span>
    </button>
  </Tooltip>

  {#if open}
    <div class="menu" role="listbox">
      <button
        type="button"
        class:selected={semesters.selectedId === null}
        onclick={() => choose(null)}
      >
        All semesters
      </button>
      {#each semesters.semesters as semester (semester.id)}
        <div class="item">
          <button
            type="button"
            class:selected={semesters.selectedId === semester.id}
            onclick={() => choose(semester.id)}
          >
            <span>{semester.name}</span>
            <small>
              {semester.activityCount}
              {semester.activityCount === 1 ? "activity" : "activities"}
            </small>
          </button>
          <button
            type="button"
            class="edit"
            aria-label={`Edit ${semester.name}`}
            onclick={(event) => {
              event.stopPropagation();
              openEdit(semester);
            }}
          >
            ✎
          </button>
        </div>
      {/each}
      <div class="divider"></div>
      <button type="button" class="new" onclick={openNew}>New semester…</button>
    </div>
  {/if}
</div>

{#if formOpen}
  <Modal
    title={editing ? "Edit semester" : "New semester"}
    onclose={() => (formOpen = false)}
  >
    <form onsubmit={save}>
      <label class="field">
        <span>Name</span>
        <input bind:value={name} placeholder="Spring 2026" />
      </label>

      <div class="dates">
        <label class="field">
          <span>Starts (optional)</span>
          <input type="date" bind:value={startDate} />
        </label>
        <label class="field">
          <span>Ends (optional)</span>
          <input type="date" bind:value={endDate} />
        </label>
      </div>

      {#if error}
        <p class="banner-error">{error}</p>
      {/if}

      <div class="actions">
        {#if editing}
          <button
            type="button"
            class="btn danger"
            onclick={remove}
            disabled={deleting}
          >
            {deleting ? "Deleting…" : "Delete"}
          </button>
        {/if}
        <span class="spacer"></span>
        <button type="button" class="btn" onclick={() => (formOpen = false)}>
          Cancel
        </button>
        <button type="submit" class="btn primary" disabled={saving}>
          {saving ? "Saving…" : "Save"}
        </button>
      </div>
    </form>
  </Modal>
{/if}

{#if migrationOpen}
  <Modal title="Name this semester" dismissible={false} onclose={() => {}}>
    <form onsubmit={assignExisting}>
      <p class="intro">
        Your existing activities need a semester before Reports can use them.
        You can rename it later.
      </p>
      <label class="field">
        <span>Semester</span>
        <input bind:value={migrationName} />
      </label>

      {#if error}
        <p class="banner-error">{error}</p>
      {/if}

      <div class="actions">
        <button type="submit" class="btn primary" disabled={saving}>
          {saving ? "Saving…" : "Continue"}
        </button>
      </div>
    </form>
  </Modal>
{/if}

<style>
  .picker {
    position: relative;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    background: transparent;
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 0.3rem 0.7rem;
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
  }

  .trigger:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.05);
  }

  .chevron {
    font-size: 0.7rem;
  }

  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 0.4rem);
    min-width: 230px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 18px 40px rgba(28, 31, 26, 0.16);
    padding: 0.35rem;
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    z-index: 20;
  }

  .menu button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    width: 100%;
    text-align: left;
    background: transparent;
    border: none;
    border-radius: 8px;
    padding: 0.42rem 0.55rem;
    font-size: 0.86rem;
    cursor: pointer;
  }

  .menu button:hover {
    background: rgba(34, 38, 31, 0.06);
  }

  .menu button.selected {
    color: var(--accent-dark);
    font-weight: 700;
  }

  .item {
    display: flex;
    align-items: center;
    gap: 0.1rem;
  }

  .item > button:first-child {
    flex: 1;
  }

  .edit {
    width: auto !important;
    color: var(--muted);
    font-size: 0.8rem;
  }

  .menu small {
    color: var(--muted);
    font-weight: 500;
    font-size: 0.72rem;
  }

  .divider {
    height: 1px;
    background: var(--line);
    margin: 0.25rem 0.35rem;
  }

  .new {
    color: var(--accent-dark);
    font-weight: 600;
  }

  .dates {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 0.75rem;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 1.1rem;
  }

  .spacer {
    flex: 1;
  }

  .intro {
    margin: 0 0 1rem;
    color: var(--muted);
    font-size: 0.9rem;
  }
</style>
