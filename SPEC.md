# Photo Coverage Tracker — Spec

## Purpose

Track which students have photos for each school activity so that gaps are easy to find. The point of the app is to answer "which activities are still missing students?" quickly.

Rust + SQLite (`src-tauri`) is the single source of truth for all data. TypeScript/Svelte only displays it and sends intents back to Rust. Single computer, single user: no accounts, no sync. Database backups are local snapshots only (see Data safety).

## Model

### Students
- `name`
- `picture` (optional)
- `active` / `inactive`
- Inactive students disappear from new activity rosters but keep their existing history. Marking a student inactive is the last build slice.

### Activities
- `name`
- `description` (optional)
- `picture` (optional)
- `date`
- Duplicate names are allowed; the date distinguishes them.
- The date is editable after creation.
- Deleting an activity deletes the activity and its roster/reference rows outright. No archiving, no soft delete.

### Roster (one row per student per activity)
- A new activity's roster starts as all currently active students. The teacher removes the few who were not there.
- The roster stays editable after creation.
- This snapshot is what prevents a student who joined later from appearing as missing on older activities.

### Photo count (per roster row)
- A manual integer entered by the teacher. `0` is the unticked state; any non-zero value means "I have photos of this student for this activity".
- Never derived from files automatically, never updated by tagging. A row may count 3 with no photo files attached at all.
- Entry via a stepper and by typing a number directly.
- One manual, whole-activity action raises counts from tags: every roster row's count becomes the higher of its current value and the number of photos tagged to that student. It never lowers a count, and nothing links automatically.

### Photos
- Local file paths only, dropped onto an activity in a batch.
- Can be tagged to any number of students on the activity's roster; untagged photos stay loose in the activity's pile.
- Decoration only: never counted or duplicated on disk by tagging; the app just remembers the path. Files are copied only when the teacher exports.
- A moved or missing file shows a broken thumbnail, not an error dialog.
- In the Tag view, clicking a photo reveals it in Finder or copies it to the clipboard.
- The Photos section has a Tag / Sort toggle. Sort groups photos by student, with a multi-tagged photo appearing under each student, and puts untagged photos in a final group. Clicking a photo selects or deselects it.
- Export copies the selected photos into a folder chosen in a file dialog, keeping original filenames and adding `-2`, `-3`, … only when a name would collide. A photo that appears in several student groups is exported once.
- Removing a photo from an activity is undoable for a few seconds from a toast; the file on disk is never touched. After the toast expires, removing the photo again from the activity only forgets the path.
- The same path cannot be added twice to one activity. Images with different paths are always treated as distinct photos; there is no content-based duplicate detection.

### Semesters
- A named period, e.g. "Spring 2026", with optional start and end dates.
- Sorted by start date, newest first, falling back to creation order.
- Every activity belongs to exactly one semester. Students are global and are never copied per semester.
- The top bar selects a semester for Activities and Reports, with "All semesters" available for browsing activities. Reports requires one concrete semester.
- The selection is remembered between launches.
- A semester can be renamed, re-dated and deleted from the selector. Deleting is refused while activities belong to it.
- An existing database's activities start with no semester; the first launch after the update asks for a name and assigns them all to it.

### Categories
- A fixed set seeded in the database: English, IB, Art. No management screen.
- An activity may carry one category, or none. Uncategorised activities never appear in Reports.

### Report selections
- A per-student, per-semester selection of photos that already belong to that semester's categorised activities.
- A student's report holds exactly two activities, from two different categories. A third activity, or a second activity from a category already used, is refused with a message naming the conflict.
- Select photos from the activity's pile. Photos tagged to the student are shown first, with a per-activity toggle that also reveals untagged photos. Selecting a photo in Reports leaves its tags intact.
- Selecting the first photo from an activity adds that activity to the report. Removing its last selected photo removes the activity from the report.
- Aim for two to three photos per activity. One photo is a warning; a fourth is allowed only after an explicit "more than three" confirmation.
- Selections are saved immediately, like tagging, so a semester can be built up across sessions.
- Each student has a Done tick for sign-off. It clears automatically whenever that student's selections change, including when a selected photo leaves its activity.
- If a selected photo is removed from its activity, the selection disappears with it and Reports shows a dismissible notice naming the affected students.
- Editing an activity's semester carries its selections into the new semester and clears Done for the affected students. Changing its category is refused when it would leave a student with two activities of the same category or leave an activity used in a report uncategorised.
- A photo may appear in several students' reports.
- Refusals are product messages shown to the teacher verbatim. A database failure is passed through unchanged rather than dressed up as a rule.

### Report progress
- Ready means exactly two activities from different categories, each with two or three selected photos. Reports with one photo or more than three remain selectable and exportable, but are not Ready and carry a warning.
- The Reports header shows Ready students against the active total, the number of students with a one-photo warning, per-category student counts, and the Done count.

### Report export
- The teacher picks the set first: everyone with selections, Ready students only, or Done students only.
- Export writes one folder per student into a folder chosen in a file dialog.
- Files are named `Student Name Activity Name 1.jpg`, numbered in the activity's pile order, with no parentheses. Student and activity names are sanitised for the filesystem.
- Existing student folders merge and same-named files are overwritten.
- Missing source files are skipped and listed in the summary.
- The summary lists students with warnings first.

### Data safety (backups)
- A backup is a standalone copy of the database, written with `VACUUM INTO` so it is consistent even in WAL mode. Photo files are never copied.
- Backups live in `~/Documents/Photo Coverage Backups` — a visible folder the teacher can open, copy, or drag into Time Machine. macOS may ask for permission once.
- The app takes a snapshot automatically on the first launch of each day (no more than one per 24 hours) and at the teacher's request from the Backups screen.
- The newest 14 snapshots are kept; older ones are deleted automatically.
- Before any schema migration, an existing database is snapshotted first.
- Restore replaces the live database with a chosen snapshot through SQLite's backup API, after first snapshotting the current data as a safety backup. If the restore fails, the safety backup is put back. The app then reloads its data.

## Screens and Behaviour

### Main view (activity screen)
- Checklist of roster rows: student name, picture, photo count, ticked state.
- Coverage line, e.g. "14 of 18 photographed".
- Filter to show only students with no photos yet.
- "Sync counts from tags" button: applies the higher-of rule to the whole roster and reports how many counts were raised. Manual only.
- "Export coverage" writes a CSV of the roster: one row per student with name, photo count and photographed yes/no, saved through a file dialog.
- The activity's photos are shown below the checklist, with a Tag / Sort toggle.

### Coverage badge
- Appears wherever activities are listed, e.g. "14 of 18" or "4 missing".

### Semester selector
- Lives in the top bar beside the navigation, on every screen.
- Lists the semesters with "All semesters" above them; choosing one scopes Activities and Reports.
- Each semester row offers edit and delete; a "New semester…" item opens a small name/date form.
- Deleting a semester that still holds activities is refused with an explanation.

### Browse activities
- Shows the activities of the selected semester, or all of them when "All semesters" is chosen.
- Grid sorted by date by default.
- Sort options: by date, alphabetical, by number of missing students.

### Reports
- A top-level destination beside Students, covered by ⌘4.
- Requires a concrete semester. With "All semesters" selected it asks the teacher to select a semester.
- The **Used** card above the progress header lists activities used in that semester's reports with their categories, the number of students who use each activity, and their names (first two, then "+N more"). Rows sort by student count, then by activity name. The card appears once a report uses an activity.
- Lists every active student alphabetically, including those with no selected photos yet.
- Each collapsible row shows the student, their Done tick, the activities and photo counts in their report, and any warning. Expanding the row shows the categorised activities where the student has tagged or selected photos, each with its category, the number of photos labelled "selected", a toggle to show untagged photos, and the photo grid.
- Selecting a photo that would break a rule is refused inline with the reason. A fourth photo asks for confirmation first.
- The header shows progress: Ready students, one-photo warnings, per-category counts, and Done.
- A dismissible notice lists students whose report photos disappeared when photos left their activities.
- "Export reports" opens a dialog to choose the student set, then a folder, then shows a summary listing imperfect students first.

### Browse students
- Searchable and sortable by name.
- Selecting a student shows their activity history with photo counts and thumbnails.

### Backups
- Reachable from the top navigation on every screen.
- Shows the backup folder path, a "Reveal folder" button, and a "Back up now" button.
- Lists the saved snapshots newest first with their date and size.
- Restoring asks for confirmation, explains that everything is replaced, notes that the current data is saved first, and then reloads the app.

### Add / edit screens
- Students: name, optional picture, active flag.
- Activities: name, optional description, optional picture, date, semester (required), category (optional).

### Empty states
- Every list and panel says plainly what is missing and offers the one next action: add the first student or activity, drop photos, make the first backup.
- Search and filters distinguish "nothing here yet" from "nothing matches".

### Keyboard shortcuts
- ⌘1 / ⌘2 / ⌘3 / ⌘4 go to Activities, Students, Reports, Backups.
- ⌘N opens the new-activity form on Activities and the new-student form on Students.
- ⌘F focuses the search box where one exists.
- M toggles "Only missing" on the activity screen when no text field has focus.
- Escape closes the open dialog.

### Window and identity
- The window remembers its last size and position and restores them on launch; a saved frame that no longer touches a connected display falls back to 1200×820 centred.
- The app is named "Photo Coverage" in the Dock, menu bar and install path. The bundle identifier stays `com.scottjenkins.checklist` so the database and permissions survive (ADR 0002).

### Opening
- The top bar appears immediately; the content area shows a plain "Loading…" until the first query returns.
- If activities exist with no semester, one dialog asks for the semester name before anything else is usable.
- When at least one activity exists, the app opens to Browse activities with a brief bottom toast to open the last-opened activity if it belongs to the selected semester (or any semester under "All semesters"); when zero activities exist, it shows the welcome screen.

## Build Slices

Each slice is independently runnable and leaves the app usable.

1. **Data foundation.** SQLite schema and Rust commands; activity screen wired to real data: roster, counts, coverage line, no-photo filter.
2. **Editing.** Create/edit students and activities, roster editing, last-opened activity as the default view.
3. **Browsing.** Browse activities grid with sorting, browse students with search and per-student history.
4. **Photos.** Drop, tag, thumbnails, broken-file state, reveal in Finder / copy to clipboard, Tag / Sort views and export.
5. **Polish.** Inactive students: hide from new rosters, keep history.
6. **Data safety.** Daily and manual snapshots in Documents, retention, in-app restore.
7. **Comfort.** Undo for photo removal, consistent empty states, keyboard shortcuts, window memory, app icon and name, coverage CSV, opening state.
8. **Semester reports.** Semesters and the selector, activity categories, per-student report selections with rules and warnings, Done ticks, progress, notices, and folder-per-student export.

## Technical Constraints

- Images reach the webview through the app's own `preview://` protocol: non-HEIC files are sent as they are, and HEIC is converted once through the platform decoder into a display-sized JPEG because WebKit cannot render the raw container. Photo files remain path references, never copies (ADR 0005).
- The conversion caches — one for display previews, one for face decoding — are derived and disposable. They are swept after 30 days; a pruned entry is regenerated on demand.
- Analysis starts after a short delay (900 ms) when an activity is first opened, so previews load before analysis competes for CPU and disk. Adding photos starts it immediately.
- "Last opened activity" is a single persisted setting (one key in the database, read on startup for the launch toast).
- The selected semester is one persisted setting: a semester id, or "all".
- Report selections are photo rows keyed by student and photo; their activity and semester are read through the photo, so an activity's semester change carries them along.
- Rust owns all reads and writes; the frontend treats query results as read-only projections.
