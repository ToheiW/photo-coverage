<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { errorMessage, mediaUrl } from "$lib/api";
  import { onFileDrop } from "$lib/dragDrop";

  const IMAGE_EXTENSIONS = [
    "jpg",
    "jpeg",
    "png",
    "heic",
    "heif",
    "webp",
    "bmp",
    "gif",
  ];
  const IMAGE_EXTENSION_SET = new Set(IMAGE_EXTENSIONS);

  function isSupportedImagePath(path: string): boolean {
    const trimmed = path.trim();
    if (!trimmed || trimmed.endsWith("/") || trimmed.endsWith("\\")) {
      return false;
    }
    const base = trimmed.split(/[\\/]/).pop() ?? "";
    const dot = base.lastIndexOf(".");
    if (dot <= 0 || dot === base.length - 1) return false;
    const ext = base.slice(dot + 1).toLowerCase();
    return IMAGE_EXTENSION_SET.has(ext);
  }

  function basename(path: string): string {
    return path.split(/[\\/]/).pop() ?? path;
  }

  let {
    picturePath,
    onchange,
    variant = "landscape",
    disabled = false,
    label = "picture",
    hint = "Copied into Vault — original stays untouched.",
  }: {
    picturePath: string | null;
    onchange: (path: string | null) => void;
    variant?: "landscape" | "avatar";
    disabled?: boolean;
    label?: string;
    hint?: string;
  } = $props();

  let dragging = $state(false);
  let picking = $state(false);
  let failedPath = $state<string | null>(null);
  let validationError = $state("");

  let broken = $derived(picturePath !== null && failedPath === picturePath);
  let fileName = $derived(picturePath ? basename(picturePath) : "");

  async function chooseFile() {
    if (disabled || picking) return;
    picking = true;
    validationError = "";
    try {
      const picked = await open({
        multiple: false,
        title: `Choose ${label}`,
        filters: [
          {
            name: "Images",
            extensions: IMAGE_EXTENSIONS,
          },
        ],
      });
      if (typeof picked === "string") {
        if (!isSupportedImagePath(picked)) {
          validationError =
            "Choose an image file (JPG, PNG, HEIC, WebP, GIF, or BMP).";
          return;
        }
        failedPath = null;
        onchange(picked);
      }
    } catch (cause) {
      validationError = errorMessage(cause);
    } finally {
      picking = false;
    }
  }

  function removePicture() {
    if (disabled) return;
    validationError = "";
    failedPath = null;
    onchange(null);
  }

  onMount(() =>
    onFileDrop((type, paths) => {
      if (disabled) {
        dragging = false;
        return;
      }
      if (type === "enter" || type === "over") {
        dragging = true;
      } else if (type === "leave") {
        dragging = false;
      } else {
        dragging = false;
        const dropped = paths[0];
        if (!dropped) return;
        if (!isSupportedImagePath(dropped)) {
          validationError =
            "Drop an image file (JPG, PNG, HEIC, WebP, GIF, or BMP) — folders and other files aren't supported.";
          return;
        }
        validationError = "";
        failedPath = null;
        onchange(dropped);
      }
    }),
  );
</script>

<div class="picture-field" class:avatar-layout={variant === "avatar"}>
  <div
    class="picker"
    class:avatar={variant === "avatar"}
    class:dragging={dragging && !disabled}
    class:broken
    class:disabled
  >
    {#if picturePath && !broken}
      <img
        src={mediaUrl(picturePath)}
        alt={fileName ? `Selected ${label}: ${fileName}` : `Selected ${label}`}
        onerror={() => (failedPath = picturePath)}
      />
    {:else if picturePath && broken}
      <div class="broken-state" role="status">
        <span class="broken-title">Picture couldn't be loaded</span>
        <span class="broken-detail">Choose a new one or remove it.</span>
      </div>
    {:else}
      <span class="hint">
        {variant === "avatar" ? "No picture" : "Drop a picture here"}
      </span>
    {/if}

    {#if dragging && !disabled}
      <div class="drop-scrim" aria-live="polite">
        <span>{picturePath ? "Drop to replace" : "Drop picture here"}</span>
      </div>
    {/if}
  </div>

  <div class="controls">
    <div class="actions">
      <button
        type="button"
        class="btn small"
        disabled={disabled || picking}
        onclick={chooseFile}
      >
        {#if picking}
          Opening…
        {:else if picturePath}
          Replace picture…
        {:else}
          Choose picture…
        {/if}
      </button>
      {#if picturePath}
        <button
          type="button"
          class="btn small ghost"
          {disabled}
          onclick={removePicture}
        >
          Remove picture
        </button>
      {/if}
    </div>
    <p class="vault-hint muted">
      {#if picturePath && !broken && fileName}
        <span class="file-name" title={fileName}>{fileName}</span> ·
      {/if}
      {hint}
    </p>
  </div>
</div>

{#if validationError}
  <p class="field-error" role="alert">{validationError}</p>
{/if}

<style>
  .picture-field {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }

  .picture-field.avatar-layout {
    flex-direction: row;
    align-items: center;
    gap: 1rem;
  }

  .picker {
    position: relative;
    height: 130px;
    border: 1.5px dashed color-mix(in srgb, var(--ink) 24%, var(--line));
    border-radius: 12px;
    background: var(--surface-2);
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    color: var(--muted);
    font-size: 0.85rem;
    text-align: center;
    transition:
      border-color var(--motion-fast) var(--ease),
      background var(--motion-fast) var(--ease);
  }

  .picker.avatar {
    width: 96px;
    height: 96px;
    flex: none;
    border-radius: 50%;
    font-size: 0.78rem;
  }

  .picker.dragging {
    border-color: var(--accent);
    background: var(--accent-soft);
    color: var(--accent-dark);
  }

  .picker.broken {
    border-color: color-mix(in srgb, var(--danger) 45%, var(--line));
    background: var(--danger-soft);
  }

  .picker.disabled {
    opacity: 0.65;
  }

  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .hint {
    font-weight: 600;
    padding: 0 0.6rem;
  }

  .broken-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.2rem;
    padding: 0.5rem 0.75rem;
    color: var(--danger);
  }

  .broken-title {
    font-weight: 700;
    font-size: 0.8rem;
  }

  .broken-detail {
    font-size: 0.74rem;
    color: color-mix(in srgb, var(--danger) 80%, var(--ink));
  }

  .drop-scrim {
    position: absolute;
    inset: 0;
    background: color-mix(in srgb, var(--accent-soft) 92%, transparent);
    color: var(--accent-dark);
    font-weight: 700;
    font-size: 0.82rem;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0.5rem;
    pointer-events: none;
  }

  .controls {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 0;
    flex: 1;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    flex-wrap: wrap;
  }

  .vault-hint {
    margin: 0;
    font-size: 0.78rem;
    line-height: 1.35;
  }

  .file-name {
    font-weight: 600;
    color: var(--ink);
  }

  .field-error {
    margin: 0.35rem 0 0;
    font-size: 0.8rem;
    font-weight: 600;
    color: var(--danger);
  }
</style>
