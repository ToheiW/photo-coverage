<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    onclose,
    children,
    width = 520,
    dismissible = true,
  }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    width?: number;
    dismissible?: boolean;
  } = $props();

  const FOCUSABLE_SELECTOR = [
    "a[href]",
    "button:not([disabled])",
    "input:not([disabled]):not([type='hidden'])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    "[tabindex]:not([tabindex='-1'])",
  ].join(", ");

  const INPUT_SELECTOR = [
    "input:not([disabled]):not([type='hidden'])",
    "select:not([disabled])",
    "textarea:not([disabled])",
  ].join(", ");

  let sheet = $state<HTMLElement | null>(null);
  let body = $state<HTMLElement | null>(null);

  function getFocusable(root: HTMLElement | null): HTMLElement[] {
    if (!root) return [];
    return Array.from(root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
      (el) => !el.hasAttribute("hidden") && el.closest("[hidden]") === null,
    );
  }

  function focusInitial() {
    if (!sheet) return;
    const auto = sheet.querySelector<HTMLElement>("[autofocus]");
    if (auto && !auto.hasAttribute("disabled") && !auto.hasAttribute("hidden")) {
      auto.focus();
      return;
    }
    const firstInput = body?.querySelector<HTMLElement>(INPUT_SELECTOR);
    if (firstInput && !firstInput.hasAttribute("hidden") && firstInput.closest("[hidden]") === null) {
      firstInput.focus();
      return;
    }
    const target = getFocusable(body)[0] ?? getFocusable(sheet)[0] ?? sheet;
    target.focus();
  }

  function isTopmostDialog(): boolean {
    if (!sheet) return false;
    const dialogs = document.querySelectorAll('[role="dialog"]');
    return dialogs[dialogs.length - 1] === sheet;
  }

  function onkeydown(event: KeyboardEvent) {
    if (!isTopmostDialog()) return;

    if (event.key === "Escape") {
      if (dismissible) onclose();
      return;
    }

    if (event.key !== "Tab" || !sheet) return;

    const focusable = getFocusable(sheet);
    if (focusable.length === 0) {
      event.preventDefault();
      sheet.focus();
      return;
    }

    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    const active = document.activeElement;

    if (event.shiftKey) {
      if (active === first || active === sheet || !sheet.contains(active)) {
        event.preventDefault();
        last.focus();
      }
    } else if (active === last || !sheet.contains(active)) {
      event.preventDefault();
      first.focus();
    }
  }

  // The sheet is moved to <body> so a transformed, blurred or clipped ancestor
  // (the top bar uses backdrop-filter) cannot become the containing block for
  // the fixed overlay and cut the dialog off.
  function portal(node: HTMLElement) {
    const previousFocus =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    document.body.appendChild(node);
    focusInitial();
    return {
      destroy() {
        node.remove();
        if (previousFocus && previousFocus.isConnected) {
          previousFocus.focus();
        }
      },
    };
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="backdrop"
  role="presentation"
  onclick={() => {
    if (dismissible) onclose();
  }}
  use:portal
>
  <div
    class="sheet"
    bind:this={sheet}
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    style={`max-width:${width}px`}
    onclick={(event) => event.stopPropagation()}
  >
    <header>
      <h2>{title}</h2>
      {#if dismissible}
        <button class="close" type="button" onclick={onclose} aria-label="Close">
          ✕
        </button>
      {/if}
    </header>
    <div class="body" bind:this={body}>
      {@render children()}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(28, 31, 26, 0.42);
    display: flex;
    align-items: flex-start;
    justify-content: center;
    overflow-y: auto;
    padding: 1.5rem 1.25rem;
    z-index: 50;
    animation: backdrop-in var(--motion-fast) var(--ease);
  }

  .sheet {
    margin: auto;
    display: flex;
    flex-direction: column;
    width: 100%;
    max-height: calc(100vh - 3rem);
    max-height: calc(100dvh - 3rem);
    min-height: 0;
    background: var(--surface);
    border-radius: 18px;
    box-shadow: 0 24px 60px rgba(28, 31, 26, 0.28);
    animation: dialog-in var(--motion) var(--ease);
  }

  .sheet:focus {
    outline: none;
  }

  @keyframes backdrop-in {
    from {
      opacity: 0;
    }
  }

  @keyframes dialog-in {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.985);
    }
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 1.1rem 1.35rem 0.6rem;
    flex: none;
  }

  .close {
    border: none;
    background: transparent;
    font-size: 0.95rem;
    color: var(--muted);
    cursor: pointer;
    padding: 0.3rem;
    border-radius: 8px;
  }

  .close:hover {
    background: rgba(34, 38, 31, 0.06);
    color: var(--ink);
  }

  .body {
    padding: 0.35rem 1.35rem 1.35rem;
    overflow-y: auto;
    overscroll-behavior: contain;
    min-height: 0;
  }
</style>
