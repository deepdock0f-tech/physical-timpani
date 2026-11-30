"""Refit of the rim term and the microphone height (owner 2026-11-28: "じゃあ、やり直して", after the click ~7 ms into
low fff strokes was traced to reading the rim term at one rim point).

Free (class D): edge_gain (× the current 5.31e-3), edge_arc (level of the rim heard along the whole rim with the
acoustic delays), edge_mix (share of the rim term from the arc; the rest from the point), mic_z (m). The mallets and
everything else stay as they are (the owner chose them by A/B).

Objective (smaller is better):
  1. attack_check on the 26" A# strokes (p … fff, dyn_render): every "odd" flag costs 25 — a candidate with flags is
     not usable, so the search is pushed away from them
  2. the 26" A# strokes stay as they sound now: band shares of the attack (0–30 ms) and of 30–300 ms, the >2.5 kHz
     peak and its time, per dynamic, (synth − now) / 2 dB squared — the owner approved the present timbre
  3. low fff strokes (32" at C#/D2 ≈ 74.7 Hz, E2 82.4 Hz, G2 98 Hz) against the takes of the same notes: the >1.5 kHz
     peak over the median of 0–20 ms (the click: now 15–20 dB, takes 11–14 dB), ((synth − takes) / 2 dB)², weight 3
Numbers only; nothing of the recordings is written out.
Usage: .venv/bin/python analysis/fit_rim.py [evaluations]
"""
import os, sys, glob, json, subprocess, tempfile, re
import numpy as np
from multiprocessing import Pool
from scipy.optimize import minimize
sys.path.insert(0, os.path.dirname(__file__))
import dyn_targets_lib as L
import scipy.io.wavfile as wf
from scipy.signal import butter, sosfiltfilt

REF = open(".ref_dir").read().strip()
TMP = tempfile.mkdtemp(prefix="fit_rim_")
LOW = [("C#", 74.7, 32), ("E", 82.4, 32), ("G", 98.0, 32)]

def burst(x, sr):
    x = x / np.abs(x).max(); i = int(np.argmax(np.abs(x) > 0.02))
    hp = sosfiltfilt(butter(4, 1500, "hp", fs=sr, output="sos"), x); n = int(0.0005 * sr)
    e = np.sqrt(np.convolve(hp ** 2, np.ones(n) / n, "same"))[i:i + int(0.02 * sr)]
    return 20 * np.log10(e.max() / np.median(e))

def loadm(p):
    sr, x = wf.read(p); x = x.astype(float)
    return (x.mean(1) if x.ndim > 1 else x), sr

REC_BURST = {n: float(np.median([burst(*loadm(p)) for p in sorted(glob.glob(f"{REF}/{n}_Mall_cls_fff_*.wav"))])) for n, _, _ in LOW}

def strikes(path):
    x, sr = loadm(path); out = []
    for k in range(5):
        a = int((0.2 + 2.5 * k) * sr) - 100
        out.append(L.analyse(x[a:a + int(2.45 * sr)], sr, 114.85))
    return out

KEYS = ["a_" + b for b in L.BN] + ["s_" + b for b in L.BN] + ["hfpk"]

def env_of(v):
    eg, arc, mix, z = v
    return {"EGAIN": f"{eg:.4f}", "ARC": f"{arc:.3f}", "MIX": f"{mix:.3f}", "MICZ": f"{z:.4f}"}

def run_low(args):
    v, (n, hz, size) = args
    out = os.path.join(TMP, f"low_{n}_{os.getpid()}.wav")
    env = dict(os.environ, OUTWAV=out, **env_of(v))
    subprocess.run(["./target/release/release_probe", str(size), str(hz), "9.45"], env=env, capture_output=True)
    return n, burst(*loadm(out))

def run_dyn(v):
    e = env_of(v)
    env = dict(os.environ, **e)
    subprocess.run(["./target/release/dyn_render"], env=env, capture_output=True)
    name = f"out/proto/dyn_now_z{e['MICZ']}_arc{e['ARC']}_mix{e['MIX']}_eg{e['EGAIN']}.wav"
    r = subprocess.run([".venv/bin/python", "analysis/attack_check.py", name], capture_output=True, text=True)
    m = re.search(r"(\d+) odd", r.stdout); odd = int(m.group(1)) if m else 99
    s = strikes(name); os.remove(name)
    return odd, s

NOW = strikes("out/proto/dyn_now.wav") if os.path.exists("out/proto/dyn_now.wav") else None
LOG = []
def cost(u, pool):
    v = (10 ** u[0], max(0.0, u[1]), float(np.clip(u[2], 0.02, 0.98)), float(np.clip(u[3], 0.08, 0.35)))
    jobs = [pool.apply_async(run_low, ((v, l),)) for l in LOW]
    odd, s = run_dyn(v)
    low = dict(j.get() for j in jobs)
    c1 = 25.0 * odd
    c2 = sum(((s[k][key] - NOW[k][key]) / 2.0) ** 2 for k in range(5) for key in KEYS)
    c3 = 3.0 * sum(((low[n] - REC_BURST[n]) / 2.0) ** 2 for n in REC_BURST)
    c = c1 + c2 + c3
    LOG.append({"egain": v[0], "arc": v[1], "mix": v[2], "mic_z": v[3], "odd": odd, "keep": c2, "click": c3, "cost": c,
                "low": low})
    print(f"eg {v[0]:.3f} arc {v[1]:6.2f} mix {v[2]:.2f} z {v[3]:.3f} | odd {odd} keep {c2:7.1f} click {c3:6.1f} "
          f"({' '.join(f'{n} {low[n]:.1f}' for n in low)}) -> {c:.1f}", flush=True)
    return c

if __name__ == "__main__":
    subprocess.run(["cargo", "build", "-q", "--release", "--bin", "dyn_render", "--bin", "release_probe"])
    if NOW is None:
        subprocess.run(["./target/release/dyn_render"], capture_output=True); NOW = strikes("out/proto/dyn_now.wav")
    print("recordings, >1.5 kHz peak over median 0–20 ms:", {n: round(v, 1) for n, v in REC_BURST.items()})
    nev = int(sys.argv[1]) if len(sys.argv) > 1 else 60
    with Pool(3) as pool:
        # start from the best hand trial (mix 0.5, arc 24, gain ×1.3, z as now)
        x0 = np.array([np.log10(1.3), 24.0, 0.5, 0.164])
        res = minimize(lambda u: cost(u, pool), x0, method="Nelder-Mead",
                       options={"maxfev": nev, "initial_simplex": [x0, x0 + [0.15, 0, 0, 0], x0 + [0, 10, 0, 0], x0 + [0, 0, 0.25, 0], x0 + [0, 0, 0, 0.05]]})
    best = min(LOG, key=lambda r: r["cost"])
    json.dump({"best": best, "log": LOG, "rec_burst": REC_BURST}, open("analysis/fit_rim.json", "w"), indent=1)
    print("best:", best)
