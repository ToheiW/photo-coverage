<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PictureField from "./PictureField.svelte";
  import { api, errorMessage, type Student } from "$lib/api";

  let {
    student = null,
    onclose,
    onsaved,
  }: {
    student?: Student | null;
    onclose: () => void;
    onsaved: (student: Student) => void;
  } = $props();

  let name = $state(untrack(() => student?.name ?? ""));
  let picturePath = $state<string | null>(
    untrack(() => student?.picturePath ?? null),
  );
  let active = $state(untrack(() => student?.active ?? true));
  let saving = $state(false);
  let error = $state("");

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) {
      error = "Give the student a name.";
      return;
    }

    saving = true;
    error = "";
    try {
      if (student) {
        await api.updateStudent(student.id, name.trim(), picturePath, active);
        onsaved({
          id: student.id,
          name: name.trim(),
          picturePath,
          active,
        });
      } else {
        const created = await api.createStudent(name.trim(), picturePath);
        onsaved(created);
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }
</script>

<Modal title={student ? "Edit student" : "New student"} {onclose}>
  <form onsubmit={save}>
    <label class="field">
      <span>Name</span>
      <input bind:value={name} placeholder="Full name" />
    </label>

    <div class="field">
      <span>Picture</span>
      <PictureField {picturePath} onchange={(path) => (picturePath = path)} />
    </div>

    {#if student}
      <label class="toggle">
        <input type="checkbox" bind:checked={active} />
        <span>
          Active
          <small>
            Inactive students stay in past activities but are left off new ones.
          </small>
        </span>
      </label>
    {/if}

    {#if error}
      <p class="banner-error">{error}</p>
    {/if}

    <div class="actions">
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button type="submit" class="btn primary" disabled={saving}>
        {saving ? "Saving…" : student ? "Save changes" : "Add student"}
      </button>
    </div>
  </form>
</Modal>

<style>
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

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1.1rem;
  }

  .banner-error {
    margin: 0 0 0.5rem;
  }
</style>
