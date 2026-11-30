//! Objective sound metrics, computed the same way for the synth and for reference recordings.
//! No dependencies. Definitions are documented in PHYSICS.md §8 — change them only together with
//! the targets in `targets.rs` (re-measure the recordings), otherwise the comparison is meaningless.

use std::f64::consts::PI;

#[derive(Clone, Debug, Default)]
pub struct Metrics {
    pub f11: f64,
    /// (target ratio label, measured ratio to f11, level dB re (1,1)); NaN if not found
    pub partials: Vec<(f64, f64, f64)>,
    /// T60 (s) of (1,1), (2,1), (3,1), (4,1); NaN if not measurable
    pub t60: [f64; 4],
    /// envelope (10 ms RMS) relative to its peak at 0.15 s and 0.4 s after the peak, dB
    pub env_015: f64,
    pub env_040: f64,
    /// first 50 ms: energy fraction above 1 kHz / 3 kHz (dB), spectral centroid (Hz)
    pub attack_hf1k: f64,
    pub attack_hf3k: f64,
    pub attack_centroid: f64,
    /// 0.3–1.3 s: spectral centroid (Hz)
    pub sustain_centroid: f64,
    /// pitch of (1,1) at 0.06–0.31 s minus at 1.2–1.45 s, cents (tension-modulation glide)
    pub glide_cents: f64,
}

pub const PARTIAL_RATIOS: [f64; 4] = [1.504, 1.981, 2.443, 2.898];

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for s in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (s + k, s + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr; im[b] = im[a] - ti;
                re[a] += tr; im[a] += ti;
                let ncr = cr * wr - ci * wi; ci = cr * wi + ci * wr; cr = ncr;
            }
        }
        len <<= 1;
    }
}

/// Power spectrum of a Hann-windowed segment, zero-padded to n (power of two). Returns (power, bin Hz).
fn power_spectrum(x: &[f64], n: usize, sr: f64) -> (Vec<f64>, f64) {
    let mut re = vec![0.0; n]; let mut im = vec![0.0; n];
    let l = x.len().min(n);
    for i in 0..l { re[i] = x[i] * (0.5 - 0.5 * (2.0 * PI * i as f64 / (l - 1) as f64).cos()); }
    fft(&mut re, &mut im);
    ((0..n / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect(), sr / n as f64)
}

/// Windowed single-frequency DFT magnitude (Hann) of x.
fn tone_mag(x: &[f64], f: f64, sr: f64) -> f64 {
    let n = x.len(); let w = 2.0 * PI * f / sr;
    let (mut a, mut b) = (0.0, 0.0);
    for (i, &v) in x.iter().enumerate() {
        let h = 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos();
        a += v * h * (w * i as f64).cos(); b += v * h * (w * i as f64).sin();
    }
    (a * a + b * b).sqrt()
}

fn db(x: f64) -> f64 { 10.0 * x.max(1e-30).log10() }

/// `f11_hint`: expected (1,1) frequency (searched ±6 %); None = strongest peak in 70–250 Hz.
pub fn measure(mono: &[f64], sr: f64, f11_hint: Option<f64>) -> Metrics {
    let peak = mono.iter().fold(0.0f64, |a, &b| a.max(b.abs())).max(1e-30);
    let x: Vec<f64> = mono.iter().map(|v| v / peak).collect();
    let on = x.iter().position(|v| v.abs() > 0.1).unwrap_or(0).saturating_sub((0.003 * sr) as usize);
    let at = |t: f64| (on + (t * sr) as usize).min(x.len());
    let mut m = Metrics::default();

    // envelope
    let w = (0.01 * sr) as usize;
    let mut env = vec![0.0; x.len()]; let mut acc = 0.0;
    for i in 0..x.len() { acc += x[i] * x[i]; if i >= w { acc -= x[i - w] * x[i - w]; } env[i] = (acc.max(0.0) / w as f64).sqrt(); }
    let (ip, ep) = env.iter().enumerate().fold((0, 0.0), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
    let env_at = |t: f64| { let i = (ip + (t * sr) as usize).min(env.len() - 1); 20.0 * (env[i] / ep).max(1e-12).log10() };
    m.env_015 = env_at(0.15); m.env_040 = env_at(0.4);

    // sustain spectrum → f11, partials
    let n = 1 << 18;
    let (ps, df) = power_spectrum(&x[at(0.08)..at(1.5)], n, sr);
    let argmax = |lo: f64, hi: f64| { let (a, b) = ((lo / df) as usize, ((hi / df) as usize).min(ps.len() - 1));
        (a..=b).max_by(|&i, &j| ps[i].partial_cmp(&ps[j]).unwrap()).unwrap() };
    let k11 = match f11_hint { Some(f) => argmax(f * 0.94, f * 1.06), None => argmax(70.0, 250.0) };
    let refine = |k: usize| { if k == 0 || k + 1 >= ps.len() { return k as f64 * df; }
        let (a, b, c) = (db(ps[k - 1]), db(ps[k]), db(ps[k + 1])); let d = 0.5 * (a - c) / (a - 2.0 * b + c);
        (k as f64 + if d.is_finite() { d } else { 0.0 }) * df };
    m.f11 = refine(k11);
    for &r in &PARTIAL_RATIOS {
        let k = argmax(m.f11 * r * 0.97, m.f11 * r * 1.03);
        m.partials.push((r, refine(k) / m.f11, db(ps[k]) - db(ps[k11])));
    }

    // T60 per partial: frames of 8192 (Hann), hop 10 ms; fit from peak+0.15 s to peak+2.5 s above peak−45 dB
    let freqs = [m.f11, m.partials[0].1 * m.f11, m.partials[1].1 * m.f11, m.partials[2].1 * m.f11];
    let (nf, hop) = (8192usize, (0.01 * sr) as usize);
    for (q, &f) in freqs.iter().enumerate() {
        let mut ts = vec![]; let mut es = vec![];
        let mut s = on;
        while s + nf <= x.len() && ts.len() < 600 {
            ts.push((s - on) as f64 / sr + nf as f64 / 2.0 / sr); es.push(20.0 * tone_mag(&x[s..s + nf], f, sr).max(1e-12).log10());
            s += hop;
        }
        m.t60[q] = f64::NAN;
        if es.len() < 20 { continue; }
        let i0 = (0..40.min(es.len())).max_by(|&a, &b| es[a].partial_cmp(&es[b]).unwrap()).unwrap();
        let pts: Vec<(f64, f64)> = (0..es.len()).filter(|&i| ts[i] > ts[i0] + 0.15 && ts[i] < ts[i0] + 2.5 && es[i] > es[i0] - 45.0)
            .map(|i| (ts[i], es[i])).collect();
        if pts.len() < 8 { continue; }
        let nn = pts.len() as f64;
        let (sx, sy) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
        let (mx, my) = (sx / nn, sy / nn);
        let (sxy, sxx) = pts.iter().fold((0.0, 0.0), |a, p| (a.0 + (p.0 - mx) * (p.1 - my), a.1 + (p.0 - mx) * (p.0 - mx)));
        let slope = sxy / sxx;
        if slope < 0.0 { m.t60[q] = -60.0 / slope; }
    }

    // attack and sustain spectra
    let spec_stats = |seg: &[f64]| { let (p, d) = power_spectrum(seg, 1 << 15, sr);
        let tot: f64 = p.iter().sum(); let cen = p.iter().enumerate().map(|(k, v)| k as f64 * d * v).sum::<f64>() / tot;
        let above = |f: f64| p.iter().enumerate().filter(|(k, _)| *k as f64 * d > f).map(|(_, v)| v).sum::<f64>() / tot;
        (cen, db(above(1000.0)), db(above(3000.0))) };
    let (c, h1, h3) = spec_stats(&x[on..at(0.05)]);
    m.attack_centroid = c; m.attack_hf1k = h1; m.attack_hf3k = h3;
    m.sustain_centroid = spec_stats(&x[at(0.3)..at(1.3)]).0;

    // glide of (1,1): fine frequency search in two 0.25 s windows
    let fpeak = |t0: f64| { let seg = &x[at(t0)..at(t0 + 0.25)]; let mut best = (0.0, m.f11);
        let mut f = m.f11 * 0.95; while f < m.f11 * 1.05 { let v = tone_mag(seg, f, sr); if v > best.0 { best = (v, f); } f += 0.02; } best.1 };
    m.glide_cents = if x.len() > at(1.45) { 1200.0 * (fpeak(0.06) / fpeak(1.2)).log2() } else { f64::NAN };
    m
}

/// Read a PCM WAV (16/24/32-bit int or 32-bit float), return (mono mix, sample rate).
pub fn read_wav_mono(path: &str) -> Result<(Vec<f64>, f64), String> {
    let b = std::fs::read(path).map_err(|e| e.to_string())?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" { return Err("not a WAV file".into()); }
    let u16le = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as usize;
    let u32le = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    let (mut fmt, mut ch, mut sr, mut bits) = (0, 0, 0, 0);
    let mut p = 12;
    while p + 8 <= b.len() {
        let (id, len) = (&b[p..p + 4], u32le(p + 4));
        let body = p + 8;
        if id == b"fmt " { fmt = u16le(body); ch = u16le(body + 2); sr = u32le(body + 4); bits = u16le(body + 14);
            if fmt == 0xFFFE { fmt = u16le(body + 24); } }
        if id == b"data" {
            let end = (body + len).min(b.len()); let bps = bits / 8; let frame = bps * ch;
            if ch == 0 || bps == 0 { return Err("data before fmt".into()); }
            let mut out = Vec::with_capacity((end - body) / frame);
            let mut i = body;
            while i + frame <= end {
                let mut s = 0.0;
                for c in 0..ch { let o = i + c * bps;
                    s += match (fmt, bits) {
                        (1, 16) => i16::from_le_bytes([b[o], b[o + 1]]) as f64 / 32768.0,
                        (1, 24) => (i32::from_le_bytes([0, b[o], b[o + 1], b[o + 2]]) >> 8) as f64 / 8388608.0,
                        (1, 32) => i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f64 / 2147483648.0,
                        (3, 32) => f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) as f64,
                        _ => return Err(format!("unsupported format {fmt}/{bits} bit")),
                    }; }
                out.push(s / ch as f64); i += frame;
            }
            return Ok((out, sr as f64));
        }
        p = body + len + (len & 1);
    }
    Err("no data chunk".into())
}
