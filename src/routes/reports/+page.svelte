<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/components/Modal.svelte";
  import ReportRow, { type ReportActivitySort } from "$lib/components/ReportRow.svelte";
  import ReportStatsCard from "$lib/components/ReportStatsCard.svelte";
  import Tooltip from "$lib/components/Tooltip.svelte";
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
  let reloading = $state(false);
  let error = $state("");
  let activitySort = $state<ReportActivitySort>("least-used");
  let usedExpanded = $state(false);
  let query = $state("");
  let statusFilter = $state<"all" | "not-ready" | "ready" | "not-done">("all");
  let searchInput = $state<HTMLInputElement | null>(null);
  let hasLoaded = false;
  let requestId = 0;

  let exportOpen = $state(false);
  let scope = $state<"all" | "ready" | "done">("all");
  let exporting = $state(false);
  let exportError = $state("");
  let summary = $state<ReportExportSummary | null>(null);

  async function reload(showBusy = false) {
    const semesterId = semesters.selectedId;
    if (semesterId === null) {
      overview = null;
      hasLoaded = false;
      loading = false;
      reloading = false;
      return;
    }
    const mine = ++requestId;
    if (showBusy) {
      if (hasLoaded) {
        reloading = true;
      } else {
        loading = true;
      }
    }
    try {
      const [next, nextNotices] = await Promise.allSettled([
        api.getReportOverview(semesterId),
        api.listReportNotices(),
      ]);
      if (mine !== requestId) return;
      if (next.status === "fulfilled") overview = next.value;
      if (nextNotices.status === "fulfilled") notices = nextNotices.value;
      if (next.status === "rejected") throw next.reason;
      if (nextNotices.status === "rejected") throw nextNotices.reason;
      error = "";
    } catch (cause) {
      if (mine !== requestId) return;
      error = errorMessage(cause);
    } finally {
      if (mine === requestId) {
        if (overview !== null) hasLoaded = true;
        loading = false;
        reloading = false;
      }
    }
  }

  $effect(() => {
    if (!semesters.loaded) return;
    void semesters.selectedId;
    void reload(true);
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

  async function revealExportFolder() {
    if (!summary) return;
    exportError = "";
    try {
      await revealItemInDir(summary.folder);
    } catch (cause) {
      exportError = errorMessage(cause);
    }
  }

  let withSelections = $derived(
    overview?.students.filter((student) => student.activities.length > 0)
      .length ?? 0,
  );

  let statusCounts = $derived.by(() => {
    const students = overview?.students ?? [];
    let notReady = 0;
    let ready = 0;
    let notDone = 0;
    for (const student of students) {
      if (student.ready) {
        ready += 1;
      } else {
        notReady += 1;
      }
      if (!student.done) {
        notDone += 1;
      }
    }
    return {
      all: students.length,
      notReady,
      ready,
      notDone,
    };
  });

  let filteredStudents = $derived.by(() => {
    const students = overview?.students ?? [];
    const needle = query.trim().toLowerCase();
    return students.filter((student) => {
      if (statusFilter === "not-ready" && student.ready) return false;
      if (statusFilter === "ready" && !student.ready) return false;
      if (statusFilter === "not-done" && student.done) return false;
      if (needle && !student.name.toLowerCase().includes(needle)) return false;
      return true;
    });
  });

  function onkeydown(event: KeyboardEvent) {
    if (
      exportOpen ||
      document.querySelector('[role="dialog"]') ||
      !event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      event.shiftKey
    ) {
      return;
    }
    if (event.key.toLowerCase() === "f") {
      event.preventDefault();
      searchInput?.focus();
      searchInput?.select();
    }
  }

  // One entry per activity, counting children rather than photos, so three of
  // Abby's pictures still add a single child to Mirror Face Introduction.
  let usedActivities = $derived.by(() => {
    const byActivity = new Map<
      number,
      { activityId: number; name: string; categoryName: string; names: string[] }
    >();
    for (const student of overview?.students ?? []) {
      for (const activity of student.activities) {
        const entry = byActivity.get(activity.activityId) ?? {
          activityId: activity.activityId,
          name: activity.name,
          categoryName: activity.categoryName,
          names: [],
        };
        entry.names.push(student.name);
        byActivity.set(activity.activityId, entry);
      }
    }
    return [...byActivity.values()]
      .map((entry) => ({
        ...entry,
        names: entry.names.sort((a, b) => a.localeCompare(b)),
      }))
      .sort(
        (a, b) => b.names.length - a.names.length || a.name.localeCompare(b.name),
      );
  });

  let activityUseCounts = $derived(
    new Map(usedActivities.map(({ activityId, names }) => [activityId, names.length])),
  );

  function summariseNames(names: string[]) {
    const extra = names.length - 2;
    return extra > 0
      ? `${names.slice(0, 2).join(", ")} +${extra} more`
      : names.join(", ");
  }
</script>

<svelte:window {onkeydown} />

<div class="page-head">
  <div>
    <h1>Reports</h1>
    <p class="muted">
      {semesters.selected?.name ?? "No semester selected"} · end-of-semester
      photo reports
    </p>
  </div>
  <div class="actions">
    {#if semesters.selectedId === null || withSelections === 0}
      <Tooltip
        text={semesters.selectedId === null
          ? "Choose a Semester before exporting reports."
          : "Add report photos before exporting."}
        focusable
      >
        <button class="btn primary" type="button" disabled>Export reports</button>
      </Tooltip>
    {:else}
      <button class="btn primary" type="button" onclick={openExport}>
        Export reports
      </button>
    {/if}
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
  <div class="content" class:reloading aria-busy={reloading ? "true" : undefined}>
    {#if usedActivities.length > 0}
    <section class="card tracker">
      <button
        class="tracker-toggle"
        type="button"
        aria-expanded={usedExpanded}
        onclick={() => (usedExpanded = !usedExpanded)}
      >
        <span class="chevron" class:open={usedExpanded} aria-hidden="true">▸</span>
        <span class="tracker-heading">Used</span>
        <span class="tracker-summary">
          · {usedActivities.length}
          {usedActivities.length === 1 ? "activity" : "activities"}
        </span>
      </button>
      {#if usedExpanded}
        <ul class="tracker-list">
          {#each usedActivities as entry (entry.activityId)}
            <li class="tracker-row">
              <span class="tracker-title">
                <span class="category">{entry.categoryName}</span>
                <span class="tracker-name">{entry.name}</span>
              </span>
              <Tooltip
                text={`Used by ${entry.names.length} ${entry.names.length === 1 ? "student" : "students"}: ${entry.names.join(", ")}.`}
                focusable
                underline
              >
                <span class="tracker-count">{entry.names.length}</span>
              </Tooltip>
              <span class="tracker-kids">{summariseNames(entry.names)}</span>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  <ReportStatsCard stats={overview.stats} students={overview.students} />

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
    <div class="toolbar">
      <input
        class="search"
        type="search"
        placeholder="Search students"
        aria-label="Search students"
        title="Search students (⌘F)"
        bind:this={searchInput}
        bind:value={query}
      />
      <div class="status-filters" role="group" aria-label="Status filter">
        <button
          type="button"
          class="pill"
          class:active={statusFilter === "all"}
          aria-pressed={statusFilter === "all"}
          onclick={() => (statusFilter = "all")}
        >
          All ({statusCounts.all})
        </button>
        <button
          type="button"
          class="pill"
          class:active={statusFilter === "not-ready"}
          aria-pressed={statusFilter === "not-ready"}
          onclick={() => (statusFilter = "not-ready")}
        >
          Not Ready ({statusCounts.notReady})
        </button>
        <button
          type="button"
          class="pill"
          class:active={statusFilter === "ready"}
          aria-pressed={statusFilter === "ready"}
          onclick={() => (statusFilter = "ready")}
        >
          Ready ({statusCounts.ready})
        </button>
        <button
          type="button"
          class="pill"
          class:active={statusFilter === "not-done"}
          aria-pressed={statusFilter === "not-done"}
          onclick={() => (statusFilter = "not-done")}
        >
          Not Done ({statusCounts.notDone})
        </button>
      </div>
    </div>

    {#if filteredStudents.length === 0}
      <div class="empty">No students match your filters.</div>
    {:else}
      <div class="students">
        {#each filteredStudents as student (student.studentId)}
          <ReportRow
            {student}
            {activityUseCounts}
            bind:activitySort
            semesterId={overview.semester.id}
            onchanged={() => reload(false)}
          />
        {/each}
      </div>
    {/if}
  {/if}
  </div>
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

      {#if exportError}
        <p class="banner-error">{exportError}</p>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="btn"
          onclick={revealExportFolder}
        >
          Reveal in Finder
        </button>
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
          <input type="radio" bind:group={scope} value="ready" />
          Ready only ({overview?.stats.ready ?? 0})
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
  .content {
    transition: opacity var(--motion) var(--ease);
  }

  .content.reloading {
    opacity: 0.55;
    pointer-events: none;
  }

  .tracker {
    padding: 0.75rem 1.1rem;
    margin-bottom: 1.1rem;
  }

  .tracker-toggle {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    width: 100%;
    background: transparent;
    border: none;
    padding: 0.15rem 0;
    text-align: left;
    cursor: pointer;
    font: inherit;
    color: inherit;
  }

  .chevron {
    color: var(--muted);
    font-size: 0.75rem;
    transition: transform var(--motion-fast) var(--ease);
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .tracker-heading {
    font-size: 1rem;
    font-weight: 700;
  }

  .tracker-summary {
    font-size: 0.85rem;
    color: var(--muted);
  }

  .tracker-list {
    list-style: none;
    margin: 0.7rem 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .tracker-row {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    min-width: 0;
  }

  .tracker-title {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex: 1;
    min-width: 0;
  }

  .category {
    flex: none;
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--accent-dark);
    background: var(--accent-soft);
    padding: 0.12rem 0.45rem;
    border-radius: 999px;
  }

  .tracker-name {
    font-weight: 600;
    font-size: 0.88rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .tracker-count {
    flex: none;
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--accent-dark);
    background: var(--accent-soft);
    border-radius: 999px;
    padding: 0.12rem 0.5rem;
  }

  .tracker-kids {
    flex: 1;
    min-width: 0;
    text-align: right;
    font-size: 0.8rem;
    color: var(--muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.9rem;
  }

  .search {
    max-width: 280px;
  }

  .status-filters {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }

  .pill {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    font-size: 0.8rem;
    font-weight: 600;
    padding: 0.32rem 0.65rem;
    border-radius: 999px;
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .pill:hover {
    color: var(--ink);
    border-color: var(--accent);
  }

  .pill.active {
    background: var(--accent-soft);
    border-color: var(--accent);
    color: var(--accent-dark);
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
