use std::collections::HashMap;
use std::fs;
use std::panic::AssertUnwindSafe;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use rayon::prelude::*;

use crate::artifacts::{classify, ArtifactKind};

/// Live counters updated by the scanner while it runs.
#[derive(Default)]
pub struct ScanProgress {
    dirs: AtomicU64,
    artifacts: AtomicU64,
    bytes: AtomicU64,
    warnings: AtomicU64,
    tracked_skipped: AtomicU64,
    current: Mutex<String>,
    warning_sample: Mutex<Option<String>>,
}

impl ScanProgress {
    pub fn dirs(&self) -> u64 {
        self.dirs.load(Ordering::Relaxed)
    }

    pub fn artifacts(&self) -> u64 {
        self.artifacts.load(Ordering::Relaxed)
    }

    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    pub fn warnings(&self) -> u64 {
        self.warnings.load(Ordering::Relaxed)
    }

    pub fn tracked_skipped(&self) -> u64 {
        self.tracked_skipped.load(Ordering::Relaxed)
    }

    pub fn warning_sample(&self) -> Option<String> {
        self.warning_sample.lock().ok().and_then(|s| s.clone())
    }

    pub fn current(&self) -> String {
        self.current.lock().map(|s| s.clone()).unwrap_or_default()
    }

    fn set_current(&self, path: &Path) {
        if let Ok(mut cur) = self.current.lock() {
            *cur = path.display().to_string();
        }
    }

    fn record_warning(&self, message: String) {
        self.warnings.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut sample) = self.warning_sample.lock() {
            if sample.is_none() {
                *sample = Some(message);
            }
        }
    }
}

/// Immutable snapshot of an in-flight scan, for display adapters.
#[derive(Debug, Clone, Default)]
pub struct ProgressSnapshot {
    pub dirs: u64,
    pub artifacts: u64,
    pub bytes: u64,
    pub warnings: u64,
    pub warning_sample: Option<String>,
    pub current: String,
    pub elapsed: Duration,
}

/// Final result of a scan run.
pub struct ScanOutcome {
    pub found: Vec<Found>,
    pub elapsed: Duration,
    pub dirs: u64,
    pub warnings: u64,
    pub warning_sample: Option<String>,
    pub tracked_skipped: u64,
}

pub enum ScanStatus {
    Running(ProgressSnapshot),
    Done(ScanOutcome),
    Failed(String),
}

/// Handle to a background scan: owns the thread, channel and progress counters.
pub struct ScanRun {
    rx: Receiver<Result<Vec<Found>, String>>,
    progress: Arc<ScanProgress>,
    started: Instant,
}

impl ScanRun {
    pub fn start(root: PathBuf, opts: ScanOptions) -> Self {
        let progress = Arc::new(ScanProgress::default());
        let (tx, rx) = mpsc::channel();
        let start_progress = progress.clone();
        let started = Instant::now();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                scan_with_progress(&root, &opts, &start_progress)
            }))
            .map_err(|_| "scanner thread panicked".to_string());
            let _ = tx.send(result);
        });
        Self {
            rx,
            progress,
            started,
        }
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            dirs: self.progress.dirs(),
            artifacts: self.progress.artifacts(),
            bytes: self.progress.bytes(),
            warnings: self.progress.warnings(),
            warning_sample: self.progress.warning_sample(),
            current: self.progress.current(),
            elapsed: self.started.elapsed(),
        }
    }

    /// Poll without blocking. Returns `Done` once; callers drop the run afterwards.
    pub fn status(&mut self) -> ScanStatus {
        match self.rx.try_recv() {
            Ok(Ok(found)) => ScanStatus::Done(ScanOutcome {
                found,
                elapsed: self.started.elapsed(),
                dirs: self.progress.dirs(),
                warnings: self.progress.warnings(),
                warning_sample: self.progress.warning_sample(),
                tracked_skipped: self.progress.tracked_skipped(),
            }),
            Ok(Err(err)) => ScanStatus::Failed(err),
            Err(TryRecvError::Empty) => ScanStatus::Running(self.snapshot()),
            Err(TryRecvError::Disconnected) => {
                ScanStatus::Failed("scanner thread stopped without a result".into())
            }
        }
    }

    /// Block until the scan finishes, reporting progress snapshots to `on_progress`.
    pub fn drive<F>(&mut self, mut on_progress: F) -> Result<ScanOutcome, String>
    where
        F: FnMut(&ProgressSnapshot),
    {
        loop {
            match self.status() {
                ScanStatus::Running(snapshot) => {
                    on_progress(&snapshot);
                    thread::sleep(Duration::from_millis(100));
                }
                ScanStatus::Done(outcome) => return Ok(outcome),
                ScanStatus::Failed(err) => return Err(err),
            }
        }
    }
}

/// One hardlinked file whose other links may live outside the artifact,
/// e.g. in a pnpm/bun global store. Deleting the artifact only releases
/// these bytes once every link is gone.
#[derive(Debug, Clone, Copy)]
pub struct SharedInode {
    pub bytes: u64,
    /// Total hardlinks to this file on disk at scan time.
    pub nlink: u64,
    /// Links inside this artifact.
    pub links_here: u64,
}

#[derive(Debug, Clone)]
pub struct Found {
    pub path: PathBuf,
    pub kind: ArtifactKind,
    /// Bytes deleting this artifact alone actually releases. Files hardlinked
    /// from outside the artifact are excluded; see `shared_bytes`.
    pub size: u64,
    /// Bytes that survive deleting this artifact because a hardlink outside
    /// it (typically a package-manager store) still points at them.
    pub shared_bytes: u64,
    /// Per-inode detail behind `shared_bytes`, kept so totals over several
    /// artifacts and post-deletion updates stay accurate without a rescan.
    pub shared_inodes: HashMap<(u64, u64), SharedInode>,
    pub modified: Option<SystemTime>,
    /// Git-tracked artifacts, or artifacts not ignored by git, always require
    /// explicit confirmation before deletion.
    pub requires_confirm: bool,
}

impl Found {
    /// Record that `deleted` was removed from disk: its links no longer hold
    /// shared bytes back, so some of this artifact's shared bytes may now be
    /// freed by deleting this artifact alone. Call only after a confirmed
    /// successful deletion.
    pub fn forget_deleted_links(&mut self, deleted: &Found) {
        for (key, gone) in &deleted.shared_inodes {
            let promote = match self.shared_inodes.get_mut(key) {
                Some(entry) => {
                    entry.nlink = entry.nlink.saturating_sub(gone.links_here);
                    entry.links_here >= entry.nlink
                }
                None => false,
            };
            if promote {
                if let Some(entry) = self.shared_inodes.remove(key) {
                    self.size += entry.bytes;
                    self.shared_bytes = self.shared_bytes.saturating_sub(entry.bytes);
                }
            }
        }
    }
}

/// Bytes released by deleting every artifact in `items` together: each
/// artifact's own freed bytes, plus shared inodes whose links all live
/// inside the set.
pub fn combined_freed<'a>(items: impl Iterator<Item = &'a Found>) -> u64 {
    let items: Vec<&Found> = items.collect();
    let own: u64 = items.iter().map(|f| f.size).sum();
    own + shared_totals(&items)
        .into_values()
        .filter(|(bytes, nlink, links)| {
            let _ = bytes;
            links >= nlink
        })
        .map(|(bytes, _, _)| bytes)
        .sum::<u64>()
}

/// Bytes that stay on disk even after deleting every artifact in `items`,
/// because a link outside the set (e.g. a package-manager store) remains.
pub fn combined_shared<'a>(items: impl Iterator<Item = &'a Found>) -> u64 {
    let items: Vec<&Found> = items.collect();
    shared_totals(&items)
        .into_values()
        .filter(|(_, nlink, links)| links < nlink)
        .map(|(bytes, _, _)| bytes)
        .sum()
}

/// (bytes, nlink, links inside the set) per shared inode across `items`.
fn shared_totals(items: &[&Found]) -> HashMap<(u64, u64), (u64, u64, u64)> {
    let mut totals: HashMap<(u64, u64), (u64, u64, u64)> = HashMap::new();
    for found in items {
        for (key, inode) in &found.shared_inodes {
            let entry = totals.entry(*key).or_insert((inode.bytes, inode.nlink, 0));
            entry.2 += inode.links_here;
        }
    }
    totals
}

#[derive(Debug, Clone, Default)]
pub struct ScanOptions {
    pub max_depth: Option<usize>,
    pub exclude: Vec<String>,
    /// Also include artifact directories tracked by git (skipped by default).
    pub include_tracked: bool,
    /// Lowercased kind ids or categories to keep. Empty means everything.
    pub types: Vec<String>,
}

impl ScanOptions {
    pub fn kind_allowed(&self, kind: &ArtifactKind) -> bool {
        if self.types.is_empty() {
            return true;
        }
        self.types.iter().any(|t| kind.matches_query(t))
    }

    fn excluded(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|n| n.to_str())
            .map(|name| self.exclude.iter().any(|pat| glob_match(pat, name)))
            .unwrap_or(false)
    }
}

/// Simple glob matching supporting `*` (any sequence) and `?` (one character).
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star, mut backtrack) = (None, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            pi += 1;
            backtrack = ti;
        } else if let Some(s) = star {
            pi = s + 1;
            backtrack += 1;
            ti = backtrack;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

struct GitFlags {
    tracked: bool,
    requires_confirm: bool,
}

/// Inspect git state for a candidate artifact directory.
fn git_flags(dir: &Path) -> GitFlags {
    if find_git_root(dir).is_none() {
        return GitFlags {
            tracked: false,
            requires_confirm: false,
        };
    }
    let tracked = git_ls_files(dir);
    if tracked {
        return GitFlags {
            tracked: true,
            requires_confirm: true,
        };
    }
    let ignored = git_check_ignore(dir);
    GitFlags {
        tracked: false,
        requires_confirm: !ignored,
    }
}

fn find_git_root(dir: &Path) -> Option<PathBuf> {
    let mut current = Some(dir);
    while let Some(path) = current {
        if path.join(".git").exists() {
            return Some(path.to_path_buf());
        }
        current = path.parent();
    }
    None
}

fn git_ls_files(dir: &Path) -> bool {
    let Ok(output) = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["ls-files", "-z", "--", "."])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return false;
    };
    output.status.success() && !output.stdout.is_empty()
}

fn git_check_ignore(dir: &Path) -> bool {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["check-ignore", "-q", "--", "."])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Scan `root` for removable artifact directories, largest first, updating
/// `progress` counters as directories are visited.
pub fn scan_with_progress(root: &Path, opts: &ScanOptions, progress: &ScanProgress) -> Vec<Found> {
    // The scan root itself can be an artifact (e.g. running from inside node_modules).
    if let Some(kind) = classify(root) {
        if opts.kind_allowed(&kind) {
            let flags = git_flags(root);
            if !opts.include_tracked && flags.tracked {
                progress.tracked_skipped.fetch_add(1, Ordering::Relaxed);
                return Vec::new();
            }
            progress.set_current(root);
            let breakdown = dir_size_with(root, Some(progress));
            let modified = fs::metadata(root).and_then(|m| m.modified()).ok();
            progress.artifacts.fetch_add(1, Ordering::Relaxed);
            progress.bytes.fetch_add(breakdown.freed, Ordering::Relaxed);
            return vec![Found {
                path: root.to_path_buf(),
                kind,
                size: breakdown.freed,
                shared_bytes: breakdown.shared_bytes(),
                shared_inodes: breakdown.shared,
                modified,
                requires_confirm: flags.requires_confirm,
            }];
        }
    }
    scan_dir(root, opts, progress, 0)
}

fn scan_dir(dir: &Path, opts: &ScanOptions, progress: &ScanProgress, depth: usize) -> Vec<Found> {
    if let Some(max) = opts.max_depth {
        if depth >= max {
            return Vec::new();
        }
    }

    progress.dirs.fetch_add(1, Ordering::Relaxed);
    progress.set_current(dir);

    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) => {
            progress.record_warning(format!("cannot read {}: {e}", dir.display()));
            return Vec::new();
        }
    };

    let children: Vec<PathBuf> = read
        .flatten()
        .filter(|entry| {
            // Do not follow symlinks and never descend into VCS metadata.
            let ft = entry.file_type();
            let is_dir = ft.map(|t| t.is_dir() && !t.is_symlink()).unwrap_or(false);
            if !is_dir {
                return false;
            }
            let name = entry.file_name();
            name != ".git" && name != ".hg" && name != ".svn"
        })
        .map(|entry| entry.path())
        .filter(|path| !opts.excluded(path))
        .collect();

    children
        .into_par_iter()
        .flat_map(|path| {
            if let Some(kind) = classify(&path) {
                if opts.kind_allowed(&kind) {
                    let flags = git_flags(&path);
                    if !opts.include_tracked && flags.tracked {
                        progress.tracked_skipped.fetch_add(1, Ordering::Relaxed);
                        return Vec::new();
                    }
                    progress.set_current(&path);
                    let breakdown = dir_size_with(&path, Some(progress));
                    let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
                    progress.artifacts.fetch_add(1, Ordering::Relaxed);
                    progress.bytes.fetch_add(breakdown.freed, Ordering::Relaxed);
                    vec![Found {
                        path,
                        kind,
                        size: breakdown.freed,
                        shared_bytes: breakdown.shared_bytes(),
                        shared_inodes: breakdown.shared,
                        modified,
                        requires_confirm: flags.requires_confirm,
                    }]
                } else {
                    // Not the requested kind: descend so requested kinds nested
                    // inside other artifacts are still found.
                    scan_dir(&path, opts, progress, depth + 1)
                }
            } else {
                scan_dir(&path, opts, progress, depth + 1)
            }
        })
        .collect()
}

/// Size of an artifact split by what deleting it would actually release.
#[derive(Default)]
struct SizeBreakdown {
    freed: u64,
    /// Hardlinked files not yet known to be fully inside the artifact,
    /// keyed by (device, inode).
    shared: HashMap<(u64, u64), SharedInode>,
}

impl SizeBreakdown {
    fn shared_bytes(&self) -> u64 {
        self.shared.values().map(|i| i.bytes).sum()
    }

    fn merge(mut self, other: SizeBreakdown) -> SizeBreakdown {
        self.freed += other.freed;
        for (key, inode) in other.shared {
            let entry = self.shared.entry(key).or_insert(SharedInode {
                bytes: inode.bytes,
                nlink: inode.nlink,
                links_here: 0,
            });
            entry.links_here += inode.links_here;
        }
        self
    }

    /// Once the whole artifact has been walked, inodes whose links all live
    /// inside it are freed by deleting it; the rest stay shared.
    fn finish(mut self) -> SizeBreakdown {
        let fully_inside: Vec<(u64, u64)> = self
            .shared
            .iter()
            .filter(|(_, inode)| inode.links_here >= inode.nlink)
            .map(|(key, _)| *key)
            .collect();
        for key in fully_inside {
            if let Some(inode) = self.shared.remove(&key) {
                self.freed += inode.bytes;
            }
        }
        self
    }
}

/// (device, inode, link count) for a file with more than one hardlink.
/// Platforms without a cheap link count return `None`, and the file counts
/// as freed, matching the pre-hardlink-aware behaviour.
#[cfg(unix)]
fn shared_identity(metadata: &fs::Metadata) -> Option<(u64, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    (metadata.nlink() > 1).then(|| (metadata.dev(), metadata.ino(), metadata.nlink()))
}

#[cfg(not(unix))]
fn shared_identity(_metadata: &fs::Metadata) -> Option<(u64, u64, u64)> {
    None
}

/// Size of regular files under `dir`, without following symlinks, split
/// into bytes deleting `dir` releases and bytes hardlinked from outside it
/// (e.g. a pnpm/bun store). Traversal is parallelised with rayon; each
/// subtree returns its own breakdown and the caller merges them.
fn dir_size_with(dir: &Path, progress: Option<&ScanProgress>) -> SizeBreakdown {
    dir_size_walk(dir, progress).finish()
}

fn dir_size_walk(dir: &Path, progress: Option<&ScanProgress>) -> SizeBreakdown {
    let read = match fs::read_dir(dir) {
        Ok(read) => read,
        Err(e) => {
            if let Some(p) = progress {
                p.record_warning(format!("cannot read {}: {e}", dir.display()));
            }
            return SizeBreakdown::default();
        }
    };
    let entries: Vec<(PathBuf, bool, bool)> = read
        .flatten()
        .filter_map(|entry| match entry.file_type() {
            Ok(ft) => Some((entry.path(), ft.is_dir(), ft.is_file())),
            Err(e) => {
                if let Some(p) = progress {
                    p.record_warning(format!("cannot stat {}: {e}", entry.path().display()));
                }
                None
            }
        })
        .collect();

    entries
        .into_par_iter()
        .map(|(path, is_dir, is_file)| {
            let mut out = SizeBreakdown::default();
            if is_dir {
                out = out.merge(dir_size_walk(&path, progress));
            } else if is_file {
                match fs::metadata(&path) {
                    Ok(m) => match shared_identity(&m) {
                        Some((dev, ino, nlink)) => {
                            out.shared.insert(
                                (dev, ino),
                                SharedInode {
                                    bytes: m.len(),
                                    nlink,
                                    links_here: 1,
                                },
                            );
                        }
                        None => out.freed += m.len(),
                    },
                    Err(e) => {
                        if let Some(p) = progress {
                            p.record_warning(format!("cannot stat {}: {e}", path.display()));
                        }
                    }
                }
            }
            out
        })
        .reduce(SizeBreakdown::default, SizeBreakdown::merge)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_fixture(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("repo-prune-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_artifacts_and_skips_nested_ones() {
        let root = temp_fixture("basic");
        let nm = root.join("a/node_modules/inner/node_modules");
        fs::create_dir_all(&nm).unwrap();
        fs::write(nm.join("blob.bin"), vec![0u8; 1000]).unwrap();
        fs::write(root.join("a/package.json"), "{}").unwrap();
        fs::write(root.join("a/notes.txt"), vec![1u8; 500]).unwrap();

        // A bare `target` without Cargo.toml must not be detected.
        fs::create_dir_all(root.join("fake/target")).unwrap();
        fs::write(root.join("fake/target/x"), vec![0u8; 10]).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1, "found: {found:?}");
        assert_eq!(found[0].kind.id, "node-modules");
        assert_eq!(found[0].size, 1000);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scan_run_reports_done_with_outcome() {
        let root = temp_fixture("run");
        fs::create_dir_all(root.join("a/node_modules")).unwrap();
        fs::write(root.join("a/node_modules/x"), vec![0u8; 10]).unwrap();

        let mut run = ScanRun::start(root.clone(), ScanOptions::default());
        let deadline = Instant::now() + Duration::from_secs(5);
        let outcome = loop {
            match run.status() {
                ScanStatus::Done(out) => break out,
                ScanStatus::Failed(err) => panic!("scan run failed: {err}"),
                ScanStatus::Running(_) => {
                    assert!(Instant::now() < deadline, "scan run timed out");
                    thread::sleep(Duration::from_millis(10));
                }
            }
        };
        assert_eq!(outcome.found.len(), 1);
        assert!(outcome.dirs >= 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn scan_run_drive_reports_outcome_and_progress() {
        let root = temp_fixture("drive");
        fs::create_dir_all(root.join("a/node_modules")).unwrap();
        fs::write(root.join("a/node_modules/x"), vec![0u8; 4]).unwrap();

        let mut run = ScanRun::start(root.clone(), ScanOptions::default());
        let outcome = run.drive(|_| {}).expect("scan should succeed");
        assert_eq!(outcome.found.len(), 1);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn root_that_is_an_artifact_is_scanned() {
        let root = temp_fixture("rootart");
        let nm = root.join("project/node_modules");
        fs::create_dir_all(&nm).unwrap();
        fs::write(nm.join("x"), vec![0u8; 12]).unwrap();
        fs::create_dir_all(root.join("project/node_modules/pkg")).unwrap();

        let found = scan_with_progress(&nm, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, nm);
        assert_eq!(found[0].kind.id, "node-modules");
        assert_eq!(found[0].size, 12);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn exclude_patterns_support_globs() {
        let root = temp_fixture("glob");
        for name in ["build-one", "build-two", "node_modules"] {
            let dir = root.join("proj").join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("x"), vec![0u8; 4]).unwrap();
        }
        let opts = ScanOptions {
            exclude: vec!["build-*".into()],
            ..Default::default()
        };
        let found = scan_with_progress(&root, &opts, &ScanProgress::default());
        let kinds: Vec<&str> = found.iter().map(|f| f.kind.id).collect();
        assert!(kinds.contains(&"node-modules"));
        assert!(!found
            .iter()
            .any(|f| f.path.to_string_lossy().contains("build-")));

        assert!(glob_match("build-*", "build-debug"));
        assert!(!glob_match("build-*", "mybuild"));
        assert!(glob_match("a?c", "abc"));
        assert!(!glob_match("a?c", "abbc"));
        assert!(glob_match("*", "anything"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn type_filter_still_finds_nested_requested_kinds() {
        let root = temp_fixture("nested");
        let target = root.join("proj/target");
        let nested = target.join("node_modules");
        fs::create_dir_all(&nested).unwrap();
        fs::write(nested.join("x"), vec![0u8; 7]).unwrap();
        fs::write(root.join("proj/Cargo.toml"), "[package]").unwrap();

        let opts = ScanOptions {
            types: vec!["node-modules".into()],
            ..Default::default()
        };
        let found = scan_with_progress(&root, &opts, &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, nested);
        assert_eq!(found[0].kind.id, "node-modules");

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn max_depth_limits_nested_traversal() {
        let root = temp_fixture("depth");
        fs::create_dir_all(root.join("node_modules")).unwrap();
        fs::create_dir_all(root.join("a/node_modules")).unwrap();

        let opts = ScanOptions {
            max_depth: Some(1),
            ..Default::default()
        };
        let found = scan_with_progress(&root, &opts, &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, root.join("node_modules"));

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_neither_artifacts_nor_counted_in_size() {
        use std::os::unix::fs::symlink;

        let root = temp_fixture("symlink");
        let real = root.join("a/node_modules");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("real"), vec![0u8; 10]).unwrap();

        let outside = temp_fixture("symlink-outside");
        fs::write(outside.join("big"), vec![0u8; 1000]).unwrap();
        symlink(&outside, real.join("linked-dir")).unwrap();
        symlink(outside.join("big"), real.join("linked-file")).unwrap();
        symlink(&real, root.join("linked-node_modules")).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, real);
        assert_eq!(found[0].size, 10);

        fs::remove_dir_all(&root).unwrap();
        fs::remove_dir_all(&outside).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn hardlink_outside_artifact_is_not_counted_as_freed() {
        // pnpm/bun style: the store keeps a link, so deleting the artifact
        // frees nothing for that file.
        let root = temp_fixture("hardlink-outside");
        let nm = root.join("a/node_modules");
        fs::create_dir_all(&nm).unwrap();
        let store_file = root.join("store-pkg.bin");
        fs::write(&store_file, vec![0u8; 1000]).unwrap();
        fs::hard_link(&store_file, nm.join("pkg.bin")).unwrap();
        fs::write(nm.join("own.bin"), vec![0u8; 50]).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size, 50, "only the unshared file is freed");
        assert_eq!(found[0].shared_bytes, 1000);

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn two_links_inside_same_artifact_count_freed_once() {
        let root = temp_fixture("hardlink-inside");
        let nm = root.join("a/node_modules");
        fs::create_dir_all(&nm).unwrap();
        fs::write(nm.join("pkg.bin"), vec![0u8; 1000]).unwrap();
        fs::hard_link(nm.join("pkg.bin"), nm.join("pkg-copy.bin")).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].size, 1000, "counted once, not per link");
        assert_eq!(found[0].shared_bytes, 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn marking_both_link_holders_counts_freed_but_one_does_not() {
        // One link in A, one in B, none elsewhere: deleting both frees the
        // bytes, deleting either alone frees nothing.
        let root = temp_fixture("hardlink-pair");
        let a = root.join("a/node_modules");
        let b = root.join("b/node_modules");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("pkg.bin"), vec![0u8; 1000]).unwrap();
        fs::hard_link(a.join("pkg.bin"), b.join("pkg.bin")).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 2);
        for f in &found {
            assert_eq!(f.size, 0);
            assert_eq!(f.shared_bytes, 1000);
        }
        assert_eq!(combined_freed(found.iter()), 1000);
        assert_eq!(combined_freed(found.iter().take(1)), 0);

        fs::remove_dir_all(&root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn store_link_keeps_bytes_shared_even_deleting_every_artifact() {
        // Store + A + B = 3 links: deleting both artifacts still frees 0.
        let root = temp_fixture("hardlink-store");
        let a = root.join("a/node_modules");
        let b = root.join("b/node_modules");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let store_file = root.join("store-pkg.bin");
        fs::write(&store_file, vec![0u8; 1000]).unwrap();
        fs::hard_link(&store_file, a.join("pkg.bin")).unwrap();
        fs::hard_link(&store_file, b.join("pkg.bin")).unwrap();

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 2);
        assert_eq!(combined_freed(found.iter()), 0);
        assert_eq!(combined_shared(found.iter()), 1000);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn git_tracked_artifacts_are_skipped_unless_enabled() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let root = temp_fixture("git");
        fs::create_dir_all(root.join("tracked/node_modules")).unwrap();
        fs::write(root.join("tracked/node_modules/x"), vec![0u8; 10]).unwrap();
        fs::create_dir_all(root.join("untracked/node_modules")).unwrap();
        fs::write(root.join("untracked/node_modules/y"), vec![0u8; 20]).unwrap();

        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["add", "tracked/node_modules/x"])
            .status()
            .unwrap()
            .success());

        let progress = ScanProgress::default();
        let found = scan_with_progress(&root, &ScanOptions::default(), &progress);
        assert_eq!(found.len(), 1);
        assert!(found[0].path.ends_with("untracked/node_modules"));
        assert_eq!(progress.tracked_skipped(), 1);

        let opts = ScanOptions {
            include_tracked: true,
            ..Default::default()
        };
        let progress = ScanProgress::default();
        let found = scan_with_progress(&root, &opts, &progress);
        assert_eq!(found.len(), 2);
        assert_eq!(progress.tracked_skipped(), 0);
        let tracked = found
            .iter()
            .find(|f| f.path.ends_with("tracked/node_modules"))
            .unwrap();
        assert!(tracked.requires_confirm);
        let untracked = found
            .iter()
            .find(|f| f.path.ends_with("untracked/node_modules"))
            .unwrap();
        // In a git repo, an artifact not ignored by git requires confirmation.
        assert!(untracked.requires_confirm);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unignored_artifacts_in_a_git_repo_require_confirmation() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let root = temp_fixture("gitignore");
        fs::create_dir_all(root.join("ignored/node_modules")).unwrap();
        fs::write(root.join("ignored/node_modules/x"), vec![0u8; 5]).unwrap();
        fs::create_dir_all(root.join("unignored/node_modules")).unwrap();
        fs::write(root.join("unignored/node_modules/y"), vec![0u8; 5]).unwrap();
        fs::write(root.join(".gitignore"), "ignored/node_modules/\n").unwrap();
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        let ignored = found
            .iter()
            .find(|f| f.path.ends_with("ignored/node_modules"))
            .unwrap();
        let unignored = found
            .iter()
            .find(|f| f.path.ends_with("unignored/node_modules"))
            .unwrap();
        assert!(!ignored.requires_confirm);
        assert!(unignored.requires_confirm);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn git_repo_without_gitignore_still_requires_confirmation() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let root = temp_fixture("no-gitignore");
        fs::create_dir_all(root.join("project/node_modules")).unwrap();
        fs::write(root.join("project/node_modules/x"), vec![0u8; 5]).unwrap();
        assert!(Command::new("git")
            .arg("-C")
            .arg(&root)
            .args(["init", "-q"])
            .status()
            .unwrap()
            .success());

        let found = scan_with_progress(&root, &ScanOptions::default(), &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert!(found[0].requires_confirm);

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn unreadable_dirs_are_reported_as_warnings() {
        let root = temp_fixture("warnings");
        let secret = root.join("secret");
        fs::create_dir_all(&secret).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
            let progress = ScanProgress::default();
            let _ = scan_with_progress(&root, &ScanOptions::default(), &progress);
            // If the process can still read the directory (e.g. root), skip the assertion.
            if fs::read_dir(&secret).is_err() {
                assert!(progress.warnings() >= 1);
                assert!(progress.warning_sample().is_some());
            }
            fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).unwrap();
        }
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn filters_by_type_and_excludes_dirs() {
        let root = temp_fixture("filter");
        fs::create_dir_all(root.join("a/__pycache__")).unwrap();
        fs::write(root.join("a/__pycache__/m.pyc"), vec![0u8; 42]).unwrap();
        fs::create_dir_all(root.join("b/node_modules")).unwrap();
        fs::write(root.join("b/node_modules/x"), vec![0u8; 42]).unwrap();
        fs::create_dir_all(root.join("skip/node_modules")).unwrap();
        fs::write(root.join("skip/node_modules/x"), vec![0u8; 42]).unwrap();

        let opts = ScanOptions {
            types: vec!["python".into()],
            exclude: vec!["skip".into()],
            ..Default::default()
        };
        let found = scan_with_progress(&root, &opts, &ScanProgress::default());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].kind.id, "pycache");

        fs::remove_dir_all(&root).unwrap();
    }
}
