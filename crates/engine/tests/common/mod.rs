//! NIST StRD veri dosyalarını okuyan basit ayrıştırıcı.
//!
//! Dosyalar https://www.itl.nist.gov/div898/strd/ adresinden değiştirilmeden
//! alınmıştır (ABD hükümeti eseri, kamu malı).

#![allow(dead_code)]

use std::path::PathBuf;

pub fn data_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/nist")
        .join(rel)
}

pub fn read(rel: &str) -> Vec<String> {
    std::fs::read_to_string(data_path(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .lines()
        .map(|l| l.to_string())
        .collect()
}

fn parse_f64(s: &str) -> f64 {
    s.trim()
        .replace(['D', 'd'], "E")
        .parse()
        .unwrap_or_else(|_| panic!("not a number: {s:?}"))
}

/// Başlıktaki "Data ... lines A to B" satırından veri satır aralığını bulur
/// (1 tabanlı, kapsayıcı).
fn data_range(lines: &[String]) -> (usize, usize) {
    for l in lines.iter().take(15) {
        if l.contains("Data") && l.contains("lines") {
            let after = &l[l.find("lines").unwrap()..];
            let nums: Vec<usize> = after
                .split(|c: char| !c.is_ascii_digit())
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().unwrap())
                .collect();
            let (a, b) = (nums[0], nums[1]);
            return (a, b);
        }
    }
    panic!("data range not found");
}

/// Sertifika satırının son sayısal alanı: "Sample Mean   ybar:  -177.435"
fn value_after(lines: &[String], key: &str) -> f64 {
    lines
        .iter()
        .filter(|l| l.trim_start().starts_with(key))
        .find_map(|l| {
            let l = l.replace("(exact)", "");
            let last = l.split_whitespace().last()?;
            last.replace(['D', 'd'], "E").parse::<f64>().ok()
        })
        .unwrap_or_else(|| panic!("{key} not found"))
}

pub struct Univariate {
    pub data: Vec<f64>,
    pub mean: f64,
    pub std_dev: f64,
    pub autocorr: f64,
}

pub fn univariate(name: &str) -> Univariate {
    let lines = read(&format!("univ/{name}.dat"));
    let (a, b) = data_range(&lines);
    let data = lines[a - 1..b]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| parse_f64(l))
        .collect();
    Univariate {
        data,
        mean: value_after(&lines, "Sample Mean"),
        std_dev: value_after(&lines, "Sample Standard Deviation"),
        autocorr: value_after(&lines, "Sample Autocorrelation"),
    }
}

pub struct Lls {
    /// Satır satır veri: ilk sütun y, kalanlar x'ler.
    pub rows: Vec<Vec<f64>>,
    pub estimates: Vec<f64>,
    pub std_errors: Vec<f64>,
    pub residual_sd: f64,
    pub r_squared: f64,
    pub ss_regression: f64,
    pub ss_residual: f64,
    pub f_value: f64,
}

pub fn lls(name: &str) -> Lls {
    let lines = read(&format!("lls/{name}.dat"));
    let (a, b) = data_range(&lines);
    let rows: Vec<Vec<f64>> = lines[a - 1..b]
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split_whitespace().map(parse_f64).collect())
        .collect();

    let mut estimates = Vec::new();
    let mut std_errors = Vec::new();
    for l in &lines {
        let t: Vec<&str> = l.split_whitespace().collect();
        if t.len() == 3 && t[0].starts_with('B') && t[0][1..].chars().all(|c| c.is_ascii_digit()) {
            estimates.push(parse_f64(t[1]));
            std_errors.push(parse_f64(t[2]));
        }
    }
    let residual_sd = value_after(&lines, "Standard Deviation");
    let r_squared = value_after(&lines, "R-Squared");
    let reg: Vec<&str> = lines
        .iter()
        .find(|l| l.starts_with("Regression"))
        .unwrap()
        .split_whitespace()
        .collect();
    let res: Vec<&str> = lines
        .iter()
        .find(|l| l.starts_with("Residual") && l.split_whitespace().count() >= 4)
        .unwrap()
        .split_whitespace()
        .collect();
    Lls {
        rows,
        estimates,
        std_errors,
        residual_sd,
        r_squared,
        ss_regression: parse_f64(reg[2]),
        ss_residual: parse_f64(res[2]),
        f_value: parse_f64(reg[4]),
    }
}
