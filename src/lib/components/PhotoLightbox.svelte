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
  import { onDestroy, untrack, type Snippet } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { api, errorMessage, mediaUrl } from "$lib/api";
  import { isTopmostDialog, portal, trapDialogTab } from "$lib/dialog";

  let {
    items,
    initialIndex = 0,
    onclose,
    isSelected,
    ontoggleSelect,
    ontrash,
    busy = false,
    subtitle,
    error,
    actionLabel,
    onaction,
    footer,
  }: {
    items: LightboxItem[];
    initialIndex?: number;
    onclose: () => void;
    isSelected?: (item: LightboxItem) => boolean;
    ontoggleSelect?: (item: LightboxItem) => void;
    ontrash?: (item: LightboxItem) => void;
    busy?: boolean;
    subtitle?: string;
    error?: string;
    actionLabel?: string;
    onaction?: (item: LightboxItem) => void;
    footer?: Snippet<[LightboxItem]>;
  } = $props();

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
  let pointerStartedInside = false;
  let copied = $state(false);
  let actionError = $state("");
  let liveMessage = $state("");
  let failedPath = $state<string | null>(null);
  let loadedPath = $state<string | null>(null);
  let copiedTimer: ReturnType<typeof setTimeout> | null = null;

  let broken = $derived(
    current ? !current.exists || failedPath === current.path : false,
  );
  let imageLoading = $derived(
    current ? !broken && loadedPath !== current.path : false,
  );
  let displayError = $derived(error || actionError);

  let shortcutHints = $derived.by(() => {
    const parts: string[] = [];
    if (items.length > 1) parts.push("← / → Navigate");
    if (ontoggleSelect) parts.push("Space Select");
    parts.push("Esc Close");
    return parts.join(" · ");
  });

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
    if (broken) {
      actionError = "This photo file is missing from your Vault.";
      return;
    }
    try {
      await revealItemInDir(current.path);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  async function handleCopy() {
    if (!current) return;
    actionError = "";
    if (broken) {
      actionError = "This photo file is missing from your Vault.";
      return;
    }
    try {
      await api.copyPhotoToClipboard(current.path);
      copied = true;
      liveMessage = `Copied ${current.fileName} to clipboard.`;
      if (copiedTimer) clearTimeout(copiedTimer);
      copiedTimer = setTimeout(() => {
        copied = false;
        copiedTimer = null;
      }, 1600);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  function prev() {
    if (safeIndex > 0) {
      const nextIndex = safeIndex - 1;
      index = nextIndex;
      clearFeedback();
      const target = items[nextIndex];
      if (target) {
        liveMessage = `Photo ${nextIndex + 1} of ${items.length}: ${target.fileName}`;
      }
    }
  }

  function next() {
    if (safeIndex < items.length - 1) {
      const nextIndex = safeIndex + 1;
      index = nextIndex;
      clearFeedback();
      const target = items[nextIndex];
      if (target) {
        liveMessage = `Photo ${nextIndex + 1} of ${items.length}: ${target.fileName}`;
      }
    }
  }

  function lightboxPortal(node: HTMLElement) {
    const inertSiblings: HTMLElement[] = [];
    for (const child of Array.from(document.body.children)) {
      if (
        child instanceof HTMLElement &&
        child !== node &&
        !child.hasAttribute("inert") &&
        child.tagName !== "SCRIPT" &&
        child.tagName !== "STYLE"
      ) {
        child.setAttribute("inert", "");
        inertSiblings.push(child);
      }
    }
    const portalHandle = portal(node, () => dialog?.focus());
    return {
      destroy() {
        for (const child of inertSiblings) {
          child.removeAttribute("inert");
        }
        portalHandle.destroy();
      },
    };
  }

  function onkeydown(event: KeyboardEvent) {
    if (!isTopmostDialog(dialog)) return;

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
      current &&
      !busy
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

    trapDialogTab(event, dialog);
  }
</script>

<svelte:window {onkeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
  class="backdrop"
  role="presentation"
  onpointerdown={(event) => {
    pointerStartedInside = event.target !== event.currentTarget;
  }}
  onclick={(event) => {
    const startedInside = pointerStartedInside;
    pointerStartedInside = false;
    if (!startedInside && event.target === event.currentTarget) {
      onclose();
    }
  }}
  use:lightboxPortal
>
  <div
    class="lightbox"
    bind:this={dialog}
    role="dialog"
    aria-modal="true"
    aria-label={current ? `Photo viewer: ${current.fileName}` : "Photo viewer"}
    tabindex="-1"
    onclick={(event) => event.stopPropagation()}
  >
    <span class="sr-only" role="status" aria-live="polite" aria-atomic="true">
      {liveMessage}
    </span>

    <header class="bar">
      <div class="meta">
        <div class="meta-primary">
          <span class="filename">{current?.fileName ?? ""}</span>
          {#if items.length > 0}
            <span class="position">{safeIndex + 1} of {items.length}</span>
          {/if}
        </div>
        {#if subtitle}
          <span class="subtitle">{subtitle}</span>
        {/if}
      </div>
      <div class="actions">
        {#if current}
          {#if ontoggleSelect}
            <button
              type="button"
              class="bar-btn select-btn"
              class:selected
              disabled={busy}
              aria-pressed={selected}
              onclick={() => ontoggleSelect(current)}
            >
              {selected ? "Selected ✓" : "Select"}
            </button>
          {/if}
          {#if actionLabel && onaction}
            <button
              type="button"
              class="bar-btn"
              disabled={busy}
              onclick={() => onaction(current)}
            >
              {actionLabel}
            </button>
          {/if}
          <button
            type="button"
            class="bar-btn"
            disabled={broken || busy}
            onclick={handleReveal}
          >
            Reveal in Finder
          </button>
          <button
            type="button"
            class="bar-btn"
            disabled={broken || busy}
            onclick={handleCopy}
          >
            {copied ? "Copied" : "Copy"}
          </button>
          {#if ontrash}
            <button
              type="button"
              class="bar-btn danger-btn"
              disabled={busy}
              onclick={() => ontrash(current)}
            >
              Move to Trash
            </button>
          {/if}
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

    {#if displayError}
      <p class="lightbox-error" role="alert">{displayError}</p>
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
          {#if !broken}
            <div class="stage-frame">
              {#if imageLoading}
                <span class="stage-loading" role="status">Loading photo…</span>
              {/if}
              <img
                class:loaded={!imageLoading}
                src={mediaUrl(current.path)}
                alt={current.fileName}
                onload={() => (loadedPath = current.path)}
                onerror={() => (failedPath = current.path)}
              />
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
              <p class="missing-title">Missing from Vault</p>
              <p class="missing-copy">
                This photo file is no longer in your Vault.{ontrash
                  ? " Move this entry to Trash if you no longer need it."
                  : ""}
              </p>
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

    {#if current}
      <footer class="foot">
        {#if footer}
          <div class="foot-custom">
            {@render footer(current)}
          </div>
        {:else if current.taggedNames !== undefined}
          <p class="tag-summary">
            {#if current.taggedNames.length > 0}
              <span class="tag-label">Tagged:</span>
              {current.taggedNames.join(", ")}
            {:else}
              <span class="untagged">Untagged</span>
            {/if}
          </p>
        {/if}
        <span class="shortcut-hint">{shortcutHints}</span>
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

  .lightbox :global(:focus-visible),
  .bar-btn:focus-visible,
  .nav:focus-visible {
    outline: 2px solid #8ee0c6;
    outline-offset: 2px;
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
    flex-direction: column;
    gap: 0.15rem;
    min-width: 0;
  }

  .meta-primary {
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
    font-variant-numeric: tabular-nums;
    color: rgba(244, 241, 234, 0.72);
    flex: none;
  }

  .subtitle {
    font-size: 0.78rem;
    color: rgba(244, 241, 234, 0.72);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex: none;
    flex-wrap: wrap;
    justify-content: flex-end;
  }

  .bar-btn {
    border: 1px solid rgba(255, 255, 255, 0.18);
    background: rgba(255, 255, 255, 0.08);
    color: #f4f1ea;
    font-size: 0.8rem;
    font-weight: 600;
    padding: 0.35rem 0.7rem;
    border-radius: 8px;
    cursor: pointer;
    white-space: nowrap;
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

  .bar-btn.danger-btn {
    border-color: rgba(214, 96, 72, 0.55);
    color: #ffd4ca;
  }

  .bar-btn.danger-btn:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.35);
    border-color: rgba(214, 96, 72, 0.8);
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
    overflow: hidden;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem 3.5rem;
  }

  .stage-body {
    container-type: size;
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
    align-items: center;
    justify-content: center;
    max-width: 100%;
    max-height: 100%;
    min-height: 0;
  }

  .stage-loading {
    position: absolute;
    font-size: 0.84rem;
    color: rgba(244, 241, 234, 0.72);
    pointer-events: none;
  }

  .stage-frame img {
    display: block;
    max-width: 100%;
    max-height: 100%;
    max-width: 100cqw;
    max-height: 100cqh;
    width: auto;
    height: auto;
    object-fit: contain;
    border-radius: 6px;
    opacity: 0;
    transition: opacity var(--motion-fast) var(--ease);
  }

  .stage-frame img.loaded {
    opacity: 1;
  }

  .face-box {
    position: absolute;
    border: 2.5px solid rgba(255, 255, 255, 0.96);
    box-shadow: 0 0 0 2px rgba(28, 31, 26, 0.65);
    border-radius: 4px;
    pointer-events: none;
  }

  .foot {
    padding: 0.6rem 1rem;
    background: rgba(255, 255, 255, 0.04);
    border-top: 1px solid rgba(255, 255, 255, 0.08);
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .foot-custom {
    flex: 1;
    min-width: 0;
  }

  .tag-summary {
    margin: 0;
    font-size: 0.82rem;
    color: rgba(244, 241, 234, 0.88);
  }

  .tag-label {
    color: rgba(244, 241, 234, 0.68);
    margin-right: 0.3rem;
  }

  .untagged {
    font-style: italic;
    color: rgba(244, 241, 234, 0.68);
  }

  .shortcut-hint {
    margin-left: auto;
    font-size: 0.74rem;
    color: rgba(244, 241, 234, 0.66);
    white-space: nowrap;
  }

  .nav {
    position: absolute;
    top: 50%;
    transform: translateY(-50%);
    width: 2.4rem;
    height: 2.4rem;
    border: 1px solid rgba(255, 255, 255, 0.18);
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
    color: rgba(244, 241, 234, 0.88);
    padding: 2rem;
    max-width: 34rem;
  }

  .missing-title {
    margin: 0 0 0.4rem;
    font-weight: 700;
    font-size: 1rem;
  }

  .missing-copy {
    margin: 0 0 0.75rem;
    font-size: 0.86rem;
    color: rgba(244, 241, 234, 0.78);
  }

  .missing-path {
    margin: 0;
    font-size: 0.75rem;
    color: rgba(244, 241, 234, 0.56);
    word-break: break-all;
  }
</style>
