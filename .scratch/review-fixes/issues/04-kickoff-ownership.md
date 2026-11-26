# 04: Give the pending analysis kickoff an owner

**What to build:** Leaving an activity within the kickoff delay starts nothing. The activity module stores the pending timer and cancels it on disposal, and the kickoff does nothing once disposed, including the add-photos path. A job already running is untouched and continues, so resumable analysis still works; only observation stops. The first-open delay stays, and add-photos stays immediate.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] The pending kickoff timer is owned by the module and cleared on disposal
- [ ] The kickoff returns immediately after disposal, for both the first-open and add-photos paths
- [ ] A job already running keeps running after the screen closes and is picked up on the next open
- [ ] Polling stops on disposal
- [ ] The first-open delay is unchanged; add-photos is unchanged
- [ ] Type check and production build pass
