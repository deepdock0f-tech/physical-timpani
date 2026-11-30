//! A/B variants for listening (ROADMAP §3). Written at the engine's own level (OUT_GAIN, no normalisation).
//!
//! 2026-11-25 (5): the loss model (ROADMAP §2.1). Strikes p / mf / f / ff / fff (velocities 57/76/102/114/127,
//! current speed curve), 2.5 s apart, at the reference pitch TEST_F11, Medium, r/a 0.75, directly on the Drum.
//! Only the loss differs:
//!   now      γ = 1.2 + 14 (f/1k)² + [m=0] 40
//!   table    γ = γ_rad (physical model, src/radiation_table.rs, s_rad 1) + 0.74
//!   table+m0 table + [m=0] 40 (the ear-chosen gamma_m0 kept on top)
//!   table+f2 table + 1.4 (f/1k)² (a tenth of today's frequency-dependent term)
//! Letters: K = table, L = now, M = table+f2, N = table+m0. Owner: "迫力は足りないがLが一番まとも。KやNは、変なリバーブがかかったようになっている。"
//! 2026-11-25 (6): keep today's damping of the HIGH modes but use the table for the low ones: table + g2 (f/1k)² with g2 = 4 or 8
//! (at the (4,1), ~280 Hz, this adds only 0.3–0.6 /s; at 2 kHz 16–32 /s). Letters: O = table + 8, P = now, Q = table + 4.
//! Owner: "OかQ... Oかな。でも、これの最大のやつが、音のイメージとしてはfに近い。" → O became the default (v0.4.4).
//! 2026-11-25 (7): output (ROADMAP §2.2). U = v0.4.4 (point pickups with rad_m 8 / pick_m0 5), V = radiation-based output
//! (weight ∝ sqrt(2 γ_rad M), sign of the multipole moment, cos/sin mθ at the channel azimuth). Told after the answer.
//! Owner: "断然U。Vは全然ダメ。" → output unchanged.
//! 2026-11-25 (8): fff "迫力（圧）" — owner: "擬似的にでもいいから、迫力（圧）のある音色が必要". Pseudo-physical von Kármán
//! (src/vk.rs): few stress shapes (stress-free rim), sparse coupling (top 1 off-diagonal per row), stress × gain.
//! F = κa < 6 (5 shapes), gain 10; G = v0.4.4; H = κa < 4 (1 shape, axisymmetric), gain 20. Told after the answer.
//! Owner: "Gが一番まとも。ほかはfffで音程がおかしくなってる。でもGでも全然「強打」した感じがない。" → unchanged.
//! 2026-11-25 (9): attack "歪み" — owner: "アタック時の音の歪が足りない". Local stiffening under the mallet (local_k3):
//! I = K3 1e10, J = v0.4.4, K2 = K3 1e9. Told after the answer.
//! Owner: "K2かな。でも、まだ歪み感足りないけど。"
//! 2026-11-25 (10): attack roughness. All with local_k3 1e9 (K2), except W1 = v0.4.4.
//! W2 = K2; W3 = K2 + HF extension (j < 250) + contact noise 1.0; W4 = K2 + HF + contact noise 0.3. Told after the answer.
//! Owner: "W3、W4はクリック音が入ってて…絶対ダメ。W1とW2は似てるが、W2の方がマシ。" → W2 became the default (v0.4.5).
//! 2026-11-25 (11): the high-mode extension alone (owner asked to separate it from the contact noise):
//! X1 = v0.4.5, X2 = v0.4.5 + hf_j_max 250 (no contact noise). Also, since the 2.5–5 kHz deficit is set mainly by the
//! output weight 1/(1+(m/rad_m)²) (class C, chosen 2026-11-24 with the old loss formula): X3 = rad_m 16, X4 = rad_m 32.
//! Told after the answer. Owner: "X3、X4は…pやmfの響きがおかしい。X2が一番まとも。"
//! 2026-11-25 (12): owner's idea "fff の打撃成分だけを別の式で生成して、重ねる": casc_k (pseudo strike component,
//! level ∝ (ΔT/T)², white in time, through the high modes j ≥ 30 at the strike's edge ring), on top of X2 (hf_j_max 250).
//! Y1 = X2, Y2 = casc_k 30, Y3 = casc_k 100. Owner: "方向性としてはいいね。Y3が見込みありそう。ただ…ティンパニの上に何か薄い板を
//! 乗せて叩いているような感じで、ザラつきの部分がブレンドしていない。あと、やっぱり迫力が足りない。"
//! 2026-11-25 (13): blend — the level follows the LOCAL slope² at the strike (swings with the drum's own motion),
//! and only modes j < 150 (no extra 6–12 kHz). Z1 = Y3, Z2 = local casc_k 300, Z3 = local casc_k 1000.
//! Owner: "Z3が一番良い。ただ、ザラつきの部分、ちょっと高音成分強すぎる。" (+ ChatGPT: 5–10 kHz ~11 dB high, 2.5–5 kHz fine; lower casc_j_hi)
//! 2026-11-25 (14): Q1 = Z3 (j < 150, k 1000), Q2 = j < 120 k 1000, Q3 = j < 100 k 1000, Q4 = j < 100 k 600.
//! Owner: "Q2かQ3が良い感じ。" + own 2 ms analysis: Q3's 5–10 kHz jumps ~9 dB at 4–6 ms, the reference stays flat; smooth envelope.
//! 2026-11-25 (15): peak-follower envelope on the level. S1 = Q3; S2 = k 400, j < 110, att 1 ms, rel 6 ms;
//! S3 = k 500, j < 120, att 1 ms, rel 4 ms; S4 = k 250, j < 110, att 1.5 ms, rel 12 ms.
//! Owner: "S4が一番いい感じがした。でもまだ、ちょっとアタックがペチッて言ってる。" (+ ChatGPT: 5–10 kHz max ~9 dB above the
//! reference; taper the top instead of cutting). 2026-11-25 (16): raised-cosine taper of the strike component over the top
//! modes (casc_j_taper), envelope as S4. T1 = S4; T2 = k 450, j < 130, taper 60; T3 = k 300, j < 130, taper 60.
//! Owner: "T2かT3" + own analysis: keep T2's band balance, change only the time envelope (att 1.5 → ~3 ms); if not better,
//! a smoother, correlated u(t) as a separate variable. 2026-11-25 (17): U1 = T2; U2 = att 3 ms; U3 = att 5 ms;
//! U4 = T2 + u(t) low-passed at 6 kHz (casc_u_lp).
//! Owner: "U2だね。" + analysis: U2 is ~6 dB weaker than the reference overall; keep the 4–6 ms peak down, leave a natural tail at 8–12 ms.
//! 2026-11-25 (18): longer release + more strength. V1 = U2 (k 450, att 3, rel 12); V2 = k 800, att 3, rel 20;
//! V3 = k 800, att 4, rel 30; V4 = k 650, att 3, rel 20.
//! Owner: "V3だな。ただ、強打のアクセントがmfでも加算されているように聞こえる。強打のアクセントはff前後くらいから加え始めるくらいでいい。"
//! + keep casc_k, change only the mode weights: (1) slightly fewer top modes (less > 10 kHz), (2) a little more 1–2.5 kHz.
//! 2026-11-25 (19): all = V3 + speed gate smoothstep from f (3.9 m/s) to ff (6.1 m/s). W1 = gate only; W2 = + top j < 122
//! (taper 60); W3 = + modes from j = 22 and ×2 below j ≈ 60 (≈ 1–2.5 kHz).
//! Owner: "W3が一番いい感じ。114で全部だと早いな。ff(115)前後から入り始めてfff(125)くらいでピークになるくらいでいい。"
//! + keep 1–2.5 kHz, trim only 5–10 kHz a little ("ペチッ" remains slightly).
//! 2026-11-25 (20): gate from velocity 115 (6.2 m/s) to 125 (8.5 m/s). X1 = W3 + new gate; X2 = + ×0.7 above j ≈ 95;
//! X3 = + ×0.5 above j ≈ 95. Told after the answer.
//! 2026-11-25 (23): overtone balance of the sustain ((3,1)–(5,1) are 10–30 dB above the recording). Only the pickup differs:
//! B1 = now (points at r/a 0.55); B2 = points at r/a 0.30; B3 = microphone 10 cm above the head (each mode's near field
//! decays as exp(−k z)); B4 = 20 cm. Owner: B1 (now).
//! 2026-11-25 (24): fff "迫力" — the (1,1) share of the sustain falls with the dynamic (p −7 → fff −22 dB, recording ≈ −3)
//! because of the local stiffening (K3). P1 = now (K3 1e9), P2 = K3 1e8, P3 = K3 0. (All include the default strike
//! component Z2 + A3: drum_26() carries it since v0.4.6.)
//! Owner: "p2が一番筋がいいが、ちょっと音変わりすぎだな。「ざらつき」が大きすぎるのかね？" — yes: with K3 1e8 the strike
//! component's raw level at fff was 8.2e-3 vs 2.0e-3 (capped at 4e-3, i.e. about 2× / +6 dB).
//! 2026-11-25 (25): R1 = P1; R2 = K3 by dynamic (1e9 up to velocity 102 → 1e8 from 120, smooth); R3 = R2 with the strike
//! component capped at P1's level (casc_lvl_cap 2e-3).
//! Owner: "R3かな。でも、まだfffが極端に音変わりすぎに聞こえる。" fff_step (R3): between velocity 114 and 122 the 2.5–10 kHz share
//! of the first 30 ms jumps from −53 to −16 dB (the strike component: level ∝ slope⁴, gate 115→125), the glide doubles.
//! 2026-11-25 (26): T1 = R3; T2 = R3 with a gentler strike component (level ∝ slope², casc_k 15, gate 100 → 127, cap 0.2);
//! T3 = T2 with the K3 change spread over velocity 90 → 127.
//! Owner: "T1が一番まとも。T2やT3は、リバーブでもかけてるのかっていう感じ。" — the 2.5–10 kHz share stays high for seconds in T2/T3
//! (300–1000 ms: −29 vs T1 −47 dB; 1–2.4 s: −42 vs −82 dB): with level ∝ slope² the strike component follows the slow (1,1).
//! 2026-11-25 (27): keep R3 (slope⁴) but limit the component in time (× exp(−t/80 ms) after each strike) and open the gate
//! earlier. U1 = R3; U2 = R3 + time limit + gate 105 → 127; U3 = R3 + time limit + gate 110 → 127. Told after the answer.
//! Owner: "U1が一番まともだけど、やっぱりfffが異質すぎる" → compare every dynamic with the recordings (dyn_targets.py).
//! 2026-11-26 (28): p too bright. The Medium felt is so stiff that the 300 Hz–2.5 kHz shares of the attack stop growing
//! above mf (1–2.5 kHz −28/−26/−25 dB at mf/f/ff, recordings −48/−35/−26). V1 = now (drum_26, k_c 2e8); V2 = Medium
//! k_c 2e7; V3 = Medium k_c 1e7 (α 2.3, everything else as now, strike component and K3 as now).
//! Owner: "まあ、V3かな。ただ、fffでアタックに変なノイズ入っているように聞こえる。" "なんか、ffからfffにかけて音質が変化していなくて
//! アタックのノイズだけ取ってつけたように聞こえる。" — the >4 kHz part of the fff attack is all the strike component (without it
//! −80 dB); with the softer felt the attack itself has less edge, so the component stands out. W1 = V3; W2 = V3 without the
//! strike component (casc_k 0).
//! Owner: "W2だと、単に音量が上がっているだけで、強く叩いている、という感じが全くない。…ff->fff とかは、音量自体はそれほど
//! 変わっていなくて、音の緊張感というかそういう変化で「強く」聞こえるものじゃないの？"
//! 2026-11-26 (30): the head hardly swings into the nonlinear range: (1,1) glide f/ff/fff 1.5/5.7/13 cent vs recordings 9/18/56.
//! Contact 5 ms (longer than half a (1,1) period) and too little momentum. X1 = V3 (= W1); X2 = heavier mallet head (50 g),
//! softer felt (k_c 5e6) over a hard core reached after 6 mm (core_k 1e9), no strike component; X3 = X2 + strike component.
//! Owner on Y1: "さっきまでよりだいぶ良くなった。mfはちょっと弱すぎるかな。fffもそれなりに「強く叩いている」という感じが出ている。
//! でもちょっとバチっていう音するね。" → Y2 (see the comment at the variant).
//! All files share ONE common gain (loudest file peaks at −1 dBFS).
//! History (git): (1) CC20 = 0 radius d21bb6b, (2) felt 31e8e84, (3) speed curve 0690857, (4) speed curve extremes 7178342.
use timpani_core::instrument::*;
use timpani_core::targets::*;
use timpani_core::*;

fn main() {
    std::fs::create_dir_all("out/ab").unwrap();
    let sr = 48000.0;
    let mut base = DrumParams::drum_26(); base.rad_loss = false; // "now" = the loss formula before 2026-11-25 (6)
    let mut table = base.clone(); table.rad_loss = true; table.s_rad = 1.0; table.gamma_int = 0.74; table.gamma_int_f2 = 0.0; table.rad_keep_m0 = false;
    let mut table_m0 = table.clone(); table_m0.rad_keep_m0 = true;
    let mut table_f2 = table.clone(); table_f2.gamma_int_f2 = 1.4;
    let _ = (table_f2, table_m0);
    let mut t4 = table.clone(); t4.gamma_int_f2 = 4.0;
    let mut t8 = table.clone(); t8.gamma_int_f2 = 8.0;
    let _ = (t8, t4, base);
    let now = DrumParams::drum_26();
    let mut radout = DrumParams::drum_26(); radout.rad_output = true;
    let _ = radout;
    let mut f6 = DrumParams::drum_26(); f6.vk_x_max = 6.0; f6.vk_topk = 1; f6.vk_gain = 10.0;
    let mut h4 = DrumParams::drum_26(); h4.vk_x_max = 4.0; h4.vk_topk = 1; h4.vk_gain = 20.0;
    let _ = (f6, h4);
    let mut k10 = DrumParams::drum_26(); k10.local_k3 = 1e10;
    let mut k9 = DrumParams::drum_26(); k9.local_k3 = 1e9;
    let _ = k10;
    let nzv = |a: f64| { let mut x = DrumParams::drum_26(); x.local_k3 = 1e9; x.hf_j_max = 250.0; x.contact_noise = a; x };
    let _ = (k9, nzv(0.0));
    let mut hfx = DrumParams::drum_26(); hfx.hf_j_max = 250.0;
    let mut r16 = DrumParams::drum_26(); r16.rad_m = 16.0;
    let mut r32 = DrumParams::drum_26(); r32.rad_m = 32.0;
    let _ = (now, r16, r32);
    let cs = |k: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x };
    let _ = hfx;
    let cl = |k: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_local = true; x.casc_j_hi = 150.0; x };
    let clj = |k: f64, j: f64| { let mut x = DrumParams::drum_26(); x.hf_j_max = 250.0; x.casc_k = k; x.casc_local = true; x.casc_j_hi = j; x };
    let _ = (cs(0.0), cl(0.0));
    let ce = |k: f64, j: f64, a: f64, r: f64| { let mut x = clj(k, j); x.casc_att_ms = a; x.casc_rel_ms = r; x };
    let ct = |k: f64, j: f64, tp: f64| { let mut x = ce(k, j, 1.5, 12.0); x.casc_j_taper = tp; x };
    let cu = |att: f64, lp: f64| { let mut x = ct(450.0, 130.0, 60.0); x.casc_att_ms = att; x.casc_u_lp = lp; x };
    let cv = |k: f64, att: f64, rel: f64| { let mut x = ct(k, 130.0, 60.0); x.casc_att_ms = att; x.casc_rel_ms = rel; x };
    let _ = cu(0.0, 0.0);
    let cw = |jhi: f64, jlo: f64, mg: f64| { let mut x = cv(800.0, 4.0, 30.0); x.casc_j_hi = jhi; x.casc_v_lo = 3.9; x.casc_v_hi = 6.1; x.casc_j_lo = jlo; x.casc_mid_gain = mg; x };
    let cx = |sg: f64| { let mut x = cw(130.0, 22.0, 2.0); x.casc_v_lo = vel_to_speed(115.0 / 127.0); x.casc_v_hi = vel_to_speed(125.0 / 127.0); x.casc_j_shelf = 95.0; x.casc_shelf_gain = sg; x };
    let r3 = || { let mut p = DrumParams::drum_26(); p.local_k3_ff = 1e8; p.local_k3_v_lo = vel_to_speed(102.0 / 127.0); p.local_k3_v_hi = vel_to_speed(120.0 / 127.0); p.casc_lvl_cap = 2e-3; p };
    let tl = |lo: f64| { let mut p = r3(); p.casc_time_ms = 80.0; p.casc_v_lo = vel_to_speed(lo / 127.0); p.casc_v_hi = vel_to_speed(1.0); p };
    let _ = tl(0.0);
    let soft = |kc: f64| MalletType { k_c: kc, ..MalletType::MEDIUM };
    let nocasc = || { let mut p = DrumParams::drum_26(); p.casc_k = 0.0; p };
    let heavy = MalletType { k_c: 5e6, mass: 0.05, core_d: 0.006, core_k: 1e9, core_alpha: 1.5, ..MalletType::MEDIUM };
    let _ = (heavy, nocasc());
    // 2026-11-26 (31): fitted to the 8 takes of every dynamic (analysis/fit_loss.py, fit_mic.py, fit_mallet.py → out/proto/fit_f.json)
    let fitted = || { let mut p = DrumParams::drum_26(); p.casc_k = 0.0; p.mic_z = 0.164; p.gamma_int = 0.14; p.gamma_int_f2 = 4.17;
        p.gamma_int_exp = 0.65; p.pick_r = 0.92; p.pick_th = [2.18, 2.18]; p.edge_gain = 10f64.powf(-2.453);
        p.contact_noise = 1.2e-5; p.noise_beta = 1.0; p };
    let fm = MalletType { k_c: 6.82e6 * (1e-3f64).powf(2.3 - 3.0), alpha: 3.0, lambda: 0.64, mass: 0.0229, ..MalletType::MEDIUM };
    let v3_speeds: [f64; 5] = [0.0; 5];
    // 2026-11-26 (32): refit with the time of the high part's peak and 5–10 kHz as targets and mf 2 dB louder
    // (out/proto/fit_g.json); fff held at 9 m/s, because at 14 m/s the impact makes an early slap (peak at 6 ms, the takes 25 ms)
    let fm2 = MalletType { k_c: 5.46e6 * (1e-3f64).powf(2.3 - 4.01), alpha: 4.01, lambda: 0.49, mass: 0.0242, ..MalletType::MEDIUM };
    let fitted2 = || { let mut p = fitted(); p.edge_gain = 10f64.powf(-2.45); p };
    let _ = fm;
    let dist = |d: f64| { let mut p = DrumParams::drum_26(); p.distance = d; p };
    let variants = [("DS1_close", DrumParams::drum_26(), MalletType::MEDIUM, [0.0; 5]), ("DS2_3m", dist(3.0), MalletType::MEDIUM, [0.0; 5]), ("DS3_8m", dist(8.0), MalletType::MEDIUM, [0.0; 5])];
    let _ = (soft(1e7), v3_speeds);
    let mut outs = vec![];
    for (name, p, mallet, speeds) in variants {
        let mut d = Drum::new(p, sr); d.out_gain = OUT_GAIN;
        d.set_pitch(TEST_F11, 0.0);
        let n = (13.0 * sr) as usize;
        let (mut l, mut r) = (Vec::with_capacity(n), Vec::with_capacity(n));
        let hits: Vec<usize> = (0..5).map(|k| (0.2 * sr) as usize + (k as f64 * 2.5 * sr) as usize).collect();
        for t in 0..n {
            if let Some(k) = hits.iter().position(|&h| h == t) {
                let sp = if speeds[k] > 0.0 { speeds[k] } else { vel_to_speed(TEST_VELOCITIES[k].1 as f64) };
                d.set_strike_intent(sp);
                d.strike(Strike { mallet, velocity: sp, r: 0.75, theta: 0.18 });
            }
            let (a, b) = d.tick(); l.push(a); r.push(b);
        }
        let peak = l.iter().chain(r.iter()).fold(0f64, |a, &b| a.max(b.abs()));
        println!("{name}: raw peak {:.1} dBFS", 20.0 * peak.max(1e-12).log10());
        outs.push((name, l, r, peak));
    }
    let g = 10f64.powf(-1.0 / 20.0) / outs.iter().map(|o| o.3).fold(0.0, f64::max);
    println!("common gain {:.1} dB for all files", 20.0 * g.log10());
    for f in std::fs::read_dir("out/ab").unwrap().flatten() { let _ = std::fs::remove_file(f.path()); }
    for (name, l, r, _) in outs { wav::write_stereo(&format!("out/ab/{name}.wav"), &l, &r, sr as u32, Some(g)).unwrap(); }
}
