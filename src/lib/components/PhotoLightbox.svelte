<script module lang="ts">
  import type { FaceBox } from "$lib/api";

  export interface LightboxItem {
    id: number;
    path: string;
    fileName: string;
    exists: boolean;
    box?: FaceBox | null;
    taggedNames?: string[];
  }
</script>

<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, errorMessage, mediaUrl } from "$lib/api";

  let {
    items,
    initialIndex = 0,
    onclose,
    onreveal,
    oncopy,
    isSelected,
    ontoggleSelect,
  }: {
    items: LightboxItem[];
    initialIndex?: number;
    onclose: () => void;
    onreveal?: (item: LightboxItem) => void | Promise<void>;
    oncopy?: (item: LightboxItem) => void | Promise<void>;
    isSelected?: (item: LightboxItem) => boolean;
    ontoggleSelect?: (item: LightboxItem) => void;
  } = $props();

  const FOCUSABLE_SELECTOR = [
    "a[href]",
    "button:not([disabled])",
    "input:not([disabled]):not([type='hidden'])",
    "select:not([disabled])",
    "textarea:not([disabled])",
    "[tabindex]:not([tabindex='-1'])",
  ].join(", ");

  let index = $state(
    untrack(() =>
      items.length === 0
        ? 0
        : Math.min(Math.max(0, initialIndex), items.length - 1),
    ),
  );

  let safeIndex = $derived(
    items.length === 0 ? 0 : Math.min(Math.max(0, index), items.length - 1),
  );
  let current = $derived(items[safeIndex] ?? null);
  let selected = $derived(
    current && isSelected ? isSelected(current) : false,
  );

  let dialog = $state<HTMLElement | null>(null);

  function getFocusable(root: HTMLElement | null): HTMLElement[] {
    if (!root) return [];
    return Array.from(
      root.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
    ).filter(
      (el) => !el.hasAttribute("hidden") && el.closest("[hidden]") === null,
    );
  }
  let copied = $state(false);
  let actionError = $state("");
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  function clearFeedback() {
    copied = false;
    actionError = "";
    if (copiedTimer) {
      clearTimeout(copiedTimer);
      copiedTimer = null;
    }
  }

  onDestroy(() => {
    if (copiedTimer) clearTimeout(copiedTimer);
  });

  async function handleReveal() {
    if (!current) return;
    actionError = "";
    if (!current.exists) {
      actionError = "That file has moved or been deleted.";
      return;
    }
    try {
      if (onreveal) {
        await onreveal(current);
      } else {
        await revealItemInDir(current.path);
      }
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  async function handleCopy() {
    if (!current) return;
    actionError = "";
    if (!current.exists) {
      actionError = "That file has moved or been deleted.";
      return;
    }
    try {
      if (oncopy) {
        await oncopy(current);
      } else {
        await api.copyPhotoToClipboard(current.path);
      }
      copied = true;
      if (copiedTimer) clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => {
        copied = false;
        copiedTimer = null;
      }, 1600);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  function isTopmostDialog(): boolean {
    if (!dialog) return false;
    const dialogs = document.querySelectorAll('[role="dialog"]');
    return dialogs[dialogs.length - 1] === dialog;
  }

  function prev() {
    if (safeIndex > 0) {
      index = safeIndex - 1;
      clearFeedback();
    }
  }

  function next() {
    if (safeIndex < items.length - 1) {
      index = safeIndex + 1;
      clearFeedback();
    }
  }

  function onkeydown(event: KeyboardEvent) {
    if (!isTopmostDialog()) return;

    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
      return;
    }

    if (event.key === "ArrowLeft") {
      event.preventDefault();
      prev();
      return;
    }

    if (event.key === "ArrowRight") {
      event.preventDefault();
      next();
      return;
    }

    if (
      (event.key === " " || event.key === "Enter") &&
      ontoggleSelect &&
      current
    ) {
      const active = document.activeElement;
      const onInteractiveControl =
        active instanceof HTMLElement &&
        active !== dialog &&
        active.closest("button, a, input, select, textarea") !== null;
      if (!onInteractiveControl) {
        event.preventDefault();
        ontoggleSelect(current);
      }
      return;
    }

    if (event.key !== "Tab" || !dialog) return;

    const focusable = getFocusable(dialog);
    if (focusable.length === 0) {
      event.preventDefault();
      dialog.focus();
      return;
    }

    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    const active = document.activeElement;

    if (event.shiftKey) {
      if (active === first || active === dialog || !dialog.contains(active)) {
        event.preventDefault();
        last.focus();
      }
    } else if (active === last || !dialog.contains(active)) {
      event.preventDefault();
      first.focus();
    }
  }

  function portal(node: HTMLElement) {
    const previousFocus =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    document.body.appendChild(node);
    dialog?.focus();
    return {
      destroy() {
        node.remove();
        if (previousFocus && previousFocus.isConnected) {
          previousFocus.focus();
        }
      },
    };
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div class="backdrop" role="presentation" onclick={onclose} use:portal>
  <div
    class="lightbox"
    bind:this={dialog}
    role="dialog"
    aria-modal="true"
    aria-label={current ? `Photo viewer: ${current.fileName}` : "Photo viewer"}
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
  >
    <header class="bar">
      <div class="meta">
        <span class="filename">{current?.fileName ?? ""}</span>
        {#if items.length > 0}
          <span class="position">{safeIndex + 1} of {items.length}</span>
        {/if}
      </div>
      <div class="actions">
        {#if current}
          {#if ontoggleSelect}
            <button
              type="button"
              class="bar-btn select-btn"
              class:selected
              aria-pressed={selected}
              onclick={() => ontoggleSelect(current)}
            >
              {selected ? "Selected ✓" : "Select"}
            </button>
          {/if}
          <button
            type="button"
            class="bar-btn"
            disabled={!current.exists}
            onclick={handleReveal}
          >
            Reveal in Finder
          </button>
          <button
            type="button"
            class="bar-btn"
            disabled={!current.exists}
            onclick={handleCopy}
          >
            {copied ? "Copied" : "Copy"}
          </button>
        {/if}
        <button
          type="button"
          class="bar-btn close"
          onclick={onclose}
          aria-label="Close"
        >
          ✕
        </button>
      </div>
    </header>

    {#if actionError}
      <p class="lightbox-error" role="alert">{actionError}</p>
    {/if}

    <div class="stage">
      {#if items.length > 1}
        <button
          type="button"
          class="nav prev"
          aria-label="Previous photo"
          disabled={safeIndex <= 0}
          onclick={prev}
        >
          ‹
        </button>
      {/if}

      <div class="stage-body">
        {#if current}
          {#if current.exists}
            <div class="stage-frame">
              <img src={mediaUrl(current.path)} alt={current.fileName} />
              {#if current.box}
                <span
                  class="face-box"
                  aria-hidden="true"
                  style={`left:${current.box.x * 100}%;top:${current.box.y * 100}%;width:${current.box.w * 100}%;height:${current.box.h * 100}%`}
                ></span>
              {/if}
            </div>
          {:else}
            <div class="missing">
              <p>Missing file</p>
              <p class="missing-path">{current.path}</p>
            </div>
          {/if}
        {/if}
      </div>

      {#if items.length > 1}
        <button
          type="button"
          class="nav next"
          aria-label="Next photo"
          disabled={safeIndex >= items.length - 1}
          onclick={next}
        >
          ›
        </button>
      {/if}
    </div>

    {#if current && current.taggedNames !== undefined}
      <footer class="foot">
        <p class="tag-summary">
          {#if current.taggedNames.length > 0}
            <span class="tag-label">Tagged:</span>
            {current.taggedNames.join(", ")}
          {:else}
            <span class="untagged">Untagged</span>
          {/if}
        </p>
      </footer>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(18, 20, 17, 0.88);
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem;
    z-index: 50;
    animation: backdrop-in var(--motion-fast) var(--ease);
  }

  .lightbox {
    display: flex;
    flex-direction: column;
    width: 100%;
    height: 100%;
    max-width: 1200px;
    max-height: calc(100vh - 2rem);
    max-height: calc(100dvh - 2rem);
    background: #1c1f1a;
    color: #f4f1ea;
    border-radius: 16px;
    overflow: hidden;
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.45);
    animation: lightbox-in var(--motion) var(--ease);
  }

  .lightbox:focus {
    outline: none;
  }

  @keyframes backdrop-in {
    from {
      opacity: 0;
    }
  }

  @keyframes lightbox-in {
    from {
      opacity: 0;
      transform: scale(0.985);
    }
  }

  .bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 1rem;
    background: rgba(255, 255, 255, 0.04);
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    flex: none;
  }

  .meta {
    display: flex;
    align-items: baseline;
    gap: 0.75rem;
    min-width: 0;
  }

  .filename {
    font-weight: 600;
    font-size: 0.9rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .position {
    font-size: 0.8rem;
    color: rgba(244, 241, 234, 0.65);
    flex: none;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex: none;
  }

  .bar-btn {
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #f4f1ea;
    font-size: 0.8rem;
    font-weight: 600;
    padding: 0.35rem 0.7rem;
    border-radius: 8px;
    cursor: pointer;
  }

  .bar-btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.16);
  }

  .bar-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .bar-btn.close {
    padding: 0.35rem 0.55rem;
  }

  .bar-btn.select-btn.selected {
    background: var(--accent);
    border-color: var(--accent);
    color: #fff;
  }

  .bar-btn.select-btn.selected:hover:not(:disabled) {
    background: var(--accent-dark);
    border-color: var(--accent-dark);
  }

  .lightbox-error {
    margin: 0;
    padding: 0.45rem 1rem;
    background: rgba(171, 67, 43, 0.25);
    color: #ffd8ce;
    font-size: 0.8rem;
    border-bottom: 1px solid rgba(171, 67, 43, 0.45);
    flex: none;
  }

  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem 3.5rem;
  }

  .stage-body {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 100%;
    height: 100%;
    min-width: 0;
    min-height: 0;
  }

  .stage-frame {
    position: relative;
    display: inline-flex;
    max-width: 100%;
    max-height: 100%;
  }

  .stage-frame img {
    display: block;
    max-width: 100%;
    max-height: calc(100vh - 10rem);
    max-height: calc(100dvh - 10rem);
    width: auto;
    height: auto;
    object-fit: contain;
    border-radius: 6px;
  }

  .face-box {
    position: absolute;
    border: 2.5px solid rgba(255, 255, 255, 0.96);
    box-shadow: 0 0 0 2px rgba(28, 31, 26, 0.65);
    border-radius: 4px;
    pointer-events: none;
  }

  .foot {
    padding: 0.65rem 1rem;
    background: rgba(255, 255, 255, 0.04);
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    flex: none;
  }

  .tag-summary {
    margin: 0;
    font-size: 0.82rem;
    color: rgba(244, 241, 234, 0.88);
  }

  .tag-label {
    color: rgba(244, 241, 234, 0.6);
    margin-right: 0.3rem;
  }

  .untagged {
    font-style: italic;
    color: rgba(244, 241, 234, 0.6);
  }

  .nav {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    width: 2.4rem;
    height: 2.4rem;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(28, 31, 26, 0.78);
    color: #f4f1ea;
    font-size: 1.5rem;
    line-height: 1;
    border-radius: 50%;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .nav:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.16);
  }

  .nav:disabled {
    opacity: 0.3;
    cursor: not-allowed;
  }

  .nav.prev {
    left: 0.75rem;
  }

  .nav.next {
    right: 0.75rem;
  }

  .missing {
    text-align: center;
    color: rgba(244, 241, 234, 0.72);
    padding: 2rem;
  }

  .missing-path {
    font-size: 0.78rem;
    opacity: 0.7;
    word-break: break-all;
  }
</style>
