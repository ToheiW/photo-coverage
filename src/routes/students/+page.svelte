<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api, errorMessage, type Student } from "$lib/api";
  import Avatar from "$lib/components/Avatar.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";
  import StudentForm from "$lib/components/StudentForm.svelte";

  type StatusFilter = "all" | "active" | "inactive";

  let students = $state<Student[]>([]);
  let loading = $state(true);
  let error = $state("");
  let query = $state("");
  let statusFilter = $state<StatusFilter>("all");
  let sort = $state<"asc" | "desc">("asc");
  let formOpen = $state(false);
  let notice = $state("");
  let noticeHiddenByFilter = $state(false);
  let searchInput = $state<HTMLInputElement | null>(null);

  async function reload() {
    try {
      students = await api.listStudents();
      error = "";
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      loading = false;
    }
  }

  async function retry() {
    loading = true;
    error = "";
    await reload();
  }

  onMount(reload);

  function onkeydown(event: KeyboardEvent) {
    if (
      formOpen ||
      document.querySelector('[role="dialog"]') ||
      !event.metaKey ||
      event.ctrlKey ||
      event.altKey ||
      event.shiftKey
    ) {
      return;
    }
    const key = event.key.toLowerCase();
    if (key === "n") {
      event.preventDefault();
      formOpen = true;
    } else if (key === "f" && searchInput) {
      event.preventDefault();
      searchInput.focus();
      searchInput.select();
    }
  }

  let activeCount = $derived(
    students.filter((student) => student.active).length,
  );
  let inactiveCount = $derived(students.length - activeCount);
  let existingNames = $derived(students.map((student) => student.name));
  let isFiltered = $derived(
    query.trim().length > 0 || statusFilter !== "all",
  );

  let visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const filtered = students.filter((student) => {
      if (statusFilter === "active" && !student.active) return false;
      if (statusFilter === "inactive" && student.active) return false;
      if (needle && !student.name.toLowerCase().includes(needle)) return false;
      return true;
    });
    filtered.sort((a, b) => {
      if (a.active !== b.active) return a.active ? -1 : 1;
      return sort === "asc"
        ? a.name.localeCompare(b.name)
        : b.name.localeCompare(a.name);
    });
    return filtered;
  });

  async function clearSearch() {
    query = "";
    noticeHiddenByFilter = false;
    await tick();
    searchInput?.focus();
  }

  async function clearAllFilters() {
    query = "";
    statusFilter = "all";
    noticeHiddenByFilter = false;
    await tick();
    searchInput?.focus();
  }

  function handleSaved(
    created: Student,
    options?: { keepOpen?: boolean },
  ) {
    const needle = query.trim().toLowerCase();
    const matchesQuery =
      !needle || created.name.toLowerCase().includes(needle);
    const matchesStatus =
      statusFilter === "all" ||
      (statusFilter === "active" && created.active) ||
      (statusFilter === "inactive" && !created.active);
    const hidden = !matchesQuery || !matchesStatus;

    noticeHiddenByFilter = hidden;
    notice = hidden
      ? `Added ${created.name} (hidden by current filter).`
      : `Added ${created.name}.`;

    if (!options?.keepOpen) {
      formOpen = false;
    }
    void reload();
  }
</script>

<svelte:window {onkeydown} />

<div class="page-head">
  <div>
    <h1>Students</h1>
    <p class="muted subtitle">
      Shared across all semesters
      {#if loading}
        · Loading students…
      {:else if !(error && students.length === 0)}
        · <span class="tabular-nums">{activeCount} active of {students.length}</span>
      {/if}
    </p>
  </div>
  <div class="actions">
    <button
      class="btn primary"
      type="button"
      title="New student (⌘N)"
      aria-keyshortcuts="Meta+N"
      onclick={() => (formOpen = true)}
    >
      <span>New student</span>
      <kbd class="btn-kbd" aria-hidden="true">⌘N</kbd>
    </button>
  </div>
</div>

<StatusNotice
  message={notice}
  duration={noticeHiddenByFilter ? 0 : 5000}
  ondismiss={() => {
    notice = "";
    noticeHiddenByFilter = false;
  }}
>
  {#snippet actions()}
    {#if noticeHiddenByFilter}
      <button
        type="button"
        class="btn small"
        onclick={clearAllFilters}
      >
        Show all students
      </button>
    {/if}
  {/snippet}
</StatusNotice>

{#if error && students.length > 0}
  <div class="banner-error error-banner-row" role="alert">
    <span>{error}</span>
    <button type="button" class="btn small" onclick={retry}>Retry</button>
  </div>
{/if}

{#if loading}
  <p class="muted" role="status">Loading students…</p>
{:else if error && students.length === 0}
  <div class="card error-state" role="alert">
    <p class="error-title">Couldn’t load students</p>
    <p class="muted">{error}</p>
    <button class="btn primary" type="button" onclick={retry}>Retry</button>
  </div>
{:else if students.length === 0}
  <div class="empty">
    <p>No students yet.</p>
    <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
      Add the first student
    </button>
  </div>
{:else}
  <div class="toolbar">
    <div class="search-wrap">
      <label class="sr-only" for="student-search">
        Search students by name
      </label>
      <input
        id="student-search"
        class="search"
        class:has-kbd={!query}
        type="search"
        placeholder="Search by name"
        title="Search by name (⌘F)"
        aria-keyshortcuts="Meta+F"
        bind:this={searchInput}
        bind:value={query}
      />
      {#if !query}
        <kbd class="search-kbd" aria-hidden="true">⌘F</kbd>
      {/if}
    </div>

    <div class="status-filter" role="group" aria-label="Filter by status">
      <button
        type="button"
        class="filter-btn"
        class:active={statusFilter === "all"}
        aria-pressed={statusFilter === "all"}
        onclick={() => (statusFilter = "all")}
      >
        All <span class="count tabular-nums">{students.length}</span>
      </button>
      <button
        type="button"
        class="filter-btn"
        class:active={statusFilter === "active"}
        aria-pressed={statusFilter === "active"}
        onclick={() => (statusFilter = "active")}
      >
        Active <span class="count tabular-nums">{activeCount}</span>
      </button>
      <button
        type="button"
        class="filter-btn"
        class:active={statusFilter === "inactive"}
        aria-pressed={statusFilter === "inactive"}
        onclick={() => (statusFilter = "inactive")}
      >
        Inactive <span class="count tabular-nums">{inactiveCount}</span>
      </button>
    </div>

    <label class="sort">
      <span class="muted">Sort</span>
      <select bind:value={sort}>
        <option value="asc">Name (A–Z)</option>
        <option value="desc">Name (Z–A)</option>
      </select>
    </label>
  </div>

  <div class="filter-status" aria-live="polite" aria-atomic="true">
    {#if isFiltered}
      <p class="muted filter-count tabular-nums">
        Showing {visible.length} of {students.length}
        {students.length === 1 ? "student" : "students"}
      </p>
    {/if}
  </div>

  {#if visible.length === 0}
    <div class="empty">
      {#if query.trim() && statusFilter !== "all"}
        <p>
          No {statusFilter} students match “{query.trim()}”.
        </p>
        <div class="empty-actions">
          <button type="button" class="btn" onclick={clearSearch}>
            Clear search
          </button>
          <button type="button" class="btn primary" onclick={clearAllFilters}>
            Show all students
          </button>
        </div>
      {:else if query.trim()}
        <p>No students match “{query.trim()}”.</p>
        <div class="empty-actions">
          <button type="button" class="btn" onclick={clearSearch}>
            Clear search
          </button>
        </div>
      {:else}
        <p>No {statusFilter} students.</p>
        <div class="empty-actions">
          <button type="button" class="btn" onclick={clearAllFilters}>
            Show all students
          </button>
        </div>
      {/if}
    </div>
  {:else}
    <ul class="card list">
      {#each visible as student (student.id)}
        <li>
          <a
            class="person"
            class:is-inactive={!student.active}
            href={`/students/${student.id}`}
          >
            <Avatar
              name={student.name}
              picturePath={student.picturePath}
              size={40}
              decorative
              inactive={!student.active}
            />
            <span class="name">{student.name}</span>
            {#if !student.active}
              <span class="inactive">Inactive</span>
            {/if}
            <span class="chevron" aria-hidden="true">›</span>
          </a>
        </li>
      {/each}
    </ul>
  {/if}
{/if}

{#if formOpen}
  <StudentForm
    {existingNames}
    allowAddAnother
    onclose={() => (formOpen = false)}
    onsaved={handleSaved}
  />
{/if}

<style>
  .subtitle {
    margin: 0;
  }

  .btn-kbd {
    font-family: inherit;
    font-size: 0.72rem;
    font-weight: 600;
    line-height: 1;
    padding: 0.16rem 0.36rem;
    border-radius: 5px;
    background: rgba(255, 255, 255, 0.18);
    color: inherit;
  }

  .error-banner-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    flex-wrap: wrap;
    margin-bottom: 1rem;
  }

  .error-state {
    text-align: center;
    padding: 2.25rem 1.5rem;
    border-color: var(--danger-line);
    background: var(--danger-soft);
  }

  .error-title {
    margin: 0 0 0.3rem;
    font-weight: 700;
    color: var(--danger);
  }

  .error-state .muted {
    margin: 0 0 1rem;
    color: var(--ink);
  }

  .toolbar {
    display: flex;
    align-items: flex-end;
    flex-wrap: wrap;
    gap: 0.75rem;
    margin-bottom: 0.75rem;
  }

  .search-wrap {
    position: relative;
    flex: 1 1 220px;
    max-width: 320px;
  }

  .search {
    min-height: 2.4rem;
  }

  .search.has-kbd {
    padding-right: 2.6rem;
  }

  .search-kbd {
    position: absolute;
    right: 0.55rem;
    top: 50%;
    transform: translateY(-50%);
    pointer-events: none;
    font-family: inherit;
    font-size: 0.72rem;
    font-weight: 600;
    line-height: 1;
    padding: 0.18rem 0.35rem;
    border-radius: 5px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    color: var(--muted);
  }

  .status-filter {
    display: inline-flex;
    align-items: stretch;
    min-height: 2.4rem;
    padding: 0.18rem;
    border: 1px solid var(--border-control);
    border-radius: 10px;
    background: var(--surface-2);
    gap: 0.15rem;
  }

  .filter-btn {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    border: none;
    background: transparent;
    color: var(--muted);
    font-size: 0.84rem;
    font-weight: 600;
    padding: 0.25rem 0.6rem;
    border-radius: 7px;
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .filter-btn:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.05);
  }

  .filter-btn.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 2px rgba(34, 38, 31, 0.08);
  }

  .filter-btn .count {
    font-size: 0.76rem;
    color: var(--muted);
  }

  .filter-btn.active .count {
    color: var(--accent-dark);
  }

  .sort {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    margin-left: auto;
  }

  .sort span {
    font-size: 0.72rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .sort select {
    width: auto;
    min-height: 2.4rem;
    padding: 0.42rem 2rem 0.42rem 0.65rem;
    font-size: 0.85rem;
  }

  .filter-status {
    min-height: 0;
  }

  .filter-count {
    margin: 0 0 0.6rem;
  }

  .empty-actions {
    display: flex;
    justify-content: center;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.85rem;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .list li + li {
    border-top: 1px solid var(--line);
  }

  .person {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    padding: 0.65rem 1rem;
    text-decoration: none;
    transition: background var(--motion-fast) var(--ease);
  }

  .list li:first-child .person {
    border-top-left-radius: calc(var(--radius) - 1px);
    border-top-right-radius: calc(var(--radius) - 1px);
  }

  .list li:last-child .person {
    border-bottom-left-radius: calc(var(--radius) - 1px);
    border-bottom-right-radius: calc(var(--radius) - 1px);
  }

  .person:hover {
    background: var(--surface-2);
  }

  .person:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -2px;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
    font-weight: 600;
    font-size: 0.95rem;
  }

  .person.is-inactive .name {
    color: var(--muted);
    font-weight: 500;
  }

  .inactive {
    flex: none;
    font-size: 0.75rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.12rem 0.5rem;
    border-radius: 999px;
  }

  .chevron {
    flex: none;
    color: var(--muted);
    font-size: 1.2rem;
  }
</style>
