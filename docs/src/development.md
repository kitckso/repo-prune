# Development

```sh
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Module layout

| Module              | Responsibility                                                        |
| ------------------- | --------------------------------------------------------------------- |
| `src/artifacts.rs`  | Declarative artifact kinds and rules; single kind-query predicate     |
| `src/scan.rs`       | Parallel scanner, progress snapshots, background scan driver          |
| `src/session.rs`    | Pure session state: items, marks, view, deletion targets, freed space |
| `src/deletion.rs`   | Background deletion worker and structured outcomes                    |
| `src/controller.rs` | Terminal-free key handling, modal transitions, orchestration          |
| `src/tui.rs`        | Crossterm/ratatui rendering adapter                                   |
| `src/report.rs`     | `--list` text/JSON rendering                                          |
| `src/main.rs`       | CLI parsing and dispatch                                              |
| `src/util.rs`       | Size, duration, date, and JSON escaping helpers                       |

See `GLOSSARY.md` and `docs/adr/` for the domain vocabulary and design decisions.
