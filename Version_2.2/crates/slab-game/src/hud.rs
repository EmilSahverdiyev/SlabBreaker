use slab_assets::{measure_text_px, UpgradeId};
use slab_gfx::Renderer;
use slab_net::{NetState, RoomCode, SessionInfo, TransportMode};

use crate::state::{
    BannerMsg, BoomerangState, DeagleState, DebugInspectorState, GameMode, GraphicsSettings, MpTab,
    RevolverState, ScreenState, ScythePhase, ScytheState, WeaponKind,
};

pub const TITLE_ITEMS: [&str; 6] = [
    "Breach Run",
    "Daily Seed",
    "Duel vs Mimic",
    "Multiplayer",
    "Settings",
    "Exit",
];

pub const MP_MENU_ITEMS: [&str; 3] = ["Host Server", "Join by Code", "Back"];

pub const PAUSE_ITEMS: [&str; 4] = ["Resume", "Restart Floor", "Settings", "Main Menu"];

pub const SETTINGS_COUNT: usize = 11;
pub const LOADOUT_COUNT: usize = 6;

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
    pub elapsed_s: f32,
    pub floor_depth: u32,
    pub timer_s: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub relays_alive: usize,
    pub cores_shielded: bool,
    pub hostiles_remaining: usize,
    pub score: u32,
    pub combo: u32,
    pub combo_frac: f32,
    pub kills: u32,
    pub collapses: u32,
    pub elevator_ready: bool,
    pub near_elevator: bool,
    pub active_weapon: WeaponKind,
    pub revolver: &'a RevolverState,
    pub deagle: &'a DeagleState,
    pub scythe: &'a ScytheState,
    pub scythe_phase: Option<ScythePhase>,
    pub boomerang: &'a BoomerangState,
    pub active_boomerangs: usize,
    pub kick_active: f32,
    pub parry_whiff_cd: f32,
    pub hit_marker: f32,
    pub bullet_time: f32,
    pub speed_mps: f32,
    pub banner: Option<&'a BannerMsg>,
    pub cards: [UpgradeId; 3],
    pub upgrades_picked: &'a [UpgradeId],
    pub markers: &'a [HudMarker],
    pub bars: &'a [WorldBar],
    pub best_daily_ms: u32,

    // Interactive diegetic menu state
    pub menu_cursor: usize,
    pub menu_cursor_y_smooth: f32,
    pub mp_tab: MpTab,
    pub host_code: RoomCode,
    pub join_input: &'a str,
    pub mp_feedback: Option<&'a str>,
    pub mp_info: Option<&'a SessionInfo>,
    pub rival_hp: Option<f32>,
    pub settings: &'a GraphicsSettings,

    // Version 2.0 HUD telemetry & Debug Inspector
    pub sector_name: &'a str,
    pub spawn_delay_s: f32,
    pub slamming: bool,
    pub parry_success: f32,
    pub debug: &'a DebugInspectorState,
    pub debug_tris: usize,
    pub debug_parts: usize,
    pub debug_live_lines: &'a [String],
}

// Cohesive industrial-optical color palette
const COL_BONE: [f32; 4] = [0.96, 0.95, 0.91, 0.98];
const COL_MUTED: [f32; 4] = [0.80, 0.79, 0.74, 0.64];
const COL_AMBER: [f32; 4] = [0.95, 0.72, 0.28, 0.96];
const COL_VERMILION: [f32; 4] = [0.94, 0.27, 0.18, 1.0];
const COL_CYAN: [f32; 4] = [0.22, 0.86, 0.96, 1.0];

pub fn draw_hud(r: &mut Renderer, ctx: &HudCtx<'_>) {
    let (wf, hf) = {
        let (w, h) = r.size();
        (w as f32, h as f32)
    };
    let cx = wf * 0.5;
    let cy = hf * 0.5;

    // Subtle bullet-time blueprint cyan edge frame
    if ctx.bullet_time > 0.05 && ctx.screen == ScreenState::Playing {
        let a = ctx.bullet_time * 0.34;
        let t = 4.0;
        r.hud_rect(0.0, 0.0, wf, t, [0.20, 0.84, 0.96, a]);
        r.hud_rect(0.0, hf - t, wf, t, [0.20, 0.84, 0.96, a]);
        r.hud_rect(0.0, 0.0, t, hf, [0.20, 0.84, 0.96, a]);
        r.hud_rect(wf - t, 0.0, t, hf, [0.20, 0.84, 0.96, a]);
    }

    match ctx.screen {
        ScreenState::Title => draw_title(r, wf, hf, cx, ctx),
        ScreenState::Multiplayer => draw_multiplayer(r, wf, hf, cx, ctx),
        ScreenState::Settings => draw_settings(r, wf, hf, cx, ctx),
        ScreenState::WeaponLoadout => draw_weapon_loadout(r, wf, hf, cx, ctx),
        ScreenState::DebugInspector => draw_debug_inspector(r, wf, hf, cx, ctx),
        ScreenState::Playing => draw_playing(r, wf, hf, cx, cy, ctx),
        ScreenState::Paused => {
            draw_playing(r, wf, hf, cx, cy, ctx);
            draw_paused(r, wf, hf, cx, cy, ctx);
        }
        ScreenState::Upgrades => {
            draw_playing(r, wf, hf, cx, cy, ctx);
            draw_upgrades(r, wf, hf, cx, cy, ctx);
        }
        ScreenState::Victory => draw_end(r, wf, hf, cx, cy, true, ctx),
        ScreenState::GameOver => draw_end(r, wf, hf, cx, cy, false, ctx),
    }
}

/// Shared atmospheric optical reticle hairlines framing floating menu screens (no hard rectangular box!).
fn draw_optical_reticle_grid(r: &mut Renderer, wf: f32, hf: f32, cx: f32) {
    // Delicate prismatic optical calibration lines (inspired by analog lens/HUD projection!)
    let frame_w = (wf * 0.56).min(760.0);
    let left_x = cx - frame_w * 0.5;
    let right_x = cx + frame_w * 0.5;
    r.hud_chromatic_line_h(left_x - 80.0, hf * 0.275, frame_w + 160.0, 0.26);
    r.hud_chromatic_line_h(left_x - 60.0, hf * 0.695, frame_w + 120.0, 0.22);
    r.hud_chromatic_line_v(left_x + 48.0, hf * 0.20, hf * 0.56, 0.18);
    r.hud_chromatic_line_v(right_x - 48.0, hf * 0.20, hf * 0.56, 0.18);
    r.hud_chromatic_line_v(cx, hf * 0.06, hf * 0.84, 0.10);
}

/// Draws clean amber-keycap + white-action hint pairs centered at `(cx, y)`.
fn draw_key_hints(r: &mut Renderer, cx: f32, y: f32, pairs: &[(&str, &str)]) {
    let px = 19.0;
    let tr = 0.03;
    let gap_kv = 10.0;
    let gap_pair = 34.0;
    let mut total_w = 0.0f32;
    for (i, (k, v)) in pairs.iter().enumerate() {
        total_w += measure_text_px(k, px, tr) + gap_kv + measure_text_px(v, px, tr);
        if i + 1 < pairs.len() {
            total_w += gap_pair;
        }
    }
    let mut x = cx - total_w * 0.5;
    for (i, (k, v)) in pairs.iter().enumerate() {
        r.hud_text_ex(x, y, px, tr, 0.46, 0.30, COL_AMBER, k);
        x += measure_text_px(k, px, tr) + gap_kv;
        r.hud_text_ex(x, y, px, tr, 0.49, 0.14, [0.92, 0.91, 0.86, 0.90], v);
        x += measure_text_px(v, px, tr);
        if i + 1 < pairs.len() {
            x += gap_pair;
        }
    }
}

pub fn title_item_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let bar_w = (wf * 0.36).clamp(360.0, 480.0);
    let bar_h = 36.0;
    let start_y = hf * 0.305;
    let step_y = 39.0;
    (wf * 0.5 - bar_w * 0.5, start_y + idx as f32 * step_y, bar_w, bar_h)
}

fn draw_title(r: &mut Renderer, wf: f32, hf: f32, cx: f32, ctx: &HudCtx<'_>) {
    draw_optical_reticle_grid(r, wf, hf, cx);

    // Bold wide-tracked smooth industrial grotesque title with soft luminous optical halo
    let pulse = 0.5 + 0.5 * (ctx.elapsed_s * 2.1).sin();
    r.hud_text_centered_ex(
        cx,
        hf * 0.135,
        66.0,
        0.06,
        0.41,
        0.44 + pulse * 0.08,
        [0.98, 0.97, 0.93, 0.98],
        "SLABBREAKER",
    );
    r.hud_text_centered_ex(
        cx,
        hf * 0.232,
        18.0,
        0.18,
        0.48,
        0.24,
        [0.94, 0.66, 0.26, 0.86],
        "FLOOR -09   //   STRUCTURAL BREACH",
    );

    // Smoothly interpolated glowing bracket bar behind active selection
    let (bx, _, bw, bh) = title_item_rect(wf, hf, ctx.menu_cursor.min(TITLE_ITEMS.len() - 1));
    let accent = match ctx.menu_cursor {
        1 => COL_CYAN,
        2 | 3 => COL_AMBER,
        5 => COL_VERMILION,
        _ => [0.95, 0.93, 0.88, 1.0],
    };
    r.hud_bracket_bar(bx, ctx.menu_cursor_y_smooth, bw, bh, accent, pulse);

    // Menu options (clean mixed-case industrial sans, zero clutter)
    for (i, &label) in TITLE_ITEMS.iter().enumerate() {
        let (_, iy, _, ih) = title_item_rect(wf, hf, i);
        let active = i == ctx.menu_cursor;
        let px_h = if active { 26.0 } else { 23.0 };
        let ty = iy + (ih - px_h) * 0.5;
        let col = if active { COL_BONE } else { COL_MUTED };
        let weight = if active { 0.44 } else { 0.51 };
        let glow = if active { 0.36 } else { 0.08 };
        r.hud_text_centered_ex(cx, ty, px_h, 0.035, weight, glow, col, label);
    }

    // Subtle dynamic context subtitle for selected mode
    let sub = match ctx.menu_cursor {
        0 => "8 escalating brutalist floors + 4 weapons + floor retry checkpoints",
        1 => "Random complex arena + balanced tactical AI + 90s trial + Cyan ghost",
        2 => "Random complex arena 1v1 against Mimic rival (parkour + bank shots)",
        3 => "Global Internet 1v1 | 4-part Hex Code (00-FF) | Relay + Direct P2P",
        4 => "Graphics Preset (Low/Med/High), FPS Cap, sensitivity, weapon slots & Debug Lab",
        _ => "Terminate Floor -09 observation link and return to desktop",
    };
    r.hud_text_centered_ex(cx, hf * 0.652, 16.5, 0.025, 0.47, 0.16, [0.88, 0.87, 0.82, 0.84], sub);

    // Diegetic amber-accented key prompts floating cleanly above the 3D control console
    draw_key_hints(r, cx, hf * 0.720, &[("Enter", "Select"), ("Up/Down", "Move"), ("Esc", "Quit")]);

    // Subtle corner build stamp
    r.hud_text_ex(wf - 196.0, hf - 28.0, 14.0, 0.05, 0.50, 0.08, [0.80, 0.80, 0.76, 0.48], "VER 2.2 // REAPER");
}

pub fn mp_menu_item_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let bar_w = (wf * 0.36).clamp(360.0, 480.0);
    let bar_h = 42.0;
    let start_y = hf * 0.37;
    let step_y = 52.0;
    (wf * 0.5 - bar_w * 0.5, start_y + idx as f32 * step_y, bar_w, bar_h)
}

fn draw_multiplayer(r: &mut Renderer, wf: f32, hf: f32, cx: f32, ctx: &HudCtx<'_>) {
    draw_optical_reticle_grid(r, wf, hf, cx);
    let pulse = 0.5 + 0.5 * (ctx.elapsed_s * 2.4).sin();

    r.hud_text_centered_ex(cx, hf * 0.14, 52.0, 0.06, 0.42, 0.42, COL_BONE, "MULTIPLAYER");
    r.hud_text_centered_ex(
        cx,
        hf * 0.228,
        17.0,
        0.14,
        0.48,
        0.24,
        COL_CYAN,
        "INTERNET DUEL  //  4-PART HEX CODE (00-FF)",
    );

    match ctx.mp_tab {
        MpTab::Menu => {
            let (bx, _, bw, bh) = mp_menu_item_rect(wf, hf, ctx.menu_cursor.min(MP_MENU_ITEMS.len() - 1));
            let accent = match ctx.menu_cursor {
                0 => COL_AMBER,
                1 => COL_CYAN,
                _ => COL_BONE,
            };
            r.hud_bracket_bar(bx, ctx.menu_cursor_y_smooth, bw, bh, accent, pulse);

            for (i, &label) in MP_MENU_ITEMS.iter().enumerate() {
                let (_, iy, _, ih) = mp_menu_item_rect(wf, hf, i);
                let active = i == ctx.menu_cursor;
                let px_h = if active { 27.0 } else { 23.0 };
                let ty = iy + (ih - px_h) * 0.5;
                r.hud_text_centered_ex(
                    cx,
                    ty,
                    px_h,
                    0.035,
                    if active { 0.44 } else { 0.51 },
                    if active { 0.36 } else { 0.08 },
                    if active { COL_BONE } else { COL_MUTED },
                    label,
                );
            }

            let desc = match ctx.menu_cursor {
                0 => "Create an online room with a 4-part (00-FF) code reachable from anywhere",
                1 => "Enter a host's 4-part hex code to join across the Internet (no LAN required)",
                _ => "Return to Main Menu",
            };
            r.hud_text_centered_ex(cx, hf * 0.625, 16.0, 0.025, 0.50, 0.10, [0.84, 0.83, 0.78, 0.76], desc);
            draw_key_hints(r, cx, hf * 0.725, &[("Enter", "Select"), ("Esc", "Back")]);
        }

        MpTab::Hosting => {
            r.hud_text_centered_ex(
                cx,
                hf * 0.325,
                18.0,
                0.10,
                0.49,
                0.16,
                [0.86, 0.85, 0.80, 0.82],
                "SHARE THIS 4-PART SERVER CODE WITH YOUR RIVAL",
            );

            // 4 sleek luminous hex chambers: [ B4 ] - [ 0F ] - [ E9 ] - [ 3C ]
            let box_w = 104.0;
            let box_h = 84.0;
            let gap = 30.0;
            let total_w = box_w * 4.0 + gap * 3.0;
            let sx = cx - total_w * 0.5;
            let by = hf * 0.375;

            for i in 0..4 {
                let x = sx + i as f32 * (box_w + gap);
                let hex = format!("{:02X}", ctx.host_code.0[i]);
                let dec = format!("{:03}", ctx.host_code.0[i]);
                // Translucent optical glass chamber
                r.hud_rect_grad_v(x, by, box_w, box_h, [0.08, 0.12, 0.16, 0.64], [0.04, 0.06, 0.09, 0.78]);
                r.hud_rect(x, by, box_w, 2.5, [0.22, 0.86, 0.96, 0.85]);
                r.hud_rect(x, by + box_h - 2.0, box_w, 2.0, [0.95, 0.72, 0.28, 0.55]);
                // Corner ticks
                r.hud_rect(x, by, 3.0, 14.0, COL_CYAN);
                r.hud_rect(x + box_w - 3.0, by, 3.0, 14.0, COL_CYAN);
                r.hud_rect(x, by + box_h - 14.0, 3.0, 14.0, COL_AMBER);
                r.hud_rect(x + box_w - 3.0, by + box_h - 14.0, 3.0, 14.0, COL_AMBER);

                r.hud_text_centered_ex(x + box_w * 0.5, by + 14.0, 42.0, 0.08, 0.42, 0.40, COL_BONE, &hex);
                r.hud_text_centered_ex(x + box_w * 0.5, by + 62.0, 13.0, 0.08, 0.50, 0.08, [0.76, 0.80, 0.82, 0.58], &dec);

                if i < 3 {
                    r.hud_rect(x + box_w + 8.0, by + box_h * 0.44, gap - 16.0, 2.5, [0.95, 0.72, 0.28, 0.78]);
                }
            }

            // Live Internet node status line
            let (st_col, st_line, nat_line) = if let Some(info) = ctx.mp_info {
                let col = match info.state {
                    NetState::Connected => COL_CYAN,
                    NetState::WaitingForPeer => COL_AMBER,
                    NetState::Error => COL_VERMILION,
                    _ => [0.85, 0.85, 0.80, 0.9],
                };
                let nat = if let Some(pa) = info.public_addr {
                    format!("STUN PUBLIC NAT READY ({}:{})  //  AUTO RELAY + P2P", pa.ip(), pa.port())
                } else if !info.broker.is_empty() {
                    format!("INTERNET RELAY ONLINE ({})  //  NO PORT FORWARD NEEDED", info.broker)
                } else {
                    "PROBING GLOBAL INTERNET NODE & LAN...".to_string()
                };
                (col, info.status_line.as_str(), nat)
            } else {
                (COL_AMBER, "STARTING HOST...", String::new())
            };

            let sy = by + box_h + 26.0;
            // Pulsing live beacon dot dynamically positioned 18px left of the status line (never overlaps!)
            let dot_a = 0.45 + 0.55 * pulse;
            let st_w = measure_text_px(st_line, 20.0, 0.04);
            r.hud_rect(cx - st_w * 0.5 - 20.0, sy + 6.0, 8.0, 8.0, [st_col[0], st_col[1], st_col[2], dot_a]);
            r.hud_text_centered_ex(cx, sy, 20.0, 0.04, 0.46, 0.28, st_col, st_line);
            r.hud_text_centered_ex(cx, sy + 28.0, 15.0, 0.03, 0.47, 0.14, [0.84, 0.86, 0.88, 0.78], &nat_line);

            if let Some(fb) = ctx.mp_feedback {
                r.hud_text_centered_ex(cx, sy + 54.0, 17.0, 0.05, 0.46, 0.30, COL_CYAN, fb);
            }

            draw_key_hints(
                r,
                cx,
                hf * 0.735,
                &[("C", "Copy Code"), ("R", "New Code"), ("Enter", "Wait in Arena"), ("Esc", "Back")],
            );
        }

        MpTab::Joining => {
            r.hud_text_centered_ex(
                cx,
                hf * 0.325,
                18.0,
                0.08,
                0.49,
                0.16,
                [0.86, 0.85, 0.80, 0.82],
                "ENTER HOST'S 4-PART HEX CODE (0-9, A-F)",
            );

            let raw: Vec<char> = ctx.join_input.chars().collect();
            let box_w = 104.0;
            let box_h = 84.0;
            let gap = 30.0;
            let total_w = box_w * 4.0 + gap * 3.0;
            let sx = cx - total_w * 0.5;
            let by = hf * 0.375;
            let active_box = (raw.len() / 2).min(3);
            let blink_on = ((ctx.elapsed_s * 2.4) as u32) % 2 == 0;

            for i in 0..4 {
                let x = sx + i as f32 * (box_w + gap);
                let is_cur = i == active_box && raw.len() < 8;
                let c0 = raw.get(i * 2).copied();
                let c1 = raw.get(i * 2 + 1).copied();
                let mut disp = String::with_capacity(2);
                disp.push(c0.unwrap_or('_'));
                disp.push(c1.unwrap_or('_'));

                let border_col = if is_cur {
                    COL_CYAN
                } else if c0.is_some() && c1.is_some() {
                    COL_AMBER
                } else {
                    [0.65, 0.68, 0.70, 0.45]
                };

                r.hud_rect_grad_v(
                    x,
                    by,
                    box_w,
                    box_h,
                    if is_cur { [0.10, 0.18, 0.24, 0.74] } else { [0.06, 0.08, 0.11, 0.66] },
                    [0.03, 0.05, 0.07, 0.80],
                );
                r.hud_rect(x, by, box_w, if is_cur { 3.0 } else { 2.0 }, border_col);
                r.hud_rect(x, by + box_h - 2.0, box_w, 2.0, border_col);
                r.hud_rect(x, by, 3.0, 14.0, border_col);
                r.hud_rect(x + box_w - 3.0, by, 3.0, 14.0, border_col);

                let text_col = if c0.is_some() { COL_BONE } else { [0.58, 0.62, 0.65, 0.45] };
                r.hud_text_centered_ex(x + box_w * 0.5, by + 16.0, 42.0, 0.10, 0.42, if is_cur { 0.42 } else { 0.22 }, text_col, &disp);

                if is_cur && blink_on {
                    let cx_bar = if c0.is_none() { x + 28.0 } else { x + 56.0 };
                    r.hud_rect(cx_bar, by + 64.0, 22.0, 3.0, COL_CYAN);
                } else if let (Some(a), Some(b)) = (c0, c1) {
                    let pair = format!("{a}{b}");
                    if let Ok(val) = u8::from_str_radix(&pair, 16) {
                        r.hud_text_centered_ex(x + box_w * 0.5, by + 62.0, 13.0, 0.08, 0.50, 0.08, [0.76, 0.80, 0.82, 0.58], &format!("{val:03}"));
                    }
                }

                if i < 3 {
                    r.hud_rect(x + box_w + 8.0, by + box_h * 0.44, gap - 16.0, 2.5, [0.85, 0.82, 0.74, 0.55]);
                }
            }

            let sy = by + box_h + 30.0;
            if let Some(info) = ctx.mp_info {
                let col = match info.state {
                    NetState::Connected => COL_CYAN,
                    NetState::Error => COL_VERMILION,
                    _ => COL_AMBER,
                };
                r.hud_text_centered_ex(cx, sy, 20.0, 0.04, 0.46, 0.28, col, &info.status_line);
                if !info.broker.is_empty() {
                    r.hud_text_centered_ex(
                        cx,
                        sy + 28.0,
                        14.5,
                        0.03,
                        0.50,
                        0.08,
                        [0.78, 0.82, 0.84, 0.68],
                        &format!("INTERNET RELAY: {}  //  AUTO UPGRADES TO DIRECT P2P", info.broker),
                    );
                }
            } else if let Some(fb) = ctx.mp_feedback {
                r.hud_text_centered_ex(cx, sy, 18.0, 0.04, 0.47, 0.22, COL_AMBER, fb);
            } else {
                r.hud_text_centered_ex(
                    cx,
                    sy,
                    16.0,
                    0.03,
                    0.50,
                    0.10,
                    [0.80, 0.82, 0.84, 0.72],
                    "Works globally across different networks - LAN not required",
                );
            }

            draw_key_hints(
                r,
                cx,
                hf * 0.735,
                &[("0-9 A-F", "Type"), ("Ctrl+V", "Paste"), ("Enter", "Connect"), ("Esc", "Back")],
            );
        }
    }
}

pub fn settings_item_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let bar_w = (wf * 0.50).clamp(490.0, 660.0);
    let bar_h = 27.0;
    let start_y = hf * 0.242;
    let step_y = 31.0;
    (wf * 0.5 - bar_w * 0.5, start_y + idx as f32 * step_y, bar_w, bar_h)
}

pub fn loadout_item_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let bar_w = (wf * 0.48).clamp(470.0, 640.0);
    let bar_h = 38.0;
    let start_y = hf * 0.305;
    let step_y = 44.0;
    (wf * 0.5 - bar_w * 0.5, start_y + idx as f32 * step_y, bar_w, bar_h)
}

fn draw_settings(r: &mut Renderer, wf: f32, hf: f32, cx: f32, ctx: &HudCtx<'_>) {
    draw_optical_reticle_grid(r, wf, hf, cx);
    let pulse = 0.5 + 0.5 * (ctx.elapsed_s * 2.1).sin();

    r.hud_text_centered_ex(cx, hf * 0.115, 48.0, 0.06, 0.42, 0.42, COL_BONE, "SETTINGS");
    r.hud_text_centered_ex(cx, hf * 0.190, 15.5, 0.14, 0.48, 0.20, COL_AMBER, "GRAPHICS PRESET  //  FPS CAP  //  LOADOUT");

    let (bx, _, bw, bh) = settings_item_rect(wf, hf, ctx.menu_cursor.min(SETTINGS_COUNT - 1));
    let (px, py, pw, _) = settings_item_rect(wf, hf, 0);
    let (_, last_y, _, last_h) = settings_item_rect(wf, hf, SETTINGS_COUNT - 1);
    // Subtle dark smoked-glass backing plate so Settings labels stay razor-crisp over bright cores
    r.hud_rect_grad_v(
        px - 18.0,
        py - 12.0,
        pw + 36.0,
        (last_y + last_h - py) + 24.0,
        [0.03, 0.04, 0.06, 0.54],
        [0.02, 0.03, 0.05, 0.62],
    );
    let bar_accent = if matches!(ctx.menu_cursor, 0 | 1 | 7 | 8 | 9) {
        COL_CYAN
    } else {
        COL_AMBER
    };
    r.hud_bracket_bar(bx, ctx.menu_cursor_y_smooth, bw, bh, bar_accent, pulse);

    let ws = ctx.settings.weapon_slots;
    let slots_summary = format!(
        "[ {} {} {} {} ]",
        ws[0].short_label(),
        ws[1].short_label(),
        ws[2].short_label(),
        ws[3].short_label()
    );
    let bloom_lbl = if ctx.settings.preset == slab_gfx::GraphicsPreset::Low {
        "< OFF (LOW) >".into()
    } else if ctx.settings.bloom {
        "< ON >".into()
    } else {
        "< OFF >".into()
    };
    let rows: [(&str, String); SETTINGS_COUNT] = [
        ("Graphics Preset", format!("< {} >", ctx.settings.preset.name())),
        ("FPS Cap (Menu 60 / Unfocus 30)", format!("< {} >", ctx.settings.fps_cap.label())),
        ("Mouse Sensitivity", format!("< {:.2}x >", ctx.settings.sens_mult)),
        ("Field of View", format!("< {:.0} DEG >", ctx.settings.base_fov)),
        ("HDR Bloom", bloom_lbl),
        ("Optical Chromatic FX", if ctx.settings.optical_fx { "< ON >".into() } else { "< OFF >".into() }),
        ("Film Grain & Scanlines", if ctx.settings.film_grain { "< ON >".into() } else { "< OFF >".into() }),
        ("Weapon Slot Loadout [1-4]", slots_summary),
        ("Debug HUD Overlay", if ctx.settings.debug_hud { "< ON >".into() } else { "< OFF >".into() }),
        ("Model & Mechanics Debug Lab", "[ ENTER ]".into()),
        ("Back", String::new()),
    ];

    for (i, (k, v)) in rows.iter().enumerate() {
        let (rx, ry, rw, rh) = settings_item_rect(wf, hf, i);
        let active = i == ctx.menu_cursor;
        let px_h = if active { 18.5 } else { 16.5 };
        let ty = ry + (rh - px_h) * 0.5;
        let col = if active { COL_BONE } else { COL_MUTED };
        let wgt = if active { 0.45 } else { 0.51 };
        if v.is_empty() {
            r.hud_text_centered_ex(cx, ty, px_h, 0.035, wgt, if active { 0.34 } else { 0.08 }, col, k);
        } else {
            r.hud_text_ex(rx + 22.0, ty, px_h, 0.03, wgt, if active { 0.30 } else { 0.08 }, col, k);
            let vw = measure_text_px(v, px_h, 0.04);
            let vcol = if active {
                if matches!(i, 0 | 1 | 7 | 8 | 9) { COL_CYAN } else { COL_AMBER }
            } else {
                [0.76, 0.78, 0.78, 0.72]
            };
            r.hud_text_ex(rx + rw - vw - 22.0, ty, px_h, 0.04, 0.46, if active { 0.32 } else { 0.08 }, vcol, v);
        }
    }

    draw_key_hints(r, cx, hf * 0.755, &[("Left/Right", "Adjust"), ("Enter", "Open / Toggle"), ("Esc", "Back")]);
}

fn draw_weapon_loadout(r: &mut Renderer, wf: f32, hf: f32, cx: f32, ctx: &HudCtx<'_>) {
    draw_optical_reticle_grid(r, wf, hf, cx);
    let pulse = 0.5 + 0.5 * (ctx.elapsed_s * 2.2).sin();

    r.hud_text_centered_ex(cx, hf * 0.135, 46.0, 0.06, 0.42, 0.42, COL_BONE, "WEAPON LOADOUT");
    r.hud_text_centered_ex(
        cx,
        hf * 0.218,
        16.0,
        0.12,
        0.48,
        0.22,
        COL_CYAN,
        "ASSIGN WEAPONS TO KEYS [1] - [4]  //  AUTO-SWAPS DUPLICATES",
    );

    let (bx, _, bw, bh) = loadout_item_rect(wf, hf, ctx.menu_cursor.min(LOADOUT_COUNT - 1));
    let bar_accent = if ctx.menu_cursor < 4 { COL_CYAN } else { COL_AMBER };
    r.hud_bracket_bar(bx, ctx.menu_cursor_y_smooth, bw, bh, bar_accent, pulse);

    let ws = ctx.settings.weapon_slots;
    let rows: [(&str, String); LOADOUT_COUNT] = [
        ("KEY [1] SLOT", format!("< {} >", ws[0].name())),
        ("KEY [2] SLOT", format!("< {} >", ws[1].name())),
        ("KEY [3] SLOT", format!("< {} >", ws[2].name())),
        ("KEY [4] SLOT", format!("< {} >", ws[3].name())),
        ("Reset Default Order", "[ ENTER ]".into()),
        ("Back to Settings", String::new()),
    ];

    for (i, (k, v)) in rows.iter().enumerate() {
        let (rx, ry, rw, rh) = loadout_item_rect(wf, hf, i);
        let active = i == ctx.menu_cursor;
        let px_h = if active { 21.5 } else { 19.0 };
        let ty = ry + (rh - px_h) * 0.5;
        let col = if active { COL_BONE } else { COL_MUTED };
        let wgt = if active { 0.45 } else { 0.51 };
        if v.is_empty() {
            r.hud_text_centered_ex(cx, ty, px_h, 0.035, wgt, if active { 0.34 } else { 0.08 }, col, k);
        } else {
            r.hud_text_ex(rx + 24.0, ty, px_h, 0.03, wgt, if active { 0.30 } else { 0.08 }, col, k);
            let vw = measure_text_px(v, px_h, 0.04);
            let vcol = if active {
                if i < 4 { COL_CYAN } else { COL_AMBER }
            } else {
                [0.78, 0.80, 0.80, 0.76]
            };
            r.hud_text_ex(rx + rw - vw - 24.0, ty, px_h, 0.04, 0.46, if active { 0.32 } else { 0.08 }, vcol, v);
        }
    }

    let hint_desc = if ctx.menu_cursor < 4 {
        match ws[ctx.menu_cursor] {
            WeaponKind::Revolver => "6-shot top-break revolver | Recoil-jump | [R] Reload / Molten Bomb",
            WeaponKind::RicochetDeagle => "7-round ricochet hand-cannon | 180-2x wall bounce + bonus damage",
            WeaponKind::Scythe => "Bone-spine melee cleave | [R] Throw: wall bounce -> floor embed / enemy bounce",
            WeaponKind::Boomerang => "Curved double-hit boomerang | [R] Triple fan (center straight vanish + 2 curved)",
        }
    } else {
        "Customize which number key equips each weapon during combat"
    };
    r.hud_text_centered_ex(cx, hf * 0.695, 15.5, 0.025, 0.48, 0.14, [0.88, 0.87, 0.82, 0.86], hint_desc);
    draw_key_hints(r, cx, hf * 0.748, &[("Left/Right", "Swap Weapon"), ("Enter", "Cycle / Confirm"), ("Esc", "Back")]);
}

fn draw_debug_inspector(r: &mut Renderer, wf: f32, hf: f32, cx: f32, ctx: &HudCtx<'_>) {
    let d = ctx.debug;
    // Top title strip
    r.hud_rect_grad_h(18.0, 16.0, 520.0, 62.0, [0.04, 0.07, 0.10, 0.78], [0.04, 0.07, 0.10, 0.14]);
    r.hud_rect(18.0, 16.0, 4.0, 62.0, COL_CYAN);
    r.hud_text_ex(32.0, 21.0, 21.0, 0.05, 0.44, 0.28, COL_CYAN, "DEBUG LAB // MODEL & MECHANICS INSPECTOR");
    r.hud_text_ex(32.0, 48.0, 16.0, 0.04, 0.47, 0.16, COL_BONE, &format!("[{}/8]  {}", d.model_idx + 1, d.model_name()));

    // Left inspector telemetry panel
    let px = 18.0;
    let py = 92.0;
    let pw = 368.0;
    let ph = 376.0;
    r.hud_rect_grad_v(px, py, pw, ph, [0.04, 0.06, 0.09, 0.78], [0.03, 0.04, 0.06, 0.84]);
    r.hud_rect(px, py, pw, 2.0, COL_CYAN);
    r.hud_rect(px, py, 3.0, ph, [0.22, 0.86, 0.96, 0.55]);

    r.hud_text_ex(px + 16.0, py + 14.0, 15.0, 0.06, 0.46, 0.18, COL_AMBER, "GEOMETRY & ARTICULATION");
    r.hud_text_ex(
        px + 16.0,
        py + 38.0,
        15.0,
        0.03,
        0.49,
        0.10,
        COL_BONE,
        &format!("TRIANGLES: {}   |   JOINTS: {}", ctx.debug_tris, ctx.debug_parts),
    );
    r.hud_text_ex(
        px + 16.0,
        py + 60.0,
        14.0,
        0.03,
        0.49,
        0.10,
        [0.78, 0.84, 0.88, 0.88],
        &format!("ORBIT: {:.0} DEG  PITCH: {:.0}  ZOOM: {:.2}M", d.orbit_yaw.to_degrees(), d.orbit_pitch.to_degrees(), d.zoom),
    );

    r.hud_rect(px + 16.0, py + 86.0, pw - 32.0, 1.0, [0.5, 0.6, 0.7, 0.25]);
    r.hud_text_ex(px + 16.0, py + 96.0, 15.0, 0.06, 0.46, 0.18, COL_AMBER, "ANIMATION & MECHANIC [UP/DN + SPACE]");

    let anims = d.anim_list();
    let cur_anim = d.anim_idx % anims.len();
    for (ai, name) in anims.iter().enumerate() {
        let ay = py + 120.0 + ai as f32 * 22.0;
        let sel = ai == cur_anim;
        if sel {
            r.hud_rect(px + 14.0, ay - 2.0, pw - 28.0, 20.0, [0.14, 0.36, 0.46, 0.45]);
            r.hud_rect(px + 14.0, ay - 2.0, 3.0, 20.0, COL_CYAN);
        }
        r.hud_text_ex(
            px + 24.0,
            ay,
            14.5,
            0.04,
            if sel { 0.45 } else { 0.50 },
            if sel { 0.24 } else { 0.06 },
            if sel { COL_BONE } else { COL_MUTED },
            name,
        );
    }

    // Bottom of left card: interactive debug toggles
    let ty = py + ph - 74.0;
    r.hud_rect(px + 16.0, ty - 8.0, pw - 32.0, 1.0, [0.5, 0.6, 0.7, 0.25]);
    let spd_lbl = match d.speed_idx { 0 => "1.00X", 1 => "0.50X", 2 => "0.25X", _ => "PAUSED" };
    r.hud_text_ex(px + 16.0, ty, 14.0, 0.04, 0.47, 0.14, COL_CYAN, &format!("[T] SPEED: {spd_lbl}    [V] SPIN: {}", if d.auto_spin { "ON" } else { "OFF" }));
    r.hud_text_ex(px + 16.0, ty + 22.0, 14.0, 0.04, 0.47, 0.14, COL_AMBER, &format!("[X] EXPLODED JOINTS: {}   [H] RANGES: {}", if d.exploded { "ON" } else { "OFF" }, if d.show_ranges { "ON" } else { "OFF" }));
    r.hud_text_ex(px + 16.0, ty + 44.0, 13.5, 0.03, 0.49, 0.08, [0.80, 0.84, 0.86, 0.82], "[R] RESET CAMERA   |   [SPACE] TRIGGER + SFX");

    // Top-right combat profile specs card
    let spec_lines: [&str; 4] = match d.model_idx {
        0 => [
            "ROLE: BREACHER EXO-DROID (HYBRID MODEL)",
            "PARRY: LEFT HYDRAULIC GAUNTLET + ICONIC RING",
            "SLAM: JUMP + SHIFT AIR DIVE SHOCKWAVE",
            "HEAT: +26% ONLY ON ENEMY / CORE HITS",
        ],
        1 => [
            "ROLE: MID-CLOSE BRAWLER (RANGE <= 21.5M)",
            "MELEE: CLOSE-RANGE HYDRAULIC KICK (<= 3.7M)",
            "WEAPON: 4-BARREL INDEXING PLASMA CANNON",
            "PARRYABLE KICK STAGGERS FOR 1.1S",
        ],
        2 => [
            "ROLE: MID-LONG AERIAL ARTILLERY (15-42M)",
            "BEHAVIOR: ORBITS AT 25M, RETREATS IF RUSHED",
            "RIG: TRACKING HEAD + 2-SEG TAIL + 4 WINGS",
            "WEAPON: CRIMSON LANCE / 3-BOLT CRESCENT",
        ],
        3 => [
            "ROLE: HEAVY SIEGE ANCHOR (RANGE <= 28.5M)",
            "MELEE: HEAVY STOMP KICK (<= 4.1M)",
            "WEAPON: 3 TO 5 BOLT SUPPRESSION FAN",
            "SCALE: 1.38X DARK WARLORD ARMOR",
        ],
        4 => [
            "WEAPON 1: 6-CHAMBER TOP-BREAK REVOLVER",
            "RELOAD: BARREL BREAK + DRUM EJECT + INSERT",
            "PARRY ARM: FULL ARTICULATED LEFT GAUNTLET",
            "MOLTEN: PRESS [R] AT >= 55% HEAT TO THROW",
        ],
        5 => [
            "WEAPON 2: .50 AE RICOCHET DEAGLE (7 RDS)",
            "PHYSICS: SPECULAR WALL BOUNCE (180 - 2X DEG)",
            "BONUS: +25% DAMAGE PER WALL RICOCHET (4 MAX)",
            "ANIMATION: CHROME BLOWBACK SLIDE + MAG SWAP",
        ],
        6 => [
            "WEAPON 3: CRIMSON-EDGE REAPER SCYTHE",
            "LMB: 3-HIT FORWARD DASH COMBO CLEAVE",
            "PRESS [R]: THROW -> EMBEDS BEFORE RECALL",
            "PARRY WORKS SEAMLESSLY WITH ALL 4 WEAPONS",
        ],
        _ => [
            "WEAPON 4: CRIMSON-GRIP EDGED BOOMERANG",
            "LMB: CURVED THROW — DAMAGES OUT & RETURN!",
            "PRESS [R]: TRIPLE FAN THROW (3 BOOMERANGS)",
            "CENTER STRAIGHT VANISH + 2 LEFT/RIGHT RETURN",
        ],
    };
    let rx = wf - 420.0;
    r.hud_rect_grad_h(rx, 16.0, 402.0, 114.0, [0.04, 0.06, 0.09, 0.24], [0.04, 0.06, 0.09, 0.80]);
    r.hud_rect(wf - 22.0, 16.0, 4.0, 114.0, COL_AMBER);
    for (li, line) in spec_lines.iter().enumerate() {
        r.hud_text_ex(rx + 18.0, 26.0 + li as f32 * 23.0, 13.8, 0.03, 0.48, 0.12, if li == 0 { COL_AMBER } else { COL_BONE }, line);
    }

    draw_key_hints(
        r,
        cx,
        hf - 36.0,
        &[("LMB Drag / WASD", "Orbit"), ("Q/E", "Zoom"), ("Left/Right", "Model"), ("Space", "Trigger"), ("X", "Explode"), ("Esc", "Back")],
    );
}

fn draw_playing(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, ctx: &HudCtx<'_>) {
    // 1. Sleek Top-Left Optical Glass Telemetry Strip (with Sector Name!)
    r.hud_rect_grad_h(20.0, 18.0, 320.0, 72.0, [0.05, 0.06, 0.08, 0.68], [0.05, 0.06, 0.08, 0.14]);
    r.hud_rect(20.0, 18.0, 3.5, 72.0, COL_VERMILION);
    r.hud_rect(20.0, 18.0, 175.0, 1.2, [0.95, 0.93, 0.88, 0.24]);
    let ai_tier = match ctx.mode {
        GameMode::SoloBreach => match ctx.floor_depth {
            1..=4 => ctx.floor_depth,
            5..=7 => 5,
            _ => 6,
        },
        GameMode::DailySeed => 3,
        GameMode::DuelAi => 6,
        GameMode::DuelOnline => 0,
    };
    let floor_lbl = if ai_tier >= 6 {
        format!("FLOOR -{:02}  AI:APEX", ctx.floor_depth)
    } else if ai_tier > 0 {
        let roman = ["I", "II", "III", "IV", "V"][(ai_tier - 1) as usize];
        format!("FLOOR -{:02}  AI:{roman}", ctx.floor_depth)
    } else {
        format!("FLOOR -{:02}", ctx.floor_depth)
    };
    let mode_lbl = match ctx.mode {
        GameMode::SoloBreach => "BREACH",
        GameMode::DailySeed => "DAILY",
        GameMode::DuelAi => "DUEL AI",
        GameMode::DuelOnline => "ONLINE 1V1",
    };
    r.hud_text_ex(34.0, 21.0, 21.0, 0.04, 0.44, 0.22, COL_BONE, &floor_lbl);
    r.hud_text_ex(34.0, 45.0, 13.0, 0.04, 0.48, 0.14, COL_AMBER, ctx.sector_name);
    r.hud_text_ex(
        34.0,
        63.0,
        14.0,
        0.04,
        0.49,
        0.10,
        [0.80, 0.82, 0.82, 0.86],
        &format!("{mode_lbl}  |  {} PTS  X{}", ctx.score, ctx.combo.max(1)),
    );
    if ctx.combo > 1 {
        let rank_col = if ctx.combo >= 6 { COL_CYAN } else { COL_AMBER };
        r.hud_rect(20.0, 90.0, 285.0 * ctx.combo_frac.clamp(0.0, 1.0), 2.5, rank_col);
    }

    // Live In-Game Debug HUD Overlay (toggled in Settings!)
    if ctx.settings.debug_hud && !ctx.debug_live_lines.is_empty() {
        let dy = 104.0;
        let dh = 18.0 + ctx.debug_live_lines.len() as f32 * 18.5;
        r.hud_rect_grad_h(20.0, dy, 355.0, dh, [0.03, 0.06, 0.09, 0.78], [0.03, 0.06, 0.09, 0.25]);
        r.hud_rect(20.0, dy, 3.0, dh, COL_CYAN);
        for (li, line) in ctx.debug_live_lines.iter().enumerate() {
            let lcol = if li == 0 { COL_CYAN } else { [0.88, 0.92, 0.90, 0.92] };
            r.hud_text_ex(30.0, dy + 8.0 + li as f32 * 18.5, 13.2, 0.03, 0.48, 0.10, lcol, line);
        }
    }

    // World-space diegetic enemy/relay health bars & directional objective diamonds
    for bar in ctx.bars {
        let bw = 48.0;
        r.hud_rect(bar.x - bw * 0.5 - 1.0, bar.y - 1.0, bw + 2.0, 5.5, [0.04, 0.05, 0.07, 0.72]);
        r.hud_rect(bar.x - bw * 0.5, bar.y, bw * bar.frac.clamp(0.0, 1.0), 3.5, bar.color);
    }
    for m in ctx.markers {
        let sz = if m.on_screen { 5.5 } else { 7.5 };
        r.hud_rect(m.x - sz, m.y - sz, sz * 2.0, sz * 2.0, [0.04, 0.06, 0.08, 0.72]);
        r.hud_rect(m.x - sz + 2.0, m.y - sz + 2.0, sz * 2.0 - 4.0, sz * 2.0 - 4.0, m.color);
        r.hud_text_centered_ex(m.x, m.y - sz - 15.0, 12.5, 0.06, 0.47, 0.18, m.color, m.label);
    }

    // 2. Top-Center Floating Diegetic Timer + 3 Core Relay Pips
    let timer_box_h = if ctx.cores_shielded && ctx.relays_alive > 0 { 82.0 } else { 64.0 };
    r.hud_rect_grad_v(cx - 125.0, 14.0, 250.0, timer_box_h, [0.05, 0.06, 0.08, 0.66], [0.05, 0.06, 0.08, 0.14]);
    r.hud_chromatic_line_h(cx - 135.0, 14.0, 270.0, 0.25);
    let timer_col = if ctx.timer_s < 12.0 {
        COL_VERMILION
    } else if ctx.elevator_ready {
        COL_CYAN
    } else {
        COL_BONE
    };
    r.hud_text_centered_ex(cx, 19.0, 31.0, 0.05, 0.43, 0.32, timer_col, &format!("{:04.1}", ctx.timer_s.max(0.0)));
    let total_relays = 3;
    let shattered = total_relays - ctx.relays_alive.min(3);
    for i in 0..total_relays {
        let bx = cx - 44.0 + i as f32 * 32.0;
        let col = if i < shattered {
            COL_CYAN
        } else if ctx.cores_shielded {
            [0.32, 0.72, 0.96, 0.85]
        } else {
            COL_VERMILION
        };
        if ctx.cores_shielded && i >= shattered {
            r.hud_rect(bx - 2.0, 55.0, 28.0, 8.5, [0.22, 0.88, 1.0, 0.35]);
        }
        r.hud_rect(bx, 57.0, 24.0, 4.5, col);
    }
    if ctx.cores_shielded && ctx.relays_alive > 0 {
        let h_lbl = if ctx.hostiles_remaining == 1 { "HOSTILE" } else { "HOSTILES" };
        r.hud_text_centered_ex(
            cx,
            69.0,
            12.0,
            0.05,
            0.48,
            0.18,
            COL_CYAN,
            &format!("CORES SHIELDED ({} {h_lbl})", ctx.hostiles_remaining),
        );
    }

    // 5-Second Tactical Breach Spawn Countdown Pill (Breach Run & Daily Seed)
    if ctx.spawn_delay_s > 0.01 {
        let frac = (ctx.spawn_delay_s / 5.0).clamp(0.0, 1.0);
        let warn_col = if ctx.spawn_delay_s < 1.5 { COL_VERMILION } else { COL_AMBER };
        let py = if ctx.cores_shielded && ctx.relays_alive > 0 { 100.0 } else { 82.0 };
        r.hud_rect_grad_v(cx - 140.0, py, 280.0, 32.0, [0.06, 0.06, 0.08, 0.72], [0.04, 0.05, 0.07, 0.35]);
        r.hud_rect(cx - 130.0, py + 26.0, 260.0 * (1.0 - frac), 3.0, warn_col);
        r.hud_text_centered_ex(
            cx,
            py + 4.0,
            15.5,
            0.06,
            0.45,
            0.26,
            warn_col,
            &format!("HOSTILES INBOUND // {:0.1}S", ctx.spawn_delay_s),
        );
    }

    // Ground Slam dive reticle pulse / Parry surge halo
    if ctx.slamming {
        r.hud_text_centered_ex(cx, cy + 32.0, 16.0, 0.08, 0.45, 0.32, COL_AMBER, "GROUND SLAM DIVE");
    } else if ctx.parry_success > 0.05 {
        let a = ctx.parry_success.clamp(0.0, 1.0);
        r.hud_rect(0.0, 0.0, wf, 5.0, [0.22, 0.92, 1.0, a * 0.75]);
        r.hud_rect(0.0, hf - 5.0, wf, 5.0, [0.22, 0.92, 1.0, a * 0.75]);
    }

    // 3. Top-Right Objective & Speed + Live Multiplayer Telemetry Pill
    r.hud_rect_grad_h(wf - 285.0, 18.0, 265.0, 56.0, [0.05, 0.06, 0.08, 0.14], [0.05, 0.06, 0.08, 0.68]);
    let right_line = if ctx.elevator_ready {
        "LIFT UNLOCKED".to_string()
    } else if ctx.cores_shielded {
        format!("CLEAR HOSTILES ({})", ctx.hostiles_remaining)
    } else {
        "BREAK 3 CORES".to_string()
    };
    let rc = if ctx.elevator_ready {
        COL_CYAN
    } else if ctx.cores_shielded {
        COL_AMBER
    } else {
        COL_VERMILION
    };
    r.hud_rect(wf - 23.5, 18.0, 3.5, 56.0, rc);
    r.hud_text_ex(wf - 260.0, 23.0, 18.5, 0.04, 0.45, 0.22, rc, &right_line);
    r.hud_text_ex(
        wf - 260.0,
        47.0,
        14.5,
        0.04,
        0.49,
        0.10,
        [0.80, 0.82, 0.82, 0.86],
        &format!("SPD {:02.0}M/S  |  SLB {}", ctx.speed_mps, ctx.collapses),
    );

    // Online Multiplayer Code + Ping + Transport + Rival Integrity bar
    if ctx.mode == GameMode::DuelOnline {
        if let Some(info) = ctx.mp_info {
            let py = 82.0;
            r.hud_rect_grad_h(wf - 295.0, py, 275.0, 52.0, [0.04, 0.07, 0.10, 0.16], [0.04, 0.07, 0.10, 0.72]);
            let tcol = match info.transport {
                TransportMode::DirectP2p | TransportMode::LanDirect => COL_CYAN,
                TransportMode::InternetRelay => COL_AMBER,
                TransportMode::Connecting => [0.76, 0.78, 0.80, 0.8],
            };
            r.hud_rect(wf - 23.5, py, 3.5, 52.0, tcol);
            let ping_txt = if info.rtt_ms > 0.5 {
                format!("{} | {:.0}MS", info.transport.label(), info.rtt_ms)
            } else {
                info.transport.label().to_string()
            };
            r.hud_text_ex(wf - 275.0, py + 5.0, 15.0, 0.04, 0.46, 0.20, tcol, &format!("CODE {}", info.code.format()));
            r.hud_text_ex(wf - 275.0, py + 26.0, 14.0, 0.04, 0.49, 0.10, [0.86, 0.88, 0.88, 0.86], &ping_txt);
        }
        if let Some(rhp) = ctx.rival_hp {
            let py = 142.0;
            let frac = (rhp / 100.0).clamp(0.0, 1.0);
            r.hud_rect_grad_h(wf - 255.0, py, 235.0, 32.0, [0.06, 0.05, 0.06, 0.18], [0.06, 0.05, 0.06, 0.72]);
            r.hud_text_ex(wf - 240.0, py + 3.0, 13.5, 0.05, 0.47, 0.15, COL_AMBER, &format!("RIVAL {:03.0}", rhp.max(0.0)));
            r.hud_rect(wf - 240.0, py + 22.0, 206.0 * frac, 4.0, COL_VERMILION);
        }
    }

    // 4. Precision Optical Crosshair + Hitmarker + Parry Cyan Halo
    let spread = 7.0 + ctx.revolver.recoil_kick * 15.0;
    let ch_col = if ctx.kick_active > 0.02 {
        COL_CYAN
    } else if ctx.bullet_time > 0.2 {
        [0.42, 0.92, 1.0, 0.96]
    } else {
        [0.97, 0.96, 0.92, 0.92]
    };
    r.hud_rect(cx - 1.5, cy - 1.5, 3.0, 3.0, ch_col);
    r.hud_rect(cx - spread - 9.0, cy - 1.0, 9.0, 2.0, ch_col);
    r.hud_rect(cx + spread, cy - 1.0, 9.0, 2.0, ch_col);
    r.hud_rect(cx - 1.0, cy - spread - 9.0, 2.0, 9.0, ch_col);
    r.hud_rect(cx - 1.0, cy + spread, 2.0, 9.0, ch_col);

    if ctx.hit_marker > 0.05 {
        let a = ctx.hit_marker.min(1.0);
        let d = 11.0;
        let hc = [0.98, 0.30, 0.18, a];
        r.hud_rect(cx - d - 6.0, cy - d, 7.0, 2.0, hc);
        r.hud_rect(cx + d - 1.0, cy - d, 7.0, 2.0, hc);
        r.hud_rect(cx - d - 6.0, cy + d, 7.0, 2.0, hc);
        r.hud_rect(cx + d - 1.0, cy + d, 7.0, 2.0, hc);
    }

    // Parry Whiff Recovery indicator beneath crosshair (when player misses an empty parry!)
    if ctx.parry_whiff_cd > 0.05 {
        let frac = (ctx.parry_whiff_cd / 1.15).clamp(0.0, 1.0);
        let bw = 64.0;
        r.hud_rect(cx - bw * 0.5, cy + 22.0, bw, 3.5, [0.15, 0.16, 0.20, 0.65]);
        r.hud_rect(cx - bw * 0.5, cy + 22.0, bw * frac, 3.5, COL_VERMILION);
        r.hud_text_centered_ex(cx, cy + 28.0, 11.0, 0.06, 0.48, 0.14, [0.96, 0.42, 0.28, 0.85], "PARRY DELAY");
    }

    // 5. Center Banner & Elevator Plunge Prompt
    if let Some(b) = ctx.banner {
        let alpha = (b.timer * 2.0).clamp(0.0, 1.0);
        r.hud_text_centered_ex(
            cx,
            cy + 58.0,
            24.0,
            0.06,
            0.44,
            0.36,
            [b.color[0], b.color[1], b.color[2], alpha],
            &b.text,
        );
    }
    if ctx.elevator_ready && ctx.near_elevator {
        r.hud_bracket_bar(cx - 155.0, cy + 94.0, 310.0, 38.0, COL_CYAN, 0.6);
        r.hud_text_centered_ex(cx, cy + 102.0, 21.0, 0.05, 0.45, 0.34, COL_CYAN, "[F] PLUNGE DEEPER");
    }

    // 6. Bottom-Left Integrity Bar + Blueprint Badges
    if !ctx.upgrades_picked.is_empty() {
        let mut bx = 22.0;
        let by = hf - 94.0;
        for u in ctx.upgrades_picked.iter().take(5) {
            let short = match u {
                UpgradeId::HeavyRecoil => "REC+",
                UpgradeId::ThermiteCylinder => "THRM",
                UpgradeId::HydraulicOverdrive => "KICK",
                UpgradeId::SeismicSlabs => "SEIS",
                UpgradeId::CyanReflex => "SLOW",
                UpgradeId::DoubleTapRelay => "FAST",
            };
            r.hud_rect(bx, by, 48.0, 20.0, [0.06, 0.14, 0.20, 0.76]);
            r.hud_rect(bx, by, 48.0, 2.0, COL_CYAN);
            r.hud_text_centered_ex(bx + 24.0, by + 4.0, 12.0, 0.05, 0.46, 0.18, COL_CYAN, short);
            bx += 53.0;
        }
    }
    r.hud_rect_grad_h(22.0, hf - 66.0, 254.0, 44.0, [0.05, 0.06, 0.08, 0.72], [0.05, 0.06, 0.08, 0.18]);
    let hp_frac = (ctx.hp / ctx.max_hp.max(1.0)).clamp(0.0, 1.0);
    let hp_col = if hp_frac < 0.35 { COL_VERMILION } else { COL_BONE };
    r.hud_rect(22.0, hf - 66.0, 3.5, 44.0, hp_col);
    r.hud_text_ex(34.0, hf - 61.0, 18.0, 0.05, 0.45, 0.20, hp_col, &format!("INTEGRITY {:03.0}", ctx.hp.max(0.0)));
    r.hud_rect(34.0, hf - 34.0, 224.0, 5.0, [0.18, 0.20, 0.24, 0.65]);
    r.hud_rect(34.0, hf - 34.0, 224.0 * hp_frac, 5.0, hp_col);

    // 7. Bottom-Center Custom 4-Slot Weapon Loadout Bar (reflects Settings order!)
    let slot_w = 82.0;
    let slot_gap = 8.0;
    let bar_tot = slot_w * 4.0 + slot_gap * 3.0;
    let bar_x0 = cx - bar_tot * 0.5;
    let bar_y = hf - 42.0;
    for si in 0..4 {
        let w = ctx.settings.weapon_slots[si];
        let active = w == ctx.active_weapon;
        let sx = bar_x0 + si as f32 * (slot_w + slot_gap);
        let bg = if active { [0.08, 0.18, 0.24, 0.84] } else { [0.04, 0.06, 0.08, 0.62] };
        let top = if active { COL_CYAN } else { [0.46, 0.50, 0.54, 0.52] };
        r.hud_rect(sx, bar_y, slot_w, 26.0, bg);
        r.hud_rect(sx, bar_y, slot_w, if active { 3.0 } else { 1.5 }, top);
        r.hud_text_centered_ex(
            sx + slot_w * 0.5,
            bar_y + 6.0,
            13.5,
            0.04,
            if active { 0.44 } else { 0.50 },
            if active { 0.28 } else { 0.06 },
            if active { COL_BONE } else { COL_MUTED },
            &format!("[{}] {}", si + 1, w.short_label()),
        );
    }

    // 8. Bottom-Right Diegetic Active Weapon Status Panel
    r.hud_rect_grad_h(wf - 294.0, hf - 94.0, 272.0, 72.0, [0.05, 0.06, 0.08, 0.18], [0.05, 0.06, 0.08, 0.78]);
    match ctx.active_weapon {
        WeaponKind::Revolver => {
            let heat_col = if ctx.revolver.heat >= 0.55 { COL_VERMILION } else { COL_AMBER };
            r.hud_rect(wf - 25.5, hf - 94.0, 3.5, 72.0, heat_col);
            for i in 0..6u8 {
                let px = wf - 270.0 + i as f32 * 38.0;
                let loaded = i < ctx.revolver.chambers;
                let c = if !loaded {
                    [0.24, 0.26, 0.30, 0.52]
                } else if ctx.revolver.heat >= 0.55 {
                    [0.98, 0.32, 0.14, 1.0]
                } else {
                    COL_AMBER
                };
                r.hud_rect(px, hf - 82.0, 28.0, 11.0, c);
            }
            r.hud_rect(wf - 270.0, hf - 62.0, 220.0, 5.0, [0.18, 0.20, 0.24, 0.65]);
            r.hud_rect(wf - 270.0, hf - 62.0, 220.0 * ctx.revolver.heat.clamp(0.0, 1.0), 5.0, heat_col);
            let ammo_hint = if ctx.revolver.heat >= 0.55 {
                "[R] THROW MOLTEN!"
            } else if ctx.revolver.reload_timer > 0.0 {
                "RELOADING..."
            } else {
                "REVOLVER  //  [R] RELOAD"
            };
            r.hud_text_ex(wf - 270.0, hf - 48.0, 14.0, 0.04, 0.47, 0.20, heat_col, ammo_hint);
        }
        WeaponKind::RicochetDeagle => {
            let accent = COL_AMBER;
            r.hud_rect(wf - 25.5, hf - 94.0, 3.5, 72.0, accent);
            for i in 0..ctx.deagle.max_mag {
                let px = wf - 270.0 + i as f32 * 32.0;
                let loaded = i < ctx.deagle.mag;
                let c = if loaded { [0.98, 0.80, 0.28, 1.0] } else { [0.24, 0.26, 0.30, 0.52] };
                r.hud_rect(px, hf - 82.0, 23.0, 11.0, c);
            }
            let sub = if ctx.deagle.reloading {
                "SWAPPING MAG...".to_string()
            } else if let Some((x_deg, turn_deg)) = ctx.deagle.last_bounce_angles {
                format!("RICOCHET X={x_deg:.0} -> {turn_deg:.0} DEG")
            } else {
                "RICOCHET DEAGLE  //  180-2X".to_string()
            };
            r.hud_text_ex(wf - 270.0, hf - 62.0, 13.5, 0.03, 0.47, 0.20, COL_CYAN, &sub);
            r.hud_text_ex(wf - 270.0, hf - 44.0, 13.5, 0.04, 0.48, 0.14, accent, &format!("MAG {}/{}  //  [R] RELOAD", ctx.deagle.mag, ctx.deagle.max_mag));
        }
        WeaponKind::Scythe => {
            let accent = if ctx.scythe.held { COL_VERMILION } else { COL_CYAN };
            r.hud_rect(wf - 25.5, hf - 94.0, 3.5, 72.0, accent);
            let st_txt = match ctx.scythe_phase {
                None => "REAPER SCYTHE  //  IN HAND",
                Some(ScythePhase::Flying) => "SCYTHE IN FLIGHT",
                Some(ScythePhase::BouncedSeekingFloor) => "RICOCHET -> EMBEDDING!",
                Some(ScythePhase::StuckInFloor) => "EMBEDDED IN SURFACE",
                Some(ScythePhase::Returning) => "RECALLING SCYTHE...",
            };
            let hint_txt = if ctx.scythe.held {
                "[LMB] DASH SLASH  //  [R] THROW"
            } else if ctx.scythe_phase == Some(ScythePhase::StuckInFloor) {
                "WALK OVER OR [R] RECALL"
            } else {
                "WAIT FOR EMBED TO RECALL"
            };
            r.hud_text_ex(wf - 270.0, hf - 82.0, 15.0, 0.04, 0.45, 0.22, accent, st_txt);
            r.hud_text_ex(wf - 270.0, hf - 54.0, 13.5, 0.04, 0.48, 0.16, COL_BONE, hint_txt);
        }
        WeaponKind::Boomerang => {
            let accent = COL_CYAN;
            r.hud_rect(wf - 25.5, hf - 94.0, 3.5, 72.0, accent);
            let status = if ctx.active_boomerangs > 0 {
                format!("BOOMERANG ({} IN FLIGHT)", ctx.active_boomerangs)
            } else {
                "EDGED BOOMERANG  //  READY".to_string()
            };
            let triple_frac = (1.0 - (ctx.boomerang.triple_cd / 1.45)).clamp(0.0, 1.0);
            r.hud_text_ex(wf - 270.0, hf - 84.0, 14.5, 0.04, 0.45, 0.22, COL_BONE, &status);
            r.hud_rect(wf - 270.0, hf - 62.0, 220.0, 5.0, [0.18, 0.20, 0.24, 0.65]);
            r.hud_rect(wf - 270.0, hf - 62.0, 220.0 * triple_frac, 5.0, if triple_frac >= 0.99 { COL_CYAN } else { COL_AMBER });
            let hint = if triple_frac >= 0.99 {
                "[LMB] CURVE  //  [R] TRIPLE FAN!"
            } else {
                "[LMB] CURVE  //  [R] CHARGING..."
            };
            r.hud_text_ex(wf - 270.0, hf - 46.0, 13.5, 0.04, 0.47, 0.16, if triple_frac >= 0.99 { COL_CYAN } else { COL_AMBER }, hint);
        }
    }
}

pub fn pause_item_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let bw = 380.0;
    let bh = 40.0;
    let sy = hf * 0.42;
    (wf * 0.5 - bw * 0.5, sy + idx as f32 * 46.0, bw, bh)
}

fn draw_paused(r: &mut Renderer, wf: f32, hf: f32, cx: f32, _cy: f32, ctx: &HudCtx<'_>) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.03, 0.04, 0.06, 0.68]);
    draw_optical_reticle_grid(r, wf, hf, cx);
    let pulse = 0.5 + 0.5 * (ctx.elapsed_s * 2.2).sin();

    r.hud_text_centered_ex(cx, hf * 0.24, 54.0, 0.08, 0.42, 0.40, COL_BONE, "PAUSED");

    let (bx, _, bw, bh) = pause_item_rect(wf, hf, ctx.menu_cursor.min(PAUSE_ITEMS.len() - 1));
    r.hud_bracket_bar(bx, ctx.menu_cursor_y_smooth, bw, bh, COL_CYAN, pulse);

    for (i, &label) in PAUSE_ITEMS.iter().enumerate() {
        let (_, iy, _, ih) = pause_item_rect(wf, hf, i);
        let active = i == ctx.menu_cursor;
        let px_h = if active { 26.0 } else { 22.0 };
        let ty = iy + (ih - px_h) * 0.5;
        r.hud_text_centered_ex(
            cx,
            ty,
            px_h,
            0.035,
            if active { 0.44 } else { 0.51 },
            if active { 0.34 } else { 0.08 },
            if active { COL_BONE } else { COL_MUTED },
            label,
        );
    }

    draw_key_hints(r, cx, hf * 0.74, &[("Enter", "Select"), ("Esc", "Resume")]);
}

pub fn upgrade_card_rect(wf: f32, hf: f32, idx: usize) -> (f32, f32, f32, f32) {
    let cw = 264.0;
    let ch = 204.0;
    let gap = 28.0;
    let start_x = wf * 0.5 - (cw * 1.5 + gap);
    (start_x + idx as f32 * (cw + gap), hf * 0.5 - 76.0, cw, ch)
}

fn draw_upgrades(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, ctx: &HudCtx<'_>) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.03, 0.05, 0.08, 0.74]);
    draw_optical_reticle_grid(r, wf, hf, cx);
    r.hud_text_centered_ex(cx, cy - 168.0, 44.0, 0.06, 0.42, 0.40, COL_CYAN, "BLUEPRINT UPGRADE");
    r.hud_text_centered_ex(
        cx,
        cy - 116.0,
        17.0,
        0.08,
        0.49,
        0.16,
        [0.88, 0.86, 0.80, 0.86],
        "SELECT MODULE TO INSTALL",
    );

    for (i, card) in ctx.cards.iter().enumerate() {
        let (x, y, cw, ch) = upgrade_card_rect(wf, hf, i);
        let active = i == ctx.menu_cursor;
        let top_col = if active { COL_CYAN } else { COL_AMBER };
        r.hud_rect_grad_v(
            x,
            y,
            cw,
            ch,
            if active { [0.10, 0.18, 0.24, 0.88] } else { [0.07, 0.10, 0.14, 0.82] },
            [0.04, 0.06, 0.09, 0.90],
        );
        r.hud_rect(x, y, cw, if active { 4.5 } else { 2.5 }, top_col);
        r.hud_rect(x, y, 3.0, ch, [top_col[0], top_col[1], top_col[2], 0.8]);
        r.hud_rect(x + cw - 3.0, y, 3.0, ch, [top_col[0], top_col[1], top_col[2], if active { 0.8 } else { 0.25 }]);

        r.hud_text_ex(x + 22.0, y + 22.0, 32.0, 0.04, 0.43, 0.34, top_col, &format!("[{}]", i + 1));
        r.hud_text_ex(x + 22.0, y + 82.0, 23.0, 0.03, 0.44, 0.24, COL_BONE, card.title());
        r.hud_text_ex(x + 22.0, y + 124.0, 17.0, 0.03, 0.48, 0.14, COL_AMBER, card.desc());
    }

    draw_key_hints(r, cx, cy + 165.0, &[("1 / 2 / 3", "Install"), ("Left/Right + Enter", "Select")]);
}

fn draw_end(r: &mut Renderer, wf: f32, hf: f32, cx: f32, cy: f32, won: bool, ctx: &HudCtx<'_>) {
    r.hud_rect(0.0, 0.0, wf, hf, [0.03, 0.04, 0.06, 0.78]);
    draw_optical_reticle_grid(r, wf, hf, cx);
    let title = if won { "BREACH CLEARED" } else { "SIGNAL LOST" };
    let col = if won { COL_CYAN } else { COL_VERMILION };
    r.hud_text_centered_ex(cx, cy - 134.0, 54.0, 0.06, 0.42, 0.46, col, title);
    r.hud_text_centered_ex(
        cx,
        cy - 70.0,
        18.0,
        0.08,
        0.47,
        0.22,
        COL_AMBER,
        &format!("FLOOR -{:02}  //  {}", ctx.floor_depth, ctx.sector_name),
    );
    r.hud_text_centered_ex(
        cx,
        cy - 34.0,
        23.0,
        0.04,
        0.46,
        0.20,
        COL_BONE,
        &format!("SCORE {}   |   KILLS {}   |   COLLAPSES {}", ctx.score, ctx.kills, ctx.collapses),
    );
    if ctx.best_daily_ms > 0 && ctx.mode == GameMode::DailySeed {
        r.hud_text_centered_ex(
            cx,
            cy + 8.0,
            19.0,
            0.05,
            0.47,
            0.22,
            COL_AMBER,
            &format!("BEST DAILY {:0.2}S", ctx.best_daily_ms as f32 * 0.001),
        );
    }
    if !won && ctx.mode == GameMode::SoloBreach {
        draw_key_hints(
            r,
            cx,
            cy + 82.0,
            &[("Enter", "Retry Current Floor"), ("Esc", "Main Menu")],
        );
    } else {
        draw_key_hints(r, cx, cy + 82.0, &[("Enter", "Play Again"), ("Esc", "Main Menu")]);
    }
}
