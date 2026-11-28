# 03: In-app photo lightbox for Photo pile, Student history, and Queue tray

**What to build:** Create a reusable portal-rendered in-app photo lightbox (`role="dialog"`) that displays a full-resolution photo with filename, position indicator (e.g. "3 of 24"), previous/next stepping (`←` / `→` keys and buttons), `Escape` and backdrop close, **Reveal in Finder**, and **Copy**, plus optional face box overlay, optional read-only tag summary, and optional selection toggle support (for later integration with **Reports** and **Sort**). Wire it into three places: clicking a thumbnail in an activity's photo pile (keeping the hover **Reveal** chip for Finder), clicking a thumbnail in a student's activity history, and clicking the preview frame in the **Queue tray** (rendering the candidate's face box on the full frame).

**Blocked by:** 01: Dialog focus hygiene, non-dismissible modals, Semester menu Escape, and focus-visible styling

**Status:** resolved

- [x] Clicking a photo thumbnail in the activity photo pile opens the lightbox at that photo with a read-only summary of tagged students in the footer; the hover **Reveal** chip still opens Finder directly.
- [x] Clicking a photo thumbnail in a student's activity history opens the lightbox stepping through that activity's photos for the student.
- [x] Clicking the preview frame in the **Queue tray** opens the lightbox displaying the full photo with the candidate face box drawn at its normalized coordinates.
- [x] Inside the lightbox, `←` and `→` (and prev/next buttons) step through the photo list, `Escape` or backdrop click closes the viewer, and **Reveal in Finder** and **Copy** work (showing brief "Copied" feedback).
- [x] The lightbox supports optional selection state and toggle callback (`Space` / `Enter` and a **Select / Selected ✓** button) ready for **Reports** and **Sort**.
- [x] While the lightbox is open, background global shortcuts do not fire, and focus is trapped and restored on close.
- [x] Component tests cover lightbox navigation, keyboard shortcuts, face box overlay, Reveal/Copy, and integration triggers, and `npm run check` and `npm test` pass.
