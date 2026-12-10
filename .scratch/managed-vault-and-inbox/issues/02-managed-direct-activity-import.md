# 02: Managed direct photo import into activities

**What to build:** Upgrade adding photos to an open activity — via drag-and-drop (including folders dropped onto the activity) or the **"Add photos…"** file picker — so every imported photo is copied and byte-verified off the UI thread into ID-scoped **Vault** storage (`assets/<id>/<filename>`) with transactional rollback on failure. Filter intake to supported image formats (ignoring OS noise, partial downloads, and symlinks, with a brief note if non-images were skipped), skip exact BLAKE3 duplicates already in the **Vault** with clear toast counts, and offer an opt-in **"Move originals to Trash"** button in the post-import toast guarded by a Rust-side allowlist of verified external copies.

**Blocked by:** 01 (Vault lifecycle, schema foundation, setup & recovery screens, and Backups Vault controls)

**Status:** resolved

- [x] Dropping files or folders onto an open activity, or selecting files via **"Add photos…"**, copies and byte-verifies supported images (`jpg`, `jpeg`, `png`, `heic`, `heif`, `webp`, `bmp`, `gif`) into ID-scoped paths inside the **Vault** and records vault-relative paths and BLAKE3 hashes in SQLite.
- [x] Dropped folders are traversed recursively without following symlinks; dotfiles (`.DS_Store`), office/editor temp files (`~$*`), and browser partial downloads (`.crdownload`, `.download`, `.part`, `.tmp`) are silently ignored, and skipped non-image files (e.g., `.mov`, `.pdf`) are reported in the import summary.
- [x] Incoming files whose BLAKE3 content hash already matches a managed photo in the **Vault** (or an earlier file in the same batch) are skipped without creating duplicate copies, and the toast reports added vs. duplicate counts (e.g., *"Added 12 photos · 5 already in Vault"*).
- [x] Heavy file copying, hashing, and folder traversal execute off the UI thread (`spawn_blocking`), and any copy/verification/database error rolls back files created during the batch.
- [x] External originals are never deleted automatically; the post-import toast offers an opt-in **"Move originals to Trash"** action that calls a backend command verifying every path is in the Rust-side `verified_import_originals` allowlist and outside the **Vault** root, routing deletions through `TrashAdapter`.
- [x] Rust `cargo test` (with a recording `FakeTrashAdapter` and temp directories) covers recursive folder intake, symlink/noise/non-image filtering, copy-and-verify rollback, BLAKE3 duplicate skipping, and allowlist enforcement (rejecting unverified paths and paths inside the **Vault**); Vitest tests cover the activity import toast counts and **"Move originals to Trash"** flow; `cargo test`, `npm run check`, and `npm test` pass.
