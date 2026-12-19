use std::collections::HashSet;

use polars::prelude::*;

use crate::error::CoreError;
use crate::expr::compile_calc_expr;
use crate::schema::{DatasetMeta, FieldRole, FieldSchema, LogicalType};
use crate::viz_spec::{Aggregation, DateGranularity, FilterSpec, ShelfItem, SortDirection, VizSpec};

pub const DEFAULT_CHART_ROW_CAP: usize = 10_000;

fn field_exists(meta: &DatasetMeta, name: &str) -> bool {
    meta.fields.iter().any(|f| f.name == name)
}

fn ensure_field(meta: &DatasetMeta, name: &str) -> Result<(), CoreError> {
    if field_exists(meta, name) {
        Ok(())
    } else {
        Err(CoreError::validation(format!(
            "Column '{name}' does not exist in dataset '{}'.",
            meta.name
        )))
    }
}

fn apply_filters(mut lf: LazyFrame, filters: &[FilterSpec], meta: &DatasetMeta) -> Result<LazyFrame, CoreError> {
    for f in filters {
        match f {
            FilterSpec::In {
                field,
                values,
                exclude,
            } => {
                ensure_field(meta, field)?;
                if values.is_empty() {
                    continue;
                }
                let s = Series::new("vals".into(), values.as_slice());
                let expr = col(field)
                    .cast(DataType::String)
                    .is_in(lit(s));
                lf = if *exclude {
                    lf.filter(expr.not())
                } else {
                    lf.filter(expr)
                };
            }
            FilterSpec::Range { field, min, max } => {
                ensure_field(meta, field)?;
                if let Some(lo) = min {
                    lf = lf.filter(col(field).cast(DataType::Float64).gt_eq(lit(*lo)));
                }
                if let Some(hi) = max {
                    lf = lf.filter(col(field).cast(DataType::Float64).lt_eq(lit(*hi)));
                }
            }
            FilterSpec::DateRange { field, start, end } => {
                ensure_field(meta, field)?;
                if let Some(s) = start {
                    if !s.is_empty() {
                        lf = lf.filter(col(field).cast(DataType::String).gt_eq(lit(s.clone())));
                    }
                }
                if let Some(e) = end {
                    if !e.is_empty() {
                        lf = lf.filter(col(field).cast(DataType::String).lt_eq(lit(e.clone())));
                    }
                }
            }
            FilterSpec::NotNull { field } => {
                ensure_field(meta, field)?;
                lf = lf.filter(col(field).is_not_null());
            }
        }
    }
    Ok(lf)
}

fn dimension_expr(item: &ShelfItem, output_name: &str) -> Expr {
    let base = col(&item.field);
    let expr = match item.date_part {
        Some(DateGranularity::Year) => base.dt().year(),
        Some(DateGranularity::Quarter) => base.dt().quarter(),
        Some(DateGranularity::Month) => base.dt().month(),
        Some(DateGranularity::Week) => base.dt().week(),
        Some(DateGranularity::Day) => base.dt().day(),
        Some(DateGranularity::Hour) => base.dt().hour(),
        None => base,
    };
    expr.alias(output_name)
}

fn measure_agg_expr(item: &ShelfItem, output_name: &str) -> Expr {
    let base = col(&item.field);
    let agg = item.agg.unwrap_or(Aggregation::Sum);
    let expr = match agg {
        Aggregation::None => base,
        Aggregation::Sum => base.sum(),
        Aggregation::Avg => base.mean(),
        Aggregation::Count => base.count(),
        Aggregation::CountDistinct => base.n_unique(),
        Aggregation::Min => base.min(),
        Aggregation::Max => base.max(),
        Aggregation::Median => base.median(),
    };
    expr.alias(output_name)
}

pub fn compile_viz(
    base_lf: LazyFrame,
    meta: &DatasetMeta,
    spec: &VizSpec,
    apply_row_cap: bool,
) -> Result<(LazyFrame, Vec<FieldRole>), CoreError> {
    let mut effective_meta = meta.clone();
    let mut lf = base_lf;

    // 1. Apply calculated fields (Fase 2) before filters & grouping
    for cf in &spec.calculated_fields {
        let expr = compile_calc_expr(&cf.expression, &cf.name, &effective_meta)?;
        lf = lf.with_columns([expr]);
        if !effective_meta.fields.iter().any(|f| f.name == cf.name) {
            effective_meta.fields.push(FieldSchema {
                name: cf.name.clone(),
                logical_type: if cf.role == FieldRole::Measure {
                    LogicalType::Float
                } else {
                    LogicalType::String
                },
                role: cf.role,
                nullable: true,
            });
        }
    }

    // 2. Apply pre-aggregation filters
    let mut lf = apply_filters(lf, &spec.filters, &effective_meta)?;
    let items = spec.all_shelf_items();

    for item in &items {
        ensure_field(&effective_meta, &item.field)?;
    }

    let raw_mode = spec.is_raw_table_mode();
    let mut roles: Vec<FieldRole> = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    if raw_mode {
        if items.is_empty() {
            for f in &meta.fields {
                roles.push(f.role);
            }
        } else {
            let mut selects: Vec<Expr> = Vec::new();
            for item in &items {
                let out_name = item.output_name(false);
                if seen_names.insert(out_name.clone()) {
                    selects.push(dimension_expr(item, &out_name));
                    roles.push(item.role);
                }
            }
            lf = lf.select(selects);
        }
    } else {
        let mut group_exprs: Vec<Expr> = Vec::new();
        let mut agg_exprs: Vec<Expr> = Vec::new();

        for item in &items {
            let out_name = item.output_name(true);
            if !seen_names.insert(out_name.clone()) {
                continue;
            }
            match item.role {
                FieldRole::Dimension => {
                    group_exprs.push(dimension_expr(item, &out_name));
                    roles.push(FieldRole::Dimension);
                }
                FieldRole::Measure => {
                    agg_exprs.push(measure_agg_expr(item, &out_name));
                    roles.push(FieldRole::Measure);
                }
            }
        }

        if group_exprs.is_empty() && agg_exprs.is_empty() {
            return Err(CoreError::validation(
                "Drag at least 1 field to Columns or Rows.",
            ));
        }

        if group_exprs.is_empty() {
            lf = lf.select(agg_exprs);
        } else if agg_exprs.is_empty() {
            lf = lf.select(group_exprs).unique(None, UniqueKeepStrategy::First);
        } else {
            lf = lf.group_by(group_exprs).agg(agg_exprs);
        }
    }

    if !spec.sort.is_empty() {
        let by: Vec<String> = spec.sort.iter().map(|s| s.field.clone()).collect();
        let desc: Vec<bool> = spec
            .sort
            .iter()
            .map(|s| s.direction == SortDirection::Desc)
            .collect();
        let opts = SortMultipleOptions::default().with_order_descending_multi(desc);
        lf = lf.sort(by, opts);
    }

    if apply_row_cap {
        let cap = spec
            .limit
            .unwrap_or(DEFAULT_CHART_ROW_CAP)
            .clamp(1, DEFAULT_CHART_ROW_CAP);
        lf = lf.limit((cap + 1) as u32);
    } else if let Some(limit) = spec.limit {
        lf = lf.limit(limit.max(1) as u32);
    }

    Ok((lf, roles))
}
