"""Early room response of the `_Rm_` recordings: deconvolve each room-mic take by the close-mic take of the same hit
(Wiener, 80 Hz–4 kHz), averaged over takes -> energy of the response in time bins and its strongest peaks
(delay, level relative to the direct peak). Numbers only; nothing of the recordings is written out.
Usage: python3 analysis/room_ir.py [NOTE DYN]   or   python3 analysis/room_ir.py --pair close.wav far.wav"""
import sys, os, glob, numpy as np
from scipy.io import wavfile
from scipy.signal import find_peaks

def load(p):
    sr, x = wavfile.read(p); x = x.astype(float)
    if x.ndim > 1: x = x.mean(1)
    return sr, x / (np.abs(x).max() + 1e-12)

def ir(c, r, sr, n=int(0.4 * 48000)):
    L = 1 << int(np.ceil(np.log2(len(c) + len(r))))
    C, R = np.fft.rfft(c, L), np.fft.rfft(r, L)
    f = np.fft.rfftfreq(L, 1 / sr)
    band = ((f > 80) & (f < 4000)).astype(float)
    H = R * np.conj(C) / (np.abs(C) ** 2 + 1e-3 * np.mean(np.abs(C) ** 2)) * band
    h = np.fft.irfft(H, L)
    h = np.roll(h, 2000)[: 2000 + n]  # keep a little negative time
    return h

def describe(h, sr, label):
    env = np.abs(h); i0 = int(np.argmax(env)); h = h[i0 - 50:]; env = np.abs(h); t0 = 50
    e = h ** 2; d = e[t0 - 24: t0 + 24].sum()
    bins = [(0.5, 5), (5, 15), (15, 30), (30, 60), (60, 120), (120, 250)]
    out = [f"{10*np.log10(e[t0+int(a*sr/1000): t0+int(b*sr/1000)].sum()/d+1e-12):6.1f}" for a, b in bins]
    print(f"{label:28s} energy rel. direct (dB) in ms bins {['%g-%g' % b for b in bins]}: {' '.join(out)}")
    pk, _ = find_peaks(env[t0 + int(0.001 * sr): t0 + int(0.12 * sr)], distance=int(0.0015 * sr))
    pk = pk + t0 + int(0.001 * sr)
    top = sorted(pk, key=lambda i: -env[i])[:8]
    print("   peaks (ms, dB):", "  ".join(f"{(i-t0)/sr*1000:5.1f} {20*np.log10(env[i]/env[t0]):5.1f}" for i in sorted(top)))

if __name__ == "__main__":
    if sys.argv[1:2] == ["--pair"]:
        sr, c = load(sys.argv[2]); _, r = load(sys.argv[3]); describe(ir(c, r, sr), sr, os.path.basename(sys.argv[3])); sys.exit()
    ref = open(os.path.join(os.path.dirname(__file__), "..", ".ref_dir")).read().strip()
    note, dyn = (sys.argv[1], sys.argv[2]) if len(sys.argv) > 2 else ("A#", "mf")
    hs = []
    for k in range(1, 9):
        cf = glob.glob(os.path.join(ref, f"{note}_Mall_cls_{dyn}_{k}*.wav")); rf = glob.glob(os.path.join(ref, f"{note}_Mall_Rm_{dyn}_{k}*.wav"))
        if not cf or not rf: continue
        sr, c = load(cf[0]); _, r = load(rf[0]); h = ir(c, r, sr)
        i0 = int(np.argmax(np.abs(h))); h = np.roll(h, 3000 - i0); hs.append(h / np.abs(h).max())
        describe(h, sr, f"{note} {dyn} take {k}")
    describe(np.mean(hs, 0), sr, f"{note} {dyn} mean of {len(hs)}")
