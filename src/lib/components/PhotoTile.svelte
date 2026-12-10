<script lang="ts">
  import { mediaUrl } from "$lib/api";

  let {
    path,
    fileName,
    exists = true,
    selected = false,
    disabled = false,
    meta,
    onselect,
    ontoggle,
    onpreview,
    onreveal,
    ontrash,
  }: {
    path: string;
    fileName: string;
    exists?: boolean;
    selected?: boolean;
    disabled?: boolean;
    meta?: string;
    onselect: (event: MouseEvent) => void;
    ontoggle?: () => void;
    onpreview: () => void;
    onreveal: () => void;
    ontrash: () => void;
  } = $props();

  let failedPath = $state<string | null>(null);

  let missing = $derived(!exists || failedPath === path);

  function handleCheckToggle(event: MouseEvent) {
    event.stopPropagation();
    if (ontoggle) {
      ontoggle();
      return;
    }
    const synthetic = new MouseEvent("click", {
      bubbles: false,
      metaKey: true,
      ctrlKey: true,
    });
    onselect(synthetic);
  }
</script>

<article class="tile card" class:selected class:missing>
  <div class="thumb-wrap">
    <button
      type="button"
      class="thumb-btn"
      aria-label={`Select ${fileName}`}
      aria-pressed={selected}
      onclick={onselect}
      ondblclick={onpreview}
    >
      {#if !missing}
        <img
          src={mediaUrl(path)}
          alt={fileName}
          loading="lazy"
          decoding="async"
          onerror={() => (failedPath = path)}
        />
      {:else}
        <div class="missing-placeholder">
          <span class="missing-badge">Missing file</span>
        </div>
      {/if}
    </button>
    <button
      type="button"
      role="checkbox"
      aria-checked={selected}
      class="select-check"
      class:checked={selected}
      aria-label={selected
        ? `Deselect ${fileName}`
        : `Add ${fileName} to selection`}
      title={selected ? "Remove from selection" : "Add to selection"}
      onclick={handleCheckToggle}
    >
      <span aria-hidden="true">{selected ? "✓" : ""}</span>
    </button>
  </div>
  <div class="tile-foot">
    <div class="tile-info">
      <span class="filename" title={fileName}>{fileName}</span>
      {#if meta}
        <span class="meta" title={meta}>{meta}</span>
      {/if}
    </div>
    <div class="tile-actions">
      <div class="tile-actions-main">
        <button
          type="button"
          class="icon-btn"
          aria-label={`Preview ${fileName}`}
          title="Preview full size"
          onclick={onpreview}
        >
          Preview
        </button>
        <button
          type="button"
          class="icon-btn"
          aria-label={`Reveal ${fileName} in Finder`}
          title={missing ? "File is missing from Vault" : "Reveal in Finder"}
          disabled={missing}
          onclick={onreveal}
        >
          Reveal
        </button>
      </div>
      <button
        type="button"
        class="icon-btn danger"
        aria-label={`Move ${fileName} to Trash`}
        title="Move to Trash"
        {disabled}
        onclick={ontrash}
      >
        Move to Trash
      </button>
    </div>
  </div>
</article>

<style>
  .tile {
    padding: 0;
    display: flex;
    flex-direction: column;
    border: 2px solid transparent;
    transition:
      border-color var(--motion-fast) var(--ease),
      box-shadow var(--motion-fast) var(--ease);
  }

  .tile.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
  }

  .tile.missing {
    border-color: rgba(171, 67, 43, 0.35);
  }

  .tile.missing.selected {
    border-color: var(--accent);
  }

  .thumb-wrap {
    position: relative;
    border-radius: calc(var(--radius) - 2px) calc(var(--radius) - 2px) 0 0;
    overflow: hidden;
    background: var(--surface-2);
  }

  .thumb-btn {
    position: relative;
    border: none;
    padding: 0;
    background: var(--surface-2);
    aspect-ratio: 4 / 3;
    width: 100%;
    overflow: hidden;
    cursor: pointer;
    display: block;
  }

  .thumb-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: -3px;
    box-shadow:
      inset 0 0 0 2px var(--surface),
      inset 0 0 0 4px var(--accent);
  }

  .thumb-btn img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .missing-placeholder {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(171, 67, 43, 0.08);
    padding: 0.75rem;
  }

  .missing-badge {
    font-size: 0.76rem;
    font-weight: 700;
    color: var(--danger);
    padding: 0.25rem 0.6rem;
    border-radius: 999px;
    background: rgba(255, 253, 249, 0.94);
    border: 1px solid rgba(171, 67, 43, 0.3);
  }

  .select-check {
    position: absolute;
    top: 0.45rem;
    left: 0.45rem;
    width: 1.5rem;
    height: 1.5rem;
    padding: 0;
    border-radius: 999px;
    border: 2px solid rgba(255, 255, 255, 0.95);
    background: rgba(28, 31, 26, 0.45);
    color: #fff;
    font-size: 0.78rem;
    font-weight: 700;
    line-height: 1;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    transition:
      background var(--motion-fast) var(--ease),
      border-color var(--motion-fast) var(--ease),
      transform var(--motion-fast) var(--ease);
  }

  .select-check:hover {
    background: rgba(28, 31, 26, 0.68);
  }

  .select-check.checked {
    border-color: var(--accent);
    background: var(--accent);
  }

  .select-check:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
    box-shadow: 0 0 0 2px var(--surface);
  }

  .tile-foot {
    padding: 0.55rem 0.65rem 0.6rem;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    min-width: 0;
  }

  .tile-info {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
    min-width: 0;
  }

  .filename {
    font-size: 0.82rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-size: 0.73rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tile-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.35rem;
    flex-wrap: wrap;
    opacity: 0.82;
    transition: opacity var(--motion-fast) var(--ease);
  }

  .tile:hover .tile-actions,
  .tile:focus-within .tile-actions,
  .tile.selected .tile-actions {
    opacity: 1;
  }

  .tile-actions-main {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    flex-wrap: wrap;
  }

  .icon-btn {
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    font-size: 0.73rem;
    font-weight: 600;
    padding: 0.24rem 0.45rem;
    border-radius: 7px;
    cursor: pointer;
    white-space: nowrap;
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
    border-color: color-mix(in srgb, var(--ink) 25%, var(--line));
  }

  .icon-btn:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .icon-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .icon-btn.danger {
    color: var(--danger);
    border-color: transparent;
    background: transparent;
  }

  .icon-btn.danger:hover:not(:disabled),
  .icon-btn.danger:focus-visible {
    background: rgba(171, 67, 43, 0.08);
    border-color: rgba(171, 67, 43, 0.28);
  }
</style>
