"""Fit the undecided (class D) mallet coefficients and the speed of each dynamic to the 8 takes of every dynamic
(A# close mic), keeping every formula of the model as it is (modes, air, kettle, Berger, Hunt–Crossley contact).

    .venv/bin/python analysis/fit_mallet.py [--casc] [--gens N]     -> analysis/fit_mallet.json + table

Owner (2026-11-26): "文献から求められる式をベースにして、できるだけ参照音（の平均でもよい）に近づけるような計算式作れないのか？"
Free: Medium k_c (at δ = 1 mm), α, λ, mass (class D) and the mallet speed of p, mf, f, ff, fff (the velocity → speed
curve is class C; the owner asked for different levels: "pでこれは音が小さすぎる", "fもmfとの差がなくてちょっと小さい",
"ff、fffについては、ひとまずサンプルに合わせて問題ない").
Objective: Σ ((synth − median of the takes) / spread)², spread = half the range of the takes (with a floor), per metric
and dynamic, each metric judged on its own: first peak (time, width), peak/RMS crest, level re mf, band shares of the
attack (0–30 ms) and of 30–300 ms, (1,1) share, T60, glide. Level targets re mf follow the owner (p and f louder than
the recordings, see LEVEL), the rest are the recordings' medians. Nothing derived from the recordings is saved as audio.
"""
import os, sys, glob, json, subprocess, tempfile
import numpy as np
from multiprocessing import Pool
sys.path.insert(0, os.path.dirname(__file__))
from scipy.optimize import differential_evolution
import scipy.io.wavfile as wf

REF = open(".ref_dir").read().strip()
DYNS = ["p", "mf", "f", "ff", "fff"]
SR = 48000
BIN = "./target/release/fit_render"
# owner's levels re mf (dB, peak and RMS): recordings' p is "really pp" → +3 dB; f "too close to mf" → +3 dB (guesses
# of how much; ff and fff as recorded)
LEVEL = {"p": 3.0, "mf": 0.0, "f": 3.0, "ff": 0.0, "fff": 0.0}
if os.environ.get("FIT_LEVEL"): LEVEL = dict(zip(DYNS, map(float, os.environ["FIT_LEVEL"].split(","))))


from dyn_targets_lib import analyse, COLS  # noqa: E402

def ref_stats():
    st = {}
    for dn in DYNS:
        ds = []
        sh = int(os.environ.get("FIT_SHIFT", "0"))  # Hard +1 / Soft −1: judged against the next stronger / weaker dynamic
        rdn = DYNS[min(len(DYNS) - 1, max(0, DYNS.index(dn) + sh))]
        for p in sorted(glob.glob(os.path.join(os.environ.get("FIT_REF_DIR", REF), os.environ.get("FIT_PATTERN", "A#_Mall_cls_{dn}_*.wav").format(dn=rdn)))):
            sr, x = wf.read(p); x = x.astype(np.float64); x = x.mean(axis=1) if x.ndim > 1 else x
            d = analyse(x, sr, 114.85); d["crest"] = d["pk"] - d["rms"]; ds.append(d)
        st[dn] = ds
    mf_pk = np.median([d["pk"] for d in st["mf"]]); mf_rms = np.median([d["rms"] for d in st["mf"]])
    for dn in DYNS:
        for d in st[dn]: d["pk"] -= mf_pk; d["rms"] -= mf_rms
    return st

METRICS = ["pk", "rms", "crest", "t1", "w1", "a_300-1k", "a_1-2.5k", "a_2.5-5k", "a_5-10k", "s_300-1k", "s_1-2.5k", "s_2.5-5k", "c11", "t60", "gl", "hft", "hfpk"]
FLOOR = {"hft": 3.0, "pk": 1.5, "rms": 1.5, "crest": 1.0, "t1": 0.7, "w1": 0.25, "c11": 1.5, "t60": 0.25, "gl": 3.0}
# above 2.5 kHz the model has almost nothing at p–ff (−100 dB vs −60 dB): a gap no mallet value can close; it is shown
# in the table but left out of this fit (it would drag every other metric), and handled as its own problem
WEIGHT = {"a_2.5-5k": 0.0, "a_5-10k": 0.0, "s_2.5-5k": 0.0, "pk": 3.0, "rms": 3.0}
def set_weights():
    # module level, so the worker processes (spawned) use the same weights: they read the environment
    if os.environ.get("FIT_HFBANDS"):  # with the rim radiation the model reaches above 2.5 kHz: judge those bands too
        WEIGHT.update({"a_2.5-5k": 0.5, "s_2.5-5k": 0.5, "a_5-10k": 0.5})
    if os.environ.get("FIT_W"):  # e.g. "a_5-10k:2,hfpk:2"
        WEIGHT.update({k: float(v) for k, v in (kv.split(":") for kv in os.environ["FIT_W"].split(","))})
set_weights()

def targets(st):
    tg = {}
    for dn in DYNS:
        tg[dn] = {}
        for c in METRICS:
            v = np.array([d[c] for d in st[dn]])
            med = float(np.median(v)) + (LEVEL[dn] if c in ("pk", "rms") else 0.0)
            spr = max(FLOOR.get(c, 2.0), 0.5 * float(v.max() - v.min()))
            tg[dn][c] = (med, spr)
    return tg

SPEEDS = [0.94, 1.35, 2.83, 4.31, 9.0]  # the instrument's curve (v0.5) at the test velocities
def render(x, casc):
    if os.environ.get("FIT_BASE"):  # another mallet type: speeds fixed to the curve, x = [log10 k_c, α, λ, mass, log10 r_c]
        kc, al, lam, mass = 10 ** x[0], x[1], x[2], x[3]
        fd, path = tempfile.mkstemp(suffix=".f32"); os.close(fd)
        extra = os.environ["FIT_EXTRA"].split(",") + [os.environ["FIT_BASE"], f"{10 ** x[4]}"] + (os.environ["FIT_HFJ"].split(",") if os.environ.get("FIT_HFJ") else [])
        subprocess.run([BIN, path, f"{kc}", f"{al}", f"{lam}", f"{mass}"] + [f"{s}" for s in SPEEDS] + ["0"] + extra, check=True)
        return rows_of(path)
    kc, al, lam, mass = 10 ** x[0], x[1], x[2], x[3]
    sp = [10 ** v for v in x[4:9]]
    fd, path = tempfile.mkstemp(suffix=".f32"); os.close(fd)
    extra = [f"{x[9]}"] if len(x) > 9 else ["0"]
    if os.environ.get("FIT_LOSS"): extra += os.environ["FIT_LOSS"].split(",")  # gamma_int,gamma_int_f2,gamma_int_exp
    if os.environ.get("FIT_EXTRA"):
        extra = os.environ["FIT_EXTRA"].split(",")  # everything after casc (see fit_render)
        if len(x) > 9 and os.environ.get("FIT_MICZ_FREE"): extra[0] = f"{x[9]}"  # --micz with FIT_EXTRA: x[9] is the mic height
        elif len(x) > 9: extra = extra + [f"{10 ** x[9]}"] + (os.environ["FIT_TAIL"].split(",") if os.environ.get("FIT_TAIL") else [])  # --edge: log10 edge_gain is the 10th parameter; FIT_TAIL = contact_noise,noise_beta
    subprocess.run([BIN, path, f"{kc}", f"{al}", f"{lam}", f"{mass}"] + [f"{s}" for s in sp] + ["1" if casc else "0"] + extra, check=True)
    return rows_of(path)

def rows_of(path):
    y = np.fromfile(path, dtype=np.float32).astype(np.float64); os.remove(path)
    n = int(1.6 * SR); rows = {}
    for k, dn in enumerate(DYNS):
        d = analyse(y[k * n:(k + 1) * n], SR, 114.85); d["crest"] = d["pk"] - d["rms"]; rows[dn] = d
    for dn in DYNS:
        if dn != "mf": rows[dn]["pk"] -= rows["mf"]["pk"]; rows[dn]["rms"] -= rows["mf"]["rms"]
    rows["mf"]["pk"] = rows["mf"]["rms"] = 0.0
    return rows

def cost_rows(rows, tg):
    c = 0.0
    for dn in DYNS:
        for m in METRICS:
            med, spr = tg[dn][m]; v = rows[dn][m]
            if not np.isfinite(v): v = med + 10 * spr
            c += WEIGHT.get(m, 1.0) * ((v - med) / spr) ** 2
    return c

TG = None; CASC = os.environ.get("FIT_CASC") == "1"
def order_penalty(x):
    # the dynamics must be struck at clearly different speeds (at least 25 % apart, in order)
    if os.environ.get("FIT_BASE"): return 0.0
    sp = x[4:9]; return float(sum(max(0.0, np.log10(1.25) - (sp[k + 1] - sp[k])) ** 2 for k in range(4)) * 1e4)

def cost(x):
    global TG
    if TG is None: TG = targets(ref_stats())  # worker processes (spawn) build their own copy
    try: return cost_rows(render(x, CASC), TG) + order_penalty(x)
    except Exception: return 1e6

def table(rows, tg, title):
    print(f"\n== {title}  (synth / target; |z| > 2 marked *)")
    print("  dyn " + "".join(f"{m:>16}" for m in METRICS))
    for dn in DYNS:
        s = f"  {dn:4s}"
        for m in METRICS:
            med, spr = tg[dn][m]; v = rows[dn][m]; z = (v - med) / spr
            s += f"{v:7.1f}/{med:6.1f}{'*' if abs(z) > 2 else ' '} "
        print(s)

if __name__ == "__main__":
    if "--casc" in sys.argv: os.environ["FIT_CASC"] = "1"; CASC = True
    gens = int(sys.argv[sys.argv.index("--gens") + 1]) if "--gens" in sys.argv else 12
    st = ref_stats(); TG = targets(st)
    # bounds: log10 k_c, α, λ, mass, log10 speeds
    B = [(6.0, 8.5), (2.0, 4.5), (0.0, 1.0), (0.015, 0.08), (np.log10(0.1), np.log10(2.0)), (np.log10(0.4), np.log10(4.0)),
         (np.log10(1.0), np.log10(8.0)), (np.log10(2.0), np.log10(12.0)), (np.log10(3.0), np.log10(16.0))]
    if "--micz" in sys.argv: B.append((0.0, 0.3))
    if "--edge" in sys.argv: B.append((-3.5, -1.0))
    if "--hfbands" in sys.argv: os.environ["FIT_HFBANDS"] = "1"; set_weights()
    x_v3 = [7.0, 2.3, 0.5, 0.022, np.log10(0.45), np.log10(1.33), np.log10(3.9), np.log10(6.06), np.log10(9.0)] + ([0.0] if "--micz" in sys.argv else []) + ([-2.5] if "--edge" in sys.argv else [])
    if os.environ.get("FIT_X0"): x_v3 = [float(v) for v in os.environ["FIT_X0"].split(",")]
    if os.environ.get("FIT_BASE"):
        B = [(5.0, 10.0), (1.2, 4.0), (0.0, 1.5), (0.008, 0.06), (np.log10(0.002), np.log10(0.03))]
        x_v3 = [7.0, 1.5, 0.3, 0.018, np.log10(0.006)]
    r0 = render(x_v3, CASC); print(f"V3 cost {cost_rows(r0, TG):.1f}"); table(r0, TG, "V3 (start)")
    with Pool(8) as pool:
        res = differential_evolution(cost, B, x0=x_v3, maxiter=gens, popsize=6, tol=1e-3, seed=1, workers=pool.map,
                                     updating="deferred", polish=False, disp=True)
    x = res.x; r = render(x, CASC)
    if os.environ.get("FIT_BASE"): print(f"\n{os.environ['FIT_BASE']}: best cost {res.fun:.1f}: k_c {10 ** x[0]:.3g} (δ 1 mm), α {x[1]:.2f}, λ {x[2]:.2f}, mass {x[3] * 1e3:.1f} g, r_c {10 ** x[4] * 1e3:.1f} mm"); table(r, TG, "fitted"); sys.exit(0)
    print(f"\nbest cost {res.fun:.1f}: k_c {10 ** x[0]:.3g}, α {x[1]:.2f}, λ {x[2]:.2f}, mass {x[3] * 1e3:.1f} g, speeds " +
          " ".join(f"{dn} {10 ** v:.2f}" for dn, v in zip(DYNS, x[4:9])) + " m/s" + (f", 10th parameter {x[9]:.3f} (mic_z m, or log10 edge_gain)" if len(x) > 9 else ""))
    table(r, TG, "fitted")
    json.dump({"x": list(map(float, x)), "cost": float(res.fun), "casc": CASC, "rows": r, "targets": TG}, open(os.environ.get("FIT_OUT", "analysis/fit_mallet.json"), "w"), indent=1, default=float)
