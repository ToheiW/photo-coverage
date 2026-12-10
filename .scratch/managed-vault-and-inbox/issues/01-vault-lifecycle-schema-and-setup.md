# 01: Vault lifecycle, schema foundation, setup & recovery screens, and Backups Vault controls

**What to build:** Establish the single self-contained **Vault** folder (`vault.db`, `inbox/`, and `assets/`) as the home for the **Live database** and managed photos while keeping disposable derived caches (HEIC previews and face crops) and the Vault pointer config in OS app data. On first launch with no **Vault** configured (and no legacy database), prompt the teacher to create a new **Vault** or open an existing one; if a configured **Vault** folder is missing or unmounted on launch, show a **"Vault not found"** recovery screen instead of silently creating a blank database. Add a **Vault** section to the **Backups** page to view the path, reveal the **Vault** in Finder, or switch/relocate to another **Vault** folder cleanly, while keeping daily and manual **Backups** database-only in `~/Documents/Photo Coverage Backups` (**ADR 0001**) and ensuring **Restore** never deletes managed files on disk.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A Tauri-agnostic `vault` backend engine manages **Vault** discovery, pointer config in OS app data (`com.scottjenkins.checklist`), folder initialisation (`vault.db`, `inbox/`, `assets/`), and an injected single-method `TrashAdapter` trait backed by OS Trash in production.
- [x] Database schema migration makes `photos.activity_id` nullable (`ON DELETE SET NULL`), enforces unique vault-relative `path` on `photos`, and adds an indexed `content_hash` column while preserving all existing tables, foreign keys, and **Backup** biometric stripping.
- [x] Vault-relative paths resolve cleanly against the active **Vault** root across `preview://` (**ADR 0005**), photo/student/activity/face queries, **Face** analysis runtime, and exports (continuing to tolerate legacy absolute paths and flagging missing files as `exists = false` without crashing).
- [x] Launching with no configured **Vault** and no legacy database shows a setup screen to create a new **Vault** or open an existing **Vault** folder.
- [x] Launching when the configured **Vault** folder is missing or unreadable shows a **"Vault not found"** recovery screen with **Locate Vault…** and **Create new Vault…** actions rather than creating an empty database.
- [x] The **Backups** page includes a **Vault** section showing the active **Vault** path, **Reveal Vault in Finder**, and **Change / Locate Vault…**; switching or relocating stops any running **Analysis job** cleanly and reloads the UI against the new **Vault**.
- [x] Daily and manual **Backups** remain database-only in `~/Documents/Photo Coverage Backups`, and **Restore** replaces `vault.db` in place without deleting any managed files in `assets/` or `inbox/`.
- [x] Rust `cargo test` covers Vault init/open/missing detection, schema migration, vault-relative path resolution, missing-file hydration, and **Restore** preserving managed files; Vitest tests cover startup setup/recovery gates and **Backups** page **Vault** controls; `cargo test`, `npm run check`, and `npm test` pass.
