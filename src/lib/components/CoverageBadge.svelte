<script lang="ts">
  let { photographed, total }: { photographed: number; total: number } =
    $props();

  let missing = $derived(Math.max(0, total - photographed));
  let state = $derived(total === 0 ? "empty" : missing === 0 ? "done" : "open");
</script>

<span
  class="badge {state}"
  title={`${photographed} of ${total} photographed`}
>
  {#if state === "empty"}
    No roster
  {:else if state === "done"}
    All photographed
  {:else}
    {missing} missing
  {/if}
</span>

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
