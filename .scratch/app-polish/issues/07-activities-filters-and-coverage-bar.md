# 07: Activities search, Category filter, slim Coverage bars, and dimmed Semester switching

**What to build:** Upgrade the **Activities** screen with `⌘F` search (matching both activity name and description), a **Category** filter (`All`, `English`, `IB`, `Art`, `No report category`), a slim **Coverage** progress bar on each Activity card matching the activity detail screen, and a softly dimmed reload state when switching **Semesters** so the grid stays visible instead of flashing `Loading…`.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A search input (focused and selected by `⌘F` when no dialog is open) filters activities by name and description (case-insensitive).
- [x] A **Category** filter lets the teacher filter to `All`, `English`, `IB`, `Art`, or `No report category`, working cleanly alongside search and sort.
- [x] Each Activity card displays a slim **Coverage** bar reflecting `photographedCount / rosterCount` (empty bar when the **Roster** is empty).
- [x] Switching **Semesters** after the initial load keeps the current list visible with subtle reduced opacity and `aria-busy="true"` until the new **Semester**'s activities arrive, instead of replacing the page with `Loading…`.
- [x] Component tests cover search, **Category** filtering, **Coverage** bar rendering, and dimmed **Semester** reload, and `npm run check` and `npm test` pass.
