<script lang="ts">
  import { onMount } from "svelte";
  import { api, errorMessage, type Student } from "$lib/api";
  import Avatar from "$lib/components/Avatar.svelte";
  import StudentForm from "$lib/components/StudentForm.svelte";

  let students = $state<Student[]>([]);
  let loading = $state(true);
  let error = $state("");
  let query = $state("");
  let sort = $state<"asc" | "desc">("asc");
  let formOpen = $state(false);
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
    } else if (key === "f") {
      event.preventDefault();
      searchInput?.focus();
      searchInput?.select();
    }
  }

  let visible = $derived.by(() => {
    const needle = query.trim().toLowerCase();
    const filtered = needle
      ? students.filter((student) => student.name.toLowerCase().includes(needle))
      : [...students];
    filtered.sort((a, b) =>
      sort === "asc"
        ? a.name.localeCompare(b.name)
        : b.name.localeCompare(a.name),
    );
    return filtered;
  });
</script>

<svelte:window {onkeydown} />

<div class="page-head">
  <div>
    <h1>Students</h1>
    <p class="muted">
      {students.filter((student) => student.active).length} active of
      {students.length}
    </p>
  </div>
  <div class="actions">
    <button
      class="btn primary"
      type="button"
      title="New student (⌘N)"
      onclick={() => (formOpen = true)}
    >
      New student
    </button>
  </div>
</div>

{#if error}
  <p class="banner-error">{error}</p>
{/if}

{#if loading}
  <p class="muted">Loading…</p>
{:else if students.length === 0}
  <div class="empty">
    <p>No students yet.</p>
    <button class="btn primary" type="button" onclick={() => (formOpen = true)}>
      Add the first student
    </button>
  </div>
{:else}
  <div class="toolbar">
    <input
      class="search"
      type="search"
      placeholder="Search by name"
      title="Search by name (⌘F)"
      bind:this={searchInput}
      bind:value={query}
    />
    <label class="sort">
      <span class="muted">Sort</span>
      <select bind:value={sort}>
        <option value="asc">Name (A–Z)</option>
        <option value="desc">Name (Z–A)</option>
      </select>
    </label>
  </div>

  {#if visible.length === 0}
    <div class="empty">No students match “{query}”.</div>
  {:else}
    <ul class="card list">
      {#each visible as student (student.id)}
        <li>
          <a class="person" href={`/students/${student.id}`}>
            <Avatar
              name={student.name}
              picturePath={student.picturePath}
              size={40}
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
    onclose={() => (formOpen = false)}
    onsaved={() => {
      formOpen = false;
      reload();
    }}
  />
{/if}

<style>
  .toolbar {
    display: flex;
    align-items: flex-end;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }

  .search {
    max-width: 320px;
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
    padding: 0.42rem 0.6rem;
    font-size: 0.85rem;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow: hidden;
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
  }

  .person:hover {
    background: var(--surface-2);
  }

  .name {
    flex: 1;
    font-weight: 600;
    font-size: 0.95rem;
  }

  .inactive {
    font-size: 0.66rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--warn);
    background: var(--warn-soft);
    padding: 0.1rem 0.45rem;
    border-radius: 999px;
  }

  .chevron {
    color: var(--muted);
    font-size: 1.2rem;
  }
</style>
