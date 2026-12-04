<script lang="ts">
  import { mediaUrl } from "$lib/api";

  let {
    path,
    fileName,
    exists = true,
    selected = false,
    disabled = false,
    onselect,
    onpreview,
    onreveal,
    ontrash,
  }: {
    path: string;
    fileName: string;
    exists?: boolean;
    selected?: boolean;
    disabled?: boolean;
    onselect: (event: MouseEvent) => void;
    onpreview: () => void;
    onreveal: () => void;
    ontrash: () => void;
  } = $props();
</script>

<article class="tile card" class:selected class:missing={!exists}>
  <button
    type="button"
    class="thumb-btn"
    aria-label={`Select ${fileName}`}
    aria-pressed={selected}
    onclick={onselect}
    ondblclick={onpreview}
  >
    {#if exists}
      <img src={mediaUrl(path)} alt={fileName} loading="lazy" />
    {:else}
      <div class="missing-placeholder">
        <span class="missing-badge">Missing file</span>
      </div>
    {/if}
    <span class="select-check" class:checked={selected} aria-hidden="true">
      {selected ? "✓" : ""}
    </span>
  </button>
  <div class="tile-foot">
    <span class="filename" title={fileName}>{fileName}</span>
    <div class="tile-actions">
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
        title={exists ? "Reveal in Finder" : "File is missing"}
        disabled={!exists}
        onclick={onreveal}
      >
        Reveal
      </button>
      <button
        type="button"
        class="icon-btn danger"
        aria-label={`Move ${fileName} to Trash`}
        title="Move to Trash"
        {disabled}
        onclick={ontrash}
      >
        Trash
      </button>
    </div>
  </div>
</article>

<style>
  .tile {
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    border: 2px solid transparent;
    transition: border-color var(--motion-fast) var(--ease);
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
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--danger);
    padding: 0.25rem 0.6rem;
    border-radius: 999px;
    background: rgba(255, 253, 249, 0.9);
    border: 1px solid rgba(171, 67, 43, 0.3);
  }

  .select-check {
    position: absolute;
    top: 0.45rem;
    left: 0.45rem;
    width: 1.35rem;
    height: 1.35rem;
    border-radius: 999px;
    border: 2px solid rgba(255, 255, 255, 0.9);
    background: rgba(28, 31, 26, 0.35);
    color: #fff;
    font-size: 0.78rem;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .select-check.checked {
    border-color: var(--accent);
    background: var(--accent);
  }

  .tile-foot {
    padding: 0.5rem 0.65rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }

  .filename {
    font-size: 0.82rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tile-actions {
    display: flex;
    gap: 0.3rem;
  }

  .icon-btn {
    flex: 1;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    font-size: 0.74rem;
    font-weight: 600;
    padding: 0.25rem 0.35rem;
    border-radius: 7px;
    cursor: pointer;
  }

  .icon-btn:hover:not(:disabled) {
    background: var(--surface-2);
  }

  .icon-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .icon-btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.28);
  }

  .icon-btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
