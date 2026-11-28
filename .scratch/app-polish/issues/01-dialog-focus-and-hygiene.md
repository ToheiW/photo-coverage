# 01: Dialog focus hygiene, non-dismissible modals, Semester menu Escape, and focus-visible styling

**What to build:** Make modals desktop-native by supporting a non-dismissible mode (used by the first-launch **Semester** migration prompt so it never shows a dead close button), moving focus into every modal on open, trapping `Tab` / `Shift+Tab` inside the dialog, and restoring focus to the triggering element on close. Also close the **Semester** picker menu on `Escape` and apply a unified accent `:focus-visible` ring across interactive controls (buttons, navigation pills, cards, checkboxes, and photo tiles).

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] A modal with `dismissible` set to `false` hides its close (`✕`) button and ignores backdrop clicks and `Escape`.
- [x] The **Semester** migration prompt uses the non-dismissible modal mode.
- [x] Opening any modal moves focus to the first focusable input or control inside the dialog (falling back to the dialog container), wraps `Tab` and `Shift+Tab` within the dialog, and restores focus to the previously focused element when closed.
- [x] Pressing `Escape` while the **Semester** menu is open closes the menu.
- [x] Interactive controls across the app share a consistent accent `:focus-visible` outline without adding focus rings on mouse clicks.
- [x] Component tests cover modal non-dismissible mode, focus trapping/restoration, and **Semester** menu `Escape` dismissal, and `npm run check` and `npm test` pass.
