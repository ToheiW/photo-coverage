<script lang="ts">
  import "../app.css";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount, type Snippet } from "svelte";
  import SemesterMenu from "$lib/components/SemesterMenu.svelte";
  import KeyboardShortcutsModal from "$lib/components/KeyboardShortcutsModal.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import VaultGate from "$lib/components/VaultGate.svelte";
  import { api, errorMessage, type VaultStatus } from "$lib/api";
  import { onFileDrop } from "$lib/dragDrop";
  import { inbox } from "$lib/inbox.svelte";
  import { semesters } from "$lib/semesters.svelte";
  import { isTypingTarget } from "$lib/utils";

  let { children }: { children: Snippet } = $props();

  let path = $derived(page.url.pathname);
  let shortcutsOpen = $state(false);
  let vaultStatus = $state<VaultStatus | null>(null);
  let vaultError = $state("");
  let draggingToInbox = $state(false);

  const destinations: Record<string, string> = {
    "1": "/activities",
    "2": "/inbox",
    "3": "/students",
    "4": "/reports",
    "5": "/backups",
  };

  let readyCleanups: Array<() => void> = [];
  let destroyed = false;

  function teardownReadyBindings() {
    for (const fn of readyCleanups) {
      fn();
    }
    readyCleanups = [];
    draggingToInbox = false;
  }

  function startReadyBindings() {
    teardownReadyBindings();
    void semesters.load();
    void inbox.load();

    const stopDrop = onFileDrop((type, paths) => {
      if (document.querySelector('[role="dialog"]')) {
        draggingToInbox = false;
        return;
      }
      if (type === "enter" || type === "over") {
        draggingToInbox = true;
      } else if (type === "leave") {
        draggingToInbox = false;
      } else {
        draggingToInbox = false;
        if (paths.length > 0) void inbox.importPaths(paths);
      }
    });
    readyCleanups.push(stopDrop);

    let disposed = false;
    const unlisteners: UnlistenFn[] = [];
    readyCleanups.push(() => {
      disposed = true;
      for (const unlisten of unlisteners) unlisten();
    });

    void listen("inbox-changed", () => {
      void inbox.load();
    })
      .then((unlisten) => {
        if (disposed || destroyed) unlisten();
        else unlisteners.push(unlisten);
      })
      .catch(() => {});

    void listen<string[]>("dock-drop", (event) => {
      if (Array.isArray(event.payload) && event.payload.length > 0) {
        void inbox.importPaths(event.payload);
      }
    })
      .then((unlisten) => {
        if (disposed || destroyed) {
          unlisten();
          return;
        }
        unlisteners.push(unlisten);
        // Drain cold-launch Dock drops only after the live listener is
        // attached so frontend_ready never flips before listen() resolves.
        void api
          .takePendingDockDrops()
          .then((pending) => {
            if (!disposed && !destroyed && pending.length > 0) {
              void inbox.importPaths(pending);
            }
          })
          .catch(() => {});
      })
      .catch(() => {});
  }

  async function loadVault() {
    vaultError = "";
    try {
      const status = await api.getVaultStatus();
      vaultStatus = status;
      if (status.state === "ready") {
        startReadyBindings();
      }
    } catch (cause) {
      vaultError = errorMessage(cause);
    }
  }

  function handleVaultReady(next: VaultStatus) {
    vaultStatus = next;
    if (next.state === "ready") {
      startReadyBindings();
    }
  }

  onMount(() => {
    void loadVault();
  });

  onDestroy(() => {
    destroyed = true;
    teardownReadyBindings();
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
        <a href="/inbox" class="inbox-link" class:active={path.startsWith("/inbox")}>
          <span>Inbox</span>
          {#if inbox.count > 0}
            <span class="inbox-badge" aria-label={`${inbox.count} untriaged`}>
              {inbox.count}
            </span>
          {/if}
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
    {#if inbox.error && !path.startsWith("/inbox")}
      <div class="banner-error global-inbox-error" role="alert">
        <span>{inbox.error}</span>
        <button
          type="button"
          class="error-dismiss"
          aria-label="Dismiss error"
          onclick={() => inbox.dismissError()}
        >
          ✕
        </button>
      </div>
    {/if}
    {@render children()}
  </main>

  {#if draggingToInbox}
    <div class="inbox-drop-overlay" aria-live="polite">
      <div class="inbox-drop-card">
        <strong>Drop photos or folders to add to Inbox</strong>
        <span>Originals stay untouched on disk.</span>
      </div>
    </div>
  {/if}

  {#if inbox.importToast}
    <Toast
      message={inbox.importToast.message}
      actionLabel={inbox.importToast.verifiedOriginals.length > 0
        ? inbox.trashingOriginals
          ? "Moving…"
          : "Move originals to Trash"
        : undefined}
      actionDisabled={inbox.trashingOriginals}
      onaction={inbox.importToast.verifiedOriginals.length > 0
        ? () => void inbox.trashOriginals()
        : undefined}
      ondismiss={() => inbox.dismissToast()}
    />
  {/if}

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

  nav a.inbox-link {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
  }

  .inbox-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 1.25rem;
    height: 1.25rem;
    padding: 0 0.35rem;
    border-radius: 999px;
    background: var(--accent);
    color: #fff;
    font-size: 0.72rem;
    font-weight: 700;
    line-height: 1;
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

  .inbox-drop-overlay {
    position: fixed;
    inset: 0;
    z-index: 40;
    pointer-events: none;
    background: rgba(34, 38, 31, 0.16);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 2rem;
  }

  .inbox-drop-card {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.25rem;
    padding: 1.4rem 2rem;
    border-radius: 16px;
    border: 2px dashed var(--accent);
    background: rgba(244, 241, 234, 0.96);
    color: var(--ink);
    box-shadow: 0 16px 40px rgba(28, 31, 26, 0.18);
  }

  .inbox-drop-card span {
    font-size: 0.85rem;
    color: var(--muted);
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

  .global-inbox-error {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }

  .error-dismiss {
    border: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
    padding: 0.15rem 0.35rem;
    border-radius: 6px;
  }

  .error-dismiss:hover {
    background: rgba(171, 67, 43, 0.12);
  }
</style>
