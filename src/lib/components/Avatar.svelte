<script lang="ts">
  import { mediaUrl } from "$lib/api";
  import { initials } from "$lib/utils";

  let {
    name,
    picturePath,
    size = 38,
    decorative = false,
    inactive = false,
  }: {
    name: string;
    picturePath: string | null;
    size?: number;
    decorative?: boolean;
    inactive?: boolean;
  } = $props();

  let failedPath = $state<string | null>(null);

  let broken = $derived(picturePath !== null && failedPath === picturePath);
  let hasImage = $derived(picturePath !== null && !broken);
  let letters = $derived(initials(name));
</script>

<span
  class="avatar"
  class:inactive
  style={`width:${size}px;height:${size}px`}
  aria-hidden={decorative ? "true" : undefined}
  role={!decorative && !hasImage ? "img" : undefined}
  aria-label={!decorative && !hasImage ? name : undefined}
>
  {#if hasImage && picturePath}
    <img
      src={mediaUrl(picturePath)}
      alt={decorative ? "" : name}
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      onerror={() => (failedPath = picturePath)}
    />
  {:else}
    <span
      class="letters"
      aria-hidden="true"
      style={`font-size:${Math.round(size * 0.36)}px`}
    >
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
    border: 1px solid color-mix(in srgb, var(--accent) 18%, transparent);
  }

  .avatar.inactive {
    background: var(--surface-2);
    color: var(--muted);
    border-color: var(--line);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .avatar.inactive img {
    filter: saturate(0.35);
    opacity: 0.8;
  }

  .letters {
    font-weight: 700;
    line-height: 1;
  }
</style>
