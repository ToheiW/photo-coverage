<script lang="ts">
  import type { Snippet } from "svelte";

  const DEFAULT_DURATION_MS = 5000;

  let {
    message,
    ondismiss,
    duration = DEFAULT_DURATION_MS,
    actions,
  }: {
    message: string;
    ondismiss: () => void;
    duration?: number;
    actions?: Snippet;
  } = $props();

  let hovered = $state(false);
  let focused = $state(false);
  let noticeEl = $state<HTMLElement | null>(null);
  let remainingMs = DEFAULT_DURATION_MS;
  let lastMessageKey = "";

  $effect(() => {
    const key = `${message}\0${duration}`;
    if (key !== lastMessageKey) {
      lastMessageKey = key;
      remainingMs = duration;
    }

    if (!message || duration <= 0) return;
    if (hovered || focused) return;

    const wait = Math.max(0, remainingMs);
    const startedAt = Date.now();
    const timer = setTimeout(() => {
      remainingMs = 0;
      ondismiss();
    }, wait);

    return () => {
      clearTimeout(timer);
      remainingMs = Math.max(0, remainingMs - (Date.now() - startedAt));
    };
  });

  function handleFocusOut(event: FocusEvent) {
    if (
      event.relatedTarget instanceof Node &&
      noticeEl?.contains(event.relatedTarget)
    ) {
      return;
    }
    focused = false;
  }
</script>

<div class="status-notice-live" aria-live="polite" aria-atomic="true">
  {#if message}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="banner-notice status-notice"
      role="status"
      bind:this={noticeEl}
      onpointerenter={() => (hovered = true)}
      onpointerleave={() => (hovered = false)}
      onfocusin={() => (focused = true)}
      onfocusout={handleFocusOut}
    >
      <span class="status-notice-text">{message}</span>
      <span class="status-notice-controls">
        {#if actions}
          {@render actions()}
        {/if}
        <button
          type="button"
          class="status-notice-close"
          aria-label="Dismiss notice"
          onclick={ondismiss}
        >
          ✕
        </button>
      </span>
    </div>
  {/if}
</div>

<style>
  .status-notice-live {
    display: contents;
  }

  .status-notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0 0 0.75rem;
  }

  .status-notice-text {
    min-width: 0;
  }

  .status-notice-controls {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
  }

  .status-notice-close {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    min-height: 32px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 0.82rem;
    line-height: 1;
    cursor: pointer;
    opacity: 0.78;
    transition:
      opacity var(--motion-fast) var(--ease),
      background var(--motion-fast) var(--ease);
  }

  .status-notice-close:hover {
    opacity: 1;
    background: rgba(36, 89, 75, 0.12);
  }
</style>
