// Physical Timpani user manual (English source; the Japanese original is manual.typ)
// Build the PDF: typst compile docs/manual/manual_en.typ docs/manual/manual_en.pdf
// Keep this file in step with manual.typ: change both in the same commit.

#let version = "0.7.9"
#let date = "29 November 2026"

#set document(title: "Physical Timpani User Manual", author: "Physical Timpani")
#set text(lang: "en", font: ("Helvetica Neue", "Helvetica", "DejaVu Sans"), size: 10pt)
#set page(paper: "a4", margin: (x: 22mm, top: 22mm, bottom: 24mm),
  numbering: "1",
  footer: context {
    if counter(page).get().first() > 1 [
      #set text(size: 8pt, fill: luma(110))
      Physical Timpani v#version User Manual #h(1fr) #counter(page).display()
    ]
  })
#set par(justify: true, leading: 0.7em, first-line-indent: 0pt, spacing: 1.1em)
#set heading(numbering: "1.1")
#show heading.where(level: 1): it => block(above: 2.2em, below: 1em, sticky: true, text(size: 16pt, it))
#show figure: set block(breakable: false)
#show table: it => block(breakable: false, it)
#show heading.where(level: 2): it => block(above: 1.6em, below: 0.8em, sticky: true, text(size: 12pt, it))
#show heading.where(level: 3): it => block(above: 1.3em, below: 0.6em, sticky: true, text(size: 10.5pt, it))
#show raw.where(block: true): it => block(fill: luma(244), inset: 8pt, radius: 3pt, width: 100%, text(size: 8.5pt, it))
#show raw.where(block: false): it => text(size: 9pt, it)
#set table(stroke: 0.5pt + luma(170), inset: (x: 6pt, y: 5pt))
#show table.cell.where(y: 0): set text(weight: "bold")
#set table(fill: (x, y) => if y == 0 { luma(232) })

#let note(body) = block(fill: rgb("#f3efe6"), inset: 9pt, radius: 3pt, width: 100%, stroke: (left: 2.5pt + rgb("#b08a4a")), body)
#let ks(s) = box(stroke: 0.5pt + luma(120), inset: (x: 3pt, y: 1.5pt), radius: 2pt, text(size: 9pt, s))

// ---------------------------------------------------------------- cover
#page(numbering: none, footer: none)[
  #v(55mm)
  #text(size: 30pt, weight: "bold")[Physical Timpani]
  #v(4mm)
  #text(size: 16pt)[User Manual]
  #v(10mm)
  #line(length: 60%, stroke: 1pt + rgb("#b08a4a"))
  #v(6mm)
  #text(size: 11pt)[
    Timpani instrument based on a physical model (modal synthesis) \
    VST3 instrument (macOS / Apple Silicon)
  ]
  #v(1fr)
  #text(size: 10pt)[
    Version: v#version \
    #date
  ]
]

#outline(title: "Contents", indent: auto, depth: 2)

// ---------------------------------------------------------------- 1
= Introduction

== About this instrument
Physical Timpani makes its sound without any recordings (samples). It computes the physics of the drumhead, the air inside the kettle and the mallet.
For every stroke it calculates the vibration of the head (many vibration modes), the contact between mallet and head, and the change of tension when the head is struck hard.
A stroke therefore hits a head that may still be vibrating from the previous one, even at the same velocity (rolls come out of the same calculation).

- Sizes: five, 32, 29, 26, 23 and 20 inches
- One plug-in plays a set of 1 to 5 drums (the same size may be used more than once)
- Mallets: Soft (soft felt), Medium, Hard, Wood
- Output: one stereo pair (all drums together; each drum has its own left–right position)

== Requirements
#table(columns: (auto, 1fr),
  [Item], [Details],
  [OS / CPU], [macOS, Apple Silicon],
  [Format], [VST3 instrument only (no AU, AAX or standalone)],
  [Host], [Tested with REAPER],
  [Build], [Rust 1.88 or newer, Xcode command line tools],
)

== Conventions
- Note names use C4 = 60 (the REAPER default): C2 = 36, C1 = 24, C0 = 12.
- "CC11" means MIDI control change number 11. Every CC number can be changed in the settings (@sec-cc); this manual uses the default numbers.
- Names of controls and parameters are written as they appear in the plug-in (e.g. "Dynamic range").

// ---------------------------------------------------------------- 2
= Installation <sec-install>

== Automatic build and install
+ Double-click `build_and_install.command` in the source folder in Finder.
  If macOS refuses to open it ("developer cannot be verified"), open Terminal, type `zsh` and a space, drag the file into the window and press Enter.
+ A Terminal window opens and does the following:
  - checks that Rust (`cargo`) is installed and updates it with `rustup update stable` if it is older than 1.88
  - if the Xcode command line tools are missing, starts their installation and stops (run the file again afterwards)
  - builds with `cargo xtask bundle phys_timpani --release` (the first build also downloads the dependencies and takes a while)
  - copies the resulting `Physical Timpani.vst3` to `~/Library/Audio/Plug-Ins/VST3/` (replacing an older copy of the same plug-in) and gives it a local (ad-hoc) signature
+ When it says it has finished, press any key to close the window.
+ Restart REAPER (always restart it if it was running while the plug-in was replaced).

If Rust is not installed, do steps 1 and 2 of the next section first.

== Manual build
+ Install the Xcode command line tools (skip if already installed)
  ```
  xcode-select --install
  ```
+ Install Rust (the official installer; press Enter to accept the defaults)
  ```
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  source "$HOME/.cargo/env"
  ```
+ Go to the source folder and build
  ```
  cd ~/Projects/timpani        # where the source is
  cargo xtask bundle phys_timpani --release
  ```
  On success you get `target/bundled/Physical Timpani.vst3`.
+ Copy it to the VST3 folder
  ```
  mkdir -p ~/Library/Audio/Plug-Ins/VST3
  cp -R "target/bundled/Physical Timpani.vst3" ~/Library/Audio/Plug-Ins/VST3/
  ```

== Installing on your other Macs (without building)
Every run of `build_and_install.command` also makes `Physical Timpani.zip` in the `dist/` folder of the source folder.
It holds an ad-hoc signed `Physical Timpani.vst3` and `install.command`. There is no Apple Developer ID signature,
so this is for testing on your own Macs (anyone else would see the same warning on their Mac).
+ Copy the zip to the other Mac (AirDrop, USB drive, cloud storage, ...) and double-click it to unpack it.
+ Double-click `install.command` in the unpacked folder. It removes the "downloaded from the internet" mark (quarantine attribute),
  copies the plug-in to `~/Library/Audio/Plug-Ins/VST3/` and signs it again on that Mac.
+ Restart REAPER (and press "Re-scan" on a Mac where it is installed for the first time).

If macOS refuses to open `install.command` itself ("cannot be opened", "developer cannot be verified"), open Terminal,
type `zsh` followed by one space, drag `install.command` into the window and press Enter (you can always do it this way).
```
zsh ~/Downloads/Physical\ Timpani/install.command    # dragging gives a line like this
```
If you copied the VST3 directly (not the zip) and macOS says it will move it to the Trash because it cannot be verified,
put `install.command` next to it and run it, or run in Terminal:
```
xattr -dr com.apple.quarantine ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
codesign --force --deep -s - ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
```
The build is for Apple Silicon Macs; it does not load on Intel Macs.

== Loading in REAPER
+ In "Options → Preferences → Plug-ins → VST", press "Re-scan" (only after a new installation).
+ Insert "Physical Timpani" (VST3, instrument) in a track's FX chain.
+ Arm the track for MIDI input, or place a MIDI item and play it.

If the plug-in does not load, run the following in Terminal and re-scan (this re-signs your own build):
```
codesign --force --deep -s - ~/Library/Audio/Plug-Ins/VST3/"Physical Timpani.vst3"
```

== Updating and removing
- *Update*: repeat the same steps with the new source and restart REAPER. Settings saved in your projects are loaded as before.
- *Remove*: delete `~/Library/Audio/Plug-Ins/VST3/Physical Timpani.vst3`.

// ---------------------------------------------------------------- 3
= Getting started

Right after insertion the plug-in is one 26-inch drum, Pedal mode, Medium mallets, tuned to A2.

+ Play any key from C2 (36) upwards. Every key plays the same pitch (A2). The velocity is how hard the drum is struck.
+ To change the pitch, turn the Pedal knob in the Drums row of the editor, or automate the parameter "Pedal".
+ Choose the mallets with the "Mallet" buttons, or with the keyswitches #ks[C0] Soft, #ks[D0] Medium, #ks[E0] Hard, #ks[F0] Wood.
+ For a roll, hold #ks[C1] (velocity below 40) and hold a strike key. The roll lasts as long as the note. Change the strength of the later strokes with CC11.

#note[
  As on a real timpano, the pitch is set by the head's tension (the pedal).
  In Pedal mode the keys only choose which drum is struck, not the pitch (@sec-pitch).
]

// ---------------------------------------------------------------- 4
#pagebreak(weak: true)
= The editor

#figure(
  image("gui_5drums.png", width: 88%),
  caption: [The editor (five drums)],
)

From top to bottom the editor has "Playing" (playing settings shared by all drums), "Drums" (settings for each drum) and "More settings" (further settings, folded).

== Using the knobs
- Drag up or down to change the value. Hold Shift for fine steps.
- Double-click to return to the default.
- The current value is shown under the knob.

== Playing
#table(columns: (auto, 1fr),
  [Control], [Function],
  [Mallet], [Soft, Medium, Hard, Wood. Whichever was used last, these buttons or the keyswitches (@sec-mallet), applies],
  [Position], [Strike position (@sec-position). Same as CC20],
  [Hand], [Left / right hand (@sec-position). Same as CC21],
  [Roll speed], [Roll speed (@sec-roll). Fully left is auto. Same as CC19],
  [Roll dyn.], [Strength of the second and later roll strokes (@sec-roll). Same as CC11],
  [Distance], [Distance to the listening position (@sec-distance). "lowers level" below it also lowers the level with distance],
  [Dyn. range], [Level range between the softest and the loudest stroke (@sec-dynrange)],
  [Output], [Output level (−24 to +12 dB)],
)

For controls that exist both as a parameter and as a CC (Position, Hand, Roll speed, Roll dyn.), whichever was moved last applies.

== Drums
#table(columns: (auto, 1fr),
  [Control], [Function],
  [Number], [Number of drums (1–5). Pressing it sets sizes, key ranges, pans and pedals to the default set for that number (@sec-multi)],
  [Mode], [Pedal (pitch from the pedal) or Simple (pitch from the note number) (@sec-pitch)],
  [Layout], [How the drums stand. German (small drums on the player's left, i.e. on the right seen from the audience) or American (small drums on the player's right, i.e. on the left seen from the audience). Hover over a button to see this description],
  [Reset pans], [Puts every drum back at its layout position],
  [Reset pedals], [Sets every pedal to the semitone in the middle of its drum's range],
  [Size], [Drum size (32", 29", 26", 23", 20")],
  [Pan], [Offset from the position given by the layout (±3 m). "layout" in the middle means no offset],
  [Pedal], [The drum's pitch. The knob moves in semitones (enter cents on the parameter)],
  [Keys (low – high)], [The keys this drum answers to, chosen from drop-down lists. Shown in red when they overlap another drum's],
  [MIDI ch], [The drum's MIDI channel (used to route keys where ranges overlap)],
  [Reset ranges], [Sets every drum's key range back to its size's default],
)

== More settings
Opening "More settings" shows:

#table(columns: (auto, 1fr),
  [Control], [Function],
  [Pedal speed], [Time the pitch takes to follow a pedal change (0–1000 ms, default 40 ms)],
  [Simple retune], [Time to move to a new pitch in Simple mode (0–300 ms, default 0 = immediately)],
  [Cloth mute], [A cloth placed on the head (0–1, default 0)],
  [Hand mute], [A hand resting on the head (0–1, default 0)],
  [Left hand], [Strength of the left hand (0.70–1.00, default 0.92) (@sec-position)],
  [Humanize], [Variation from stroke to stroke (0–1, default 0.35)],
  [Accent range], [Range of the closing stroke's accent (0–80, default 40) (@sec-roll)],
  [Roll KS momentary below vel], [Below this velocity the roll keyswitch acts only while held (default 40)],
  [CC roll dynamics etc.], [The CC numbers (@sec-cc)],
)

The bottom line of the editor lists the keyswitches and the Damp controller.

// ---------------------------------------------------------------- 5
#pagebreak(weak: true)
= Playing

== Pitch: Pedal mode and Simple mode <sec-pitch>

=== Pedal mode (default)
As on a real timpano, each drum's pitch is set by its pedal.

- The pitch comes from the parameters "Pedal" (drum 1) and "Pedal 2" to "Pedal 5" (drums 2–5). The value is shown as a note name and cents, such as "A2 +3c"; in the parameter's text field you can type "A2", "Bb2", "F\#3", "A2 +3c" and so on.
- Keys from C2 (36) upwards are strike keys. With one drum, every key plays the same pitch. With several drums, the key chooses the drum (@sec-routing).
- Automating the pedal changes the pitch even while the drum rings (glissando). How fast it follows is "Pedal speed".
- A pedal reaches the range of its drum's size plus one semitone each way (@tbl-sizes). A value outside that stops at the limit, and the editor shows the pitch actually played in red, such as "D2 → E2".

=== Simple mode
The note number sets the pitch. Each key tunes the drum to its pitch and then strikes it.
The time to move to the new pitch is "Simple retune" (default 0 = immediately). Keys beyond the drum's range plus one semitone each way play the limit.

#figure(
  table(columns: (auto, auto, auto, auto),
    [Size], [Range], [Pedal limits], [Default key range (five drums)],
    [32"], [D2–B♭2], [C\#2–B2], [D2–G2],
    [29"], [F2–D♭3], [E2–D3], [G\#2–B2],
    [26"], [A2–F3], [G\#2–F\#3], [C3–D3],
    [23"], [C3–A3], [B2–B♭3], [D\#3–F\#3],
    [20"], [E3–C4], [D\#3–C\#4], [G3–C4],
  ),
  caption: [Ranges of the sizes],
) <tbl-sizes>

The default key ranges are the sizes' ranges with each overlap split in the middle (@sec-routing).

== Velocity
The velocity is turned into the speed at which the mallet meets the head. It changes not only the level but also the contact time and the tension change of hard strokes, so the sound changes with the strength.
A rough guide to the dynamics:

#table(columns: 8,
  [Dynamic], [ppp], [pp], [p], [mf], [f], [ff], [fff],
  [Velocity], [10], [25], [40], [70], [90], [110], [120],
)
Velocities of 120 and above all play at fff.

A stroke that comes 0.3 s or more after the previous one starts again with the right hand (so does a single stroke after a roll).

== Mallets <sec-mallet>
#table(columns: (auto, auto, 1fr),
  [Keyswitch], [Mallet], [Notes],
  [#ks[C0] (12)], [Soft], [Soft felt],
  [#ks[D0] (14)], [Medium], [Default],
  [#ks[E0] (16)], [Hard], [],
  [#ks[F0] (17)], [Wood], [Wooden sticks],
)
Keyswitches lie below C2 and make no sound. They apply to all drums. Whichever was used last, the keyswitches or the "Mallet" buttons, applies.

== Rolls <sec-roll>
One note becomes a roll as long as the note.

- *Switching on*: keyswitch #ks[C1] (24). Pressed with a velocity below 40 it acts only while held; pressed with 40 or more, each press toggles the roll on or off (the threshold is "Roll KS momentary below vel").
- *Start*: a strike key pressed while the roll is on starts a roll. If the roll is switched on while a note is already held, the roll starts at that moment.
- *Strength*: the first stroke uses the note's velocity. The second and later strokes use the value of CC11 (or of the parameter "Roll dynamics", whichever was moved last) as the velocity of each stroke. CC11 does not change the output level. Draw crescendos and diminuendos with CC11.
- *Speed*: CC19 (1–127 = 6 to 24 strokes/s, 0 = automatic) or the parameter "Roll speed" (fully down = auto). When neither is sent, or CC19 is 0, or Roll speed is auto, the speed follows the CC11 strength (9 strokes/s when soft, 16 strokes/s when loud). The intervals vary a little with Humanize.
- *Ending*:
  - Switching the roll off while the note is still held (releasing #ks[C1], or pressing it again when toggled) plays one closing stroke and ends the roll.
  - If the note ends while the roll is on, the roll stops without a closing stroke (the head keeps ringing).
- *Strength of the closing stroke*: the CC11 value plus an accent from CC26. CC26 64 = no accent, 127 = +40, 0 = −40 (the range is "Accent range"). The closing stroke hits a vibrating head with a small preparatory motion, so it never gets the rough component of strokes harder than ff (velocity about 111 and above).

#note[
  When releasing the roll keyswitch and ending the note fall on the same instant, the note end is processed first (@sec-order).
  For a closing stroke, release the keyswitch slightly before the end of the note.
]

== Strike position and hands <sec-position>
- *Strike position* (CC20, parameter "Strike position"): 0 = towards the centre (30 % of the radius), 64 = normal beating spot (75 %), 127 = near the rim (95 %). The value is shown as a fraction of the radius, such as "r/a 0.75".
- *Hands* (CC21, parameter "Hand"): 43–84 = alternate automatically, below 43 = left hand only, above 84 = right hand only.
  The left hand strikes slightly off the right hand's spot and a little slower ("Left hand", default 0.92, about 5 %).
- *Humanize*: small variations of mallet speed (±8 % × Humanize), strike position and roll intervals from stroke to stroke. 0 makes every stroke the same.

== Damping and mutes
- *Damp* (CC64): 63 or below puts a hand on the head and stops the sound; 64 or above lifts it. If CC64 is never sent, the drums are not damped. It applies to all drums. The CC number is set with "CC damp".
- *Hand mute*: a hand resting on the head, 0–1. Can be automated (treated as 1 while Damp is on).
- *Cloth mute*: a cloth on the head, 0–1.

// ---------------------------------------------------------------- 6
#pagebreak(weak: true)
= Sets of several drums <sec-multi>

== Number and sizes
Choose the number of drums (1–5) with "Number" in the editor. Each button sets the following sizes (afterwards each drum's "Size" can be changed; the same size can be used more than once).

#table(columns: (auto, 1fr),
  [Drums], [Sizes (from drum 1)],
  [1], [26"],
  [2], [29", 26"],
  [3], [29", 26", 23"],
  [4], [32", 29", 26", 23"],
  [5], [32", 29", 26", 23", 20"],
)
Pressing "Number" also resets the key ranges to the sizes' defaults, the pans to the layout positions and the pedals to the semitone in the middle of each drum's range.

When the number or the sizes change, the new drums are computed in the background and take over after about a second. Until then the previous drums keep playing.

== Routing of keys <sec-routing>
With several drums, a strike key goes to one drum only, chosen in this order. The rule is the same on every MIDI channel.

+ If the key lies in one drum's key range (Keys low – high), it goes to that drum.
+ A key in overlapping ranges goes to the drum whose MIDI channel is the note's channel; if there is none, to the lower-numbered drum.
+ A key outside every range goes to the drum on the note's MIDI channel; if there is none, to the drum with the nearest range.

In Pedal mode the key only chooses the drum; the pitch is that drum's pedal. In Simple mode the key sets both the drum and the pitch.
Keyswitches, CCs and the roll state are shared by all drums. A note-off goes to the drum that received the note.

With one drum, every strike key on every channel plays that drum.

#note[
  Drums whose key ranges overlap are shown in red. Overlaps still work, but a key may reach a drum you did not intend,
  so choose ranges that do not overlap, or press "Reset ranges" to return to the defaults.
]

== Pedals
Each drum has one pedal ("Pedal" = drum 1, "Pedal 2" to "Pedal 5" = drums 2–5). Draw them as automation in the host, one per drum.

== Layout and pan
- "Layout" sets how the drums stand. German: the small drums on the player's left hand and the large ones on the right, so seen from the audience the small drums are on the right. American: the other way round, the large drums on the player's left as on a piano, so seen from the audience the small drums are on the left. The drums are placed in order of size, about 0.85 m apart.
- Each drum's "Pan" is an offset from that position (±3 m). "Reset pans" removes all offsets.
- The stereo spread follows the angle at which the drums are seen from the listening position: the closer the Distance, the wider the difference between drums; the farther, the narrower ("close mic" counts as 1 m).
- MIDI CC10 (pan) is not used. Set the position of the whole set with the track's pan in the host.
- Sympathetic resonance between drums (an unstruck drum ringing along) is not computed.

// ---------------------------------------------------------------- 7
= Distance and level

== Distance <sec-distance>
Sets the distance to the listening (microphone) position, 0 to 10 m.

- At the bottom (below 0.2 m), "close mic" is a microphone close to the head.
- Moving away, the parts of the sound heard only near the head fade, leaving the sound radiated into the distance. High frequencies are also absorbed by the air in proportion to the distance.
- From 0.2 m on, early reflections from the floor, walls and ceiling of a stage (20 m wide, 15 m deep, 12 m high, drums 1.5 m in front of the back wall) are added, up to three reflections. There is no long reverberation; use a reverb with it.
- With "lowers level" (parameter "Distance lowers level", default off) the level also falls as 1/distance. With it off, the level stays about the same and only the sound and the reflections change.

== Dynamic range <sec-dynrange>
Sets the level difference (dB) between velocity 1 and velocity 127. It is meant for matching the range of other instruments: the sound does not change, only the level of each stroke.

- Range 20–69 dB. At the top, "natural (69 dB)" is the range of the physical model as it is.
- Velocity 127 keeps its level and softer strokes are raised. The shape of the level-versus-velocity curve is kept and scaled in dB.
- The level is measured as the RMS over the first 0.5 s after a stroke.

== Output
The output level (−24 to +12 dB, default 0 dB). It does not change the sound.

// ---------------------------------------------------------------- 8
#pagebreak(weak: true)
= MIDI quick reference

== Keyswitches
#table(columns: (auto, auto, 1fr),
  [Key], [Note number], [Function],
  [#ks[C0]], [12], [Soft],
  [#ks[D0]], [14], [Medium],
  [#ks[E0]], [16], [Hard],
  [#ks[F0]], [17], [Wood],
  [#ks[C1]], [24], [Roll (velocity below 40: only while held; 40 or above: each press toggles)],
  [C2 and up], [36–], [Strike keys],
)
Other keys below C2 do nothing.

== Control changes <sec-cc>
#table(columns: (auto, auto, 1fr),
  [CC], [Setting for its number], [Function],
  [CC11], [CC roll dynamics], [Strength of the second and later roll strokes (used as velocity). Does not change the output level],
  [CC19], [CC roll speed], [Roll speed (1–127 = 6 to 24 strokes/s). 0, or never sent, = automatic],
  [CC20], [CC strike position], [Strike position (0 towards the centre, 64 normal, 127 near the rim)],
  [CC21], [CC hand], [Hands (43–84 alternate, below left, above right)],
  [CC26], [CC closing accent], [Accent of the closing stroke (64 = none, 0 = −40, 127 = +40)],
  [CC64], [CC damp (63 or below)], [Damp (63 or below stops the sound, 64 or above lifts the hand)],
)
CCs apply to all drums. The CC numbers are set in "More settings".

== Order of events at the same time <sec-order>
MIDI events at the same instant are processed in this order:

+ CC
+ note-off of a strike key
+ keyswitch
+ note-on of a strike key

So a CC or a keyswitch (mallet change, roll on) placed at the same time as a note already applies to that note.
Releasing the roll keyswitch at the same instant as the note ends, however, processes the note end first, and no closing stroke is played.

// ---------------------------------------------------------------- 9
#pagebreak(weak: true)
= Parameter list

These are the names shown in the host's generic parameter view and in automation. "Automatable" says whether the host can automate it.

#table(columns: (auto, auto, auto, auto),
  [Name], [Range], [Default], [Automatable],
  [Mode], [Pedal (main) / Simple (note = pitch)], [Pedal], [yes],
  [Number of drums], [1–5], [1], [no],
  [Pan layout], [German / American], [German], [no],
  [Drum 1–5 size], [32 / 29 / 26 / 23 / 20 inch], [26, 29, 23, 32, 20 \*], [no],
  [Drum 1–5 low / high], [auto, C2–C5], [auto (from the size)], [no],
  [Drum 1–5 MIDI channel], [1–16], [the drum's number], [no],
  [Drum 1–5 pan], [−3 to +3 m (layout = 0)], [layout], [yes],
  [Pedal, Pedal 2–5], [C2–D4 (stops at the drum's limits)], [A2, G2, D3, E2, G3 \*], [yes],
  [Pedal speed], [0–1000 ms], [40 ms], [yes],
  [Simple retune], [0–300 ms], [0 ms], [yes],
  [Mallet], [Soft felt / Medium / Hard / Wood], [Medium], [yes],
  [Strike position], [r/a 0.30–0.95], [r/a 0.75], [yes],
  [Hand], [Left / Auto (alternate) / Right], [Auto], [yes],
  [Cloth mute], [0–1], [0], [yes],
  [Hand mute], [0–1], [0], [yes],
  [Output], [−24 to +12 dB], [0 dB], [yes],
  [Left hand strength], [0.70–1.00], [0.92], [yes],
  [Humanize], [0–1], [0.35], [yes],
  [Roll speed], [auto, 6–24 /s], [auto], [yes],
  [Roll dynamics], [1–127], [100], [yes],
  [Dynamic range], [20–69 dB], [natural (69 dB)], [yes],
  [Distance], [close mic, 0.2–10 m], [close mic], [yes],
  [Distance lowers level], [on / off], [off], [yes],
  [CC roll dynamics etc. (6)], [0–127], [11, 19, 20, 21, 26, 64], [no],
  [Roll KS momentary below vel], [1–127], [40], [no],
  [Closing accent range], [0–80], [40], [no],
)
\* Values right after insertion. Pressing "Number" in the editor sets the sizes and pedals of that set (@sec-multi).

// ---------------------------------------------------------------- 10
= CPU load

Each drum computes many vibration modes of the head at every sample, so the plug-in uses more CPU than a typical sample library.

- With several drums, each drum is computed on its own thread in parallel. More drums do not pile up on one core, but the total load grows with the number of drums.
- If you hear dropouts (clicks), increase the audio buffer size (256 samples or more). REAPER's normal offline render does not drop out for lack of processing time.
- Starting the plug-in and changing the sample rate take a little under a second while tables are computed.

// ---------------------------------------------------------------- 11
= Limitations

- macOS (Apple Silicon) VST3 only.
- You build and install it yourself (@sec-install).
- No long reverberation (Distance adds early reflections only). Use a reverb with it.
- Sympathetic resonance between drums is not computed.
- MIDI CC10 (pan) and CC7 (volume) are not used. Use the track's pan and volume.

// ---------------------------------------------------------------- 12
= Troubleshooting

#table(columns: (36%, 1fr),
  [Problem], [What to check],
  [On another Mac, macOS says it will move the plug-in to the Trash], [Use `dist/Physical Timpani.zip` from the Mac that built it and install with `install.command` (Installation chapter, "Installing on your other Macs")],
  [Not listed in REAPER], [Is `Physical Timpani.vst3` in `~/Library/Audio/Plug-Ins/VST3/`? Did you press "Re-scan"? If it does not load, run the `codesign` line (Installation chapter) and re-scan],
  [No sound], [Are you playing C2 (36) or higher (keys below C2 are keyswitches)? Is the track's MIDI input armed? Is CC64 at 63 or below (Damp)?],
  [The pedal display and the pitch heard differ], [A pedal value beyond the drum's limits plays the limit. Check whether the pedal display is red and move it inside the drum's range. Check for an old Pedal envelope left in REAPER],
  [The wrong drum sounds], [Are the key ranges (Keys low – high) red (overlap)? Is the key inside that drum's range?],
  [No closing stroke at the end of a roll], [Is the roll keyswitch released before the note ends (@sec-order)?],
  [An unexpected closing stroke], [Was the keyswitch released before the note? For no closing stroke, end the note first (or at the same time)],
  [Still the old drums right after changing number or size], [The new drums are built in the background, which takes about a second],
  [Dropouts], [Buffer size 256 samples or more. Use fewer drums],
)
