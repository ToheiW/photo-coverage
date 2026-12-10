<script lang="ts">
  import { tick, untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PictureField from "./PictureField.svelte";
  import { api, errorMessage, type Student } from "$lib/api";

  let {
    student = null,
    existingNames = [],
    allowAddAnother = false,
    onclose,
    onsaved,
  }: {
    student?: Student | null;
    existingNames?: string[];
    allowAddAnother?: boolean;
    onclose: () => void;
    onsaved: (student: Student, options?: { keepOpen?: boolean }) => void;
  } = $props();

  let name = $state(untrack(() => student?.name ?? ""));
  let picturePath = $state<string | null>(
    untrack(() => student?.picturePath ?? null),
  );
  let active = $state(untrack(() => student?.active ?? true));
  let saving = $state(false);
  let nameError = $state("");
  let submitError = $state("");
  let batchNotice = $state("");
  let addedNames = $state<string[]>([]);
  let discardConfirm = $state(false);

  let nameInput = $state<HTMLInputElement | null>(null);
  let keepEditingBtn = $state<HTMLButtonElement | null>(null);

  let isDirty = $derived.by(() => {
    if (student) {
      return (
        name.trim() !== student.name.trim() ||
        picturePath !== student.picturePath ||
        active !== student.active
      );
    }
    return name.trim() !== "" || picturePath !== null;
  });

  let duplicateMatch = $derived.by(() => {
    if (student) return null;
    const needle = name.trim().toLowerCase();
    if (!needle) return null;
    const known = [...existingNames, ...addedNames];
    return known.find((entry) => entry.trim().toLowerCase() === needle) ?? null;
  });

  let describedBy = $derived.by(() => {
    const ids: string[] = [];
    if (nameError) ids.push("student-name-error");
    if (duplicateMatch) ids.push("student-name-duplicate");
    return ids.length > 0 ? ids.join(" ") : undefined;
  });

  async function requestClose() {
    if (saving) return;
    if (isDirty && !discardConfirm) {
      discardConfirm = true;
      await tick();
      keepEditingBtn?.focus();
      return;
    }
    onclose();
  }

  async function submitStudent(keepOpen: boolean) {
    if (saving) return;
    const trimmed = name.trim();
    if (!trimmed) {
      nameError = "Give the student a name.";
      submitError = "";
      discardConfirm = false;
      nameInput?.focus();
      return;
    }

    saving = true;
    nameError = "";
    submitError = "";
    discardConfirm = false;
    try {
      if (student) {
        await api.updateStudent(student.id, trimmed, picturePath, active);
        onsaved({
          id: student.id,
          name: trimmed,
          picturePath,
          active,
        });
      } else {
        const created = await api.createStudent(trimmed, picturePath);
        if (keepOpen) {
          addedNames = [...addedNames, created.name];
          batchNotice = `Added ${created.name}.`;
          name = "";
          picturePath = null;
          onsaved(created, { keepOpen: true });
          await tick();
          nameInput?.focus();
        } else {
          onsaved(created, { keepOpen: false });
        }
      }
    } catch (cause) {
      submitError = errorMessage(cause);
    } finally {
      saving = false;
    }
  }

  function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    void submitStudent(false);
  }
</script>

<Modal
  title={student ? "Edit student" : "New student"}
  dismissible={!saving}
  onclose={requestClose}
>
  <form onsubmit={handleSubmit} novalidate>
    {#if batchNotice}
      <p class="banner-notice batch-notice" role="status">{batchNotice}</p>
    {/if}

    <div class="field">
      <label class="field-label" for="student-name">Name</label>
      <input
        id="student-name"
        bind:this={nameInput}
        bind:value={name}
        placeholder="Full name"
        required
        disabled={saving}
        aria-invalid={nameError ? "true" : undefined}
        aria-describedby={describedBy}
        oninput={() => {
          nameError = "";
          submitError = "";
          discardConfirm = false;
        }}
      />
      {#if nameError}
        <p id="student-name-error" class="field-error" role="alert">
          {nameError}
        </p>
      {/if}
      {#if duplicateMatch}
        <p id="student-name-duplicate" class="field-warn" role="status">
          A student named “{duplicateMatch}” already exists — you can still add
          this one, or include a last initial.
        </p>
      {/if}
    </div>

    <fieldset class="picture-fieldset">
      <legend>Picture</legend>
      <PictureField
        {picturePath}
        variant="avatar"
        label="student picture"
        disabled={saving}
        onchange={(path) => {
          picturePath = path;
          discardConfirm = false;
        }}
      />
    </fieldset>

    {#if student}
      <label class="toggle" class:disabled={saving}>
        <input
          type="checkbox"
          bind:checked={active}
          disabled={saving}
          onchange={() => (discardConfirm = false)}
        />
        <span>
          Active
          <small>
            Inactive students stay on past Rosters and in history, but are left
            off new Rosters and Reports.
          </small>
        </span>
      </label>
    {/if}

    {#if submitError}
      <p class="banner-error" role="alert">{submitError}</p>
    {/if}

    {#if discardConfirm}
      <div class="discard-bar" role="alert">
        <span>Discard unsaved changes?</span>
        <div class="discard-actions">
          <button
            type="button"
            class="btn small"
            bind:this={keepEditingBtn}
            onclick={() => (discardConfirm = false)}
          >
            Keep editing
          </button>
          <button
            type="button"
            class="btn small danger"
            onclick={onclose}
          >
            Discard changes
          </button>
        </div>
      </div>
    {/if}

    <div class="actions">
      <button
        type="button"
        class="btn"
        disabled={saving}
        onclick={requestClose}
      >
        Cancel
      </button>
      {#if !student && allowAddAnother}
        <button
          type="button"
          class="btn"
          disabled={saving}
          onclick={() => void submitStudent(true)}
        >
          Add &amp; add another
        </button>
      {/if}
      <button type="submit" class="btn primary" disabled={saving}>
        {saving ? "Saving…" : student ? "Save changes" : "Add student"}
      </button>
    </div>
  </form>
</Modal>

<style>
  .batch-notice {
    margin: 0 0 0.9rem;
  }

  .field-label {
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .picture-fieldset {
    border: 0;
    padding: 0;
    margin: 0 0 0.9rem;
    min-width: 0;
  }

  .picture-fieldset legend {
    padding: 0;
    margin-bottom: 0.35rem;
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .field-error {
    margin: 0.2rem 0 0;
    font-size: 0.82rem;
    font-weight: 600;
    color: var(--danger);
  }

  .field-warn {
    margin: 0.25rem 0 0;
    padding: 0.45rem 0.65rem;
    border-radius: 8px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 0.8rem;
    line-height: 1.4;
  }

  .toggle {
    display: flex;
    gap: 0.6rem;
    align-items: flex-start;
    padding: 0.65rem 0.75rem;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--surface-2);
    margin-bottom: 1rem;
    cursor: pointer;
  }

  .toggle.disabled {
    opacity: 0.65;
    cursor: not-allowed;
  }

  .toggle input {
    width: auto;
    margin-top: 0.2rem;
    accent-color: var(--accent);
  }

  .toggle span {
    font-weight: 600;
    font-size: 0.9rem;
  }

  .toggle small {
    display: block;
    font-weight: 400;
    color: var(--muted);
    font-size: 0.78rem;
    margin-top: 0.1rem;
  }

  .discard-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    padding: 0.6rem 0.75rem;
    margin: 0 0 0.75rem;
    border-radius: 10px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 0.85rem;
    font-weight: 600;
  }

  .discard-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 1.1rem;
  }

  .banner-error {
    margin: 0 0 0.5rem;
  }
</style>
