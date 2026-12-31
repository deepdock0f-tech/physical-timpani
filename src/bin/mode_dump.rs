//! What each mode contributes to one stroke: frequency, T60, output level.   mode_dump <size> <f11 Hz> <vel> [theta]
use timpani_core::instrument::*;
use timpani_core::*;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (size, f11, vel): (u32, f64, f64) = (a[1].parse().unwrap(), a[2].parse().unwrap(), a[3].parse().unwrap());
    let theta = a.get(4).map_or(0.18, |x| x.parse().unwrap());
    let sr = 48000.0; let mut d = Drum::new(DrumParams::drum(size), sr); d.out_gain = OUT_GAIN; d.set_pitch(f11, 0.0);
    d.strike(Strike { mallet: MalletType::MEDIUM, velocity: vel_to_speed(vel / 127.0), r: 0.75, theta });
    let nm = d.n_modes().min(260);
    let win = |d: &mut Drum, n: usize| { // RMS velocity and frequency (zero crossings) of every mode
        let mut s = vec![0.0; nm]; let mut z = vec![0usize; nm]; let mut p = vec![0.0; nm];
        for _ in 0..n { d.tick(); for i in 0..nm { let v = d.mode_vel(i); s[i] += v * v; if v * p[i] < 0.0 { z[i] += 1; } p[i] = v; } }
        (s.iter().map(|x| (x / n as f64).sqrt()).collect::<Vec<_>>(), z.iter().map(|&x| x as f64 * sr / 2.0 / n as f64).collect::<Vec<_>>())
    };
    for _ in 0..960 { d.tick(); }
    let (v1, _) = win(&mut d, 4800); let (v2, f) = win(&mut d, 4800);
    for i in 0..nm {
        let db = 20.0 * (v1[i] * d.pick_weight(0, i).abs() * sr + 1e-20).log10();
        let t60 = -60.0 * 0.1 / (20.0 * ((v2[i] + 1e-30) / (v1[i] + 1e-30)).log10());
        println!("{} {} {} {:.1} {:.2} {:.1}", d.m[i], d.n[i], d.is_sin[i] as u8, f[i], t60, db);
    }
}
