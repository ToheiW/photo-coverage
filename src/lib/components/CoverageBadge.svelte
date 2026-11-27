<script lang="ts">
  import Tooltip from "./Tooltip.svelte";

  let {
    photographed,
    total,
    missingStudents = [],
  }: {
    photographed: number;
    total: number;
    missingStudents?: string[];
  } = $props();

  const MAX_VISIBLE_NAMES = 8;

  let missing = $derived(Math.max(0, total - photographed));
  let state = $derived(total === 0 ? "empty" : missing === 0 ? "done" : "open");
  let tooltipText = $derived.by(() => {
    if (state !== "open" || missingStudents.length === 0) return null;
    if (missingStudents.length <= MAX_VISIBLE_NAMES) {
      return `Missing: ${missingStudents.join(", ")}`;
    }
    const shown = missingStudents.slice(0, MAX_VISIBLE_NAMES).join(", ");
    const extra = missingStudents.length - MAX_VISIBLE_NAMES;
    return `Missing: ${shown} +${extra} more`;
  });
</script>

{#snippet badge()}
  <span class="badge {state}">
    {#if state === "empty"}
      No roster
    {:else if state === "done"}
      All photographed
    {:else}
      {missing} missing
    {/if}
  </span>
{/snippet}

{#if tooltipText}
  <Tooltip text={tooltipText}>
    {@render badge()}
  </Tooltip>
{:else}
  {@render badge()}
{/if}

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    padding: 0.2rem 0.6rem;
    border-radius: 999px;
    font-size: 0.76rem;
    font-weight: 700;
    white-space: nowrap;
  }

  .open {
    background: var(--warn-soft);
    color: var(--warn);
  }

  .done {
    background: var(--accent-soft);
    color: var(--accent-dark);
  }

  .empty {
    background: rgba(34, 38, 31, 0.06);
    color: var(--muted);
  }
</style>
