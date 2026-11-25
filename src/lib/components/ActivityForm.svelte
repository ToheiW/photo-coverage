<script lang="ts">
  import { untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PictureField from "./PictureField.svelte";
  import { api, errorMessage, type ActivitySummary } from "$lib/api";
  import { todayIso } from "$lib/utils";

  let {
    activity = null,
    onclose,
    onsaved,
  }: {
    activity?: ActivitySummary | null;
    onclose: () => void;
    onsaved: (id: number) => void;
  } = $props();

  let name = $state(untrack(() => activity?.name ?? ""));
  let description = $state(untrack(() => activity?.description ?? ""));
  let date = $state(untrack(() => activity?.date ?? todayIso()));
  let picturePath = $state<string | null>(
    untrack(() => activity?.picturePath ?? null),
  );
  let saving = $state(false);
  let error = $state("");

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!name.trim()) {
      error = "Give the activity a name.";
      return;
    }
    if (!date) {
      error = "Pick a date.";
      return;
    }

    saving = true;
    error = "";
    const input = {
      name: name.trim(),
      description: description.trim() || null,
      picturePath,
      date,
    };

    try {
      if (activity) {
        await api.updateActivity(activity.id, input);
        onsaved(activity.id);
      } else {
        const id = await api.createActivity(input);
        onsaved(id);
      }
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      saving = false;
    }
  }
</script>

<Modal title={activity ? "Edit activity" : "New activity"} {onclose}>
  <form onsubmit={save}>
    <label class="field">
      <span>Name</span>
      <input bind:value={name} placeholder="Autumn field trip" />
    </label>

    <label class="field">
      <span>Date</span>
      <input type="date" bind:value={date} />
    </label>

    <label class="field">
      <span>Description</span>
      <textarea
        bind:value={description}
        rows="3"
        placeholder="Optional notes about the activity"
      ></textarea>
    </label>

    <div class="field">
      <span>Picture</span>
      <PictureField {picturePath} onchange={(path) => (picturePath = path)} />
    </div>

    {#if error}
      <p class="banner-error">{error}</p>
    {/if}

    <div class="actions">
      <button type="button" class="btn" onclick={onclose}>Cancel</button>
      <button type="submit" class="btn primary" disabled={saving}>
        {saving ? "Saving…" : activity ? "Save changes" : "Create activity"}
      </button>
    </div>
  </form>
</Modal>

<style>
  textarea {
    resize: vertical;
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
