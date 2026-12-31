"""gamma_rad of the modes of one drum size from the response of the head, not from the n-th eigenvalue.

size_tables.py takes the n-th eigenvalue for (m, n). Once a mode lies above a resonance of the kettle's air (the first m = 1
one at 1.841 c / (2 pi a)), one more root sits among the head's, and the n-th one is no longer (m, n): on the 32" drum above
about 100 Hz "(1,2)" became a strongly damped side resonance (107 /s) in place of the head's (1,2) (2 /s).
Here (m, n) is the largest peak of the velocity response of the head's own shape phi_mn to a force of that shape,
H_nn(f) = i w [K - w^2 (sigma + M_ext + M_int) + i w^2 R]^-1_nn, and gamma_rad = pi x its half-power width.
Same physics as airload_physical.py, nothing fitted; the tensions are those of size_tables.py.

    python3 analysis/size_gamma_response.py 32        -> analysis/size_gamma_32.json, and the old / new values
"""
import json, sys, glob, os
import numpy as np
from multiprocessing import Pool
os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import airload_physical as ap
from scipy.interpolate import CubicSpline
M_MAX, N_MAX = 12, 6
HERE = os.path.dirname(os.path.abspath(__file__))

def exterior(S, k):  # as ap.air_mass, exterior part only
    a = S['a']; s = np.linspace(0, 250 / a, 1500); w = np.full_like(s, s[1]); w[0] = w[-1] = s[1] / 2
    H = ap.hankel(S, np.sqrt(k * k + s * s)); t = np.linspace(0, k, 200); wt = np.full_like(t, t[1]); wt[0] = wt[-1] = t[1] / 2
    Hr = ap.hankel(S, np.sqrt(np.maximum(k * k - t * t, 0)))
    return ap.rho * S['Lam'] * (H * w) @ H.T, ap.rho * S['Lam'] * (Hr * wt) @ Hr.T

def job(arg):
    m, a, rows = arg
    L = 1.03 * 2 / 3 * a; S = ap.setup(a, m, L)
    fmax = max(r["modes"][f"{m},{N_MAX}"][0] for r in rows) * 1.25
    fc = np.linspace(20, fmax, 26); E = [exterior(S, 2 * np.pi * f / ap.c) for f in fc]
    Me, Re = CubicSpline(fc, np.array([e[0] for e in E])), CubicSpline(fc, np.array([e[1] for e in E]))
    ks = S['al'] / a; BN = S['B'] / S['Ns']
    def Hdiag(T, f):
        w = 2 * np.pi * f; k = w / ap.c
        q = np.sqrt((ks[None, :] ** 2 - k[:, None] ** 2).astype(complex)); G = (1 / (np.tanh(q * L) * q)).real
        Mi = ap.rho * S['Lam'] * np.einsum('is,fs,js->fij', BN, G, S['B'])
        Z = np.diag(T * (S['j'] / a) ** 2)[None] - (w ** 2)[:, None, None] * (ap.sigma * np.eye(ap.NB)[None] + Me(f) + Mi) + 1j * (w ** 2)[:, None, None] * Re(f)
        return np.abs(1j * w[:, None] * np.einsum('fii->fi', np.linalg.inv(Z)))
    out = []
    for r in rows:
        fr = r["modes"]; f0 = np.arange(25, fmax, 0.5); H = Hdiag(r["T"], f0); res = []
        for n in range(1, N_MAX + 1):
            f, h = f0, H[:, n - 1]
            for step in (0.05, 0.004, 0.0004):  # refine around the largest peak until its width is resolved
                i = int(np.argmax(h)); c = f[i]; half = np.nonzero(h > h[i] / np.sqrt(2))[0]
                l = i; u = i
                while l > 0 and h[l] > h[i] / np.sqrt(2): l -= 1
                while u < len(h) - 1 and h[u] > h[i] / np.sqrt(2): u += 1
                if u - l > 40: break
                f = c + np.arange(-300, 301) * step * 1.0; h = Hdiag(r["T"], f)[:, n - 1]
            i = int(np.argmax(h)); y = h / h[i] - 1 / np.sqrt(2); l = i; u = i
            while l > 0 and y[l] > 0: l -= 1
            while u < len(y) - 1 and y[u] > 0: u += 1
            fl = np.interp(0, [y[l], y[l + 1]], [f[l], f[l + 1]]); fu = np.interp(0, [-y[u - 1], -y[u]], [f[u - 1], f[u]])
            res.append((float(f[i]), float(np.pi * (fu - fl))))
        out.append(res)
    return m, out

if __name__ == "__main__":
    size = int(sys.argv[1])
    rows = sorted((json.load(open(p)) for p in glob.glob(f"{HERE}/size_rows/{size}_*.json")), key=lambda r: r["f11"])
    with Pool(4) as p: R = dict(p.map(job, [(m, rows[0]["a"], rows) for m in range(1, M_MAX + 1)], chunksize=1))
    json.dump({"size": size, "f11": [r["f11"] for r in rows], "gamma": {f"{m},{n}": [R[m][k][n - 1][1] for k in range(len(rows))] for m in R for n in range(1, N_MAX + 1)},
               "f": {f"{m},{n}": [R[m][k][n - 1][0] for k in range(len(rows))] for m in R for n in range(1, N_MAX + 1)}}, open(f"{HERE}/size_gamma_{size}.json", "w"), indent=1)
    print("mode   gamma old -> new (f / f11 old -> new) at", [round(r["f11"]) for r in rows])
    for m in range(1, M_MAX + 1):
        for n in range(1, N_MAX + 1):
            s = "  ".join(f"{r['modes'][f'{m},{n}'][1]:.3g}>{R[m][k][n-1][1]:.3g}({r['modes'][f'{m},{n}'][0]/r['f11']:.2f}>{R[m][k][n-1][0]/r['f11']:.2f})" for k, r in enumerate(rows))
            if m <= 5: print(f"({m},{n}) {s}")
