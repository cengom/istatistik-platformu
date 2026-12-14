//! NIST StRD doğrusal regresyon doğrulaması.

mod common;

use stat_engine::numeric::lre;
use stat_engine::regression::{self, LinearModel};

enum Design {
    /// y ~ x + x² + ... + x^d
    Polynomial(u32),
    /// y ~ x1 + x2 + ... (dosyadaki tüm x sütunları)
    Columns,
}

struct Case {
    name: &'static str,
    level: &'static str,
    design: Design,
    intercept: bool,
    /// Katsayı, std hata, s, R² için beklenen en az LRE.
    min_lre: f64,
}

const CASES: &[Case] = &[
    Case {
        name: "Norris",
        level: "düşük",
        design: Design::Polynomial(1),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Pontius",
        level: "düşük",
        design: Design::Polynomial(2),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "NoInt1",
        level: "orta",
        design: Design::Polynomial(1),
        intercept: false,
        min_lre: 12.0,
    },
    Case {
        name: "NoInt2",
        level: "orta",
        design: Design::Polynomial(1),
        intercept: false,
        min_lre: 12.0,
    },
    Case {
        name: "Longley",
        level: "yüksek",
        design: Design::Columns,
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Wampler1",
        level: "yüksek",
        design: Design::Polynomial(5),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Wampler2",
        level: "yüksek",
        design: Design::Polynomial(5),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Wampler3",
        level: "yüksek",
        design: Design::Polynomial(5),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Wampler4",
        level: "yüksek",
        design: Design::Polynomial(5),
        intercept: true,
        min_lre: 12.0,
    },
    Case {
        name: "Wampler5",
        level: "yüksek",
        design: Design::Polynomial(5),
        intercept: true,
        min_lre: 12.0,
    },
];

fn predictors(rows: &[Vec<f64>], design: &Design) -> Vec<Vec<f64>> {
    match design {
        Design::Polynomial(d) => (1..=*d)
            .map(|k| rows.iter().map(|r| r[1].powi(k as i32)).collect())
            .collect(),
        Design::Columns => (1..rows[0].len())
            .map(|j| rows.iter().map(|r| r[j]).collect())
            .collect(),
    }
}

/// Sertifikalı değer sıfırsa (Wampler1'de s = 0) mutlak hata ölçülür; bu
/// durumda 15'e yakın "basamak" anlamsızdır, kalıntının ε düzeyinde olması
/// yeterlidir.
fn check(
    label: &str,
    got: f64,
    want: f64,
    min: f64,
    worst: &mut f64,
    failures: &mut Vec<String>,
    name: &str,
) {
    let l = if want == 0.0 {
        if got.abs() < 1e-9 { 15.0 } else { 0.0 }
    } else {
        lre(got, want)
    };
    *worst = worst.min(l);
    if l < min {
        failures.push(format!(
            "{name} {label}: got {got:e}, want {want:e}, LRE {l:.1}"
        ));
    }
}

#[test]
fn nist_linear_regression() {
    let mut failures = Vec::new();
    println!("{:<9} {:<7} {:>9}", "veri", "zorluk", "en düşük LRE");
    for c in CASES {
        let d = common::lls(c.name);
        let y: Vec<f64> = d.rows.iter().map(|r| r[0]).collect();
        let xs = predictors(&d.rows, &c.design);
        let model = LinearModel {
            y: &y,
            predictors: xs.iter().map(|x| x.as_slice()).collect(),
            intercept: c.intercept,
        };
        let res = regression::fit(&model).unwrap_or_else(|e| panic!("{}: {e}", c.name));
        assert_eq!(res.coefficients.len(), d.estimates.len(), "{}", c.name);
        let mut worst = 15.0f64;
        for (j, coef) in res.coefficients.iter().enumerate() {
            check(
                &format!("B{j}"),
                coef.estimate,
                d.estimates[j],
                c.min_lre,
                &mut worst,
                &mut failures,
                c.name,
            );
            check(
                &format!("se(B{j})"),
                coef.std_error,
                d.std_errors[j],
                c.min_lre,
                &mut worst,
                &mut failures,
                c.name,
            );
        }
        check(
            "s",
            res.residual_std_dev,
            d.residual_sd,
            c.min_lre,
            &mut worst,
            &mut failures,
            c.name,
        );
        check(
            "R²",
            res.r_squared,
            d.r_squared,
            c.min_lre,
            &mut worst,
            &mut failures,
            c.name,
        );
        check(
            "SSreg",
            res.regression.ss,
            d.ss_regression,
            c.min_lre,
            &mut worst,
            &mut failures,
            c.name,
        );
        check(
            "SSres",
            res.residual.ss,
            d.ss_residual,
            c.min_lre,
            &mut worst,
            &mut failures,
            c.name,
        );
        if d.ss_residual != 0.0 {
            check(
                "F",
                res.f_value,
                d.f_value,
                c.min_lre,
                &mut worst,
                &mut failures,
                c.name,
            );
        }
        println!("{:<9} {:<7} {:>9.1}", c.name, c.level, worst);
    }
    assert!(failures.is_empty(), "NIST hedefinin altında: {failures:#?}");
}

/// Filip (10. derece polinom) NIST'in en zor doğrusal regresyon setidir;
/// çift duyarlıklı aritmetikte neredeyse rank eksiktir ve birçok paket
/// (R'ın `lm` fonksiyonu dahil) bir terimi düşürür. Motorumuz merkezleme ve
/// genişletilmiş sistem iyileştirmesiyle çözer; hedef en az 7 basamak.
/// Motor bir gün rank eksik derse bu da kabul edilir: sessizce yanlış sonuç
/// vermemesi esastır.
#[test]
fn nist_filip() {
    let d = common::lls("Filip");
    let y: Vec<f64> = d.rows.iter().map(|r| r[0]).collect();
    let xs = predictors(&d.rows, &Design::Polynomial(10));
    let model = LinearModel {
        y: &y,
        predictors: xs.iter().map(|x| x.as_slice()).collect(),
        intercept: true,
    };
    match regression::fit(&model) {
        Err(stat_engine::StatError::RankDeficient { .. }) => {
            println!("Filip: rank eksik olarak reddedildi")
        }
        Ok(res) => {
            let mut failures = Vec::new();
            let mut worst = 15.0f64;
            for (j, coef) in res.coefficients.iter().enumerate() {
                check(
                    &format!("B{j}"),
                    coef.estimate,
                    d.estimates[j],
                    7.0,
                    &mut worst,
                    &mut failures,
                    "Filip",
                );
                check(
                    &format!("se(B{j})"),
                    coef.std_error,
                    d.std_errors[j],
                    7.0,
                    &mut worst,
                    &mut failures,
                    "Filip",
                );
            }
            check(
                "s",
                res.residual_std_dev,
                d.residual_sd,
                7.0,
                &mut worst,
                &mut failures,
                "Filip",
            );
            check(
                "R²",
                res.r_squared,
                d.r_squared,
                7.0,
                &mut worst,
                &mut failures,
                "Filip",
            );
            println!("Filip     yüksek  {worst:>9.1}");
            assert!(
                failures.is_empty(),
                "Filip yanlış ama hata verilmedi: {failures:#?}"
            );
        }
        Err(e) => panic!("beklenmeyen hata: {e}"),
    }
}
