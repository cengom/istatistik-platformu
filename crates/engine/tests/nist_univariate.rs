//! NIST StRD tek değişkenli özet istatistik doğrulaması.
//!
//! Ölçü: LRE (log relative error) = sertifikalı değerle uyuşan anlamlı basamak
//! sayısı. Hedefler `docs/SAYISAL-DOGRULAMA.md` dosyasında.

mod common;

use stat_engine::descriptive;
use stat_engine::numeric::lre;

/// (veri seti, zorluk, ortalama/std sapma için en az LRE, öz ilişki için en az LRE)
const CASES: &[(&str, &str, f64, f64)] = &[
    ("PiDigits", "düşük", 14.0, 13.0),
    ("Lottery", "düşük", 14.0, 13.0),
    ("Lew", "düşük", 14.0, 13.0),
    ("Mavro", "düşük", 13.0, 12.0),
    ("Michelso", "düşük", 13.0, 12.0),
    ("NumAcc1", "düşük", 14.0, 14.0),
    ("NumAcc2", "orta", 13.0, 12.0),
    ("NumAcc3", "orta", 9.0, 9.0),
    ("NumAcc4", "yüksek", 8.0, 7.0),
];

#[test]
fn nist_univariate_summary_statistics() {
    let mut failures = Vec::new();
    println!(
        "{:<10} {:<7} {:>8} {:>8} {:>8}",
        "veri", "zorluk", "LRE ort", "LRE s", "LRE r1"
    );
    for &(name, level, min_ms, min_r) in CASES {
        let d = common::univariate(name);
        let m = descriptive::mean(&d.data).unwrap();
        let s = descriptive::std_dev(&d.data).unwrap();
        let r = descriptive::autocorrelation_lag1(&d.data).unwrap();
        let (lm, ls, lr) = (lre(m, d.mean), lre(s, d.std_dev), lre(r, d.autocorr));
        println!("{name:<10} {level:<7} {lm:>8.1} {ls:>8.1} {lr:>8.1}");
        if lm < min_ms || ls < min_ms || lr < min_r {
            failures.push(format!("{name}: LRE ort={lm:.1} s={ls:.1} r1={lr:.1}"));
        }
    }
    assert!(failures.is_empty(), "NIST hedefinin altında: {failures:#?}");
}
