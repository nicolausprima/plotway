use polars::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::CoreError;
use crate::registry::DatasetEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JoinKind {
    Inner,
    Left,
    Right,
    Full,
}

impl JoinKind {
    fn to_polars(self) -> JoinType {
        match self {
            Self::Inner => JoinType::Inner,
            Self::Left => JoinType::Left,
            Self::Right => JoinType::Right,
            Self::Full => JoinType::Full,
        }
    }
}

pub fn create_joined_entry(
    left: &DatasetEntry,
    right: &DatasetEntry,
    left_key: &str,
    right_key: &str,
    kind: JoinKind,
    name: &str,
) -> Result<DatasetEntry, CoreError> {
    if !left.meta.fields.iter().any(|f| f.name == left_key) {
        return Err(CoreError::validation(format!(
            "Left key '{left_key}' does not exist in dataset '{}'.",
            left.meta.name
        )));
    }
    if !right.meta.fields.iter().any(|f| f.name == right_key) {
        return Err(CoreError::validation(format!(
            "Right key '{right_key}' does not exist in dataset '{}'.",
            right.meta.name
        )));
    }

    let joined_df = left
        .lazy_frame()
        .join(
            right.lazy_frame(),
            [col(left_key)],
            [col(right_key)],
            JoinArgs::new(kind.to_polars()),
        )
        .collect()
        .map_err(|e| CoreError::query("Failed to join datasets.", Some(e.to_string())))?;

    let display_name = if name.trim().is_empty() {
        format!("{} ⋈ {}", left.meta.name, right.meta.name)
    } else {
        name.trim().to_string()
    };

    Ok(DatasetEntry::from_dataframe(
        Uuid::new_v4().to_string(),
        display_name,
        format!("join://{}/{}", left.meta.id, right.meta.id),
        "join".to_string(),
        joined_df,
    ))
}
