use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use tabrust_connectors::load_file;
use tabrust_core::{
    execute_viz, get_field_values, preview_dataset, query_table_page, Aggregation, ChartType,
    DateGranularity, FieldRole, FilterSpec, MarksSpec, ShelfItem, SortDirection, SortSpec, VizSpec,
};

#[test]
fn end_to_end_and_1m_csv_benchmark() {
    let Ok(csv_env) = std::env::var("TABRUST_BENCH_CSV") else {
        eprintln!("Skipping 1M benchmark: set TABRUST_BENCH_CSV to a CSV file path");
        return;
    };
    let csv_path = Path::new(&csv_env);
    if !csv_path.exists() {
        eprintln!("Skipping 1M benchmark: {} not found", csv_path.display());
        return;
    }

    let cancel = AtomicBool::new(false);

    // 1. Load 1M CSV
    let t0 = Instant::now();
    let entry = load_file(csv_path.to_str().unwrap(), Some("csv")).expect("load csv");
    let load_ms = t0.elapsed().as_millis();
    assert_eq!(entry.meta.row_count, 1_000_000);
    assert_eq!(entry.meta.fields.len(), 7);
    println!("[BENCH] load_csv 1M rows: {load_ms} ms");

    // 2. Preview 100 rows
    let prev = preview_dataset(&entry, 0, 100).expect("preview");
    assert_eq!(prev.rows.len(), 100);
    println!("[BENCH] preview 100 rows: {} ms", prev.elapsed_ms);

    // 3. Global KPI (SUM(sales))
    let kpi_spec = VizSpec {
        version: 1,
        dataset_id: entry.meta.id.clone(),
        chart_type: ChartType::Auto,
        columns: vec![],
        rows: vec![ShelfItem {
            field: "sales".into(),
            role: FieldRole::Measure,
            agg: Some(Aggregation::Sum),
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        marks: MarksSpec::default(),
        filters: vec![],
        sort: vec![],
        limit: None,
        calculated_fields: vec![],
        options: None,
    };
    let kpi = execute_viz(&entry, &kpi_spec, &cancel).expect("kpi");
    assert_eq!(kpi.effective_chart, ChartType::Kpi);
    assert_eq!(kpi.returned_rows, 1);
    println!("[BENCH] KPI SUM(sales): {} ms -> {:?}", kpi.elapsed_ms, kpi.rows[0]);

    // 4. Bar/Column (region x SUM(sales)) sorted desc
    let bar_spec = VizSpec {
        version: 1,
        dataset_id: entry.meta.id.clone(),
        chart_type: ChartType::Auto,
        columns: vec![ShelfItem {
            field: "region".into(),
            role: FieldRole::Dimension,
            agg: None,
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        rows: vec![ShelfItem {
            field: "sales".into(),
            role: FieldRole::Measure,
            agg: Some(Aggregation::Sum),
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        marks: MarksSpec::default(),
        filters: vec![],
        sort: vec![SortSpec {
            field: "SUM(sales)".into(),
            direction: SortDirection::Desc,
        }],
        limit: None,
        calculated_fields: vec![],
        options: None,
    };
    let bar = execute_viz(&entry, &bar_spec, &cancel).expect("bar");
    assert_eq!(bar.effective_chart, ChartType::Column);
    assert_eq!(bar.returned_rows, 5);
    println!("[BENCH] Column region x SUM(sales): {} ms (rows={})", bar.elapsed_ms, bar.returned_rows);

    // 5. Line chart (MONTH(order_date) x SUM(sales))
    let line_spec = VizSpec {
        version: 1,
        dataset_id: entry.meta.id.clone(),
        chart_type: ChartType::Auto,
        columns: vec![ShelfItem {
            field: "order_date".into(),
            role: FieldRole::Dimension,
            agg: None,
            date_part: Some(DateGranularity::Month),
            table_calc: None,
            alias: None,
        }],
        rows: vec![ShelfItem {
            field: "sales".into(),
            role: FieldRole::Measure,
            agg: Some(Aggregation::Sum),
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        marks: MarksSpec::default(),
        filters: vec![],
        sort: vec![SortSpec {
            field: "MONTH(order_date)".into(),
            direction: SortDirection::Asc,
        }],
        limit: None,
        calculated_fields: vec![],
        options: None,
    };
    let line = execute_viz(&entry, &line_spec, &cancel).expect("line");
    assert_eq!(line.effective_chart, ChartType::Line);
    assert_eq!(line.returned_rows, 12);
    println!("[BENCH] Line MONTH(order_date) x SUM(sales): {} ms", line.elapsed_ms);

    // 6. Filtered multi-dim + Top-N
    let filtered_spec = VizSpec {
        version: 1,
        dataset_id: entry.meta.id.clone(),
        chart_type: ChartType::BarStacked,
        columns: vec![ShelfItem {
            field: "region".into(),
            role: FieldRole::Dimension,
            agg: None,
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        rows: vec![ShelfItem {
            field: "profit".into(),
            role: FieldRole::Measure,
            agg: Some(Aggregation::Avg),
            date_part: None,
            table_calc: None,
            alias: None,
        }],
        marks: MarksSpec {
            color: Some(ShelfItem {
                field: "category".into(),
                role: FieldRole::Dimension,
                agg: None,
                date_part: None,
                table_calc: None,
                alias: None,
            }),
            ..Default::default()
        },
        filters: vec![
            FilterSpec::In {
                field: "region".into(),
                values: vec!["Jakarta".into(), "Surabaya".into()],
                exclude: false,
                date_part: None,
            },
            FilterSpec::Range {
                field: "sales".into(),
                min: Some(100.0),
                max: None,
            },
        ],
        sort: vec![SortSpec {
            field: "AVG(profit)".into(),
            direction: SortDirection::Desc,
        }],
        limit: Some(10),
        calculated_fields: vec![],
        options: None,
    };
    let flt = execute_viz(&entry, &filtered_spec, &cancel).expect("filtered");
    assert_eq!(flt.returned_rows, 8);
    println!("[BENCH] Filtered multi-dim AVG(profit): {} ms", flt.elapsed_ms);

    // 7. Distinct values + server-side table pagination
    let vals = get_field_values(&entry, "region", Some("jak"), 20).expect("field values");
    assert_eq!(vals, vec!["Jakarta".to_string()]);

    let page_spec = VizSpec {
        version: 1,
        dataset_id: entry.meta.id.clone(),
        chart_type: ChartType::Table,
        columns: vec![],
        rows: vec![],
        marks: MarksSpec::default(),
        filters: vec![],
        sort: vec![],
        limit: None,
        calculated_fields: vec![],
        options: None,
    };
    let page = query_table_page(&entry, &page_spec, 500_000, 50, &cancel).expect("table page");
    assert_eq!(page.total_rows, 1_000_000);
    assert_eq!(page.rows.len(), 50);
    println!("[BENCH] query_table_page offset=500k len=50: {} ms", page.elapsed_ms);
}
