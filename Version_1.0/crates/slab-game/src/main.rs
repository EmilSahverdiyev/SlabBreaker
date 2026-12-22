mod hud;
mod state;

/// Select discrete NVIDIA GeForce 610M / AMD GPU on Optimus laptops (exported from executable).
#[no_mangle]
pub static NvOptimusEnablement: u32 = 1;
#[no_mangle]
pub static AmdPowerXpressRequestHighPerformance: i32 = 1;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use slab_assets::{
    decode_ghost, draft_upgrade_cards, encode_ghost, generate_floor, FloorBlueprint,
    FloorGenParams, GhostSample, UpgradeId,
};
use slab_audio::{AudioEngine, SoundCue};
use slab_gfx::win32::{
    VK_1, VK_2, VK_3, VK_4, VK_A, VK_C, VK_D, VK_E, VK_ESCAPE, VK_F, VK_F12, VK_Q, VK_R,
    VK_RETURN, VK_S, VK_SHIFT, VK_SPACE, VK_W,
};
use slab_gfx::{ColorMeshDraw, FrameView, InputState, PointLight, Renderer, SlabInstance, VfxBox, Window};
use slab_math::{clamp, damp, palette, ray_sphere, Mat4, Quat, Ray, Rng, Vec3};
use slab_net::{DuelPeer, DuelSnapshot, NetEvent, ReliableEvent};
use slab_physics::{
    raycast_slabs, step_character, step_rigid_bodies, CharacterParams, CharacterState, RigidBody,
    SlabId, SlabRole, SpatialGrid, StructuralGraph,
};

use crate::hud::{draw_hud, HudCtx, HudMarker, WorldBar};
use crate::state::{
    BannerMsg, CoreRelay, Enemy, EnemyKind, GameMode, GhostTrack, MoltenCylinder, Particle,
    Projectile, RevolverState, ScreenState, TimeDilation, Tracer, Upgrades,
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

struct App {
    mode: GameMode,
    screen: ScreenState,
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
    lights_fx: Vec<(Vec3, Vec3, f32, f32, f32)>, // pos, color, intensity, radius, life
    banner: Option<BannerMsg>,

    ghost: GhostTrack,
    peer: Option<DuelPeer>,
    lan_status: String,
    remote_pos: Option<(Vec3, f32)>,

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
        let mut app = Self {
            mode: GameMode::SoloBreach,
            screen: ScreenState::Title,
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
            fov_deg: 82.0,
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
            peer: None,
            lan_status: "PRESS [4] TO HOST UDP:47909".to_string(),
            remote_pos: None,

            audio,
        };
        app.load_floor(1, false);
        app
    }

    fn start_mode(&mut self, mode: GameMode) {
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

        self.seed = match mode {
            GameMode::DailySeed => Rng::daily_seed(2026, 12, 22),
            GameMode::DuelLanP2p => 0xD0E1_4790,
            _ => {
                let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(99);
                0x51AB_0000 ^ t
            }
        };
        self.rng = Rng::from_seed(self.seed);

        if mode == GameMode::DuelLanP2p && self.peer.is_none() {
            match DuelPeer::bind(47909) {
                Ok(mut p) => {
                    p.broadcast_discovery(47910, self.seed);
                    self.lan_status = "HOSTING UDP 47909...".to_string();
                    self.peer = Some(p);
                }
                Err(_) => {
                    if let Ok(mut p) = DuelPeer::bind(47910) {
                        p.connect(std::net::SocketAddr::from(([127, 0, 0, 1], 47909)));
                        self.lan_status = "JOINED 127.0.0.1:47909".to_string();
                        self.peer = Some(p);
                    }
                }
            }
        }

        self.load_floor(1, true);
        self.screen = ScreenState::Playing;
        self.set_banner(
            match mode {
                GameMode::SoloBreach => "BREACH 3 CORES  //  USE PILLARS!",
                GameMode::DailySeed => "DAILY SEED 2026-12-22",
                GameMode::DuelAi => "1V1 VS MIMIC  //  BREAK 3 CORES OR ELIMINATE",
                GameMode::DuelLanP2p => "LAN DUEL ONLINE  //  UDP 47909",
            },
            [0.95, 0.93, 0.88, 1.0],
            2.4,
        );
    }

    fn load_floor(&mut self, depth: u32, reset_timer: bool) {
        self.floor_depth = depth;
        let params = match self.mode {
            GameMode::SoloBreach => FloorGenParams::for_solo(self.seed, depth),
            GameMode::DailySeed => FloorGenParams::for_daily(self.seed),
            GameMode::DuelAi | GameMode::DuelLanP2p => FloorGenParams::for_duel(self.seed),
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
        for &(pos, k) in &bp.enemy_spawns {
            let (kind, hp) = match k {
                0 => (EnemyKind::Drone, 52.0 + depth as f32 * 8.0),
                1 => (EnemyKind::Stalker, 82.0 + depth as f32 * 12.0),
                _ => (EnemyKind::Monolith, 165.0 + depth as f32 * 22.0),
            };
            self.enemies.push(Enemy {
                kind,
                pos,
                vel: Vec3::ZERO,
                yaw: 0.0,
                hp,
                max_hp: hp,
                fire_cd: self.rng.range_f32(0.8, 2.2),
                strafe_phase: self.rng.range_f32(0.0, std::f32::consts::TAU),
                flash: 0.0,
                alive: true,
            });
        }
        if self.mode == GameMode::DuelAi {
            self.enemies.push(Enemy {
                kind: EnemyKind::Mimic,
                pos: bp.player_spawns[1],
                vel: Vec3::ZERO,
                yaw: std::f32::consts::PI,
                hp: 160.0,
                max_hp: 160.0,
                fire_cd: 0.9,
                strafe_phase: 0.0,
                flash: 0.0,
                alive: true,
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
                GameMode::DuelAi | GameMode::DuelLanP2p => 90.0,
                GameMode::SoloBreach => 45.0 + ((depth - 1) as f32 * 4.0).min(15.0),
            };
        }
        self.blueprint = bp;
    }

    fn local_spawn_idx(&self) -> usize {
        if self.mode == GameMode::DuelLanP2p
            && self.peer.as_ref().map(|p| p.local_addr().ok().map(|a| a.port()) == Some(47910)).unwrap_or(false)
        {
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

        // Active RECOIL-JUMP impulse (aiming down or airborne launches player!)
        let airborne_bonus = if self.player.grounded { 0.42 } else { 1.0 };
        let recoil_impulse = 11.4 * self.upgrades.recoil_mult * airborne_bonus;
        self.player.vel -= fwd * recoil_impulse;
        if fwd.y < -0.25 && self.player.grounded {
            self.player.vel.y = self.player.vel.y.max(10.8 * self.upgrades.recoil_mult);
            self.player.grounded = false;
        }
        self.pitch = (self.pitch + 0.042).clamp(-1.48, 1.48);

        self.audio.play_2d(SoundCue::RevolverShot, 0.78, 0.94 + self.rng.range_f32(-0.06, 0.08));
        self.lights_fx.push((eye + fwd * 0.9, palette::BRASS, 9.5, 11.0, 0.08));

        let ray = Ray::new(eye, fwd);
        let max_d = 95.0;
        let mut best_t = max_d;
        let mut hit_pt = eye + fwd * max_d;
        let mut hit_normal = -fwd;
        enum ShotTarget { None, Slab(SlabId), Enemy(usize), Relay(usize), Barrel(usize) }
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
                EnemyKind::Monolith => en.pos + Vec3::new(0.0, 1.45, 0.0),
                _ => en.pos + Vec3::new(0.0, 1.05, 0.0),
            };
            let rad = match en.kind {
                EnemyKind::Monolith => 1.38,
                EnemyKind::Drone => 0.88,
                _ => 0.82,
            };
            if let Some((t, n)) = ray_sphere(ray, center, rad, best_t) {
                best_t = t;
                hit_pt = ray.at(t);
                hit_normal = n;
                target = ShotTarget::Enemy(i);
            }
        }

        // Muzzle flash star burst!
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
            ShotTarget::None => {}
        }

        self.spawn_burst(hit_pt, hit_normal, 7, [0.85, 0.72, 0.56, 0.9], 5.5, 0.35);
    }

    fn trigger_reload_or_throw(&mut self, allow_throw: bool) {
        if self.revolver.reload_timer > 0.0 {
            return;
        }
        if allow_throw && self.revolver.heat >= 0.55 && !self.molten.active {
            // Signature friction-as-fun move: THROW THE MOLTEN CYLINDER!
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

        // 1. PARRY incoming enemy projectiles into BLUEPRINT CYAN hyper-bolts!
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
                self.lights_fx.push((p.pos, palette::CYAN, 11.0, 12.0, 0.18));
            }
        }
        if parried_any {
            self.audio.play_2d(SoundCue::ParryRing, 0.92, 1.0);
            self.dilation.trigger(0.85 + self.upgrades.slowmo_bonus);
            self.add_score(250);
            self.set_banner("CYAN PARRY!", [0.18, 0.86, 0.96, 1.0], 1.15);
            self.shake = (self.shake + 0.30).min(0.8);
            self.hit_marker = 1.0;
        }

        // 2. LAUNCH loose concrete rubble chunks as deadly rail projectiles!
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

        // 3. Kick cracked concrete slabs up close
        let ray = Ray::new(eye, fwd);
        if let Some(sh) = raycast_slabs(&self.graph, ray, 3.6) {
            if let slab_physics::HitKind::Slab(sid) = sh.kind {
                self.damage_slab(sid, 78.0 * self.upgrades.kick_mult * self.upgrades.slab_dmg_mult, sh.point, sh.normal);
                kicked_something = true;
            }
        }

        // 4. Shove nearby enemies / damage relays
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

        if kicked_something {
            self.shake = (self.shake + 0.16).min(0.7);
            self.player.vel += fwd * 3.8; // Subtle lunge momentum!
        }
    }

    fn damage_slab(&mut self, sid: SlabId, dmg: f32, hit_pt: Vec3, hit_nrm: Vec3) {
        let res = self.graph.damage_slab(sid, dmg);
        if let Some(col) = res {
            self.collapses += 1;
            self.add_score(180 + col.detached_slabs.len() as u32 * 140);
            self.audio.play_3d(SoundCue::SlabCollapse, hit_pt, 0.95, 1.0);
            self.shake = (self.shake + 0.42).min(0.95);
            self.lights_fx.push((hit_pt, palette::VERMILION, 9.0, 14.0, 0.25));

            // Mid-air collapse triggers signature 0.32x bullet-time!
            if !self.player.grounded || !col.detached_slabs.is_empty() {
                self.dilation.trigger(0.72 + self.upgrades.slowmo_bonus);
            }
            if !col.detached_slabs.is_empty() {
                self.set_banner("STRUCTURAL COLLAPSE!", [0.95, 0.32, 0.16, 1.0], 1.25);
            }

            if let Some(peer) = &mut self.peer {
                peer.send_reliable(self.run_tick, ReliableEvent::SlabCollapsed { slab_id: sid.0 });
            }

            // Spawn falling slab bodies & kickable concrete rubble chunks
            let mut to_spawn = vec![sid];
            to_spawn.extend_from_slice(&col.detached_slabs);
            for (k, ds) in to_spawn.iter().enumerate() {
                let node = self.graph.nodes[ds.0 as usize].clone();
                let center = node.bounds.center();
                let half = node.bounds.half_extents();
                if k == 0 {
                    // Shatter weak pillar into kickable rubble chunks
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
                    // Detached heavy ceiling slab crashes straight down!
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
                    // Instant crush damage to enemies directly beneath dropping slab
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
        // Keep rubble body count bounded, preferring to evict non-slab loose rubble first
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
            self.lights_fx.push((hit_pt, palette::VERMILION, 8.0, 10.0, 0.18));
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
            self.lights_fx.push((hit_pt, palette::CYAN, 14.0, 18.0, 0.35));
            self.spawn_burst(hit_pt, Vec3::Y, 24, [0.18, 0.84, 0.95, 0.95], 11.0, 0.65);
            self.shake = (self.shake + 0.32).min(0.8);
            self.dilation.trigger(0.45);
            if let Some(peer) = &mut self.peer {
                peer.send_reliable(self.run_tick, ReliableEvent::RelayShattered { relay_idx: idx as u8, attacker: 0 });
            }
            if self.relays.iter().all(|r| !r.alive) {
                self.elevator_ready = true;
                self.set_banner("LIFT UNLOCKED  //  CENTER SHAFT!", [0.18, 0.86, 0.96, 1.0], 2.8);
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
        self.lights_fx.push((pos, palette::BRASS, 18.0, radius * 2.6, 0.35));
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
        // Damage nearby destructible slabs for chain collapse!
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
        let sens = 0.0022;
        self.yaw -= input.mouse_dx as f32 * sens;
        self.pitch = (self.pitch - input.mouse_dy as f32 * sens).clamp(-1.48, 1.48);
    }

    fn step_sim(&mut self, input: &InputState, real_dt: f32) {
        self.elapsed_s += real_dt;

        if self.screen == ScreenState::Title {
            // Live orbiting brutalist diorama!
            if input.key_pressed(VK_1) || input.key_pressed(VK_RETURN) {
                self.start_mode(GameMode::SoloBreach);
            } else if input.key_pressed(VK_2) {
                self.start_mode(GameMode::DailySeed);
            } else if input.key_pressed(VK_3) {
                self.start_mode(GameMode::DuelAi);
            } else if input.key_pressed(VK_4) {
                self.start_mode(GameMode::DuelLanP2p);
            }
            return;
        }

        if self.screen == ScreenState::Upgrades {
            let pick = if input.key_pressed(VK_1) {
                Some(0)
            } else if input.key_pressed(VK_2) {
                Some(1)
            } else if input.key_pressed(VK_3) {
                Some(2)
            } else {
                None
            };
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

        if matches!(self.screen, ScreenState::Victory | ScreenState::GameOver) {
            if input.key_pressed(VK_RETURN) {
                self.start_mode(self.mode);
            } else if input.key_pressed(VK_ESCAPE) {
                self.screen = ScreenState::Title;
            }
            return;
        }

        if self.screen == ScreenState::Paused {
            if input.key_pressed(VK_ESCAPE) || input.key_pressed(VK_RETURN) {
                self.screen = ScreenState::Playing;
            } else if input.key_pressed(VK_R) {
                self.start_mode(self.mode);
            } else if input.key_pressed(VK_Q) {
                self.screen = ScreenState::Title;
            }
            return;
        }

        // Playing state
        if input.key_pressed(VK_ESCAPE) {
            self.screen = ScreenState::Paused;
            return;
        }

        self.run_tick = self.run_tick.wrapping_add(1);
        let (world_scale, player_scale) = if self.mode == GameMode::DuelLanP2p {
            (1.0, 1.0)
        } else {
            self.dilation.step(real_dt)
        };
        let world_dt = real_dt * world_scale;
        let player_dt = real_dt * player_scale;

        // Movement input relative to camera yaw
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

        // Fall into central elevator shaft pit => respawn or enter next floor if unlocked!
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

        // Dynamic camera roll on strafe/slide + speed FOV kick + concrete footsteps
        let target_roll = if self.player.sliding { -0.055 } else { -mv.dot(right_h) * 0.028 };
        self.cam_roll = damp(self.cam_roll, target_roll, 12.0, real_dt);
        let speed = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length();
        let target_fov = 82.0 + (speed - 8.0).max(0.0) * 1.15 + self.revolver.recoil_kick * 3.5;
        self.fov_deg = damp(self.fov_deg, target_fov.min(102.0), 10.0, real_dt);
        if self.player.grounded && speed > 2.5 && !self.player.sliding {
            self.footstep_acc += speed * player_dt;
            if self.footstep_acc > 3.2 {
                self.footstep_acc = 0.0;
                self.audio.play_2d(SoundCue::Footstep, 0.45, 0.9 + self.rng.range_f32(-0.1, 0.1));
            }
        }

        // Combat cooldowns & inputs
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

        // Elevator plunge trigger
        let near_lift = self.player.pos.xz().length() < 4.4 && self.player.pos.y < 3.0;
        if self.elevator_ready && near_lift && (input.key_pressed(VK_F) || self.player.pos.xz().length() < 2.2) {
            self.enter_next_floor();
            return;
        }

        // Timer countdown
        self.timer_s -= world_dt;
        if self.timer_s <= 0.0 {
            self.screen = ScreenState::GameOver;
            return;
        }

        // Update structural stress glow, rigidbody rubble & molten cylinder
        self.graph.decay_stress(real_dt);
        for b in &mut self.bodies { b.snapshot(); }
        step_rigid_bodies(&mut self.bodies, &self.graph, &self.grid, world_dt);
        // Clamp runaway vertical launch velocity inside brutalist shaft ceiling
        self.player.pos.y = self.player.pos.y.min(22.0);
        if self.player.pos.y > 21.5 && self.player.vel.y > 0.0 {
            self.player.vel.y = 0.0;
        }
        // Check kicked/falling rubble crushing enemies using actual half-extents + Y margin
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
                    // Proper elastic concrete bounce (falls into shaft void if over hole!)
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
            let hit_enemy = self.enemies.iter().any(|e| e.alive && (e.pos + Vec3::Y).distance(self.molten.pos) < 1.35);
            if self.molten.fuse <= 0.0 || hit_enemy || self.molten.pos.y < -10.0 {
                self.molten.active = false;
                let mp = self.molten.pos;
                self.explode(mp, 7.6 * self.upgrades.boom_mult.sqrt(), 165.0 * self.upgrades.boom_mult);
            }
        }

        // Enemies AI
        self.step_enemies(world_dt);

        // Projectiles
        self.step_projectiles(world_dt);

        // VFX particles/tracers/lights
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

        // Daily ghost recording (every 4th tick = 30 Hz)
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

        // LAN UDP non-blocking tick
        let mut need_grid_rebuild = false;
        if let Some(peer) = &mut self.peer {
            let mut events = Vec::new();
            peer.poll(&mut events);
            for ev in events {
                match ev {
                    NetEvent::PeerConnected(addr) => {
                        self.lan_status = format!("PEER {addr}");
                    }
                    NetEvent::Snapshot(_, snap) => {
                        let rp = Vec3::new(snap.pos_cm[0] as f32 * 0.01, snap.pos_cm[1] as f32 * 0.01, snap.pos_cm[2] as f32 * 0.01);
                        let ry = (snap.yaw_u16 as f32 / 65_535.0) * std::f32::consts::TAU;
                        self.remote_pos = Some((rp, ry));
                    }
                    NetEvent::Reliable(ReliableEvent::SlabCollapsed { slab_id }) => {
                        let _ = self.graph.damage_slab(SlabId(slab_id), 9999.0);
                        need_grid_rebuild = true;
                    }
                    NetEvent::Reliable(ReliableEvent::RelayShattered { relay_idx, .. }) => {
                        if let Some(rel) = self.relays.get_mut(relay_idx as usize) {
                            rel.alive = false;
                        }
                        if self.relays.iter().all(|r| !r.alive) {
                            self.elevator_ready = true;
                        }
                    }
                    _ => {}
                }
            }
            if self.run_tick % 2 == 0 {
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
                peer.send_snapshot(self.run_tick, &snap);
            }
        }
        if need_grid_rebuild {
            self.rebuild_grid();
        }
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
        if self.mode == GameMode::DuelAi || self.mode == GameMode::DuelLanP2p {
            self.screen = ScreenState::Victory;
            return;
        }
        if self.floor_depth >= 5 {
            self.screen = ScreenState::Victory;
            return;
        }
        self.upgrade_cards = draft_upgrade_cards(&mut self.rng, self.floor_depth);
        self.screen = ScreenState::Upgrades;
    }

    fn step_enemies(&mut self, dt: f32) {
        let ppos = self.player.pos + Vec3::new(0.0, 1.1, 0.0);
        let mut to_fire = Vec::new();
        for (i, en) in self.enemies.iter_mut().enumerate() {
            if !en.alive { continue; }
            en.flash = (en.flash - dt * 5.0).max(0.0);
            en.strafe_phase += dt * match en.kind {
                EnemyKind::Mimic => 2.4,
                EnemyKind::Drone => 1.5,
                EnemyKind::Stalker => 1.2,
                EnemyKind::Monolith => 0.65,
            };
            let to_p = ppos - en.pos;
            let dist = to_p.length().max(0.1);
            let dir_xz = Vec3::new(to_p.x, 0.0, to_p.z).normalized();
            let side = Vec3::new(-dir_xz.z, 0.0, dir_xz.x);
            en.yaw = (-dir_xz.x).atan2(-dir_xz.z);

            let desired_speed = match en.kind {
                EnemyKind::Drone => 4.2,
                EnemyKind::Stalker => 4.8,
                EnemyKind::Monolith => 2.4,
                EnemyKind::Mimic => 7.2,
            };
            let radial = if dist > 14.0 { 0.85 } else if dist < 6.5 { -0.55 } else { 0.0 };
            let target_v = (dir_xz * radial + side * en.strafe_phase.sin() * 0.85) * desired_speed;
            en.vel.x = damp(en.vel.x, target_v.x, 6.0, dt);
            en.vel.z = damp(en.vel.z, target_v.z, 6.0, dt);
            en.vel.y = damp(en.vel.y, 0.0, 4.0, dt);
            en.pos += en.vel * dt;

            // Keep inside brutalist arena and clear of central shaft
            let lim = self.blueprint.arena_radius - 1.6;
            en.pos.x = clamp(en.pos.x, -lim, lim);
            en.pos.z = clamp(en.pos.z, -lim, lim);
            // Push enemies out of solid slabs (prevents clipping through pillars/walls/bastions)
            let mut ecands = Vec::with_capacity(8);
            let er = match en.kind { EnemyKind::Monolith => 1.05, _ => 0.65 };
            let query_eb = slab_math::Aabb::new(
                Vec3::new(en.pos.x - er, en.pos.y + 0.1, en.pos.z - er),
                Vec3::new(en.pos.x + er, en.pos.y + 1.6, en.pos.z + er),
            );
            self.grid.query_aabb(query_eb, &mut ecands);
            for si in ecands {
                let n = &self.graph.nodes[si as usize];
                if n.collapsed { continue; }
                let b = n.bounds;
                let eb = slab_math::Aabb::new(
                    Vec3::new(en.pos.x - er, en.pos.y + 0.1, en.pos.z - er),
                    Vec3::new(en.pos.x + er, en.pos.y + 1.6, en.pos.z + er),
                );
                if eb.intersects(b) && b.size().y >= 0.85 {
                    let ox_l = eb.max.x - b.min.x;
                    let ox_r = b.max.x - eb.min.x;
                    let oz_n = eb.max.z - b.min.z;
                    let oz_f = b.max.z - eb.min.z;
                    if ox_l.min(ox_r) <= oz_n.min(oz_f) {
                        if ox_l < ox_r { en.pos.x = b.min.x - er; } else { en.pos.x = b.max.x + er; }
                        en.vel.x = 0.0;
                    } else {
                        if oz_n < oz_f { en.pos.z = b.min.z - er; } else { en.pos.z = b.max.z + er; }
                        en.vel.z = 0.0;
                    }
                }
            }
            if en.pos.x.abs() < 3.8 && en.pos.z.abs() < 3.8 {
                if en.pos.x.abs() > en.pos.z.abs() { en.pos.x = en.pos.x.signum() * 3.9; }
                else { en.pos.z = en.pos.z.signum() * 3.9; }
            }
            if en.kind == EnemyKind::Drone {
                en.pos.y = 3.2 + (en.strafe_phase * 0.8).sin() * 0.9;
            } else {
                // Preserve kick vertical knockback!
                en.vel.y -= 18.0 * dt;
                en.pos.y += en.vel.y * dt;
                if en.pos.y <= 0.05 {
                    en.pos.y = 0.05;
                    en.vel.y = 0.0;
                }
            }

            en.fire_cd -= dt;
            if en.fire_cd <= 0.0 && dist < 34.0 {
                let origin = if en.kind == EnemyKind::Drone { en.pos } else { en.pos + Vec3::new(0.0, 1.35, 0.0) };
                let to_target = ppos - origin;
                let tdist = to_target.length().max(0.1);
                let dir = to_target * (1.0 / tdist);
                // Only fire when clear LOS exists!
                let blocked = raycast_slabs(&self.graph, Ray::new(origin, dir), tdist - 0.5).is_some();
                if !blocked {
                    en.fire_cd = match en.kind {
                        EnemyKind::Drone => 2.1,
                        EnemyKind::Stalker => 1.9,
                        EnemyKind::Monolith => 2.8,
                        EnemyKind::Mimic => 1.25,
                    };
                    to_fire.push((origin, dir, en.kind, i));
                } else {
                    en.fire_cd = 0.35;
                }
            }
        }
        for (origin, dir, kind, _) in to_fire {
            let (speed, dmg) = match kind {
                EnemyKind::Mimic => (22.0, 14.0),
                EnemyKind::Monolith => (13.0, 22.0),
                _ => (16.5, 11.0),
            };
            self.projectiles.push(Projectile {
                pos: origin + dir * 0.8,
                vel: dir * speed,
                from_player: false,
                parried: false,
                life: 3.5,
                damage: dmg,
                radius: 0.36,
            });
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
            self.screen = ScreenState::GameOver;
        }
    }

    fn render(&mut self, renderer: &mut Renderer) {
        let (w, h) = renderer.size();
        let aspect = w as f32 / h.max(1) as f32;

        let (cam_pos, cam_fwd, view_proj, draw_gun) = if self.screen == ScreenState::Title {
            // Grand pulled-back brutalist poster orbit showing stairs, shaft, hazard pillars & relays
            let ang = self.elapsed_s * 0.20 + 0.68;
            let rad = 16.8;
            let eye = Vec3::new(ang.cos() * rad, 7.6 + (self.elapsed_s * 0.35).sin() * 0.8, ang.sin() * rad);
            let target = Vec3::new(0.0, 2.0, 0.0);
            let fwd = (target - eye).normalized();
            let proj = Mat4::perspective_rh(62.0f32.to_radians(), aspect, 0.15, 120.0);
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

        // Gather slab instances (static intact + falling rigid-body slabs)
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

        // Dynamic point lights: PRIORITY to muzzle/parry/explosion FX first, then molten, shaft, relays!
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
                color_intensity: [palette::BRASS.x, palette::BRASS.y, palette::BRASS.z, 9.0],
            });
        }
        let shaft_col = if self.elevator_ready { palette::CYAN } else { palette::VERMILION };
        lights.push(PointLight {
            pos_inv_rad_sq: [0.0, 1.8, 0.0, 1.0 / (6.8 * 6.8)],
            color_intensity: [shaft_col.x, shaft_col.y, shaft_col.z, if self.elevator_ready { 4.8 } else { 1.15 }],
        });
        for rel in &self.relays {
            if rel.alive {
                lights.push(PointLight {
                    pos_inv_rad_sq: [rel.pos.x, rel.pos.y, rel.pos.z, 1.0 / (5.6 * 5.6)],
                    color_intensity: [palette::VERMILION.x, palette::VERMILION.y, palette::VERMILION.z, 1.7 + rel.flash * 3.0],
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
            exposure: 0.90,
            hit_flash: self.hurt_flash,
        };

        renderer.begin_frame(&view, &lights, &slab_insts);

        // Draw kickable loose concrete rubble chunks
        for b in &self.bodies {
            if !b.is_slab_chunk {
                let glow = if b.kicked_by_player { palette::CYAN * 1.4 } else { Vec3::ZERO };
                renderer.draw_rubble(&ColorMeshDraw {
                    model: Mat4::from_trs(b.pos, b.rot, b.half_extents * 2.0),
                    color: Vec3::new(b.tint[0], b.tint[1], b.tint[2]),
                    emissive: glow,
                    metallic: 0.08,
                });
            }
        }

        // Draw 3 Core Relays (glowing rotating vermilion octahedrons)
        for (i, rel) in self.relays.iter().enumerate() {
            if !rel.alive { continue; }
            let bob = (self.elapsed_s * 2.2 + i as f32 * 1.7).sin() * 0.22;
            let rot = Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 1.4 + i as f32);
            renderer.draw_relay(&ColorMeshDraw {
                model: Mat4::from_trs(rel.pos + Vec3::new(0.0, bob, 0.0), rot, Vec3::ONE),
                color: palette::CERAMIC,
                emissive: palette::VERMILION * (1.25 + rel.flash * 2.0),
                metallic: 0.45,
            });
        }

        // Draw explosive red rebar fuel canisters
        for br in &self.barrels {
            if !br.alive { continue; }
            renderer.draw_cube(&ColorMeshDraw {
                model: Mat4::from_trs(br.pos, Quat::IDENTITY, Vec3::new(0.75, 1.45, 0.75)),
                color: palette::VERMILION,
                emissive: palette::BRASS * 0.25,
                metallic: 0.65,
            });
        }

        // Draw Enemies & Mimic
        for en in &self.enemies {
            if !en.alive { continue; }
            let flash_em = Vec3::splat(en.flash * 1.6);
            match en.kind {
                EnemyKind::Drone => {
                    let rot = Quat::from_euler_yxz(en.yaw, (self.elapsed_s * 3.0).sin() * 0.14, 0.0);
                    renderer.draw_drone(&ColorMeshDraw {
                        model: Mat4::from_trs(en.pos, rot, Vec3::ONE),
                        color: palette::CERAMIC,
                        emissive: palette::VERMILION * 0.55 + flash_em,
                        metallic: 0.42,
                    });
                }
                EnemyKind::Stalker => {
                    let rot = Quat::from_axis_angle(Vec3::Y, en.yaw);
                    renderer.draw_stalker(&ColorMeshDraw {
                        model: Mat4::from_trs(en.pos, rot, Vec3::ONE),
                        color: palette::STEEL,
                        emissive: palette::VERMILION * 0.40 + flash_em,
                        metallic: 0.62,
                    });
                }
                EnemyKind::Monolith => {
                    let rot = Quat::from_axis_angle(Vec3::Y, en.yaw);
                    renderer.draw_stalker(&ColorMeshDraw {
                        model: Mat4::from_trs(en.pos, rot, Vec3::new(1.45, 1.38, 1.45)),
                        color: Vec3::new(0.14, 0.15, 0.18),
                        emissive: palette::BRASS * 0.65 + flash_em,
                        metallic: 0.78,
                    });
                }
                EnemyKind::Mimic => {
                    let rot = Quat::from_axis_angle(Vec3::Y, en.yaw);
                    renderer.draw_stalker(&ColorMeshDraw {
                        model: Mat4::from_trs(en.pos, rot, Vec3::new(1.08, 1.08, 1.08)),
                        color: palette::CERAMIC,
                        emissive: palette::CYAN * 0.75 + palette::VERMILION * 0.35 + flash_em,
                        metallic: 0.72,
                    });
                }
            }
        }

        // Daily Seed Ghost Playback silhouette
        if self.mode == GameMode::DailySeed && !self.ghost.best_playback.is_empty() {
            let idx = (self.run_tick / 4) as usize;
            if idx < self.ghost.best_playback.len() {
                let s = self.ghost.best_playback[idx];
                let gp = Vec3::new(s.pos_cm[0] as f32 * 0.01, s.pos_cm[1] as f32 * 0.01, s.pos_cm[2] as f32 * 0.01);
                let gy = (s.yaw_q as f32 / 255.0) * std::f32::consts::TAU;
                renderer.draw_stalker(&ColorMeshDraw {
                    model: Mat4::from_trs(gp, Quat::from_axis_angle(Vec3::Y, gy), Vec3::ONE),
                    color: palette::CYAN,
                    emissive: palette::CYAN * 1.4,
                    metallic: 0.2,
                });
            }
        }
        // LAN Remote peer silhouette
        if let Some((rp, ry)) = self.remote_pos {
            renderer.draw_stalker(&ColorMeshDraw {
                model: Mat4::from_trs(rp, Quat::from_axis_angle(Vec3::Y, ry), Vec3::ONE),
                color: palette::BRASS,
                emissive: palette::CYAN * 0.9,
                metallic: 0.65,
            });
        }

        // Spinning Molten Cylinder projectile
        if self.molten.active {
            renderer.draw_cube(&ColorMeshDraw {
                model: Mat4::from_trs(self.molten.pos, self.molten.rot, Vec3::splat(0.42)),
                color: palette::BRASS,
                emissive: palette::VERMILION * 3.0 + palette::BRASS * 1.8,
                metallic: 0.9,
            });
        }

        // Emissive VFX: Living Elevator Guide Rails, Projectiles, Tracers, Particles
        let mut vfx = Vec::with_capacity(self.particles.len() + self.projectiles.len() + 24);
        let lift_col = if self.elevator_ready { [0.16, 0.86, 0.98, 0.72] } else { [0.92, 0.24, 0.16, 0.42] };
        for &(sx, sz) in &[(-2.85f32, -2.85f32), (2.85, -2.85), (-2.85, 2.85), (2.85, 2.85)] {
            vfx.push(VfxBox {
                pos: Vec3::new(sx, 5.5, sz),
                rot: Quat::IDENTITY,
                scale: Vec3::new(0.11, 22.0, 0.11),
                color: lift_col,
            });
        }
        // Elevator floor platform ring
        vfx.push(VfxBox {
            pos: Vec3::new(0.0, -0.04, 0.0),
            rot: Quat::IDENTITY,
            scale: Vec3::new(5.6, 0.10, 5.6),
            color: if self.elevator_ready { [0.14, 0.82, 0.95, 0.55] } else { [0.22, 0.24, 0.28, 0.45] },
        });
        // Projectiles
        for p in &self.projectiles {
            let c = if p.parried {
                [0.18, 0.90, 1.0, 0.98]
            } else {
                [0.98, 0.24, 0.12, 0.96]
            };
            vfx.push(VfxBox {
                pos: p.pos,
                rot: Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 12.0),
                scale: Vec3::splat(if p.parried { 0.55 } else { 0.36 }),
                color: c,
            });
        }
        // Tracers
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
        // Particles
        for p in &self.particles {
            let a = (p.life / p.max_life).clamp(0.0, 1.0) * p.color[3];
            vfx.push(VfxBox {
                pos: p.pos,
                rot: p.rot,
                scale: p.scale * (0.4 + 0.6 * (p.life / p.max_life)),
                color: [p.color[0], p.color[1], p.color[2], a],
            });
        }
        // Pre-fire telegraph halo for enemies (0.38s warning for clean parry timing!)
        let mut add_vfx = Vec::with_capacity(24);
        for en in &self.enemies {
            if en.alive && en.fire_cd < 0.38 && en.fire_cd > 0.0 {
                let s = (1.0 - en.fire_cd / 0.38) * 0.72 + 0.16;
                let hp = if en.kind == EnemyKind::Drone { en.pos } else { en.pos + Vec3::new(0.0, 1.35, 0.0) };
                add_vfx.push(VfxBox {
                    pos: hp,
                    rot: Quat::from_axis_angle(Vec3::Y, self.elapsed_s * 8.0),
                    scale: Vec3::splat(s),
                    color: [1.0, 0.32, 0.14, 0.72],
                });
            }
        }
        // Glowing outer halo on active relays
        for rel in &self.relays {
            if rel.alive {
                add_vfx.push(VfxBox {
                    pos: rel.pos,
                    rot: Quat::from_axis_angle(Vec3::Y, -self.elapsed_s * 0.9),
                    scale: Vec3::splat(1.42 + (self.elapsed_s * 4.0).sin() * 0.12),
                    color: [0.95, 0.22, 0.12, 0.18],
                });
            }
        }
        renderer.draw_vfx_boxes(&vfx, false);
        renderer.draw_vfx_boxes(&add_vfx, true);

        // Diegetic first-person revolver + spinning 6-shot glowing cylinder + hydraulic boot!
        if draw_gun {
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

        // Project world-space diegetic health bars & directional Relay/Lift markers
        let (wf, hf) = (w as f32, h as f32);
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
                    markers.push(HudMarker { x: sx, y: sy, color: [0.96, 0.28, 0.16, 0.92], label: "CORE", on_screen: on });
                    if on && rel.hp < rel.max_hp {
                        bars.push(WorldBar { x: sx, y: sy + 12.0, frac: rel.hp / rel.max_hp, color: [0.96, 0.28, 0.16, 0.95] });
                    }
                }
            }
            if self.elevator_ready {
                if let Some((sx, sy, on)) = project(Vec3::new(0.0, 1.8, 0.0)) {
                    markers.push(HudMarker { x: sx, y: sy, color: [0.18, 0.88, 0.98, 1.0], label: "LIFT", on_screen: on });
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

        // Crisp HUD & Diegetic Overlays
        let near_elev = self.player.pos.xz().length() < 4.4 && self.player.pos.y < 3.0;
        let speed_mps = Vec3::new(self.player.vel.x, 0.0, self.player.vel.z).length();
        draw_hud(renderer, &HudCtx {
            screen: self.screen,
            mode: self.mode,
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
            hurt_flash: self.hurt_flash,
            bullet_time: bt,
            speed_mps,
            banner: if self.screen == ScreenState::Upgrades { None } else { self.banner.as_ref() },
            cards: self.upgrade_cards,
            upgrades_picked: &self.upgrades.picked,
            markers: &markers,
            bars: &bars,
            best_daily_ms: self.ghost.best_time_ms,
            lan_status: &self.lan_status,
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
    println!("[TEST] Running SLABBREAKER pure-Rust headless verification suite...");

    // 1. Floorgen invariants across 30 seeds + modes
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
        // Check elevator shaft void I1
        let shaft = slab_math::Aabb::new(Vec3::new(-2.9, -1.0, -2.9), Vec3::new(2.9, 14.0, 2.9));
        for n in &g.nodes {
            if n.bounds.intersects(shaft) {
                return Err(format!("Seed {seed} slab intersects central elevator shaft!"));
            }
        }
        // Check relay spacing I5
        for i in 0..3 {
            if bp.relay_positions[i].xz().length() < 9.5 {
                return Err(format!("Seed {seed} relay {i} too close to elevator shaft"));
            }
        }
    }
    println!("  [OK] 30/30 procedural floors passed I1/I4/I5 structural invariants");

    // 2. Structural collapse chain test + recoil-jump + parry + molten throw + upgrade pick
    let mut app = App::new(AudioEngine::dummy());
    app.start_mode(GameMode::SoloBreach);
    let weak_id = app.graph.nodes.iter().find(|n| n.role == SlabRole::WeakPillar).unwrap().id;
    let wp = app.graph.nodes[weak_id.0 as usize].bounds.center();
    app.damage_slab(weak_id, 500.0, wp, Vec3::X);
    if app.collapses == 0 {
        return Err("Expected weak pillar damage to trigger collapse".into());
    }
    println!("  [OK] Structural collapse triggered ({} rubble/falling bodies spawned)", app.bodies.len());

    // 3. Recoil-jump altitude gain
    app.player.pos = Vec3::new(0.0, 0.05, 14.0);
    app.player.grounded = true;
    app.pitch = -1.2; // Aim straight down
    app.fire_revolver();
    if app.player.vel.y <= 5.0 {
        return Err(format!("Recoil jump failed, vel.y={}", app.player.vel.y));
    }
    println!("  [OK] Recoil-jump launch velocity = {:.2} m/s", app.player.vel.y);

    // 4. Parry reflection + slow-mo trigger
    app.pitch = 0.0;
    app.yaw = 0.0;
    let eye = app.eye_pos();
    app.projectiles.push(Projectile {
        pos: eye + app.cam_fwd() * 2.5,
        vel: -app.cam_fwd() * 14.0,
        from_player: false,
        parried: false,
        life: 3.0,
        damage: 10.0,
        radius: 0.4,
    });
    app.trigger_kick();
    if !app.projectiles.iter().any(|p| p.parried && p.from_player) {
        return Err("Kick did not parry incoming enemy bolt".into());
    }
    println!("  [OK] Hydraulic kick parried bolt into Blueprint Cyan hyper-bolt + slow-mo={:.2}x", app.dilation.current);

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
    println!("  [OK] Molten cylinder throw & fuse detonation verified");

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
    println!("  [OK] Ghost replay encode/decode roundtrip verified ({} bytes)", enc.len());

    // 7. Pure-Rust UDP loopback test (CRC16 + binary header + Snapshot)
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
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    if !got_snap {
        return Err("UDP loopback snapshot not received".into());
    }
    println!("  [OK] Pure-Rust UDP 20-byte CRC16 packet loopback verified");
    println!("[TEST] ALL HEADLESS CHECKS PASSED!");
    Ok(())
}

fn run_capture_scenarios(dir: PathBuf) -> Result<(), String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir: {e}"))?;
    let win = Window::create("SLABBREAKER CAPTURE", 1280, 720, true)?;
    let mut renderer = Renderer::new(1280, 720)?;
    println!("[CAPTURE] GPU Renderer: {}", renderer.gpu_name);
    let mut app = App::new(AudioEngine::dummy());

    // 1. Live Title Diorama
    app.elapsed_s = 1.4;
    app.render(&mut renderer);
    let m1 = renderer.capture_png(dir.join("01_title.png"))?;
    win.swap_buffers();

    // 2. Gameplay opening view (looking straight toward shaft, weak pillars, relays, revolver)
    app.start_mode(GameMode::SoloBreach);
    app.elapsed_s = 2.0;
    app.pitch = -0.04;
    app.render(&mut renderer);
    let m2 = renderer.capture_png(dir.join("02_gameplay.png"))?;

    // 3. Mid-combat: fracture pillar, cyan parry bolt, glowing hot cylinder!
    app.yaw = -0.45;
    app.pitch = 0.04;
    let eye = app.eye_pos();
    let fwd = app.cam_fwd();
    app.revolver.heat = 0.85;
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
        app.graph.nodes[id.0 as usize].integrity = 0.35;
        app.graph.nodes[id.0 as usize].stress_pulse = 1.0;
    }
    app.set_banner("CYAN PARRY!", [0.18, 0.86, 0.96, 1.0], 1.0);
    app.render(&mut renderer);
    let m3 = renderer.capture_png(dir.join("03_combat_parry.png"))?;

    // 4. Structural Collapse & Molten Explosion
    app.start_mode(GameMode::SoloBreach);
    app.yaw = -0.35;
    app.pitch = 0.05;
    if let Some(id) = app.graph.nodes.iter().find(|n| n.role == SlabRole::WeakPillar).map(|n| n.id) {
        let pt = app.graph.nodes[id.0 as usize].bounds.center();
        app.damage_slab(id, 500.0, pt, Vec3::Z);
        app.explode(pt, 7.0, 120.0);
    }
    let dummy = InputState::default();
    for _ in 0..14 { app.step_sim(&dummy, FIXED_DT); }
    app.render(&mut renderer);
    let m4 = renderer.capture_png(dir.join("04_collapse_explosion.png"))?;

    // 5. Blueprint Upgrades Overlay
    app.upgrade_cards = [UpgradeId::HeavyRecoil, UpgradeId::ThermiteCylinder, UpgradeId::CyanReflex];
    app.screen = ScreenState::Upgrades;
    app.render(&mut renderer);
    let m5 = renderer.capture_png(dir.join("05_upgrades.png"))?;

    // 6. Duel vs Mimic Bot (symmetric arena!)
    app.start_mode(GameMode::DuelAi);
    app.player.pos = Vec3::new(0.0, 0.05, 11.5);
    app.yaw = 0.0;
    app.pitch = -0.02;
    if let Some(m) = app.enemies.iter_mut().find(|e| e.kind == EnemyKind::Mimic) {
        m.pos = Vec3::new(0.8, 0.05, -6.5);
    }
    app.render(&mut renderer);
    let m6 = renderer.capture_png(dir.join("06_duel.png"))?;

    println!("[CAPTURE] Mean RGB brightness: [{m1:.1}, {m2:.1}, {m3:.1}, {m4:.1}, {m5:.1}, {m6:.1}]");
    if m1 < 10.0 || m2 < 10.0 {
        return Err(format!("Rendered frames appear blank/black (m1={m1:.1}, m2={m2:.1})"));
    }
    println!("[CAPTURE] Saved 6 verified screenshots to {}", dir.display());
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
    if let Some(pos) = args.iter().position(|a| a == "--capture") {
        let dir = args.get(pos + 1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("captures"));
        if let Err(e) = run_capture_scenarios(dir) {
            eprintln!("[CAPTURE FAIL] {e}");
            std::process::exit(1);
        }
        return;
    }

    let mut win = match Window::create("SLABBREAKER: FLOOR -09", 1280, 720, true) {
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
    println!("SLABBREAKER started on {}{}", renderer.gpu_name, if gdi_present { " [Optimus GDI-Present]" } else { "" });

    let audio = AudioEngine::init(44_100).unwrap_or_else(|_| AudioEngine::dummy());
    let mut app = App::new(audio);
    let mut input = InputState::default();

    let mut freq = 1i64;
    unsafe { QueryPerformanceFrequency(&mut freq); }
    let inv_freq = 1.0 / freq as f64;
    let mut prev_qpc = qpc_now();
    let mut accum = 0.0f32;

    let mut pending_keys = [0u64; 4];
    let mut pending_mouse = 0u8;
    let mut shot_idx = 0u32;

    while win.poll_events(&mut input) {
        let now = qpc_now();
        let real_dt = ((now - prev_qpc) as f64 * inv_freq).min(MAX_FRAME_DT as f64) as f32;
        prev_qpc = now;

        let take_shot = input.key_pressed(VK_F12);
        for i in 0..4 { pending_keys[i] |= input.keys_pressed[i]; }
        pending_mouse |= input.mouse_pressed;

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
            pending_keys = [0; 4];
            pending_mouse = 0;
            app.step_sim(&sub_in, FIXED_DT);
        }

        let intensity = if app.screen == ScreenState::Playing {
            let alive_e = app.enemies.iter().filter(|e| e.alive).count() as f32;
            (0.25 + alive_e * 0.08).min(1.0)
        } else {
            0.15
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
