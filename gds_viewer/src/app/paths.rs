//! Path helpers.

use std::path::{Path, PathBuf};

/// Absolute path with `.`/`..` and symlinks resolved, so the same file reached
/// by different paths compares equal. Falls back to `path` as given if the
/// file can't be resolved (e.g. it doesn't exist).
pub(super) fn canonical(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// File name of `path` for display, falling back to the whole path.
pub(super) fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
