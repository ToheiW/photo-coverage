# 03: Managed student pictures, activity covers, and Enrolment faces

**What to build:** Make student pictures, activity cover pictures, and **Enrolment faces** self-contained inside the **Vault** so cleaning up external folders never breaks avatars, activity cards, or a child's **Reference gallery** (revising **ADR 0004** for enrolment photos per **ADR 0007**). Whenever a teacher sets or replaces a student avatar or activity cover, or adds an **Enrolment face**, copy and byte-verify the image into the **Vault** and store its vault-relative path; clean up superseded avatar/cover copies when replaced or cleared, and permanently delete managed **Enrolment face** files (not via OS Trash) when removing an enrolment reference or running **Forget face data**.

**Blocked by:** 02 (Managed direct photo import into activities)

**Status:** resolved

- [x] Creating or updating a student picture copies and byte-verifies the chosen image into the **Vault**, stores its vault-relative path, and cleans up the previous managed copy when the picture is replaced or cleared.
- [x] Creating or updating an activity cover picture copies and byte-verifies the chosen image into the **Vault**, stores its vault-relative path, and cleans up the previous managed copy when the cover is replaced or cleared (or when the activity is deleted).
- [x] Adding an **Enrolment face** copies and byte-verifies the source image into the **Vault** and stores its vault-relative path on the face row, leaving the external original file untouched.
- [x] Removing an individual **Enrolment face** reference or invoking **Forget face data** for a student permanently deletes the managed **Enrolment face** file(s) from the **Vault** rather than sending them to OS Trash, while keeping routine tags and **Coverage** untouched per **ADR 0004**.
- [x] Replacing or deleting an external original after setting an avatar, cover, or **Enrolment face** leaves the image rendering cleanly via `preview://`.
- [x] Rust `cargo test` covers managed copy-and-verify storage, superseded avatar/cover cleanup, and permanent deletion of managed **Enrolment face** files on reference removal and **Forget face data** (confirming `FakeTrashAdapter` is not invoked for biometric deletion); `cargo test`, `npm run check`, and `npm test` pass.
