<script lang="ts">
  import { page } from "$app/state";
  import ActivityPane from "$lib/components/ActivityPane.svelte";

  let id = $derived(Number(page.params.id));
</script>

<svelte:head>
  {#if !(Number.isFinite(id) && id > 0)}
    <title>Activity — Photo Coverage</title>
  {/if}
</svelte:head>

{#if Number.isFinite(id) && id > 0}
  {#key id}
    <ActivityPane activityId={id} />
  {/key}
{:else}
  <div class="empty">
    <p>That activity does not exist.</p>
    <a class="btn" href="/activities">Back to activities</a>
  </div>
{/if}
