# 04: Activity photo pile filters, Add photos picker, controlled tagger popover, and Roster links

**What to build:** Upgrade the activity tagging workflow with four ergonomic improvements:
1. Add an **"Add photos…"** multi-file image picker button in the Photos header alongside drag-and-drop.
2. Add photo pile filter pills with counts (`All`, `Untagged`, contextual `Has suggestions` when **Suggestion chips** exist, contextual `Missing files` when missing files exist). If an active contextual filter drops to zero, fall back to `All`; if clicking **"Show this photo"** in the **Queue tray** targets a photo hidden by the active filter, reset the filter to `All` before scrolling and flashing. Lightbox stepping follows the currently visible filtered pile.
3. Replace the uncontrolled photo tagger dropdown with a single-open controlled popover that closes on outside click or `Escape`, opens downward when there is insufficient room above, and shows an auto-focused inline name filter whenever the **Roster** has more than 8 students.
4. Make student names in the activity's **Roster** link to their student detail page.

**Blocked by:** 03: In-app photo lightbox for Photo pile, Student history, and Queue tray

**Status:** resolved

- [x] Clicking **"Add photos…"** opens a multi-file image picker and adds the chosen files to the activity's photo pile (and kicks off face analysis when applicable).
- [x] Photo pile filter pills display live counts; `Has suggestions` appears only when at least one **Suggestion chip** exists and `Missing files` appears only when at least one photo file is missing on disk.
- [x] Jumping from the **Queue tray** via **"Show this photo"** automatically resets the pile filter to `All` when the target photo is currently filtered out.
- [x] Opening a photo's tagger menu closes any other open tagger menu, and clicking outside or pressing `Escape` closes it.
- [x] The tagger menu chooses downward placement when near the top of the viewport and shows an auto-focused student search input only when the **Roster** exceeds 8 students.
- [x] Student names in the activity **Roster** navigate to each student's detail page.
- [x] Component tests cover pile filters, Queue tray filter reset, controlled tagger behaviour and search threshold, and `npm run check` and `npm test` pass.
