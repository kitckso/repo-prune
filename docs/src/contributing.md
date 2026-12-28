# Contributing

Issues and pull requests are welcome.

Before opening a PR:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Please add tests for behavior changes and update the README or docs when adding a new artifact type
or CLI option.
