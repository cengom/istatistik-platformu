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
  p_value?: number | null;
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
  f_p_value?: number | null;
  fitted: number[];
  residuals: number[];
  diagnostics?: Diagnostics | null;
}

export interface Diagnostics {
  leverage: number[];
  standardized: number[];
  deleted_t: number[];
  cooks_distance: number[];
  durbin_watson: number;
  vif: (number | null)[];
  normal_scores: number[];
  unusual: { index: number; large_residual: boolean; high_leverage: boolean }[];
  histogram?: Histogram | null;
}

export type SigmaMethod = "average_moving_range" | "r_bar" | "s_bar" | "pooled" | "between_within";
export type ChartType = "i_mr" | "xbar_r" | "xbar_s";
export type SubgroupSpec = { by: "size"; size: number } | { by: "column"; column: string };

export interface KnownParameters {
  mean: number | null;
  sigma: number | null;
}

/** Yeterlilik raporunda bir alt grup: sırası (1'den) ve değerleri. */
export interface LastSubgroup {
  index: number;
  values: number[];
}

/** Yeterlilik grafiği: ortalama ve ±3σ aralıkları. */
export interface CapabilitySpread {
  mean: number;
  within: [number, number];
  overall: [number, number];
}

export interface SpecLimits {
  lsl: number | null;
  usl: number | null;
  target: number | null;
}

export type AnalysisSpec =
  | { kind: "descriptive"; worksheet: string; columns: string[] }
  | { kind: "correlation"; worksheet: string; columns: string[]; method?: CorrelationMethod; confidence?: number }
  | { kind: "box_plot"; worksheet: string; columns: string[]; group?: string | null }
  | { kind: "individual_value_plot"; worksheet: string; columns: string[]; group?: string | null }
  | { kind: "interval_plot"; worksheet: string; columns: string[]; group?: string | null; confidence?: number }
  | { kind: "scatter_plot"; worksheet: string; x: string; y: string; group?: string | null; fit_line?: boolean }
  | { kind: "bar_chart"; worksheet: string; category: string; value?: string | null; statistic?: CategoryStatistic }
  | { kind: "pie_chart"; worksheet: string; category: string; value?: string | null }
  | { kind: "graphical_summary"; worksheet: string; column: string; confidence?: number }
  | { kind: "time_series_plot"; worksheet: string; columns: string[]; time?: string | null }
  | { kind: "distribution_plot"; distribution: CalcDistribution; shade?: Shade | null }
  | { kind: "run_chart"; worksheet: string; column: string; subgroup_size?: number }
  | { kind: "multi_vari"; worksheet: string; response: string; factors: string[] }
  | { kind: "tolerance_interval"; worksheet: string; column: string; proportion: number; confidence: number }
  | { kind: "fitted_line"; worksheet: string; response: string; predictor: string; order?: number; confidence?: number }
  | {
      kind: "stepwise_regression";
      worksheet: string;
      response: string;
      predictors: string[];
      method: SelectionMethod;
      alpha_enter: number;
      alpha_remove: number;
    }
  | {
      kind: "regression";
      worksheet: string;
      response: string;
      predictors: string[];
      intercept: boolean;
    }
  | {
      kind: "logistic_regression";
      worksheet: string;
      response: string;
      /** Olay (1) kabul edilen düzey; verilmezse sıralamada sonuncu. */
      event?: string | null;
      predictors: string[];
      confidence?: number;
    }
  | {
      kind: "control_chart";
      worksheet: string;
      column: string;
      chart: ChartType;
      subgroup: SubgroupSpec;
      known?: KnownParameters;
    }
  | { kind: "distribution_identification"; worksheet: string; column: string }
  | {
      kind: "distribution_capability";
      worksheet: string;
      column: string;
      spec: SpecLimits;
      distribution: FitDistribution;
    }
  | {
      kind: "capability";
      worksheet: string;
      column: string;
      subgroup: SubgroupSpec;
      spec: SpecLimits;
      within_method?: SigmaMethod;
      transform?: CapabilityTransform;
    }
  | { kind: "capability_report"; worksheet: string; column: string; subgroup: SubgroupSpec; spec: SpecLimits }
  | { kind: "attribute_chart"; worksheet: string; chart: AttributeChartType; counts: string; size?: SampleSize }
  | {
      kind: "attribute_capability";
      worksheet: string;
      distribution: AttributeDistribution;
      counts: string;
      size: SampleSize;
      confidence?: number;
      target?: number;
    }
  | { kind: "histogram"; worksheet: string; column: string; bins?: number }
  | { kind: "tally"; worksheet: string; columns: string[] }
  | { kind: "acceptance_sampling"; plan: AcceptancePlanSpec }
  | { kind: "acceptance_variables"; plan: VarAcceptancePlanSpec }
  | {
      kind: "acceptance_variables_judge";
      worksheet: string;
      column: string;
      k: number;
      lsl?: number;
      usl?: number;
      sigma?: number;
    }
  | { kind: "cause_effect"; worksheet: string; branches: string[]; effect: string }
  | { kind: "pareto"; worksheet: string; labels: string; counts?: string; combine_after?: number; other_label?: string }
  | { kind: "probability_plot"; worksheet: string; column: string }
  | { kind: "one_way_anova"; worksheet: string; response: string; factor: string; confidence?: number; control?: string }
  | { kind: "equal_variances"; worksheet: string; response: string; factor: string; confidence?: number }
  | { kind: "nonparametric"; worksheet: string; test: NonparametricSpec; alternative?: Alternative }
  | { kind: "outlier_test"; worksheet: string; column: string; side?: OutlierSide; alpha?: number }
  | { kind: "distribution_calculator"; distribution: CalcDistribution; mode: CalcMode; values: number[] }
  | {
      kind: "power_sample_size";
      test: PowerTest;
      sigma?: number;
      baseline?: number;
      levels?: number;
      alpha?: number;
      alternative?: Alternative;
      solve: PowerSolve;
    }
  | {
      kind: "attribute_agreement";
      worksheet: string;
      part: string;
      appraiser: string;
      rating: string;
      standard?: string;
      confidence?: number;
    }
  | { kind: "two_way_anova"; worksheet: string; response: string; factor_a: string; factor_b: string; interaction?: boolean }
  | { kind: "gage_type1"; worksheet: string; measurement: string; options: Type1Options }
  | {
      kind: "between_within_chart";
      worksheet: string;
      column: string;
      subgroup: SubgroupSpec;
      within: "range" | "std_dev";
    }
  | {
      kind: "time_weighted_chart";
      worksheet: string;
      column: string;
      subgroup: SubgroupSpec;
      chart: TimeWeighted;
      known?: KnownParameters;
    }
  | { kind: "gage_linearity"; worksheet: string; reference: string; measurement: string; options?: { process_variation?: number | null } }
  | {
      kind: "gage_rr";
      worksheet: string;
      measurement: string;
      part: string;
      operator: string;
      options?: Partial<GageOptions>;
    }
  | {
      kind: "hypothesis_test";
      worksheet: string;
      test: HypothesisSpec;
      alternative: Alternative;
      confidence: number;
    }
  | { kind: "proportion_test"; test: ProportionSpec; alternative: Alternative; confidence: number }
  | { kind: "chi_square_independence"; worksheet: string; data: ContingencySpec }
  | { kind: "goodness_of_fit"; worksheet: string; observed: string; categories?: string; proportions?: string }
  | { kind: "factorial"; worksheet: string; response: string; factors: string[]; max_order?: number; alpha?: number }
  | { kind: "response_surface"; worksheet: string; response: string; factors: string[] }
  | { kind: "general_linear_model"; worksheet: string; response: string; factors: string[]; covariates: string[]; interactions: boolean }
  | { kind: "response_optimizer"; worksheet: string; responses: string[]; goals: ResponseGoal[]; factors: string[] };

export interface FactorialDesignSpec {
  factors: { name: string; low: number; high: number }[];
  replicates: number;
  fraction: number;
  center_points: number;
  randomize: boolean;
  seed: number;
}

export interface DesignTable {
  factor_names: string[];
  std_order: number[];
  run_order: number[];
  point_type: number[];
  values: number[][];
  generators: string[];
  defining_relation: string[];
  resolution: number | null;
}

export interface FactorInfo {
  name: string;
  letter: string;
  low: string;
  high: string;
  center: number | null;
}

export interface Effect {
  factors: number[];
  term: string;
  effect: number;
  coefficient: number;
  se_coefficient: number | null;
  t_value: number | null;
  p_value: number | null;
  aliases?: string[];
}

export type DoeSource =
  | { type: "model" }
  | { type: "order"; value: number }
  | { type: "term"; value: string }
  | { type: "curvature" }
  | { type: "error" }
  | { type: "lack_of_fit" }
  | { type: "pure_error" }
  | { type: "total" };

export interface DoeAnovaRow {
  source: DoeSource;
  df: number;
  ss: number;
  ms: number | null;
  f: number | null;
  p_value: number | null;
}

export interface FactorialResult {
  n: number;
  corner_points: number;
  center_points: number;
  factors: FactorInfo[];
  constant: number;
  se_constant: number | null;
  effects: Effect[];
  curvature: { coefficient: number; se_coefficient: number | null; t_value: number | null; p_value: number | null } | null;
  anova: DoeAnovaRow[];
  s: number | null;
  r_squared: number;
  adj_r_squared: number | null;
  pred_r_squared: number | null;
  lenth: { pse: number; margin: number; df: number } | null;
  main_effects: { factor: number; low_mean: number; high_mean: number }[];
  center_mean: number | null;
  overall_mean: number;
  alpha: number;
  normal_scores: number[];
  pareto_limit: number | null;
  interactions: { a: number; b: number; means: [number, number, number, number] }[];
  uncoded: { factors: number[]; coefficient: number }[];
  constant_aliases?: string[];
}

export type ProportionMethod = "exact" | "normal";

export type ProportionSpec =
  | { type: "one"; events: number; trials: number; p0: number; method: ProportionMethod }
  | {
      type: "two";
      events1: number;
      trials1: number;
      events2: number;
      trials2: number;
      diff0: number;
      pooled: boolean;
    };

export type ContingencySpec =
  | { by: "table"; columns: string[]; row_labels?: string }
  | { by: "raw"; rows: string; columns: string };

export interface ConfidenceInterval {
  level: number;
  lower: number | null;
  upper: number | null;
}

export interface ProportionTestResult {
  method: ProportionMethod;
  alternative: Alternative;
  samples: { events: number; trials: number; proportion: number }[];
  estimate: number;
  hypothesized: number;
  statistic: number | null;
  p_value: number;
  ci: ConfidenceInterval;
  fisher_p_value?: number | null;
  pooled: boolean;
}

export interface ChiSquareStatistic {
  statistic: number;
  df: number;
  p_value: number;
}

export interface ContingencyResult {
  row_labels: string[];
  column_labels: string[];
  observed: number[][];
  expected: number[][];
  contributions: number[][];
  row_totals: number[];
  column_totals: number[];
  total: number;
  pearson: ChiSquareStatistic;
  likelihood_ratio: ChiSquareStatistic;
  low_expected: number;
  min_expected: number;
}

export interface GoodnessOfFitResult {
  categories: string[];
  observed: number[];
  proportions: number[];
  expected: number[];
  contributions: number[];
  total: number;
  test: ChiSquareStatistic;
  low_expected: number;
}

export interface ChartPoint {
  value: number | null;
  center: number;
  lcl: number | null;
  ucl: number;
  size: number;
  failed_tests: number[];
}

export type SeriesKind =
  | "individuals"
  | "moving_range"
  | "mean"
  | "range"
  | "std_dev"
  | "proportion"
  | "defectives"
  | "defects"
  | "defects_per_unit";

export type AttributeChartType = "p" | "np" | "c" | "u" | "laney_p" | "laney_u";
export type SampleSize = { by: "constant"; size: number } | { by: "column"; column: string };

export interface AttributeChartResult {
  chart: AttributeChartType;
  center: number;
  total_count: number;
  total_size: number;
  /** Laney grafiklerinde σ_z. */
  sigma_z?: number;
  series: ChartSeries;
}

export type AttributeDistribution = "binomial" | "poisson";

export interface AttributeCapabilityResult {
  distribution: AttributeDistribution;
  total_count: number;
  total_size: number;
  mean: number;
  ci: ConfidenceInterval;
  ppm: number | null;
  process_z: number | null;
  z_lower: number | null;
  z_upper: number | null;
  target: number | null;
  min_rate: number;
  max_rate: number;
  cumulative: number[];
  rates: [number, number][];
  chart: AttributeChartResult;
}

export interface Histogram {
  edges: number[];
  counts: number[];
  n: number;
  mean: number;
  std_dev: number;
  normal_curve: [number, number][];
}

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

// Gruplar arası/içi grafikler. Kaynak: crates/engine/src/spc/charts.rs
export interface BetweenWithinResult {
  mean: number;
  sigma_means: number;
  sigma_within: number;
  sigma_between: number;
  sigma_total: number;
  sigma_method: SigmaMethod;
  means: ChartSeries;
  moving_range: ChartSeries;
  within: ChartSeries;
}

export type FitDistribution =
  | "normal"
  | "lognormal"
  | "weibull"
  | "exponential"
  | "smallest_extreme_value"
  | "largest_extreme_value";

export type DistParams =
  | { type: "normal"; mean: number; std_dev: number }
  | { type: "lognormal"; location: number; scale: number }
  | { type: "weibull"; shape: number; scale: number }
  | { type: "exponential"; scale: number }
  | { type: "smallest_extreme_value"; location: number; scale: number }
  | { type: "largest_extreme_value"; location: number; scale: number };

export interface FittedDistribution {
  distribution: FitDistribution;
  params: DistParams;
  n: number;
  ad_statistic: number;
  p_value: number;
  p_bound: "at_least" | "at_most" | null;
}

export interface ProbabilityPlotData {
  points: [number, number][];
  line: [[number, number], [number, number]];
  x_ticks: [number, number][];
  p_ticks: [number, number][];
}

export interface IdentificationRow {
  fit: FittedDistribution;
  plot: ProbabilityPlotData;
}

export interface Identification {
  n: number;
  rows: IdentificationRow[];
  best: FitDistribution;
}

export interface DistributionCapability {
  n: number;
  spec: SpecLimits;
  fit: FittedDistribution;
  mean: number;
  std_dev: number;
  lower_percentile: number;
  median: number;
  upper_percentile: number;
  pp: number | null;
  ppl: number | null;
  ppu: number | null;
  ppk: number;
  ppm_observed: Ppm;
  ppm_expected: Ppm;
  histogram: Histogram | null;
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
  /** Gruplar arası/içi yönteminde σ bileşenleri (sigma_within toplamdır). */
  between_within?: { means: number; within: number; between: number; total: number };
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
  intervals?: CapabilityIntervals | null;
  histogram?: Histogram | null;
  transform?: TransformInfo | null;
}

export type CapabilityTransform = { type: "none" } | { type: "box_cox"; lambda?: number } | { type: "johnson" };

export interface JohnsonFit {
  family: "sb" | "sl" | "su";
  gamma: number;
  eta: number;
  epsilon: number;
  lambda: number;
  z: number;
  p_value: number;
}

export interface TransformInfo {
  lambda: number;
  johnson?: JohnsonFit;
  estimate: { lambda_mle: number; ci_lower: number; ci_upper: number; rounded: number; log_likelihood: number } | null;
  original_spec: SpecLimits;
  normality_p_before: number | null;
  normality_p_after: number | null;
}

export interface Bounds {
  lower: number;
  upper: number;
}

export interface CapabilityIntervals {
  level: number;
  df_within: number;
  df_overall: number;
  cp: Bounds | null;
  cpk: Bounds;
  pp: Bounds | null;
  ppk: Bounds;
}

export type Alternative = "two_sided" | "less" | "greater";

export type HypothesisSpec =
  | { type: "one_sample_t"; column: string; mu0: number }
  | { type: "one_sample_z"; column: string; mu0: number; sigma: number }
  | { type: "two_sample_t"; first: string; second: string; diff0: number; equal_variances: boolean }
  | { type: "paired_t"; first: string; second: string; diff0: number }
  | { type: "one_variance"; column: string; sigma0: number }
  | { type: "two_variances"; first: string; second: string }
  | { type: "normality"; column: string };

export type HypothesisType = HypothesisSpec["type"];

export interface SampleStats {
  n: number;
  mean: number;
  std_dev: number;
  se_mean: number;
}

export interface TestResult {
  kind: "t" | "z" | "chi_squared" | "f" | "anderson_darling";
  alternative: Alternative;
  samples: SampleStats[];
  estimate: number;
  hypothesized: number;
  statistic: number;
  df: number | null;
  df2: number | null;
  p_value: number;
  ci: { level: number; lower: number | null; upper: number | null } | null;
}

export type AnalysisOutput =
  | {
      kind: "descriptive";
      columns: { column: string; name: string; summary: Summary }[];
    }
  | { kind: "regression"; result: RegressionResult }
  | { kind: "stepwise_regression"; result: SelectionResult }
  | { kind: "correlation"; result: CorrelationResult }
  | { kind: "box_plot"; result: { boxes: BoxStats[] } }
  | { kind: "fitted_line"; result: FittedLineResult }
  | { kind: "run_chart"; result: RunChartResult }
  | { kind: "multi_vari"; result: MultiVariResult }
  | { kind: "tolerance_interval"; result: ToleranceResult }
  | { kind: "logistic_regression"; result: LogisticResult; event: string; reference: string }
  | { kind: "control_chart"; result: ControlChartResult }
  | { kind: "capability"; result: CapabilityResult }
  | {
      kind: "capability_report";
      chart: ChartType;
      control: ControlChartResult;
      capability: CapabilityResult;
      probability: ProbabilityPlot;
      last_subgroups?: LastSubgroup[];
      spread?: CapabilitySpread | null;
    }
  | { kind: "distribution_capability"; result: DistributionCapability }
  | { kind: "distribution_identification"; result: Identification }
  | { kind: "hypothesis_test"; result: TestResult }
  | { kind: "one_way_anova"; result: OneWayResult }
  | { kind: "equal_variances"; result: EqualVariancesResult }
  | { kind: "nonparametric"; result: NonparametricResult }
  | { kind: "outlier_test"; result: GrubbsResult; row: number; values?: number[] }
  | { kind: "distribution_calculator"; result: CalcResult }
  | { kind: "individual_value_plot"; result: IndividualValuePlot }
  | { kind: "interval_plot"; result: IntervalPlot }
  | { kind: "scatter_plot"; result: ScatterPlot }
  | { kind: "bar_chart"; result: CategoryChart }
  | { kind: "pie_chart"; result: CategoryChart }
  | { kind: "graphical_summary"; result: GraphicalSummary }
  | { kind: "time_series_plot"; result: TimeSeriesPlot }
  | { kind: "distribution_plot"; result: DistPlot }
  | { kind: "power_sample_size"; result: PowerResult }
  | { kind: "gage_linearity"; result: LinearityResult }
  | { kind: "gage_type1"; result: Type1Result }
  | { kind: "time_weighted_chart"; result: TimeWeightedResult }
  | { kind: "between_within_chart"; result: BetweenWithinResult }
  | { kind: "two_way_anova"; result: TwoWayResult }
  | { kind: "attribute_agreement"; result: AttributeAgreementResult }
  | { kind: "attribute_chart"; result: AttributeChartResult }
  | { kind: "attribute_capability"; result: AttributeCapabilityResult }
  | { kind: "histogram"; result: Histogram }
  | { kind: "pareto"; result: ParetoResult }
  | { kind: "tally"; result: TallyTable[] }
  | { kind: "acceptance_sampling"; result: AcceptanceResult }
  | { kind: "acceptance_variables"; result: VarAcceptanceResult }
  | { kind: "acceptance_variables_judge"; result: VarJudgement }
  | { kind: "cause_effect"; result: CauseEffect }
  | { kind: "probability_plot"; result: ProbabilityPlot }
  | { kind: "gage_rr"; result: GageResult }
  | { kind: "proportion_test"; result: ProportionTestResult }
  | { kind: "chi_square_independence"; result: ContingencyResult }
  | { kind: "goodness_of_fit"; result: GoodnessOfFitResult }
  | { kind: "factorial"; result: FactorialResult }
  | { kind: "response_surface"; result: RsmResult }
  | { kind: "general_linear_model"; result: GlmResult }
  | { kind: "response_optimizer"; result: OptimizerResult };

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
  | { code: "wrong_column_type"; id: string; expected: string }
  | { code: "unsupported_format"; found: number; supported: number }
  | { code: "invalid_file"; message: string }
  | { code: "formula"; position: number; reason: string; token: string };

export type CommandError =
  | ({ source: "engine" } & EngineError)
  | { source: "internal"; message: string };

export type Source =
  | "factor"
  | "part"
  | "operator"
  | "part_operator"
  | "part_within_operator"
  | "factor_a"
  | "factor_b"
  | "interaction"
  | "error"
  | "total";

export interface SourceRow {
  source: Source;
  df: number;
  ss: number;
  ms: number | null;
  f: number | null;
  p_value: number | null;
}

export interface GroupStats {
  level: string;
  n: number;
  mean: number;
  std_dev: number | null;
  ci_lower: number;
  ci_upper: number;
}

export interface OneWayResult {
  n: number;
  confidence: number;
  table: SourceRow[];
  pooled_std_dev: number;
  r_squared: number;
  adj_r_squared: number;
  groups: GroupStats[];
  tukey?: PairComparison[];
  /** Fisher LSD; `q` alanı |t|. */
  fisher?: PairComparison[];
  games_howell?: PairComparison[];
  /** Kontrolle karşılaştırma; `a` işlem, `b` kontrol, `q` alanı |t|. */
  dunnett?: { control: string; critical: number; comparisons: PairComparison[] };
}

export interface KappaValue {
  category: string | null;
  kappa: number;
  std_error: number;
  z: number;
  p_value: number;
}

export interface FleissKappa {
  overall: KappaValue;
  categories: KappaValue[];
}

export interface MatchSummary {
  inspected: number;
  matched: number;
  percent: number;
  ci_lower: number;
  ci_upper: number;
}

export interface Assessment {
  matches: MatchSummary;
  kappa: FleissKappa | null;
}

export interface AppraiserAssessment {
  appraiser: string;
  within: Assessment | null;
  vs_standard: Assessment | null;
}

export interface AttributeAgreementResult {
  confidence: number;
  parts: number;
  trials: number;
  categories: string[];
  appraisers: AppraiserAssessment[];
  between: Assessment;
  all_vs_standard: Assessment | null;
}

export type PowerTest =
  | "one_sample_t"
  | "paired_t"
  | "two_sample_t"
  | "one_proportion"
  | "two_proportions"
  | "one_way_anova";

export type PowerSolve =
  | { solve_for: "power"; sample_sizes: number[]; differences: number[] }
  | { solve_for: "sample_size"; differences: number[]; powers: number[] }
  | { solve_for: "difference"; sample_sizes: number[]; powers: number[] };

export interface PowerRow {
  sample_size: number;
  difference: number;
  target_power: number | null;
  power: number;
}

export interface PowerResult {
  test: PowerTest;
  alternative: Alternative;
  alpha: number;
  sigma: number;
  /** Oran testlerinde p₀ ya da p₂. */
  baseline?: number | null;
  /** ANOVA'da grup sayısı. */
  levels?: number | null;
  rows: PowerRow[];
  curves: { sample_size: number; points: [number, number][] }[];
}

export interface IndividualValuePlot {
  groups: { label: string; n: number; mean: number; values: number[] }[];
}
export interface IntervalPlot {
  confidence: number;
  groups: { label: string; n: number; mean: number; std_dev: number | null; lower: number | null; upper: number | null }[];
}
export interface GraphicalSummary {
  confidence: number;
  summary: Summary;
  histogram: Histogram;
  box_plot: BoxStats;
  normality: TestResult;
  mean_interval: [number, number];
  std_dev_interval: [number, number];
  median_interval: { lower: number; upper: number; achieved: number } | null;
}

export type CategoryStatistic = "count" | "sum" | "mean";
export interface CategoryChart {
  statistic: CategoryStatistic;
  categories: { label: string; n: number; value: number; percent: number | null }[];
}

export interface ScatterPlot {
  x_name: string;
  y_name: string;
  x: number[];
  y: number[];
  groups?: string[];
  /** ŷ = a + b·x: [a, b]. */
  fit?: [number, number];
}

export type CalcDistribution =
  | { type: "normal"; mean: number; std_dev: number }
  | { type: "student_t"; df: number }
  | { type: "chi_square"; df: number }
  | { type: "f"; df1: number; df2: number }
  | { type: "exponential"; scale: number }
  | { type: "lognormal"; location: number; scale: number }
  | { type: "weibull"; shape: number; scale: number }
  | { type: "uniform"; lower: number; upper: number }
  | { type: "binomial"; trials: number; p: number }
  | { type: "poisson"; mean: number };
export type CalcMode = "density" | "cumulative" | "inverse";
export interface CalcResult {
  distribution: CalcDistribution;
  mode: CalcMode;
  discrete: boolean;
  rows: { input: number; output: number; cumulative_at?: number }[];
}

/** Dağılım grafiğinde taranan bölge. */
export type Shade =
  | { type: "left"; x: number }
  | { type: "right"; x: number }
  | { type: "between"; lower: number; upper: number }
  | { type: "outside"; lower: number; upper: number };
export interface DistPlot {
  distribution: CalcDistribution;
  discrete: boolean;
  /** (x, yoğunluk ya da P(X = x)). */
  points: [number, number][];
  shade?: Shade;
  probability?: number;
}

export interface TimeSeriesPlot {
  series: { name: string; values: (number | null)[] }[];
  labels?: string[];
}

export type OutlierSide = "either" | "smallest" | "largest";

/** Grubbs aykırı değer testi sonucu. */
export interface GrubbsResult {
  n: number;
  mean: number;
  std_dev: number;
  min: number;
  max: number;
  side: OutlierSide;
  statistic: number;
  p_value: number;
  alpha: number;
  critical: number;
  value: number;
  index: number;
  is_smallest: boolean;
}

export type NonparametricSpec =
  | { type: "mann_whitney"; column1: string; column2: string }
  | { type: "wilcoxon"; column: string; median0: number }
  | { type: "wilcoxon_paired"; column1: string; column2: string }
  | { type: "kruskal_wallis"; response: string; factor: string }
  | { type: "sign"; column: string; median0: number }
  | { type: "mood_median"; response: string; factor: string }
  | { type: "friedman"; response: string; treatment: string; block: string };

export interface RankGroup {
  label: string;
  n: number;
  median: number;
  mean_rank: number | null;
  z: number | null;
  /** İşaret / Mood: ölçütün altında (Mood'da altında ya da eşit) kalanlar. */
  below?: number;
  above?: number;
}

export interface NonparametricResult {
  test: "mann_whitney" | "wilcoxon" | "kruskal_wallis" | "sign" | "mood_median" | "friedman";
  alternative: Alternative;
  statistic: number;
  z: number | null;
  df: number | null;
  p_value: number;
  method: "exact" | "normal_approximation" | "chi_square_approximation";
  estimate: number | null;
  hypothesized: number;
  zeros_dropped: number;
  groups: RankGroup[];
  grand_median?: number;
  blocks?: number;
}

export interface SigmaInterval {
  level: string;
  n: number;
  std_dev: number;
  ci_lower: number;
  ci_upper: number;
}

export interface VarianceTest {
  statistic: number;
  df1: number;
  df2: number | null;
  p_value: number;
}

export interface EqualVariancesResult {
  n: number;
  confidence: number;
  groups: SigmaInterval[];
  bartlett: VarianceTest;
  levene: VarianceTest;
}

export interface CellStats {
  a: string;
  b: string;
  n: number;
  mean: number | null;
}

export interface LevelMean {
  level: string;
  n: number;
  mean: number;
  fitted_mean: number;
}

export interface TwoWayResult {
  n: number;
  confidence: number;
  interaction: boolean;
  balanced: boolean;
  table: SourceRow[];
  std_dev: number;
  r_squared: number;
  adj_r_squared: number;
  levels_a: LevelMean[];
  levels_b: LevelMean[];
  cells: CellStats[];
  tukey_a: PairComparison[];
  tukey_b: PairComparison[];
  fitted: number[];
  residuals: number[];
  diagnostics: Diagnostics | null;
}

export interface PairComparison {
  a: string;
  b: string;
  difference: number;
  ci_lower: number;
  ci_upper: number;
  q: number;
  p_value: number;
}

export interface GageOptions {
  interaction_alpha: number;
  study_multiplier: number;
  tolerance: number | null;
  /** İç içe tasarım (tahribatlı test). */
  nested?: boolean;
}

export type GageComponent =
  | "total_gage_rr"
  | "repeatability"
  | "reproducibility"
  | "operator"
  | "part_operator"
  | "part_to_part"
  | "total_variation";

export interface ComponentRow {
  component: GageComponent;
  variance: number;
  contribution_percent: number;
  std_dev: number;
  study_var: number;
  study_var_percent: number;
  tolerance_percent: number | null;
}

export interface GageResult {
  parts: number;
  operators: number;
  replicates: number;
  options: GageOptions;
  full_table: SourceRow[];
  reduced_table: SourceRow[] | null;
  interaction_removed: boolean;
  components: ComponentRow[];
  distinct_categories: number;
  part_labels: string[];
  operator_labels: string[];
}

export interface ParetoBar {
  label: string;
  count: number;
  percent: number;
  cumulative_percent: number;
}

export interface ParetoResult {
  total: number;
  bars: ParetoBar[];
  other_categories: number;
}

export interface ProbabilityPlot {
  x: number[];
  p: number[];
  z: number[];
  mean: number;
  std_dev: number;
  ticks: [number, number][];
  test: TestResult;
}

export interface LinearityCoefficient {
  estimate: number;
  se: number;
  t: number;
  p_value: number;
}

export interface BiasRow {
  /** Genel satırda null. */
  reference: number | null;
  n: number;
  bias: number;
  sd: number | null;
  t: number | null;
  p_value: number | null;
  percent_bias: number | null;
}

export interface LinearityResult {
  n: number;
  intercept: LinearityCoefficient;
  slope: LinearityCoefficient;
  s: number;
  r_squared: number;
  process_variation: number | null;
  linearity: number | null;
  percent_linearity: number;
  bias: BiasRow[];
  points: [number, number][];
  band: [number, number, number, number][];
}

export interface Type1Options {
  reference: number;
  tolerance: number;
  k_percent?: number;
  spread?: number;
  resolution?: number | null;
}

export interface Type1Result {
  n: number;
  mean: number;
  std_dev: number;
  options: Required<Type1Options>;
  bias: number;
  t: number;
  p_value: number;
  cg: number;
  cgk: number;
  percent_resolution: number | null;
  values: number[];
}

export type TimeWeighted = { type: "ewma"; lambda: number; l: number } | { type: "cusum"; k: number; h: number };

export interface TimeWeightedPoint {
  raw: number;
  size: number;
  value: number;
  lower_value: number | null;
  center: number;
  lcl: number;
  ucl: number;
  signal: boolean;
  run_upper: number;
  run_lower: number;
}

export interface TimeWeightedResult {
  chart: TimeWeighted;
  mean: number;
  sigma: number;
  mean_given: boolean;
  sigma_given: boolean;
  standardized: boolean;
  points: TimeWeightedPoint[];
}

// Kaynak: crates/engine/src/correlation.rs
export type CorrelationMethod = "pearson" | "spearman";

export interface CorrelationPair {
  i: number;
  j: number;
  n: number;
  r: number;
  p_value: number | null;
  lower: number | null;
  upper: number | null;
}

export interface CorrelationResult {
  method: CorrelationMethod;
  confidence: number;
  pairs: CorrelationPair[];
  points: [number, number][] | null;
}

// Kaynak: crates/engine/src/graphs.rs
export interface BoxStats {
  label: string;
  n: number;
  mean: number;
  min: number;
  q1: number;
  median: number;
  q3: number;
  max: number;
  lower_whisker: number;
  upper_whisker: number;
  outliers: number[];
}

// Kaynak: crates/engine/src/fitted_line.rs
export interface BandPoint {
  x: number;
  fit: number;
  ci_lower: number;
  ci_upper: number;
  pi_lower: number;
  pi_upper: number;
}

export interface FittedLineResult {
  order: number;
  n: number;
  confidence: number;
  coefficients: number[];
  s: number;
  r_squared: number;
  adj_r_squared: number;
  f: number;
  df_regression: number;
  df_error: number;
  p_value: number;
  points: [number, number][];
  band: BandPoint[];
}

// Kaynak: crates/engine/src/run_chart.rs
export interface RunsTest {
  observed: number;
  expected: number;
  longest: number;
  z: number;
  p_few: number;
  p_many: number;
}

export interface RunChartResult {
  values: number[];
  subgroup_size: number;
  median: number;
  about_median: RunsTest;
  up_down: RunsTest;
}

// Kaynak: crates/engine/src/logistic.rs
export interface LogisticCoefficient {
  /** Sabit terimde null, aksi hâlde tahminci sırası. */
  predictor: number | null;
  estimate: number;
  se: number;
  z: number;
  p_value: number;
  odds_ratio: number | null;
  or_lower: number | null;
  or_upper: number | null;
}

export interface LogisticResult {
  n: number;
  events: number;
  confidence: number;
  coefficients: LogisticCoefficient[];
  log_likelihood: number;
  null_log_likelihood: number;
  deviance: number;
  g: number;
  g_df: number;
  g_p_value: number;
  mcfadden_r2: number;
  aic: number;
  iterations: number;
  /** [[gerçek 0: tahmin 0, tahmin 1], [gerçek 1: tahmin 0, tahmin 1]] (eşik 0,5). */
  classification: [[number, number], [number, number]];
  curve: [number, number][] | null;
  points: [number, number][] | null;
}

// Kaynak: crates/engine/src/stepwise.rs
export type SelectionMethod = "stepwise" | "forward" | "backward";

export interface SelectionStep {
  action: "enter" | "remove";
  predictor: number;
  p_value: number;
  model: number[];
  s: number;
  r_squared: number;
  adj_r_squared: number;
  mallows_cp: number | null;
}

export interface SelectionResult {
  method: SelectionMethod;
  alpha_enter: number;
  alpha_remove: number;
  steps: SelectionStep[];
  selected: number[];
  fit: RegressionResult;
}
// Kaynak: crates/engine/src/rsm.rs
export type CcdAlpha = "rotatable" | "face_centered";
export type RsmDesignType = { type: "central_composite"; alpha: CcdAlpha } | { type: "box_behnken" };

export interface RsmDesignSpec {
  factors: { name: string; low: number; high: number }[];
  design: RsmDesignType;
  center_points?: number;
  randomize: boolean;
  seed: number;
}

export interface RsmCoefficient {
  /** [] sabit, [i] doğrusal, [i, i] kare, [i, j] etkileşim. */
  term: number[];
  coded: number;
  se: number;
  t: number;
  p_value: number;
  uncoded: number;
}

export type RsmSource =
  | "model"
  | "linear"
  | "square"
  | "interaction"
  | "error"
  | "lack_of_fit"
  | "pure_error"
  | "total";

export interface RsmAnovaRow {
  source: RsmSource;
  df: number;
  ss: number;
  ms: number;
  f: number | null;
  p_value: number | null;
}

export interface StationaryPoint {
  coded: number[];
  uncoded: number[];
  predicted: number;
  eigenvalues: number[];
  kind: "maximum" | "minimum" | "saddle";
  inside: boolean;
}

export interface ContourGrid {
  i: number;
  j: number;
  x: number[];
  y: number[];
  /** z[r][c]: y[r], x[c] noktasında tahmin. */
  z: number[][];
}

export interface RsmResult {
  n: number;
  factor_names: string[];
  centers: number[];
  half_ranges: number[];
  coefficients: RsmCoefficient[];
  anova: RsmAnovaRow[];
  s: number;
  r_squared: number;
  adj_r_squared: number;
  pred_r_squared: number | null;
  stationary: StationaryPoint | null;
  contours: ContourGrid[];
}

// Kaynak: crates/engine/src/optimize.rs
export type OptimizeGoal = "maximize" | "minimize" | "target";

export interface ResponseGoal {
  goal: OptimizeGoal;
  lower?: number;
  target: number;
  upper?: number;
  weight: number;
  importance: number;
}

export interface OptimizerProfile {
  factor: number;
  x: number[];
  /** fits[r][i]: r yanıtının x[i]'deki tahmini. */
  fits: number[][];
  composite: number[];
}

export interface OptimizerResult {
  n: number;
  factor_names: string[];
  lower: number[];
  upper: number[];
  settings: number[];
  coded: number[];
  responses: { name: string; fit: number; desirability: number }[];
  composite: number;
  r_squared: number[];
  profiles: OptimizerProfile[];
}

// Kaynak: crates/engine/src/tolerance.rs
export interface ToleranceResult {
  n: number;
  mean: number;
  std_dev: number;
  proportion: number;
  confidence: number;
  normal: {
    k_two_sided: number;
    lower: number;
    upper: number;
    k_one_sided: number;
    lower_one_sided: number;
    upper_one_sided: number;
  };
  nonparametric: {
    lower: number;
    upper: number;
    achieved: number;
    lower_one_sided: number;
    upper_one_sided: number;
    achieved_one_sided: number;
  };
  normality_p: number | null;
  data: number[];
}
// Kaynak: crates/engine/src/glm.rs
export interface GlmCoefficient {
  term: string;
  level: string;
  estimate: number;
  se: number;
  t: number;
  p_value: number;
}

export interface GlmAnovaRow {
  kind: "term" | "error" | "total";
  term: string;
  df: number;
  ss: number;
  ms: number;
  f: number | null;
  p_value: number | null;
}

export interface GlmResult {
  n: number;
  factors: { name: string; levels: string[] }[];
  covariates: string[];
  interactions: boolean;
  coefficients: GlmCoefficient[];
  anova: GlmAnovaRow[];
  s: number;
  r_squared: number;
  adj_r_squared: number;
  pred_r_squared: number | null;
  means: { factor: number; level: string; mean: number; se: number }[];
}

// Kaynak: crates/engine/src/multivari.rs
export interface MultiVariResult {
  n: number;
  factors: { name: string; levels: string[] }[];
  /** means[d]: ilk d + 1 faktörün düzey kombinasyonlarının ortalamaları. */
  means: { key: number[]; n: number; mean: number }[][];
  grand_mean: number;
  points: [number[], number][];
}

export interface ImportOptions {
  delimiter?: string | null;
  decimal?: "auto" | "dot" | "comma";
  header?: "auto" | "yes" | "no";
}

/** İçe aktarma sonucu ve motorun verdiği kararlar. */
export interface ImportedFile {
  worksheet: Worksheet;
  rows: number;
  header: boolean;
  delimiter?: string;
  decimal?: "auto" | "dot" | "comma";
  encoding?: string;
  file_name: string;
  sheet?: string;
}

// Veri işlemleri. Kaynak: crates/engine/src/manipulate.rs
export type Decimal = "dot" | "comma";
export type Comparison = "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "contains" | "missing" | "not_missing";
export interface Condition {
  column: string;
  comparison: Comparison;
  value: string;
}
export type RecodeFrom = { type: "value"; value: string } | { type: "range"; low: number; high: number };
export interface RecodeRule {
  from: RecodeFrom;
  to: string;
}
export type RowStatisticKind = "sum" | "mean" | "std_dev" | "min" | "max" | "median" | "range" | "count" | "missing";
export type Standardization = "z_score" | "center" | "scale" | "range01";

export type DataOp =
  | { op: "sort"; keys: { column: string; descending: boolean }[] }
  | { op: "rank"; column: string; name: string }
  | { op: "delete_rows"; rows: number[] }
  | { op: "delete_columns"; columns: string[] }
  | { op: "subset"; conditions: Condition[]; combine: "all" | "any"; keep: boolean }
  | { op: "stack"; columns: string[]; name: string; subscripts: string | null }
  | { op: "unstack"; data: string; by: string }
  | { op: "recode"; column: string; rules: RecodeRule[]; unmatched: "keep" | "missing"; name: string }
  | { op: "to_numeric"; column: string }
  | { op: "to_text"; column: string }
  | { op: "concatenate"; columns: string[]; separator: string; name: string }
  | { op: "sequence"; name: string; from: number; to: number; step: number; each: number; times: number }
  | { op: "text_pattern"; name: string; values: string[]; each: number; times: number }
  | {
      op: "gage_worksheet";
      parts: number;
      operators: string[];
      replicates: number;
      randomize: boolean;
      seed: number;
      names: { run: string; part: string; operator: string; response: string };
      text_response: boolean;
    }
  | { op: "row_statistic"; columns: string[]; statistic: RowStatisticKind; name: string }
  | { op: "standardize"; column: string; method: Standardization; name: string }
  | { op: "indicators"; column: string }
  | { op: "formula"; expression: string; name: string };

export interface Transform {
  op: DataOp;
  id_seed: string;
  decimal: Decimal;
}

export interface TransformResult {
  worksheet: Worksheet;
  lost: number;
  rows_affected: number;
  undefined: number;
}

// Say tablosu. Kaynak: crates/engine/src/categorical.rs
export interface TallyRow {
  label: string;
  value: number | null;
  count: number;
  percent: number;
  cumulative_count: number;
  cumulative_percent: number;
}
export interface TallyTable {
  column: string;
  rows: TallyRow[];
  n: number;
  n_missing: number;
}

// Kabul örneklemesi. Kaynak: crates/engine/src/acceptance.rs
export type AcceptancePlanSpec =
  | { mode: "create"; aql: number; ltpd: number; alpha: number; beta: number; lot_size: number | null }
  | { mode: "compare"; plans: { n: number; c: number }[]; aql: number | null; ltpd: number | null; lot_size: number | null };
export interface AcceptanceCurvePoint {
  p: number;
  pa: number;
  aoq: number | null;
  ati: number | null;
}
export interface AcceptancePlanResult {
  plan: { n: number; c: number };
  pa_aql: number | null;
  pa_ltpd: number | null;
  aoql: number | null;
  aoql_at: number | null;
  curve: AcceptanceCurvePoint[];
}
export interface AcceptanceResult {
  plans: AcceptancePlanResult[];
  aql: number | null;
  ltpd: number | null;
  alpha: number | null;
  beta: number | null;
  lot_size: number | null;
}

// Değişkenlere göre kabul örneklemesi. Kaynak: crates/engine/src/acceptance_var.rs
export type VarAcceptancePlanSpec =
  | { mode: "create"; aql: number; ltpd: number; alpha: number; beta: number; sigma_known: boolean; lot_size: number | null }
  | {
      mode: "compare";
      plans: { n: number; k: number }[];
      sigma_known: boolean;
      aql: number | null;
      ltpd: number | null;
      lot_size: number | null;
    };
export interface VarAcceptancePlanResult {
  plan: { n: number; k: number };
  n_exact: number | null;
  pa_aql: number | null;
  pa_ltpd: number | null;
  aoql: number | null;
  aoql_at: number | null;
  curve: AcceptanceCurvePoint[];
}
export interface VarAcceptanceResult {
  plans: VarAcceptancePlanResult[];
  sigma_known: boolean;
  aql: number | null;
  ltpd: number | null;
  alpha: number | null;
  beta: number | null;
  lot_size: number | null;
}
export interface VarJudgement {
  n: number;
  mean: number;
  sigma: number;
  sigma_known: boolean;
  k: number;
  lsl: number | null;
  usl: number | null;
  z_lsl: number | null;
  z_usl: number | null;
  accept: boolean;
}

// Neden-sonuç diyagramı. Kaynak: crates/engine/src/graphs.rs
export interface CauseEffect {
  effect: string;
  branches: { column: string; name: string; causes: string[] }[];
}
