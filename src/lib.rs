//! timpani_core — modal physical model of one timpani (prototype v0.1)
//!
//! Model (see design doc §3–4):
//!   M_i q_i'' + 2 M_i γ_i q_i' + T k_i² q_i = Σ_j f_j φ_i(x_j)  − p_cav S_i − ΔT_nl k_i² q_i
//!   M_i  = σ (1 + μ_i) + ΔM_i(cloth)       μ_i : air mass loading (fitted law)
//!   p_cav = ρ c² / V · Σ_{m=0} S_i q_i       S_i = ∫ φ_i dS   (kettle air spring)
//!   ΔT_nl = E H / (2(1-ν²)) · (1/πa²) Σ k_i² q_i²         (Berger tension modulation)
//! Forces f_j: mallets (Hunt–Crossley contact, implicit scalar solve), hand (implicit 6-point damper+spring).
//! State is never reset by a strike: every strike only adds a mallet object.

pub mod bessel;
pub mod wav;
pub mod instrument;
pub mod ensemble;
pub mod measure;
pub mod targets;
pub mod vk;
pub mod ritz;
pub mod radiation_table;
pub mod size_tables;

use std::f64::consts::PI;

pub const NR: usize = 512; // radial table resolution

#[derive(Clone, Debug)]
pub struct DrumParams {
    pub radius: f64,      // m
    pub sigma: f64,       // membrane surface density kg/m²
    pub e_mod: f64,       // Young's modulus Pa (Mylar ~ 4.5e9)
    pub thickness: f64,   // m
    pub poisson: f64,
    pub rho_air: f64,
    pub c_air: f64,
    pub volume: f64,      // kettle volume m³
    pub size_in: u32,     // nominal size in inches (32, 29, 26, 23, 20): selects the radiation table and overtone ratios
    pub air_a: f64,       // μ = air_a · j^(-air_p); air_a scales ∝ radius a (μ ∝ ρ a / σ)
    pub air_p: f64,
    pub gamma_base: f64,  // 1/s
    pub gamma_f2: f64,    // 1/s at 1 kHz, ∝ f²
    pub gamma_m0: f64,    // extra radiation loss for axisymmetric modes, 1/s
    pub j_max: f64,       // keep modes with Bessel zero below this
    pub m_max: usize,
    pub nonlinear: bool,
    /// > 0: the Berger tension uses only the strain of the modes with j below this (experiment, owner 2026-11-28 click)
    pub berger_j_max: f64,
    /// > 0: the uniform tension follows the strain with this time constant (s): the stretch spreads over the head at
    /// the in-plane wave speed (≈ a / c_p) instead of instantly (experiment, owner 2026-11-28 click)
    pub berger_tau_s: f64,
    /// Hunt–Crossley: smooth the damping factor (1 + λ δ̇) near zero with this width (0 = clip at 0 as before). Class D.
    pub hc_eps: f64,
    /// > 0: reference strain for the pump's saturation (see tick). 0 = fixed η (as before). Class D.
    pub pump_eta_s: f64,
    /// > 0: reference strain of the pump's S² law (see tick). 0 = gain ∝ S (as before). Class D.
    pub pump_sref: f64,
    pub block: usize,     // coefficient update block (samples)
    pub rad_m: f64,       // pickup weight 1/(1+(m/rad_m)^2): crude radiation roll-off with angular order
    pub pick_m0: f64,     // extra pickup weight of axisymmetric modes (monopole radiation, the 'thud')
    pub vk_x_max: f64,    // EXPERIMENTAL von Kármán stress (vk.rs): keep stress functions with κa < this; 0 = off (default)
    pub vk_decim: usize,  // recompute the von Kármán stress every this many samples (the force is applied every sample)
    pub vk_tol: f64,      // drop coupling entries below this fraction of the largest (per stress function)
    pub vk_topk: usize,   // > 0: sparse pseudo-physical version (vk.rs build)
    pub vk_gain: f64,     // multiplies the von Kármán stress (1 = physical)
    pub vk_offgain: f64,  // multiplies only the off-diagonal coupling (energy transfer), 1 = physical
    pub ritz_x_max: f64,  // EXPERIMENTAL in-plane stretching with the rim held (ritz.rs), replaces Berger; 0 = off (default)
    pub ritz_j_cut: f64,  // only modes with Bessel zero below this take part in the Ritz coupling
    // EXPERIMENTAL loss model (ROADMAP §2.1), off by default: γ_i = s_rad·γ_rad(m,n; f11) + gamma_int + gamma_int_f2·(f/1kHz)²
    // (+ gamma_m0 for m = 0 if rad_keep_m0). γ_rad from src/radiation_table.rs (physical model, analysis/radiation_table.py).
    pub rad_loss: bool,
    pub s_rad: f64,        // class B: one scale of the physical radiation loss (fitted to the recording's (1,1) T60)
    pub gamma_int: f64,    // class D: internal loss (membrane, air viscosity, kettle wall), 1/s
    pub gamma_int_f2: f64, // class D: frequency-dependent internal loss, 1/s at 1 kHz
    pub gamma_int_exp: f64, // exponent of that term: gamma_int_f2·(f/1kHz)^gamma_int_exp (2 = as before; 0.5 = viscous boundary layer)
    pub rad_keep_m0: bool, // keep the ear-chosen gamma_m0 on top of the table (A/B)
    // EXPERIMENTAL output (ROADMAP §2.2), off by default: far-field weight of mode i ∝ sign(multipole moment) ·
    // sqrt(2 γ_rad,i M_i) · angular factor at the channel's azimuth (radiated power R_rad v² with R_rad = 2 γ_rad M).
    // Replaces the point pickups with rad_m / pick_m0. Normalised so that (1,1) at 114.85 Hz keeps its old weight.
    pub rad_output: bool,
    // EXPERIMENTAL local stiffening under the mallet (off when 0): while a mallet is in contact, the loaded patch of the
    // membrane feels an extra restoring force K3·w³ (w = membrane displacement under the mallet, Σ w_i q_i). Physical
    // picture: a large local deflection stretches the membrane strongly around the mallet only (in-plane strain ½|∇w|²
    // concentrated near the load); the Berger term averages this over the whole head and misses it. Conservative
    // (V = K3 w⁴ / 4), semi-implicit (linearised about q^n inside the contact solve). N/m³.
    pub local_k3: f64,
    // K3 by dynamic (owner 2026-11-25: P2 sounded right but changed too much): K3 moves smoothly (smoothstep in the played
    // speed) from local_k3 below local_k3_v_lo to local_k3_ff above local_k3_v_hi. local_k3_v_hi <= local_k3_v_lo: constant
    pub local_k3_ff: f64,
    pub local_k3_v_lo: f64,
    pub local_k3_v_hi: f64,
    // EXPERIMENTAL high-frequency extension (ROADMAP §2.3), off when hf_j_max <= j_max: modes with Bessel zero in
    // [j_max, hf_j_max) are represented by a stratified random subset (hf_per_band true Bessel modes per band of width
    // hf_band in j). Each representative stands for G modes of its band: its strike, pickup and hand weights are
    // multiplied by sqrt(G), so the band's average energy and output power are kept (the dense high modes add up
    // incoherently). Kettle coupling off for them (negligible volume).
    // PSEUDO-PHYSICAL contact roughness (off when 0): while in contact, a random force
    // contact_noise · 100 N · (v0 / 9 m/s)^noise_beta · u(t), u uniform in [−1, 1] (white; v0 = strike speed, so the
    // amplitude does not feed back through the contact force), acts on the membrane at the
    // contact (on a ring at the contact edge: φ_i·J0(k_i r_c)). Stands for the felt fibres / impact roughness that
    // the smooth Hunt–Crossley law leaves out. Strongly level dependent (beta > 1), so it matters only for hard strikes.
    pub contact_noise: f64,
    pub noise_beta: f64,
    pub local_ring: bool, // local stiffening acts on a ring at the contact edge (J0 filter) instead of the contact profile
    // PSEUDO-PHYSICAL (off when rc_vel_exp = 0): above rc_v_ref the effective contact radius of the pressure
    // distribution shrinks, r = r_c·(v/rc_v_ref)^(−rc_vel_exp) (felt hardening at large compression concentrates the
    // pressure under the core). Changes only the spatial excitation of a strike, so no click.
    // PSEUDO-PHYSICAL strike component (owner's idea 2026-11-25: generate the fff strike part by a separate formula and
    // layer it): a random force casc_k · 100 N · (ΔT/T)^casc_p · u(t), u white in [−1, 1], ΔT/T = the Berger strain
    // measure (C_nl Σ k² q²)/T — smooth, large only for hard strikes, decaying with the membrane's motion. It acts on the
    // edge ring of the latest strike and sounds through the membrane's own (high) modes, standing in for the energy
    // cascade of the full von Kármán model (proto_nl) that is too heavy for real time. Off when casc_k = 0.
    pub casc_k: f64,
    pub casc_p: f64,
    pub casc_time_ms: f64, // > 0: the strike component also fades with time after each strike, × exp(−t/τ); 0 = off
    pub casc_lvl_cap: f64, // upper limit of the raw level (safety; 4e-3 ≈ 2× a default Medium fff strike)
    // casc_local: the level follows the LOCAL slope² at the latest strike, (w_s / r_c)², w_s = Σ_{j<15} ring_i q_i —
    // it swings twice per period of the low modes (the stress of the real cascade does), so the strike component is
    // modulated together with the drum instead of a steady hiss. casc_j_hi: highest Bessel zero that receives it.
    pub casc_local: bool,
    pub casc_j_hi: f64,
    // smooth envelope of the strike component's level (owner 2026-11-25: Q3's high band jumps up ~9 dB at 4–6 ms):
    // a peak follower on (level)^casc_p with attack casc_att_ms and release casc_rel_ms; 0 = off (instantaneous level)
    pub casc_att_ms: f64,
    pub casc_j_taper: f64, // > 0: the strike component's weight falls smoothly (raised cosine) over [casc_j_hi − taper, casc_j_hi)
    pub casc_rel_ms: f64,
    // strike-speed gate of the strike component (owner: "ff 前後くらいから加え始める"): factor smoothstep((v0 − lo)/(hi − lo))
    // of the latest strike's speed, applied before the envelope (so it fades, never switches). hi <= lo: off (factor 1)
    pub casc_v_lo: f64,
    pub casc_v_hi: f64,
    // Wood stick: its own gate (the stick recordings have noise-like highs at every dynamic). hi <= lo: same as casc_v_*
    pub casc_wood_v_lo: f64,
    pub casc_wood_v_hi: f64,
    // mode weights of the strike component: modes with casc_j_lo <= j < casc_j_mid get casc_mid_gain (linear blend over
    // ±10 around casc_j_mid), the rest 1; then the top taper. Defaults keep the earlier behaviour (lo 30, gain 1).
    pub casc_j_lo: f64,
    pub casc_j_mid: f64,
    pub casc_mid_gain: f64,
    pub casc_j_shelf: f64,  // modes with j above this (blend ±10) get casc_shelf_gain (5–10 kHz trim)
    pub casc_shelf_gain: f64,
    // casc_bands: three mutually independent drives u_b(t) for j < 60, 60 ≤ j < 95, j ≥ 95 (instead of one u for all).
    // casc_band_smooth: each u_b is low-passed (one pole at 2× its band's centre frequency) and rescaled so that its power
    // density at the band centre equals the white drive's — the band energies stay as with white drive.
    pub casc_bands: bool,
    pub casc_onset_ms: f64, // > 0: the strike component alone fades in over this time after each strike (smoothstep); 0 = off
    pub casc_band_smooth: bool,
    pub casc_u_lp: f64,    // > 0: the random drive u(t) is smoothed by a one-pole low-pass at this frequency (Hz), renormalised
    pub rc_vel_exp: f64,
    pub rc_v_ref: f64,
    pub hf_j_max: f64,
    pub hf_band: f64,
    pub hf_per_band: usize,
    // the high-mode extension is struck only by mallets with contact radius >= hf_min_rc. With narrow contacts (Hard
    // 10 mm, Wood 6 mm) its sparse representatives ring 4–12 kHz for ~3 ms and sound like a click (owner 2026-11-25:
    // Hard and Wood "カチッ"; Wood without it (D3) preferred). 0 = every mallet.
    pub hf_min_rc: f64,
    // pickups (ROADMAP §2.2): radius of the two pickup points (fraction of a) and, if > 0, the radius (m) of the area they
    // average over (factor 2 J1(kR)/(kR), a microphone above the head hears an area, not a point)
    pub pick_r: f64,
    pub pick_area: f64,
    // microphone height above the head (m), > 0: each mode's pressure falls off as exp(−k_i z) on the way up (the head's
    // modes are all slower than sound, so their near fields are evanescent; k_i = j/a). The m = 0 'thud' term (net volume
    // flow, which does radiate) is not attenuated. Normalised to (1,1). 0 = off (point on the head)
    pub mic_z: f64,
    // EXPERIMENTAL sound of the mallet head itself (off when 0): the head decelerates by F/m during the contact and
    // radiates like a small rigid sphere, a dipole whose far-field pressure follows the rate of change of the
    // acceleration, i.e. dF/dt. Output += impact_gain · dF/dt (both channels, scaled by out_gain).
    pub impact_gain: f64,
    // EXPERIMENT (0 = off): sound radiated by the struck part of the head straight to the microphone through the air
    // (arrives after R/c, long before the head's own waves reach the part under the microphone). The struck patch is
    // pushed with volume acceleration ≈ F/σ, so in a baffle p ≈ ρ0 F(t − R/c) / (2π σ R). Output += direct_gain ·
    // F(t − (R − mic_z)/c) / R (scaled by out_gain); the gain sets this pressure against the modal pickup's units.
    pub direct_gain: f64,
    // > 0: sound of the struck patch through the air (its velocity from the modes, weighted like the last stroke's contact,
    // differentiated, delayed by (R - mic_z)/c, / R). Class D (owner 2026-11-28).
    pub patch_gain: f64,
    pub patch_r: f64, // radius of the radiating patch (m, 0 = the contact weights as they are). Class D.
    // pickups weighted by the radiation of subsonic modes (> 0): amplitude ∝ (k_11 / k_i)^rad_beta for k_i > k_11.
    // The head's modes are slower than sound; above the lowest ones they radiate mainly from the rim and their
    // radiation efficiency falls like a power of k (not the plane-wave exp(−k z)). 0 = off
    pub rad_beta: f64,
    // radiation from the rim (> 0): the head's waves are slower than sound, so away from the head the near field of a mode
    // dies out (mic_z) and what reaches the microphone of the higher modes is mainly radiated where the head is clamped.
    // Modelled as a line source on the rim ∝ the slope of the mode there: edge_gain · a · |∂φ/∂r|(a, θ_pickup). 0 = off
    pub edge_gain: f64,
    // > 0: the rim term is summed along the whole rim, each point weighted by 1/R (R = distance from the microphone, which
    // sits mic_z above (pick_r, pick_th)), instead of read at the one rim point under the microphone (0 = the point).
    // A point on the rim hears every wave front that reaches it at once (a sharp burst); a real microphone hears an arc.
    pub edge_arc: f64,
    /// > 0: the rim term is averaged over ±edge_win rad around the point under the microphone (Hann). 0 = the point. Class D.
    pub edge_win: f64,
    /// with edge_arc > 0: the share of the rim term taken from the arc (0 or ≥ 1 = all). Class D.
    pub edge_mix: f64,
    // > 0: the output is the sound pressure at a microphone mic_z above (pick_r, pick_th), from the whole head as a baffled
    // radiator (Rayleigh integral, every area element with its delay R/c and 1/R), at each mode's own frequency:
    // c_i = k_i ∫ φ_i e^{−j k_i R} / R dA (real part on the velocity, imaginary part 90° later). Replaces the point pickup,
    // its near-field factor, the monopole term and the rim term. The value scales the result ((1,1) keeps the point
    // pickup's weight at 1). 0 = off
    pub rayleigh: f64,
    // Distance of the listener (m; 0 = off = the fitted close microphone). Each mode's pickup goes from the close one
    // (whose near field dies out as e^{−(k_i − k_11)(d − d0)}, the head's waves being slower than sound) to its radiated
    // part ∝ √(2 γ_rad M) (the power it sends away, from the radiation table), with air absorption e^{−α(f) d}
    // (≈ 0.005 dB/m at 1 kHz, ∝ f^1.5, 20 °C / 50 %) and, if distance_level, the 1/d fall of level. d0 = mic_z.
    pub distance: f64,
    pub distance_level: bool,
    // the pickups of the statistical high-mode representatives carry √G as well (the value every fit so far used). This
    // double-counts: the output of a representative is then G times the incoherent sum of its G modes (≈ +10 dB just above
    // j_max; the cause of Wood's "ペチペチ", 2026-11-26). false = correct (√G only on the strike weight). Kept true until the
    // mallets and the rim/roughness levels are refitted without it.
    pub pick_grp: bool,
    // REDUCED von Kármán (0 = off): the non-uniform in-plane stress of a large swing pumps the higher modes parametrically
    // (pairs ω_i − ω_j ≈ Ω_low are dense up there, so the growth is broadband). Growth rate σ_i = pump_k · S · (ω_i/ω_1k)^pump_beta
    // for modes with j ≥ pump_j0, S = the Berger strain ΔT/T of the same sample. The high part then grows AFTER the strike
    // (as in the fff recordings, peak ≈ 25 ms) and stops by itself as S falls.
    pub pump_k: f64,
    pub pump_beta: f64,
    pub pump_j0: f64,
    // the wooden stick's own bending modes (0 = off), driven by the contact force of Wood strikes and heard directly:
    // a free–free beam (ratios 1, 2.756, 5.404, 8.933) at stick_f1 with quality factor stick_q; output gain stick_gain
    pub stick_gain: f64,
    pub stick_f1: f64,
    pub stick_q: f64,
    pub pump_eta: f64, // the pumping stops as the pumped modes' Σ k² q² approaches pump_eta × that of the driving modes (stands for
                       // the energy the pump must take from the low modes; without it a long loud swing runs away). 0 = no limit
    pub pick_th: [f64; 2], // angles of the two pickups (L, R), rad (class D; strikes are at θ ≈ 0.18)
}

impl DrumParams {
    /// 26" (66 cm) drum, Mylar 0.19 mm. Air law fitted to measured mode ratios of a 25" drum; losses are still guesses.
    /// A drum of another size (32, 29, 26, 23, 20 inch; ROADMAP §4.1). Everything as the 26" drum except what follows
    /// from the size: radius, kettle volume (1.03 × hemisphere of radius a), air-loading law (∝ a), microphone height
    /// (∝ a, so every mode's near-field factor stays the same), radiation table and overtone ratios (size_tables.rs).
    pub fn drum(size_in: u32) -> Self {
        let mut p = Self::drum_26();
        let k = match size_tables::SIZES_IN.iter().position(|&s| s == size_in) { Some(k) => k, None => return p };
        if size_in == 26 { return p; }
        let a = size_tables::SIZE_RADIUS[k];
        p.size_in = size_in; p.radius = a;
        p.volume = 1.03 * 2.0 / 3.0 * PI * a * a * a;
        p.air_a = 6.27 * a / 0.3175;
        p.mic_z *= a / 0.33;
        p
    }
    pub fn drum_26() -> Self {
        DrumParams {
            radius: 0.33, sigma: 0.262, e_mod: 4.5e9, thickness: 1.9e-4, poisson: 0.38,
            rho_air: 1.2, c_air: 343.0, size_in: 26, volume: 1.03 * 2.0 / 3.0 * PI * 0.33 * 0.33 * 0.33, // ≈ hemisphere of radius a (joint fit)
            air_a: 6.27 * 0.33 / 0.3175, air_p: 1.209, // μ = 6.27·(a/0.3175 m)·j^-1.209, joint fit of 3 datasets: analysis/fit_joint.py
            gamma_base: 1.2, gamma_f2: 14.0, gamma_m0: 40.0, // m0: strong monopole radiation (listening test 2026-11-24)
            j_max: 90.0, m_max: 60, nonlinear: true, berger_j_max: 0.0, berger_tau_s: 0.0, hc_eps: 0.0, pump_eta_s: 0.0, pump_sref: 0.3 /* v0.7.6 owner chose RV3 ("RV3が使いやすい") */, block: 32, rad_m: 8.0, pick_m0: 5.0, // chosen by listening (variant C2_thud_strong)
            vk_x_max: 0.0, vk_decim: 4, vk_tol: 1e-3, vk_topk: 0, vk_gain: 1.0, vk_offgain: 1.0, ritz_x_max: 0.0, ritz_j_cut: 1e9,
            // loss: radiation table + internal loss (owner's A/B 2026-11-25, variant O); gamma_base/gamma_f2/gamma_m0 unused while rad_loss
            rad_loss: true, s_rad: 1.0, gamma_int: 0.14, gamma_int_f2: 4.17, gamma_int_exp: 0.65, // v0.5 fitted to the band T60s of the takes (analysis/fit_loss.py)
            rad_keep_m0: false, rad_output: false,
            local_k3: 0.0, // v0.5.2 off (owner chose R2 2026-11-26: clicks in rolls); was 1e9 (owner A/B 2026-11-25, K2 / W2)
            local_k3_ff: 1e9, local_k3_v_lo: 0.0, local_k3_v_hi: 0.0,
            contact_noise: 4.8e-5, noise_beta: 1.0, // v0.5.7 refit with pick_grp false (owner chose HF2); v0.5 was 1.2e-5
            local_ring: false,
            // pseudo strike component for ff–fff (owner's A/B 2026-11-25, Z2 + A3; see PHYSICS.md §5b)
            casc_k: 0.0, // v0.5: pseudo strike component off (owner approved Y2); was 800
            casc_p: 2.0, casc_time_ms: 0.0, casc_lvl_cap: 4e-3, casc_local: true, casc_j_hi: 130.0, casc_att_ms: 4.0, casc_j_taper: 60.0, casc_rel_ms: 30.0, casc_u_lp: 0.0,
            casc_v_lo: 9.0 * 0.905_511_811f64.powf(3.75), casc_v_hi: 9.0 * 0.984_251_969f64.powf(3.75), // velocity 115 → 125
            casc_wood_v_lo: 0.0, casc_wood_v_hi: 0.0,
            casc_j_lo: 22.0, casc_j_mid: 60.0, casc_mid_gain: 2.0, casc_j_shelf: 95.0, casc_shelf_gain: 0.7, casc_bands: true, casc_onset_ms: 6.0, casc_band_smooth: false,
            rc_vel_exp: 0.0, rc_v_ref: 3.0,
            hf_j_max: 350.0, hf_band: 10.0, hf_per_band: 25, hf_min_rc: 0.0, pick_r: 0.92, pick_area: 0.0, mic_z: 0.212, impact_gain: 0.0, direct_gain: 0.0, patch_gain: 3.1e-5, patch_r: 0.0557 /* v0.7.8 analysis/fit_patch.py, owner AU2 "これでいいよ" */, rad_beta: 0.0, pick_th: [2.18, 2.18], edge_gain: 1.024e-2 /* v0.7.8 ×1.16 with the patch term (was 8.83e-3) */, edge_arc: 9.13, edge_win: 0.0, edge_mix: 0.383, // v0.7.5 analysis/fit_rim.py, owner "これくらいなら許容範囲" (was mic_z 0.164, edge 5.31e-3 at one rim point)
            rayleigh: 0.0, distance: 0.0, distance_level: false, pick_grp: false, pump_k: 150.0, pump_beta: 0.5, pump_j0: 30.0, pump_eta: 0.01, stick_gain: 12.0, stick_f1: 500.0, stick_q: 40.0, // v0.5.9 owner chose WD3 ("ごめん、逆だ、WD3にして") // v0.5.6 owner chose VK4 // v0.5 microphone fitted to the takes (analysis/fit_mic.py, fit_mallet.py)
            // statistical high modes above j_max (owner's A/B, X2)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MalletType {
    pub name: &'static str,
    pub mass: f64,       // kg (effective head mass incl. part of stick)
    pub k_c: f64,        // contact stiffness N/m^alpha
    pub alpha: f64,
    pub lambda: f64,     // Hunt–Crossley damping s/m
    pub r_contact: f64,  // contact radius m (spatial low-pass)
    // felt over a hard core (2026-11-25): once the felt is compressed by more than core_d, the core adds
    // core_k (δ − core_d)^core_alpha. core_d = 0: no core (the plain felt law)
    pub core_d: f64,
    pub core_k: f64,
    pub core_alpha: f64,
}

impl MalletType {
    // k_c values were tuned with `render calibrate` toward target contact times (doc §3.4).
    // r_contact 18 mm: owner's A/B 2026-11-25 (H5; 10 mm clicked with the high-mode extension, which it no longer strikes)
    // v0.5.5 (owner chose HA2 2026-11-26): Medium's fitted felt one dynamic step brighter (no hard-felt recordings):
    // α 2.5, 4.368e7 N at δ = 1 mm, λ 0.49, 24.2 g, r_c 16 mm (with the high-mode extension, hf_min_rc 0)
    // v0.5.7 (owner chose HF2 2026-11-26, refit with pick_grp false against the Medium takes one dynamic up):
    // 5.88e7 N at δ = 1 mm, α 3.46, λ 1.19, 30.6 g, r_c 24.4 mm
    pub const HARD: MalletType = MalletType { name: "hard", mass: 0.0306, k_c: 1.7757e11, alpha: 3.46, lambda: 1.19, r_contact: 0.0244, core_d: 0.0, core_k: 0.0, core_alpha: 1.5 };
    // v0.5.7 (owner chose HF2): refit with pick_grp false (fit_ng1): 2.97e6 N at δ = 1 mm, α 4.14, λ 0.59, 25.5 g
    pub const MEDIUM: MalletType = MalletType { name: "medium", mass: 0.0255, k_c: 9.8346e11, alpha: 4.14, lambda: 0.59, r_contact: 0.024, core_d: 0.0, core_k: 0.0, core_alpha: 1.5 };
    // v0.5.5 (owner chose SO2 2026-11-26): Medium's fitted felt one dynamic step darker: α 4.01, 1.638e6 N at δ = 1 mm,
    // λ 0.49, 24.2 g, r_c 30 mm
    // v0.5.7 (owner chose HF2): refit against the Medium takes one dynamic down: 3.82e6 N at δ = 1 mm, α 2.71, λ 0.17, 13.5 g, r_c 23.4 mm
    pub const SOFT: MalletType = MalletType { name: "soft", mass: 0.0135, k_c: 6.4873e7, alpha: 2.71, lambda: 0.17, r_contact: 0.0234, core_d: 0.0, core_k: 0.0, core_alpha: 1.5 };
    // v0.5.3: fitted to the stick recordings (A#_Stick_Hit_Neu, 8 takes × p..fff; analysis/fit_mallet.py FIT_BASE=wood, 4th fit,
    // owner chose WD3): k_c 1.51e8 N at δ = 1 mm, α 1.39, λ 0.47, 32.1 g, effective contact radius 21.9 mm (≥ hf_min_rc, so the
    // high-mode extension is struck). Before: 18 g, k_c 8e6, α 1.5, λ 0.3, r_c 6 mm
    // v0.5.7 (owner chose HF2; "woodは、残念ながらどちらもダメ。でもHF2の方がマシ"): refit to the stick takes with pick_grp false:
    // 4.67e7 N at δ = 1 mm, α 1.55, λ 0.85, 19.6 g, r_c 10.3 mm
    // v0.5.9 (owner chose WD3: "WD3が一番いい。 fffもこれが一番自然", then "ごめん、逆だ、WD3にして" after briefly WD4):
    // refit weighting the first-peak width and crest: 7.15e7 N at δ = 1 mm, α 2.14, λ 0.07, 32.2 g, r_c 4.2 mm, with the
    // stick's bending modes (stick_gain 12, 500 Hz, Q 40)
    pub const WOOD: MalletType = MalletType { name: "wood", mass: 0.0322, k_c: 2.3676e7, alpha: 2.14, lambda: 0.07, r_contact: 0.0042, core_d: 0.0, core_k: 0.0, core_alpha: 1.5 };
    pub fn all() -> [MalletType; 4] { [Self::HARD, Self::MEDIUM, Self::SOFT, Self::WOOD] }
}

#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub mallet: MalletType,
    pub velocity: f64, // m/s downward
    pub r: f64,        // strike radius, fraction of a (typ. 0.7–0.8)
    pub theta: f64,    // rad
}

/// Mallet slots are preallocated so that striking never allocates on the audio thread.
pub const MAX_MALLETS: usize = 6;
struct MalletState {
    active: bool,
    t: MalletType,
    y: f64, y_prev: f64,
    delta_prev: f64,
    w: Vec<f64>,       // projection weights φ_i(x)·disk filter
    ring: Vec<f64>,    // φ_i(x)·J0(k_i r_c): ring at the contact edge (local stiffening with local_ring)
    v0: f64,           // strike speed (m/s)
    v_intent: f64,     // speed of the played dynamic (before hand strength / humanize), for the strike component's gate
    g_w: f64,          // Σ b_i w_i² (patch compliance per sample), refreshed whenever the coefficients change
    k3: f64,           // local stiffening of this strike (local_k3 by dynamic)
    age: usize,
    contact_samples: usize,
    w_base: f64,
    gain: f64, // output scale of this stroke (Dynamic range): the contact is solved as if unscaled, the force on the head is × gain // head displacement under the mallet at the first contact sample (local stiffening acts on the indentation from there)
    max_force: f64,
}

/// Hand = P contact points spread over a palm/finger area (rank-P implicit damper + spring).
/// A single point cannot mute a round head: every degenerate (cos, sin) pair can align a nodal
/// diameter with the point. An area contact removes that escape.
pub const HAND_P: usize = 6;
struct Hand {
    amount: f64, target: f64, rate: f64,
    c: f64, k: f64,                 // total N s/m, N/m at amount = 1 (split over points)
    psi: Vec<[f64; HAND_P]>,        // per mode, per point
    g: [[f64; HAND_P]; HAND_P],     // Σ_i b_i ψ_ip ψ_iq
    w_prev: [f64; HAND_P],
}

pub struct Drum {
    pub p: DrumParams,
    pub sr: f64,
    dt: f64,
    // per-mode data (SoA)
    pub m: Vec<u32>,
    pub n: Vec<u32>,
    pub is_sin: Vec<bool>,
    pub k: Vec<f64>,
    pub j: Vec<f64>,
    m_air: Vec<f64>,   // σ(1+μ)
    m_cloth: Vec<f64>, // ΔM_i at amount 1
    g_cloth: Vec<f64>, // Δγ_i·M_i at amount 1 (N s/m equivalent)
    s_int: Vec<f64>,
    gamma0: Vec<f64>,
    radial: Vec<f64>,  // NR per mode
    // state
    q: Vec<f64>, q1: Vec<f64>,
    a1: Vec<f64>, a2: Vec<f64>, b: Vec<f64>,
    k2: Vec<f64>,      // k_i²
    bk2: Vec<f64>,     // b_i k_i² (nonlinear tension force gain)
    energy: f64,       // Σ k_i² q_i² from the previous sample (Berger)
    pick: [Vec<f64>; 2],
    pick_qb: [Vec<f64>; 2], // quadrature part of the rim term (edge_arc), per unit of ω·dt
    pick_q: [Vec<f64>; 2],  // pick_qb · ω_i·dt (updated with the coefficients); applied to (q + q1)/2
    has_pick_q: bool,
    pump_w: Vec<f64>,
    pick_near: [Vec<f64>; 2], // the close pickups as built (the Distance control starts from them)
    pick_edge: [Vec<f64>; 2], // their rim part (radiated from the rim: it does not die out with distance)
    stick_y: [[f64; 2]; 4], // stick bending modes (y^n, y^{n−1})
    wood_force: f64,
    pump_idx: Vec<u32>, // the modes with pump_lowk2 ≠ 0 (the pump's energy sum runs over these only; capacity n, no allocation)
    pump_lowk2: Vec<f64>, // k_i² for the modes below pump_j0 (their strain drives the pumping; the pumped ones must not feed back)
    hf_pump_start: usize, // first mode index that can be pumped (modes are not sorted by j, so 0 = check all) // (ω_i/ω_1k)^pump_beta · dt for the pumped modes, 0 for the others
    pub tension: f64,
    tension_target: f64,
    tension_glide: f64, // per-block multiplier step in log domain
    cloth: f64, cloth_target: f64,
    mallets: Vec<MalletState>,
    strike_count: u64,
    hand: Hand,
    coeff_dirty: bool,
    pub out_gain: f64,
    cav_k: f64,
    nl_c: f64,
    dtn_lp: f64,
    n_m0: Vec<usize>,
    counter: usize,
    pub contact_log: Vec<(usize, f64)>, // (contact samples, peak force) of finished mallets
    pub contact_vrel: Vec<f64>,          // offline analysis: relative approach speed at the first contact sample (m/s)
    pub log_contacts: bool,              // offline analysis only (pushing allocates)
    pub vk: Option<vk::VkCoupling>,
    pub ritz: Option<ritz::RitzCoupling>,
    gamma_rad: Vec<f64>, // per mode, at the current pitch (rad_loss / rad_output)
    moment_sign: Vec<f64>, // sign of ∫ R_i r^{m+1} dr (far-field phase of mode i), rad_output
    rad_out_norm: f64,
    grp_sqrt: Vec<f64>, // sqrt of the number of modes each mode stands for (1 for the full set)
    rng: u64,
    last_slot: Option<usize>,
    casc_env: f64,
    pub casc_lvl_max: f64, // diagnostics: the largest raw level seen
    pub last_force: f64,   // diagnostics: total mallet contact force of the last tick (N)
    prev_force: f64,
    p_hist: Vec<f64>, p_pos: usize, patch_lvl: f64, patch_w: Vec<f64>, patch_on: bool, vs_prev: f64,
    f_hist: Vec<f64>, f_pos: usize, direct_delay: usize, direct_r: f64, // direct_gain: force history, delay (samples), distance (m)
    casc_u: f64,
    casc_rng3: [u64; 3], casc_u3: [f64; 3], casc_rep: [usize; 3],
    casc_list: Vec<(u32, u8, f64)>, // (mode, band, weight) of the modes that receive the strike component (fixed by the params)
    casc_lp: [(f64, f64); 3],       // per band: (one-pole coefficient a, 1/|H(f_centre)|), updated with the coefficients
    casc_t: usize,                  // samples since the latest strike
    // strike() runs inside one sample on the audio thread, so its per-mode constants are precomputed:
    // for each standard contact radius, (r_c, H(k_i r_c)·sqrt(G_i), J0(k_i r_c)·sqrt(G_i)); and cos/sin(mθ) scratch
    filt_cache: Vec<(f64, Vec<f64>, Vec<f64>)>,
    next_intent: Option<f64>,
    next_gain: Option<f64>,
    nl_inv_g2: f64, // 1 / gain² of the last stroke (Dynamic range): the tension modulation and the pumping use the unscaled swing
    hf_start: usize, // index of the first high-mode representative (the full set comes first)
    trig_c: Vec<f64>, trig_s: Vec<f64>,
    c_nl_ref: f64, // E H / (2(1−ν²)) / (π a²), for the strain measure even when Berger is off
    low_modes: Vec<usize>, // j < 15: drivers of the strike component's level
}

impl Drum {
    pub fn new(p: DrumParams, sr: f64) -> Drum {
        let a = p.radius;
        let mut m = vec![]; let mut n = vec![]; let mut is_sin = vec![]; let mut kk = vec![]; let mut jj = vec![];
        let mut radial = vec![]; let mut m_air = vec![]; let mut s_int = vec![]; let mut gamma0 = vec![];
        for mo in 0..=p.m_max {
            let zeros = bessel::zeros(mo, p.j_max);
            for (ni, &z) in zeros.iter().enumerate() {
                let jm1 = bessel::jn(mo + 1, z);
                let lam = if mo == 0 { 2.0 * PI } else { PI };
                let norm = 1.0 / (lam * a * a / 2.0 * jm1 * jm1).sqrt();
                let mut tab = vec![0.0; NR];
                for (ri, t) in tab.iter_mut().enumerate() {
                    let r = ri as f64 / (NR - 1) as f64;
                    *t = norm * bessel::jn(mo, z * r);
                }
                let k = z / a;
                let mu = p.air_a * z.powf(-p.air_p);
                let s = if mo == 0 { norm * 2.0 * PI * a * bessel::jn(1, z) / k } else { 0.0 };
                for &sn in if mo == 0 { &[false][..] } else { &[false, true][..] } {
                    m.push(mo as u32); n.push(ni as u32 + 1); is_sin.push(sn);
                    kk.push(k); jj.push(z);
                    radial.extend_from_slice(&tab);
                    m_air.push(p.sigma * (1.0 + mu));
                    s_int.push(s);
                    gamma0.push(0.0);
                }
            }
        }
        let mut grp = vec![1.0f64; m.len()];
        let n_full = m.len();
        if p.hf_j_max > p.j_max {
            // all (m, n) with j_max <= j < hf_j_max, by band
            let nb = ((p.hf_j_max - p.j_max) / p.hf_band).ceil() as usize;
            let mut bands: Vec<Vec<(usize, usize, f64, bool)>> = vec![vec![]; nb];
            for mo in 0..(p.hf_j_max as usize) {
                for (ni, &z) in bessel::zeros(mo, p.hf_j_max).iter().enumerate() {
                    if z < p.j_max && mo <= p.m_max { continue; } // already a full mode
                    if z < p.j_max { continue; }                  // m > m_max below j_max: left out as before
                    let b = (((z - p.j_max) / p.hf_band) as usize).min(nb - 1);
                    for &sn in if mo == 0 { &[false][..] } else { &[false, true][..] } { bands[b].push((mo, ni + 1, z, sn)); }
                }
            }
            let mut seed: u64 = 0x9E3779B97F4A7C15;
            for list in bands.iter_mut() {
                let total = list.len(); if total == 0 { continue; }
                let kpick = p.hf_per_band.min(total);
                // partial Fisher–Yates with a fixed LCG (deterministic)
                for t in 0..kpick {
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    let r = t + (seed >> 33) as usize % (total - t);
                    list.swap(t, r);
                }
                let g = total as f64 / kpick as f64;
                for &(mo, nn, z, sn) in list.iter().take(kpick) {
                    let jm1 = bessel::jn(mo + 1, z);
                    let lam = if mo == 0 { 2.0 * PI } else { PI };
                    let norm = 1.0 / (lam * a * a / 2.0 * jm1 * jm1).sqrt();
                    for ri in 0..NR { let r = ri as f64 / (NR - 1) as f64; radial.push(norm * bessel::jn(mo, z * r)); }
                    m.push(mo as u32); n.push(nn as u32); is_sin.push(sn); kk.push(z / a); jj.push(z);
                    m_air.push(p.sigma * (1.0 + p.air_a * z.powf(-p.air_p)));
                    s_int.push(0.0); gamma0.push(0.0); grp.push(g);
                }
            }
        }
        let nm = m.len();
        let jj_copy = jj.clone();
        let m_top = m.iter().copied().max().unwrap_or(0) as usize;
        let n_m0 = (0..nm).filter(|&i| m[i] == 0).collect();
        let k2v: Vec<f64> = kk.iter().map(|k| k * k).collect();
        let dt = 1.0 / sr;
        let mut d = Drum {
            sr, dt, m, n, is_sin, k: kk, j: jj, m_air, m_cloth: vec![0.0; nm], g_cloth: vec![0.0; nm],
            s_int, gamma0, radial,
            q: vec![0.0; nm], q1: vec![0.0; nm],
            a1: vec![0.0; nm], a2: vec![0.0; nm], b: vec![0.0; nm],
            k2: k2v, bk2: vec![0.0; nm], energy: 0.0,
            pick: [vec![0.0; nm], vec![0.0; nm]], pick_qb: [vec![0.0; nm], vec![0.0; nm]], pick_q: [vec![0.0; nm], vec![0.0; nm]], has_pick_q: false, pump_w: vec![0.0; nm], pick_near: [vec![], vec![]], pick_edge: [vec![0.0; nm], vec![0.0; nm]], stick_y: [[0.0; 2]; 4], wood_force: 0.0, pump_lowk2: vec![0.0; nm], pump_idx: Vec::with_capacity(nm), hf_pump_start: 0,
            tension: 0.0, tension_target: 0.0, tension_glide: 0.0,
            cloth: 0.0, cloth_target: 0.0,
            mallets: (0..MAX_MALLETS).map(|_| MalletState { active: false, t: MalletType::MEDIUM, y: 0.0, y_prev: 0.0,
                delta_prev: 0.0, w: vec![0.0; nm], ring: vec![0.0; nm], v0: 0.0, v_intent: 0.0, g_w: 0.0, k3: 0.0, age: 0, contact_samples: 0, w_base: 0.0, gain: 1.0, max_force: 0.0 }).collect(),
            strike_count: 0, coeff_dirty: true, out_gain: 1.0,
            hand: Hand { amount: 0.0, target: 0.0, rate: 0.0, c: 40.0, k: 600.0, psi: vec![[0.0; HAND_P]; nm], g: [[0.0; HAND_P]; HAND_P], w_prev: [0.0; HAND_P] },
            cav_k: p.rho_air * p.c_air * p.c_air / p.volume,
            dtn_lp: 0.0,
            nl_c: if p.nonlinear { p.e_mod * p.thickness / (2.0 * (1.0 - p.poisson * p.poisson)) / (PI * a * a) } else { 0.0 },
            n_m0, counter: 0, contact_log: vec![], contact_vrel: vec![], log_contacts: false, vk: None, ritz: None, gamma_rad: vec![0.0; nm], moment_sign: vec![1.0; nm], rad_out_norm: 1.0, grp_sqrt: grp.iter().map(|g| g.sqrt()).collect(), rng: 0x2545F4914F6CDD1D, last_slot: None, casc_env: 0.0, casc_lvl_max: 0.0, last_force: 0.0, prev_force: 0.0, p_hist: vec![0.0; 1024], p_pos: 0, patch_lvl: 1.0, patch_w: vec![0.0; nm], patch_on: false, vs_prev: 0.0, f_hist: vec![0.0; 1024], f_pos: 0, direct_delay: 0, direct_r: 1.0, casc_u: 0.0, casc_rng3: [0x9E3779B97F4A7C15, 0xD1B54A32D192ED03, 0x8CB92BA72F3D8DD7], casc_u3: [0.0; 3], casc_rep: [0; 3], casc_list: vec![], casc_lp: [(0.0, 1.0); 3], casc_t: 0, filt_cache: vec![], next_intent: None, next_gain: None, nl_inv_g2: 1.0, hf_start: n_full, trig_c: vec![0.0; m_top + 1], trig_s: vec![0.0; m_top + 1], low_modes: (0..nm).filter(|&i| jj_copy[i] < 15.0).collect(), c_nl_ref: p.e_mod * p.thickness / (2.0 * (1.0 - p.poisson * p.poisson)) / (PI * p.radius * p.radius), p,
        };
        if d.p.vk_x_max > 0.0 {
            let info = vk::ModeInfo { m: &d.m, is_sin: &d.is_sin, j: &d.j, radius: d.p.radius };
            d.vk = Some(vk::VkCoupling::build(&info, d.p.e_mod * d.p.thickness, d.p.vk_x_max, d.p.vk_decim, d.p.vk_tol, d.p.vk_topk, d.p.vk_gain, d.p.vk_offgain));
        }
        if d.p.ritz_x_max > 0.0 {
            let info = ritz::ModeInfo { m: &d.m, is_sin: &d.is_sin, j: &d.j, radius: d.p.radius };
            d.ritz = Some(ritz::RitzCoupling::build(&info, d.p.e_mod, d.p.thickness, d.p.poisson, d.p.ritz_x_max, d.p.vk_decim, d.p.vk_tol, d.p.ritz_j_cut));
            d.nl_c = 0.0; // the Ritz model contains the uniform (Berger) part
        }
        // pickups: two points (stereo), with a crude radiation weight for high angular order
        // Monopole ('thud') radiation of axisymmetric modes ∝ their net volume velocity S_i,
        // normalised to the (0,1) mode; it is added to the point pickup.
        let s01 = d.n_m0.iter().map(|&i| d.s_int[i].abs()).fold(0.0, f64::max).max(1e-12);
        let t_ref = d.tension_for_pitch(crate::targets::TEST_F11);
        d.has_pick_q = d.p.edge_gain > 0.0 && d.p.edge_arc > 0.0;
        for (ch, th) in [(0usize, d.p.pick_th[0]), (1usize, d.p.pick_th[1])] {
            for i in 0..nm {
                let rad = 1.0 / (1.0 + (d.m[i] as f64 / d.p.rad_m).powi(2));
                let pr = d.p.pick_r;
                let mono = if d.m[i] == 0 { (d.p.pick_m0 - 1.0) * d.s_int[i] / s01 * d.phi(i0_01(&d), pr, th).abs() } else { 0.0 };
                let area = if d.p.pick_area > 0.0 { disk_filter(d.k[i] * d.p.pick_area) } else { 1.0 };
                // relative to (1,1) (k = 3.8317/a), so the overall level stays where OUT_GAIN puts it
                let k11 = 3.8317 / d.p.radius;
                let area = area * if d.p.rad_beta > 0.0 && d.k[i] > k11 { (k11 / d.k[i]).powf(d.p.rad_beta) } else { 1.0 };
                let area = area * if d.p.mic_z > 0.0 { (-(d.k[i] - 3.8317 / d.p.radius) * d.p.mic_z).exp() } else { 1.0 };
                let edge = if d.p.edge_gain > 0.0 {
                    let h = 0.01;
                    if d.p.edge_arc > 0.0 {
                        // the whole rim as a line source heard by the microphone (mic_z above (pick_r, θ)): each rim element
                        // (a·∂φ/∂r) arrives after R/c with 1/R; at the mode's own frequency this is one complex weight
                        // c_i = Σ slope·e^{−i k R}/R / Σ 1/R — real part on the velocity, imaginary part on the displacement
                        // (90° later). Scaled by edge_arc so the high-frequency level can be matched.
                        let (a, z) = (d.p.radius, d.p.mic_z.max(0.01));
                        let (mx, my) = (pr * a * th.cos(), pr * a * th.sin());
                        let w = (t_ref * d.k[i] * d.k[i] / d.m_air[i]).sqrt(); let ka = w / 343.0;
                        let nseg = 256; let (mut cr, mut ci, mut wsum) = (0.0, 0.0, 0.0);
                        for k in 0..nseg {
                            let t = 2.0 * PI * k as f64 / nseg as f64;
                            let rr = ((a * t.cos() - mx).powi(2) + (a * t.sin() - my).powi(2) + z * z).sqrt();
                            let sl = d.phi(i, 1.0 - h, t) / h / rr;
                            cr += sl * (ka * rr).cos(); ci -= sl * (ka * rr).sin(); wsum += 1.0 / rr;
                        }
                        // edge_mix in (0, 1): that share from the arc, the rest still from the point under the microphone
                        let mix = if d.p.edge_mix > 0.0 && d.p.edge_mix < 1.0 { d.p.edge_mix } else { 1.0 };
                        d.pick_qb[ch][i] = mix * d.p.edge_gain * d.p.edge_arc * ci / wsum;
                        mix * d.p.edge_gain * d.p.edge_arc * cr / wsum + (1.0 - mix) * d.p.edge_gain * d.phi(i, 1.0 - h, th) / h
                    } else if d.p.edge_win > 0.0 {
                        // the rim heard over a short arc around the point under the microphone (Hann-weighted, half-width
                        // edge_win rad): a wave front reaches the points of the arc one after another, so the microphone hears
                        // it spread in time instead of all at once (owner 2026-11-28: a click ~7 ms into low fff strokes)
                        let nseg = 64; let (mut acc, mut wsum) = (0.0, 0.0);
                        for k in 0..=nseg {
                            let u = -1.0 + 2.0 * k as f64 / nseg as f64;
                            let wgt = 0.5 * (1.0 + (PI * u).cos());
                            acc += wgt * d.phi(i, 1.0 - h, th + u * d.p.edge_win) / h; wsum += wgt;
                        }
                        d.p.edge_gain * acc / wsum
                    } else { d.p.edge_gain * d.phi(i, 1.0 - h, th) / h }
                } else { 0.0 }; // a·∂φ/∂r at the rim
                // no √G here: a representative already carries the energy of its G modes through the √G on its strike
                // weight; √G on the pickup too made its output G times (≈ +10 dB) the incoherent sum of the G modes (v0.5.7)
                let gs = if d.p.pick_grp { d.grp_sqrt[i] } else { 1.0 };
                d.pick[ch][i] = (d.phi(i, pr, th) * rad * area + mono + edge) * gs;
                d.pick_edge[ch][i] = edge * gs;
            }
        }
        // Principal-mode ratios of a 26" drum from the zero-fit physical air-loading model
        // (analysis/airload_physical.py, 26" at 129 Hz; agrees with reference recordings within ~10 cent).
        // The fitted diagonal air law alone puts (2,1) ~25 cent low.
        let rs = size_tables::SIZES_IN.iter().position(|&s| s == d.p.size_in).map(|k| size_tables::RATIO_SCALE[k]).unwrap_or([1.0; 4]);
        d.tune_ratios(&[((2, 1), 1.504 * rs[0]), ((3, 1), 1.981 * rs[1]), ((4, 1), 2.443 * rs[2]), ((5, 1), 2.898 * rs[3])]);
        d.set_cloth_patch(0.82, PI, 0.06, 0.25, 40.0);
        d.set_hand_pos(0.68, -0.6, 0.015);
        if d.p.rayleigh > 0.0 {
            let a = d.p.radius; let z = d.p.mic_z.max(0.005); let (nr, nt) = (64usize, 384usize); let n_ex = d.hf_start.min(nm);
            let i11 = d.find_mode(1, 1);
            let mut cw = vec![[(0.0f64, 0.0f64); 2]; nm];
            for ch in 0..2 {
                let th = d.p.pick_th[ch]; let (mx, my) = (d.p.pick_r * a * th.cos(), d.p.pick_r * a * th.sin());
                // geometry once per channel: (r fraction, θ, R, dA)
                let mut pts = Vec::with_capacity(nr * nt);
                for ir in 0..nr { let rf = (ir as f64 + 0.5) / nr as f64; let rr = rf * a;
                    for it in 0..nt { let t = 2.0 * PI * it as f64 / nt as f64;
                        let dx = rr * t.cos() - mx; let dy = rr * t.sin() - my;
                        pts.push((rf, t, (dx * dx + dy * dy + z * z).sqrt(), rr * (a / nr as f64) * (2.0 * PI / nt as f64))); } }
                for i in 0..n_ex {
                    let k = (t_ref * d.k[i] * d.k[i] / d.m_air[i]).sqrt() / 343.0;
                    let (mut re, mut im) = (0.0, 0.0);
                    for &(rf, t, rr, da) in &pts { let ph = d.phi(i, rf, t) * da / rr; re += ph * (k * rr).sin(); im += ph * (k * rr).cos(); }
                    cw[i][ch] = (k * re, k * im);
                }
            }
            // the statistical high modes (and, for the check, every mode): the same integral turned into one along the rim.
            // With ∇²φ = −k_i² φ and φ = 0 on the rim, ∫ φ G dA = (1/k_i²)[−∮ G ∂φ/∂n ds − ∫ φ ∇²G dA]; the last term is of
            // order (k/k_i)² of the first for these subsonic modes and is dropped: c_i ≈ (k/k_i²) ∮ (−∂φ/∂r) G a dθ
            let rim = |d: &Drum, i: usize, ch: usize| -> (f64, f64) {
                let th = d.p.pick_th[ch]; let (mx, my) = (d.p.pick_r * a * th.cos(), d.p.pick_r * a * th.sin());
                let k = (t_ref * d.k[i] * d.k[i] / d.m_air[i]).sqrt() / 343.0; let h = 0.004; let nseg = 512;
                let (mut re, mut im) = (0.0, 0.0);
                for kk in 0..nseg { let t = 2.0 * PI * kk as f64 / nseg as f64;
                    let rr = ((a * t.cos() - mx).powi(2) + (a * t.sin() - my).powi(2) + z * z).sqrt();
                    let dn = d.phi(i, 1.0 - h, t) / (h * a); // −∂φ/∂r at the rim
                    let w = dn * a * (2.0 * PI / nseg as f64) / rr; re += w * (k * rr).sin(); im += w * (k * rr).cos(); }
                let s = k / (d.k[i] * d.k[i]); (s * re, s * im)
            };
            for i in n_ex..nm { for ch in 0..2 { cw[i][ch] = rim(&d, i, ch); } }
            if std::env::var("RAYLEIGH_CHECK").is_ok() {
                for &(m, n) in &[(1u32, 1u32), (2, 1), (4, 1), (8, 2), (15, 3), (25, 4), (30, 6)] {
                    if let Some(i) = (0..n_ex).find(|&i| d.m[i] == m && d.n[i] == n && !d.is_sin[i]) {
                        let (a1, b1) = cw[i][0]; let (a2, b2) = rim(&d, i, 0);
                        eprintln!("({m},{n}) area {:+.3e} {:+.3e}  rim {:+.3e} {:+.3e}  |rim|/|area| {:.2}", a1, b1, a2, b2, (a2 * a2 + b2 * b2).sqrt() / (a1 * a1 + b1 * b1).sqrt());
                    }
                }
            }
            let norm = d.pick[0][i11].abs() / (cw[i11][0].0.powi(2) + cw[i11][0].1.powi(2)).sqrt().max(1e-30) * d.p.rayleigh;
            for i in 0..nm { for ch in 0..2 {
                d.pick[ch][i] = cw[i][ch].1 * norm;   // the in-phase part with the velocity (k cos term)
                d.pick_qb[ch][i] = cw[i][ch].0 * norm; // quadrature
            } }
            d.has_pick_q = true;
        }
        {
            // sign of each mode's net moment (for its radiated part), and the close pickups as they are now
            for i in 0..nm {
                let tab = &d.radial[i * NR..(i + 1) * NR];
                let mo: f64 = (0..NR).map(|k| { let r = k as f64 / (NR - 1) as f64; tab[k] * r.powi(d.m[i] as i32 + 1) }).sum();
                d.moment_sign[i] = if mo < 0.0 { -1.0 } else { 1.0 };
            }
            d.pick_near = d.pick.clone();
        }
        if d.p.rad_output {
            for i in 0..nm {
                let tab = &d.radial[i * NR..(i + 1) * NR];
                let mo: f64 = (0..NR).map(|k| { let r = k as f64 / (NR - 1) as f64; tab[k] * r.powi(d.m[i] as i32 + 1) }).sum();
                d.moment_sign[i] = if mo < 0.0 { -1.0 } else { 1.0 };
            }
            // normalise: (1,1) at the reference pitch keeps the old point-pickup weight (channel L)
            let i11 = d.find_mode(1, 1);
            let old = d.pick[0][i11].abs();
            let g11 = radiation_table::GAMMA_RAD[1][1][0];
            d.rad_out_norm = old / ((2.0 * g11 * d.m_air[i11]).sqrt() * (0.9f64).cos().abs());
        }
        for mt in MalletType::all() {
            let rc = mt.r_contact;
            if d.filt_cache.iter().any(|c| c.0 == rc) { continue; }
            let hz: Vec<f64> = (0..nm).map(|i| hertz_filter(d.k[i] * rc) * d.grp_sqrt[i]).collect();
            let j0: Vec<f64> = (0..nm).map(|i| bessel::jn(0, d.k[i] * rc) * d.grp_sqrt[i]).collect();
            d.filt_cache.push((rc, hz, j0));
        }
        for (b, jc) in [45.0f64, 77.0, 112.0].iter().enumerate() {
            d.casc_rep[b] = (0..nm).min_by(|&x, &y| (d.j[x] - jc).abs().partial_cmp(&(d.j[y] - jc).abs()).unwrap()).unwrap_or(0);
        }
        if d.p.casc_k > 0.0 {
            // the modes that receive the strike component, with their fixed weights (band, top taper, mid gain, shelf)
            let pp = &d.p;
            for i in 0..nm {
                let j = d.j[i];
                if j >= pp.casc_j_lo && j < pp.casc_j_hi {
                    let (jhi, tp) = (pp.casc_j_hi, pp.casc_j_taper);
                    let mut wt = if tp > 0.0 && j > jhi - tp { 0.5 + 0.5 * (PI * (j - (jhi - tp)) / tp).cos() } else { 1.0 };
                    let mg = pp.casc_mid_gain;
                    if mg != 1.0 { let x = ((j - (pp.casc_j_mid - 10.0)) / 20.0).clamp(0.0, 1.0); wt *= mg + (1.0 - mg) * x; }
                    let sg = pp.casc_shelf_gain;
                    if sg != 1.0 { let x = ((j - (pp.casc_j_shelf - 10.0)) / 20.0).clamp(0.0, 1.0); wt *= 1.0 + (sg - 1.0) * x; }
                    let bnd = if j < 60.0 { 0u8 } else if j < 95.0 { 1 } else { 2 };
                    d.casc_list.push((i as u32, bnd, wt));
                }
            }
        }
        let t0 = d.tension_for_pitch(110.0);
        d.tension = t0; d.tension_target = t0;
        d.update_coeffs();
        d
    }

    pub fn n_modes(&self) -> usize { self.m.len() }

    /// Force selected (m,n) modes to given frequency ratios to (1,1) by adjusting their air-loaded mass.
    pub fn tune_ratios(&mut self, targets: &[((u32, u32), f64)]) {
        let i11 = self.find_mode(1, 1);
        let (k11, m11) = (self.k[i11], self.m_air[i11]);
        for &((m, n), ratio) in targets {
            for i in 0..self.n_modes() {
                if self.m[i] == m && self.n[i] == n {
                    self.m_air[i] = m11 * (self.k[i] / k11).powi(2) / (ratio * ratio);
                }
            }
        }
        self.coeff_dirty = true;
    }

    /// Mode shape value at (r = fraction of radius, θ)
    pub fn phi(&self, i: usize, r: f64, th: f64) -> f64 {
        let x = r.clamp(0.0, 1.0) * (NR - 1) as f64;
        let i0 = (x as usize).min(NR - 2);
        let fr = x - i0 as f64;
        let tab = &self.radial[i * NR..(i + 1) * NR];
        let rv = tab[i0] * (1.0 - fr) + tab[i0 + 1] * fr;
        let ang = self.m[i] as f64 * th;
        rv * if self.is_sin[i] { ang.sin() } else { ang.cos() }
    }

    fn mass(&self, i: usize) -> f64 { self.m_air[i] + self.cloth * self.m_cloth[i] }

    /// Nominal pitch = frequency of the (1,1) mode (air-loaded, ignoring cloth).
    pub fn tension_for_pitch(&self, f11: f64) -> f64 {
        let i = (0..self.n_modes()).find(|&i| self.m[i] == 1 && self.n[i] == 1).unwrap();
        let w = 2.0 * PI * f11;
        self.m_air[i] * w * w / (self.k[i] * self.k[i])
    }

    pub fn set_pitch(&mut self, f11: f64, glide_s: f64) {
        self.tension_target = self.tension_for_pitch(f11);
        let blocks = (glide_s * self.sr / self.p.block as f64).max(1.0);
        self.tension_glide = (self.tension_target / self.tension).ln().abs() / blocks;
        self.coeff_dirty = true;
    }

    /// Current nominal pitch (Hz) of the (1,1) mode.
    pub fn pitch(&self) -> f64 {
        let i = self.find_mode(1, 1);
        (self.tension * self.k[i] * self.k[i] / self.m_air[i]).sqrt() / (2.0 * PI)
    }

    pub fn set_cloth(&mut self, amount: f64) {
        let a = amount.clamp(0.0, 1.0);
        if a != self.cloth_target { self.cloth_target = a; self.coeff_dirty = true; }
    }

    /// Cloth patch: centre (r, θ), radius, area density kg/m², viscous loss N·s/m³ (per area)
    pub fn set_cloth_patch(&mut self, r0: f64, th0: f64, rp: f64, rho_c: f64, c_c: f64) {
        let a = self.p.radius;
        let (x0, y0) = (r0 * a * th0.cos(), r0 * a * th0.sin());
        let mut pts = vec![];
        let ng = 9;
        for ix in 0..ng { for iy in 0..ng {
            let dx = (ix as f64 / (ng - 1) as f64 * 2.0 - 1.0) * rp;
            let dy = (iy as f64 / (ng - 1) as f64 * 2.0 - 1.0) * rp;
            if dx * dx + dy * dy <= rp * rp {
                let (x, y) = (x0 + dx, y0 + dy);
                let r = (x * x + y * y).sqrt() / a;
                if r < 1.0 { pts.push((r, y.atan2(x))); }
            }
        }}
        let da = PI * rp * rp / pts.len() as f64;
        for i in 0..self.n_modes() {
            let integ: f64 = pts.iter().map(|&(r, t)| { let v = self.phi(i, r, t); v * v }).sum::<f64>() * da;
            self.m_cloth[i] = rho_c * integ;
            self.g_cloth[i] = c_c * integ;
        }
    }

    /// Hand centre (r fraction, θ); fingers spread ±4 cm along the rim, two rows 2.5 cm apart.
    pub fn set_hand_pos(&mut self, r: f64, th: f64, r_contact: f64) {
        let a = self.p.radius;
        let mut pts = [(0.0, 0.0); HAND_P];
        for p in 0..HAND_P {
            let tang = ((p % 3) as f64 - 1.0) * 0.04;          // m along the rim
            let rad = if p < 3 { 0.0 } else { -0.025 };         // m toward the centre
            let rr = (r * a + rad) / a;
            pts[p] = (rr, th + tang / (rr * a));
        }
        for i in 0..self.n_modes() {
            let df = disk_filter(self.k[i] * r_contact);
            for p in 0..HAND_P { self.hand.psi[i][p] = self.phi(i, pts[p].0, pts[p].1) * df * self.grp_sqrt[i]; }
        }
    }
    pub fn set_hand_params(&mut self, c: f64, k: f64) { self.hand.c = c; self.hand.k = k; }
    /// amount 0..1, ramp time s
    pub fn set_hand(&mut self, amount: f64, ramp_s: f64) {
        self.hand.target = amount.clamp(0.0, 1.0);
        self.hand.rate = 1.0 / (ramp_s.max(1e-3) * self.sr);
    }

    /// Start a strike. Never allocates: uses a free slot, or replaces the oldest mallet.
    pub fn strike(&mut self, s: Strike) {
        let nm = self.n_modes();
        let slot = match self.mallets.iter().position(|m| !m.active) {
            Some(i) => i,
            None => (0..MAX_MALLETS).max_by_key(|&i| self.mallets[i].age).unwrap(),
        };
        let mut w = std::mem::take(&mut self.mallets[slot].w);
        let mut ring = std::mem::take(&mut self.mallets[slot].ring);
        let rc = if self.p.rc_vel_exp > 0.0 && s.velocity > self.p.rc_v_ref { s.mallet.r_contact * (s.velocity / self.p.rc_v_ref).powf(-self.p.rc_vel_exp) } else { s.mallet.r_contact };
        // cos/sin(mθ) by the Chebyshev recurrence (no per-mode trig); radial value by linear interpolation as phi()
        {
            let (c1, s1) = (s.theta.cos(), s.theta.sin());
            self.trig_c[0] = 1.0; self.trig_s[0] = 0.0;
            for mm in 1..self.trig_c.len() {
                let (cp, sp) = (self.trig_c[mm - 1], self.trig_s[mm - 1]);
                self.trig_c[mm] = cp * c1 - sp * s1; self.trig_s[mm] = sp * c1 + cp * s1;
            }
        }
        let x = s.r.clamp(0.0, 1.0) * (NR - 1) as f64;
        let i0 = (x as usize).min(NR - 2);
        let fr = x - i0 as f64;
        let cache = self.filt_cache.iter().position(|c| c.0 == rc);
        for i in 0..nm {
            let tab = &self.radial[i * NR..(i + 1) * NR];
            let rv = tab[i0] * (1.0 - fr) + tab[i0 + 1] * fr;
            let mm = self.m[i] as usize;
            let ph = rv * if self.is_sin[i] { self.trig_s[mm] } else { self.trig_c[mm] };
            match cache {
                Some(ci) => { let c = &self.filt_cache[ci]; w[i] = ph * c.1[i]; ring[i] = ph * c.2[i]; }
                None => { // non-standard contact radius (offline experiments): compute here
                    let g = self.grp_sqrt[i];
                    w[i] = ph * hertz_filter(self.k[i] * rc) * g; ring[i] = ph * bessel::jn(0, self.k[i] * rc) * g;
                }
            }
        }
        if rc < self.p.hf_min_rc {
            for i in self.hf_start..nm { w[i] = 0.0; ring[i] = 0.0; }
        }
        let wh: f64 = w.iter().zip(&self.q).map(|(a, b)| a * b).sum();
        let g_w: f64 = w.iter().zip(&self.b).map(|(w, b)| b * w * w).sum();
        let vi = self.next_intent.take().unwrap_or(s.velocity);
        let k3 = if self.p.local_k3_v_hi > self.p.local_k3_v_lo {
            let x = ((vi - self.p.local_k3_v_lo) / (self.p.local_k3_v_hi - self.p.local_k3_v_lo)).clamp(0.0, 1.0);
            let x = x * x * (3.0 - 2.0 * x);
            (self.p.local_k3.ln() * (1.0 - x) + self.p.local_k3_ff.max(1e-30).ln() * x).exp() // log-interpolate
        } else { self.p.local_k3 };
        // place mallet 2 samples above the membrane's current position, moving down at v
        // (in the frame of the stroke's own scale: the head's displacement seen by this mallet is w / gain)
        let gn = self.next_gain.take().unwrap_or(1.0).max(1e-6);
        self.nl_inv_g2 = 1.0 / (gn * gn);
        let wh = wh / gn;
        let y = wh - 2.0 * s.velocity * self.dt;
        self.mallets[slot] = MalletState {
            active: true, t: s.mallet, y, y_prev: y - s.velocity * self.dt, delta_prev: y - wh,
            w, ring, v0: s.velocity, v_intent: vi, g_w, k3, age: 0, contact_samples: 0, w_base: 0.0, gain: gn, max_force: 0.0,
        };
        self.strike_count += 1;
        self.last_slot = Some(slot);
        if self.p.patch_gain > 0.0 && !self.patch_on {
            // the struck region: where the two hands land (r/a 0.75, θ = ±0.18), as one fixed patch of radius patch_r, so
            // that the radiating weights do not switch from stroke to stroke (a switch was a one-sample click in rolls)
            let nm = self.n_modes().min(self.patch_w.len());
            for i in 0..nm {
                let w2 = 0.5 * (self.phi(i, 0.75, 0.18) + self.phi(i, 0.75, -0.18));
                let df = if self.p.patch_r > 0.0 { disk_filter(self.k[i] * self.p.patch_r) } else { 1.0 };
                let gs = self.grp_sqrt[i];
                self.patch_w[i] = w2 * df * gs;
            }
            self.patch_on = true;
            self.vs_prev = (0..nm).map(|i| self.patch_w[i] * (self.q[i] - self.q1[i])).sum();
        }
        if self.p.direct_gain != 0.0 || self.p.patch_gain > 0.0 {
            let a = self.p.radius;
            let th_m = self.p.pick_th[0];
            // fixed geometry (the usual strike point, r/a 0.75 on the axis): if the delay followed every stroke (hands,
            // position CC) the read point in the history would jump, which is a click in rolls
            let (sx, sy) = (0.75 * a, 0.0);
            let (mx, my) = (self.p.pick_r * a * th_m.cos(), self.p.pick_r * a * th_m.sin());
            let rr = ((sx - mx).powi(2) + (sy - my).powi(2) + self.p.mic_z.powi(2)).sqrt();
            self.direct_r = rr;
            self.direct_delay = (((rr - self.p.mic_z).max(0.0) / 343.0 * self.sr).round() as usize).min(self.f_hist.len().min(self.p_hist.len()) - 1);
        }
        self.casc_t = 0;
    }
    pub fn strike_count(&self) -> u64 { self.strike_count }
    /// Berger strain ΔT/T from the last sample (diagnostics)
    /// k_i² q_i² of one mode, as a share of the Berger sum (diagnostics)
    pub fn strain_share(&self, i: usize) -> f64 { self.k[i] * self.k[i] * self.q[i] * self.q[i] / self.energy.max(1e-30) }
    pub fn strain(&self) -> f64 { self.c_nl_ref * self.energy / self.tension.max(1.0) }
    /// Displacement of the head at (r = fraction of radius, θ), m (diagnostics)
    pub fn displacement(&self, r: f64, th: f64) -> f64 { (0..self.n_modes()).map(|i| self.phi(i, r, th) * self.q[i]).sum() }
    /// Diagnostics: modal velocity (q^{n+1} − q^n) of mode i after the last tick, and its pickup weight on channel ch.
    pub fn mode_vel(&self, i: usize) -> f64 { self.q[i] - self.q1[i] }
    pub fn pick_weight(&self, ch: usize, i: usize) -> f64 { self.pick[ch][i] }
    /// The speed of the played dynamic for the next strike (before the left hand's weaker stroke and humanize). The
    /// strike component's velocity gate uses it, so alternating hands do not drop the ff–fff accent on every other note.
    pub fn set_strike_intent(&mut self, speed: f64) { self.next_intent = Some(speed); }
    /// Output scale of the next strike (Dynamic range control, 2026-11-27): the stroke sounds `g` times louder with the
    /// same contact (timbre). For a quiet head this is exact (the head is linear apart from the tension modulation).
    pub fn set_strike_gain(&mut self, g: f64) { self.next_gain = Some(g); }
    /// Stop all sound immediately (no allocation): zero the membrane state and remove mallets.
    pub fn silence(&mut self) {
        for x in self.q.iter_mut() { *x = 0.0; }
        for x in self.q1.iter_mut() { *x = 0.0; }
        for m in self.mallets.iter_mut() { m.active = false; }
        self.energy = 0.0;
        if let Some(vk) = self.vk.as_mut() { vk.reset(); }
        if let Some(rz) = self.ritz.as_mut() { rz.reset(); }
        self.casc_env = 0.0;
        self.stick_y = [[0.0; 2]; 4];
    }
    /// Rough loudness proxy (sum of modal velocities squared) for silence detection.
    pub fn is_quiet(&self) -> bool {
        !self.mallets.iter().any(|m| m.active) && self.q.iter().zip(&self.q1).all(|(a, b)| (a - b).abs() < 1e-13)
    }

    fn update_coeffs(&mut self) {
        // tension glide (exponential in tension), cloth smoothing
        if self.tension != self.tension_target {
            let l = (self.tension_target / self.tension).ln();
            let st = l.signum() * l.abs().min(self.tension_glide.max(1e-9));
            self.tension *= st.exp();
            if (self.tension_target / self.tension).ln().abs() < 1e-7 { self.tension = self.tension_target; }
        }
        let gliding = self.tension != self.tension_target;
        // cloth smoothing (~25 ms time constant at 48 kHz / 32-sample blocks)
        self.cloth += (self.cloth_target - self.cloth) * 0.03;
        if (self.cloth_target - self.cloth).abs() < 1e-4 { self.cloth = self.cloth_target; }
        self.coeff_dirty = gliding || self.cloth != self.cloth_target;
        let dt = self.dt;
        let mut hg = [[0.0; HAND_P]; HAND_P];
        if self.p.rad_loss || self.p.rad_output { self.fill_gamma_rad(); }
        let gr = std::mem::take(&mut self.gamma_rad);
        self.pump_idx.clear();
        for i in 0..self.n_modes() {
            let mass = self.mass(i);
            let w2 = self.tension * self.k[i] * self.k[i] / mass;
            let w = w2.sqrt();
            let f_hz = w / (2.0 * PI);
            let mut g = if self.p.rad_loss {
                self.p.s_rad * gr[i] + self.p.gamma_int + self.p.gamma_int_f2 * (f_hz / 1000.0).powf(self.p.gamma_int_exp)
                    + if self.m[i] == 0 && self.p.rad_keep_m0 { self.p.gamma_m0 } else { 0.0 }
            } else {
                self.p.gamma_base + self.p.gamma_f2 * (f_hz / 1000.0).powi(2) + if self.m[i] == 0 { self.p.gamma_m0 } else { 0.0 }
            };
            g += self.cloth * self.g_cloth[i] / (2.0 * mass);
            self.gamma0[i] = g;
            let wd = (w2 - g * g).max(1e-6).sqrt();
            let r = (-g * dt).exp();
            if wd * dt > 1.7 {
                // too close to the Nyquist frequency for the explicit tension-modulation term (unstable at high pitch:
                // (ω dt)²(1 + ΔT/T) must stay well below 4); such modes (> 0.27 sr, 13 kHz at 48 kHz) are left silent
                self.a1[i] = 0.0; self.a2[i] = 0.0; self.b[i] = 0.0; self.bk2[i] = 0.0; self.q[i] = 0.0; self.q1[i] = 0.0;
                if self.has_pick_q { for ch in 0..2 { self.pick_q[ch][i] = 0.0; } }
                continue;
            }
            self.a1[i] = 2.0 * r * (wd * dt).cos();
            self.a2[i] = r * r;
            self.b[i] = r * dt * (wd * dt).sin() / (wd * mass);
            self.bk2[i] = self.b[i] * self.k2[i];
            if self.has_pick_q { for ch in 0..2 { self.pick_q[ch][i] = self.pick_qb[ch][i] * wd * dt; } }
            self.pump_lowk2[i] = if self.j[i] < self.p.pump_j0 { self.k2[i] } else { 0.0 };
            if self.pump_lowk2[i] != 0.0 && self.pump_idx.len() < self.pump_idx.capacity() { self.pump_idx.push(i as u32); }
            self.pump_w[i] = if self.p.pump_k > 0.0 && self.j[i] >= self.p.pump_j0 { (wd / (2.0 * PI * 1000.0)).powf(self.p.pump_beta) * dt } else { 0.0 };
            let ps = &self.hand.psi[i];
            for p in 0..HAND_P { for q in 0..HAND_P { hg[p][q] += self.b[i] * ps[p] * ps[q]; } }
        }
        self.hand.g = hg;
        for ms in self.mallets.iter_mut() { ms.g_w = ms.w.iter().zip(&self.b).map(|(w, b)| b * w * w).sum(); }
        if self.p.casc_band_smooth {
            for b in 0..3 {
                let i = self.casc_rep[b];
                let fc = (self.tension * self.k[i] * self.k[i] / self.mass(i)).sqrt() / (2.0 * PI);
                let a = (-2.0 * PI * 2.0 * fc * dt).exp();
                let w = 2.0 * PI * fc * dt;
                let h2 = (1.0 - a) * (1.0 - a) / (1.0 - 2.0 * a * w.cos() + a * a);
                self.casc_lp[b] = (a, 1.0 / h2.sqrt());
            }
        }
        if self.p.rad_output {
            for i in 0..self.n_modes() {
                let mag = self.rad_out_norm * self.moment_sign[i] * (2.0 * gr[i] * self.mass(i)).sqrt();
                let mf = self.m[i] as f64;
                for (ch, th) in [(0usize, 0.9f64), (1usize, 2.3f64)] {
                    let ang = if self.m[i] == 0 { 1.0 } else if self.is_sin[i] { (mf * th).sin() } else { (mf * th).cos() };
                    self.pick[ch][i] = mag * ang;
                }
            }
        }
        self.patch_lvl = 1.0;
        if self.p.distance > 0.0 && !self.p.rad_output {
            let d0 = self.p.mic_z.max(0.01); let dist = self.p.distance.max(d0);
            let i11 = self.find_mode(1, 1); let k11 = self.k[i11];
            let lvl = if self.p.distance_level { d0 / dist } else { 1.0 };
            self.patch_lvl = lvl; // the struck patch's sound falls with distance too
            for ch in 0..2 {
                let th = self.p.pick_th[ch];
                let ang = |m: u32, sin: bool| if m == 0 { 1.0 } else if sin { (m as f64 * th).sin() } else { (m as f64 * th).cos() };
                // the radiated set is scaled to the same total weight of the low modes (j < 15) as the close pickups, so that
                // moving away changes the sound, not the loudness (the 1/d fall is the separate distance_level)
                let (mut sn, mut sf) = (0.0, 0.0);
                for i in 0..self.n_modes() { if self.j[i] < 15.0 {
                    let f = self.moment_sign[i] * (2.0 * gr[i] * self.mass(i)).sqrt() * ang(self.m[i], self.is_sin[i]);
                    sn += self.pick_near[ch][i] * self.pick_near[ch][i]; sf += f * f; } }
                let norm = if sf > 1e-30 { (sn / sf).sqrt() } else { 0.0 };
                let _ = i11;
                for i in 0..self.n_modes() {
                    let far = norm * self.moment_sign[i] * (2.0 * gr[i] * self.mass(i)).sqrt() * ang(self.m[i], self.is_sin[i]);
                    let e = (-(self.k[i] - k11).max(0.0) * (dist - d0)).exp();
                    let f_hz = (self.tension * self.k[i] * self.k[i] / self.mass(i)).sqrt() / (2.0 * PI);
                    let air = 10f64.powf(-0.005 * (f_hz / 1000.0).powf(1.5) * dist / 20.0);
                    let (near, edge) = (self.pick_near[ch][i] - self.pick_edge[ch][i], self.pick_edge[ch][i]);
                    self.pick[ch][i] = (near * e + far * (1.0 - e) + edge) * air * lvl;
                    // the arc's quadrature part of the rim term (edge_arc) is rim sound too: same air and 1/d
                    if self.has_pick_q { self.pick_q[ch][i] *= air * lvl; }
                }
            }
        }
        self.gamma_rad = gr;
    }
    /// Listener distance (m), 0 = the close microphone; `level`: the level falls as 1/d (else only the sound changes).
    /// Takes effect with the next coefficient update (no allocation).
    pub fn set_distance(&mut self, d: f64, level: bool) {
        if d != self.p.distance || level != self.p.distance_level {
            if d == 0.0 && self.p.distance > 0.0 { for ch in 0..2 { let (a, b) = (&mut self.pick[ch], &self.pick_near[ch]); a.copy_from_slice(b); } }
            self.p.distance = d; self.p.distance_level = level; self.coeff_dirty = true;
        }
    }

    /// γ_rad of every mode at the current pitch: table lookup in (m, n), linear interpolation in log f11.
    /// Modes beyond the table: m > RAD_M_MAX → 0 (negligible radiation); n > RAD_N_MAX → value at RAD_N_MAX.
    fn fill_gamma_rad(&mut self) {
        use radiation_table::*;
        let i11 = self.find_mode(1, 1);
        let f11 = (self.tension * self.k[i11] * self.k[i11] / self.m_air[i11]).sqrt() / (2.0 * PI);
        if self.p.size_in != 26 {
            if let Some(sz) = size_tables::SIZES_IN.iter().position(|&s| s == self.p.size_in) {
                use size_tables::*;
                let tf = &SZ_F11[sz]; let lf = f11.ln(); let np = tf.len();
                let mut k = 0; while k + 2 < np && tf[k + 1].ln() < lf { k += 1; }
                let t = ((lf - tf[k].ln()) / (tf[k + 1].ln() - tf[k].ln())).clamp(0.0, 1.0);
                for i in 0..self.n_modes() {
                    let (m, n) = (self.m[i] as usize, (self.n[i] as usize).min(SZ_N_MAX));
                    self.gamma_rad[i] = if m > SZ_M_MAX { 0.0 } else { SZ_GAMMA_RAD[sz][k][m][n - 1] * (1.0 - t) + SZ_GAMMA_RAD[sz][k + 1][m][n - 1] * t };
                }
                return;
            }
        }
        let lf = f11.ln();
        let np = RAD_F11.len();
        let mut k = 0; while k + 2 < np && RAD_F11[k + 1].ln() < lf { k += 1; }
        let t = ((lf - RAD_F11[k].ln()) / (RAD_F11[k + 1].ln() - RAD_F11[k].ln())).clamp(0.0, 1.0);
        for i in 0..self.n_modes() {
            let (m, n) = (self.m[i] as usize, (self.n[i] as usize).min(RAD_N_MAX));
            self.gamma_rad[i] = if m > RAD_M_MAX { 0.0 } else { GAMMA_RAD[k][m][n - 1] * (1.0 - t) + GAMMA_RAD[k + 1][m][n - 1] * t };
        }
    }

    /// Advance one sample; returns stereo output (membrane velocity at two pickups, arbitrary units)
    #[inline]
    pub fn tick(&mut self) -> (f64, f64) {
        if self.counter % self.p.block == 0 && self.coeff_dirty { self.update_coeffs(); }
        self.counter += 1;
        let nm = self.n_modes();
        let dt = self.dt;

        // 1) fused resonator update with explicit Berger tension force (energy from previous sample):
        //    q^{n+1} = a1 q − a2 q^{n−1} − b k² ΔT q,   ΔT = C_nl Σ k² q²
        // the nonlinear terms follow the head's swing as the stroke made it, not as Dynamic range scaled it
        let e_nl = if self.p.berger_j_max > 0.0 {
            let jm = self.p.berger_j_max;
            (0..nm).filter(|&i| self.j[i] < jm).map(|i| self.k2[i] * self.q[i] * self.q[i]).sum::<f64>()
        } else { self.energy };
        let dtn_now = self.nl_c * e_nl * self.nl_inv_g2;
        let dtn = if self.p.berger_tau_s > 0.0 {
            self.dtn_lp += (dtn_now - self.dtn_lp) * (1.0 - (-dt / self.p.berger_tau_s).exp()); self.dtn_lp
        } else { dtn_now };
        {
            let (q, q1, a1, a2, bk2) = (&mut self.q[..nm], &mut self.q1[..nm], &self.a1[..nm], &self.a2[..nm], &self.bk2[..nm]);
            for i in 0..nm {
                let qi = q[i];
                let qn = a1[i] * qi - a2[i] * q1[i] - bk2[i] * dtn * qi;
                q1[i] = qi;
                q[i] = qn; // q now holds q^{n+1}(free), q1 holds q^n
            }
        }
        // 2) kettle air spring (rank-1 over axisymmetric modes), uses q^n
        let mut dv = 0.0;
        for &i in &self.n_m0 { dv += self.s_int[i] * self.q1[i]; }
        let p_cav = self.cav_k * dv;
        for &i in &self.n_m0 { self.q[i] -= self.b[i] * p_cav * self.s_int[i]; }
        // 2b) PSEUDO strike component (casc_k): smooth in level, white in time, through the membrane's modes
        if self.p.casc_k > 0.0 {
            if let Some(sl) = self.last_slot {
                let r = if self.p.casc_local {
                    let ring = &self.mallets[sl].ring;
                    let ws: f64 = self.low_modes.iter().map(|&i| ring[i] * self.q1[i]).sum();
                    // fixed reference radius (the Medium mallet's), so the level does not depend on the mallet's contact radius
                    // (with the Hard mallet's 10 mm the level was ~30× larger and the strike component ran away)
                    let rc = MalletType::MEDIUM.r_contact;
                    (ws / rc) * (ws / rc)
                } else {
                    let el: f64 = self.low_modes.iter().map(|&i| self.k2[i] * self.q1[i] * self.q1[i]).sum();
                    self.c_nl_ref * el / self.tension.max(1.0)
                };
                let v0 = self.mallets[sl].v_intent;
                let (glo, ghi) = if self.mallets[sl].t.name == "wood" && self.p.casc_wood_v_hi > self.p.casc_wood_v_lo {
                    (self.p.casc_wood_v_lo, self.p.casc_wood_v_hi) } else { (self.p.casc_v_lo, self.p.casc_v_hi) };
                let gate = if ghi > glo {
                    let x = ((v0 - glo) / (ghi - glo)).clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x)
                } else { 1.0 };
                let lvl = r.powf(self.p.casc_p) * gate;
                if lvl > self.casc_lvl_max { self.casc_lvl_max = lvl; }
                // safety cap (2× the largest level of a Medium fff strike with the defaults): without it the component
                // can run away when the local stiffening is off
                let lvl = lvl.min(self.p.casc_lvl_cap);
                let lvl = if self.p.casc_time_ms > 0.0 { lvl * (-(self.casc_t as f64) * dt / (self.p.casc_time_ms * 1e-3)).exp() } else { lvl };
                let lvl = if self.p.casc_rel_ms > 0.0 {
                    let tau = if lvl > self.casc_env { self.p.casc_att_ms.max(0.01) } else { self.p.casc_rel_ms } * 1e-3;
                    self.casc_env += (lvl - self.casc_env) * (1.0 - (-dt / tau).exp());
                    self.casc_env
                } else { lvl };
                if lvl > 1e-12 {
                    self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17;
                    let mut u = (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
                    if self.p.casc_u_lp > 0.0 {
                        let a = (-2.0 * PI * self.p.casc_u_lp * dt).exp();
                        self.casc_u = a * self.casc_u + (1.0 - a) * u;
                        u = self.casc_u * ((1.0 + a) / (1.0 - a)).sqrt(); // keep the variance of u
                    }
                    let fz = self.p.casc_k * 100.0 * lvl * u;
                    let mut fzb = [fz; 3];
                    if self.p.casc_bands {
                        for b in 0..3 {
                            let st = &mut self.casc_rng3[b];
                            *st ^= *st << 13; *st ^= *st >> 7; *st ^= *st << 17;
                            let mut ub = (*st >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
                            if self.p.casc_band_smooth {
                                let (a, inv_h) = self.casc_lp[b]; // |H(f_centre)|⁻¹, computed with the coefficients
                                self.casc_u3[b] = a * self.casc_u3[b] + (1.0 - a) * ub;
                                ub = self.casc_u3[b] * inv_h;
                            }
                            fzb[b] = self.p.casc_k * 100.0 * lvl * ub;
                        }
                    }
                    let ring = &self.mallets[sl].ring;
                    // onset fade of the strike component alone (the membrane's own attack is untouched)
                    let on = if self.p.casc_onset_ms > 0.0 {
                        let x = (self.casc_t as f64 * dt / (self.p.casc_onset_ms * 1e-3)).min(1.0); x * x * (3.0 - 2.0 * x)
                    } else { 1.0 };
                    if on > 0.0 {
                        for k in 0..3 { fzb[k] *= on; }
                        for &(i, bnd, wt) in &self.casc_list {
                            let i = i as usize;
                            self.q[i] += self.b[i] * ring[i] * fzb[bnd as usize] * wt;
                        }
                    }
                }
            }
        }
        self.casc_t = self.casc_t.saturating_add(1);
        // 3) EXPERIMENTAL von Kármán (non-uniform in-plane stress), explicit from q^n, held between updates
        if let Some(vk) = self.vk.as_mut() {
            vk.update(&self.q1);
            for i in 0..nm { self.q[i] += self.b[i] * vk.force[i]; }
        }
        if let Some(rz) = self.ritz.as_mut() {
            rz.update(&self.q1);
            for i in 0..nm { self.q[i] += self.b[i] * rz.force[i]; }
        }

        // 4b) mallets: implicit Hunt–Crossley contact, solved per mallet (Gauss–Seidel if several)
        //     δ^{n+1} = δ_free − C·F,  C = dt²/m + Σ b_i w_i²,  F = max(0, k δ^α (1 + λ δ̇)),  δ̇ = (δ^{n+1} − δ^n)/dt
        self.last_force = 0.0; self.wood_force = 0.0;
        for ms in self.mallets.iter_mut().filter(|m| m.active) {
            let wfree: f64 = ms.w.iter().zip(&self.q).map(|(a, b)| a * b).sum::<f64>() / ms.gain;
            let yfree = 2.0 * ms.y - ms.y_prev;
            let dfree = yfree - wfree;
            let mut force = 0.0;
            let g = ms.g_w;
            if dfree > 0.0 {
                let c = dt * dt / ms.t.mass + g;
                let t = ms.t; let dprev = ms.delta_prev; let hc_eps = self.p.hc_eps;
                let phi = |f: f64| { let d = dfree - c * f; if d <= 0.0 { 0.0 } else {
                    let core = if t.core_d > 0.0 && d > t.core_d { t.core_k * (d - t.core_d).powf(t.core_alpha) } else { 0.0 };
                    let u = 1.0 + t.lambda * (d - dprev) / dt;
                    // hc_eps > 0: the damping factor goes to zero smoothly instead of being clipped at 0 while the felt is
                    // still pressed in (the clip made a kink in the force at release, heard as a click on low fff strokes)
                    let u = if hc_eps > 0.0 { 0.5 * (u + (u * u + hc_eps * hc_eps).sqrt()) } else { u };
                    ((t.k_c * d.powf(t.alpha) + core) * u).max(0.0) } };
                let (mut lo, mut hi) = (0.0, dfree / c);
                for _ in 0..48 { let mid = 0.5 * (lo + hi); if mid - phi(mid) < 0.0 { lo = mid } else { hi = mid } }
                force = 0.5 * (lo + hi);
            }
            let delta = dfree - (dt * dt / ms.t.mass + if force > 0.0 { g } else { 0.0 }) * force;
            ms.y_prev = ms.y; ms.y = yfree - dt * dt * force / ms.t.mass;
            let dprev_old = ms.delta_prev;
            ms.delta_prev = delta;
            self.last_force += force;
            if ms.t.name == "wood" { self.wood_force += force * ms.gain; }
            if force > 0.0 {
                // local stiffening (default path, on the contact profile): w after the mallet's own push is
                // wfree + g·force, so it needs no extra pass; both forces are applied in one pass
                let mut f_loc = 0.0;
                if ms.contact_samples == 0 { ms.w_base = wfree; }
                if ms.k3 > 0.0 && !self.p.local_ring {
                    // the local stiffening comes from the indentation under the felt, so it is measured from where the head
                    // was when the mallet touched it (on a vibrating head, e.g. in a roll, the head's own swing is not indentation)
                    let w0 = wfree + g * force - ms.w_base;
                    if w0 > 0.0 { let k = 3.0 * ms.k3 * w0 * w0; f_loc = ms.k3 * w0 * w0 * w0 / (1.0 + k * g); }
                }
                let fnet = (force - f_loc) * ms.gain;
                if self.p.contact_noise > 0.0 {
                    // felt roughness, applied in the same pass as the contact force
                    self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17;
                    let u = (self.rng >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
                    let fz = self.p.contact_noise * 100.0 * (ms.v0 / 9.0).powf(self.p.noise_beta) * u * ms.gain;
                    let (q, b, w, ring) = (&mut self.q[..nm], &self.b[..nm], &ms.w[..nm], &ms.ring[..nm]);
                    for i in 0..nm { q[i] += b[i] * (w[i] * fnet + ring[i] * fz); }
                } else {
                    for i in 0..nm { self.q[i] += self.b[i] * ms.w[i] * fnet; }
                }
                if ms.contact_samples == 0 && self.log_contacts { self.contact_vrel.push((dfree - dprev_old) / dt); }
                ms.contact_samples += 1;
                if force > ms.max_force { ms.max_force = force; }
                if self.p.local_k3 > 0.0 && self.p.local_ring {
                    // local stiffening on the edge ring (experimental): restoring force K3 w³ at w^{n+1}: restoring force K3 w³ at w^{n+1}, linearised about the
                    // current predicted w: f = K3 w0³ + 3 K3 w0² (w − w0), solved with the patch compliance g
                    let wt = if self.p.local_ring { &ms.ring } else { &ms.w };
                    let g: f64 = wt.iter().zip(&self.b).map(|(w, b)| b * w * w).sum();
                    let w0: f64 = wt.iter().zip(&self.q).map(|(a, b)| a * b).sum();
                    if w0 > 0.0 {
                        let k = 3.0 * self.p.local_k3 * w0 * w0;
                        let f = self.p.local_k3 * w0 * w0 * w0 / (1.0 + k * g); // restoring force after the implicit step
                        for i in 0..nm { self.q[i] -= self.b[i] * wt[i] * f; }
                    }
                }
            }
            ms.age += 1;
            let leaving = delta < -0.003 && ms.y < ms.y_prev;
            if (ms.contact_samples > 0 && leaving) || ms.age > (0.25 * self.sr) as usize {
                ms.active = false;
                if self.log_contacts { self.contact_log.push((ms.contact_samples, ms.max_force)); }
            }
        }

        // 5) hand: implicit multi-point damper + spring:  (I + c/(2dt) G) f = −c/(2dt)(w_free − w_prev) − k w_now
        if self.hand.target > 0.0 || self.hand.amount > 0.0 {
            let h = &mut self.hand;
            if h.amount == 0.0 { // (re)entering contact: no artificial velocity jump
                for p in 0..HAND_P { h.w_prev[p] = (0..nm).map(|i| h.psi[i][p] * self.q1[i]).sum(); }
            }
            if h.amount < h.target { h.amount = (h.amount + h.rate).min(h.target); }
            else if h.amount > h.target { h.amount = (h.amount - h.rate).max(h.target); }
            let c = h.c * h.amount / HAND_P as f64; let kh = h.k * h.amount / HAND_P as f64;
            let mut wfree = [0.0; HAND_P]; let mut wnow = [0.0; HAND_P];
            for i in 0..nm { let ps = &h.psi[i]; for p in 0..HAND_P { wfree[p] += ps[p] * self.q[i]; wnow[p] += ps[p] * self.q1[i]; } }
            let s2 = c / (2.0 * dt);
            let mut a = [[0.0; HAND_P]; HAND_P]; let mut rhs = [0.0; HAND_P];
            for p in 0..HAND_P {
                for q in 0..HAND_P { a[p][q] = s2 * h.g[p][q] + if p == q { 1.0 } else { 0.0 }; }
                rhs[p] = -s2 * (wfree[p] - h.w_prev[p]) - kh * wnow[p];
            }
            let fh = solve_small(a, rhs);
            for i in 0..nm { let ps = &h.psi[i]; let mut acc = 0.0; for p in 0..HAND_P { acc += ps[p] * fh[p]; } self.q[i] += self.b[i] * acc; }
            h.w_prev = wnow;
        }

        // 6) output (velocity at pickups) fused with the energy sum for the next sample's tension
        let (mut l, mut r, mut e) = (0.0, 0.0, 0.0);
        // patch_gain > 0: velocity of the struck patch (the last stroke's contact weights), for its sound through the air
        let mut vs = 0.0;
        if self.p.patch_gain > 0.0 && self.patch_on {
            let (q, q1, sw) = (&self.q[..nm], &self.q1[..nm], &self.patch_w[..nm]);
            for i in 0..nm { vs += sw[i] * (q[i] - q1[i]); }
        }
        {
            let (q, q1, pl, pr, k2) = (&self.q[..nm], &self.q1[..nm], &self.pick[0][..nm], &self.pick[1][..nm], &self.k2[..nm]);
            if self.has_pick_q {
                let (ql, qr) = (&self.pick_q[0][..nm], &self.pick_q[1][..nm]);
                for i in 0..nm {
                    let v = q[i] - q1[i]; let x = 0.5 * (q[i] + q1[i]);
                    l += pl[i] * v + ql[i] * x; r += pr[i] * v + qr[i] * x;
                    e += k2[i] * q[i] * q[i];
                }
            } else {
                for i in 0..nm {
                    let v = q[i] - q1[i];
                    l += pl[i] * v; r += pr[i] * v;
                    e += k2[i] * q[i] * q[i];
                }
            }
        }
        self.energy = e;
        if self.p.pump_k > 0.0 {
            // only the modes below pump_j0 contribute (the others have lk = 0; skipping them leaves the sum bit-identical)
            let el: f64 = { let (q, lk) = (&self.q[..nm], &self.pump_lowk2[..nm]); self.pump_idx.iter().map(|&i| { let i = i as usize; lk[i] * q[i] * q[i] }).sum() };
            let strain = self.c_nl_ref * el * self.nl_inv_g2 / self.tension.max(1.0);
            // pump_eta_s > 0: the high modes may hold at most η·(S / S_ref) of the low modes' energy instead of η: the
            // transfer grows with the strain, so as the head calms down the high modes fall faster than the low ones
            // (owner 2026-11-28: rolls on the big drums left a reverb-like wash; the takes' 2–8 kHz fall 12–20 dB in 0.15 s)
            let eta = if self.p.pump_eta_s > 0.0 { self.p.pump_eta * (strain / self.p.pump_eta_s).min(1.0) } else { self.p.pump_eta };
            let sat = if self.p.pump_eta > 0.0 { (1.0 - (e - el) / (eta * el).max(1e-30)).clamp(0.0, 1.0) } else { 1.0 };
            // pump_sref > 0: the gain grows as S² instead of S (S·(S/S_ref)), so the pumping is strong while the mallet presses
            // the head (S near S_ref) and weak at the moderate strain that stays afterwards or in a roll (owner 2026-11-28:
            // CC11 ≈ 110 rolls left a reverb-like 1–2.5 kHz wash; the takes' high band falls ~15 dB within 0.15 s of fff)
            let shape = if self.p.pump_sref > 0.0 { strain / self.p.pump_sref } else { 1.0 };
            let s = strain * shape * self.p.pump_k * sat;
            if s > 1e-9 {
                let (q, q1, pw) = (&mut self.q[..nm], &mut self.q1[..nm], &self.pump_w[..nm]);
                for i in self.hf_pump_start..nm { let g = 1.0 + s * pw[i]; q[i] *= g; q1[i] *= g; }
            }
        }
        let g = self.sr * self.out_gain;
        let mut stick = 0.0;
        if self.p.stick_gain > 0.0 {
            const RATIO: [f64; 4] = [1.0, 2.756, 5.404, 8.933];
            const AMP: [f64; 4] = [1.0, 0.7, 0.5, 0.35];
            let dt = self.dt;
            for m in 0..4 {
                let w = 2.0 * PI * self.p.stick_f1 * RATIO[m]; if w * dt > 1.5 { continue; }
                let r = (-w / (2.0 * self.p.stick_q) * dt).exp();
                let (y, y1) = (self.stick_y[m][0], self.stick_y[m][1]);
                let yn = 2.0 * r * (w * dt).cos() * y - r * r * y1 + dt * dt * AMP[m] * self.wood_force;
                stick += yn - y; // velocity (radiated ∝ velocity, like the membrane output)
                self.stick_y[m] = [yn, y];
            }
            stick *= self.p.stick_gain * self.sr * self.out_gain;
        }
        let patch = if self.p.patch_gain > 0.0 && self.patch_on {
            // the struck patch radiates p ∝ A · acceleration(t − R/c) / R; relative to the part under the microphone the
            // delay is (R − mic_z)/c. vs is the patch velocity per sample, so its change per sample is the acceleration
            let n = self.p_hist.len();
            let acc = vs - self.vs_prev; self.vs_prev = vs;
            self.p_hist[self.p_pos] = acc;
            let a = self.p_hist[(self.p_pos + n - self.direct_delay) % n];
            self.p_pos = (self.p_pos + 1) % n;
            self.p.patch_gain * self.patch_lvl * self.out_gain * self.sr * self.sr * a / self.direct_r
        } else { 0.0 };
        let dir = if self.p.direct_gain != 0.0 {
            let n = self.f_hist.len();
            self.f_hist[self.f_pos] = self.last_force;
            let v = self.f_hist[(self.f_pos + n - self.direct_delay) % n];
            self.f_pos = (self.f_pos + 1) % n;
            self.p.direct_gain * self.out_gain * v / self.direct_r
        } else { 0.0 };
        let imp = if self.p.impact_gain != 0.0 { self.p.impact_gain * self.out_gain * (self.last_force - self.prev_force) * self.sr } else { 0.0 };
        self.prev_force = self.last_force;
        (l * g + imp + stick + dir + patch, r * g + imp + stick + dir + patch)
    }

    /// Instantaneous effective frequency of mode i (Hz), linear part only
    pub fn mode_freq(&self, i: usize) -> f64 {
        (self.tension * self.k[i] * self.k[i] / self.mass(i)).sqrt() / (2.0 * PI)
    }
    pub fn find_mode(&self, m: u32, n: u32) -> usize {
        (0..self.n_modes()).find(|&i| self.m[i] == m && self.n[i] == n && !self.is_sin[i]).unwrap()
    }
}

fn i0_01(d: &Drum) -> usize { d.find_mode(0, 1) }

/// Average of a mode over a contact disk ≈ 2 J1(kr)/(kr) (uniform pressure; used for the hand)
pub fn disk_filter(x: f64) -> f64 {
    if x < 1e-6 { 1.0 } else { 2.0 * bessel::jn(1, x) / x }
}
/// Mode weighting for a Hertzian contact (pressure ∝ sqrt(1 − ρ²/a²), as for a felt ball):
/// 2-D Fourier transform = 3 (sin x − x cos x) / x³. Smaller sidelobes than a uniform disk,
/// so a wider contact always softens the top end.
pub fn hertz_filter(x: f64) -> f64 {
    if x < 1e-3 { 1.0 - x * x / 10.0 } else { 3.0 * (x.sin() - x * x.cos()) / (x * x * x) }
}

/// Gaussian elimination with partial pivoting for the small hand system.
fn solve_small(mut a: [[f64; HAND_P]; HAND_P], mut b: [f64; HAND_P]) -> [f64; HAND_P] {
    for col in 0..HAND_P {
        let piv = (col..HAND_P).max_by(|&i, &j| a[i][col].abs().partial_cmp(&a[j][col].abs()).unwrap()).unwrap();
        a.swap(col, piv); b.swap(col, piv);
        for r in col + 1..HAND_P {
            let f = a[r][col] / a[col][col];
            for c in col..HAND_P { a[r][c] -= f * a[col][c]; }
            b[r] -= f * b[col];
        }
    }
    let mut x = [0.0; HAND_P];
    for r in (0..HAND_P).rev() {
        let mut s = b[r];
        for c in r + 1..HAND_P { s -= a[r][c] * x[c]; }
        x[r] = s / a[r][r];
    }
    x
}
