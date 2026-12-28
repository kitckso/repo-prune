# Glossary

- **Artifact**: A directory that is generated or downloaded by tooling and can be recreated from
  project sources (dependencies, build output, caches). Not source code.
- **Artifact kind**: A named category of artifact with a stable id, display label, tool category,
  and description (for example `node-modules`, `rust-target`).
- **Rule**: The association between an artifact kind and the test that recognizes it in the
  filesystem, including optional project-file context (such as requiring a sibling `Cargo.toml` for
  `target`).
- **Scan root**: The directory from which scanning starts.
- **Marked artifact**: An artifact explicitly flagged by the user for a bulk operation.
- **Deletion target**: The set of artifacts the user has chosen to remove at one time: all marked
  artifacts if any are marked, otherwise the artifact under the cursor.
- **Freed space**: The total size, measured before deletion, of artifacts successfully removed
  during the session.
- **Session**: One scan-and-prune session over a scan root, tracking artifacts, marks, view state
  (filter, sort, cursor) and freed space.
