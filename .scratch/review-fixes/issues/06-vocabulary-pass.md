# 06: Use the glossary's words in code

**What to build:** Reading the code teaches the same vocabulary as the glossary. The report activity row, the reference gallery (including its command) and the photographed state in the activity screen all use the canonical words, in one atomic change across Rust, wire and front end. Visible labels do not change.

**Blocked by:** 03, 05

**Status:** ready-for-agent

- [ ] The report activity row is named after the glossary term, using the existing row-suffix convention; the exported wire type keeps its name
- [ ] The reference gallery is renamed in the face domain, on the wire command, and in the front end and student page
- [ ] Activity-screen class names use photographed wording; visible aria-labels are unchanged
- [ ] No partially renamed identifier or command survives
- [ ] Rust suite, type check and production build pass
