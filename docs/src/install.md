# Installation

## From source

Requires a Rust toolchain (stable).

```sh
git clone https://github.com/kitckso/repo-prune.git
cd repo-prune
cargo install --path .
```

This installs the `repo-prune` binary into Cargo's binary directory (usually `~/.cargo/bin`).

## Run without installing

```sh
cargo run --release -- ~/code
```

## From Crates.io

Once published:

```sh
cargo install repo-prune
```
