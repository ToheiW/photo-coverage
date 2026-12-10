<script lang="ts">
  import "../app.css";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { listen, type UnlistenFn } from "@tauri-apps/api/event";
  import { onDestroy, onMount, type Snippet } from "svelte";
  import DropOverlay from "$lib/components/DropOverlay.svelte";
  import SemesterMenu from "$lib/components/SemesterMenu.svelte";
  import KeyboardShortcutsModal from "$lib/components/KeyboardShortcutsModal.svelte";
  import Toast from "$lib/components/Toast.svelte";
  import Tooltip from "$lib/components/Tooltip.svelte";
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
      if (destroyed) return;
      vaultStatus = status;
      if (status.state === "ready") {
        startReadyBindings();
      }
    } catch (cause) {
      if (destroyed) return;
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

    if (!event.metaKey || event.ctrlKey || event.altKey || event.shiftKey)
      return;
    const destination = destinations[event.key];
    if (!destination) return;
    event.preventDefault();
    if (destination !== path) void goto(destination);
  }
</script>

<svelte:window {onkeydown} />

{#if vaultError}
  <main class="vault-error-shell" id="main-content">
    <p class="banner-error" role="alert">{vaultError}</p>
    <button class="btn" type="button" onclick={() => void loadVault()}>
      Retry
    </button>
  </main>
{:else if vaultStatus === null}
  <main class="vault-loading muted" id="main-content" role="status">
    Opening Vault…
  </main>
{:else if vaultStatus.state !== "ready"}
  <VaultGate
    status={vaultStatus}
    onready={handleVaultReady}
    onretry={loadVault}
  />
{:else}
  <a class="skip-link" href="#main-content">Skip to main content</a>

  <header class="topbar">
    <div class="inner">
      <a class="brand" href="/activities">
        <svg
          class="brand-icon"
          width="18"
          height="18"
          viewBox="0 0 1024 1024"
          aria-hidden="true"
        >
          <rect
            x="56"
            y="56"
            width="912"
            height="912"
            rx="204"
            fill="#2f6f5e"
          />
          <circle
            cx="512"
            cy="512"
            r="300"
            fill="none"
            stroke="#f2ead9"
            stroke-width="32"
          />
          <path
            d="M382 524 L474 618 L656 414"
            fill="none"
            stroke="#f2ead9"
            stroke-width="84"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        Photo Coverage
      </a>
      <nav aria-label="Primary">
        <a
          href="/activities"
          class:active={path.startsWith("/activities")}
          aria-current={path.startsWith("/activities") ? "page" : undefined}
        >
          Activities
        </a>
        <a
          href="/inbox"
          class="inbox-link"
          class:active={path.startsWith("/inbox")}
          aria-current={path.startsWith("/inbox") ? "page" : undefined}
        >
          <span>Inbox</span>
          {#if inbox.count > 0}
            <span class="inbox-badge tabular-nums" aria-hidden="true">
              {inbox.count}
            </span>
            <span class="sr-only">
              ({inbox.count} {inbox.count === 1 ? "photo" : "photos"} waiting)
            </span>
          {/if}
        </a>
        <a
          href="/students"
          class:active={path.startsWith("/students")}
          aria-current={path.startsWith("/students") ? "page" : undefined}
        >
          Students
        </a>
        <a
          href="/reports"
          class:active={path.startsWith("/reports")}
          aria-current={path.startsWith("/reports") ? "page" : undefined}
        >
          Reports
        </a>
        <a
          href="/backups"
          class:active={path.startsWith("/backups")}
          aria-current={path.startsWith("/backups") ? "page" : undefined}
        >
          Backups
        </a>
      </nav>
      <div class="right-controls">
        <SemesterMenu />
        <Tooltip text="Keyboard shortcuts (?)">
          <button
            type="button"
            class="help-btn"
            aria-label="Keyboard shortcuts"
            onclick={() => (shortcutsOpen = true)}
          >
            ?
          </button>
        </Tooltip>
      </div>
    </div>
  </header>

  <main class="container" id="main-content" tabindex="-1">
    {#if semesters.error}
      <div class="banner-error global-banner" role="alert">
        <span>{semesters.error}</span>
        <button
          type="button"
          class="error-dismiss"
          aria-label="Dismiss semester error"
          onclick={() => (semesters.error = null)}
        >
          ✕
        </button>
      </div>
    {/if}
    {#if inbox.error && !path.startsWith("/inbox")}
      <div class="banner-error global-banner" role="alert">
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

  <DropOverlay
    visible={draggingToInbox}
    title="Drop photos or folders to add to Inbox"
  />

  <div class="importing-live" aria-live="polite" aria-atomic="true">
    {#if inbox.importing}
      <div class="importing-pill" role="status">
        <span class="importing-spinner" aria-hidden="true"></span>
        <span>Copying photos to Inbox…</span>
      </div>
    {/if}
  </div>

  {#if inbox.importToast}
    <Toast
      message={inbox.importToast.message}
      duration={inbox.importToast.verifiedOriginals.length > 0 ? 0 : 6000}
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
  .skip-link {
    position: fixed;
    top: -100px;
    left: 1rem;
    z-index: 100;
    padding: 0.5rem 0.9rem;
    border-radius: 10px;
    background: var(--ink);
    color: #fff;
    font-size: 0.88rem;
    font-weight: 600;
    text-decoration: none;
    box-shadow: 0 8px 20px rgba(28, 31, 26, 0.25);
  }

  .skip-link:focus {
    top: 0.65rem;
  }

  .topbar {
    position: sticky;
    top: 0;
    z-index: 10;
    background: color-mix(in srgb, var(--bg) 92%, transparent);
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

  .brand-icon {
    flex: none;
    border-radius: 4px;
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
    transition:
      background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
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
    border: 1px solid var(--border-control);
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
    border-color: var(--ink);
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

  main:focus {
    outline: none;
  }

  .global-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 1rem;
  }

  .error-dismiss {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    min-height: 32px;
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

  .importing-live {
    display: contents;
  }

  .importing-pill {
    position: fixed;
    left: 50%;
    bottom: var(--toast-bottom, 1.4rem);
    transform: translateX(-50%);
    z-index: 60;
    display: inline-flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.6rem 1rem;
    border-radius: 12px;
    background: var(--ink);
    color: #fff;
    font-size: 0.85rem;
    font-weight: 600;
    box-shadow: 0 10px 28px rgba(28, 31, 26, 0.3);
  }

  .importing-spinner {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    border: 2px solid rgba(255, 255, 255, 0.3);
    border-top-color: #fff;
    animation: spin 750ms linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
