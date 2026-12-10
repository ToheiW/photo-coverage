<script module lang="ts">
  let nextFormId = 0;
</script>

<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import Modal from "./Modal.svelte";
  import PictureField from "./PictureField.svelte";
  import {
    api,
    errorMessage,
    type ActivitySummary,
    type Category,
  } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";
  import {
    NO_REPORT_CATEGORY_TOOLTIP,
    REPORT_CATEGORY_TOOLTIP,
  } from "$lib/tooltipCopy";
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

  const formId = ++nextFormId;
  const nameId = `activity-name-${formId}`;
  const nameErrorId = `activity-name-err-${formId}`;
  const dateId = `activity-date-${formId}`;
  const dateErrorId = `activity-date-err-${formId}`;
  const semesterFieldId = `activity-semester-${formId}`;
  const semesterErrorId = `activity-semester-err-${formId}`;
  const newSemesterId = `activity-new-semester-${formId}`;
  const categoryFieldId = `activity-category-${formId}`;
  const categoryHelpId = `activity-category-help-${formId}`;
  const categoryErrorId = `activity-category-err-${formId}`;
  const descId = `activity-desc-${formId}`;
  const pictureLabelId = `activity-picture-label-${formId}`;

  const initialName = untrack(() => activity?.name ?? "");
  const initialDescription = untrack(() => activity?.description ?? "");
  const initialDate = untrack(() => activity?.date ?? todayIso());
  const initialPicturePath = untrack(() => activity?.picturePath ?? null);
  let initialSemesterId = $state<number | null>(
    untrack(
      () =>
        activity?.semesterId ?? defaultSemesterId ?? semesters.selectedId,
    ),
  );
  const initialCategoryId = untrack(() => activity?.categoryId ?? null);

  let name = $state(initialName);
  let description = $state(initialDescription);
  let date = $state(initialDate);
  let picturePath = $state<string | null>(initialPicturePath);
  let semesterId = $state<number | null>(untrack(() => initialSemesterId));
  let categoryId = $state<number | null>(initialCategoryId);

  let categories = $state<Category[]>([]);
  let categoriesLoading = $state(true);
  let categoriesError = $state("");

  let newSemesterName = $state("");
  let creatingSemester = $state(false);
  let semesterCreateError = $state("");

  let saving = $state(false);
  let error = $state("");
  let fieldErrors = $state<{
    name?: string;
    date?: string;
    semester?: string;
  }>({});
  let confirmDiscard = $state(false);

  let nameInput = $state<HTMLInputElement | null>(null);
  let dateInput = $state<HTMLInputElement | null>(null);
  let semesterSelect = $state<HTMLSelectElement | null>(null);
  let newSemesterInput = $state<HTMLInputElement | null>(null);

  let isDirty = $derived(
    name !== initialName ||
      description !== initialDescription ||
      date !== initialDate ||
      picturePath !== initialPicturePath ||
      semesterId !== initialSemesterId ||
      categoryId !== initialCategoryId ||
      newSemesterName.trim().length > 0,
  );

  let categoryDescribedBy = $derived(
    categoriesError ? `${categoryErrorId} ${categoryHelpId}` : categoryHelpId,
  );

  async function loadCategories() {
    categoriesLoading = true;
    categoriesError = "";
    try {
      categories = await api.listCategories();
    } catch (cause) {
      categoriesError = errorMessage(cause);
    } finally {
      categoriesLoading = false;
    }
  }

  onMount(() => {
    void loadCategories();
    if (semesterId === null && semesters.semesters.length > 0) {
      const fallbackId = semesters.semesters[0]?.id ?? null;
      semesterId = fallbackId;
      initialSemesterId = fallbackId;
    }
  });

  function clearFieldError(field: "name" | "date" | "semester") {
    confirmDiscard = false;
    if (error) error = "";
    if (fieldErrors[field]) {
      const next = { ...fieldErrors };
      delete next[field];
      fieldErrors = next;
    }
  }

  async function createInlineSemester() {
    const trimmed = newSemesterName.trim();
    if (!trimmed) {
      semesterCreateError = "Give the semester a name.";
      newSemesterInput?.focus();
      return;
    }
    creatingSemester = true;
    semesterCreateError = "";
    clearFieldError("semester");
    try {
      const created = await api.createSemester(trimmed, null, null);
      semesterId = created.id;
      newSemesterName = "";
      await semesters.refresh();
      if (semesters.selectedId === null) {
        await semesters.select(created.id);
      }
    } catch (cause) {
      semesterCreateError = errorMessage(cause);
    } finally {
      creatingSemester = false;
    }
  }

  function requestClose() {
    if (saving || creatingSemester) return;
    if (!isDirty) {
      onclose();
      return;
    }
    confirmDiscard = true;
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    confirmDiscard = false;
    error = "";

    const nextErrors: { name?: string; date?: string; semester?: string } = {};
    if (!name.trim()) {
      nextErrors.name = "Give the activity a name.";
    }
    if (!date) {
      nextErrors.date = "Pick a date.";
    }
    if (semesterId === null) {
      nextErrors.semester =
        semesters.semesters.length === 0
          ? "Create a semester above before saving this activity."
          : "Choose a semester.";
    }

    if (Object.keys(nextErrors).length > 0) {
      fieldErrors = nextErrors;
      await tick();
      if (nextErrors.name) {
        nameInput?.focus();
      } else if (nextErrors.date) {
        dateInput?.focus();
      } else if (nextErrors.semester) {
        if (semesters.semesters.length === 0) {
          newSemesterInput?.focus();
        } else {
          semesterSelect?.focus();
        }
      }
      return;
    }

    if (categoriesLoading) {
      error = "Wait for categories to finish loading, then try again.";
      return;
    }
    if (categoriesError) {
      error = "Retry loading categories before saving.";
      return;
    }

    fieldErrors = {};
    saving = true;
    const input = {
      name: name.trim(),
      description: description.trim() || null,
      picturePath,
      date,
      semesterId: semesterId as number,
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

<Modal
  title={activity ? "Edit activity" : "New activity"}
  onclose={requestClose}
  dismissible={!saving && !creatingSemester}
>
  <form onsubmit={save} novalidate>
    <div class="field">
      <label class="field-label" for={nameId}>Name</label>
      <input
        id={nameId}
        bind:this={nameInput}
        bind:value={name}
        required
        aria-required="true"
        aria-invalid={fieldErrors.name ? "true" : undefined}
        aria-describedby={fieldErrors.name ? nameErrorId : undefined}
        disabled={saving}
        oninput={() => clearFieldError("name")}
        placeholder="Autumn field trip"
      />
      {#if fieldErrors.name}
        <p id={nameErrorId} class="field-error" role="alert">
          {fieldErrors.name}
        </p>
      {/if}
    </div>

    <div class="field">
      <label class="field-label" for={dateId}>Date</label>
      <input
        id={dateId}
        type="date"
        bind:this={dateInput}
        bind:value={date}
        required
        aria-required="true"
        aria-invalid={fieldErrors.date ? "true" : undefined}
        aria-describedby={fieldErrors.date ? dateErrorId : undefined}
        disabled={saving}
        oninput={() => clearFieldError("date")}
      />
      {#if fieldErrors.date}
        <p id={dateErrorId} class="field-error" role="alert">
          {fieldErrors.date}
        </p>
      {/if}
    </div>

    <div class="field">
      {#if semesters.semesters.length === 0}
        <label class="field-label" for={newSemesterId}>Semester</label>
        <p class="muted inline-help">
          No semesters yet. Create one here without losing your work:
        </p>
        <div class="inline-create">
          <input
            id={newSemesterId}
            bind:this={newSemesterInput}
            bind:value={newSemesterName}
            placeholder="e.g. Spring 2026"
            aria-invalid={semesterCreateError || fieldErrors.semester
              ? "true"
              : undefined}
            aria-describedby={semesterCreateError || fieldErrors.semester
              ? semesterErrorId
              : undefined}
            disabled={saving || creatingSemester}
            oninput={() => {
              semesterCreateError = "";
              clearFieldError("semester");
            }}
          />
          <button
            type="button"
            class="btn"
            disabled={saving || creatingSemester}
            onclick={() => void createInlineSemester()}
          >
            {creatingSemester ? "Creating…" : "Create semester"}
          </button>
        </div>
        {#if semesterCreateError || fieldErrors.semester}
          <p id={semesterErrorId} class="field-error" role="alert">
            {semesterCreateError || fieldErrors.semester}
          </p>
        {/if}
      {:else}
        <label class="field-label" for={semesterFieldId}>Semester</label>
        <select
          id={semesterFieldId}
          bind:this={semesterSelect}
          bind:value={semesterId}
          required
          aria-required="true"
          aria-invalid={fieldErrors.semester ? "true" : undefined}
          aria-describedby={fieldErrors.semester ? semesterErrorId : undefined}
          disabled={saving}
          onchange={() => clearFieldError("semester")}
        >
          {#each semesters.semesters as semester (semester.id)}
            <option value={semester.id}>{semester.name}</option>
          {/each}
        </select>
        {#if fieldErrors.semester}
          <p id={semesterErrorId} class="field-error" role="alert">
            {fieldErrors.semester}
          </p>
        {/if}
      {/if}
    </div>

    <div class="field">
      <div class="label-row">
        <label class="field-label" for={categoryFieldId}>Category</label>
        <span class="optional">Optional</span>
      </div>
      <select
        id={categoryFieldId}
        bind:value={categoryId}
        aria-describedby={categoryDescribedBy}
        disabled={saving || categoriesLoading || !!categoriesError}
        onchange={() => {
          confirmDiscard = false;
          if (error) error = "";
        }}
      >
        {#if categoriesLoading}
          <option value={null}>Loading categories…</option>
        {:else}
          <option value={null}>Uncategorised</option>
          {#each categories as category (category.id)}
            <option value={category.id}>{category.name}</option>
          {/each}
        {/if}
      </select>
      {#if categoriesError}
        <div id={categoryErrorId} class="inline-error" role="alert">
          <span>Couldn't load categories: {categoriesError}</span>
          <button
            type="button"
            class="btn small"
            disabled={categoriesLoading}
            onclick={() => void loadCategories()}
          >
            Retry
          </button>
        </div>
      {/if}
      <small id={categoryHelpId}>
        {categoryId === null
          ? NO_REPORT_CATEGORY_TOOLTIP
          : REPORT_CATEGORY_TOOLTIP}
      </small>
    </div>

    <div class="field">
      <div class="label-row">
        <label class="field-label" for={descId}>Description</label>
        <span class="optional">Optional</span>
      </div>
      <textarea
        id={descId}
        bind:value={description}
        rows="3"
        disabled={saving}
        oninput={() => {
          confirmDiscard = false;
          if (error) error = "";
        }}
        placeholder="Optional notes about the activity"
      ></textarea>
    </div>

    <div class="field" role="group" aria-labelledby={pictureLabelId}>
      <div class="label-row">
        <span id={pictureLabelId} class="field-label">Picture</span>
        <span class="optional">Optional</span>
      </div>
      <PictureField
        {picturePath}
        label="activity cover picture"
        disabled={saving}
        onchange={(path) => {
          confirmDiscard = false;
          picturePath = path;
        }}
      />
    </div>

    {#if error}
      <p class="banner-error" role="alert">{error}</p>
    {/if}

    {#if confirmDiscard}
      <div class="discard-bar" role="alert">
        <span>Discard unsaved changes?</span>
        <div class="discard-actions">
          <button
            type="button"
            class="btn small"
            onclick={() => (confirmDiscard = false)}
          >
            Keep editing
          </button>
          <button type="button" class="btn small danger-solid" onclick={onclose}>
            Discard
          </button>
        </div>
      </div>
    {/if}

    <div class="actions">
      <button
        type="button"
        class="btn"
        disabled={saving || creatingSemester}
        onclick={requestClose}
      >
        Cancel
      </button>
      <button
        type="submit"
        class="btn primary"
        disabled={saving || creatingSemester || categoriesLoading}
      >
        {saving ? "Saving…" : activity ? "Save changes" : "Create activity"}
      </button>
    </div>
  </form>
</Modal>

<style>
  .label-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.5rem;
  }

  .field-label {
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
  }

  .optional {
    font-size: 0.72rem;
    font-weight: 600;
    color: var(--muted);
  }

  .inline-help {
    margin: 0;
    font-size: 0.82rem;
  }

  .inline-create {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .inline-create input {
    flex: 1;
    min-width: 0;
  }

  .inline-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    margin-top: 0.25rem;
    padding: 0.45rem 0.65rem;
    border-radius: 8px;
    background: var(--danger-soft);
    border: 1px solid var(--danger-line);
    color: var(--danger);
    font-size: 0.8rem;
  }

  .field-error {
    margin: 0.15rem 0 0;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--danger);
  }

  textarea {
    resize: vertical;
  }

  .field small {
    color: var(--muted);
    font-size: 0.78rem;
    line-height: 1.4;
  }

  .discard-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin: 0.5rem 0 0;
    padding: 0.6rem 0.8rem;
    border-radius: 10px;
    background: var(--warn-soft);
    border: 1px solid color-mix(in srgb, var(--warn) 30%, var(--line));
    color: var(--ink);
    font-size: 0.85rem;
    font-weight: 600;
  }

  .discard-actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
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
