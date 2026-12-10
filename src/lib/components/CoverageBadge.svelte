<script lang="ts">
  import Tooltip from "./Tooltip.svelte";
  import { formatStudentListTooltip } from "../tooltipCopy";

  let {
    photographed,
    total,
    missingStudents = [],
    tooltipFocusable = true,
  }: {
    photographed: number;
    total: number;
    missingStudents?: string[];
    tooltipFocusable?: boolean;
  } = $props();

  let missing = $derived(Math.max(0, total - photographed));
  let state = $derived(total === 0 ? "empty" : missing === 0 ? "done" : "open");
  let tooltipText = $derived(
    state === "open"
      ? formatStudentListTooltip("Missing", missingStudents)
      : null,
  );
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
  <Tooltip text={tooltipText} focusable={tooltipFocusable}>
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
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  .open {
    background: var(--warn-soft);
    color: color-mix(in srgb, var(--warn) 84%, var(--ink));
  }

  .done {
    background: var(--accent-soft);
    color: var(--accent-dark);
  }

  .empty {
    background: color-mix(in srgb, var(--ink) 6%, var(--surface));
    color: color-mix(in srgb, var(--muted) 80%, var(--ink));
  }
</style>
