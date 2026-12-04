<script lang="ts">
  import { onMount, untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PictureField from "./PictureField.svelte";
  import Tooltip from "./Tooltip.svelte";
  import {
    api,
    errorMessage,
    type ActivitySummary,
    type Category,
  } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";
  import { REPORT_CATEGORY_TOOLTIP } from "$lib/tooltipCopy";
  import { todayIso } from "$lib/utils";

  let {
    activity = null,
    defaultSemesterId = null,
    onclose,
    onsaved,
  }: {
    activity?: ActivitySummary | null;
    defaultSemesterId?: number | null;
    onclose: () => void;
    onsaved: (id: number, name?: string) => void;
  } = $props();

  let name = $state(untrack(() => activity?.name ?? ""));
  let description = $state(untrack(() => activity?.description ?? ""));
  let date = $state(untrack(() => activity?.date ?? todayIso()));
  let picturePath = $state<string | null>(
    untrack(() => activity?.picturePath ?? null),
  );
  let semesterId = $state<number | null>(
    untrack(
      () =>
        activity?.semesterId ?? defaultSemesterId ?? semesters.selectedId,
    ),
  );
  let categoryId = $state<number | null>(
    untrack(() => activity?.categoryId ?? null),
  );
  let categories = $state<Category[]>([]);
  let saving = $state(false);
  let error = $state("");

  onMount(async () => {
    try {
      categories = await api.listCategories();
    } catch (cause) {
      error = errorMessage(cause);
    }
    if (semesterId === null) {
      semesterId = semesters.semesters[0]?.id ?? null;
    }
  });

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
    if (semesterId === null) {
      error = "Choose a semester. Create one from the top bar if the list is empty.";
      return;
    }

    saving = true;
    error = "";
    const input = {
      name: name.trim(),
      description: description.trim() || null,
      picturePath,
      date,
      semesterId,
      categoryId,
    };

    try {
      if (activity) {
        await api.updateActivity(activity.id, input);
        onsaved(activity.id, input.name);
      } else {
        const id = await api.createActivity(input);
        onsaved(id, input.name);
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
      <span>Semester</span>
      <select bind:value={semesterId}>
        {#if semesters.semesters.length === 0}
          <option value={null}>No semesters yet</option>
        {/if}
        {#each semesters.semesters as semester (semester.id)}
          <option value={semester.id}>{semester.name}</option>
        {/each}
      </select>
    </label>

    <label class="field">
      <Tooltip
        text={`${REPORT_CATEGORY_TOOLTIP} Activities with no Report Category do not appear in Reports.`}
        focusable
        underline
      >
        <span>Report category</span>
      </Tooltip>
      <select bind:value={categoryId}>
        <option value={null}>No category</option>
        {#each categories as category (category.id)}
          <option value={category.id}>{category.name}</option>
        {/each}
      </select>
      <small>Only English, IB and Art activities appear in Reports.</small>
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

  .field small {
    color: var(--muted);
    font-size: 0.78rem;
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
