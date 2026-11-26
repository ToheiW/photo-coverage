# Spec — Split the command layer at its domain seams

Status: ready-for-human
Date: 2026-11-26
Context: architecture review, candidate 4 ("Split the command layer at its domain seams"), decisions settled in a grilling session.

## Problem Statement

`commands.rs` is the largest file in the backend: 1,495 lines and 54 Tauri commands. It is not one thing. It is eight domains sharing a file, separated only by banner comments: students, activities, photos, faces, semesters and categories, reports, backups, settings. Reading a command tells you nothing about which seam it belongs to, and the shared kit at the top — the database state, the lock, the error helpers, six row mappers — is used by all of them.

The mixing is not only visual. Two commands hold real domain workflows rather than adapting them. `add_enrolment_photo` runs consent check, inference, face insert, reference bookkeeping, duplicate cleanup and an analysis reset; `set_face_consent` runs the consent write and the "reset analysis or forget biometrics" cascade. Both belong to the face domain and neither can be tested where it lives, because a command needs a running app.

The teacher does not see this. But a change to a face rule has to be found by scrolling past photo exports, and the riskiest logic in the file — what happens when an enrolment photo is a near-duplicate — has no test.

## Solution

Split the command layer along the eight seams the domain already has. Each domain gets a module under `commands/` owning its `#[tauri::command]` functions and the reads that shape its own screen payload. `commands/mod.rs` keeps only the kit every module uses: the database state, the lock, the error type and the string cleaner. `lib.rs` names each module explicitly, so its registration list becomes a map of the backend's seams.

Then close the one real layering breach: the profile read, the consent cascade and the enrolment workflow move into the face domain. The commands become one-liners; the cascade and the enrolment store become testable on an in-memory database.

No command is renamed, no parameter or response changes, no SQL is rewritten, no rule is touched. The screen cannot tell the difference.

## User Stories

1. As a maintainer, I want one file per domain, so that the file I open matches the question I am asking.
2. As a maintainer, I want command names to keep their current strings, so that the Svelte side needs no edits and the wire protocol is unchanged.
3. As a maintainer, I want the shared kit in one module, so that `Db`, the lock and the error helpers are not copied eight times.
4. As a maintainer, I want each command module to own the read that shapes its screen, so that a payload change is one file.
5. As a maintainer, I want rules and writes to stay below the command layer, so that the modules read as adapters plus queries.
6. As a maintainer, I want `lib.rs` to list `commands::photos::add_photos` rather than a flat namespace, so that the seams are visible where they are wired.
7. As a maintainer, I want the activity summary mapper to live with activities, the pile mapper with photos, the semester loader with semesters, the profile with faces, so that a reader finds the mapper beside its caller.
8. As a maintainer, I want the face profile read in the face domain, so that `get_student_detail` stops owning face SQL.
9. As a maintainer, I want the consent cascade in the face domain, so that "enable resets analysis / disable forgets biometrics" has one home and one test.
10. As a maintainer, I want the enrolment workflow in the face domain, so that no command performs a six-step domain operation.
11. As a maintainer, I want enrolment split into inference and a database half, so that the duplicate and reset decisions are testable without the model files.
12. As a maintainer, I want the duplicate rule to keep its behaviour exactly: a near-duplicate reference adds nothing and leaves no dead `faces` row.
13. As a maintainer, I want analysis to reset only for a genuinely new reference, so that opening an activity still suggests matches from a new enrolment.
14. As a maintainer, I want inference to stay off the shared database lock, so that enrolling one photo does not stall the UI thread behind a model run.
15. As a maintainer, I want `set_face_consent` to take a connection, so that it joins the same testable seam as `reports` and `coverage`.
16. As a reviewer, I want the diff to be dominated by moved code, so that the risk is proportional to the payoff.
17. As a reviewer, I want the two behavioural moves isolated in a second slice, so that a bad move and a bad extraction cannot be confused.
18. As a reviewer, I want no schema change, no migration, no new command and no new setting, so that an installed build keeps its database unchanged.
19. As a reviewer, I want `export_reports` to move unmodified, so that this candidate does not re-open a boundary the reports module already settled.
20. As the teacher, I want every screen to look and behave exactly the same, so that the cleanup is invisible.
21. As the teacher, I want enrolment of a new photo to keep working and to keep prompting a fresh analysis pass, so that a newly added child becomes visible in older activities.
22. As the teacher, I want turning face matching off to keep every tag and count I typed, so that privacy cleanup never changes my coverage numbers.

## Implementation Decisions

### Module map

Under `src-tauri/src/commands/`:

| module | commands |
|---|---|
| `students.rs` | `list_students`, `create_student`, `update_student`, `get_student_detail` |
| `activities.rs` | `list_activities`, `get_activity`, `create_activity`, `update_activity`, `delete_activity`, `set_roster`, `set_photo_count` |
| `photos.rs` | `add_photos`, `remove_photo`, `set_photo_tags`, `apply_tag_counts`, `export_photos`, `export_coverage_csv`, `copy_photo_to_clipboard` |
| `faces.rs` | `get_face_activity`, `start_face_analysis`, `pause_face_analysis`, `cancel_face_analysis`, `retry_unreadable_faces`, `accept_face`, `reject_face`, `dismiss_face`, `undo_face_tags`, `get_face_profile`, `set_face_consent`, `add_enrolment_photo`, `remove_face_reference`, `forget_face_data` |
| `semesters.rs` | `list_semesters`, `create_semester`, `update_semester`, `delete_semester`, `get_selected_semester`, `set_selected_semester`, `get_orphan_activity_count`, `assign_orphan_activities`, `list_categories` |
| `reports.rs` | `get_report_overview`, `list_report_photos`, `select_report_photo`, `unselect_report_photo`, `set_report_done`, `list_report_notices`, `dismiss_report_notices`, `export_reports` |
| `backups.rs` | `list_backups`, `backup_now`, `restore_backup` |
| `settings.rs` | `get_last_activity_id`, `set_last_activity_id` |

`commands.rs` becomes `commands/mod.rs`. It holds `Db`, `lock`, `CmdResult`, `sql_err` and `clean`, declares the eight modules, and contains no command.

### Shared mappers

Mappers follow their data, not their current position:

- `summary_sql`, `summary_from_row`, `activity_summary` → `activities.rs`
- `photo_from_row`, `list_photos` → `photos.rs`; `list_photos` is `pub(crate)` because students and activities also call it
- `SEMESTER_SQL`, `semester_from_row`, `semester_by_id` → `semesters.rs`; `semester_by_id` is `pub(crate)` because reports also calls it
- `backup_dir`, `backup_info`, `backup_info_at` → `backups.rs`
- `face_profile` → `faces::profile` (see below)

Cross-module calls stay at this level: read helpers only, no cycles. The existing cascades remain as composition inside the command that owns the action — `delete_activity` still calls `reports::forget_photos` before deleting, `get_activity` still composes the activity summary, the photo pile and the face activity.

### Face flows

Three functions move into the face domain:

- `profile(conn, student) → FaceProfile` — moved verbatim from the command layer; `get_student_detail` calls it.
- `set_consent(conn, student, enabled) → FaceProfile` — reads the current flag (refusing with the existing message when the student is gone), writes it, resets all analysis only on a false→true transition, forgets the child's biometrics only on a true→false transition, and returns the profile. The command keeps the lock and nothing else.
- `enrol(app, student, path) → FaceProfile` — the whole workflow: consent check, file check, inference, face selection, box normalisation, then `store`.

`enrol` opens its own connection from `FaceRuntime.db_path` with a busy timeout, following the pattern the job commands (`start_job`, `pause_job`, `cancel_job`, `retry_unreadable`) already use. Inference therefore still runs without the shared mutex, and `add_enrolment_photo` no longer needs `State`.

`store(conn, student, box, score, embedding, source_path)` is the database half: one transaction inserting the face and its reference, then the existing "was this reference genuinely new" check — reset all analysis if so, otherwise delete the just-inserted row because the gallery already knew that face. It is private and covered by tests in the same module.

Preserved verbatim: all five refusal strings, the single transaction, the near-duplicate no-op, the dead-row deletion, and the reset-only-when-new rule.

### Wire compatibility

All 54 command names, parameter names, argument shapes and response models are unchanged. The frontend is untouched. Nothing new is added to `models.rs`.

### Deliberate non-moves

- `export_reports` moves as-is. Its scope filter, numbering and summary shaping stay in the command module; candidate 1 drew that boundary and this candidate does not re-open it.
- The inline student and semester SQL stays in its command module, per the rule that a command module owns its own screen reads.
- `Db` stays in `commands/mod.rs`, so `lib.rs`'s state references do not move.

## Testing Decisions

### Seams

The new seam is the face domain's `&Connection` interface, which the existing `faces` tests already use. Command modules stay untested, as before, because they require a running app.

### Good tests

Behaviour-shaped, on the existing in-memory harness in `faces/mod.rs`: seed a semester, an activity, two consented children, a roster and a photo, then assert observable outcomes. No test inspects private structure.

### What is tested

- **Consent cascade.** Enabling from off sets the flag and clears analysis marks and job cursors; enabling when already on does not reset again; disabling removes the gallery, the embeddings and the face links while every tag and photo count survives; a missing student refuses with the existing message.
- **Enrolment store.** A genuinely new reference adds the face and its reference and resets analysis; a near-duplicate embedding adds no reference, leaves no orphan `faces` row, and leaves analysis untouched.

### What is not tested

Enrolment inference (the ONNX models are untracked and ignored by design), the command modules, and the frontend. Enrolment is verified by hand: enrol one photo, confirm the profile grows by one and an activity's analysis marks are cleared.

### Acceptance bar

`cargo test` passes with the 43 existing tests plus the 2 new ones. One manual pass covers: the student list and detail page, opening an activity, adding and tagging a photo, editing a count, the face tray, enrolling a photo, the reports overview with a selection, the coverage export, and the backups list.

## Implementation Slices

**Slice 1 — the seam cut.** Create the eight modules, move every command and mapper verbatim, add `commands/mod.rs`, delete `commands.rs`, rewrite the 54 paths in `lib.rs`. Then `cargo test`, `./install.sh`, and a screen pass. Pure movement: any failure is a bad move.

**Slice 2 — the face flows.** Add `faces::profile`, `faces::set_consent`, `faces::enrol` and `store`; thin the two commands; add the two tests. Then `cargo test`, `./install.sh`, and a manual enrolment. This is the only slice with new code.

## Out of Scope

- Splitting `db.rs`; its size is a different candidate's problem.
- Moving `export_reports`' shaping into the reports domain.
- Renaming commands, changing parameters, response fields or error strings.
- Any change to face thresholds, matching rules, coverage rules, report rules or backup behaviour.
- Any schema, migration or setting change.
- Frontend edits.
- Moving `Db` into a new state module.
- Formatting sweeps or dependency changes.

## Further Notes

- **Second connection consequence.** Enrolment writes now happen on a worker connection rather than the shared one, so a write can overlap with another command instead of queuing behind the app mutex. SQLite serialises the writes and the busy timeout matches the job commands; this is the same posture `start_job` already takes. Called out because it is the only concurrency change in the candidate.
- **Risk concentration.** The `lib.rs` path rewrite fails loudly at compile time; the two risks that do not are the consent cascade's transition guards and the enrolment duplicate path, and both get a named test.
- **No documentation change.** The glossary already defines Face profile, Face reference, Enrolment photo, Face consent and Face analysis; no new term is introduced. ADR 0004 is untouched.
- **Payback.** The teacher's standing rule is that the installed build matches the repository, so each slice ends with `./install.sh`.
