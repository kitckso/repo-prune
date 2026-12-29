//! Hardlink-aware size accounting shared by scanning, totals, deletion, and sessions.

use std::collections::HashMap;

use crate::scan::Found;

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

/// Incremental freed-bytes accounting over a growing set of artifacts.
///
/// Own sizes count immediately; a shared inode counts exactly when the
/// links inside the set reach its total link count, and only once.
#[derive(Default)]
pub struct FreedAccumulator {
    freed: u64,
    /// (bytes, nlink, links inside the set, already counted) per inode.
    shared: HashMap<(u64, u64), (u64, u64, u64, bool)>,
}

impl FreedAccumulator {
    /// Add one artifact's own freed bytes and shared inodes; returns the
    /// additional bytes this addition frees.
    pub fn add(&mut self, own: u64, shared_inodes: &HashMap<(u64, u64), SharedInode>) -> u64 {
        let mut delta = own;
        for (key, inode) in shared_inodes {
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

    pub fn freed(&self) -> u64 {
        self.freed
    }

    /// Bytes still shared with links outside the accumulated set.
    pub fn shared_remaining(&self) -> u64 {
        self.shared
            .values()
            .filter(|entry| !entry.3)
            .map(|entry| entry.0)
            .sum()
    }
}

/// Bytes released by deleting every artifact in `items` together: each
/// artifact's own freed bytes, plus shared inodes whose links all live
/// inside the set.
pub fn combined_freed<'a>(items: impl Iterator<Item = &'a Found>) -> u64 {
    let mut acc = FreedAccumulator::default();
    for item in items {
        acc.add(item.size, &item.shared_inodes);
    }
    acc.freed()
}

/// Bytes that stay on disk even after deleting every artifact in `items`,
/// because a link outside the set (e.g. a package-manager store) remains.
pub fn combined_shared<'a>(items: impl Iterator<Item = &'a Found>) -> u64 {
    let mut acc = FreedAccumulator::default();
    for item in items {
        acc.add(item.size, &item.shared_inodes);
    }
    acc.shared_remaining()
}

/// Remove links held by an already-deleted artifact from `remaining`,
/// promoting inodes whose last outside link is gone. Returns the bytes that
/// are now freed by deleting the remaining artifact.
pub fn forget_deleted_links(
    remaining: &mut HashMap<(u64, u64), SharedInode>,
    deleted: &HashMap<(u64, u64), SharedInode>,
) -> u64 {
    let mut promoted = 0;
    for (key, gone) in deleted {
        let should_promote = match remaining.get_mut(key) {
            Some(entry) => {
                entry.nlink = entry.nlink.saturating_sub(gone.links_here);
                entry.links_here >= entry.nlink
            }
            None => false,
        };
        if should_promote {
            if let Some(entry) = remaining.remove(key) {
                promoted += entry.bytes;
            }
        }
    }
    promoted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inode(bytes: u64, nlink: u64, links_here: u64) -> SharedInode {
        SharedInode {
            bytes,
            nlink,
            links_here,
        }
    }

    fn shared_map(bytes: u64, nlink: u64, links_here: u64) -> HashMap<(u64, u64), SharedInode> {
        HashMap::from([((7, 42), inode(bytes, nlink, links_here))])
    }

    #[test]
    fn accumulator_dedupes_inodes_across_items() {
        let mut acc = FreedAccumulator::default();
        assert_eq!(acc.add(0, &shared_map(1000, 2, 1)), 0);
        assert_eq!(acc.shared_remaining(), 1000);
        assert_eq!(acc.add(0, &shared_map(1000, 2, 1)), 1000);
        assert_eq!(acc.shared_remaining(), 0);
        assert_eq!(acc.freed(), 1000);
        assert_eq!(acc.add(0, &shared_map(1000, 2, 1)), 0);
    }

    #[test]
    fn accumulator_keeps_store_link_shared() {
        let mut acc = FreedAccumulator::default();
        assert_eq!(acc.add(0, &shared_map(1000, 3, 1)), 0);
        assert_eq!(acc.add(0, &shared_map(1000, 3, 1)), 0);
        assert_eq!(acc.freed(), 0);
        assert_eq!(acc.shared_remaining(), 1000);
    }

    #[test]
    fn forgetting_deleted_links_promotes_last_remaining_holder() {
        let mut remaining = shared_map(1000, 2, 1);
        let deleted = shared_map(1000, 2, 1);
        assert_eq!(forget_deleted_links(&mut remaining, &deleted), 1000);
        assert!(remaining.is_empty());

        let mut remaining = shared_map(1000, 3, 1);
        let deleted = shared_map(1000, 3, 1);
        assert_eq!(forget_deleted_links(&mut remaining, &deleted), 0);
        assert_eq!(remaining.get(&(7, 42)).unwrap().nlink, 2);
    }
}
