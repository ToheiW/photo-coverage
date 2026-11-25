<script lang="ts">
  import { onMount } from "svelte";
  import { assetUrl } from "$lib/api";
  import { onFileDrop } from "$lib/dragDrop";

  let {
    picturePath,
    onchange,
  }: {
    picturePath: string | null;
    onchange: (path: string | null) => void;
  } = $props();

  let dragging = $state(false);
  let failedPath = $state<string | null>(null);

  let broken = $derived(picturePath !== null && failedPath === picturePath);

  onMount(() =>
    onFileDrop((type, paths) => {
      if (type === "enter" || type === "over") {
        dragging = true;
      } else if (type === "leave") {
        dragging = false;
      } else {
        dragging = false;
        if (paths[0]) onchange(paths[0]);
      }
    }),
  );
</script>

<div class="picker" class:dragging>
  {#if picturePath && !broken}
    <img
      src={assetUrl(picturePath)}
      alt=""
      onerror={() => (failedPath = picturePath)}
    />
  {:else}
    <span class="hint">Drop a picture here</span>
  {/if}
</div>
<div class="row">
  <span class="muted">Optional</span>
  {#if picturePath}
    <button type="button" class="btn small ghost" onclick={() => onchange(null)}>
      Remove picture
    </button>
  {/if}
</div>

<style>
  .picker {
    height: 130px;
    border: 1.5px dashed var(--line);
    border-radius: 12px;
    background: var(--surface-2);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    color: var(--muted);
    font-size: 0.85rem;
  }

  .picker.dragging {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-dark);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .hint {
    font-weight: 600;
  }

  .row {
    margin-top: 0.35rem;
    justify-content: space-between;
  }
</style>
