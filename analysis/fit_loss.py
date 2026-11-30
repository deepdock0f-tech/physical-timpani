"""Fit the internal loss law γ_int(f) = gamma_int + gamma_int_f2·(f/1 kHz)^gamma_int_exp (radiation loss from the physical
table stays as it is) to the decay of the recordings: T60 of the bands 150–300, 300–600, 600–1000, 1000–2500 Hz
(50–400 ms, median over the 8 takes and the 5 dynamics, A# close mic) and the (1,1) T60.

    .venv/bin/python analysis/fit_loss.py      (mallet: V3, Medium k_c 1e7; casc off)

Why: in the recordings the bands from 300 Hz to 2.5 kHz all decay with T60 ≈ 1.3–2 s; the model's γ_int = 0.74 + 8 (f/1k)²
gives 4 s at 300–600 Hz and 0.7 s at 1–2.5 kHz (the 300–600 Hz band rings 10–15 dB too long in 30–300 ms).
"""
import os, sys, glob, subprocess, tempfile
import numpy as np
from multiprocessing import Pool
import scipy.io.wavfile as wf
from scipy.optimize import differential_evolution
sys.path.insert(0, os.path.dirname(__file__))
from band_decay import bands
from dyn_targets_lib import analyse
REF = open(".ref_dir").read().strip(); SR = 48000; DYNS = ["p", "mf", "f", "ff", "fff"]
MALLET = ["1e7", "2.3", "0.5", "0.022", "0.45", "1.33", "3.9", "6.06", "9", "0", "0"]

def rec_t60():
    T = []; t11 = []
    for dn in DYNS:
        for p in sorted(glob.glob(os.path.join(REF, f"A#_Mall_cls_{dn}_*.wav"))):
            sr, x = wf.read(p); x = x.astype(float); x = x.mean(1) if x.ndim > 1 else x
            T.append([b[1] for b in bands(x, sr)]); t11.append(analyse(x, sr, 114.85)["t60"])
    return np.median(np.array(T), axis=0), float(np.median(t11))

def synth(g):
    fd, p = tempfile.mkstemp(suffix=".f32"); os.close(fd)
    subprocess.run(["./target/release/fit_render", p] + MALLET + [f"{g[0]}", f"{g[1]}", f"{g[2]}"], check=True)
    y = np.fromfile(p, dtype=np.float32).astype(float); os.remove(p); n = int(1.6 * SR)
    T = np.median([[b[1] for b in bands(y[k * n:(k + 1) * n], SR)] for k in range(5)], axis=0)
    t11 = np.median([analyse(y[k * n:(k + 1) * n], SR, 114.85)["t60"] for k in range(5)])
    return T, t11

RT = None
def cost(g):
    global RT
    if RT is None: RT = rec_t60()
    T, t11 = synth(g)
    return float(np.sum(np.log(T[1:] / RT[0][1:]) ** 2) + np.log(t11 / RT[1]) ** 2)

if __name__ == "__main__":
    RT = rec_t60()
    print("recordings: band T60 " + " ".join(f"{v:.2f}" for v in RT[0]) + f" s, (1,1) {RT[1]:.2f} s")
    T, t = synth([0.74, 8.0, 2.0]); print("now (0.74 + 8 (f/1k)^2): " + " ".join(f"{v:.2f}" for v in T) + f", (1,1) {t:.2f}, cost {cost([0.74, 8, 2]):.3f}")
    with Pool(8) as pool:
        r = differential_evolution(cost, [(0.0, 5.0), (0.0, 12.0), (0.0, 3.0)], maxiter=12, popsize=8, seed=2, workers=pool.map, updating="deferred", polish=False, tol=1e-4)
    T, t = synth(r.x)
    print(f"fit: gamma_int {r.x[0]:.2f}, gamma_int_f2 {r.x[1]:.2f}, exp {r.x[2]:.2f}: " + " ".join(f"{v:.2f}" for v in T) + f", (1,1) {t:.2f}, cost {r.fun:.3f}")
