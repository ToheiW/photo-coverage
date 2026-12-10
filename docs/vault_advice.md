# Structuring a Managed Vault & Inbox in a Tauri + TypeScript Desktop App

Architectural lessons learned from building **Lesson Asset & Prep Vault**, adapted for migrating a Tauri + TypeScript photo manager from external file-path references to a self-contained managed **Vault** folder with a filesystem-backed **Inbox**.

---

## 1. Managed Folder Layout & Ownership Boundaries

### Use a single self-contained Vault folder
Store `vault.db` (SQLite in WAL mode with `PRAGMA foreign_keys = ON`), managed media files, and the staging `inbox/` together inside one user-chosen folder rather than splitting SQLite into `~/Library/Application Support/`:

```text
<vault_root>/
├── vault.db                         # SQLite database (WAL mode, foreign_keys = ON)
├── inbox/                           # Filesystem-backed staging area (no DB rows yet)
│   └── <dropped files / subfolders>
└── assets/
    └── <asset_uuid>/
        └── <original_filename>      # Managed files, never moved when reorganized
```

**Why:**
- Eliminates broken links when users reorganize external folders in Finder/Explorer.
- Makes backups, cloud sync (iCloud Drive, Dropbox, Syncthing), and moving to a new machine a single folder operation.
- Keeps every photo directly inspectable outside the app.

### Never encode albums, tags, or collections in the managed directory tree
Store managed files under ID-scoped paths (`assets/<asset_id>/<original_filename>`) and keep all albums, tags, groups, and metadata in SQLite.

**Why:**
- Earlier versions of this app stored files under `assets/<lesson_id>/<filename>`, which broke under many-to-many links and parent deletions and required a disk migration.
- With ID-scoped paths, adding a photo to multiple albums, moving it between collections, renaming metadata, or deleting an album *never* moves files on disk or breaks paths, while preserving the original filename without collision.

### Keep derived caches outside the Vault
Store generated thumbnails, previews, and derived renditions in the OS app cache directory—never inside the Vault folder—keyed by `(file_path, mtime, size_bytes, size_bucket)`.

**Why:**
- Prevents gigabytes of regenerable thumbnails from bloating backups or cloud sync.
- Keeps the Vault folder clean when inspected in Finder/Explorer.
- Automatically invalidates cached thumbnails when an external editor modifies a file.

### Tolerate external tampering gracefully
Even in a managed folder, users can delete or edit files directly in Finder. On hydration/read, check file metadata to flag `isMissing` and sync updated `sizeBytes` rather than crashing or failing queries.

---

## 2. Model the Inbox as Filesystem-Backed Until Explicit Triage

### Do not auto-insert SQLite rows for Inbox files
Scan `vault/inbox/` directly from disk and create **no** `vault.db` record until the user explicitly triages/files an item. Upon filing (assigning albums/tags/groups or explicitly moving to Unassigned), relocate the file into `assets/<asset_id>/<filename>` and insert its row in SQLite.

**Why:**
- Avoids brittle two-way filesystem synchronization.
- Prevents ghost "missing file" rows when users freely rename, rearrange, or delete files inside `vault/inbox/` from Finder.
- Keeps unorganized staging files completely isolated from main library queries and counts.

### Inbox filesystem edge cases to handle upfront
1. **Filter OS noise and partial writes:** Ignore dotfiles (`.DS_Store`), office/editor temp files (`~$*`), and browser partial downloads (`.crdownload`, `.download`, `.part`, `.tmp`).
2. **Reject symlinks and path traversal:** Never follow symlinks during recursive scans (prevents cycles and Vault escapes). For every relative Inbox path sent from the frontend, reject leading/trailing slashes, backslashes, `..`, and null bytes, then `canonicalize` and verify `starts_with(&canonical_inbox)`.
3. **Preserve subfolder context on intake, then prune empty folders on triage:** When a user drops a folder (e.g., an SD card batch or event shoot) into the Inbox, preserve its subfolder structure and expose `subfolder` in the UI as grouping context for batch triage. After moving a file out during triage, prune empty ancestor directories up to (but never including) `vault/inbox/`.
4. **Debounce the filesystem watcher and guard Vault switches:**
   - Watch `vault/inbox/` recursively via `notify`, ignoring `EventKind::Access`.
   - Debounce bursts (~250 ms) so dropping 100 photos collapses into one UI refresh event.
   - Guard watcher callbacks with an `AtomicU64` generation token that increments on `watch_dir` / `stop`, so retargeting to another Vault never leaks stale events from the old folder.

---

## 3. Safe File I/O, Rollback, & Trash Discipline

### Validate upfront, copy-and-verify, roll back on failure
- Validate all source paths and referenced database IDs *before* writing anything to disk.
- When copying into the Vault or Inbox, verify the destination file exists and its byte length matches the source file.
- When moving files from `inbox/` to `assets/`, use `fs::rename` with a `fs::copy` + `fs::remove_file` fallback for cross-volume moves.
- Wrap DB inserts in a single SQLite transaction; if anything fails, roll back every file created or relocated during the operation.

### Default to Copy + server-verified Trash for originals
- Never silently delete original external files on import. Default to copying into the Vault/Inbox and offer an opt-in post-import "Move originals to Trash" toast (or explicit modifier-key Move mode).
- Track verified copied external paths in a Rust-side `verified_import_originals: HashSet<PathBuf>` allowlist. Reject any `trash_original_files` request targeting a path inside the Vault root or absent from that allowlist—never expose an arbitrary-path delete command to the webview.
- Route user-initiated deletions through OS Trash (`trash` crate behind a `TrashAdapter` trait) instead of `fs::remove_file`.

---

## 4. Tauri v2-Specific Wiring

### Dynamic `assetProtocol` scoping
Keep `assetProtocol.scope` empty (`[]`) in `tauri.conf.json` and dynamically scope the active Vault on open/create:

```rust
app.asset_protocol_scope().allow_directory(vault_root, true)?;
```

This allows `convertFileSrc` in the webview to render local photos from whichever Vault folder the user opens without granting broad filesystem access.

### Offload Vault I/O with `spawn_blocking`
Execute SQLite queries, directory scans, and file copies inside `tauri::async_runtime::spawn_blocking` so large imports never stall Tauri's async runtime or freeze the UI.

### Buffer cold-launch OS / Dock file drops
If your app accepts files/folders dropped onto the Dock icon or opened via "Open With", OS open-URL events can fire before the frontend mounts its event listener. Buffer dropped paths in Rust managed state until the frontend calls a `take_pending_dock_drops` command on startup, then switch to emitting live events for warm drops.

---

## 5. IPC, State Sync, & Testing Architecture

### Keep the Rust Vault engine Tauri-agnostic
Separate the backend into:
- `vault/`: Pure Rust SQLite + filesystem domain engine (`TrashAdapter` injected as a trait).
- `session/`: Thin runtime-agnostic command dispatcher and Vault lifecycle manager.
- `tauri_cmd/`: Tauri-only concerns (IPC handlers, `assetProtocol` scoping, `notify` watcher lifecycle, OS dialogs, Finder reveal, native Quick Look / thumbnailers).

**Benefits:**
- **Type-safe narrow IPC (`tauri-specta`):** Expose a single typed gateway command (`vault_execute`) over 3 channels (`session`, `query`, `mutate`) with generated TypeScript bindings and a `cargo test` drift check—no hand-maintained DTO mappers.
- **Real Rust-backed frontend tests:** Run frontend tests (Vitest) against a real Rust stdio test bridge backed by `VaultSession`, SQLite, `TempDir`, and `FakeTrashAdapter` rather than TypeScript in-memory fakes (which inevitably drift and produce false-green tests). Mock only OS/rendering side-effect seams (`DesktopShellAdapter`, native dialogs, drag-drop, Trash).
- **Headless reuse:** A CLI tool, background indexer, or MCP server can link directly to `vault/` and enforce the exact same invariants.

### Reconcile UI state via coarse snapshots instead of cache patching
Instead of hand-patching frontend caches across dozens of mutation handlers (which causes stale sidebar counts, missed inspector invalidations, and deleted-filter bugs), reconcile state through a single coarse `GetVaultSnapshot` query under one SQLite lock:
- Self-heal stale filters server-side (e.g., if a selected album/tag was deleted, fall back cleanly).
- Guard async responses on the frontend with `vaultGeneration` + `syncSeq` counters so stale/out-of-order responses are silently discarded.
- Key the root app shell component on `activeVault.path` so switching Vaults forces a clean remount of all local UI state and clears caches.

---

## 6. Photo-Manager-Specific Considerations

1. **Large-library scale (10k–100k+ photos / RAW files):**
   - Keep the coarse snapshot pattern for sidebar counts, albums, tags, active filters, and Inbox summary, but **paginate or virtualize** the main photo grid query instead of returning every photo row in one payload.
   - Consider storing a fast content hash (e.g., BLAKE3) on import/triage to detect and warn about duplicate imports from SD cards without scanning filenames.
2. **Migrating existing path-referenced catalogs:**
   - Implement migration as an idempotent, resumable copy-and-verify pipeline: copy external file to `assets/<id>/<filename>` → verify byte size → update the SQLite record's `relative_path`.
   - Leave original files untouched during migration and only offer optional Trash cleanup after the user confirms the migrated Vault.
   - Surface missing external files during migration as an explicit report rather than aborting the entire batch.

---

## Reference Docs in This Repo

- `docs/architecture.md` — End-to-end architecture and module map
- `docs/adr/0002-self-contained-managed-vault.md` — Self-contained Vault decision
- `docs/adr/0003-standalone-reusable-assets-storage.md` — Asset-scoped file storage (`assets/<id>/<filename>`)
- `docs/adr/0004-specta-ipc-contract-and-rust-backed-tests.md` — `tauri-specta` IPC + Rust stdio test bridge
- `docs/adr/0005-vault-snapshot-sync.md` — Coarse Rust snapshot reconciliation
- `docs/adr/0007-native-quicklook-office-previews.md` — Out-of-Vault OS thumbnail caching
- `docs/adr/0008-filesystem-backed-vault-inbox.md` — Filesystem-backed Inbox until triage promotion
- `src-tauri/src/vault/inbox/` — Scanning, intake, collision handling, and transactional triage
- `src-tauri/src/tauri_cmd/inbox_watcher.rs` — Debounced recursive watcher with generation guards
- `src-tauri/src/tauri_cmd/dock_drop.rs` — Cold-launch vs. warm Dock drop buffering
