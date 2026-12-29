//! Deletion of artifact targets and structured reporting of what happened.
//!
//! Sizes come from the scan result, so deleting never re-walks the tree.
//! The filesystem call is injected for tests; production uses `remove_dir_all`.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct DeletionTarget {
    pub index: usize,
    pub path: PathBuf,
    /// Bytes deleting this target alone releases.
    pub size: u64,
    /// Hardlinked inodes shared with outside this target, keyed by
    /// (device, inode); they count as freed only when every link is inside
    /// the successfully deleted set.
    pub shared_inodes: HashMap<(u64, u64), crate::scan::SharedInode>,
    pub requires_confirm: bool,
}

/// Incremental freed-bytes accounting over a growing set of targets.
///
/// Own sizes count immediately; a shared inode counts exactly when the
/// links inside the set reach its total link count, and only once.
#[derive(Default)]
struct FreedAccumulator {
    freed: u64,
    /// (bytes, nlink, links inside the set, already counted) per inode.
    shared: HashMap<(u64, u64), (u64, u64, u64, bool)>,
}

impl FreedAccumulator {
    /// Add one target; returns the additional bytes this addition frees.
    fn add(&mut self, target: &DeletionTarget) -> u64 {
        let mut delta = target.size;
        for (key, inode) in &target.shared_inodes {
            let entry = self
                .shared
                .entry(*key)
                .or_insert((inode.bytes, inode.nlink, 0, false));
            entry.2 += inode.links_here;
            if !entry.3 && entry.2 >= entry.1 {
                entry.3 = true;
                delta += entry.0;
            }
        }
        self.freed += delta;
        delta
    }
}

/// Bytes released by deleting every target in `targets` together.
pub fn freed_for_targets(targets: &[DeletionTarget]) -> u64 {
    let mut acc = FreedAccumulator::default();
    for target in targets {
        acc.add(target);
    }
    acc.freed
}

#[derive(Default)]
pub struct DeletionOutcome {
    pub removed_indices: Vec<usize>,
    pub freed: u64,
    pub failures: Vec<String>,
}

/// Live counters updated by a background deletion.
#[derive(Default)]
pub struct DeletionProgress {
    done: AtomicU64,
    total: AtomicU64,
    freed: AtomicU64,
    failures: AtomicU64,
    current: Mutex<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DeletionProgressSnapshot {
    pub done: u64,
    pub total: u64,
    pub freed: u64,
    pub failures: u64,
    pub current: String,
    pub elapsed: Duration,
}

impl DeletionProgress {
    fn set_current(&self, path: &Path) {
        if let Ok(mut current) = self.current.lock() {
            *current = path.display().to_string();
        }
    }

    fn clear_current(&self) {
        if let Ok(mut current) = self.current.lock() {
            current.clear();
        }
    }

    fn snapshot(&self, started: Instant) -> DeletionProgressSnapshot {
        DeletionProgressSnapshot {
            done: self.done.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            freed: self.freed.load(Ordering::Relaxed),
            failures: self.failures.load(Ordering::Relaxed),
            current: self.current.lock().map(|s| s.clone()).unwrap_or_default(),
            elapsed: started.elapsed(),
        }
    }
}

fn execute_with_progress<F>(
    targets: &[DeletionTarget],
    mut remove: F,
    progress: Option<&DeletionProgress>,
) -> DeletionOutcome
where
    F: FnMut(&Path) -> io::Result<()>,
{
    if let Some(progress) = progress {
        progress
            .total
            .store(targets.len() as u64, Ordering::Relaxed);
    }
    let mut outcome = DeletionOutcome::default();
    let mut freed_acc = FreedAccumulator::default();
    for target in targets {
        if let Some(progress) = progress {
            progress.set_current(&target.path);
        }
        match remove(&target.path) {
            Ok(()) => {
                outcome.removed_indices.push(target.index);
                // Freed accumulates over the succeeded set so a shared
                // inode counts exactly when its last link holder is deleted,
                // and never for a target whose deletion failed.
                let delta = freed_acc.add(target);
                if let Some(progress) = progress {
                    progress.done.fetch_add(1, Ordering::Relaxed);
                    progress.freed.fetch_add(delta, Ordering::Relaxed);
                }
                outcome.freed = freed_acc.freed;
            }
            Err(e) => {
                outcome
                    .failures
                    .push(format!("{}: {e}", target.path.display()));
                if let Some(progress) = progress {
                    progress.failures.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    if let Some(progress) = progress {
        progress.clear_current();
    }
    outcome
}

pub enum DeletionStatus {
    Running,
    Done(DeletionOutcome),
    Failed(String),
}

/// Handle to a background deletion: owns the worker thread and result channel.
pub struct DeletionRun {
    rx: Receiver<DeletionOutcome>,
    progress: Arc<DeletionProgress>,
    started: Instant,
}

impl DeletionRun {
    pub fn start(targets: Vec<DeletionTarget>) -> Self {
        let (tx, rx) = mpsc::channel();
        let progress = Arc::new(DeletionProgress::default());
        let worker_progress = progress.clone();
        let started = Instant::now();
        thread::spawn(move || {
            let outcome = execute_with_progress(
                &targets,
                |path| fs::remove_dir_all(path),
                Some(&worker_progress),
            );
            let _ = tx.send(outcome);
        });
        Self {
            rx,
            progress,
            started,
        }
    }

    pub fn progress(&self) -> DeletionProgressSnapshot {
        self.progress.snapshot(self.started)
    }

    pub fn status(&mut self) -> DeletionStatus {
        match self.rx.try_recv() {
            Ok(outcome) => DeletionStatus::Done(outcome),
            Err(TryRecvError::Empty) => DeletionStatus::Running,
            Err(TryRecvError::Disconnected) => {
                DeletionStatus::Failed("deletion thread stopped without a result".into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn targets() -> Vec<DeletionTarget> {
        vec![
            DeletionTarget {
                index: 1,
                path: PathBuf::from("/root/a/node_modules"),
                size: 100,
                shared_inodes: Default::default(),
                requires_confirm: false,
            },
            DeletionTarget {
                index: 3,
                path: PathBuf::from("/root/b/target"),
                size: 300,
                shared_inodes: Default::default(),
                requires_confirm: false,
            },
        ]
    }

    #[test]
    fn success_uses_known_sizes_and_reports_indices() {
        let outcome = execute_with_progress(&targets(), |_| Ok(()), None);
        assert_eq!(outcome.removed_indices, vec![1, 3]);
        assert_eq!(outcome.freed, 400);
        assert!(outcome.failures.is_empty());
    }

    #[test]
    fn deletion_run_completes_on_background_thread() {
        let dir = std::env::temp_dir().join(format!(
            "repo-prune-delrun-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x"), b"1234").unwrap();
        let target = DeletionTarget {
            index: 0,
            path: dir.clone(),
            size: 4,
            shared_inodes: Default::default(),
            requires_confirm: false,
        };
        let mut run = DeletionRun::start(vec![target]);
        let outcome = loop {
            match run.status() {
                DeletionStatus::Done(outcome) => break outcome,
                DeletionStatus::Failed(err) => panic!("deletion failed: {err}"),
                DeletionStatus::Running => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        };
        assert!(!dir.exists());
        assert_eq!(outcome.freed, 4);
        assert_eq!(outcome.removed_indices, vec![0]);
    }

    #[test]
    fn progress_tracks_completed_targets() {
        let progress = DeletionProgress::default();
        let outcome = execute_with_progress(&targets(), |_| Ok(()), Some(&progress));
        assert_eq!(outcome.freed, 400);
        let snap = progress.snapshot(Instant::now());
        assert_eq!(snap.done, 2);
        assert_eq!(snap.total, 2);
        assert_eq!(snap.freed, 400);
        assert_eq!(snap.failures, 0);
    }

    #[test]
    fn partial_failure_keeps_successes_and_reports_failed_path() {
        let outcome = execute_with_progress(
            &targets(),
            |path| {
                if path.ends_with("target") {
                    Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"))
                } else {
                    Ok(())
                }
            },
            None,
        );
        assert_eq!(outcome.removed_indices, vec![1]);
        assert_eq!(outcome.freed, 100);
        assert_eq!(outcome.failures.len(), 1);
        assert!(outcome.failures[0].contains("/root/b/target"));
        assert!(outcome.failures[0].contains("denied"));
    }

    fn shared_target(index: usize, path: &str, links_here: u64, nlink: u64) -> DeletionTarget {
        let mut shared_inodes = HashMap::new();
        shared_inodes.insert(
            (7, 42),
            crate::scan::SharedInode {
                bytes: 1000,
                nlink,
                links_here,
            },
        );
        DeletionTarget {
            index,
            path: PathBuf::from(path),
            size: 0,
            shared_inodes,
            requires_confirm: false,
        }
    }

    #[test]
    fn freed_for_targets_dedupes_multiple_links_of_same_inode() {
        // One target holding both links of a 1000-byte file frees it once.
        let one = vec![shared_target(0, "/root/a/node_modules", 2, 2)];
        assert_eq!(freed_for_targets(&one), 1000);
        // Two targets each holding one link: alone 0, together 1000 once.
        let both = vec![
            shared_target(0, "/root/a/node_modules", 1, 2),
            shared_target(1, "/root/b/node_modules", 1, 2),
        ];
        assert_eq!(freed_for_targets(&both[..1]), 0);
        assert_eq!(freed_for_targets(&both), 1000);
        // A third link outside the set (store) keeps it shared.
        let store = vec![
            shared_target(0, "/root/a/node_modules", 1, 3),
            shared_target(1, "/root/b/node_modules", 1, 3),
        ];
        assert_eq!(freed_for_targets(&store), 0);
    }

    #[test]
    fn deleting_both_link_holders_frees_bytes_on_second() {
        let targets = vec![
            shared_target(0, "/root/a/node_modules", 1, 2),
            shared_target(1, "/root/b/node_modules", 1, 2),
        ];
        let progress = DeletionProgress::default();
        let outcome = execute_with_progress(&targets, |_| Ok(()), Some(&progress));
        assert_eq!(outcome.freed, 1000);
        assert_eq!(outcome.removed_indices, vec![0, 1]);
        let snap = progress.snapshot(Instant::now());
        assert_eq!(snap.freed, 1000);
        assert_eq!(snap.done, 2);
    }

    #[test]
    fn second_holder_failing_frees_nothing() {
        let targets = vec![
            shared_target(0, "/root/a/node_modules", 1, 2),
            shared_target(1, "/root/b/node_modules", 1, 2),
        ];
        let progress = DeletionProgress::default();
        let outcome = execute_with_progress(
            &targets,
            |path| {
                if path.ends_with("b/node_modules") {
                    Err(io::Error::new(io::ErrorKind::PermissionDenied, "denied"))
                } else {
                    Ok(())
                }
            },
            Some(&progress),
        );
        assert_eq!(outcome.freed, 0);
        assert_eq!(outcome.removed_indices, vec![0]);
        assert_eq!(outcome.failures.len(), 1);
        let snap = progress.snapshot(Instant::now());
        assert_eq!(snap.freed, 0, "progress must not overcount shared bytes");
        assert_eq!(snap.failures, 1);
    }
}
