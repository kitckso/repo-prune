# Changelog

## 0.2.0 (unreleased)

- **Breaking:** sizes are now hardlink-aware. The existing `size` / `size_human` values (TUI,
  `--list`, and `--json`) changed meaning: they used to be the artifact's total size and are now
  the bytes freed by deleting that artifact alone. Bytes hardlinked from outside an artifact
  (e.g. a pnpm/bun global store) are reported separately as shared (`+X shared` in the TUI and
  `--list`, new `shared_bytes` field in `--json`), so scripts reading `size` will see smaller
  numbers for such artifacts; `size + shared_bytes` is the deduplicated logical size. Marked
  totals and post-deletion figures account for links held by other artifacts without a rescan.
  Windows keeps the previous behaviour (`shared_bytes` is always 0 there).
- The TUI header reports marks hidden by the active filter, and non-interactive `--delete` /
  `--dry-run` lines show `(+X shared)` beside each artifact's freed size.

## 0.1.0

- Initial release.
- Interactive TUI for scanning and deleting build artifacts, dependency folders, and caches.
- Parallel background scanning with live progress, elapsed time, and warning reporting.
- Broad artifact coverage across Node, Rust, Python, JVM, Swift, Dart, Go, PHP, Terraform, iOS, and
  C/C++.
- Background deletion with confirmation dialog, dry-run mode, filtering, sorting, marks, and rescan.
- Non-interactive `--list` and JSON output with type filters and glob excludes.
