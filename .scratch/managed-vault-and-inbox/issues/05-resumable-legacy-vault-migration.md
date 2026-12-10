# 05: Resumable legacy database and external photo migration

**What to build:** Give existing teachers a safe, guided upgrade from the legacy Application Support database (`checklist.db`) with external file paths into a self-contained **Vault**. When the app launches with no **Vault** configured and detects an existing legacy database, prompt the teacher to pick a **Vault** folder, take a safety snapshot, copy the database into `<vault>/vault.db` (leaving the old Application Support database untouched), and run a resumable, off-thread copy-and-verify migration across all four image types (activity photos, student pictures, activity covers, and **Enrolment faces**), computing BLAKE3 hashes, switching each row to a vault-relative path as it finishes, skipping already-missing external files without aborting, and presenting a clear summary report when finished.

**Blocked by:** 02 (Managed direct photo import into activities), 03 (Managed student pictures, activity covers, and Enrolment faces)

**Status:** resolved

- [x] Launching with no configured **Vault** when a legacy database exists in Application Support enters a guided migration screen where the teacher chooses a target **Vault** folder.
- [x] Migration takes a pre-migration safety copy, copies the legacy database into `<vault>/vault.db` (never deleting or modifying the legacy Application Support database), and records the chosen **Vault** pointer once initialised.
- [x] Off the UI thread (`spawn_blocking`), migration iterates all legacy external paths across activity photos, student pictures, activity cover pictures, and **Enrolment faces**, copying and byte-verifying each existing file into the **Vault**, computing BLAKE3 hashes for photos, and updating each database row to its vault-relative path immediately.
- [x] Original external files are left completely untouched throughout migration.
- [x] Already-missing external files are skipped without aborting the batch, remain flagged cleanly as missing, and are listed by name/path in a post-migration summary report alongside migrated counts.
- [x] If the app quits or is interrupted partway through migration, reopening resumes only the remaining legacy external paths without duplicating already-migrated files.
- [x] Rust `cargo test` covers full four-type migration, byte verification, BLAKE3 backfill, missing-file reporting without abort, idempotent resumption after partial progress, and verifying legacy DB + external originals remain intact; Vitest tests cover the migration setup screen, progress state, and completion summary report; `cargo test`, `npm run check`, and `npm test` pass.
