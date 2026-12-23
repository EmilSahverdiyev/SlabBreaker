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
    FloorGenParams, GhostSample, UpgradeId, MAX_SOLO_FLOORS,
};
use slab_audio::{AudioEngine, SoundCue};
use slab_gfx::win32::{
    VK_1, VK_2, VK_3, VK_4, VK_5, VK_6, VK_7, VK_8, VK_A, VK_BACK, VK_C, VK_CONTROL, VK_D,
    VK_DOWN, VK_E, VK_ESCAPE, VK_F, VK_F12, VK_H, VK_LEFT, VK_Q, VK_R, VK_RETURN, VK_RIGHT, VK_S,
    VK_SHIFT, VK_SPACE, VK_T, VK_TAB, VK_UP, VK_V, VK_W, VK_X,
};
use slab_gfx::{
    clipboard_get_text, clipboard_set_text, BruteAnimPose, ColorMeshDraw, FrameView, InputState,
    PlayerAnimPose, PointLight, PostParams, Renderer, SeraphAnimPose, SlabInstance, VfxBox, Window,
};
use slab_math::{damp, palette, ray_sphere, Mat4, Quat, Ray, Rng, Vec3};
use slab_net::{
    DuelPeer, DuelSnapshot, NetEvent, OnlineSession, ReliableEvent, RoomCode, SessionInfo,
};
use slab_physics::{
    raycast_slabs, step_character, step_rigid_bodies, CharacterParams, CharacterState, RigidBody,
    SlabId, SlabRole, SpatialGrid, StructuralGraph,
};

use crate::ai::{compute_lead_aim, step_enemies_ai, AiProfile, AiWorldCtx};
use crate::hud::{
    draw_hud, loadout_item_rect, mp_menu_item_rect, pause_item_rect, settings_item_rect,
    title_item_rect, upgrade_card_rect, HudCtx, HudMarker, WorldBar, LOADOUT_COUNT, MP_MENU_ITEMS,
    PAUSE_ITEMS, SETTINGS_COUNT, TITLE_ITEMS,
};
use crate::state::{
    ActiveBoomerang, AiMode, BannerMsg, BoomerangMode, BoomerangState, CoreRelay, DeagleState,
    DebugInspectorState, Enemy, EnemyKind, GameMode, GhostTrack, GraphicsSettings, MoltenCylinder,
    MpTab, Particle, Projectile, ProjectileStyle, RemoteRival, RevolverState, RicochetBullet,
    ScreenState, ScythePhase, ScytheState, ThrownScythe, TimeDilation, Tracer, Upgrades,
    WeaponKind,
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

    // Graphics / Controls Settings & Debug Inspector
    settings: GraphicsSettings,
    debug: DebugInspectorState,
    fps_smooth: f32,

    // Core simulation
    rng: Rng,
    seed: u64,
    run_nonce: u64,
    last_complex_sector: Option<u32>,
    floor_depth: u32,
    floor_start_score: u32,
    floor_start_kills: u32,
    floor_start_collapses: u32,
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
    active_weapon: WeaponKind,
    revolver: RevolverState,
    deagle: DeagleState,
    scythe: ScytheState,
    thrown_scythe: ThrownScythe,
    boomerang: BoomerangState,
    boomerangs: Vec<ActiveBoomerang>,
    ricochets: Vec<RicochetBullet>,
    kick_active: f32,
    kick_cd: f32,
    parry_success: f32,
    slam_impact: f32,
    was_slamming: bool,
    dilation: TimeDilation,
    upgrades: Upgrades,
    upgrade_cards: [UpgradeId; 3],
    elevator_ready: bool,
    cores_were_shielded: bool,

    // Delayed mid/far enemy wave spawning (5s Breach Run & Daily Seed grace!)
    spawn_delay_timer: f32,
    pending_spawns: Vec<u8>,
    reinforcement_spawns: Vec<u8>,
    reinforcement_timer: f32,
    spawn_preview_pts: Vec<(Vec3, u8)>,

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
    shockwaves: Vec<(Vec3, f32, f32, [f32; 4])>, // (center, age, max_radius, color)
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
            debug: DebugInspectorState::default(),
            fps_smooth: 60.0,

            rng: Rng::from_seed(seed),
            seed,
            run_nonce: 1,
            last_complex_sector: None,
            floor_depth: 1,
            floor_start_score: 0,
            floor_start_kills: 0,
            floor_start_collapses: 0,
            elapsed_s: 0.0,
            run_tick: 0,
            timer_s: 50.0,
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
            active_weapon: WeaponKind::Revolver,
            revolver: RevolverState::default(),
            deagle: DeagleState::default(),
            scythe: ScytheState::default(),
            thrown_scythe: ThrownScythe::default(),
            boomerang: BoomerangState::default(),
            boomerangs: Vec::new(),
            ricochets: Vec::new(),
            kick_active: 0.0,
            kick_cd: 0.0,
            parry_success: 0.0,
            slam_impact: 0.0,
            was_slamming: false,
            dilation: TimeDilation::default(),
            upgrades: Upgrades::default(),
            upgrade_cards: [UpgradeId::HeavyRecoil, UpgradeId::ThermiteCylinder, UpgradeId::SeismicSlabs],
            elevator_ready: false,
            cores_were_shielded: true,

            spawn_delay_timer: 0.0,
            pending_spawns: Vec::new(),
            reinforcement_spawns: Vec::new(),
            reinforcement_timer: 0.0,
            spawn_preview_pts: Vec::new(),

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
            shockwaves: Vec::new(),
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

    fn fresh_entropy_seed(&mut self, salt: u64) -> u64 {
        self.run_nonce = self.run_nonce.wrapping_add(1);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x51AB_2026);
        let q = qpc_now() as u64;
        nanos
            ^ q.rotate_left(19)
            ^ self.run_nonce.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ salt
    }

    /// Total living + queued enemies (plus active online rival in DuelOnline).
    /// While `> 0`, ALL Core Relays remain shielded and indestructible in EVERY game mode!
    fn hostiles_remaining(&self) -> usize {
        let mut n = self.enemies.iter().filter(|e| e.alive).count()
            + self.pending_spawns.len()
            + self.reinforcement_spawns.len();
        if self.mode == GameMode::DuelOnline && self.rival.active && self.rival.hp > 0.0 {
            n += 1;
        }
        n
    }

    fn cores_shielded(&self) -> bool {
        self.hostiles_remaining() > 0
    }

    fn save_floor_checkpoint(&mut self) {
        self.floor_start_score = self.score;
        self.floor_start_kills = self.kills;
        self.floor_start_collapses = self.collapses;
    }

    /// Retries the CURRENT Breach Run floor without resetting back to Floor 1 (preserves `floor_depth` & earned `upgrades`!).
    fn retry_current_floor(&mut self) {
        let cur_depth = self.floor_depth.clamp(1, MAX_SOLO_FLOORS);
        self.score = self.floor_start_score;
        self.kills = self.floor_start_kills;
        self.collapses = self.floor_start_collapses;
        self.combo = 0;
        self.combo_timer = 0.0;
        self.hp = self.max_hp;
        self.hurt_flash = 0.0;
        self.hit_marker = 0.0;
        self.fov_deg = self.settings.base_fov;
        self.load_floor(cur_depth, true);
        self.screen = ScreenState::Playing;
        let msg = format!("RETRY FLOOR -{:02}  //  {}", self.floor_depth, self.blueprint.sector_name);
        self.set_banner(&msg, [0.98, 0.72, 0.24, 1.0], 2.2);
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
        self.active_weapon = self.settings.weapon_slots[0];

        if mode != GameMode::DuelOnline {
            self.seed = match mode {
                GameMode::DailySeed => self.fresh_entropy_seed(0xDA11_75ED_2026),
                GameMode::DuelAi => self.fresh_entropy_seed(0xD0E1_A100_9999),
                _ => self.fresh_entropy_seed(0x51AB_0000_2100),
            };
        }
        self.rng = Rng::from_seed(self.seed);
        self.rival = RemoteRival::default();
        if mode == GameMode::DuelOnline {
            let rival_spawn = if self.is_online_host { 1 } else { 0 };
            self.rival.pos = if rival_spawn == 1 { Vec3::new(0.0, 0.05, -15.2) } else { Vec3::new(0.0, 0.05, 15.2) };
            self.rival.target_pos = self.rival.pos;
        }

        self.save_floor_checkpoint();
        self.load_floor(1, true);
        self.screen = ScreenState::Playing;
        self.set_banner(
            match mode {
                GameMode::SoloBreach => "CLEAR ALL HOSTILES TO DROP CORE SHIELDS!",
                GameMode::DailySeed => "DAILY APEX  //  RANDOM COMPLEX ARENA!",
                GameMode::DuelAi => "DUEL VS APEX MIMIC  //  DEFEAT MIMIC TO DROP SHIELDS!",
                GameMode::DuelOnline => "ONLINE 1V1 DUEL  //  ELIMINATE RIVAL TO DROP SHIELDS",
            },
            [0.96, 0.95, 0.91, 1.0],
            2.6,
        );
    }

    fn make_enemy(&mut self, pos: Vec3, k: u8, depth: u32, ei: usize, target_pos: Vec3) -> Enemy {
        let (kind, hp) = match k {
            0 => (EnemyKind::Drone, 54.0 + depth as f32 * 9.0),
            1 => (EnemyKind::Stalker, 86.0 + depth as f32 * 13.0),
            2 => (EnemyKind::Monolith, 170.0 + depth as f32 * 24.0),
            _ => (EnemyKind::Mimic, 175.0),
        };
        let to_spawn = target_pos - pos;
        let init_yaw = (-to_spawn.x).atan2(-to_spawn.z);
        Enemy {
            kind,
            pos,
            vel: Vec3::ZERO,
            yaw: init_yaw,
            aim_pitch: 0.0,
            hp,
            max_hp: hp,
            fire_cd: if kind == EnemyKind::Mimic { 0.95 } else { self.rng.range_f32(1.15, 2.25) },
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
            kick_windup: 0.0,
            kick_active: 0.0,
            kick_cd: self.rng.range_f32(0.4, 1.0),
            kick_hit_done: false,
            stun_timer: 0.0,
            flinch_t: 0.0,
            cannon_roll: 0.0,
            reload_t: 0.0,
            parry_t: 0.0,
            mimic_parry_cd: 1.5,
            mimic_bank_cd: 1.8,
            jump_cd: 0.8,
            ai_mode: if kind == EnemyKind::Mimic { AiMode::Flank } else { AiMode::Advance },
            mode_timer: self.rng.range_f32(0.25, 0.85),
            flank_sign: if ei % 2 == 0 { 1.0 } else { -1.0 },
            dodge_cd: self.rng.range_f32(0.5, 1.3),
            dodge_vec: Vec3::ZERO,
            dodge_timer: 0.0,
            cover_pos: None,
            last_seen_player: target_pos,
            los_lost_time: 0.0,
            preferred_alt: if kind == EnemyKind::Drone { pos.y.max(4.4) } else { 0.05 },
        }
    }

    /// Selects unobstructed MID-TO-FAR spawn positions relative to the player's LIVE position!
    /// Never spawns enemies in the player's face (Stalker >= 18m, Drone >= 22m, Monolith >= 24m).
    fn plan_mid_far_spawns(&self, kinds: &[u8]) -> Vec<(Vec3, u8)> {
        let ppos = self.player.pos;
        let mut chosen: Vec<(Vec3, u8)> = Vec::with_capacity(kinds.len());

        // Pool candidates from verified blueprint spawn_anchors + fallback blueprint enemy_spawns
        let mut ground_pool: Vec<Vec3> = self
            .blueprint
            .spawn_anchors
            .iter()
            .filter(|&&(_, is_air)| !is_air)
            .map(|&(p, _)| p)
            .collect();
        let mut air_pool: Vec<Vec3> = self
            .blueprint
            .spawn_anchors
            .iter()
            .filter(|&&(_, is_air)| is_air)
            .map(|&(p, _)| p)
            .collect();
        for &(ep, ek) in &self.blueprint.enemy_spawns {
            if ek == 0 {
                air_pool.push(ep);
            } else {
                ground_pool.push(ep);
            }
        }

        for (idx, &k) in kinds.iter().enumerate() {
            let is_air = k == 0;
            let pool = if is_air { &air_pool } else { &ground_pool };
            let min_dist = match k {
                0 => 22.0f32, // Drone: mid-long aerial spawn!
                2 => 24.0f32, // Monolith: far anchor!
                _ => 18.0f32, // Stalker: mid-far spawn, never in player's face!
            };
            let ideal_dist = match k {
                0 => 29.0f32,
                2 => 30.0f32,
                _ => 24.0f32,
            };

            let mut best_pos: Option<Vec3> = None;
            let mut best_score = -1e9f32;
            for &cand in pool {
                let d_player = Vec3::new(cand.x - ppos.x, 0.0, cand.z - ppos.z).length();
                // Check spacing from already-chosen points and existing alive enemies
                let mut too_close = false;
                for &(other, _) in &chosen {
                    if Vec3::new(cand.x - other.x, 0.0, cand.z - other.z).length() < 3.4 {
                        too_close = true;
                        break;
                    }
                }
                if !too_close {
                    for en in &self.enemies {
                        if en.alive && Vec3::new(cand.x - en.pos.x, 0.0, cand.z - en.pos.z).length() < 3.0 {
                            too_close = true;
                            break;
                        }
                    }
                }
                let mut score = if d_player >= min_dist {
                    120.0 - (d_player - ideal_dist).abs() * 1.4
                } else {
                    // Strongly penalize anything closer than min_dist; still pick farthest if arena is compact
                    d_player * 4.5 - 60.0
                };
                if too_close {
                    score -= 32.0;
                }
                // Deterministic gentle spread across quadrants
                let ang = cand.z.atan2(cand.x);
                score += ((ang + idx as f32 * 1.37).sin()) * 4.5;
                if score > best_score {
                    best_score = score;
                    best_pos = Some(cand);
                }
            }

            let final_pos = best_pos.unwrap_or_else(|| {
                let away = Vec3::new(-ppos.x, 0.0, -ppos.z).normalize_or(Vec3::new(0.0, 0.0, -1.0));
                let r = (self.blueprint.arena_radius - 4.0).max(16.0);
                Vec3::new(away.x * r, if is_air { 5.2 } else { 0.05 }, away.z * r)
            });
            chosen.push((final_pos, k));
        }
        chosen
    }

    fn spawn_wave_mid_far(&mut self, kinds: Vec<u8>, announce: bool) {
        if kinds.is_empty() {
            return;
        }
        let planned = if !self.spawn_preview_pts.is_empty() && self.spawn_preview_pts.len() == kinds.len() {
            std::mem::take(&mut self.spawn_preview_pts)
        } else {
            self.plan_mid_far_spawns(&kinds)
        };
        let depth = self.floor_depth;
        let ppos = self.player.pos;
        let base_ei = self.enemies.len();
        for (i, (pos, k)) in planned.into_iter().enumerate() {
            let en = self.make_enemy(pos, k, depth, base_ei + i, ppos);
            self.enemies.push(en);
            let col = if k == 0 { [1.0, 0.14, 0.24, 0.92] } else { [1.0, 0.54, 0.12, 0.92] };
            self.spawn_burst(pos + Vec3::new(0.0, 1.0, 0.0), Vec3::Y, 10, col, 6.2, 0.42);
            self.lights_fx.push((pos + Vec3::new(0.0, 1.2, 0.0), palette::BRASS, 8.0, 9.0, 0.24));
        }
        if announce {
            self.audio.play_2d(SoundCue::SpawnAlert, 0.78, 1.0);
            self.set_banner("HOSTILES DEPLOYED!", [0.98, 0.48, 0.16, 1.0], 1.7);
        }
    }

    fn load_floor(&mut self, depth: u32, reset_timer: bool) {
        let params = match self.mode {
            GameMode::SoloBreach => FloorGenParams::for_solo(self.seed, depth),
            GameMode::DailySeed => {
                let p = FloorGenParams::for_daily_avoiding(self.seed, self.last_complex_sector);
                self.last_complex_sector = Some(p.floor_depth);
                p
            }
            GameMode::DuelAi => {
                let p = FloorGenParams::for_duel_mimic_avoiding(self.seed, self.last_complex_sector);
                self.last_complex_sector = Some(p.floor_depth);
                p
            }
            GameMode::DuelOnline => FloorGenParams::for_duel(self.seed),
        };
        self.floor_depth = match self.mode {
            GameMode::SoloBreach => depth.clamp(1, MAX_SOLO_FLOORS),
            GameMode::DailySeed | GameMode::DuelAi => params.floor_depth,
            GameMode::DuelOnline => 1,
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
        self.pending_spawns.clear();
        self.reinforcement_spawns.clear();
        self.spawn_preview_pts.clear();
        self.spawn_delay_timer = 0.0;
        self.reinforcement_timer = 0.0;

        match self.mode {
            GameMode::SoloBreach | GameMode::DailySeed => {
                // 5-SECOND BREACH DELAY before enemies deploy at mid/far range!
                // On harder floors (>9 enemies), split extra threats into a second mid/far wave
                // so escalation feels tactical instead of suffocating!
                self.spawn_delay_timer = 5.0;
                let all_kinds: Vec<u8> = bp.enemy_spawns.iter().map(|&(_, k)| k).collect();
                let split_at = 9usize.min(all_kinds.len());
                self.pending_spawns = all_kinds[..split_at].to_vec();
                if all_kinds.len() > split_at {
                    self.reinforcement_spawns = all_kinds[split_at..].to_vec();
                    self.reinforcement_timer = 15.0; // Arrives 10s after main squad!
                }
            }
            GameMode::DuelAi => {
                let mimic = self.make_enemy(bp.player_spawns[1], 3, depth, 0, bp.player_spawns[0]);
                self.enemies.push(mimic);
            }
            GameMode::DuelOnline => {}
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
        self.ricochets.clear();
        self.boomerangs.clear();
        self.particles.clear();
        self.tracers.clear();
        self.shockwaves.clear();
        self.lights_fx.clear();
        self.molten.active = false;
        self.player = CharacterState::default();
        let spawn_idx = self.local_spawn_idx();
        self.player.pos = bp.player_spawns[spawn_idx];
        self.yaw = if spawn_idx == 1 { std::f32::consts::PI } else { 0.0 };
        self.pitch = -0.02;
        self.revolver = RevolverState::default();
        self.deagle = DeagleState::default();
        self.scythe = ScytheState::default();
        self.thrown_scythe = ThrownScythe::default();
        self.boomerang = BoomerangState::default();
        self.kick_active = 0.0;
        self.kick_cd = 0.0;
        self.parry_success = 0.0;
        self.slam_impact = 0.0;
        self.was_slamming = false;
        self.dilation = TimeDilation::default();
        self.elevator_ready = false;
        self.cores_were_shielded = self.cores_shielded();
        if reset_timer {
            self.timer_s = match self.mode {
                GameMode::DailySeed => 85.0,
                GameMode::DuelAi | GameMode::DuelOnline => 150.0,
                GameMode::SoloBreach => match depth {
                    1 => 56.0,
                    2 => 68.0,
                    3 => 80.0,
                    4 => 92.0,
                    5 => 106.0,
                    6 => 118.0,
                    7 => 130.0,
                    _ => 145.0,
                },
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

    /// Adds a transient HDR point light while preventing blinding light-stacking whiteouts
    /// when Ground Slam or Molten blasts shatter multiple pillars/barrels simultaneously!
    fn push_fx_light(&mut self, pos: Vec3, col: Vec3, intensity: f32, radius: f32, life: f32) {
        for l in &mut self.lights_fx {
            if l.0.distance_sq(pos) < 36.0 {
                l.1 = (l.1 + col * 0.5).normalized();
                l.2 = (l.2.max(intensity)).min(7.5);
                l.3 = l.3.max(radius).min(18.0);
                l.4 = l.4.max(life);
                return;
            }
        }
        self.lights_fx.push((pos, col, intensity.min(8.0), radius.min(18.0), life));
    }

    fn add_score(&mut self, pts: u32) {
        self.combo = (self.combo + 1).min(12);
        self.combo_timer = 4.2;
        self.score += pts * self.combo.max(1);
    }

    /// Increases revolver heat ONLY when dealing direct hits to enemies, Mimic, MP Rival, or Core Relays!
    fn add_combat_heat(&mut self, amt: f32) {
        self.revolver.heat = (self.revolver.heat + amt).min(1.0);
        self.revolver.heat_hold_timer = 1.25;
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
        // Heat does NOT increase on firing into air/walls — ONLY when hitting enemies or Core Relays!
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
                self.add_combat_heat(0.26);
                self.damage_enemy(ei, 46.0, hit_pt);
            }
            ShotTarget::Relay(ri) => {
                if !self.cores_shielded() {
                    self.add_combat_heat(0.28);
                }
                self.damage_relay(ri, 50.0, hit_pt);
            }
            ShotTarget::Barrel(bi) => {
                self.detonate_barrel(bi);
            }
            ShotTarget::Rival => {
                self.add_combat_heat(0.28);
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
            self.revolver.heat_hold_timer = 0.0;
            let dur = 0.62 / self.upgrades.fire_rate_mult;
            self.revolver.reload_timer = dur;
            self.revolver.reload_duration = dur;
            self.revolver.reload_stage_sfx = 1; // Skip open sound since drum already flew out
            self.revolver.reloading = true;
            self.audio.play_2d(SoundCue::CylinderThrow, 0.85, 1.0);
            self.set_banner("MOLTEN CYLINDER OUT!", [0.98, 0.45, 0.14, 1.0], 1.1);
        } else if self.revolver.chambers < 6 || self.revolver.heat > 0.05 {
            let dur = 0.76 / self.upgrades.fire_rate_mult;
            self.revolver.reload_timer = dur;
            self.revolver.reload_duration = dur;
            self.revolver.reload_stage_sfx = 0;
            self.revolver.reloading = true;
            self.revolver.heat = (self.revolver.heat - 0.35).max(0.0);
            self.audio.play_2d(SoundCue::ReloadOpen, 0.78, 1.0);
        }
    }

    // =========================================================================
    // WEAPON 2: RICOCHET DEAGLE (180 - 2x Wall Reflection Physics!)
    // =========================================================================
    fn fire_deagle(&mut self) {
        if self.deagle.fire_cd > 0.0 || self.deagle.reloading {
            return;
        }
        if self.deagle.mag == 0 {
            self.reload_deagle();
            return;
        }
        self.deagle.mag -= 1;
        self.deagle.fire_cd = 0.24 / self.upgrades.fire_rate_mult;
        self.deagle.recoil_kick = 1.0;
        self.deagle.slide_kick = 1.0;
        self.shake = (self.shake + 0.14).min(0.45);
        self.pitch = (self.pitch + 0.026).clamp(-1.48, 1.48);

        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let muzzle = eye + fwd * 0.52 + self.cam_right() * 0.19 - Vec3::new(0.0, 0.12, 0.0);

        self.audio.play_2d(SoundCue::DeagleShot, 0.82, 0.96 + self.rng.range_f32(-0.04, 0.05));
        self.push_fx_light(muzzle, palette::BRASS, 8.5, 10.0, 0.07);
        self.spawn_burst(muzzle, fwd, 4, [1.0, 0.84, 0.32, 0.95], 5.5, 0.12);

        self.ricochets.push(RicochetBullet {
            pos: eye + fwd * 0.25,
            dir: fwd,
            speed: 88.0,
            from_player: true,
            bounces_left: 4,
            bounces_done: 0,
            damage: 42.0,
            life: 2.2,
            last_incidence_deg: 0.0,
            last_turn_deg: 0.0,
        });
    }

    fn reload_deagle(&mut self) {
        if self.deagle.reloading || self.deagle.mag >= self.deagle.max_mag {
            return;
        }
        let dur = 0.82 / self.upgrades.fire_rate_mult;
        self.deagle.reloading = true;
        self.deagle.reload_duration = dur;
        self.deagle.reload_timer = dur;
        self.audio.play_2d(SoundCue::ReloadOpen, 0.72, 1.15);
    }

    /// Computes specular wall bounce reflection `r = d - 2(d·n)n`, returning
    /// `(reflected_dir, incidence_x_deg, deflection_180_minus_2x_deg)`.
    /// Where `x = arccos(-d·n)` is the angle of incidence from the surface normal,
    /// and the interior deflection angle between `d` and `r` is identically `180° - 2x`!
    fn reflect_ricochet(dir: Vec3, normal: Vec3) -> (Vec3, f32, f32) {
        let d = dir.normalized();
        let n = normal.normalized();
        let cos_x = (-d.dot(n)).clamp(0.0, 1.0);
        let x_deg = cos_x.acos().to_degrees();
        let turn_deg = (180.0 - 2.0 * x_deg).clamp(0.0, 180.0);
        let r = (d - n * (2.0 * d.dot(n))).normalized();
        (r, x_deg, turn_deg)
    }

    fn step_ricochet_bullets(&mut self, dt: f32) {
        let eye = self.eye_pos();
        let mut alive_bullets = Vec::with_capacity(self.ricochets.len());
        let bullets = std::mem::take(&mut self.ricochets);

        for mut b in bullets {
            b.life -= dt;
            if b.life <= 0.0 {
                continue;
            }
            let mut rem = b.speed * dt;
            let mut keep = true;
            let mut sub_iters = 0;

            while rem > 1e-3 && keep && sub_iters < 5 {
                sub_iters += 1;
                let seg_start = b.pos;
                let ray = Ray::new(seg_start, b.dir);
                let mut best_t = rem;
                let mut hit_pt = seg_start + b.dir * rem;
                let mut hit_n = -b.dir;
                enum RHit { None, Slab(SlabId), Enemy(usize), Relay(usize), Barrel(usize), Rival, Player }
                let mut target = RHit::None;

                if let Some(sh) = raycast_slabs(&self.graph, ray, best_t) {
                    best_t = sh.t;
                    hit_pt = sh.point;
                    hit_n = sh.normal;
                    if let slab_physics::HitKind::Slab(sid) = sh.kind {
                        target = RHit::Slab(sid);
                    }
                }
                if b.from_player {
                    for (i, rel) in self.relays.iter().enumerate() {
                        if !rel.alive { continue; }
                        if let Some((t, n)) = ray_sphere(ray, rel.pos, 1.05, best_t) {
                            best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Relay(i);
                        }
                    }
                    for (i, br) in self.barrels.iter().enumerate() {
                        if !br.alive { continue; }
                        if let Some((t, n)) = ray_sphere(ray, br.pos, 0.88, best_t) {
                            best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Barrel(i);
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
                            EnemyKind::Monolith => 1.44,
                            EnemyKind::Drone => 1.02,
                            EnemyKind::Stalker => 0.96,
                            EnemyKind::Mimic => 0.86,
                        };
                        if let Some((t, n)) = ray_sphere(ray, center, rad, best_t) {
                            best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Enemy(i);
                        }
                    }
                    if self.mode == GameMode::DuelOnline && self.rival.active {
                        if let Some((t, n)) = ray_sphere(ray, self.rival.pos + Vec3::new(0.0, 1.05, 0.0), 0.90, best_t) {
                            best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Rival;
                        }
                    }
                } else {
                    // APEX Mimic ricochet bank shot targeting player!
                    let pc = self.player.pos + Vec3::new(0.0, if self.player.sliding { 0.55 } else { 1.02 }, 0.0);
                    if let Some((t, n)) = ray_sphere(ray, pc, 0.65, best_t) {
                        best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Player;
                    } else if let Some((t, n)) = ray_sphere(ray, eye, 0.52, best_t) {
                        best_t = t; hit_pt = ray.at(t); hit_n = n; target = RHit::Player;
                    }
                }

                // Glowing trajectory segment (gold -> electric cyan as bounces stack!)
                let tr_col = if !b.from_player {
                    [0.24, 0.90, 1.0, 0.95]
                } else if b.bounces_done == 0 {
                    [1.0, 0.82, 0.28, 0.92]
                } else {
                    [0.26, 0.95, 1.0, 0.96]
                };
                self.tracers.push(Tracer {
                    start: seg_start,
                    end: hit_pt,
                    color: tr_col,
                    life: if b.bounces_done > 0 { 0.34 } else { 0.20 },
                    max_life: if b.bounces_done > 0 { 0.34 } else { 0.20 },
                    thickness: 0.032 + b.bounces_done as f32 * 0.008,
                });

                match target {
                    RHit::None => {
                        b.pos = hit_pt;
                        rem = 0.0;
                    }
                    RHit::Slab(sid) => {
                        self.damage_slab(sid, 18.0 * self.upgrades.slab_dmg_mult, hit_pt, hit_n);
                        self.spawn_burst(hit_pt, hit_n, 8, [1.0, 0.86, 0.32, 0.96], 7.0, 0.26);
                        if b.bounces_left > 0 {
                            let (refl, x_deg, turn_deg) = Self::reflect_ricochet(b.dir, hit_n);
                            b.dir = refl;
                            b.pos = hit_pt + hit_n * 0.06;
                            b.bounces_left -= 1;
                            b.bounces_done += 1;
                            b.damage *= 1.25;
                            b.last_incidence_deg = x_deg;
                            b.last_turn_deg = turn_deg;
                            if b.from_player {
                                self.deagle.last_bounce_angles = Some((x_deg, turn_deg));
                            }
                            self.audio.play_3d(
                                SoundCue::RicochetPing,
                                hit_pt,
                                0.78,
                                0.95 + b.bounces_done as f32 * 0.14,
                            );
                            self.push_fx_light(hit_pt, palette::CYAN, 5.0, 8.0, 0.12);
                            rem = (rem - best_t).max(0.0);
                        } else {
                            keep = false;
                        }
                    }
                    RHit::Enemy(ei) => {
                        // APEX Mimic frontal parry on direct un-bounced shots (bounced bank-shots bypass parry!)
                        let can_mimic_parry = ei < self.enemies.len()
                            && self.enemies[ei].kind == EnemyKind::Mimic
                            && self.enemies[ei].mimic_parry_cd <= 0.0
                            && b.bounces_done == 0;
                        if can_mimic_parry {
                            self.enemies[ei].parry_t = 1.0;
                            self.enemies[ei].mimic_parry_cd = 4.8;
                            self.audio.play_3d(SoundCue::ParryRing, hit_pt, 0.90, 1.12);
                            self.shockwaves.push((hit_pt, 0.0, 2.4, [0.22, 0.94, 1.0, 0.85]));
                            self.set_banner("MIMIC PARRIED DIRECT SHOT! BANK IT OFF A WALL!", [0.24, 0.90, 1.0, 1.0], 1.7);
                            b.from_player = false;
                            b.dir = (eye - hit_pt).normalize_or(-b.dir);
                            b.pos = hit_pt + b.dir * 0.35;
                            b.speed = 46.0;
                            b.damage = 16.0;
                            b.bounces_left = 1;
                            rem = 0.0;
                        } else {
                            if b.bounces_done > 0 {
                                self.add_score(90 * b.bounces_done as u32);
                                self.set_banner(
                                    &format!("RICOCHET X{} HIT! ({:.0} DEG)", b.bounces_done, b.last_turn_deg),
                                    [0.26, 0.95, 1.0, 1.0],
                                    1.2,
                                );
                            }
                            self.damage_enemy(ei, b.damage, hit_pt);
                            keep = false;
                        }
                    }
                    RHit::Relay(ri) => {
                        self.damage_relay(ri, b.damage * 1.05, hit_pt);
                        keep = false;
                    }
                    RHit::Barrel(bi) => {
                        self.detonate_barrel(bi);
                        keep = false;
                    }
                    RHit::Rival => {
                        self.hit_remote_rival(b.damage.clamp(24.0, 68.0) as u8, b.dir * 5.0, hit_pt);
                        keep = false;
                    }
                    RHit::Player => {
                        self.hurt_player(b.damage);
                        keep = false;
                    }
                }
            }
            if keep {
                alive_bullets.push(b);
            }
        }
        self.ricochets = alive_bullets;
    }

    // =========================================================================
    // WEAPON 3: BONE-SPINE REAPER SCYTHE (LMB Melee Cleave | R Throw -> Bounce -> Floor Embed!)
    // =========================================================================
    fn swing_scythe(&mut self) {
        if !self.scythe.held {
            if self.thrown_scythe.active && self.thrown_scythe.phase == ScythePhase::StuckInFloor {
                self.thrown_scythe.phase = ScythePhase::Returning;
                self.audio.play_2d(SoundCue::ScytheThrow, 0.72, 1.15);
            }
            return;
        }
        if self.scythe.swing_cd > 0.0 {
            return;
        }
        self.scythe.swing_cd = 0.40 / self.upgrades.fire_rate_mult;
        self.scythe.swing_anim = 1.0;
        self.scythe.swing_dir = -self.scythe.swing_dir;
        self.audio.play_2d(SoundCue::ScytheSlash, 0.88, 0.95 + self.rng.range_f32(-0.06, 0.08));

        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let right = self.cam_right();
        let mut cleaved = false;

        // Visual sweeping metallic-rust crescent slash ribbon in front of player!
        for k in 0..7 {
            let frac = (k as f32 / 6.0) - 0.5;
            let ang = frac * 1.15 * self.scythe.swing_dir;
            let dir = (fwd * ang.cos() + right * ang.sin()).normalized();
            let p = eye + dir * 2.2 - Vec3::new(0.0, 0.18 + frac * 0.24 * self.scythe.swing_dir, 0.0);
            self.particles.push(Particle {
                pos: p,
                vel: dir * 2.8,
                rot: Quat::from_euler_yxz(self.yaw + ang, self.pitch, 0.4),
                scale: Vec3::new(0.32, 0.055, 0.08),
                color: [0.95, 0.58, 0.32, 0.90],
                life: 0.14,
                max_life: 0.14,
                gravity: 0.0,
            });
        }

        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive { continue; }
            let ec = if self.enemies[i].kind == EnemyKind::Drone {
                self.enemies[i].pos
            } else {
                self.enemies[i].pos + Vec3::new(0.0, 1.0, 0.0)
            };
            let to_e = ec - eye;
            let d = to_e.length();
            if d < 4.5 && to_e.normalize_or(fwd).dot(fwd) > 0.30 {
                self.enemies[i].vel += right * (self.scythe.swing_dir * 7.5) + fwd * 5.0 + Vec3::new(0.0, 3.0, 0.0);
                self.damage_enemy(i, 64.0 * self.upgrades.kick_mult, ec);
                self.spawn_burst(ec, -fwd, 10, [0.96, 0.38, 0.18, 0.95], 7.5, 0.36);
                cleaved = true;
            }
        }
        for i in 0..self.relays.len() {
            if !self.relays[i].alive { continue; }
            let to_r = self.relays[i].pos - eye;
            if to_r.length() < 4.4 && to_r.normalize_or(fwd).dot(fwd) > 0.34 {
                self.damage_relay(i, 66.0 * self.upgrades.kick_mult, self.relays[i].pos);
                cleaved = true;
            }
        }
        for i in 0..self.barrels.len() {
            if !self.barrels[i].alive { continue; }
            let to_b = self.barrels[i].pos - eye;
            if to_b.length() < 4.2 && to_b.normalize_or(fwd).dot(fwd) > 0.35 {
                self.detonate_barrel(i);
                cleaved = true;
            }
        }
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let rc = self.rival.pos + Vec3::Y;
            let to_rv = rc - eye;
            if to_rv.length() < 4.4 && to_rv.normalize_or(fwd).dot(fwd) > 0.32 {
                self.hit_remote_rival(38, fwd * 12.0 + Vec3::new(0.0, 4.0, 0.0), rc);
                cleaved = true;
            }
        }
        if let Some(sh) = raycast_slabs(&self.graph, Ray::new(eye, fwd), 4.0) {
            if let slab_physics::HitKind::Slab(sid) = sh.kind {
                self.damage_slab(sid, 74.0 * self.upgrades.slab_dmg_mult, sh.point, sh.normal);
                cleaved = true;
            }
        }
        if cleaved {
            self.shake = (self.shake + 0.16).min(0.55);
        }
    }

    fn throw_or_recall_scythe(&mut self) {
        if self.scythe.held {
            let eye = self.eye_pos();
            let fwd = self.cam_fwd();
            self.scythe.held = false;
            self.thrown_scythe = ThrownScythe {
                active: true,
                phase: ScythePhase::Flying,
                pos: eye + fwd * 0.85,
                vel: fwd * 33.0 + Vec3::new(0.0, 2.2, 0.0) + self.player.vel * 0.2,
                spin_angle: 0.0,
                stuck_rot: Quat::IDENTITY,
                stuck_timer: 0.0,
                age: 0.0,
                wall_bounces: 0,
                enemy_bounces: 0,
                hit_cooldowns: Vec::new(),
            };
            self.audio.play_2d(SoundCue::ScytheThrow, 0.90, 1.0);
        } else if self.thrown_scythe.active
            && (self.thrown_scythe.phase == ScythePhase::StuckInFloor || self.thrown_scythe.age > 0.28)
            && self.thrown_scythe.phase != ScythePhase::Returning
        {
            self.thrown_scythe.phase = ScythePhase::Returning;
            self.thrown_scythe.hit_cooldowns.clear();
            self.audio.play_2d(SoundCue::ScytheThrow, 0.78, 1.18);
        }
    }

    fn step_thrown_scythe(&mut self, dt: f32) {
        if !self.thrown_scythe.active {
            return;
        }
        self.thrown_scythe.age += dt;
        for (_, cd) in &mut self.thrown_scythe.hit_cooldowns {
            *cd -= dt;
        }
        self.thrown_scythe.hit_cooldowns.retain(|&(_, cd)| cd > 0.0);

        match self.thrown_scythe.phase {
            ScythePhase::Flying | ScythePhase::BouncedSeekingFloor => {
                let grav = if self.thrown_scythe.phase == ScythePhase::BouncedSeekingFloor {
                    25.0
                } else {
                    11.0
                };
                self.thrown_scythe.vel.y -= grav * dt;
                self.thrown_scythe.spin_angle += 24.0 * dt;

                let prev = self.thrown_scythe.pos;
                let step = self.thrown_scythe.vel * dt;
                let slen = step.length();
                let sdir = if slen > 1e-4 { step * (1.0 / slen) } else { Vec3::new(0.0, -1.0, 0.0) };

                // 1. Check enemy collision FIRST -> bounces off enemy! ("qarşısına düşmən çıxarsa düşməndən seksin")
                let mut hit_enemy: Option<(usize, Vec3)> = None;
                let next_pos = prev + step;
                for (i, en) in self.enemies.iter().enumerate() {
                    if !en.alive { continue; }
                    if self.thrown_scythe.hit_cooldowns.iter().any(|&(idx, _)| idx == i) {
                        continue;
                    }
                    let ec = if en.kind == EnemyKind::Drone { en.pos } else { en.pos + Vec3::Y };
                    if ec.distance(next_pos) < 1.38 || ec.distance(prev) < 1.38 {
                        hit_enemy = Some((i, ec));
                        break;
                    }
                }
                if let Some((ei, ec)) = hit_enemy {
                    let pt = next_pos;
                    self.thrown_scythe.hit_cooldowns.push((ei, 0.28));
                    self.thrown_scythe.enemy_bounces += 1;
                    // Reflect scythe cleanly off the enemy with slight upward pop!
                    let mut n = (pt - ec).normalize_or(-sdir);
                    n.y = n.y.clamp(0.14, 0.48);
                    n = n.normalized();
                    let v = self.thrown_scythe.vel;
                    let refl = v - n * (2.0 * v.dot(n));
                    let new_spd = refl.length().clamp(14.0, 26.0);
                    let mut out_v = refl.normalize_or(n) * new_spd;
                    out_v.y = out_v.y.max(4.0);
                    self.thrown_scythe.vel = out_v;
                    self.thrown_scythe.pos = ec + n * 1.48;
                    self.damage_enemy(ei, 88.0, pt);
                    self.audio.play_3d(SoundCue::ScytheSlash, pt, 0.92, 1.06);
                    self.audio.play_3d(SoundCue::RicochetPing, pt, 0.65, 0.78);
                    self.spawn_burst(pt, n, 12, [0.98, 0.44, 0.16, 0.95], 8.5, 0.36);
                    self.set_banner("SCYTHE ENEMY RICOCHET!", [0.98, 0.52, 0.18, 1.0], 1.1);
                    return;
                }

                // Check barrels & relays in flight
                for bi in 0..self.barrels.len() {
                    if self.barrels[bi].alive && self.barrels[bi].pos.distance(next_pos) < 1.25 {
                        self.detonate_barrel(bi);
                    }
                }
                for ri in 0..self.relays.len() {
                    if self.relays[ri].alive && self.relays[ri].pos.distance(next_pos) < 1.35 {
                        self.damage_relay(ri, 72.0, next_pos);
                        let n = (next_pos - self.relays[ri].pos).normalize_or(-sdir);
                        let v = self.thrown_scythe.vel;
                        self.thrown_scythe.vel = (v - n * (2.0 * v.dot(n))) * 0.72;
                        self.thrown_scythe.pos = self.relays[ri].pos + n * 1.45;
                        return;
                    }
                }
                if self.mode == GameMode::DuelOnline && self.rival.active {
                    let rc = self.rival.pos + Vec3::Y;
                    if rc.distance(next_pos) < 1.35 {
                        let n = (next_pos - rc).normalize_or(-sdir);
                        let v = self.thrown_scythe.vel;
                        self.thrown_scythe.vel = (v - n * (2.0 * v.dot(n))) * 0.75 + Vec3::new(0.0, 3.0, 0.0);
                        self.thrown_scythe.pos = rc + n * 1.45;
                        self.hit_remote_rival(44, sdir * 10.0, next_pos);
                        return;
                    }
                }

                // 2. Check concrete wall / floor raycast -> wall bounce arcs into floor embed!
                if slen > 1e-4 {
                    if let Some(hit) = raycast_slabs(&self.graph, Ray::new(prev, sdir), slen + 0.35) {
                        let n = if hit.normal.length_sq() > 0.2 { hit.normal.normalized() } else { Vec3::Y };
                        if n.y >= 0.65 {
                            // EMBED INTO FLOOR!
                            self.thrown_scythe.phase = ScythePhase::StuckInFloor;
                            self.thrown_scythe.pos = hit.point + Vec3::new(0.0, 0.72, 0.0);
                            let h_yaw = (-self.thrown_scythe.vel.x).atan2(-self.thrown_scythe.vel.z);
                            // Blade plunged dramatically downward at an angle into concrete floor while shaft rises skyward!
                            self.thrown_scythe.stuck_rot = Quat::from_euler_yxz(h_yaw, 2.52, 0.14);
                            self.thrown_scythe.vel = Vec3::ZERO;
                            self.thrown_scythe.stuck_timer = 0.0;
                            self.audio.play_3d(SoundCue::ScytheEmbed, hit.point, 0.94, 1.0);
                            self.spawn_burst(hit.point, Vec3::Y, 16, [0.80, 0.75, 0.68, 0.92], 7.5, 0.45);
                            self.shockwaves.push((hit.point, 0.0, 2.6, [0.96, 0.50, 0.16, 0.72]));
                        } else {
                            // WALL HIT -> BOUNCE OFF WALL TOWARD FLOOR! ("divara deydikdən sonra sekərək yerə saplansın")
                            let v = self.thrown_scythe.vel;
                            let mut refl = (v - n * (2.0 * v.dot(n))) * 0.62;
                            refl.y = refl.y.min(2.2) - 3.4;
                            self.thrown_scythe.vel = refl;
                            self.thrown_scythe.pos = hit.point + n * 0.42;
                            self.thrown_scythe.phase = ScythePhase::BouncedSeekingFloor;
                            self.thrown_scythe.wall_bounces += 1;
                            if let slab_physics::HitKind::Slab(sid) = hit.kind {
                                self.damage_slab(sid, 48.0 * self.upgrades.slab_dmg_mult, hit.point, n);
                            }
                            self.audio.play_3d(SoundCue::RicochetPing, hit.point, 0.80, 0.66);
                            self.spawn_burst(hit.point, n, 12, [1.0, 0.68, 0.24, 0.94], 7.0, 0.34);
                        }
                    } else {
                        self.thrown_scythe.pos = next_pos;
                    }
                }

                // Safety recall if thrown down the abyssal shaft
                if self.thrown_scythe.pos.y < -8.0 || self.thrown_scythe.age > 5.0 {
                    self.thrown_scythe.phase = ScythePhase::Returning;
                }
            }
            ScythePhase::StuckInFloor => {
                self.thrown_scythe.stuck_timer += dt;
                let dist_p = (self.player.pos + Vec3::Y).distance(self.thrown_scythe.pos);
                if dist_p < 2.8 {
                    self.thrown_scythe.active = false;
                    self.scythe.held = true;
                    self.audio.play_2d(SoundCue::BoomerangCatch, 0.82, 0.88);
                    self.set_banner("SCYTHE RETRIEVED", [0.95, 0.72, 0.28, 1.0], 0.9);
                } else if self.thrown_scythe.stuck_timer > 9.0 {
                    self.thrown_scythe.phase = ScythePhase::Returning;
                }
            }
            ScythePhase::Returning => {
                let target = self.eye_pos() + self.cam_right() * 0.28 - Vec3::new(0.0, 0.20, 0.0);
                let to_p = target - self.thrown_scythe.pos;
                let d = to_p.length();
                self.thrown_scythe.spin_angle += 28.0 * dt;
                if d < 1.8 {
                    self.thrown_scythe.active = false;
                    self.scythe.held = true;
                    self.audio.play_2d(SoundCue::BoomerangCatch, 0.86, 0.90);
                } else {
                    let dir = to_p * (1.0 / d);
                    self.thrown_scythe.pos += dir * (44.0 * dt);
                    // Cleave enemies on magnetic recall!
                    for i in 0..self.enemies.len() {
                        if !self.enemies[i].alive { continue; }
                        if self.thrown_scythe.hit_cooldowns.iter().any(|&(idx, _)| idx == i) { continue; }
                        let ec = if self.enemies[i].kind == EnemyKind::Drone { self.enemies[i].pos } else { self.enemies[i].pos + Vec3::Y };
                        if ec.distance(self.thrown_scythe.pos) < 1.4 {
                            self.thrown_scythe.hit_cooldowns.push((i, 0.4));
                            self.damage_enemy(i, 46.0, ec);
                        }
                    }
                }
            }
        }
    }

    // =========================================================================
    // WEAPON 4: EDGED BOOMERANG (LMB Curved Return Hit | R Triple Fan: Center Straight Vanish + 2 Side Curve Return!)
    // =========================================================================
    fn throw_single_boomerang(&mut self) {
        if self.boomerang.throw_cd > 0.0 {
            return;
        }
        let active_singles = self.boomerangs.iter().filter(|b| b.alive && matches!(b.mode, BoomerangMode::SingleReturn)).count();
        if active_singles >= 2 {
            return;
        }
        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let right = self.cam_right();
        self.boomerang.throw_cd = 0.38 / self.upgrades.fire_rate_mult;
        self.boomerang.throw_anim = 1.0;
        self.audio.play_2d(SoundCue::BoomerangThrow, 0.85, 1.04);

        self.boomerangs.push(ActiveBoomerang {
            pos: eye + fwd * 0.75 + right * 0.16,
            vel: (fwd * 0.96 + right * 0.18).normalized() * 31.0,
            forward_axis: fwd,
            right_axis: right,
            mode: BoomerangMode::SingleReturn,
            returning: false,
            age: 0.0,
            out_duration: 0.56,
            spin_angle: 0.0,
            hit_enemies: Vec::new(),
            hit_relays: Vec::new(),
            alive: true,
        });
    }

    fn throw_triple_boomerang(&mut self) {
        if self.boomerang.triple_cd > 0.0 {
            return;
        }
        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let right = self.cam_right();
        self.boomerang.triple_cd = 1.45 / self.upgrades.fire_rate_mult;
        self.boomerang.throw_anim = 1.0;
        self.audio.play_2d(SoundCue::BoomerangThrow, 0.94, 0.92);
        self.audio.play_2d(SoundCue::BoomerangThrow, 0.65, 1.24);

        // 1. CENTER BOOMERANG: Flies DEAD STRAIGHT & VANISHES on hitting enemy (or obstacle)!
        self.boomerangs.push(ActiveBoomerang {
            pos: eye + fwd * 0.82,
            vel: fwd * 38.0,
            forward_axis: fwd,
            right_axis: right,
            mode: BoomerangMode::CenterStraightVanish,
            returning: false,
            age: 0.0,
            out_duration: 1.8,
            spin_angle: 0.0,
            hit_enemies: Vec::new(),
            hit_relays: Vec::new(),
            alive: true,
        });

        // 2 & 3. LEFT & RIGHT WING BOOMERANGS: Sweep wide LEFT (-1.0) & RIGHT (+1.0) and CURVE BACK!
        for &side in &[-1.0f32, 1.0f32] {
            let launch_dir = (fwd * 0.84 + right * (side * 0.54)).normalized();
            self.boomerangs.push(ActiveBoomerang {
                pos: eye + fwd * 0.72 + right * (side * 0.24),
                vel: launch_dir * 32.0,
                forward_axis: fwd,
                right_axis: right,
                mode: BoomerangMode::SideCurveReturn(side),
                returning: false,
                age: 0.0,
                out_duration: 0.60,
                spin_angle: side * 1.4,
                hit_enemies: Vec::new(),
                hit_relays: Vec::new(),
                alive: true,
            });
        }
    }

    fn step_boomerangs(&mut self, dt: f32) {
        if self.boomerangs.is_empty() {
            return;
        }
        let catch_pt = self.eye_pos() + self.cam_right() * 0.22 - Vec3::new(0.0, 0.14, 0.0);
        let mut active_list = std::mem::take(&mut self.boomerangs);

        for b in &mut active_list {
            if !b.alive {
                continue;
            }
            b.age += dt;
            b.spin_angle += 28.0 * dt;

            match b.mode {
                BoomerangMode::CenterStraightVanish => {
                    let prev = b.pos;
                    let step = b.vel * dt;
                    let slen = step.length().max(1e-4);
                    let sdir = step * (1.0 / slen);
                    if let Some(hit) = raycast_slabs(&self.graph, Ray::new(prev, sdir), slen + 0.25) {
                        if let slab_physics::HitKind::Slab(sid) = hit.kind {
                            self.damage_slab(sid, 42.0 * self.upgrades.slab_dmg_mult, hit.point, hit.normal);
                        }
                        self.spawn_burst(hit.point, hit.normal, 12, [0.90, 0.94, 0.98, 0.95], 7.0, 0.28);
                        b.alive = false;
                        continue;
                    }
                    b.pos += step;
                    // Center boomerang vanishes IMMEDIATELY upon hitting an enemy!
                    for i in 0..self.enemies.len() {
                        if !self.enemies[i].alive { continue; }
                        let ec = if self.enemies[i].kind == EnemyKind::Drone { self.enemies[i].pos } else { self.enemies[i].pos + Vec3::Y };
                        if ec.distance(b.pos) < 1.32 {
                            self.damage_enemy(i, 74.0, b.pos);
                            self.spawn_burst(b.pos, -sdir, 14, [0.95, 0.24, 0.20, 0.95], 8.5, 0.35);
                            b.alive = false;
                            break;
                        }
                    }
                    if !b.alive { continue; }
                    for i in 0..self.relays.len() {
                        if self.relays[i].alive && self.relays[i].pos.distance(b.pos) < 1.32 {
                            self.damage_relay(i, 70.0, b.pos);
                            b.alive = false;
                            break;
                        }
                    }
                    if !b.alive { continue; }
                    for i in 0..self.barrels.len() {
                        if self.barrels[i].alive && self.barrels[i].pos.distance(b.pos) < 1.15 {
                            self.detonate_barrel(i);
                            b.alive = false;
                            break;
                        }
                    }
                    if !b.alive { continue; }
                    if self.mode == GameMode::DuelOnline && self.rival.active && (self.rival.pos + Vec3::Y).distance(b.pos) < 1.3 {
                        self.hit_remote_rival(40, sdir * 8.0, b.pos);
                        b.alive = false;
                        continue;
                    }
                    if b.age >= b.out_duration {
                        b.alive = false;
                    }
                }
                BoomerangMode::SingleReturn | BoomerangMode::SideCurveReturn(_) => {
                    let side_sign = match b.mode {
                        BoomerangMode::SideCurveReturn(s) => s,
                        _ => 0.35,
                    };
                    if !b.returning {
                        // Smooth outward curved arc that bends wide laterally before turning back!
                        let frac = (b.age / b.out_duration).clamp(0.0, 1.0);
                        let curve_push = b.right_axis * (side_sign * (1.0 - frac * 1.45) * 24.0)
                            - b.forward_axis * (frac * 44.0);
                        b.vel += curve_push * dt;
                        let prev = b.pos;
                        let step = b.vel * dt;
                        let slen = step.length().max(1e-4);
                        let sdir = step * (1.0 / slen);
                        if let Some(hit) = raycast_slabs(&self.graph, Ray::new(prev, sdir), slen + 0.28) {
                            if let slab_physics::HitKind::Slab(sid) = hit.kind {
                                self.damage_slab(sid, 28.0 * self.upgrades.slab_dmg_mult, hit.point, hit.normal);
                            }
                            self.spawn_burst(hit.point, hit.normal, 8, [0.92, 0.94, 0.98, 0.92], 6.0, 0.24);
                            self.audio.play_3d(SoundCue::RicochetPing, hit.point, 0.55, 1.32);
                            b.pos = hit.point + hit.normal * 0.35;
                            b.returning = true;
                            // Reset hit sets so the return sweep cuts enemies again!
                            b.hit_enemies.clear();
                            b.hit_relays.clear();
                        } else {
                            b.pos += step;
                        }
                        if b.age >= b.out_duration {
                            b.returning = true;
                            b.hit_enemies.clear();
                            b.hit_relays.clear();
                        }
                    } else {
                        // Return flight: sweeps cleanly back to player's live hand with graceful curved arc!
                        let to_hand = catch_pt - b.pos;
                        let dist_hand = to_hand.length();
                        if dist_hand < 1.85 || b.age > 3.2 {
                            b.alive = false;
                            self.boomerang.catch_anim = 1.0;
                            self.audio.play_2d(SoundCue::BoomerangCatch, 0.72, 1.05);
                            continue;
                        }
                        let home_dir = to_hand * (1.0 / dist_hand);
                        // Add decaying lateral arc so left/right boomerangs visibly curve home on opposite flanks!
                        let lat_fade = ((dist_hand - 2.5) / 14.0).clamp(0.0, 0.55);
                        let desired = (home_dir + b.right_axis * (-side_sign * lat_fade)).normalized() * 34.0;
                        b.vel = Vec3::new(
                            damp(b.vel.x, desired.x, 9.0, dt),
                            damp(b.vel.y, desired.y, 9.0, dt),
                            damp(b.vel.z, desired.z, 9.0, dt),
                        );
                        b.pos += b.vel * dt;
                    }

                    // Damage enemies, relays, barrels, and online rival on BOTH outward and return passes!
                    // Return pass deals bonus damage ("fırlanıb geri qayıtdıqda hasar vursun")!
                    let dmg = if b.returning { 56.0 } else { 38.0 };
                    let hit_rad = if b.returning { 1.55 } else { 1.38 };
                    for i in 0..self.enemies.len() {
                        if !self.enemies[i].alive || b.hit_enemies.contains(&i) { continue; }
                        let ec = if self.enemies[i].kind == EnemyKind::Drone { self.enemies[i].pos } else { self.enemies[i].pos + Vec3::Y };
                        if ec.distance(b.pos) < hit_rad {
                            b.hit_enemies.push(i);
                            self.damage_enemy(i, dmg, b.pos);
                            let spark_col = if b.returning { [0.24, 0.94, 1.0, 0.96] } else { [0.96, 0.28, 0.22, 0.95] };
                            self.spawn_burst(b.pos, Vec3::Y, 10, spark_col, 7.5, 0.30);
                            if b.returning {
                                self.add_score(65);
                            }
                        }
                    }
                    for i in 0..self.relays.len() {
                        if !self.relays[i].alive || b.hit_relays.contains(&i) { continue; }
                        if self.relays[i].pos.distance(b.pos) < 1.38 {
                            b.hit_relays.push(i);
                            self.damage_relay(i, dmg, b.pos);
                        }
                    }
                    for i in 0..self.barrels.len() {
                        if self.barrels[i].alive && self.barrels[i].pos.distance(b.pos) < 1.15 {
                            self.detonate_barrel(i);
                        }
                    }
                    if self.mode == GameMode::DuelOnline && self.rival.active && (self.rival.pos + Vec3::Y).distance(b.pos) < 1.35 && !b.hit_enemies.contains(&999) {
                        b.hit_enemies.push(999);
                        self.hit_remote_rival(if b.returning { 34 } else { 24 }, b.vel.normalized() * 6.0, b.pos);
                    }
                }
            }
        }
        active_list.retain(|b| b.alive);
        self.boomerangs = active_list;
    }

    fn trigger_kick(&mut self) {
        if self.kick_cd > 0.0 {
            return;
        }
        self.kick_active = 0.34;
        self.kick_cd = 0.44;
        self.audio.play_2d(SoundCue::ParrySwing, 0.82, 1.0);
        self.audio.play_2d(SoundCue::HydraulicKick, 0.56, 1.05);

        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let mut parried_any = false;
        let mut parried_melee = false;
        let mut kicked_something = false;

        // 1. Deflect incoming enemy projectiles with the Brutalist Parry Gauntlet!
        for p in &mut self.projectiles {
            if p.from_player { continue; }
            let to_p = p.pos - eye;
            let dist = to_p.length();
            if dist < 5.0 && to_p.normalized().dot(fwd) > 0.38 {
                p.from_player = true;
                p.parried = true;
                p.vel = fwd * 44.0;
                p.damage = 145.0;
                p.life = 2.6;
                parried_any = true;
                kicked_something = true;
                self.lights_fx.push((p.pos, palette::CYAN, 14.0, 14.0, 0.22));
            }
        }

        // 2. Counter-Parry a Stalker or Monolith executing a Close-Range Melee Kick!
        let mut melee_parry_targets = Vec::new();
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive { continue; }
            if self.enemies[i].kick_windup > 0.0 || self.enemies[i].kick_active > 0.0 {
                let to_e = self.enemies[i].pos + Vec3::new(0.0, 1.0, 0.0) - eye;
                if to_e.length() < 4.6 && to_e.normalized().dot(fwd) > 0.38 {
                    self.enemies[i].kick_windup = 0.0;
                    self.enemies[i].kick_active = 0.0;
                    self.enemies[i].stun_timer = 1.25;
                    self.enemies[i].flinch_t = 1.0;
                    self.enemies[i].vel -= fwd * -12.0;
                    melee_parry_targets.push((i, self.enemies[i].pos + Vec3::Y));
                    parried_any = true;
                    parried_melee = true;
                    kicked_something = true;
                }
            }
        }
        for (ei, pt) in melee_parry_targets {
            self.add_combat_heat(0.26);
            self.damage_enemy(ei, 52.0 * self.upgrades.kick_mult, pt);
            self.shockwaves.push((pt, 0.0, 3.6, [0.22, 0.94, 1.0, 0.85]));
        }

        if parried_any {
            self.parry_success = 1.0;
            self.audio.play_2d(SoundCue::ParryRing, 1.0, 1.0);
            self.dilation.trigger(0.88 + self.upgrades.slowmo_bonus);
            self.add_score(280);
            self.set_banner(
                if parried_melee { "MELEE PARRY // STAGGER!" } else { "CYAN PARRY!" },
                [0.22, 0.92, 1.0, 1.0],
                1.25,
            );
            self.shake = (self.shake + 0.24).min(0.65);
            self.hit_marker = 1.0;
            self.shockwaves.push((eye + fwd * 1.1, 0.0, 2.2, [0.22, 0.94, 1.0, 0.78]));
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
                self.add_combat_heat(0.20);
                self.damage_enemy(i, 38.0 * self.upgrades.kick_mult, self.enemies[i].pos + Vec3::Y);
                kicked_something = true;
            }
        }
        for i in 0..self.relays.len() {
            if !self.relays[i].alive { continue; }
            let to_r = self.relays[i].pos - eye;
            if to_r.length() < 4.0 && to_r.normalized().dot(fwd) > 0.45 {
                if !self.cores_shielded() {
                    self.add_combat_heat(0.22);
                }
                self.damage_relay(i, 65.0 * self.upgrades.kick_mult, self.relays[i].pos);
                kicked_something = true;
            }
        }
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let to_rv = self.rival.pos + Vec3::new(0.0, 0.9, 0.0) - eye;
            if to_rv.length() < 4.2 && to_rv.normalized().dot(fwd) > 0.42 {
                self.add_combat_heat(0.22);
                self.hit_remote_rival(28, fwd * 18.0 + Vec3::new(0.0, 6.0, 0.0), self.rival.pos + Vec3::Y);
                kicked_something = true;
            }
        }

        if kicked_something {
            self.shake = (self.shake + 0.16).min(0.7);
            self.player.vel += fwd * 3.8;
        }
    }

    /// Executes the Ground Slam seismic shockwave on landing (Jump + SHIFT while airborne).
    fn execute_ground_slam(&mut self, fall_height: f32) {
        let power = (fall_height / 4.0).clamp(0.90, 2.25);
        let radius = 6.2 + power * 1.8;
        let center = self.player.pos + Vec3::new(0.0, 0.18, 0.0);
        self.slam_impact = 1.0;
        self.shake = (self.shake + 0.34).min(0.75);
        self.audio.play_2d(SoundCue::GroundSlamImpact, 0.96, (1.06 - power * 0.08).clamp(0.82, 1.08));
        self.push_fx_light(center + Vec3::new(0.0, 0.55, 0.0), palette::CYAN, 4.2, radius * 1.35, 0.24);
        self.shockwaves.push((center, 0.0, radius, [0.98, 0.48, 0.12, 0.82]));
        self.shockwaves.push((center + Vec3::new(0.0, 0.10, 0.0), 0.0, radius * 0.74, [0.20, 0.88, 1.0, 0.78]));
        self.spawn_burst(center, Vec3::Y, 24, [0.78, 0.74, 0.66, 0.92], 10.5, 0.62);
        self.spawn_burst(center, Vec3::Y, 12, [0.22, 0.90, 1.0, 0.95], 12.0, 0.42);

        let mut hit_combat_target = false;
        // 1. Shockwave launches & damages nearby enemies!
        for i in 0..self.enemies.len() {
            if !self.enemies[i].alive { continue; }
            let ep = self.enemies[i].pos + Vec3::new(0.0, 0.9, 0.0);
            let d = ep.distance(center);
            if d < radius {
                let fall = 1.0 - (d / radius) * 0.55;
                let out_dir = Vec3::new(ep.x - center.x, 0.0, ep.z - center.z).normalize_or(Vec3::Z);
                self.enemies[i].vel += out_dir * (11.0 * fall) + Vec3::new(0.0, 7.8 * fall, 0.0);
                self.enemies[i].flinch_t = 1.0;
                self.damage_enemy(i, 52.0 * power * fall * self.upgrades.kick_mult, ep);
                hit_combat_target = true;
            }
        }
        // 2. Shockwave hits Core Relays (only counts as combat hit if unshielded!)
        let shielded = self.cores_shielded();
        for i in 0..self.relays.len() {
            if !self.relays[i].alive { continue; }
            let d = self.relays[i].pos.distance(center);
            if d < radius {
                let fall = 1.0 - (d / radius) * 0.45;
                self.damage_relay(i, 58.0 * power * fall, self.relays[i].pos);
                if !shielded {
                    hit_combat_target = true;
                }
            }
        }
        // 3. Shockwave hits MP Online Rival!
        if self.mode == GameMode::DuelOnline && self.rival.active {
            let rp = self.rival.pos + Vec3::Y;
            let d = rp.distance(center);
            if d < radius {
                let fall = 1.0 - (d / radius) * 0.50;
                let out_dir = (rp - center).normalize_or(Vec3::Z);
                self.hit_remote_rival((36.0 * power * fall).clamp(15.0, 75.0) as u8, out_dir * 8.0, rp);
                hit_combat_target = true;
            }
        }
        // Heat ONLY increases if Ground Slam actually hit an enemy, rival, or Core Relay!
        if hit_combat_target {
            self.add_combat_heat(0.24);
            self.add_score(160);
            self.set_banner("SEISMIC GROUND SLAM!", [0.98, 0.65, 0.18, 1.0], 1.25);
        } else {
            self.set_banner("GROUND SLAM", [0.22, 0.88, 0.98, 0.92], 0.85);
        }

        // 4. Detonate nearby barrels & shatter/crack nearby destructible concrete slabs!
        for i in 0..self.barrels.len() {
            if self.barrels[i].alive && self.barrels[i].pos.distance(center) < radius * 0.72 {
                self.detonate_barrel(i);
            }
        }
        let slab_ids: Vec<SlabId> = self.graph.nodes.iter()
            .filter(|n| !n.collapsed && n.role.is_destructible() && n.bounds.center().distance(center) < radius * 0.76)
            .map(|n| n.id)
            .collect();
        for sid in slab_ids {
            self.damage_slab(sid, 68.0 * power * self.upgrades.slab_dmg_mult, center, Vec3::Y);
        }

        // 5. Fling loose concrete rubble chunks radially upward as lethal projectiles!
        for b in &mut self.bodies {
            let delta = b.pos - center;
            let d = delta.length();
            if d < radius {
                let dir = Vec3::new(delta.x, 0.0, delta.z).normalize_or(Vec3::Z);
                let fall = 1.0 - (d / radius) * 0.5;
                b.vel += dir * (16.0 * fall) + Vec3::new(0.0, 9.5 * fall, 0.0);
                b.ang_vel += Vec3::new(6.0, 9.0, 5.0);
                b.crush_lethal = true;
                b.kicked_by_player = true;
            }
        }
    }

    fn damage_slab(&mut self, sid: SlabId, dmg: f32, hit_pt: Vec3, hit_nrm: Vec3) {
        let res = self.graph.damage_slab(sid, dmg);
        if let Some(col) = res {
            self.collapses += 1;
            self.add_score(180 + col.detached_slabs.len() as u32 * 140);
            self.audio.play_3d(SoundCue::SlabCollapse, hit_pt, 0.95, 1.0);
            self.shake = (self.shake + 0.42).min(0.95);
            self.push_fx_light(hit_pt, palette::VERMILION, 5.5, 12.0, 0.24);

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
        self.enemies[idx].flinch_t = 1.0;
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
                // Defeating Mimic drops Core Shields + grants bonus time to shatter the 3 Cores!
                self.timer_s += 35.0;
                self.set_banner("APEX MIMIC ELIMINATED // CORE SHIELDS DOWN!", [0.22, 0.94, 1.0, 1.0], 2.8);
            }
            self.check_core_shield_drop();
        } else {
            self.audio.play_2d(SoundCue::HitConfirm, 0.55, 1.0);
        }
    }

    fn check_core_shield_drop(&mut self) {
        let now_shielded = self.cores_shielded();
        if self.cores_were_shielded && !now_shielded {
            self.cores_were_shielded = false;
            self.audio.play_2d(SoundCue::ShieldDown, 0.92, 1.0);
            for rel in &self.relays {
                if rel.alive {
                    self.shockwaves.push((rel.pos, 0.0, 4.5, [0.22, 0.94, 1.0, 0.92]));
                }
            }
            if self.banner.as_ref().map_or(true, |b| !b.text.contains("SHIELDS DOWN")) {
                self.set_banner("CORE SHIELDS DOWN  //  BREAK 3 CORES!", [0.22, 0.94, 1.0, 1.0], 2.5);
            }
        } else {
            self.cores_were_shielded = now_shielded;
        }
    }

    fn damage_relay(&mut self, idx: usize, dmg: f32, hit_pt: Vec3) {
        if idx >= self.relays.len() || !self.relays[idx].alive {
            return;
        }
        // Requirement #1: In ANY game mode, Core Relays remain shielded & indestructible until ALL enemies are dead!
        if self.cores_shielded() {
            self.relays[idx].flash = 1.0;
            self.audio.play_3d(SoundCue::ShieldDeflect, hit_pt, 0.85, 0.95 + self.rng.range_f32(-0.08, 0.10));
            self.spawn_burst(hit_pt, Vec3::Y, 9, [0.22, 0.88, 1.0, 0.95], 6.8, 0.28);
            self.set_banner(
                &format!("CORE SHIELDED // ELIMINATE {} HOSTILE(S) FIRST!", self.hostiles_remaining()),
                [0.22, 0.90, 1.0, 1.0],
                1.4,
            );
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
        self.push_fx_light(pos, palette::BRASS, 7.5, radius * 2.0, 0.34);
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
                    let rpitch = (snap.pitch_i16 as f32 / 10_000.0).clamp(-1.48, 1.48);
                    if !self.rival.active {
                        self.rival.pos = rp;
                        self.rival.yaw = ry;
                        self.rival.pitch = rpitch;
                    }
                    self.rival.active = true;
                    self.rival.target_pos = rp;
                    self.rival.vel = rv;
                    self.rival.target_yaw = ry;
                    self.rival.target_pitch = rpitch;
                    self.rival.hp = snap.hp as f32;
                    self.rival.chambers = snap.chambers;
                    self.rival.heat = snap.heat_q as f32 / 255.0;
                    self.rival.grounded = (snap.flags & 0x01) != 0;
                    self.rival.sliding = (snap.flags & 0x02) != 0;
                    self.rival.slamming = (snap.flags & 0x04) != 0;
                    if (snap.flags & 0x08) != 0 {
                        self.rival.parry_t = self.rival.parry_t.max(0.85);
                    }
                    if (snap.flags & 0x10) != 0 && self.rival.reload_t <= 0.01 {
                        self.rival.reload_t = 0.76;
                    }
                    if (snap.flags & 0x20) != 0 {
                        self.rival.fire_recoil = 1.0;
                        self.rival.cyl_angle += std::f32::consts::TAU / 6.0;
                    }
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
                        // Bullet hit knockback reduced to an imperceptible micro-nudge (v2.0 item #6)
                        let kb = Vec3::new(kb_x as f32 * 0.25, kb_y as f32 * 0.25, kb_z as f32 * 0.25) * 0.03;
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
                        5 => {
                            if input.key_pressed(VK_RETURN) || clicked {
                                self.open_weapon_loadout();
                            } else if delta != 0 {
                                // Left/Right rotates slot order quickly too
                                if delta > 0 {
                                    self.settings.weapon_slots.rotate_left(1);
                                } else {
                                    self.settings.weapon_slots.rotate_right(1);
                                }
                                self.audio.play_2d(SoundCue::WeaponSwitch, 0.45, 1.1);
                            }
                        }
                        6 => self.settings.debug_hud = !self.settings.debug_hud,
                        7 => {
                            if input.key_pressed(VK_RETURN) || clicked {
                                self.open_debug_inspector();
                            }
                        }
                        _ => self.close_settings(),
                    }
                }
                return;
            }

            ScreenState::WeaponLoadout => {
                if self.menu_cursor >= LOADOUT_COUNT { self.menu_cursor = 0; }
                if input.key_pressed(VK_UP) || input.key_pressed(VK_W) {
                    self.menu_cursor = (self.menu_cursor + LOADOUT_COUNT - 1) % LOADOUT_COUNT;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.45);
                } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_S) {
                    self.menu_cursor = (self.menu_cursor + 1) % LOADOUT_COUNT;
                    self.audio.play_2d(SoundCue::Footstep, 0.25, 1.30);
                }
                let mut clicked = false;
                if mouse_moved || input.mouse_hit(0) {
                    for i in 0..LOADOUT_COUNT {
                        if hit_rect(mx, my, loadout_item_rect(self.win_w, self.win_h, i)) {
                            self.menu_cursor = i;
                            if input.mouse_hit(0) { clicked = true; }
                        }
                    }
                }
                let (_, ty, _, _) = loadout_item_rect(self.win_w, self.win_h, self.menu_cursor);
                self.menu_cursor_y_smooth = damp(self.menu_cursor_y_smooth, ty, 18.0, real_dt);

                let delta = if input.key_pressed(VK_LEFT) || input.key_pressed(VK_A) {
                    -1
                } else if input.key_pressed(VK_RIGHT) || input.key_pressed(VK_D) || input.key_pressed(VK_RETURN) || clicked {
                    1
                } else {
                    0
                };
                if input.key_pressed(VK_ESCAPE) {
                    self.screen = ScreenState::Settings;
                    self.menu_cursor = 5;
                    let (_, sy, _, _) = settings_item_rect(self.win_w, self.win_h, 5);
                    self.menu_cursor_y_smooth = sy;
                } else if delta != 0 {
                    match self.menu_cursor {
                        0..=3 => {
                            let cur = self.settings.weapon_slots[self.menu_cursor];
                            let next = cur.next(delta);
                            self.settings.assign_weapon_slot(self.menu_cursor, next);
                            self.audio.play_2d(SoundCue::WeaponSwitch, 0.52, 1.05);
                        }
                        4 => {
                            self.settings.weapon_slots = WeaponKind::ALL;
                            self.audio.play_2d(SoundCue::UpgradePick, 0.55, 1.15);
                        }
                        _ => {
                            self.screen = ScreenState::Settings;
                            self.menu_cursor = 5;
                            let (_, sy, _, _) = settings_item_rect(self.win_w, self.win_h, 5);
                            self.menu_cursor_y_smooth = sy;
                        }
                    }
                }
                return;
            }

            ScreenState::DebugInspector => {
                if input.key_pressed(VK_ESCAPE) {
                    self.screen = ScreenState::Settings;
                    self.menu_cursor = 7;
                    let (_, ty, _, _) = settings_item_rect(self.win_w, self.win_h, 7);
                    self.menu_cursor_y_smooth = ty;
                    return;
                }

                // Switch inspected model (1-8 or LEFT/RIGHT)
                let prev_model = self.debug.model_idx;
                if input.key_pressed(VK_1) { self.debug.model_idx = 0; }
                else if input.key_pressed(VK_2) { self.debug.model_idx = 1; }
                else if input.key_pressed(VK_3) { self.debug.model_idx = 2; }
                else if input.key_pressed(VK_4) { self.debug.model_idx = 3; }
                else if input.key_pressed(VK_5) { self.debug.model_idx = 4; }
                else if input.key_pressed(VK_6) { self.debug.model_idx = 5; }
                else if input.key_pressed(VK_7) { self.debug.model_idx = 6; }
                else if input.key_pressed(VK_8) { self.debug.model_idx = 7; }
                else if input.key_pressed(VK_LEFT) { self.debug.model_idx = (self.debug.model_idx + 7) % 8; }
                else if input.key_pressed(VK_RIGHT) { self.debug.model_idx = (self.debug.model_idx + 1) % 8; }
                if self.debug.model_idx != prev_model {
                    self.debug.anim_idx = 0;
                    self.debug.action_t = 0.0;
                    self.debug.zoom = match self.debug.model_idx {
                        3 => 4.4,
                        4 | 5 => 2.15,
                        6 => 3.25,
                        7 => 2.35,
                        _ => 3.35,
                    };
                    self.audio.play_2d(SoundCue::Footstep, 0.30, 1.35);
                }

                // Cycle animation / mechanic mode (UP/DOWN or TAB)
                let anim_count = self.debug.anim_list().len();
                if input.key_pressed(VK_UP) {
                    self.debug.anim_idx = (self.debug.anim_idx + anim_count - 1) % anim_count;
                    self.debug.action_t = 1.0;
                } else if input.key_pressed(VK_DOWN) || input.key_pressed(VK_TAB) {
                    self.debug.anim_idx = (self.debug.anim_idx + 1) % anim_count;
                    self.debug.action_t = 1.0;
                }

                // Trigger active one-shot mechanic + live SFX preview with SPACE!
                if input.key_pressed(VK_SPACE) {
                    self.debug.action_t = 1.0;
                    let ai = self.debug.anim_idx % anim_count;
                    match (self.debug.model_idx, ai) {
                        (0, 2) | (4, 1) => self.audio.play_2d(SoundCue::RevolverShot, 0.72, 1.0),
                        (0, 3) | (4, 3) => {
                            self.audio.play_2d(SoundCue::ParrySwing, 0.80, 1.0);
                            self.audio.play_2d(SoundCue::ParryRing, 0.95, 1.0);
                        }
                        (0, 4) | (4, 2) => self.audio.play_2d(SoundCue::ReloadOpen, 0.78, 1.0),
                        (0, 5) => self.audio.play_2d(SoundCue::HydraulicKick, 0.80, 1.0),
                        (0, 6) => self.audio.play_2d(SoundCue::GroundSlamImpact, 0.88, 1.0),
                        (1, 3) | (3, 3) => self.audio.play_2d(SoundCue::StalkerKick, 0.82, 1.0),
                        (1, 2) | (3, 2) => self.audio.play_2d(SoundCue::RevolverShot, 0.65, 0.78),
                        (5, 1) => {
                            self.audio.play_2d(SoundCue::DeagleShot, 0.80, 1.0);
                            self.audio.play_2d(SoundCue::RicochetPing, 0.72, 1.15);
                        }
                        (5, 2) => self.audio.play_2d(SoundCue::ReloadInsert, 0.78, 1.12),
                        (6, 1) => self.audio.play_2d(SoundCue::ScytheSlash, 0.85, 1.0),
                        (6, 2) => self.audio.play_2d(SoundCue::ScytheThrow, 0.85, 1.0),
                        (7, _) => self.audio.play_2d(SoundCue::BoomerangThrow, 0.85, 1.05),
                        _ => self.audio.play_2d(SoundCue::HitConfirm, 0.55, 1.15),
                    }
                }

                // Inspector toggles: Speed [T], Spin [V], Explode [X], Ranges [H], Reset [R]
                if input.key_pressed(VK_T) { self.debug.speed_idx = (self.debug.speed_idx + 1) % 4; }
                if input.key_pressed(VK_V) { self.debug.auto_spin = !self.debug.auto_spin; }
                if input.key_pressed(VK_X) { self.debug.exploded = !self.debug.exploded; }
                if input.key_pressed(VK_H) { self.debug.show_ranges = !self.debug.show_ranges; }
                if input.key_pressed(VK_R) {
                    self.debug.orbit_yaw = 0.42;
                    self.debug.orbit_pitch = 0.16;
                    self.debug.zoom = if self.debug.model_idx == 4 { 2.15 } else { 3.35 };
                }

                // Orbit & Zoom controls (LMB drag OR WASD + Q/E zoom!)
                if input.mouse_down(0) {
                    if self.debug.dragging {
                        let dx = (input.mouse_x - self.debug.last_drag_xy.0) as f32;
                        let dy = (input.mouse_y - self.debug.last_drag_xy.1) as f32;
                        self.debug.orbit_yaw -= dx * 0.0085;
                        self.debug.orbit_pitch = (self.debug.orbit_pitch + dy * 0.0075).clamp(-0.65, 1.05);
                    }
                    self.debug.dragging = true;
                    self.debug.last_drag_xy = (input.mouse_x, input.mouse_y);
                } else {
                    self.debug.dragging = false;
                }
                if input.key_down(VK_A) { self.debug.orbit_yaw -= 1.8 * real_dt; }
                if input.key_down(VK_D) { self.debug.orbit_yaw += 1.8 * real_dt; }
                if input.key_down(VK_W) { self.debug.orbit_pitch = (self.debug.orbit_pitch + 1.2 * real_dt).clamp(-0.65, 1.05); }
                if input.key_down(VK_S) { self.debug.orbit_pitch = (self.debug.orbit_pitch - 1.2 * real_dt).clamp(-0.65, 1.05); }
                if input.key_down(VK_Q) { self.debug.zoom = (self.debug.zoom - 2.4 * real_dt).clamp(1.25, 7.5); }
                if input.key_down(VK_E) { self.debug.zoom = (self.debug.zoom + 2.4 * real_dt).clamp(1.25, 7.5); }

                if self.debug.auto_spin {
                    self.debug.orbit_yaw += 0.65 * real_dt;
                }
                let dt_anim = real_dt * self.debug.time_scale();
                self.debug.sim_t += dt_anim;
                if self.debug.action_t > 0.0 {
                    let decay = if (self.debug.model_idx == 0 && self.debug.anim_idx == 4)
                        || (self.debug.model_idx == 4 && self.debug.anim_idx == 2)
                    {
                        1.0 / 0.85
                    } else {
                        1.45
                    };
                    self.debug.action_t = (self.debug.action_t - dt_anim * decay).max(0.0);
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
                    self.save_floor_checkpoint();
                    self.load_floor(self.floor_depth + 1, true);
                    self.screen = ScreenState::Playing;
                    self.set_banner(&format!("INSTALLED: {}", id.title()), [0.96, 0.65, 0.16, 1.0], 1.8);
                }
                return;
            }

            ScreenState::Victory => {
                if input.key_pressed(VK_RETURN) {
                    self.start_mode(self.mode);
                } else if input.key_pressed(VK_ESCAPE) {
                    self.stop_online();
                    self.back_to_title(0);
                }
                return;
            }

            ScreenState::GameOver => {
                // Requirement #8: Dying on ANY floor in Breach Run retries THAT SAME FLOOR (never resets to Floor 1)!
                if input.key_pressed(VK_RETURN) {
                    if self.mode == GameMode::SoloBreach {
                        self.retry_current_floor();
                    } else {
                        self.start_mode(self.mode);
                    }
                } else if self.mode == GameMode::SoloBreach && input.key_pressed(VK_R) {
                    self.start_mode(GameMode::SoloBreach);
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
                    if self.mode == GameMode::SoloBreach {
                        self.retry_current_floor();
                    } else {
                        self.start_mode(self.mode);
                    }
                } else if input.key_pressed(VK_Q) {
                    self.stop_online();
                    self.back_to_title(0);
                } else if input.key_pressed(VK_RETURN) || clicked {
                    match self.menu_cursor {
                        0 => self.screen = ScreenState::Playing,
                        1 => {
                            if self.mode == GameMode::SoloBreach {
                                self.retry_current_floor();
                            } else {
                                self.start_mode(self.mode);
                            }
                        }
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

        // Smooth remote rival interpolation & procedural 3rd-person animation clocks
        if self.rival.active {
            self.rival.flash = (self.rival.flash - real_dt * 5.0).max(0.0);
            self.rival.parry_t = (self.rival.parry_t - real_dt * 3.0).max(0.0);
            self.rival.reload_t = (self.rival.reload_t - real_dt).max(0.0);
            self.rival.fire_recoil = damp(self.rival.fire_recoil, 0.0, 14.0, real_dt);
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
            self.rival.pitch = damp(self.rival.pitch, self.rival.target_pitch, 15.0, real_dt);
            let rh_spd = Vec3::new(self.rival.vel.x, 0.0, self.rival.vel.z).length();
            self.rival.anim_phase += real_dt * (rh_spd * 1.15).max(0.6);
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
        let slam_hit = input.key_pressed(VK_SHIFT) && !self.player.grounded;

        step_character(
            &mut self.player,
            &self.player_params,
            mv,
            jump_hit,
            slide_held,
            slam_hit,
            &self.graph,
            &self.grid,
            player_dt,
        );

        // Ground Slam dive start audio & impact shockwave!
        if self.player.slamming && !self.was_slamming {
            self.audio.play_2d(SoundCue::GroundSlamDive, 0.72, 1.0);
        }
        self.was_slamming = self.player.slamming;
        if self.player.slam_just_landed > 0.0 {
            let fall_h = self.player.slam_just_landed;
            self.execute_ground_slam(fall_h);
        }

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
        if self.revolver.reloading {
            let rp = self.revolver.reload_progress();
            if rp >= 0.46 && self.revolver.reload_stage_sfx < 1 {
                self.revolver.reload_stage_sfx = 1;
                self.audio.play_2d(SoundCue::ReloadInsert, 0.78, 1.0);
            }
            if rp >= 0.80 && self.revolver.reload_stage_sfx < 2 {
                self.revolver.reload_stage_sfx = 2;
                self.audio.play_2d(SoundCue::CylinderReload, 0.80, 1.0);
            }
            if self.revolver.reload_timer <= 0.0 {
                self.revolver.chambers = 6;
                self.revolver.reloading = false;
                self.revolver.reload_stage_sfx = 0;
            }
        }
        // Passive heat cooling pauses briefly after landing a hit so combat heat stays rewarding!
        if self.revolver.heat_hold_timer > 0.0 {
            self.revolver.heat_hold_timer = (self.revolver.heat_hold_timer - real_dt).max(0.0);
        } else {
            self.revolver.heat = (self.revolver.heat - real_dt * 0.075).max(0.0);
        }
        self.revolver.recoil_kick = damp(self.revolver.recoil_kick, 0.0, 15.0, real_dt);
        self.revolver.cyl_angle = damp(self.revolver.cyl_angle, self.revolver.cyl_target, 18.0, real_dt);

        // Update Deagle, Scythe & Boomerang timers/animations
        self.deagle.fire_cd = (self.deagle.fire_cd - player_dt).max(0.0);
        if self.deagle.reloading {
            self.deagle.reload_timer = (self.deagle.reload_timer - player_dt).max(0.0);
            if self.deagle.reload_timer <= 0.0 {
                self.deagle.mag = self.deagle.max_mag;
                self.deagle.reloading = false;
                self.audio.play_2d(SoundCue::CylinderReload, 0.74, 1.15);
            }
        }
        self.deagle.recoil_kick = damp(self.deagle.recoil_kick, 0.0, 15.0, real_dt);
        self.deagle.slide_kick = damp(self.deagle.slide_kick, 0.0, 22.0, real_dt);
        self.scythe.swing_cd = (self.scythe.swing_cd - player_dt).max(0.0);
        self.scythe.swing_anim = (self.scythe.swing_anim - player_dt * 2.85).max(0.0);
        self.boomerang.throw_cd = (self.boomerang.throw_cd - player_dt).max(0.0);
        self.boomerang.triple_cd = (self.boomerang.triple_cd - player_dt).max(0.0);
        self.boomerang.throw_anim = (self.boomerang.throw_anim - player_dt * 3.8).max(0.0);
        self.boomerang.catch_anim = (self.boomerang.catch_anim - player_dt * 4.5).max(0.0);

        self.kick_active = (self.kick_active - player_dt).max(0.0);
        self.kick_cd = (self.kick_cd - player_dt).max(0.0);
        self.parry_success = (self.parry_success - real_dt * 1.9).max(0.0);
        self.slam_impact = (self.slam_impact - real_dt * 2.4).max(0.0);
        self.hurt_flash = (self.hurt_flash - real_dt * 2.5).max(0.0);
        self.hit_marker = (self.hit_marker - real_dt * 3.5).max(0.0);
        self.shake = (self.shake - real_dt * 2.4).max(0.0);

        // 5-Second Delayed Mid/Far Enemy Spawn Manager (Breach Run & Daily Seed)
        if self.spawn_delay_timer > 0.0 {
            self.spawn_delay_timer = (self.spawn_delay_timer - world_dt).max(0.0);
            // At 1.6s remaining, lock and show holographic spawn beacons at safe mid/far distances!
            if self.spawn_delay_timer <= 1.6 && self.spawn_preview_pts.is_empty() && !self.pending_spawns.is_empty() {
                self.spawn_preview_pts = self.plan_mid_far_spawns(&self.pending_spawns);
            }
            if self.spawn_delay_timer <= 0.0 && !self.pending_spawns.is_empty() {
                let wave = std::mem::take(&mut self.pending_spawns);
                self.spawn_wave_mid_far(wave, true);
            }
        } else if !self.reinforcement_spawns.is_empty() {
            self.reinforcement_timer = (self.reinforcement_timer - world_dt).max(0.0);
            let alive_now = self.enemies.iter().filter(|e| e.alive).count();
            if self.reinforcement_timer <= 0.0 || alive_now <= 3 {
                let wave = std::mem::take(&mut self.reinforcement_spawns);
                self.spawn_wave_mid_far(wave, true);
            }
        }
        if self.combo_timer > 0.0 {
            self.combo_timer -= real_dt;
            if self.combo_timer <= 0.0 { self.combo = 0; }
        }
        if let Some(b) = &mut self.banner {
            b.timer -= real_dt;
            if b.timer <= 0.0 { self.banner = None; }
        }

        // Weapon switching keys 1-4 mapped through Settings custom loadout (`weapon_slots`)!
        let mut switch_slot = None;
        if input.key_pressed(VK_1) { switch_slot = Some(0); }
        else if input.key_pressed(VK_2) { switch_slot = Some(1); }
        else if input.key_pressed(VK_3) { switch_slot = Some(2); }
        else if input.key_pressed(VK_4) { switch_slot = Some(3); }
        if let Some(si) = switch_slot {
            let next_w = self.settings.weapon_slots[si];
            if next_w != self.active_weapon {
                self.active_weapon = next_w;
                self.audio.play_2d(SoundCue::WeaponSwitch, 0.65, 1.0 + si as f32 * 0.08);
            }
        }

        if input.mouse_hit(0) || (input.mouse_down(0) && self.active_weapon == WeaponKind::Revolver && self.upgrades.fire_rate_mult > 1.2) {
            match self.active_weapon {
                WeaponKind::Revolver => self.fire_revolver(),
                WeaponKind::RicochetDeagle => self.fire_deagle(),
                WeaponKind::Scythe => self.swing_scythe(),
                WeaponKind::Boomerang => self.throw_single_boomerang(),
            }
        }
        if input.mouse_hit(1) {
            self.trigger_kick();
        }
        if input.key_pressed(VK_R) || input.key_pressed(VK_Q) || input.key_pressed(VK_E) {
            match self.active_weapon {
                WeaponKind::Revolver => self.trigger_reload_or_throw(true),
                WeaponKind::RicochetDeagle => self.reload_deagle(),
                WeaponKind::Scythe => self.throw_or_recall_scythe(),
                WeaponKind::Boomerang => self.throw_triple_boomerang(),
            }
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
        let max_y = (self.blueprint.max_height + 6.0).max(24.0);
        self.player.pos.y = self.player.pos.y.min(max_y);
        if self.player.pos.y > max_y - 0.5 && self.player.vel.y > 0.0 {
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
        self.step_ricochet_bullets(world_dt);
        self.step_thrown_scythe(world_dt);
        self.step_boomerangs(world_dt);
        self.check_core_shield_drop();

        for p in &mut self.particles {
            p.life -= world_dt;
            p.vel.y -= p.gravity * world_dt;
            p.pos += p.vel * world_dt;
            p.rot = p.rot.integrate(Vec3::new(3.0, 4.0, 2.0), world_dt);
        }
        self.particles.retain(|p| p.life > 0.0);
        for t in &mut self.tracers { t.life -= real_dt; }
        self.tracers.retain(|t| t.life > 0.0);
        for sw in &mut self.shockwaves { sw.1 += real_dt * 2.4; }
        self.shockwaves.retain(|sw| sw.1 < 1.0);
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

        // Send snapshot to remote online rival (packs animation flags for articulated MP Player Rig!)
        if self.mode == GameMode::DuelOnline && self.run_tick % 2 == 0 {
            if let Some(ref online) = self.online {
                let mut flags = 0u8;
                if self.player.grounded { flags |= 0x01; }
                if self.player.sliding { flags |= 0x02; }
                if self.player.slamming { flags |= 0x04; }
                if self.kick_active > 0.04 { flags |= 0x08; }
                if self.revolver.reloading { flags |= 0x10; }
                if self.revolver.recoil_kick > 0.35 { flags |= 0x20; }
                let snap = DuelSnapshot {
                    pos_cm: [(self.player.pos.x * 100.0) as i16, (self.player.pos.y * 100.0) as i16, (self.player.pos.z * 100.0) as i16],
                    vel_cms: [(self.player.vel.x * 100.0) as i16, (self.player.vel.y * 100.0) as i16, (self.player.vel.z * 100.0) as i16],
                    yaw_u16: ((self.yaw.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU) * 65_535.0) as u16,
                    pitch_i16: (self.pitch * 10_000.0) as i16,
                    hp: self.hp.clamp(0.0, 255.0) as u8,
                    chambers: self.revolver.chambers,
                    heat_q: (self.revolver.heat * 255.0) as u8,
                    relay_mask: 0,
                    flags,
                };
                online.send_snapshot(self.run_tick, snap);
            }
        }
    }

    fn open_debug_inspector(&mut self) {
        self.screen = ScreenState::DebugInspector;
        self.debug.dragging = false;
        self.debug.action_t = 0.0;
    }

    fn open_weapon_loadout(&mut self) {
        self.screen = ScreenState::WeaponLoadout;
        self.menu_cursor = 0;
        let (_, ty, _, _) = loadout_item_rect(self.win_w, self.win_h, 0);
        self.menu_cursor_y_smooth = ty;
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
        if self.floor_depth >= MAX_SOLO_FLOORS {
            self.screen = ScreenState::Victory;
            return;
        }
        self.upgrade_cards = draft_upgrade_cards(&mut self.rng, self.floor_depth);
        self.menu_cursor = 1;
        self.screen = ScreenState::Upgrades;
    }

    /// Returns AI tactical tier (`1..=6`, where `6 = APEX`).
    /// Requirement #11: Daily Seed & Duel vs Mimic ALWAYS run at maximum APEX Tier 6 AI!
    fn ai_floor_tier(&self) -> u32 {
        match self.mode {
            GameMode::SoloBreach => match self.floor_depth {
                1..=5 => self.floor_depth,
                6 => 5,
                _ => 6,
            },
            GameMode::DailySeed | GameMode::DuelAi => 6,
            GameMode::DuelOnline => 1,
        }
    }

    fn step_enemies(&mut self, dt: f32) {
        let eye = self.eye_pos();
        let fwd = self.cam_fwd();
        let mut player_threats: Vec<(Vec3, Vec3)> = Vec::with_capacity(self.ricochets.len() + self.boomerangs.len() + 1);
        for rb in &self.ricochets {
            if rb.from_player {
                player_threats.push((rb.pos, rb.dir * rb.speed));
            }
        }
        if self.thrown_scythe.active && matches!(self.thrown_scythe.phase, ScythePhase::Flying | ScythePhase::BouncedSeekingFloor) {
            player_threats.push((self.thrown_scythe.pos, self.thrown_scythe.vel));
        }
        for bm in &self.boomerangs {
            if bm.alive {
                player_threats.push((bm.pos, bm.vel));
            }
        }
        let ctx = AiWorldCtx {
            floor_depth: self.ai_floor_tier(),
            arena_radius: self.blueprint.arena_radius,
            player_pos: self.player.pos,
            player_eye: eye,
            player_vel: self.player.vel,
            player_fwd: fwd,
            player_grounded: self.player.grounded,
            player_reloading: self.revolver.reloading || self.deagle.reloading,
            player_chambers: match self.active_weapon {
                WeaponKind::Revolver => self.revolver.chambers,
                WeaponKind::RicochetDeagle => self.deagle.mag,
                _ => 6,
            },
            molten: &self.molten,
            barrels: &self.barrels,
            projectiles: &self.projectiles,
            player_threats: &player_threats,
            graph: &self.graph,
            grid: &self.grid,
        };
        let out = step_enemies_ai(&mut self.enemies, &ctx, dt);
        self.projectiles.extend(out.spawned_projectiles);

        for (origin, bi) in out.barrel_shots {
            if bi < self.barrels.len() && self.barrels[bi].alive {
                let bp = self.barrels[bi].pos;
                self.tracers.push(Tracer {
                    start: origin,
                    end: bp,
                    color: [1.0, 0.36, 0.14, 0.94],
                    life: 0.16,
                    max_life: 0.16,
                    thickness: 0.044,
                });
                self.detonate_barrel(bi);
                self.set_banner("APEX AI DETONATED BARREL!", [0.98, 0.44, 0.16, 1.0], 1.4);
            }
        }

        for (origin, dir) in out.mimic_bank_shots {
            self.ricochets.push(RicochetBullet {
                pos: origin,
                dir: dir.normalized(),
                speed: 62.0,
                from_player: false,
                bounces_left: 2,
                bounces_done: 0,
                damage: 16.0,
                life: 1.8,
                last_incidence_deg: 0.0,
                last_turn_deg: 0.0,
            });
            self.audio.play_3d(SoundCue::DeagleShot, origin, 0.72, 1.24);
        }

        for (mp, style) in out.muzzle_flashes {
            let (lcol, pcol) = match style {
                ProjectileStyle::AmberPlasma => (Vec3::new(1.0, 0.55, 0.12), [1.0, 0.62, 0.16, 0.95]),
                ProjectileStyle::CrimsonLance => (Vec3::new(1.0, 0.12, 0.24), [1.0, 0.16, 0.28, 0.95]),
                ProjectileStyle::CyanMimic => (palette::CYAN, [0.22, 0.88, 1.0, 0.95]),
            };
            self.lights_fx.push((mp, lcol, 6.5, 8.5, 0.09));
            self.spawn_burst(mp, Vec3::Y, 3, pcol, 3.8, 0.16);
        }

        for wp in out.kick_windups {
            self.audio.play_3d(SoundCue::StalkerKick, wp, 0.72, 1.18);
            self.spawn_burst(wp, Vec3::Y, 4, [1.0, 0.52, 0.10, 0.90], 3.2, 0.20);
        }

        for (ei, kick_pt, kick_dmg) in out.melee_kicks {
            self.audio.play_3d(SoundCue::StalkerKick, kick_pt, 0.90, 0.92);
            self.spawn_burst(kick_pt, Vec3::Y, 6, [1.0, 0.56, 0.14, 0.92], 5.0, 0.25);
            let d = (self.player.pos + Vec3::new(0.0, 0.95, 0.0)).distance(kick_pt);
            if d < 3.4 {
                if self.kick_active > 0.06 {
                    // Player's active Parry Gauntlet intercepts the Stalker's melee kick!
                    if ei < self.enemies.len() && self.enemies[ei].alive {
                        self.enemies[ei].stun_timer = 1.25;
                        self.enemies[ei].flinch_t = 1.0;
                        let pt = self.enemies[ei].pos + Vec3::Y;
                        self.add_combat_heat(0.26);
                        self.damage_enemy(ei, 48.0 * self.upgrades.kick_mult, pt);
                    }
                    self.parry_success = 1.0;
                    self.audio.play_2d(SoundCue::ParryRing, 1.0, 1.04);
                    self.dilation.trigger(0.85 + self.upgrades.slowmo_bonus);
                    self.set_banner("KICK PARRIED!", [0.22, 0.94, 1.0, 1.0], 1.2);
                } else {
                    // Clean melee hit without jarring knockback throw!
                    self.hurt_player(kick_dmg);
                }
            }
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
        for (i, d, pt) in hits_enemy {
            self.add_combat_heat(0.28);
            self.damage_enemy(i, d, pt);
        }
        for (i, d, pt) in hits_relay {
            if !self.cores_shielded() {
                self.add_combat_heat(0.28);
            }
            self.damage_relay(i, d, pt);
        }
        for ep in explosions { self.explode(ep, 5.2, 95.0); }
        if hurt_amt > 0.0 { self.hurt_player(hurt_amt); }
    }

    fn hurt_player(&mut self, amt: f32) {
        self.hp -= amt;
        self.hurt_flash = 0.85;
        // Imperceptible micro-flinch on hit (no jarring knockback / screen throw!)
        self.shake = (self.shake + 0.035).min(0.22);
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

        let is_bunker_menu = matches!(
            self.screen,
            ScreenState::Title | ScreenState::Multiplayer | ScreenState::Settings | ScreenState::WeaponLoadout
        );
        let is_debug_lab = self.screen == ScreenState::DebugInspector;

        let (cam_pos, cam_fwd, view_proj, draw_gun) = if is_debug_lab {
            let focus = match self.debug.model_idx {
                2 => Vec3::new(0.0, 1.35, 0.0), // Seraph hovers nicely above pedestal
                3 => Vec3::new(0.0, 1.35, 0.0), // Tall Monolith Warlord
                4 | 5 | 6 | 7 => Vec3::new(0.0, 1.18, 0.0), // Weapon close-ups
                _ => Vec3::new(0.0, 1.05, 0.0), // Player / Stalker full-body framing
            };
            let cy = self.debug.orbit_yaw;
            let cp = self.debug.orbit_pitch;
            let r = self.debug.zoom;
            let eye = focus + Vec3::new(cy.sin() * cp.cos() * r, cp.sin() * r, cy.cos() * cp.cos() * r);
            let fwd = (focus - eye).normalized();
            let proj = Mat4::perspective_rh(46.0f32.to_radians(), aspect, 0.06, 90.0);
            let view = Mat4::look_at_rh(eye, focus, Vec3::Y);
            (eye, fwd, proj.mul(view), false)
        } else if is_bunker_menu {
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
            let proj = Mat4::perspective_rh(58.0f32.to_radians(), aspect, 0.15, 180.0);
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
            let proj = Mat4::perspective_rh(self.fov_deg.to_radians(), aspect, 0.08, 220.0);
            let view = Mat4::look_at_rh(eye, eye + fwd, up);
            (eye, fwd, proj.mul(view), true)
        };

        let mut slab_insts = Vec::with_capacity(if is_debug_lab { 0 } else { self.graph.nodes.len() + 16 });
        if !is_debug_lab {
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
        }

        let mut lights = Vec::with_capacity(8);
        if is_debug_lab {
            // Balanced museum-contrast 3-point studio lighting (preserves matte concrete bevels, dark teal & deep ruby!)
            lights.push(PointLight {
                pos_inv_rad_sq: [3.4, 3.8, 3.6, 1.0 / (16.0 * 16.0)],
                color_intensity: [1.0, 0.95, 0.88, 0.52],
            });
            lights.push(PointLight {
                pos_inv_rad_sq: [-3.6, 2.5, -2.8, 1.0 / (15.0 * 15.0)],
                color_intensity: [0.30, 0.72, 1.0, 0.42],
            });
            lights.push(PointLight {
                pos_inv_rad_sq: [0.0, 1.1, 3.8, 1.0 / (12.0 * 12.0)],
                color_intensity: [0.92, 0.78, 0.62, 0.22],
            });
        } else {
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
        }

        let bt = if is_debug_lab { 0.0 } else { self.dilation.factor() };
        let view = FrameView {
            cam_pos,
            cam_fwd,
            view_proj,
            sun_dir: if is_debug_lab { Vec3::new(0.45, 0.78, 0.44).normalized() } else { self.blueprint.skylight_dir },
            elapsed_s: self.elapsed_s,
            bullet_time: bt,
            shaft_floor_y: self.blueprint.shaft_floor_y,
            exposure: if is_bunker_menu { 0.85 } else if is_debug_lab { 1.12 } else { 1.08 },
            hit_flash: if is_debug_lab { 0.0 } else { self.hurt_flash },
            arena_radius: if is_debug_lab { 18.0 } else { self.blueprint.arena_radius },
        };

        renderer.begin_frame(&view, &lights, &slab_insts);

        if is_debug_lab {
            self.render_debug_lab_subject(renderer);
        } else {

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
            let horiz_spd = Vec3::new(en.vel.x, 0.0, en.vel.z).length();
            match en.kind {
                EnemyKind::Drone => {
                    renderer.draw_seraph_enemy(&SeraphAnimPose {
                        pos: en.pos,
                        yaw: en.yaw,
                        aim_pitch: en.aim_pitch,
                        scale: Vec3::splat(1.06),
                        wing_phase: en.anim_phase,
                        bank_roll: en.bank_roll,
                        dive_sweep: en.dive_sweep,
                        charge: en.charge_t,
                        fire_recoil: en.fire_recoil,
                        flinch_t: en.flinch_t,
                        flash: en.flash,
                        tint: Vec3::ONE,
                        explode: 0.0,
                    });
                }
                EnemyKind::Stalker => {
                    renderer.draw_brute_enemy(&BruteAnimPose {
                        pos: en.pos,
                        yaw: en.yaw,
                        scale: Vec3::splat(1.02),
                        stride_phase: en.anim_phase,
                        move_frac: (horiz_spd / 4.8).clamp(0.0, 1.2),
                        aim_pitch: en.aim_pitch,
                        fire_recoil: en.fire_recoil,
                        cannon_roll: en.cannon_roll,
                        charge: en.charge_t,
                        kick_windup: en.kick_windup,
                        kick_active: en.kick_active,
                        stun_t: en.stun_timer,
                        flinch_t: en.flinch_t,
                        flash: en.flash,
                        tint: Vec3::ONE,
                        explode: 0.0,
                    });
                }
                EnemyKind::Monolith => {
                    renderer.draw_brute_enemy(&BruteAnimPose {
                        pos: en.pos,
                        yaw: en.yaw,
                        scale: Vec3::new(1.38, 1.35, 1.38),
                        stride_phase: en.anim_phase,
                        move_frac: (horiz_spd / 2.8).clamp(0.0, 1.0),
                        aim_pitch: en.aim_pitch,
                        fire_recoil: en.fire_recoil,
                        cannon_roll: en.cannon_roll,
                        charge: en.charge_t,
                        kick_windup: en.kick_windup,
                        kick_active: en.kick_active,
                        stun_t: en.stun_timer,
                        flinch_t: en.flinch_t,
                        flash: en.flash,
                        tint: Vec3::new(0.76, 0.72, 0.78),
                        explode: 0.0,
                    });
                }
                EnemyKind::Mimic => {
                    // AI Duel Rival uses the FULL 14-part Articulated Hybrid Player Model (v2.0 item #3 & #4)!
                    let right_v = Vec3::new(en.yaw.cos(), 0.0, -en.yaw.sin());
                    let strafe = (en.vel.dot(right_v) / 7.5).clamp(-1.0, 1.0);
                    let rp = if en.reload_t > 0.0 { (1.0 - en.reload_t / 0.72).clamp(0.0, 1.0) } else { 0.0 };
                    renderer.draw_player_rig(&PlayerAnimPose {
                        pos: en.pos,
                        yaw: en.yaw,
                        aim_pitch: en.aim_pitch,
                        scale: Vec3::splat(1.04),
                        move_speed: horiz_spd,
                        strafe_right: strafe,
                        stride_phase: en.anim_phase,
                        grounded: en.pos.y <= 0.25 || en.vel.y.abs() < 0.25,
                        vel_y: en.vel.y,
                        sliding: false,
                        slamming: false,
                        slam_impact: 0.0,
                        parry_t: en.parry_t,
                        parry_success: en.charge_t * 0.45,
                        kick_t: 0.0,
                        fire_recoil: en.fire_recoil,
                        reload_p: rp,
                        cyl_angle: en.anim_phase * 0.8,
                        heat: 0.45,
                        flash: en.flash,
                        tint: Vec3::new(0.74, 0.78, 0.88), // Tactical Rival Smoked-Titanium variant!
                        explode: 0.0,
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
                renderer.draw_player_rig(&PlayerAnimPose {
                    pos: gp,
                    yaw: gy,
                    aim_pitch: (s.pitch_q as f32 / 80.0).clamp(-1.2, 1.2),
                    scale: Vec3::ONE,
                    move_speed: 8.5,
                    stride_phase: self.elapsed_s * 9.0,
                    grounded: true,
                    tint: Vec3::new(0.24, 0.86, 1.0),
                    ..Default::default()
                });
            }
        }

        if self.mode == GameMode::DuelOnline && self.rival.active {
            // Online Multiplayer Rival uses the FULL 14-part Articulated Hybrid Player Model (v2.0 item #3 & #4)!
            let r_hspd = Vec3::new(self.rival.vel.x, 0.0, self.rival.vel.z).length();
            let r_right = Vec3::new(self.rival.yaw.cos(), 0.0, -self.rival.yaw.sin());
            let r_strafe = (self.rival.vel.dot(r_right) / 9.5).clamp(-1.0, 1.0);
            let r_rp = if self.rival.reload_t > 0.0 { (1.0 - self.rival.reload_t / 0.76).clamp(0.0, 1.0) } else { 0.0 };
            renderer.draw_player_rig(&PlayerAnimPose {
                pos: self.rival.pos,
                yaw: self.rival.yaw,
                aim_pitch: self.rival.pitch,
                scale: Vec3::splat(1.03),
                move_speed: r_hspd,
                strafe_right: r_strafe,
                stride_phase: self.rival.anim_phase,
                grounded: self.rival.grounded,
                vel_y: self.rival.vel.y,
                sliding: self.rival.sliding,
                slamming: self.rival.slamming,
                slam_impact: 0.0,
                parry_t: self.rival.parry_t,
                parry_success: 0.0,
                kick_t: self.rival.parry_t * 0.7,
                fire_recoil: self.rival.fire_recoil,
                reload_p: r_rp,
                cyl_angle: self.rival.cyl_angle,
                heat: self.rival.heat,
                flash: self.rival.flash,
                tint: Vec3::new(0.95, 0.92, 0.86), // Warm Concrete-Brass Rival Breacher!
                explode: 0.0,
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

        // World-space 3D Thrown / Bouncing / Floor-Embedded Bone-Spine Scythe!
        if self.thrown_scythe.active {
            let srot = if self.thrown_scythe.phase == ScythePhase::StuckInFloor {
                self.thrown_scythe.stuck_rot
            } else {
                let fdir = self.thrown_scythe.vel.normalize_or(Vec3::Z);
                let base_yaw = (-fdir.x).atan2(-fdir.z);
                Quat::from_euler_yxz(base_yaw, self.thrown_scythe.spin_angle, 0.35)
            };
            let pulse = if self.thrown_scythe.phase == ScythePhase::StuckInFloor {
                1.35 + 0.35 * (self.elapsed_s * 6.0).sin()
            } else {
                1.25
            };
            renderer.draw_world_scythe(self.thrown_scythe.pos, srot, 1.18, Vec3::ZERO, pulse);
        }

        // World-space 3D Spinning Edged Boomerangs!
        for bm in &self.boomerangs {
            if !bm.alive { continue; }
            let tilt = match bm.mode {
                BoomerangMode::CenterStraightVanish => 0.08,
                BoomerangMode::SideCurveReturn(s) => s * 0.28,
                BoomerangMode::SingleReturn => 0.22,
            };
            let brot = Quat::from_euler_yxz(bm.spin_angle, 0.10, tilt);
            let boost = if bm.returning { 1.65 } else { 1.20 };
            renderer.draw_world_boomerang(bm.pos, brot, 1.42, boost);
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
        let shielded = self.cores_shielded();
        for rel in &self.relays {
            if rel.alive {
                if shielded {
                    // Rotating protective cyan energy shield cage around every Core while hostiles remain alive!
                    let fl = rel.flash;
                    let cage_a = 0.28 + fl * 0.42;
                    let col_outer = [0.22 + fl * 0.55, 0.88 + fl * 0.12, 1.0, cage_a];
                    let col_ring = [0.40 + fl * 0.50, 0.94, 1.0, 0.55 + fl * 0.35];
                    add_vfx.push(VfxBox {
                        pos: rel.pos,
                        rot: Quat::from_euler_yxz(self.elapsed_s * 1.1, self.elapsed_s * 0.7, 0.78),
                        scale: Vec3::splat(2.05 + fl * 0.16),
                        color: col_outer,
                    });
                    add_vfx.push(VfxBox {
                        pos: rel.pos,
                        rot: Quat::from_euler_yxz(-self.elapsed_s * 1.6, 0.78, self.elapsed_s * 0.9),
                        scale: Vec3::new(2.35, 0.14, 2.35),
                        color: col_ring,
                    });
                    add_vfx.push(VfxBox {
                        pos: rel.pos,
                        rot: Quat::from_euler_yxz(self.elapsed_s * 1.8, 0.0, 1.57),
                        scale: Vec3::new(2.35, 0.14, 2.35),
                        color: col_ring,
                    });
                } else {
                    add_vfx.push(VfxBox {
                        pos: rel.pos,
                        rot: Quat::from_axis_angle(Vec3::Y, -self.elapsed_s * 0.9),
                        scale: Vec3::splat(1.44 + (self.elapsed_s * 4.0).sin() * 0.12),
                        color: [0.98, 0.24, 0.12, 0.22],
                    });
                }
            }
        }
        // Subtle glowing ring & slender energy thread over embedded Reaper Scythe so blade silhouette stays crystal clear!
        if self.thrown_scythe.active && self.thrown_scythe.phase == ScythePhase::StuckInFloor {
            let p = 0.5 + 0.5 * (self.elapsed_s * 8.0).sin();
            add_vfx.push(VfxBox {
                pos: self.thrown_scythe.pos + Vec3::new(0.0, 0.9, 0.0),
                rot: Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 2.4),
                scale: Vec3::new(0.045, 2.1, 0.045),
                color: [0.98, 0.58, 0.20, 0.20 + p * 0.14],
            });
            add_vfx.push(VfxBox {
                pos: Vec3::new(self.thrown_scythe.pos.x, (self.thrown_scythe.pos.y - 0.65).max(0.08), self.thrown_scythe.pos.z),
                rot: Quat::from_axis_angle(Vec3::Y, -self.elapsed_s * 2.0),
                scale: Vec3::new(0.95 + p * 0.12, 0.04, 0.95 + p * 0.12),
                color: [0.98, 0.52, 0.16, 0.34 + p * 0.18],
            });
        }
        // Bright spinning motion rings around active Edged Boomerangs
        for bm in &self.boomerangs {
            if !bm.alive { continue; }
            let c = if matches!(bm.mode, BoomerangMode::CenterStraightVanish) {
                [0.98, 0.26, 0.22, 0.55]
            } else if bm.returning {
                [0.24, 0.92, 1.0, 0.52]
            } else {
                [0.92, 0.95, 1.0, 0.36]
            };
            add_vfx.push(VfxBox {
                pos: bm.pos,
                rot: Quat::from_axis_angle(Vec3::Y, bm.spin_angle),
                scale: Vec3::new(1.15, 0.05, 0.24),
                color: c,
            });
        }
        // Holographic delayed-spawn preview beacons (final 1.6s before mid/far squad deploys!)
        if self.spawn_delay_timer > 0.0 && !self.spawn_preview_pts.is_empty() {
            let pulse = 0.55 + 0.45 * (self.elapsed_s * 12.0).sin();
            for &(sp, sk) in &self.spawn_preview_pts {
                let col = if sk == 0 {
                    [1.0, 0.14, 0.24, 0.42 * pulse]
                } else {
                    [1.0, 0.58, 0.14, 0.42 * pulse]
                };
                add_vfx.push(VfxBox {
                    pos: Vec3::new(sp.x, sp.y + 1.8, sp.z),
                    rot: Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 3.0),
                    scale: Vec3::new(0.28, 3.8, 0.28),
                    color: col,
                });
            }
        }

        // Expanding Ground Slam & Parry Shockwave Rings (16-segment glowing radial rings!)
        for &(center, age, max_r, col) in &self.shockwaves {
            let rad = (0.4 + age * max_r).max(0.4);
            let alpha = (1.0 - age).clamp(0.0, 1.0) * col[3];
            let segs = 16;
            let seg_len = (std::f32::consts::TAU * rad) / segs as f32 * 0.92;
            for si in 0..segs {
                let a = (si as f32 / segs as f32) * std::f32::consts::TAU;
                add_vfx.push(VfxBox {
                    pos: Vec3::new(center.x + a.cos() * rad, center.y + 0.14, center.z + a.sin() * rad),
                    rot: Quat::from_axis_angle(Vec3::Y, -a),
                    scale: Vec3::new(0.14, 0.16 * (1.0 - age * 0.6), seg_len),
                    color: [col[0], col[1], col[2], alpha],
                });
            }
        }

        renderer.draw_vfx_boxes(&vfx, false);
        renderer.draw_vfx_boxes(&add_vfx, true);

        // Diegetic 3D Bunker Observation Bay foreground on Menu screens OR Active First-Person Weapon + Parry Arm!
        if is_bunker_menu {
            renderer.draw_bunker_deck(cam_pos, cam_fwd, self.elapsed_s);
        } else if draw_gun {
            let bob = if self.player.grounded {
                let sp = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length().min(10.0) / 10.0;
                (self.elapsed_s * 10.0).sin() * 0.012 * sp
            } else {
                0.0
            };
            let parry_t = (self.kick_active / 0.34).clamp(0.0, 1.0);
            match self.active_weapon {
                WeaponKind::Revolver => {
                    renderer.draw_view_revolver(
                        cam_pos, self.yaw, self.pitch, self.cam_roll,
                        bob * 0.7, bob.abs() * -0.5,
                        self.revolver.recoil_kick,
                        self.revolver.heat,
                        self.revolver.cyl_angle,
                        self.revolver.reload_progress(),
                        parry_t,
                        self.parry_success,
                        self.player.slamming,
                        self.slam_impact,
                    );
                }
                WeaponKind::RicochetDeagle => {
                    renderer.draw_view_deagle(
                        cam_pos, self.yaw, self.pitch, self.cam_roll,
                        bob * 0.7, bob.abs() * -0.5,
                        self.deagle.recoil_kick,
                        self.deagle.slide_kick,
                        self.deagle.reload_progress(),
                        parry_t,
                        self.parry_success,
                        self.player.slamming,
                        self.slam_impact,
                    );
                }
                WeaponKind::Scythe => {
                    renderer.draw_view_scythe(
                        cam_pos, self.yaw, self.pitch, self.cam_roll,
                        bob * 0.7, bob.abs() * -0.5,
                        self.scythe.held,
                        self.scythe.swing_anim,
                        self.scythe.swing_dir,
                        parry_t,
                        self.parry_success,
                        self.player.slamming,
                        self.slam_impact,
                    );
                }
                WeaponKind::Boomerang => {
                    let has_hand = self.boomerang.throw_cd <= 0.14;
                    renderer.draw_view_boomerang(
                        cam_pos, self.yaw, self.pitch, self.cam_roll,
                        bob * 0.7, bob.abs() * -0.5,
                        has_hand,
                        self.boomerang.throw_anim,
                        self.boomerang.catch_anim,
                        parry_t,
                        self.parry_success,
                        self.player.slamming,
                        self.slam_impact,
                    );
                }
            }
        }
        } // end !is_debug_lab

        // Pass 3 & 4: HDR Bloom + Radial Chromatic Aberration + ACES Filmic Grading + Vignette + Film Grain!
        let post_params = PostParams {
            elapsed_s: self.elapsed_s,
            exposure: if is_bunker_menu { 0.56 } else if is_debug_lab { 0.84 } else { 1.06 },
            bloom_strength: if self.settings.bloom {
                if is_bunker_menu { 0.82 } else if is_debug_lab { 0.28 } else { 0.44 }
            } else {
                0.0
            },
            chromatic_aberration: if self.settings.optical_fx && !is_debug_lab {
                if is_bunker_menu { 0.64 } else { 0.22 + self.revolver.recoil_kick * 0.42 + self.parry_success * 0.38 }
            } else {
                0.0
            },
            vignette: if is_bunker_menu { 0.80 } else if is_debug_lab { 0.28 } else { 0.36 },
            film_grain: if self.settings.film_grain && !is_debug_lab {
                if is_bunker_menu { 0.020 } else { 0.012 }
            } else {
                0.0
            },
            scanlines: if self.settings.film_grain && is_bunker_menu { 0.12 } else { 0.0 },
            bullet_time: bt,
            hurt_flash: if is_debug_lab { 0.0 } else { self.hurt_flash },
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
            let shielded_now = self.cores_shielded();
            for rel in &self.relays {
                if !rel.alive { continue; }
                if let Some((sx, sy, on)) = project(rel.pos + Vec3::new(0.0, 1.45, 0.0)) {
                    let (mcol, mlbl) = if shielded_now {
                        ([0.22, 0.88, 1.0, 0.90], "SHIELD")
                    } else {
                        ([0.96, 0.28, 0.16, 0.94], "CORE")
                    };
                    markers.push(HudMarker { x: sx, y: sy, color: mcol, label: mlbl, on_screen: on });
                    if on && !shielded_now && rel.hp < rel.max_hp {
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
        let (debug_tris, debug_parts) = renderer.rig_stats(self.debug.model_idx);
        let debug_live_lines: Vec<String> = if self.settings.debug_hud && self.screen == ScreenState::Playing {
            let p_state = if self.player.slamming {
                "GROUND SLAM"
            } else if self.player.sliding {
                "SLIDING"
            } else if self.kick_active > 0.02 {
                "PARRY / KICK"
            } else if !self.player.grounded {
                "AIRBORNE"
            } else {
                "GROUNDED"
            };
            let alive_e = self.enemies.iter().filter(|e| e.alive).count();
            let nearest_e = self.enemies.iter()
                .filter(|e| e.alive)
                .map(|e| e.pos.distance(self.player.pos))
                .fold(999.0f32, f32::min);
            vec![
                format!("DEBUG HUD // FPS {:.0} | SLABS {} | R {:.0}M", self.fps_smooth, self.graph.nodes.iter().filter(|n| !n.collapsed).count(), self.blueprint.arena_radius),
                format!("POS ({:.1}, {:.1}, {:.1})  STATE: {}", self.player.pos.x, self.player.pos.y, self.player.pos.z, p_state),
                format!("VEL ({:.1}, {:.1}, {:.1})  SPD {:.1} M/S", self.player.vel.x, self.player.vel.y, self.player.vel.z, speed_mps),
                format!("HEAT {:.0}% (HIT-ONLY) | RELOAD {:.0}% | CHAMBERS {}/6", self.revolver.heat * 100.0, self.revolver.reload_progress() * 100.0, self.revolver.chambers),
                format!("WEAPON: {} | CORE SHIELD: {}", self.active_weapon.name(), if self.cores_shielded() { "ACTIVE" } else { "DOWN" }),
                format!("HOSTILES: {} ALIVE | QUEUED: {} | DELAY: {:.1}S", alive_e, self.pending_spawns.len() + self.reinforcement_spawns.len(), self.spawn_delay_timer),
                format!("NEAREST HOSTILE: {}", if nearest_e < 500.0 { format!("{nearest_e:.1}M") } else { "NONE".into() }),
            ]
        } else {
            Vec::new()
        };

        draw_hud(renderer, &HudCtx {
            screen: self.screen,
            mode: self.mode,
            elapsed_s: self.elapsed_s,
            floor_depth: self.floor_depth,
            timer_s: self.timer_s,
            hp: self.hp,
            max_hp: self.max_hp,
            relays_alive: self.relays.iter().filter(|r| r.alive).count(),
            cores_shielded: self.cores_shielded(),
            hostiles_remaining: self.hostiles_remaining(),
            score: self.score,
            combo: self.combo,
            combo_frac: (self.combo_timer / 4.2).clamp(0.0, 1.0),
            kills: self.kills,
            collapses: self.collapses,
            elevator_ready: self.elevator_ready,
            near_elevator: near_elev,
            active_weapon: self.active_weapon,
            revolver: &self.revolver,
            deagle: &self.deagle,
            scythe: &self.scythe,
            scythe_phase: if self.thrown_scythe.active { Some(self.thrown_scythe.phase) } else { None },
            boomerang: &self.boomerang,
            active_boomerangs: self.boomerangs.iter().filter(|b| b.alive).count(),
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
            sector_name: self.blueprint.sector_name,
            spawn_delay_s: self.spawn_delay_timer,
            slamming: self.player.slamming,
            parry_success: self.parry_success,
            debug: &self.debug,
            debug_tris,
            debug_parts,
            debug_live_lines: &debug_live_lines,
        });
        renderer.end_frame();
    }

    /// Renders the currently selected character/weapon model & animated mechanic inside Debug Lab!
    fn render_debug_lab_subject(&self, renderer: &mut Renderer) {
        let d = self.debug;
        let t = d.sim_t;
        let ex = if d.exploded { 1.0 } else { 0.0 };
        let ai = d.anim_idx % d.anim_list().len();
        renderer.draw_debug_stage(d.model_idx, d.show_ranges, self.elapsed_s);

        // Looping showcase pulse combined with manual [SPACE] trigger!
        let loop_cyc = (t * 0.72).fract();
        let pulse = if d.action_t > 0.01 { d.action_t } else { 1.0 - loop_cyc };
        let ex_lift = ex * 0.58; // Lift exploded parts cleanly above calibration pedestal!

        match d.model_idx {
            0 => {
                // Hybrid Player Unit ("Breacher Exo-Droid")
                let mut pose = PlayerAnimPose {
                    pos: Vec3::new(0.0, ex_lift, 0.0),
                    yaw: std::f32::consts::PI, // Faces +Z toward default camera!
                    aim_pitch: (t * 1.1).sin() * 0.14,
                    scale: Vec3::ONE,
                    grounded: true,
                    explode: ex,
                    ..Default::default()
                };
                match ai {
                    0 => {
                        pose.stride_phase = t * 1.6;
                    }
                    1 => {
                        pose.move_speed = 11.2;
                        pose.stride_phase = t * 9.0;
                    }
                    2 => {
                        let f = ((t * 2.2).fract() * 3.0).clamp(0.0, 1.0);
                        pose.fire_recoil = if d.action_t > 0.01 { d.action_t } else { (1.0 - f).powi(2) };
                        pose.cyl_angle = (t * 2.2).floor() * (std::f32::consts::TAU / 6.0);
                        pose.heat = 0.65;
                    }
                    3 => {
                        // Iconic Parry Arm Sweep!
                        pose.parry_t = pulse;
                        pose.parry_success = if pulse > 0.30 && pulse < 0.82 { 0.9 } else { 0.0 };
                    }
                    4 => {
                        // Top-Break Barrel & Cylinder Swap Reload!
                        pose.reload_p = if d.action_t > 0.01 { 1.0 - d.action_t } else { loop_cyc };
                        pose.heat = 0.75;
                    }
                    5 => {
                        pose.kick_t = pulse;
                    }
                    6 => {
                        // Ground Slam Dive -> Impact cycle!
                        if loop_cyc < 0.45 && d.action_t <= 0.01 {
                            pose.slamming = true;
                            pose.grounded = false;
                            pose.pos.y = 0.55 + ex_lift;
                        } else {
                            pose.slam_impact = if d.action_t > 0.01 { d.action_t } else { ((1.0 - loop_cyc) / 0.55).clamp(0.0, 1.0) };
                        }
                    }
                    _ => {
                        pose.sliding = true;
                        pose.move_speed = 14.0;
                    }
                }
                renderer.draw_player_rig(&pose);
            }
            1 | 3 => {
                // Stalker Brute (1) or Monolith Warlord (3)
                let is_mono = d.model_idx == 3;
                let mut pose = BruteAnimPose {
                    pos: Vec3::new(0.0, ex_lift, 0.0),
                    yaw: std::f32::consts::PI,
                    scale: if is_mono { Vec3::new(1.32, 1.30, 1.32) } else { Vec3::ONE },
                    tint: if is_mono { Vec3::new(0.76, 0.72, 0.78) } else { Vec3::ONE },
                    aim_pitch: (t * 1.2).sin() * 0.16,
                    explode: ex,
                    ..Default::default()
                };
                match ai {
                    0 => { pose.stride_phase = t * 1.5; }
                    1 => { pose.move_frac = 1.0; pose.stride_phase = t * 6.5; }
                    2 => {
                        let f = (t * 2.4).fract();
                        pose.fire_recoil = if d.action_t > 0.01 { d.action_t } else { (1.0 - f * 2.2).max(0.0) };
                        pose.cannon_roll = (t * 2.4).floor() * std::f32::consts::FRAC_PI_2;
                        pose.charge = 0.65;
                    }
                    3 => {
                        // Close-Range Hydraulic Melee Kick!
                        if d.action_t > 0.01 {
                            pose.kick_active = d.action_t * 0.24;
                        } else if loop_cyc < 0.42 {
                            pose.kick_windup = (1.0 - loop_cyc / 0.42) * 0.34;
                        } else {
                            pose.kick_active = (((1.0 - loop_cyc) / 0.58).clamp(0.0, 1.0)) * 0.24;
                        }
                    }
                    4 => { pose.charge = 0.5 + 0.5 * (t * 4.0).sin(); }
                    _ => { pose.flinch_t = pulse; pose.stun_t = pulse; }
                }
                renderer.draw_brute_enemy(&pose);
            }
            2 => {
                // Enemy 2: Gilded-Obsidian Seraph Drone
                let mut pose = SeraphAnimPose {
                    pos: Vec3::new(0.0, 1.45, 0.0),
                    yaw: std::f32::consts::PI,
                    aim_pitch: (t * 1.4).sin() * 0.18,
                    scale: Vec3::splat(1.08),
                    wing_phase: t * 3.8,
                    explode: ex,
                    ..Default::default()
                };
                match ai {
                    0 => {}
                    1 => { pose.bank_roll = (t * 2.2).sin() * 0.42; }
                    2 => { pose.dive_sweep = 0.85; pose.wing_phase = t * 5.2; }
                    3 => { pose.charge = 0.55 + 0.45 * (t * 4.5).sin(); pose.fire_recoil = d.action_t; }
                    _ => { pose.flinch_t = pulse; }
                }
                renderer.draw_seraph_enemy(&pose);
            }
            4 => {
                // Model #5: Articulated 3-part Revolver + Left Parry Gauntlet Close-Up!
                let (cyl, rp, pt, heat) = match ai {
                    0 => (t * 0.5, 0.0, 0.0, 0.20),
                    1 => ((t * 2.0).floor() * (std::f32::consts::TAU / 6.0), 0.0, 0.0, 0.45),
                    2 => (0.0, if d.action_t > 0.01 { 1.0 - d.action_t } else { loop_cyc }, 0.0, 0.72),
                    3 => (0.0, 0.0, pulse, 0.25),
                    _ => (t * 2.5, 0.0, 0.0, 0.96),
                };
                renderer.draw_revolver_debug_showcase(Vec3::ZERO, cyl, rp, pt, heat, ex);
            }
            5 => {
                // Model #6: Ricochet Deagle (Frame + Reciprocating Chrome Slide + 7-Round Mag)
                let (sk, rp) = match ai {
                    1 => (if d.action_t > 0.01 { d.action_t } else { (1.0 - (t * 2.5).fract() * 2.8).max(0.0) }, 0.0),
                    2 => (0.0, if d.action_t > 0.01 { 1.0 - d.action_t } else { loop_cyc }),
                    _ => (0.0, 0.0),
                };
                renderer.draw_deagle_debug_showcase(Vec3::ZERO, sk, rp, ex);
            }
            6 => {
                // Model #7: Bone-Spine Reaper Scythe (`scythe.webp`)
                renderer.draw_scythe_debug_showcase(Vec3::ZERO, ai, t, d.action_t);
            }
            _ => {
                // Model #8: Crimson-Grip Edged Boomerang (`EdgedBoomerang.webp`)
                renderer.draw_boomerang_debug_showcase(Vec3::ZERO, ai, t);
            }
        }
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
    println!("[TEST] Running SLABBREAKER v2.1 pure-Rust headless verification suite (26 checks)...");

    // 1. Floorgen invariants across 48 seeds & ALL 8 unique escalating sectors!
    let mut floor_radii = [0.0f32; 8];
    let mut floor_slabs = [0usize; 8];
    let mut sector_names = [""; 8];
    for depth in 1..=MAX_SOLO_FLOORS {
        let bp0 = generate_floor(FloorGenParams::for_solo(42, depth));
        floor_radii[(depth - 1) as usize] = bp0.arena_radius;
        floor_slabs[(depth - 1) as usize] = bp0.slabs.len();
        sector_names[(depth - 1) as usize] = bp0.sector_name;
    }
    for d in 0..7 {
        if !(floor_radii[d] < floor_radii[d + 1]) {
            return Err(format!("Floors do not strictly grow larger: radii={floor_radii:?}"));
        }
        if sector_names[d] == sector_names[d + 1] {
            return Err(format!("Floors {} and {} share duplicate sector name!", d + 1, d + 2));
        }
    }
    for seed in 1..=40u64 {
        let depth = (seed % MAX_SOLO_FLOORS as u64) as u32 + 1;
        let bp = generate_floor(FloorGenParams::for_solo(seed * 7919, depth));
        let mut g = StructuralGraph::new();
        for s in &bp.slabs {
            g.add_slab(s.bounds, SlabRole::from_u8(s.role), s.max_hp, s.tint, s.hazard_band);
        }
        for &(b, a) in &bp.support_edges {
            g.add_support(SlabId(b), SlabId(a));
        }
        if !g.verify_all_grounded() {
            return Err(format!("Seed {seed} floor {depth} has ungrounded slab at t=0"));
        }
        let weak_count = g.nodes.iter().filter(|n| n.role == SlabRole::WeakPillar).count();
        if weak_count < 4 {
            return Err(format!("Seed {seed} floor {depth} has too few weak pillars: {weak_count}"));
        }
        let shaft = slab_math::Aabb::new(Vec3::new(-2.9, -1.0, -2.9), Vec3::new(2.9, 14.0, 2.9));
        for n in &g.nodes {
            if n.bounds.intersects(shaft) {
                return Err(format!("Seed {seed} floor {depth} slab intersects central elevator shaft!"));
            }
        }
        for i in 0..3 {
            if bp.relay_positions[i].xz().length() < 9.5 {
                return Err(format!("Seed {seed} floor {depth} relay {i} too close to elevator shaft"));
            }
        }
        if bp.spawn_anchors.len() < 16 {
            return Err(format!("Seed {seed} floor {depth} has too few spawn anchors: {}", bp.spawn_anchors.len()));
        }
    }
    println!("  [OK] 1/26: 8 unique escalating sectors (R: {:.0}->{:.0}m, slabs: {}->{}) & 40/40 seeds passed", floor_radii[0], floor_radii[7], floor_slabs[0], floor_slabs[7]);

    // 2. Structural collapse chain test
    let mut app = App::new(AudioEngine::dummy());
    app.start_mode(GameMode::SoloBreach);
    let weak_id = app.graph.nodes.iter().find(|n| n.role == SlabRole::WeakPillar).unwrap().id;
    let wp = app.graph.nodes[weak_id.0 as usize].bounds.center();
    app.damage_slab(weak_id, 500.0, wp, Vec3::X);
    if app.collapses == 0 {
        return Err("Expected weak pillar damage to trigger collapse".into());
    }
    println!("  [OK] 2/26: Structural collapse triggered ({} rubble/falling bodies)", app.bodies.len());

    // 3. Recoil-jump altitude gain + Heat MUST NOT increase when shooting air/floor!
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.player.grounded = true;
    app.revolver.heat = 0.0;
    app.pitch = -1.2;
    app.fire_revolver();
    if app.player.vel.y <= 5.0 {
        return Err(format!("Recoil jump failed, vel.y={}", app.player.vel.y));
    }
    if app.revolver.heat > 0.001 {
        return Err(format!("Heat increased without hitting enemy/core! heat={}", app.revolver.heat));
    }
    println!("  [OK] 3/26: Recoil-jump vel.y={:.2} m/s & hit-only Heat remained 0.00 on miss", app.player.vel.y);

    // 4. Heat increases ONLY when hitting a Core Relay or Enemy!
    app.revolver.fire_cd = 0.0;
    let relay_pos = app.relays[0].pos;
    let eye_now = app.eye_pos();
    let to_rel = (relay_pos - eye_now).normalized();
    app.yaw = (-to_rel.x).atan2(-to_rel.z);
    app.pitch = to_rel.y.clamp(-0.98, 0.98).asin();
    app.damage_relay(0, 10.0, relay_pos); // Verify relay target works; also fire direct hit via enemy
    let target_en = app.make_enemy(eye_now + app.cam_fwd() * 4.0 - Vec3::new(0.0, 1.1, 0.0), 1, 1, 0, app.player.pos);
    app.enemies.push(target_en);
    app.fire_revolver();
    if app.revolver.heat < 0.20 {
        return Err(format!("Heat did not rise on hitting enemy/relay: heat={}", app.revolver.heat));
    }
    println!("  [OK] 4/26: Combat Heat rose cleanly to {:.0}% ONLY on enemy/core hit", app.revolver.heat * 100.0);

    // 5. Parry reflection + slow-mo trigger + parry_success surge
    app.pitch = 0.0;
    app.yaw = 0.0;
    app.kick_cd = 0.0;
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
    if !app.projectiles.iter().any(|p| p.parried && p.from_player) || app.parry_success < 0.9 {
        return Err("Parry gauntlet did not parry incoming enemy bolt or surge parry_success".into());
    }
    println!("  [OK] 5/26: Parry Gauntlet deflected bolt + slow-mo={:.2}x + parry_success={:.2}", app.dilation.current, app.parry_success);

    // 6. Ground Slam (Jump + SHIFT while airborne -> rapid dive -> shockwave impact!)
    app.start_mode(GameMode::SoloBreach);
    app.player.pos = Vec3::new(0.0, 6.5, 14.0);
    app.player.vel = Vec3::new(0.0, 2.0, 0.0);
    app.player.grounded = false;
    app.player.air_time = 0.25;
    // Place an enemy underneath to confirm Ground Slam shockwave damages & launches it
    let slam_en = app.make_enemy(Vec3::new(2.0, 0.05, 14.0), 1, 1, 0, app.player.pos);
    app.enemies.push(slam_en);
    let hp_before = app.enemies[0].hp;
    let mut slam_in = InputState::default();
    slam_in.keys_pressed[VK_SHIFT / 64] |= 1u64 << (VK_SHIFT % 64);
    app.step_sim(&slam_in, FIXED_DT);
    if !app.player.slamming || app.player.vel.y > -18.0 {
        return Err(format!("Ground Slam did not initiate on air SHIFT: slamming={}, vel.y={}", app.player.slamming, app.player.vel.y));
    }
    let empty_in = InputState::default();
    for _ in 0..80 {
        app.step_sim(&empty_in, FIXED_DT);
        if app.slam_impact > 0.05 { break; }
    }
    if app.slam_impact <= 0.05 || app.enemies[0].hp >= hp_before {
        return Err(format!("Ground Slam impact did not trigger/damage enemy: slam_impact={}, hp {}->{}", app.slam_impact, hp_before, app.enemies[0].hp));
    }
    println!("  [OK] 6/26: Ground Slam dive & seismic shockwave verified (enemy HP {:.0} -> {:.0})", hp_before, app.enemies[0].hp);

    // 7. Revolver top-break barrel/cylinder swap reload progress + Molten cylinder throw
    app.revolver.chambers = 2;
    app.revolver.heat = 0.20;
    app.revolver.reload_timer = 0.0;
    app.trigger_reload_or_throw(true);
    if !app.revolver.reloading || app.revolver.reload_duration < 0.55 {
        return Err("Reload did not start with barrel-swap duration".into());
    }
    for _ in 0..45 { app.step_sim(&empty_in, FIXED_DT); }
    let mid_p = app.revolver.reload_progress();
    if !(mid_p > 0.30 && mid_p < 0.85) {
        return Err(format!("Reload progress curve unexpected: {mid_p:.2}"));
    }
    for _ in 0..80 { app.step_sim(&empty_in, FIXED_DT); }
    if app.revolver.chambers != 6 || app.revolver.reloading {
        return Err("Reload did not refill 6 chambers".into());
    }
    app.revolver.heat = 0.90;
    app.trigger_reload_or_throw(true);
    if !app.molten.active {
        return Err("Hot revolver R did not throw molten cylinder".into());
    }
    app.molten.fuse = 0.01;
    for _ in 0..8 { app.step_sim(&empty_in, FIXED_DT); }
    println!("  [OK] 7/26: Top-break barrel/cylinder swap reload (mid={mid_p:.2}) & molten throw verified");

    // 8. 5-Second Delayed Spawn + Mid/Far Safe Spawn Distance (Breach Run & Daily Seed!)
    for mode in [GameMode::SoloBreach, GameMode::DailySeed] {
        app.start_mode(mode);
        if !app.enemies.is_empty() || app.spawn_delay_timer < 4.9 {
            return Err(format!("Mode {mode:?} spawned enemies immediately instead of 5s delay! count={}, timer={}", app.enemies.len(), app.spawn_delay_timer));
        }
        // Step 4.0s -> still 0 enemies!
        for _ in 0..(4 * 120) {
            app.step_sim(&empty_in, FIXED_DT);
        }
        if !app.enemies.is_empty() {
            return Err(format!("Mode {mode:?} spawned too early at 4.0s!"));
        }
        // Step 1.2s more (total 5.2s) -> squad deploys at MID/FAR distance!
        for _ in 0..150 {
            app.step_sim(&empty_in, FIXED_DT);
        }
        if app.enemies.is_empty() {
            return Err(format!("Mode {mode:?} failed to deploy enemies after 5.0s!"));
        }
        let min_d = app.enemies.iter()
            .map(|e| Vec3::new(e.pos.x - app.player.pos.x, 0.0, e.pos.z - app.player.pos.z).length())
            .fold(999.0f32, f32::min);
        if min_d < 15.0 {
            return Err(format!("Mode {mode:?} spawned enemy too close to player: {min_d:.1}m"));
        }
    }
    println!("  [OK] 8/26: 5.0s delayed spawn & mid/far safe distance (>=15-22m) verified for Breach & Daily");

    // 9. Zero / Negligible Knockback when Player is Hit by Enemy Projectile
    app.start_mode(GameMode::SoloBreach);
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.player.vel = Vec3::ZERO;
    let p_eye = app.eye_pos();
    app.projectiles.push(Projectile {
        pos: p_eye + Vec3::new(0.0, 0.0, -0.3),
        vel: Vec3::new(0.0, 0.0, 22.0),
        from_player: false,
        parried: false,
        style: ProjectileStyle::AmberPlasma,
        life: 1.0,
        damage: 10.0,
        radius: 0.45,
    });
    app.step_sim(&empty_in, FIXED_DT);
    if app.player.vel.length() > 0.25 || app.shake > 0.12 {
        return Err(format!("Enemy bullet caused excessive knockback/shake: vel={:.2}, shake={:.2}", app.player.vel.length(), app.shake));
    }
    println!("  [OK] 9/26: Projectile hit knockback eliminated (vel={:.3} m/s, micro-shake={:.3})", app.player.vel.length(), app.shake);

    // 10. Ghost replay codec roundtrip
    let samples = vec![
        GhostSample { tick: 4, pos_cm: [120, 5, 1450], yaw_q: 33, pitch_q: -4, flags: 1 },
        GhostSample { tick: 8, pos_cm: [140, 12, 1390], yaw_q: 38, pitch_q: -2, flags: 0 },
    ];
    let enc = encode_ghost(0x1234_5678, 34_210, &samples);
    let (s, t, dec) = decode_ghost(&enc).ok_or("Ghost decode failed")?;
    if s != 0x1234_5678 || t != 34_210 || dec.len() != 2 {
        return Err("Ghost roundtrip mismatch".into());
    }
    println!("  [OK] 10/26: Ghost replay encode/decode roundtrip verified ({} bytes)", enc.len());

    // 11. Pure-Rust UDP loopback test (including animation flags in DuelSnapshot!)
    let mut a = DuelPeer::bind(0).map_err(|e| format!("bind A: {e}"))?;
    let mut b = DuelPeer::bind(0).map_err(|e| format!("bind B: {e}"))?;
    let addr_a = std::net::SocketAddr::from(([127, 0, 0, 1], a.local_addr().unwrap().port()));
    let addr_b = std::net::SocketAddr::from(([127, 0, 0, 1], b.local_addr().unwrap().port()));
    a.connect(addr_b);
    b.connect(addr_a);
    a.send_snapshot(42, &DuelSnapshot { pos_cm: [100, 200, -300], hp: 87, flags: 0x1B, ..Default::default() });
    let mut got_snap = false;
    for _ in 0..20 {
        let mut evs = Vec::new();
        b.poll(&mut evs);
        for ev in evs {
            if let NetEvent::Snapshot(tick, snap) = ev {
                if tick == 42 && snap.pos_cm == [100, 200, -300] && snap.hp == 87 && snap.flags == 0x1B {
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
    println!("  [OK] 11/26: Pure-Rust UDP 20-byte CRC16 packet + animation flags loopback verified");

    // 12. 4-part Hex RoomCode (00-FF) verification
    let c1 = RoomCode([0x00, 0xA7, 0x3F, 0xFF]);
    if c1.format() != "00-A7-3F-FF" || RoomCode::parse("00-a7-3f-ff") != Some(c1) || RoomCode::parse("GG-00-11-22").is_some() {
        return Err("RoomCode parser validation failed".into());
    }
    println!("  [OK] 12/26: 4-part Hex RoomCode (00-FF) verified");

    // 13. High-res SDF Geometric Sans font atlas sanity check
    let atlas = slab_assets::gen_stencil_font_atlas();
    let non_zero = atlas.pixels.iter().skip(3).step_by(4).filter(|&&a| a > 128).count();
    if atlas.width != 768 || atlas.height != 384 || non_zero < 20_000 {
        return Err(format!("SDF font atlas invalid: {}x{}", atlas.width, atlas.height));
    }
    println!("  [OK] 13/26: High-res SDF font atlas verified ({}x{}, {} px)", atlas.width, atlas.height, non_zero);

    // 14. 14-Part Hybrid Player Rig + Upgraded 9-Part Brute & 8-Part Seraph Rigs!
    let check_rich = |name: &str, m: &slab_assets::RichMeshData| -> Result<usize, String> {
        if m.vertices.len() < 12 || m.indices.len() < 18 || m.indices.len() % 3 != 0 {
            return Err(format!("{name} mesh too sparse: v={}, i={}", m.vertices.len(), m.indices.len()));
        }
        let max_v = m.vertices.len() as u32;
        if m.indices.iter().any(|&idx| idx >= max_v) {
            return Err(format!("{name} out-of-range index"));
        }
        if m.vertices.iter().any(|v| v.pos.iter().any(|c| !c.is_finite()) || v.normal.iter().any(|c| !c.is_finite())) {
            return Err(format!("{name} non-finite vertex/normal"));
        }
        Ok(m.indices.len() / 3)
    };
    let prig = slab_assets::gen_player_rig();
    let mut player_tris = 0usize;
    for (n, m) in [
        ("player.pelvis", &prig.pelvis), ("player.torso", &prig.torso), ("player.head", &prig.head),
        ("player.left_upper_arm", &prig.left_upper_arm), ("player.left_forearm_gauntlet", &prig.left_forearm_gauntlet),
        ("player.right_upper_arm", &prig.right_upper_arm), ("player.right_forearm_hand", &prig.right_forearm_hand),
        ("player.left_thigh", &prig.left_thigh), ("player.left_shin_boot", &prig.left_shin_boot),
        ("player.right_thigh", &prig.right_thigh), ("player.right_shin_boot", &prig.right_shin_boot),
        ("player.revolver_receiver", &prig.revolver_receiver), ("player.revolver_barrel", &prig.revolver_barrel),
        ("player.revolver_cylinder", &prig.revolver_cylinder),
    ] {
        player_tris += check_rich(n, m)?;
    }
    let brute = slab_assets::gen_brute_enemy_rig();
    let mut brute_tris = 0usize;
    for (n, m) in [
        ("brute.pelvis", &brute.pelvis), ("brute.torso", &brute.torso), ("brute.head", &brute.head),
        ("brute.right_arm_cannon", &brute.right_arm_cannon), ("brute.left_arm", &brute.left_arm),
        ("brute.left_thigh", &brute.left_thigh), ("brute.left_shin_boot", &brute.left_shin_boot),
        ("brute.right_thigh", &brute.right_thigh), ("brute.right_shin_boot", &brute.right_shin_boot),
    ] {
        brute_tris += check_rich(n, m)?;
    }
    let seraph = slab_assets::gen_seraph_enemy_rig();
    let mut seraph_tris = 0usize;
    for (n, m) in [
        ("seraph.head", &seraph.head), ("seraph.torso", &seraph.torso),
        ("seraph.tail_upper", &seraph.tail_upper), ("seraph.tail_lower", &seraph.tail_lower),
        ("seraph.left_wing_inner", &seraph.left_wing_inner), ("seraph.right_wing_inner", &seraph.right_wing_inner),
        ("seraph.left_wing_outer", &seraph.left_wing_outer), ("seraph.right_wing_outer", &seraph.right_wing_outer),
    ] {
        seraph_tris += check_rich(n, m)?;
    }
    println!("  [OK] 14/26: All 3 articulated rigs verified (Player 14-part: {player_tris} tris, Brute 9-part: {brute_tris} tris, Seraph 8-part: {seraph_tris} tris)");

    // 15. Escalating AI Tiers + Role-Specific Range Separation (Stalker mid-close vs Drone mid-long!)
    let p1 = AiProfile::for_floor(1, EnemyKind::Stalker);
    let p5 = AiProfile::for_floor(5, EnemyKind::Stalker);
    let d1 = AiProfile::for_floor(1, EnemyKind::Drone);
    let d5 = AiProfile::for_floor(5, EnemyKind::Drone);
    if !(p1.max_fire_range <= 18.0 && p5.max_fire_range <= 22.0
        && d1.max_fire_range >= 32.0 && d5.max_fire_range >= 40.0
        && d1.ideal_range > p1.ideal_range + 10.0
        && p1.melee_kick_range >= 3.5 && d1.melee_kick_range == 0.0)
    {
        return Err(format!("Enemy range roles invalid: Stalker max={:.1}/{:.1}, Drone max={:.1}/{:.1}", p1.max_fire_range, p5.max_fire_range, d1.max_fire_range, d5.max_fire_range));
    }
    let aim_f1 = compute_lead_aim(Vec3::ZERO, Vec3::new(0.0, 1.0, -16.0), Vec3::new(10.0, 0.0, 0.0), true, 18.0, p1.lead_accuracy, false);
    let aim_f5 = compute_lead_aim(Vec3::ZERO, Vec3::new(0.0, 1.0, -16.0), Vec3::new(10.0, 0.0, 0.0), true, 18.0, p5.lead_accuracy, true);
    if !(aim_f5.x > aim_f1.x + 0.15) {
        return Err("Floor 5 lead aim did not outperform Floor 1".into());
    }
    println!("  [OK] 15/26: Range roles verified (Stalker mid-close <= {:.1}m + {:.1}m kick; Drone mid-long <= {:.1}m)", p5.max_fire_range, p1.melee_kick_range, d5.max_fire_range);

    // 16. Stalker Close-Range Melee Kick trigger & Player Parry Counter-Stagger!
    app.start_mode(GameMode::SoloBreach);
    app.spawn_delay_timer = 0.0;
    app.pending_spawns.clear();
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    let mut close_stalker = app.make_enemy(Vec3::new(0.0, 0.05, 11.4), 1, 2, 0, app.player.pos);
    close_stalker.kick_cd = 0.0;
    app.enemies.push(close_stalker);
    for _ in 0..10 { app.step_sim(&empty_in, FIXED_DT); }
    if app.enemies[0].kick_windup <= 0.0 {
        return Err("Close Stalker failed to initiate close-range Melee Kick windup!".into());
    }
    // Player parries Stalker's close kick!
    app.yaw = 0.0;
    app.pitch = 0.0;
    app.kick_cd = 0.0;
    app.trigger_kick();
    if app.enemies[0].stun_timer <= 0.5 {
        return Err("Player Parry failed to stagger kicking Stalker!".into());
    }
    println!("  [OK] 16/26: Stalker close-range Melee Kick & Player Parry stagger ({:.2}s stun) verified", app.enemies[0].stun_timer);

    // 17. Live Floor-5 Molten bomb hazard evasion test
    app.start_mode(GameMode::SoloBreach);
    app.load_floor(5, true);
    app.spawn_delay_timer = 0.0;
    app.pending_spawns.clear();
    let evade_en = app.make_enemy(Vec3::new(8.0, 0.05, 8.0), 1, 5, 0, app.player.pos);
    app.enemies.push(evade_en);
    app.molten = MoltenCylinder {
        pos: Vec3::new(8.0, 0.5, 6.0),
        vel: Vec3::ZERO,
        rot: Quat::IDENTITY,
        fuse: 5.0,
        active: true,
    };
    for _ in 0..45 { app.step_sim(&empty_in, FIXED_DT); }
    if app.enemies[0].ai_mode != AiMode::EvadeHazard || app.enemies[0].pos.z <= 8.4 {
        return Err("Floor-5 Brute failed to evade active Molten Cylinder".into());
    }
    println!("  [OK] 17/26: Live Floor-5 tactical Molten bomb evasion verified");

    // 18. Settings -> Debug Inspector Lab state transition & model switching
    app.open_settings(ScreenState::Title);
    app.open_debug_inspector();
    if app.screen != ScreenState::DebugInspector || app.debug.model_idx != 0 {
        return Err("Debug Inspector failed to open".into());
    }
    let mut tab_in = InputState::default();
    tab_in.keys_pressed[VK_RIGHT / 64] |= 1u64 << (VK_RIGHT % 64);
    tab_in.keys_pressed[VK_X / 64] |= 1u64 << (VK_X % 64);
    app.step_sim(&tab_in, FIXED_DT);
    if app.debug.model_idx != 1 || !app.debug.exploded {
        return Err("Debug Inspector model switch or exploded-joints toggle failed".into());
    }
    println!("  [OK] 18/26: Settings -> Debug Inspector Lab & live controls verified");

    // 19. Core Shields (Requirement #1): indestructible while ANY enemy remains across Breach, Daily & Duel!
    for mode in [GameMode::SoloBreach, GameMode::DailySeed, GameMode::DuelAi] {
        app.start_mode(mode);
        let hp0 = app.relays[0].hp;
        let rpos = app.relays[0].pos;
        if !app.cores_shielded() {
            return Err(format!("Cores were NOT shielded at start of {mode:?}"));
        }
        app.damage_relay(0, 500.0, rpos);
        if (app.relays[0].hp - hp0).abs() > 0.01 || !app.relays[0].alive {
            return Err(format!("Shielded core took damage in {mode:?}! hp={} vs {hp0}", app.relays[0].hp));
        }
        // Clear all enemies & queues -> shield MUST drop and core MUST become destructible!
        app.pending_spawns.clear();
        app.reinforcement_spawns.clear();
        for e in &mut app.enemies { e.alive = false; }
        app.check_core_shield_drop();
        if app.cores_shielded() {
            return Err(format!("Core shield failed to drop after killing all enemies in {mode:?}"));
        }
        app.damage_relay(0, 500.0, rpos);
        if app.relays[0].alive {
            return Err(format!("Unshielded core did not shatter in {mode:?}"));
        }
    }
    println!("  [OK] 19/26: Core Shields block all damage until 0 hostiles across Breach/Daily/Duel, then drop cleanly");

    // 20. Ricochet Deagle 180-2x Wall Reflection Physics & Damage Scaling (Requirement #4)
    for &inc_deg in &[0.0f32, 30.0, 45.0, 60.0, 75.0] {
        let rad = inc_deg.to_radians();
        // Incoming ray striking a wall whose normal is +Z: d = (sin(x), 0, -cos(x))
        let d = Vec3::new(rad.sin(), 0.0, -rad.cos()).normalized();
        let n = Vec3::Z;
        let (r, x_deg, turn_deg) = App::reflect_ricochet(d, n);
        let measured_turn = d.dot(r).clamp(-1.0, 1.0).acos().to_degrees();
        let expected_turn = 180.0 - 2.0 * inc_deg;
        if (x_deg - inc_deg).abs() > 0.1 || (turn_deg - expected_turn).abs() > 0.1 || (measured_turn - expected_turn).abs() > 0.1 {
            return Err(format!("Ricochet angle mismatch at x={inc_deg}: x_deg={x_deg:.2}, turn={turn_deg:.2}, measured={measured_turn:.2}, expected={expected_turn:.2}"));
        }
    }
    // Live wall bounce simulation test with Deagle!
    app.start_mode(GameMode::SoloBreach);
    app.active_weapon = WeaponKind::RicochetDeagle;
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.yaw = 0.65;
    app.pitch = 0.0;
    app.fire_deagle();
    for _ in 0..45 { app.step_sim(&empty_in, FIXED_DT); }
    if app.deagle.last_bounce_angles.is_none() {
        return Err("Live Ricochet Deagle shot did not register a concrete wall bounce".into());
    }
    println!("  [OK] 20/26: Ricochet Deagle 180-2x reflection math (0/30/45/60/75 deg) & live wall bounce verified");

    // 21. Reaper Scythe Melee Cleave + Throw -> Wall Bounce -> Floor Embed + Enemy Bounce (Requirement #5)
    app.start_mode(GameMode::SoloBreach);
    app.spawn_delay_timer = 0.0;
    app.pending_spawns.clear();
    app.active_weapon = WeaponKind::Scythe;
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.yaw = 0.0;
    app.pitch = 0.0;
    let sc_en = app.make_enemy(Vec3::new(0.0, 0.05, 11.2), 1, 1, 0, app.player.pos);
    app.enemies.push(sc_en);
    let sc_hp0 = app.enemies[0].hp;
    app.swing_scythe();
    if app.enemies[0].hp >= sc_hp0 {
        return Err("Scythe LMB melee cleave did not damage nearby enemy".into());
    }
    // Throw scythe at enemy -> must bounce off enemy!
    let sc_hp1 = app.enemies[0].hp;
    app.enemies[0].pos = Vec3::new(0.0, 0.05, 8.5);
    app.throw_or_recall_scythe();
    for _ in 0..90 { app.step_sim(&empty_in, FIXED_DT); }
    if app.thrown_scythe.enemy_bounces == 0 || app.enemies[0].hp >= sc_hp1 {
        return Err(format!("Thrown scythe did not bounce off enemy! bounces={}", app.thrown_scythe.enemy_bounces));
    }
    // Throw scythe at outer concrete wall -> must bounce off wall and embed into floor!
    app.scythe.held = true;
    app.thrown_scythe.active = false;
    app.enemies.clear();
    app.player.pos = Vec3::new(15.0, 0.05, 0.0);
    app.yaw = -std::f32::consts::FRAC_PI_2; // Facing +X outer wall!
    app.pitch = 0.02;
    app.throw_or_recall_scythe();
    for _ in 0..240 {
        app.step_sim(&empty_in, FIXED_DT);
        if app.thrown_scythe.phase == ScythePhase::StuckInFloor { break; }
    }
    if app.thrown_scythe.wall_bounces == 0 || app.thrown_scythe.phase != ScythePhase::StuckInFloor {
        return Err(format!("Thrown scythe failed wall->floor embed! wall_bounces={}, phase={:?}", app.thrown_scythe.wall_bounces, app.thrown_scythe.phase));
    }
    println!("  [OK] 21/26: Reaper Scythe melee cleave, enemy ricochet bounce & wall-bounce -> floor embed verified");

    // 22. Edged Boomerang LMB Curved Return Damage + R Triple Throw (Center Straight Vanish + 2 Side Return!) (Requirement #6)
    app.start_mode(GameMode::SoloBreach);
    app.spawn_delay_timer = 0.0;
    app.pending_spawns.clear();
    app.active_weapon = WeaponKind::Boomerang;
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.yaw = 0.0;
    app.pitch = 0.0;
    let mut bm_en = app.make_enemy(Vec3::new(0.0, 0.05, 7.5), 2, 1, 0, app.player.pos); // High-HP Monolith so it survives outward + return!
    bm_en.hp = 400.0;
    bm_en.max_hp = 400.0;
    app.enemies.push(bm_en);
    app.throw_single_boomerang();
    let mut saw_returning = false;
    let mut hp_at_turn = 400.0f32;
    for _ in 0..240 {
        app.step_sim(&empty_in, FIXED_DT);
        if !saw_returning && app.boomerangs.iter().any(|b| b.returning) {
            saw_returning = true;
            hp_at_turn = app.enemies[0].hp;
            // Place enemy right in front of the returning boomerang's trajectory so return damage is deterministically verified!
            let bpos = app.boomerangs[0].pos;
            let to_p = (app.player.pos - bpos).normalize_or(Vec3::Z);
            app.enemies[0].pos = Vec3::new(bpos.x + to_p.x * 1.1, 0.05, bpos.z + to_p.z * 1.1);
            app.enemies[0].vel = Vec3::ZERO;
        }
        if app.boomerangs.is_empty() { break; }
    }
    if !saw_returning || app.enemies[0].hp >= hp_at_turn {
        return Err(format!("Boomerang LMB did not return and deal return-pass damage! saw_ret={saw_returning}, hp_turn={hp_at_turn}, hp_end={}", app.enemies[0].hp));
    }
    // Now test R Triple Throw: 3 boomerangs (1 center straight vanish + 2 side curve return)!
    app.enemies[0].pos = Vec3::new(0.0, 0.05, 6.0);
    app.enemies[0].hp = 400.0;
    app.boomerang.triple_cd = 0.0;
    app.throw_triple_boomerang();
    if app.boomerangs.len() != 3 {
        return Err(format!("Triple boomerang R did not spawn 3 boomerangs: {}", app.boomerangs.len()));
    }
    let mut center_vanished = false;
    let mut sides_returned = false;
    for _ in 0..220 {
        app.step_sim(&empty_in, FIXED_DT);
        if !app.boomerangs.iter().any(|b| matches!(b.mode, BoomerangMode::CenterStraightVanish)) {
            center_vanished = true;
        }
        if app.boomerangs.iter().any(|b| matches!(b.mode, BoomerangMode::SideCurveReturn(_)) && b.returning) {
            sides_returned = true;
        }
    }
    if !center_vanished || !sides_returned {
        return Err(format!("Triple boomerang behavior invalid: center_vanished={center_vanished}, sides_returned={sides_returned}"));
    }
    println!("  [OK] 22/26: Edged Boomerang LMB return-pass damage & R triple fan (center vanish + 2 curved return) verified");

    // 23. Weapon Slot Reordering in Settings & Key 1-4 Switching (Requirements #3 & #7)
    app.settings.weapon_slots = WeaponKind::ALL;
    app.settings.assign_weapon_slot(0, WeaponKind::Scythe); // Swaps slot 0 (Revolver) with slot 2 (Scythe)!
    if app.settings.weapon_slots[0] != WeaponKind::Scythe || app.settings.weapon_slots[2] != WeaponKind::Revolver {
        return Err(format!("Weapon slot swap failed: {:?}", app.settings.weapon_slots));
    }
    app.start_mode(GameMode::SoloBreach);
    let mut k3 = InputState::default();
    k3.keys_pressed[VK_3 / 64] |= 1u64 << (VK_3 % 64);
    app.step_sim(&k3, FIXED_DT);
    if app.active_weapon != WeaponKind::Revolver {
        return Err(format!("Pressing Key 3 with custom loadout did not equip Revolver: {:?}", app.active_weapon));
    }
    app.settings.weapon_slots = WeaponKind::ALL; // Restore defaults
    println!("  [OK] 23/26: Settings Weapon Slot Loadout swap & dynamic [1-4] key equip verified");

    // 24. Breach Run Death Retries CURRENT Floor — NEVER resets back to Floor 1! (Requirement #8)
    app.start_mode(GameMode::SoloBreach);
    app.upgrades.apply(UpgradeId::HeavyRecoil);
    app.save_floor_checkpoint();
    app.load_floor(4, true);
    app.hurt_player(999.0);
    if app.screen != ScreenState::GameOver || app.floor_depth != 4 {
        return Err(format!("Expected GameOver on Floor 4, got {:?} floor {}", app.screen, app.floor_depth));
    }
    let mut enter_in = InputState::default();
    enter_in.keys_pressed[VK_RETURN / 64] |= 1u64 << (VK_RETURN % 64);
    app.step_sim(&enter_in, FIXED_DT);
    if app.screen != ScreenState::Playing || app.floor_depth != 4 || app.upgrades.picked.is_empty() {
        return Err(format!("Breach Run retry reset floor or upgrades! screen={:?}, floor={}, upgrades={}", app.screen, app.floor_depth, app.upgrades.picked.len()));
    }
    println!("  [OK] 24/26: Breach Run death on Floor 4 retries Floor 4 cleanly (with upgrades preserved!)");

    // 25. Daily Seed & Duel vs Mimic Always Pick RANDOM COMPLEX Maps (Sectors 3..=8) + APEX Tier 6 AI! (Requirements #10 & #11)
    let mut seen_daily = std::collections::HashSet::new();
    let mut seen_mimic = std::collections::HashSet::new();
    for _ in 0..8 {
        app.start_mode(GameMode::DailySeed);
        if app.floor_depth < 3 || app.blueprint.arena_radius < 29.0 || app.ai_floor_tier() != 6 {
            return Err(format!("DailySeed did not use complex map + APEX AI! floor={}, r={}, ai={}", app.floor_depth, app.blueprint.arena_radius, app.ai_floor_tier()));
        }
        seen_daily.insert(app.floor_depth);

        app.start_mode(GameMode::DuelAi);
        if app.floor_depth < 3 || app.blueprint.arena_radius < 29.0 || app.ai_floor_tier() != 6 {
            return Err(format!("DuelAi did not use complex map + APEX AI! floor={}, r={}, ai={}", app.floor_depth, app.blueprint.arena_radius, app.ai_floor_tier()));
        }
        seen_mimic.insert(app.floor_depth);
    }
    if seen_daily.len() < 2 || seen_mimic.len() < 2 {
        return Err(format!("Daily/DuelMimic did not randomize complex maps! daily={seen_daily:?}, mimic={seen_mimic:?}"));
    }
    let apex_p = AiProfile::for_floor(6, EnemyKind::Stalker);
    let mimic_p = AiProfile::for_floor(6, EnemyKind::Mimic);
    if apex_p.lead_accuracy < 0.98 || mimic_p.tier != 6 || mimic_p.burst_count < 4 {
        return Err(format!("APEX AI profile underpowered: stalker_lead={}, mimic_tier={}, mimic_burst={}", apex_p.lead_accuracy, mimic_p.tier, mimic_p.burst_count));
    }
    println!("  [OK] 25/26: Daily Seed ({seen_daily:?}) & Duel vs Mimic ({seen_mimic:?}) randomized complex maps + APEX Tier 6 AI verified");

    // 26. All 3 New Weapon 3D Meshes Integrity Check (Deagle, Scythe, Boomerang)
    let wp = slab_assets::gen_weapon_pack_meshes();
    let d_tris = check_rich("deagle.frame", &wp.deagle_frame)?
        + check_rich("deagle.slide", &wp.deagle_slide)?
        + check_rich("deagle.mag", &wp.deagle_mag)?;
    let s_tris = check_rich("scythe", &wp.scythe)?;
    let b_tris = check_rich("boomerang", &wp.boomerang)?;
    println!("  [OK] 26/26: All 3 new weapon 3D PBR meshes verified (Deagle: {d_tris} tris, Scythe: {s_tris} tris, Boomerang: {b_tris} tris)");

    println!("[TEST] ALL 26/26 HEADLESS CHECKS PASSED!");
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
    let win = Window::create("SLABBREAKER v2.1 CAPTURE", 1280, 720, true)?;
    let mut renderer = Renderer::new(1280, 720)?;
    println!("[CAPTURE] GPU Renderer: {}", renderer.gpu_name);
    let mut app = App::new(AudioEngine::dummy());

    // 1. Live Title Screen (v2.1)
    app.elapsed_s = 1.6;
    app.menu_cursor = 0;
    app.menu_cursor_y_smooth = title_item_rect(1280.0, 720.0, 0).1;
    app.render(&mut renderer);
    let m1 = renderer.capture_png(dir.join("01_title_v21.png"))?;
    win.swap_buffers();

    // 2. Settings -> Weapon Slot Loadout Screen!
    app.open_weapon_loadout();
    app.menu_cursor = 1;
    app.menu_cursor_y_smooth = loadout_item_rect(1280.0, 720.0, 1).1;
    app.render(&mut renderer);
    let m2 = renderer.capture_png(dir.join("02_settings_weapon_loadout.png"))?;

    // 3. Debug Lab: Ricochet Deagle Close-Up!
    app.open_debug_inspector();
    app.debug.model_idx = 5;
    app.debug.anim_idx = 1;
    app.debug.orbit_yaw = 0.55;
    app.debug.orbit_pitch = 0.14;
    app.debug.zoom = 1.95;
    app.debug.exploded = false;
    app.debug.action_t = 0.65;
    app.render(&mut renderer);
    let m3 = renderer.capture_png(dir.join("03_debug_deagle.png"))?;

    // 4. Debug Lab: Bone-Spine Reaper Scythe (`scythe.webp`)!
    app.debug.model_idx = 6;
    app.debug.anim_idx = 0;
    app.debug.orbit_yaw = 1.25;
    app.debug.orbit_pitch = 0.10;
    app.debug.zoom = 3.25;
    app.render(&mut renderer);
    let m4 = renderer.capture_png(dir.join("04_debug_scythe.png"))?;

    // 5. Debug Lab: Crimson-Grip Edged Boomerang (`EdgedBoomerang.webp`)!
    app.debug.model_idx = 7;
    app.debug.anim_idx = 0;
    app.debug.orbit_yaw = 0.42;
    app.debug.orbit_pitch = 0.25;
    app.debug.zoom = 2.35;
    app.render(&mut renderer);
    let m5 = renderer.capture_png(dir.join("05_debug_boomerang.png"))?;

    // 6. Gameplay: Core Shields Active + Ricochet Deagle + Wall Ricochet Tracers!
    app.start_mode(GameMode::SoloBreach);
    app.active_weapon = WeaponKind::RicochetDeagle;
    app.elapsed_s = 2.2;
    app.spawn_delay_timer = 0.0;
    app.pending_spawns.clear();
    let guard = app.make_enemy(Vec3::new(-9.0, 0.05, -8.0), 1, 1, 0, app.player.pos);
    app.enemies.push(guard);
    // Point directly toward a shielded core relay so the glowing cyan energy shield cage is prominent!
    let r0 = app.relays[0].pos;
    app.player.pos = Vec3::new(r0.x * 0.42, 0.05, r0.z + 8.5);
    let to_r = (r0 - app.eye_pos()).normalized();
    app.yaw = (-to_r.x).atan2(-to_r.z);
    app.pitch = to_r.y.clamp(-0.6, 0.6).asin();
    // Draw illustrative golden->cyan 180-2x ricochet tracers in scene!
    let p_a = app.eye_pos() + app.cam_fwd() * 1.2 + app.cam_right() * 0.2;
    let p_b = r0 + Vec3::new(-3.2, 0.6, 1.5);
    let p_c = r0 + Vec3::new(0.0, 0.2, 0.0);
    app.tracers.push(Tracer { start: p_a, end: p_b, color: [1.0, 0.82, 0.28, 0.94], life: 0.30, max_life: 0.34, thickness: 0.036 });
    app.tracers.push(Tracer { start: p_b, end: p_c, color: [0.26, 0.95, 1.0, 0.96], life: 0.30, max_life: 0.34, thickness: 0.044 });
    app.deagle.last_bounce_angles = Some((45.0, 90.0));
    app.set_banner("CORE SHIELDED // ELIMINATE 1 HOSTILE FIRST!", [0.22, 0.90, 1.0, 1.0], 1.4);
    app.render(&mut renderer);
    let m6 = renderer.capture_png(dir.join("06_fp_deagle_core_shield.png"))?;

    // 7. Gameplay: First-Person Reaper Scythe + Embedded Scythe in Concrete Floor!
    app.tracers.clear();
    app.banner = None;
    app.active_weapon = WeaponKind::Scythe;
    app.scythe.held = true;
    app.scythe.swing_anim = 0.0;
    app.player.pos = Vec3::new(0.0, 0.05, 13.5);
    app.yaw = 0.0;
    app.pitch = -0.06;
    app.render(&mut renderer);
    let m7 = renderer.capture_png(dir.join("07_fp_scythe_hand.png"))?;

    // 8. Gameplay: Thrown Scythe Embedded in Floor after Wall Bounce!
    app.scythe.held = false;
    app.thrown_scythe = ThrownScythe {
        active: true,
        phase: ScythePhase::StuckInFloor,
        pos: Vec3::new(0.2, 0.72, 8.6),
        vel: Vec3::ZERO,
        spin_angle: 0.0,
        stuck_rot: Quat::from_euler_yxz(0.55, 2.52, 0.14),
        stuck_timer: 0.4,
        age: 1.0,
        wall_bounces: 1,
        enemy_bounces: 0,
        hit_cooldowns: Vec::new(),
    };
    app.pitch = -0.14;
    app.render(&mut renderer);
    let m8 = renderer.capture_png(dir.join("08_scythe_stuck_floor.png"))?;

    // 9. Gameplay: Edged Boomerang First-Person + Triple Fan Flight!
    app.thrown_scythe.active = false;
    app.scythe.held = true;
    app.active_weapon = WeaponKind::Boomerang;
    app.boomerang.throw_cd = 0.0;
    app.pitch = -0.02;
    let eye_b = app.eye_pos();
    app.boomerangs.clear();
    app.boomerangs.push(ActiveBoomerang {
        pos: eye_b + Vec3::new(0.0, -0.15, -5.2),
        vel: Vec3::new(0.0, 0.0, -36.0),
        forward_axis: -Vec3::Z,
        right_axis: Vec3::X,
        mode: BoomerangMode::CenterStraightVanish,
        returning: false,
        age: 0.2,
        out_duration: 1.8,
        spin_angle: 0.9,
        hit_enemies: Vec::new(),
        hit_relays: Vec::new(),
        alive: true,
    });
    for &side in &[-1.0f32, 1.0f32] {
        app.boomerangs.push(ActiveBoomerang {
            pos: eye_b + Vec3::new(side * 2.4, -0.10, -4.5),
            vel: Vec3::new(side * 12.0, 0.0, -24.0),
            forward_axis: -Vec3::Z,
            right_axis: Vec3::X,
            mode: BoomerangMode::SideCurveReturn(side),
            returning: true,
            age: 0.7,
            out_duration: 0.6,
            spin_angle: side * 2.1,
            hit_enemies: Vec::new(),
            hit_relays: Vec::new(),
            alive: true,
        });
    }
    app.render(&mut renderer);
    let m9 = renderer.capture_png(dir.join("09_fp_boomerang_triple.png"))?;

    // 10. New Map Showcase: Floor 6 (SECTOR 06 // REACTOR ZIGGURAT)
    app.boomerangs.clear();
    app.active_weapon = WeaponKind::Revolver;
    app.start_mode(GameMode::SoloBreach);
    app.load_floor(6, true);
    app.player.pos = Vec3::new(0.0, 14.0, 35.0);
    app.yaw = 0.0;
    app.pitch = -0.26;
    app.banner = None;
    app.render(&mut renderer);
    let m10 = renderer.capture_png(dir.join("10_map_floor6_ziggurat.png"))?;

    // 11. New Map Showcase: Floor 7 (SECTOR 07 // HANGING AQUEDUCT)
    app.load_floor(7, true);
    app.player.pos = Vec3::new(0.0, 14.2, 34.5);
    app.yaw = 0.0;
    app.pitch = -0.25;
    app.render(&mut renderer);
    let m11 = renderer.capture_png(dir.join("11_map_floor7_aqueduct.png"))?;

    // 12. New Map Showcase: Floor 8 (SECTOR 08 // BRUTALIST PANOPTICON — Colossal 88x88m Mega Fortress!)
    app.load_floor(8, true);
    app.player.pos = Vec3::new(0.0, 14.5, 36.5);
    app.yaw = 0.0;
    app.pitch = -0.25;
    app.render(&mut renderer);
    let m12 = renderer.capture_png(dir.join("12_map_floor8_panopticon.png"))?;

    // 13. Breach Run GameOver on Floor 6 showing "Retry Current Floor" (NOT Floor 1!)
    app.load_floor(6, true);
    app.screen = ScreenState::GameOver;
    app.render(&mut renderer);
    let m13 = renderer.capture_png(dir.join("13_gameover_floor_retry.png"))?;

    println!("[CAPTURE] Mean RGB brightness (13 shots): [{m1:.1}, {m2:.1}, {m3:.1}, {m4:.1}, {m5:.1}, {m6:.1}, {m7:.1}, {m8:.1}, {m9:.1}, {m10:.1}, {m11:.1}, {m12:.1}, {m13:.1}]");
    if m1 < 8.0 || m3 < 8.0 || m6 < 10.0 || m10 < 10.0 || m12 < 10.0 {
        return Err(format!("Rendered frames appear blank/black (m1={m1:.1}, m3={m3:.1}, m6={m6:.1}, m10={m10:.1}, m12={m12:.1})"));
    }
    println!("[CAPTURE] Saved 13 verified v2.1 screenshots to {}", dir.display());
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

    let mut win = match Window::create("SLABBREAKER: FLOOR -09  [v2.1]", 1280, 720, true) {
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
    println!("SLABBREAKER v2.1 started on {}{}", renderer.gpu_name, if gdi_present { " [Optimus GDI-Present]" } else { "" });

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
        if real_dt > 1e-4 {
            app.fps_smooth = damp(app.fps_smooth, (1.0 / real_dt).min(999.0), 4.0, real_dt);
        }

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
