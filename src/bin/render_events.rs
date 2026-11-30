//! Render an event list (from a MIDI file, see analysis/midi_events.py) through Instrument, as the plugin.
//!   render_events events.txt out.wav [sr] [block]      lines: "t_s on key vel" | "t_s off key" | "t_s cc num value"  (vel/value 0..127)
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let sr: f64 = a.get(3).map(|x| x.parse().unwrap()).unwrap_or(44100.0);
    let blk: usize = a.get(4).map(|x| x.parse().unwrap()).unwrap_or(512);
    let mut evs: Vec<(f64, Event)> = std::fs::read_to_string(&a[1]).unwrap().lines().filter_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect(); if f.len() < 3 { return None; }
        let t: f64 = f[0].parse().ok()?; let k: u8 = f[2].parse().ok()?;
        Some((t, match f[1] { "on" => Event::NoteOn { t: 0, key: k, vel: f[3].parse::<f32>().ok()? / 127.0 }, "off" => Event::NoteOff { t: 0, key: k },
            _ => Event::Cc { t: 0, cc: k, value: f[3].parse::<f32>().ok()? / 127.0 } }))
    }).collect();
    evs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let secs = evs.last().map(|e| e.0).unwrap_or(1.0) + 3.0; let n = (secs * sr) as usize;
    let size: u32 = std::env::var("SIZE").ok().and_then(|v| v.parse().ok()).unwrap_or(26);
    let mut p = DrumParams::drum(size);
    if let Ok(v) = std::env::var("ETAS") { p.pump_eta_s = v.parse().unwrap(); }
    if std::env::var("NOCASC").is_ok() { p.casc_k = 0.0; }
    if let Ok(v) = std::env::var("SREF") { p.pump_sref = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("PUMP") { p.pump_k = v.parse().unwrap(); p.pump_beta = 0.5; p.pump_eta = std::env::var("PUMPE").ok().and_then(|x| x.parse().ok()).unwrap_or(0.02); }
    if let Ok(v) = std::env::var("K3") { p.local_k3 = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("NOISE") { p.contact_noise = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("EDGE") { p.edge_gain = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("ARC") { p.edge_arc = v.parse().unwrap(); }
    let mut inst = Instrument::new(Drum::new(p, sr));
    { let (lo, hi) = timpani_core::ensemble::size_range(size); inst.pedal_min = lo as f64 - 1.0; inst.pedal_max = hi as f64 + 1.0; } inst.stroke_log = Some(Vec::with_capacity(4096));
    if std::env::var("VELMAP").map_or(false, |v| v == "v05") { inst.vel_points = VEL_POINTS_V05; } inst.drum.log_contacts = true;
    let mut s = Settings::default();
    if let Ok(v) = std::env::var("PEDAL") { s.pedal_note = v.parse().unwrap(); }
    if let Ok(v) = std::env::var("DIST") { s.distance_m = v.parse().unwrap(); }
    let (mut l, mut r) = (vec![0f32; n], vec![0f32; n]);
    let (mut k, mut pos) = (0, 0);
    let want_force = std::env::var("FORCE").is_ok(); let blk = if want_force { 1 } else { blk }; let mut force: Vec<f32> = vec![];
    while pos < n {
        let len = blk.min(n - pos);
        while k < evs.len() && ((evs[k].0 * sr) as usize) < pos + len {
            let t = ((evs[k].0 * sr) as usize).saturating_sub(pos) as u32;
            inst.push_event(match evs[k].1 { Event::NoteOn { key, vel, .. } => Event::NoteOn { t, key, vel }, Event::NoteOff { key, .. } => Event::NoteOff { t, key }, Event::Cc { cc, value, .. } => Event::Cc { t, cc, value } });
            k += 1;
        }
        inst.process(&s, &mut l[pos..pos + len], &mut r[pos..pos + len]); pos += len;
        if want_force { force.push(inst.drum.last_force as f32); }
    }
    if let Some(lg) = &inst.stroke_log {
        let mut f = String::new();
        for (k, e) in lg.iter().enumerate() {
            let dt = if k > 0 { (e.0 - lg[k - 1].0) as f64 / sr * 1e3 } else { 0.0 };
            f += &format!("{:.4} vel {:.1} key {} {:?} dt {:.1} ms\n", e.0 as f64 / sr, e.1, e.2, e.3, dt);
        }
        std::fs::write(format!("{}.strokes.txt", a[2]), f).unwrap();
        let c: String = inst.drum.contact_log.iter().map(|(n, fmax)| format!("{:.2} ms {:.1} N\n", *n as f64 / sr * 1e3, fmax)).collect();
        std::fs::write(format!("{}.contacts.txt", a[2]), c).unwrap();
        let v: String = inst.drum.contact_vrel.iter().map(|x| format!("{x:.3}\n")).collect();
        std::fs::write(format!("{}.vrel.txt", a[2]), v).unwrap();
    }
    if want_force { let b: Vec<u8> = force.iter().flat_map(|x| x.to_le_bytes()).collect(); std::fs::write(format!("{}.force.f32", a[2]), b).unwrap(); }
    let lf: Vec<f64> = l.iter().map(|&x| x as f64).collect(); let rf: Vec<f64> = r.iter().map(|&x| x as f64).collect();
    // GAIN = fixed output gain (A/B files at one level); otherwise normalised to the peak
    let g = wav::write_stereo(&a[2], &lf, &rf, sr as u32, std::env::var("GAIN").ok().and_then(|v| v.parse().ok())).unwrap();
    println!("gain {g}");
}
