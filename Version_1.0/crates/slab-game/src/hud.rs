use slab_assets::UpgradeId;
use slab_gfx::Renderer;
use crate::state::{BannerMsg, GameMode, RevolverState, ScreenState};

pub struct HudMarker {
    pub x: f32,
    pub y: f32,
    pub color: [f32; 4],
    pub label: &'static str,
    pub on_screen: bool,
}

pub struct WorldBar {
    pub x: f32,
    pub y: f32,
    pub frac: f32,
    pub color: [f32; 4],
}

pub struct HudCtx<'a> {
    pub screen: ScreenState,
    pub mode: GameMode,
    pub floor_depth: u32,
    pub timer_s: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub relays_alive: usize,
    pub score: u32,
    pub combo: u32,
    pub combo_frac: f32,
    pub kills: u32,
    pub collapses: u32,
    pub elevator_ready: bool,
    pub near_elevator: bool,
    pub revolver: &'a RevolverState,
    pub kick_active: f32,
    pub hit_marker: f32,
    pub hurt_flash: f32,
    pub bullet_time: f32,
    pub speed_mps: f32,
    pub banner: Option<&'a BannerMsg>,
    pub cards: [UpgradeId; 3],
    pub upgrades_picked: &'a [UpgradeId],
    pub markers: &'a [HudMarker],
    pub bars: &'a [WorldBar],
    pub best_daily_ms: u32,
    pub lan_status: &'a str,
}

pub fn draw_hud(r: &mut Renderer, ctx: &HudCtx<'_>) {
    let (wf, hf) = {
        let (w, h) = r.size();
        (w as f32, h as f32)
    };
    let cx = wf * 0.5;
    let cy = hf * 0.5;

    // Bullet-time subtle blueprint cyan frame edge pulse
    if ctx.bullet_time > 0.05 {
        let a = ctx.bullet_time * 0.28;
        let t = 5.0;
        r.hud_rect(0.0, 0.0, wf, t, [0.15, 0.72, 0.85, a]);
        r.hud_rect(0.0, hf - t, wf, t, [0.15, 0.72, 0.85, a]);
        r.hud_rect(0.0, 0.0, t, hf, [0.15, 0.72, 0.85, a]);
        r.hud_rect(wf - t, 0.0, t, hf, [0.15, 0.72, 0.85, a]);
    }
    // Damage red flash edges
    if ctx.hurt_flash > 0.02 {
        let a = ctx.hurt_flash * 0.42;
        r.hud_rect(0.0, 0.0, wf, 18.0, [0.92, 0.20, 0.14, a]);
        r.hud_rect(0.0, hf - 18.0, wf, 18.0, [0.92, 0.20, 0.14, a]);
        r.hud_rect(0.0, 0.0, 18.0, hf, [0.92, 0.20, 0.14, a]);
        r.hud_rect(wf - 18.0, 0.0, 18.0, hf, [0.92, 0.20, 0.14, a]);
    }

    match ctx.screen {
        ScreenState::Title => draw_title(r, wf, hf, ctx),
        ScreenState::Playing => draw_playing(r, wf, hf, cx, cy, ctx),
        ScreenState::Paused => {
            draw_playing(r, wf, hf, cx, cy, ctx);
            draw_paused(r, wf, hf, cx, cy);
        }
        ScreenState::Upgrades => {
            draw_playing(r, wf, hf, cx, cy, ctx);
            draw_upgrades(r, wf, hf, cx, cy, ctx.cards);
        }
        ScreenState::Victory => draw_end(r, wf, hf, cx, cy, true, ctx),
        ScreenState::GameOver => draw_end(r, wf, hf, cx, cy, false, ctx),
    }
}

fn draw_title(r: &mut Renderer, wf: f32, hf: f32, ctx: &HudCtx<'_>) {
    // Sleek asymmetric brutalist panel over the LIVE 3D orbiting arena
    let panel_x = 58.0;
    let panel_y = hf * 0.17;
    r.hud_rect(panel_x - 16.0, panel_y - 20.0, 520.0, 390.0, [0.07, 0.08, 0.11, 0.82]);
    r.hud_rect(panel_x - 16.0, panel_y - 20.0, 6.0, 390.0, [0.91, 0.23, 0.16, 1.0]); // Vermilion accent bar
    r.hud_rect(panel_x, panel_y + 72.0, 460.0, 3.0, [0.85, 0.82, 0.76, 0.7]);

    r.hud_text(panel_x, panel_y, 5.2, [0.95, 0.93, 0.88, 1.0], "SLABBREAKER");
    r.hud_text(panel_x + 4.0, panel_y + 48.0, 2.4, [0.91, 0.23, 0.16, 1.0], "FLOOR -09  //  PURE RUST FPS");

    let my = panel_y + 102.0;
    let items = [
        ("[1]  BREACH RUN", "ESCALATING DESTRUCTIBLE FLOORS", [0.95, 0.93, 0.88, 1.0]),
        ("[2]  DAILY SEED", "2026-12-22 60S + GHOST REPLAY", [0.18, 0.76, 0.88, 1.0]),
        ("[3]  DUEL VS MIMIC", "1V1 SYMMETRIC ARENA", [0.96, 0.65, 0.16, 1.0]),
        ("[4]  DUEL LAN UDP", ctx.lan_status, [0.72, 0.76, 0.80, 1.0]),
    ];
    for (i, (label, sub, col)) in items.iter().enumerate() {
        let iy = my + i as f32 * 60.0;
        r.hud_rect(panel_x, iy, 460.0, 48.0, [0.16, 0.18, 0.22, 0.78]);
        r.hud_rect(panel_x, iy, 4.0, 48.0, *col);
        r.hud_text(panel_x + 18.0, iy + 8.0, 2.2, *col, label);
        r.hud_text(panel_x + 18.0, iy + 30.0, 1.35, [0.74, 0.76, 0.78, 0.9], sub);
    }

    // Bottom minimalist control strip
    r.hud_rect(0.0, hf - 42.0, wf, 42.0, [0.08, 0.09, 0.11, 0.76]);
    r.hud_text_centered(
        wf * 0.5,
        hf - 28.0,
        1.7,
        [0.86, 0.84, 0.78, 0.95],
        "WASD MOVE  |  MOUSE AIM  |  LMB REVOLVER / RECOIL-JUMP  |  RMB KICK+PARRY  |  R THROW HOT CYL  |  SHIFT SLIDE",
    );
}

fn draw_playing(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, ctx: &HudCtx<'_>) {
    // 1. Minimalist Top Architectural Strip
    r.hud_rect(22.0, 18.0, 260.0, 52.0, [0.09, 0.10, 0.13, 0.62]);
    r.hud_rect(22.0, 18.0, 4.0, 52.0, [0.91, 0.23, 0.16, 1.0]);
    let floor_lbl = format!("FLOOR -{:02}", ctx.floor_depth);
    let mode_lbl = match ctx.mode {
        GameMode::SoloBreach => "BREACH",
        GameMode::DailySeed => "DAILY",
        GameMode::DuelAi => "DUEL AI",
        GameMode::DuelLanP2p => "DUEL LAN",
    };
    r.hud_text(34.0, 25.0, 2.2, [0.95, 0.93, 0.88, 1.0], &floor_lbl);
    r.hud_text(34.0, 49.0, 1.4, [0.76, 0.78, 0.80, 0.9], &format!("{mode_lbl}  |  {} PTS  X{}", ctx.score, ctx.combo.max(1)));
    if ctx.combo > 1 {
        let rank_col = if ctx.combo >= 6 { [0.18, 0.86, 0.96, 1.0] } else { [0.96, 0.65, 0.16, 1.0] };
        r.hud_rect(22.0, 70.0, 260.0 * ctx.combo_frac.clamp(0.0, 1.0), 3.0, rank_col);
    }

    // World-space diegetic health bars & directional Relay/Lift chevrons
    for bar in ctx.bars {
        let bw = 44.0;
        r.hud_rect(bar.x - bw * 0.5 - 1.0, bar.y - 1.0, bw + 2.0, 6.0, [0.05, 0.06, 0.08, 0.75]);
        r.hud_rect(bar.x - bw * 0.5, bar.y, bw * bar.frac.clamp(0.0, 1.0), 4.0, bar.color);
    }
    for m in ctx.markers {
        let sz = if m.on_screen { 6.0 } else { 8.0 };
        r.hud_rect(m.x - sz, m.y - sz, sz * 2.0, sz * 2.0, [0.06, 0.08, 0.10, 0.72]);
        r.hud_rect(m.x - sz + 2.0, m.y - sz + 2.0, sz * 2.0 - 4.0, sz * 2.0 - 4.0, m.color);
        r.hud_text_centered(m.x, m.y - sz - 13.0, 1.1, m.color, m.label);
    }

    // Center Timer + Relay Pips
    r.hud_rect(cx - 110.0, 18.0, 220.0, 52.0, [0.09, 0.10, 0.13, 0.62]);
    let timer_col = if ctx.timer_s < 12.0 {
        [0.95, 0.24, 0.18, 1.0]
    } else if ctx.elevator_ready {
        [0.18, 0.82, 0.92, 1.0]
    } else {
        [0.96, 0.94, 0.88, 1.0]
    };
    r.hud_text_centered(cx, 25.0, 2.8, timer_col, &format!("{:04.1}", ctx.timer_s.max(0.0)));
    // 3 Relay diamonds/bars
    let total_relays = 3;
    let shattered = total_relays - ctx.relays_alive.min(3);
    for i in 0..total_relays {
        let bx = cx - 44.0 + i as f32 * 32.0;
        let col = if i < shattered {
            [0.18, 0.82, 0.92, 1.0] // Powered Blueprint Cyan
        } else {
            [0.91, 0.23, 0.16, 0.95] // Active Vermilion Core
        };
        r.hud_rect(bx, 57.0, 24.0, 6.0, col);
    }

    // Top-right structural stats
    r.hud_rect(wf - 220.0, 18.0, 198.0, 52.0, [0.09, 0.10, 0.13, 0.62]);
    let right_line = if ctx.elevator_ready { "LIFT UNLOCKED" } else { "BREAK 3 CORES" };
    let rc = if ctx.elevator_ready { [0.18, 0.82, 0.92, 1.0] } else { [0.91, 0.23, 0.16, 1.0] };
    r.hud_text(wf - 208.0, 25.0, 1.8, rc, right_line);
    r.hud_text(wf - 208.0, 48.0, 1.4, [0.78, 0.80, 0.82, 0.9], &format!("SPD {:02.0}M/S  SLB {}", ctx.speed_mps, ctx.collapses));

    // 2. Dynamic Brutalist Crosshair + Hitmarker + Parry Cyan Ring
    let spread = 7.0 + ctx.revolver.recoil_kick * 14.0;
    let ch_col = if ctx.kick_active > 0.02 {
        [0.18, 0.86, 0.96, 1.0]
    } else if ctx.bullet_time > 0.2 {
        [0.35, 0.90, 0.98, 0.95]
    } else {
        [0.96, 0.94, 0.88, 0.92]
    };
    r.hud_rect(cx - 2.0, cy - 2.0, 4.0, 4.0, ch_col);
    r.hud_rect(cx - spread - 8.0, cy - 1.0, 8.0, 2.0, ch_col);
    r.hud_rect(cx + spread, cy - 1.0, 8.0, 2.0, ch_col);
    r.hud_rect(cx - 1.0, cy - spread - 8.0, 2.0, 8.0, ch_col);
    r.hud_rect(cx - 1.0, cy + spread, 2.0, 8.0, ch_col);

    if ctx.hit_marker > 0.05 {
        let a = ctx.hit_marker.min(1.0);
        let d = 10.0;
        let hc = [0.95, 0.24, 0.16, a];
        r.hud_rect(cx - d - 5.0, cy - d, 6.0, 2.0, hc);
        r.hud_rect(cx + d - 1.0, cy - d, 6.0, 2.0, hc);
        r.hud_rect(cx - d - 5.0, cy + d, 6.0, 2.0, hc);
        r.hud_rect(cx + d - 1.0, cy + d, 6.0, 2.0, hc);
    }

    // 3. Center Banner / Elevator Prompt
    if let Some(b) = ctx.banner {
        let alpha = (b.timer * 2.0).clamp(0.0, 1.0);
        r.hud_text_centered(cx, cy + 56.0, 2.3, [b.color[0], b.color[1], b.color[2], alpha], &b.text);
    }
    if ctx.elevator_ready && ctx.near_elevator {
        r.hud_rect(cx - 145.0, cy + 92.0, 290.0, 36.0, [0.07, 0.12, 0.16, 0.85]);
        r.hud_rect(cx - 145.0, cy + 92.0, 290.0, 3.0, [0.18, 0.82, 0.92, 1.0]);
        r.hud_text_centered(cx, cy + 102.0, 2.0, [0.18, 0.88, 0.98, 1.0], "[F] PLUNGE DEEPER");
    }

    // 4. Bottom-Left Integrity (HP) Bar + Installed Blueprint Badges
    if !ctx.upgrades_picked.is_empty() {
        let mut bx = 24.0;
        let by = hf - 86.0;
        for u in ctx.upgrades_picked.iter().take(5) {
            let short = match u {
                UpgradeId::HeavyRecoil => "REC+",
                UpgradeId::ThermiteCylinder => "THRM",
                UpgradeId::HydraulicOverdrive => "KICK",
                UpgradeId::SeismicSlabs => "SEIS",
                UpgradeId::CyanReflex => "SLOW",
                UpgradeId::DoubleTapRelay => "FAST",
            };
            r.hud_rect(bx, by, 44.0, 18.0, [0.08, 0.16, 0.22, 0.82]);
            r.hud_rect(bx, by, 44.0, 2.0, [0.18, 0.84, 0.94, 1.0]);
            r.hud_text_centered(bx + 22.0, by + 5.0, 1.0, [0.18, 0.88, 0.96, 1.0], short);
            bx += 49.0;
        }
    }
    r.hud_rect(24.0, hf - 62.0, 240.0, 36.0, [0.09, 0.10, 0.13, 0.65]);
    let hp_frac = (ctx.hp / ctx.max_hp.max(1.0)).clamp(0.0, 1.0);
    let hp_col = if hp_frac < 0.35 { [0.95, 0.22, 0.16, 1.0] } else { [0.94, 0.92, 0.86, 0.96] };
    r.hud_rect(32.0, hf - 38.0, 224.0 * hp_frac, 6.0, hp_col);
    r.hud_text(32.0, hf - 56.0, 1.8, hp_col, &format!("INTEGRITY {:03.0}", ctx.hp.max(0.0)));

    // 5. Bottom-Right Diegetic 6-Chamber Revolver + Brass Heat Bar (generous padding, zero overflow)
    r.hud_rect(wf - 264.0, hf - 86.0, 240.0, 62.0, [0.08, 0.09, 0.12, 0.78]);
    for i in 0..6u8 {
        let px = wf - 248.0 + i as f32 * 36.0;
        let loaded = i < ctx.revolver.chambers;
        let c = if !loaded {
            [0.24, 0.25, 0.28, 0.7]
        } else if ctx.revolver.heat >= 0.55 {
            [0.98, 0.30, 0.14, 1.0]
        } else {
            [0.96, 0.65, 0.16, 1.0]
        };
        r.hud_rect(px, hf - 74.0, 26.0, 12.0, c);
    }
    let heat_col = if ctx.revolver.heat >= 0.55 {
        [0.98, 0.26, 0.14, 1.0]
    } else {
        [0.95, 0.65, 0.16, 0.95]
    };
    r.hud_rect(wf - 248.0, hf - 53.0, 206.0 * ctx.revolver.heat.clamp(0.0, 1.0), 6.0, heat_col);
    let ammo_hint = if ctx.revolver.heat >= 0.55 {
        "[R] THROW MOLTEN!"
    } else if ctx.revolver.reload_timer > 0.0 {
        "RELOADING..."
    } else {
        "HEAT  //  [R] RELOAD"
    };
    r.hud_text(wf - 248.0, hf - 41.0, 1.25, heat_col, ammo_hint);
}

fn draw_upgrades(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, cards: [UpgradeId; 3]) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.05, 0.07, 0.10, 0.68]);
    r.hud_text_centered(cx, cy - 150.0, 3.4, [0.18, 0.84, 0.94, 1.0], "BLUEPRINT UPGRADE");
    r.hud_text_centered(cx, cy - 112.0, 1.8, [0.88, 0.86, 0.80, 0.9], "PRESS [1] [2] OR [3] TO INSTALL");

    let cw = 250.0;
    let ch = 190.0;
    let gap = 28.0;
    let start_x = cx - (cw * 1.5 + gap);
    for (i, card) in cards.iter().enumerate() {
        let x = start_x + i as f32 * (cw + gap);
        let y = cy - 66.0;
        r.hud_rect(x, y, cw, ch, [0.11, 0.14, 0.19, 0.92]);
        r.hud_rect(x, y, cw, 6.0, [0.96, 0.65, 0.16, 1.0]);
        r.hud_rect(x, y, 4.0, ch, [0.18, 0.78, 0.90, 0.9]);
        r.hud_text(x + 20.0, y + 26.0, 3.0, [0.18, 0.84, 0.94, 1.0], &format!("[{}]", i + 1));
        r.hud_text(x + 20.0, y + 82.0, 2.1, [0.95, 0.93, 0.88, 1.0], card.title());
        r.hud_text(x + 20.0, y + 118.0, 1.5, [0.96, 0.65, 0.16, 1.0], card.desc());
    }
}

fn draw_paused(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.04, 0.05, 0.08, 0.70]);
    r.hud_rect(cx - 240.0, cy - 110.0, 480.0, 220.0, [0.09, 0.11, 0.15, 0.94]);
    r.hud_rect(cx - 240.0, cy - 110.0, 480.0, 5.0, [0.18, 0.84, 0.94, 1.0]);
    r.hud_text_centered(cx, cy - 78.0, 3.8, [0.95, 0.93, 0.88, 1.0], "PAUSED");
    r.hud_text_centered(cx, cy - 12.0, 2.0, [0.18, 0.86, 0.96, 1.0], "[ESC / ENTER]  RESUME");
    r.hud_text_centered(cx, cy + 26.0, 2.0, [0.96, 0.65, 0.16, 1.0], "[R]  RESTART RUN");
    r.hud_text_centered(cx, cy + 64.0, 2.0, [0.91, 0.23, 0.16, 1.0], "[Q]  MAIN MENU");
}

fn draw_end(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, won: bool, ctx: &HudCtx<'_>) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.05, 0.06, 0.09, 0.76]);
    let title = if won { "BREACH CLEARED" } else { "SIGNAL LOST" };
    let col = if won { [0.18, 0.84, 0.94, 1.0] } else { [0.94, 0.24, 0.16, 1.0] };
    r.hud_text_centered(cx, cy - 110.0, 4.2, col, title);
    r.hud_text_centered(cx, cy - 42.0, 2.2, [0.95, 0.93, 0.88, 1.0], &format!("SCORE {}  |  KILLS {}  |  COLLAPSES {}", ctx.score, ctx.kills, ctx.collapses));
    if ctx.best_daily_ms > 0 && ctx.mode == GameMode::DailySeed {
        r.hud_text_centered(cx, cy - 6.0, 1.8, [0.96, 0.65, 0.16, 1.0], &format!("BEST DAILY {:0.2}S", ctx.best_daily_ms as f32 * 0.001));
    }
    r.hud_text_centered(cx, cy + 56.0, 2.2, [0.88, 0.86, 0.80, 1.0], "[ENTER] RETRY   |   [ESC] MENU");
}
