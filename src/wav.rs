//! Minimal 24-bit stereo WAV writer (no dependencies).
use std::io::Write;

pub fn write_stereo(path: &str, l: &[f64], r: &[f64], sr: u32, peak_norm: Option<f64>) -> std::io::Result<f64> {
    let peak = l.iter().chain(r.iter()).fold(0.0f64, |a, &b| a.max(b.abs())).max(1e-30);
    let gain = match peak_norm { Some(g) => g, None => 0.89 / peak };
    let n = l.len();
    let data_len = (n * 2 * 3) as u32;
    let mut f = std::io::BufWriter::new(std::fs::File::create(path)?);
    f.write_all(b"RIFF")?; f.write_all(&(36 + data_len).to_le_bytes())?; f.write_all(b"WAVE")?;
    f.write_all(b"fmt ")?; f.write_all(&16u32.to_le_bytes())?; f.write_all(&1u16.to_le_bytes())?;
    f.write_all(&2u16.to_le_bytes())?; f.write_all(&sr.to_le_bytes())?;
    f.write_all(&(sr * 6).to_le_bytes())?; f.write_all(&6u16.to_le_bytes())?; f.write_all(&24u16.to_le_bytes())?;
    f.write_all(b"data")?; f.write_all(&data_len.to_le_bytes())?;
    for i in 0..n {
        for s in [l[i], r[i]] {
            let v = (s * gain).clamp(-1.0, 1.0);
            let iv = (v * 8388607.0).round() as i32;
            f.write_all(&iv.to_le_bytes()[0..3])?;
        }
    }
    Ok(gain)
}
