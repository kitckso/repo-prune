# 0002 — Artifact rules as declarative data

## Context

ADR-0001 chose a static rule table in `src/artifacts.rs` pairing each artifact kind with a
`fn(&Path) -> bool` matcher. In practice most matchers were one-line name checks, the kind listing
was maintained separately from the rules, and kind-query matching was repeated in scanning and the
TUI filter.

## Decision

Rules are data: a `Rule` holds an `ArtifactKind`, a `Name` (`OneOf` or `Prefix`), a list of required
`Check`s, and an optional list of any-of `Check`s (`ParentHas`, `ParentHasAny`, `ParentHasSuffix`,
`SelfHas`). First matching rule wins. `all_kinds()` derives the supported kind listing from `RULES`,
and `ArtifactKind::matches_query` is the single kind-query predicate used by scan filters and the
session view filter.

## Consequences

- Adding an ecosystem is a single rule entry; no per-kind matcher function or parallel list.
- Every rule is testable directly through `classify` with temporary fixtures.
- The vocabulary of context checks is closed; a new kind of marker needs a new `Check` variant
  rather than an arbitrary function.
