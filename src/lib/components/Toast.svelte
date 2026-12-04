<script lang="ts">
  const DEFAULT_DURATION_MS = 6000;

  let {
    message,
    actionLabel,
    actionDisabled = false,
    onaction,
    ondismiss,
    duration = DEFAULT_DURATION_MS,
  }: {
    message: string;
    actionLabel?: string;
    actionDisabled?: boolean;
    onaction?: () => void;
    ondismiss: () => void;
    duration?: number;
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
  <div class="toast" role="status" aria-live="polite">
    <span class="toast-text" title={message}>{message}</span>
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

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: 1.4rem;
    transform: translateX(-50%);
    z-index: 60;
    display: flex;
    align-items: center;
    gap: 0.75rem;
    max-width: calc(100vw - 2rem);
    padding: 0.6rem 0.75rem 0.6rem 1rem;
    background: #22261f;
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
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .toast-action {
    flex: none;
    border: none;
    background: rgba(255, 255, 255, 0.16);
    color: #fff;
    font-size: 0.8rem;
    font-weight: 700;
    padding: 0.28rem 0.7rem;
    border-radius: 8px;
    cursor: pointer;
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
    width: 24px;
    height: 24px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: rgba(255, 255, 255, 0.72);
    font-size: 0.8rem;
    line-height: 1;
    cursor: pointer;
  }

  .toast-close:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.14);
  }
</style>
