//! Helpers shared by the unit tests.

use std::path::PathBuf;

/// A scratch directory under the temp dir that removes itself when dropped,
/// so a test cleans up whether it passes, fails, or panics.
///
/// It dereferences to its [`PathBuf`]: `&dir` goes wherever `&Path` is
/// expected, `dir.join(..)` works, and `dir.clone()` yields an owned
/// `PathBuf` (this type is deliberately not `Clone`, so dropping a copy
/// could never delete the directory from under the original).
pub struct TempDir(PathBuf);

impl TempDir {
    /// A fresh, empty `tuimu-{tag}-{pid}-{sequence}` directory.
    pub fn new(tag: &str) -> Self {
        static SEQUENCE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "tuimu-{tag}-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("could not create the scratch directory");
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl std::ops::Deref for TempDir {
    type Target = PathBuf;

    fn deref(&self) -> &PathBuf {
        &self.0
    }
}
