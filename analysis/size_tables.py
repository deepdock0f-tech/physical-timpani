"""Per-size physics for the 5-drum set (ROADMAP §4.1): for each size, the membrane tension, the mode frequencies and the
radiation loss γ_rad of every mode (m ≤ 12, n ≤ 6) at 6 pitches over the owner's range, from the zero-fit physical
air-loading model (airload_physical.py; kettle = 1.03 × hemisphere of radius a, as the 26" engine).

    .venv/bin/python analysis/size_tables.py            all sizes × pitches in parallel -> analysis/size_tables.json
    .venv/bin/python analysis/size_tables.py --one 32 87.3

Owner's ranges (2026-11-27): 32" D2–B♭2, 29" F2–D♭3, 26" A2–F3, 23" C3–A3, 20" E3–C4 (the (1,1) pitch).
"""
import json, sys, os, time, subprocess
import numpy as np
sys.path.insert(0, 'analysis')
import airload_physical as ap
KETTLE = 1.03; M_MAX, N_MAX = 12, 6
INCH = 0.0254
SIZES = {32: (73.42, 116.54), 29: (87.31, 138.59), 26: (110.0, 174.61), 23: (130.81, 220.0), 20: (164.81, 261.63)}
def radius(size): return {32: 0.406, 29: 0.368, 26: 0.330, 23: 0.292, 20: 0.254}[size]
def pitches(size):
    lo, hi = SIZES[size]; return list(np.geomspace(lo / 2 ** (1 / 12), hi * 2 ** (1 / 12), 6))

def tension_for(a, f11):
    T = ap.sigma * (2 * np.pi * f11 * a / 3.8317) ** 2 * 2.0
    for _ in range(4):
        r = ap.drum(a, T, kettle_factor=KETTLE, modes=[(1, 1)]); T *= (f11 / r[(1, 1)][0]) ** 2
    return T

def one(size, f11):
    a = radius(size); t0 = time.time(); T = tension_for(a, f11)
    modes = [(m, n) for m in range(M_MAX + 1) for n in range(1, N_MAX + 1)]
    r = ap.drum(a, T, kettle_factor=KETTLE, modes=modes)
    os.makedirs("analysis/size_rows", exist_ok=True)
    json.dump({"size": size, "a": a, "f11": f11, "T": T, "modes": {f"{m},{n}": [r[(m, n)][0], r[(m, n)][1]] for (m, n) in modes}},
              open(f"analysis/size_rows/{size}_{f11:.2f}.json", "w"))
    print(f'{size}" f11 {f11:7.2f} T {T:6.0f} N/m ({time.time() - t0:.0f} s)  ratios ' +
          " ".join(f"({m},1) {r[(m, 1)][0] / r[(1, 1)][0]:.3f}" for m in (2, 3, 4, 5)), flush=True)

if __name__ == "__main__":
    if len(sys.argv) > 3 and sys.argv[1] == "--one": one(int(sys.argv[2]), float(sys.argv[3])); sys.exit(0)
    jobs = [(s, f) for s in SIZES for f in pitches(s) if not os.path.exists(f"analysis/size_rows/{s}_{f:.2f}.json")]
    running = []
    for s, f in jobs:
        while len(running) >= 9:
            running = [p for p in running if p.poll() is None]; time.sleep(2)
        running.append(subprocess.Popen([sys.executable, __file__, "--one", str(s), str(f)]))
    for p in running: p.wait()
    out = {"kettle_factor": KETTLE, "m_max": M_MAX, "n_max": N_MAX, "sizes": {}}
    for s in SIZES:
        out["sizes"][str(s)] = {"a": radius(s), "range": SIZES[s], "rows": [json.load(open(f"analysis/size_rows/{s}_{f:.2f}.json")) for f in pitches(s)]}
    json.dump(out, open("analysis/size_tables.json", "w"), indent=1)
    print("wrote analysis/size_tables.json")
