"""How the sound changes from f to ff to fff: recordings vs a synth file (numbers only, nothing is saved).

    .venv/bin/python analysis/dyn_compare.py

Recordings: the owner's three close-mic takes G_Mall_cls_f_8-[2], ff_5-[2], fff_1-[2] (G, (1,1) ≈ 96.4 Hz) and the
median of the 8 A#_Mall_cls takes per dynamic ((1,1) ≈ 114.85 Hz). Synth: out/ab/U1.wav, strikes 3/4/5 (f/ff/fff).
For each: peak and RMS (0–0.5 s) re f; band shares in 0–30 ms and 30–300 ms; (1,1) share 0.1–0.6 s; T60 of (1,1);
(1,1) pitch at 0.05–0.15 s re 1.0–1.5 s (glide); first-peak time and width.
"""
import os, glob
import numpy as np
import scipy.io.wavfile as wf
from scipy.signal import butter, sosfiltfilt, hilbert

REF = open(".ref_dir").read().strip()
BANDS = [(40, 300), (300, 1000), (1000, 2500), (2500, 5000), (5000, 10000)]

def load(p):
    sr, x = wf.read(p); x = x.astype(np.float64)
    if x.ndim > 1: x = x.mean(axis=1)
    return x, sr

def onset(x):
    pk = np.abs(x).max(); return max(0, int(np.argmax(np.abs(x) > 0.1 * pk)) - 2)

def shares(x, sr, a, b):
    seg = x[int(a * sr):int(b * sr)]
    W = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 16)) ** 2; f = np.fft.rfftfreq(1 << 16, 1 / sr)
    tot = W[(f > 40) & (f < 20000)].sum()
    return [10 * np.log10(W[(f >= lo) & (f < hi)].sum() / tot) for lo, hi in BANDS]

def analyse(x, sr, f11):
    on = onset(x); y = x[on:]
    pk = np.abs(y).max(); rms = np.sqrt(np.mean(y[:int(0.5 * sr)] ** 2))
    s0 = shares(y, sr, 0.0, 0.03); s1 = shares(y, sr, 0.03, 0.3)
    seg = y[int(0.1 * sr):int(0.6 * sr)]
    W = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 17)) ** 2; f = np.fft.rfftfreq(1 << 17, 1 / sr)
    sh11 = 10 * np.log10(W[(f > f11 * 0.97) & (f < f11 * 1.03)].sum() / W[(f > 40) & (f < 10000)].sum())
    # (1,1) envelope and instantaneous frequency from a band-pass around f11
    sos = butter(4, [f11 * 0.9, f11 * 1.1], btype="band", fs=sr, output="sos")
    z = hilbert(sosfiltfilt(sos, y[:int(2.5 * sr)]))
    env = 20 * np.log10(np.abs(z) + 1e-12)
    t = np.arange(len(env)) / sr
    m = (t > 0.15) & (t < 1.5)
    slope = np.polyfit(t[m], env[m], 1)[0]; t60 = -60 / slope if slope < 0 else np.inf
    ph = np.unwrap(np.angle(z)); fi = np.diff(ph) * sr / (2 * np.pi)
    def fmean(a, b): return np.median(fi[int(a * sr):int(b * sr)])
    glide = 1200 * np.log2(fmean(0.05, 0.15) / fmean(1.0, 1.5))
    i = int(np.argmax(np.abs(y[:int(0.012 * sr)]))); a = np.abs(y[i])
    l = i
    while l > 0 and np.abs(y[l]) > 0.5 * a: l -= 1
    r = i
    while r < len(y) - 1 and np.abs(y[r]) > 0.5 * a: r += 1
    return dict(pk=20 * np.log10(pk), rms=20 * np.log10(rms), s0=s0, s1=s1, sh11=sh11, t60=t60, glide=glide,
                p_t=i / sr * 1e3, p_w=(r - l) / sr * 1e3)

def show(title, rows):
    print(f"\n== {title}")
    f0 = rows[0][1]
    print("  dyn   peak  RMS   | 0–30 ms: 40-300 300-1k 1-2.5k 2.5-5k 5-10k | 30–300 ms: same          | (1,1) sh  T60(1,1)  glide  1st peak ms / width")
    for name, d in rows:
        print(f"  {name:4s} {d['pk'] - f0['pk']:+5.1f} {d['rms'] - f0['rms']:+5.1f} | " + " ".join(f"{v:6.1f}" for v in d['s0']) + " | " +
              " ".join(f"{v:6.1f}" for v in d['s1']) + f" | {d['sh11']:6.1f}  {d['t60']:6.2f} s  {d['glide']:+5.1f}c  {d['p_t']:.2f} / {d['p_w']:.2f}")

g = [("f", "G_Mall_cls_f_8-[2].wav"), ("ff", "G_Mall_cls_ff_5-[2].wav"), ("fff", "G_Mall_cls_fff_1-[2].wav")]
rows = []
for n, fn in g:
    x, sr = load(os.path.join(REF, fn)); rows.append((n, analyse(x, sr, 96.4)))
show("recording G (the owner's 3 takes), peak/RMS re f", rows)

rows = []
for dyn in ["f", "ff", "fff"]:
    ds = [analyse(*load(p), 114.85) for p in sorted(glob.glob(os.path.join(REF, f"A#_Mall_cls_{dyn}_*.wav")))]
    med = {k: (np.median([d[k] for d in ds], axis=0) if k in ("s0", "s1") else np.median([d[k] for d in ds])) for k in ds[0]}
    rows.append((dyn, med))
show("recording A# (median of 8 takes), peak/RMS re f", rows)

x, sr = load("out/ab/U1.wav")
rows = []
for k, dyn in [(2, "f"), (3, "ff"), (4, "fff")]:
    a = int((0.2 + 2.5 * k) * sr) - 100; rows.append((dyn, analyse(x[a:a + int(2.45 * sr)], sr, 114.85)))
show("synth U1 (R3), peak/RMS re f", rows)
