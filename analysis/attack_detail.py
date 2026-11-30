"""Attack (first ~30 ms) of the reference recordings vs the synth, in detail. Numbers only (prints), no audio is saved.

    .venv/bin/python analysis/attack_detail.py <synth_fff.wav> [<synth_p.wav>]

For the close-mic mallet takes A#_Mall_cls_<dyn>_* (dyn = p, f, fff) in .ref_dir and for the given synth files:
  - clipping check: fraction of samples within 0.1 dB of the file's maximum, longest run of such samples
  - 2 ms windows from the onset to 30 ms: energy in bands (dB re the energy of the 0–30 ms window)
  - "roughness" in 1–8 kHz: spectral flatness (geometric/arithmetic mean of the power spectrum; 1 = noise, 0 = lines)
  - crest factor of the first 30 ms, and the first peak's shape (ratio of the peak's width at 90 % / at 50 %; a flattened
    peak — clipping or a saturating mechanism — gives a high ratio)
"""
import sys, os, glob
import numpy as np
import scipy.io.wavfile as wf

BANDS = [(40, 300), (300, 1000), (1000, 2500), (2500, 5000), (5000, 10000), (10000, 20000)]

def load(p):
    sr, x = wf.read(p)
    x = x.astype(np.float64)
    if x.ndim > 1: x = x.mean(axis=1)
    return x / (np.abs(x).max() + 1e-30), sr

def onset(x):
    return max(0, int(np.argmax(np.abs(x) > 0.1)) - 1)

def analyse(x, sr):
    on = onset(x)
    seg = x[on:on + int(0.030 * sr)]
    mx = np.abs(x).max()
    near = np.abs(x) >= mx * 10 ** (-0.1 / 20)
    run = 0; best = 0
    for v in near:
        run = run + 1 if v else 0; best = max(best, run)
    out = {"clip_frac": near.mean(), "clip_run": best}
    tot = (seg ** 2).sum()
    wins = []
    n2 = int(0.002 * sr)
    for k in range(15):
        w = seg[k * n2:(k + 1) * n2]
        if len(w) < n2: break
        W = np.abs(np.fft.rfft(w * np.hanning(len(w)), 4096)) ** 2
        f = np.fft.rfftfreq(4096, 1 / sr)
        sc = (w ** 2).sum() / (W.sum() + 1e-300)
        bands = [10 * np.log10(W[(f >= lo) & (f < hi)].sum() * sc / tot + 1e-30) for lo, hi in BANDS]
        m = (f >= 1000) & (f < 8000)
        flat = np.exp(np.mean(np.log(W[m] + 1e-30))) / (np.mean(W[m]) + 1e-30)
        wins.append((bands, flat))
    out["wins"] = wins
    out["crest"] = 20 * np.log10(np.abs(seg).max() / (np.sqrt(np.mean(seg ** 2)) + 1e-30))
    # first peak shape
    i = int(np.argmax(np.abs(seg[: int(0.012 * sr)])))
    sgn = np.sign(seg[i]); a = np.abs(seg[i])
    def width(th):
        l = i
        while l > 0 and sgn * seg[l] > th * a: l -= 1
        r = i
        while r < len(seg) - 1 and sgn * seg[r] > th * a: r += 1
        return (r - l) / sr * 1e3
    out["peak_w90_ms"], out["peak_w50_ms"] = width(0.9), width(0.5)
    out["peak_t_ms"] = i / sr * 1e3
    return out

def show(name, rs):
    print(f"\n== {name}  (n={len(rs)})")
    med = lambda k: np.median([r[k] for r in rs])
    print(f"  clipping: {100*med('clip_frac'):.3f}% of samples within 0.1 dB of max, longest run {med('clip_run'):.0f} samples")
    print(f"  crest (0-30 ms) {med('crest'):.1f} dB;  first peak at {med('peak_t_ms'):.2f} ms, width 90% {med('peak_w90_ms'):.2f} ms / 50% {med('peak_w50_ms'):.2f} ms")
    print("  window   " + "".join(f"{f'{lo}-{hi}':>12}" for lo, hi in BANDS) + "   flatness 1-8k")
    nw = min(len(r["wins"]) for r in rs)
    for k in range(nw):
        b = [np.median([r["wins"][k][0][j] for r in rs]) for j in range(len(BANDS))]
        fl = np.median([r["wins"][k][1] for r in rs])
        print(f"  {2*k:2d}-{2*k+2:2d} ms" + "".join(f"{v:12.1f}" for v in b) + f"   {fl:10.3f}")

ref = open(".ref_dir").read().strip()
# STICK=1: the stick (wood) recordings next to the mallet folder ("06 Timpani Sticks Hits  Samples"), "A#_Stick_Hit_Neu_*"
if os.environ.get("STICK"):
    ref = os.path.join(os.path.dirname(ref), "06 Timpani Sticks Hits  Samples"); pre = "A#_Stick_Hit_Neu_"
else:
    pre = "A#_Mall_cls_"
for dyn in os.environ.get("DYNS", "p f fff").split():
    files = sorted(glob.glob(os.path.join(ref, f"{pre}{dyn}_*.wav")))
    show(f"recording {pre}{dyn}", [analyse(*load(f)) for f in files])
for p in sys.argv[1:]:
    show(f"synth {os.path.basename(p)}", [analyse(*load(p))])
