<script lang="ts">
  import { page } from "$app/state";
  import ActivityPane from "$lib/components/ActivityPane.svelte";

  let id = $derived(Number(page.params.id));
</script>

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
