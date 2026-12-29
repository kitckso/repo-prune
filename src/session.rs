//! Pure scan-session state: the glossary's artifacts, marks, deletion targets,
//! view (filter/sort/cursor), and freed-space accounting, with no terminal,
//! thread, or filesystem dependencies.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::deletion::{DeletionOutcome, DeletionTarget};
use crate::hardlinks::combined_freed;
use crate::scan::Found;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Size,
    Path,
    Kind,
    Modified,
}

impl Sort {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "size" => Some(Sort::Size),
            "path" => Some(Sort::Path),
            "type" => Some(Sort::Kind),
            "date" => Some(Sort::Modified),
            _ => None,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Sort::Size => Sort::Path,
            Sort::Path => Sort::Kind,
            Sort::Kind => Sort::Modified,
            Sort::Modified => Sort::Size,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Sort::Size => "size",
            Sort::Path => "path",
            Sort::Kind => "type",
            Sort::Modified => "date",
        }
    }

    /// Natural direction when no reversal is requested: largest/newest first for
    /// size/date, A-Z for path/type.
    pub fn natural_desc(self) -> bool {
        matches!(self, Sort::Size | Sort::Modified)
    }

    /// Compare two artifacts in this sort mode, with a stable path tie-break.
    pub fn compare(self, a: &Found, b: &Found, desc: bool) -> Ordering {
        let ord = match self {
            Sort::Size => a.size.cmp(&b.size),
            Sort::Path => a.path.cmp(&b.path),
            Sort::Kind => a.kind.id.cmp(b.kind.id),
            Sort::Modified => a.modified.cmp(&b.modified),
        };
        let ord = if desc { ord.reverse() } else { ord };
        ord.then_with(|| a.path.cmp(&b.path))
    }

    /// Sort scan results in place using this sort mode.
    pub fn sort_found(self, found: &mut [Found], desc: bool) {
        found.sort_by(|a, b| self.compare(a, b, desc));
    }
}

impl std::str::FromStr for Sort {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Sort::parse(s)
            .ok_or_else(|| format!("unknown sort field '{s}' (expected size, date, path, or type)"))
    }
}

pub struct Entry {
    pub found: Found,
    pub marked: bool,
}

/// What one deletion did, for the caller to show or log.
pub struct DeletionSummary {
    pub removed: usize,
    pub freed: u64,
    pub failures: Vec<String>,
}

pub struct Session {
    root: PathBuf,
    items: Vec<Entry>,
    view: Vec<usize>,
    cursor: usize,
    sort: Sort,
    sort_desc: bool,
    filter: String,
    freed: u64,
    removed: usize,
}

impl Session {
    pub fn new(root: PathBuf, found: Vec<Found>) -> Self {
        let mut session = Self {
            root,
            items: Vec::new(),
            view: Vec::new(),
            cursor: 0,
            sort: Sort::Size,
            sort_desc: true,
            filter: String::new(),
            freed: 0,
            removed: 0,
        };
        session.replace_items(found);
        session
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn entry(&self, index: usize) -> Option<&Entry> {
        self.items.get(index)
    }

    /// Bytes released by deleting every artifact in the session together.
    pub fn total_size(&self) -> u64 {
        combined_freed(self.items.iter().map(|e| &e.found))
    }

    /// Bytes released by deleting the visible marked artifacts together.
    /// Shared inodes count only when every link is inside the marked set.
    pub fn marked_size(&self) -> u64 {
        combined_freed(
            self.view
                .iter()
                .filter(|&&i| self.items[i].marked)
                .map(|&i| &self.items[i].found),
        )
    }

    pub fn marked_count(&self) -> usize {
        self.items.iter().filter(|e| e.marked).count()
    }

    /// Marked artifacts in the current view — the ones deletion would
    /// process and `marked_size` prices. Marks hidden by the filter are
    /// excluded so the header count and size describe the same set.
    pub fn visible_marked_count(&self) -> usize {
        self.view.iter().filter(|&&i| self.items[i].marked).count()
    }

    /// Marked artifacts hidden by the active filter (not deletion targets).
    pub fn hidden_marked_count(&self) -> usize {
        self.marked_count()
            .saturating_sub(self.visible_marked_count())
    }

    pub fn freed(&self) -> u64 {
        self.freed
    }

    pub fn removed(&self) -> usize {
        self.removed
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn sort(&self) -> Sort {
        self.sort
    }

    pub fn sort_desc(&self) -> bool {
        self.sort_desc
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// Replace the artifact list after a scan, keeping the view settings.
    pub fn replace_items(&mut self, found: Vec<Found>) {
        self.items = found
            .into_iter()
            .map(|found| Entry {
                found,
                marked: false,
            })
            .collect();
        self.cursor = 0;
        self.refresh_view();
    }

    /// Recompute the materialized filtered and sorted view.
    fn refresh_view(&mut self) {
        let needle = self.filter.to_ascii_lowercase();
        let mut idx: Vec<usize> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                if needle.is_empty() {
                    return true;
                }
                let path = entry.found.path.to_string_lossy().to_ascii_lowercase();
                path.contains(&needle) || entry.found.kind.matches_query(&needle)
            })
            .map(|(i, _)| i)
            .collect();

        let desc = self.sort_desc;
        idx.sort_by(|&a, &b| {
            self.sort
                .compare(&self.items[a].found, &self.items[b].found, desc)
        });
        self.view = idx;
    }

    /// Indices into `items` that pass the filter, in current sort order.
    pub fn visible(&self) -> Vec<usize> {
        self.view.clone()
    }

    pub fn current_index(&self) -> Option<usize> {
        self.view.get(self.cursor).copied()
    }

    fn clamp_cursor(&mut self) {
        let len = self.view.len();
        if len == 0 {
            self.cursor = 0;
        } else if self.cursor >= len {
            self.cursor = len - 1;
        }
    }

    pub fn move_up(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn move_down(&mut self) {
        let len = self.view.len();
        if len > 0 && self.cursor + 1 < len {
            self.cursor += 1;
        }
    }

    pub fn page_up(&mut self, step: usize) {
        self.cursor = self.cursor.saturating_sub(step.max(1));
    }

    pub fn page_down(&mut self, step: usize) {
        let len = self.view.len();
        self.cursor = self
            .cursor
            .saturating_add(step.max(1))
            .min(len.saturating_sub(1));
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.view.len().saturating_sub(1);
    }

    pub fn set_filter(&mut self, filter: String) {
        self.filter = filter;
        self.cursor = 0;
        self.refresh_view();
    }

    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.cursor = 0;
        self.refresh_view();
    }

    pub fn cycle_sort(&mut self) {
        self.sort = self.sort.next();
        self.refresh_view();
        self.clamp_cursor();
    }

    pub fn toggle_sort_direction(&mut self) {
        self.sort_desc = !self.sort_desc;
        self.refresh_view();
        self.clamp_cursor();
    }

    pub fn toggle_mark_current(&mut self) {
        if let Some(idx) = self.current_index() {
            self.items[idx].marked = !self.items[idx].marked;
        }
    }

    pub fn toggle_mark_all_visible(&mut self) {
        let all_marked = !self.view.is_empty() && self.view.iter().all(|&i| self.items[i].marked);
        for &i in &self.view {
            self.items[i].marked = !all_marked;
        }
    }

    pub fn clear_marks(&mut self) {
        for entry in &mut self.items {
            entry.marked = false;
        }
    }

    /// Visible marked artifacts if any are marked, otherwise the artifact under the cursor.
    /// Marks hidden by the active filter never become deletion targets.
    pub fn deletion_targets(&self) -> Vec<DeletionTarget> {
        let marked: Vec<DeletionTarget> = self
            .view
            .iter()
            .copied()
            .filter(|&i| self.items.get(i).map(|entry| entry.marked).unwrap_or(false))
            .map(|i| {
                let entry = &self.items[i];
                DeletionTarget {
                    index: i,
                    path: entry.found.path.clone(),
                    size: entry.found.size,
                    shared_inodes: entry.found.shared_inodes.clone(),
                    requires_confirm: entry.found.requires_confirm,
                }
            })
            .collect();
        if !marked.is_empty() {
            return marked;
        }
        self.current_index()
            .and_then(|i| {
                self.items.get(i).map(|entry| DeletionTarget {
                    index: i,
                    path: entry.found.path.clone(),
                    size: entry.found.size,
                    shared_inodes: entry.found.shared_inodes.clone(),
                    requires_confirm: entry.found.requires_confirm,
                })
            })
            .into_iter()
            .collect()
    }

    /// Remove successfully deleted artifacts, account for freed space, and clamp the view.
    pub fn apply_deletion(&mut self, outcome: DeletionOutcome) -> DeletionSummary {
        let mut removed_set = outcome.removed_indices;
        removed_set.sort_unstable();
        removed_set.dedup();

        if !removed_set.is_empty() {
            let mut keep = Vec::with_capacity(self.items.len() - removed_set.len());
            let mut deleted = Vec::new();
            for (i, entry) in self.items.drain(..).enumerate() {
                if removed_set.binary_search(&i).is_err() {
                    keep.push(entry);
                } else {
                    deleted.push(entry.found);
                }
            }
            // Only confirmed deletions reach here, so the hardlink ledger can
            // be updated in memory: remaining artifacts may now free bytes
            // that were shared with a deleted one, no rescan needed.
            for entry in &mut keep {
                for gone in &deleted {
                    entry.found.forget_deleted_links(gone);
                }
            }
            self.items = keep;
        }

        self.freed += outcome.freed;
        self.removed += removed_set.len();
        self.refresh_view();
        // Keep the cursor at the same row so the next artifact slides up into place.
        self.clamp_cursor();

        DeletionSummary {
            removed: removed_set.len(),
            freed: outcome.freed,
            failures: outcome.failures,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifacts::{NODE_MODULES, RUST_TARGET};
    use std::time::{Duration, UNIX_EPOCH};

    fn found(path: &str, size: u64, days: u64) -> Found {
        Found {
            path: PathBuf::from(path),
            kind: if path.contains("node_modules") {
                NODE_MODULES
            } else {
                RUST_TARGET
            },
            size,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: Some(UNIX_EPOCH + Duration::from_secs(days * 86_400)),
            requires_confirm: false,
        }
    }

    fn session() -> Session {
        Session::new(
            PathBuf::from("/root"),
            vec![
                found("/root/a/node_modules", 100, 10),
                found("/root/b/target", 300, 30),
                found("/root/c/node_modules", 200, 20),
            ],
        )
    }

    #[test]
    fn deletion_target_prefers_marks_then_cursor() {
        let mut s = session();
        // Sort is size desc by default: b/target (300), c/node_modules (200), a/node_modules (100).
        let targets = s.deletion_targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].index, 1);
        assert_eq!(targets[0].size, 300);
        assert_eq!(targets[0].path, PathBuf::from("/root/b/target"));
        s.toggle_mark_current(); // mark b/target
        s.move_down();
        s.toggle_mark_current(); // mark c/node_modules
        let mut targets: Vec<usize> = s.deletion_targets().iter().map(|t| t.index).collect();
        targets.sort_unstable();
        assert_eq!(targets, vec![1, 2]);
        s.clear_marks();
        s.move_down(); // cursor on a/node_modules (index 0)
        assert_eq!(s.deletion_targets()[0].index, 0);
    }

    #[test]
    fn apply_deletion_compacts_items_and_accounts_freed_space() {
        let mut s = session();
        let outcome = DeletionOutcome {
            removed_indices: vec![1, 2],
            freed: 500,
            failures: vec![],
        };
        let summary = s.apply_deletion(outcome);
        assert_eq!(summary.removed, 2);
        assert_eq!(summary.freed, 500);
        assert_eq!(s.len(), 1);
        assert_eq!(s.freed(), 500);
        assert_eq!(s.removed(), 2);
        assert_eq!(
            s.entry(0).unwrap().found.path,
            PathBuf::from("/root/a/node_modules")
        );
        assert_eq!(s.deletion_targets()[0].index, 0);
        assert_eq!(s.cursor(), 0);
    }

    #[test]
    fn filter_and_sort_control_the_visible_view() {
        let mut s = session();
        s.set_filter("node".into());
        let visible = s.visible();
        assert_eq!(visible.len(), 2);
        assert_eq!(s.entry(visible[0]).unwrap().found.size, 200); // size desc

        s.toggle_sort_direction();
        let visible = s.visible();
        assert_eq!(s.entry(visible[0]).unwrap().found.size, 100); // size asc

        s.cycle_sort(); // path
        assert_eq!(s.sort(), Sort::Path);
        s.cycle_sort(); // kind
        s.cycle_sort(); // date
        assert_eq!(s.sort(), Sort::Modified);
        s.toggle_sort_direction(); // date desc
        let visible = s.visible();
        assert_eq!(s.entry(visible[0]).unwrap().found.size, 200); // newer first

        s.clear_filter();
        assert_eq!(s.visible().len(), 3);
    }

    #[test]
    fn deletion_targets_ignore_marked_rows_hidden_by_filter() {
        let mut s = session();
        // Default order: b/target (300), c/node_modules (200), a/node_modules (100).
        s.toggle_mark_current(); // mark b/target
        s.set_filter("node_modules".into());
        let targets = s.deletion_targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].path, PathBuf::from("/root/c/node_modules"));
        assert_eq!(targets[0].index, 2);

        // Marks survive filtering; once visible again they participate again.
        s.clear_filter();
        let targets = s.deletion_targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].path, PathBuf::from("/root/b/target"));
    }

    #[test]
    fn deleting_cursor_row_keeps_cursor_position() {
        let mut s = session();
        s.move_down(); // cursor on c/node_modules (view position 1, item index 2)
        let targets = s.deletion_targets();
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].index, 2);
        let outcome = DeletionOutcome {
            removed_indices: vec![2],
            freed: 200,
            failures: vec![],
        };
        s.apply_deletion(outcome);
        // Cursor stays on the same row; the next artifact (a/node_modules) slides up.
        assert_eq!(s.cursor(), 1);
        assert_eq!(s.current_index(), Some(0));
        assert_eq!(
            s.entry(0).unwrap().found.path,
            PathBuf::from("/root/a/node_modules")
        );
    }

    #[test]
    fn mark_all_visible_toggles_only_filtered_entries() {
        let mut s = session();
        s.set_filter("node_modules".into());
        s.toggle_mark_all_visible();
        assert_eq!(s.marked_count(), 2);
        s.toggle_mark_all_visible();
        assert_eq!(s.marked_count(), 0);
    }

    #[test]
    fn hidden_marked_count_tracks_marks_removed_from_view() {
        let mut s = session();
        s.toggle_mark_current(); // mark b/target
        assert_eq!(s.visible_marked_count(), 1);
        assert_eq!(s.hidden_marked_count(), 0);
        s.set_filter("node_modules".into());
        assert_eq!(s.marked_count(), 1);
        assert_eq!(s.visible_marked_count(), 0);
        assert_eq!(s.hidden_marked_count(), 1);
    }

    #[test]
    fn sort_owns_parse_direction_and_ordering() {
        assert_eq!(Sort::parse("size"), Some(Sort::Size));
        assert_eq!(Sort::parse("DATE"), Some(Sort::Modified));
        assert_eq!("type".parse::<Sort>().unwrap(), Sort::Kind);
        assert!("bogus".parse::<Sort>().is_err());

        assert!(Sort::Size.natural_desc());
        assert!(Sort::Modified.natural_desc());
        assert!(!Sort::Path.natural_desc());
        assert!(!Sort::Kind.natural_desc());

        let a = found("/root/a/node_modules", 100, 10);
        let b = found("/root/b/target", 300, 30);
        assert_eq!(Sort::Size.compare(&a, &b, true), Ordering::Greater);
        assert_eq!(Sort::Size.compare(&a, &b, false), Ordering::Less);
        assert_eq!(Sort::Modified.compare(&a, &b, true), Ordering::Greater);
        assert_eq!(Sort::Path.compare(&a, &b, false), Ordering::Less);

        // Ties break on path ascending regardless of direction.
        let c = found("/root/c/node_modules", 100, 10);
        assert_eq!(Sort::Size.compare(&a, &c, true), Ordering::Less);

        let mut list = vec![a, b];
        Sort::Size.sort_found(&mut list, true);
        assert_eq!(list[0].size, 300);
    }

    fn found_shared(path: &str, nlink: u64) -> Found {
        let mut f = found(path, 0, 10);
        f.shared_bytes = 1000;
        f.shared_inodes.insert(
            (7, 42),
            crate::hardlinks::SharedInode {
                bytes: 1000,
                nlink,
                links_here: 1,
            },
        );
        f
    }

    #[test]
    fn marked_total_counts_inode_only_when_all_links_marked() {
        let mut s = Session::new(
            PathBuf::from("/root"),
            vec![
                found_shared("/root/a/node_modules", 2),
                found_shared("/root/b/node_modules", 2),
            ],
        );
        s.toggle_mark_current();
        assert_eq!(s.marked_size(), 0, "one of two links marked frees nothing");
        s.toggle_mark_all_visible();
        assert_eq!(s.marked_size(), 1000, "both links marked frees the bytes");
    }

    #[test]
    fn deleting_one_link_holder_promotes_the_other_without_rescan() {
        let mut s = Session::new(
            PathBuf::from("/root"),
            vec![
                found_shared("/root/a/node_modules", 2),
                found_shared("/root/b/node_modules", 2),
            ],
        );
        // Delete A (index 0); the ledger update must make B's bytes freed.
        let summary = s.apply_deletion(DeletionOutcome {
            removed_indices: vec![0],
            freed: 0,
            failures: vec![],
        });
        assert_eq!(summary.removed, 1);
        assert_eq!(s.len(), 1);
        let b = &s.entry(0).unwrap().found;
        assert_eq!(b.path, PathBuf::from("/root/b/node_modules"));
        assert_eq!(b.size, 1000);
        assert_eq!(b.shared_bytes, 0);
    }

    #[test]
    fn failed_deletion_does_not_update_the_ledger() {
        let mut s = Session::new(
            PathBuf::from("/root"),
            vec![
                found_shared("/root/a/node_modules", 2),
                found_shared("/root/b/node_modules", 2),
            ],
        );
        // Nothing removed (deletion failed): B must stay shared.
        s.apply_deletion(DeletionOutcome {
            removed_indices: vec![],
            freed: 0,
            failures: vec!["/root/a/node_modules: denied".into()],
        });
        assert_eq!(s.len(), 2);
        for i in 0..2 {
            assert_eq!(s.entry(i).unwrap().found.size, 0);
            assert_eq!(s.entry(i).unwrap().found.shared_bytes, 1000);
        }
    }

    #[test]
    fn page_moves_by_requested_step() {
        let mut s = session();
        s.page_down(1);
        assert_eq!(s.cursor(), 1);
        s.page_down(5);
        assert_eq!(s.cursor(), 2);
        s.page_up(2);
        assert_eq!(s.cursor(), 0);
    }

    #[test]
    fn navigation_stays_in_bounds() {
        let mut s = session();
        s.move_up();
        assert_eq!(s.cursor(), 0);
        s.end();
        assert_eq!(s.cursor(), 2);
        s.move_down();
        assert_eq!(s.cursor(), 2);
        s.home();
        assert_eq!(s.cursor(), 0);
        s.page_down(10);
        assert_eq!(s.cursor(), 2);
    }
}
