<script lang="ts">
  import Modal from "./Modal.svelte";

  let {
    title = "Test dialog",
    dismissible = undefined,
    onclose,
    hasControls = true,
    initialOpen = true,
  }: {
    title?: string;
    dismissible?: boolean;
    onclose?: () => void;
    hasControls?: boolean;
    initialOpen?: boolean;
  } = $props();

  // svelte-ignore state_referenced_locally
  let open = $state(initialOpen);

  function handleClose() {
    onclose?.();
    if (!onclose) open = false;
  }
</script>

<button type="button" onclick={() => (open = true)}>Open modal</button>

{#if open}
  <Modal {title} {dismissible} onclose={handleClose}>
    {#if hasControls}
      <label>
        Name
        <input type="text" placeholder="Semester name" />
      </label>
      <button type="button">Cancel</button>
      <button type="submit">Save</button>
    {:else}
      <p>Read-only notice.</p>
    {/if}
  </Modal>
{/if}
