//! Endpoint path policy — the `TC-036` (Path Traversal) surface of the IPC transport.
//!
//! A daemon that binds a UNIX socket at a caller-influenced path can be tricked into
//! creating or following a link outside its runtime directory. This module resolves the
//! requested socket name against a fixed runtime root and rejects traversal, absolute
//! paths, UNC/volume escapes and symlinked ancestors before `bind()` is ever called.

use std::fmt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

/// Why a requested endpoint path was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointError {
    Empty,
    Traversal,
    AbsoluteOrUnc,
    EscapesRuntimeDir,
    SymlinkedAncestor,
    RuntimeDirNotDirectory,
    Io(String),
}

impl fmt::Display for EndpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Empty => "endpoint name is empty",
            Self::Traversal => "endpoint name contains a traversal or dot segment",
            Self::AbsoluteOrUnc => "endpoint name is absolute, a UNC path or volume-qualified",
            Self::EscapesRuntimeDir => "endpoint resolves outside the runtime directory",
            Self::SymlinkedAncestor => "endpoint resolves through a symbolic link",
            Self::RuntimeDirNotDirectory => "runtime directory is not a directory",
            Self::Io(_) => "endpoint filesystem check failed",
        };
        let suffix = match self {
            Self::Io(e) => format!(" ({e})"),
            _ => String::new(),
        };
        write!(f, "{text}{suffix}")
    }
}

impl std::error::Error for EndpointError {}

/// Guarded resolver: every bind path must pass through this type.
#[derive(Debug, Clone)]
pub struct EndpointPolicy {
    root: PathBuf,
    canonical_root: PathBuf,
}

impl EndpointPolicy {
    /// Create (if needed) a `0700` runtime directory and pin its canonical location.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, EndpointError> {
        let root = root.as_ref().to_path_buf();
        if !root.exists() {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(&root)
                .map_err(|e| EndpointError::Io(e.to_string()))?;
        }
        let meta = std::fs::symlink_metadata(&root).map_err(|e| EndpointError::Io(e.to_string()))?;
        if meta.file_type().is_symlink() {
            return Err(EndpointError::SymlinkedAncestor);
        }
        if !meta.is_dir() {
            return Err(EndpointError::RuntimeDirNotDirectory);
        }
        // Enforce private permissions regardless of the caller's umask.
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| EndpointError::Io(e.to_string()))?;
        let canonical_root =
            std::fs::canonicalize(&root).map_err(|e| EndpointError::Io(e.to_string()))?;
        Ok(Self {
            root,
            canonical_root,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Validate a caller-supplied endpoint name and return the bindable path.
    pub fn resolve(&self, requested: &str) -> Result<PathBuf, EndpointError> {
        let trimmed = requested.trim();
        if trimmed.is_empty() {
            return Err(EndpointError::Empty);
        }
        if trimmed.contains('\0') || trimmed.contains(':') {
            return Err(EndpointError::AbsoluteOrUnc);
        }
        if trimmed.starts_with('/') || trimmed.starts_with('\\') {
            return Err(EndpointError::AbsoluteOrUnc);
        }

        let candidate = Path::new(trimmed);
        for component in candidate.components() {
            match component {
                Component::Normal(_) => {}
                Component::CurDir
                | Component::ParentDir
                | Component::RootDir
                | Component::Prefix(_) => return Err(EndpointError::Traversal),
            }
        }

        let joined = self.root.join(candidate);

        // Reject any ancestor that is a symlink, walking from the runtime root down.
        let mut cursor = self.root.clone();
        for component in candidate.components() {
            cursor.push(component.as_os_str());
            if cursor == joined {
                break;
            }
            match std::fs::symlink_metadata(&cursor) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err(EndpointError::SymlinkedAncestor)
                }
                Ok(_) => {}
                // A missing intermediate directory is not an escape; the bind will fail later.
                Err(_) => break,
            }
        }

        // Final containment check on the canonicalised parent.
        let parent = joined.parent().unwrap_or(&self.root);
        let canonical_parent =
            std::fs::canonicalize(parent).map_err(|e| EndpointError::Io(e.to_string()))?;
        if !canonical_parent.starts_with(&self.canonical_root) {
            return Err(EndpointError::EscapesRuntimeDir);
        }

        Ok(joined)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-ipc-spike-endpoint-{}-{}",
            tag,
            crate::util::random_hex(4)
        ));
        dir
    }

    #[test]
    fn accepts_plain_relative_name() {
        let root = temp_root("ok");
        let policy = EndpointPolicy::new(&root).expect("policy");
        let resolved = policy.resolve("maestro.sock").expect("accepted");
        assert!(resolved.starts_with(&root));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_parent_traversal() {
        let root = temp_root("dotdot");
        let policy = EndpointPolicy::new(&root).expect("policy");
        assert_eq!(policy.resolve("../evil.sock"), Err(EndpointError::Traversal));
        assert_eq!(
            policy.resolve("sub/../../evil.sock"),
            Err(EndpointError::Traversal)
        );
        assert_eq!(policy.resolve("./maestro.sock"), Err(EndpointError::Traversal));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_absolute_and_unc_paths() {
        let root = temp_root("abs");
        let policy = EndpointPolicy::new(&root).expect("policy");
        assert_eq!(
            policy.resolve("/tmp/evil.sock"),
            Err(EndpointError::AbsoluteOrUnc)
        );
        assert_eq!(
            policy.resolve(r"\\server\share\maestro.sock"),
            Err(EndpointError::AbsoluteOrUnc)
        );
        assert_eq!(
            policy.resolve(r"C:\Windows\evil.sock"),
            Err(EndpointError::AbsoluteOrUnc)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_symlinked_ancestor_escape() {
        let root = temp_root("symlink");
        let outside = temp_root("symlink-outside");
        std::fs::create_dir_all(&outside).expect("outside");
        let policy = EndpointPolicy::new(&root).expect("policy");
        let link = root.join("link");
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");
        assert_eq!(
            policy.resolve("link/maestro.sock"),
            Err(EndpointError::SymlinkedAncestor)
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn runtime_dir_is_private() {
        let root = temp_root("perm");
        let policy = EndpointPolicy::new(&root).expect("policy");
        let mode = std::fs::metadata(policy.root())
            .expect("meta")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o700);
        let _ = std::fs::remove_dir_all(&root);
    }
}
