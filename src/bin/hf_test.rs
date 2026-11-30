//! ROADMAP §2.3 high-frequency extension + local stiffening: single strikes for analysis (no default changes).
//!   cargo run --release --bin hf_test        -> out/proto/hf_<config>_<dyn>.wav, timing
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;

fn main() {
    std::fs::create_dir_all("out/proto").unwrap();
    let sr = 48000.0;
    let now = DrumParams::drum_26();
    let mut k9 = DrumParams::drum_26(); k9.local_k3 = 1e9;
    let mut k9hf = k9.clone(); k9hf.hf_j_max = 250.0;
    let mut hf = DrumParams::drum_26(); hf.hf_j_max = 250.0;
    let mut ring = k9hf.clone(); ring.local_ring = true;
    let mut ring10 = ring.clone(); ring10.local_k3 = 1e10;
    let only: Vec<String> = std::env::args().skip(1).collect();
    let dflt = DrumParams::drum_26();
    let mut nohf = DrumParams::drum_26(); nohf.hf_j_max = 0.0;
    let mut nok3 = DrumParams::drum_26(); nok3.local_k3 = 0.0;
    let mut nocasc = DrumParams::drum_26(); nocasc.casc_k = 0.0;
    let mut v044 = DrumParams::drum_26(); v044.hf_j_max = 0.0; v044.local_k3 = 0.0; v044.casc_k = 0.0;
    let mut radm = DrumParams::drum_26(); radm.rad_m = 1e6; radm.pick_m0 = 1.0;
    let og = |x: f64, k: usize, g: f64, hf: f64| { let mut p = DrumParams::drum_26(); p.vk_x_max = x; p.vk_topk = k; p.vk_offgain = g; p.hf_j_max = hf; p };
    let cs = |k: f64, pw: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_p = pw; x };
    let cl = |k: f64, pw: f64, jhi: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_p = pw; x.casc_local = true; x.casc_j_hi = jhi; x };
    let ce = |k: f64, j: f64, a: f64, r: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_local = true; x.casc_j_hi = j; x.casc_att_ms = a; x.casc_rel_ms = r; x };
    let ct = |k: f64, j: f64, tp: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_local = true; x.casc_j_hi = j; x.casc_j_taper = tp; x.casc_att_ms = 1.5; x.casc_rel_ms = 12.0; x };
    let cv = |k: f64, att: f64, rel: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_local = true; x.casc_j_hi = 130.0; x.casc_j_taper = 60.0; x.casc_att_ms = att; x.casc_rel_ms = rel; x };
    let cw = |jhi: f64, jlo: f64, mg: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = 800.0; x.casc_local = true; x.casc_j_hi = jhi; x.casc_j_taper = 60.0; x.casc_att_ms = 4.0; x.casc_rel_ms = 30.0; x.casc_v_lo = 3.9; x.casc_v_hi = 6.1; x.casc_j_lo = jlo; x.casc_mid_gain = mg; x };
    let cb = |bands: bool, smooth: bool| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = 800.0; x.casc_local = true; x.casc_j_hi = 130.0; x.casc_j_taper = 60.0; x.casc_att_ms = 4.0; x.casc_rel_ms = 30.0;
        x.casc_v_lo = vel_to_speed(115.0 / 127.0); x.casc_v_hi = vel_to_speed(125.0 / 127.0); x.casc_j_lo = 22.0; x.casc_mid_gain = 2.0; x.casc_j_shelf = 95.0; x.casc_shelf_gain = 0.7; x.casc_bands = bands; x.casc_band_smooth = smooth; x };
    let cu = |att: f64, lp: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = 450.0; x.casc_local = true; x.casc_j_hi = 130.0; x.casc_j_taper = 60.0; x.casc_att_ms = att; x.casc_rel_ms = 12.0; x.casc_u_lp = lp; x };
    let nz = |a: f64| { let mut x = DrumParams::drum_26(); x.local_k3 = 1e9; x.hf_j_max = 250.0; x.contact_noise = a; x };
    for (name, p) in [("now", now), ("k9", k9), ("hf", hf), ("k9hf", k9hf), ("ring9", ring), ("ring10", ring10), ("dflt", dflt), ("nohf", nohf), ("nok3", nok3), ("nocasc", nocasc), ("v044", v044), ("radm", radm), ("o4", { let mut x = cb(true, false); x.casc_onset_ms = 4.0; x }), ("o6", { let mut x = cb(true, false); x.casc_onset_ms = 6.0; x }), ("b0", cb(false, false)), ("b1", cb(true, false)), ("b2", cb(true, true)), ("w1", cw(130.0, 30.0, 1.0)), ("w2", cw(115.0, 30.0, 1.0)), ("w3", cw(130.0, 22.0, 2.0)), ("v3", cv(800.0, 4.0, 30.0)), ("v2", cv(800.0, 3.0, 20.0)), ("v3", cv(800.0, 4.0, 30.0)), ("v4", cv(650.0, 3.0, 20.0)), ("u1", cu(1.5, 0.0)), ("u2", cu(3.0, 0.0)), ("u3", cu(5.0, 0.0)), ("u4", cu(1.5, 6000.0)), ("t0", ct(250.0, 110.0, 0.0)), ("t1", ct(450.0, 130.0, 60.0)), ("t2", ct(300.0, 110.0, 50.0)), ("t3", ct(300.0, 130.0, 60.0)), ("e1", ce(400.0, 110.0, 1.0, 6.0)), ("e2", ce(250.0, 110.0, 1.5, 12.0)), ("e3", ce(500.0, 120.0, 1.0, 4.0)), ("l1", cl(1000.0, 2.0, 120.0)), ("l3", cl(1000.0, 2.0, 100.0)), ("l10", cl(1500.0, 2.0, 100.0)), ("c10", cs(10.0, 2.0)), ("c30", cs(30.0, 2.0)), ("c100", cs(100.0, 2.0)), ("c300", cs(300.0, 2.0)), ("rcv1", { let mut x = DrumParams::drum_26(); x.rc_vel_exp = 1.0; x }), ("rcv1hf", { let mut x = DrumParams::drum_26(); x.rc_vel_exp = 1.0; x.hf_j_max = 250.0; x }), ("og6_3_10", og(6.0, 3, 10.0, 0.0)), ("og6_3_30", og(6.0, 3, 30.0, 0.0)), ("og6_3_30hf", og(6.0, 3, 30.0, 250.0)), ("og4_3_30", og(4.0, 3, 30.0, 0.0)), ("nz01", nz(0.1)), ("nz03", nz(0.3)), ("nz1", nz(1.0)), ("nz3", nz(3.0))] {
        if !only.is_empty() && !only.iter().any(|o| o == name) { continue; }
        let d0 = Drum::new(p.clone(), sr);
        let nm = d0.n_modes();
        for (dn, vel) in [("p", TEST_VELOCITIES[0].1), ("mf", TEST_VELOCITIES[1].1), ("f", TEST_VELOCITIES[2].1), ("ff", TEST_VELOCITIES[3].1), ("fff", TEST_VELOCITIES[4].1)] {
            let mut d = Drum::new(p.clone(), sr); d.out_gain = OUT_GAIN; d.set_pitch(TEST_F11, 0.0);
            for _ in 0..2400 { d.tick(); }
            let rc: f64 = std::env::var("RC").ok().and_then(|v| v.parse().ok()).unwrap_or(MalletType::MEDIUM.r_contact);
            let base_m = match std::env::var("MALLET").as_deref() { Ok("hard") => MalletType::HARD, Ok("wood") => MalletType::WOOD, Ok("soft") => MalletType::SOFT, _ => MalletType::MEDIUM };
            let rc: f64 = std::env::var("RC").ok().and_then(|v| v.parse().ok()).unwrap_or(base_m.r_contact);
            d.strike(Strike { mallet: MalletType { r_contact: rc, ..base_m }, velocity: vel_to_speed(vel as f64), r: 0.75, theta: 0.18 });
            let n = (2.0 * sr) as usize;
            let t = std::time::Instant::now();
            let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
            let mut worst = 0f64; let blk = 480;
            for k in 0..n {
                let tb = if k % blk == 0 { Some(std::time::Instant::now()) } else { None };
                let (a, b) = d.tick(); l.push(a); r.push(b);
                let _ = tb;
                if k % blk == blk - 1 { }
            }
            let avg1 = t.elapsed().as_secs_f64() / 2.0 * 100.0;
            // second pass for the peak: time 10 ms blocks of a fresh run
            if std::env::var("NOPEAK").is_err() {
                let mut d2 = Drum::new(p.clone(), sr); d2.out_gain = OUT_GAIN; d2.set_pitch(TEST_F11, 0.0);
                for _ in 0..2400 { d2.tick(); }
                let rc: f64 = std::env::var("RC").ok().and_then(|v| v.parse().ok()).unwrap_or(MalletType::MEDIUM.r_contact);
                d2.strike(Strike { mallet: MalletType { r_contact: rc, ..MalletType::MEDIUM }, velocity: vel_to_speed(vel as f64), r: 0.75, theta: 0.18 });
                // time only the first 100 ms after the strike (the strike component's busiest part), 10 runs of each block, take the median
                let mut per: Vec<f64> = vec![];
                for _ in 0..10 {
                    let tb = std::time::Instant::now(); for _ in 0..blk { d2.tick(); } per.push(tb.elapsed().as_secs_f64() / (blk as f64 / sr));
                }
                per.sort_by(|a, b| a.partial_cmp(b).unwrap());
                worst = per[per.len() / 2].max(per[0]);
            }
            let cpu = format!("{avg1:.0}% avg over 2 s, first 100 ms after the strike (median 10 ms block) {:.0}%", worst * 100.0);
            let peak = l.iter().chain(r.iter()).fold(0f64, |a, &b| a.max(b.abs()));
            let mono: Vec<f64> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
            let finite = mono.iter().all(|v| v.is_finite());
            let g = if finite { timpani_core::measure::measure(&mono, sr, Some(TEST_F11)).glide_cents } else { f64::NAN };
            println!("{name:>5} {dn:>4}: modes {nm}, {cpu} of one core, peak {:.1} dBFS, glide {g:.1} cent{}", 20.0 * peak.log10(), if finite { "" } else { " UNSTABLE" });
            wav::write_stereo(&format!("out/proto/hf_{name}_{dn}.wav"), &l, &r, sr as u32, Some(1.0)).unwrap();
        }
    }
}
