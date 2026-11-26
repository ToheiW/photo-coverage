# 08: Carry a photo's tagged children once

**What to build:** A photo's tagged children have one representation. The photo payload carries provenance only, and the front end derives the child id list from it, so ids and provenance cannot disagree. Tagging, untagging and undo behave exactly as before.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] The photo payload carries provenance keyed by child, not a separate id list
- [ ] The front end derives ids for tag toggles and undo from provenance
- [ ] Tagging, untagging, undo and the provenance mark behave identically
- [ ] Type check and production build pass
