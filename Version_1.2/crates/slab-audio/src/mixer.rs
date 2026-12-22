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
    CylinderThrow,
    CylinderReload,
    MoltenDetonate,
    HydraulicKick,
    ParryRing,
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
        SoundCue::CylinderThrow => 0.34,
        SoundCue::CylinderReload => 0.24,
        SoundCue::MoltenDetonate => 0.85,
        SoundCue::HydraulicKick => 0.28,
        SoundCue::ParryRing => 0.55,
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
    match v.cue {
        SoundCue::RevolverShot => {
            let f = (175.0 * (1.0 - t * 2.1).max(0.28)) * p;
            v.phase += f * dt_v * std::f32::consts::TAU;
            let sub = v.phase.sin() * (-t * 14.0).exp() * 0.95;
            let crack = lowpass_step(&mut v.lp, noise.next(), (0.72 - t * 1.4).max(0.08))
                * (-t * 22.0).exp() * 1.15;
            let tail = noise.next() * (-t * 5.8).exp() * 0.24;
            let metallic = (t * 1240.0 * p * std::f32::consts::TAU).sin() * (-t * 32.0).exp() * 0.18;
            sub + crack + tail + metallic
        }
        SoundCue::CylinderThrow => {
            let whoosh = lowpass_step(&mut v.lp, noise.next(), 0.28) * (1.0 - (t / v.dur)).sin() * 0.45;
            v.phase += (540.0 + t * 900.0) * dt_v * std::f32::consts::TAU;
            let whirr = v.phase.sin() * (-t * 8.0).exp() * 0.28;
            whoosh + whirr
        }
        SoundCue::CylinderReload => {
            let c1 = (t * 1600.0 * std::f32::consts::TAU).sin() * (-t * 48.0).exp() * 0.45;
            let dt2 = (t - 0.11).max(0.0);
            let c2 = if t > 0.11 {
                (dt2 * 2250.0 * std::f32::consts::TAU).sin() * (-dt2 * 52.0).exp() * 0.55
            } else {
                0.0
            };
            c1 + c2
        }
        SoundCue::MoltenDetonate => {
            let f = 98.0 * (1.0 - t * 0.72).max(0.30);
            v.phase += f * dt_v * std::f32::consts::TAU;
            let boom = v.phase.sin() * (-t * 4.5).exp() * 1.05;
            let roar = lowpass_step(&mut v.lp, noise.next(), (0.45 - t * 0.4).max(0.05))
                * (-t * 3.8).exp() * 0.95;
            boom + roar
        }
        SoundCue::HydraulicKick => {
            let f = 140.0 * (1.0 - t * 2.4).max(0.32);
            v.phase += f * dt_v * std::f32::consts::TAU;
            let thump = v.phase.sin() * (-t * 16.0).exp() * 0.85;
            let hiss = lowpass_step(&mut v.lp, noise.next(), 0.35) * (-t * 18.0).exp() * 0.48;
            thump + hiss
        }
        SoundCue::ParryRing => {
            let f0 = 660.0 * p;
            let f1 = 990.0 * p;
            let f2 = 1320.0 * p;
            let env = (-t * 5.2).exp();
            ((t * f0 * std::f32::consts::TAU).sin() * 0.42
                + (t * f1 * std::f32::consts::TAU).sin() * 0.32
                + (t * f2 * std::f32::consts::TAU).sin() * 0.22)
                * env
        }
        SoundCue::ConcreteCrack => {
            lowpass_step(&mut v.lp, noise.next(), 0.42) * (-t * 24.0).exp() * 0.75
        }
        SoundCue::SlabCollapse => {
            v.phase += 56.0 * dt_v * std::f32::consts::TAU;
            let sub = v.phase.sin() * (-t * 2.8).exp() * 0.65;
            let crumble = lowpass_step(&mut v.lp, noise.next(), 0.22) * (-t * 2.2).exp() * 0.82;
            let grits = noise.next() * (-t * 4.0).exp() * 0.20;
            sub + crumble + grits
        }
        SoundCue::RelayShatter => {
            let env = (-t * 4.2).exp();
            let glass = (t * 1760.0 * p * std::f32::consts::TAU).sin() * 0.28
                + (t * 2349.0 * p * std::f32::consts::TAU).sin() * 0.20
                + (t * 520.0 * std::f32::consts::TAU).sin() * 0.30;
            let burst = lowpass_step(&mut v.lp, noise.next(), 0.55) * (-t * 12.0).exp() * 0.55;
            glass * env + burst
        }
        SoundCue::ElevatorPlunge => {
            let freq = 140.0 * (1.0 - t * 0.55).max(0.32);
            v.phase += freq * dt_v * std::f32::consts::TAU;
            let drone = v.phase.sin() * 0.5;
            let wind = lowpass_step(&mut v.lp, noise.next(), 0.14) * 0.45;
            let env = (t * 6.0).min(1.0) * (1.0 - (t / v.dur)).max(0.0);
            (drone + wind) * env
        }
        SoundCue::HitConfirm => {
            (t * (1450.0 * p) * std::f32::consts::TAU).sin() * (-t * 52.0).exp() * 0.38
        }
        SoundCue::Footstep => {
            lowpass_step(&mut v.lp, noise.next(), 0.18) * (-t * 36.0).exp() * 0.24
        }
        SoundCue::PlayerHurt => {
            v.phase += 110.0 * dt_v * std::f32::consts::TAU;
            let buzz = (v.phase.sin() * 1.4).clamp(-1.0, 1.0) * (-t * 11.0).exp() * 0.55;
            let noise_b = lowpass_step(&mut v.lp, noise.next(), 0.25) * (-t * 14.0).exp() * 0.35;
            buzz + noise_b
        }
        SoundCue::UpgradePick => {
            let freq = if t < 0.12 { 523.25 } else if t < 0.24 { 659.25 } else { 783.99 };
            v.phase += freq * dt_v * std::f32::consts::TAU;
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
                        let dt_v = dt * if matches!(v.cue, SoundCue::ParryRing | SoundCue::HitConfirm) {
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
