# 03: Derive analysis progress from the photos, not a stored row

**What to build:** A job's progress has one owner. Progress is computed from the cursor photo and the activity's current photo count; the stored counters and every writer of them are deleted; the schema migration drops the columns so an existing database upgrades cleanly. The front end stops re-deciding completion. A job that finished before photos were added still restarts.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Job progress is computed in one place from the cursor and the current photo count
- [ ] Stored progress columns are removed from the job row, the schema and the migration; new databases are created without them
- [ ] The analysis starter and the worker loop no longer compute or write progress
- [ ] The restart rule for a finished job with newer photos is preserved against the derived numbers
- [ ] The front end trusts the job payload and no longer compares analysed counts with the loaded photo list
- [ ] Migration test: a populated database at the previous version migrates and keeps all rows and tags
- [ ] Behaviour tests: done when the cursor covers every photo; not done when a photo was added afterwards
