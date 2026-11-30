#!/usr/bin/env python3
"""Write THIRD_PARTY_LICENSES.md from `cargo metadata` (all crates in Cargo.lock, so a superset of
what the macOS plug-in links). Run from the repository root: python3 tools/third_party_licenses.py"""
import json, subprocess
OWN = {"timpani_core", "phys_timpani", "xtask"}
m = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked"]))
rows = sorted((p["name"], p["version"], p.get("license") or "see crate", p.get("repository") or "")
              for p in m["packages"] if p["name"] not in OWN)
out = ["# Third-party licenses", "",
       "Physical Timpani is licensed under GPL-3.0-or-later (see LICENSE). It is built from the Rust crates",
       "below, each under its own license. Where a crate offers a choice (\"A OR B\"), it is used under a",
       "license compatible with GPL-3.0. The list covers every crate in Cargo.lock, including ones used",
       "only on other platforms or only at build time.", "",
       "The editor uses the default fonts bundled with egui (`epaint_default_fonts`): Ubuntu-Light",
       "(Ubuntu Font Licence 1.0), Hack (MIT, with the Bitstream Vera License for parts), Noto Emoji",
       "(SIL Open Font License 1.1) and Emoji Icon Font (MIT). The license texts are in that crate.", "",
       "VST is a registered trademark of Steinberg Media Technologies GmbH.", "",
       "| Crate | Version | License | Source |", "|---|---|---|---|"]
out += [f"| {n} | {v} | {l} | {r} |" for n, v, l, r in rows]
open("THIRD_PARTY_LICENSES.md", "w").write("\n".join(out) + "\n")
print(len(rows), "crates")
