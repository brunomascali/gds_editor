use std::path::{Path, PathBuf};

use super::paths::canonical;

/// Files opened recently, newest first. Saved between sessions with eframe's
/// storage (see `App::save` and `main`).
#[derive(Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RecentFiles {
    paths: Vec<PathBuf>,
}

impl RecentFiles {
    pub const STORAGE_KEY: &str = "recent_files";
    const MAX: usize = 10;

    /// Moves `path` to the front (stored as an absolute path, so it can be
    /// reopened whatever folder the app is started from).
    pub fn add(&mut self, path: &Path) {
        let path = canonical(path);
        self.paths.retain(|p| *p != path);
        self.paths.insert(0, path);
        self.paths.truncate(Self::MAX);
    }

    pub fn remove(&mut self, path: &Path) {
        self.paths.retain(|p| p != path);
    }

    pub fn clear(&mut self) {
        self.paths.clear();
    }

    pub fn paths(&self) -> &[PathBuf] {
        &self.paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_files_newest_first_without_duplicates() {
        let mut recent = RecentFiles::default();
        for name in ["a.gds", "b.gds", "c.gds"] {
            recent.add(Path::new(name)); // don't exist: kept as given
        }
        recent.add(Path::new("a.gds")); // reopening moves it to the front
        assert_eq!(recent.paths(), [PathBuf::from("a.gds"), "c.gds".into(), "b.gds".into()]);

        for i in 0..20 {
            recent.add(&PathBuf::from(format!("f{i}.gds")));
        }
        assert_eq!(recent.paths().len(), RecentFiles::MAX);
        assert_eq!(recent.paths()[0], PathBuf::from("f19.gds"));

        recent.remove(Path::new("f19.gds"));
        assert_eq!(recent.paths()[0], PathBuf::from("f18.gds"));
        recent.clear();
        assert!(recent.paths().is_empty());
    }

    #[test]
    fn recent_files_are_stored_as_absolute_paths() {
        let mut recent = RecentFiles::default();
        recent.add(Path::new("testdata/AND2_X1.gds"));
        recent.add(Path::new("./testdata/../testdata/AND2_X1.gds")); // same file
        assert_eq!(recent.paths().len(), 1);
        assert!(recent.paths()[0].is_absolute());
        assert!(recent.paths()[0].ends_with("gds_viewer/testdata/AND2_X1.gds"));
    }
}
