<script lang="ts">
  import "../app.css";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { onMount, type Snippet } from "svelte";
  import SemesterMenu from "$lib/components/SemesterMenu.svelte";
  import KeyboardShortcutsModal from "$lib/components/KeyboardShortcutsModal.svelte";
  import VaultGate from "$lib/components/VaultGate.svelte";
  import { api, errorMessage, type VaultStatus } from "$lib/api";
  import { semesters } from "$lib/semesters.svelte";
  import { isTypingTarget } from "$lib/utils";

  let { children }: { children: Snippet } = $props();

  let path = $derived(page.url.pathname);
  let shortcutsOpen = $state(false);
  let vaultStatus = $state<VaultStatus | null>(null);
  let vaultError = $state("");

  const destinations: Record<string, string> = {
    "1": "/activities",
    "2": "/students",
    "3": "/reports",
    "4": "/backups",
  };

  async function loadVault() {
    vaultError = "";
    try {
      const status = await api.getVaultStatus();
      vaultStatus = status;
      if (status.state === "ready") {
        void semesters.load();
      }
    } catch (cause) {
      vaultError = errorMessage(cause);
    }
  }

  function handleVaultReady(next: VaultStatus) {
    vaultStatus = next;
    if (next.state === "ready") {
      void semesters.load();
    }
  }

  onMount(() => {
    void loadVault();
  });

  function onkeydown(event: KeyboardEvent) {
    if (vaultStatus?.state !== "ready") return;
    // A dialog owns the keyboard while it is open.
    if (document.querySelector('[role="dialog"]')) return;

    if (
      event.key === "?" &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey &&
      !isTypingTarget(event.target)
    ) {
      event.preventDefault();
      shortcutsOpen = true;
      return;
    }

    if (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
    const destination = destinations[event.key];
    if (!destination) return;
    event.preventDefault();
    if (destination !== path) void goto(destination);
  }
</script>

<svelte:window {onkeydown} />

{#if vaultError}
  <div class="vault-error-shell">
    <p class="banner-error">{vaultError}</p>
    <button class="btn" type="button" onclick={() => void loadVault()}>
      Retry
    </button>
  </div>
{:else if vaultStatus === null}
  <div class="vault-loading muted">Opening Vault…</div>
{:else if vaultStatus.state !== "ready"}
  <VaultGate status={vaultStatus} onready={handleVaultReady} />
{:else}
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
      <div class="right-controls">
        <SemesterMenu />
        <button
          type="button"
          class="help-btn"
          aria-label="Keyboard shortcuts"
          title="Keyboard shortcuts (?)"
          onclick={() => (shortcutsOpen = true)}
        >
          ?
        </button>
      </div>
    </div>
  </header>

  <main class="container">
    {@render children()}
  </main>

  {#if shortcutsOpen}
    <KeyboardShortcutsModal onclose={() => (shortcutsOpen = false)} />
  {/if}
{/if}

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

  .right-controls {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }

  .help-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 1.85rem;
    height: 1.85rem;
    padding: 0;
    border-radius: 999px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    font-size: 0.85rem;
    font-weight: 700;
    cursor: pointer;
    transition:
      background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease);
  }

  .help-btn:hover {
    color: var(--ink);
    border-color: #cfc9ba;
    background: var(--surface-2);
  }

  .vault-loading,
  .vault-error-shell {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    padding: 2rem;
  }
</style>
