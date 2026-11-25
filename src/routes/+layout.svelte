<script lang="ts">
  import "../app.css";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, type Snippet } from "svelte";
  import SemesterMenu from "$lib/components/SemesterMenu.svelte";
  import { semesters } from "$lib/semesters.svelte";

  let { children }: { children: Snippet } = $props();

  let path = $derived(page.url.pathname);

  const destinations: Record<string, string> = {
    "1": "/activities",
    "2": "/students",
    "3": "/reports",
    "4": "/backups",
  };

  onMount(() => {
    void semesters.load();
  });

  function onkeydown(event: KeyboardEvent) {
    if (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
    // A dialog owns the keyboard while it is open.
    if (document.querySelector('[role="dialog"]')) return;
    const destination = destinations[event.key];
    if (!destination) return;
    event.preventDefault();
    if (destination !== path) void goto(destination);
  }
</script>

<svelte:window {onkeydown} />

<header class="topbar">
  <div class="inner">
    <a class="brand" href="/">
      <span class="mark" aria-hidden="true">◉</span>
      Photo Coverage
    </a>
    <nav>
      <a href="/activities" class:active={path.startsWith("/activities")}>
        Activities
      </a>
      <a href="/students" class:active={path.startsWith("/students")}>
        Students
      </a>
      <a href="/reports" class:active={path.startsWith("/reports")}>
        Reports
      </a>
      <a href="/backups" class:active={path.startsWith("/backups")}>
        Backups
      </a>
    </nav>
    <SemesterMenu />
  </div>
</header>

<main class="container">
  {@render children()}
</main>

<style>
  .topbar {
    position: sticky;
    top: 0;
    z-index: 10;
    background: rgba(244, 241, 234, 0.92);
    backdrop-filter: blur(10px);
    border-bottom: 1px solid var(--line);
  }

  .inner {
    max-width: 1120px;
    margin: 0 auto;
    padding: 0.7rem 2rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
  }

  .brand {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    font-weight: 700;
    text-decoration: none;
    font-size: 0.98rem;
  }

  .mark {
    color: var(--accent);
    font-size: 1rem;
  }

  nav {
    display: flex;
    gap: 0.25rem;
  }

  nav a {
    padding: 0.35rem 0.75rem;
    border-radius: 999px;
    text-decoration: none;
    font-size: 0.88rem;
    font-weight: 600;
    color: var(--muted);
  }

  nav a:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.05);
  }

  nav a.active {
    color: var(--accent-dark);
    background: var(--accent-soft);
  }
</style>
