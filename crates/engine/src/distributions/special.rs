//! Özel fonksiyonlar: log-gamma, düzenlenmiş eksik gamma ve eksik beta.
//!
//! Algoritmalar standart sayısal analiz yöntemleridir: eksik gamma için seri
//! açılımı ve Legendre sürekli kesri, eksik beta için sürekli kesir (değiştirilmiş
//! Lentz yöntemi). Kodlar bu proje için yazıldı; referans değerler SciPy'den
//! alındı (testlere bakın).

const EPS: f64 = 1e-16;
const TINY: f64 = 1e-300;
const MAX_ITER: usize = 10_000;

/// ln Γ(x), x > 0.
pub fn ln_gamma(x: f64) -> f64 {
    libm::lgamma(x)
}

/// Düzenlenmiş alt eksik gamma P(a, x) = γ(a, x) / Γ(a).
pub fn gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x.is_infinite() {
        return 1.0;
    }
    if x < a + 1.0 {
        gamma_series(a, x)
    } else {
        1.0 - gamma_cf(a, x)
    }
}

/// Düzenlenmiş üst eksik gamma Q(a, x) = 1 − P(a, x), sağ kuyrukta göreli
/// doğrulukla.
pub fn gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x.is_infinite() {
        return 0.0;
    }
    if x < a + 1.0 {
        1.0 - gamma_series(a, x)
    } else {
        gamma_cf(a, x)
    }
}

/// exp(−x + a ln x − ln Γ(a)): seri ve kesir için ortak çarpan.
fn gamma_prefactor(a: f64, x: f64) -> f64 {
    (-x + a * x.ln() - ln_gamma(a)).exp()
}

fn gamma_series(a: f64, x: f64) -> f64 {
    let mut ap = a;
    let mut del = 1.0 / a;
    let mut s = del;
    for _ in 0..MAX_ITER {
        ap += 1.0;
        del *= x / ap;
        s += del;
        if del.abs() < s.abs() * EPS {
            break;
        }
    }
    s * gamma_prefactor(a, x)
}

fn gamma_cf(a: f64, x: f64) -> f64 {
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..MAX_ITER {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < TINY {
            d = TINY;
        }
        c = b + an / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < EPS {
            break;
        }
    }
    gamma_prefactor(a, x) * h
}

/// Düzenlenmiş eksik beta I_x(a, b).
pub fn beta_inc(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let front = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (-x).ln_1p()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_cf(a, b, x) / a
    } else {
        1.0 - front * beta_cf(b, a, 1.0 - x) / b
    }
}

/// 1 − I_x(a, b) = I_{1−x}(b, a), sağ kuyrukta doğrulukla. `one_minus_x`
/// ayrıca verilir ki 1 − x hesabındaki yuvarlama kaybı olmasın.
pub fn beta_inc_complement(a: f64, b: f64, x: f64, one_minus_x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if one_minus_x <= 0.0 {
        return 0.0;
    }
    let front =
        (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * one_minus_x.ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        1.0 - front * beta_cf(a, b, x) / a
    } else {
        front * beta_cf(b, a, one_minus_x) / b
    }
}

fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < TINY {
        d = TINY;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..MAX_ITER {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < EPS {
            break;
        }
    }
    h
}

/// Monoton artan bir dağılım fonksiyonunun tersini bulur: `f(x) = target`.
/// Güvenceli Newton (adım aralık dışına çıkarsa ikiye bölme).
/// `f`: x → (değer, türev). `lo`, `hi`: kökü içeren aralık.
pub(crate) fn invert(
    mut f: impl FnMut(f64) -> (f64, f64),
    target: f64,
    mut lo: f64,
    mut hi: f64,
    x0: f64,
) -> f64 {
    let mut x = x0.clamp(lo, hi);
    for _ in 0..300 {
        let (v, dv) = f(x);
        let e = v - target;
        if e == 0.0 {
            return x;
        }
        if e > 0.0 {
            hi = x;
        } else {
            lo = x;
        }
        let mut next = if dv > 0.0 && dv.is_finite() {
            x - e / dv
        } else {
            f64::NAN
        };
        if !(next > lo && next < hi) {
            next = if hi.is_finite() && lo.is_finite() {
                0.5 * (lo + hi)
            } else if hi.is_finite() {
                x - (hi - x).abs().max(1.0)
            } else {
                x + (x - lo).abs().max(1.0)
            };
        }
        if (next - x).abs() <= 4.0 * f64::EPSILON * x.abs().max(f64::MIN_POSITIVE) {
            return next;
        }
        x = next;
    }
    x
}
