# Local issue tracker

- Keep each feature in `.scratch/<feature>/`.
- Publish specs to `.scratch/<feature>/spec.md`.
- Publish each ticket to `.scratch/<feature>/issues/<NN>-<slug>.md`, starting at `01`.
- Fetch tickets by path or by number within the feature.
- Record triage state near the top of the ticket as `Status:`. Preserve `**Status:**` when updating a ticket that already uses it.
- Append discussion under `## Comments`.

## Wayfinder

Keep the map in `.scratch/<effort>/map.md` and child tickets in `.scratch/<effort>/issues/`. Record `Type:`, `Status:`, and any `Blocked by:` ticket numbers in each child ticket.

Claim the first open, unclaimed ticket whose blockers are resolved. Set `Status: claimed` before working. When done, add an `## Answer`, set `Status: resolved`, and link the answer from the map’s Decisions-so-far section.
