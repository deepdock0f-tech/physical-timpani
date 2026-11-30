"""analyse() shared by dyn_targets.py and fit_mallet.py (see dyn_targets.py for the metrics)."""
import os, sys, glob, json
import numpy as np
import scipy.io.wavfile as wf
from scipy.signal import butter, sosfiltfilt, hilbert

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
    # time of the peak of the > 2.5 kHz envelope in the first 40 ms (1 ms frames), ms, and its level re the peak, dB
    hh = sosfiltfilt(butter(4, 2500, "high", fs=sr, output="sos"), y[:int(0.06 * sr)]); fr = int(0.001 * sr)
    env = np.array([np.sqrt(np.mean(hh[k * fr:(k + 1) * fr] ** 2)) + 1e-12 for k in range(40)])
    d["hft"] = float(np.argmax(env)); d["hfpk"] = 20 * np.log10(env.max() / np.abs(y).max())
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


COLS = ["pk", "rms", "t1", "w1"] + ["a_" + b for b in BN] + ["s_" + b for b in BN] + ["c11", "t60", "gl"]
