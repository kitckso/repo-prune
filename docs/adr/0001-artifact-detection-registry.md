# 0001 — Artifact detection via a static rule registry

## Context

The tool needs to recognize many kinds of generated directories (Node, Rust, Python, JVM, iOS, Go,
PHP, Terraform, ...) and should be easy to extend as new ecosystems appear (inspired by kondo).
Name-only matching is fast but risks false positives (`target`, `build`, `vendor`, `dist` can be
source directories).

## Decision

Detection is a static table of rules in `src/artifacts.rs`. Each rule pairs an `ArtifactKind` with a
`fn(&Path) -> bool` matcher. Matchers may inspect the directory path and its immediate parent or
contents (project markers such as `Cargo.toml`, `package.json`, `go.mod`, `pyvenv.cfg`). The scanner
checks rules before descending, so a matched artifact is never traversed further and nested
artifacts are counted once as the outer directory. Type filtering accepts kind ids or categories.

## Consequences

- Adding an ecosystem is a small, self-contained change in one file.
- Scanning avoids traversing huge artifact trees twice and prevents double-counting.
- Parent-context checks reduce false positives at the cost of missing artifacts whose project marker
  is absent or located elsewhere.
