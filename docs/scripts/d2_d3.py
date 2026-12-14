"""Kontrol grafiği sabitleri d2(n) ve d3(n)'nin sayısal hesabı.

Yalnızca geliştirme aracıdır; ürüne girmez. Çıktı
crates/engine/src/spc/d2_d3_table.in dosyasına yazılır.

    d2(n)   = ∫ [1 − Φ(x)^n − (1 − Φ(x))^n] dx
    P(W≤w)  = n ∫ φ(x) [Φ(x + w) − Φ(x)]^(n−1) dx
    E[W²]   = ∫₀^∞ 2w P(W > w) dw
    d3(n)   = √(E[W²] − d2²)

Gereken paketler: numpy, scipy.
"""
import numpy as np
from scipy.stats import norm

x = np.linspace(-10, 10, 40001)
dx = x[1] - x[0]
w = np.linspace(0, 16, 8001)
dw = w[1] - w[0]
phi = norm.pdf(x)
Phi = norm.cdf(x)


def simpson(y, h):
    return h / 3 * (y[0] + y[-1] + 4 * y[1:-1:2].sum() + 2 * y[2:-1:2].sum())


for n in range(2, 51):
    d2 = simpson(1 - Phi**n - (1 - Phi) ** n, dx)
    S = np.empty_like(w)
    for i, wi in enumerate(w):
        S[i] = 1 - n * simpson(phi * (norm.cdf(x + wi) - Phi) ** (n - 1), dx)
    d3 = np.sqrt(simpson(2 * w * S, dw) - d2 * d2)
    print(n, "%.15f" % d2, "%.12f" % d3, flush=True)
