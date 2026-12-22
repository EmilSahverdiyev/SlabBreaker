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
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        Self {
            sens_mult: 1.0,
            base_fov: 84.0,
            bloom: true,
            optical_fx: true,
            film_grain: true,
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
    pub hp: f32,
    pub flash: f32,
    pub chambers: u8,
    pub heat: f32,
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
            hp: 100.0,
            flash: 0.0,
            chambers: 6,
            heat: 0.0,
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
    pub fire_cd: f32,
    pub reload_timer: f32,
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
            fire_cd: 0.0,
            reload_timer: 0.0,
            reloading: false,
            recoil_kick: 0.0,
            cyl_angle: 0.0,
            cyl_target: 0.0,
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
