//! Recoverable error domain replacing panics across every layer (`AGENTS.md`).

use core::fmt;
use serde::{Deserialize, Serialize};

/// Machine-readable category paired with a human explanation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ErrorKind {
    InvalidInput,
    NonFiniteNumber,
    OutOfBounds,
    IterationCapReached,
    NotFound,
    IoFormat,
    GpuUnavailable,
    NotSupportedYet,
}

/// Structured error propagated through `Result<T>` without crashing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Error {
    pub kind: ErrorKind,
    pub message: String,
}

pub type Result<T> = core::result::Result<T, Error>;

impl Error {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::InvalidInput, message)
    }

    pub fn non_finite(name: &str) -> Self {
        Self::new(
            ErrorKind::NonFiniteNumber,
            format!("{name} must be a finite real number"),
        )
    }

    pub fn out_of_bounds(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::OutOfBounds, message)
    }

    pub fn iteration_cap(context: &str, cap: usize) -> Self {
        Self::new(
            ErrorKind::IterationCapReached,
            format!("{context} stopped after reaching cap of {cap} iterations"),
        )
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::NotFound, message)
    }

    pub fn io(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::IoFormat, message)
    }

    pub fn gpu(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::GpuUnavailable, message)
    }

    pub fn not_supported(feature: &str) -> Self {
        Self::new(
            ErrorKind::NotSupportedYet,
            format!("{feature}: not supported yet"),
        )
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfinished_feature_uses_explicit_not_supported_message() {
        let err = Error::not_supported("STEP NURBS trim write");
        assert_eq!(err.kind, ErrorKind::NotSupportedYet);
        assert!(err.to_string().contains("not supported yet"));
    }
}
