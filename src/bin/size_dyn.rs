//! Single strikes on one drum size at chosen velocities, 2.5 s apart from 0.2 s, for the per-size dynamics tables
//! (analysis/dyn_targets_lib.py).   size_dyn <out.wav> <size> <f11 Hz> <vel,vel,...> [param=value ...]
//! Parameters: any of the names in `set` below (defaults otherwise), mallet=soft|medium|hard|wood, m.* = mallet values.
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let size: u32 = a[2].parse().unwrap(); let f11: f64 = a[3].parse().unwrap();
    // "90" right hand, "90L" left hand (theta_l)
    let left: Vec<bool> = a[4].split(',').map(|x| x.ends_with('L')).collect();
    let vels: Vec<f64> = a[4].split(',').map(|x| x.trim_end_matches('L').parse::<f64>().unwrap() / 127.0).collect();
    let mut p = DrumParams::drum(size); let mut m = MalletType::MEDIUM; let mut gain = 1.0; let mut gap = 2.5; let mut theta = THETA_RIGHT; let mut theta_l = THETA_LEFT;
    for kv in &a[5..] {
        let (k, v) = kv.split_once('=').unwrap();
        if k == "mallet" { m = match v { "soft" => MalletType::SOFT, "hard" => MalletType::HARD, "wood" => MalletType::WOOD, _ => MalletType::MEDIUM }; continue; }
        let x: f64 = v.parse().unwrap();
        match k {
            "gain" => gain = x, "theta" => theta = x, "theta_l" => theta_l = x, "gap" => gap = x,
            "pump_k" => p.pump_k = x, "pump_sref" => p.pump_sref = x, "contact_noise" => p.contact_noise = x, "noise_beta" => p.noise_beta = x,
            "edge_gain" => p.edge_gain = x, "edge_arc" => p.edge_arc = x, "edge_mix" => p.edge_mix = x,
            "patch_gain" => p.patch_gain = x, "patch_r" => p.patch_r = x, "mic_z" => p.mic_z = x, "pick_r" => p.pick_r = x,
            "pick_th" => p.pick_th = [x, x], "hc_eps" => p.hc_eps = x, "distance" => p.distance = x,
            "gamma_int" => p.gamma_int = x, "gamma_int_f2" => p.gamma_int_f2 = x, "gamma_int_exp" => p.gamma_int_exp = x,
            "nonlinear" => p.nonlinear = x > 0.0,
            // stiffness given at 1 mm (N), so that alpha changes the law around the same point
            "m.k1mm" => m.k_c = x * 1e3f64.powf(m.alpha), "m.alpha" => { let k1 = m.k_c * 1e-3f64.powf(m.alpha); m.alpha = x; m.k_c = k1 * 1e3f64.powf(x) }
            "m.lambda" => m.lambda = x, "m.mass" => m.mass = x, "m.rc" => m.r_contact = x,
            _ => panic!("unknown parameter {k}"),
        }
    }
    let sr = 48000.0;
    let mut d = Drum::new(p, sr); d.out_gain = OUT_GAIN; d.set_pitch(f11, 0.0); d.log_contacts = true;
    let hits: Vec<usize> = (0..vels.len()).map(|k| ((0.2 + k as f64 * gap) * sr) as usize).collect();
    let n = ((0.2 + vels.len() as f64 * gap) * sr) as usize + (0.5 * sr) as usize;
    let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for t in 0..n {
        if let Some(k) = hits.iter().position(|&h| h == t) {
            d.set_strike_intent(vel_to_speed(vels[k]));
            d.strike(Strike { mallet: m, velocity: vel_to_speed(vels[k]), r: 0.75, theta: if left[k] { theta_l } else { theta } });
        }
        let (x, y) = d.tick(); l.push(x); r.push(y);
    }
    wav::write_stereo(&a[1], &l, &r, sr as u32, Some(gain)).unwrap();
}
