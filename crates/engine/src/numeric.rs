//! Sayısal yardımcılar: telafili toplama ve doğruluk ölçüsü (LRE).

/// Neumaier'in telafili toplama algoritması (Kahan toplamasının geliştirilmiş hali).
///
/// Büyük ve küçük sayıları karıştıran toplamlarda yuvarlama hatasını
/// neredeyse tamamen giderir.
#[derive(Debug, Default, Clone, Copy)]
pub struct NeumaierSum {
    sum: f64,
    compensation: f64,
}

impl NeumaierSum {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn add(&mut self, x: f64) {
        let t = self.sum + x;
        if self.sum.abs() >= x.abs() {
            self.compensation += (self.sum - t) + x;
        } else {
            self.compensation += (x - t) + self.sum;
        }
        self.sum = t;
    }

    #[inline]
    pub fn value(&self) -> f64 {
        self.sum + self.compensation
    }
}

/// Bir yineleyicinin telafili toplamı.
pub fn sum(values: impl IntoIterator<Item = f64>) -> f64 {
    let mut s = NeumaierSum::new();
    for v in values {
        s.add(v);
    }
    s.value()
}

/// Log relative error (LRE): hesaplanan değerin sertifikalı değerle kaç
/// anlamlı basamakta uyuştuğu. NIST StRD değerlendirmelerinde kullanılan ölçü.
///
/// `LRE = -log10(|x - c| / |c|)`; `c = 0` ise mutlak hata kullanılır.
/// Tam eşitlikte 15 (çift duyarlıklı sayının pratik üst sınırı) döner.
pub fn lre(computed: f64, certified: f64) -> f64 {
    if computed.is_nan() {
        return 0.0;
    }
    let err = (computed - certified).abs();
    if err == 0.0 {
        return 15.0;
    }
    let rel = if certified == 0.0 {
        err
    } else {
        err / certified.abs()
    };
    (-rel.log10()).clamp(0.0, 15.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neumaier_handles_cancellation() {
        // Naif toplama 0 verir; doğru sonuç 2.
        let v = [1.0, 1e100, 1.0, -1e100];
        assert_eq!(sum(v), 2.0);
    }

    #[test]
    fn lre_basic() {
        assert_eq!(lre(1.0, 1.0), 15.0);
        assert!((lre(1.000001, 1.0) - 6.0).abs() < 1e-6);
        assert_eq!(lre(f64::NAN, 1.0), 0.0);
    }
}
