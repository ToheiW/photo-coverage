<script lang="ts">
  import { mediaUrl } from "$lib/api";
  import { initials } from "$lib/utils";

  let {
    name,
    picturePath,
    size = 38,
  }: { name: string; picturePath: string | null; size?: number } = $props();

  let failedPath = $state<string | null>(null);

  let broken = $derived(picturePath !== null && failedPath === picturePath);
  let letters = $derived(initials(name));
</script>

<span class="avatar" style={`width:${size}px;height:${size}px`}>
  {#if picturePath && !broken}
    <img
      src={mediaUrl(picturePath)}
      alt={name}
      onerror={() => (failedPath = picturePath)}
    />
  {:else}
    <span class="letters" style={`font-size:${Math.round(size * 0.36)}px`}>
      {letters || "?"}
    </span>
  {/if}
</span>

<style>
  .avatar {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    overflow: hidden;
    background: var(--accent-soft);
    color: var(--accent-dark);
    flex: none;
    border: 1px solid rgba(47, 111, 94, 0.15);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }

  .letters {
    font-weight: 700;
  }
</style>
