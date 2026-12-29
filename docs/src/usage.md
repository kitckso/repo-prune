# Usage

```text
repo-prune [OPTIONS] [PATH]
```

`PATH` defaults to the current directory.

## Options

| Option               | Description                                                               |
| -------------------- | ------------------------------------------------------------------------- |
| `-t, --type <TYPES>` | Only include artifact types or categories (comma separated, repeatable)   |
| `-l, --list`         | List artifacts instead of opening the TUI                                 |
| `--delete`           | Delete without the TUI (requires `--yes`, or `--dry-run` preview)  |
| `--force`            | With `--delete`, also delete artifacts that require confirmation    |
| `--json`             | Print the list as JSON (use with `--list`)                                |
| `-y, --yes`          | Delete without asking for confirmation (`d` / `Delete`)                   |
| `--dry-run`          | Show what would be deleted without removing anything                      |
| `--max-depth <N>`    | Maximum depth to scan below the given directory                           |
| `--exclude <GLOB>`   | Directory name patterns to skip, supports `*` and `?` (repeatable)        |
| `--include-tracked`  | Also include git-tracked artifacts (skipped by default; always confirm)  |
| `--sort <FIELD>`     | Sort `--list` output: `size`, `date`, `path`, or `type` (default: `size`) |
| `--reverse`          | Reverse the `--list` sort order                                           |
| `--list-types`       | Print all supported artifact types and exit                               |

## TUI keys

| Key                        | Action                                                              |
| -------------------------- | ------------------------------------------------------------------- |
| `↑` / `↓` or `k` / `j`     | Move cursor                                                         |
| `PgUp` / `PgDn`, `g` / `G` | Page / jump to top or bottom                                        |
| `space`                    | Delete immediately: highlighted artifact, or the visible marked set |
| `d` / `Delete`             | Delete with confirmation dialog                                     |
| `m` / `Tab`                | Toggle mark on highlighted row                                      |
| `a`                        | Mark all visible rows (or unmark all)                               |
| `/`                        | Filter by path, type, or category                                   |
| `s`                        | Cycle sort field: size, path, type, date                            |
| `S`                        | Toggle sort direction (ascending / descending)                      |
| `r`                        | Rescan                                                              |
| `Esc`                      | Clear filter and marks (or quit when nothing is active)             |
| `q`                        | Quit                                                                |

Marks hidden by an active filter are not deletion targets, and the header reports how many marks are
hidden. Deleting reruns in the background so the table stays responsive.

`space` deletes without a dialog, except for risky git artifacts: anything included via
`--include-tracked`, or any artifact not ignored by git inside a git repository, always opens the
confirmation dialog (even with `--yes`).

## Examples

```sh
repo-prune                          # scan current directory
repo-prune ~/code --type rust-target
repo-prune . --list --json          # scriptable output
repo-prune . --dry-run              # TUI walkthrough without deleting
repo-prune . --type python,node     # only Python/Node artifacts
repo-prune ~/code --exclude 'build-*' --exclude dist
repo-prune ~/code --delete --dry-run # preview non-interactive deletion
repo-prune ~/code --delete --yes     # delete non-interactively (refuses protected git artifacts)
repo-prune ~/code --delete --yes --force # also delete artifacts not ignored by git
```
