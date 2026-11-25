# Photo Coverage Tracker — Spec

## Purpose

Track which students have photos for each school activity so that gaps are easy to find. The point of the app is to answer "which activities are still missing students?" quickly.

Rust + SQLite (`src-tauri`) is the single source of truth for all data. TypeScript/Svelte only displays it and sends intents back to Rust. Single computer, single user: no accounts, no sync, no backup yet.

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
- Decoration only: never counted, never copied, never duplicated on disk. The app just remembers the path.
- A moved or missing file shows a broken thumbnail, not an error dialog.
- Clicking a photo reveals it in Finder or copies it to the clipboard.

## Screens and Behaviour

### Main view (activity screen)
- Opens to the last-opened activity by default.
- Checklist of roster rows: student name, picture, photo count, ticked state.
- Coverage line, e.g. "14 of 18 photographed".
- Filter to show only students with no photos yet.
- "Sync counts from tags" button: applies the higher-of rule to the whole roster and reports how many counts were raised. Manual only.
- The activity's photos are shown below the checklist.

### Coverage badge
- Appears wherever activities are listed, e.g. "14 of 18" or "4 missing".

### Browse activities
- Grid sorted by date by default.
- Sort options: by date, alphabetical, by number of missing students.

### Browse students
- Searchable and sortable by name.
- Selecting a student shows their activity history with photo counts and thumbnails.

### Add / edit screens
- Students: name, optional picture, active flag.
- Activities: name, optional description, optional picture, date.

## Build Slices

Each slice is independently runnable and leaves the app usable.

1. **Data foundation.** SQLite schema and Rust commands; activity screen wired to real data: roster, counts, coverage line, no-photo filter.
2. **Editing.** Create/edit students and activities, roster editing, last-opened activity as the default view.
3. **Browsing.** Browse activities grid with sorting, browse students with search and per-student history.
4. **Photos.** Drop, tag, thumbnails, broken-file state, reveal in Finder / copy to clipboard.
5. **Polish.** Inactive students: hide from new rosters, keep history.

## Technical Constraints

- Tauri's asset protocol must be enabled so the webview can display local file paths (`assetProtocol` allowlist / scope in `tauri.conf.json`). Thumbnails then point at the original file; nothing is copied.
- "Last opened activity" is a single persisted setting (one key in the database, read on startup).
- Rust owns all reads and writes; the frontend treats query results as read-only projections.
