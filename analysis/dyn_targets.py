"""Targets for every dynamic (p, mf, f, ff, fff) from the reference recordings, and the same table for synth files.
Numbers only; the recordings stay in the owner's folder (.ref_dir) and nothing derived from them as audio is saved.

    .venv/bin/python analysis/dyn_targets.py                      -> analysis/dyn_targets.json + table of the recordings
    .venv/bin/python analysis/dyn_targets.py out/proto/x.wav ...  also the table for synth files with 5 strikes
                                                                   (p, mf, f, ff, fff, 2.5 s apart from 0.2 s), f11 114.85

Metrics per strike (median over the takes for the recordings):
  pk, rms      peak and RMS (0–0.5 s), dB re the same source's mf
  t1, w1       first peak: time after the onset (ms) and 50 % width (ms), largest |x| in the first 12 ms
  a_*          band shares of the first 30 ms (dB re 40 Hz–20 kHz): 40–300, 300–1k, 1–2.5k, 2.5–5k, 5–10k
  s_*          the same for 30–300 ms
  c11          (1,1) share 0.1–0.6 s (f11 ± 3 %, dB re 40 Hz–10 kHz)
  t60          T60 of the (1,1) band envelope, 0.15–1.5 s
  gl           (1,1) pitch 0.05–0.15 s re 1.0–1.5 s, cents
"""
import os, sys, glob, json
import numpy as np
import scipy.io.wavfile as wf
from scipy.signal import butter, sosfiltfilt, hilbert

REF = open(".ref_dir").read().strip()
DYNS = ["p", "mf", "f", "ff", "fff"]
BANDS = [(40, 300), (300, 1000), (1000, 2500), (2500, 5000), (5000, 10000)]
BN = ["40-300", "300-1k", "1-2.5k", "2.5-5k", "5-10k"]
PITCH = {"A#": 114.85, "G": 96.4, "E": 81.1}

def load(p):
    sr, x = wf.read(p); x = x.astype(np.float64)
    if x.ndim > 1: x = x.mean(axis=1)
    return x, sr

def shares(y, sr, a, b):
    seg = y[int(a * sr):int(b * sr)]
    W = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 16)) ** 2; f = np.fft.rfftfreq(1 << 16, 1 / sr)
    tot = W[(f > 40) & (f < 20000)].sum()
    return [10 * np.log10(W[(f >= lo) & (f < hi)].sum() / tot + 1e-30) for lo, hi in BANDS]

def analyse(x, sr, f11):
    pk0 = np.abs(x).max(); on = max(0, int(np.argmax(np.abs(x) > 0.1 * pk0)) - 2); y = x[on:]
    d = {"pk": 20 * np.log10(np.abs(y).max()), "rms": 20 * np.log10(np.sqrt(np.mean(y[:int(0.5 * sr)] ** 2)))}
    i = int(np.argmax(np.abs(y[:int(0.012 * sr)]))); a = np.abs(y[i]); l = r = i
    while l > 0 and np.abs(y[l]) > 0.5 * a: l -= 1
    while r < len(y) - 1 and np.abs(y[r]) > 0.5 * a: r += 1
    d["t1"], d["w1"] = i / sr * 1e3, (r - l) / sr * 1e3
    for k, v in zip(BN, shares(y, sr, 0.0, 0.03)): d["a_" + k] = v
    for k, v in zip(BN, shares(y, sr, 0.03, 0.3)): d["s_" + k] = v
    seg = y[int(0.1 * sr):int(0.6 * sr)]
    W = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)) ** 2; f = np.fft.rfftfreq(1 << 17, 1 / sr)
    d["c11"] = 10 * np.log10(W[(f > f11 * 0.97) & (f < f11 * 1.03)].sum() / W[(f > 40) & (f < 10000)].sum())
    sos = butter(4, [f11 * 0.9, f11 * 1.1], btype="band", fs=sr, output="sos")
    z = hilbert(sosfiltfilt(sos, y[:int(2.4 * sr)]))
    env = 20 * np.log10(np.abs(z) + 1e-12); t = np.arange(len(env)) / sr; m = (t > 0.15) & (t < 1.5)
    sl = np.polyfit(t[m], env[m], 1)[0]; d["t60"] = -60 / sl if sl < 0 else 99.0
    fi = np.diff(np.unwrap(np.angle(z))) * sr / (2 * np.pi)
    d["gl"] = 1200 * np.log2(np.median(fi[int(0.05 * sr):int(0.15 * sr)]) / np.median(fi[int(1.0 * sr):int(1.5 * sr)]))
    return d

def rel(rows):  # peak / RMS re mf
    m = rows["mf"]
    return {k: dict(v, pk=v["pk"] - m["pk"], rms=v["rms"] - m["rms"]) for k, v in rows.items()}

COLS = ["pk", "rms", "t1", "w1"] + ["a_" + b for b in BN] + ["s_" + b for b in BN] + ["c11", "t60", "gl"]
HDR = ["peak", "RMS", "t1ms", "w1ms"] + ["A" + b for b in BN] + ["S" + b for b in BN] + ["(1,1)", "T60", "glide"]

def table(title, rows):
    print(f"\n== {title}")
    print("  dyn " + "".join(f"{h:>9}" for h in HDR))
    for dn in DYNS:
        if dn in rows: print(f"  {dn:4s}" + "".join(f"{rows[dn][c]:9.2f}" if c in ("t1", "w1", "t60") else f"{rows[dn][c]:9.1f}" for c in COLS))

out = {}
for pitch, f11 in PITCH.items():
    for mic in ["cls", "Rm"]:
        rows = {}
        for dn in DYNS:
            fs = sorted(glob.glob(os.path.join(REF, f"{pitch}_Mall_{mic}_{dn}_*.wav")))
            if not fs: continue
            ds = [analyse(*load(p), f11) for p in fs]
            rows[dn] = {c: float(np.median([d[c] for d in ds])) for c in COLS}
            rows[dn]["n"] = len(ds)
        if "mf" in rows:
            rows = rel(rows); out[f"{pitch}_{mic}"] = rows
            table(f"recording {pitch} {mic} (median of the takes; peak/RMS re mf)", rows)
json.dump({"f11": PITCH, "dyn": DYNS, "metrics": COLS, "data": out}, open("analysis/dyn_targets.json", "w"), indent=1)
print("\nwrote analysis/dyn_targets.json")

for p in sys.argv[1:]:
    x, sr = load(p); rows = {}
    for k, dn in enumerate(DYNS):
        a = int((0.2 + 2.5 * k) * sr) - 100; rows[dn] = analyse(x[a:a + int(2.45 * sr)], sr, 114.85)
    table(f"synth {os.path.basename(p)} (peak/RMS re mf)", rel(rows))
