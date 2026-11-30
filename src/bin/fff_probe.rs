//! fff strokes at low pitches (owner 2026-11-28: "fff、低い音程（C3より下）で時々、カチッ（バチッ）という音が入る").
//! For each size and pedal note, N strokes through the Instrument (humanize on, hands alternating): logs the mallet
//! contacts (a second contact of the same stroke = a rebound, heard as a click) and the >4 kHz peak of the first 30 ms.
//! Usage: fff_probe [velocity 1-127] [strokes]; OUT=dir writes one WAV per size/note.
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let vel: f32 = a.get(1).map(|v| v.parse::<f32>().unwrap()).unwrap_or(127.0) / 127.0;
    let nst: usize = a.get(2).map(|v| v.parse().unwrap()).unwrap_or(12);
    let sr = 48000.0;
    let blk = 256;
    let hp = |x: &[f32]| -> Vec<f64> { // crude 4 kHz high-pass (3 first-order sections)
        let c = (-2.0 * std::f64::consts::PI * 4000.0 / sr).exp();
        let mut y = x.iter().map(|&v| v as f64).collect::<Vec<_>>();
        for _ in 0..3 { let (mut px, mut py) = (0.0, 0.0); for v in y.iter_mut() { let o = c * (py + *v - px); px = *v; py = o; *v = o; } }
        y
    };
    for &(size, notes) in &[(32u32, &[38.0, 41.0, 44.0][..]), (29, &[41.0, 44.0, 47.0][..]), (26, &[45.0, 47.0, 49.0][..])] {
        for &note in notes {
            let mut p = DrumParams::drum(size);
            p.size_in = size;
            let mut d = Drum::new(p, sr);
            d.log_contacts = true;
            let mut i = Instrument::new(d);
            let (lo, hi) = timpani_core::ensemble::size_range(size);
            i.pedal_min = lo as f64 - 1.0; i.pedal_max = hi as f64 + 1.0;
            let mut s = Settings::default();
            s.pedal_note = note;
            let (mut l, mut r) = (vec![0f32; blk], vec![0f32; blk]);
            for _ in 0..40 { i.process(&s, &mut l, &mut r); }
            let gap = ((std::env::var("GAP").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.2)) * sr) as usize / blk;
            let mut out = vec![];
            let mut worst = (0.0f64, 0usize);
            let mut multi = 0;
            let mut rels = vec![];
            for k in 0..nst {
                let before = i.drum.contact_log.len();
                i.push_event(Event::NoteOn { t: 0, key: 60, vel });
                let start = out.len();
                for b in 0..gap { if b == 4.min(gap - 1) { i.push_event(Event::NoteOff { t: 0, key: 60 }); } i.process(&s, &mut l, &mut r); out.extend_from_slice(&l); }
                let n_contacts = i.drum.contact_log.len() - before;
                if n_contacts > 1 { multi += 1; }
                if k == 0 { let c = &i.drum.contact_log[before..]; println!("   contact of the first stroke: {:?} (samples, peak N) = {:.2} ms", c, c.first().map(|x| x.0 as f64 / sr * 1000.0).unwrap_or(0.0)); }
                let seg = &out[start..start + (0.03 * sr) as usize];
                let pk = seg.iter().fold(0f32, |m, &v| m.max(v.abs())) as f64;
                // high-pass from 50 ms before the stroke, so the filter has settled on the previous stroke's ringing
                let pre = start.saturating_sub((0.05 * sr) as usize);
                let hh = hp(&out[pre..start + seg.len()]);
                let h = &hh[start - pre..];
                let hpk = h.iter().fold(0f64, |m, &v| m.max(v.abs()));
                let rel = 20.0 * (hpk / pk.max(1e-12)).log10();
                let tpk = h.iter().enumerate().fold((0, 0f64), |m, (j, &v)| if v.abs() > m.1 { (j, v.abs()) } else { m }).0 as f64 / sr * 1000.0;
                rels.push(format!("{rel:.0}@{tpk:.1}ms"));
                if rel > worst.0 || k == 0 { worst = (rel.max(if k == 0 { -999.0 } else { worst.0 }), k); }
                if n_contacts > 1 {
                    let logs: Vec<String> = i.drum.contact_log[before..].iter().map(|(n, f)| format!("{n} smp {f:.0} N")).collect();
                    println!("   {size}\" {} stroke {k}: {n_contacts} contacts ({}), >4 kHz peak {rel:.1} dB re peak", note_name(note), logs.join(", "));
                }
            }
            println!("   {}", rels.join(" "));
            println!("{size}\" {} vel {:.0}: {multi}/{nst} strokes with a rebound, worst >4 kHz peak {:.1} dB (stroke {})", note_name(note), vel * 127.0, worst.0, worst.1);
            if let Ok(dir) = std::env::var("OUT") {
                let o: Vec<f64> = out.iter().map(|&v| v as f64).collect();
                timpani_core::wav::write_stereo(&format!("{dir}/fff_{size}_{}.wav", note as i32), &o, &o, sr as u32, Some(1.0)).unwrap();
            }
        }
    }
}
