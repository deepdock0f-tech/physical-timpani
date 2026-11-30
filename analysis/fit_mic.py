"""Where is the microphone? Fit the pickup (height above the head mic_z, radius pick_r, angle pick_th) to the levels of the
partials in the ringing part (0.1–0.6 s, re (1,1)) of the A# close-mic takes, mf and ff (median of 8 takes each).
The mic height uses the near-field decay of each mode, exp(−(k_i − k_11) z) (the head's waves are slower than sound).

    FIT_LOSS=0.14,4.17,0.65 .venv/bin/python analysis/fit_mic.py
"""
import os, sys, glob, subprocess, tempfile
import numpy as np
from multiprocessing import Pool
import scipy.io.wavfile as wf
from scipy.optimize import differential_evolution
REF = open(".ref_dir").read().strip(); SR = 48000; F11 = 114.85
RATIOS = [1.5, 1.98, 2.44, 2.9, 3.35, 2.75, 3.25]  # (2,1) (3,1) (4,1) (5,1) (6,1) and two more lines seen in the takes
NAMES = ["(2,1)", "(3,1)", "(4,1)", "(5,1)", "(6,1)", "2.75", "3.25"]
LOSS = os.environ.get("FIT_LOSS", "0.74,8,2").split(",")
MALLET = ["1e7", "2.3", "0.5", "0.022", "0.45", "1.33", "3.9", "6.06", "9", "0"]

def levels(y, sr):
    pk = np.abs(y).max(); on = max(0, int(np.argmax(np.abs(y) > 0.1 * pk)) - 2); seg = y[on + int(0.1 * sr):on + int(0.6 * sr)]
    W = 10 * np.log10(np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)) ** 2 + 1e-30); f = np.fft.rfftfreq(1 << 17, 1 / sr)
    l11 = W[np.abs(f - F11) < 4].max()
    return np.array([W[np.abs(f - F11 * r) < F11 * 0.03].max() - l11 for r in RATIOS])

def rec():
    out = {}
    for dn in ["mf", "ff"]:
        L = []
        for p in sorted(glob.glob(os.path.join(REF, f"A#_Mall_cls_{dn}_*.wav"))):
            sr, x = wf.read(p); x = x.astype(float); x = x.mean(1) if x.ndim > 1 else x; L.append(levels(x, sr))
        out[dn] = np.median(L, axis=0)
    return out

def synth(g):
    fd, p = tempfile.mkstemp(suffix=".f32"); os.close(fd)
    subprocess.run(["./target/release/fit_render", p] + MALLET + [f"{g[0]}"] + LOSS + ["0", "8", f"{g[1]}", f"{g[2]}"], check=True)
    y = np.fromfile(p, dtype=np.float32).astype(float); os.remove(p); n = int(1.6 * SR)
    return {"mf": levels(y[n:2 * n], SR), "ff": levels(y[3 * n:4 * n], SR)}

R = None
def cost(g):
    global R
    if R is None: R = rec()
    s = synth(g)
    return float(sum(np.sum((s[d] - R[d]) ** 2) for d in ["mf", "ff"]))

if __name__ == "__main__":
    R = rec()
    def show(t, s): print(f"{t:28s}" + " ".join(f"{n} {a:6.1f}/{b:6.1f}" for n, a, b in zip(NAMES, s["mf"], R["mf"])))
    s0 = synth([0.0, 0.55, 0.9]); show("now (mf synth/rec)", s0); print(f"cost {cost([0.0, 0.55, 0.9]):.0f}")
    with Pool(8) as pool:
        r = differential_evolution(cost, [(0.0, 0.5), (0.0, 0.95), (0.0, np.pi)], maxiter=10, popsize=10, seed=3, workers=pool.map, updating="deferred", polish=False)
    s = synth(r.x); show("fit (mf)", s); show("fit (ff)", {"mf": s["ff"]} | {} ) if False else None
    print("ff: " + " ".join(f"{n} {a:6.1f}/{b:6.1f}" for n, a, b in zip(NAMES, s["ff"], R["ff"])))
    print(f"fit: mic_z {r.x[0]:.3f} m, pick_r {r.x[1]:.2f}, pick_th {r.x[2]:.2f} rad, cost {r.fun:.0f}")
