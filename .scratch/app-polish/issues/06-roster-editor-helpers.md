# 06: Roster editor search and additive Select all active

**What to build:** Add quick selection helpers inside the **Roster** editor modal: an inline name search input to filter students, an additive **"Select all active"** button that selects every active student without unchecking any inactive student already on the activity's **Roster** (so past photo counts are never accidentally dropped), and a **"Clear"** button to uncheck all students.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Typing in the **Roster** editor search box filters the visible student list by name (case-insensitive) without altering selections of hidden students.
- [x] Clicking **"Select all active"** adds every active student to the selection while preserving any inactive student already checked on this **Roster**.
- [x] Clicking **"Clear"** unchecks all students in the selection.
- [x] The selected count reflects total selected students (even when a search filter is active) and saves accurately.
- [x] Component tests cover search filtering, additive Select all active with an inactive roster member present, and Clear, and `npm run check` and `npm test` pass.
