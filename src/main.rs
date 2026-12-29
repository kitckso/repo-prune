mod artifacts;
mod controller;
mod deletion;
mod hardlinks;
mod report;
mod scan;
mod session;
mod tui;
mod util;

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use anyhow::{bail, Result};
use clap::Parser;

use crate::deletion::{DeletionRun, DeletionStatus, DeletionTarget};
use crate::hardlinks::combined_freed;
use crate::scan::{Found, ScanOptions, ScanOutcome, ScanRun};
use crate::session::Sort;
use crate::util::{human_duration, human_size};

#[derive(Parser, Debug)]
#[command(
    name = "repo-prune",
    version,
    about = "Find and delete build artifacts, node_modules and caches across your repos",
    long_about = None
)]
struct Cli {
    /// Directory to scan (defaults to the current directory)
    path: Option<PathBuf>,

    /// Only include these artifact types or categories (comma separated, repeatable)
    #[arg(short = 't', long = "type", value_delimiter = ',', action = clap::ArgAction::Append)]
    types: Vec<String>,

    /// List artifacts instead of opening the TUI
    #[arg(short = 'l', long)]
    list: bool,

    /// Delete matched artifacts without opening the TUI (requires --yes or --dry-run)
    #[arg(long)]
    delete: bool,

    /// In --delete mode, also delete artifacts that would normally require confirmation
    #[arg(long, requires = "delete")]
    force: bool,

    /// Print the list as JSON (use with --list)
    #[arg(long)]
    json: bool,

    /// Delete without asking for confirmation
    #[arg(short = 'y', long)]
    yes: bool,

    /// Show what would be deleted without removing anything
    #[arg(long)]
    dry_run: bool,

    /// Maximum depth to scan below the given directory
    #[arg(long)]
    max_depth: Option<usize>,

    /// Directory names to skip (glob patterns like `build-*`, repeatable)
    #[arg(long, action = clap::ArgAction::Append)]
    exclude: Vec<String>,

    /// Also include artifacts tracked by git (skipped by default)
    #[arg(long)]
    include_tracked: bool,

    /// Sort order for --list: size, date, path, or type
    #[arg(long, value_parser = ["size", "date", "path", "type"], default_value = "size")]
    sort: String,

    /// Reverse the --list sort order
    #[arg(long)]
    reverse: bool,

    /// Print all supported artifact types and exit
    #[arg(long)]
    list_types: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    if cli.list_types {
        print!("{}", report::render_types());
        return Ok(());
    }

    validate_cli(&cli)?;

    let root = match cli.path {
        Some(p) => p,
        None => std::env::current_dir()?,
    };
    if !root.exists() {
        bail!("path does not exist: {}", root.display());
    }
    let root = root.canonicalize().unwrap_or(root);

    let opts = ScanOptions {
        max_depth: cli.max_depth,
        exclude: cli.exclude.clone(),
        include_tracked: cli.include_tracked,
        types: cli.types.iter().map(|t| t.to_ascii_lowercase()).collect(),
    };

    if !cli.list
        && !cli.delete
        && !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal())
    {
        bail!(
            "the interactive TUI needs a terminal; use --list or --delete for non-interactive output"
        );
    }

    if cli.list || cli.delete {
        let sort: Sort = cli.sort.parse().map_err(|e: String| anyhow::anyhow!(e))?;
        let desc = if cli.reverse {
            !sort.natural_desc()
        } else {
            sort.natural_desc()
        };
        let ScanOutcome {
            mut found,
            elapsed,
            dirs,
            warnings,
            warning_sample,
            tracked_skipped,
        } = scan_with_report(&root, &opts)?;
        sort.sort_found(&mut found, desc);
        if cli.delete {
            return run_delete(&found, cli.dry_run, cli.force);
        }
        let result = report::ListResult {
            root: &root,
            found: &found,
            elapsed,
            dirs,
            warnings,
            tracked_skipped,
        };
        eprintln!("{}", result.summary());
        if warnings > 0 {
            if let Some(sample) = warning_sample {
                eprintln!("Warning: some paths could not be read (first: {sample})");
            }
        }
        println!("{}", result.render(cli.json));
        return Ok(());
    }

    tui::run_tui(root, opts, cli.dry_run, cli.yes)?;
    Ok(())
}

fn validate_cli(cli: &Cli) -> Result<()> {
    if cli.json && !cli.list {
        bail!("--json requires --list");
    }
    if cli.list && cli.delete {
        bail!("--list and --delete cannot be used together");
    }
    if cli.delete && !cli.dry_run && !cli.yes {
        bail!("--delete requires --yes (or use --dry-run to preview)");
    }
    Ok(())
}

fn delete_size_text(found: &Found) -> String {
    if found.shared_bytes > 0 {
        format!(
            "{} (+{} shared)",
            human_size(found.size),
            human_size(found.shared_bytes)
        )
    } else {
        human_size(found.size)
    }
}

fn run_delete(found: &[Found], dry_run: bool, force: bool) -> Result<()> {
    if found.is_empty() {
        println!("No removable artifacts found.");
        return Ok(());
    }
    let protected: Vec<&Found> = found.iter().filter(|f| f.requires_confirm).collect();
    if !dry_run && !protected.is_empty() && !force {
        for f in &protected {
            eprintln!("protected: {} (not ignored by git)", f.path.display());
        }
        bail!(
            "{} artifact(s) are not ignored by git and require confirmation; pass --force to delete them non-interactively",
            protected.len()
        );
    }
    if dry_run {
        let total = combined_freed(found.iter());
        for f in found {
            println!(
                "would delete {:<10} {}",
                delete_size_text(f),
                f.path.display()
            );
        }
        println!(
            "Dry run: would free {} from {} artifact{}",
            human_size(total),
            found.len(),
            if found.len() == 1 { "" } else { "s" }
        );
        return Ok(());
    }

    let targets: Vec<DeletionTarget> = found
        .iter()
        .enumerate()
        .map(|(index, f)| DeletionTarget {
            index,
            path: f.path.clone(),
            size: f.size,
            shared_inodes: f.shared_inodes.clone(),
            requires_confirm: f.requires_confirm,
        })
        .collect();
    let mut run = DeletionRun::start(targets);
    let show = std::io::stderr().is_terminal();
    let outcome = loop {
        match run.status() {
            DeletionStatus::Running => {
                if show {
                    let progress = run.progress();
                    let failed = if progress.failures > 0 {
                        format!(" · {} failed", progress.failures)
                    } else {
                        String::new()
                    };
                    eprint!(
                        "\r\x1b[KDeleting {}/{} · freed {}{} · {}",
                        progress.done,
                        progress.total,
                        human_size(progress.freed),
                        failed,
                        progress.current
                    );
                }
                thread::sleep(Duration::from_millis(100));
            }
            DeletionStatus::Done(outcome) => {
                if show {
                    eprint!("\r\x1b[K");
                }
                break outcome;
            }
            DeletionStatus::Failed(err) => {
                if show {
                    eprint!("\r\x1b[K");
                }
                bail!("deletion failed: {err}");
            }
        }
    };
    for &index in &outcome.removed_indices {
        let f = &found[index];
        println!("deleted {:<10} {}", delete_size_text(f), f.path.display());
    }
    if !outcome.failures.is_empty() {
        for failure in &outcome.failures {
            eprintln!("error: {failure}");
        }
        bail!(
            "Deleted {} artifact(s), freed {}; {} deletion(s) failed",
            outcome.removed_indices.len(),
            human_size(outcome.freed),
            outcome.failures.len()
        );
    }
    println!(
        "Deleted {} artifact(s) · freed {}",
        outcome.removed_indices.len(),
        human_size(outcome.freed)
    );
    Ok(())
}

/// Run a scan for the non-interactive path, showing live progress on stderr when it is a TTY.
fn scan_with_report(root: &Path, opts: &ScanOptions) -> Result<ScanOutcome> {
    let mut run = ScanRun::start(root.to_path_buf(), opts.clone());
    let show = std::io::stderr().is_terminal();
    let result = run.drive(|snap| {
        if show {
            eprint!(
                "\r\x1b[KScanning… {} dirs · {} artifacts ({}) · {}",
                snap.dirs,
                snap.artifacts,
                human_size(snap.bytes),
                human_duration(snap.elapsed)
            );
        }
    });
    if show {
        eprint!("\r\x1b[K");
    }
    match result {
        Ok(outcome) => Ok(outcome),
        Err(err) => bail!("scan failed: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delete_requires_yes_or_dry_run() {
        let cli = Cli::try_parse_from(["repo-prune", "--delete"]).unwrap();
        assert!(validate_cli(&cli).is_err());

        let cli = Cli::try_parse_from(["repo-prune", "--delete", "--dry-run"]).unwrap();
        assert!(validate_cli(&cli).is_ok());

        let cli = Cli::try_parse_from(["repo-prune", "--delete", "--yes"]).unwrap();
        assert!(validate_cli(&cli).is_ok());
    }

    #[test]
    fn protected_artifacts_require_force_in_delete_mode() {
        let cli = Cli::try_parse_from(["repo-prune", "--delete", "--yes"]).unwrap();
        assert!(validate_cli(&cli).is_ok());
        let cli = Cli::try_parse_from(["repo-prune", "--delete", "--yes", "--force"]).unwrap();
        assert!(validate_cli(&cli).is_ok());

        let found = Found {
            path: PathBuf::from("/nonexistent/node_modules"),
            kind: crate::artifacts::NODE_MODULES,
            size: 1,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: None,
            requires_confirm: true,
        };
        assert!(run_delete(std::slice::from_ref(&found), false, false).is_err());
        assert!(run_delete(&[found], true, false).is_ok());
    }

    #[test]
    fn delete_size_text_includes_shared_bytes() {
        let mut found = Found {
            path: PathBuf::from("/nonexistent/node_modules"),
            kind: crate::artifacts::NODE_MODULES,
            size: 0,
            shared_bytes: 1024,
            shared_inodes: Default::default(),
            modified: None,
            requires_confirm: false,
        };
        assert_eq!(delete_size_text(&found), "0 B (+1.0 KB shared)");
        found.shared_bytes = 0;
        assert_eq!(delete_size_text(&found), "0 B");
    }

    #[test]
    fn conflicting_output_flags_are_rejected() {
        let cli = Cli::try_parse_from(["repo-prune", "--list", "--delete"]).unwrap();
        assert!(validate_cli(&cli).is_err());

        let cli = Cli::try_parse_from(["repo-prune", "--delete", "--json", "--yes"]).unwrap();
        assert!(validate_cli(&cli).is_err());
    }
}
