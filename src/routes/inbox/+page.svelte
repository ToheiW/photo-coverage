<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    errorMessage,
    type InboxItem,
    type TriageOutcome,
  } from "$lib/api";
  import { inbox } from "$lib/inbox.svelte";
  import {
    applySelectionClick,
    pruneSelection,
    toggleSelectionKey,
  } from "$lib/photoSelection";
  import { unassigned } from "$lib/unassigned.svelte";
  import ActivityPickerModal, {
    type PickedActivity,
  } from "$lib/components/ActivityPickerModal.svelte";
  import PhotoLightbox, {
    type LightboxItem,
  } from "$lib/components/PhotoLightbox.svelte";
  import PhotoSelectionBar from "$lib/components/PhotoSelectionBar.svelte";
  import PhotoTile from "$lib/components/PhotoTile.svelte";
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

  let rootItems = $derived(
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
    ...rootItems,
  ]);

  let orderedPaths = $derived(orderedItems.map((item) => item.relativePath));

  let selectedOrderedPaths = $derived(
    orderedPaths.filter((rel) => selectedPaths.has(rel)),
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
    const pruned = pruneSelection(
      { selected: selectedPaths, anchor: anchorPath },
      valid,
    );
    if (pruned) {
      selectedPaths = pruned.selected;
      anchorPath = pruned.anchor;
    }
    if (orderedItems.length === 0) {
      lightboxIndex = null;
    } else if (lightboxIndex !== null && lightboxIndex >= orderedItems.length) {
      lightboxIndex = orderedItems.length - 1;
    }
  });

  function isSelected(relativePath: string): boolean {
    return selectedPaths.has(relativePath);
  }

  function handleTileClick(item: InboxItem, event: MouseEvent) {
    const next = applySelectionClick(
      orderedPaths,
      { selected: selectedPaths, anchor: anchorPath },
      item.relativePath,
      event,
    );
    selectedPaths = next.selected;
    anchorPath = next.anchor;
  }

  function selectAll() {
    selectedPaths = new Set(orderedPaths);
    anchorPath = orderedPaths[0] ?? null;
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
    const next = toggleSelectionKey(selectedPaths, match.relativePath);
    selectedPaths = next.selected;
    anchorPath = next.anchor;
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
    if (triaging) return;
    triaging = true;
    actionError = "";
    try {
      const ok = await inbox.trashItems([item.relativePath]);
      if (!ok) return;
      if (lightboxIndex !== null) {
        if (orderedItems.length === 0) {
          lightboxIndex = null;
        } else {
          lightboxIndex = Math.min(lightboxIndex, orderedItems.length - 1);
        }
      }
    } finally {
      triaging = false;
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
      if (!outcome) {
        throw new Error(inbox.error || "Could not assign photos to that activity.");
      }
      pickerOpen = false;
      clearSelection();
      notice = formatTriageNotice("Assigned", `to ${activity.name}`, outcome);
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

{#snippet photoTile(item: InboxItem)}
  <PhotoTile
    path={item.path}
    fileName={item.fileName}
    selected={isSelected(item.relativePath)}
    disabled={triaging}
    onselect={(event) => handleTileClick(item, event)}
    onpreview={() => openLightbox(item)}
    onreveal={() => void reveal(item)}
    ontrash={() => void discardItem(item)}
  />
{/snippet}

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
            {@render photoTile(item)}
          {/each}
        </div>
      </section>
    {/each}

    {#if rootItems.length > 0}
      <section class="group" aria-label="Individual photos">
        {#if subfolderGroups.length > 0}
          <div class="group-head">
            <div class="group-title">
              <h2>Individual photos</h2>
              <span class="group-count muted">
                {rootItems.length}
                {rootItems.length === 1 ? "photo" : "photos"}
              </span>
            </div>
          </div>
        {/if}
        <div class="grid">
          {#each rootItems as item (item.relativePath)}
            {@render photoTile(item)}
          {/each}
        </div>
      </section>
    {/if}
  </div>
{/if}

{#if selectedCount > 0}
  <PhotoSelectionBar
    count={selectedCount}
    ariaLabel="Inbox triage actions"
    disabled={triaging}
    onclear={clearSelection}
  >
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
  </PhotoSelectionBar>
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

  .btn.danger {
    color: var(--danger);
    border-color: rgba(171, 67, 43, 0.32);
  }

  .btn.danger:hover:not(:disabled) {
    background: rgba(171, 67, 43, 0.08);
  }
</style>
