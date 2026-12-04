<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    count,
    ariaLabel,
    disabled = false,
    onclear,
    children,
  }: {
    count: number;
    ariaLabel: string;
    disabled?: boolean;
    onclear: () => void;
    children: Snippet;
  } = $props();
</script>

<div class="action-bar" role="toolbar" aria-label={ariaLabel}>
  <div class="action-summary">
    <strong>
      {count} {count === 1 ? "photo" : "photos"} selected
    </strong>
    <button
      type="button"
      class="clear-link"
      {disabled}
      onclick={onclear}
    >
      Clear
    </button>
  </div>
  <div class="action-buttons">
    {@render children()}
  </div>
</div>

<style>
  .action-bar {
    position: sticky;
    bottom: 1rem;
    z-index: 20;
    margin-top: 1.25rem;
    padding: 0.75rem 1rem;
    border-radius: 14px;
    background: rgba(255, 253, 249, 0.96);
    backdrop-filter: blur(10px);
    border: 1px solid var(--line);
    box-shadow: 0 12px 32px rgba(28, 31, 26, 0.16);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .action-summary {
    display: inline-flex;
    align-items: center;
    gap: 0.75rem;
    font-size: 0.9rem;
  }

  .clear-link {
    border: none;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.2rem 0.35rem;
    border-radius: 6px;
  }

  .clear-link:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.06);
  }

  .action-buttons {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
</style>
