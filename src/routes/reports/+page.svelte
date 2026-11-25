<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Modal from "$lib/components/Modal.svelte";
  import ReportRow from "$lib/components/ReportRow.svelte";
  import {
    api,
    errorMessage,
    type ReportExportSummary,
    type ReportOverview,
  } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";

  let overview = $state<ReportOverview | null>(null);
  let notices = $state<string[]>([]);
  let loading = $state(true);
  let error = $state("");
  let requestId = 0;

  let exportOpen = $state(false);
  let scope = $state<"all" | "complete" | "done">("all");
  let exporting = $state(false);
  let exportError = $state("");
  let summary = $state<ReportExportSummary | null>(null);

  async function reload() {
    const semesterId = semesters.selectedId;
    if (semesterId === null) {
      overview = null;
      loading = false;
      return;
    }
    const mine = ++requestId;
    try {
      const [next, nextNotices] = await Promise.all([
        api.getReportOverview(semesterId),
        api.listReportNotices(),
      ]);
      if (mine !== requestId) return;
      overview = next;
      notices = nextNotices;
      error = "";
    } catch (cause) {
      if (mine !== requestId) return;
      error = errorMessage(cause);
    } finally {
      if (mine === requestId) loading = false;
    }
  }

  $effect(() => {
    if (!semesters.loaded) return;
    void semesters.selectedId;
    loading = true;
    void reload();
  });

  async function dismissNotices() {
    try {
      await api.dismissReportNotices();
      notices = [];
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  function openExport() {
    scope = "all";
    summary = null;
    exportError = "";
    exportOpen = true;
  }

  async function runExport() {
    const semesterId = semesters.selectedId;
    if (semesterId === null) return;
    const folder = await open({
      directory: true,
      multiple: false,
      title: "Choose where to put the report folders",
    });
    if (typeof folder !== "string") return;

    exporting = true;
    exportError = "";
    try {
      summary = await api.exportReports(semesterId, folder, scope);
    } catch (cause) {
      exportError = errorMessage(cause);
    } finally {
      exporting = false;
    }
  }

  let withSelections = $derived(
    overview?.students.filter((student) => student.activities.length > 0)
      .length ?? 0,
  );

  let percent = $derived(
    overview && overview.stats.total > 0
      ? Math.round((overview.stats.completed / overview.stats.total) * 100)
      : 0,
  );
</script>

<div class="page-head">
  <div>
    <h1>Reports</h1>
    <p class="muted">
      {semesters.selected?.name ?? "No semester chosen"} · end-of-semester
      photo reports
    </p>
  </div>
  <div class="actions">
    <button
      class="btn primary"
      type="button"
      disabled={semesters.selectedId === null || withSelections === 0}
      onclick={openExport}
    >
      Export reports
    </button>
  </div>
</div>

{#if error}
  <p class="banner-error">{error}</p>
{/if}

{#if semesters.selectedId === null}
  <div class="empty">
    <p>Choose a semester in the top bar to prepare reports.</p>
    <p class="muted">Reports belong to one semester at a time.</p>
  </div>
{:else if loading}
  <p class="muted">Loading…</p>
{:else if overview}
  <div class="card stats">
    <div class="progress" aria-hidden="true">
      <span style={`width:${percent}%`}></span>
    </div>
    <div class="numbers">
      <div class="stat">
        <strong>{overview.stats.completed} of {overview.stats.total}</strong>
        <span>completed</span>
      </div>
      <div class="stat">
        <strong>{overview.stats.onePhoto}</strong>
        <span>with one photo</span>
      </div>
      {#each overview.stats.categories as category (category.id)}
        <div class="stat">
          <strong>{category.count}</strong>
          <span>{category.name}</span>
        </div>
      {/each}
      <div class="stat">
        <strong>{overview.stats.done}</strong>
        <span>marked done</span>
      </div>
    </div>
  </div>

  {#if notices.length > 0}
    <div class="banner-notice notices">
      <div>
        {#each notices as notice (notice)}
          <p>{notice}</p>
        {/each}
      </div>
      <button class="btn ghost small" type="button" onclick={dismissNotices}>
        Dismiss
      </button>
    </div>
  {/if}

  {#if overview.students.length === 0}
    <div class="empty">
      <p>No active students yet.</p>
      <a class="btn primary" href="/students">Add the first student</a>
    </div>
  {:else}
    <div class="students">
      {#each overview.students as student (student.studentId)}
        <ReportRow
          {student}
          semesterId={overview.semester.id}
          onchanged={reload}
        />
      {/each}
    </div>
  {/if}
{/if}

{#if exportOpen}
  <Modal
    title={summary ? "Reports exported" : "Export reports"}
    onclose={() => (exportOpen = false)}
  >
    {#if summary}
      <p class="muted">
        Wrote {summary.copied} photos for {summary.students.length}
        {summary.students.length === 1 ? "student" : "students"} to
        {summary.folder}.
      </p>

      {#if summary.missing.length > 0}
        <div class="banner-error">
          <p>These files were missing and were skipped:</p>
          <ul>
            {#each summary.missing as missing (missing)}
              <li>{missing}</li>
            {/each}
          </ul>
        </div>
      {/if}

      <ul class="summary">
        {#each summary.students as student (student.name)}
          <li>
            <span>{student.name}</span>
            <span class="muted">
              {student.copied}
              {student.copied === 1 ? "photo" : "photos"}
              {#if student.warnings.length > 0}
                · {student.warnings.join("; ")}
              {/if}
            </span>
          </li>
        {/each}
      </ul>

      <div class="actions">
        <button
          type="button"
          class="btn primary"
          onclick={() => (exportOpen = false)}
        >
          Done
        </button>
      </div>
    {:else}
      <fieldset class="scope">
        <legend>Which students?</legend>
        <label>
          <input type="radio" bind:group={scope} value="all" />
          Everyone with report photos ({withSelections})
        </label>
        <label>
          <input type="radio" bind:group={scope} value="complete" />
          Rule-satisfied only ({overview?.stats.completed ?? 0})
        </label>
        <label>
          <input type="radio" bind:group={scope} value="done" />
          Marked done only ({overview?.stats.done ?? 0})
        </label>
      </fieldset>

      <p class="muted hint">
        Each student gets a folder of photos named “Student Activity 1”. Existing
        folders are merged and files overwritten.
      </p>

      {#if exportError}
        <p class="banner-error">{exportError}</p>
      {/if}

      <div class="actions">
        <button type="button" class="btn" onclick={() => (exportOpen = false)}>
          Cancel
        </button>
        <button
          type="button"
          class="btn primary"
          disabled={exporting}
          onclick={runExport}
        >
          {exporting ? "Exporting…" : "Choose folder and export"}
        </button>
      </div>
    {/if}
  </Modal>
{/if}

<style>
  .stats {
    padding: 1rem 1.1rem 1.05rem;
    margin-bottom: 1.1rem;
  }

  .progress {
    height: 6px;
    border-radius: 999px;
    background: var(--line);
    overflow: hidden;
    margin-bottom: 0.85rem;
  }

  .progress span {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 999px;
    transition: width var(--motion) var(--ease);
  }

  .numbers {
    display: flex;
    gap: 1.6rem;
    flex-wrap: wrap;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }

  .stat strong {
    font-size: 1.05rem;
  }

  .stat span {
    font-size: 0.76rem;
    color: var(--muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .notices {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  .notices p {
    margin: 0 0 0.25rem;
    font-size: 0.85rem;
  }

  .students {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .scope {
    border: none;
    padding: 0;
    margin: 0 0 0.8rem;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
  }

  .scope legend {
    font-size: 0.75rem;
    font-weight: 700;
    letter-spacing: 0.05em;
    text-transform: uppercase;
    color: var(--muted);
    margin-bottom: 0.35rem;
  }

  .scope label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    font-size: 0.9rem;
  }

  .scope input {
    width: auto;
    accent-color: var(--accent);
  }

  .hint {
    font-size: 0.82rem;
  }

  .summary {
    list-style: none;
    padding: 0;
    margin: 0.9rem 0 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    max-height: 260px;
    overflow: auto;
  }

  .summary li {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    font-size: 0.86rem;
    border-bottom: 1px solid var(--line);
    padding-bottom: 0.3rem;
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.5rem;
    margin-top: 1rem;
  }

  .banner-error ul {
    margin: 0.35rem 0 0;
    padding-left: 1.1rem;
  }
</style>
