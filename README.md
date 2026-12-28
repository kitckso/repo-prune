<div align="center">

# repo-prune

**Find and delete build artifacts, node_modules, and caches across your repos — in a fast terminal
UI.**

[![CI](https://github.com/kitckso/repo-prune/actions/workflows/ci.yml/badge.svg)](https://github.com/kitckso/repo-prune/actions/workflows/ci.yml)
[![Crates.io](https://img.shields.io/crates/v/repo-prune)](https://crates.io/crates/repo-prune)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](https://opensource.org/licenses/MIT)
[![Docs](https://img.shields.io/badge/docs-repo--prune-3fb950.svg)](https://kitckso.github.io/repo-prune/docs/)
[![Rust](https://img.shields.io/badge/rust-1.88+-dea584.svg)](https://www.rust-lang.org)

</div>

![repo-prune hero banner](./assets/hero.webp)

An interactive terminal UI (inspired by [npkill](https://github.com/voidcosmos/npkill)) for finding
and deleting build artifacts, dependency folders, and caches across your projects. Artifact
detection is inspired by [kondo](https://github.com/tbillington/kondo) and covers Node, Rust,
Python, JVM, Swift, Dart, Go, PHP, Terraform, iOS, and more.

![repo-prune TUI demo](./assets/demo.gif)

_Mark artifacts with `m`, review a deletion with `d`, delete immediately with `space`, and filter
with `/`. [Static screenshot](./assets/demo.png)._

## Features

- Fast parallel scan of a directory tree (defaults to the current directory), with live progress
  (directories scanned, artifacts found, bytes, elapsed time) while it runs
- Shows every artifact with its type, size, and last-modified date, plus how long the scan took
- Select a row and press **space** to delete it immediately (no confirmation)
- Mark multiple rows with **m**, then **space** deletes the visible marked set immediately
- Use **d** / **Delete** for a confirmation dialog before deleting
- Filter with **/**, cycle sorting with **s**, rescan with **r**
- Non-interactive `--list` and `--json` output for scripts
- Direct `--delete` mode for scripts (requires `--yes`; combine with `--dry-run` to preview)
- Dry-run and type filters
- Git-aware scanning: artifacts committed/tracked in git are skipped by default (`--include-tracked`
  includes them)

## Install

```sh
cargo install repo-prune
# or from source
cargo install --path .
```

## Usage

```text
repo-prune [OPTIONS] [PATH]

Options:
  -t, --type <TYPES>      Only include these artifact types or categories (comma separated, repeatable)
  -l, --list              List artifacts instead of opening the TUI
      --json              Print the list as JSON (use with --list)
  -y, --yes               Delete without asking for confirmation
      --dry-run           Show what would be deleted without removing anything
      --max-depth <N>     Maximum depth to scan below the given directory
      --exclude <GLOB>    Directory name patterns to skip, supports `*` and `?` (repeatable)
      --include-tracked   Also include artifacts tracked by git (skipped by default; always confirm)
      --sort <FIELD>      Sort --list output: size, date, path, or type (default: size)
      --reverse           Reverse the --list sort order
      --list-types        Print all supported artifact types and exit
  -h, --help              Print help
  -V, --version           Print version
```

Examples:

```sh
repo-prune                          # scan current directory
repo-prune ~/code --type rust-target
repo-prune . --list --json          # scriptable output
repo-prune . --dry-run              # TUI walkthrough without deleting
repo-prune . --type python,node     # only Python/Node artifacts
repo-prune ~/code --include-tracked # also offer committed artifacts for deletion
repo-prune ~/code --delete --dry-run # preview non-interactive deletion
repo-prune ~/code --delete --yes     # delete non-interactively (refuses protected git artifacts)
repo-prune ~/code --delete --yes --force # also delete artifacts not ignored by git
```

### Git-tracked artifacts

Vendored dependencies and checked-in build output happen. To keep them out of deletion by accident,
`repo-prune` skips any artifact directory that contains files tracked by git:

- **Skipped by default** — if a candidate artifact contains at least one file in the git index
  (committed or staged), it is not listed for deletion.
- **Confirmation required for risky artifacts** — a git-tracked artifact included via
  `--include-tracked`, or any artifact **not ignored by git** inside a git repository, always
  opens the confirmation dialog in the TUI — even when Space is pressed or `--yes` is set. In
  `--delete` mode they are refused unless `--force` is passed.
- **Untracked artifacts still show** — normal generated `node_modules`, `target`, caches, and other
  ignored/untracked directories appear as usual.
- **Outside git** — directories not inside a git work tree are never skipped.
- **Visible accounting** — skipped artifacts are counted in the scan summary and TUI header (e.g.
  `1 git-tracked skipped`), so hidden entries are never silent.
- **Override** — pass `--include-tracked` to include git-tracked artifacts when you really do want
  to remove committed output.

```sh
repo-prune ~/code                    # git-tracked artifacts are skipped
repo-prune ~/code --include-tracked  # include them too
repo-prune ~/code --list --json      # skipped count appears on stderr summary
```

The check runs `git ls-files` only for candidate artifact directories inside a git work tree. If
`git` is not installed, nothing is skipped.

### TUI keys

| Key                        | Action                                                                                             |
| -------------------------- | -------------------------------------------------------------------------------------------------- |
| `↑` / `↓` or `k` / `j`     | Move cursor                                                                                        |
| `PgUp` / `PgDn`, `g` / `G` | Page / jump to top or bottom                                                                       |
| `space`                    | Delete immediately: highlighted artifact, or the visible marked set if any visible rows are marked |
| `d` / `Delete`             | Same deletion, but ask for confirmation first                                                      |
| `m` / `Tab`                | Toggle mark on highlighted row                                                                     |
| `a`                        | Mark all visible rows (or unmark all)                                                              |
| `/`                        | Filter by path, type, or category                                                                  |
| `s`                        | Cycle sort field: size, path, type, date                                                           |
| `S`                        | Toggle sort direction (ascending / descending)                                                     |
| `r`                        | Rescan                                                                                             |
| `Esc`                      | Clear filter and marks (or quit when nothing is active)                                            |
| `q`                        | Quit                                                                                               |

`space` deletes without a dialog. `d` / `Delete` (or `--yes` to skip confirmations for those) opens
a confirmation dialog: press `y` to delete, `n` or `Esc` to cancel. Artifacts that are git-tracked,
or not ignored by git inside a git repository, always require confirmation.

## Supported artifacts

Run `repo-prune --list-types` for the full list. Detection rules live in `src/artifacts.rs`; some
names are only treated as artifacts when a nearby project file confirms them (for example `target`
needs a `Cargo.toml`, `dist` needs a `package.json`, `vendor` needs `go.mod` or `composer.json`).

Includes everything [kondo](https://github.com/tbillington/kondo) covers, plus extra web, mobile,
Python, and C/C++ caches.

| Ecosystem        | Artifacts                                                                                                                                                   |
| ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Node / Web       | `node_modules`, `.next`, `.nuxt`, `.svelte-kit`, `.astro`, `.turbo`, `.parcel-cache`, `.angular`, `.expo`, `.metro`, `dist`, `build`, `coverage`            |
| Rust             | `target`, `.xwin-cache`                                                                                                                                     |
| Python / Jupyter | `__pycache__`, `.venv`/`venv`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.tox`, `.nox`, `.pixi`, `__pypackages__`, `*.egg-info`, `.ipynb_checkpoints` |
| JVM              | `build`, `.gradle`, `target` (Maven/sbt), `project/target`                                                                                                  |
| C / C++          | `cmake-build-*`, CMake `build`, `out`, `build-*`, `.cache/clangd`                                                                                           |
| Dart / Flutter   | `.dart_tool`, `build`, `linux/flutter/ephemeral`, `windows/flutter/ephemeral`                                                                               |
| iOS / Swift      | `.build`, `.swiftpm`, `Pods`, `ios/.symlinks`, Xcode `DerivedData` / `build`                                                                                |
| Android          | `android/build`, `android/.gradle`, `.cxx`                                                                                                                  |
| Go / PHP         | `vendor` (gated by `go.mod` / `composer.json`)                                                                                                              |
| Terraform        | `.terraform`                                                                                                                                                |
| Haskell          | `.stack-work`, `dist-newstyle`                                                                                                                              |
| Elixir           | `_build`, `.elixir-tools`, `.elixir_ls`, `.lexical`                                                                                                         |
| Zig / Godot      | `zig-cache`, `.zig-cache`, `zig-out`, `.godot`                                                                                                              |
| .NET             | `bin`, `obj`                                                                                                                                                |
| Unity            | `Library`, `Temp`, `Obj`, `Logs`, `MemoryCaptures`, `Build`, `Builds`                                                                                       |
| Unreal           | `Binaries`, `Build`, `Saved`, `DerivedDataCache`, `Intermediate`                                                                                            |

Run `repo-prune --list-types` for the full list, or see the [artifact list](docs/src/artifacts.md).

### Adding a new artifact

1. Add a `kind!(...)` entry in `src/artifacts.rs`.
2. Add a `Rule` entry to `RULES` with a name pattern and any project-marker checks.
3. Add a test or check it with `repo-prune --list .`.

`--list-types` and type filtering are derived from `RULES`, so there is no second list to maintain.

## How it works

- Scanning walks directories in parallel with rayon and builds a scan in a background thread so the
  TUI shows live progress and elapsed time. Artifact directories are detected before descending, so
  nested artifacts are counted once as the outer directory.
- Sizes are computed by summing regular files without following symlinks.
- Deletion uses `remove_dir_all`; the freed size is calculated before removal.

## Development

```sh
cargo test
cargo clippy --all-targets
cargo build --release
```

## Contributing

Issues and pull requests are welcome. Please run `cargo fmt`, `cargo clippy --all-targets`, and
`cargo test` before opening a PR.

## License

MIT — see [LICENSE](./LICENSE).
