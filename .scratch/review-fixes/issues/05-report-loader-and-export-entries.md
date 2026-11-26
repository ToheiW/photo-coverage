# 05: One report-activity loader and self-contained export entries

**What to build:** The Reports overview and the selection guard can no longer disagree about which activities a report holds, because both read one grouped query. Report export carries each student's files and warnings together, so nothing is matched by position, and the student name is sanitised once.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] One grouped activity query serves the semester overview and the selection guard
- [ ] The guard keeps its current signature
- [ ] Export builds one entry per included student carrying both files and warnings
- [ ] The warnings-first ordering of the export summary is preserved
- [ ] The student name is sanitised once on the export path; filename rules are unchanged
- [ ] Tests: the overview and the guard name the same activities for the same fixture
- [ ] Tests: the export summary carries each student's own warnings
