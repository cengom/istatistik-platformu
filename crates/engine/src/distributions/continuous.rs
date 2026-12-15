//! Ki-kare, Student t ve F dağılımları.
//!
//! Birikimli dağılımlar düzenlenmiş eksik gamma ve beta fonksiyonlarına
//! dayanır ([`super::special`]). Sol ve sağ kuyruk ayrı fonksiyonlarla verilir
//! (`cdf`, `sf`); küçük p değerlerinde `1 − cdf` yerine her zaman `sf`
//! kullanılmalıdır. Ters fonksiyonlar güvenceli Newton yöntemiyle bulunur ve
//! hesap, hedef olasılığın küçük olduğu kuyrukta yapılır.

use super::normal;
use super::special::{beta_inc, beta_inc_complement, gamma_p, gamma_q, invert, ln_gamma};
use crate::error::{StatError, StatResult};

fn check_df(df: f64) -> StatResult<()> {
    if df > 0.0 && df.is_finite() {
        Ok(())
    } else {
        Err(StatError::InvalidArgument {
            name: "degrees of freedom".into(),
        })
    }
}

fn check_p(p: f64) -> StatResult<()> {
    if (0.0..=1.0).contains(&p) {
        Ok(())
    } else {
        Err(StatError::InvalidArgument { name: "p".into() })
    }
}

// ---------------------------------------------------------------- ki-kare

pub mod chi_squared {
    use super::*;

    pub fn pdf(x: f64, k: f64) -> f64 {
        if x <= 0.0 {
            return if x == 0.0 && k == 2.0 { 0.5 } else { 0.0 };
        }
        let h = k / 2.0;
        ((h - 1.0) * x.ln() - x / 2.0 - h * std::f64::consts::LN_2 - ln_gamma(h)).exp()
    }

    pub fn cdf(x: f64, k: f64) -> StatResult<f64> {
        check_df(k)?;
        Ok(gamma_p(k / 2.0, x.max(0.0) / 2.0))
    }

    pub fn sf(x: f64, k: f64) -> StatResult<f64> {
        check_df(k)?;
        Ok(gamma_q(k / 2.0, x.max(0.0) / 2.0))
    }

    /// Sol kuyruk olasılığı `p` olan değer.
    pub fn quantile(p: f64, k: f64) -> StatResult<f64> {
        check_df(k)?;
        check_p(p)?;
        if p == 0.0 {
            return Ok(0.0);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        // Wilson-Hilferty başlangıcı
        let z = normal::quantile(p)?;
        let a = 2.0 / (9.0 * k);
        let x0 = (k * (1.0 - a + z * a.sqrt()).powi(3)).max(1e-8);
        Ok(if p <= 0.5 {
            invert(
                |x| (gamma_p(k / 2.0, x / 2.0), pdf(x, k)),
                p,
                0.0,
                f64::INFINITY,
                x0,
            )
        } else {
            // Sağ kuyrukta: −sf(x) artan fonksiyondur.
            invert(
                |x| (-gamma_q(k / 2.0, x / 2.0), pdf(x, k)),
                -(1.0 - p),
                0.0,
                f64::INFINITY,
                x0,
            )
        })
    }

    /// Sağ kuyruk olasılığı `q` olan değer (küçük q için `quantile(1 − q)`'dan
    /// daha doğru).
    pub fn quantile_upper(q: f64, k: f64) -> StatResult<f64> {
        check_df(k)?;
        check_p(q)?;
        if q == 1.0 {
            return Ok(0.0);
        }
        if q == 0.0 {
            return Ok(f64::INFINITY);
        }
        let x0 = quantile(1.0 - q, k)?;
        Ok(invert(
            |x| (-gamma_q(k / 2.0, x / 2.0), pdf(x, k)),
            -q,
            0.0,
            f64::INFINITY,
            x0,
        ))
    }
}

// ---------------------------------------------------------------- Student t

pub mod students_t {
    use super::*;

    pub fn pdf(t: f64, df: f64) -> f64 {
        let h = (df + 1.0) / 2.0;
        (ln_gamma(h)
            - ln_gamma(df / 2.0)
            - 0.5 * (df * std::f64::consts::PI).ln()
            - h * (t * t / df).ln_1p())
        .exp()
    }

    /// İki kuyruk olasılığının yarısı, |t| için: P(T > |t|).
    fn upper_tail_abs(t: f64, df: f64) -> f64 {
        let t2 = t * t;
        // x = df / (df + t²), 1 − x = t² / (df + t²)
        let x = df / (df + t2);
        let omx = t2 / (df + t2);
        0.5 * if x < 0.5 {
            beta_inc(df / 2.0, 0.5, x)
        } else {
            beta_inc_complement(0.5, df / 2.0, omx, x)
        }
    }

    pub fn cdf(t: f64, df: f64) -> StatResult<f64> {
        check_df(df)?;
        if t.is_nan() {
            return Ok(f64::NAN);
        }
        let u = upper_tail_abs(t, df);
        Ok(if t < 0.0 { u } else { 1.0 - u })
    }

    pub fn sf(t: f64, df: f64) -> StatResult<f64> {
        cdf(-t, df)
    }

    pub fn quantile(p: f64, df: f64) -> StatResult<f64> {
        check_df(df)?;
        check_p(p)?;
        if p == 0.5 {
            return Ok(0.0);
        }
        if p == 0.0 {
            return Ok(f64::NEG_INFINITY);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        // Simetri: küçük kuyrukta çöz.
        let q = p.min(1.0 - p);
        let z = normal::quantile(q)?;
        let x0 = z * (1.0 + (z * z + 1.0) / (4.0 * df));
        let lower = invert(
            |t| (upper_tail_abs(t, df), pdf(t, df)),
            q,
            f64::NEG_INFINITY,
            0.0,
            x0.min(-1e-12),
        );
        Ok(if p < 0.5 { lower } else { -lower })
    }
}

// ---------------------------------------------------------------- F

pub mod fisher_f {
    use super::*;

    pub fn pdf(x: f64, d1: f64, d2: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        let lb = ln_gamma(d1 / 2.0) + ln_gamma(d2 / 2.0) - ln_gamma((d1 + d2) / 2.0);
        (0.5 * (d1 * (d1 * x).ln() + d2 * d2.ln() - (d1 + d2) * (d1 * x + d2).ln()) - x.ln() - lb)
            .exp()
    }

    fn parts(x: f64, d1: f64, d2: f64) -> (f64, f64) {
        // u = d1 x / (d1 x + d2), 1 − u = d2 / (d1 x + d2)
        let den = d1 * x + d2;
        (d1 * x / den, d2 / den)
    }

    pub fn cdf(x: f64, d1: f64, d2: f64) -> StatResult<f64> {
        check_df(d1)?;
        check_df(d2)?;
        if x <= 0.0 {
            return Ok(0.0);
        }
        let (u, omu) = parts(x, d1, d2);
        Ok(if u < 0.5 {
            beta_inc(d1 / 2.0, d2 / 2.0, u)
        } else {
            1.0 - beta_inc(d2 / 2.0, d1 / 2.0, omu)
        })
    }

    pub fn sf(x: f64, d1: f64, d2: f64) -> StatResult<f64> {
        check_df(d1)?;
        check_df(d2)?;
        if x <= 0.0 {
            return Ok(1.0);
        }
        let (u, omu) = parts(x, d1, d2);
        Ok(beta_inc_complement(d1 / 2.0, d2 / 2.0, u, omu))
    }

    pub fn quantile(p: f64, d1: f64, d2: f64) -> StatResult<f64> {
        check_df(d1)?;
        check_df(d2)?;
        check_p(p)?;
        if p == 0.0 {
            return Ok(0.0);
        }
        if p == 1.0 {
            return Ok(f64::INFINITY);
        }
        let x0 = 1.0;
        Ok(if p <= 0.5 {
            invert(
                |x| (cdf(x, d1, d2).unwrap(), pdf(x, d1, d2)),
                p,
                0.0,
                f64::INFINITY,
                x0,
            )
        } else {
            invert(
                |x| (-sf(x, d1, d2).unwrap(), pdf(x, d1, d2)),
                -(1.0 - p),
                0.0,
                f64::INFINITY,
                x0,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::numeric::lre;

    // Referans değerler: SciPy 1.18 (scipy.stats.chi2, t, f).
    const CHI2_CDF: &[(f64, f64, f64, f64)] = &[
        (1.0, 0.5, 0.5204998778130466, 0.47950012218695337),
        (2.0, 3.0, 0.7768698398515702, 0.22313016014842982),
        (5.0, 11.07, 0.9499903813775946, 0.050009618622405425),
        (10.0, 2.0, 0.003659846827343713, 0.9963401531726563),
        (30.0, 60.0, 0.9990793176038514, 0.0009206823961486636),
        (100.0, 80.0, 0.07033506665939494, 0.9296649333406051),
    ];
    const CHI2_PPF: &[(f64, f64, f64)] = &[
        (1.0, 0.05, 0.003932140000019522),
        (4.0, 0.025, 0.4844185570879299),
        (4.0, 0.975, 11.143286781877796),
        (10.0, 0.5, 9.34181776559197),
        (29.0, 0.995, 52.335617785933614),
        (99.0, 0.001, 61.136506210447784),
    ];
    const T_CDF: &[(f64, f64, f64, f64)] = &[
        (1.0, 1.0, 0.75, 0.25),
        (2.0, -2.5, 0.06480586011075541, 0.9351941398892446),
        (5.0, 2.015, 0.9499969138365968, 0.05000308616340318),
        (10.0, -4.0, 0.0012591663123683473, 0.9987408336876317),
        (30.0, 0.3, 0.6168769473578236, 0.3831230526421764),
        (200.0, -1.97, 0.02510930225906241, 0.9748906977409376),
        (3.0, 15.0, 0.9996784403365332, 0.0003215596634668325),
    ];
    const T_PPF: &[(f64, f64, f64)] = &[
        (1.0, 0.975, 12.706204736174694),
        (2.0, 0.025, -4.302652729749464),
        (5.0, 0.95, 2.0150483733330233),
        (10.0, 0.995, 3.16927267261695),
        (29.0, 0.975, 2.045229642132703),
        (120.0, 0.9, 1.288646233656378),
        (4.0, 1e-6, -41.577854150450975),
    ];
    const F_CDF: &[(f64, f64, f64, f64, f64)] = &[
        (1.0, 1.0, 1.0, 0.5, 0.5),
        (3.0, 10.0, 2.5, 0.8809604373417219, 0.11903956265827809),
        (5.0, 20.0, 0.5, 0.22739561420949508, 0.7726043857905049),
        (10.0, 10.0, 3.0, 0.9510726928710938, 0.04892730712890625),
        (2.0, 50.0, 8.0, 0.9990324983377336, 0.0009675016622664192),
    ];
    const F_PPF: &[(f64, f64, f64, f64)] = &[
        (1.0, 10.0, 0.95, 4.964602743730711),
        (3.0, 20.0, 0.99, 4.938193382310538),
        (10.0, 10.0, 0.025, 0.26904923289491983),
        (4.0, 60.0, 0.5, 0.8487321289583952),
    ];

    const MIN: f64 = 12.0;

    #[test]
    fn chi_squared_matches_scipy() {
        for &(k, x, c, s) in CHI2_CDF {
            assert!(
                lre(chi_squared::cdf(x, k).unwrap(), c) >= MIN,
                "cdf k={k} x={x}"
            );
            assert!(
                lre(chi_squared::sf(x, k).unwrap(), s) >= MIN,
                "sf k={k} x={x}"
            );
        }
        for &(k, p, q) in CHI2_PPF {
            let got = chi_squared::quantile(p, k).unwrap();
            assert!(lre(got, q) >= MIN, "ppf k={k} p={p} got={got}");
        }
        let up = chi_squared::quantile_upper(0.025, 4.0).unwrap();
        assert!(lre(up, 11.143286781877796) >= MIN);
    }

    #[test]
    fn students_t_matches_scipy() {
        for &(df, x, c, s) in T_CDF {
            assert!(
                lre(students_t::cdf(x, df).unwrap(), c) >= MIN,
                "cdf df={df} x={x}"
            );
            assert!(
                lre(students_t::sf(x, df).unwrap(), s) >= MIN,
                "sf df={df} x={x}"
            );
        }
        for &(df, p, q) in T_PPF {
            let got = students_t::quantile(p, df).unwrap();
            assert!(lre(got, q) >= MIN, "ppf df={df} p={p} got={got}");
        }
    }

    #[test]
    fn fisher_f_matches_scipy() {
        for &(a, b, x, c, s) in F_CDF {
            assert!(
                lre(fisher_f::cdf(x, a, b).unwrap(), c) >= MIN,
                "cdf {a},{b} x={x}"
            );
            assert!(
                lre(fisher_f::sf(x, a, b).unwrap(), s) >= MIN,
                "sf {a},{b} x={x}"
            );
        }
        for &(a, b, p, q) in F_PPF {
            let got = fisher_f::quantile(p, a, b).unwrap();
            assert!(lre(got, q) >= MIN, "ppf {a},{b} p={p} got={got}");
        }
    }

    #[test]
    fn special_functions_match_scipy() {
        use super::super::special::*;
        for &(a, x, p, q) in &[
            (0.5, 0.1, 0.34527915398142317, 0.6547208460185768),
            (3.0, 2.5, 0.45618688411667035, 0.5438131158833297),
            (10.0, 25.0, 0.9997785233617512, 0.0002214766382487835),
            (50.0, 40.0, 0.07033506665939494, 0.9296649333406051),
            (2.5, 30.0, 0.9999999999878454, 1.2154569777183007e-11),
        ] {
            assert!(lre(gamma_p(a, x), p) >= 13.0, "P({a},{x})");
            assert!(lre(gamma_q(a, x), q) >= 12.0, "Q({a},{x})");
        }
        for &(a, b, x, i) in &[
            (2.0, 3.0, 0.4, 0.5248),
            (0.5, 0.5, 0.2, 0.2951672353008665),
            (10.0, 20.0, 0.5, 0.9692858271300793),
            (50.0, 5.0, 0.95, 0.8679513437737131),
            (1.5, 30.0, 0.01, 0.1054029538391898),
        ] {
            assert!(lre(beta_inc(a, b, x), i) >= 13.0, "I({a},{b},{x})");
        }
    }

    #[test]
    fn t_large_df_approaches_normal() {
        let t = students_t::quantile(0.975, 1e7).unwrap();
        assert!((t - 1.959963984540054).abs() < 1e-6);
    }
}
