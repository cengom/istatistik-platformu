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

export type AnalysisSpec =
  | { kind: "descriptive"; worksheet: string; columns: string[] }
  | {
      kind: "regression";
      worksheet: string;
      response: string;
      predictors: string[];
      intercept: boolean;
    };

export type AnalysisOutput =
  | {
      kind: "descriptive";
      columns: { column: string; name: string; summary: Summary }[];
    }
  | { kind: "regression"; result: RegressionResult };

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
