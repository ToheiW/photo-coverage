# App Polish

Status: resolved

## Problem Statement

Photo Coverage's core workflows — tracking **Coverage**, tagging photos, reviewing the **Review queue**, preparing **Report selections**, and managing **Backups** — are solid, but several everyday interactions carry avoidable friction:

- Clicking a photo thumbnail in an activity's photo pile or a student's history jumps straight out to Finder, and thumbnails in **Reports** (92×92px) and the **Queue tray** are too small to judge sharpness or facial expressions before making a **Report selection** or a face decision.
- Drag-and-drop is the only way to add photos to an activity, which is awkward in full-screen mode or on a single laptop screen.
- Long photo piles, **Rosters**, **Activities** lists, and **Reports** student lists lack quick filters, search, and batch-selection helpers, forcing repetitive scrolling and clicking.
- The photo tagger menu stays open when clicking elsewhere, allows multiple menus to overlap, always opens upward (clipping near the top of the grid), and lacks search for large **Rosters**.
- Small desktop-hygiene gaps interrupt polish: face-matching errors on the student page render in green success styling, the non-dismissible **Semester** migration dialog shows a dead close button, modals do not manage keyboard focus, status notices stay pinned permanently until navigation, switching **Semesters** flashes a blank `Loading…` screen, and keyboard shortcuts are hidden and absent from the **Review queue**.

## Solution

Deliver a cohesive frontend polish pass across five areas without changing the database schema or Rust backend commands:

1. **Baseline rough-edge & desktop hygiene**: Fix face-matching error styling, support non-dismissible modals with proper focus management, close the **Semester** menu on `Escape`, unify `:focus-visible` styling, add "Reveal in Finder" after **Report export** and **Sort** photo export, and link **Roster** names on an activity to each student's page.
2. **In-app photo lightbox**: Add a lightweight full-frame photo viewer accessible from the photo pile, student history, **Reports**, **Sort** mode, and the **Queue tray**, supporting keyboard navigation, Reveal/Copy, face box overlay, and in-place selection toggling for **Reports** and **Sort**.
3. **Activity photo-workflow upgrades**: Add an "Add photos…" file picker button, contextual photo pile filter pills with counts, an improved single-open smart-positioned tagger popover with inline search for long **Rosters**, per-student selection helpers in **Sort**, and search + additive "Select all active" in the **Roster** editor.
4. **Activities & Reports filtering**: Add `⌘F` search and **Category** filtering on **Activities**, `⌘F` search and glossary-exact status filters (`All`, `Not Ready`, `Ready`, `Not Done`) on **Reports**, and make the **Used** card collapsible (collapsed by default with a one-line summary).
5. **Visual, feedback & keyboard polish**: Add slim **Coverage** bars to Activity cards, keep lists softly dimmed instead of flashing `Loading…` when switching **Semesters**, auto-dismiss transient status notices after ~5 seconds with a close button (while keeping errors and **Report notices** persistent), add `1`–`3` shortcuts for accepting candidates in the **Review queue**, and add a `?` **Keyboard shortcuts** modal.

## User Stories

### Baseline Rough Edges & Desktop Hygiene

1. As a teacher, I want face-matching errors on a student's page (consent toggle, adding an **Enrolment face**, removing a reference, or **Forget face data**) to render as error banners rather than green confirmation text, so that failures are immediately unmistakable.
2. As a teacher, I want non-dismissible dialogs (such as the first-launch **Semester** migration prompt) to hide their close button and ignore backdrop clicks and `Escape`, so that I never see a broken close button.
3. As a teacher using the keyboard, I want opening any modal to move focus into the dialog (preferring the first input or focusable control), trap `Tab` / `Shift+Tab` inside the dialog, and restore focus to the triggering control when closed, so that keyboard navigation never escapes behind a modal.
4. As a teacher, I want pressing `Escape` to close the **Semester** picker menu, so that it behaves like every other desktop menu.
5. As a teacher navigating by keyboard, I want a consistent accent `:focus-visible` ring across buttons, navigation pills, cards, checkboxes, and photo tiles, so that focus is always clearly visible without cluttering mouse clicks.
6. As a teacher who just finished a **Report export**, I want a "Reveal in Finder" button in the export summary modal, so that I can open the exported student folders immediately.
7. As a teacher who just exported selected photos from **Sort** mode, I want a "Reveal in Finder" action in the export notice, so that I can jump straight to the destination folder.
8. As a teacher viewing an activity's **Roster**, I want clicking a student's name to open that student's page, so that I can quickly check their history, enable face matching, or add an **Enrolment face**.

### In-App Photo Lightbox

9. As a teacher in an activity's photo pile, I want clicking a photo thumbnail to open an in-app full-size lightbox instead of opening Finder, so that I can inspect photos without leaving the app (while the hover **Reveal** chip still opens Finder).
10. As a teacher on a student's page, I want clicking a photo thumbnail in their activity history to open the in-app lightbox, so that I can inspect the photo clearly and optionally reveal or copy it.
11. As a teacher preparing **Reports**, I want clicking a photo thumbnail to continue toggling its **Report selection**, while a subtle hover zoom button (or pressing `Space` when the thumbnail is focused) opens the lightbox, so that I can check expressions and focus without accidentally toggling selection.
12. As a teacher in **Sort** mode, I want clicking a photo thumbnail to continue toggling export selection, while a subtle hover zoom button (or pressing `Space` when focused) opens the lightbox, so that I can inspect a photo before exporting it.
13. As a teacher reviewing the **Queue tray**, I want clicking the preview frame to open the lightbox showing the full-resolution photo with the candidate face box drawn on top, so that I can judge crowded group shots comfortably.
14. As a teacher inside the lightbox, I want to step through the current photo list using `←` and `→` keys or previous/next buttons, and close with `Escape` or a backdrop click, so that reviewing a batch feels fast and native.
15. As a teacher inside the lightbox, I want to see the file name, current position (e.g. "3 of 24"), and **Reveal in Finder** and **Copy** actions, so that common photo actions are always one click away.
16. As a teacher inspecting photos in the lightbox from **Reports** or **Sort**, I want a **Select / Selected ✓** toggle button (also triggered by `Space` or `Enter`) right inside the lightbox, so that I can step through full-size photos and pick the best ones without closing the viewer.
17. As a teacher toggling a fourth photo for an activity inside the **Reports** lightbox, I want the existing fourth-photo confirmation modal to appear as usual, so that **Report selection** rules are never bypassed.
18. As a teacher inspecting photos in the lightbox from the photo pile or a student's page, I want to see a read-only summary of which students are tagged in the photo footer, so that I have full context while keeping tagging on the main screen.

### Activity Photo-Workflow Upgrades

19. As a teacher on an activity screen, I want an **"Add photos…"** button in the Photos header that opens a multi-file image picker, so that I can add photos easily in full-screen mode or on a single laptop screen without needing drag-and-drop.
20. As a teacher with a large photo pile, I want filter pills (`All`, `Untagged`, `Has suggestions`, `Missing files`) showing counts (e.g. `Untagged (12)`), so that I can focus on photos that still need work.
21. As a teacher viewing a photo pile with no pending **Suggestion chips** or no missing files, I want the `Has suggestions` and `Missing files` pills to stay hidden, so that the filter bar remains uncluttered.
22. As a teacher who clicks **"Show this photo"** in the **Queue tray** while an active pile filter hides that photo, I want the pile filter to automatically reset to `All`, so that scrolling to and flashing the photo always succeeds.
23. As a teacher manually tagging photos in the pile, I want opening a photo's tagger menu to close any other open tagger menu, and I want clicking outside or pressing `Escape` to close it, so that menus never pile up on screen.
24. As a teacher tagging a photo near the top of the viewport, I want the tagger menu to open downward when there is not enough room above it (and upward otherwise), so that the menu is never clipped.
25. As a teacher with more than 8 students on an activity's **Roster**, I want the photo tagger menu to include an auto-focused inline name filter, so that I can find and toggle a student in a couple of keystrokes (while rosters of 8 or fewer stay compact with no filter box).
26. As a teacher in **Sort** mode, I want a per-student **"Select all" / "Clear"** button on each student group header and a **"Clear"** button in the sticky export bar, so that exporting one child's photos or resetting a selection takes one click.
27. As a teacher editing an activity's **Roster**, I want a name search input, an additive **"Select all active"** button (which adds all active students without unchecking any inactive student already on the **Roster**), and a **"Clear"** button, so that adjusting a large roster is fast and never accidentally drops a past photo count.

### Activities & Reports Filtering

28. As a teacher on **Reports**, I want a student search box (focused by `⌘F`) and status filter pills with counts using exact glossary terms (`All`, `Not Ready`, `Ready`, `Not Done`), so that I can zero in on remaining students at the end of a **Semester**.
29. As a teacher on **Reports**, I want the **Used** card to start collapsed with a one-line summary (e.g. `Used · 6 activities`) and expand on click to show the full per-activity student breakdown, so that the stats card and student rows sit higher on the screen.
30. As a teacher on **Activities**, I want a search box (focused by `⌘F`) matching both activity name and description, plus a **Category** filter (`All`, `English`, `IB`, `Art`, `No report category`), so that I can quickly find an activity or check which activities are categorised for **Reports**.

### Visual, Feedback & Keyboard Polish

31. As a teacher scanning the **Activities** grid, I want each activity card to show a slim **Coverage** bar matching the activity detail screen, so that **Coverage** gaps across a **Semester** are visible at a glance.
32. As a teacher switching **Semesters** on **Activities** or **Reports**, I want the current list to stay visible and softly dimmed while the new **Semester** loads rather than flashing a blank `Loading…` state, so that switching feels calm and stable.
33. As a teacher triggering transient confirmations (such as syncing counts from tags, exporting **Coverage**, saving a **Backup**, or updating face-matching settings), I want status notices to auto-dismiss after ~5 seconds and offer a `✕` close button, so that old notices do not linger permanently.
34. As a teacher encountering an error or a **Report notice** (warning that a removed photo shrank a student's report), I want those banners to stay persistent until I dismiss or resolve them, so that important warnings are never missed.
35. As a teacher clearing the **Review queue** in the **Queue tray**, I want pressing `1`, `2`, or `3` (when no modal or lightbox is open and focus is not in an input) to accept that candidate, with subtle `1`–`3` hints on the **Tag** buttons, while **Not** and **"Not on this roster"** remain click-only, so that reviewing goes quickly without risking accidental dismissals.
36. As a teacher wanting to learn or recall keyboard shortcuts, I want pressing `?` (outside inputs and modals) or clicking a subtle `?` button beside the **Semester** menu in the top bar to open a **Keyboard shortcuts** modal listing all shortcuts across the app.

## Implementation Decisions

- **Frontend-only scope**: No Rust commands, SQLite schema migrations, or Tauri capability changes are needed. All required backend commands (`addPhotos`, `copyPhotoToClipboard`, `acceptFace`, `selectReportPhoto`, `unselectReportPhoto`, etc.) and plugins (`open`, `revealItemInDir`) already exist.
- **Modal enhancements**: Extend the shared `Modal` component with a `dismissible` prop (default `true`). When `false`, hide the close button and ignore backdrop clicks and `Escape`. Add focus management on mount/unmount: save `document.activeElement`, move focus into the dialog (first autofocusable input/control or the dialog container), trap `Tab`/`Shift+Tab` among focusable descendants, and restore focus to the previously focused element on destroy.
- **Shared PhotoLightbox component**: Build one reusable lightbox component rendered via portal (matching `Modal`) that accepts a list of items, initial index, optional face box coordinates for the active item, optional tag summary, optional selection state + toggle callback, and optional Reveal/Copy handlers. It owns keyboard navigation (`←`, `→`, `Escape`, and `Space`/`Enter` for selection toggle when enabled) and blocks background shortcut handlers while open via `role="dialog"`.
- **Transient notice helper / component**: Introduce a small reusable dismissible notice pattern (component or rune helper) that auto-clears success notices after ~5 seconds, resets its timer on new messages, cleans up on destroy, and renders an accessible `✕` close button. Error banners and **Report notices** do not use auto-dismiss.
- **PhotoPile tagger popover**: Replace the uncontrolled `<details>` tagger with controlled open state keyed by photo ID in the photo pile (so at most one menu is open at once), closing on outside click or `Escape`. Measure available space above vs. below the trigger when opening to choose upward or downward placement. Render an auto-focused filter input inside the menu only when `roster.length > 8`.
- **PhotoPile filtering & Queue tray coordination**: Keep filter state (`all | untagged | suggestions | missing`) in the photo pile. Hide `suggestions` when no **Suggestion chips** exist and `missing` when no photo has `exists === false`; if an active contextual filter's count drops to zero, fall back to `all`. When `focusPhotoId` targets a photo excluded by the active filter, reset the filter to `all` before scrolling and flashing.
- **Soft semester-switch loading**: Track initial load separately from subsequent **Semester** reloads on **Activities** and **Reports**. Show `Loading…` only before first data arrives; on subsequent **Semester** switches, keep the rendered list visible with subtle reduced opacity and `aria-busy="true"` until the new request resolves.
- **Keyboard shortcut coordination**: All global shortcuts (`⌘1`–`⌘4`, `⌘N`, `⌘F`, `M`, `1`–`3` in **Queue tray**, `?` for shortcut sheet) must bail out when a dialog (`[role="dialog"]`) is open or when focus is in a typing target (using the existing typing-target guard). Add a dedicated **Keyboard shortcuts** modal mounted from the root layout alongside a subtle `?` trigger button next to the **Semester** menu.
- **Student page error separation**: Split `faceMessage` on the student detail page into separate notice and error states so errors render with `.banner-error` and confirmations render as dismissible status notices.
- **Domain terminology & ADR compliance**: Use exact `GLOSSARY.md` terms in all new UI copy (`Roster`, `Coverage`, `Ready`, `Done`, `Used`, `Category`, `Semester`, `Suggestion chip`, `Review queue`, `Queue tray`, `Enrolment face`). Respect ADR 0003 (no category management, preserve 4th-photo confirmation and persistent **Report notices**) and ADR 0004 (no master switch for face matching, destructive face actions remain explicit).

## Testing Decisions

- **What makes a good test**: Test observable external behaviour through rendered DOM interactions (clicks, keyboard events, focus transitions, visible text, ARIA attributes, and fake timers) rather than internal component state or brittle CSS property assertions.
- **Single testing seam**: Use the existing Vitest + `@testing-library/svelte` + `jsdom` seam, mocking only the Tauri IPC/plugin boundary (`api`, `open`, `revealItemInDir`) when a component invokes backend commands or native dialogs.
- **Modules to test**:
  - `Modal` (dismissible vs. non-dismissible, auto-focus, `Tab` focus trapping, focus restoration) and `SemesterMenu` (`Escape` close)
  - `PhotoLightbox` (keyboard/button stepping, `Escape` close, Reveal/Copy callbacks, selection toggle + `Space`/`Enter`, face box rendering, read-only tag summary)
  - `PhotoPile` (contextual filter pills with counts, Queue tray jump resetting filters, single-open tagger menu, outside click / `Escape` close, inline search appearing above 8 roster rows)
  - `PhotoSort` (per-student Select all / Clear, sticky bar Clear, Reveal in Finder on export notice)
  - `RosterEditor` (name search, additive Select all active preserving inactive roster members, Clear)
  - `FaceTray` (`1`–`3` accept shortcuts, ignored while typing or when a dialog is open, destructive actions unaffected by keys)
  - `Activities` and `Reports` list filtering, search (`⌘F`), collapsible **Used** card, dimmed reload on **Semester** switch, and **Report export** Reveal in Finder button
  - Transient notice auto-dismiss (~5s via fake timers) + manual close vs. persistent error and **Report notices**
  - Root layout `?` shortcut & **Keyboard shortcuts** modal
- **Prior art**: Follow the patterns established in the existing component test suites (`Tooltip`, `ReportStatsCard`, and `CoverageBadge` tests): `afterEach` cleanup + `vi.useRealTimers()`, fixture builders, `fireEvent`, and `screen` role/text queries.
- **Verification**: Run `npm run check` (`svelte-check`) and `npm test` (`vitest run`) across all affected slices; verify pure visual polish (`:focus-visible` styling, card **Coverage** bar layout, dimmed transition feel) in the running app.

## Out of Scope

- Dark mode or custom theming.
- Any Rust backend, SQLite schema, or Tauri command changes (including folder-drop recursion inside `add_photos`).
- Inline manual tagging or **Suggestion chip** acceptance inside the photo lightbox (tagging stays on the photo pile).
- Keyboard shortcuts for rejecting candidates or dismissing faces ("Not on this roster") in the **Review queue**.
- Windows-specific shortcut remapping (`Ctrl` vs `⌘`) or Windows packaging fixes (flagged separately in ADR 0004).
- Changes to `GLOSSARY.md` or new ADRs (no new domain concepts or hard-to-reverse architectural trade-offs are introduced).

## Further Notes

- Because this spec spans five loosely coupled UI areas, it splits cleanly into independent vertical slices (with `Modal` focus/dismissible support and the transient notice helper as lightweight shared foundations).
- All hover-only controls (such as the lightbox zoom icon on **Reports** and **Sort** thumbnails) should also appear on `:focus-within` so keyboard-only users can discover and activate them.
