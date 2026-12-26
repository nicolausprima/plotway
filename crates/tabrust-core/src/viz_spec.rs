use serde::{Deserialize, Serialize};

use crate::schema::{DatasetMeta, FieldRole, LogicalType};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChartType {
    Auto,
    Bar,
    Column,
    BarStacked,
    Line,
    Area,
    Scatter,
    Pie,
    Donut,
    Heatmap,
    Pivot,
    Table,
    Kpi,
    Map,
    VegaLite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Aggregation {
    None,
    Sum,
    Avg,
    Count,
    CountDistinct,
    Min,
    Max,
    Median,
}

impl Aggregation {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Sum => "SUM",
            Self::Avg => "AVG",
            Self::Count => "COUNT",
            Self::CountDistinct => "COUNTD",
            Self::Min => "MIN",
            Self::Max => "MAX",
            Self::Median => "MEDIAN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateGranularity {
    Year,
    Quarter,
    Month,
    Week,
    Day,
    Hour,
}

impl DateGranularity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Year => "YEAR",
            Self::Quarter => "QUARTER",
            Self::Month => "MONTH",
            Self::Week => "WEEK",
            Self::Day => "DAY",
            Self::Hour => "HOUR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableCalc {
    None,
    PercentOfTotal,
    RunningTotal,
    DiffPrev,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShelfItem {
    pub field: String,
    pub role: FieldRole,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agg: Option<Aggregation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_part: Option<DateGranularity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_calc: Option<TableCalc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
}

impl ShelfItem {
    pub fn output_name(&self, aggregated: bool) -> String {
        if let Some(alias) = &self.alias {
            if !alias.is_empty() {
                return alias.clone();
            }
        }
        if aggregated && self.role == FieldRole::Measure {
            let agg = self.agg.unwrap_or(Aggregation::Sum);
            if agg != Aggregation::None {
                return format!("{}({})", agg.label(), self.field);
            }
        }
        if let Some(dp) = self.date_part {
            return format!("{}({})", dp.label(), self.field);
        }
        self.field.clone()
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MarksSpec {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<ShelfItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<ShelfItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<ShelfItem>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tooltip: Vec<ShelfItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FilterSpec {
    In {
        field: String,
        values: Vec<String>,
        #[serde(default)]
        exclude: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        date_part: Option<DateGranularity>,
    },
    Range {
        field: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        min: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        max: Option<f64>,
    },
    DateRange {
        field: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        start: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        end: Option<String>,
    },
    NotNull {
        field: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SortSpec {
    pub field: String,
    pub direction: SortDirection,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VizOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normalize_stack: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vega_spec_json: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_style: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metric_labels: Option<std::collections::HashMap<String, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_legend: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legend_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_gridlines: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_axis_lines: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_palette: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dual_axis: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_avg_line: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_trendline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show_kpi_delta: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drill_levels: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalcFieldSpec {
    pub name: String,
    pub expression: String,
    pub role: FieldRole,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VizSpec {
    pub version: u32,
    pub dataset_id: String,
    pub chart_type: ChartType,
    #[serde(default)]
    pub columns: Vec<ShelfItem>,
    #[serde(default)]
    pub rows: Vec<ShelfItem>,
    #[serde(default)]
    pub marks: MarksSpec,
    #[serde(default)]
    pub filters: Vec<FilterSpec>,
    #[serde(default)]
    pub sort: Vec<SortSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub calculated_fields: Vec<CalcFieldSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<VizOptions>,
}

impl VizSpec {
    pub fn all_shelf_items(&self) -> Vec<&ShelfItem> {
        let mut items = Vec::new();
        items.extend(self.columns.iter());
        items.extend(self.rows.iter());
        if let Some(c) = &self.marks.color {
            items.push(c);
        }
        if let Some(s) = &self.marks.size {
            items.push(s);
        }
        if let Some(l) = &self.marks.label {
            items.push(l);
        }
        items.extend(self.marks.tooltip.iter());
        items
    }

    pub fn is_raw_table_mode(&self) -> bool {
        if self.chart_type != ChartType::Table {
            return false;
        }
        let items = self.all_shelf_items();
        if items.is_empty() {
            return true;
        }
        items
            .iter()
            .filter(|i| i.role == FieldRole::Measure)
            .all(|i| matches!(i.agg, None | Some(Aggregation::None)))
    }
}

pub fn resolve_chart_type(spec: &VizSpec, meta: &DatasetMeta) -> ChartType {
    if spec.chart_type != ChartType::Auto {
        return spec.chart_type;
    }

    let items = spec.all_shelf_items();
    let dims: Vec<&&ShelfItem> = items
        .iter()
        .filter(|i| i.role == FieldRole::Dimension)
        .collect();
    let measures: Vec<&&ShelfItem> = items
        .iter()
        .filter(|i| i.role == FieldRole::Measure)
        .collect();

    if dims.is_empty() && measures.len() == 1 {
        return ChartType::Kpi;
    }
    if dims.is_empty() && measures.len() >= 2 {
        return ChartType::Scatter;
    }
    if dims.len() == 1 && !measures.is_empty() {
        let dim_field = dims[0].field.as_str();
        let is_temporal = meta
            .fields
            .iter()
            .find(|f| f.name == dim_field)
            .map(|f| matches!(f.logical_type, LogicalType::Date | LogicalType::DateTime))
            .unwrap_or(false)
            || dims[0].date_part.is_some();
        return if is_temporal {
            ChartType::Line
        } else {
            ChartType::Column
        };
    }
    if dims.len() >= 2 && !measures.is_empty() {
        return ChartType::BarStacked;
    }
    ChartType::Table
}
