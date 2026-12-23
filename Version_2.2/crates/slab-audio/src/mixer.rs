use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use slab_math::Vec3;
use crate::dsp::{lowpass_step, soft_clip, NoiseGen};
use crate::winmm::{
    waveOutClose, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
    waveOutWrite, WAVEFORMATEX, WAVEHDR, WAVE_FORMAT_PCM, WAVE_MAPPER, WHDR_DONE,
};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum SoundCue {
    RevolverShot,
    DeagleShot,
    RicochetPing,
    ScytheSlash,
    ScytheThrow,
    ScytheEmbed,
    BoomerangThrow,
    BoomerangCatch,
    WeaponSwitch,
    ShieldDeflect,
    ShieldDown,
    CylinderThrow,
    CylinderReload,
    ReloadOpen,
    ReloadInsert,
    MoltenDetonate,
    HydraulicKick,
    ParrySwing,
    ParryRing,
    ParryWhiff,
    ScytheDash,
    GearPickup,
    GroundSlamDive,
    GroundSlamImpact,
    StalkerKick,
    SpawnAlert,
    ConcreteCrack,
    SlabCollapse,
    RelayShatter,
    ElevatorPlunge,
    HitConfirm,
    Footstep,
    PlayerHurt,
    UpgradePick,
}

struct CueCmd {
    cue: SoundCue,
    gain: f32,
    pitch: f32,
    pan: f32,
}

struct Voice {
    cue: SoundCue,
    t: f32,
    phase: f32,
    dur: f32,
    gain: f32,
    pitch: f32,
    pan: f32,
    lp: f32,
}

pub struct AudioEngine {
    tx: Option<mpsc::Sender<CueCmd>>,
    stop: Arc<AtomicBool>,
    time_scale_bits: Arc<AtomicU32>,
    intensity_bits: Arc<AtomicU32>,
    listener_pos: std::sync::Mutex<(Vec3, Vec3)>,
    thread: Option<JoinHandle<()>>,
}

impl AudioEngine {
    pub fn init(sample_rate: u32) -> Result<Self, u32> {
        let stop = Arc::new(AtomicBool::new(false));
        let time_scale_bits = Arc::new(AtomicU32::new(1.0f32.to_bits()));
        let intensity_bits = Arc::new(AtomicU32::new(0.25f32.to_bits()));
        let (tx, rx) = mpsc::channel::<CueCmd>();

        let stop_t = Arc::clone(&stop);
        let ts_t = Arc::clone(&time_scale_bits);
        let int_t = Arc::clone(&intensity_bits);

        let handle = thread::spawn(move || {
            run_mixer_thread(sample_rate, rx, stop_t, ts_t, int_t);
        });

        Ok(Self {
            tx: Some(tx),
            stop,
            time_scale_bits,
            intensity_bits,
            listener_pos: std::sync::Mutex::new((Vec3::ZERO, Vec3::X)),
            thread: Some(handle),
        })
    }

    pub fn dummy() -> Self {
        Self {
            tx: None,
            stop: Arc::new(AtomicBool::new(true)),
            time_scale_bits: Arc::new(AtomicU32::new(1.0f32.to_bits())),
            intensity_bits: Arc::new(AtomicU32::new(0.0f32.to_bits())),
            listener_pos: std::sync::Mutex::new((Vec3::ZERO, Vec3::X)),
            thread: None,
        }
    }

    pub fn set_listener(&self, pos: Vec3, right: Vec3, time_scale: f32, intensity: f32) {
        if let Ok(mut g) = self.listener_pos.lock() {
            *g = (pos, right);
        }
        self.time_scale_bits.store(time_scale.clamp(0.2, 1.2).to_bits(), Ordering::Relaxed);
        self.intensity_bits.store(intensity.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn play_2d(&self, cue: SoundCue, gain: f32, pitch: f32) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(CueCmd { cue, gain, pitch, pan: 0.0 });
        }
    }

    pub fn play_3d(&self, cue: SoundCue, world_pos: Vec3, gain: f32, pitch: f32) {
        if let Some(tx) = &self.tx {
            let (lpos, lright) = self.listener_pos.lock().map(|g| *g).unwrap_or((Vec3::ZERO, Vec3::X));
            let delta = world_pos - lpos;
            let dist = delta.length().max(0.5);
            let att = (1.0 / (1.0 + dist * dist * 0.008)).clamp(0.0, 1.0);
            let pan = delta.normalized().dot(lright).clamp(-1.0, 1.0);
            if att > 0.02 {
                let _ = tx.send(CueCmd { cue, gain: gain * att, pitch, pan });
            }
        }
    }

    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.tx.take();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.tx.take();
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

fn cue_duration(cue: SoundCue) -> f32 {
    match cue {
        SoundCue::RevolverShot => 0.42,
        SoundCue::DeagleShot => 0.36,
        SoundCue::RicochetPing => 0.34,
        SoundCue::ScytheSlash => 0.28,
        SoundCue::ScytheThrow => 0.44,
        SoundCue::ScytheEmbed => 0.42,
        SoundCue::BoomerangThrow => 0.38,
        SoundCue::BoomerangCatch => 0.16,
        SoundCue::WeaponSwitch => 0.12,
        SoundCue::ShieldDeflect => 0.30,
        SoundCue::ShieldDown => 0.85,
        SoundCue::CylinderThrow => 0.34,
        SoundCue::CylinderReload => 0.28,
        SoundCue::ReloadOpen => 0.30,
        SoundCue::ReloadInsert => 0.32,
        SoundCue::MoltenDetonate => 0.85,
        SoundCue::HydraulicKick => 0.28,
        SoundCue::ParrySwing => 0.26,
        SoundCue::ParryRing => 0.88,
        SoundCue::ParryWhiff => 0.34,
        SoundCue::ScytheDash => 0.24,
        SoundCue::GearPickup => 0.32,
        SoundCue::GroundSlamDive => 0.48,
        SoundCue::GroundSlamImpact => 0.96,
        SoundCue::StalkerKick => 0.36,
        SoundCue::SpawnAlert => 0.58,
        SoundCue::ConcreteCrack => 0.22,
        SoundCue::SlabCollapse => 1.05,
        SoundCue::RelayShatter => 0.70,
        SoundCue::ElevatorPlunge => 1.15,
        SoundCue::HitConfirm => 0.08,
        SoundCue::Footstep => 0.11,
        SoundCue::PlayerHurt => 0.30,
        SoundCue::UpgradePick => 0.38,
    }
}

fn render_voice(v: &mut Voice, dt_v: f32, noise: &mut NoiseGen) -> f32 {
    let t = v.t;
    let p = v.pitch;
    let tau = std::f32::consts::TAU;
    match v.cue {
        SoundCue::RevolverShot => {
            let f = (175.0 * (1.0 - t * 2.1).max(0.28)) * p;
            v.phase += f * dt_v * tau;
            let sub = v.phase.sin() * (-t * 14.0).exp() * 0.95;
            let crack = lowpass_step(&mut v.lp, noise.next(), (0.72 - t * 1.4).max(0.08))
                * (-t * 22.0).exp() * 1.15;
            let tail = noise.next() * (-t * 5.8).exp() * 0.24;
            let metallic = (t * 1240.0 * p * tau).sin() * (-t * 32.0).exp() * 0.18;
            sub + crack + tail + metallic
        }
        SoundCue::DeagleShot => {
            // Crisp high-caliber .50 AE desert eagle crack + snappy chrome slide blowback clack
            let f = (230.0 * (1.0 - t * 2.6).max(0.32)) * p;
            v.phase += f * dt_v * tau;
            let punch = v.phase.sin() * (-t * 18.0).exp() * 0.92;
            let snap = lowpass_step(&mut v.lp, noise.next(), (0.86 - t * 1.8).max(0.10))
                * (-t * 26.0).exp() * 1.25;
            let dt_s = (t - 0.045).max(0.0);
            let slide = if t > 0.045 {
                (dt_s * 2450.0 * p * tau).sin() * (-dt_s * 52.0).exp() * 0.38
            } else {
                0.0
            };
            punch + snap + slide
        }
        SoundCue::RicochetPing => {
            // Classic high-velocity metallic ricochet whistle-zing!
            let f = (1850.0 + (1.0 - t * 2.4).max(0.0) * 1450.0) * p;
            v.phase += f * dt_v * tau;
            let zing = (v.phase.sin() * 0.58 + (v.phase * 1.52).sin() * 0.28) * (-t * 11.5).exp();
            let spark = lowpass_step(&mut v.lp, noise.next(), 0.78) * (-t * 46.0).exp() * 0.42;
            zing + spark
        }
        SoundCue::ScytheSlash => {
            // Cold-steel heavy crescent cleave + whistling air arc
            let f = (680.0 - t * 1150.0).max(160.0) * p;
            v.phase += f * dt_v * tau;
            let ring = (v.phase.sin() * 0.34 + (t * 1980.0 * p * tau).sin() * 0.18 * (-t * 18.0).exp()) * (-t * 10.0).exp();
            let whoosh = lowpass_step(&mut v.lp, noise.next(), (0.64 - t * 1.5).max(0.12))
                * (t * 32.0).min(1.0) * (-t * 11.0).exp() * 0.95;
            ring + whoosh
        }
        SoundCue::ScytheThrow => {
            // Rhythmic spinning heavy bone-steel polearm whoosh
            let lfo = 0.55 + 0.45 * (t * 26.0 * tau).sin();
            v.phase += (360.0 + t * 280.0) * p * dt_v * tau;
            let spin = lowpass_step(&mut v.lp, noise.next(), 0.42) * lfo * (t * 18.0).min(1.0) * (-t * 4.5).exp() * 0.78;
            let steel = v.phase.sin() * lfo * (-t * 6.0).exp() * 0.28;
            spin + steel
        }
        SoundCue::ScytheEmbed => {
            // Sharp heavy steel blade impaling concrete floor + metallic quiver ring
            let f = 148.0 * (1.0 - t * 1.8).max(0.35);
            v.phase += f * dt_v * tau;
            let thud = v.phase.sin() * (-t * 14.0).exp() * 0.88;
            let crack = lowpass_step(&mut v.lp, noise.next(), 0.58) * (-t * 24.0).exp() * 0.82;
            let quiver = ((t * 920.0 * p * tau).sin() * 0.34 + (t * 1540.0 * p * tau).sin() * 0.24) * (-t * 7.2).exp();
            thud + crack + quiver
        }
        SoundCue::BoomerangThrow => {
            // Crisp rapid spinning chrome boomerang flutter ("whir-whir-whir")
            let flutter = 0.5 + 0.5 * (t * 38.0 * tau).sin();
            let f = (740.0 + flutter * 240.0) * p;
            v.phase += f * dt_v * tau;
            let air = lowpass_step(&mut v.lp, noise.next(), 0.54) * flutter * (t * 26.0).min(1.0) * (-t * 5.8).exp() * 0.68;
            let edge = v.phase.sin() * flutter * (-t * 7.5).exp() * 0.30;
            air + edge
        }
        SoundCue::BoomerangCatch => {
            // Snappy grip slap + metallic chrome chime
            let slap = lowpass_step(&mut v.lp, noise.next(), 0.48) * (-t * 42.0).exp() * 0.62;
            let chime = (t * 1880.0 * p * tau).sin() * (-t * 28.0).exp() * 0.38;
            slap + chime
        }
        SoundCue::WeaponSwitch => {
            let c1 = (t * 1420.0 * p * tau).sin() * (-t * 60.0).exp() * 0.34;
            let dt2 = (t - 0.035).max(0.0);
            let c2 = if t > 0.035 {
                (dt2 * 2240.0 * p * tau).sin() * (-dt2 * 64.0).exp() * 0.32
            } else {
                0.0
            };
            c1 + c2
        }
        SoundCue::ShieldDeflect => {
            // Resonant energy barrier repulsion hum + crystalline bounce
            let f = (880.0 - t * 620.0).max(240.0) * p;
            v.phase += f * dt_v * tau;
            let barrier = (v.phase.sin() * 0.52 + (v.phase * 2.02).sin() * 0.30) * (-t * 10.0).exp();
            let zap = lowpass_step(&mut v.lp, noise.next(), 0.65) * (-t * 36.0).exp() * 0.38;
            barrier + zap
        }
        SoundCue::ShieldDown => {
            // Dramatic downward power-collapse sweep + crystalline shatter chord
            let f = (620.0 * (1.0 - t * 0.85).max(0.16)) * p;
            v.phase += f * dt_v * tau;
            let drop = v.phase.sin() * (-t * 3.4).exp() * 0.72;
            let chord = ((t * 523.25 * tau).sin() * 0.28 + (t * 783.99 * tau).sin() * 0.24 + (t * 1046.5 * tau).sin() * 0.20)
                * (-t * 4.5).exp();
            let crackle = lowpass_step(&mut v.lp, noise.next(), 0.45) * (-t * 5.8).exp() * 0.45;
            drop + chord + crackle
        }
        SoundCue::CylinderThrow => {
            let whoosh = lowpass_step(&mut v.lp, noise.next(), 0.28) * (1.0 - (t / v.dur)).sin() * 0.45;
            v.phase += (540.0 + t * 900.0) * dt_v * tau;
            let whirr = v.phase.sin() * (-t * 8.0).exp() * 0.28;
            whoosh + whirr
        }
        SoundCue::CylinderReload => {
            // Crisp top-break barrel lock-shut snap + latch click
            let snap = lowpass_step(&mut v.lp, noise.next(), 0.62) * (-t * 34.0).exp() * 0.58;
            let c1 = (t * 1680.0 * p * tau).sin() * (-t * 42.0).exp() * 0.50;
            let dt2 = (t - 0.08).max(0.0);
            let c2 = if t > 0.08 {
                (dt2 * 2420.0 * p * tau).sin() * (-dt2 * 48.0).exp() * 0.55
            } else {
                0.0
            };
            snap + c1 + c2
        }
        SoundCue::ReloadOpen => {
            // Mechanical break-latch release + hollow brass drum eject clatter
            let latch = (t * 2100.0 * p * tau).sin() * (-t * 55.0).exp() * 0.48;
            let slide = lowpass_step(&mut v.lp, noise.next(), 0.44) * (-t * 18.0).exp() * 0.42;
            let dt2 = (t - 0.12).max(0.0);
            let eject = if t > 0.12 {
                ((dt2 * 980.0 * tau).sin() * 0.35 + (dt2 * 1490.0 * tau).sin() * 0.24) * (-dt2 * 26.0).exp()
            } else {
                0.0
            };
            latch + slide + eject
        }
        SoundCue::ReloadInsert => {
            // Fresh cylinder seating thud + rapid 6-chamber ratchet spin clicks!
            let seat = (t * 320.0 * tau).sin() * (-t * 36.0).exp() * 0.55;
            let mut ratchet = 0.0f32;
            for k in 0..5 {
                let tk = 0.055 + k as f32 * 0.042;
                if t > tk {
                    let dt_k = t - tk;
                    ratchet += (dt_k * (2850.0 + k as f32 * 140.0) * tau).sin() * (-dt_k * 85.0).exp() * 0.38;
                }
            }
            seat + ratchet
        }
        SoundCue::MoltenDetonate => {
            let f = 98.0 * (1.0 - t * 0.72).max(0.30);
            v.phase += f * dt_v * tau;
            let boom = v.phase.sin() * (-t * 4.5).exp() * 1.05;
            let roar = lowpass_step(&mut v.lp, noise.next(), (0.45 - t * 0.4).max(0.05))
                * (-t * 3.8).exp() * 0.95;
            boom + roar
        }
        SoundCue::HydraulicKick => {
            let f = 140.0 * (1.0 - t * 2.4).max(0.32);
            v.phase += f * dt_v * tau;
            let thump = v.phase.sin() * (-t * 16.0).exp() * 0.85;
            let hiss = lowpass_step(&mut v.lp, noise.next(), 0.35) * (-t * 18.0).exp() * 0.48;
            thump + hiss
        }
        SoundCue::ParrySwing => {
            // Distinct armored gauntlet servo sweep + pressurized hydraulic brace snap!
            let f_sw = (290.0 + t * 520.0) * p;
            v.phase += f_sw * dt_v * tau;
            let servo = v.phase.sin() * (-t * 15.0).exp() * 0.34;
            let air = lowpass_step(&mut v.lp, noise.next(), (0.52 - t * 1.2).max(0.10))
                * (t * 28.0).min(1.0) * (-t * 14.0).exp() * 0.62;
            let clank = (t * 1520.0 * p * tau).sin() * (-t * 46.0).exp() * 0.30;
            servo + air + clank
        }
        SoundCue::ParryRing => {
            // ICONIC SLABBREAKER PARRY: anvil titanium clang + crystalline harmonic bell chord + sub-shock + warp sweep!
            let f_sub = 94.0 * (1.0 - t * 1.8).max(0.36);
            v.phase += f_sub * dt_v * tau;
            let sub_punch = v.phase.sin() * (-t * 11.5).exp() * 0.78;

            // Layer 1: Razor-sharp metallic FM anvil clang transient (first 75ms)
            let fm_mod = (t * 3240.0 * p * tau).sin() * (2.6 * (-t * 26.0).exp());
            let clang = ((t * 1174.66 * p * tau + fm_mod).sin() * 0.62
                + (t * 2637.0 * p * tau).sin() * 0.34)
                * (-t * 24.0).exp();
            let spark_snap = lowpass_step(&mut v.lp, noise.next(), 0.78) * (-t * 44.0).exp() * 0.72;

            // Layer 2: Unmistakable ringing titanium D-major/fifth crystal bell chord (sings cleanly for 0.85s!)
            let shimmer = 1.0 + 0.004 * (t * 26.0 * tau).sin();
            let env_ring = (t * 65.0).min(1.0) * (-t * 3.4).exp();
            let bell = ((t * 587.33 * p * shimmer * tau).sin() * 0.38
                + (t * 880.00 * p * tau).sin() * 0.34
                + (t * 1174.66 * p * shimmer * tau).sin() * 0.32
                + (t * 1760.00 * p * tau).sin() * 0.22
                + (t * 2349.32 * p * tau).sin() * 0.14 * (-t * 6.5).exp())
                * env_ring;

            // Layer 3: Cyan time-dilation harmonic swell
            let warp = ((t * (220.0 + t * 280.0) * p * tau).sin()) * (-t * 5.8).exp() * 0.26;

            sub_punch + clang + spark_snap + bell + warp
        }
        SoundCue::ParryWhiff => {
            // Heavy dull pneumatic depressurization hiss + low stalled gear clunk (signals whiff delay!)
            let f = (165.0 * (1.0 - t * 2.0).max(0.35)) * p;
            v.phase += f * dt_v * tau;
            let dull = v.phase.sin() * (-t * 14.0).exp() * 0.42;
            let vent = lowpass_step(&mut v.lp, noise.next(), (0.34 - t * 0.7).max(0.08))
                * (t * 20.0).min(1.0) * (-t * 9.5).exp() * 0.55;
            dull + vent
        }
        SoundCue::ScytheDash => {
            // Razor-fast anime/brutalist forward lunge burst + metallic blade whistle!
            let f = (420.0 + t * 880.0) * p;
            v.phase += f * dt_v * tau;
            let burst = lowpass_step(&mut v.lp, noise.next(), (0.78 - t * 2.2).max(0.14))
                * (t * 42.0).min(1.0) * (-t * 13.5).exp() * 0.86;
            let edge = v.phase.sin() * (-t * 16.0).exp() * 0.26;
            burst + edge
        }
        SoundCue::GearPickup => {
            // Crisp mechanical cog ratchet + warm ascending bio-repair chime!
            let f1 = if t < 0.08 { 659.25 } else if t < 0.16 { 880.0 } else { 1318.5 };
            v.phase += f1 * p * dt_v * tau;
            let chime = (v.phase.sin() * 0.52 + (v.phase * 2.0).sin() * 0.20) * (-t * 8.5).exp();
            let click = (t * 2400.0 * tau).sin() * (-t * 62.0).exp() * 0.34;
            chime + click
        }
        SoundCue::GroundSlamDive => {
            // Descending high-velocity hydraulic meteor dive whistle
            let f = (620.0 - t * 920.0).max(110.0) * p;
            v.phase += f * dt_v * tau;
            let whine = v.phase.sin() * (t * 18.0).min(1.0) * (-t * 4.5).exp() * 0.38;
            let wind = lowpass_step(&mut v.lp, noise.next(), (0.20 + t * 0.9).min(0.75))
                * (t * 14.0).min(1.0) * (-t * 3.5).exp() * 0.56;
            whine + wind
        }
        SoundCue::GroundSlamImpact => {
            // Massive seismic concrete shockwave boom + metallic boot slam + shattering gravel tail
            let f = (128.0 * (1.0 - t * 1.35).max(0.26)) * p;
            v.phase += f * dt_v * tau;
            let sub = (v.phase.sin() * 1.45).clamp(-1.0, 1.0) * (-t * 4.2).exp() * 1.15;
            let crack = lowpass_step(&mut v.lp, noise.next(), (0.68 - t * 0.65).max(0.08))
                * (-t * 5.2).exp() * 1.05;
            let metal = ((t * 460.0 * tau).sin() * 0.40 + (t * 890.0 * tau).sin() * 0.24) * (-t * 19.0).exp();
            let gravel = noise.next() * (-t * 4.8).exp() * 0.28;
            sub + crack + metal + gravel
        }
        SoundCue::StalkerKick => {
            // Heavy armored brute piston wind-up & brutal leg sweep thud
            let f = (190.0 * (1.0 - t * 1.9).max(0.32)) * p;
            v.phase += f * dt_v * tau;
            let thud = v.phase.sin() * (-t * 11.0).exp() * 0.82;
            let mech = lowpass_step(&mut v.lp, noise.next(), 0.42) * (-t * 13.0).exp() * 0.65;
            thud + mech
        }
        SoundCue::SpawnAlert => {
            // Tactical industrial breach horn / materialization pulse
            let env = (t * 16.0).min(1.0) * (-t * 3.8).exp();
            let f = (330.0 + (t * 420.0).min(220.0)) * p;
            v.phase += f * dt_v * tau;
            let tone = (v.phase.sin() * 0.55 + (v.phase * 1.5).sin() * 0.28) * env;
            let static_w = lowpass_step(&mut v.lp, noise.next(), 0.28) * env * 0.30;
            tone + static_w
        }
        SoundCue::ConcreteCrack => {
            lowpass_step(&mut v.lp, noise.next(), 0.42) * (-t * 24.0).exp() * 0.75
        }
        SoundCue::SlabCollapse => {
            v.phase += 56.0 * dt_v * tau;
            let sub = v.phase.sin() * (-t * 2.8).exp() * 0.65;
            let crumble = lowpass_step(&mut v.lp, noise.next(), 0.22) * (-t * 2.2).exp() * 0.82;
            let grits = noise.next() * (-t * 4.0).exp() * 0.20;
            sub + crumble + grits
        }
        SoundCue::RelayShatter => {
            let env = (-t * 4.2).exp();
            let glass = (t * 1760.0 * p * tau).sin() * 0.28
                + (t * 2349.0 * p * tau).sin() * 0.20
                + (t * 520.0 * tau).sin() * 0.30;
            let burst = lowpass_step(&mut v.lp, noise.next(), 0.55) * (-t * 12.0).exp() * 0.55;
            glass * env + burst
        }
        SoundCue::ElevatorPlunge => {
            let freq = 140.0 * (1.0 - t * 0.55).max(0.32);
            v.phase += freq * dt_v * tau;
            let drone = v.phase.sin() * 0.5;
            let wind = lowpass_step(&mut v.lp, noise.next(), 0.14) * 0.45;
            let env = (t * 6.0).min(1.0) * (1.0 - (t / v.dur)).max(0.0);
            (drone + wind) * env
        }
        SoundCue::HitConfirm => {
            (t * (1450.0 * p) * tau).sin() * (-t * 52.0).exp() * 0.38
        }
        SoundCue::Footstep => {
            lowpass_step(&mut v.lp, noise.next(), 0.18) * (-t * 36.0).exp() * 0.24
        }
        SoundCue::PlayerHurt => {
            v.phase += 110.0 * dt_v * tau;
            let buzz = (v.phase.sin() * 1.4).clamp(-1.0, 1.0) * (-t * 11.0).exp() * 0.55;
            let noise_b = lowpass_step(&mut v.lp, noise.next(), 0.25) * (-t * 14.0).exp() * 0.35;
            buzz + noise_b
        }
        SoundCue::UpgradePick => {
            let freq = if t < 0.12 { 523.25 } else if t < 0.24 { 659.25 } else { 783.99 };
            v.phase += freq * dt_v * tau;
            v.phase.sin() * (-t * 5.0).exp() * 0.32
        }
    }
}

fn run_mixer_thread(
    sample_rate: u32,
    rx: mpsc::Receiver<CueCmd>,
    stop: Arc<AtomicBool>,
    time_scale_bits: Arc<AtomicU32>,
    intensity_bits: Arc<AtomicU32>,
) {
    let wfx = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM,
        nChannels: 2,
        nSamplesPerSec: sample_rate,
        nAvgBytesPerSec: sample_rate * 4,
        nBlockAlign: 4,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let mut hwo: isize = 0;
    let open_res = unsafe { waveOutOpen(&mut hwo, WAVE_MAPPER, &wfx, 0, 0, 0) };
    if open_res != 0 || hwo == 0 {
        return;
    }

    const FRAMES: usize = 1024;
    const BUFS: usize = 3;
    let mut pcm: Vec<Vec<i16>> = (0..BUFS).map(|_| vec![0i16; FRAMES * 2]).collect();
    let mut hdrs: Vec<WAVEHDR> = (0..BUFS)
        .map(|i| WAVEHDR {
            lpData: pcm[i].as_mut_ptr(),
            dwBufferLength: (FRAMES * 2 * 2) as u32,
            dwBytesRecorded: 0,
            dwUser: 0,
            dwFlags: 0,
            dwLoops: 0,
            lpNext: std::ptr::null_mut(),
            reserved: 0,
        })
        .collect();

    for h in &mut hdrs {
        unsafe {
            let ok = waveOutPrepareHeader(hwo, h, std::mem::size_of::<WAVEHDR>() as u32);
            if ok == 0 {
                let flags = std::ptr::read_volatile(&h.dwFlags);
                std::ptr::write_volatile(&mut h.dwFlags, flags | WHDR_DONE);
            }
        }
    }

    let mut voices: Vec<Voice> = Vec::with_capacity(48);
    let mut noise = NoiseGen::new(0x51AB_9001);
    let mut lp_l = 0.0f32;
    let mut lp_r = 0.0f32;
    let mut smooth_cutoff = 1.0f32;
    let mut smooth_warp = 1.0f32;
    let mut bgm_phase = 0.0f64;
    let dt = 1.0 / sample_rate as f32;

    while !stop.load(Ordering::Relaxed) {
        while let Ok(cmd) = rx.try_recv() {
            if voices.len() >= 48 {
                voices.remove(0); // Steal oldest voice
            }
            voices.push(Voice {
                cue: cmd.cue,
                t: 0.0,
                phase: 0.0,
                dur: cue_duration(cmd.cue),
                gain: cmd.gain,
                pitch: cmd.pitch,
                pan: cmd.pan,
                lp: 0.0,
            });
        }

        let ts = f32::from_bits(time_scale_bits.load(Ordering::Relaxed));
        let intensity = f32::from_bits(intensity_bits.load(Ordering::Relaxed));
        let target_cutoff = (0.16 + 0.84 * ((ts - 0.25) / 0.75).clamp(0.0, 1.0)).clamp(0.14, 1.0);
        let target_warp = 0.58 + 0.42 * ts;

        let mut submitted_any = false;
        for bi in 0..BUFS {
            let flags = unsafe { std::ptr::read_volatile(&hdrs[bi].dwFlags) };
            if (flags & WHDR_DONE) != 0 {
                let buf = &mut pcm[bi];
                for s in 0..FRAMES {
                    smooth_cutoff += (target_cutoff - smooth_cutoff) * 0.004;
                    smooth_warp += (target_warp - smooth_warp) * 0.004;
                    bgm_phase += (dt * smooth_warp) as f64;
                    let beat = (bgm_phase * 2.15).fract() as f32;
                    let kick_env = (-beat * 14.0).exp();
                    let drone = ((bgm_phase * 55.0 * std::f64::consts::TAU).sin() * 0.5
                        + (bgm_phase * 82.41 * std::f64::consts::TAU).sin() * 0.28) as f32;
                    let pulse = (beat * 65.0 * std::f32::consts::TAU).sin() * kick_env * (0.04 + 0.07 * intensity);
                    let mut sum_l = drone * 0.045 + pulse;
                    let mut sum_r = drone * 0.045 + pulse;

                    for v in &mut voices {
                        let dt_v = dt * if matches!(
                            v.cue,
                            SoundCue::ParryRing
                                | SoundCue::ParrySwing
                                | SoundCue::HitConfirm
                                | SoundCue::GroundSlamImpact
                                | SoundCue::SpawnAlert
                        ) {
                            1.0
                        } else {
                            smooth_warp
                        };
                        let sample = render_voice(v, dt_v, &mut noise) * v.gain;
                        let gl = ((1.0 - v.pan) * 0.5).clamp(0.0, 1.0).sqrt();
                        let gr = ((1.0 + v.pan) * 0.5).clamp(0.0, 1.0).sqrt();
                        sum_l += sample * gl;
                        sum_r += sample * gr;
                        v.t += dt_v;
                    }
                    voices.retain(|v| v.t < v.dur);

                    let fl = soft_clip(lowpass_step(&mut lp_l, sum_l, smooth_cutoff)) * 0.52;
                    let fr = soft_clip(lowpass_step(&mut lp_r, sum_r, smooth_cutoff)) * 0.52;
                    buf[s * 2] = (fl.clamp(-1.0, 1.0) * 32_000.0) as i16;
                    buf[s * 2 + 1] = (fr.clamp(-1.0, 1.0) * 32_000.0) as i16;
                }
                let wres = unsafe {
                    waveOutWrite(hwo, &mut hdrs[bi], std::mem::size_of::<WAVEHDR>() as u32)
                };
                if wres == 0 {
                    submitted_any = true;
                }
            }
        }
        if !submitted_any {
            thread::sleep(Duration::from_millis(4));
        }
    }

    unsafe {
        waveOutReset(hwo);
        for h in &mut hdrs {
            waveOutUnprepareHeader(hwo, h, std::mem::size_of::<WAVEHDR>() as u32);
        }
        waveOutClose(hwo);
    }
}
