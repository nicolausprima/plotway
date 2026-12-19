use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    FileNotFound,
    UnsupportedFormat,
    SchemaError,
    QueryError,
    QueryCancelled,
    ConnectorError,
    IoError,
    ValidationError,
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{message}")]
    Coded {
        code: ErrorCode,
        message: String,
        detail: Option<String>,
    },
}

impl CoreError {
    pub fn coded(code: ErrorCode, message: impl Into<String>, detail: Option<String>) -> Self {
        Self::Coded {
            code,
            message: message.into(),
            detail,
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::coded(ErrorCode::ValidationError, message, None)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::coded(ErrorCode::FileNotFound, message, None)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::coded(ErrorCode::UnsupportedFormat, message, None)
    }

    pub fn query(message: impl Into<String>, detail: Option<String>) -> Self {
        Self::coded(ErrorCode::QueryError, message, detail)
    }

    pub fn cancelled() -> Self {
        Self::coded(ErrorCode::QueryCancelled, "Query cancelled.", None)
    }

    pub fn connector(message: impl Into<String>, detail: Option<String>) -> Self {
        Self::coded(ErrorCode::ConnectorError, message, detail)
    }

    pub fn io(message: impl Into<String>, detail: Option<String>) -> Self {
        Self::coded(ErrorCode::IoError, message, detail)
    }

    pub fn code(&self) -> ErrorCode {
        match self {
            Self::Coded { code, .. } => *code,
        }
    }

    pub fn detail(&self) -> Option<&str> {
        match self {
            Self::Coded { detail, .. } => detail.as_deref(),
        }
    }
}

impl From<polars::prelude::PolarsError> for CoreError {
    fn from(err: polars::prelude::PolarsError) -> Self {
        Self::query("Failed to execute Polars query.", Some(err.to_string()))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct IpcError {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl From<CoreError> for IpcError {
    fn from(err: CoreError) -> Self {
        Self {
            code: err.code(),
            message: err.to_string(),
            detail: err.detail().map(str::to_owned),
        }
    }
}
