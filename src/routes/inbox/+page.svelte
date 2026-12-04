<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { errorMessage, mediaUrl, type InboxItem } from "$lib/api";
  import { inbox } from "$lib/inbox.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";

  interface InboxGroup {
    name: string;
    items: InboxItem[];
    newestMs: number;
  }

  let actionError = $state("");
  let lightboxIndex = $state<number | null>(null);

  let subfolderGroups = $derived.by<InboxGroup[]>(() => {
    const byFolder = new Map<string, InboxItem[]>();
    for (const item of inbox.items) {
      if (!item.subfolder) continue;
      const list = byFolder.get(item.subfolder) ?? [];
      list.push(item);
      byFolder.set(item.subfolder, list);
    }
    const groups: InboxGroup[] = [];
    for (const [name, items] of byFolder.entries()) {
      const sorted = [...items].sort(
        (a, b) =>
          b.modifiedMs - a.modifiedMs ||
          a.relativePath.localeCompare(b.relativePath),
      );
      groups.push({
        name,
        items: sorted,
        newestMs: sorted[0]?.modifiedMs ?? 0,
      });
    }
    groups.sort(
      (a, b) => b.newestMs - a.newestMs || a.name.localeCompare(b.name),
    );
    return groups;
  });

  let looseItems = $derived(
    inbox.items
      .filter((item) => item.subfolder === null)
      .sort(
        (a, b) =>
          b.modifiedMs - a.modifiedMs ||
          a.relativePath.localeCompare(b.relativePath),
      ),
  );

  let orderedItems = $derived<InboxItem[]>([
    ...subfolderGroups.flatMap((group) => group.items),
    ...looseItems,
  ]);

  let lightboxItems = $derived<LightboxItem[]>(
    orderedItems.map((item, idx) => ({
      id: idx + 1,
      path: item.path,
      fileName: item.fileName,
      exists: true,
    })),
  );

  function openLightbox(item: InboxItem) {
    const idx = orderedItems.findIndex(
      (entry) => entry.relativePath === item.relativePath,
    );
    if (idx >= 0) lightboxIndex = idx;
  }

  onMount(() => {
    void inbox.load();
  });

  async function pickPhotos() {
    actionError = "";
    const picked = await open({
      multiple: true,
      title: "Add photos to Inbox",
      filters: [
        {
          name: "Images",
          extensions: [
            "jpg",
            "jpeg",
            "png",
            "heic",
            "heif",
            "webp",
            "bmp",
            "gif",
          ],
        },
      ],
    });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (paths.length > 0) {
      await inbox.importPaths(paths);
    }
  }

  async function reveal(item: InboxItem) {
    actionError = "";
    try {
      await revealItemInDir(item.path);
    } catch (cause) {
      actionError = errorMessage(cause);
    }
  }

  async function discardItem(item: InboxItem) {
    actionError = "";
    const ok = await inbox.trashItems([item.relativePath]);
    if (!ok) return;
    if (lightboxIndex !== null) {
      if (orderedItems.length === 0) {
        lightboxIndex = null;
      } else {
        lightboxIndex = Math.min(lightboxIndex, orderedItems.length - 1);
      }
    }
  }

  function handleLightboxTrash(lightItem: LightboxItem) {
    const match = orderedItems.find((entry) => entry.path === lightItem.path);
    if (match) void discardItem(match);
  }
</script>

<div class="page-head">
  <div>
    <h1>Inbox</h1>
    <p class="muted">
      {#if inbox.count === 0}
        No untriaged photos waiting.
      {:else}
        {inbox.count} {inbox.count === 1 ? "photo" : "photos"} waiting to be filed.
      {/if}
    </p>
  </div>
  <div class="actions">
    <button
      type="button"
      class="btn primary"
      disabled={inbox.importing}
      onclick={() => void pickPhotos()}
    >
      {inbox.importing ? "Importing…" : "Add photos…"}
    </button>
  </div>
</div>

{#if inbox.error}
  <p class="banner-error">{inbox.error}</p>
{/if}
{#if actionError}
  <p class="banner-error">{actionError}</p>
{/if}

{#if inbox.loading}
  <p class="muted">Scanning Inbox…</p>
{:else if orderedItems.length === 0}
  <section class="empty card">
    <h2>Your Inbox is clear</h2>
    <p class="muted">
      Drop photos or folders anywhere onto this window, onto the macOS Dock
      icon, or directly into your Vault's <code>inbox/</code> folder in Finder.
    </p>
  </section>
{:else}
  <div class="groups">
    {#each subfolderGroups as group (group.name)}
      <section class="group" aria-label={group.name}>
        <div class="group-head">
          <h2>{group.name}</h2>
          <span class="group-count muted">
            {group.items.length}
            {group.items.length === 1 ? "photo" : "photos"}
          </span>
        </div>
        <div class="grid">
          {#each group.items as item (item.relativePath)}
            <article class="tile card">
              <button
                type="button"
                class="thumb-btn"
                aria-label={`Preview ${item.fileName}`}
                onclick={() => openLightbox(item)}
              >
                <img src={mediaUrl(item.path)} alt={item.fileName} loading="lazy" />
              </button>
              <div class="tile-foot">
                <span class="filename" title={item.fileName}>{item.fileName}</span>
                <div class="tile-actions">
                  <button
                    type="button"
                    class="icon-btn"
                    aria-label={`Reveal ${item.fileName} in Finder`}
                    title="Reveal in Finder"
                    onclick={() => void reveal(item)}
                  >
                    Reveal
                  </button>
                  <button
                    type="button"
                    class="icon-btn danger"
                    aria-label={`Move ${item.fileName} to Trash`}
                    title="Move to Trash"
                    onclick={() => void discardItem(item)}
                  >
                    Trash
                  </button>
                </div>
              </div>
            </article>
          {/each}
        </div>
      </section>
    {/each}

    {#if looseItems.length > 0}
      <section class="group" aria-label="Loose photos">
        {#if subfolderGroups.length > 0}
          <div class="group-head">
            <h2>Loose photos</h2>
            <span class="group-count muted">
              {looseItems.length}
              {looseItems.length === 1 ? "photo" : "photos"}
            </span>
          </div>
        {/if}
        <div class="grid">
          {#each looseItems as item (item.relativePath)}
            <article class="tile card">
              <button
                type="button"
                class="thumb-btn"
                aria-label={`Preview ${item.fileName}`}
                onclick={() => openLightbox(item)}
              >
                <img src={mediaUrl(item.path)} alt={item.fileName} loading="lazy" />
              </button>
              <div class="tile-foot">
                <span class="filename" title={item.fileName}>{item.fileName}</span>
                <div class="tile-actions">
                  <button
                    type="button"
                    class="icon-btn"
                    aria-label={`Reveal ${item.fileName} in Finder`}
                    title="Reveal in Finder"
                    onclick={() => void reveal(item)}
                  >
                    Reveal
                  </button>
                  <button
                    type="button"
                    class="icon-btn danger"
                    aria-label={`Move ${item.fileName} to Trash`}
                    title="Move to Trash"
                    onclick={() => void discardItem(item)}
                  >
                    Trash
                  </button>
                </div>
              </div>
            </article>
          {/each}
        </div>
      </section>
    {/if}
  </div>
{/if}

{#if lightboxIndex !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxIndex}
    onclose={() => (lightboxIndex = null)}
    ontrash={handleLightboxTrash}
  />
{/if}

<style>
  .page-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1.5rem;
  }

  .page-head h1 {
    margin: 0;
  }

  .page-head p {
    margin: 0.25rem 0 0;
    font-size: 0.92rem;
  }

  .empty {
    padding: 2.5rem 2rem;
    text-align: center;
  }

  .empty h2 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
  }

  .empty p {
    margin: 0 auto;
    max-width: 34rem;
    font-size: 0.92rem;
  }

  .groups {
    display: flex;
    flex-direction: column;
    gap: 1.75rem;
  }

  .group-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.75rem;
  }

  .group-head h2 {
    margin: 0;
    font-size: 1rem;
  }

  .group-count {
    font-size: 0.84rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 0.9rem;
  }

  .tile {
    padding: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
  }

  .thumb-btn {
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
    gap: 0.35rem;
  }

  .icon-btn {
    flex: 1;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink);
    font-size: 0.76rem;
    font-weight: 600;
    padding: 0.25rem 0.45rem;
    border-radius: 7px;
    cursor: pointer;
  }

  .icon-btn:hover {
    background: var(--surface-2);
  }

  .icon-btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.28);
  }

  .icon-btn.danger:hover {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
