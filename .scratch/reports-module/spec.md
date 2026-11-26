# Spec — One module for the report rules

Status: ready-for-human
Date: 2026-11-26
Context: architecture review, candidate 1 ("Give the report rules one module"), decisions settled in a grilling session.

## Problem Statement

The rules that decide whether a student's semester Report is legal are spread across three places that do not know about each other: the data layer, the command layer, and the report row in the interface. Two different queries answer "which activities are in this report", the completion rule and the warning rule are written separately from the rule that refuses a bad Report selection, and the cleanup that runs when a chosen photo leaves its activity exists twice, once for deleting a photo and once for deleting an activity.

The teacher does not see this directly, but it produces real consequences. A change to one rule has to be repeated in several places and can leave the screen disagreeing with the export. The half of the logic that reaches the screen sits in a module with no tests at all, because it needs a running app to call. And the same "who is affected" query is written three times, each with slightly different columns.

## Solution

Concentrate the whole Report domain behind one module with a small interface: the state of one student's Report, the state of every active student in a semester, selecting and unselecting a photo, the Done tick, the dismissible notices, the cascade that runs when photos leave a Report, and the guard that refuses an activity edit which would break someone's Report.

The command layer becomes a thin adapter over that module: it keeps every command name, parameter and response byte-identical. The data layer keeps students, activities, roster, photos and settings, and stops owning Report rules. The interface gains a typed refusal inside Rust, while the text that crosses to the screen stays exactly as it is today.

No rule changes. No schema change. No visible change.

## User Stories

1. As a maintainer, I want every Report rule in one module, so that changing a rule is one edit instead of three.
2. As a maintainer, I want one query that answers "which activities are in this Report", so that the overview and the selection guard cannot disagree about the same Report.
3. As a maintainer, I want the refusal of a bad Report selection to be a typed value inside Rust, so that completion, warnings and selection all speak one vocabulary.
4. As a maintainer, I want the refusal text that reaches the screen to stay unchanged, so that the Svelte side needs no edits and the teacher sees the same wording.
5. As a maintainer, I want the seven existing refusal messages reproduced verbatim, including their punctuation and quotation marks, so that a refactor is not quietly a copy change.
6. As a maintainer, I want the "more than three photos" signal to keep its existing wire value, so that the report row keeps working without a special case in the command layer.
7. As a maintainer, I want one function that returns a semester's worth of Report states, so that the overview and the export share one derivation and one query shape.
8. As a maintainer, I want the overview statistics — completed, one-photo warning, Done count and per-category counts — derived by folding those states, so that the header cannot drift from the rows beneath it.
9. As a maintainer, I want one cascade for "a chosen photo left its activity", so that deleting a photo and deleting an activity cannot word the notice differently.
10. As a maintainer, I want that cascade to clear Done for exactly the affected students and to write exactly one notice, so that the existing promise ("Done clears whenever a selection changes") holds on both paths.
11. As a maintainer, I want the activity-edit guard to live with the rest of the Report rules, so that the rule refusing a duplicate category has one home.
12. As a maintainer, I want the guard to keep running after the activity write and before the commit, so that a refused edit still rolls back exactly as it does today.
13. As a maintainer, I want the command layer to shrink by its Report derivation helpers, so that a reader can tell what is a rule and what is a wire adapter.
14. As a maintainer, I want the data layer to shrink by its Report functions, so that it reads as roster, photos and settings again.
15. As a test author, I want to call the Report module directly with an in-memory database, so that the rules that reach the screen are finally on the test surface.
16. As a test author, I want the existing Report test scenarios to survive the move, so that the refactor is proven by tests that already describe the behaviour.
17. As a test author, I want new tests for the semester states and the removal cascade, so that the two behaviours that were previously untestable are covered.
18. As a reviewer, I want the frontend untouched and the JSON payload identical, so that I can reason about the risk of this change in one place.
19. As a reviewer, I want no schema change, no migration and no new setting, so that an installed build keeps its database unchanged.
20. As the teacher, I want the Reports screen to look and behave exactly the same after this change, so that a cleanup inside the code is invisible to me.
21. As the teacher, I want an activity edit that would leave someone with two English activities to still be refused and still name the student, so that my Reports cannot become invalid by accident.
22. As the teacher, I want the dismissible notice about disappeared Report photos to still name the affected students, so that I know whose Report to look at.

## Implementation Decisions

### Module shape

A new **reports module** owns the Report domain and takes a database connection from its caller; it does not open one. Its interface is:

- `state(student, semester) → ReportState`
- `semester_states(semester) → [ReportState]` — every active student, ordered by name, case-insensitive, matching today's ordering
- `select(student, photo, allowOverLimit) → Result<(), ReportRefusal>`
- `unselect(student, photo) → Result<()>`
- `set_done(student, semester, done) → Result<()>`
- `notices() → [String]`, `dismiss_notices() → Result<()>`
- `forget_photos(photo_ids) → Result<()>` — clears Done for the affected students and writes exactly one notice
- `guard_activity_change(activity_id, semester) → Result<(), String>` — the activity-edit guard

Both state entry points share one row loader. `semester_states` is the reason the per-student `Done` query and the per-student activity query disappear from the overview and the export.

### ReportState

`ReportState` carries the student id, name, picture path, the Done flag, and the Report activities with their category id and photo count. It offers three derived readings:

- `completed()` — exactly two Report activities, from two different categories
- `warnings()` — one photo in an activity, or more than three
- `issues()` — the guard's readings: more than two activities, an activity without a category, two activities in the same category

`issues()` and `completed()` are deliberately kept apart: they answer different questions for different callers, and today they use different joins.

### The uncategorised trap

The overview's current query drops activities that have no category, while the guard's query sees them. `ReportState` must keep them, or the category-change guard goes blind. The projection to the wire model filters them out, so the payload keeps today's shape.

### Refusals

A `ReportRefusal` type inside Rust with seven variants: student gone, photo gone, activity has no semester, activity has no report category, too many activities (naming the two to remove), category clash (naming the category and the other activity), and over limit. Its `Display` reproduces these messages exactly:

- `That student no longer exists.`
- `That photo is no longer in the pile.`
- `That activity has no semester yet.`
- `That activity has no report category.`
- `Reports take two activities. Remove “A” or “B” first.`
- `You already have CATEGORY, “ACTIVITY”. Reports need two different categories.`
- `MORE_THAN_THREE`

The command layer maps the refusal with `to_string()`, so the over-limit variant needs no special case and the frontend keeps its existing comparison.

### Wire compatibility

The response models — report activity, report student, report overview, report stats, report photo, report activity photos, report export student, report export summary — do not change. Their module does not move. The overview is built by folding states into the existing shape; the exported-student ordering (imperfect students first, then by name) is unchanged.

### Removal cascade

`forget_photos` takes photo ids. It finds the students whose Report selections point at those photos, clears their Done tick for the relevant semester, deduplicates names in first-seen order, and writes one notice using the existing wording for one student and for several. Deleting an activity passes every photo id it is about to remove; deleting a photo passes that one id. The two copies of this code are deleted.

### Guard

`guard_activity_change` runs inside the existing transaction, after the activity write and before the commit, and refuses with today's message shape: the student's name, what they would end up with, and "Fix their report first." The data layer keeps the write and the transaction; it delegates only the rule.

### Boundaries

- The data layer keeps students, activities, roster, photo counts, photo tags and settings. It loses its Report functions.
- The command layer keeps every command and the connection lock. It loses the Report derivation helpers.
- The report row view is untouched.

### No documentation change

The domain glossary already defines Report selection, Report activity, Report export and Done; no new term is introduced. No ADR is invalidated, and ADR 0004 (face tagging suggestions) is untouched.

## Testing Decisions

### Seams

One new seam: the reports module's interface, taking a database connection. It is the highest seam available, because everything above it is a wire adapter with no logic.

The existing seam at the command layer is **not** used for testing; that is the whole problem today — those commands need a running app. The frontend gains no seam because it does not change.

### Good tests

Tests assert observable outcomes through the module's interface: what the report state says, what a selection attempt returns, what rows and notices exist afterwards. They do not reach into private helpers, and they must survive an internal refactor of the module. Existing tests in the data layer are the prior art: a small in-memory database, a handful of fixture helpers, then a behaviour-shaped assertion.

### What is tested

- The seven existing Report scenarios keep their behaviour and move to the new seam: two activities from different categories; a second activity in the same category refused; a fourth photo needing confirmation; an uncategorised activity unable to join; a selection change clearing Done; deleting a photo taking its selection with it; a category change refused when it would duplicate.
- New: `semester_states` derives completion, warnings, per-category counts and Done exactly as the overview did, with the same student ordering.
- New: `forget_photos` clears Done for the affected students and writes one notice — one student and several students — with the existing wording.
- New: the guard refuses an edit that would leave a student uncategorised or with two activities in one category, and names that student.
- New: each refusal variant renders its exact message.

### What is not tested

The command layer keeps no new tests. Its body is a lock, a call and a map; the rules it used to hold are now covered below it. The frontend keeps no tests, as before.

## Out of Scope

- Any change to a Report rule, message, limit, ordering or warning threshold.
- Any change to the screen, its components, its state or its error handling.
- Schema changes, migrations, new settings, new commands, new response fields.
- The other five architecture-review candidates: the removal cascade is included only because it is the same seam, not the coverage module, the command-layer split, the activity-screen module, or the name sanitiser.
- Coverage derivation, photo tagging, face matching, backups and export naming.
- Performance work. The query-count drop in the overview is a side effect of the module owning its SQL, not a goal.
- Re-litigating ADR 0004 or any of its deferred items.

## Further Notes

- **Acceptance bar:** the JSON payload is byte-identical, the report row still receives `MORE_THAN_THREE` for the fourth photo, and `cargo test` passes. A minute on the Reports screen checks the header, one expanded row and the dismissible notice.
- **Payback:** the teacher's standing rule is that the installed build matches the repository, so a release install follows the change.
- **Risk concentration:** the riskiest edits are the refusal text (verbatim reproduction), the uncategorised filter (behaviour preservation) and the cascade (one notice, not one per photo). Each has a named test above.
