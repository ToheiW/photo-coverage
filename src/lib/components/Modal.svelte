<script module lang="ts">
  let nextModalId = 0;
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import {
    getFocusable,
    isTopmostDialog,
    portal,
    trapDialogTab,
  } from "$lib/dialog";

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

  const titleId = `modal-title-${++nextModalId}`;

  const INPUT_SELECTOR = [
    "input:not([disabled]):not([type='hidden'])",
    "select:not([disabled])",
    "textarea:not([disabled])",
  ].join(", ");

  let sheet = $state<HTMLElement | null>(null);
  let body = $state<HTMLElement | null>(null);
  let pointerStartedInside = false;

  function focusInitial() {
    if (!sheet) return;
    const auto = sheet.querySelector<HTMLElement>("[autofocus]");
    if (auto && !auto.hasAttribute("disabled") && !auto.hasAttribute("hidden")) {
      auto.focus();
      return;
    }
    const firstInput = body?.querySelector<HTMLElement>(INPUT_SELECTOR);
    if (
      firstInput &&
      !firstInput.hasAttribute("hidden") &&
      firstInput.closest("[hidden]") === null
    ) {
      firstInput.focus();
      return;
    }
    const target = getFocusable(body)[0] ?? getFocusable(sheet)[0] ?? sheet;
    target.focus();
  }

  function modalPortal(node: HTMLElement) {
    const inertSiblings: HTMLElement[] = [];
    for (const child of Array.from(document.body.children)) {
      if (
        child instanceof HTMLElement &&
        child !== node &&
        !child.hasAttribute("inert") &&
        child.tagName !== "SCRIPT" &&
        child.tagName !== "STYLE"
      ) {
        child.setAttribute("inert", "");
        inertSiblings.push(child);
      }
    }
    const portalHandle = portal(node, focusInitial);
    return {
      destroy() {
        for (const child of inertSiblings) {
          child.removeAttribute("inert");
        }
        portalHandle.destroy();
      },
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (!isTopmostDialog(sheet)) return;

    if (event.key === "Escape") {
      if (dismissible) onclose();
      return;
    }

    trapDialogTab(event, sheet);
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="backdrop"
  role="presentation"
  onpointerdown={(event) => {
    pointerStartedInside = event.target !== event.currentTarget;
  }}
  onclick={(event) => {
    const startedInside = pointerStartedInside;
    pointerStartedInside = false;
    if (dismissible && !startedInside && event.target === event.currentTarget) {
      onclose();
    }
  }}
  use:modalPortal
>
  <div
    class="sheet"
    bind:this={sheet}
    role="dialog"
    aria-modal="true"
    aria-labelledby={titleId}
    tabindex="-1"
    style={`max-width:${width}px`}
    onclick={(event) => event.stopPropagation()}
  >
    <header>
      <h2 id={titleId}>{title}</h2>
      {#if dismissible}
        <button
          class="close"
          type="button"
          onclick={onclose}
          aria-label="Close"
        >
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
    gap: 0.75rem;
    padding: 1.1rem 1.35rem 0.6rem;
    flex: none;
  }

  .close {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    min-height: 32px;
    border: none;
    background: transparent;
    font-size: 0.95rem;
    color: var(--muted);
    cursor: pointer;
    padding: 0.25rem;
    border-radius: 8px;
    flex: none;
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
