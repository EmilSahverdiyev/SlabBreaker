use slab_assets::{GhostSample, UpgradeId};
use slab_math::{Quat, Vec3};

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum GameMode {
    SoloBreach,
    DailySeed,
    DuelAi,
    DuelOnline,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ScreenState {
    Title,
    Multiplayer,
    Settings,
    DebugInspector,
    Playing,
    Paused,
    Upgrades,
    Victory,
    GameOver,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum MpTab {
    Menu,
    Hosting,
    Joining,
}

#[derive(Copy, Clone, Debug)]
pub struct GraphicsSettings {
    pub sens_mult: f32,
    pub base_fov: f32,
    pub bloom: bool,
    pub optical_fx: bool,
    pub film_grain: bool,
    pub debug_hud: bool,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            sens_mult: 1.0,
            base_fov: 84.0,
            bloom: true,
            optical_fx: true,
            film_grain: true,
            debug_hud: false,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct DebugInspectorState {
    pub model_idx: usize, // 0=Player, 1=Stalker, 2=Drone, 3=Monolith, 4=Revolver Detail
    pub anim_idx: usize,
    pub orbit_yaw: f32,
    pub orbit_pitch: f32,
    pub zoom: f32,
    pub auto_spin: bool,
    pub speed_idx: usize, // 0=1.0x, 1=0.5x, 2=0.25x, 3=0.0x (Paused)
    pub exploded: bool,
    pub show_ranges: bool,
    pub sim_t: f32,
    pub action_t: f32, // One-shot trigger pulse (1.0 -> 0.0)
    pub dragging: bool,
    pub last_drag_xy: (i32, i32),
}

impl Default for DebugInspectorState {
    fn default() -> Self {
        Self {
            model_idx: 0,
            anim_idx: 0,
            orbit_yaw: 0.42,
            orbit_pitch: 0.16,
            zoom: 3.35,
            auto_spin: false,
            speed_idx: 0,
            exploded: false,
            show_ranges: true,
            sim_t: 0.0,
            action_t: 0.0,
            dragging: false,
            last_drag_xy: (0, 0),
        }
    }
}

impl DebugInspectorState {
    pub fn time_scale(&self) -> f32 {
        match self.speed_idx {
            0 => 1.0,
            1 => 0.5,
            2 => 0.25,
            _ => 0.0,
        }
    }
    pub fn model_name(&self) -> &'static str {
        match self.model_idx {
            0 => "PLAYER UNIT // BREACHER",
            1 => "ENEMY 01 // STALKER BRUTE",
            2 => "ENEMY 02 // SERAPH DRONE",
            3 => "ENEMY 03 // MONOLITH WARLORD",
            _ => "WEAPON // ARTICULATED REVOLVER + PARRY ARM",
        }
    }
    pub fn anim_list(&self) -> &'static [&'static str] {
        match self.model_idx {
            0 => &["IDLE STANCE", "SPRINT STRIDE", "FIRE RECOIL", "PARRY ARM SWEEP", "RELOAD BARREL SWAP", "HYDRAULIC KICK", "GROUND SLAM", "SLIDE"],
            1 | 3 => &["IDLE STANCE", "STOMP STRIDE", "QUAD-CANNON FIRE", "CLOSE MELEE KICK", "CHARGE TELEGRAPH", "HIT FLINCH"],
            2 => &["HOVER IDLE", "FLANK BANK", "RAPTOR DIVE", "CRIMSON CHARGE", "HIT SPIN"],
            _ => &["IDLE INSPECT", "FIRE + INDEX", "BARREL SWAP RELOAD", "PARRY GAUNTLET SWEEP", "MOLTEN OVERHEAT"],
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct RemoteRival {
    pub active: bool,
    pub pos: Vec3,
    pub target_pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub target_yaw: f32,
    pub pitch: f32,
    pub target_pitch: f32,
    pub hp: f32,
    pub flash: f32,
    pub chambers: u8,
    pub heat: f32,
    pub grounded: bool,
    pub sliding: bool,
    pub slamming: bool,
    pub parry_t: f32,
    pub reload_t: f32,
    pub fire_recoil: f32,
    pub anim_phase: f32,
    pub cyl_angle: f32,
}

impl Default for RemoteRival {
    fn default() -> Self {
        Self {
            active: false,
            pos: Vec3::new(0.0, 0.05, -15.2),
            target_pos: Vec3::new(0.0, 0.05, -15.2),
            vel: Vec3::ZERO,
            yaw: std::f32::consts::PI,
            target_yaw: std::f32::consts::PI,
            pitch: 0.0,
            target_pitch: 0.0,
            hp: 100.0,
            flash: 0.0,
            chambers: 6,
            heat: 0.0,
            grounded: true,
            sliding: false,
            slamming: false,
            parry_t: 0.0,
            reload_t: 0.0,
            fire_recoil: 0.0,
            anim_phase: 0.0,
            cyl_angle: 0.0,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct TimeDilation {
    pub current: f32,
    pub hold_timer: f32,
}

impl Default for TimeDilation {
    fn default() -> Self {
        Self { current: 1.0, hold_timer: 0.0 }
    }
}

impl TimeDilation {
    pub fn trigger(&mut self, duration_real_s: f32) {
        self.hold_timer = self.hold_timer.max(duration_real_s);
        self.current = self.current.min(0.32);
    }
    pub fn step(&mut self, real_dt: f32) -> (f32, f32) {
        if self.hold_timer > 0.0 {
            self.hold_timer = (self.hold_timer - real_dt).max(0.0);
            self.current = slab_math::damp(self.current, 0.32, 16.0, real_dt);
        } else {
            self.current = slab_math::damp(self.current, 1.0, 9.0, real_dt);
        }
        let bt = ((1.0 - self.current) / 0.68).clamp(0.0, 1.0);
        let player_scale = 1.0 - bt * 0.20;
        (self.current, player_scale)
    }
    pub fn factor(&self) -> f32 {
        ((1.0 - self.current) / 0.68).clamp(0.0, 1.0)
    }
}

#[derive(Copy, Clone, Debug)]
pub struct RevolverState {
    pub chambers: u8,
    pub heat: f32,
    pub heat_hold_timer: f32,
    pub fire_cd: f32,
    pub reload_timer: f32,
    pub reload_duration: f32,
    pub reload_stage_sfx: u8,
    pub reloading: bool,
    pub recoil_kick: f32,
    pub cyl_angle: f32,
    pub cyl_target: f32,
}

impl Default for RevolverState {
    fn default() -> Self {
        Self {
            chambers: 6,
            heat: 0.0,
            heat_hold_timer: 0.0,
            fire_cd: 0.0,
            reload_timer: 0.0,
            reload_duration: 0.76,
            reload_stage_sfx: 0,
            reloading: false,
            recoil_kick: 0.0,
            cyl_angle: 0.0,
            cyl_target: 0.0,
        }
    }
}

impl RevolverState {
    /// Progress through current reload animation in `0.0..=1.0` (`0.0` when not reloading).
    pub fn reload_progress(&self) -> f32 {
        if !self.reloading || self.reload_duration <= 1e-4 {
            0.0
        } else {
            (1.0 - (self.reload_timer / self.reload_duration)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Upgrades {
    pub recoil_mult: f32,
    pub boom_mult: f32,
    pub kick_mult: f32,
    pub slab_dmg_mult: f32,
    pub slowmo_bonus: f32,
    pub fire_rate_mult: f32,
    pub picked: Vec<UpgradeId>,
}

impl Default for Upgrades {
    fn default() -> Self {
        Self {
            recoil_mult: 1.0,
            boom_mult: 1.0,
            kick_mult: 1.0,
            slab_dmg_mult: 1.0,
            slowmo_bonus: 0.0,
            fire_rate_mult: 1.0,
            picked: Vec::new(),
        }
    }
}

impl Upgrades {
    pub fn apply(&mut self, id: UpgradeId) {
        match id {
            UpgradeId::HeavyRecoil => self.recoil_mult += 0.45,
            UpgradeId::ThermiteCylinder => self.boom_mult += 0.60,
            UpgradeId::HydraulicOverdrive => self.kick_mult += 0.50,
            UpgradeId::SeismicSlabs => self.slab_dmg_mult += 0.55,
            UpgradeId::CyanReflex => self.slowmo_bonus += 0.55,
            UpgradeId::DoubleTapRelay => self.fire_rate_mult += 0.25,
        }
        self.picked.push(id);
    }
}

#[derive(Clone, Debug)]
pub struct CoreRelay {
    pub pos: Vec3,
    pub hp: f32,
    pub max_hp: f32,
    pub alive: bool,
    pub flash: f32,
}

#[derive(Clone, Debug)]
pub struct Barrel {
    pub pos: Vec3,
    pub alive: bool,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum EnemyKind {
    Drone,
    Stalker,
    Monolith,
    Mimic,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum AiMode {
    Advance,
    Flank,
    TakeCover,
    PeekFire,
    Suppress,
    DiveStrafe,
    EvadeHazard,
}

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum ProjectileStyle {
    AmberPlasma,
    CrimsonLance,
    CyanMimic,
}

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: EnemyKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub aim_pitch: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub fire_cd: f32,
    pub burst_left: u8,
    pub burst_cd: f32,
    pub charge_t: f32,
    pub fire_recoil: f32,
    pub strafe_phase: f32,
    pub anim_phase: f32,
    pub bank_roll: f32,
    pub dive_sweep: f32,
    pub flash: f32,
    pub alive: bool,
    // Bespoke v2.0 animation & melee kick state
    pub kick_windup: f32,
    pub kick_active: f32,
    pub kick_cd: f32,
    pub kick_hit_done: bool,
    pub stun_timer: f32,
    pub flinch_t: f32,
    pub cannon_roll: f32,
    pub reload_t: f32,
    pub parry_t: f32,
    // Tactical AI brain state
    pub ai_mode: AiMode,
    pub mode_timer: f32,
    pub flank_sign: f32,
    pub dodge_cd: f32,
    pub dodge_vec: Vec3,
    pub dodge_timer: f32,
    pub cover_pos: Option<Vec3>,
    pub last_seen_player: Vec3,
    pub los_lost_time: f32,
    pub preferred_alt: f32,
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub pos: Vec3,
    pub vel: Vec3,
    pub from_player: bool,
    pub parried: bool,
    pub style: ProjectileStyle,
    pub life: f32,
    pub damage: f32,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub struct MoltenCylinder {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub fuse: f32,
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub rot: Quat,
    pub scale: Vec3,
    pub color: [f32; 4],
    pub life: f32,
    pub max_life: f32,
    pub gravity: f32,
}

#[derive(Clone, Debug)]
pub struct Tracer {
    pub start: Vec3,
    pub end: Vec3,
    pub color: [f32; 4],
    pub life: f32,
    pub max_life: f32,
    pub thickness: f32,
}

#[derive(Clone, Debug)]
pub struct BannerMsg {
    pub text: String,
    pub color: [f32; 4],
    pub timer: f32,
}

#[derive(Default)]
pub struct GhostTrack {
    pub recording: Vec<GhostSample>,
    pub best_playback: Vec<GhostSample>,
    pub best_time_ms: u32,
}
