//! Instrument layer: turns MIDI-like events and parameter values into strikes on one drum.
//! Implements the control scheme agreed in the development log (2026-11-24):
//!   - Pedal mode (main): pitch from the Pedal parameter; every strike key plays the same pitch.
//!   - Simple mode: the note number sets the pitch, then strikes.
//!   - Keyswitches (below the strike range): mallets, roll (velocity < threshold = momentary, else toggle).
//!   - Roll: one strike note = a roll of that length. First stroke = note velocity, later strokes =
//!     dynamics CC (default CC11) read as velocity. Speed CC (default CC19: 0 = automatic, 1..127 = 6..24/s), otherwise automatic.
//!     Releasing / toggling off the roll keyswitch during the note plays one final stroke whose
//!     velocity is the dynamics CC plus an offset from the accent CC (default CC26, 64 = none).
//!   - Strike position CC (default CC20), hand CC (default CC21: middle band = auto alternate).
//! Never allocates in `process`.

use crate::{Drum, MalletType, Strike};

// keyswitches (owner 2026-11-27; before: C1 Soft, D1 Medium, E1 Hard, F1 Wood, G1 Roll). C4 = 60 naming
pub const KS_SOFT: u8 = 12;   // C0
pub const KS_MEDIUM: u8 = 14; // D0
pub const KS_HARD: u8 = 16;   // E0
pub const KS_WOOD: u8 = 17;   // F0
pub const KS_ROLL: u8 = 24;   // C1
pub const STRIKE_LOW: u8 = 36; // C2 and above = strike keys
pub const PEDAL_MIN: f64 = 44.0; // G#2
pub const PEDAL_MAX: f64 = 55.0; // G3  (26" drum, usual range B♭2–F3)

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Pedal, Simple }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MalletSel { Soft, Medium, Hard, Wood }
impl MalletSel {
    pub fn mallet(self) -> MalletType {
        match self { Self::Soft => MalletType::SOFT, Self::Medium => MalletType::MEDIUM, Self::Hard => MalletType::HARD, Self::Wood => MalletType::WOOD }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    NoteOn { t: u32, key: u8, vel: f32 }, // vel 0..1
    NoteOff { t: u32, key: u8 },
    Cc { t: u32, cc: u8, value: f32 },    // value 0..1
}
impl Event {
    fn t(&self) -> u32 { match *self { Event::NoteOn { t, .. } | Event::NoteOff { t, .. } | Event::Cc { t, .. } => t } }
    /// Order within one timestamp: CC, strike note-offs, keyswitches, strike note-ons.
    /// (A roll note that ends at the same instant as its keyswitch therefore ends without a
    /// closing stroke; a closing stroke needs the keyswitch released while the note is still held.)
    fn prio(&self) -> u8 {
        match *self {
            Event::Cc { .. } => 0,
            Event::NoteOff { key, .. } if key >= STRIKE_LOW => 1,
            Event::NoteOn { key, .. } | Event::NoteOff { key, .. } if key < STRIKE_LOW => 2,
            Event::NoteOn { .. } => 3,
            Event::NoteOff { .. } => 1,
        }
    }
}

/// Parameter values, read by the host wrapper once per block.
#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub mode: Mode,
    pub pedal_note: f64,      // fractional MIDI note number of the (1,1) pitch
    pub pedal_glide_s: f64,   // how fast the pedal follows parameter changes
    pub simple_retune_s: f64, // simple mode: retune time before a strike at a new pitch
    pub mallet: MalletSel,
    pub position: f64,        // 0..1 (0.5 = normal beating spot)
    pub hand: f64,            // 0..1 (middle band = auto alternate)
    pub cloth: f64,           // 0..1
    pub hand_mute: f64,       // 0..1
    pub gain_db: f64,
    pub left_strength: f64,   // left hand velocity factor, but the drop is at most LEFT_MAX_DROP (owner 2026-11-25)
    pub humanize: f64,        // 0..1
    pub roll_threshold: u8,   // keyswitch velocity below = momentary
    pub accent: f64,          // closing accent, same scale as its CC (0..1, 64/127 = none); last writer wins
    /// Dynamic range (dB) between velocity 1 and 127 (owner 2026-11-27, to sit with other libraries); 0 = the drum's
    /// own (about 69 dB since v0.7.9). Only the level of each stroke changes, not its sound (Drum::set_strike_gain).
    pub dyn_range_db: f64,
    /// listener distance (m; 0 = the close microphone) and whether the level falls as 1/d (owner 2026-11-27)
    pub distance_m: f64,
    pub distance_level: bool,
    /// roll dynamics and speed as parameters (GUI, owner's sketch 2026-11-27), same scale as their CCs (0..1);
    /// roll_speed < 0 = automatic. Last writer wins between these and the CCs, as for position and hand.
    pub roll_dyn: f64,
    pub roll_speed: f64,
}
impl Default for Settings {
    fn default() -> Self {
        Settings { mode: Mode::Pedal, pedal_note: 45.0, pedal_glide_s: 0.04, simple_retune_s: 0.0,
            mallet: MalletSel::Medium, position: 0.5, hand: 0.5, cloth: 0.0, hand_mute: 0.0, gain_db: 0.0,
            left_strength: 0.92, humanize: 0.35,
            roll_threshold: 40, accent: 64.0 / 127.0, dyn_range_db: 0.0, distance_m: 0.0, distance_level: false, roll_dyn: 100.0 / 127.0, roll_speed: -1.0 }
    }
}

pub fn note_to_hz(n: f64) -> f64 { 440.0 * 2f64.powf((n - 69.0) / 12.0) }
/// e.g. 45.03 -> "A2 +3c"
pub fn note_name(n: f64) -> String {
    const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    let r = n.round(); let c = ((n - r) * 100.0).round() as i32; let ri = r as i32;
    let name = format!("{}{}", NAMES[ri.rem_euclid(12) as usize], ri.div_euclid(12) - 1);
    if c == 0 { name } else { format!("{} {:+}c", name, c) }
}
/// Velocity (0..1) to mallet speed (m/s): 9 · v^3.75, at least 0.05 m/s (p 57 → 0.45, mf 76 → 1.33, f 102 → 3.9,
/// ff 114 → 6.1, fff 127 → 9 m/s). Chosen by the owner in A/B 2026-11-25 (curve "R"; was 0.25·18^v, 0.25–4.5 m/s).
/// Velocity (0..1) → mallet speed (m/s). Since v0.5 (2026-11-26, owner approved Y2): through the speeds fitted to the
/// reference takes at the test velocities p 0.45 / mf 0.60 / f 0.80 / ff 0.90 / fff 1.0 (analysis/fit_mallet.py,
/// out/proto/fit_g.json; fff held at 9 m/s), log-linear in between; below p it continues with the p–mf slope (in log-log).
/// Before v0.5: 9·v^3.75.
pub fn vel_to_speed(v: f64) -> f64 { vel_to_speed_at(v, &VEL_POINTS) }
/// Velocities (0..1) at which the fitted speeds of the p / mf / f / ff / fff takes are reached (the reference
/// recordings' dynamics). Since v0.7.9 the owner's guide (2026-11-29, "ppp 10 pp 25 p 40 mf 70 f 90 ff 110 fff 120",
/// A/B VM: "断然新しい方"): 40 / 70 / 90 / 110 / 120, held at the fff speed above 120.
pub const VEL_POINTS: [f64; 5] = [40.0 / 127.0, 70.0 / 127.0, 90.0 / 127.0, 110.0 / 127.0, 120.0 / 127.0];
pub const VEL_POINTS_OWNER: [f64; 5] = VEL_POINTS;
/// v0.5–v0.7.8: 57 / 76 / 102 / 114 / 127 (a guess of the time)
pub const VEL_POINTS_V05: [f64; 5] = [0.45, 0.60, 0.80, 0.90, 1.0];
/// The same fitted speeds, reached at the velocities `vp` (log-linear in between; below p the p–mf slope in log-log;
/// above fff held at the fff speed).
#[allow(non_snake_case)]
pub fn vel_to_speed_at(v: f64, vp: &[f64; 5]) -> f64 {
    let V = vp;
    const S: [f64; 5] = [0.90, 1.24, 3.09, 4.39, 9.45]; // v0.5.7 Medium refit (owner chose HF2); v0.5 was 0.94 1.35 2.83 4.31 9.0
    let v = v.clamp(0.0, 1.0);
    if v >= V[4] { return S[4]; }
    let s = if v <= V[0] {
        let b = (S[1] / S[0]).ln() / (V[1] / V[0]).ln();
        S[0] * (v.max(1e-3) / V[0]).powf(b)
    } else {
        let k = (0..4).find(|&k| v <= V[k + 1]).unwrap_or(3);
        let t = (v - V[k]) / (V[k + 1] - V[k]);
        (S[k].ln() * (1.0 - t) + S[k + 1].ln() * t).exp()
    };
    s.max(0.05)
}
/// Natural level (0–0.5 s RMS since v0.7.8) of one strike vs velocity (Medium, 26", 110 Hz; `level_curve`), dB re velocity 76.
const LEVEL_V: [f64; 18] = [1.0, 8.0, 16.0, 25.0, 32.0, 40.0, 48.0, 57.0, 64.0, 70.0, 76.0, 80.0, 90.0, 100.0, 110.0, 115.0, 120.0, 127.0];
// v0.7.5 (rim term heard partly along the whole rim): the softest strokes come out louder (vel 1 −68.6 → −57.6 dB)
// v0.7.8: the 0–0.5 s RMS (the peak now follows the struck patch's sharp first arrival, not the loudness)
// v0.7.9: remeasured with the owner's velocity points (40 / 70 / 90 / 110 / 120); about 69 dB from 1 to 127
const LEVEL_DB: [f64; 18] = [-52.8, -20.0, -13.7, -10.1, -8.3, -6.7, -5.7, -4.5, -3.7, -3.0, 0.0, 1.9, 6.4, 8.0, 9.6, 13.0, 16.2, 16.2];
pub fn natural_level_db(vel127: f64) -> f64 {
    let v = vel127.clamp(1.0, 127.0);
    let k = (0..LEVEL_V.len() - 1).find(|&k| v <= LEVEL_V[k + 1]).unwrap_or(LEVEL_V.len() - 2);
    let t = (v - LEVEL_V[k]) / (LEVEL_V[k + 1] - LEVEL_V[k]);
    LEVEL_DB[k] * (1.0 - t) + LEVEL_DB[k + 1] * t
}
/// Gain (linear) of a stroke at `vel` (0..1) for a dynamic range `range_db` between velocity 1 and 127: the level
/// curve is scaled in dB about velocity 127 (fff keeps its level), keeping its shape.
pub fn dyn_range_gain(vel: f64, range_db: f64) -> f64 {
    if range_db <= 0.0 { return 1.0; }
    let (top, bot) = (natural_level_db(127.0), natural_level_db(1.0));
    let l = natural_level_db(vel * 127.0);
    let target = top - range_db * (top - l) / (top - bot);
    10f64.powf((target - l) / 20.0)
}
/// Position control (0..1) to strike radius fraction: 0 = toward the centre (r/a 0.30), 0.5 = r/a 0.75, 1 = r/a 0.95.
pub fn position_to_r(p: f64) -> f64 {
    let p = p.clamp(0.0, 1.0);
    // centre side: 0 -> r/a 0.30 (owner's A/B 2026-11-25; r/a 0.05 and 0.20 sounded like harmonics)
    if p < 0.5 { 0.30 + 0.45 * (p / 0.5) } else { 0.75 + 0.20 * ((p - 0.5) / 0.5) }
}

/// The controllers (fixed numbers): roll dynamics, roll speed, strike position, hand, closing accent, damp
/// (64 or above, and never sent, = ringing; 63 or below = the hand on the head).
pub const CC_DYN: u8 = 11;
pub const CC_SPEED: u8 = 19;
pub const CC_POS: u8 = 20;
pub const CC_HAND: u8 = 21;
pub const CC_ACCENT: u8 = 26;
pub const CC_DAMP: u8 = 64;
/// The accent CC at 127 / 1: the closing stroke is this many velocity steps stronger / weaker
pub const ACCENT_RANGE: f64 = 40.0;

const MAX_EVENTS: usize = 1024;

pub struct Instrument {
    pub drum: Drum,
    sr: f64,
    events: Vec<Event>,
    // controller state
    mallet: MalletSel, last_mallet_param: Option<MalletSel>,
    pos: f64, last_pos_param: Option<f64>,
    hand: f64, last_hand_param: Option<f64>,
    dyn_cc: f64, speed_cc: Option<f64>, accent_cc: f64, last_rdyn_param: Option<f64>, last_rspeed_param: Option<f64>, last_accent_param: Option<f64>,
    closing: bool, // the stroke being made is a roll's closing stroke
    roll_momentary: bool, roll_latched: bool,
    held_key: Option<u8>,
    rolling: bool,
    to_next: f64,
    next_hand: u8, // 0 = right, 1 = left
    last_pedal: f64,
    rng: u64,
    pub strokes: u64,         // total strokes played (for tests)
    pub last_stroke_vel: f64, // velocity (0..1) of the last stroke (for tests)
    pub samples: u64,
    last_stroke_at: Option<u64>,
    /// Offline tests only: (sample, velocity, hand 0=R/1=L, mallet). Leave None in the plugin.
    pub stroke_log: Option<Vec<(u64, f64, u8, MalletSel)>>,
    medium_rc: Option<f64>,
    medium_k: f64,
    /// Pedal / note range of this drum (fractional MIDI note numbers); default the 26" range
    pub pedal_min: f64,
    pub pedal_max: f64,
    /// damp state from the damp CC (63 or below): the hand stays on the head
    pub damp: bool,
    /// Roll strokes (2nd onwards): a hand lifts the mallet at most this high, so at `rate` strokes/s (each hand rate/2)
    /// the mallet comes down at no more than ≈ 2·lift·rate (down-stroke in half a hand period). 0 = no limit (as before).
    /// Owner 2026-11-28: loud rolls on the big drums built up far beyond a single stroke (pitch +4 semitones). Class D.
    pub roll_lift_m: f64,
    in_roll_stroke: bool,
    last_hand_mute: f64,
    /// velocities of the fitted p..fff speeds (VEL_POINTS; experiment VEL_POINTS_OWNER)
    pub vel_points: [f64; 5],
}

impl Instrument {
    pub fn new(drum: Drum) -> Self {
        let sr = drum.sr;
        Instrument { drum, sr, events: Vec::with_capacity(MAX_EVENTS),
            mallet: MalletSel::Medium, last_mallet_param: None, pos: 0.5, last_pos_param: None,
            hand: 0.5, last_hand_param: None, dyn_cc: 100.0 / 127.0, speed_cc: None, accent_cc: 64.0 / 127.0, last_rdyn_param: None, last_rspeed_param: None, last_accent_param: None, closing: false,
            roll_momentary: false, roll_latched: false, held_key: None, rolling: false, to_next: 0.0,
            next_hand: 0, last_pedal: f64::NAN, rng: 0x9E3779B97F4A7C15, strokes: 0, last_stroke_vel: 0.0, samples: 0, last_stroke_at: None, stroke_log: None, medium_rc: None, medium_k: 1.0, pedal_min: PEDAL_MIN, pedal_max: PEDAL_MAX, damp: false, last_hand_mute: 0.0, roll_lift_m: 0.0, in_roll_stroke: false, vel_points: VEL_POINTS }
    }

    fn rand(&mut self) -> f64 { // uniform [-1, 1)
        self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17;
        (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    }
    pub fn roll_active(&self) -> bool { self.roll_momentary || self.roll_latched }
    pub fn is_rolling(&self) -> bool { self.rolling }
    /// The next block is silence: the drum is at rest, no event is queued and no roll is running.
    pub fn is_idle(&self) -> bool { self.drum.is_resting() && !self.rolling && self.events.is_empty() }
    /// The next block may sound: the drum is not at rest, a roll is running or a note starts. (A resting drum that only
    /// gets controllers stays silent.)
    pub fn may_sound(&self) -> bool { !self.drum.is_resting() || self.rolling || self.events.iter().any(|e| matches!(e, Event::NoteOn { .. })) }

    /// Host reset: silence the drum and clear performance state (keeps tuning and CC values).
    pub fn reset(&mut self) {
        self.drum.silence();
        self.events.clear();
        self.held_key = None; self.rolling = false; self.roll_momentary = false; self.roll_latched = false;
    }

    /// Queue an event for the next `process` call (no allocation up to MAX_EVENTS per block).
    pub fn push_event(&mut self, e: Event) { if self.events.len() < MAX_EVENTS { self.events.push(e); } }

    fn apply_settings(&mut self, s: &Settings) {
        // "last writer wins" between parameters and MIDI (keyswitch / CC)
        if self.last_mallet_param != Some(s.mallet) { self.mallet = s.mallet; self.last_mallet_param = Some(s.mallet); }
        if self.last_pos_param != Some(s.position) { self.pos = s.position; self.last_pos_param = Some(s.position); }
        if self.last_hand_param != Some(s.hand) { self.hand = s.hand; self.last_hand_param = Some(s.hand); }
        if self.last_rdyn_param != Some(s.roll_dyn) { self.dyn_cc = s.roll_dyn.clamp(0.0, 1.0); self.last_rdyn_param = Some(s.roll_dyn); }
        if self.last_rspeed_param != Some(s.roll_speed) {
            self.speed_cc = if s.roll_speed < 0.0 { None } else { Some(s.roll_speed.min(1.0)) }; self.last_rspeed_param = Some(s.roll_speed);
        }
        if self.last_accent_param != Some(s.accent) { self.accent_cc = s.accent.clamp(0.0, 1.0); self.last_accent_param = Some(s.accent); }
        if s.mode == Mode::Pedal {
            let p = s.pedal_note.clamp(self.pedal_min, self.pedal_max);
            if p != self.last_pedal {
                let glide = if self.last_pedal.is_nan() { 0.0 } else { s.pedal_glide_s };
                self.drum.set_pitch(note_to_hz(p), glide);
                self.last_pedal = p;
            }
        } else { self.last_pedal = f64::NAN; }
        self.drum.set_cloth(s.cloth);
        self.last_hand_mute = s.hand_mute;
        self.drum.set_hand(if self.damp { 1.0 } else { s.hand_mute }, 0.03);
        self.drum.out_gain = OUT_GAIN * 10f64.powf(s.gain_db / 20.0);
        self.drum.set_distance(s.distance_m, s.distance_level);
    }

    /// Experiment hook: override the Medium mallet's contact radius (m). None = default.
    pub fn set_medium_contact(&mut self, r: f64) { self.medium_rc = Some(r); }
    /// Experiment hook: scale the Medium mallet's felt stiffness.
    pub fn set_medium_stiffness_scale(&mut self, k: f64) { self.medium_k = k; }

    fn stroke(&mut self, vel: f64, s: &Settings) {
        let h = self.hand;
        // after a pause the player starts again with the right (leading) hand (owner 2026-11-28, "1と2両方"): a single
        // fff after a roll was played by the left hand, the roll's alternation carried on
        let now = self.samples;
        if self.last_stroke_at.map_or(true, |t| (now.saturating_sub(t)) as f64 > HAND_RESET_S * self.sr) { self.next_hand = 0; }
        self.last_stroke_at = Some(now);
        let hand = if h < 43.0 / 127.0 { 1 } else if h > 84.0 / 127.0 { 0 } else { self.next_hand };
        self.next_hand = 1 - hand;
        let hz = s.humanize.clamp(0.0, 1.0);
        // left hand and humanize as shares of the mallet's speed, not as velocity steps (owner 2026-11-28): near 127 the
        // velocity → speed curve is steep (120: 6.2 m/s, 127: 9.45 m/s), so a few steps were a much weaker stroke.
        // Left: speed × (1 − LEFT_SPEED_SHARE·(1 − left_strength)/0.08) (5 % at the default 0.92); humanize ±8 %·humanize.
        let left = if hand == 1 { (1.0 - LEFT_SPEED_SHARE * (1.0 - s.left_strength) / 0.08).clamp(0.5, 1.0) } else { 1.0 };
        let sp_factor = left * (1.0 + 0.08 * hz * self.rand());
        let v = vel.clamp(0.0, 1.0);
        let r = (position_to_r(self.pos) + if hand == 1 { 0.02 } else { 0.0 } + 0.02 * hz * self.rand()).clamp(0.02, 0.97);
        let theta = if hand == 1 { if self.in_roll_stroke { THETA_LEFT_ROLL } else { THETA_LEFT } } else { THETA_RIGHT } + 0.05 * hz * self.rand();
        let mut mallet = self.mallet.mallet();
        if let (MalletSel::Medium, Some(rc)) = (self.mallet, self.medium_rc) { mallet.r_contact = rc; }
        if self.mallet == MalletSel::Medium { mallet.k_c *= self.medium_k; }
        // in a roll the mallet cannot come down faster than the player's lift allows at that rate (see roll_lift_m)
        let cap = if self.in_roll_stroke && self.roll_lift_m > 0.0 { 2.0 * self.roll_lift_m * self.roll_rate(s) } else { f64::INFINITY };
        self.drum.set_strike_intent(if self.closing { 0.0 } else { vel_to_speed_at(vel.clamp(0.0, 1.0), &self.vel_points).min(cap) });
        self.drum.set_strike_gain(dyn_range_gain(v, s.dyn_range_db));
        self.drum.strike(Strike { mallet, velocity: (vel_to_speed_at(v, &self.vel_points) * sp_factor).min(cap), r, theta });
        self.strokes += 1;
        self.last_stroke_vel = v;
        let (t, m) = (self.samples, self.mallet);
        if let Some(log) = self.stroke_log.as_mut() { log.push((t, v, hand, m)); }
    }

    fn roll_rate(&self, _s: &Settings) -> f64 { match self.speed_cc { Some(c) => 6.0 + 18.0 * c, None => 9.0 + 7.0 * self.dyn_cc } } // strokes/s
    fn roll_interval(&mut self, s: &Settings) -> f64 {
        let rate = self.roll_rate(s);
        self.sr / rate * (1.0 + 0.06 * s.humanize.clamp(0.0, 1.0) * self.rand())
    }

    fn start_roll(&mut self, first_vel: f64, s: &Settings) {
        self.rolling = true;
        self.stroke(first_vel, s);
        self.to_next = self.roll_interval(s);
    }
    fn final_stroke(&mut self, s: &Settings) {
        let acc = (self.accent_cc * 127.0 - 64.0) / 63.0 * ACCENT_RANGE; // velocity steps
        let v = ((self.dyn_cc * 127.0 + acc) / 127.0).clamp(1.0 / 127.0, 1.0);
        // the closing stroke hits a vibrating head with little back-swing, so it never gets the ff–fff strike
        // component, however large the accent (owner 2026-11-25); its loudness still follows CC11 + CC26
        self.closing = true;
        self.stroke(v, s);
        self.closing = false;
        self.rolling = false;
    }

    fn handle(&mut self, e: Event, s: &Settings) {
        match e {
            Event::Cc { cc, value, .. } => {
                let v = value.clamp(0.0, 1.0) as f64;
                if cc == CC_DYN { self.dyn_cc = v; }
                // speed CC (owner 2026-11-29, "CC19=0でオートがわかりやすくていい"): 0 = automatic (from the dynamics),
                // 1..127 = 6..24 strokes/s
                if cc == CC_SPEED { let n = (v * 127.0).round(); self.speed_cc = if n < 0.5 { None } else { Some((n - 1.0) / 126.0) }; }
                if cc == CC_POS { self.pos = v; }
                if cc == CC_HAND { self.hand = v; }
                if cc == CC_ACCENT { self.accent_cc = v; }
                if cc == CC_DAMP {
                    let d = v < 63.5 / 127.0;
                    if d != self.damp { self.damp = d; self.drum.set_hand(if d { 1.0 } else { self.last_hand_mute }, 0.03); }
                }
            }
            Event::NoteOn { key, vel, .. } if key < STRIKE_LOW => {
                match key {
                    KS_SOFT => self.mallet = MalletSel::Soft,
                    KS_MEDIUM => self.mallet = MalletSel::Medium,
                    KS_HARD => self.mallet = MalletSel::Hard,
                    KS_WOOD => self.mallet = MalletSel::Wood,
                    KS_ROLL => {
                        let was = self.roll_active();
                        if (vel * 127.0) < s.roll_threshold as f32 { self.roll_momentary = true; } else { self.roll_latched = !self.roll_latched; }
                        self.roll_transition(was, s);
                    }
                    _ => {}
                }
            }
            Event::NoteOff { key, .. } if key < STRIKE_LOW => {
                if key == KS_ROLL && self.roll_momentary {
                    let was = self.roll_active();
                    self.roll_momentary = false;
                    self.roll_transition(was, s);
                }
            }
            Event::NoteOff { key, .. } => {
                if self.held_key == Some(key) { self.held_key = None; self.rolling = false; }
            }
            Event::NoteOn { key, vel, .. } => {
                self.held_key = Some(key);
                if s.mode == Mode::Simple {
                    let n = (key as f64).clamp(self.pedal_min, self.pedal_max);
                    self.drum.set_pitch(note_to_hz(n), s.simple_retune_s);
                }
                let v = vel.clamp(0.0, 1.0) as f64;
                if self.roll_active() { self.start_roll(v, s); } else { self.rolling = false; self.stroke(v, s); }
            }
        }
    }

    fn roll_transition(&mut self, was: bool, s: &Settings) {
        let now = self.roll_active();
        if !was && now && self.held_key.is_some() && !self.rolling {
            let v = self.dyn_cc; self.start_roll(v, s); // roll switched on during a held note
        } else if was && !now && self.rolling {
            self.final_stroke(s); // roll switched off during the note: closing stroke
        }
    }

    /// Render one block. `out_l`/`out_r` must have equal length.
    pub fn process(&mut self, s: &Settings, out_l: &mut [f32], out_r: &mut [f32]) {
        self.apply_settings(s);
        if self.is_idle() { // no event, no roll, the drum at rest: silence
            out_l.fill(0.0); out_r.fill(0.0);
            self.drum.rest(out_l.len()); self.samples += out_l.len() as u64;
            return;
        }
        let mut ev = std::mem::take(&mut self.events);
        ev.sort_unstable_by_key(|e| (e.t(), e.prio()));
        let mut k = 0;
        for i in 0..out_l.len() {
            while k < ev.len() && ev[k].t() as usize <= i { let e = ev[k]; self.handle(e, s); k += 1; }
            if self.rolling {
                self.to_next -= 1.0;
                if self.to_next <= 0.0 {
                    let v = self.dyn_cc; self.in_roll_stroke = true; self.stroke(v, s); self.in_roll_stroke = false;
                    self.to_next += self.roll_interval(s);
                }
            }
            let (l, r) = self.drum.tick();
            out_l[i] = l as f32; out_r[i] = r as f32;
            self.samples += 1;
        }
        while k < ev.len() { let e = ev[k]; self.handle(e, s); k += 1; } // events past the block end
        ev.clear();
        self.events = ev;
    }
}

/// Largest left-hand velocity drop (5 of 127 steps).
pub const LEFT_MAX_DROP: f64 = 5.0 / 127.0; // (until v0.7.6; the left hand is now a share of the speed)
/// The left hand's speed is this share lower at the default left_strength 0.92 (owner 2026-11-28)
pub const LEFT_SPEED_SHARE: f64 = 0.05;
/// Where the hands land, as an angle on the head (rad). Single strokes: almost the same spot (about 1 cm apart at r/a 0.75). Until v0.7.12
/// the left was at −0.18 (11 cm away on the 32"), near the node of (2,1) as seen from the microphone, so its partials
/// were up to 6 dB away from the right hand's.
pub const THETA_RIGHT: f64 = 0.18;
pub const THETA_LEFT: f64 = 0.14;
/// In a roll the sticks stay apart: struck on one spot, each stroke meets the other's still moving patch, and the roll's
/// part above 1 kHz rises by 2 to 7 dB.
pub const THETA_LEFT_ROLL: f64 = -0.18;
/// A stroke this long after the previous one starts again with the right hand (s)
pub const HAND_RESET_S: f64 = 0.3;

/// Output scaling (calibrated with `itest gain`).
pub const OUT_GAIN: f64 = 1.16; // v0.5: same mf level as v0.4.7 (0.221 then; the fitted microphone is farther from the head, −14.4 dB)
