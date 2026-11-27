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

  $effect(() => {
    if (!message) return;
    const timer = setTimeout(() => {
      ondismiss();
    }, duration);
    return () => clearTimeout(timer);
  });
</script>

{#if message}
  <div class="banner-notice status-notice" role="status" aria-live="polite">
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

<style>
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
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 0.8rem;
    line-height: 1;
    cursor: pointer;
    opacity: 0.75;
  }

  .status-notice-close:hover {
    opacity: 1;
    background: rgba(36, 89, 75, 0.12);
  }
</style>
