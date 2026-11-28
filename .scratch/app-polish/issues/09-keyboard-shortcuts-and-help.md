# 09: Review queue keyboard shortcuts and `?` Keyboard shortcuts modal

**What to build:** Make keyboard shortcuts fast and discoverable:
1. In the **Queue tray**, when a face is awaiting a decision, no dialog is open, and focus is not in a typing target, pressing `1`, `2`, or `3` accepts that candidate (and show subtle `1`–`3` keycap hints on the **Tag** buttons). Keep **Not** and **"Not on this roster"** click-only so a stray keystroke can never dismiss a face or drop its embedding.
2. Add a **Keyboard shortcuts** modal reachable by pressing `?` (outside inputs and open dialogs) or clicking a subtle `?` button beside the **Semester** menu in the top bar, listing all app shortcuts (`⌘1`–`⌘4`, `⌘N`, `⌘F`, `M`, lightbox `←`/`→`/`Space`/`Esc`, and **Review queue** `1`–`3`).

**Blocked by:** 01: Dialog focus hygiene, non-dismissible modals, Semester menu Escape, and focus-visible styling

**Status:** resolved

- [x] Pressing `1`, `2`, or `3` while a **Review queue** item is visible accepts the corresponding candidate (1-indexed), and each candidate's **Tag** button displays a subtle keycap hint.
- [x] `1`–`3` shortcuts do not fire while typing in an input/textarea/select, while a modal or lightbox (`[role="dialog"]`) is open, or while a face action is already in flight; **Not** and **"Not on this roster"** have no keyboard shortcuts.
- [x] Pressing `?` (outside typing targets and open dialogs) or clicking the top-bar `?` button opens the **Keyboard shortcuts** modal listing all navigation, search, roster, lightbox, and **Review queue** shortcuts.
- [x] Component tests cover `1`–`3` candidate acceptance, input/dialog guards, and `?` modal trigger/close, and `npm run check` and `npm test` pass.
