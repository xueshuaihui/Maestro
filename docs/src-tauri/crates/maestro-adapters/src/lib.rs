//! Adapter descriptors. The one rule this baseline enforces is the rule the
//! Spike Harness already learned the hard way: a descriptor may only reference
//! relative paths that stay inside the task directory.
//!
//! Dependency-free (D-K7); the real ACP adapter arrives in TASK-I1.1-007.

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
    AbsolutePath(String),
    PathTraversal(String),
    DuplicateOperation(String),
}

impl fmt::Display for DescriptorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DescriptorError::EmptyOperationName => write!(f, "operation name is empty"),
            DescriptorError::AbsolutePath(p) => write!(f, "absolute path is not allowed: {p}"),
            DescriptorError::PathTraversal(p) => write!(f, "path traversal is not allowed: {p}"),
            DescriptorError::DuplicateOperation(n) => write!(f, "duplicate operation name: {n}"),
        }
    }
}

impl std::error::Error for DescriptorError {}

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
        if relative_path.starts_with('/') || relative_path.starts_with('~') {
            return Err(DescriptorError::AbsolutePath(relative_path));
        }
        if relative_path.split('/').any(|segment| segment == "..") {
            return Err(DescriptorError::PathTraversal(relative_path));
        }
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
