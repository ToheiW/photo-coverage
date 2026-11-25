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
</script>

<svelte:window
  onkeydown={(event) => {
    if (event.key === "Escape") onclose();
  }}
/>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="backdrop" role="presentation" onclick={onclose}>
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
    align-items: center;
    justify-content: center;
    padding: 2rem 1.25rem;
    z-index: 50;
  }

  .sheet {
    width: 100%;
    max-height: 90vh;
    overflow: auto;
    background: var(--surface);
    border-radius: 18px;
    box-shadow: 0 24px 60px rgba(28, 31, 26, 0.28);
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 1.1rem 1.35rem 0.6rem;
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
  }
</style>
