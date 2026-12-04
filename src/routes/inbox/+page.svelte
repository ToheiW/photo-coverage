<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    errorMessage,
    mediaUrl,
    type InboxItem,
    type TriageOutcome,
  } from "$lib/api";
  import { inbox } from "$lib/inbox.svelte";
  import { unassigned } from "$lib/unassigned.svelte";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "$lib/components/ActivityPickerModal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import StatusNotice from "$lib/components/StatusNotice.svelte";
  import UnassignedTab from "$lib/components/UnassignedTab.svelte";

  interface InboxGroup {
    name: string;
    items: InboxItem[];
    newestMs: number;
  }

  let activeTab = $state<"inbox" | "unassigned">("inbox");
  let actionError = $state("");
  let notice = $state("");
  let lightboxIndex = $state<number | null>(null);
  let selectedPaths = $state<Set<string>>(new Set());
  let anchorPath = $state<string | null>(null);
  let pickerOpen = $state(false);
  let triaging = $state(false);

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

  let selectedOrderedPaths = $derived(
    orderedItems
      .filter((item) => selectedPaths.has(item.relativePath))
      .map((item) => item.relativePath),
  );

  let selectedCount = $derived(selectedOrderedPaths.length);

  let lightboxItems = $derived<LightboxItem[]>(
    orderedItems.map((item, idx) => ({
      id: idx + 1,
      path: item.path,
      fileName: item.fileName,
      exists: true,
    })),
  );

  $effect(() => {
    const valid = new Set(inbox.items.map((item) => item.relativePath));
    let changed = false;
    const next = new Set<string>();
    for (const rel of selectedPaths) {
      if (valid.has(rel)) {
        next.add(rel);
      } else {
        changed = true;
      }
    }
    if (changed) {
      selectedPaths = next;
    }
    if (anchorPath && !valid.has(anchorPath)) {
      anchorPath = null;
    }
  });

  function isSelected(relativePath: string): boolean {
    return selectedPaths.has(relativePath);
  }

  function handleTileClick(item: InboxItem, event: MouseEvent) {
    const rel = item.relativePath;
    if (event.shiftKey && anchorPath) {
      const anchorIdx = orderedItems.findIndex(
        (entry) => entry.relativePath === anchorPath,
      );
      const targetIdx = orderedItems.findIndex(
        (entry) => entry.relativePath === rel,
      );
      if (anchorIdx >= 0 && targetIdx >= 0) {
        const start = Math.min(anchorIdx, targetIdx);
        const end = Math.max(anchorIdx, targetIdx);
        const next = event.metaKey || event.ctrlKey
          ? new Set(selectedPaths)
          : new Set<string>();
        for (let i = start; i <= end; i += 1) {
          next.add(orderedItems[i].relativePath);
        }
        selectedPaths = next;
        return;
      }
    }

    if (event.metaKey || event.ctrlKey) {
      const next = new Set(selectedPaths);
      if (next.has(rel)) {
        next.delete(rel);
        if (anchorPath === rel) {
          anchorPath =
            orderedItems.find((entry) => next.has(entry.relativePath))
              ?.relativePath ?? null;
        }
      } else {
        next.add(rel);
        anchorPath = rel;
      }
      selectedPaths = next;
      return;
    }

    selectedPaths = new Set([rel]);
    anchorPath = rel;
  }

  function selectAll() {
    selectedPaths = new Set(orderedItems.map((item) => item.relativePath));
    anchorPath = orderedItems[0]?.relativePath ?? null;
  }

  function clearSelection() {
    selectedPaths = new Set();
    anchorPath = null;
  }

  function selectGroup(group: InboxGroup) {
    selectedPaths = new Set(group.items.map((item) => item.relativePath));
    anchorPath = group.items[0]?.relativePath ?? null;
  }

  function openLightbox(item: InboxItem) {
    const idx = orderedItems.findIndex(
      (entry) => entry.relativePath === item.relativePath,
    );
    if (idx >= 0) lightboxIndex = idx;
  }

  function isLightboxItemSelected(lightItem: LightboxItem): boolean {
    const match = orderedItems.find((entry) => entry.path === lightItem.path);
    return match ? selectedPaths.has(match.relativePath) : false;
  }

  function toggleLightboxSelection(lightItem: LightboxItem) {
    const match = orderedItems.find((entry) => entry.path === lightItem.path);
    if (!match) return;
    const next = new Set(selectedPaths);
    if (next.has(match.relativePath)) {
      next.delete(match.relativePath);
    } else {
      next.add(match.relativePath);
    }
    selectedPaths = next;
    anchorPath = match.relativePath;
  }

  onMount(() => {
    void inbox.load();
    void unassigned.load();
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

  function formatTriageNotice(
    verb: string,
    destination: string,
    outcome: TriageOutcome,
  ): string {
    const photoWord = outcome.moved === 1 ? "photo" : "photos";
    const dupWord = outcome.duplicatesSkipped === 1 ? "duplicate" : "duplicates";
    if (outcome.moved > 0 && outcome.duplicatesSkipped > 0) {
      return `${verb} ${outcome.moved} ${photoWord} ${destination} · ${outcome.duplicatesSkipped} ${dupWord} already in Vault skipped.`;
    }
    if (outcome.moved > 0) {
      return `${verb} ${outcome.moved} ${photoWord} ${destination}.`;
    }
    if (outcome.duplicatesSkipped > 0) {
      const skippedPhotoWord =
        outcome.duplicatesSkipped === 1 ? "photo" : "photos";
      return `${outcome.duplicatesSkipped} ${skippedPhotoWord} already in Vault (skipped).`;
    }
    return "";
  }

  async function assignSelectedToActivity(activity: PickedActivity) {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    triaging = true;
    actionError = "";
    notice = "";
    try {
      const outcome = await inbox.triageToActivity(
        selectedOrderedPaths,
        activity.id,
      );
      if (outcome) {
        pickerOpen = false;
        clearSelection();
        notice = formatTriageNotice("Assigned", `to ${activity.name}`, outcome);
      }
    } finally {
      triaging = false;
    }
  }

  async function moveSelectedToUnassigned() {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    triaging = true;
    actionError = "";
    notice = "";
    try {
      const outcome = await inbox.triageToUnassigned(selectedOrderedPaths);
      if (outcome) {
        clearSelection();
        void unassigned.load();
        notice = formatTriageNotice("Moved", "to Unassigned", outcome);
      }
    } finally {
      triaging = false;
    }
  }

  async function trashSelected() {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    const count = selectedOrderedPaths.length;
    triaging = true;
    actionError = "";
    notice = "";
    try {
      const ok = await inbox.trashItems(selectedOrderedPaths);
      if (ok) {
        clearSelection();
        notice = `Moved ${count} ${count === 1 ? "photo" : "photos"} to Trash.`;
      }
    } finally {
      triaging = false;
    }
  }
</script>

<div class="page-head">
  <div>
    <h1>Inbox</h1>
    <p class="muted">
      {#if activeTab === "inbox"}
        {#if inbox.count === 0}
          No untriaged photos waiting.
        {:else}
          {inbox.count} {inbox.count === 1 ? "photo" : "photos"} waiting to be filed.
        {/if}
      {:else if unassigned.count === 0}
        No Unassigned photos in your Vault.
      {:else}
        {unassigned.count} {unassigned.count === 1 ? "photo" : "photos"} filed without an activity.
      {/if}
    </p>
  </div>
  <div class="actions">
    {#if activeTab === "inbox"}
      {#if orderedItems.length > 0}
        <button
          type="button"
          class="btn"
          disabled={triaging || selectedCount === orderedItems.length}
          onclick={selectAll}
        >
          Select all
        </button>
        {#if selectedCount > 0}
          <button
            type="button"
            class="btn"
            disabled={triaging}
            onclick={clearSelection}
          >
            Clear
          </button>
        {/if}
      {/if}
      <button
        type="button"
        class="btn primary"
        disabled={inbox.importing}
        onclick={() => void pickPhotos()}
      >
        {inbox.importing ? "Importing…" : "Add photos…"}
      </button>
    {/if}
  </div>
</div>

<div class="view-tabs" role="tablist" aria-label="Inbox views">
  <button
    type="button"
    role="tab"
    class="view-tab"
    class:active={activeTab === "inbox"}
    aria-selected={activeTab === "inbox"}
    onclick={() => (activeTab = "inbox")}
  >
    <span>Inbox</span>
    <span class="tab-count">{inbox.count}</span>
  </button>
  <button
    type="button"
    role="tab"
    class="view-tab"
    class:active={activeTab === "unassigned"}
    aria-selected={activeTab === "unassigned"}
    onclick={() => (activeTab = "unassigned")}
  >
    <span>Unassigned</span>
    <span class="tab-count">{unassigned.count}</span>
  </button>
</div>

{#if activeTab === "unassigned"}
  <UnassignedTab />
{:else}
{#if inbox.error}
  <p class="banner-error">{inbox.error}</p>
{/if}
{#if actionError}
  <p class="banner-error">{actionError}</p>
{/if}
<StatusNotice message={notice} ondismiss={() => (notice = "")} />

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
  <div class="groups" class:with-triage-bar={selectedCount > 0}>
    {#each subfolderGroups as group (group.name)}
      <section class="group" aria-label={group.name}>
        <div class="group-head">
          <div class="group-title">
            <h2>{group.name}</h2>
            <span class="group-count muted">
              {group.items.length}
              {group.items.length === 1 ? "photo" : "photos"}
            </span>
          </div>
          <button
            type="button"
            class="btn group-select-btn"
            disabled={triaging}
            onclick={() => selectGroup(group)}
          >
            Select group
          </button>
        </div>
        <div class="grid">
          {#each group.items as item (item.relativePath)}
            {@const selected = isSelected(item.relativePath)}
            <article class="tile card" class:selected>
              <button
                type="button"
                class="thumb-btn"
                aria-label={`Select ${item.fileName}`}
                aria-pressed={selected}
                onclick={(event) => handleTileClick(item, event)}
                ondblclick={() => openLightbox(item)}
              >
                <img src={mediaUrl(item.path)} alt={item.fileName} loading="lazy" />
                <span class="select-check" class:checked={selected} aria-hidden="true">
                  {selected ? "✓" : ""}
                </span>
              </button>
              <div class="tile-foot">
                <span class="filename" title={item.fileName}>{item.fileName}</span>
                <div class="tile-actions">
                  <button
                    type="button"
                    class="icon-btn"
                    aria-label={`Preview ${item.fileName}`}
                    title="Preview full size"
                    onclick={() => openLightbox(item)}
                  >
                    Preview
                  </button>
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
            <div class="group-title">
              <h2>Loose photos</h2>
              <span class="group-count muted">
                {looseItems.length}
                {looseItems.length === 1 ? "photo" : "photos"}
              </span>
            </div>
          </div>
        {/if}
        <div class="grid">
          {#each looseItems as item (item.relativePath)}
            {@const selected = isSelected(item.relativePath)}
            <article class="tile card" class:selected>
              <button
                type="button"
                class="thumb-btn"
                aria-label={`Select ${item.fileName}`}
                aria-pressed={selected}
                onclick={(event) => handleTileClick(item, event)}
                ondblclick={() => openLightbox(item)}
              >
                <img src={mediaUrl(item.path)} alt={item.fileName} loading="lazy" />
                <span class="select-check" class:checked={selected} aria-hidden="true">
                  {selected ? "✓" : ""}
                </span>
              </button>
              <div class="tile-foot">
                <span class="filename" title={item.fileName}>{item.fileName}</span>
                <div class="tile-actions">
                  <button
                    type="button"
                    class="icon-btn"
                    aria-label={`Preview ${item.fileName}`}
                    title="Preview full size"
                    onclick={() => openLightbox(item)}
                  >
                    Preview
                  </button>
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

{#if selectedCount > 0}
  <div
    class="triage-bar"
    role="toolbar"
    aria-label="Inbox triage actions"
  >
    <div class="triage-summary">
      <strong>
        {selectedCount} {selectedCount === 1 ? "photo" : "photos"} selected
      </strong>
      <button
        type="button"
        class="clear-link"
        disabled={triaging}
        onclick={clearSelection}
      >
        Clear
      </button>
    </div>
    <div class="triage-actions">
      <button
        type="button"
        class="btn primary"
        disabled={triaging}
        onclick={() => (pickerOpen = true)}
      >
        Assign to activity…
      </button>
      <button
        type="button"
        class="btn"
        disabled={triaging}
        onclick={() => void moveSelectedToUnassigned()}
      >
        Move to Unassigned
      </button>
      <button
        type="button"
        class="btn danger"
        disabled={triaging}
        onclick={() => void trashSelected()}
      >
        Move to Trash
      </button>
    </div>
  </div>
{/if}

{#if pickerOpen}
  <ActivityPickerModal
    title="Assign to activity"
    subtitle={`Filing ${selectedCount} ${selectedCount === 1 ? "photo" : "photos"} from Inbox`}
    onselect={assignSelectedToActivity}
    onclose={() => (pickerOpen = false)}
  />
{/if}

{#if lightboxIndex !== null && lightboxItems.length > 0}
  <PhotoLightbox
    items={lightboxItems}
    initialIndex={lightboxIndex}
    isSelected={isLightboxItemSelected}
    ontoggleSelect={toggleLightboxSelection}
    onclose={() => (lightboxIndex = null)}
    ontrash={handleLightboxTrash}
  />
{/if}
{/if}

<style>
  .page-head {
    display: flex;
    align-items: flex-end;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 1rem;
  }

  .view-tabs {
    display: inline-flex;
    align-items: center;
    gap: 0.3rem;
    padding: 0.25rem;
    margin-bottom: 1.35rem;
    border-radius: 12px;
    background: var(--surface-2);
    border: 1px solid var(--line);
  }

  .view-tab {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    padding: 0.42rem 0.85rem;
    border: none;
    border-radius: 9px;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.88rem;
    font-weight: 600;
    cursor: pointer;
    transition: background var(--motion-fast) var(--ease),
      color var(--motion-fast) var(--ease);
  }

  .view-tab:hover {
    color: var(--ink);
  }

  .view-tab.active {
    background: var(--surface);
    color: var(--ink);
    box-shadow: 0 1px 3px rgba(28, 31, 26, 0.08);
  }

  .tab-count {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 1.3rem;
    height: 1.2rem;
    padding: 0 0.35rem;
    border-radius: 999px;
    font-size: 0.74rem;
    font-weight: 700;
    background: rgba(34, 38, 31, 0.08);
    color: var(--ink);
  }

  .view-tab.active .tab-count {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .page-head h1 {
    margin: 0;
  }

  .page-head p {
    margin: 0.25rem 0 0;
    font-size: 0.92rem;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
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

  .groups.with-triage-bar {
    padding-bottom: 5rem;
  }

  .group-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin-bottom: 0.75rem;
  }

  .group-title {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
  }

  .group-head h2 {
    margin: 0;
    font-size: 1rem;
  }

  .group-count {
    font-size: 0.84rem;
  }

  .group-select-btn {
    padding: 0.28rem 0.65rem;
    font-size: 0.8rem;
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
    border: 2px solid transparent;
    transition: border-color var(--motion-fast) var(--ease);
  }

  .tile.selected {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-soft);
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

  .triage-bar {
    position: sticky;
    bottom: 1rem;
    z-index: 20;
    margin-top: 1.25rem;
    padding: 0.75rem 1rem;
    border-radius: 14px;
    background: rgba(255, 253, 249, 0.96);
    backdrop-filter: blur(10px);
    border: 1px solid var(--line);
    box-shadow: 0 12px 32px rgba(28, 31, 26, 0.16);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    flex-wrap: wrap;
  }

  .triage-summary {
    display: inline-flex;
    align-items: center;
    gap: 0.75rem;
    font-size: 0.9rem;
  }

  .clear-link {
    border: none;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 0.84rem;
    font-weight: 600;
    cursor: pointer;
    padding: 0.2rem 0.35rem;
    border-radius: 6px;
  }

  .clear-link:hover {
    color: var(--ink);
    background: rgba(34, 38, 31, 0.06);
  }

  .triage-actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }

  .btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.32);
  }

  .btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
