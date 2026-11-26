# Spec — One module for coverage

Status: ready-for-agent
Date: 2026-11-26
Context: architecture review, candidate 3 ("Coverage is a rule with no module"), decisions settled in a grilling session.

## Problem Statement

"Photographed" means a roster row whose manual photo count is above zero. That sentence is written five times. The activity summary and the student history each hand-write the same two correlated count subqueries; the coverage export repeats the comparison in Rust; and the activity screen carries two readings of its own — the "only missing" filter tests for zero, and the optimistic update after editing a count re-filters the whole roster to overwrite the number the server sent.

The teacher sees coverage in the badge, the activity line, the grid sort and the exported spreadsheet. Because one rule is written in five places, a change to it can leave one reading behind, and nothing would notice: the summary and history queries live in a module with no tests.

## Solution

Name the rule once. A small coverage module owns the two count subqueries as one reusable fragment and the predicate that decides whether a row is photographed. The summary and the student history embed the fragment instead of copying it; the export calls the predicate instead of re-testing a number. On the activity screen, the roster the screen already holds becomes the single source for the coverage line and the only-missing filter, and the optimistic overwrite is deleted rather than maintained.

No visible change. The numbers, their names and the wire payload stay the same.

## User Stories

1. As a maintainer, I want the two count subqueries in one place, so that the summary and the student history cannot drift apart.
2. As a maintainer, I want the "above zero" comparison in one place, so that the export and the screen agree with the queries by construction.
3. As a maintainer, I want the coverage module to be a fragment and a predicate, not a value type, so that no method exists without a caller.
4. As a maintainer, I want the fragment to state which alias it correlates to, so that a caller cannot silently point it at the wrong table.
5. As a maintainer, I want the fragment's column order to stay fixed, so that the existing row mapping keeps reading the two counts by position.
6. As a maintainer, I want the student history query to stop repeating the summary's subqueries, so that one place answers "how covered is this activity".
7. As a maintainer, I want the coverage export to ask the module whether a row is photographed, so that a rule change reaches the spreadsheet.
8. As a maintainer, I want the activity screen to derive coverage from the roster it already loads, so that the screen has one source rather than a counter and a list that must be kept in step.
9. As a maintainer, I want the only-missing filter and the coverage line to share one helper, so that "missing" cannot mean two different things on one screen.
10. As a maintainer, I want the optimistic overwrite removed, so that editing a count becomes a single assignment and a single re-render.
11. As a reviewer, I want the wire models untouched, so that the grid, the badges and the student pages need no review.
12. As a reviewer, I want no schema change and no new setting, so that an installed build keeps its database untouched.
13. As a reviewer, I want the change to be small and mechanical, so that the risk is proportional to the payoff.
14. As a test author, I want one test that runs the fragment against a real database, so that a broken correlation or a wrong column order is caught.
15. As a test author, I want that test to assert the predicate's boundary, so that zero is never photographed and a positive count always is.
16. As the teacher, I want the same "X of Y photographed" line and the same badge numbers after this change, so that an internal cleanup is invisible to me.
17. As the teacher, I want the only-missing filter to keep hiding exactly the rows I have photographed, so that my daily workflow does not change.
18. As the teacher, I want the count I type to update the line immediately, so that the removal of the optimistic overwrite is not felt as a slowdown.
19. As the teacher, I want the exported coverage spreadsheet to keep the same yes/no answers, so that files I already keep stay comparable.
20. As the teacher, I want the activity grid's "most missing students" sort to keep working, so that the grid can keep using the summary payload.

## Implementation Decisions

### Module shape

A new **coverage module** exposes exactly two things:

- A **count fragment** that returns the SQL for the two correlated subqueries — roster size, and roster rows with a count above zero — correlated to an activities alias supplied by the caller. It is a function of the alias rather than a constant so the correlation is explicit at the call site.
- A **predicate** that answers whether a photo count is above zero.

It deliberately has no coverage value type. Every Rust caller either reads the two counts to project them onto the wire or asks the predicate; a value with `missing()` or `percent()` would have no caller, since the missing arithmetic and the percentage are display concerns that live in the screen.

### Call sites

- The **activity summary query** embeds the fragment and keeps its existing column order: roster count, then photographed count. The row mapping is unchanged.
- The **student history query** embeds the same fragment, replacing its own copy of the two subqueries.
- The **coverage export** asks the predicate instead of comparing the count itself.

### Activity screen

The screen already loads the full roster with each row's count. That roster becomes the source for the coverage line and the only-missing filter, through one shared helper mirroring the Rust predicate. Editing a count writes the row and nothing else; the previous re-filter of the whole roster and the assignment back onto the summary payload are deleted.

The wire payload does not change. Other screens — the grid, the badges, the student page — keep reading the summary counts.

### Boundaries

- No schema change, no migration, no new command, no new response field.
- The wording "X of Y photographed", the badge format and the spreadsheet columns are untouched.
- The coverage module does not own display arithmetic; `missing` and `percent` stay where they are shown.

## Testing Decisions

### Seams

No new seam is introduced. The coverage module's fragment and predicate are tested directly against the existing in-memory database seam that the data layer's tests already use, and the screen is the same screen — only its source of two numbers changes.

The command layer stays untested, as before; the fragment is the part that can break silently, so it is the part that gets a test.

### What makes a good test

Assert observable outcomes through the real query path: seed students, roster rows and counts, run a query built from the fragment, and read the two numbers. Do not test the fragment's text. The predicate test asserts the boundary, not the implementation.

### Prior art

The data layer's existing tests: an in-memory database with foreign keys on, a handful of fixture helpers, then one behaviour-shaped assertion.

### What is tested

- The fragment produces the right roster size and the right photographed count for a mixed roster, including a row with a count above one counting once.
- The predicate treats zero as not photographed and any positive count as photographed.

### What is not tested

The command layer's projection, the screen and the export file, matching today's posture. The screen change is verified by looking at it.

## Out of Scope

- Any change to the wire payload or its field names; a coverage object instead of two flat counts was considered and rejected.
- A coverage value type with `missing()` or `percent()`; it has no caller.
- Changing the Coverage wording, the badge format, the CSV columns, or the grid sort.
- Adding a frontend test framework.
- The other architecture-review candidates: the command-layer split, the activity screen module, the name sanitiser.
- Performance work. The query shape is unchanged; this is not an optimisation.

## Further Notes

- **Acceptance bar:** the same numbers on the activity line, the badge and the grid; the only-missing filter behaves identically; typing a count updates the line immediately; `cargo test` passes.
- **Honest scope:** this is a small candidate. It removes three server-side copies and two front-end predicates and deletes an optimistic overwrite; it does not introduce a deep type. Recording that here so nobody looks for more.
- **One accepted asymmetry:** the activity screen derives from the roster it loads, while the grid reads the summary payload. Both come from the same read, so they agree on load, and the screen is the only place where a count changes.
- **No documentation change:** the domain glossary already defines Coverage and Photographed; no new term is introduced and no ADR is invalidated.
