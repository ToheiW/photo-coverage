<script lang="ts">
  import { mediaUrl, type Photo } from "$lib/api";

  let {
    photo,
    onclick,
    onkeydown,
    ariaLabel,
    ariaPressed,
  }: {
    photo: Photo;
    onclick?: () => void;
    onkeydown?: (event: KeyboardEvent) => void;
    ariaLabel?: string;
    ariaPressed?: boolean;
  } = $props();

  let failedPath = $state<string | null>(null);
  let loaded = $state(false);

  let broken = $derived(!photo.exists || failedPath === photo.path);
  let label = $derived(
    ariaLabel ??
      (broken
        ? `Open missing photo ${photo.fileName}`
        : `Open photo ${photo.fileName}`),
  );
</script>

{#if broken}
  {#if onclick}
    <button
      class="thumb broken interactive"
      type="button"
      {onclick}
      {onkeydown}
      title={`${photo.fileName} (missing from Vault)`}
      aria-label={label}
      aria-pressed={ariaPressed}
    >
      <span class="icon" aria-hidden="true">⛌</span>
      <span class="caption">Missing from Vault</span>
    </button>
  {:else}
    <div class="thumb broken" title={`${photo.fileName} (missing from Vault)`}>
      <span class="icon" aria-hidden="true">⛌</span>
      <span class="caption">Missing from Vault</span>
    </div>
  {/if}
{:else}
  <button
    class="thumb"
    type="button"
    {onclick}
    {onkeydown}
    title={photo.fileName}
    aria-label={label}
    aria-pressed={ariaPressed}
  >
    <img
      class:loaded
      src={mediaUrl(photo.path)}
      alt=""
      loading="lazy"
      decoding="async"
      onload={() => (loaded = true)}
      onerror={() => (failedPath = photo.path)}
    />
  </button>
{/if}

<style>
  .thumb {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.3rem;
    width: 100%;
    height: 100%;
    padding: 0;
    border: none;
    background: #ece7db;
    cursor: pointer;
    overflow: hidden;
    color: color-mix(in srgb, var(--muted) 75%, var(--ink));
  }

  .thumb:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
    box-shadow:
      inset 0 0 0 2px var(--surface),
      inset 0 0 0 4px var(--accent);
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0;
    transition:
      opacity var(--motion-fast) var(--ease),
      transform var(--motion) var(--ease);
  }

  img.loaded {
    opacity: 1;
  }

  @media (hover: hover) {
    .thumb:hover img {
      transform: scale(1.03);
    }
  }

  .broken {
    background: repeating-linear-gradient(
      45deg,
      #f2ede2,
      #f2ede2 8px,
      #ebe5d7 8px,
      #ebe5d7 16px
    );
    cursor: default;
    padding: 0.35rem;
    text-align: center;
  }

  .broken.interactive {
    cursor: pointer;
  }

  .broken.interactive:hover {
    background: repeating-linear-gradient(
      45deg,
      #ece5d6,
      #ece5d6 8px,
      #e4dccb 8px,
      #e4dccb 16px
    );
  }

  .icon {
    font-size: 1.05rem;
    line-height: 1;
  }

  .caption {
    font-size: 0.7rem;
    font-weight: 600;
    line-height: 1.2;
  }
</style>
