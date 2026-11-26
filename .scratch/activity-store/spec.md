# Spec — One module behind the activity screen

Status: ready-for-agent
Date: 2026-11-26
Context: architecture review, candidate 5 ("Put activity state behind a module"), decisions settled in a grilling session.

## Problem Statement

The activity screen is one component that owns no boundary above the DOM. Its script is about 265 lines and every fact about the open activity lives there: the loaded activity, its roster, its photos and its faces; the loading and error flags; the coverage numbers and the only-missing filter; the five separate banner slots; the count stepper and its optimistic write; the sync-from-tags action; the coverage export and its native save dialog; adding photos by drop; deleting the activity; and the whole lifecycle of the Analysis job — the delayed first start, the polling loop, the pause/cancel/retry outcomes and the "the job finished before these photos existed, so run again" check.

The children already have seams: the photo pile, the sort view and the face tray take props and answer through one change callback. The screen is the only layer with no such seam, so it is the layer where "who owns the open activity" has no answer. The consequences are maintainer-facing, but real. Any behaviour change starts by reading the whole script to discover which of a dozen flags it touches. The analysis timer is cleaned up by hand in a lifecycle hook that also exists for other reasons. Three `id !== activityId` guards sit in the load path even though the route remounts the screen per activity, so they are dead branches that still cost a reader's attention. The pop animation is a mutation reaching into a timer list in the view. And because none of this is callable without a running app, there is no seam at which the screen's rules could ever be tested.

The teacher does not see this. But an internal cleanup that removes a seam cannot be verified by looking only at the screen, and the analysis policy — start late, poll, restart when photos arrive — is the kind of rule that silently drifts when it lives half in the screen and half in the face tray.

## Solution

Introduce one **activity module**: a runes module that owns the state of exactly one open activity and the operations that change it. One instance exists per open activity, created by the screen and disposed when the screen goes away.

The module takes over everything the screen currently owns that is a fact about the activity or an action against it: loading and reloading, the derived coverage numbers, the only-missing filter, the count stepper, sync from tags, the coverage export, adding photos, deleting the activity, the five banner slots, and the Analysis job lifecycle. The screen keeps only state that exists because the DOM exists: which dialogs are open, the photo view mode, the drag overlay, the pop animation and its timers, the focused photo flash, and the keyboard shortcut.

The photo pile, the sort view and the face tray are untouched. They keep their own calls and their own transient state, and they keep refreshing through the single change callback — that callback now points at the module.

Nothing the teacher sees changes: same numbers, same wording, same banner positions, same stepper feel, same pop, same filter, same export file, same navigation after delete. No Rust, wire, schema or style change.

## User Stories

1. As a maintainer, I want the open activity's state in one module, so that "who changes this count" has one answer.
2. As a maintainer, I want the module's operations to be named after what they do, so that reading its surface tells me everything the screen can change.
3. As a maintainer, I want the coverage numbers derived from the roster rather than stored beside it, so that no second copy can drift.
4. As a maintainer, I want the only-missing filter to live with the roster it filters, so that the coverage line and the list cannot disagree about what is missing.
5. As a maintainer, I want the Analysis job lifecycle in the module, so that starting, polling and restarting are one policy in one place.
6. As a maintainer, I want disposing the module to stop the analysis polling, so that leaving the screen stops the work without a separate timer hook in the view.
7. As a maintainer, I want deleting the activity to report success from the module, so that navigation stays with the screen and the module never routes.
8. As a maintainer, I want the coverage export to keep its save dialog inside the action, so that one call still means one export.
9. As a maintainer, I want every banner slot preserved exactly, so that an internal move is not a copy change.
10. As a maintainer, I want the photo pile, sort view and face tray left alone, so that the diff stays proportional to the missing seam.
11. As a maintainer, I want the per-activity load effect and the id guards deleted, so that the screen relies on the remount the route already performs instead of defending against it.
12. As a maintainer, I want the optimistic row write kept, so that the stepper never waits on a round trip to look like it worked.
13. As a maintainer, I want the count-rose pop signalled through one narrow hook, so that the view keeps its animation and its timing without the module knowing about timers.
14. As a maintainer, I want one instance per open activity, so that no state survives a switch to another activity.
15. As a maintainer, I want the module written as a plain runes class like the semester store, so that the codebase has one shape for shared screen state.
16. As a maintainer, I want the module to keep the "job finished before these photos existed" check, so that dropping photos into an analysed activity still brings the job back.
17. As the teacher, I want the same coverage line and badge numbers, so that the cleanup is invisible.
18. As the teacher, I want the stepper to keep its immediate feel and its pop, so that counting students stays as quick as it is now.
19. As the teacher, I want the only-missing filter and its shortcut to behave identically, so that my daily workflow does not change.
20. As the teacher, I want the analysis to start after the same short pause on open and to resume from where it stopped, so that the grid is not starved while previews load.
21. As the teacher, I want the same error wording in the same places, so that I recognise what failed.
22. As the teacher, I want adding photos by dropping them to keep working, including immediately restarting analysis, so that a late photo is never silently ignored.
23. As the teacher, I want deleting an activity to land me back on the activity list exactly as today, so that nothing about the last step changes.
24. As a reviewer, I want no Rust change, no wire change and no schema change, so that the front end is the only surface under review.
25. As a reviewer, I want no markup or style change, so that the review is about ownership, not pixels.
26. As a reviewer, I want the three child components untouched, so that their existing seams are evidence the new seam matches the codebase.
27. As a reviewer, I want the module to have no method without a caller, so that the new boundary does not become speculative API.
28. As a test author, I want one seam for the screen's rules, so that a future change to the analysis policy or the count rules can be tested without launching the app.

## Implementation Decisions

### Module shape

A new **activity module** exposes one class and no singleton. The screen constructs it with the id of the activity it is displaying, so the instance's lifetime is the screen's lifetime. It follows the existing shared-state precedent: a plain class whose fields are runes, instantiated where it is used.

It deliberately has no coverage value type and no display helpers. Photographed, total, missing, percent and the filtered rows are derived fields on the module, computed from the loaded roster with the existing photographed predicate, because the screen reads them directly. Nothing exists on the module that no screen calls.

### State the module owns

- The loaded activity: its activity, roster, photos and faces, plus the loading flag and the load error.
- The five banner slots: the general error, the add-photos error, the sync notice, the export notice and the export error.
- The pending flags for the actions that show one: syncing counts, exporting, deleting.
- The only-missing filter.
- The Analysis job plumbing: the "already kicked off once" flag, the polling timer, and the count-rose hook.

### State the screen keeps

- Which dialog is open, and the delete confirmation's pending flag is owned by the module while the dialog's open state stays in the screen.
- The photo view mode, the drag overlay, the pop list and its timers, the focused photo and its flash timer, and the keyboard shortcut.
- Nothing about the activity's server-backed facts.

### Operations

The module exposes: open, load, reload, set count, sync counts from tags, export coverage, add photos, begin face work, delete, and dispose. Each keeps today's behaviour, including the exact notice and error wording, the sanitised export filename stem, the clamp on typed counts, and the reload-on-failure for counts.

Two ownership details follow from the screen owning routing and dialogs:

- **Delete** performs the delete and owns the pending flag and the error, and reports success. Navigation back to the activity list and closing the dialog remain the screen's job.
- **Export coverage** keeps its native save dialog inside the operation, so the screen makes one call and does not learn about the dialog.

### Lifecycle

The screen constructs the module during initialisation, calls open once, and disposes the module in its destroy hook. There is no load effect in the screen and no id comparison in the module: the route remounts the screen per activity id, which is already the codebase's contract, so a module instance only ever sees one activity.

Open sets loading, loads the activity, records the activity as the last opened one, and—on the first open only—schedules the delayed analysis kickoff. Reload is the silent variant used after every child change callback; it does not raise the loading flag.

Dispose stops the analysis polling. Any in-flight request whose result arrives after dispose writes to state nobody renders, which matches today's behaviour when a screen closes mid-request.

### Analysis job

The module carries the same policy as the screen does today, moved without reinterpretation:

- Do nothing when no child has consented to face matching.
- If a job is running, make sure polling continues.
- If a job is done but has analysed fewer photos than the screen currently holds, start it again.
- Otherwise start it.
- While running, poll on the existing short interval and update the faces in place; when the job is no longer running, reload the activity so tags and counts appear.
- After a successful open, wait the existing short delay before the first kickoff, so the grid's previews are not competing with analysis for CPU and disk.
- Adding photos kicks analysis immediately, without that delay.

### Pop hook

The screen registers a count-rose hook on the module. The module calls it at the exact point the screen calls the pop marker today: synchronously, before awaiting the count command, only when a count crosses from zero to positive. The pop list and its timers stay in the screen.

### Preserved behaviour

- The optimistic row write stays; the row is written before the command, and a failure shows the error and reloads. The activity-level count overwrite and the post-write roster re-filter remain deleted.
- All five banner slots keep their wording, placement and clearing rules.
- The only-missing filter, its count and the keyboard shortcut keep their behaviour.
- Deleting keeps its dialog, its confirmation text and its landing on the activity list; a failed delete shows the error and closes the dialog, as today.
- The export keeps its default filename, its filter and its success/error wording.

### Children

The photo pile, the sort view and the face tray are not modified. They keep their API calls, their busy and undo state, and their existing props; the only change at their call sites is that the change callback now reloads through the module.

### Boundaries

- No Rust change, no command rename, no parameter or response change.
- No schema change, no migration, no new setting.
- No markup change, no style change, no new UI state, no new wording.
- No second consumer of the module: it is not a singleton, not context, and not shared between screens.

## Testing Decisions

### Seams

No new behavioural seam is introduced, and none is removed. The screen's rules become callable for the first time, but the project has no front-end test harness and this change does not add one; the app already has no tests above the Rust boundary. The seam used for verification is the same one used for every screen change today: type checking, a production build, and looking at the running app.

If a harness is ever added, the module is the natural first test subject, because its operations are the screen's external behaviour with no DOM attached.

### What makes a good test

Assert observable outcomes through the module's operations: load an activity, change a count, observe the derived coverage numbers and the filtered rows; start analysis, observe the polling state and that dispose stops it. Do not assert private fields, timer identities or how many times a command was called beyond what the behaviour requires.

### Prior art

None on the front end. The Rust side's tests — an in-memory database, fixtures, one behaviour-shaped assertion — are the shape a future front-end test should follow.

### What is tested

- Automatically: type checking and the production build.
- Manually, on a real activity: the coverage line and badge numbers; the stepper, its pop and a failed count; the only-missing filter and its shortcut; sync from tags and its notice; export coverage and its file; adding photos by drop, including the immediate analysis restart; analysis start, pause, resume, retry, accept, reject, dismiss and undo-all; editing the activity and the roster refreshing the screen; deleting and landing on the activity list.

### What is not tested

The module itself, the screen and the child components, matching today's posture. No test framework is added.

## Out of Scope

- Funnelling the photo pile's, sort view's or face tray's own API calls through the module; their existing seams stay.
- Making the module a singleton, a context, or a shared store between screens.
- Moving the pop animation, dialogs, view mode, drag overlay or focused photo into the module.
- Restructuring the screen's markup or style, including splitting the roster list into a child component.
- Any Rust, wire or schema change; any change to the analysis thresholds or model handling.
- Adding a front-end test framework.
- The other architecture-review candidates: the command-layer split, the report rules module, the coverage rule, the name sanitiser.
- Performance work. The queries, the polling interval and the preview path are unchanged.

## Further Notes

- **Acceptance bar:** the coverage line, badge and filter behave identically; the stepper feels the same and still pops when a count rises from zero; analysis starts after the same pause, resumes, and restarts when photos are added; every banner appears in the same place with the same words; delete returns to the activity list; type check and production build pass; the installed build is refreshed.
- **Honest scope:** this candidate moves ownership; it does not add behaviour, tests, or a new domain concept. Recording that here so nobody looks for more.
- **One accepted asymmetry:** the module is the only owner of the screen's copy of the activity, but not the only writer — the three children still call the API directly and ask for a reload. That is the existing contract, and removing it is explicitly out of scope.
- **Reconciliation with the coverage candidate:** the per-row optimistic write survives on purpose; the activity-level count overwrite and the re-filter were already removed by the coverage work, so this spec must not reintroduce or re-remove them.
- **No documentation change:** no new domain term is introduced — the module is an implementation boundary, not a glossary entry — and no ADR is invalidated. The face-tagging ADR's "analysis starts or resumes when an activity is opened" is preserved, now enforced by the module rather than the screen.
