# 05: Sort mode batch selection, lightbox zoom, and Reveal in Finder on export

**What to build:** Polish the activity **Sort** mode so exporting photos for one or more students is fast and clear: add a per-student **"Select all" / "Clear"** button on each group header, add a **"Clear"** button in the sticky export bar when photos are selected, add a subtle hover/focus-within zoom icon (and `Space` when focused) on each thumbnail to open the shared lightbox with in-place **Select / Selected ✓** toggling, and include a **"Reveal in Finder"** button in the export confirmation notice (using the auto-dismissing notice pattern).

**Blocked by:** 02: Auto-dismissing status notices and student face-matching error banners; 03: In-app photo lightbox for Photo pile, Student history, and Queue tray

**Status:** resolved

- [x] Each student group header (and the Untagged group) in **Sort** mode has a **"Select all"** button that switches to **"Clear"** once every photo in that group is selected.
- [x] The sticky export bar shows a **"Clear"** button whenever one or more photos are selected.
- [x] Clicking a **Sort** thumbnail still toggles selection; clicking the hover/focus-within zoom icon or pressing `Space` on a focused thumbnail opens the lightbox where **Select / Selected ✓** (`Space` / `Enter` or button) toggles that photo's export selection.
- [x] After exporting selected photos, the confirmation notice includes a **"Reveal in Finder"** button that opens the chosen destination folder.
- [x] Component tests cover group Select all/Clear, export bar Clear, lightbox selection toggling, and Reveal in Finder on export, and `npm run check` and `npm test` pass.
