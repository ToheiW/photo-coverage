<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, errorMessage, type VaultStatus } from "$lib/api";

  let {
    status,
    onready,
  }: {
    status: Exclude<VaultStatus, { state: "ready" }>;
    onready: (next: VaultStatus) => void;
  } = $props();

  let busy = $state(false);
  let error = $state("");

  async function createNewVault() {
    error = "";
    const chosen = await open({
      directory: true,
      multiple: false,
      title: "Choose a folder for your new Vault",
    });
    if (typeof chosen !== "string" || !chosen) return;
    busy = true;
    try {
      const next = await api.setupVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }

  async function openExistingVault(title: string) {
    error = "";
    const chosen = await open({
      directory: true,
      multiple: false,
      title,
    });
    if (typeof chosen !== "string" || !chosen) return;
    busy = true;
    try {
      const next = await api.openExistingVault(chosen);
      onready(next);
    } catch (cause) {
      error = errorMessage(cause);
    } finally {
      busy = false;
    }
  }
</script>

<div class="gate-shell">
  <section class="card gate-card">
    <div class="brand-line">
      <span class="mark" aria-hidden="true">◉</span>
      <span>Photo Coverage</span>
    </div>

    {#if status.state === "needs_setup"}
      <h1>Set up your Vault</h1>
      <p class="muted copy">
        Photo Coverage keeps your live database, Inbox, and managed photos in
        one self-contained Vault folder that you control.
      </p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={createNewVault}
          disabled={busy}
        >
          {busy ? "Setting up…" : "Create new Vault…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={busy}
        >
          Open existing Vault…
        </button>
      </div>
    {:else if status.state === "missing_vault"}
      <h1>Vault not found</h1>
      <p class="muted copy">
        The configured Vault folder could not be opened. It may have been moved,
        renamed, or stored on a drive that is not connected. No new database was
        created.
      </p>
      <p class="path-box">{status.configuredPath}</p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={() => openExistingVault("Locate your Vault folder")}
          disabled={busy}
        >
          {busy ? "Opening…" : "Locate Vault…"}
        </button>
        <button
          class="btn"
          type="button"
          onclick={createNewVault}
          disabled={busy}
        >
          Create new Vault…
        </button>
      </div>
    {:else if status.state === "needs_migration"}
      <h1>Existing database found</h1>
      <p class="muted copy">
        An existing Photo Coverage database was found in Application Support and
        has been left untouched. Guided migration into a Vault will upgrade it
        safely, or you can open an existing Vault folder.
      </p>
      <p class="path-box">{status.legacyDbPath}</p>
      {#if error}
        <p class="banner-error">{error}</p>
      {/if}
      <div class="gate-actions">
        <button
          class="btn primary"
          type="button"
          onclick={() => openExistingVault("Choose an existing Vault folder")}
          disabled={busy}
        >
          Open existing Vault…
        </button>
        <button
          class="btn"
          type="button"
          onclick={createNewVault}
          disabled={busy}
        >
          Create new Vault…
        </button>
      </div>
    {/if}
  </section>
</div>

<style>
  .gate-shell {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 2rem;
  }

  .gate-card {
    width: min(540px, 100%);
    padding: 2rem;
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .brand-line {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-weight: 700;
    font-size: 0.92rem;
    color: var(--muted);
  }

  .mark {
    color: var(--accent);
  }

  h1 {
    margin: 0;
    font-size: 1.55rem;
  }

  .copy {
    margin: 0;
    line-height: 1.55;
  }

  .path-box {
    margin: 0;
    padding: 0.65rem 0.85rem;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: var(--surface-2);
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8rem;
    word-break: break-all;
  }

  .gate-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.6rem;
    margin-top: 0.4rem;
  }
</style>
