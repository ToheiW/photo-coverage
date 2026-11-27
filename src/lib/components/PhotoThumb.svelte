<script lang="ts">
  import { mediaUrl, type Photo } from "$lib/api";

  let {
    photo,
    onclick,
    onkeydown,
  }: {
    photo: Photo;
    onclick?: () => void;
    onkeydown?: (event: KeyboardEvent) => void;
  } = $props();

  let failedPath = $state<string | null>(null);
  let loaded = $state(false);

  let broken = $derived(!photo.exists || failedPath === photo.path);
</script>

{#if broken}
  <div class="thumb broken" title={`${photo.path} (missing)`}>
    <span class="icon" aria-hidden="true">⛌</span>
    <span class="caption">Missing file</span>
  </div>
{:else}
  <button class="thumb" type="button" {onclick} {onkeydown} title={photo.path}>
    <img
      class:loaded
      src={mediaUrl(photo.path)}
      alt={photo.fileName}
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
    color: var(--muted);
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
  }

  .icon {
    font-size: 1.1rem;
  }

  .caption {
    font-size: 0.68rem;
    font-weight: 600;
  }
</style>
