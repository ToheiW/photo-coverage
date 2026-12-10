<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import Modal from "$lib/components/Modal.svelte";
  import ReportRow, {
    type ReportActivitySort,
  } from "$lib/components/ReportRow.svelte";
  import ReportStatsCard, {
    type ReportStatsFilter,
  } from "$lib/components/ReportStatsCard.svelte";
  import Tooltip from "$lib/components/Tooltip.svelte";
  import {
    api,
    errorMessage,
    type ReportExportSummary,
    type ReportOverview,
    type ReportStudent,
  } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";

  type StatusFilter =
    | "all"
    | "not-ready"
    | "ready"
    | "not-done"
    | "ready-not-done"
    | "one-photo"
    | "done";

  let overview = $state<ReportOverview | null>(null);
  let notices = $state<string[]>([]);
  let loading = $state(true);
  let reloading = $state(false);
  let error = $state("");
  let activitySort = $state<ReportActivitySort>("least-used");
  let usedExpanded = $state(false);
  let query = $state("");
  let statusFilter = $state<StatusFilter>("all");
  let categoryFilter = $state<number | null>(null);
  let searchInput = $state<HTMLInputElement | null>(null);
  let expandedStudentIds = $state<number[]>([]);
  let collapseSignal = $state(0);
  let retainedDoneIds = $state<number[]>([]);
  let recentDoneNotice = $state<{
    studentId: number;
    studentName: string;
    semesterId: number;
  } | null>(null);
  let undoingDone = $state(false);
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
    expandedStudentIds = [];
    retainedDoneIds = [];
    recentDoneNotice = null;
    usedExpanded = false;
    void reload(true);
  });

  function categoryTone(name: string): "english" | "ib" | "art" | "other" {
    const lower = name.toLowerCase();
    if (lower === "english") return "english";
    if (lower === "ib") return "ib";
    if (lower === "art") return "art";
    return "other";
  }

  async function dismissNotices() {
    try {
      await api.dismissReportNotices();
      notices = [];
    } catch (cause) {
      error = errorMessage(cause);
    }
  }

  let withSelections = $derived(
    overview?.students.filter((student) => student.activities.length > 0)
      .length ?? 0,
  );

  let readyCount = $derived(overview?.stats.ready ?? 0);

  let doneWithSelections = $derived(
    overview?.students.filter(
      (student) => student.done && student.activities.length > 0,
    ).length ?? 0,
  );

  let selectedScopeCount = $derived.by(() => {
    if (scope === "done") return doneWithSelections;
    if (scope === "ready") return readyCount;
    return withSelections;
  });

  let notReadyInScope = $derived.by(() => {
    const students = overview?.students ?? [];
    if (scope === "ready") return 0;
    if (scope === "done") {
      return students.filter(
        (student) =>
          student.done && student.activities.length > 0 && !student.ready,
      ).length;
    }
    return students.filter(
      (student) => student.activities.length > 0 && !student.ready,
    ).length;
  });

  function openExport() {
    if (doneWithSelections > 0) {
      scope = "done";
    } else if (readyCount > 0) {
      scope = "ready";
    } else {
      scope = "all";
    }
    summary = null;
    exportError = "";
    exportOpen = true;
  }

  async function runExport() {
    const semesterId = semesters.selectedId;
    if (semesterId === null || selectedScopeCount === 0) return;
    let folder: string | string[] | null;
    try {
      folder = await open({
        directory: true,
        multiple: false,
        title: "Choose where to put the report folders",
      });
    } catch (cause) {
      exportError = errorMessage(cause);
      return;
    }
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

  function folderBasename(path: string): string {
    const trimmed = path.replace(/[/\\]+$/, "");
    const parts = trimmed.split(/[/\\]/);
    return parts[parts.length - 1] || path;
  }

  let statusCounts = $derived.by(() => {
    const students = overview?.students ?? [];
    let notReady = 0;
    let ready = 0;
    let notDone = 0;
    let readyNotDone = 0;
    let onePhoto = 0;
    let done = 0;
    for (const student of students) {
      if (student.ready) {
        ready += 1;
        if (!student.done) readyNotDone += 1;
      } else {
        notReady += 1;
      }
      if (!student.done) {
        notDone += 1;
      } else {
        done += 1;
      }
      if (student.activities.some((activity) => activity.photoCount === 1)) {
        onePhoto += 1;
      }
    }
    return {
      all: students.length,
      notReady,
      ready,
      notDone,
      readyNotDone,
      onePhoto,
      done,
    };
  });

  let activeStatsFilter = $derived.by<ReportStatsFilter | null>(() => {
    if (categoryFilter !== null) {
      return { kind: "category", categoryId: categoryFilter };
    }
    if (statusFilter === "ready") return { kind: "ready" };
    if (statusFilter === "one-photo") return { kind: "one-photo" };
    if (statusFilter === "done") return { kind: "done" };
    return null;
  });

  function setStatusFilter(next: StatusFilter) {
    statusFilter = next;
    categoryFilter = null;
    retainedDoneIds = [];
    recentDoneNotice = null;
  }

  function handleStatsFilter(filter: ReportStatsFilter) {
    retainedDoneIds = [];
    recentDoneNotice = null;
    if (filter.kind === "category") {
      if (categoryFilter === filter.categoryId) {
        categoryFilter = null;
      } else {
        categoryFilter = filter.categoryId;
        statusFilter = "all";
      }
      return;
    }
    categoryFilter = null;
    statusFilter = statusFilter === filter.kind ? "all" : filter.kind;
  }

  function clearFilters() {
    query = "";
    statusFilter = "all";
    categoryFilter = null;
    retainedDoneIds = [];
    recentDoneNotice = null;
  }

  let activeCategoryName = $derived(
    categoryFilter === null
      ? null
      : (overview?.stats.categories.find((c) => c.id === categoryFilter)
          ?.name ?? null),
  );

  let filteredStudents = $derived.by(() => {
    const students = overview?.students ?? [];
    const needle = query.trim().toLowerCase();
    return students.filter((student) => {
      if (categoryFilter !== null) {
        const hasCat = student.activities.some(
          (activity) => activity.categoryId === categoryFilter,
        );
        if (!hasCat) return false;
      }
      const isRetained = retainedDoneIds.includes(student.studentId);
      if (statusFilter === "not-ready" && student.ready) return false;
      if (statusFilter === "ready" && !student.ready) return false;
      if (statusFilter === "not-done" && student.done && !isRetained)
        return false;
      if (
        statusFilter === "ready-not-done" &&
        (!student.ready || (student.done && !isRetained))
      ) {
        return false;
      }
      if (
        statusFilter === "one-photo" &&
        !student.activities.some((activity) => activity.photoCount === 1)
      ) {
        return false;
      }
      if (statusFilter === "done" && !student.done) return false;
      if (needle && !student.name.toLowerCase().includes(needle)) return false;
      return true;
    });
  });

  $effect(() => {
    const visibleIds = new Set(filteredStudents.map((student) => student.studentId));
    if (expandedStudentIds.some((id) => !visibleIds.has(id))) {
      expandedStudentIds = expandedStudentIds.filter((id) => visibleIds.has(id));
    }
  });

  function handleExpandedChange(studentId: number, isExpanded: boolean) {
    if (isExpanded) {
      if (!expandedStudentIds.includes(studentId)) {
        expandedStudentIds = [...expandedStudentIds, studentId];
      }
    } else {
      expandedStudentIds = expandedStudentIds.filter((id) => id !== studentId);
    }
  }

  function collapseAll() {
    collapseSignal += 1;
    expandedStudentIds = [];
  }

  function handleRowDoneChanged(student: ReportStudent, done: boolean) {
    const semesterId = overview?.semester.id;
    if (semesterId === undefined) return;
    if (
      done &&
      (statusFilter === "not-done" || statusFilter === "ready-not-done")
    ) {
      if (!retainedDoneIds.includes(student.studentId)) {
        retainedDoneIds = [...retainedDoneIds, student.studentId];
      }
      recentDoneNotice = {
        studentId: student.studentId,
        studentName: student.name,
        semesterId,
      };
    } else if (!done) {
      retainedDoneIds = retainedDoneIds.filter((id) => id !== student.studentId);
      if (recentDoneNotice?.studentId === student.studentId) {
        recentDoneNotice = null;
      }
    }
  }

  async function undoRecentDone() {
    const notice = recentDoneNotice;
    if (!notice || undoingDone) return;
    undoingDone = true;
    try {
      await api.setReportDone(notice.studentId, notice.semesterId, false);
      retainedDoneIds = retainedDoneIds.filter((id) => id !== notice.studentId);
      recentDoneNotice = null;
      await reload(false);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      undoingDone = false;
    }
  }

  function dismissDoneNotice() {
    recentDoneNotice = null;
    retainedDoneIds = [];
  }

  function onSearchKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && query.length > 0) {
      event.preventDefault();
      event.stopPropagation();
      query = "";
    }
  }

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
    new Map(
      usedActivities.map(({ activityId, names }) => [activityId, names.length]),
    ),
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
      {semesters.selected?.name ?? "No Semester selected"} · end-of-semester
      photo reports
    </p>
  </div>
  <div class="actions-head">
    {#if semesters.selectedId === null || withSelections === 0}
      <Tooltip
        text={semesters.selectedId === null
          ? "Choose a Semester before exporting reports."
          : "Add selected photos before exporting."}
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
  <div class="banner-error error-row" role="alert">
    <span>{error}</span>
    {#if semesters.selectedId !== null}
      <button
        type="button"
        class="btn small"
        onclick={() => void reload(true)}
      >
        Retry
      </button>
    {/if}
  </div>
{/if}

{#if semesters.selectedId === null}
  <div class="empty">
    {#if semesters.semesters.length > 0}
      <p>Choose a Semester to prepare reports.</p>
      <p class="muted">Reports belong to one Semester at a time.</p>
      <div class="semester-picks">
        {#each semesters.semesters as semester (semester.id)}
          <button
            type="button"
            class="btn"
            onclick={() => void semesters.select(semester.id)}
          >
            {semester.name}
          </button>
        {/each}
      </div>
    {:else}
      <p>No Semesters yet.</p>
      <p class="muted">
        Create your first Semester in the top bar to start preparing reports.
      </p>
    {/if}
  </div>
{:else if loading}
  <p class="muted" role="status">Loading…</p>
{:else if overview}
  <div class="content" class:reloading aria-busy={reloading ? "true" : undefined}>
    <ReportStatsCard
      stats={overview.stats}
      students={overview.students}
      activeFilter={activeStatsFilter}
      onselectFilter={handleStatsFilter}
    />

    {#if usedActivities.length > 0}
      <section class="card used" aria-label="Used activities">
        <h2 class="used-heading-wrap">
          <button
            class="used-toggle"
            type="button"
            aria-expanded={usedExpanded}
            aria-controls="used-activities-list"
            onclick={() => (usedExpanded = !usedExpanded)}
          >
            <span class="chevron" class:open={usedExpanded} aria-hidden="true">▸</span>
            <span class="used-heading">Used</span>
            <span class="used-summary tabular-nums">
              · {usedActivities.length}
              {usedActivities.length === 1 ? "activity" : "activities"}
            </span>
          </button>
        </h2>
        {#if usedExpanded}
          <ul id="used-activities-list" class="used-list">
            {#each usedActivities as entry (entry.activityId)}
              <li class="used-row">
                <span class="used-title">
                  <span
                    class="category"
                    data-category={categoryTone(entry.categoryName)}
                  >
                    {entry.categoryName}
                  </span>
                  <span class="used-name">{entry.name}</span>
                </span>
                <span
                  class="used-count tabular-nums"
                  title={`Used by ${entry.names.length} ${entry.names.length === 1 ? "student" : "students"}: ${entry.names.join(", ")}`}
                >
                  {entry.names.length}
                </span>
                <span class="used-kids" title={entry.names.join(", ")}>
                  {summariseNames(entry.names)}
                </span>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}

    <div class="live-notices" role="status" aria-live="polite">
      {#if notices.length > 0}
        <div class="banner-notice notices">
          <div>
            {#each notices as notice, index (`${index}:${notice}`)}
              <p>{notice}</p>
            {/each}
          </div>
          <button
            class="btn ghost small"
            type="button"
            onclick={dismissNotices}
          >
            Dismiss
          </button>
        </div>
      {/if}

      {#if recentDoneNotice}
        <div class="banner-notice notices">
          <p>
            Marked {recentDoneNotice.studentName} as Done. Still shown here
            until you change filters or dismiss.
          </p>
          <div class="notice-actions">
            <button
              class="btn small"
              type="button"
              disabled={undoingDone}
              onclick={undoRecentDone}
            >
              Undo
            </button>
            <button
              class="btn ghost small"
              type="button"
              onclick={dismissDoneNotice}
            >
              Dismiss
            </button>
          </div>
        </div>
      {/if}
    </div>

    {#if overview.students.length === 0}
      <div class="empty">
        <p>No active students yet.</p>
        <a class="btn primary" href="/students">Add the first student</a>
      </div>
    {:else}
      <h2 class="sr-only">Students</h2>
      <div class="toolbar">
        <input
          class="search"
          type="search"
          placeholder="Search students"
          aria-label="Search students"
          title="Search students (⌘F, Esc to clear)"
          bind:this={searchInput}
          bind:value={query}
          onkeydown={onSearchKeydown}
        />
        <div class="toolbar-right">
          <div class="status-filters" role="group" aria-label="Status filter">
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "all" && categoryFilter === null}
              aria-pressed={statusFilter === "all" && categoryFilter === null}
              onclick={() => setStatusFilter("all")}
            >
              All ({statusCounts.all})
            </button>
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "not-ready"}
              aria-pressed={statusFilter === "not-ready"}
              onclick={() => setStatusFilter("not-ready")}
            >
              Not Ready ({statusCounts.notReady})
            </button>
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "ready"}
              aria-pressed={statusFilter === "ready"}
              onclick={() => setStatusFilter("ready")}
            >
              Ready ({statusCounts.ready})
            </button>
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "not-done"}
              aria-pressed={statusFilter === "not-done"}
              onclick={() => setStatusFilter("not-done")}
            >
              Not Done ({statusCounts.notDone})
            </button>
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "ready-not-done"}
              aria-pressed={statusFilter === "ready-not-done"}
              onclick={() => setStatusFilter("ready-not-done")}
            >
              Ready, not Done ({statusCounts.readyNotDone})
            </button>
            <button
              type="button"
              class="pill tabular-nums"
              class:active={statusFilter === "one-photo"}
              aria-pressed={statusFilter === "one-photo"}
              onclick={() => setStatusFilter("one-photo")}
            >
              With one photo ({statusCounts.onePhoto})
            </button>
          </div>
          {#if activeCategoryName}
            <button
              type="button"
              class="pill active"
              onclick={() => (categoryFilter = null)}
            >
              {activeCategoryName} ×
            </button>
          {/if}
          {#if expandedStudentIds.length >= 2}
            <button
              type="button"
              class="btn ghost small"
              onclick={collapseAll}
            >
              Collapse all
            </button>
          {/if}
        </div>
      </div>

      {#if filteredStudents.length === 0}
        <div class="empty">
          <p>No students match your filters.</p>
          <button type="button" class="btn small" onclick={clearFilters}>
            Clear filters
          </button>
        </div>
      {:else}
        <div class="students">
          {#each filteredStudents as student (`${overview.semester.id}:${student.studentId}`)}
            <ReportRow
              {student}
              {activityUseCounts}
              bind:activitySort
              {collapseSignal}
              semesterId={overview.semester.id}
              onchanged={() => reload(false)}
              onExpandedChange={handleExpandedChange}
              onDoneChanged={handleRowDoneChanged}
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
    dismissible={!exporting}
    onclose={() => {
      if (!exporting) exportOpen = false;
    }}
  >
    {#if summary}
      <p class="muted">
        Wrote <span class="tabular-nums">{summary.copied}</span>
        {summary.copied === 1 ? "photo" : "photos"} for
        <span class="tabular-nums">{summary.students.length}</span>
        {summary.students.length === 1 ? "student" : "students"} to
        <code class="folder-name" title={summary.folder}>
          {folderBasename(summary.folder)}
        </code>.
      </p>

      {#if summary.missing.length > 0}
        <div class="banner-error" role="alert">
          <p>These files were missing and were skipped:</p>
          <ul>
            {#each summary.missing as missing, index (`${index}:${missing}`)}
              <li>{missing}</li>
            {/each}
          </ul>
        </div>
      {/if}

      <ul class="summary">
        {#each summary.students as student, index (`${index}:${student.name}`)}
          <li>
            <span>{student.name}</span>
            <span class="muted tabular-nums">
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
        <p class="banner-error" role="alert">{exportError}</p>
      {/if}

      <div class="actions">
        <button type="button" class="btn" onclick={revealExportFolder}>
          Reveal in Finder
        </button>
        <button
          type="button"
          class="btn primary"
          onclick={() => (exportOpen = false)}
        >
          Close
        </button>
      </div>
    {:else}
      <fieldset class="scope">
        <legend>Which students?</legend>
        <label class:disabled={withSelections === 0}>
          <input
            type="radio"
            bind:group={scope}
            value="all"
            disabled={withSelections === 0}
          />
          <span class="tabular-nums">
            Everyone with selected photos ({withSelections})
          </span>
        </label>
        <label class:disabled={readyCount === 0}>
          <input
            type="radio"
            bind:group={scope}
            value="ready"
            disabled={readyCount === 0}
          />
          <span class="tabular-nums">Ready only ({readyCount})</span>
        </label>
        <label class:disabled={doneWithSelections === 0}>
          <input
            type="radio"
            bind:group={scope}
            value="done"
            disabled={doneWithSelections === 0}
          />
          <span class="tabular-nums">
            Marked Done only ({doneWithSelections})
          </span>
        </label>
      </fieldset>

      {#if notReadyInScope > 0}
        <p class="scope-warn" role="status">
          {notReadyInScope} of {selectedScopeCount}
          {selectedScopeCount === 1 ? "student" : "students"} in this export
          {notReadyInScope === 1 ? "is" : "are"} not Ready yet.
        </p>
      {/if}

      <p class="muted hint">
        Each student gets a folder of photos named “Student Name Activity Name
        1.jpg”. Existing folders are merged and files overwritten.
      </p>

      {#if exportError}
        <p class="banner-error" role="alert">{exportError}</p>
      {/if}

      <div class="actions">
        <button
          type="button"
          class="btn"
          disabled={exporting}
          onclick={() => (exportOpen = false)}
        >
          Cancel
        </button>
        <button
          type="button"
          class="btn primary"
          disabled={exporting || selectedScopeCount === 0}
          onclick={runExport}
        >
          {exporting ? "Exporting…" : "Choose folder and export"}
        </button>
      </div>
    {/if}
  </Modal>
{/if}

<style>
  .error-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .actions-head {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .semester-picks {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-top: 0.85rem;
  }

  .content {
    transition: opacity var(--motion) var(--ease);
  }

  .content.reloading {
    opacity: 0.55;
    pointer-events: none;
  }

  .used {
    padding: 0.75rem 1.1rem;
    margin-bottom: 1rem;
  }

  .used-heading-wrap {
    margin: 0;
    font-size: inherit;
    font-weight: inherit;
    letter-spacing: normal;
  }

  .used-toggle {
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
    font-size: 0.9rem;
    line-height: 1;
    transition: transform var(--motion-fast) var(--ease);
  }

  .chevron.open {
    transform: rotate(90deg);
  }

  .used-heading {
    font-size: 1rem;
    font-weight: 700;
  }

  .used-summary {
    font-size: 0.85rem;
    color: var(--muted);
  }

  .used-list {
    list-style: none;
    margin: 0.7rem 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .used-row {
    display: grid;
    grid-template-columns: minmax(0, 1.25fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 0.75rem;
    min-width: 0;
  }

  .used-title {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-width: 0;
  }

  .category {
    flex: none;
    font-size: 0.7rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--ink);
    background: var(--line);
    padding: 0.12rem 0.48rem;
    border-radius: 999px;
  }

  .category[data-category="english"] {
    color: #26486b;
    background: #e5eef6;
  }

  .category[data-category="ib"] {
    color: #5b375e;
    background: #f1e8f2;
  }

  .category[data-category="art"] {
    color: #7c421e;
    background: #f7eae0;
  }

  .used-name {
    font-weight: 600;
    font-size: 0.88rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .used-count {
    flex: none;
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--ink);
    background: var(--surface-2);
    border: 1px solid var(--line-hover);
    border-radius: 999px;
    padding: 0.1rem 0.5rem;
    min-width: 1.7rem;
    text-align: center;
  }

  .used-kids {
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

  .notices p:last-child {
    margin-bottom: 0;
  }

  .notice-actions {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex: none;
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 0.9rem;
  }

  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .search {
    max-width: 260px;
  }

  .status-filters {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    flex-wrap: wrap;
  }

  .pill {
    border: 1px solid var(--border-control);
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
    cursor: pointer;
  }

  .scope label.disabled {
    color: var(--muted);
    opacity: 0.6;
    cursor: not-allowed;
  }

  .scope input {
    width: auto;
    accent-color: var(--accent);
  }

  .scope-warn {
    margin: 0 0 0.75rem;
    padding: 0.55rem 0.75rem;
    border-radius: 10px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 0.84rem;
    font-weight: 600;
  }

  .hint {
    font-size: 0.82rem;
  }

  .folder-name {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.85em;
    background: var(--surface-2);
    padding: 0.08rem 0.35rem;
    border-radius: 6px;
    color: var(--ink);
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
