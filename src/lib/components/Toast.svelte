<script lang="ts">
  const DEFAULT_DURATION_MS = 6000;

  let {
    message,
    actionLabel,
    actionDisabled = false,
    onaction,
    ondismiss,
    duration = DEFAULT_DURATION_MS,
    bottomOffset,
  }: {
    message: string;
    actionLabel?: string;
    actionDisabled?: boolean;
    onaction?: () => void;
    ondismiss: () => void;
    duration?: number;
    bottomOffset?: string;
  } = $props();

  let hovered = $state(false);
  let focused = $state(false);
  let toastEl = $state<HTMLElement | null>(null);
  let remainingMs = DEFAULT_DURATION_MS;
  let lastMessageKey = "";

  $effect(() => {
    const key = `${message}\0${duration}`;
    if (key !== lastMessageKey) {
      lastMessageKey = key;
      remainingMs = duration;
    }

    if (!message || duration <= 0) return;
    if (hovered || focused || actionDisabled) return;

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
      toastEl?.contains(event.relatedTarget)
    ) {
      return;
    }
    focused = false;
  }
</script>

<div class="toast-live" aria-live="polite" aria-atomic="true">
  {#if message}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="toast"
      role="status"
      bind:this={toastEl}
      style={bottomOffset ? `--toast-offset:${bottomOffset}` : undefined}
      onpointerenter={() => (hovered = true)}
      onpointerleave={() => (hovered = false)}
      onfocusin={() => (focused = true)}
      onfocusout={handleFocusOut}
    >
      <span class="toast-text">{message}</span>
      {#if actionLabel && onaction}
        <button
          type="button"
          class="toast-action"
          disabled={actionDisabled}
          onclick={onaction}
        >
          {actionLabel}
        </button>
      {/if}
      <button
        type="button"
        class="toast-close"
        aria-label="Dismiss"
        onclick={ondismiss}
      >
        ✕
      </button>
    </div>
  {/if}
</div>

<style>
  .toast-live {
    display: contents;
  }

  .toast {
    position: fixed;
    left: 50%;
    bottom: var(--toast-offset, var(--toast-bottom, 1.4rem));
    transform: translateX(-50%);
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    max-width: min(560px, calc(100vw - 2rem));
    padding: 0.6rem 0.75rem 0.6rem 1rem;
    background: var(--ink);
    color: #fff;
    border-radius: 12px;
    box-shadow: 0 10px 28px rgba(28, 31, 26, 0.3);
    font-size: 0.85rem;
    animation: toast-in var(--motion) var(--ease);
  }

  @keyframes toast-in {
    from {
      opacity: 0;
      transform: translate(-50%, 8px);
    }
  }

  .toast-text {
    min-width: 0;
    white-space: normal;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }

  .toast-action {
    flex: none;
    border: none;
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 0.8rem;
    font-weight: 700;
    padding: 0.35rem 0.75rem;
    border-radius: 8px;
    cursor: pointer;
    transition: background var(--motion-fast) var(--ease);
  }

  .toast-action:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.26);
  }

  .toast-action:disabled {
    opacity: 0.55;
    cursor: not-allowed;
  }

  .toast-close {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 32px;
    min-height: 32px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: rgba(255, 255, 255, 0.78);
    font-size: 0.82rem;
    line-height: 1;
    cursor: pointer;
    transition:
      color var(--motion-fast) var(--ease),
      background var(--motion-fast) var(--ease);
  }

  .toast-close:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.14);
  }

  .toast button:focus-visible {
    outline: 2px solid var(--accent-soft);
    outline-offset: 2px;
  }
</style>
