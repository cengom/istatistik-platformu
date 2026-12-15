//! Çalışma grafiği (run chart) ve rastgele olmayan desen testleri.
//!
//! Medyan etrafındaki seriler: medyana eşit ya da büyük değerler "üstte"
//! sayılır (statsmodels `runstest_1samp` ile aynı kural). Seri sayısı R,
//! beklenen 1 + 2n₁n₂/n, varyans 2n₁n₂(2n₁n₂ − n)/(n²(n − 1)); süreklilik
//! düzeltmesi yok. Kümelenme tek yönlü alt kuyruk (az seri), karışım üst
//! kuyruktur (çok seri).
//!
//! Yukarı/aşağı seriler: ardışık farkların işaretleri; sıfır farklar atılır.
//! m nokta için beklenen (2m − 1)/3, varyans (16m − 29)/90 (Wallis ve Moore,
//! 1941). Eğilim alt kuyruk, salınım üst kuyruktur.

use serde::{Deserialize, Serialize};

use crate::descriptive::percentile_sorted;
use crate::distributions::normal;
use crate::error::{StatError, StatResult};
use crate::numeric::sum;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunsTest {
    pub observed: usize,
    pub expected: f64,
    /// En uzun serinin uzunluğu.
    pub longest: usize,
    pub z: f64,
    /// Az seri: kümelenme (medyan) ya da eğilim (yukarı/aşağı).
    pub p_few: f64,
    /// Çok seri: karışım (medyan) ya da salınım (yukarı/aşağı).
    pub p_many: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunChartResult {
    /// Çizilen değerler (alt grup varsa ortalamaları).
    pub values: Vec<f64>,
    pub subgroup_size: usize,
    pub median: f64,
    pub about_median: RunsTest,
    pub up_down: RunsTest,
}

fn count_runs<T: PartialEq>(v: &[T]) -> (usize, usize) {
    let mut runs = 1;
    let mut longest = 1;
    let mut cur = 1;
    for i in 1..v.len() {
        if v[i] == v[i - 1] {
            cur += 1;
        } else {
            runs += 1;
            cur = 1;
        }
        longest = longest.max(cur);
    }
    (runs, longest)
}

fn tails(observed: usize, expected: f64, variance: f64) -> StatResult<(f64, f64, f64)> {
    if variance <= 0.0 {
        return Err(StatError::NotEnoughData { needed: 3, got: 0 });
    }
    let z = (observed as f64 - expected) / variance.sqrt();
    Ok((z, normal::cdf(z), normal::cdf(-z)))
}

/// `data`: zaman sırasındaki gözlemler; `subgroup_size` > 1 ise ardışık alt
/// grupların ortalamaları çizilir ve test edilir (son eksik alt grup atılır).
pub fn run_chart(data: &[f64], subgroup_size: usize) -> StatResult<RunChartResult> {
    if subgroup_size == 0 {
        return Err(StatError::InvalidArgument {
            name: "subgroup_size".into(),
        });
    }
    let values: Vec<f64> = data
        .chunks_exact(subgroup_size)
        .map(|c| sum(c.iter().copied()) / subgroup_size as f64)
        .collect();
    let n = values.len();
    if n < 4 {
        return Err(StatError::NotEnoughData { needed: 4, got: n });
    }
    let mut sorted = values.clone();
    sorted.sort_by(f64::total_cmp);
    let median = percentile_sorted(&sorted, 0.5)?;

    let above: Vec<bool> = values.iter().map(|v| *v >= median).collect();
    let n1 = above.iter().filter(|a| **a).count() as f64;
    let n2 = n as f64 - n1;
    let (r, longest_m) = count_runs(&above);
    let nn = n as f64;
    let e = 1.0 + 2.0 * n1 * n2 / nn;
    let var = 2.0 * n1 * n2 * (2.0 * n1 * n2 - nn) / (nn * nn * (nn - 1.0));
    let (z, few, many) = tails(r, e, var)?;
    let about_median = RunsTest {
        observed: r,
        expected: e,
        longest: longest_m,
        z,
        p_few: few,
        p_many: many,
    };

    let signs: Vec<bool> = values
        .windows(2)
        .filter(|w| w[1] != w[0])
        .map(|w| w[1] > w[0])
        .collect();
    if signs.len() < 2 {
        return Err(StatError::NotEnoughData {
            needed: 3,
            got: signs.len() + 1,
        });
    }
    let m = (signs.len() + 1) as f64;
    let (u, longest_u) = count_runs(&signs);
    let eu = (2.0 * m - 1.0) / 3.0;
    let vu = (16.0 * m - 29.0) / 90.0;
    let (zu, few_u, many_u) = tails(u, eu, vu)?;
    Ok(RunChartResult {
        values,
        subgroup_size,
        median,
        about_median,
        up_down: RunsTest {
            observed: u,
            expected: eu,
            longest: longest_u,
            z: zu,
            p_few: few_u,
            p_many: many_u,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1e-300), "{a} != {b}");
    }

    const X: [f64; 25] = [
        10.2, 9.8, 10.5, 10.1, 9.6, 10.8, 10.4, 9.9, 10.0, 10.7, 10.9, 10.3, 9.7, 10.6, 10.2, 10.1,
        9.5, 10.4, 10.8, 10.6, 10.0, 9.9, 10.3, 10.5, 10.7,
    ];

    /// Medyan serileri: statsmodels 0.15 `runstest_1samp(x, cutoff="median",
    /// correction=False)` → z = −0,6057439699820872; tek yönlü p'ler
    /// SciPy `norm.cdf(z)` ve `norm.sf(z)`. Yukarı/aşağı seriler Wallis ve
    /// Moore (1941) beklenen/varyans formülleriyle NumPy'da elle sayıldı.
    #[test]
    fn matches_reference() {
        let r = run_chart(&X, 1).unwrap();
        close(r.median, 10.3, 1e-15);
        let m = &r.about_median;
        assert_eq!((m.observed, m.longest), (12, 3));
        close(m.expected, 13.48, 1e-14);
        close(m.z, -0.6057439699820872, 1e-12);
        close(m.p_few, 0.2723423905887222, 1e-9);
        close(m.p_many, 0.7276576094112778, 1e-9);
        let u = &r.up_down;
        assert_eq!((u.observed, u.longest), (12, 3));
        close(u.expected, 16.333333333333332, 1e-14);
        close(u.z, -2.134304585735135, 1e-12);
        close(u.p_few, 0.01640892807184315, 1e-9);
        close(u.p_many, 0.9835910719281569, 1e-9);
    }

    #[test]
    fn subgroup_means_and_errors() {
        let r = run_chart(&X, 5).unwrap();
        assert_eq!(r.values.len(), 5);
        close(r.values[0], (10.2 + 9.8 + 10.5 + 10.1 + 9.6) / 5.0, 1e-14);
        assert!(run_chart(&X[..3], 1).is_err());
        assert!(run_chart(&X, 0).is_err());
    }
}
