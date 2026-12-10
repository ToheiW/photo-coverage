<script lang="ts">
  import { tick } from "svelte";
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
  let confirmingDelete = $state(false);
  let formError = $state("");
  let migrationError = $state("");
  let menu = $state<HTMLElement | null>(null);
  let popover = $state<HTMLElement | null>(null);
  let trigger = $state<HTMLButtonElement | null>(null);

  let migrationName = $state(defaultSemesterName());

  const migrationOpen = $derived(semesters.orphanCount > 0);
  const formBusy = $derived(saving || deleting);

  function defaultSemesterName(): string {
    const today = new Date();
    const month = today.getMonth();
    const season = month <= 4 ? "Spring" : month <= 6 ? "Summer" : "Fall";
    return `${season} ${today.getFullYear()}`;
  }

  function optionButtons(): HTMLButtonElement[] {
    if (!popover) return [];
    return Array.from(
      popover.querySelectorAll<HTMLButtonElement>("[data-semester-option]"),
    );
  }

  async function toggle() {
    open = !open;
    if (open) {
      await tick();
      const options = optionButtons();
      const selected = options.find(
        (btn) => btn.getAttribute("aria-current") === "true",
      );
      (selected ?? options[0] ?? popover)?.focus();
    }
  }

  async function choose(id: number | null) {
    open = false;
    await semesters.select(id);
    trigger?.focus();
  }

  function openNew() {
    open = false;
    editing = null;
    name = "";
    startDate = "";
    endDate = "";
    formError = "";
    confirmingDelete = false;
    formOpen = true;
  }

  function openEdit(semester: Semester) {
    open = false;
    editing = semester;
    name = semester.name;
    startDate = semester.startDate ?? "";
    endDate = semester.endDate ?? "";
    formError = "";
    confirmingDelete = false;
    formOpen = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) {
      formError = "Give the semester a name.";
      return;
    }
    if (startDate && endDate && endDate < startDate) {
      formError = "End date must be on or after the start date.";
      return;
    }
    saving = true;
    formError = "";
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
      formError = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  async function remove() {
    if (!editing || editing.activityCount > 0) return;
    deleting = true;
    formError = "";
    try {
      await api.deleteSemester(editing.id);
      await semesters.refresh();
      confirmingDelete = false;
      formOpen = false;
    } catch (cause) {
      formError = errorMessage(cause);
    } finally {
      deleting = false;
    }
  }

  async function assignExisting(event: SubmitEvent) {
    event.preventDefault();
    if (!migrationName.trim()) {
      migrationError = "Give this semester a name.";
      return;
    }
    saving = true;
    migrationError = "";
    try {
      await semesters.assignOrphans(migrationName.trim());
    } catch (cause) {
      migrationError = errorMessage(cause);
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

  function onPopoverKeyDown(event: KeyboardEvent) {
    if (
      event.key !== "ArrowDown" &&
      event.key !== "ArrowUp" &&
      event.key !== "Home" &&
      event.key !== "End"
    ) {
      return;
    }
    const options = optionButtons();
    if (options.length === 0) return;
    event.preventDefault();
    const active = document.activeElement as HTMLElement | null;
    const currentIndex = options.findIndex(
      (btn) =>
        btn === active ||
        (btn.parentElement?.classList.contains("item") === true &&
          btn.parentElement.contains(active)),
    );
    if (event.key === "Home") {
      options[0].focus();
    } else if (event.key === "End") {
      options[options.length - 1].focus();
    } else if (event.key === "ArrowDown") {
      const next = currentIndex < 0 ? 0 : (currentIndex + 1) % options.length;
      options[next].focus();
    } else {
      const prev =
        currentIndex <= 0 ? options.length - 1 : currentIndex - 1;
      options[prev].focus();
    }
  }
</script>

<svelte:window onclick={outside} {onkeydown} />

<div class="picker" bind:this={menu}>
  <Tooltip
    disabled={open}
    text={semesters.selectedId === null
      ? "All semesters is for browsing Activities. Choose one Semester to use Reports."
      : "The selected Semester scopes Activities and Reports."}
  >
    <button
      bind:this={trigger}
      type="button"
      class="trigger"
      aria-haspopup="dialog"
      aria-expanded={open}
      aria-label={`Semester: ${semesters.label}`}
      onclick={toggle}
    >
      <span class="trigger-label">{semesters.label}</span>
      <span class="chevron" aria-hidden="true">▾</span>
    </button>
  </Tooltip>

  {#if open}
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <div
      class="menu"
      role="dialog"
      aria-label="Choose semester"
      tabindex="-1"
      bind:this={popover}
      onkeydown={onPopoverKeyDown}
    >
      <button
        type="button"
        data-semester-option
        class:selected={semesters.selectedId === null}
        aria-current={semesters.selectedId === null ? "true" : undefined}
        onclick={() => choose(null)}
      >
        All semesters
      </button>
      {#each semesters.semesters as semester (semester.id)}
        <div class="item">
          <button
            type="button"
            data-semester-option
            class:selected={semesters.selectedId === semester.id}
            aria-current={semesters.selectedId === semester.id
              ? "true"
              : undefined}
            onclick={() => choose(semester.id)}
          >
            <span class="item-name">{semester.name}</span>
            <small class="tabular-nums">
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
    dismissible={!formBusy}
    onclose={() => (formOpen = false)}
  >
    <form onsubmit={save} novalidate>
      <label class="field">
        <span>Name</span>
        <input
          bind:value={name}
          placeholder="Spring 2026"
          disabled={formBusy}
          oninput={() => {
            if (formError) formError = "";
          }}
        />
      </label>

      <div class="dates">
        <label class="field">
          <span>Starts (optional)</span>
          <input type="date" bind:value={startDate} disabled={formBusy} />
        </label>
        <label class="field">
          <span>Ends (optional)</span>
          <input
            type="date"
            bind:value={endDate}
            min={startDate || undefined}
            disabled={formBusy}
          />
        </label>
      </div>

      {#if formError}
        <p class="banner-error" role="alert">{formError}</p>
      {/if}

      {#if editing && confirmingDelete}
        <div class="delete-confirm" role="alert">
          <span>Delete {editing.name}?</span>
          <div class="confirm-buttons">
            <button
              type="button"
              class="btn small"
              disabled={formBusy}
              onclick={() => (confirmingDelete = false)}
            >
              Keep
            </button>
            <button
              type="button"
              class="btn small danger-solid"
              disabled={formBusy}
              onclick={remove}
            >
              {deleting ? "Deleting…" : "Confirm delete"}
            </button>
          </div>
        </div>
      {/if}

      {#if editing && editing.activityCount > 0}
        <p class="muted delete-hint">
          Move or delete its {editing.activityCount}
          {editing.activityCount === 1 ? "activity" : "activities"} before
          deleting this semester.
        </p>
      {/if}

      <div class="actions">
        {#if editing && !confirmingDelete}
          <button
            type="button"
            class="btn danger"
            onclick={() => (confirmingDelete = true)}
            disabled={formBusy || editing.activityCount > 0}
          >
            Delete
          </button>
        {/if}
        <span class="spacer"></span>
        <button
          type="button"
          class="btn"
          disabled={formBusy}
          onclick={() => (formOpen = false)}
        >
          Cancel
        </button>
        <button type="submit" class="btn primary" disabled={formBusy}>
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
        <input
          bind:value={migrationName}
          disabled={saving}
          oninput={() => {
            if (migrationError) migrationError = "";
          }}
        />
      </label>

      {#if migrationError}
        <p class="banner-error" role="alert">{migrationError}</p>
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
    background: var(--surface);
    border: 1px solid var(--border-control);
    border-radius: 999px;
    padding: 0.3rem 0.7rem;
    font-size: 0.84rem;
    font-weight: 600;
    color: var(--muted);
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease);
  }

  .trigger:hover {
    color: var(--ink);
    background: var(--surface-2);
    border-color: var(--ink);
  }

  .trigger-label {
    max-width: 11rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    font-size: 0.7rem;
    flex: none;
  }

  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 0.4rem);
    min-width: 240px;
    max-width: 300px;
    max-height: min(360px, 60vh);
    overflow-y: auto;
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

  .menu:focus {
    outline: none;
  }

  .menu button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    text-align: left;
    background: transparent;
    border: none;
    border-radius: 8px;
    padding: 0.42rem 0.55rem;
    font-size: 0.86rem;
    cursor: pointer;
  }

  .menu > button,
  .item > button:first-child {
    width: 100%;
    flex: 1;
    min-width: 0;
  }

  .item-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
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

  .edit {
    flex: none;
    color: var(--muted);
    font-size: 0.8rem;
  }

  .menu small {
    flex: none;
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

  .delete-confirm {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    padding: 0.65rem 0.8rem;
    margin-top: 0.75rem;
    border-radius: 10px;
    border: 1px solid var(--danger-line);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 0.86rem;
    font-weight: 600;
  }

  .confirm-buttons {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }

  .delete-hint {
    margin: 0.5rem 0 0;
    font-size: 0.8rem;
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
