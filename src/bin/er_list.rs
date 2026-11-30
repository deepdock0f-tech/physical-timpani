//! List the image sources (room::images) for a distance: delay, gain, bounces, and the energy per order.
use timpani_core::ensemble::room;
fn main() {
    let d: f64 = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(6.0);
    let x: f64 = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let mut im = [(0.0, 0.0, 0.0); room::MAX_IMAGES];
    let n = room::images(x, d, -0.3, &mut im);
    let mut e = [0.0; 4];
    let mut v: Vec<_> = im[..n].to_vec(); v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    for &(dt, g, o) in &v { e[o as usize] += g * g; if g > 0.15 { println!("{:6.1} ms  {:5.2} ({:5.1} dB)  order {}", dt * 1000.0, g, 20.0 * g.log10(), o); } }
    println!("{n} images; energy rel. direct by order 1/2/3: {:.1} / {:.1} / {:.1} dB, total {:.1} dB", 10.0 * e[1].log10(), 10.0 * e[2].log10(), 10.0 * e[3].log10(), 10.0 * (e[1] + e[2] + e[3]).log10());
}
