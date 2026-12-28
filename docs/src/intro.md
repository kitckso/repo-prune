<div align="center">

# repo-prune

**Find and delete build artifacts, node_modules, and caches across your repos — in a fast terminal
UI.**

</div>

![repo-prune demo](https://raw.githubusercontent.com/kitckso/repo-prune/main/assets/demo.gif)

`repo-prune` scans a directory tree for removable build output, dependency folders, and caches, then
lets you review their sizes, mark artifacts, and delete them from a keyboard-driven TUI. Detection
rules are inspired by [kondo](https://github.com/tbillington/kondo), and the interactive workflow is
inspired by [npkill](https://github.com/voidcosmos/npkill).

## Highlights

- **Fast parallel scan** with live progress, elapsed time, and warning reporting
- **Clear artifact table** with type, size, and modified date
- **Safe deletion** — `space` deletes immediately; `d` / `Delete` asks for confirmation; `--dry-run`
  previews
- **Multi-select** with marks, filtering with `/`, sorting by size/date/path/type with `s` / `S`
- **Broad ecosystem coverage** — Node, Rust, Python, JVM, Swift, Dart, Go, PHP, Terraform, iOS,
  C/C++, and more
- **Scriptable output** — `--list`, `--json`, `--type`, `--exclude`, and `--dry-run`
- **Background operations** — scanning and deletion run off the UI thread

## Quick start

```sh
cargo install --path .
repo-prune ~/code
```
