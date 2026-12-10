# 07: Unassigned pool tab

**What to build:** Add the sibling **Unassigned** tab beside **Inbox** on the **Inbox** screen (showing live counts on both `Inbox` and `Unassigned`) so the teacher can browse managed photos filed out of the **Inbox** without an activity, inspect them full-size in **PhotoLightbox**, and multi-select them to **Assign to activity…** (reusing the searchable activity picker and inline **"+ New activity…"**), **Export**, or **Move to Trash** — with no student tagging, **Analysis jobs**, or **Report selections** allowed until a photo is assigned to an activity.

**Blocked by:** 06 (Inbox batch triage into activities (with inline activity creation) and Unassigned)

**Status:** resolved

- [x] The **Inbox** route presents sibling **Inbox** and **Unassigned** tabs with live counts for both views, while the top navigation bar badge continues reflecting untriaged **Inbox** items only.
- [x] The **Unassigned** tab lists all managed photos with `activity_id IS NULL` in a multi-select thumbnail grid (click, Shift-click range, Cmd-click toggle, Select all/Clear) with **PhotoLightbox** preview and clean missing-file flagging if a file was tampered with externally.
- [x] Selecting one or more **Unassigned** photos shows a sticky action bar with **Assign to activity…** (reusing the searchable picker with **Semester** filter and inline **"+ New activity…"**), **Export** (copying selected managed photos to a chosen folder), and **Move to Trash** (sending managed files to OS Trash via `TrashAdapter` and deleting their DB rows).
- [x] Assigning **Unassigned** photos to an activity updates `photos.activity_id` in place without moving files on disk and triggers the destination activity's **Analysis job** to pick up new photos when opened (**ADR 0006**).
- [x] **Unassigned** photos cannot be tagged with students, analysed for faces, or added to **Report selections** until assigned to an activity.
- [x] Rust `cargo test` covers listing **Unassigned** photos, zero-move assignment to an activity, exporting **Unassigned** photos, trashing **Unassigned** photos via `FakeTrashAdapter`, and rejecting tagging/report selection on **Unassigned** photos; Vitest tests cover switching between `Inbox` and `Unassigned` tabs, multi-select, assigning (including inline new activity), export, and trashing; `cargo test`, `npm run check`, and `npm test` pass.
