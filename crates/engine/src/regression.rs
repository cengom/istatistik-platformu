//! Doğrusal en küçük kareler regresyonu.
//!
//! Çözüm Householder QR ayrıştırmasıyla yapılır; `XᵀX` normal denklemleri hiç
//! kurulmaz, çünkü bu yol koşul sayısının karesini alır ve Longley gibi kötü
//! koşullu verilerde basamak kaybettirir. Sabitli modelde tahminciler
//! merkezlenir; ardından Björck'ün genişletilmiş sistem yöntemiyle, iki kat
//! duyarlıklı kalıntılar kullanılarak yinelemeli iyileştirme yapılır.

// Doğrusal cebirde indisli döngüler formüllerle birebir okunur.
#![allow(clippy::needless_range_loop)]

use serde::{Deserialize, Serialize};

use crate::descriptive;
use crate::distributions::{fisher_f, students_t};
use crate::error::{StatError, StatResult};
use crate::numeric::{NeumaierSum, sum};

/// Bir regresyon modelinin girdi tanımı.
#[derive(Debug, Clone)]
pub struct LinearModel<'a> {
    /// Yanıt (Y).
    pub y: &'a [f64],
    /// Tahminci sütunları (X'ler); her biri `y` ile aynı uzunlukta.
    pub predictors: Vec<&'a [f64]>,
    /// Sabit terim modele eklensin mi?
    pub intercept: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coefficient {
    /// Sabit terim için `None`, aksi halde tahminci sırası (0 tabanlı).
    pub predictor: Option<usize>,
    pub estimate: f64,
    pub std_error: f64,
    pub t_value: f64,
    /// İki yönlü p değeri, Student t (artık serbestlik derecesi).
    #[serde(default)]
    pub p_value: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnovaRow {
    pub df: f64,
    pub ss: f64,
    pub ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegressionResult {
    pub n: usize,
    pub coefficients: Vec<Coefficient>,
    /// Hata teriminin standart sapması `s = √MSE`.
    pub residual_std_dev: f64,
    /// Sabitli modelde merkezlenmiş, sabitsiz modelde merkezlenmemiş R².
    pub r_squared: f64,
    pub adj_r_squared: f64,
    pub regression: AnovaRow,
    pub residual: AnovaRow,
    pub f_value: f64,
    /// Genel F testinin p değeri (artık serbestlik derecesi 0 ise `None`).
    #[serde(default)]
    pub f_p_value: Option<f64>,
    pub fitted: Vec<f64>,
    pub residuals: Vec<f64>,
}

/// QR ayrıştırması: Householder yansımaları ve üst üçgen R.
struct Qr {
    n: usize,
    p: usize,
    /// Yansıma vektörleri (k. vektör k..n satırlarını kapsar).
    reflectors: Vec<Vec<f64>>,
    /// R matrisi, sütun düzeninde (`r[j][i]`, i ≤ j).
    r: Vec<Vec<f64>>,
}

impl Qr {
    /// `columns`: X'in sütunları.
    fn new(columns: &[Vec<f64>]) -> StatResult<Self> {
        let p = columns.len();
        let n = columns.first().map_or(0, |c| c.len());
        let mut a: Vec<Vec<f64>> = columns.to_vec();
        let norms: Vec<f64> = a.iter().map(|c| norm(c)).collect();
        let mut reflectors = Vec::with_capacity(p);
        for k in 0..p {
            let x = &a[k][k..];
            let xnorm = norm(x);
            // Sayısal rank kontrolü: kalan sütun normu, sütunun özgün normuna
            // göre ihmal edilebilir düzeydeyse sütun öncekilerin doğrusal
            // birleşimidir.
            if xnorm <= 1e-11 * norms[k] || xnorm == 0.0 {
                return Err(StatError::RankDeficient {
                    rank: k,
                    columns: p,
                });
            }
            let alpha = if x[0] >= 0.0 { -xnorm } else { xnorm };
            let mut v = x.to_vec();
            v[0] -= alpha;
            let vnorm2 = sum(v.iter().map(|t| t * t));
            for j in k..p {
                let col = &mut a[j][k..];
                let dot = sum(v.iter().zip(col.iter()).map(|(vi, ci)| vi * ci));
                let f = 2.0 * dot / vnorm2;
                for (ci, vi) in col.iter_mut().zip(v.iter()) {
                    *ci -= f * vi;
                }
            }
            reflectors.push(v);
        }
        let r = (0..p).map(|j| a[j][..=j].to_vec()).collect();
        Ok(Self {
            n,
            p,
            reflectors,
            r,
        })
    }

    /// `Qᵀ b`
    fn qt_mul(&self, b: &[f64]) -> Vec<f64> {
        let mut out = b.to_vec();
        for (k, v) in self.reflectors.iter().enumerate() {
            let seg = &mut out[k..];
            let vnorm2 = sum(v.iter().map(|t| t * t));
            let dot = sum(v.iter().zip(seg.iter()).map(|(vi, si)| vi * si));
            let f = 2.0 * dot / vnorm2;
            for (si, vi) in seg.iter_mut().zip(v.iter()) {
                *si -= f * vi;
            }
        }
        out
    }

    /// `Q b` (yansımalar ters sırada uygulanır).
    fn q_mul(&self, b: &[f64]) -> Vec<f64> {
        let mut out = b.to_vec();
        for (k, v) in self.reflectors.iter().enumerate().rev() {
            let seg = &mut out[k..];
            let vnorm2 = sum(v.iter().map(|t| t * t));
            let dot = sum(v.iter().zip(seg.iter()).map(|(vi, si)| vi * si));
            let f = 2.0 * dot / vnorm2;
            for (si, vi) in seg.iter_mut().zip(v.iter()) {
                *si -= f * vi;
            }
        }
        out
    }

    /// `Rᵀ h = g` alt üçgen sistemi.
    fn forward_substitute_rt(&self, g: &[f64]) -> Vec<f64> {
        let p = self.p;
        let mut h = vec![0.0; p];
        for i in 0..p {
            let mut s = NeumaierSum::new();
            s.add(g[i]);
            for j in 0..i {
                // Rᵀ[i][j] = R[j][i] = self.r[i][j]
                s.add(-self.r[i][j] * h[j]);
            }
            h[i] = s.value() / self.r[i][i];
        }
        h
    }

    /// En küçük kareler çözümü `min ‖Xb - y‖`.
    fn solve(&self, y: &[f64]) -> Vec<f64> {
        debug_assert_eq!(y.len(), self.n);
        let qty = self.qt_mul(y);
        self.back_substitute(&qty[..self.p])
    }

    /// `R b = c` üst üçgen sistemi.
    fn back_substitute(&self, c: &[f64]) -> Vec<f64> {
        let p = self.p;
        let mut b = vec![0.0; p];
        for i in (0..p).rev() {
            let mut s = NeumaierSum::new();
            s.add(c[i]);
            for j in i + 1..p {
                s.add(-self.r[j][i] * b[j]);
            }
            b[i] = s.value() / self.r[i][i];
        }
        b
    }

    /// `R⁻¹` (`rinv[i][k]`), sütun sütun `R z = e_k` çözülerek.
    fn r_inverse(&self) -> Vec<Vec<f64>> {
        let p = self.p;
        let mut rinv = vec![vec![0.0; p]; p];
        for k in 0..p {
            let mut e = vec![0.0; p];
            e[k] = 1.0;
            let z = self.back_substitute(&e);
            for i in 0..p {
                rinv[i][k] = z[i];
            }
        }
        rinv
    }

    /// `(XᵀX)⁻¹` matrisinin köşegeni = `R⁻¹` satır normlarının karesi.
    fn xtx_inv_diag(&self) -> Vec<f64> {
        self.r_inverse()
            .iter()
            .map(|row| sum(row.iter().map(|t| t * t)))
            .collect()
    }
}

fn norm(x: &[f64]) -> f64 {
    // Taşmayı önlemek için ölçekli norm.
    let scale = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if scale == 0.0 {
        return 0.0;
    }
    scale * sum(x.iter().map(|v| (v / scale).powi(2))).sqrt()
}

/// QR çözümü ve Björck'ün genişletilmiş sistem üzerinden yinelemeli
/// iyileştirmesi.
///
/// En küçük kareler problemi `[I X; Xᵀ 0][r; b] = [y; 0]` sistemine eşdeğerdir.
/// Bu sistemin kalıntıları ([`dot2`] ile) iki kat duyarlıkla ve **özgün**
/// (merkezlenmemiş) veriyle hesaplanır; düzeltme ise merkezlenmiş matrisin
/// QR'ı ile çözülür. Böylece merkezlemenin kendi yuvarlama hatası da
/// düzeltilir. Kalıntısı büyük ve kötü koşullu problemlerde (NIST Wampler4-5)
/// `r` ve `b` birlikte iyileştirilmelidir.
///
/// `x`: özgün sütunlar (sabitli modelde ilki birler sütunu); `means`: merkezleme
/// için kullanılan tahminci ortalamaları (sabitsiz modelde boş).
fn refine(qr: &Qr, x: &[Vec<f64>], means: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = y.len();
    let p = x.len();
    let centered = !means.is_empty();

    // Merkezlenmiş parametrelerden özgün parametrelere: b0 = b0' - Σ bj·x̄j
    let to_original = |bw: &[f64]| -> Vec<f64> {
        let mut out = bw.to_vec();
        if centered {
            let terms: Vec<(f64, f64)> = std::iter::once((bw[0], 1.0))
                .chain(bw[1..].iter().zip(means).map(|(bj, m)| (*bj, -m)))
                .collect();
            out[0] = dot2(&terms);
        }
        out
    };
    // Xᵀv'den Wᵀv'ye: W = X T⁻¹, Wᵀv = T⁻ᵀ Xᵀv
    let to_work_gradient = |g: &[f64]| -> Vec<f64> {
        let mut out = g.to_vec();
        if centered {
            for (j, m) in means.iter().enumerate() {
                out[j + 1] = g[j + 1] - m * g[0];
            }
        }
        out
    };

    let mut b = to_original(&qr.solve(y));
    let mut r: Vec<f64> = (0..n)
        .map(|i| {
            let mut terms = Vec::with_capacity(p + 1);
            terms.push((y[i], 1.0));
            terms.extend(x.iter().zip(&b).map(|(col, bj)| (col[i], -bj)));
            dot2(&terms)
        })
        .collect();
    for _ in 0..4 {
        // f = y - r - X b
        let f: Vec<f64> = (0..n)
            .map(|i| {
                let mut terms = Vec::with_capacity(p + 2);
                terms.push((y[i], 1.0));
                terms.push((r[i], -1.0));
                terms.extend(x.iter().zip(&b).map(|(col, bj)| (col[i], -bj)));
                dot2(&terms)
            })
            .collect();
        // g = -Xᵀ r
        let g: Vec<f64> = x
            .iter()
            .map(|col| {
                let terms: Vec<(f64, f64)> = col.iter().zip(&r).map(|(c, ri)| (*c, -ri)).collect();
                dot2(&terms)
            })
            .collect();
        let h = qr.forward_substitute_rt(&to_work_gradient(&g));
        let d = qr.qt_mul(&f);
        let rhs: Vec<f64> = d[..p].iter().zip(&h).map(|(di, hi)| di - hi).collect();
        let db = to_original(&qr.back_substitute(&rhs));
        let mut hd = h.clone();
        hd.extend_from_slice(&d[p..]);
        let dr = qr.q_mul(&hd);
        for (bi, d) in b.iter_mut().zip(&db) {
            *bi += d;
        }
        for (ri, d) in r.iter_mut().zip(&dr) {
            *ri += d;
        }
    }
    (b, r)
}

/// Çarpımlar toplamı `Σ aᵢbᵢ`, iki kat duyarlıkla (Ogita, Rump ve Oishi,
/// 2005, "Dot2"). Hata içermeyen dönüşümler (TwoSum, FMA ile TwoProduct)
/// kullanır.
fn dot2(terms: &[(f64, f64)]) -> f64 {
    let mut s = 0.0f64;
    let mut c = 0.0f64;
    for &(a, b) in terms {
        let p = a * b;
        let pe = a.mul_add(b, -p); // çarpımın tam yuvarlama hatası
        let t = s + p;
        let z = t - s;
        let se = (s - (t - z)) + (p - z); // toplamanın tam yuvarlama hatası
        s = t;
        c += pe + se;
    }
    s + c
}

/// Doğrusal regresyon modelini uydurur.
pub fn fit(model: &LinearModel<'_>) -> StatResult<RegressionResult> {
    let n = model.y.len();
    for x in &model.predictors {
        if x.len() != n {
            return Err(StatError::LengthMismatch {
                expected: n,
                got: x.len(),
            });
        }
    }
    if model
        .y
        .iter()
        .chain(model.predictors.iter().flat_map(|x| x.iter()))
        .any(|v| !v.is_finite())
    {
        return Err(StatError::InvalidArgument {
            name: "non-finite value".into(),
        });
    }

    let p = model.predictors.len() + usize::from(model.intercept);
    if p == 0 {
        return Err(StatError::InvalidArgument {
            name: "empty model".into(),
        });
    }
    if n <= p {
        return Err(StatError::NotEnoughData {
            needed: p + 1,
            got: n,
        });
    }

    // Sabitli modelde tahminciler ortalamalarına göre merkezlenir. Bu, polinom
    // gibi birbirine yakın sütunlarda koşul sayısını büyük ölçüde düşürür
    // (Wampler4-5'te 2-3 basamak kazandırır). Merkezlenmiş modelin eğimleri
    // özgün modelinkilerle aynıdır; sabit terim sonradan geri hesaplanır.
    let means: Vec<f64> = if model.intercept {
        model
            .predictors
            .iter()
            .map(|x| descriptive::mean(x))
            .collect::<StatResult<_>>()?
    } else {
        vec![0.0; model.predictors.len()]
    };
    let mut work: Vec<Vec<f64>> = Vec::with_capacity(p);
    if model.intercept {
        work.push(vec![1.0; n]);
    }
    work.extend(
        model
            .predictors
            .iter()
            .zip(&means)
            .map(|(x, m)| x.iter().map(|v| v - m).collect()),
    );

    let qr = Qr::new(&work)?;
    let mut original: Vec<Vec<f64>> = Vec::with_capacity(p);
    if model.intercept {
        original.push(vec![1.0; n]);
    }
    original.extend(model.predictors.iter().map(|x| x.to_vec()));
    let slope_means: &[f64] = if model.intercept { &means } else { &[] };
    let (b, resid) = refine(&qr, &original, slope_means, model.y);

    let fitted: Vec<f64> = model.y.iter().zip(&resid).map(|(y, r)| y - r).collect();
    let sse = sum(resid.iter().map(|r| r * r));
    let sst = if model.intercept {
        let m = descriptive::mean(model.y)?;
        let mut s1 = NeumaierSum::new();
        let mut s2 = NeumaierSum::new();
        for &v in model.y {
            s1.add(v - m);
            s2.add((v - m) * (v - m));
        }
        s2.value() - s1.value() * s1.value() / n as f64
    } else {
        sum(model.y.iter().map(|v| v * v))
    };
    let ssr = sst - sse;

    let df_reg = if model.intercept { p - 1 } else { p } as f64;
    let df_res = (n - p) as f64;
    let mse = sse / df_res;
    let s = mse.sqrt();
    let r_squared = ssr / sst;
    let df_total = if model.intercept {
        n as f64 - 1.0
    } else {
        n as f64
    };
    let adj_r_squared = 1.0 - (sse / df_res) / (sst / df_total);
    let msr = if df_reg > 0.0 { ssr / df_reg } else { f64::NAN };

    let diag = if model.intercept {
        // Merkezlenmiş modelde sabit terim (ȳ) ile eğimler ilişkisizdir:
        // Var(b0) = σ²·(1/n + x̄ᵀ (XcᵀXc)⁻¹ x̄). Eğim bloğunun tam tersini
        // R⁻¹'den kurarız.
        let rinv = qr.r_inverse();
        let k = p - 1;
        // (XcᵀXc)⁻¹ = R₂₂⁻¹ R₂₂⁻ᵀ, R₂₂ eğimlere karşılık gelen blok. Sabit sütun
        // merkezlenmiş sütunlara dik olduğu için R'nin ilk satırı (köşegen hariç)
        // sayısal olarak sıfırdır ve bloklar ayrışır.
        let mut quad = NeumaierSum::new();
        for i in 0..k {
            // (R₂₂⁻ᵀ x̄)_i = Σ_j rinv[j][i] x̄_j  (j, i eğim indisleri)
            let mut t = NeumaierSum::new();
            for j in 0..k {
                t.add(rinv[1 + j][1 + i] * means[j]);
            }
            let v = t.value();
            quad.add(v * v);
        }
        let mut d = qr.xtx_inv_diag();
        d[0] = 1.0 / n as f64 + quad.value();
        d
    } else {
        qr.xtx_inv_diag()
    };
    let coefficients = b
        .iter()
        .zip(&diag)
        .enumerate()
        .map(|(j, (&est, &d))| {
            let se = s * d.sqrt();
            let t = est / se;
            Coefficient {
                predictor: if model.intercept {
                    j.checked_sub(1)
                } else {
                    Some(j)
                },
                estimate: est,
                std_error: se,
                t_value: t,
                p_value: two_sided_t_p(t, df_res),
            }
        })
        .collect();

    Ok(RegressionResult {
        n,
        coefficients,
        residual_std_dev: s,
        r_squared,
        adj_r_squared,
        regression: AnovaRow {
            df: df_reg,
            ss: ssr,
            ms: msr,
        },
        residual: AnovaRow {
            df: df_res,
            ss: sse,
            ms: mse,
        },
        f_value: msr / mse,
        f_p_value: if df_res > 0.0 && df_reg > 0.0 && (msr / mse).is_finite() {
            fisher_f::sf(msr / mse, df_reg, df_res).ok()
        } else {
            None
        },
        fitted,
        residuals: resid,
    })
}

fn two_sided_t_p(t: f64, df: f64) -> Option<f64> {
    if df > 0.0 && t.is_finite() {
        students_t::sf(t.abs(), df).ok().map(|q| (2.0 * q).min(1.0))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p_values_match_statsmodels() {
        // Referans: statsmodels 0.14 OLS (pvalues, f_pvalue).
        let x = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let x2 = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0];
        let y = [2.1, 3.9, 6.2, 7.8, 10.1, 12.2, 13.8, 16.1];
        let r = fit(&LinearModel {
            y: &y,
            predictors: vec![&x, &x2],
            intercept: true,
        })
        .unwrap();
        let want = [
            0.42136288360400215,
            3.5220096736458836e-10,
            0.0039192073462993,
        ];
        for (c, w) in r.coefficients.iter().zip(want) {
            let p = c.p_value.unwrap();
            assert!(((p - w) / w).abs() < 1e-7, "{p} != {w}");
        }
        let fp = r.f_p_value.unwrap();
        assert!(((fp - 4.976027892885323e-10) / 4.976027892885323e-10).abs() < 1e-7);
    }

    #[test]
    fn exact_line() {
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [3.0, 5.0, 7.0, 9.0, 11.0];
        let res = fit(&LinearModel {
            y: &y,
            predictors: vec![&x],
            intercept: true,
        });
        // Kalıntılar sıfır olduğu için s = 0; F tanımsız ama katsayılar kesin.
        let res = res.unwrap();
        assert!((res.coefficients[0].estimate - 1.0).abs() < 1e-14);
        assert!((res.coefficients[1].estimate - 2.0).abs() < 1e-14);
        assert!(res.residual.ss < 1e-25);
    }

    #[test]
    fn collinear_is_rank_deficient() {
        let x1 = [1.0, 2.0, 3.0, 4.0, 5.0];
        let x2 = [2.0, 4.0, 6.0, 8.0, 10.0];
        let y = [1.0, 3.0, 2.0, 5.0, 4.0];
        let res = fit(&LinearModel {
            y: &y,
            predictors: vec![&x1, &x2],
            intercept: true,
        });
        assert!(matches!(res, Err(StatError::RankDeficient { .. })));
    }

    #[test]
    fn too_few_observations() {
        let x = [1.0, 2.0];
        let y = [1.0, 2.0];
        let res = fit(&LinearModel {
            y: &y,
            predictors: vec![&x],
            intercept: true,
        });
        assert!(matches!(res, Err(StatError::NotEnoughData { .. })));
    }
}
