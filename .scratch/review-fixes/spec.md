# Spec — Close the gaps the two-axis review found

Status: ready-for-agent
Date: 2026-11-26
Context: two-axis review of the four commits after `918c6c7` (command-layer split, reports and coverage modules, HEIC preview, activity store), with each finding put to the user one at a time. Decisions are settled; nothing is implemented yet.

## Problem Statement

The review found that the recent commits are individually sound but that the repository now contradicts itself in ways a maintainer pays for later.

Three kinds of drift. First, behaviour that a committed spec explicitly ruled out has landed anyway: the Reports screen grew a per-activity card that the reports spec described as "no visible change"; the analysis job stopped trusting its stored progress row although the command-split spec said "no rule is touched"; and the analysis kickoff gained a 900 ms delay that the activity-store spec described as "the same short pause". Some of that drift is wanted and some is accidental, and nothing in the repository distinguishes the two.

Second, facts with more than one owner. Analysis progress is derived from the photos table, yet two other places still compute and write it, a third reads fields nobody uses, and the front end re-derives the same rule. Reports computes "which activities does this report hold" in two queries, one for the overview and one for the selection guard. Export warnings travel in a parallel array matched by position. A photo carries its tagged children twice, once as ids and once as provenance. Consent lookup and its error message exist three times. A backup's info mapping exists twice. The student name is sanitised twice on one export path.

Third, a vocabulary and a protocol that no longer match the written decisions. Code names a report activity row `Pick` and the reference gallery `profile`, both words the glossary lists under _Avoid_. The activity screen names the photographed state "done" and "tick", colliding with the real Done sign-off. Every image is now served through the app's own `preview://` protocol, but the scoped asset protocol is still enabled with `$HOME/**` and `/Volumes/**` scopes that nothing uses. And both HEIC caches — one for display previews, one for inference decoding — write JPEGs to disk forever, while the product spec still says nothing is ever copied.

The teacher notices one of these: disk use grows silently as HEIC photos are browsed. Everything else is maintainer cost, but it is the kind that makes the next change harder to review, because the repository teaches the wrong rule and the wrong word at the same time.

## Solution

One remediation pass, worked in five slices, with the documentation landing first so the repository stops disagreeing with itself before the code moves.

- **Docs first.** Amend the product spec where the behaviour is now accepted (the chosen-activities card, the preview protocol, disposable decode caches, the kickoff delay, the refusal vocabulary). Add one glossary term for the card. Record the two hard-to-reverse decisions in two separate ADRs: one for serving images through the app's own protocol, one for deriving analysis progress instead of storing it.
- **One owner for analysis progress.** The photos table is the truth: a job's progress is a function of its cursor and the photos currently in the activity. The stored counters and every writer of them are deleted, the front end stops re-deciding, and the schema moves to a new version that drops the columns.
- **One lifecycle for the kickoff.** The pending analysis kickoff becomes owned state, cancelled when the screen goes away. A job already running keeps running, because resumable background analysis is the design.
- **One query, one shape, one name.** The two report queries become one loader. Export warnings travel on their student entry. A photo's tags are carried once. Names move to the glossary's words across Rust, the wire and the front end, including the command rename.
- **One cache policy.** A shared module owns the photo fingerprint, the cache location and an age-based sweep. Both caches use it, on a background thread at startup. The retired asset protocol is removed from configuration.

No teacher-visible behaviour changes except that disk use stops growing. The card the user asked for stays exactly as it looks. The 900 ms kickoff delay stays. The single filename sanitiser stays the only implementation.

## User Stories

1. As the teacher, I want every fix in this pass to be invisible in daily use, so that a cleanup costs me no relearning.
2. As the teacher, I want the Reports screen to keep the chosen-activities card exactly as it looks today, so that the view I asked for is not lost to a refactor.
3. As the teacher, I want analysis to keep starting shortly after an activity opens, so that previews and analysis do not fight over the disk.
4. As the teacher, I want the app's disk use to stay bounded as I browse HEIC photos, so that previews and face work do not accumulate forever.
5. As the teacher, I want a pruned preview to be regenerated on demand, so that a cleanup never shows me a broken photo.
6. As the teacher, I want leaving an activity quickly to not start work I did not wait for, so that navigation stays predictable.
7. As the teacher, I want analysis that was already running to continue after I leave the screen, so that a job I started is not silently interrupted.
8. As the teacher, I want the installed app to match the repository once the work lands, so that what I open is what was reviewed.
9. As a maintainer, I want analysis progress derived from the cursor and the current photo count, so that "done" cannot disagree with the photos on screen.
10. As a maintainer, I want the stored progress counters and their writers deleted, so that no second truth survives.
11. As a maintainer, I want a versioned migration that drops those columns, so that existing databases upgrade cleanly and provably.
12. As a maintainer, I want the front end to trust the job payload instead of re-comparing counts, so that the completion rule exists once.
13. As a maintainer, I want the kickoff timer owned by the activity module, so that disposal cancels it rather than leaving an untracked callback.
14. As a maintainer, I want disposal to stop observing without cancelling work, so that the module's lifetime is about the screen, not the job.
15. As a maintainer, I want the reports overview and the selection guard to read one activity query, so that they cannot disagree about which activities a report holds.
16. As a maintainer, I want export warnings carried on their student entry, so that no positional array can drift out of step.
17. As a maintainer, I want a student's name sanitised once per export, so that the filesystem rule has one implementation.
18. As a maintainer, I want one consent lookup helper, so that the same refusal has one home.
19. As a maintainer, I want one backup-info mapping, so that listing and reading cannot differ.
20. As a maintainer, I want a photo's tagged children carried in one place, so that ids and provenance cannot disagree.
21. As a maintainer, I want the photo fingerprint and cache sweep in a neutral module, so that previews no longer depend on the face engine.
22. As a maintainer, I want both derived photo caches swept by one policy, so that the second cache does not become a forgotten sibling.
23. As a maintainer, I want code to use the glossary's words — report activity, reference gallery, photographed — so that the next reader learns the right vocabulary.
24. As a maintainer, I want the wire command renamed with its type, so that no half-renamed surface survives.
25. As a reviewer, I want the product spec amended where behaviour is now accepted, so that the repository stops contradicting itself.
26. As a reviewer, I want the chosen-activities card written into the product spec and the glossary, so that it reads as a documented feature rather than an accident.
27. As a reviewer, I want the preview-protocol decision in its own ADR, so that the retired asset protocol does not read as an oversight.
28. As a reviewer, I want the derived-progress decision in its own ADR, so that dropping stored columns is explained rather than mysterious.
29. As a reviewer, I want the historical feature specs left as history, so that the record of what was originally agreed survives.
30. As a test author, I want each rule tested at the module that owns it, so that no test needs the UI to prove a backend rule.
31. As a test author, I want a migration test from the previous schema version, so that dropping columns is proven safe on a populated database.
32. As a test author, I want the cache sweep tested as a directory operation, so that age and file selection are pinned without a running app.

## Implementation Decisions

### Documentation lands first

- The product spec gains the chosen-activities card in its Reports section: one row per activity selected that semester, the number of children, the names summarised, sorted by participation, hidden when nothing is selected.
- The product spec's technical constraints change from "the asset protocol must be enabled" to "images are served through the app's own protocol", state that decoders may keep disposable caches while photo files remain path references, and note the deliberate delay before analysis starts.
- The product spec notes that report refusals are product messages surfaced verbatim, and that database failures pass through unchanged.
- The glossary gains one term for the card. No other term changes; the glossary already holds the correct words for everything else.
- Two ADRs, kept separate: one records serving all images through the app's own protocol and why no per-request path validation is added; the other records deriving analysis progress from the cursor and the photo count, and the cost of dropping the columns.
- The four historical feature specs under `.scratch` are not rewritten. They are the record of what was agreed at the time; the ADRs and the product spec carry the current decisions.

### Photo caches

- A shared photo-cache module owns: the fingerprint of a photo path, the cache directory location, and a sweep that deletes cache entries untouched for thirty days.
- The fingerprint stays a pure function of the path, unchanged in behaviour, so existing cache entries remain valid.
- Previews and face inference both use the module. The preview protocol no longer reaches into the face engine for its cache key.
- The sweep runs on a background thread at startup, so it never delays the first window. It tolerates a missing directory and individual delete failures.
- A pruned preview is regenerated on the next request, which is already the behaviour on a cache miss.

### Preview protocol

- Every image in the webview is served through the app's own `preview://` protocol. The scoped asset protocol is removed from the app configuration, since nothing builds an asset URL.
- The protocol keeps its current behaviour: non-HEIC files are served as-is, HEIC is converted once into a display-sized JPEG through a staging file, and failures return the existing messages.
- Path validation against the database is deliberately not added. The decision and its preconditions are the subject of the first ADR; a future remote-content feature is what would force it back.

### Analysis progress

- A job's progress is a function of its cursor photo and the activity's current photo count. The module that loads a job remains the only place that computes it.
- The stored progress counters are removed from the job row, from the schema, and from every writer, including the analysis starter and the worker loop.
- The schema moves to a new version whose migration drops both columns. New databases are created without them.
- The "a finished job must restart when photos were added later" rule survives unchanged, expressed against the derived numbers.
- The front end removes its own comparison against the loaded photo count and trusts the payload.
- Unreadable-photo counting and the needs-rescan flag keep their current meaning.

### Activity module lifecycle

- The module stores the pending kickoff timer and clears it on disposal. The kickoff callback does nothing once the module is disposed, which also covers the add-photos path.
- Disposal stops polling and cancels a kickoff that has not fired. It does not pause or cancel a job that is already running; that job continues and is picked up on the next open, as the resumable-job design requires.
- The delay before the first kickoff stays at its current value and applies only to the first open, not to add-photos.

### Reports

- One grouped query returns, per student, the activities their selections touch, with name, category and photo count. The semester overview and the selection guard both use it; the guard reads the entry for one student.
- The guard keeps its current signature, which carries the semester and category before the edit as well as the new semester. The written spec's narrower signature is superseded by the ADR-free reality of the code; the product spec's rules are unchanged.
- The refusal type keeps seven product refusals plus one pass-through variant for database failures. The pass-through is described as plumbing, not as a refusal.
- Export builds one entry per included student carrying their files and their warnings; nothing is matched by position afterwards.

### Vocabulary

- The report activity row is named after the glossary's "report activity", with the row suffix already used by other persisted rows.
- The reference gallery is named after the glossary's term in the face domain, on the wire and in the front end.
- The photographed state in the activity screen uses photographed wording in its class names. The visible labels already say photographed and do not change.
- A percentage value on the activity module keeps its current name; the coverage spec explicitly places it in the screen.

### Shared helpers

- One helper resolves a consented student for face work, replacing the three repeated lookups and their message.
- One backup-info mapping serves both the list and the single read.
- The export path uses the sanitised student name it already computed; no second sanitise.
- The photo wire type carries its tagged children once, as provenance keyed by child, and the front end derives the id list from it. Tag toggling and undo keep behaving the same.

### Preserved behaviour

- The chosen-activities card keeps its markup, styling, sorting and name summarising.
- The 900 ms kickoff delay stays as a deliberate performance decision.
- The single filename sanitiser stays the only implementation of the character rules.
- The coverage percentage, the only-missing filter, the stepper feel and the pop animation are untouched.
- The report export filenames, numbering, folder merging and missing-file summary are untouched.
- Face thresholds, model version and analysis matching rules are untouched.

### Boundaries

- No change to the product rules for rosters, counts, semesters, categories, report selections, Done, face consent or backup retention.
- No change to backup contents or format. A backup still excludes face vectors.
- No new setting, no new UI affordance, no new wording the teacher reads.
- No front-end test framework is added.

## Testing Decisions

### Seams

The highest existing seam is the Rust domain module backed by an in-memory SQLite connection. Every rule in this pass is a backend rule, so every new test belongs there: no test needs the app, the webview or the filesystem beyond a temporary directory.

- Photo-cache sweep: tested as a directory operation against a temporary directory, with entries of known ages.
- Job progress: tested through the module that loads and starts jobs, against a populated in-memory database.
- Migration: tested by building a database at the previous schema version, migrating it, and asserting the surviving columns and rows.
- Reports: tested through the semester overview and the selection guard on the same fixture, asserting they agree.
- Shared helpers: covered by the existing behaviour tests for consent transitions, duplicate-reference no-op, backup listing and export warnings.

No new seam is introduced. The front end continues to be verified by type checking, the production build and manual use, matching the project's current posture; the activity module is now callable, which is the natural first subject if a harness is ever added.

### What makes a good test

Assert observable outcomes: which files a sweep removes; whether a job reports done for a given cursor and photo count; whether a migrated database still reads its rows; whether the overview and the guard name the same activities; whether one consent message appears for a missing student. Do not assert private helpers, query text, call counts or column order.

### Prior art

The face-tagging behaviour tests and the database migration tests are the shape to follow: in-memory database, small fixtures, one behaviour-shaped assertion per test.

### What is tested

- Automatically: the Rust test suite for the modules above, plus type checking and the production build for the front end.
- Manually, on real data: the Reports card unchanged; an activity opening, analysing and resuming; a job continuing after leaving and reopening; a HEIC photo displaying after its cache entry is removed; the coverage export; a report export with warnings ordering.
- Timing: activity load is measured before and after on real data, because the pass touches the load path, and the numbers are compared before the installed build is refreshed.

### What is not tested

The webview, the activity module and the screen components, which have no harness today. The preview protocol's conversion itself is exercised by the manual HEIC check rather than a test.

## Out of Scope

- Per-request path validation for the preview protocol. The ADR records why it is deferred.
- Changing face thresholds, the model version or matching behaviour.
- Any visual change to the Reports card, the activity screen or the roster list.
- Changing the 900 ms kickoff delay or the polling interval.
- Rewriting the historical feature specs under `.scratch`.
- Backup format, restore behaviour or retention changes.
- Adding a front-end test framework or DOM tests.
- Fixing the unbounded accumulation of any cache the sweep does not own.
- Formatting-only or lint-only changes that the toolchain already enforces.

## Further Notes

- **Acceptance bar:** the two ADRs and the spec and glossary amendments are in place; the schema migrates a populated database; the job row no longer stores progress; the front end no longer re-decides completion; disposal cancels a pending kickoff and leaves a running job alone; one report query serves the overview and the guard; both caches are swept at startup; code names match the glossary, including the wire command; the Rust suite, type check and build pass; timing is compared; the installed app is refreshed.
- **Two ADRs, not one:** the protocol decision and the derived-progress decision have different alternatives and different reversal costs, and are kept separate on request.
- **Why the docs go first:** several findings are "the code moved and the spec did not". Landing the amendments first means the implementation slices are written against a repository that already agrees with itself, and a reviewer can see which changes are ratification and which are repair.
- **Honest scope:** this pass removes drift and duplication. It adds no teacher-visible feature; the one user-facing benefit is that disk use stops growing.
