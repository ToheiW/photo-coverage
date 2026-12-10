<script lang="ts">
  import { onMount } from "svelte";
  import { replaceState } from "$app/navigation";
  import { open } from "@tauri-apps/plugin-dialog";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import {
    api,
    errorMessage,
    type InboxItem,
    type TriageOutcome,
  } from "$lib/api";
  import { inbox } from "$lib/inbox.svelte";
  import {
    applySelectionClick,
    pruneSelection,
    toggleSelectionGroup,
    toggleSelectionKey,
  } from "$lib/photoSelection";
  import { unassigned } from "$lib/unassigned.svelte";
  import { isTypingTarget } from "$lib/utils";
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
  let noticeActivity = $state<PickedActivity | null>(null);
  let lightboxIndex = $state<number | null>(null);
  let selectedPaths = $state<Set<string>>(new Set());
  let anchorPath = $state<string | null>(null);
  let pickerOpen = $state(false);
  let triaging = $state(false);
  let confirmingBulkTrash = $state(false);
  let vaultInboxPath = $state<string | null>(null);

  let inboxTabEl = $state<HTMLButtonElement | null>(null);
  let unassignedTabEl = $state<HTMLButtonElement | null>(null);
  let unassignedTabRef = $state<UnassignedTab | null>(null);
  let unassignedSelection = $state({
    selectedCount: 0,
    totalCount: 0,
    busy: false,
  });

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

  $effect(() => {
    void selectedCount;
    confirmingBulkTrash = false;
  });

  $effect(() => {
    if (typeof document === "undefined") return;
    if (activeTab === "inbox" && selectedCount > 0) {
      document.documentElement.style.setProperty("--toast-bottom", "5.5rem");
      return () => {
        document.documentElement.style.removeProperty("--toast-bottom");
      };
    }
    if (activeTab === "inbox") {
      document.documentElement.style.removeProperty("--toast-bottom");
    }
  });

  function formatPhotoDate(modifiedMs: number): string {
    if (!Number.isFinite(modifiedMs) || modifiedMs <= 0) return "";
    return new Date(modifiedMs).toLocaleDateString(undefined, {
      month: "short",
      day: "numeric",
      year: "numeric",
    });
  }

  function setNotice(message: string, activity: PickedActivity | null = null) {
    notice = message;
    noticeActivity = activity;
  }

  function clearNotice() {
    notice = "";
    noticeActivity = null;
  }

  function syncTabUrl(tab: "inbox" | "unassigned") {
    if (typeof window === "undefined") return;
    try {
      const url = new URL(window.location.href);
      if (tab === "unassigned") {
        url.searchParams.set("tab", "unassigned");
      } else {
        url.searchParams.delete("tab");
      }
      replaceState(`${url.pathname}${url.search}${url.hash}`, {});
    } catch {
      // Ignore URL sync failures in test environments without the SvelteKit router.
    }
  }

  function selectTab(tab: "inbox" | "unassigned", focusTab = false) {
    if (tab !== activeTab) {
      clearSelection();
      activeTab = tab;
      syncTabUrl(tab);
    }
    if (focusTab) {
      (tab === "inbox" ? inboxTabEl : unassignedTabEl)?.focus();
    }
  }

  function handleTabKeydown(event: KeyboardEvent) {
    if (
      event.key === "ArrowRight" ||
      event.key === "ArrowLeft" ||
      event.key === "Home" ||
      event.key === "End"
    ) {
      event.preventDefault();
      if (event.key === "Home") {
        selectTab("inbox", true);
      } else if (event.key === "End") {
        selectTab("unassigned", true);
      } else {
        selectTab(activeTab === "inbox" ? "unassigned" : "inbox", true);
      }
    }
  }

  function isSelected(relativePath: string): boolean {
    return selectedPaths.has(relativePath);
  }

  function isGroupSelected(items: readonly InboxItem[]): boolean {
    return (
      items.length > 0 &&
      items.every((item) => selectedPaths.has(item.relativePath))
    );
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

  function toggleTileSelection(item: InboxItem) {
    const next = toggleSelectionKey(
      selectedPaths,
      item.relativePath,
      orderedPaths,
      anchorPath,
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
    confirmingBulkTrash = false;
  }

  function toggleGroup(items: readonly InboxItem[]) {
    const keys = items.map((item) => item.relativePath);
    const next = toggleSelectionGroup(selectedPaths, keys);
    selectedPaths = next.selected;
    anchorPath = next.anchor;
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (activeTab !== "inbox") return;
    if (event.defaultPrevented || isTypingTarget(event.target)) return;
    if (
      typeof document !== "undefined" &&
      document.querySelector('[role="dialog"]') !== null
    ) {
      return;
    }

    const key = event.key.toLowerCase();
    if ((event.metaKey || event.ctrlKey) && !event.altKey && key === "a") {
      if (orderedPaths.length === 0 || triaging) return;
      event.preventDefault();
      selectAll();
      return;
    }

    if (event.key === "Escape") {
      if (confirmingBulkTrash) {
        event.preventDefault();
        confirmingBulkTrash = false;
      } else if (selectedCount > 0 && !triaging) {
        event.preventDefault();
        clearSelection();
      }
      return;
    }

    if (
      !event.metaKey &&
      !event.ctrlKey &&
      !event.altKey &&
      key === "a" &&
      selectedCount > 0 &&
      !triaging
    ) {
      event.preventDefault();
      pickerOpen = true;
    }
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
    const next = toggleSelectionKey(
      selectedPaths,
      match.relativePath,
      orderedPaths,
      anchorPath,
    );
    selectedPaths = next.selected;
    anchorPath = next.anchor;
  }

  function handleLightboxAssign(lightItem: LightboxItem) {
    const match = orderedItems.find((entry) => entry.path === lightItem.path);
    if (!match) return;
    selectedPaths = new Set([match.relativePath]);
    anchorPath = match.relativePath;
    lightboxIndex = null;
    pickerOpen = true;
  }

  onMount(() => {
    if (typeof window !== "undefined") {
      try {
        const params = new URLSearchParams(window.location.search);
        if (params.get("tab") === "unassigned") {
          activeTab = "unassigned";
        }
      } catch {
        // Ignore query parsing errors.
      }
    }
    void inbox.load();
    void unassigned.load();
    void (async () => {
      try {
        const status = await api.getVaultStatus();
        if (status.state === "ready") {
          const base = status.vaultPath.replace(/[\\/]+$/, "");
          vaultInboxPath = `${base}/inbox`;
        }
      } catch {
        // Optional helper for "Open Inbox folder" button.
      }
    })();
  });

  async function pickPhotos() {
    actionError = "";
    let picked: string | string[] | null = null;
    try {
      picked = await open({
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
    } catch (cause) {
      actionError = errorMessage(cause);
      return;
    }
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (paths.length > 0) {
      await inbox.importPaths(paths);
    }
  }

  async function openInboxFolder() {
    if (!vaultInboxPath) return;
    actionError = "";
    try {
      await revealItemInDir(vaultInboxPath);
    } catch (cause) {
      actionError = errorMessage(cause);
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
    clearNotice();
    try {
      const ok = await inbox.trashItems([item.relativePath]);
      if (!ok) return;
      setNotice(`Moved ${item.fileName} to macOS Trash.`);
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
      return `${verb} ${outcome.moved} ${photoWord} ${destination} · ${outcome.duplicatesSkipped} ${dupWord} already in Vault left in Inbox.`;
    }
    if (outcome.moved > 0) {
      return `${verb} ${outcome.moved} ${photoWord} ${destination}.`;
    }
    if (outcome.duplicatesSkipped > 0) {
      const skippedPhotoWord =
        outcome.duplicatesSkipped === 1 ? "photo" : "photos";
      return `${outcome.duplicatesSkipped} ${skippedPhotoWord} already in Vault (left in Inbox).`;
    }
    return "";
  }

  async function assignSelectedToActivity(activity: PickedActivity) {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    triaging = true;
    actionError = "";
    clearNotice();
    try {
      const outcome = await inbox.triageToActivity(
        selectedOrderedPaths,
        activity.id,
      );
      if (!outcome) {
        const message =
          inbox.error || "Could not assign photos to that activity.";
        inbox.dismissError();
        throw new Error(message);
      }
      pickerOpen = false;
      clearSelection();
      setNotice(
        formatTriageNotice("Assigned", `to ${activity.name}`, outcome),
        outcome.moved > 0 ? activity : null,
      );
    } finally {
      triaging = false;
    }
  }

  async function moveSelectedToUnassigned() {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    triaging = true;
    actionError = "";
    clearNotice();
    try {
      const outcome = await inbox.triageToUnassigned(selectedOrderedPaths);
      if (outcome) {
        clearSelection();
        void unassigned.load();
        setNotice(formatTriageNotice("Moved", "to Unassigned", outcome));
      }
    } finally {
      triaging = false;
    }
  }

  function requestTrashSelected() {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    if (selectedOrderedPaths.length > 1 && !confirmingBulkTrash) {
      confirmingBulkTrash = true;
      return;
    }
    void trashSelected();
  }

  async function trashSelected() {
    if (selectedOrderedPaths.length === 0 || triaging) return;
    const count = selectedOrderedPaths.length;
    triaging = true;
    confirmingBulkTrash = false;
    actionError = "";
    clearNotice();
    try {
      const ok = await inbox.trashItems(selectedOrderedPaths);
      if (ok) {
        clearSelection();
        setNotice(
          `Moved ${count} ${count === 1 ? "photo" : "photos"} to macOS Trash.`,
        );
      }
    } finally {
      triaging = false;
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="page-head">
  <div>
    <h1>{activeTab === "inbox" ? "Inbox" : "Unassigned"}</h1>
    <p class="muted">
      {#if activeTab === "inbox"}
        {#if inbox.count === 0}
          No photos waiting to be filed.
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
      {/if}
      <button
        type="button"
        class="btn primary"
        disabled={inbox.importing}
        onclick={() => void pickPhotos()}
      >
        {inbox.importing ? "Importing…" : "Add photos…"}
      </button>
    {:else if unassignedSelection.totalCount > 0}
      <button
        type="button"
        class="btn"
        disabled={unassignedSelection.busy ||
          unassignedSelection.selectedCount === unassignedSelection.totalCount}
        onclick={() => unassignedTabRef?.selectAll()}
      >
        Select all
      </button>
    {/if}
  </div>
</div>

<div class="view-tabs" role="tablist" aria-label="Inbox views">
  <button
    bind:this={inboxTabEl}
    id="tab-inbox"
    type="button"
    role="tab"
    class="view-tab"
    class:active={activeTab === "inbox"}
    aria-selected={activeTab === "inbox"}
    aria-controls="panel-inbox"
    tabindex={activeTab === "inbox" ? 0 : -1}
    onclick={() => selectTab("inbox")}
    onkeydown={handleTabKeydown}
  >
    <span>Inbox</span>
    <span class="tab-count tabular-nums">{inbox.count}</span>
  </button>
  <button
    bind:this={unassignedTabEl}
    id="tab-unassigned"
    type="button"
    role="tab"
    class="view-tab"
    class:active={activeTab === "unassigned"}
    aria-selected={activeTab === "unassigned"}
    aria-controls="panel-unassigned"
    tabindex={activeTab === "unassigned" ? 0 : -1}
    onclick={() => selectTab("unassigned")}
    onkeydown={handleTabKeydown}
  >
    <span>Unassigned</span>
    <span class="tab-count tabular-nums">{unassigned.count}</span>
  </button>
</div>

{#if activeTab === "unassigned"}
  <div id="panel-unassigned" role="tabpanel" aria-labelledby="tab-unassigned">
    <UnassignedTab
      bind:this={unassignedTabRef}
      onopenInbox={() => selectTab("inbox")}
      onselectionchange={(info) => (unassignedSelection = info)}
    />
  </div>
{:else}
  <div id="panel-inbox" role="tabpanel" aria-labelledby="tab-inbox">
    {#if inbox.error && orderedItems.length > 0}
      <div class="banner-error alert-banner" role="alert">
        <span>{inbox.error}</span>
        <button
          type="button"
          class="error-dismiss"
          aria-label="Dismiss error"
          onclick={() => inbox.dismissError()}
        >
          ✕
        </button>
      </div>
    {/if}
    {#if actionError}
      <div class="banner-error alert-banner" role="alert">
        <span>{actionError}</span>
        <button
          type="button"
          class="error-dismiss"
          aria-label="Dismiss error"
          onclick={() => (actionError = "")}
        >
          ✕
        </button>
      </div>
    {/if}
    <StatusNotice message={notice} ondismiss={clearNotice}>
      {#snippet actions()}
        {#if noticeActivity}
          <a class="btn small" href={`/activities/${noticeActivity.id}`}>
            Open activity
          </a>
        {/if}
      {/snippet}
    </StatusNotice>

    {#snippet photoTile(item: InboxItem)}
      <PhotoTile
        path={item.path}
        fileName={item.fileName}
        meta={formatPhotoDate(item.modifiedMs)}
        selected={isSelected(item.relativePath)}
        disabled={triaging}
        onselect={(event) => handleTileClick(item, event)}
        ontoggle={() => toggleTileSelection(item)}
        onpreview={() => openLightbox(item)}
        onreveal={() => void reveal(item)}
        ontrash={() => void discardItem(item)}
      />
    {/snippet}

    {#if inbox.loading}
      <p class="muted" role="status">Scanning Inbox…</p>
    {:else if inbox.error && orderedItems.length === 0}
      <section class="empty error-state" role="alert">
        <h2>Couldn't load Inbox</h2>
        <p class="muted">{inbox.error}</p>
        <div class="empty-actions">
          <button
            type="button"
            class="btn primary"
            onclick={() => void inbox.load()}
          >
            Retry
          </button>
        </div>
      </section>
    {:else if orderedItems.length === 0}
      <section class="empty">
        <h2>Your Inbox is clear</h2>
        <p class="muted">
          Drop photos or folders anywhere onto this window, onto the macOS Dock
          icon, or directly into your Vault's <code>inbox/</code> folder in Finder.
        </p>
        <div class="empty-actions">
          <button
            type="button"
            class="btn primary"
            disabled={inbox.importing}
            onclick={() => void pickPhotos()}
          >
            {inbox.importing ? "Importing…" : "Add photos…"}
          </button>
          {#if vaultInboxPath}
            <button
              type="button"
              class="btn"
              onclick={() => void openInboxFolder()}
            >
              Open Inbox folder
            </button>
          {/if}
        </div>
      </section>
    {:else}
      <div class="inbox-shell">
        {#if selectedCount > 0}
          <div class="selection-bar-slot">
            <PhotoSelectionBar
              count={selectedCount}
              ariaLabel="Inbox filing actions"
              disabled={triaging}
              hint="Shift-click for range · ⌘A all · Esc clear"
              onclear={clearSelection}
            >
              {#if confirmingBulkTrash}
                <span class="confirm-prompt">
                  Move {selectedCount} photos to macOS Trash?
                </span>
                <button
                  type="button"
                  class="btn danger-solid"
                  disabled={triaging}
                  onclick={() => void trashSelected()}
                >
                  Confirm move to Trash
                </button>
                <button
                  type="button"
                  class="btn"
                  disabled={triaging}
                  onclick={() => (confirmingBulkTrash = false)}
                >
                  Cancel
                </button>
              {:else}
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
                  onclick={requestTrashSelected}
                >
                  Move to Trash
                </button>
              {/if}
            </PhotoSelectionBar>
          </div>
        {/if}

        <div class="groups" class:with-triage-bar={selectedCount > 0}>
          {#each subfolderGroups as group (group.name)}
            {@const groupAllSelected = isGroupSelected(group.items)}
            <section class="group" aria-label={group.name}>
              <div class="group-head">
                <div class="group-title">
                  <h2>{group.name}</h2>
                  <span class="group-count muted tabular-nums">
                    {group.items.length}
                    {group.items.length === 1 ? "photo" : "photos"}
                  </span>
                </div>
                <button
                  type="button"
                  class="btn group-select-btn"
                  aria-pressed={groupAllSelected}
                  disabled={triaging}
                  onclick={() => toggleGroup(group.items)}
                >
                  {groupAllSelected ? "Deselect group" : "Select group"}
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
            {@const rootAllSelected = isGroupSelected(rootItems)}
            <section class="group" aria-label="Individual photos">
              {#if subfolderGroups.length > 0}
                <div class="group-head">
                  <div class="group-title">
                    <h2>Individual photos</h2>
                    <span class="group-count muted tabular-nums">
                      {rootItems.length}
                      {rootItems.length === 1 ? "photo" : "photos"}
                    </span>
                  </div>
                  <button
                    type="button"
                    class="btn group-select-btn"
                    aria-pressed={rootAllSelected}
                    disabled={triaging}
                    onclick={() => toggleGroup(rootItems)}
                  >
                    {rootAllSelected ? "Deselect group" : "Select group"}
                  </button>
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
        busy={triaging}
        isSelected={isLightboxItemSelected}
        ontoggleSelect={toggleLightboxSelection}
        actionLabel="Assign to activity…"
        onaction={handleLightboxAssign}
        onclose={() => (lightboxIndex = null)}
        ontrash={handleLightboxTrash}
      />
    {/if}
  </div>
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

  .alert-banner {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    margin: 0 0 0.75rem;
  }

  .error-dismiss {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 28px;
    min-height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: inherit;
    font-size: 0.8rem;
    cursor: pointer;
    opacity: 0.8;
  }

  .error-dismiss:hover {
    opacity: 1;
    background: rgba(171, 67, 43, 0.12);
  }

  .empty h2 {
    margin: 0 0 0.5rem;
    font-size: 1.1rem;
    color: var(--ink);
  }

  .empty p {
    margin: 0 auto;
    max-width: 34rem;
    font-size: 0.92rem;
  }

  .empty-actions {
    margin-top: 1.1rem;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
    flex-wrap: wrap;
  }

  .inbox-shell {
    display: flex;
    flex-direction: column;
  }

  .selection-bar-slot {
    order: 2;
    position: sticky;
    bottom: 1rem;
    z-index: 25;
  }

  .groups {
    order: 1;
    display: flex;
    flex-direction: column;
    gap: 1.75rem;
  }

  .groups.with-triage-bar {
    padding-bottom: 1rem;
  }

  .confirm-prompt {
    font-size: 0.86rem;
    font-weight: 600;
    color: var(--danger);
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
    min-width: 0;
  }

  .group-head h2 {
    margin: 0;
    font-size: 1rem;
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .group-count {
    flex: none;
    font-size: 0.84rem;
  }

  .group-select-btn {
    flex: none;
    padding: 0.28rem 0.65rem;
    font-size: 0.8rem;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
    gap: 0.9rem;
  }
</style>
