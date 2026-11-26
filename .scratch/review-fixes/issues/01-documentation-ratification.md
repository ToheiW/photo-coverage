# 01: Ratify the accepted behaviour in the product docs

**What to build:** A reader opening the repository finds one story. The product spec describes the chosen-activities card, the preview protocol, the disposable decode caches, the analysis kickoff delay and the refusal vocabulary; the glossary names the card; and two separate ADRs record the two hard-to-reverse decisions. The historical feature specs stay as history.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Product spec's Reports section describes the card: one row per activity selected that semester, the number of children, names summarised, sorted by participation, hidden when nothing is selected
- [ ] Product spec's technical constraints replace the asset-protocol mandate with the app's own preview protocol, allow disposable decode caches while photo files remain path references, and note the deliberate kickoff delay
- [ ] Product spec notes that product refusals are surfaced verbatim and database failures pass through unchanged
- [ ] Glossary gains the *Chosen activities* term, with the avoided synonyms listed
- [ ] An ADR records serving every image through the app's own protocol, why no per-request path validation is added, and what would force a revisit
- [ ] A second, separate ADR records deriving analysis progress from the cursor and photo count, including the cost of dropping the stored columns
- [ ] The four historical feature specs are unmodified
