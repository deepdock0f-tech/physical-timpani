"""Check the attack of synth files for odd components BEFORE the owner listens (owner, 2026-11-26: "音作ったら、こっちに
聞かせる前に、まずちゃんと成分チェックして、明らかに変な音混じってるならやり直して。").

    .venv/bin/python analysis/attack_check.py out/ab/X1.wav out/ab/X2.wav ...

Synth files: 5 strikes p, mf, f, ff, fff, 2.5 s apart from 0.2 s (variants / dyn_render), f11 114.85 (A#).
Reference: every take of A#_Mall_cls_<dyn> (numbers only, nothing saved). For each strike, in the first 40 ms:
  hf_pk    peak of the > 2.5 kHz envelope (1 ms RMS frames), dB re the strike's peak
  hf_t     time of that peak after the onset, ms
  hf_crest peak / median of the > 2.5 kHz envelope over 0–20 ms, dB (a click or burst stands out)
  hf_d10   fall of the > 2.5 kHz envelope from its peak to 10 ms later, dB (a stuck noise does not fall)
  flat     spectral flatness 2.5–10 kHz of 0–20 ms (1 = white noise, small = a few lines)
  step     change of hf_pk from the previous dynamic, dB
A metric is flagged when it falls outside the takes' range widened by the margins below:
  !! = odd (do not send): above the range for hf_pk, hf_t, hf_crest, flat, step (too much / too late / a click or burst /
       too noisy / a jump between dynamics), below the range for hf_t (peaks too early: owner 2026-11-26 "ちょっとバチっていう音する"),
       or below the range for hf_d10 (a noise that does not fall away)
  -- = short of the recordings (reported, not a reason to hold the file back); the shape of a strike that is short is not judged
"""
import os, sys, glob
import numpy as np
import scipy.io.wavfile as wf
from scipy.signal import butter, sosfiltfilt

REF = open(".ref_dir").read().strip()
DYNS = ["p", "mf", "f", "ff", "fff"]
MARGIN = {"hf_pk": 6.0, "hf_t": 3.0, "hf_crest": 4.0, "hf_d10": 6.0, "flat": 0.15, "step": 6.0}

def load(p):
    sr, x = wf.read(p); x = x.astype(np.float64)
    if x.ndim > 1: x = x.mean(axis=1)
    return x, sr

def metrics(x, sr):
    pk0 = np.abs(x).max(); on = max(0, int(np.argmax(np.abs(x) > 0.1 * pk0)) - 2)
    y = x[on:on + int(0.06 * sr)]; pk = np.abs(y).max()
    h = sosfiltfilt(butter(4, 2500, "high", fs=sr, output="sos"), x[max(0, on - 480):on + int(0.08 * sr)])[min(on, 480):]
    fr = int(0.001 * sr); n = int(0.04 * sr) // fr
    env = np.array([np.sqrt(np.mean(h[i * fr:(i + 1) * fr] ** 2)) + 1e-12 for i in range(n)])
    e = 20 * np.log10(env / pk)
    i = int(np.argmax(e))
    seg = h[:int(0.02 * sr)]
    W = np.abs(np.fft.rfft(seg * np.hanning(len(seg)), 1 << 14)) ** 2; f = np.fft.rfftfreq(1 << 14, 1 / sr)
    Wb = W[(f > 2500) & (f < 10000)] + 1e-30
    return {"hf_pk": e[i], "hf_t": float(i), "hf_crest": e[i] - np.median(e[:20]),
            "hf_d10": e[i] - e[min(i + 10, n - 1)], "flat": float(np.exp(np.mean(np.log(Wb))) / np.mean(Wb))}

ref = {}
# REF_SHIFT=+1 (Hard: judged against the next stronger dynamic of the recordings) or −1 (Soft: the next weaker one);
# there are no recordings of other felt mallets, so a mallet one step harder is taken to sound like one dynamic step up
SHIFT = int(os.environ.get("REF_SHIFT", "0"))
def ref_dn(dn): return DYNS[min(len(DYNS) - 1, max(0, DYNS.index(dn) + SHIFT))]
for dn in DYNS:
    ref[dn] = [metrics(*load(p)) for p in sorted(glob.glob(os.path.join(os.environ.get("REF_DIR", REF), os.environ.get("REF_PATTERN", "A#_Mall_cls_{dn}_*.wav").format(dn=ref_dn(dn)))))]
for k, dn in enumerate(DYNS):
    for j, m in enumerate(ref[dn]):
        m["step"] = m["hf_pk"] - np.median([r["hf_pk"] for r in ref[DYNS[k - 1]]]) if k > 0 else 0.0
KEYS = list(MARGIN)

def show(title, rows, flags=None):
    print(f"\n== {title}")
    print("  dyn " + "".join(f"{c:>11}" for c in KEYS))
    for k, dn in enumerate(DYNS):
        s = f"  {dn:4s}"
        for c in KEYS:
            v = rows[dn][c]; fl = flags and flags[dn][c]
            mk = fl if isinstance(fl, str) else ("  " if not fl else "!!")
            s += f"{v:9.2f}{mk}" if c == "flat" else f"{v:9.1f}{mk}"
        print(s)

lo = {dn: {c: min(m[c] for m in ref[dn]) - MARGIN[c] for c in KEYS} for dn in DYNS}
hi = {dn: {c: max(m[c] for m in ref[dn]) + MARGIN[c] for c in KEYS} for dn in DYNS}
show("recordings A# cls: median of the takes", {dn: {c: float(np.median([m[c] for m in ref[dn]])) for c in KEYS} for dn in DYNS})
show("allowed: lower end", lo); show("allowed: upper end", hi)
bad_any = False
for p in sys.argv[1:]:
    x, sr = load(p); rows = {}
    for k, dn in enumerate(DYNS):
        a = int((0.2 + 2.5 * k) * sr) - 100; rows[dn] = metrics(x[a:a + int(2.45 * sr)], sr)
    for k, dn in enumerate(DYNS): rows[dn]["step"] = rows[dn]["hf_pk"] - rows[DYNS[k - 1]]["hf_pk"] if k > 0 else 0.0
    def mark(dn, c):
        v = rows[dn][c]
        if c == "hf_d10": return "!!" if v < lo[dn][c] else ("  " if v <= hi[dn][c] else "  ")
        short = lambda d: rows[d]["hf_pk"] < lo[d]["hf_pk"]
        if c in ("hf_t", "hf_crest", "flat") and short(dn): return "  "  # too quiet to judge its shape
        if c == "step" and (short(dn) or DYNS.index(dn) == 0 or short(DYNS[DYNS.index(dn) - 1])):
            if c == "step" and DYNS.index(dn) > 0 and not short(dn) and v > hi[dn][c]: return "!!"  # jump out of a short one
            return "  "
        if v > hi[dn][c]: return "!!"
        if c == "hf_t" and v < lo[dn][c]: return "!!"  # the high part peaks too early (a slap where the takes build up later)
        if c == "hf_pk" and v < lo[dn][c]: return "--"
        return "  "
    flags = {dn: {c: mark(dn, c) for c in KEYS} for dn in DYNS}
    nb = sum(v == "!!" for d in flags.values() for v in d.values()); ns = sum(v == "--" for d in flags.values() for v in d.values())
    bad_any |= nb > 0
    show(f"synth {os.path.basename(p)}: {nb} odd, {ns} short{'  -> DO NOT SEND' if nb else '  -> ok to send'}", rows, flags)
sys.exit(1 if bad_any else 0)
