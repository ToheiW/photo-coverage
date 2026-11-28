# 02: Auto-dismissing status notices and student face-matching error banners

**What to build:** Introduce a reusable dismissible status notice that auto-clears after ~5 seconds and includes an accessible `✕` close button, and wire it into transient confirmations on the Activity screen (sync counts from tags, **Coverage** CSV export), **Backups** screen (backup saved), and Student page (face-matching confirmations). Separate student face-matching errors from confirmation notices so failures (consent toggle, adding an **Enrolment face**, removing a reference, or **Forget face data**) render as persistent error banners rather than green notice text. Keep all error banners and **Report notices** persistent until manually dismissed or resolved.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Transient status notices automatically disappear after ~5 seconds, reset their timer when replaced by a new message, and can be dismissed early via an accessible `✕` button.
- [x] Sync-counts and **Coverage** export notices on an activity, **Backup** saved notices, and face-matching confirmations on a student's page all use the auto-dismissing notice pattern.
- [x] Face-matching errors on a student's page render as error banners (`.banner-error`) instead of green confirmation text and do not auto-dismiss.
- [x] **Report notices** and all error banners across the app remain persistent until explicitly dismissed or cleared by a subsequent successful action.
- [x] Component tests (using fake timers) cover auto-dismiss timing, manual dismissal, timer reset, and student face-matching error vs. confirmation rendering, and `npm run check` and `npm test` pass.
