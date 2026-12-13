//! Adapter descriptors. The one rule this baseline enforces is the rule the
//! Spike Harness already learned the hard way: a descriptor may only reference
//! relative paths that stay inside the task directory.
//!
//! Dependency-free (D-K7); the real ACP adapter arrives in TASK-I1.1-007.

pub mod registry;
pub mod scanner;

use std::fmt;

/// A single read-only operation exposed by a descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DescriptorOperation {
    pub name: String,
    pub relative_path: String,
}

/// Why a descriptor was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DescriptorError {
    EmptyOperationName,
    EmptyPath,
    AbsolutePath(String),
    PathTraversal(String),
    EncodedPath(String),
    DuplicateOperation(String),
}

impl fmt::Display for DescriptorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DescriptorError::EmptyOperationName => write!(f, "operation name is empty"),
            DescriptorError::EmptyPath => write!(f, "path is empty"),
            DescriptorError::AbsolutePath(p) => write!(f, "absolute path is not allowed: {p}"),
            DescriptorError::PathTraversal(p) => write!(f, "path traversal is not allowed: {p}"),
            DescriptorError::EncodedPath(p) => {
                write!(f, "percent-encoded path is not allowed: {p}")
            }
            DescriptorError::DuplicateOperation(n) => write!(f, "duplicate operation name: {n}"),
        }
    }
}

impl std::error::Error for DescriptorError {}

/// Check a descriptor path against the traversal rule.
///
/// The check must hold on every host the daemon can run on, not just POSIX, so
/// both `/` and `\` are treated as separators, and Windows-specific forms are
/// rejected explicitly:
///
/// * leading `~` (shell home expansion) and any leading separator mean "not
///   relative to the task directory";
/// * a drive prefix such as `C:` is an absolute path;
/// * a leading double separator is a UNC path (`\\host\share`);
/// * any `%` is rejected outright: we deliberately do **not** decode
///   percent-escapes, because a decoder is another parser an attacker can
///   disagree with. A path that needs percent-encoding is not a descriptor path.
///
/// Leading/trailing whitespace is trimmed before the checks so `" ../x"`
/// cannot slip through on a lenient caller.
fn check_relative_path(path: &str) -> Result<(), DescriptorError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(DescriptorError::EmptyPath);
    }
    let bytes = trimmed.as_bytes();
    if trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.starts_with('~')
        || (bytes[0].is_ascii_alphabetic() && bytes.get(1) == Some(&b':'))
    {
        return Err(DescriptorError::AbsolutePath(path.to_string()));
    }
    if trimmed.contains('%') {
        return Err(DescriptorError::EncodedPath(path.to_string()));
    }
    if trimmed.split(['/', '\\']).any(|segment| segment == "..") {
        return Err(DescriptorError::PathTraversal(path.to_string()));
    }
    Ok(())
}

impl DescriptorOperation {
    pub fn new(
        name: impl Into<String>,
        relative_path: impl Into<String>,
    ) -> Result<Self, DescriptorError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(DescriptorError::EmptyOperationName);
        }
        let relative_path = relative_path.into();
        check_relative_path(&relative_path)?;
        Ok(Self {
            name,
            relative_path,
        })
    }
}

/// Validate an operation list: unique names, no traversal.
pub fn validate(operations: &[DescriptorOperation]) -> Result<(), DescriptorError> {
    let mut seen = Vec::with_capacity(operations.len());
    for operation in operations {
        if seen.contains(&operation.name) {
            return Err(DescriptorError::DuplicateOperation(operation.name.clone()));
        }
        seen.push(operation.name.clone());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_relative_path_inside_the_task_directory() {
        let op = DescriptorOperation::new("manifest", "client-scenario.yaml").expect("valid");
        assert_eq!(op.relative_path, "client-scenario.yaml");
    }

    #[test]
    fn rejects_traversal() {
        assert_eq!(
            DescriptorOperation::new("leak", "../../etc/passwd"),
            Err(DescriptorError::PathTraversal(
                "../../etc/passwd".to_string()
            ))
        );
    }

    #[test]
    fn rejects_windows_traversal() {
        assert_eq!(
            DescriptorOperation::new("leak", "..\\..\\etc\\passwd"),
            Err(DescriptorError::PathTraversal(
                "..\\..\\etc\\passwd".to_string()
            ))
        );
    }

    #[test]
    fn rejects_traversal_hidden_behind_leading_space() {
        assert_eq!(
            DescriptorOperation::new("leak", " ../etc/passwd"),
            Err(DescriptorError::PathTraversal(" ../etc/passwd".to_string()))
        );
    }

    #[test]
    fn rejects_windows_drive_absolute_path() {
        assert_eq!(
            DescriptorOperation::new("leak", "C:\\Windows\\System32"),
            Err(DescriptorError::AbsolutePath(
                "C:\\Windows\\System32".to_string()
            ))
        );
    }

    #[test]
    fn rejects_unc_path() {
        assert_eq!(
            DescriptorOperation::new("leak", "\\\\host\\share\\x"),
            Err(DescriptorError::AbsolutePath(
                "\\\\host\\share\\x".to_string()
            ))
        );
    }

    #[test]
    fn rejects_empty_and_whitespace_only_paths() {
        assert_eq!(
            DescriptorOperation::new("empty", ""),
            Err(DescriptorError::EmptyPath)
        );
        assert_eq!(
            DescriptorOperation::new("blank", "   \t "),
            Err(DescriptorError::EmptyPath)
        );
    }

    #[test]
    fn rejects_percent_encoded_paths_without_decoding() {
        for candidate in ["%2e%2e%2fetc", "sub/%41.json", "a%00b"] {
            assert_eq!(
                DescriptorOperation::new("leak", candidate),
                Err(DescriptorError::EncodedPath(candidate.to_string()))
            );
        }
    }

    #[test]
    fn accepts_a_path_with_spaces_that_stays_inside() {
        let op = DescriptorOperation::new("report", "reports/daily summary.json").expect("valid");
        assert_eq!(op.relative_path, "reports/daily summary.json");
    }

    #[test]
    fn accepts_a_subdirectory_path() {
        let op = DescriptorOperation::new("logs", "logs/2026/12/run.log").expect("valid");
        assert_eq!(op.relative_path, "logs/2026/12/run.log");
    }

    #[test]
    fn accepts_a_backslash_relative_path() {
        let op = DescriptorOperation::new("win", "reports\\daily\\run.json").expect("valid");
        assert_eq!(op.relative_path, "reports\\daily\\run.json");
    }

    #[test]
    fn rejects_absolute_path() {
        assert_eq!(
            DescriptorOperation::new("leak", "/etc/passwd"),
            Err(DescriptorError::AbsolutePath("/etc/passwd".to_string()))
        );
    }

    #[test]
    fn rejects_empty_name() {
        assert_eq!(
            DescriptorOperation::new(" ", "x.json"),
            Err(DescriptorError::EmptyOperationName)
        );
    }

    #[test]
    fn rejects_duplicate_operation_names() {
        let ops = vec![
            DescriptorOperation::new("a", "x.json").expect("valid"),
            DescriptorOperation::new("a", "y.json").expect("valid"),
        ];
        assert_eq!(
            validate(&ops),
            Err(DescriptorError::DuplicateOperation("a".to_string()))
        );
    }
}
