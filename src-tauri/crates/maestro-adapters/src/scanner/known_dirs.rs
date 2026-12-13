//! Platform-known installation directories (TASK-I1.1-007, ARC-002 §2).
//!
//! Each platform's set is selected by `cfg` and compiled into the *same*
//! binary: nothing is probed or guessed at runtime. Every entry is absolute
//! and shallow-scanned by [`super::path::collect_from_dir`].

use std::path::PathBuf;

/// The known directories of this host, in scan order.
pub fn known_dirs() -> Vec<PathBuf> {
    known_dirs_for(Platform::host())
}

/// The host platform, so tests can pin the expectation without re-deriving it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Linux,
    Windows,
    Other,
}

impl Platform {
    pub fn host() -> Self {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else if cfg!(windows) {
            Platform::Windows
        } else {
            Platform::Other
        }
    }
}

/// Pure mapping so the sets are observable on every host in tests.
pub fn known_dirs_for(platform: Platform) -> Vec<PathBuf> {
    match platform {
        Platform::MacOs => ["/usr/local/bin", "/opt/homebrew/bin"]
            .iter()
            .map(PathBuf::from)
            .collect(),
        Platform::Linux => ["/usr/bin", "/usr/local/bin"]
            .iter()
            .map(PathBuf::from)
            .collect(),
        Platform::Windows => Vec::new(),
        Platform::Other => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_has_at_least_one_known_directory() {
        let host = Platform::host();
        let dirs = known_dirs();
        if host == Platform::Windows {
            // Windows candidates come from `PATH` alone.
            assert!(dirs.is_empty());
        } else {
            assert!(!dirs.is_empty(), "{host:?} must declare known dirs");
        }
        for dir in dirs {
            assert!(dir.is_absolute(), "{dir:?} must be absolute");
            assert_ne!(dir, PathBuf::from("/"), "never scan the whole disk");
        }
    }

    #[test]
    fn macos_declares_usr_local_and_homebrew() {
        let dirs = known_dirs_for(Platform::MacOs);
        assert_eq!(
            dirs,
            vec![
                PathBuf::from("/usr/local/bin"),
                PathBuf::from("/opt/homebrew/bin")
            ]
        );
    }

    #[test]
    fn linux_declares_usr_bin_and_usr_local_bin() {
        let dirs = known_dirs_for(Platform::Linux);
        assert_eq!(
            dirs,
            vec![PathBuf::from("/usr/bin"), PathBuf::from("/usr/local/bin")]
        );
    }
}
