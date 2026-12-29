//! Text and JSON rendering of scan results for non-interactive output.

use std::path::Path;
use std::time::Duration;

use crate::artifacts::all_kinds;
use crate::hardlinks::{combined_freed, combined_shared};
use crate::scan::Found;
use crate::util::{format_date, human_duration, human_size, json_escape, unix_seconds};

pub fn render_types() -> String {
    let mut out = format!(
        "{:<16} {:<10} {:<16} DESCRIPTION\n",
        "ID", "CATEGORY", "DIRECTORY"
    );
    for kind in all_kinds() {
        out.push_str(&format!(
            "{:<16} {:<10} {:<16} {}\n",
            kind.id, kind.category, kind.label, kind.description
        ));
    }
    out
}

/// The non-interactive list result: scan root, sorted artifacts, and scan stats.
pub struct ListResult<'a> {
    pub root: &'a Path,
    pub found: &'a [Found],
    pub elapsed: Duration,
    pub dirs: u64,
    pub warnings: u64,
    pub tracked_skipped: u64,
}

impl ListResult<'_> {
    pub fn summary(&self) -> String {
        let mut summary = format!(
            "Scanned {} directories in {} — found {} artifact(s)",
            self.dirs,
            human_duration(self.elapsed),
            self.found.len()
        );
        if self.warnings > 0 {
            summary.push_str(&format!(" · {} warning(s)", self.warnings));
        }
        if self.tracked_skipped > 0 {
            summary.push_str(&format!(
                " · {} git-tracked skipped (use --include-tracked)",
                self.tracked_skipped
            ));
        }
        summary
    }

    pub fn render(&self, json: bool) -> String {
        if json {
            render_json(self.found)
        } else {
            render_text(self.root, self.found)
        }
    }
}

fn render_text(root: &Path, found: &[Found]) -> String {
    if found.is_empty() {
        return format!("No removable artifacts found under {}", root.display());
    }

    let kind_width = found
        .iter()
        .map(|f| f.kind.label.len())
        .max()
        .unwrap_or(8)
        .max(8);
    let mut out = format!(
        "{:<10} {:<kind_width$} {:<10} PATH\n",
        "SIZE", "TYPE", "MODIFIED"
    );
    for f in found {
        let shared = if f.shared_bytes > 0 {
            format!(" (+{} shared)", human_size(f.shared_bytes))
        } else {
            String::new()
        };
        out.push_str(&format!(
            "{:<10} {:<kind_width$} {:<10} {}{}\n",
            human_size(f.size),
            f.kind.label,
            format_date(f.modified),
            f.path.display(),
            shared
        ));
    }
    out.push('\n');
    out.push_str(&format!(
        "Total: {} in {} artifact{}",
        human_size(combined_freed(found.iter())),
        found.len(),
        if found.len() == 1 { "" } else { "s" }
    ));
    let shared = combined_shared(found.iter());
    if shared > 0 {
        out.push_str(&format!(
            " · {} hardlinked elsewhere (e.g. a package-manager store), not counted",
            human_size(shared)
        ));
    }
    out
}

fn render_json(found: &[Found]) -> String {
    let items: Vec<String> = found
        .iter()
        .map(|f| {
            format!(
                "{{\"path\":\"{}\",\"type\":\"{}\",\"category\":\"{}\",\"size\":{},\"shared_bytes\":{},\"size_human\":\"{}\",\"modified\":{},\"modified_date\":\"{}\"}}",
                json_escape(&f.path.to_string_lossy()),
                f.kind.id,
                f.kind.category,
                f.size,
                f.shared_bytes,
                human_size(f.size),
                f.modified
                    .map(unix_seconds)
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "null".into()),
                format_date(f.modified)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifacts::NODE_MODULES;
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    fn sample_found(path: &str, size: u64) -> Found {
        Found {
            path: PathBuf::from(path),
            kind: NODE_MODULES,
            size,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: Some(UNIX_EPOCH + Duration::from_secs(86_400)),
            requires_confirm: false,
        }
    }

    #[test]
    fn empty_list_text_names_the_root() {
        let result = ListResult {
            root: Path::new("/home/me/code"),
            found: &[],
            elapsed: Duration::from_millis(1500),
            dirs: 4,
            warnings: 0,
            tracked_skipped: 0,
        };
        let text = result.render(false);
        assert!(text.contains("/home/me/code"));
        assert!(text.contains("No removable artifacts"));
        assert_eq!(
            result.summary(),
            "Scanned 4 directories in 1.5s — found 0 artifact(s)"
        );
    }

    #[test]
    fn table_includes_size_type_date_path_and_total() {
        let found = vec![sample_found("/root/a/node_modules", 2048)];
        let result = ListResult {
            root: Path::new("/root"),
            found: &found,
            elapsed: Duration::from_millis(500),
            dirs: 1,
            warnings: 0,
            tracked_skipped: 0,
        };
        let text = result.render(false);
        assert!(text.contains("SIZE"));
        assert!(text.contains("node_modules"));
        assert!(text.contains("1970-01-02"));
        assert!(text.contains("/root/a/node_modules"));
        assert!(text.contains("Total: 2.0 KB in 1 artifact"));
    }

    #[test]
    fn json_escapes_paths_and_includes_fields() {
        let found = vec![sample_found("/root/a\"b/node_modules", 42)];
        let result = ListResult {
            root: Path::new("/root"),
            found: &found,
            elapsed: Duration::from_millis(500),
            dirs: 1,
            warnings: 0,
            tracked_skipped: 0,
        };
        let json = result.render(true);
        assert!(json.starts_with('['));
        assert!(json.contains("\"type\":\"node-modules\""));
        assert!(json.contains("\"size\":42"));
        assert!(json.contains("a\\\"b"));
        assert!(json.contains("\"modified\":86400"));
    }

    #[test]
    fn pre_epoch_dates_are_consistent_in_json() {
        let found = vec![Found {
            path: PathBuf::from("/root/a"),
            kind: NODE_MODULES,
            size: 1,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: Some(UNIX_EPOCH - Duration::from_secs(86_400)),
            requires_confirm: false,
        }];
        let result = ListResult {
            root: Path::new("/root"),
            found: &found,
            elapsed: Duration::from_millis(100),
            dirs: 1,
            warnings: 0,
            tracked_skipped: 0,
        };
        let json = result.render(true);
        assert!(json.contains("\"modified\":-86400"));
        assert!(json.contains("\"modified_date\":\"1969-12-31\""));
    }

    #[test]
    fn summary_reports_warnings() {
        let result = ListResult {
            root: Path::new("/root"),
            found: &[],
            elapsed: Duration::from_millis(250),
            dirs: 9,
            warnings: 3,
            tracked_skipped: 0,
        };
        assert!(result.summary().contains("3 warning(s)"));
    }

    #[test]
    fn types_list_covers_every_kind() {
        let text = render_types();
        assert!(text.contains("node-modules"));
        assert!(text.contains("rust-target"));
        assert_eq!(text.lines().count(), all_kinds().len() + 1);
    }

    #[test]
    fn text_and_json_report_nonzero_shared_bytes() {
        let mut f = sample_found("/root/a/node_modules", 50);
        f.shared_bytes = 1000;
        f.shared_inodes.insert(
            (7, 42),
            crate::hardlinks::SharedInode {
                bytes: 1000,
                nlink: 3,
                links_here: 1,
            },
        );
        let found = vec![f];
        let result = ListResult {
            root: Path::new("/root"),
            found: &found,
            elapsed: Duration::from_millis(500),
            dirs: 1,
            warnings: 0,
            tracked_skipped: 0,
        };
        let text = result.render(false);
        assert!(text.contains("(+1000 B shared)"), "text:\n{text}");
        assert!(text.contains("Total: 50 B in 1 artifact"), "text:\n{text}");
        assert!(
            text.contains("1000 B hardlinked elsewhere"),
            "text:\n{text}"
        );
        let json = result.render(true);
        assert!(json.contains("\"size\":50"), "json: {json}");
        assert!(json.contains("\"shared_bytes\":1000"), "json: {json}");
    }
}
