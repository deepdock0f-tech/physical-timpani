//! Physical Timpani (prototype) — VST3 wrapper around timpani_core::instrument.
//! The wrapper only converts host events/parameters; all behaviour lives in timpani_core.

use nice_plug::prelude::*;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex};
use timpani_core::ensemble::{self as ens, Ensemble, EnsembleConfig};
use timpani_core::instrument::{self as ins, Event, MalletSel, Mode, Settings};
use nice_plug_egui::{create_egui_editor, EguiEditor, EguiEditorState, EguiNiceSettings, RepaintNotifier};

mod gui;

#[derive(Enum, PartialEq, Clone, Copy, Debug)]
enum ModeP {
    #[name = "Pedal (main)"]
    Pedal,
    #[name = "Simple (note = pitch)"]
    Simple,
}

#[derive(Enum, PartialEq, Clone, Copy, Debug)]
enum MalletP {
    #[name = "Soft felt"]
    Soft,
    Medium,
    Hard,
    Wood,
}

/// Default placement of the set (owner 2026-11-27): German = small drums at the player's left hand (the audience's
/// right), American = small drums at the player's right hand (the audience's left). Pan is as heard from the audience
#[derive(Enum, PartialEq, Clone, Copy, Debug)]
pub enum LayoutP {
    #[name = "German"]
    German,
    #[name = "American"]
    American,
}

#[derive(Enum, PartialEq, Clone, Copy, Debug)]
pub enum SizeP {
    #[name = "32 inch"] S32,
    #[name = "29 inch"] S29,
    #[name = "26 inch"] S26,
    #[name = "23 inch"] S23,
    #[name = "20 inch"] S20,
}
impl SizeP { pub fn inches(self) -> u32 { match self { Self::S32 => 32, Self::S29 => 29, Self::S26 => 26, Self::S23 => 23, Self::S20 => 20 } } }

/// One drum of the set (owner's spec 2026-11-27): size, range (chromatic mode / combined channel; 0 = from the size),
/// MIDI channel, pedal, pan.
#[derive(Params)]
pub struct DrumSlotParams {
    #[id = "size"]
    pub size: EnumParam<SizeP>,
    #[id = "lo"]
    pub lo: IntParam,
    #[id = "hi"]
    pub hi: IntParam,
    #[id = "ch"]
    pub channel: IntParam,
    #[id = "pan"]
    pub pan: FloatParam,
}
fn pedal_param(n: usize, default: f32) -> FloatParam {
    FloatParam::new(if n == 1 { "Pedal".to_string() } else { format!("Pedal {n}") }, default, FloatRange::Linear { min: 36.0, max: 62.0 })
        .with_step_size(0.01)
        .with_value_to_string(Arc::new(|v| ins::note_name(v as f64)))
        .with_string_to_value(Arc::new(|s| parse_note(s)))
}
fn note_param(name: String) -> IntParam {
    IntParam::new(name, 0, IntRange::Linear { min: 0, max: 72 }).non_automatable()
        .with_value_to_string(Arc::new(|v| if v == 0 { "auto".into() } else { ins::note_name(v as f64) }))
        .with_string_to_value(Arc::new(|s| if s.trim().eq_ignore_ascii_case("auto") { Some(0) } else { parse_note(s).map(|v| v.round() as i32) }))
}
impl DrumSlotParams {
    fn new(k: usize, size: SizeP, pan: f32) -> Self {
        let n = k + 1;
        Self {
            size: EnumParam::new(format!("Drum {n} size"), size).non_automatable(),
            lo: note_param(format!("Drum {n} low")),
            hi: note_param(format!("Drum {n} high")),
            channel: IntParam::new(format!("Drum {n} MIDI channel"), n as i32, IntRange::Linear { min: 1, max: 16 }).non_automatable(),
            // offset from the layout position, in pan units (±1 = ±3 m); 0 = the layout's place
            pan: FloatParam::new(format!("Drum {n} pan"), pan, FloatRange::Linear { min: -1.0, max: 1.0 }).with_step_size(0.01)
                .with_value_to_string(Arc::new(|v| if v.abs() < 0.005 { "layout".into() } else { format!("{:+.2} m", v * 3.0) })),
        }
    }
}

#[derive(Params)]
pub struct TimpaniParams {
    #[id = "ndrums"]
    pub drums: IntParam,
    #[id = "layout"]
    pub layout: EnumParam<LayoutP>,
    #[id = "comb"]
    pub combined_channel: IntParam,
    #[nested(array, group = "Drum")]
    pub slots: [DrumSlotParams; 5],
    /// Pedal of each drum (fractional MIDI note of the (1,1) pitch); "pedal" keeps the id of the one-drum versions
    #[id = "pedal"]
    pub pedal1: FloatParam,
    #[id = "pedal2"]
    pub pedal2: FloatParam,
    #[id = "pedal3"]
    pub pedal3: FloatParam,
    #[id = "pedal4"]
    pub pedal4: FloatParam,
    #[id = "pedal5"]
    pub pedal5: FloatParam,
    #[id = "mode"]
    pub mode: EnumParam<ModeP>,
    #[id = "pglide"]
    pub pedal_glide: FloatParam,
    #[id = "retune"]
    pub simple_retune: FloatParam,
    #[id = "mallet"]
    pub mallet: EnumParam<MalletP>,
    #[id = "pos"]
    pub position: FloatParam,
    #[id = "hand"]
    pub hand: FloatParam,
    #[id = "cloth"]
    pub cloth: FloatParam,
    #[id = "hmute"]
    pub hand_mute: FloatParam,
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "lstr"]
    pub left_strength: FloatParam,
    #[id = "human"]
    pub humanize: FloatParam,
    #[id = "ccdyn"]
    pub cc_dyn: IntParam,
    #[id = "ccspd"]
    pub cc_speed: IntParam,
    #[id = "ccpos"]
    pub cc_pos: IntParam,
    #[id = "cchand"]
    pub cc_hand: IntParam,
    #[id = "ccacc"]
    pub cc_accent: IntParam,
    #[id = "ccdamp"]
    pub cc_damp: IntParam,
    #[id = "rthr"]
    pub roll_threshold: IntParam,
    #[id = "accr"]
    pub accent_range: FloatParam,
    /// Dynamic range between velocity 1 and 127 (dB); at the top (69 dB since v0.7.9; 78 dB v0.7.5–v0.7.8) the drum's own
    #[id = "dynr"]
    pub dyn_range: FloatParam,
    /// Listener distance (m); at the bottom the close microphone the sound was fitted with
    #[id = "dist"]
    pub distance: FloatParam,
    #[id = "distlvl"]
    pub distance_level: BoolParam,
    /// roll speed (strokes/s; at the bottom automatic, from the dynamics) and dynamics, as parameters next to CC19 / CC11
    #[id = "rspeed"]
    pub roll_speed: FloatParam,
    #[id = "rdyn"]
    pub roll_dyn: FloatParam,
}

fn parse_note(s: &str) -> Option<f32> {
    let s = s.trim();
    if let Ok(v) = s.parse::<f32>() { return Some(v); }
    // "A2", "Bb2", "F#3", optionally followed by " +3c"
    let (main, cents) = match s.split_once(' ') { Some((a, b)) => (a, b.trim_end_matches('c').parse::<f32>().unwrap_or(0.0)), None => (s, 0.0) };
    let mut ch = main.chars();
    let base = match ch.next()?.to_ascii_uppercase() { 'C' => 0, 'D' => 2, 'E' => 4, 'F' => 5, 'G' => 7, 'A' => 9, 'B' => 11, _ => return None };
    let rest: String = ch.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') { (1, r) } else if let Some(r) = rest.strip_prefix('b') { (-1, r) } else { (0, rest.as_str()) };
    let oct: i32 = oct.parse().ok()?;
    Some(((oct + 1) * 12 + base + acc) as f32 + cents / 100.0)
}

fn cc_param(name: &str, default: i32) -> IntParam {
    IntParam::new(name, default, IntRange::Linear { min: 0, max: 127 }).non_automatable()
}

impl Default for TimpaniParams {
    fn default() -> Self {
        Self {
            mode: EnumParam::new("Mode", ModeP::Pedal),
            drums: IntParam::new("Number of drums", 1, IntRange::Linear { min: 1, max: 5 }).non_automatable(),
            layout: EnumParam::new("Pan layout", LayoutP::German).non_automatable(),
            combined_channel: IntParam::new("Combined MIDI channel", 16, IntRange::Linear { min: 1, max: 16 }).non_automatable(),
            slots: [DrumSlotParams::new(0, SizeP::S26, 0.0), DrumSlotParams::new(1, SizeP::S29, 0.0), DrumSlotParams::new(2, SizeP::S23, 0.0),
                    DrumSlotParams::new(3, SizeP::S32, 0.0), DrumSlotParams::new(4, SizeP::S20, 0.0)],
            pedal1: pedal_param(1, 45.0), pedal2: pedal_param(2, 43.0), pedal3: pedal_param(3, 50.0), pedal4: pedal_param(4, 40.0), pedal5: pedal_param(5, 55.0),
            pedal_glide: FloatParam::new("Pedal speed", 40.0, FloatRange::Skewed { min: 0.0, max: 1000.0, factor: 0.4 })
                .with_unit(" ms").with_step_size(1.0),
            simple_retune: FloatParam::new("Simple retune", 0.0, FloatRange::Linear { min: 0.0, max: 300.0 })
                .with_unit(" ms").with_step_size(1.0),
            mallet: EnumParam::new("Mallet", MalletP::Medium),
            position: FloatParam::new("Strike position", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(Arc::new(|v| format!("r/a {:.2}", ins::position_to_r(v as f64)))),
            hand: FloatParam::new("Hand", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(Arc::new(|v| {
                    if v < 43.0 / 127.0 { "Left".into() } else if v > 84.0 / 127.0 { "Right".into() } else { "Auto (alternate)".into() }
                })),
            cloth: FloatParam::new("Cloth mute", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 }),
            hand_mute: FloatParam::new("Hand mute", 0.0, FloatRange::Linear { min: 0.0, max: 1.0 }),
            gain: FloatParam::new("Output", 0.0, FloatRange::Linear { min: -24.0, max: 12.0 }).with_unit(" dB").with_step_size(0.1),
            left_strength: FloatParam::new("Left hand strength", 0.92, FloatRange::Linear { min: 0.7, max: 1.0 }),
            humanize: FloatParam::new("Humanize", 0.35, FloatRange::Linear { min: 0.0, max: 1.0 }),
            cc_dyn: cc_param("CC roll dynamics", 11),
            cc_speed: cc_param("CC roll speed", 19),
            cc_pos: cc_param("CC strike position", 20),
            cc_hand: cc_param("CC hand", 21),
            cc_accent: cc_param("CC closing accent", 26),
            cc_damp: cc_param("CC damp (63 or below)", 64),
            roll_threshold: IntParam::new("Roll KS momentary below vel", 40, IntRange::Linear { min: 1, max: 127 }).non_automatable(),
            accent_range: FloatParam::new("Closing accent range", 40.0, FloatRange::Linear { min: 0.0, max: 80.0 }).with_step_size(1.0).non_automatable(),
            dyn_range: FloatParam::new("Dynamic range", 69.0, FloatRange::Linear { min: 20.0, max: 69.0 }).with_step_size(0.5)
                .with_value_to_string(Arc::new(|v| if v >= 68.9 { "natural (69 dB)".into() } else { format!("{v:.1} dB") })),
            distance: FloatParam::new("Distance", 0.0, FloatRange::Skewed { min: 0.0, max: 10.0, factor: 0.5 }).with_step_size(0.05)
                .with_value_to_string(Arc::new(|v| if v < 0.2 { "close mic".into() } else { format!("{v:.1} m") })),
            distance_level: BoolParam::new("Distance lowers level", false),
            roll_speed: FloatParam::new("Roll speed", 5.0, FloatRange::Linear { min: 5.0, max: 24.0 }).with_step_size(0.5)
                .with_value_to_string(Arc::new(|v| if v < 6.0 { "auto".into() } else { format!("{v:.1} /s") })),
            roll_dyn: FloatParam::new("Roll dynamics", 100.0, FloatRange::Linear { min: 1.0, max: 127.0 }).with_step_size(1.0)
                .with_value_to_string(Arc::new(|v| format!("{v:.0}"))),
        }
    }
}

/// Low–High of each drum: the value set, or (0) the size's range with overlaps split. No allocation (audio thread).
pub fn effective_ranges(p: &TimpaniParams, sizes: &[u32; 5], n: usize) -> [(u8, u8); 5] {
    let n = n.clamp(1, 5);
    let mut auto = [(0u8, 0u8); 5];
    ens::auto_ranges(&sizes[..n], &mut auto[..n]);
    let mut out = [(0u8, 0u8); 5];
    for k in 0..n {
        let sp = &p.slots[k];
        out[k] = (if sp.lo.value() > 0 { sp.lo.value() as u8 } else { auto[k].0 }, if sp.hi.value() > 0 { sp.hi.value() as u8 } else { auto[k].1 });
    }
    out
}

/// Background work: build a new set of drums (allocates, so never on the audio thread).
pub enum Task { Build { sizes: [u32; 5], n: usize, sr: f32, max_block: usize } }

struct PhysTimpani {
    params: Arc<TimpaniParams>,
    ens: Option<Box<Ensemble>>,
    /// a set built in the background, waiting to be taken by the audio thread; and the old set, to be dropped there
    incoming: Arc<Mutex<Option<Box<Ensemble>>>>,
    retired: Arc<Mutex<Vec<Box<Ensemble>>>>,
    to_retire: Option<Box<Ensemble>>,
    wanted: ([u32; 5], usize), // the configuration asked for (sizes, number)
    sr: f32, max_block: usize,
    editor_state: Arc<EguiEditorState>,
}

impl Default for PhysTimpani {
    fn default() -> Self {
        Self { params: Arc::new(TimpaniParams::default()), ens: None, incoming: Arc::new(Mutex::new(None)), retired: Arc::new(Mutex::new(Vec::with_capacity(4))),
            to_retire: None, wanted: ([0; 5], 0), sr: 48000.0, max_block: 4096,
            editor_state: EguiEditorState::from_size(nice_plug::editor::dpi::LogicalSize::new(gui::WINDOW.0 as f64, gui::WINDOW.1 as f64), 1.0) }
    }
}

fn build(sizes: &[u32; 5], n: usize, sr: f32, max_block: usize) -> Box<Ensemble> {
    let mut e = Box::new(Ensemble::new(EnsembleConfig::new(&sizes[..n.clamp(1, 5)]), sr as f64, max_block));
    e.enable_threads();
    e
}

impl PhysTimpani {
    fn config(&self) -> ([u32; 5], usize) {
        let mut sizes = [26u32; 5];
        for k in 0..5 { sizes[k] = self.params.slots[k].size.value().inches(); }
        (sizes, self.params.drums.value().clamp(1, 5) as usize)
    }
    fn settings(&self) -> Settings {
        let p = &self.params;
        Settings {
            mode: match p.mode.value() { ModeP::Pedal => Mode::Pedal, ModeP::Simple => Mode::Simple },
            pedal_note: p.pedal1.value() as f64,
            pedal_glide_s: p.pedal_glide.value() as f64 / 1000.0,
            simple_retune_s: p.simple_retune.value() as f64 / 1000.0,
            mallet: match p.mallet.value() { MalletP::Soft => MalletSel::Soft, MalletP::Medium => MalletSel::Medium, MalletP::Hard => MalletSel::Hard, MalletP::Wood => MalletSel::Wood },
            position: p.position.value() as f64,
            hand: p.hand.value() as f64,
            cloth: p.cloth.value() as f64,
            hand_mute: p.hand_mute.value() as f64,
            gain_db: p.gain.value() as f64,
            left_strength: p.left_strength.value() as f64,
            humanize: p.humanize.value() as f64,
            cc_dyn: p.cc_dyn.value() as u8, cc_speed: p.cc_speed.value() as u8, cc_pos: p.cc_pos.value() as u8,
            cc_hand: p.cc_hand.value() as u8, cc_accent: p.cc_accent.value() as u8, cc_damp: p.cc_damp.value() as u8,
            roll_threshold: p.roll_threshold.value() as u8,
            accent_range: p.accent_range.value() as f64,
            dyn_range_db: if p.dyn_range.value() >= 68.9 { 0.0 } else { p.dyn_range.value() as f64 },
            distance_m: if p.distance.value() < 0.2 { 0.0 } else { p.distance.value() as f64 },
            distance_level: p.distance_level.value(),
            roll_dyn: p.roll_dyn.value() as f64 / 127.0,
            roll_speed: if p.roll_speed.value() < 6.0 { -1.0 } else { (p.roll_speed.value() as f64 - 6.0) / 18.0 },
        }
    }
}

impl Plugin for PhysTimpani {
    const NAME: &'static str = "Physical Timpani";
    const VENDOR: &'static str = "deepdock";
    const URL: &'static str = "https://github.com/deepdock0f-tech/physical-timpani";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type Editor = EguiEditor<gui::Gui>;
    type SysExMessage = ();
    type BackgroundTask = Task;

    fn params(&self) -> Arc<dyn Params> { self.params.clone() }

    fn editor(&mut self, _ex: AsyncExecutor<Self>) -> Option<Self::Editor> {
        // drawn only on input or when nice-plug reports a changed value (automation, undo, state): looked for at most 20 times/s
        create_egui_editor(self.editor_state.clone(), RepaintNotifier::new(),
            EguiNiceSettings::new().with_tile("Physical Timpani").with_repaint_poll_interval(std::time::Duration::from_millis(50)),
            gui::Gui { params: self.params.clone(), ctx: None, banner: None })
    }

    fn task_executor(&mut self) -> TaskExecutor<Self> {
        let (incoming, retired) = (self.incoming.clone(), self.retired.clone());
        Box::new(move |task| match task {
            Task::Build { sizes, n, sr, max_block } => {
                let e = build(&sizes, n, sr, max_block);
                if let Ok(mut g) = incoming.lock() { *g = Some(e); }
                if let Ok(mut r) = retired.lock() { r.clear(); } // drop old sets here, not on the audio thread
            }
        })
    }

    fn activate(&mut self, _layout: &AudioIOLayout, cfg: &BufferConfig, _ctx: &mut impl ActivateContext<Self>) -> bool {
        // Building the modal tables allocates and takes a fraction of a second: done here, never in process().
        self.sr = cfg.sample_rate; self.max_block = cfg.max_buffer_size as usize;
        let (sizes, n) = self.config();
        self.ens = Some(build(&sizes, n, self.sr, self.max_block));
        self.wanted = (sizes, n);
        true
    }

    fn reset(&mut self) {
        if let Some(e) = self.ens.as_mut() { e.reset(); }
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let s = self.settings();
        // a new set of drums (number / sizes changed): asked for in the background, taken here when ready (try_lock only)
        let want = self.config();
        if want != self.wanted {
            context.execute_background(Task::Build { sizes: want.0, n: want.1, sr: self.sr, max_block: self.max_block });
            self.wanted = want;
        }
        if let Ok(mut g) = self.incoming.try_lock() {
            if let Some(new) = g.take() { if let Some(old) = self.ens.replace(new) { self.to_retire = Some(old); } }
        }
        if self.to_retire.is_some() {
            if let Ok(mut r) = self.retired.try_lock() { if r.len() < r.capacity() { r.push(self.to_retire.take().unwrap()); } }
        }
        let Some(e) = self.ens.as_mut() else { return ProcessStatus::Normal };
        // ranges and channels: no rebuild
        let n = e.inst.len();
        let (mut lo, mut hi, mut ch) = ([0u8; 5], [0u8; 5], [0u8; 5]);
        let rg = effective_ranges(&self.params, &want.0, n);
        for k in 0..n {
            (lo[k], hi[k]) = rg[k];
            ch[k] = (self.params.slots[k].channel.value() - 1) as u8;
        }
        e.set_routing(&lo[..n], &hi[..n], &ch[..n], (self.params.combined_channel.value() - 1) as u8);
        while let Some(ev) = context.next_event() {
            let (c, ev) = match ev {
                NoteEvent::NoteOn { timing, key, velocity, channel, .. } => (channel.number().unwrap_or(0), key.number().map(|k| Event::NoteOn { t: timing, key: k, vel: velocity })),
                NoteEvent::NoteOff { timing, key, channel, .. } => (channel.number().unwrap_or(0), key.number().map(|k| Event::NoteOff { t: timing, key: k })),
                NoteEvent::MidiCC { timing, cc, value, channel, .. } => (channel, Some(Event::Cc { t: timing, cc, value })),
                _ => (0, None),
            };
            // one drum: every channel plays it (as before)
            let c = if n == 1 { 0 } else { c };
            if let Some(ev) = ev { e.push_event(c, ev); }
        }
        let mut pedals = [0f64; 5]; let mut pans = [0f64; 5];
        let pv = [&self.params.pedal1, &self.params.pedal2, &self.params.pedal3, &self.params.pedal4, &self.params.pedal5];
        // where each drum stands: the layout's place (from the sizes) plus the drum's own offset
        let mut lay = [0f64; 5];
        ens::layout_positions(&want.0[..n], self.params.layout.value() == LayoutP::German, &mut lay[..n]);
        for k in 0..n { pedals[k] = pv[k].value() as f64; pans[k] = (lay[k] + self.params.slots[k].pan.value() as f64).clamp(-1.0, 1.0); }
        let chans = buffer.as_slice();
        if chans.len() >= 2 {
            let (l, r) = chans.split_at_mut(1);
            e.process(&s, &pedals[..n], &pans[..n], &mut *l[0], &mut *r[0]);
        }
        ProcessStatus::KeepAlive
    }
}

impl Vst3Plugin for PhysTimpani {
    const VST3_CLASS_ID: [u8; 16] = *b"PhysTimpaniProt1";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[Vst3SubCategory::Instrument, Vst3SubCategory::Drum];
}

nice_export_vst3!(PhysTimpani);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn note_parsing() {
        assert_eq!(parse_note("A2"), Some(45.0));
        assert_eq!(parse_note("Bb2"), Some(46.0));
        assert_eq!(parse_note("F#3"), Some(54.0));
        assert!((parse_note("A2 +3c").unwrap() - 45.03).abs() < 1e-4);
        assert_eq!(parse_note("50"), Some(50.0));
        assert_eq!(ins::note_name(45.0), "A2");
    }
}
