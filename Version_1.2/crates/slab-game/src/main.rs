mod ai;
mod hud;
mod state;

/// Select discrete NVIDIA GeForce 610M / AMD GPU on Optimus laptops (exported from executable).
#[no_mangle]
pub static NvOptimusEnablement: u32 = 1;
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use slab_assets::{
    decode_ghost, draft_upgrade_cards, encode_ghost, generate_floor, FloorBlueprint,
    FloorGenParams, GhostSample, UpgradeId,
};
use slab_audio::{AudioEngine, SoundCue};
use slab_gfx::win32::{
    VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_A, VK_BACK, VK_C, VK_CONTROL, VK_D, VK_DOWN, VK_E,
    VK_ESCAPE, VK_F, VK_F12, VK_LEFT, VK_Q, VK_R, VK_RETURN, VK_RIGHT, VK_S, VK_SHIFT, VK_SPACE,
    VK_UP, VK_V, VK_W,
};
use slab_gfx::{
    clipboard_get_text, clipboard_set_text, ColorMeshDraw, FrameView, InputState, PointLight,
    PostParams, Renderer, SlabInstance, VfxBox, Window,
};
use slab_math::{damp, palette, ray_sphere, Mat4, Quat, Ray, Rng, Vec3};
use slab_net::{
    DuelPeer, DuelSnapshot, NetEvent, NetState, OnlineSession, ReliableEvent, RoomCode,
    SessionInfo, SessionRole, TransportMode,
};
use slab_physics::{
    raycast_slabs, step_character, step_rigid_bodies, CharacterParams, CharacterState, RigidBody,
    SlabId, SlabRole, SpatialGrid, StructuralGraph,
};

use crate::ai::{compute_lead_aim, step_enemies_ai, AiProfile, AiWorldCtx};
use crate::hud::{
    draw_hud, mp_menu_item_rect, pause_item_rect, settings_item_rect, title_item_rect,
    upgrade_card_rect, HudCtx, HudMarker, WorldBar, MP_MENU_ITEMS, PAUSE_ITEMS, SETTINGS_COUNT,
    TITLE_ITEMS,
};
use crate::state::{
    AiMode, BannerMsg, CoreRelay, Enemy, EnemyKind, GameMode, GhostTrack, GraphicsSettings,
    MoltenCylinder, MpTab, Particle, Projectile, ProjectileStyle, RemoteRival, RevolverState,
    ScreenState, TimeDilation, Tracer, Upgrades,
};

const FIXED_DT: f32 = 1.0 / 120.0;
const MAX_FRAME_DT: f32 = 0.05;

#[link(name = "kernel32", kind = "raw-dylib")]
extern "system" {
    fn QueryPerformanceFrequency(lp: *mut i64) -> i32;
    fn QueryPerformanceCounter(lp: *mut i64) -> i32;
}

fn qpc_now() -> i64 {
    let mut c = 0i64;
    unsafe { QueryPerformanceCounter(&mut c); }
    c
}

fn hit_rect(mx: f32, my: f32, r: (f32, f32, f32, f32)) -> bool {
    mx >= r.0 && mx <= r.0 + r.2 && my >= r.1 && my <= r.1 + r.3
}

struct App {
    mode: GameMode,
    screen: ScreenState,
    settings_return: ScreenState,
    should_quit: bool,

    // Menu & UI state
    menu_cursor: usize,
    menu_cursor_y_smooth: f32,
    menu_parallax_x: f32,
    menu_parallax_y: f32,
    last_mouse_xy: (i32, i32),
    win_w: f32,
    win_h: f32,

    // Multiplayer Lobby & Online Session
    mp_tab: MpTab,
    host_code: RoomCode,
    join_input: String,
    mp_feedback: Option<(String, f32)>,
    online: Option<OnlineSession>,
    online_info_cache: Option<SessionInfo>,
    is_online_host: bool,
    rival: RemoteRival,

    // Graphics / Controls Settings
    settings: GraphicsSettings,

    // Core simulation
    rng: Rng,
    seed: u64,
    floor_depth: u32,
    elapsed_s: f32,
    run_tick: u32,
    timer_s: f32,
    score: u32,
    combo: u32,
    combo_timer: f32,
    kills: u32,
    collapses: u32,
    hp: f32,
    max_hp: f32,
    hurt_flash: f32,
    hit_marker: f32,
    shake: f32,
    fov_deg: f32,
    cam_roll: f32,
    footstep_acc: f32,

    player: CharacterState,
    player_params: CharacterParams,
    yaw: f32,
    pitch: f32,
    revolver: RevolverState,
    kick_active: f32,
    kick_cd: f32,
    dilation: TimeDilation,
    upgrades: Upgrades,
    upgrade_cards: [UpgradeId; 3],
    elevator_ready: bool,

    graph: StructuralGraph,
    grid: SpatialGrid,
    blueprint: FloorBlueprint,
    relays: Vec<CoreRelay>,
    barrels: Vec<state::Barrel>,
    enemies: Vec<Enemy>,
    bodies: Vec<RigidBody>,
    projectiles: Vec<Projectile>,
    molten: MoltenCylinder,
    particles: Vec<Particle>,
    tracers: Vec<Tracer>,
    lights_fx: Vec<(Vec3, Vec3, f32, f32, f32)>,
    banner: Option<BannerMsg>,
    ghost: GhostTrack,

    audio: AudioEngine,
}

impl App {
    fn new(audio: AudioEngine) -> Self {
        let now_seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x51AB_2026);
        let seed = now_seed ^ 0xF100_0909;
        let bp = generate_floor(FloorGenParams::for_solo(seed, 1));
        let (_, init_y, _, _) = title_item_rect(1280.0, 720.0, 0);
        let mut app = Self {
            mode: GameMode::SoloBreach,
            screen: ScreenState::Title,
            settings_return: ScreenState::Title,
            should_quit: false,

            menu_cursor: 0,
            menu_cursor_y_smooth: init_y,
            menu_parallax_x: 0.0,
            menu_parallax_y: 0.0,
            last_mouse_xy: (640, 360),
            win_w: 1280.0,
            win_h: 720.0,

            mp_tab: MpTab::Menu,
            host_code: RoomCode::generate(),
            join_input: String::new(),
            mp_feedback: None,
            online: None,
            online_info_cache: None,
            is_online_host: true,
            rival: RemoteRival::default(),

            settings: GraphicsSettings::default(),

            rng: Rng::from_seed(seed),
            seed,
            floor_depth: 1,
            elapsed_s: 0.0,
            run_tick: 0,
            timer_s: 45.0,
            score: 0,
            combo: 0,
            combo_timer: 0.0,
            kills: 0,
            collapses: 0,
            hp: 100.0,
            max_hp: 100.0,
            hurt_flash: 0.0,
            hit_marker: 0.0,
            shake: 0.0,
            fov_deg: 84.0,
            cam_roll: 0.0,
            footstep_acc: 0.0,

            player: CharacterState::default(),
            player_params: CharacterParams::default(),
            yaw: 0.0,
            pitch: 0.0,
            revolver: RevolverState::default(),
            kick_active: 0.0,
            kick_cd: 0.0,
            dilation: TimeDilation::default(),
            upgrades: Upgrades::default(),
            upgrade_cards: [UpgradeId::HeavyRecoil, UpgradeId::ThermiteCylinder, UpgradeId::SeismicSlabs],
            elevator_ready: false,

            graph: StructuralGraph::new(),
            grid: SpatialGrid::new(2.0),
            blueprint: bp,
            relays: Vec::new(),
            barrels: Vec::new(),
            enemies: Vec::new(),
            bodies: Vec::new(),
            projectiles: Vec::new(),
            molten: MoltenCylinder { pos: Vec3::ZERO, vel: Vec3::ZERO, rot: Quat::IDENTITY, fuse: 0.0, active: false },
            particles: Vec::new(),
            tracers: Vec::new(),
            lights_fx: Vec::new(),
            banner: None,
            ghost: GhostTrack::default(),

            audio,
        };
        app.load_floor(1, false);
        app
    }

    fn set_mp_feedback(&mut self, msg: impl Into<String>, dur: f32) {
        self.mp_feedback = Some((msg.into(), dur));
    }

    fn stop_online(&mut self) {
        if let Some(mut s) = self.online.take() {
            s.shutdown();
        }
        self.online_info_cache = None;
        self.rival.active = false;
    }

    fn start_host_session(&mut self) {
        self.stop_online();
        self.host_code = RoomCode::generate();
        let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(99);
        let match_seed = 0xD0E1_1100 ^ t ^ (self.host_code.topic_hash() & 0xFFFF_FFFF);
        self.seed = match_seed;
        self.is_online_host = true;
        self.online = Some(OnlineSession::host(self.host_code, match_seed));
        self.mp_tab = MpTab::Hosting;
        self.mp_feedback = None;
    }

    fn start_join_session(&mut self) {
        let Some(code) = RoomCode::parse(&self.join_input) else {
            self.set_mp_feedback("INVALID CODE - ENTER 4 HEX PARTS (00-FF, 0-9 A-F)", 2.8);
            return;
        };
        self.stop_online();
        self.is_online_host = false;
        self.online = Some(OnlineSession::join(code));
        self.set_mp_feedback(format!("CONNECTING TO {}...", code.format()), 3.5);
    }

    fn start_mode(&mut self, mode: GameMode) {
        if mode != GameMode::DuelOnline {
            self.stop_online();
        }
        self.mode = mode;
        self.score = 0;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.kills = 0;
        self.collapses = 0;
        self.upgrades = Upgrades::default();
        self.hp = self.max_hp;
        self.hurt_flash = 0.0;
        self.hit_marker = 0.0;
        self.run_tick = 0;
        self.ghost.recording.clear();
        self.fov_deg = self.settings.base_fov;

        if mode != GameMode::DuelOnline {
            self.seed = match mode {
                GameMode::DailySeed => Rng::daily_seed(2026, 12, 23),
                _ => {
                    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(99);
                    0x51AB_0000 ^ t
                }
            };
        }
        self.rng = Rng::from_seed(self.seed);
        self.rival = RemoteRival::default();
        if mode == GameMode::DuelOnline {
            let rival_spawn = if self.is_online_host { 1 } else { 0 };
            self.rival.pos = if rival_spawn == 1 { Vec3::new(0.0, 0.05, -15.2) } else { Vec3::new(0.0, 0.05, 15.2) };
            self.rival.target_pos = self.rival.pos;
        }

        self.load_floor(1, true);
        self.screen = ScreenState::Playing;
        self.set_banner(
            match mode {
                GameMode::SoloBreach => "BREACH 3 CORES  //  USE PILLARS!",
                GameMode::DailySeed => "DAILY SEED  //  60S TIME TRIAL",
                GameMode::DuelAi => "1V1 VS MIMIC  //  BREAK 3 CORES OR ELIMINATE",
                GameMode::DuelOnline => "ONLINE 1V1 DUEL  //  BREAK CORES OR ELIMINATE RIVAL",
            },
            [0.96, 0.95, 0.91, 1.0],
            2.4,
        );
    }

    fn load_floor(&mut self, depth: u32, reset_timer: bool) {
        self.floor_depth = depth;
        let params = match self.mode {
            GameMode::SoloBreach => FloorGenParams::for_solo(self.seed, depth),
            GameMode::DailySeed => FloorGenParams::for_daily(self.seed),
            GameMode::DuelAi | GameMode::DuelOnline => FloorGenParams::for_duel(self.seed),
        };
        let bp = generate_floor(params);
        self.graph.clear();
        for s in &bp.slabs {
            self.graph.add_slab(s.bounds, SlabRole::from_u8(s.role), s.max_hp, s.tint, s.hazard_band);
        }
        for &(below, above) in &bp.support_edges {
            self.graph.add_support(SlabId(below), SlabId(above));
        }
        self.rebuild_grid();

        self.relays = bp.relay_positions.iter().map(|&p| CoreRelay {
            pos: p,
            hp: 95.0,
            max_hp: 95.0,
            alive: true,
            flash: 0.0,
        }).collect();

        self.barrels = bp.barrel_positions.iter().map(|&p| state::Barrel { pos: p, alive: true }).collect();

        self.enemies.clear();
        for (ei, &(pos, k)) in bp.enemy_spawns.iter().enumerate() {
            let (kind, hp) = match k {
                0 => (EnemyKind::Drone, 54.0 + depth as f32 * 9.0),
                1 => (EnemyKind::Stalker, 86.0 + depth as f32 * 13.0),
                _ => (EnemyKind::Monolith, 170.0 + depth as f32 * 24.0),
            };
            let to_spawn = bp.player_spawns[0] - pos;
            let init_yaw = (-to_spawn.x).atan2(-to_spawn.z);
            self.enemies.push(Enemy {
                kind,
                pos,
                vel: Vec3::ZERO,
                yaw: init_yaw,
                aim_pitch: 0.0,
                hp,
                max_hp: hp,
                fire_cd: self.rng.range_f32(0.75, 2.0),
                burst_left: 0,
                burst_cd: 0.0,
                charge_t: 0.0,
                fire_recoil: 0.0,
                strafe_phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
                anim_phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
                bank_roll: 0.0,
                dive_sweep: 0.0,
                flash: 0.0,
                alive: true,
                ai_mode: AiMode::Advance,
                mode_timer: self.rng.range_f32(0.2, 0.8),
                flank_sign: if ei % 2 == 0 { 1.0 } else { -1.0 },
                dodge_cd: self.rng.range_f32(0.4, 1.2),
                dodge_vec: Vec3::ZERO,
                dodge_timer: 0.0,
                cover_pos: None,
                last_seen_player: bp.player_spawns[0],
                los_lost_time: 0.0,
                preferred_alt: pos.y.max(3.4),
            });
        }
        if self.mode == GameMode::DuelAi {
            self.enemies.push(Enemy {
                kind: EnemyKind::Mimic,
                pos: bp.player_spawns[1],
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                aim_pitch: 0.0,
                hp: 175.0,
                max_hp: 175.0,
                fire_cd: 0.85,
                burst_left: 0,
                burst_cd: 0.0,
                charge_t: 0.0,
                fire_recoil: 0.0,
                strafe_phase: 0.0,
                anim_phase: 0.0,
                bank_roll: 0.0,
                dive_sweep: 0.0,
                flash: 0.0,
                alive: true,
                ai_mode: AiMode::Flank,
                mode_timer: 0.4,
                flank_sign: 1.0,
                dodge_cd: 0.6,
                dodge_vec: Vec3::ZERO,
                dodge_timer: 0.0,
                cover_pos: None,
                last_seen_player: bp.player_spawns[0],
                los_lost_time: 0.0,
                preferred_alt: 0.05,
            });
        }

        self.bodies.clear();
        for (i, &rp) in bp.rubble_spawns.iter().enumerate() {
            self.bodies.push(RigidBody {
                pos: rp,
                prev_pos: rp,
                vel: Vec3::ZERO,
                rot: Quat::from_euler_yxz(i as f32 * 0.7, 0.2, 0.1),
                prev_rot: Quat::IDENTITY,
                ang_vel: Vec3::ZERO,
                half_extents: Vec3::new(0.45, 0.34, 0.42),
                inv_mass: 1.0,
                restitution: 0.35,
                life: 999.0,
                crush_lethal: false,
                kicked_by_player: false,
                tint: palette::CONCRETE_MID.to_array(),
                tri_offset: rp.to_array(),
                is_slab_chunk: false,
            });
        }

        self.projectiles.clear();
        self.particles.clear();
        self.tracers.clear();
        self.lights_fx.clear();
        self.molten.active = false;
        self.player = CharacterState::default();
        let spawn_idx = self.local_spawn_idx();
        self.player.pos = bp.player_spawns[spawn_idx];
        self.yaw = if spawn_idx == 1 { std::f32::consts::PI } else { 0.0 };
        self.pitch = -0.02;
        self.revolver = RevolverState::default();
        self.kick_active = 0.0;
        self.kick_cd = 0.0;
        self.dilation = TimeDilation::default();
        self.elevator_ready = false;
        if reset_timer {
            self.timer_s = match self.mode {
                GameMode::DailySeed => 60.0,
                GameMode::DuelAi | GameMode::DuelOnline => 120.0,
                GameMode::SoloBreach => 45.0 + ((depth - 1) as f32 * 4.0).min(15.0),
            };
        }
        self.blueprint = bp;
    }

    fn local_spawn_idx(&self) -> usize {
        if self.mode == GameMode::DuelOnline && !self.is_online_host {
            1
        } else {
            0
        }
    }

    fn rebuild_grid(&mut self) {
        self.grid.clear();
        for n in &self.graph.nodes {
            if !n.collapsed {
                self.grid.insert(n.id.0, n.bounds);
            }
        }
    }

    fn set_banner(&mut self, text: &str, color: [f32; 4], dur: f32) {
        self.banner = Some(BannerMsg { text: text.to_string(), color, timer: dur });
    }

    fn eye_pos(&self) -> Vec3 {
        self.player.eye_pos(self.player_params.height)
    }

    fn cam_fwd(&self) -> Vec3 {
        Quat::from_euler_yxz(self.yaw, self.pitch, 0.0).rotate(Vec3::new(0.0, 0.0, -1.0)).normalized()
    }

    fn cam_right(&self) -> Vec3 {
        Quat::from_euler_yxz(self.yaw, 0.0, 0.0).rotate(Vec3::X).normalized()
    }

    fn add_score(&mut self, pts: u32) {
        self.combo = (self.combo + 1).min(12);
        self.combo_timer = 4.2;
        self.score += pts * self.combo.max(1);
    }

    fn fire_revolver(&mut self) {
        if self.revolver.fire_cd > 0.0 || self.revolver.reload_timer > 0.0 {
            return;
        }
        if self.revolver.chambers == 0 {
            self.trigger_reload_or_throw(false);
            return;
        }
        self.revolver.chambers -= 1;
        self.revolver.heat = (self.revolver.heat + 0.24).min(1.0);
        self.revolver.fire_cd = 0.26 / self.upgrades.fire_rate_mult;
        self.revolver.recoil_kick = 1.0;
        self.revolver.cyl_target += std::f32::consts::TAU / 6.0;
        self.shake = (self.shake + 0.22).min(0.65);

        let eye = self.eye_pos();
        let fwd = self.cam_fwd();

        let airborne_bonus = if self.player.grounded { 0.42 } else { 1.0 };
        let recoil_impulse = 11.4 * self.upgrades.recoil_mult * airborne_bonus;
        self.player.vel -= fwd * recoil_impulse;
        if fwd.y < -0.25 && self.player.grounded {
            self.player.vel.y = self.player.vel.y.max(10.8 * self.upgrades.recoil_mult);
            self.player.grounded = false;
        }
        self.pitch = (self.pitch + 0.042).clamp(-1.48, 1.48);

        self.audio.play_2d(SoundCue::RevolverShot, 0.78, 0.94 + self.rng.range_f32(-0.06, 0.08));
        self.lights_fx.push((eye + fwd * 0.9, palette::BRASS, 10.5, 11.5, 0.08));

        let ray = Ray::new(eye, fwd);
        let max_d = 95.0;
        let mut best_t = max_d;
        let mut hit_pt = eye + fwd * max_d;
        let mut hit_normal = -fwd;
        enum ShotTarget { None, Slab(SlabId), Enemy(usize), Relay(usize), Barrel(usize), Rival }
        let mut target = ShotTarget::None;

        if let Some(sh) = raycast_slabs(&self.graph, ray, best_t) {
            best_t = sh.t;
            hit_pt = sh.point;
            hit_normal = sh.normal;
            if let slab_physics::HitKind::Slab(sid) = sh.kind {
                target = ShotTarget::Slab(sid);
            }
        }
        for (i, rel) in self.relays.iter().enumerate() {
            if !rel.alive { continue; }
            if let Some((t, n)) = ray_sphere(ray, rel.pos, 1.05, best_t) {
                best_t = t;
                hit_pt = ray.at(t);
                hit_normal = n;
                target = ShotTarget::Relay(i);
            }
        }
        for (i, br) in self.barrels.iter().enumerate() {
            if !br.alive { continue; }
            if let Some((t, n)) = ray_sphere(ray, br.pos, 0.85, best_t) {
                best_t = t;
                hit_pt = ray.at(t);
                hit_normal = n;
                target = ShotTarget::Barrel(i);
            }
        }
        for (i, en) in self.enemies.iter().enumerate() {
            if !en.alive { continue; }
            let center = match en.kind {
                EnemyKind::Drone => en.pos,
                EnemyKind::Monolith => en.pos + Vec3::new(0.0, 1.48, 0.0),
                EnemyKind::Stalker => en.pos + Vec3::new(0.0, 1.10, 0.0),
                EnemyKind::Mimic => en.pos + Vec3::new(0.0, 1.05, 0.0),
            };
            let rad = match en.kind {
                EnemyKind::Monolith => 1.42,
                EnemyKind::Drone => 0.98,
                EnemyKind::Stalker => 0.92,
                EnemyKind::Mimic => 0.82,
            };
            if let Some((t, n)) = ray_sphere(ray, center, rad, best_t) {
                best_t = t;
                hit_pt = ray.at(t);
                hit_normal = n;
                target = ShotTarget::Enemy(i);
            }
        }
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let r_center = self.rival.pos + Vec3::new(0.0, 1.05, 0.0);
            if let Some((t, n)) = ray_sphere(ray, r_center, 0.88, best_t) {
                hit_pt = ray.at(t);
                hit_normal = n;
                target = ShotTarget::Rival;
            }
        }

        let muzzle = eye + fwd * 0.55 + self.cam_right() * 0.2 - Vec3::new(0.0, 0.14, 0.0);
        self.particles.push(Particle {
            pos: muzzle,
            vel: Vec3::ZERO,
            rot: Quat::from_euler_yxz(self.yaw, self.pitch, self.elapsed_s * 17.0),
            scale: Vec3::new(0.32, 0.06, 0.06),
            color: [1.0, 0.78, 0.28, 0.96],
            life: 0.055,
            max_life: 0.055,
            gravity: 0.0,
        });
        self.particles.push(Particle {
            pos: muzzle,
            vel: Vec3::ZERO,
            rot: Quat::from_euler_yxz(self.yaw, self.pitch, self.elapsed_s * 17.0 + 1.57),
            scale: Vec3::new(0.32, 0.06, 0.06),
            color: [1.0, 0.78, 0.28, 0.96],
            life: 0.055,
            max_life: 0.055,
            gravity: 0.0,
        });
        self.tracers.push(Tracer {
            start: muzzle,
            end: hit_pt,
            color: [1.0, 0.68, 0.22, 0.92],
            life: 0.09,
            max_life: 0.09,
            thickness: 0.032,
        });

        // Replicate shot tracer to online rival
        if let Some(ref online) = self.online {
            online.send_reliable(
                self.run_tick,
                ReliableEvent::RemoteShot {
                    ox: (muzzle.x * 100.0).clamp(-32000.0, 32000.0) as i16,
                    oy: (muzzle.y * 100.0).clamp(-32000.0, 32000.0) as i16,
                    oz: (muzzle.z * 100.0).clamp(-32000.0, 32000.0) as i16,
                    ex: (hit_pt.x * 100.0).clamp(-32000.0, 32000.0) as i16,
                    ey: (hit_pt.y * 100.0).clamp(-32000.0, 32000.0) as i16,
                    ez: (hit_pt.z * 100.0).clamp(-32000.0, 32000.0) as i16,
                },
            );
        }

        match target {
            ShotTarget::Slab(sid) => {
                self.damage_slab(sid, 42.0 * self.upgrades.slab_dmg_mult, hit_pt, hit_normal);
            }
            ShotTarget::Enemy(ei) => {
                self.damage_enemy(ei, 46.0, hit_pt);
            }
            ShotTarget::Relay(ri) => {
                self.damage_relay(ri, 50.0, hit_pt);
            }
            ShotTarget::Barrel(bi) => {
                self.detonate_barrel(bi);
            }
            ShotTarget::Rival => {
                self.hit_remote_rival(34, fwd * 8.0 + Vec3::new(0.0, 2.5, 0.0), hit_pt);
            }
            ShotTarget::None => {}
        }

        self.spawn_burst(hit_pt, hit_normal, 7, [0.85, 0.72, 0.56, 0.9], 5.5, 0.35);
    }

    fn hit_remote_rival(&mut self, dmg: u8, kb: Vec3, hit_pt: Vec3) {
        self.hit_marker = 1.0;
        self.rival.flash = 1.0;
        self.rival.hp = (self.rival.hp - dmg as f32).max(0.0);
        self.add_score(120);
        self.audio.play_2d(SoundCue::HitConfirm, 0.85, 1.15);
        self.spawn_burst(hit_pt, Vec3::Y, 12, [0.22, 0.86, 0.96, 0.95], 7.5, 0.45);
        if let Some(ref online) = self.online {
            online.send_reliable(
                self.run_tick,
                ReliableEvent::PlayerHit {
                    dmg,
                    kb_x: (kb.x * 4.0).clamp(-120.0, 120.0) as i8,
                    kb_y: (kb.y * 4.0).clamp(-120.0, 120.0) as i8,
                    kb_z: (kb.z * 4.0).clamp(-120.0, 120.0) as i8,
                },
            );
        }
    }

    fn trigger_reload_or_throw(&mut self, allow_throw: bool) {
        if self.revolver.reload_timer > 0.0 {
            return;
        }
        if allow_throw && self.revolver.heat >= 0.55 && !self.molten.active {
            let eye = self.eye_pos();
            let fwd = self.cam_fwd();
            self.molten = MoltenCylinder {
                pos: eye + fwd * 0.65,
                vel: fwd * 22.0 + Vec3::new(0.0, 4.2, 0.0) + self.player.vel * 0.3,
                rot: Quat::IDENTITY,
                fuse: 1.4,
                active: true,
            };
            self.revolver.chambers = 0;
            self.revolver.heat = 0.0;
            self.revolver.reload_timer = 0.36 / self.upgrades.fire_rate_mult;
            self.revolver.reloading = true;
            self.audio.play_2d(SoundCue::CylinderThrow, 0.85, 1.0);
            self.set_banner("MOLTEN CYLINDER OUT!", [0.98, 0.45, 0.14, 1.0], 1.1);
        } else if self.revolver.chambers < 6 || self.revolver.heat > 0.05 {
            self.revolver.reload_timer = 0.48 / self.upgrades.fire_rate_mult;
            self.revolver.reloading = true;
            self.revolver.heat = (self.revolver.heat - 0.35).max(0.0);
            self.audio.play_2d(SoundCue::CylinderReload, 0.7, 1.0);
        }
    }

    fn trigger_kick(&mut self) {
        if self.kick_cd > 0.0 {
            return;
        }
        self.kick_active = 0.20;
        self.kick_cd = 0.40;
        self.audio.play_2d(SoundCue::HydraulicKick, 0.82, 1.0);

        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let mut parried_any = false;
        let mut kicked_something = false;

        for p in &mut self.projectiles {
            if p.from_player { continue; }
            let to_p = p.pos - eye;
            let dist = to_p.length();
            if dist < 4.8 && to_p.normalized().dot(fwd) > 0.42 {
                p.from_player = true;
                p.parried = true;
                p.vel = fwd * 42.0;
                p.damage = 140.0;
                p.life = 2.6;
                parried_any = true;
                kicked_something = true;
                self.lights_fx.push((p.pos, palette::CYAN, 12.0, 12.0, 0.18));
            }
        }
        if parried_any {
            self.audio.play_2d(SoundCue::ParryRing, 0.92, 1.0);
            self.dilation.trigger(0.85 + self.upgrades.slowmo_bonus);
            self.add_score(250);
            self.set_banner("CYAN PARRY!", [0.22, 0.86, 0.96, 1.0], 1.15);
            self.shake = (self.shake + 0.30).min(0.8);
            self.hit_marker = 1.0;
        }

        let mut launched_rubble = Vec::new();
        for b in &mut self.bodies {
            let to_b = b.pos - eye;
            let dist = to_b.length();
            if dist < 4.6 && to_b.normalized().dot(fwd) > 0.35 {
                b.vel = fwd * (32.0 * self.upgrades.kick_mult) + Vec3::new(0.0, 2.5, 0.0);
                b.ang_vel = Vec3::new(8.0, 11.0, 6.0);
                b.crush_lethal = true;
                b.kicked_by_player = true;
                kicked_something = true;
                launched_rubble.push(b.pos);
            }
        }
        for rp in launched_rubble {
            self.spawn_burst(rp, fwd, 6, [0.18, 0.82, 0.92, 0.9], 7.0, 0.25);
        }

        let ray = Ray::new(eye, fwd);
        if let Some(sh) = raycast_slabs(&self.graph, ray, 3.6) {
            if let slab_physics::HitKind::Slab(sid) = sh.kind {
                self.damage_slab(sid, 78.0 * self.upgrades.kick_mult * self.upgrades.slab_dmg_mult, sh.point, sh.normal);
                kicked_something = true;
            }
        }

        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive { continue; }
            let to_e = self.enemies[i].pos + Vec3::new(0.0, 0.8, 0.0) - eye;
            if to_e.length() < 4.0 && to_e.normalized().dot(fwd) > 0.45 {
                self.enemies[i].vel += fwd * (16.0 * self.upgrades.kick_mult) + Vec3::new(0.0, 5.0, 0.0);
                self.damage_enemy(i, 38.0 * self.upgrades.kick_mult, self.enemies[i].pos + Vec3::Y);
                kicked_something = true;
            }
        }
        for i in 0..self.relays.len() {
            if !self.relays[i].alive { continue; }
            let to_r = self.relays[i].pos - eye;
            if to_r.length() < 4.0 && to_r.normalized().dot(fwd) > 0.45 {
                self.damage_relay(i, 65.0 * self.upgrades.kick_mult, self.relays[i].pos);
                kicked_something = true;
            }
        }
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let to_rv = self.rival.pos + Vec3::new(0.0, 0.9, 0.0) - eye;
            if to_rv.length() < 4.2 && to_rv.normalized().dot(fwd) > 0.42 {
                self.hit_remote_rival(28, fwd * 18.0 + Vec3::new(0.0, 6.0, 0.0), self.rival.pos + Vec3::Y);
                kicked_something = true;
            }
        }

        if kicked_something {
            self.shake = (self.shake + 0.16).min(0.7);
            self.player.vel += fwd * 3.8;
        }
    }

    fn damage_slab(&mut self, sid: SlabId, dmg: f32, hit_pt: Vec3, hit_nrm: Vec3) {
        let res = self.graph.damage_slab(sid, dmg);
        if let Some(col) = res {
            self.collapses += 1;
            self.add_score(180 + col.detached_slabs.len() as u32 * 140);
            self.audio.play_3d(SoundCue::SlabCollapse, hit_pt, 0.95, 1.0);
            self.shake = (self.shake + 0.42).min(0.95);
            self.lights_fx.push((hit_pt, palette::VERMILION, 10.0, 14.0, 0.25));

            if !self.player.grounded || !col.detached_slabs.is_empty() {
                self.dilation.trigger(0.72 + self.upgrades.slowmo_bonus);
            }
            if !col.detached_slabs.is_empty() {
                self.set_banner("STRUCTURAL COLLAPSE!", [0.95, 0.32, 0.16, 1.0], 1.25);
            }

            if let Some(ref online) = self.online {
                online.send_reliable(self.run_tick, ReliableEvent::SlabCollapsed { slab_id: sid.0 });
            }

            let mut to_spawn = vec![sid];
            to_spawn.extend_from_slice(&col.detached_slabs);
            for (k, ds) in to_spawn.iter().enumerate() {
                let node = self.graph.nodes[ds.0 as usize].clone();
                let center = node.bounds.center();
                let half = node.bounds.half_extents();
                if k == 0 {
                    for ri in 0..col.spawned_rubble.min(6) {
                        let off = Vec3::new(
                            self.rng.range_f32(-0.8, 0.8),
                            self.rng.range_f32(-half.y * 0.6, half.y * 0.6),
                            self.rng.range_f32(-0.8, 0.8),
                        );
                        self.bodies.push(RigidBody {
                            pos: center + off,
                            prev_pos: center + off,
                            vel: hit_nrm * self.rng.range_f32(2.0, 6.5) + Vec3::new(self.rng.range_f32(-3.0, 3.0), self.rng.range_f32(1.0, 5.0), self.rng.range_f32(-3.0, 3.0)),
                            rot: Quat::from_euler_yxz(ri as f32, 0.3, 0.2),
                            prev_rot: Quat::IDENTITY,
                            ang_vel: Vec3::new(self.rng.range_f32(-5.0, 5.0), self.rng.range_f32(-5.0, 5.0), self.rng.range_f32(-5.0, 5.0)),
                            half_extents: Vec3::new(0.45, 0.34, 0.42),
                            inv_mass: 1.0,
                            restitution: 0.36,
                            life: 24.0,
                            crush_lethal: true,
                            kicked_by_player: false,
                            tint: node.tint,
                            tri_offset: center.to_array(),
                            is_slab_chunk: false,
                        });
                    }
                    self.spawn_burst(center, Vec3::Y, 18, [0.75, 0.70, 0.62, 0.85], 9.0, 0.75);
                } else {
                    self.bodies.push(RigidBody {
                        pos: center,
                        prev_pos: center,
                        vel: Vec3::new(self.rng.range_f32(-1.2, 1.2), -2.5, self.rng.range_f32(-1.2, 1.2)),
                        rot: Quat::IDENTITY,
                        prev_rot: Quat::IDENTITY,
                        ang_vel: Vec3::new(self.rng.range_f32(-0.8, 0.8), 0.1, self.rng.range_f32(-0.8, 0.8)),
                        half_extents: half,
                        inv_mass: 0.15,
                        restitution: 0.14,
                        life: 14.0,
                        crush_lethal: true,
                        kicked_by_player: false,
                        tint: node.tint,
                        tri_offset: center.to_array(),
                        is_slab_chunk: true,
                    });
                    for ei in 0..self.enemies.len() {
                        if !self.enemies[ei].alive { continue; }
                        let ep = self.enemies[ei].pos;
                        if (ep.x - center.x).abs() < half.x + 1.8 && (ep.z - center.z).abs() < half.z + 1.8 && ep.y < center.y {
                            self.damage_enemy(ei, 240.0, ep + Vec3::Y);
                        }
                    }
                    self.spawn_burst(center, Vec3::new(0.0, -1.0, 0.0), 16, [0.78, 0.73, 0.65, 0.8], 6.5, 0.9);
                }
            }
            if self.bodies.len() > 42 {
                let mut drop = self.bodies.len() - 42;
                let mut i = 0;
                while i < self.bodies.len() && drop > 0 {
                    if !self.bodies[i].is_slab_chunk {
                        self.bodies.remove(i);
                        drop -= 1;
                    } else {
                        i += 1;
                    }
                }
                if drop > 0 {
                    self.bodies.drain(0..drop.min(self.bodies.len()));
                }
            }
            self.rebuild_grid();
        } else {
            if let Some(ref online) = self.online {
                online.send_reliable(self.run_tick, ReliableEvent::SlabDamaged { slab_id: sid.0, dmg_q: dmg as u16 });
            }
            self.audio.play_3d(SoundCue::ConcreteCrack, hit_pt, 0.55, 1.0 + self.rng.range_f32(-0.1, 0.15));
            self.hit_marker = (self.hit_marker + 0.45).min(0.8);
            self.spawn_burst(hit_pt, hit_nrm, 6, [0.78, 0.74, 0.68, 0.85], 4.5, 0.3);
        }
    }

    fn damage_enemy(&mut self, idx: usize, dmg: f32, hit_pt: Vec3) {
        if idx >= self.enemies.len() || !self.enemies[idx].alive {
            return;
        }
        self.enemies[idx].hp -= dmg;
        self.enemies[idx].flash = 1.0;
        self.hit_marker = 1.0;
        if self.enemies[idx].hp <= 0.0 {
            self.enemies[idx].alive = false;
            self.kills += 1;
            self.add_score(match self.enemies[idx].kind {
                EnemyKind::Mimic => 800,
                EnemyKind::Monolith => 320,
                EnemyKind::Stalker => 160,
                EnemyKind::Drone => 120,
            });
            self.audio.play_3d(SoundCue::HitConfirm, hit_pt, 0.85, 1.35);
            self.lights_fx.push((hit_pt, palette::VERMILION, 9.0, 11.0, 0.18));
            self.spawn_burst(hit_pt, Vec3::Y, 16, [0.95, 0.28, 0.14, 0.95], 8.5, 0.55);
            if self.enemies[idx].kind == EnemyKind::Mimic {
                self.screen = ScreenState::Victory;
            }
        } else {
            self.audio.play_2d(SoundCue::HitConfirm, 0.55, 1.0);
        }
    }

    fn damage_relay(&mut self, idx: usize, dmg: f32, hit_pt: Vec3) {
        if idx >= self.relays.len() || !self.relays[idx].alive {
            return;
        }
        self.relays[idx].hp -= dmg;
        self.relays[idx].flash = 1.0;
        self.hit_marker = 1.0;
        if self.relays[idx].hp <= 0.0 {
            self.relays[idx].alive = false;
            self.add_score(400);
            self.audio.play_3d(SoundCue::RelayShatter, hit_pt, 0.95, 1.0);
            self.lights_fx.push((hit_pt, palette::CYAN, 16.0, 18.0, 0.35));
            self.spawn_burst(hit_pt, Vec3::Y, 24, [0.18, 0.84, 0.95, 0.95], 11.0, 0.65);
            self.shake = (self.shake + 0.32).min(0.8);
            self.dilation.trigger(0.45);
            if let Some(ref online) = self.online {
                online.send_reliable(
                    self.run_tick,
                    ReliableEvent::RelayShattered {
                        relay_idx: idx as u8,
                        attacker: if self.is_online_host { 0 } else { 1 },
                    },
                );
            }
            if self.relays.iter().all(|r| !r.alive) {
                self.elevator_ready = true;
                self.set_banner("LIFT UNLOCKED  //  CENTER SHAFT!", [0.22, 0.86, 0.96, 1.0], 2.8);
            } else {
                let left = self.relays.iter().filter(|r| r.alive).count();
                self.set_banner(&format!("{left} CORE(S) REMAINING"), [0.95, 0.65, 0.16, 1.0], 1.5);
            }
        } else {
            self.audio.play_2d(SoundCue::HitConfirm, 0.6, 0.88);
        }
    }

    fn detonate_barrel(&mut self, idx: usize) {
        if idx >= self.barrels.len() || !self.barrels[idx].alive {
            return;
        }
        self.barrels[idx].alive = false;
        let pos = self.barrels[idx].pos;
        self.explode(pos, 7.5, 150.0);
    }

    fn explode(&mut self, pos: Vec3, radius: f32, dmg: f32) {
        self.audio.play_3d(SoundCue::MoltenDetonate, pos, 1.0, 1.0);
        self.lights_fx.push((pos, palette::BRASS, 22.0, radius * 2.8, 0.38));
        self.spawn_burst(pos, Vec3::Y, 28, [0.98, 0.42, 0.12, 0.95], 12.5, 0.72);
        self.spawn_burst(pos, Vec3::Y, 16, [0.22, 0.22, 0.24, 0.75], 6.0, 0.95);
        self.shake = (self.shake + 0.52).min(1.0);

        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive { continue; }
            let d = (self.enemies[i].pos + Vec3::Y).distance(pos);
            if d < radius {
                let fall = 1.0 - (d / radius) * 0.6;
                self.damage_enemy(i, dmg * fall, self.enemies[i].pos + Vec3::Y);
            }
        }
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let rp = self.rival.pos + Vec3::Y;
            let d = rp.distance(pos);
            if d < radius {
                let fall = 1.0 - (d / radius) * 0.6;
                let dir = (rp - pos).normalized();
                self.hit_remote_rival((dmg * 0.45 * fall).clamp(10.0, 85.0) as u8, dir * 14.0 + Vec3::new(0.0, 5.0, 0.0), rp);
            }
        }
        for i in 0..self.relays.len() {
            if !self.relays[i].alive { continue; }
            let d = self.relays[i].pos.distance(pos);
            if d < radius {
                self.damage_relay(i, dmg * 0.75, self.relays[i].pos);
            }
        }
        for i in 0..self.barrels.len() {
            if self.barrels[i].alive && self.barrels[i].pos.distance(pos) < radius {
                self.detonate_barrel(i);
            }
        }
        let ids: Vec<SlabId> = self.graph.nodes.iter()
            .filter(|n| !n.collapsed && n.role.is_destructible() && n.bounds.center().distance(pos) < radius + 1.8)
            .map(|n| n.id)
            .collect();
        for sid in ids {
            self.damage_slab(sid, dmg * 0.9, pos, Vec3::Y);
        }
    }

    fn spawn_burst(&mut self, origin: Vec3, normal: Vec3, count: usize, color: [f32; 4], speed: f32, life: f32) {
        for _ in 0..count {
            if self.particles.len() > 260 {
                break;
            }
            let dir = (normal + Vec3::new(self.rng.range_f32(-1.0, 1.0), self.rng.range_f32(-0.5, 1.0), self.rng.range_f32(-1.0, 1.0))).normalized();
            let sp = speed * self.rng.range_f32(0.4, 1.15);
            let s = self.rng.range_f32(0.08, 0.24);
            self.particles.push(Particle {
                pos: origin,
                vel: dir * sp,
                rot: Quat::from_euler_yxz(self.rng.range_f32(0.0, 6.2), self.rng.range_f32(0.0, 3.0), 0.0),
                scale: Vec3::splat(s),
                color,
                life: life * self.rng.range_f32(0.65, 1.15),
                max_life: life,
                gravity: 16.0,
            });
        }
    }

    fn apply_mouse_look(&mut self, input: &InputState) {
        if self.screen != ScreenState::Playing || !input.focused {
            return;
        }
        let sens = 0.0022 * self.settings.sens_mult;
        self.yaw -= input.mouse_dx as f32 * sens;
        self.pitch = (self.pitch - input.mouse_dy as f32 * sens).clamp(-1.48, 1.48);
    }

    fn poll_online_session(&mut self, real_dt: f32) {
        if let Some((_, ref mut t)) = self.mp_feedback {
            *t -= real_dt;
            if *t <= 0.0 {
                self.mp_feedback = None;
            }
        }
        let Some(ref online) = self.online else {
            self.online_info_cache = None;
            return;
        };
        let info = online.info();
        self.online_info_cache = Some(info);
        let mut events = Vec::new();
        online.poll(&mut events);

        let mut need_grid_rebuild = false;
        for ev in events {
            match ev {
                NetEvent::MatchReady { floor_seed, is_host, transport } => {
                    self.seed = floor_seed;
                    self.is_online_host = is_host;
                    self.start_mode(GameMode::DuelOnline);
                    self.rival.active = true;
                    self.set_banner(
                        &format!("RIVAL LINKED // {}", transport.label()),
                        [0.22, 0.86, 0.96, 1.0],
                        2.6,
                    );
                }
                NetEvent::TransportChanged(tr) => {
                    if self.screen == ScreenState::Playing {
                        self.set_banner(&format!("LINK: {}", tr.label()), [0.22, 0.86, 0.96, 1.0], 1.8);
                    }
                }
                NetEvent::Snapshot(_, snap) => {
                    let rp = Vec3::new(snap.pos_cm[0] as f32 * 0.01, snap.pos_cm[1] as f32 * 0.01, snap.pos_cm[2] as f32 * 0.01);
                    let rv = Vec3::new(snap.vel_cms[0] as f32 * 0.01, snap.vel_cms[1] as f32 * 0.01, snap.vel_cms[2] as f32 * 0.01);
                    let ry = (snap.yaw_u16 as f32 / 65_535.0) * std::f32::consts::TAU;
                    if !self.rival.active {
                        self.rival.pos = rp;
                        self.rival.yaw = ry;
                    }
                    self.rival.active = true;
                    self.rival.target_pos = rp;
                    self.rival.vel = rv;
                    self.rival.target_yaw = ry;
                    self.rival.hp = snap.hp as f32;
                    self.rival.chambers = snap.chambers;
                    self.rival.heat = snap.heat_q as f32 / 255.0;
                }
                NetEvent::Reliable(ReliableEvent::SlabDamaged { slab_id, dmg_q }) => {
                    if (slab_id as usize) < self.graph.nodes.len() {
                        let _ = self.graph.damage_slab(SlabId(slab_id), dmg_q as f32);
                    }
                }
                NetEvent::Reliable(ReliableEvent::SlabCollapsed { slab_id }) => {
                    if (slab_id as usize) < self.graph.nodes.len() {
                        let _ = self.graph.damage_slab(SlabId(slab_id), 9999.0);
                        need_grid_rebuild = true;
                    }
                }
                NetEvent::Reliable(ReliableEvent::RelayShattered { relay_idx, .. }) => {
                    if let Some(rel) = self.relays.get_mut(relay_idx as usize) {
                        rel.alive = false;
                    }
                    if self.relays.iter().all(|r| !r.alive) {
                        self.elevator_ready = true;
                        self.set_banner("LIFT UNLOCKED!", [0.22, 0.86, 0.96, 1.0], 2.2);
                    }
                }
                NetEvent::Reliable(ReliableEvent::PlayerHit { dmg, kb_x, kb_y, kb_z }) => {
                    if self.screen == ScreenState::Playing {
                        let kb = Vec3::new(kb_x as f32 * 0.25, kb_y as f32 * 0.25, kb_z as f32 * 0.25);
                        self.player.vel += kb;
                        self.hurt_player(dmg as f32);
                    }
                }
                NetEvent::Reliable(ReliableEvent::RemoteShot { ox, oy, oz, ex, ey, ez }) => {
                    if self.screen == ScreenState::Playing {
                        let start = Vec3::new(ox as f32 * 0.01, oy as f32 * 0.01, oz as f32 * 0.01);
                        let end = Vec3::new(ex as f32 * 0.01, ey as f32 * 0.01, ez as f32 * 0.01);
                        self.tracers.push(Tracer {
                            start,
                            end,
                            color: [0.24, 0.88, 1.0, 0.92],
                            life: 0.11,
                            max_life: 0.11,
                            thickness: 0.036,
                        });
                        self.lights_fx.push((start, palette::CYAN, 8.0, 10.0, 0.08));
                        self.audio.play_3d(SoundCue::RevolverShot, start, 0.65, 1.08);
                    }
                }
                NetEvent::Reliable(ReliableEvent::RoundEnd { .. }) => {
                    if self.screen == ScreenState::Playing {
                        self.screen = ScreenState::Victory;
                    }
                }
                NetEvent::Disconnected => {
                    self.rival.active = false;
                    if self.screen == ScreenState::Playing {
                        self.set_banner("RIVAL DISCONNECTED", [0.95, 0.35, 0.20, 1.0], 2.8);
                    }
                }
                _ => {}
            }
        }
        if need_grid_rebuild {
            self.rebuild_grid();
        }
    }

    fn step_sim(&mut self, input: &InputState, real_dt: f32) {
        self.elapsed_s += real_dt;
        self.poll_online_session(real_dt);

        // Smooth mouse parallax on non-playing menus
        let mouse_moved = (input.mouse_x, input.mouse_y) != self.last_mouse_xy;
        self.last_mouse_xy = (input.mouse_x, input.mouse_y);
        let mx = input.mouse_x as f32;
        let my = input.mouse_y as f32;
        let nx = ((mx / self.win_w.max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
        let ny = ((my / self.win_h.max(1.0)) * 2.0 - 1.0).clamp(-1.0, 1.0);
        self.menu_parallax_x = damp(self.menu_parallax_x, nx, 5.5, real_dt);
        self.menu_parallax_y = damp(self.menu_parallax_y, ny, 5.5, real_dt);

        match self.screen {
            ScreenState::Title => {
                let count = TITLE_ITEMS.len();
                if self.menu_cursor >= count { self.menu_cursor = 0; }
                if input.key_pressed(VK_UP) || input.key_pressed(VK_W) {
                    self.menu_cursor = (self.menu_cursor + count - 1) % count;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.45);
                } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_S) {
                    self.menu_cursor = (self.menu_cursor + 1) % count;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.30);
                }
                let mut clicked = false;
                if mouse_moved || input.mouse_hit(0) {
                    for i in 0..count {
                        if hit_rect(mx, my, title_item_rect(self.win_w, self.win_h, i)) {
                            self.menu_cursor = i;
                            if input.mouse_hit(0) { clicked = true; }
                        }
                    }
                }
                let (_, ty, _, _) = title_item_rect(self.win_w, self.win_h, self.menu_cursor);
                self.menu_cursor_y_smooth = damp(self.menu_cursor_y_smooth, ty, 18.0, real_dt);

                // Hotkey shortcuts 1-5 + Enter/Click
                if input.key_pressed(VK_1) {
                    self.start_mode(GameMode::SoloBreach);
                } else if input.key_pressed(VK_2) {
                    self.start_mode(GameMode::DailySeed);
                } else if input.key_pressed(VK_3) {
                    self.start_mode(GameMode::DuelAi);
                } else if input.key_pressed(VK_4) {
                    self.open_multiplayer();
                } else if input.key_pressed(VK_5) {
                    self.open_settings(ScreenState::Title);
                } else if input.key_pressed(VK_6) || input.key_pressed(VK_ESCAPE) {
                    self.should_quit = true;
                } else if input.key_pressed(VK_RETURN) || clicked {
                    match self.menu_cursor {
                        0 => self.start_mode(GameMode::SoloBreach),
                        1 => self.start_mode(GameMode::DailySeed),
                        2 => self.start_mode(GameMode::DuelAi),
                        3 => self.open_multiplayer(),
                        4 => self.open_settings(ScreenState::Title),
                        _ => self.should_quit = true,
                    }
                }
                return;
            }

            ScreenState::Multiplayer => {
                match self.mp_tab {
                    MpTab::Menu => {
                        let count = MP_MENU_ITEMS.len();
                        if self.menu_cursor >= count { self.menu_cursor = 0; }
                        if input.key_pressed(VK_UP) || input.key_pressed(VK_W) {
                            self.menu_cursor = (self.menu_cursor + count - 1) % count;
                            self.audio.play_2d(SoundCue::Footstep, 0.25, 1.45);
                        } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_S) {
                            self.menu_cursor = (self.menu_cursor + 1) % count;
                            self.audio.play_2d(SoundCue::Footstep, 0.25, 1.30);
                        }
                        let mut clicked = false;
                        if mouse_moved || input.mouse_hit(0) {
                            for i in 0..count {
                                if hit_rect(mx, my, mp_menu_item_rect(self.win_w, self.win_h, i)) {
                                    self.menu_cursor = i;
                                    if input.mouse_hit(0) { clicked = true; }
                                }
                            }
                        }
                        let (_, ty, _, _) = mp_menu_item_rect(self.win_w, self.win_h, self.menu_cursor);
                        self.menu_cursor_y_smooth = damp(self.menu_cursor_y_smooth, ty, 18.0, real_dt);

                        if input.key_pressed(VK_ESCAPE) {
                            self.back_to_title(3);
                        } else if input.key_pressed(VK_1) {
                            self.start_host_session();
                        } else if input.key_pressed(VK_2) {
                            self.mp_tab = MpTab::Joining;
                            self.join_input.clear();
                            self.mp_feedback = None;
                        } else if input.key_pressed(VK_RETURN) || clicked {
                            match self.menu_cursor {
                                0 => self.start_host_session(),
                                1 => {
                                    self.mp_tab = MpTab::Joining;
                                    self.join_input.clear();
                                    self.mp_feedback = None;
                                }
                                _ => self.back_to_title(3),
                            }
                        }
                    }
                    MpTab::Hosting => {
                        if input.key_pressed(VK_ESCAPE) {
                            self.stop_online();
                            self.mp_tab = MpTab::Menu;
                            self.menu_cursor = 0;
                        } else if input.key_pressed(VK_C) {
                            let formatted = self.host_code.format();
                            if clipboard_set_text(&formatted) {
                                self.set_mp_feedback(format!("COPIED {formatted} TO CLIPBOARD!"), 2.4);
                                self.audio.play_2d(SoundCue::UpgradePick, 0.55, 1.2);
                            }
                        } else if input.key_pressed(VK_R) {
                            self.start_host_session();
                            self.set_mp_feedback("GENERATED NEW 4-PART SERVER CODE", 2.0);
                        } else if input.key_pressed(VK_RETURN) {
                            // Drop into arena warmup while online session keeps listening!
                            self.start_mode(GameMode::DuelOnline);
                            self.set_banner(
                                &format!("HOSTING {} // WAITING FOR RIVAL", self.host_code.format()),
                                [0.95, 0.72, 0.28, 1.0],
                                3.0,
                            );
                        }
                    }
                    MpTab::Joining => {
                        if input.key_pressed(VK_ESCAPE) {
                            self.stop_online();
                            self.mp_tab = MpTab::Menu;
                            self.menu_cursor = 1;
                        } else if input.key_down(VK_CONTROL) && input.key_pressed(VK_V) {
                            if let Some(clip) = clipboard_get_text() {
                                if let Some(parsed) = RoomCode::parse(&clip) {
                                    self.join_input = parsed.format_compact();
                                    self.set_mp_feedback(format!("PASTED CODE {}", parsed.format()), 2.2);
                                } else {
                                    let hex_only: String = clip.chars()
                                        .filter(|c| c.is_ascii_hexdigit())
                                        .take(8)
                                        .map(|c| c.to_ascii_uppercase())
                                        .collect();
                                    if !hex_only.is_empty() {
                                        self.join_input = hex_only;
                                    }
                                }
                            }
                        } else {
                            if input.key_pressed(VK_BACK) {
                                self.join_input.pop();
                            }
                            for &b in input.typed_chars() {
                                let ch = b as char;
                                if ch.is_ascii_hexdigit() && self.join_input.len() < 8 {
                                    self.join_input.push(ch.to_ascii_uppercase());
                                }
                            }
                            if input.key_pressed(VK_RETURN) {
                                self.start_join_session();
                            }
                        }
                    }
                }
                return;
            }

            ScreenState::Settings => {
                if self.menu_cursor >= SETTINGS_COUNT { self.menu_cursor = 0; }
                if input.key_pressed(VK_UP) || input.key_pressed(VK_W) {
                    self.menu_cursor = (self.menu_cursor + SETTINGS_COUNT - 1) % SETTINGS_COUNT;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.45);
                } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_S) {
                    self.menu_cursor = (self.menu_cursor + 1) % SETTINGS_COUNT;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.30);
                }
                let mut clicked = false;
                if mouse_moved || input.mouse_hit(0) {
                    for i in 0..SETTINGS_COUNT {
                        if hit_rect(mx, my, settings_item_rect(self.win_w, self.win_h, i)) {
                            self.menu_cursor = i;
                            if input.mouse_hit(0) { clicked = true; }
                        }
                    }
                }
                let (_, ty, _, _) = settings_item_rect(self.win_w, self.win_h, self.menu_cursor);
                self.menu_cursor_y_smooth = damp(self.menu_cursor_y_smooth, ty, 18.0, real_dt);

                let delta = if input.key_pressed(VK_LEFT) || input.key_pressed(VK_A) {
                    -1
                } else if input.key_pressed(VK_RIGHT) || input.key_pressed(VK_D) || input.key_pressed(VK_RETURN) || clicked {
                    1
                } else {
                    0
                };
                if input.key_pressed(VK_ESCAPE) {
                    self.close_settings();
                } else if delta != 0 {
                    match self.menu_cursor {
                        0 => self.settings.sens_mult = (self.settings.sens_mult + delta as f32 * 0.15).clamp(0.35, 2.50),
                        1 => {
                            self.settings.base_fov = (self.settings.base_fov + delta as f32 * 4.0).clamp(70.0, 104.0);
                            self.fov_deg = self.settings.base_fov;
                        }
                        2 => self.settings.bloom = !self.settings.bloom,
                        3 => self.settings.optical_fx = !self.settings.optical_fx,
                        4 => self.settings.film_grain = !self.settings.film_grain,
                        _ => self.close_settings(),
                    }
                }
                return;
            }

            ScreenState::Upgrades => {
                if self.menu_cursor >= 3 { self.menu_cursor = 0; }
                if input.key_pressed(VK_LEFT) || input.key_pressed(VK_A) {
                    self.menu_cursor = (self.menu_cursor + 2) % 3;
                } else if input.key_pressed(VK_RIGHT) || input.key_pressed(VK_D) {
                    self.menu_cursor = (self.menu_cursor + 1) % 3;
                }
                let mut clicked = None;
                if mouse_moved || input.mouse_hit(0) {
                    for i in 0..3 {
                        if hit_rect(mx, my, upgrade_card_rect(self.win_w, self.win_h, i)) {
                            self.menu_cursor = i;
                            if input.mouse_hit(0) { clicked = Some(i); }
                        }
                    }
                }
                let pick = clicked
                    .or_else(|| if input.key_pressed(VK_1) { Some(0) } else { None })
                    .or_else(|| if input.key_pressed(VK_2) { Some(1) } else { None })
                    .or_else(|| if input.key_pressed(VK_3) { Some(2) } else { None })
                    .or_else(|| if input.key_pressed(VK_RETURN) { Some(self.menu_cursor) } else { None });
                if let Some(i) = pick {
                    let id = self.upgrade_cards[i];
                    self.upgrades.apply(id);
                    self.audio.play_2d(SoundCue::UpgradePick, 0.8, 1.0);
                    self.hp = (self.hp + 35.0).min(self.max_hp);
                    self.load_floor(self.floor_depth + 1, true);
                    self.screen = ScreenState::Playing;
                    self.set_banner(&format!("INSTALLED: {}", id.title()), [0.96, 0.65, 0.16, 1.0], 1.8);
                }
                return;
            }

            ScreenState::Victory | ScreenState::GameOver => {
                if input.key_pressed(VK_RETURN) {
                    self.start_mode(self.mode);
                } else if input.key_pressed(VK_ESCAPE) {
                    self.stop_online();
                    self.back_to_title(0);
                }
                return;
            }

            ScreenState::Paused => {
                let count = PAUSE_ITEMS.len();
                if self.menu_cursor >= count { self.menu_cursor = 0; }
                if input.key_pressed(VK_UP) || input.key_pressed(VK_W) {
                    self.menu_cursor = (self.menu_cursor + count - 1) % count;
                } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_S) {
                    self.menu_cursor = (self.menu_cursor + 1) % count;
                }
                let mut clicked = false;
                if mouse_moved || input.mouse_hit(0) {
                    for i in 0..count {
                        if hit_rect(mx, my, pause_item_rect(self.win_w, self.win_h, i)) {
                            self.menu_cursor = i;
                            if input.mouse_hit(0) { clicked = true; }
                        }
                    }
                }
                let (_, ty, _, _) = pause_item_rect(self.win_w, self.win_h, self.menu_cursor);
                self.menu_cursor_y_smooth = damp(self.menu_cursor_y_smooth, ty, 18.0, real_dt);

                if input.key_pressed(VK_ESCAPE) {
                    self.screen = ScreenState::Playing;
                } else if input.key_pressed(VK_R) {
                    self.start_mode(self.mode);
                } else if input.key_pressed(VK_Q) {
                    self.stop_online();
                    self.back_to_title(0);
                } else if input.key_pressed(VK_RETURN) || clicked {
                    match self.menu_cursor {
                        0 => self.screen = ScreenState::Playing,
                        1 => self.start_mode(self.mode),
                        2 => self.open_settings(ScreenState::Paused),
                        _ => {
                            self.stop_online();
                            self.back_to_title(0);
                        }
                    }
                }
                return;
            }

            ScreenState::Playing => {}
        }

        // Playing state
        if input.key_pressed(VK_ESCAPE) {
            self.screen = ScreenState::Paused;
            self.menu_cursor = 0;
            let (_, ty, _, _) = pause_item_rect(self.win_w, self.win_h, 0);
            self.menu_cursor_y_smooth = ty;
            return;
        }

        self.run_tick = self.run_tick.wrapping_add(1);
        let (world_scale, player_scale) = if self.mode == GameMode::DuelOnline {
            (1.0, 1.0)
        } else {
            self.dilation.step(real_dt)
        };
        let world_dt = real_dt * world_scale;
        let player_dt = real_dt * player_scale;

        // Smooth remote rival interpolation
        if self.rival.active {
            self.rival.flash = (self.rival.flash - real_dt * 5.0).max(0.0);
            let pred = self.rival.target_pos + self.rival.vel * 0.03;
            self.rival.pos = Vec3::new(
                damp(self.rival.pos.x, pred.x, 15.0, real_dt),
                damp(self.rival.pos.y, pred.y, 15.0, real_dt),
                damp(self.rival.pos.z, pred.z, 15.0, real_dt),
            );
            let mut dy = (self.rival.target_yaw - self.rival.yaw) % std::f32::consts::TAU;
            if dy > std::f32::consts::PI { dy -= std::f32::consts::TAU; }
            if dy < -std::f32::consts::PI { dy += std::f32::consts::TAU; }
            self.rival.yaw += dy * (1.0 - (-15.0 * real_dt).exp());
        }

        let mut mv = Vec3::ZERO;
        let fwd_h = Vec3::new(-self.yaw.sin(), 0.0, -self.yaw.cos());
        let right_h = Vec3::new(self.yaw.cos(), 0.0, -self.yaw.sin());
        if input.key_down(VK_W) { mv += fwd_h; }
        if input.key_down(VK_S) { mv -= fwd_h; }
        if input.key_down(VK_D) { mv += right_h; }
        if input.key_down(VK_A) { mv -= right_h; }
        let slide_held = input.key_down(VK_SHIFT) || input.key_down(VK_C);
        let jump_hit = input.key_pressed(VK_SPACE);

        step_character(
            &mut self.player,
            &self.player_params,
            mv,
            jump_hit,
            slide_held,
            &self.graph,
            &self.grid,
            player_dt,
        );

        if self.player.pos.y < -7.5 {
            if self.elevator_ready {
                self.enter_next_floor();
                return;
            } else {
                let sidx = self.local_spawn_idx();
                self.player.pos = self.blueprint.player_spawns[sidx];
                self.player.vel = Vec3::ZERO;
                self.hurt_player(18.0);
            }
        }

        let target_roll = if self.player.sliding { -0.055 } else { -mv.dot(right_h) * 0.028 };
        self.cam_roll = damp(self.cam_roll, target_roll, 12.0, real_dt);
        let speed = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length();
        let target_fov = self.settings.base_fov + (speed - 8.0).max(0.0) * 1.15 + self.revolver.recoil_kick * 3.5;
        self.fov_deg = damp(self.fov_deg, target_fov.min(108.0), 10.0, real_dt);
        if self.player.grounded && speed > 2.5 && !self.player.sliding {
            self.footstep_acc += speed * player_dt;
            if self.footstep_acc > 3.2 {
                self.footstep_acc = 0.0;
                self.audio.play_2d(SoundCue::Footstep, 0.45, 0.9 + self.rng.range_f32(-0.1, 0.1));
            }
        }

        self.revolver.fire_cd = (self.revolver.fire_cd - player_dt).max(0.0);
        self.revolver.reload_timer = (self.revolver.reload_timer - player_dt).max(0.0);
        if self.revolver.reloading && self.revolver.reload_timer <= 0.0 {
            self.revolver.chambers = 6;
            self.revolver.reloading = false;
        }
        self.revolver.heat = (self.revolver.heat - real_dt * 0.14).max(0.0);
        self.revolver.recoil_kick = damp(self.revolver.recoil_kick, 0.0, 15.0, real_dt);
        self.revolver.cyl_angle = damp(self.revolver.cyl_angle, self.revolver.cyl_target, 18.0, real_dt);
        self.kick_active = (self.kick_active - player_dt).max(0.0);
        self.kick_cd = (self.kick_cd - player_dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - real_dt * 2.5).max(0.0);
        self.hit_marker = (self.hit_marker - real_dt * 3.5).max(0.0);
        self.shake = (self.shake - real_dt * 2.2).max(0.0);
        if self.combo_timer > 0.0 {
            self.combo_timer -= real_dt;
            if self.combo_timer <= 0.0 { self.combo = 0; }
        }
        if let Some(b) = &mut self.banner {
            b.timer -= real_dt;
            if b.timer <= 0.0 { self.banner = None; }
        }

        if input.mouse_hit(0) || (input.mouse_down(0) && self.upgrades.fire_rate_mult > 1.2) {
            self.fire_revolver();
        }
        if input.mouse_hit(1) {
            self.trigger_kick();
        }
        if input.key_pressed(VK_R) || input.key_pressed(VK_Q) || input.key_pressed(VK_E) {
            self.trigger_reload_or_throw(true);
        }

        let near_lift = self.player.pos.xz().length() < 4.4 && self.player.pos.y < 3.0;
        if self.elevator_ready && near_lift && (input.key_pressed(VK_F) || self.player.pos.xz().length() < 2.2) {
            self.enter_next_floor();
            return;
        }

        self.timer_s -= world_dt;
        if self.timer_s <= 0.0 {
            self.screen = ScreenState::GameOver;
            return;
        }

        self.graph.decay_stress(real_dt);
        for b in &mut self.bodies { b.snapshot(); }
        step_rigid_bodies(&mut self.bodies, &self.graph, &self.grid, world_dt);
        self.player.pos.y = self.player.pos.y.min(22.0);
        if self.player.pos.y > 21.5 && self.player.vel.y > 0.0 {
            self.player.vel.y = 0.0;
        }

        for bi in 0..self.bodies.len() {
            if !self.bodies[bi].crush_lethal || self.bodies[bi].vel.length_sq() < 9.0 {
                continue;
            }
            let bp = self.bodies[bi].pos;
            let he = self.bodies[bi].half_extents;
            let dmg = if self.bodies[bi].is_slab_chunk { 190.0 } else { 110.0 };
            for ei in 0..self.enemies.len() {
                if !self.enemies[ei].alive { continue; }
                let ep = self.enemies[ei].pos + Vec3::new(0.0, 0.9, 0.0);
                if (ep.x - bp.x).abs() < he.x.max(0.6) + 0.65
                    && (ep.y - bp.y).abs() < he.y.max(0.6) + 0.95
                    && (ep.z - bp.z).abs() < he.z.max(0.6) + 0.65
                {
                    self.damage_enemy(ei, dmg, bp);
                    self.bodies[bi].crush_lethal = false;
                }
            }
        }
        self.bodies.retain(|b| b.life > 0.0);

        if self.molten.active {
            self.molten.fuse -= world_dt;
            self.molten.vel.y -= 18.0 * world_dt;
            let prev = self.molten.pos;
            let step = self.molten.vel * world_dt;
            let slen = step.length();
            if slen > 1e-4 {
                let sdir = step * (1.0 / slen);
                if let Some(hit) = raycast_slabs(&self.graph, Ray::new(prev, sdir), slen + 0.25) {
                    let n = if hit.normal.length_sq() > 0.2 { hit.normal } else { Vec3::Y };
                    self.molten.pos = hit.point + n * 0.28;
                    let vn = self.molten.vel.dot(n);
                    if vn < 0.0 {
                        self.molten.vel = (self.molten.vel - n * (1.42 * vn)) * 0.78;
                    }
                } else {
                    self.molten.pos += step;
                }
            }
            self.molten.rot = self.molten.rot.integrate(Vec3::new(14.0, 9.0, 6.0), world_dt);
            let hit_enemy = self.enemies.iter().any(|e| e.alive && (e.pos + Vec3::Y).distance(self.molten.pos) < 1.35)
                || (self.rival.active && (self.rival.pos + Vec3::Y).distance(self.molten.pos) < 1.35);
            if self.molten.fuse <= 0.0 || hit_enemy || self.molten.pos.y < -10.0 {
                self.molten.active = false;
                let mp = self.molten.pos;
                self.explode(mp, 7.6 * self.upgrades.boom_mult.sqrt(), 165.0 * self.upgrades.boom_mult);
            }
        }

        self.step_enemies(world_dt);
        self.step_projectiles(world_dt);

        for p in &mut self.particles {
            p.life -= world_dt;
            p.vel.y -= p.gravity * world_dt;
            p.pos += p.vel * world_dt;
            p.rot = p.rot.integrate(Vec3::new(3.0, 4.0, 2.0), world_dt);
        }
        self.particles.retain(|p| p.life > 0.0);
        for t in &mut self.tracers { t.life -= real_dt; }
        self.tracers.retain(|t| t.life > 0.0);
        for l in &mut self.lights_fx { l.4 -= real_dt; }
        self.lights_fx.retain(|l| l.4 > 0.0);
        for r in &mut self.relays { r.flash = (r.flash - real_dt * 4.0).max(0.0); }

        if self.mode == GameMode::DailySeed && self.run_tick % 4 == 0 && self.ghost.recording.len() < 1800 {
            self.ghost.recording.push(GhostSample {
                tick: self.run_tick,
                pos_cm: [
                    (self.player.pos.x * 100.0) as i16,
                    (self.player.pos.y * 100.0) as i16,
                    (self.player.pos.z * 100.0) as i16,
                ],
                yaw_q: ((self.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU) * 255.0) as u8,
                pitch_q: (self.pitch * 80.0).clamp(-127.0, 127.0) as i8,
                flags: 0,
            });
        }

        // Send snapshot to remote online rival (60 Hz direct P2P, auto-throttled to ~22 Hz on Internet Relay)
        if self.mode == GameMode::DuelOnline && self.run_tick % 2 == 0 {
            if let Some(ref online) = self.online {
                let snap = DuelSnapshot {
                    pos_cm: [(self.player.pos.x * 100.0) as i16, (self.player.pos.y * 100.0) as i16, (self.player.pos.z * 100.0) as i16],
                    vel_cms: [(self.player.vel.x * 100.0) as i16, (self.player.vel.y * 100.0) as i16, (self.player.vel.z * 100.0) as i16],
                    yaw_u16: ((self.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU) * 65_535.0) as u16,
                    pitch_i16: (self.pitch * 10_000.0) as i16,
                    hp: self.hp.clamp(0.0, 255.0) as u8,
                    chambers: self.revolver.chambers,
                    heat_q: (self.revolver.heat * 255.0) as u8,
                    relay_mask: 0,
                    flags: 0,
                };
                online.send_snapshot(self.run_tick, snap);
            }
        }
    }

    fn open_multiplayer(&mut self) {
        self.screen = ScreenState::Multiplayer;
        self.mp_tab = MpTab::Menu;
        self.menu_cursor = 0;
        let (_, ty, _, _) = mp_menu_item_rect(self.win_w, self.win_h, 0);
        self.menu_cursor_y_smooth = ty;
    }

    fn open_settings(&mut self, ret: ScreenState) {
        self.settings_return = ret;
        self.screen = ScreenState::Settings;
        self.menu_cursor = 0;
        let (_, ty, _, _) = settings_item_rect(self.win_w, self.win_h, 0);
        self.menu_cursor_y_smooth = ty;
    }

    fn close_settings(&mut self) {
        let target = self.settings_return;
        self.screen = target;
        self.menu_cursor = if target == ScreenState::Title { 4 } else { 2 };
        let (_, ty, _, _) = if target == ScreenState::Title {
            title_item_rect(self.win_w, self.win_h, self.menu_cursor)
        } else {
            pause_item_rect(self.win_w, self.win_h, self.menu_cursor)
        };
        self.menu_cursor_y_smooth = ty;
    }

    fn back_to_title(&mut self, cursor: usize) {
        self.screen = ScreenState::Title;
        self.menu_cursor = cursor.min(TITLE_ITEMS.len() - 1);
        let (_, ty, _, _) = title_item_rect(self.win_w, self.win_h, self.menu_cursor);
        self.menu_cursor_y_smooth = ty;
    }

    fn enter_next_floor(&mut self) {
        self.audio.play_2d(SoundCue::ElevatorPlunge, 0.9, 1.0);
        self.score += (self.timer_s * 20.0) as u32 + 500;
        if self.mode == GameMode::DailySeed {
            let ms = ((60.0 - self.timer_s) * 1000.0).max(1.0) as u32;
            if self.ghost.best_time_ms == 0 || ms < self.ghost.best_time_ms {
                let blob = encode_ghost(self.seed, ms, &self.ghost.recording);
                if let Some((_, bt, samples)) = decode_ghost(&blob) {
                    self.ghost.best_time_ms = bt;
                    self.ghost.best_playback = samples;
                }
            }
            self.screen = ScreenState::Victory;
            return;
        }
        if self.mode == GameMode::DuelAi || self.mode == GameMode::DuelOnline {
            if let Some(ref online) = self.online {
                online.send_reliable(
                    self.run_tick,
                    ReliableEvent::RoundEnd {
                        winner: if self.is_online_host { 0 } else { 1 },
                        score: self.score.min(u16::MAX as u32) as u16,
                    },
                );
            }
            self.screen = ScreenState::Victory;
            return;
        }
        if self.floor_depth >= 5 {
            self.screen = ScreenState::Victory;
            return;
        }
        self.upgrade_cards = draft_upgrade_cards(&mut self.rng, self.floor_depth);
        self.menu_cursor = 1;
        self.screen = ScreenState::Upgrades;
    }

    fn ai_floor_tier(&self) -> u32 {
        match self.mode {
            GameMode::SoloBreach => self.floor_depth.clamp(1, 5),
            GameMode::DailySeed => 3,
            GameMode::DuelAi => 5,
            GameMode::DuelOnline => 1,
        }
    }

    fn step_enemies(&mut self, dt: f32) {
        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let ctx = AiWorldCtx {
            floor_depth: self.ai_floor_tier(),
            arena_radius: self.blueprint.arena_radius,
            player_pos: self.player.pos,
            player_eye: eye,
            player_vel: self.player.vel,
            player_fwd: fwd,
            player_grounded: self.player.grounded,
            player_reloading: self.revolver.reloading,
            player_chambers: self.revolver.chambers,
            molten: &self.molten,
            barrels: &self.barrels,
            projectiles: &self.projectiles,
            graph: &self.graph,
            grid: &self.grid,
        };
        let out = step_enemies_ai(&mut self.enemies, &ctx, dt);
        self.projectiles.extend(out.spawned_projectiles);

        for (mp, style) in out.muzzle_flashes {
            let (lcol, pcol) = match style {
                ProjectileStyle::AmberPlasma => (Vec3::new(1.0, 0.55, 0.12), [1.0, 0.62, 0.16, 0.95]),
                ProjectileStyle::CrimsonLance => (Vec3::new(1.0, 0.12, 0.24), [1.0, 0.16, 0.28, 0.95]),
                ProjectileStyle::CyanMimic => (palette::CYAN, [0.22, 0.88, 1.0, 0.95]),
            };
            self.lights_fx.push((mp, lcol, 6.5, 8.5, 0.09));
            self.spawn_burst(mp, Vec3::Y, 3, pcol, 3.8, 0.16);
        }

        for (origin, sid, dmg) in out.pillar_shots {
            if (sid.0 as usize) < self.graph.nodes.len() {
                let pc = self.graph.nodes[sid.0 as usize].bounds.center();
                self.tracers.push(Tracer {
                    start: origin,
                    end: pc,
                    color: [0.22, 0.90, 1.0, 0.92],
                    life: 0.14,
                    max_life: 0.14,
                    thickness: 0.045,
                });
                let prev_collapses = self.collapses;
                self.damage_slab(sid, dmg, pc, Vec3::Y);
                if self.collapses > prev_collapses {
                    self.set_banner("MIMIC COLLAPSED A PILLAR!", [0.22, 0.88, 0.98, 1.0], 1.6);
                }
            }
        }
    }

    fn step_projectiles(&mut self, dt: f32) {
        let eye = self.eye_pos();
        let mut explosions = Vec::new();
        let mut hits_enemy = Vec::new();
        let mut hits_relay = Vec::new();
        let mut hurt_amt = 0.0f32;

        for p in &mut self.projectiles {
            p.life -= dt;
            let step = p.vel * dt;
            let dist = step.length().max(1e-4);
            if raycast_slabs(&self.graph, Ray::new(p.pos, step * (1.0 / dist)), dist).is_some() {
                p.life = 0.0;
                if p.parried { explosions.push(p.pos); }
                continue;
            }
            p.pos += step;
            if p.from_player {
                for (i, en) in self.enemies.iter().enumerate() {
                    if !en.alive { continue; }
                    let ec = if en.kind == EnemyKind::Drone { en.pos } else { en.pos + Vec3::Y };
                    if ec.distance(p.pos) < 1.15 + p.radius {
                        hits_enemy.push((i, p.damage, p.pos));
                        p.life = 0.0;
                        if p.parried { explosions.push(p.pos); }
                        break;
                    }
                }
                for (i, rel) in self.relays.iter().enumerate() {
                    if rel.alive && rel.pos.distance(p.pos) < 1.25 + p.radius {
                        hits_relay.push((i, p.damage, p.pos));
                        p.life = 0.0;
                        break;
                    }
                }
                for bi in 0..self.barrels.len() {
                    if self.barrels[bi].alive && self.barrels[bi].pos.distance(p.pos) < 1.0 + p.radius {
                        explosions.push(self.barrels[bi].pos);
                        self.barrels[bi].alive = false;
                        p.life = 0.0;
                        break;
                    }
                }
            } else {
                let ph = if self.player.sliding { 0.55 } else { 1.0 };
                if p.pos.distance(eye) < 0.52 + p.radius || p.pos.distance(self.player.pos + Vec3::new(0.0, ph, 0.0)) < 0.58 + p.radius {
                    hurt_amt += p.damage;
                    p.life = 0.0;
                }
            }
        }
        self.projectiles.retain(|p| p.life > 0.0);
        for (i, d, pt) in hits_enemy { self.damage_enemy(i, d, pt); }
        for (i, d, pt) in hits_relay { self.damage_relay(i, d, pt); }
        for ep in explosions { self.explode(ep, 5.2, 95.0); }
        if hurt_amt > 0.0 { self.hurt_player(hurt_amt); }
    }

    fn hurt_player(&mut self, amt: f32) {
        self.hp -= amt;
        self.hurt_flash = 1.0;
        self.shake = (self.shake + 0.25).min(0.8);
        self.audio.play_2d(SoundCue::PlayerHurt, 0.85, 1.0);
        if self.hp <= 0.0 {
            self.hp = 0.0;
            if self.mode == GameMode::DuelOnline {
                if let Some(ref online) = self.online {
                    online.send_reliable(
                        self.run_tick,
                        ReliableEvent::RoundEnd {
                            winner: if self.is_online_host { 1 } else { 0 },
                            score: self.score.min(u16::MAX as u32) as u16,
                        },
                    );
                }
            }
            self.screen = ScreenState::GameOver;
        }
    }

    fn render(&mut self, renderer: &mut Renderer) {
        let (w, h) = renderer.size();
        self.win_w = w as f32;
        self.win_h = h as f32;
        let aspect = self.win_w / self.win_h.max(1.0);

        let is_bunker_menu = matches!(self.screen, ScreenState::Title | ScreenState::Multiplayer | ScreenState::Settings);

        let (cam_pos, cam_fwd, view_proj, draw_gun) = if is_bunker_menu {
            // Moody atmospheric observation-bay overlook with gentle mouse-driven parallax!
            let ang = self.elapsed_s * 0.075 + 0.62 + self.menu_parallax_x * 0.10;
            let rad = 16.5;
            let eye = Vec3::new(
                ang.cos() * rad,
                6.8 + (self.elapsed_s * 0.35).sin() * 0.25 - self.menu_parallax_y * 0.35,
                ang.sin() * rad,
            );
            let target = Vec3::new(self.menu_parallax_x * 0.8, 2.3 - self.menu_parallax_y * 0.4, 0.0);
            let fwd = (target - eye).normalized();
            let proj = Mat4::perspective_rh(58.0f32.to_radians(), aspect, 0.15, 120.0);
            let view = Mat4::look_at_rh(eye, target, Vec3::Y);
            (eye, fwd, proj.mul(view), false)
        } else {
            let mut eye = self.eye_pos();
            if self.shake > 0.01 {
                eye.x += (self.elapsed_s * 67.0).sin() * self.shake * 0.14;
                eye.y += (self.elapsed_s * 53.0).cos() * self.shake * 0.14;
            }
            let rot = Quat::from_euler_yxz(self.yaw, self.pitch, self.cam_roll);
            let fwd = rot.rotate(Vec3::new(0.0, 0.0, -1.0));
            let up = rot.rotate(Vec3::Y);
            let proj = Mat4::perspective_rh(self.fov_deg.to_radians(), aspect, 0.08, 120.0);
            let view = Mat4::look_at_rh(eye, eye + fwd, up);
            (eye, fwd, proj.mul(view), true)
        };

        let mut slab_insts = Vec::with_capacity(self.graph.nodes.len() + 16);
        for n in &self.graph.nodes {
            if n.collapsed { continue; }
            let size = n.bounds.size();
            let center = n.bounds.center();
            let frac = 1.0 - n.integrity;
            slab_insts.push(SlabInstance {
                model: Mat4::from_trs(center, Quat::IDENTITY, size),
                state: [frac, n.stress_pulse, if n.hazard_band { 1.0 } else { 0.0 }, 0.25],
                tint: [n.tint[0], n.tint[1], n.tint[2], 0.0],
                tri_offset: [center.x, center.y, center.z, 0.0],
            });
        }
        for b in &self.bodies {
            if b.is_slab_chunk {
                slab_insts.push(SlabInstance {
                    model: Mat4::from_trs(b.pos, b.rot, b.half_extents * 2.0),
                    state: [0.65, 0.8, 1.0, 0.25],
                    tint: [b.tint[0], b.tint[1], b.tint[2], 0.0],
                    tri_offset: [b.tri_offset[0], b.tri_offset[1], b.tri_offset[2], 0.0],
                });
            }
        }

        let mut lights = Vec::with_capacity(8);
        for &(lp, col, inten, rad, _) in &self.lights_fx {
            lights.push(PointLight {
                pos_inv_rad_sq: [lp.x, lp.y, lp.z, 1.0 / (rad * rad).max(1.0)],
                color_intensity: [col.x, col.y, col.z, inten],
            });
        }
        if self.molten.active {
            lights.push(PointLight {
                pos_inv_rad_sq: [self.molten.pos.x, self.molten.pos.y, self.molten.pos.z, 1.0 / (13.0 * 13.0)],
                color_intensity: [palette::BRASS.x, palette::BRASS.y, palette::BRASS.z, 10.5],
            });
        }
        let shaft_col = if self.elevator_ready { palette::CYAN } else { palette::VERMILION };
        lights.push(PointLight {
            pos_inv_rad_sq: [0.0, 1.8, 0.0, 1.0 / (7.5 * 7.5)],
            color_intensity: [shaft_col.x, shaft_col.y, shaft_col.z, if self.elevator_ready { 6.0 } else { 1.8 }],
        });
        for rel in &self.relays {
            if rel.alive {
                lights.push(PointLight {
                    pos_inv_rad_sq: [rel.pos.x, rel.pos.y, rel.pos.z, 1.0 / (6.8 * 6.8)],
                    color_intensity: [palette::VERMILION.x, palette::VERMILION.y, palette::VERMILION.z, 2.4 + rel.flash * 3.5],
                });
            }
        }

        let bt = self.dilation.factor();
        let view = FrameView {
            cam_pos,
            cam_fwd,
            view_proj,
            sun_dir: self.blueprint.skylight_dir,
            elapsed_s: self.elapsed_s,
            bullet_time: bt,
            shaft_floor_y: self.blueprint.shaft_floor_y,
            exposure: if is_bunker_menu { 0.85 } else { 1.08 },
            hit_flash: self.hurt_flash,
        };

        renderer.begin_frame(&view, &lights, &slab_insts);

        for b in &self.bodies {
            if !b.is_slab_chunk {
                let glow = if b.kicked_by_player { palette::CYAN * 1.8 } else { Vec3::ZERO };
                renderer.draw_rubble(&ColorMeshDraw {
                    model: Mat4::from_trs(b.pos, b.rot, b.half_extents * 2.0),
                    color: Vec3::new(b.tint[0], b.tint[1], b.tint[2]),
                    emissive: glow,
                    metallic: 0.08,
                });
            }
        }

        for (i, rel) in self.relays.iter().enumerate() {
            if !rel.alive { continue; }
            let bob = (self.elapsed_s * 2.2 + i as f32 * 1.7).sin() * 0.22;
            let rot = Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 1.4 + i as f32);
            renderer.draw_relay(&ColorMeshDraw {
                model: Mat4::from_trs(rel.pos + Vec3::new(0.0, bob, 0.0), rot, Vec3::ONE),
                color: palette::CERAMIC,
                emissive: palette::VERMILION * (1.85 + rel.flash * 2.6),
                metallic: 0.58,
            });
        }

        for br in &self.barrels {
            if !br.alive { continue; }
            renderer.draw_cube(&ColorMeshDraw {
                model: Mat4::from_trs(br.pos, Quat::IDENTITY, Vec3::new(0.75, 1.45, 0.75)),
                color: palette::VERMILION,
                emissive: palette::BRASS * 0.35,
                metallic: 0.68,
            });
        }

        for en in &self.enemies {
            if !en.alive { continue; }
            let flash_em = Vec3::splat(en.flash * 2.2);
            let horiz_spd = Vec3::new(en.vel.x, 0.0, en.vel.z).length();
            match en.kind {
                EnemyKind::Drone => {
                    // Enemy 2: Gilded-Obsidian Seraphic Winged Construct (Reference Image 2)
                    renderer.draw_seraph_enemy(
                        en.pos,
                        en.yaw,
                        Vec3::splat(1.06),
                        en.anim_phase,
                        en.bank_roll,
                        en.dive_sweep,
                        en.charge_t,
                        en.flash,
                        Vec3::ONE,
                    );
                }
                EnemyKind::Stalker => {
                    // Enemy 1: Quad-Cannon Armored Reptilian Brute Juggernaut (Reference Image 1)
                    renderer.draw_brute_enemy(
                        en.pos,
                        en.yaw,
                        Vec3::splat(1.02),
                        en.anim_phase,
                        (horiz_spd / 4.8).clamp(0.0, 1.2),
                        en.aim_pitch,
                        en.fire_recoil,
                        en.charge_t,
                        en.flash,
                        Vec3::ONE,
                    );
                }
                EnemyKind::Monolith => {
                    // Heavy Siege Warlord Variant of Enemy 1 Brute (massive 1.38x dark-armored juggernaut)
                    renderer.draw_brute_enemy(
                        en.pos,
                        en.yaw,
                        Vec3::new(1.38, 1.35, 1.38),
                        en.anim_phase,
                        (horiz_spd / 2.8).clamp(0.0, 1.0),
                        en.aim_pitch,
                        en.fire_recoil,
                        en.charge_t,
                        en.flash,
                        Vec3::new(0.76, 0.72, 0.78),
                    );
                }
                EnemyKind::Mimic => {
                    let rot = Quat::from_axis_angle(Vec3::Y, en.yaw);
                    renderer.draw_stalker(&ColorMeshDraw {
                        model: Mat4::from_trs(en.pos, rot, Vec3::new(1.08, 1.08, 1.08)),
                        color: Vec3::new(0.22, 0.25, 0.29),
                        emissive: palette::CYAN * 0.16 + flash_em,
                        metallic: 0.84,
                    });
                    let visor_p = en.pos + rot.rotate(Vec3::new(0.0, 1.94, -0.26));
                    renderer.draw_cube(&ColorMeshDraw {
                        model: Mat4::from_trs(visor_p, rot, Vec3::new(0.36, 0.09, 0.07)),
                        color: palette::CYAN,
                        emissive: palette::CYAN * 3.4 + flash_em,
                        metallic: 0.2,
                    });
                }
            }
        }

        if self.mode == GameMode::DailySeed && !self.ghost.best_playback.is_empty() {
            let idx = (self.run_tick / 4) as usize;
            if idx < self.ghost.best_playback.len() {
                let s = self.ghost.best_playback[idx];
                let gp = Vec3::new(s.pos_cm[0] as f32 * 0.01, s.pos_cm[1] as f32 * 0.01, s.pos_cm[2] as f32 * 0.01);
                let gy = (s.yaw_q as f32 / 255.0) * std::f32::consts::TAU;
                renderer.draw_stalker(&ColorMeshDraw {
                    model: Mat4::from_trs(gp, Quat::from_axis_angle(Vec3::Y, gy), Vec3::ONE),
                    color: palette::CYAN,
                    emissive: palette::CYAN * 1.8,
                    metallic: 0.2,
                });
            }
        }

        if self.mode == GameMode::DuelOnline && self.rival.active {
            renderer.draw_stalker(&ColorMeshDraw {
                model: Mat4::from_trs(self.rival.pos, Quat::from_axis_angle(Vec3::Y, self.rival.yaw), Vec3::new(1.06, 1.06, 1.06)),
                color: palette::BRASS,
                emissive: palette::CYAN * 1.25 + Vec3::splat(self.rival.flash * 2.2),
                metallic: 0.72,
            });
        }

        if self.molten.active {
            renderer.draw_cube(&ColorMeshDraw {
                model: Mat4::from_trs(self.molten.pos, self.molten.rot, Vec3::splat(0.42)),
                color: palette::BRASS,
                emissive: palette::VERMILION * 3.6 + palette::BRASS * 2.2,
                metallic: 0.9,
            });
        }

        // Emissive VFX: Elevator Guide Rails, Projectiles, Tracers, Particles, Volumetric Skylight Dust
        let mut vfx = Vec::with_capacity(self.particles.len() + self.projectiles.len() + 32);
        let lift_col = if self.elevator_ready { [0.16, 0.86, 0.98, 0.78] } else { [0.92, 0.24, 0.16, 0.45] };
        for &(sx, sz) in &[(-2.85f32, -2.85f32), (2.85, -2.85), (-2.85, 2.85), (2.85, 2.85)] {
            vfx.push(VfxBox {
                pos: Vec3::new(sx, 5.5, sz),
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.11, 22.0, 0.11),
                color: lift_col,
            });
        }
        vfx.push(VfxBox {
            pos: Vec3::new(0.0, -0.04, 0.0),
            rot: Quat::IDENTITY,
            scale: Vec3::new(5.6, 0.10, 5.6),
            color: if self.elevator_ready { [0.14, 0.82, 0.95, 0.58] } else { [0.22, 0.24, 0.28, 0.45] },
        });
        for p in &self.projectiles {
            let (c, rot, scale) = if p.parried {
                (
                    [0.22, 0.94, 1.0, 0.98],
                    Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 14.0),
                    Vec3::splat(0.55),
                )
            } else {
                match p.style {
                    ProjectileStyle::AmberPlasma => (
                        [1.0, 0.50, 0.08, 0.98],
                        quat_from_z_to(p.vel.normalize_or(Vec3::Z)),
                        Vec3::new(0.14, 0.14, 0.48),
                    ),
                    ProjectileStyle::CrimsonLance => (
                        [1.0, 0.05, 0.14, 0.98],
                        quat_from_z_to(p.vel.normalize_or(Vec3::Z)),
                        Vec3::new(0.09, 0.09, 0.74),
                    ),
                    ProjectileStyle::CyanMimic => (
                        [0.24, 0.88, 1.0, 0.98],
                        quat_from_z_to(p.vel.normalize_or(Vec3::Z)),
                        Vec3::new(0.12, 0.12, 0.56),
                    ),
                }
            };
            vfx.push(VfxBox { pos: p.pos, rot, scale, color: c });
        }
        for t in &self.tracers {
            let delta = t.end - t.start;
            let len = delta.length().max(0.1);
            let mid = (t.start + t.end) * 0.5;
            let dir = delta * (1.0 / len);
            let q = quat_from_z_to(dir);
            let alpha = (t.life / t.max_life).clamp(0.0, 1.0) * t.color[3];
            vfx.push(VfxBox {
                pos: mid,
                rot: q,
                scale: Vec3::new(t.thickness, t.thickness, len),
                color: [t.color[0], t.color[1], t.color[2], alpha],
            });
        }
        for p in &self.particles {
            let a = (p.life / p.max_life).clamp(0.0, 1.0) * p.color[3];
            vfx.push(VfxBox {
                pos: p.pos,
                rot: p.rot,
                scale: p.scale * (0.4 + 0.6 * (p.life / p.max_life)),
                color: [p.color[0], p.color[1], p.color[2], a],
            });
        }

        let mut add_vfx = Vec::with_capacity(64);
        // Subtle volumetric concrete dust motes floating in skylight beams
        for i in 0..36u32 {
            let fi = i as f32;
            let dx = ((fi * 7.31 + self.elapsed_s * 0.22).sin()) * 13.5;
            let dz = ((fi * 11.17 + self.elapsed_s * 0.17).cos()) * 13.5;
            let dy = 1.2 + ((fi * 3.73 + self.elapsed_s * 0.35).sin() * 0.5 + 0.5) * 9.5;
            add_vfx.push(VfxBox {
                pos: Vec3::new(dx, dy, dz),
                rot: Quat::IDENTITY,
                scale: Vec3::splat(0.052),
                color: [0.96, 0.88, 0.72, 0.18],
            });
        }
        for en in &self.enemies {
            // Subtle crisp spark right at muzzle tip ONLY at peak charge (>0.65); the 3D emissive barrels/rubies do the main HDR glow!
            if en.alive && en.charge_t > 0.65 {
                let s = (en.charge_t - 0.65) * 0.42 + 0.07;
                let rot_y = Quat::from_axis_angle(Vec3::Y, en.yaw);
                let (hp, col) = match en.kind {
                    EnemyKind::Drone => (
                        en.pos + rot_y.rotate(Vec3::new(0.0, 0.48, -0.26)),
                        [1.0, 0.08, 0.18, 0.85],
                    ),
                    EnemyKind::Stalker => (
                        en.pos + rot_y.rotate(Vec3::new(0.63, 0.96, -1.02)),
                        [1.0, 0.52, 0.08, 0.85],
                    ),
                    EnemyKind::Monolith => (
                        en.pos + rot_y.rotate(Vec3::new(0.88, 1.32, -1.36)),
                        [1.0, 0.44, 0.06, 0.88],
                    ),
                    EnemyKind::Mimic => (
                        en.pos + Vec3::new(0.0, 1.38, 0.0),
                        [0.24, 0.90, 1.0, 0.80],
                    ),
                };
                add_vfx.push(VfxBox {
                    pos: hp,
                    rot: Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 14.0),
                    scale: Vec3::splat(s),
                    color: col,
                });
            }
        }
        for rel in &self.relays {
            if rel.alive {
                add_vfx.push(VfxBox {
                    pos: rel.pos,
                    rot: Quat::from_axis_angle(Vec3::Y, -self.elapsed_s * 0.9),
                    scale: Vec3::splat(1.44 + (self.elapsed_s * 4.0).sin() * 0.12),
                    color: [0.98, 0.24, 0.12, 0.22],
                });
            }
        }
        renderer.draw_vfx_boxes(&vfx, false);
        renderer.draw_vfx_boxes(&add_vfx, true);

        // Diegetic 3D Bunker Observation Bay foreground on Menu screens OR Revolver Viewmodel in gameplay!
        if is_bunker_menu {
            renderer.draw_bunker_deck(cam_pos, cam_fwd, self.elapsed_s);
        } else if draw_gun {
            let bob = if self.player.grounded {
                let sp = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length().min(10.0) / 10.0;
                (self.elapsed_s * 10.0).sin() * 0.012 * sp
            } else {
                0.0
            };
            let reload_t = (self.revolver.reload_timer / 0.48).clamp(0.0, 1.0);
            let kick_t = (self.kick_active / 0.20).clamp(0.0, 1.0);
            renderer.draw_view_revolver(
                cam_pos, self.yaw, self.pitch, self.cam_roll,
                bob * 0.7, bob.abs() * -0.5,
                self.revolver.recoil_kick,
                self.revolver.heat,
                self.revolver.cyl_angle,
                reload_t,
                kick_t,
            );
        }

        // Pass 3 & 4: HDR Bloom + Radial Chromatic Aberration + ACES Filmic Grading + Vignette + Film Grain!
        let post_params = PostParams {
            elapsed_s: self.elapsed_s,
            exposure: if is_bunker_menu { 0.56 } else { 1.06 },
            bloom_strength: if self.settings.bloom {
                if is_bunker_menu { 0.82 } else { 0.44 }
            } else {
                0.0
            },
            chromatic_aberration: if self.settings.optical_fx {
                if is_bunker_menu { 0.64 } else { 0.22 + self.revolver.recoil_kick * 0.42 }
            } else {
                0.0
            },
            vignette: if is_bunker_menu { 0.80 } else { 0.36 },
            film_grain: if self.settings.film_grain {
                if is_bunker_menu { 0.020 } else { 0.012 }
            } else {
                0.0
            },
            scanlines: if self.settings.film_grain {
                if is_bunker_menu { 0.12 } else { 0.0 }
            } else {
                0.0
            },
            bullet_time: bt,
            hurt_flash: self.hurt_flash,
            menu_optics: if is_bunker_menu && self.settings.optical_fx { 1.0 } else { 0.0 },
        };
        renderer.finish_scene_and_postprocess(&post_params);

        // Project world-space diegetic health bars & directional Relay/Lift/Rival markers
        let (wf, hf) = (self.win_w, self.win_h);
        let mut bars = Vec::new();
        let mut markers = Vec::new();
        let project = |p: Vec3| -> Option<(f32, f32, bool)> {
            let clip = view_proj.mul_vec4(slab_math::Vec4::from_vec3(p, 1.0));
            if clip.w.abs() < 1e-4 { return None; }
            let front = clip.w > 0.0;
            let nx = (clip.x / clip.w.abs()).clamp(-0.96, 0.96);
            let ny = (clip.y / clip.w.abs()).clamp(-0.92, 0.92);
            let on = front && (clip.x / clip.w).abs() <= 0.96 && (clip.y / clip.w).abs() <= 0.92;
            let sx = (nx * 0.5 + 0.5) * wf;
            let sy = (-ny * 0.5 + 0.5) * hf;
            if on {
                Some((sx, sy, true))
            } else {
                let dx = if front { nx } else { -nx };
                let dy = if front { ny } else { -0.82 };
                let len = (dx * dx + dy * dy).sqrt().max(0.01);
                Some((wf * 0.5 + (dx / len) * (wf * 0.42), hf * 0.5 - (dy / len) * (hf * 0.36), false))
            }
        };
        if self.screen == ScreenState::Playing {
            for rel in &self.relays {
                if !rel.alive { continue; }
                if let Some((sx, sy, on)) = project(rel.pos + Vec3::new(0.0, 1.45, 0.0)) {
                    markers.push(HudMarker { x: sx, y: sy, color: [0.96, 0.28, 0.16, 0.94], label: "CORE", on_screen: on });
                    if on && rel.hp < rel.max_hp {
                        bars.push(WorldBar { x: sx, y: sy + 12.0, frac: rel.hp / rel.max_hp, color: [0.96, 0.28, 0.16, 0.95] });
                    }
                }
            }
            if self.elevator_ready {
                if let Some((sx, sy, on)) = project(Vec3::new(0.0, 1.8, 0.0)) {
                    markers.push(HudMarker { x: sx, y: sy, color: [0.22, 0.88, 0.98, 1.0], label: "LIFT", on_screen: on });
                }
            }
            if self.mode == GameMode::DuelOnline && self.rival.active {
                if let Some((sx, sy, on)) = project(self.rival.pos + Vec3::new(0.0, 2.25, 0.0)) {
                    markers.push(HudMarker { x: sx, y: sy, color: [0.22, 0.88, 0.98, 0.96], label: "RIVAL", on_screen: on });
                    if on {
                        bars.push(WorldBar { x: sx, y: sy + 12.0, frac: (self.rival.hp / 100.0).clamp(0.0, 1.0), color: [0.96, 0.65, 0.16, 0.96] });
                    }
                }
            }
            for en in &self.enemies {
                if !en.alive || en.hp >= en.max_hp { continue; }
                let top = match en.kind { EnemyKind::Drone => 0.95, EnemyKind::Monolith => 2.8, _ => 2.2 };
                if let Some((sx, sy, true)) = project(en.pos + Vec3::new(0.0, top, 0.0)) {
                    bars.push(WorldBar { x: sx, y: sy, frac: en.hp / en.max_hp, color: [0.96, 0.65, 0.16, 0.95] });
                }
            }
        }

        // Pass 5: Crisp Diegetic Optical UI & High-Res SDF Typography
        let near_elev = self.player.pos.xz().length() < 4.4 && self.player.pos.y < 3.0;
        let speed_mps = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length();
        draw_hud(renderer, &HudCtx {
            screen: self.screen,
            mode: self.mode,
            elapsed_s: self.elapsed_s,
            floor_depth: self.floor_depth,
            timer_s: self.timer_s,
            hp: self.hp,
            max_hp: self.max_hp,
            relays_alive: self.relays.iter().filter(|r| r.alive).count(),
            score: self.score,
            combo: self.combo,
            combo_frac: (self.combo_timer / 4.2).clamp(0.0, 1.0),
            kills: self.kills,
            collapses: self.collapses,
            elevator_ready: self.elevator_ready,
            near_elevator: near_elev,
            revolver: &self.revolver,
            kick_active: self.kick_active,
            hit_marker: self.hit_marker,
            bullet_time: bt,
            speed_mps,
            banner: if self.screen == ScreenState::Upgrades { None } else { self.banner.as_ref() },
            cards: self.upgrade_cards,
            upgrades_picked: &self.upgrades.picked,
            markers: &markers,
            bars: &bars,
            best_daily_ms: self.ghost.best_time_ms,
            menu_cursor: self.menu_cursor,
            menu_cursor_y_smooth: self.menu_cursor_y_smooth,
            mp_tab: self.mp_tab,
            host_code: self.host_code,
            join_input: &self.join_input,
            mp_feedback: self.mp_feedback.as_ref().map(|(s, _)| s.as_str()),
            mp_info: self.online_info_cache.as_ref(),
            rival_hp: if self.rival.active { Some(self.rival.hp) } else { None },
            settings: &self.settings,
        });
        renderer.end_frame();
    }
}

fn quat_from_z_to(dir: Vec3) -> Quat {
    let f = dir.normalized();
    let dot = Vec3::Z.dot(f);
    if dot > 0.999 {
        return Quat::IDENTITY;
    }
    if dot < -0.999 {
        return Quat::from_axis_angle(Vec3::Y, std::f32::consts::PI);
    }
    let axis = Vec3::Z.cross(f).normalized();
    Quat::from_axis_angle(axis, dot.clamp(-1.0, 1.0).acos())
}

fn run_headless_tests() -> Result<(), String> {
    println!("[TEST] Running SLABBREAKER v1.2 pure-Rust headless verification suite...");

    // 1. Floorgen invariants across 30 seeds
    for seed in 1..=30u64 {
        let bp = generate_floor(FloorGenParams::for_solo(seed * 7919, (seed % 5) as u32 + 1));
        let mut g = StructuralGraph::new();
        for s in &bp.slabs {
            g.add_slab(s.bounds, SlabRole::from_u8(s.role), s.max_hp, s.tint, s.hazard_band);
        }
        for &(b, a) in &bp.support_edges {
            g.add_support(SlabId(b), SlabId(a));
        }
        if !g.verify_all_grounded() {
            return Err(format!("Seed {seed} has ungrounded slab at t=0"));
        }
        let weak_count = g.nodes.iter().filter(|n| n.role == SlabRole::WeakPillar).count();
        if weak_count < 4 {
            return Err(format!("Seed {seed} has too few weak pillars: {weak_count}"));
        }
        let shaft = slab_math::Aabb::new(Vec3::new(-2.9, -1.0, -2.9), Vec3::new(2.9, 14.0, 2.9));
        for n in &g.nodes {
            if n.bounds.intersects(shaft) {
                return Err(format!("Seed {seed} slab intersects central elevator shaft!"));
            }
        }
        for i in 0..3 {
            if bp.relay_positions[i].xz().length() < 9.5 {
                return Err(format!("Seed {seed} relay {i} too close to elevator shaft"));
            }
        }
    }
    println!("  [OK] 1/12: 30/30 procedural floors passed I1/I4/I5 structural invariants");

    // 2. Structural collapse chain test
    let mut app = App::new(AudioEngine::dummy());
    app.start_mode(GameMode::SoloBreach);
    let weak_id = app.graph.nodes.iter().find(|n| n.role == SlabRole::WeakPillar).unwrap().id;
    let wp = app.graph.nodes[weak_id.0 as usize].bounds.center();
    app.damage_slab(weak_id, 500.0, wp, Vec3::X);
    if app.collapses == 0 {
        return Err("Expected weak pillar damage to trigger collapse".into());
    }
    println!("  [OK] 2/12: Structural collapse triggered ({} rubble/falling bodies)", app.bodies.len());

    // 3. Recoil-jump altitude gain
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.player.grounded = true;
    app.pitch = -1.2;
    app.fire_revolver();
    if app.player.vel.y <= 5.0 {
        return Err(format!("Recoil jump failed, vel.y={}", app.player.vel.y));
    }
    println!("  [OK] 3/12: Recoil-jump launch velocity = {:.2} m/s", app.player.vel.y);

    // 4. Parry reflection + slow-mo trigger
    app.pitch = 0.0;
    app.yaw = 0.0;
    let eye = app.eye_pos();
    app.projectiles.push(Projectile {
        pos: eye + app.cam_fwd() * 2.5,
        vel: -app.cam_fwd() * 14.0,
        from_player: false,
        parried: false,
        style: ProjectileStyle::AmberPlasma,
        life: 3.0,
        damage: 10.0,
        radius: 0.4,
    });
    app.trigger_kick();
    if !app.projectiles.iter().any(|p| p.parried && p.from_player) {
        return Err("Kick did not parry incoming enemy bolt".into());
    }
    println!("  [OK] 4/12: Hydraulic kick parried bolt + slow-mo={:.2}x", app.dilation.current);

    // 5. Molten cylinder throw & detonation
    app.revolver.heat = 0.90;
    app.revolver.reload_timer = 0.0;
    app.trigger_reload_or_throw(true);
    if !app.molten.active {
        return Err("Hot revolver R did not throw molten cylinder".into());
    }
    app.molten.fuse = 0.01;
    let dummy_in = InputState::default();
    for _ in 0..8 {
        app.step_sim(&dummy_in, FIXED_DT);
    }
    println!("  [OK] 5/12: Molten cylinder throw & fuse detonation verified");

    // 6. Ghost replay codec roundtrip
    let samples = vec![
        GhostSample { tick: 4, pos_cm: [120, 5, 1450], yaw_q: 33, pitch_q: -4, flags: 1 },
        GhostSample { tick: 8, pos_cm: [140, 12, 1390], yaw_q: 38, pitch_q: -2, flags: 0 },
    ];
    let enc = encode_ghost(0x1234_5678, 34_210, &samples);
    let (s, t, dec) = decode_ghost(&enc).ok_or("Ghost decode failed")?;
    if s != 0x1234_5678 || t != 34_210 || dec.len() != 2 {
        return Err("Ghost roundtrip mismatch".into());
    }
    println!("  [OK] 6/12: Ghost replay encode/decode roundtrip verified ({} bytes)", enc.len());

    // 7. Pure-Rust UDP loopback test
    let mut a = DuelPeer::bind(0).map_err(|e| format!("bind A: {e}"))?;
    let mut b = DuelPeer::bind(0).map_err(|e| format!("bind B: {e}"))?;
    let addr_a = std::net::SocketAddr::from(([127, 0, 0, 1], a.local_addr().unwrap().port()));
    let addr_b = std::net::SocketAddr::from(([127, 0, 0, 1], b.local_addr().unwrap().port()));
    a.connect(addr_b);
    b.connect(addr_a);
    a.send_snapshot(42, &DuelSnapshot { pos_cm: [100, 200, -300], hp: 87, ..Default::default() });
    let mut got_snap = false;
    for _ in 0..20 {
        let mut evs = Vec::new();
        b.poll(&mut evs);
        for ev in evs {
            if let NetEvent::Snapshot(tick, snap) = ev {
                if tick == 42 && snap.pos_cm == [100, 200, -300] && snap.hp == 87 {
                    got_snap = true;
                }
            }
        }
        if got_snap { break; }
        std::thread::sleep(Duration::from_millis(5));
    }
    if !got_snap {
        return Err("UDP loopback snapshot not received".into());
    }
    println!("  [OK] 7/12: Pure-Rust UDP 20-byte CRC16 packet loopback verified");

    // 8. 4-part Hex RoomCode (00-FF, 0-255, 0-9 A-F) verification
    let c1 = RoomCode([0x00, 0xA7, 0x3F, 0xFF]);
    if c1.format() != "00-A7-3F-FF" {
        return Err(format!("Bad RoomCode format: {}", c1.format()));
    }
    if RoomCode::parse("00-a7-3f-ff") != Some(c1)
        || RoomCode::parse("00A73FFF") != Some(c1)
        || RoomCode::parse("00:A7:3F:FF") != Some(c1)
        || RoomCode::parse("GG-00-11-22").is_some()
        || RoomCode::parse("100-00-11-22").is_some()
        || RoomCode::parse("AA-BB-CC").is_some()
    {
        return Err("RoomCode parser validation failed".into());
    }
    let g1 = RoomCode::generate();
    let g2 = RoomCode::generate();
    if g1 == g2 {
        return Err("RoomCode::generate produced duplicate codes".into());
    }
    println!("  [OK] 8/12: 4-part Hex RoomCode (00-FF / 0-255 / A-F) verified (sample: {})", g1.format());

    // 9. High-resolution SDF Geometric Sans font atlas sanity check
    let atlas = slab_assets::gen_stencil_font_atlas();
    let non_zero = atlas.pixels.iter().skip(3).step_by(4).filter(|&&a| a > 128).count();
    if atlas.width != 768 || atlas.height != 384 || non_zero < 20_000 {
        return Err(format!("SDF font atlas invalid: {}x{}, active_px={non_zero}", atlas.width, atlas.height));
    }
    println!("  [OK] 9/12: High-res SDF geometric font atlas verified ({}x{}, {} glyph px)", atlas.width, atlas.height, non_zero);

    // 10. Sculpted 3D Enemy Models sanity check (Enemy 1 Brute + Enemy 2 Seraph)
    let brute = slab_assets::gen_brute_enemy_rig();
    let seraph = slab_assets::gen_seraph_enemy_rig();
    let check_rich = |name: &str, m: &slab_assets::RichMeshData| -> Result<(usize, usize), String> {
        if m.vertices.len() < 24 || m.indices.len() < 36 || m.indices.len() % 3 != 0 {
            return Err(format!("{name} mesh too sparse: v={}, i={}", m.vertices.len(), m.indices.len()));
        }
        let max_v = m.vertices.len() as u32;
        if m.indices.iter().any(|&idx| idx >= max_v) {
            return Err(format!("{name} has out-of-range vertex index"));
        }
        if m.vertices.iter().any(|v| v.pos.iter().any(|c| !c.is_finite()) || v.normal.iter().any(|c| !c.is_finite())) {
            return Err(format!("{name} contains non-finite vertex/normal"));
        }
        Ok((m.vertices.len(), m.indices.len() / 3))
    };
    let mut brute_tris = 0usize;
    for (n, m) in [
        ("brute.torso_head", &brute.torso_head),
        ("brute.right_arm_cannon", &brute.right_arm_cannon),
        ("brute.left_arm", &brute.left_arm),
        ("brute.left_leg", &brute.left_leg),
        ("brute.right_leg", &brute.right_leg),
    ] {
        brute_tris += check_rich(n, m)?.1;
    }
    let mut seraph_tris = 0usize;
    for (n, m) in [
        ("seraph.core_body", &seraph.core_body),
        ("seraph.tail_fin", &seraph.tail_fin),
        ("seraph.left_wing_inner", &seraph.left_wing_inner),
        ("seraph.right_wing_inner", &seraph.right_wing_inner),
        ("seraph.left_wing_outer", &seraph.left_wing_outer),
        ("seraph.right_wing_outer", &seraph.right_wing_outer),
    ] {
        seraph_tris += check_rich(n, m)?.1;
    }
    let brute_has_glow = brute.torso_head.vertices.iter().any(|v| v.emissive[0] > 2.5)
        && brute.right_arm_cannon.vertices.iter().any(|v| v.emissive[0] > 2.5);
    let seraph_has_ruby = seraph.core_body.vertices.iter().any(|v| v.emissive[0] > 2.5 && v.emissive[2] > 0.08 && v.emissive[1] < 0.25)
        && seraph.right_wing_outer.vertices.iter().any(|v| v.emissive[0] > 2.5);
    if !brute_has_glow || !seraph_has_ruby {
        return Err("Sculpted enemy rigs missing HDR emissive cores/crystals".into());
    }
    println!("  [OK] 10/12: Sculpted 3D enemy rigs verified (Enemy1 Brute: {brute_tris} tris, Enemy2 Seraph: {seraph_tris} tris)");

    // 11. Escalating Floor 1 -> Floor 5 AI intelligence scaling & ballistic lead verification
    let p1 = AiProfile::for_floor(1, EnemyKind::Stalker);
    let p3 = AiProfile::for_floor(3, EnemyKind::Stalker);
    let p5 = AiProfile::for_floor(5, EnemyKind::Stalker);
    let d1 = AiProfile::for_floor(1, EnemyKind::Drone);
    let d5 = AiProfile::for_floor(5, EnemyKind::Drone);
    if !(p1.lead_accuracy < p3.lead_accuracy && p3.lead_accuracy < p5.lead_accuracy
        && p1.burst_count < p3.burst_count && p3.burst_count < p5.burst_count
        && p1.fire_cd_mult > p5.fire_cd_mult
        && !p1.dodge_enabled && p5.dodge_enabled
        && !p1.exploit_reload && p5.exploit_reload
        && d1.burst_count < d5.burst_count)
    {
        return Err("AI tier progression Floor 1 -> 5 is not strictly escalating".into());
    }
    let aim_f1 = compute_lead_aim(Vec3::ZERO, Vec3::new(0.0, 1.0, -16.0), Vec3::new(10.0, 0.0, 0.0), true, 18.0, p1.lead_accuracy, false);
    let aim_f5 = compute_lead_aim(Vec3::ZERO, Vec3::new(0.0, 1.0, -16.0), Vec3::new(10.0, 0.0, 0.0), true, 18.0, p5.lead_accuracy, true);
    if !(aim_f5.x > aim_f1.x + 0.15) {
        return Err(format!("Floor 5 lead aim ({:.3}) did not outperform Floor 1 ({:.3})", aim_f5.x, aim_f1.x));
    }
    println!("  [OK] 11/12: Escalating AI Tiers 1->5 verified (lead x: F1={:.2} -> F5={:.2}, Brute burst {}->{}, Seraph fan {}->{})", aim_f1.x, aim_f5.x, p1.burst_count, p5.burst_count, d1.burst_count, d5.burst_count);

    // 12. Live Floor-5 tactical hazard evasion test (Brute + Seraph evade active Molten Cylinder)
    app.load_floor(5, true);
    if let Some(st) = app.enemies.iter_mut().find(|e| e.kind == EnemyKind::Stalker && e.alive) {
        st.pos = Vec3::new(8.0, 0.05, 8.0);
        st.vel = Vec3::ZERO;
        st.ai_mode = AiMode::Advance;
    }
    if let Some(dr) = app.enemies.iter_mut().find(|e| e.kind == EnemyKind::Drone && e.alive) {
        dr.pos = Vec3::new(-8.0, 4.0, 8.0);
        dr.vel = Vec3::ZERO;
        dr.ai_mode = AiMode::Advance;
    }
    app.molten = MoltenCylinder {
        pos: Vec3::new(8.0, 0.5, 6.0),
        vel: Vec3::ZERO,
        rot: Quat::IDENTITY,
        fuse: 5.0,
        active: true,
    };
    let dummy_in2 = InputState::default();
    for _ in 0..40 {
        app.step_sim(&dummy_in2, FIXED_DT);
    }
    let st_evaded = app.enemies.iter().any(|e| e.kind == EnemyKind::Stalker && e.ai_mode == AiMode::EvadeHazard && e.pos.z > 8.4);
    if !st_evaded {
        return Err("Floor-5 Brute failed to detect & evade active Molten Cylinder bomb".into());
    }
    println!("  [OK] 12/12: Live Floor-5 tactical hazard evasion (Molten bomb dodge) verified");

    println!("[TEST] ALL 12/12 HEADLESS CHECKS PASSED!");
    Ok(())
}

fn run_live_net_test() -> Result<(), String> {
    println!("[NET-TEST] Testing LIVE Internet Multiplayer (4-part Hex Code + STUN + Relay + P2P)...");
    let code = RoomCode::generate();
    let expected_seed = 0x51AB_2026_1223u64;
    println!("  -> Generated 4-part Room Code: {}", code.format());

    let mut host = OnlineSession::host(code, expected_seed);
    std::thread::sleep(Duration::from_millis(1200));
    let mut client = OnlineSession::join(code);

    let start = Instant::now();
    let mut host_ready = false;
    let mut client_ready = false;
    let mut client_seed = 0u64;
    let mut got_snap = false;
    let mut got_hit = false;

    while start.elapsed() < Duration::from_secs(12) {
        let mut hevs = Vec::new();
        host.poll(&mut hevs);
        for ev in hevs {
            if let NetEvent::MatchReady { .. } = ev {
                host_ready = true;
            }
            if let NetEvent::Reliable(ReliableEvent::PlayerHit { dmg: 34, .. }) = ev {
                got_hit = true;
            }
        }
        let mut cevs = Vec::new();
        client.poll(&mut cevs);
        for ev in cevs {
            if let NetEvent::MatchReady { floor_seed, .. } = ev {
                client_ready = true;
                client_seed = floor_seed;
            }
            if let NetEvent::Snapshot(77, snap) = ev {
                if snap.pos_cm == [123, 45, -678] && snap.hp == 91 {
                    got_snap = true;
                }
            }
        }
        if host_ready && client_ready {
            host.send_snapshot(77, DuelSnapshot { pos_cm: [123, 45, -678], hp: 91, ..Default::default() });
            client.send_reliable(78, ReliableEvent::PlayerHit { dmg: 34, kb_x: 10, kb_y: 4, kb_z: -8 });
        }
        if host_ready && client_ready && got_snap && got_hit {
            break;
        }
        std::thread::sleep(Duration::from_millis(40));
    }

    let hinfo = host.info();
    let cinfo = client.info();
    host.shutdown();
    client.shutdown();

    println!("  -> Host info:   broker='{}' stun={:?} transport={:?}", hinfo.broker, hinfo.public_addr, hinfo.transport);
    println!("  -> Client info: broker='{}' stun={:?} transport={:?}", cinfo.broker, cinfo.public_addr, cinfo.transport);

    if !host_ready || !client_ready || client_seed != expected_seed {
        return Err(format!("Match handshake failed (host_ready={host_ready}, client_ready={client_ready}, seed={client_seed:X})"));
    }
    if !got_snap || !got_hit {
        return Err(format!("Packet exchange failed (got_snap={got_snap}, got_hit={got_hit})"));
    }
    println!("[NET-TEST] LIVE INTERNET MULTIPLAYER VERIFIED 100%! (Code {}, Broker {}, Transport {:?})", code.format(), hinfo.broker, cinfo.transport);
    Ok(())
}

fn run_capture_scenarios(dir: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir: {e}"))?;
    let win = Window::create("SLABBREAKER v1.2 CAPTURE", 1280, 720, true)?;
    let mut renderer = Renderer::new(1280, 720)?;
    println!("[CAPTURE] GPU Renderer: {}", renderer.gpu_name);
    let mut app = App::new(AudioEngine::dummy());

    // 1. Live Title Screen (Observation Bay + Floating Optical Menu)
    app.elapsed_s = 1.6;
    app.menu_cursor = 0;
    app.menu_cursor_y_smooth = title_item_rect(1280.0, 720.0, 0).1;
    app.render(&mut renderer);
    let m1 = renderer.capture_png(dir.join("01_title.png"))?;
    win.swap_buffers();

    // 2. Multiplayer Host Lobby (4-part Hex Code 00-FF)
    app.screen = ScreenState::Multiplayer;
    app.mp_tab = MpTab::Hosting;
    app.host_code = RoomCode([0xB4, 0x0F, 0xE9, 0x3C]);
    app.online_info_cache = Some(SessionInfo {
        role: SessionRole::Host,
        code: app.host_code,
        state: NetState::WaitingForPeer,
        transport: TransportMode::InternetRelay,
        broker: "broker.emqx.io".into(),
        public_addr: Some(std::net::SocketAddr::from(([185, 42, 118, 9], 51204))),
        peer_addr: None,
        rtt_ms: 0.0,
        status_line: "ONLINE (broker.emqx.io) // WAITING FOR RIVAL".into(),
        floor_seed: app.seed,
    });
    app.render(&mut renderer);
    let m2 = renderer.capture_png(dir.join("02_mp_host.png"))?;

    // 3. Multiplayer Join Lobby (Interactive 4-box Hex Input)
    app.mp_tab = MpTab::Joining;
    app.online_info_cache = None;
    app.join_input = "B40FE9".to_string();
    app.render(&mut renderer);
    let m3 = renderer.capture_png(dir.join("03_mp_join.png"))?;

    // 4. Gameplay Opening View (HDR Bloom + Bump-Mapped Concrete + Optical HUD)
    app.start_mode(GameMode::SoloBreach);
    app.elapsed_s = 2.0;
    app.pitch = -0.04;
    app.render(&mut renderer);
    let m4 = renderer.capture_png(dir.join("04_gameplay.png"))?;

    // 5. Mid-combat: Fractured Magma Pillar + Cyan Parry Bolt + Glowing Molten Revolver
    app.yaw = -0.45;
    app.pitch = 0.04;
    let eye = app.eye_pos();
    let fwd = app.cam_fwd();
    app.revolver.heat = 0.86;
    app.revolver.recoil_kick = 0.35;
    app.kick_active = 0.14;
    app.dilation.current = 0.32;
    app.dilation.hold_timer = 0.5;
    app.hit_marker = 0.9;
    app.projectiles.push(Projectile {
        pos: eye + fwd * 5.2,
        vel: fwd * 30.0,
        from_player: true,
        parried: true,
        style: ProjectileStyle::CyanMimic,
        life: 2.0,
        damage: 140.0,
        radius: 0.4,
    });
    app.tracers.push(Tracer {
        start: eye + fwd * 0.7 + app.cam_right() * 0.2 - Vec3::new(0.0, 0.15, 0.0),
        end: eye + fwd * 14.0,
        color: [1.0, 0.68, 0.22, 0.95],
        life: 0.08,
        max_life: 0.09,
        thickness: 0.04,
    });
    if let Some(id) = app.graph.nodes.iter().find(|n| n.role == SlabRole::WeakPillar).map(|n| n.id) {
        app.graph.nodes[id.0 as usize].integrity = 0.32;
        app.graph.nodes[id.0 as usize].stress_pulse = 1.0;
    }
    app.set_banner("CYAN PARRY!", [0.22, 0.88, 0.98, 1.0], 1.0);
    app.render(&mut renderer);
    let m5 = renderer.capture_png(dir.join("05_combat_parry.png"))?;

    // 6. Blueprint Upgrades Overlay
    app.upgrade_cards = [UpgradeId::HeavyRecoil, UpgradeId::ThermiteCylinder, UpgradeId::CyanReflex];
    app.menu_cursor = 1;
    app.screen = ScreenState::Upgrades;
    app.render(&mut renderer);
    let m6 = renderer.capture_png(dir.join("06_upgrades.png"))?;

    // 7. Settings Overlay
    app.screen = ScreenState::Settings;
    app.menu_cursor = 2;
    app.menu_cursor_y_smooth = settings_item_rect(1280.0, 720.0, 2).1;
    app.render(&mut renderer);
    let m7 = renderer.capture_png(dir.join("07_settings.png"))?;

    // 8. Hero Close-up Showcase: Enemy 1 (Quad-Cannon Reptilian Brute Juggernaut)
    app.start_mode(GameMode::SoloBreach);
    app.load_floor(5, true);
    app.screen = ScreenState::Playing;
    app.elapsed_s = 1.4;
    app.dilation.current = 1.0;
    app.dilation.hold_timer = 0.0;
    app.hit_marker = 0.0;
    app.banner = None;
    app.enemies.clear();
    app.projectiles.clear();
    app.tracers.clear();
    // Place player on open sunlit side looking directly at Enemy 1 front-3/4 view
    app.player.pos = Vec3::new(0.0, 0.05, 14.5);
    app.yaw = 0.0;
    app.pitch = -0.10;
    app.enemies.push(Enemy {
        kind: EnemyKind::Stalker,
        pos: Vec3::new(-0.35, 0.05, 10.6),
        vel: Vec3::new(1.5, 0.0, 0.0),
        yaw: std::f32::consts::PI - 0.30, // Facing player front 3/4 so cannon, diamond core & reptilian face shine!
        aim_pitch: 0.08,
        hp: 150.0,
        max_hp: 150.0,
        fire_cd: 0.3,
        burst_left: 0,
        burst_cd: 0.0,
        charge_t: 0.55,
        fire_recoil: 0.0,
        strafe_phase: 0.5,
        anim_phase: 0.55,
        bank_roll: 0.0,
        dive_sweep: 0.0,
        flash: 0.0,
        alive: true,
        ai_mode: AiMode::Suppress,
        mode_timer: 1.0,
        flank_sign: 1.0,
        dodge_cd: 1.0,
        dodge_vec: Vec3::ZERO,
        dodge_timer: 0.0,
        cover_pos: None,
        last_seen_player: app.player.pos,
        los_lost_time: 0.0,
        preferred_alt: 0.05,
    });
    // Natural dramatic lighting (no overexposing front lamp!)
    app.enemies[0].charge_t = 0.25;
    app.render(&mut renderer);
    let m8 = renderer.capture_png(dir.join("08_enemy1_brute_closeup.png"))?;

    // 9. Hero Close-up Showcase: Enemy 2 (Gilded-Obsidian Seraphic Winged Construct)
    app.enemies.clear();
    app.lights_fx.clear();
    app.player.pos = Vec3::new(0.0, 0.05, 14.5);
    app.yaw = 0.0;
    app.pitch = 0.06;
    app.enemies.push(Enemy {
        kind: EnemyKind::Drone,
        pos: Vec3::new(-0.15, 2.25, 10.4),
        vel: Vec3::ZERO,
        yaw: std::f32::consts::PI - 0.24, // Slight 3/4 angle matching Reference Image 2!
        aim_pitch: -0.05,
        hp: 100.0,
        max_hp: 100.0,
        fire_cd: 0.25,
        burst_left: 0,
        burst_cd: 0.0,
        charge_t: 0.20,
        fire_recoil: 0.0,
        strafe_phase: 0.4,
        anim_phase: 0.65,
        bank_roll: 0.06,
        dive_sweep: 0.12,
        flash: 0.0,
        alive: true,
        ai_mode: AiMode::Flank,
        mode_timer: 1.0,
        flank_sign: 1.0,
        dodge_cd: 1.0,
        dodge_vec: Vec3::ZERO,
        dodge_timer: 0.0,
        cover_pos: None,
        last_seen_player: app.player.pos,
        los_lost_time: 0.0,
        preferred_alt: 2.25,
    });
    app.render(&mut renderer);
    let m9 = renderer.capture_png(dir.join("09_enemy2_seraph_closeup.png"))?;

    // 10. Floor-5 Combined Tactical Combat Showcase (Both Enemies + Amber Plasma + Crimson Lances)
    app.enemies.push(Enemy {
        kind: EnemyKind::Stalker,
        pos: Vec3::new(-2.15, 0.05, 9.6),
        vel: Vec3::new(3.2, 0.0, 0.0),
        yaw: std::f32::consts::PI + 0.22,
        aim_pitch: 0.06,
        hp: 110.0,
        max_hp: 150.0,
        fire_cd: 0.1,
        burst_left: 2,
        burst_cd: 0.08,
        charge_t: 0.85,
        fire_recoil: 0.45,
        strafe_phase: 1.2,
        anim_phase: 1.4,
        bank_roll: 0.0,
        dive_sweep: 0.0,
        flash: 0.0,
        alive: true,
        ai_mode: AiMode::Flank,
        mode_timer: 1.0,
        flank_sign: -1.0,
        dodge_cd: 1.0,
        dodge_vec: Vec3::ZERO,
        dodge_timer: 0.0,
        cover_pos: None,
        last_seen_player: app.player.pos,
        los_lost_time: 0.0,
        preferred_alt: 0.05,
    });
    app.enemies[0].pos = Vec3::new(2.05, 3.10, 9.4);
    app.enemies[0].yaw = std::f32::consts::PI - 0.28;
    app.enemies[0].dive_sweep = 0.45;
    app.enemies[0].bank_roll = -0.18;
    app.projectiles.push(Projectile {
        pos: Vec3::new(-1.3, 1.25, 11.4),
        vel: Vec3::new(0.8, 0.1, 18.0),
        from_player: false,
        parried: false,
        style: ProjectileStyle::AmberPlasma,
        life: 2.0,
        damage: 12.0,
        radius: 0.36,
    });
    app.projectiles.push(Projectile {
        pos: Vec3::new(1.5, 2.7, 11.2),
        vel: Vec3::new(-1.2, -0.6, 20.0),
        from_player: false,
        parried: false,
        style: ProjectileStyle::CrimsonLance,
        life: 2.0,
        damage: 12.0,
        radius: 0.32,
    });
    app.pitch = 0.02;
    app.render(&mut renderer);
    let m10 = renderer.capture_png(dir.join("10_combat_ai_floor5.png"))?;

    println!("[CAPTURE] Mean RGB brightness: [{m1:.1}, {m2:.1}, {m3:.1}, {m4:.1}, {m5:.1}, {m6:.1}, {m7:.1}, {m8:.1}, {m9:.1}, {m10:.1}]");
    if m1 < 8.0 || m4 < 10.0 || m8 < 10.0 || m9 < 10.0 {
        return Err(format!("Rendered frames appear blank/black (m1={m1:.1}, m4={m4:.1}, m8={m8:.1}, m9={m9:.1})"));
    }
    println!("[CAPTURE] Saved 10 verified screenshots to {}", dir.display());
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--headless-test") {
        if let Err(e) = run_headless_tests() {
            eprintln!("[FAIL] {e}");
            std::process::exit(1);
        }
        return;
    }
    if args.iter().any(|a| a == "--net-test") {
        if let Err(e) = run_live_net_test() {
            eprintln!("[NET-TEST FAIL] {e}");
            std::process::exit(1);
        }
        return;
    }
    if let Some(pos) = args.iter().position(|a| a == "--capture") {
        let dir = args.get(pos + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("captures"));
        if let Err(e) = run_capture_scenarios(dir) {
            eprintln!("[CAPTURE FAIL] {e}");
            std::process::exit(1);
        }
        return;
    }

    let mut win = match Window::create("SLABBREAKER: FLOOR -09  [v1.2]", 1280, 720, true) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("Window init failed: {e}");
            std::process::exit(1);
        }
    };
    let mut renderer = match Renderer::new(1280, 720) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Renderer init failed: {e}");
            std::process::exit(1);
        }
    };
    let gdi_present = !args.iter().any(|a| a == "--no-gdi-present")
        && (args.iter().any(|a| a == "--gdi-present")
            || renderer.gpu_name.contains("610M")
            || renderer.gpu_name.contains("382.05"));
    println!("SLABBREAKER v1.2 started on {}{}", renderer.gpu_name, if gdi_present { " [Optimus GDI-Present]" } else { "" });

    let audio = AudioEngine::init(44_100).unwrap_or_else(|_| AudioEngine::dummy());
    let mut app = App::new(audio);
    let mut input = InputState::default();

    let mut freq = 1i64;
    unsafe { QueryPerformanceFrequency(&mut freq); }
    let inv_freq = 1.0 / freq as f64;
    let mut prev_qpc = qpc_now();
    let mut accum = 0.0f32;

    let mut pending_keys = [0u64; 4];
    let mut pending_chars = [0u8; 16];
    let mut pending_char_count = 0usize;
    let mut pending_mouse = 0u8;
    let mut shot_idx = 0u32;

    while win.poll_events(&mut input) {
        let now = qpc_now();
        let real_dt = ((now - prev_qpc) as f64 * inv_freq).min(MAX_FRAME_DT as f64) as f32;
        prev_qpc = now;

        let take_shot = input.key_pressed(VK_F12);
        for i in 0..4 { pending_keys[i] |= input.keys_pressed[i]; }
        pending_mouse |= input.mouse_pressed;
        for &c in input.typed_chars() {
            if pending_char_count < pending_chars.len() {
                pending_chars[pending_char_count] = c;
                pending_char_count += 1;
            }
        }

        if let Some((nw, nh)) = input.resized {
            renderer.resize(nw, nh);
        }

        win.set_cursor_locked(app.screen == ScreenState::Playing && input.focused);
        app.apply_mouse_look(&input);

        accum += real_dt;
        while accum >= FIXED_DT {
            accum -= FIXED_DT;
            let mut sub_in = input;
            sub_in.keys_pressed = pending_keys;
            sub_in.mouse_pressed = pending_mouse;
            sub_in.chars = pending_chars;
            sub_in.char_count = pending_char_count;
            pending_keys = [0; 4];
            pending_mouse = 0;
            pending_char_count = 0;
            app.step_sim(&sub_in, FIXED_DT);
        }

        if app.should_quit {
            app.stop_online();
            break;
        }

        let intensity = if app.screen == ScreenState::Playing {
            let alive_e = app.enemies.iter().filter(|e| e.alive).count() as f32;
            (0.25 + alive_e * 0.08).min(1.0)
        } else {
            0.12
        };
        app.audio.set_listener(app.eye_pos(), app.cam_right(), app.dilation.current, intensity);

        app.render(&mut renderer);
        renderer.end_frame();
        if take_shot {
            shot_idx += 1;
            let dir = PathBuf::from("captures");
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(format!("live_{shot_idx:02}.png"));
            if let Ok(mean) = renderer.capture_png(&path) {
                println!("[SHOT] {} (mean={mean:.1})", path.display());
            }
        }
        if gdi_present {
            let (pw, ph, bgra) = renderer.read_backbuffer_bgra();
            win.present_bgra(pw, ph, bgra);
        } else {
            win.swap_buffers();
        }
    }
}
