//! Terminal-free controller: key transitions, modal state, scan polling and
//! deletion orchestration. The TUI module is only a rendering adapter.

use std::path::PathBuf;
use std::time::Duration;

use crate::deletion::{DeletionProgressSnapshot, DeletionRun, DeletionStatus, DeletionTarget};
use crate::scan::{ProgressSnapshot, ScanOptions, ScanOutcome, ScanRun, ScanStatus};
use crate::session::Session;
use crate::util::{human_duration, human_size};

/// Terminal-independent key input produced by the TUI adapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Quit,
    Esc,
    Up,
    Down,
    PageUp,
    PageDown,
    Home,
    End,
    Space,
    Delete,
    Tab,
    Enter,
    Backspace,
    Char(char),
}

pub enum Mode {
    Normal,
    Confirm {
        targets: Vec<DeletionTarget>,
        total: u64,
    },
    Filter,
}

pub struct Controller {
    session: Session,
    opts: ScanOptions,
    mode: Mode,
    filter_input: String,
    status: String,
    dry_run: bool,
    yes: bool,
    scan: Option<ScanRun>,
    scan_took: Option<Duration>,
    scan_dirs: u64,
    scan_warnings: u64,
    scan_skipped_tracked: u64,
    deletion: Option<DeletionRun>,
    page_size: usize,
}

impl Controller {
    pub fn new(root: PathBuf, opts: ScanOptions, dry_run: bool, yes: bool) -> Self {
        Self::with_session(Session::new(root, Vec::new()), opts, dry_run, yes)
    }

    #[cfg(test)]
    pub fn with_found(
        root: PathBuf,
        found: Vec<crate::scan::Found>,
        opts: ScanOptions,
        dry_run: bool,
        yes: bool,
    ) -> Self {
        Self::with_session(Session::new(root, found), opts, dry_run, yes)
    }

    fn with_session(session: Session, opts: ScanOptions, dry_run: bool, yes: bool) -> Self {
        Self {
            session,
            opts,
            mode: Mode::Normal,
            filter_input: String::new(),
            status: String::new(),
            dry_run,
            yes,
            scan: None,
            scan_took: None,
            scan_dirs: 0,
            scan_warnings: 0,
            scan_skipped_tracked: 0,
            deletion: None,
            page_size: 10,
        }
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    pub fn filter_input(&self) -> &str {
        &self.filter_input
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn is_scanning(&self) -> bool {
        self.scan.is_some()
    }

    pub fn scan_snapshot(&self) -> Option<ProgressSnapshot> {
        self.scan.as_ref().map(|run| run.snapshot())
    }

    pub fn scan_took(&self) -> Option<Duration> {
        self.scan_took
    }

    pub fn scan_dirs(&self) -> u64 {
        self.scan_dirs
    }

    pub fn scan_warnings(&self) -> u64 {
        self.scan_warnings
    }

    pub fn scan_skipped_tracked(&self) -> u64 {
        self.scan_skipped_tracked
    }

    pub fn is_deleting(&self) -> bool {
        self.deletion.is_some()
    }

    pub fn deletion_progress(&self) -> Option<DeletionProgressSnapshot> {
        self.deletion.as_ref().map(|run| run.progress())
    }

    /// Set how many rows a page-up/page-down key moves.
    pub fn set_page_size(&mut self, rows: usize) {
        self.page_size = rows.max(1);
    }

    pub fn start_scan(&mut self) {
        self.scan = Some(ScanRun::start(
            self.session.root().to_path_buf(),
            self.opts.clone(),
        ));
    }

    /// Advance background scan state; call once per loop iteration.
    pub fn poll_scan(&mut self) {
        if self.scan.is_none() {
            return;
        }
        let status = self.scan.as_mut().map(|run| run.status());
        match status {
            Some(ScanStatus::Done(outcome)) => self.finish_scan(outcome),
            Some(ScanStatus::Failed(err)) => {
                self.scan = None;
                self.status = format!("Scan failed: {err}");
            }
            _ => {}
        }
    }

    fn finish_scan(&mut self, outcome: ScanOutcome) {
        let count = outcome.found.len();
        self.session.replace_items(outcome.found);
        self.scan = None;
        self.scan_took = Some(outcome.elapsed);
        self.scan_dirs = outcome.dirs;
        self.scan_warnings = outcome.warnings;
        self.scan_skipped_tracked = outcome.tracked_skipped;
        let mut status = format!(
            "Scanned {count} artifact(s) in {}",
            human_duration(outcome.elapsed)
        );
        if outcome.warnings > 0 {
            status.push_str(&format!(" · {} warning(s)", outcome.warnings));
        }
        if outcome.tracked_skipped > 0 {
            status.push_str(&format!(
                " · {} git-tracked skipped",
                outcome.tracked_skipped
            ));
        }
        self.status = status;
    }

    /// Advance background deletion state; call once per loop iteration.
    pub fn poll_deletion(&mut self) {
        if self.deletion.is_none() {
            return;
        }
        let status = self.deletion.as_mut().map(|run| run.status());
        match status {
            Some(DeletionStatus::Done(outcome)) => {
                self.deletion = None;
                self.apply_deletion_outcome(outcome);
            }
            Some(DeletionStatus::Failed(err)) => {
                self.deletion = None;
                self.status = format!("Deletion failed: {err}");
            }
            _ => {}
        }
    }

    /// Handle a key; returns true when the app should quit.
    pub fn handle_key(&mut self, key: Key) -> bool {
        if key == Key::Quit {
            return true;
        }
        if self.is_scanning() {
            return matches!(key, Key::Esc | Key::Char('q'));
        }
        if self.is_deleting() {
            return matches!(key, Key::Esc | Key::Char('q'));
        }

        match self.mode {
            Mode::Filter => {
                match key {
                    Key::Enter => {
                        self.session.set_filter(self.filter_input.clone());
                        self.mode = Mode::Normal;
                    }
                    Key::Esc => self.mode = Mode::Normal,
                    Key::Backspace => {
                        self.filter_input.pop();
                    }
                    Key::Space => self.filter_input.push(' '),
                    Key::Char(c) => self.filter_input.push(c),
                    _ => {}
                }
                return false;
            }
            Mode::Confirm { .. } => {
                match key {
                    Key::Char('y') | Key::Char('Y') => {
                        if let Mode::Confirm { targets, .. } =
                            std::mem::replace(&mut self.mode, Mode::Normal)
                        {
                            self.execute_delete(targets);
                        }
                    }
                    Key::Char('n') | Key::Char('N') | Key::Esc => {
                        self.mode = Mode::Normal;
                        self.status = "Deletion cancelled".into();
                    }
                    _ => {}
                }
                return false;
            }
            Mode::Normal => {}
        }

        match key {
            Key::Esc => {
                if !self.session.filter().is_empty() || self.session.marked_count() > 0 {
                    self.session.clear_filter();
                    self.session.clear_marks();
                    self.status = "Cleared filter and marks".into();
                } else {
                    return true;
                }
            }
            Key::Up | Key::Char('k') => self.session.move_up(),
            Key::Down | Key::Char('j') => self.session.move_down(),
            Key::PageUp => self.session.page_up(self.page_size),
            Key::PageDown => self.session.page_down(self.page_size),
            Key::Home | Key::Char('g') => self.session.home(),
            Key::End | Key::Char('G') => self.session.end(),
            Key::Space => self.request_delete(true),
            Key::Delete | Key::Char('d') => self.request_delete(false),
            Key::Tab | Key::Char('m') => self.session.toggle_mark_current(),
            Key::Char('a') => self.session.toggle_mark_all_visible(),
            Key::Char('s') => {
                self.session.cycle_sort();
                self.status = self.sort_status();
            }
            Key::Char('S') => {
                self.session.toggle_sort_direction();
                self.status = self.sort_status();
            }
            Key::Char('/') => {
                self.filter_input = self.session.filter().to_string();
                self.mode = Mode::Filter;
            }
            Key::Char('r') => self.start_scan(),
            Key::Char('q') => return true,
            _ => {}
        }

        false
    }

    fn sort_status(&self) -> String {
        format!(
            "Sorted by {} ({})",
            self.session.sort().label(),
            if self.session.sort_desc() {
                "desc"
            } else {
                "asc"
            }
        )
    }

    fn request_delete(&mut self, immediate: bool) {
        let targets = self.session.deletion_targets();
        if targets.is_empty() {
            return;
        }
        let total = crate::deletion::freed_for_targets(&targets);
        let protected = targets.iter().any(|t| t.requires_confirm);
        let confirmed = !immediate && !self.yes;
        if protected || confirmed {
            if self.dry_run {
                self.execute_delete(targets);
            } else {
                self.mode = Mode::Confirm { targets, total };
            }
        } else {
            self.execute_delete(targets);
        }
    }

    fn execute_delete(&mut self, targets: Vec<DeletionTarget>) {
        if self.dry_run {
            let total = crate::deletion::freed_for_targets(&targets);
            self.status = format!(
                "Dry run: would free {} from {} director{}",
                human_size(total),
                targets.len(),
                if targets.len() == 1 { "y" } else { "ies" }
            );
            self.mode = Mode::Normal;
            return;
        }

        let count = targets.len();
        self.status = format!(
            "Deleting {} director{}…",
            count,
            if count == 1 { "y" } else { "ies" }
        );
        self.deletion = Some(DeletionRun::start(targets));
        self.mode = Mode::Normal;
    }

    fn apply_deletion_outcome(&mut self, outcome: crate::deletion::DeletionOutcome) {
        let summary = self.session.apply_deletion(outcome);
        if summary.failures.is_empty() {
            self.status = format!(
                "Deleted {} director{} · freed {}",
                summary.removed,
                if summary.removed == 1 { "y" } else { "ies" },
                human_size(summary.freed)
            );
        } else {
            self.status = format!(
                "Freed {} but {} deletion(s) failed: {}",
                human_size(summary.freed),
                summary.failures.len(),
                summary.failures.first().cloned().unwrap_or_default()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artifacts::NODE_MODULES;
    use crate::scan::Found;
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn wait_for_scan(c: &mut Controller) {
        for _ in 0..500 {
            c.poll_scan();
            if !c.is_scanning() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("scan did not finish");
    }

    fn wait_for_deletion(c: &mut Controller) {
        for _ in 0..200 {
            c.poll_deletion();
            if !c.is_deleting() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("deletion did not finish");
    }

    fn found(path: &Path, size: u64) -> Found {
        Found {
            path: path.to_path_buf(),
            kind: NODE_MODULES,
            size,
            shared_bytes: 0,
            shared_inodes: Default::default(),
            modified: None,
            requires_confirm: false,
        }
    }

    fn fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("repo-prune-ctl-{name}-{nanos}"));
        fs::create_dir_all(root.join("a/node_modules")).unwrap();
        fs::write(root.join("a/node_modules/x"), b"hello").unwrap();
        root
    }

    fn controller_with_items(dry_run: bool) -> Controller {
        Controller::with_found(
            PathBuf::from("/root"),
            vec![
                found(Path::new("/root/a/node_modules"), 100),
                found(Path::new("/root/b/target"), 300),
            ],
            ScanOptions::default(),
            dry_run,
            false,
        )
    }

    #[test]
    fn space_acts_immediately_and_prefers_marked_items() {
        let mut c = controller_with_items(true);
        assert!(!c.handle_key(Key::Space));
        assert!(c.status().contains("would free 300 B"));
        assert!(c.status().contains("1 directory"));

        c.handle_key(Key::Char('m')); // mark b/target
        c.handle_key(Key::Down);
        c.handle_key(Key::Char('m')); // mark a/node_modules
        c.handle_key(Key::Space);
        assert!(c.status().contains("would free 400 B"));
        assert!(c.status().contains("2 directories"));
    }

    #[test]
    fn space_does_not_delete_marked_rows_hidden_by_filter() {
        let mut c = controller_with_items(true);
        // Default view: b/target (300), a/node_modules (100).
        c.handle_key(Key::Char('m')); // mark b/target
        c.handle_key(Key::Char('/'));
        for ch in "a/".chars() {
            c.handle_key(Key::Char(ch));
        }
        c.handle_key(Key::Enter);
        // Only a/node_modules (100 B) is visible and under the cursor; the marked
        // b/target (300 B) is hidden and must not be deleted.
        c.handle_key(Key::Space);
        assert!(c.status().contains("would free 100 B"), "{}", c.status());
        assert!(c.status().contains("1 directory"), "{}", c.status());
    }

    #[test]
    fn protected_artifacts_always_require_confirmation() {
        let root = fixture("protected");
        let item = root.join("a/node_modules");
        let mut f = found(&item, 5);
        f.requires_confirm = true;
        let mut c = Controller::with_found(
            root.clone(),
            vec![f],
            ScanOptions::default(),
            false,
            true, // --yes must not bypass confirmation for protected paths
        );
        // Space opens the dialog instead of deleting immediately.
        c.handle_key(Key::Space);
        assert!(matches!(c.mode(), Mode::Confirm { .. }));
        assert!(item.exists());
        c.handle_key(Key::Char('n'));
        assert!(item.exists());

        // Even with Delete key and --yes, confirmation is required.
        c.handle_key(Key::Delete);
        assert!(matches!(c.mode(), Mode::Confirm { .. }));
        c.handle_key(Key::Char('y'));
        wait_for_deletion(&mut c);
        assert!(!item.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn confirm_requires_yes_and_cancel_keeps_artifact() {
        let root = fixture("confirm");
        let item = root.join("a/node_modules");
        let mut c = Controller::with_found(
            root.clone(),
            vec![found(&item, 5)],
            ScanOptions::default(),
            false,
            false,
        );

        c.handle_key(Key::Char('d'));
        assert!(matches!(c.mode(), Mode::Confirm { .. }));
        c.handle_key(Key::Char('n'));
        assert!(matches!(c.mode(), Mode::Normal));
        assert!(c.status().contains("cancelled"));
        assert!(item.exists());

        c.handle_key(Key::Delete);
        assert!(matches!(c.mode(), Mode::Confirm { .. }));
        c.handle_key(Key::Char('y'));
        wait_for_deletion(&mut c);
        assert!(matches!(c.mode(), Mode::Normal));
        assert!(!item.exists());
        assert_eq!(c.session().len(), 0);
        assert!(c.status().contains("Deleted 1 directory"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn ctrl_c_quits_from_filter_and_confirm_modes() {
        let mut c = controller_with_items(true);
        c.handle_key(Key::Char('/'));
        assert!(matches!(c.mode(), Mode::Filter));
        assert!(c.handle_key(Key::Quit));

        let mut c = controller_with_items(false);
        c.handle_key(Key::Delete);
        assert!(matches!(c.mode(), Mode::Confirm { .. }));
        assert!(c.handle_key(Key::Quit));
    }

    #[test]
    fn deletion_blocks_new_actions_until_polled() {
        let root = fixture("deleting");
        let item = root.join("a/node_modules");
        let mut c = Controller::with_found(
            root.clone(),
            vec![found(&item, 5)],
            ScanOptions::default(),
            false,
            true, // --yes
        );
        c.handle_key(Key::Space);
        assert!(c.is_deleting());
        assert!(c.status().starts_with("Deleting 1 directory"));
        // Editing keys are ignored while deletion is in flight.
        assert!(!c.handle_key(Key::Char('m')));
        wait_for_deletion(&mut c);
        assert!(!c.is_deleting());
        assert!(!item.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn filter_editing_applies_and_cancels() {
        let mut c = controller_with_items(true);
        c.handle_key(Key::Char('/'));
        for ch in "targex".chars() {
            c.handle_key(Key::Char(ch));
        }
        c.handle_key(Key::Backspace);
        c.handle_key(Key::Char('t'));
        assert!(matches!(c.mode(), Mode::Filter));
        c.handle_key(Key::Enter);
        assert!(matches!(c.mode(), Mode::Normal));
        assert_eq!(c.session().filter(), "target");
        assert_eq!(c.session().visible().len(), 1);

        c.handle_key(Key::Char('/'));
        c.handle_key(Key::Char('x'));
        c.handle_key(Key::Esc);
        assert!(matches!(c.mode(), Mode::Normal));
        assert_eq!(c.session().filter(), "target");

        // Spaces can be typed while filtering.
        c.handle_key(Key::Char('/'));
        c.handle_key(Key::Space);
        c.handle_key(Key::Char('x'));
        c.handle_key(Key::Enter);
        assert_eq!(c.session().filter(), "target x");
    }

    #[test]
    fn sort_keys_and_esc_clearing_work() {
        let mut c = controller_with_items(true);
        c.handle_key(Key::Char('s'));
        assert!(c.status().contains("Sorted by path (desc)"));
        c.handle_key(Key::Char('S'));
        assert!(c.status().contains("Sorted by path (asc)"));

        c.handle_key(Key::Char('m'));
        c.handle_key(Key::Char('/'));
        c.handle_key(Key::Enter);
        assert!(!c.handle_key(Key::Esc)); // clears filter + marks
        assert_eq!(c.session().filter(), "");
        assert_eq!(c.session().marked_count(), 0);
        assert!(c.handle_key(Key::Esc)); // now quits
    }

    #[test]
    fn page_size_follows_viewport_setting() {
        let found: Vec<Found> = (0..12)
            .map(|i| found(Path::new(&format!("/root/{i}/node_modules")), 100 + i))
            .collect();
        let mut c = Controller::with_found(
            PathBuf::from("/root"),
            found,
            ScanOptions::default(),
            true,
            false,
        );
        c.set_page_size(4);
        c.handle_key(Key::PageDown);
        assert_eq!(c.session().cursor(), 4);
        c.handle_key(Key::PageDown);
        assert_eq!(c.session().cursor(), 8);
        c.handle_key(Key::PageUp);
        assert_eq!(c.session().cursor(), 4);
    }

    #[test]
    fn dry_run_does_not_touch_real_filesystem() {
        let root = fixture("dryrun");
        let item = root.join("a/node_modules");
        let mut c = Controller::with_found(
            root.clone(),
            vec![found(&item, 5)],
            ScanOptions::default(),
            true,
            false,
        );
        c.handle_key(Key::Space);
        assert!(item.exists(), "dry run must not delete real files");
        assert!(c.status().contains("Dry run"));
        assert!(!c.is_deleting());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scan_polling_and_rescan_flow_updates_items() {
        let root = fixture("scan-flow");
        let mut c = Controller::new(root.clone(), ScanOptions::default(), false, false);
        c.start_scan();
        assert!(c.is_scanning());
        wait_for_scan(&mut c);
        assert!(!c.is_scanning());
        assert_eq!(c.session().len(), 1);
        assert!(c.status().contains("Scanned 1 artifact"));

        fs::create_dir_all(root.join("b/node_modules")).unwrap();
        fs::write(root.join("b/node_modules/y"), b"hi").unwrap();
        c.handle_key(Key::Char('r'));
        assert!(c.is_scanning());
        wait_for_scan(&mut c);
        assert_eq!(c.session().len(), 2);
        assert!(c.status().contains("Scanned 2 artifact"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn partial_failure_status_reports_failures() {
        let mut c = controller_with_items(false);
        let outcome = crate::deletion::DeletionOutcome {
            removed_indices: vec![0],
            freed: 100,
            failures: vec!["/root/b/target: permission denied".into()],
        };
        c.apply_deletion_outcome(outcome);
        assert_eq!(c.session().len(), 1);
        assert_eq!(c.session().freed(), 100);
        assert!(c.status().contains("Freed 100 B"));
        assert!(c.status().contains("1 deletion(s) failed"));
        assert!(c.status().contains("/root/b/target"));
    }

    #[test]
    fn scan_keys_ignore_editing_while_scanning() {
        let mut c = Controller::new(PathBuf::from("/root"), ScanOptions::default(), true, false);
        c.start_scan();
        assert!(c.is_scanning());
        assert!(!c.handle_key(Key::Char('m')));
        assert!(c.handle_key(Key::Char('q')));
    }

    #[test]
    fn confirm_and_dry_run_totals_are_hardlink_aware() {
        let shared = |path: &str| {
            let mut f = found(Path::new(path), 0);
            f.shared_bytes = 1000;
            f.shared_inodes.insert(
                (7, 42),
                crate::hardlinks::SharedInode {
                    bytes: 1000,
                    nlink: 2,
                    links_here: 1,
                },
            );
            f
        };
        let items = || {
            vec![
                shared("/root/a/node_modules"),
                shared("/root/b/node_modules"),
            ]
        };
        // Dry run with both holders marked frees the shared bytes once.
        let mut c = Controller::with_found(
            PathBuf::from("/root"),
            items(),
            ScanOptions::default(),
            true,
            false,
        );
        c.handle_key(Key::Char('m'));
        c.handle_key(Key::Down);
        c.handle_key(Key::Char('m'));
        c.handle_key(Key::Space);
        assert!(c.status().contains("would free 1000 B"), "{}", c.status());
        assert!(c.status().contains("2 directories"), "{}", c.status());
        // Confirm dialog total matches.
        let mut c = Controller::with_found(
            PathBuf::from("/root"),
            items(),
            ScanOptions::default(),
            false,
            false,
        );
        c.handle_key(Key::Char('m'));
        c.handle_key(Key::Down);
        c.handle_key(Key::Char('m'));
        c.handle_key(Key::Delete);
        match c.mode() {
            Mode::Confirm { targets, total } => {
                assert_eq!(targets.len(), 2);
                assert_eq!(*total, 1000);
            }
            _ => panic!("expected confirm mode"),
        }
    }
}
