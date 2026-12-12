<!-- DRAFT for the public repository. tools/export_public.sh puts this file at the top level.
     Replace every <...> before publishing. -->
# Physical Timpani

A physically modelled timpani for macOS. No samples: every stroke is computed from the
physics of the drumhead, the air in the kettle and the mallet.

**Status:** beta. macOS on Apple Silicon, VST3 instrument, tested in REAPER.
Free and open source (GPL-3.0, see [License](#license)). If it is useful to you, you can support it
with a small tip on [BOOTH](https://deepdock.booth.pm/items/9258507).

![Physical Timpani editor](docs/manual/gui_5drums.png)

## What it does

- Modal synthesis of a timpani head: Bessel modes with air loading, the air spring of the kettle,
  tension modulation at loud dynamics (Berger) and a nonlinear mallet contact (Hunt–Crossley).
- Each stroke hits a head that may still be ringing, so rolls and repeated notes come out of the
  same calculation instead of a set of round-robin samples.
- Five sizes (32", 29", 26", 23", 20"); one instance plays a set of 1 to 5 drums.
- Mallets: Soft, Medium, Hard, Wood. Strike position, left/right hand, hand damping and a cloth mute.
- Pedal mode (pitch from an automatable pedal parameter, like a real pedal timpani) or Simple
  mode (pitch from the note number).
- Rolls from a single held note, with per-stroke dynamics from CC11 and an optional closing stroke.
- Distance (1–10 m) changes the sound physically (near field to far field, air absorption,
  early reflections), not with an EQ.

## Demo: Nielsen, Symphony No. 4 "The Inextinguishable" – timpani duel

https://github.com/user-attachments/assets/93791e66-c264-476d-9b0b-2b55c05c9aca

Both timpani parts are played by Physical Timpani (no samples, no processing other than reverb).

## Requirements

| | |
|---|---|
| OS / CPU | macOS, Apple Silicon (M1 or later) |
| Format | VST3 instrument only (no AU, AAX, CLAP or standalone) |
| Host | Tested with REAPER. Other VST3 hosts may work but are untested |
| CPU | Heavier than a sample library: about 30 % of one core for one 26" drum on an M1 Max (built-in benchmark); larger drums need more. Several drums run on separate threads |

## Install

Download `Physical Timpani.zip` from [Releases](https://github.com/deepdock0f-tech/physical-timpani/releases) and follow [INSTALL.md](INSTALL.md).
The plug-in is **not signed with an Apple Developer ID**, so macOS asks you to confirm it once.
INSTALL.md shows how.

To build it yourself instead, see "Build from source" in INSTALL.md.

## Quick start

1. Insert *Physical Timpani* as an instrument on a track and rescan plug-ins if it is not listed.
2. Play any key from C2 (MIDI 36) upwards. In Pedal mode every key plays the drum's current
   pitch; change the pitch with the *Pedal* parameter (automate it in your host).
3. Keyswitches: C0 Soft, D0 Medium, E0 Hard, F0 Wood, C1 Roll. Note names use C4 = 60.

| CC | Function |
|---|---|
| 11 | Strength of roll strokes after the first (does not change output level) |
| 19 | Roll speed (1–127 = 6–24 strokes/s; 0 or unsent = automatic) |
| 20 | Strike position (0 towards the centre, 64 normal, 127 near the rim) |
| 21 | Hand (43–84 alternate, below = left, above = right) |
| 26 | Closing stroke accent (64 = none) |
| 64 | Damp: 63 or below stops the drum |

All CC numbers can be changed in the plug-in. The full manual is in
[docs/manual/manual_en.pdf](docs/manual/manual_en.pdf) (Japanese: [docs/manual/manual.pdf](docs/manual/manual.pdf)).

## Limitations

- macOS / Apple Silicon / VST3 only.
- No long reverb (Distance adds early reflections only); use your own reverb.
- No sympathetic resonance between drums.
- MIDI CC7 and CC10 are ignored; use the track's volume and pan.
- The physical model was checked against measured numbers (mode ratios, decay times, spectra),
  not tuned to match any one recording. How it sounds is for your ears to judge.

## How it was made

The model, its equations and every parameter with its source are documented in
[PHYSICS.md](PHYSICS.md); the design study is in [docs/DESIGN.md](docs/DESIGN.md) and the
history of decisions in [docs/DEVLOG.md](docs/DEVLOG.md) (Japanese).

No recordings are included in this repository or in the plug-in. Some third-party timpani
recordings were analysed privately to obtain **numbers only** (mode frequency ratios, decay
times, spectral measures), which serve as test targets in `src/targets.rs`.

Physical Timpani was developed together with Claude (Anthropic's AI, through Claude Code): Claude
wrote most of the code and the analysis scripts, and the author directed the work, made the
design decisions and did all the listening tests. The banner image in the editor was generated
with ChatGPT.

## License

GPL-3.0-or-later — see [LICENSE](LICENSE). You may use, share and modify it, and you may use the
sound in any music, commercial or not; modified versions you distribute must stay under the GPL
with their source code.
Third-party Rust crates keep their own licenses (all permissive: MIT, Apache-2.0, ISC, BSD,
Zlib and similar); the GUI uses the default fonts bundled with egui. See
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

VST is a registered trademark of Steinberg Media Technologies GmbH.
This project is not affiliated with Steinberg, Apple or Cockos (REAPER).

## Support

Bug reports and questions: [GitHub Issues](https://github.com/deepdock0f-tech/physical-timpani/issues). This is a one-person hobby project, so replies
may take a while.
Tips: [support item on BOOTH](https://deepdock.booth.pm/items/9258507). Buying it is a thank-you;
the plug-in itself stays free here, and a tip does not come with support or feature guarantees.
