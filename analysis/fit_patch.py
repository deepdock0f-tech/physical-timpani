"""Fit of the struck patch's sound through the air (owner 2026-11-28: "進めて", for the fff "バシッ").

The close microphone of the takes hears the struck part of the head first, through the air (the takes' fff first peak
at 1.47 ms = 0.5 m / 343 m/s), long before the head's own waves reach the part under the microphone (~7 ms). The new
term (patch_gain, patch_r in src/lib.rs) adds that sound: the patch's velocity from the modes (the last stroke's contact
weights, spread over a disk of radius patch_r), differentiated, delayed by (R − mic_z)/c, / R.

Free (class D): log10 patch_gain, patch_r (m), edge_gain factor (the rim term may have to give some way).
Objective, per dynamic of the 26" A# strokes (dyn_render) against the median of the takes (dyn_targets_lib):
  band shares of the attack (0–30 ms) and of 30–300 ms, (x − take) / 3 dB squared; the first peak time t1 / 1 ms squared
  for f, ff, fff; attack_check "odd" flags 25 each; low fff strokes (32" C#/E/G) >1.5 kHz crest vs the takes, weight 1.
Usage: .venv/bin/python analysis/fit_patch.py [evaluations]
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
TMP = tempfile.mkdtemp(prefix="fit_patch_")
DYNS = L.DYNS
LOW = [("C#", 74.7, 32), ("E", 82.4, 32), ("G", 98.0, 32)]

def loadm(p):
    sr, x = wf.read(p); x = x.astype(float)
    return (x.mean(1) if x.ndim > 1 else x), sr

def burst(x, sr):
    x = x / np.abs(x).max(); i = int(np.argmax(np.abs(x) > 0.02))
    hp = sosfiltfilt(butter(4, 1500, "hp", fs=sr, output="sos"), x); n = int(0.0005 * sr)
    e = np.sqrt(np.convolve(hp ** 2, np.ones(n) / n, "same"))[i:i + int(0.02 * sr)]
    return 20 * np.log10(e.max() / np.median(e))

REC = {dn: [L.analyse(*loadm(p), 114.85) for p in sorted(glob.glob(f"{REF}/A#_Mall_cls_{dn}_*.wav"))] for dn in DYNS}
RECM = {dn: {k: float(np.median([r[k] for r in REC[dn]])) for k in REC[dn][0]} for dn in DYNS}
REC_BURST = {n: float(np.median([burst(*loadm(p)) for p in sorted(glob.glob(f"{REF}/{n}_Mall_cls_fff_*.wav"))])) for n, _, _ in LOW}
KEYS = ["a_" + b for b in L.BN] + ["s_" + b for b in L.BN]

def env_of(v):
    g, r, eg = v
    return {"PATCH": f"{g:.4e}", "PATCHR": f"{r:.4f}", "EGAIN": f"{eg:.4f}"}

def strikes(path):
    x, sr = loadm(path); out = []
    for k in range(5):
        a = int((0.2 + 2.5 * k) * sr) - 100
        out.append(L.analyse(x[a:a + int(2.45 * sr)], sr, 114.85))
    return out

def run_low(args):
    v, (n, hz, size) = args
    out = os.path.join(TMP, f"low_{n}_{os.getpid()}.wav")
    subprocess.run(["./target/release/release_probe", str(size), str(hz), "9.45"], env=dict(os.environ, OUTWAV=out, **env_of(v)), capture_output=True)
    return n, burst(*loadm(out))

def run_dyn(v):
    e = env_of(v)
    subprocess.run(["./target/release/dyn_render"], env=dict(os.environ, **e), capture_output=True)
    name = f"out/proto/dyn_now_eg{e['EGAIN']}_pr{e['PATCHR']}_patch{e['PATCH']}.wav"
    if not os.path.exists(name):
        cand = sorted(glob.glob("out/proto/dyn_now*patch*.wav"), key=os.path.getmtime); name = cand[-1]
    r = subprocess.run([".venv/bin/python", "analysis/attack_check.py", name], capture_output=True, text=True)
    m = re.search(r"(\d+) odd", r.stdout); odd = int(m.group(1)) if m else 99
    s = strikes(name); os.remove(name)
    return odd, s

LOG = []
def cost(u, pool):
    v = (10 ** u[0], float(np.clip(u[1], 0.0, 0.15)), float(np.clip(u[2], 0.2, 2.0)))
    jobs = [pool.apply_async(run_low, ((v, l),)) for l in LOW]
    odd, s = run_dyn(v)
    low = dict(j.get() for j in jobs)
    c1 = 25.0 * odd
    c2 = sum(((s[k][key] - RECM[dn][key]) / 3.0) ** 2 for k, dn in enumerate(DYNS) for key in KEYS)
    c3 = sum(((s[k]["t1"] - RECM[dn]["t1"]) / 1.0) ** 2 for k, dn in enumerate(DYNS) if dn in ("f", "ff", "fff"))
    c4 = sum(((low[n] - REC_BURST[n]) / 2.0) ** 2 for n in REC_BURST)
    c = c1 + c2 + c3 + c4
    LOG.append({"patch_gain": v[0], "patch_r": v[1], "egain": v[2], "odd": odd, "bands": c2, "t1": c3, "click": c4, "cost": c, "low": low,
                "t1s": [s[k]["t1"] for k in range(5)]})
    print(f"g {v[0]:.2e} r {v[1]:.3f} eg {v[2]:.2f} | odd {odd} bands {c2:7.1f} t1 {c3:6.1f} click {c4:5.1f} -> {c:.1f} "
          f"(t1 {' '.join(f'{s[k]['t1']:.2f}' for k in range(5))})", flush=True)
    return c

if __name__ == "__main__":
    subprocess.run(["cargo", "build", "-q", "--release", "--bin", "dyn_render", "--bin", "release_probe"])
    print("takes A# t1:", {dn: round(RECM[dn]["t1"], 2) for dn in DYNS}, "low burst:", {n: round(v, 1) for n, v in REC_BURST.items()})
    nev = int(sys.argv[1]) if len(sys.argv) > 1 else 60
    with Pool(3) as pool:
        x0 = np.array([np.log10(1e-5), 0.03, 1.0])
        minimize(lambda u: cost(u, pool), x0, method="Nelder-Mead",
                 options={"maxfev": nev, "initial_simplex": [x0, x0 + [0.4, 0, 0], x0 + [0, 0.03, 0], x0 + [0, 0, -0.3]]})
    best = min(LOG, key=lambda r: r["cost"])
    json.dump({"best": best, "log": LOG}, open("analysis/fit_patch.json", "w"), indent=1, default=float)
    print("best:", best)
