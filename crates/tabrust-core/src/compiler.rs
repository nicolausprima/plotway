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

fn is_date_only(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(|c| c.is_ascii_digit())
        && b[5..7].iter().all(|c| c.is_ascii_digit())
        && b[8..10].iter().all(|c| c.is_ascii_digit())
}

fn apply_date_part(base: Expr, date_part: Option<DateGranularity>) -> Expr {
    match date_part {
        Some(DateGranularity::Year) => base.dt().year(),
        Some(DateGranularity::Quarter) => base.dt().quarter(),
        Some(DateGranularity::Month) => base.dt().month(),
        Some(DateGranularity::Week) => base.dt().week(),
        Some(DateGranularity::Day) => base.dt().day(),
        Some(DateGranularity::Hour) => base.dt().hour(),
        None => base,
    }
}

fn apply_filters(mut lf: LazyFrame, filters: &[FilterSpec], meta: &DatasetMeta) -> Result<LazyFrame, CoreError> {
    for f in filters {
        match f {
            FilterSpec::In {
                field,
                values,
                exclude,
                date_part,
            } => {
                ensure_field(meta, field)?;
                if values.is_empty() {
                    continue;
                }
                let s = Series::new("vals".into(), values.as_slice());
                let expr = apply_date_part(col(field), *date_part)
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
                    let s = s.trim();
                    if !s.is_empty() {
                        let col_expr = if is_date_only(s) {
                            col(field)
                                .cast(DataType::String)
                                .str()
                                .slice(lit(0i64), lit(10u64))
                        } else {
                            col(field).cast(DataType::String)
                        };
                        lf = lf.filter(col_expr.gt_eq(lit(s.to_string())));
                    }
                }
                if let Some(e) = end {
                    let e = e.trim();
                    if !e.is_empty() {
                        let col_expr = if is_date_only(e) {
                            col(field)
                                .cast(DataType::String)
                                .str()
                                .slice(lit(0i64), lit(10u64))
                        } else {
                            col(field).cast(DataType::String)
                        };
                        lf = lf.filter(col_expr.lt_eq(lit(e.to_string())));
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
    apply_date_part(col(&item.field), item.date_part).alias(output_name)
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
        let check_all_fields = raw_mode && items.is_empty();
        for s in &spec.sort {
            let valid = if check_all_fields {
                effective_meta.fields.iter().any(|f| f.name == s.field)
            } else {
                seen_names.contains(&s.field)
            };
            if !valid {
                return Err(CoreError::validation(format!(
                    "Sort field '{}' is not present in the current chart output.",
                    s.field
                )));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_meta(logical_type: LogicalType) -> DatasetMeta {
        DatasetMeta {
            id: "d1".into(),
            name: "test".into(),
            path: "test.csv".into(),
            source_format: "csv".into(),
            row_count: 5,
            fields: vec![
                FieldSchema {
                    name: "id".into(),
                    logical_type: LogicalType::Integer,
                    role: FieldRole::Measure,
                    nullable: false,
                },
                FieldSchema {
                    name: "dt".into(),
                    logical_type,
                    role: FieldRole::Dimension,
                    nullable: false,
                },
            ],
        }
    }

    fn datetime_lf() -> LazyFrame {
        let ts = vec![
            1704067199000_i64, // 2023-12-31 23:59:59 UTC
            1704067200000_i64, // 2024-01-01 00:00:00 UTC
            1706702400000_i64, // 2024-01-31 12:00:00 UTC
            1706745599000_i64, // 2024-01-31 23:59:59 UTC
            1706745600000_i64, // 2024-02-01 00:00:00 UTC
        ];
        DataFrame::new(vec![
            Column::new("id".into(), vec![1_i64, 2, 3, 4, 5]),
            Column::new("dt".into(), ts),
        ])
        .expect("df")
        .lazy()
        .with_columns([col("dt").cast(DataType::Datetime(TimeUnit::Milliseconds, None))])
    }

    fn collect_ids(lf: LazyFrame) -> Vec<i64> {
        let df = lf.collect().expect("collect");
        df.column("id")
            .expect("id col")
            .i64()
            .expect("i64")
            .into_no_null_iter()
            .collect()
    }

    #[test]
    fn date_range_includes_full_end_day_for_datetime() {
        let meta = test_meta(LogicalType::DateTime);
        let filters = vec![FilterSpec::DateRange {
            field: "dt".into(),
            start: Some("2024-01-01".into()),
            end: Some("2024-01-31".into()),
        }];
        let filtered = apply_filters(datetime_lf(), &filters, &meta).expect("apply_filters");
        assert_eq!(collect_ids(filtered), vec![2, 3, 4]);
    }

    #[test]
    fn date_range_includes_full_end_day_for_iso_string() {
        let meta = test_meta(LogicalType::String);
        let lf = DataFrame::new(vec![
            Column::new("id".into(), vec![1_i64, 2, 3, 4, 5]),
            Column::new(
                "dt".into(),
                vec![
                    "2023-12-31T23:59:59Z",
                    "2024-01-01T00:00:00Z",
                    "2024-01-31T12:00:00Z",
                    "2024-01-31T23:59:59Z",
                    "2024-02-01T00:00:00Z",
                ],
            ),
        ])
        .expect("df")
        .lazy();
        let filters = vec![FilterSpec::DateRange {
            field: "dt".into(),
            start: Some("2024-01-01".into()),
            end: Some("2024-01-31".into()),
        }];
        let filtered = apply_filters(lf, &filters, &meta).expect("apply_filters");
        assert_eq!(collect_ids(filtered), vec![2, 3, 4]);
    }

    #[test]
    fn filter_in_applies_date_part() {
        let meta = test_meta(LogicalType::DateTime);
        let include = vec![FilterSpec::In {
            field: "dt".into(),
            values: vec!["1".into()],
            exclude: false,
            date_part: Some(DateGranularity::Month),
        }];
        let exclude = vec![FilterSpec::In {
            field: "dt".into(),
            values: vec!["1".into()],
            exclude: true,
            date_part: Some(DateGranularity::Month),
        }];
        assert_eq!(
            collect_ids(apply_filters(datetime_lf(), &include, &meta).expect("include")),
            vec![2, 3, 4]
        );
        assert_eq!(
            collect_ids(apply_filters(datetime_lf(), &exclude, &meta).expect("exclude")),
            vec![1, 5]
        );
    }

    #[test]
    fn sort_rejects_missing_output_field() {
        use crate::viz_spec::{ChartType, MarksSpec, SortSpec};

        let meta = test_meta(LogicalType::DateTime);
        let spec = VizSpec {
            version: 1,
            dataset_id: "d1".into(),
            chart_type: ChartType::Bar,
            columns: vec![ShelfItem {
                field: "dt".into(),
                role: FieldRole::Dimension,
                agg: None,
                date_part: None,
                table_calc: None,
                alias: None,
            }],
            rows: vec![ShelfItem {
                field: "id".into(),
                role: FieldRole::Measure,
                agg: Some(Aggregation::Sum),
                date_part: None,
                table_calc: None,
                alias: None,
            }],
            marks: MarksSpec::default(),
            filters: vec![],
            sort: vec![SortSpec {
                field: "missing_col".into(),
                direction: SortDirection::Desc,
            }],
            limit: None,
            calculated_fields: vec![],
            options: None,
        };
        let err = compile_viz(datetime_lf(), &meta, &spec, true)
            .err()
            .expect("missing sort field should fail");
        let msg = err.to_string();
        assert!(
            msg.contains("missing_col") && msg.contains("not present in the current chart output"),
            "unexpected message: {msg}"
        );

        let mut valid_spec = spec;
        valid_spec.sort[0].field = "SUM(id)".into();
        assert!(compile_viz(datetime_lf(), &meta, &valid_spec, true).is_ok());

        // Empty-shelf raw table mode keeps all dataset fields.
        let raw_spec = VizSpec {
            version: 1,
            dataset_id: "d1".into(),
            chart_type: ChartType::Table,
            columns: vec![],
            rows: vec![],
            marks: MarksSpec::default(),
            filters: vec![],
            sort: vec![SortSpec {
                field: "id".into(),
                direction: SortDirection::Asc,
            }],
            limit: None,
            calculated_fields: vec![],
            options: None,
        };
        assert!(compile_viz(datetime_lf(), &meta, &raw_spec, false).is_ok());
    }
}
