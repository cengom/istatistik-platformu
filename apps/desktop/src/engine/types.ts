// Rust motorundaki serde türlerinin TypeScript karşılıkları.
// Kaynak: crates/engine/src/{data,project,descriptive,regression}.rs

export type ColumnData =
  | { type: "numeric"; values: (number | null)[] }
  | { type: "text"; values: (string | null)[] }
  | { type: "date"; values: (number | null)[] };

export interface Column {
  id: string;
  name: string;
  unit?: string;
  description?: string;
  data: ColumnData;
}

export interface Worksheet {
  id: string;
  name: string;
  columns: Column[];
}

export interface Summary {
  n: number;
  n_missing: number;
  mean: number;
  se_mean: number | null;
  std_dev: number | null;
  variance: number | null;
  cv_percent: number | null;
  min: number;
  q1: number;
  median: number;
  q3: number;
  max: number;
  range: number;
  iqr: number;
  skewness: number | null;
  kurtosis: number | null;
}

export interface Coefficient {
  predictor: number | null;
  estimate: number;
  std_error: number;
  t_value: number;
}

export interface AnovaRow {
  df: number;
  ss: number;
  ms: number;
}

export interface RegressionResult {
  n: number;
  coefficients: Coefficient[];
  residual_std_dev: number;
  r_squared: number;
  adj_r_squared: number;
  regression: AnovaRow;
  residual: AnovaRow;
  f_value: number;
  fitted: number[];
  residuals: number[];
}

export type SigmaMethod = "average_moving_range" | "r_bar" | "s_bar" | "pooled";
export type ChartType = "i_mr" | "xbar_r" | "xbar_s";
export type SubgroupSpec = { by: "size"; size: number } | { by: "column"; column: string };

export interface KnownParameters {
  mean: number | null;
  sigma: number | null;
}

export interface SpecLimits {
  lsl: number | null;
  usl: number | null;
  target: number | null;
}

export type AnalysisSpec =
  | { kind: "descriptive"; worksheet: string; columns: string[] }
  | {
      kind: "regression";
      worksheet: string;
      response: string;
      predictors: string[];
      intercept: boolean;
    }
  | {
      kind: "control_chart";
      worksheet: string;
      column: string;
      chart: ChartType;
      subgroup: SubgroupSpec;
      known?: KnownParameters;
    }
  | {
      kind: "capability";
      worksheet: string;
      column: string;
      subgroup: SubgroupSpec;
      spec: SpecLimits;
      within_method?: SigmaMethod;
    };

export interface ChartPoint {
  value: number | null;
  center: number;
  lcl: number | null;
  ucl: number;
  size: number;
  failed_tests: number[];
}

export type SeriesKind = "individuals" | "moving_range" | "mean" | "range" | "std_dev";

export interface ChartSeries {
  kind: SeriesKind;
  points: ChartPoint[];
}

export interface ControlChartResult {
  mean: number;
  sigma: number;
  sigma_method: SigmaMethod;
  mean_given: boolean;
  sigma_given: boolean;
  location: ChartSeries;
  dispersion: ChartSeries;
}

export interface Ppm {
  below_lsl: number | null;
  above_usl: number | null;
  total: number;
}

export interface CapabilityResult {
  n: number;
  subgroup_count: number;
  mean: number;
  sigma_within: number;
  sigma_within_method: SigmaMethod;
  sigma_overall: number;
  spec: SpecLimits;
  cp: number | null;
  cpl: number | null;
  cpu: number | null;
  cpk: number;
  pp: number | null;
  ppl: number | null;
  ppu: number | null;
  ppk: number;
  cpm: number | null;
  ppm_observed: Ppm;
  ppm_expected_within: Ppm;
  ppm_expected_overall: Ppm;
}

export type AnalysisOutput =
  | {
      kind: "descriptive";
      columns: { column: string; name: string; summary: Summary }[];
    }
  | { kind: "regression"; result: RegressionResult }
  | { kind: "control_chart"; result: ControlChartResult }
  | { kind: "capability"; result: CapabilityResult };

export interface AnalysisRecord {
  id: string;
  created_at: string;
  spec: AnalysisSpec;
  output: AnalysisOutput;
}

export type EngineError =
  | { code: "not_enough_data"; needed: number; got: number }
  | { code: "length_mismatch"; expected: number; got: number }
  | { code: "rank_deficient"; rank: number; columns: number }
  | { code: "invalid_argument"; name: string }
  | { code: "column_not_found"; id: string }
  | { code: "wrong_column_type"; id: string; expected: string };

export type CommandError =
  | ({ source: "engine" } & EngineError)
  | { source: "internal"; message: string };
