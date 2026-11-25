<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    onclose,
    children,
    width = 520,
  }: {
    title: string;
    onclose: () => void;
    children: Snippet;
    width?: number;
  } = $props();

  // The sheet is moved to <body> so a transformed, blurred or clipped ancestor
  // (the top bar uses backdrop-filter) cannot become the containing block for
  // the fixed overlay and cut the dialog off.
  function portal(node: HTMLElement) {
    document.body.appendChild(node);
    return {
      destroy() {
        node.remove();
      },
    };
  }
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape") onclose();
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="backdrop" role="presentation" onclick={onclose} use:portal>
  <div
    class="sheet"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    tabindex="-1"
    style={`max-width:${width}px`}
    onclick={(event) => event.stopPropagation()}
  >
    <header>
      <h2>{title}</h2>
      <button class="close" type="button" onclick={onclose} aria-label="Close">
        ✕
      </button>
    </header>
    <div class="body">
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
