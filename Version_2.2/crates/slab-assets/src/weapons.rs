use std::f32::consts::{PI, TAU};
use slab_math::{Quat, Vec3};

use crate::enemy_models::{MatSpec, RichMeshData};

/// Multi-material procedural 3D meshes for SLABBREAKER v2.2 weapons & pickups:
/// - **Ricochet Deagle** (3-part articulated: Frame + Reciprocating Slide + 7-Round Mag)
/// - **Crimson-Edge Brutalist Reaper Scythe** (forged dark carbon-titanium polearm with spear-point pommel,
///   crimson tactical grip wraps, armored reaper yoke with rear war-pick beak & glowing crimson plasma crescent blade)
/// - **Edged Boomerang** (crimson-red wrapped central grip + twin asymmetrical faceted chrome crescent blades)
/// - **Repair Gear Cog** (10-tooth industrial brass-steel mechanical gear with glowing emerald bio-repair core)
#[derive(Clone, Debug)]
pub struct WeaponPackMeshes {
    pub deagle_frame: RichMeshData,
    pub deagle_slide: RichMeshData,
    pub deagle_mag: RichMeshData,
    pub scythe: RichMeshData,
    pub boomerang: RichMeshData,
    pub gear_pickup: RichMeshData,
}

pub fn gen_weapon_pack_meshes() -> WeaponPackMeshes {
    let (deagle_frame, deagle_slide, deagle_mag) = gen_deagle_meshes();
    let scythe = gen_scythe_mesh();
    let boomerang = gen_boomerang_mesh();
    let gear_pickup = gen_gear_pickup_mesh();
    WeaponPackMeshes {
        deagle_frame,
        deagle_slide,
        deagle_mag,
        scythe,
        boomerang,
        gear_pickup,
    }
}

/// Generates the heavy angular brutalist **Ricochet Deagle** (3-part: frame, blowback slide, mag).
/// Coordinate convention matches `revolver_receiver`: points along `-Z`, `+Y` up, `+X` right.
fn gen_deagle_meshes() -> (RichMeshData, RichMeshData, RichMeshData) {
    let dark_steel = MatSpec::new(Vec3::new(0.052, 0.058, 0.068), 0.86);
    let gunmetal = MatSpec::new(Vec3::new(0.032, 0.038, 0.046), 0.82);
    let chrome = MatSpec::new(Vec3::new(0.42, 0.45, 0.49), 0.92);
    let titanium = MatSpec::new(Vec3::new(0.24, 0.27, 0.31), 0.88);
    let grip_rubber = MatSpec::new(Vec3::new(0.025, 0.028, 0.032), 0.16);
    let crimson = MatSpec::new(Vec3::new(0.46, 0.045, 0.032), 0.32);
    let gold_brass = MatSpec::new(Vec3::new(0.68, 0.46, 0.12), 0.90);
    let seam_dark = MatSpec::new(Vec3::new(0.015, 0.018, 0.022), 0.35);

    let amber_glow = MatSpec::glow(Vec3::new(1.0, 0.72, 0.18), Vec3::new(2.8, 1.65, 0.25), 0.20);
    let cyan_glow = MatSpec::glow(Vec3::new(0.22, 0.92, 1.0), Vec3::new(0.45, 2.8, 3.4), 0.20);

    // 1. FRAME + FIXED HEAVY TRIANGULAR DESERT EAGLE BARREL HOOD
    let mut frame = RichMeshData::new();

    // Lower dust-cover rail chassis running from grip front to muzzle (-0.36)
    frame.push_beveled_plate(
        Vec3::new(0.0, -0.012, -0.145),
        Vec3::new(0.024, 0.018, 0.178),
        Quat::IDENTITY,
        0.005,
        dark_steel,
    );
    // Iconic Desert Eagle heavy fixed triangular barrel hood (tapered polygonal block!)
    frame.push_beveled_plate(
        Vec3::new(0.0, 0.036, -0.225),
        Vec3::new(0.024, 0.026, 0.125),
        Quat::IDENTITY,
        0.008,
        titanium,
    );
    // Angled faceted upper cheeks giving the unmistakable trapezoidal Deagle barrel silhouette!
    for sx in [-1.0f32, 1.0] {
        frame.push_box_rot(
            Vec3::new(sx * 0.020, 0.048, -0.228),
            Vec3::new(0.010, 0.015, 0.122),
            Quat::from_euler_yxz(0.0, 0.0, sx * 0.52),
            0.70, 0.98, chrome,
        );
        // Side ricochet muzzle compensator gas vents (glowing warm gold slots near front!)
        for vi in 0..3 {
            let vz = -0.295 - vi as f32 * 0.019;
            frame.push_box_rot(
                Vec3::new(sx * 0.026, 0.036, vz),
                Vec3::new(0.004, 0.011, 0.006),
                Quat::from_euler_yxz(0.0, 0.24, 0.0),
                0.95, 1.0, amber_glow,
            );
        }
        // Subtle crimson tactical rail accent along lower frame flank
        frame.push_box_rot(
            Vec3::new(sx * 0.025, -0.008, -0.150),
            Vec3::new(0.003, 0.006, 0.088),
            Quat::IDENTITY,
            0.80, 1.0, crimson,
        );
    }
    // Top Picatinny weaver sight rail with machined cross-slots
    frame.push_box_rot(
        Vec3::new(0.0, 0.066, -0.220),
        Vec3::new(0.015, 0.006, 0.118),
        Quat::IDENTITY,
        0.72, 0.98, dark_steel,
    );
    for si in 0..6 {
        let sz = -0.125 - si as f32 * 0.036;
        frame.push_box_rot(
            Vec3::new(0.0, 0.072, sz),
            Vec3::new(0.014, 0.004, 0.009),
            Quat::IDENTITY,
            0.80, 1.0, titanium,
        );
    }
    // Heavy recessed muzzle crown & large .50 AE dark bore
    frame.push_frustum(
        Vec3::new(0.0, 0.034, -0.348),
        Vec3::new(0.0, 0.034, -0.362),
        Vec3::new(0.021, 0.021, 0.0),
        Vec3::new(0.019, 0.019, 0.0),
        8, false, true, gold_brass,
    );
    frame.push_frustum(
        Vec3::new(0.0, 0.034, -0.358),
        Vec3::new(0.0, 0.034, -0.366),
        Vec3::new(0.014, 0.014, 0.0),
        Vec3::new(0.014, 0.014, 0.0),
        8, false, true, seam_dark,
    );
    // Front blade sight with luminous amber-gold tritium dot
    frame.push_box_rot(
        Vec3::new(0.0, 0.080, -0.332),
        Vec3::new(0.005, 0.011, 0.014),
        Quat::from_euler_yxz(0.0, -0.22, 0.0),
        0.74, 1.0, dark_steel,
    );
    frame.push_box_rot(
        Vec3::new(0.0, 0.084, -0.320),
        Vec3::new(0.004, 0.006, 0.004),
        Quat::IDENTITY,
        1.0, 1.0, amber_glow,
    );

    // Beavertail rear tang + exposed mechanical hammer
    frame.push_box_rot(
        Vec3::new(0.0, 0.006, 0.068),
        Vec3::new(0.020, 0.016, 0.044),
        Quat::IDENTITY,
        0.66, 0.94, dark_steel,
    );
    frame.push_box_rot(
        Vec3::new(0.0, 0.046, 0.088),
        Vec3::new(0.008, 0.018, 0.014),
        Quat::from_euler_yxz(0.0, -0.38, 0.0),
        0.80, 1.0, gold_brass,
    );

    // Squared heavy brutalist Desert Eagle trigger guard & curved gold trigger
    frame.push_box_rot(Vec3::new(0.0, -0.068, -0.056), Vec3::new(0.011, 0.006, 0.052), Quat::IDENTITY, 0.65, 0.90, dark_steel);
    frame.push_box_rot(Vec3::new(0.0, -0.044, -0.104), Vec3::new(0.011, 0.026, 0.007), Quat::from_euler_yxz(0.0, 0.14, 0.0), 0.65, 0.90, dark_steel);
    frame.push_box_rot(Vec3::new(0.0, -0.048, -0.004), Vec3::new(0.011, 0.022, 0.007), Quat::IDENTITY, 0.65, 0.90, dark_steel);
    frame.push_box_rot(
        Vec3::new(0.0, -0.042, -0.036),
        Vec3::new(0.005, 0.017, 0.006),
        Quat::from_euler_yxz(0.0, 0.22, 0.0),
        0.84, 1.0, gold_brass,
    );

    // Broad ergonomic Desert Eagle grip + textured rubber wraparound panels
    let grip_rot = Quat::from_euler_yxz(0.0, 0.24, 0.0);
    frame.push_beveled_plate(
        Vec3::new(0.0, -0.095, 0.046),
        Vec3::new(0.024, 0.084, 0.042),
        grip_rot,
        0.006,
        dark_steel,
    );
    frame.push_box_rot(
        Vec3::new(0.0, -0.098, 0.048),
        Vec3::new(0.028, 0.068, 0.034),
        grip_rot,
        0.46, 0.78, grip_rubber,
    );
    for sx in [-1.0f32, 1.0] {
        frame.push_box_rot(
            Vec3::new(sx * 0.029, -0.088, 0.046),
            Vec3::new(0.003, 0.024, 0.016),
            grip_rot,
            0.80, 1.0, gold_brass,
        );
    }

    // 2. RECIPROCATING CHROME-TITANIUM SLIDE (travels +Z on shot / locked back on reload!)
    let mut slide = RichMeshData::new();
    // Main rear slide body wrapping smoothly behind the fixed barrel hood (z = -0.10..+0.088)
    slide.push_beveled_plate(
        Vec3::new(0.0, 0.038, -0.006),
        Vec3::new(0.028, 0.030, 0.092),
        Quat::IDENTITY,
        0.008,
        chrome,
    );
    // Forward twin slide side-rails hugging the fixed barrel hood
    for sx in [-1.0f32, 1.0] {
        slide.push_box_rot(
            Vec3::new(sx * 0.026, 0.022, -0.142),
            Vec3::new(0.006, 0.016, 0.056),
            Quat::IDENTITY,
            0.72, 0.98, chrome,
        );
        // Characteristic angled Desert Eagle rear slide grip serrations (6 crisp ridges!)
        for ri in 0..6 {
            let rz = 0.020 + ri as f32 * 0.011;
            slide.push_box_rot(
                Vec3::new(sx * 0.029, 0.036, rz),
                Vec3::new(0.003, 0.020, 0.0035),
                Quat::from_euler_yxz(0.0, -0.22, 0.0),
                0.42, 0.72, gunmetal,
            );
        }
        // Ambidextrous thumb safety lever on rear slide
        slide.push_box_rot(
            Vec3::new(sx * 0.031, 0.054, 0.068),
            Vec3::new(0.006, 0.007, 0.014),
            Quat::IDENTITY,
            0.76, 1.0, crimson,
        );
        // Rear combat iron sights with crisp cyan tritium dots
        slide.push_box_rot(
            Vec3::new(sx * 0.018, 0.076, 0.070),
            Vec3::new(0.006, 0.011, 0.014),
            Quat::IDENTITY,
            0.74, 1.0, dark_steel,
        );
        slide.push_box_rot(
            Vec3::new(sx * 0.018, 0.078, 0.084),
            Vec3::new(0.0035, 0.0035, 0.003),
            Quat::IDENTITY,
            1.0, 1.0, cyan_glow,
        );
    }
    // Recessed brass breech chamber block visible in ejection cutout
    slide.push_box_rot(
        Vec3::new(0.004, 0.044, -0.058),
        Vec3::new(0.019, 0.018, 0.032),
        Quat::IDENTITY,
        0.78, 1.0, gold_brass,
    );
    // Sleek crimson ricochet-caliber stripe across slide top
    slide.push_box_rot(
        Vec3::new(0.0, 0.068, 0.020),
        Vec3::new(0.012, 0.003, 0.042),
        Quat::IDENTITY,
        0.82, 1.0, crimson,
    );

    // 3. DETACHABLE 7-ROUND EXTENDED MAGAZINE
    let mut mag = RichMeshData::new();
    mag.push_box_rot(
        Vec3::new(0.0, -0.115, 0.051),
        Vec3::new(0.017, 0.072, 0.028),
        grip_rot,
        0.64, 0.94, titanium,
    );
    // Heavy chamfered baseplate protruding cleanly below grip heel
    mag.push_beveled_plate(
        Vec3::new(0.0, -0.186, 0.068),
        Vec3::new(0.025, 0.013, 0.044),
        grip_rot,
        0.004,
        dark_steel,
    );
    mag.push_box_rot(
        Vec3::new(0.0, -0.194, 0.070),
        Vec3::new(0.018, 0.004, 0.036),
        grip_rot,
        0.82, 1.0, gold_brass,
    );
    // Top .50 AE brass-amber ricochet cartridge peeking from feed lips (visible when reloading!)
    mag.push_frustum(
        Vec3::new(0.0, -0.044, 0.058),
        Vec3::new(0.0, -0.044, 0.016),
        Vec3::new(0.009, 0.009, 0.0),
        Vec3::new(0.006, 0.006, 0.0),
        6, true, true, gold_brass,
    );

    (frame, slide, mag)
}

/// Generates the redesigned **Crimson-Edge Brutalist Reaper Scythe** (v2.2):
/// Clean, bold, menacing dark-steel & crimson-plasma combat silhouette inspired by high-speed
/// hack-and-slash polearm choreography:
/// - Forged hexagonal carbon-gunmetal polearm shaft with crimson tactical grip wraps & machined titanium collars
/// - Razor-tapered spear-tip counterweight pommel at the base
/// - Heavy chamfered obsidian yoke collar with glowing crimson reactor core vents & swept rear war-pick beak
/// - Broad, sweeping, double-bevel dark-titanium crescent reaper blade with blazing crimson energy cutting edge!
///
/// Origin `(0, 0, 0)` sits at the primary right-hand grip; blade sweeps forward along `-Z` from top (`+Y`).
fn gen_scythe_mesh() -> RichMeshData {
    let mut m = RichMeshData::new();

    let carbon_dark = MatSpec::new(Vec3::new(0.036, 0.040, 0.048), 0.72);
    let obsidian_armor = MatSpec::new(Vec3::new(0.062, 0.068, 0.080), 0.86);
    let gunmetal = MatSpec::new(Vec3::new(0.14, 0.16, 0.19), 0.88);
    let brushed_titanium = MatSpec::new(Vec3::new(0.36, 0.40, 0.46), 0.94);
    let bright_chrome = MatSpec::new(Vec3::new(0.68, 0.72, 0.78), 0.96);
    let grip_crimson = MatSpec::new(Vec3::new(0.48, 0.042, 0.038), 0.24);
    let grip_crimson_dark = MatSpec::new(Vec3::new(0.24, 0.020, 0.020), 0.22);
    let crimson_core = MatSpec::glow(Vec3::new(1.0, 0.14, 0.12), Vec3::new(3.2, 0.26, 0.18), 0.28);
    let crimson_edge = MatSpec::glow(Vec3::new(0.98, 0.22, 0.16), Vec3::new(2.2, 0.24, 0.14), 0.84);

    // -------------------------------------------------------------------------
    // 1. SLEEK FORGED POLEARM SHAFT (y = -0.78 .. +0.84)
    // Gentle athletic forward sweep — thick enough to read cleanly & aggressively in first-person!
    // -------------------------------------------------------------------------
    let shaft_pts: [Vec3; 13] = [
        Vec3::new(0.0, -0.78,  0.038),
        Vec3::new(0.0, -0.64,  0.026),
        Vec3::new(0.0, -0.50,  0.016),
        Vec3::new(0.0, -0.36,  0.008),
        Vec3::new(0.0, -0.22,  0.003),
        Vec3::new(0.0, -0.08,  0.000),
        Vec3::new(0.0,  0.06, -0.002),
        Vec3::new(0.0,  0.20, -0.006),
        Vec3::new(0.0,  0.34, -0.012),
        Vec3::new(0.0,  0.48, -0.020),
        Vec3::new(0.0,  0.62, -0.030),
        Vec3::new(0.0,  0.74, -0.038),
        Vec3::new(0.0,  0.84, -0.044),
    ];
    for i in 0..shaft_pts.len() - 1 {
        let p0 = shaft_pts[i];
        let p1 = shaft_pts[i + 1];
        let f = i as f32 / (shaft_pts.len() - 1) as f32;
        let rx0 = 0.024 + f * 0.007;
        let rz0 = 0.030 + f * 0.010;
        let rx1 = 0.024 + (f + 0.08) * 0.007;
        let rz1 = 0.030 + (f + 0.08) * 0.010;
        let is_grip = (2..=3).contains(&i) || (5..=6).contains(&i);
        let mat = if is_grip {
            if i % 2 == 0 { grip_crimson } else { grip_crimson_dark }
        } else if i >= 10 {
            obsidian_armor
        } else {
            carbon_dark
        };
        m.push_frustum(p0, p1, Vec3::new(rx0, rz0, 0.0), Vec3::new(rx1, rz1, 0.0), 8, false, false, mat);

        // Tactical diagonal crimson leather wrap ribs along grip zones
        if is_grip {
            let dir = (p1 - p0).normalized();
            for sub in 0..3 {
                let t = (sub as f32 + 0.5) / 3.0;
                let c = p0.lerp(p1, t);
                m.push_frustum(
                    c - dir * 0.012,
                    c + dir * 0.012,
                    Vec3::new(rx0 + 0.004, rz0 + 0.004, 0.0),
                    Vec3::new(rx0 + 0.003, rz0 + 0.003, 0.0),
                    8,
                    false,
                    false,
                    grip_crimson,
                );
            }
        }
    }
    // Machined brushed-titanium reinforcement collars flanking both grip zones & upper neck!
    for &idx in &[2usize, 4, 5, 7, 10] {
        let p = shaft_pts[idx];
        let dir = (shaft_pts[(idx + 1).min(shaft_pts.len() - 1)] - shaft_pts[idx.saturating_sub(1)]).normalized();
        m.push_frustum(
            p - dir * 0.018,
            p + dir * 0.018,
            Vec3::new(0.034, 0.042, 0.0),
            Vec3::new(0.034, 0.042, 0.0),
            8,
            true,
            true,
            brushed_titanium,
        );
    }
    // Glowing crimson power conduit rails running up both flanks of the upper shaft into the reaper head!
    for sx in [-1.0f32, 1.0] {
        m.push_box_rot(
            Vec3::new(sx * 0.028, 0.44, -0.022),
            Vec3::new(0.005, 0.28, 0.010),
            Quat::from_euler_yxz(0.0, 0.055, 0.0),
            0.70, 1.0, gunmetal,
        );
        m.push_box_rot(
            Vec3::new(sx * 0.032, 0.52, -0.026),
            Vec3::new(0.003, 0.19, 0.005),
            Quat::from_euler_yxz(0.0, 0.055, 0.0),
            1.0, 1.0, crimson_core,
        );
    }

    // -------------------------------------------------------------------------
    // 2. SPEAR-POINT COUNTERWEIGHT POMMEL (y = -0.78 .. -1.04)
    // Iconic tapered butt-spike from reference video!
    // -------------------------------------------------------------------------
    m.push_frustum(
        Vec3::new(0.0, -0.76, 0.036),
        Vec3::new(0.0, -0.82, 0.042),
        Vec3::new(0.034, 0.040, 0.0),
        Vec3::new(0.028, 0.036, 0.0),
        8,
        true,
        true,
        brushed_titanium,
    );
    m.push_frustum(
        Vec3::new(0.0, -0.80, 0.040),
        Vec3::new(0.0, -0.825, 0.043),
        Vec3::new(0.032, 0.038, 0.0),
        Vec3::new(0.032, 0.038, 0.0),
        8,
        false,
        false,
        crimson_core,
    );
    m.push_cone(Vec3::new(0.0, -0.82, 0.042), Vec3::new(0.0, -1.05, 0.068), 0.028, 4, bright_chrome);

    // -------------------------------------------------------------------------
    // 3. HEAVY CHAMFERED REAPER YOKE COLLAR + REAR WAR-PICK BEAK (y = +0.76 .. +0.98)
    // -------------------------------------------------------------------------
    // Main angular armored blade-lock yoke
    m.push_beveled_plate(
        Vec3::new(0.0, 0.87, -0.075),
        Vec3::new(0.044, 0.076, 0.115),
        Quat::from_euler_yxz(0.0, 0.16, 0.0),
        0.014,
        obsidian_armor,
    );
    // Raised metallic shoulder flanges & blazing crimson plasma core vents on both sides!
    for sx in [-1.0f32, 1.0] {
        m.push_beveled_plate(
            Vec3::new(sx * 0.046, 0.88, -0.068),
            Vec3::new(0.012, 0.052, 0.088),
            Quat::from_euler_yxz(0.0, 0.18, 0.0),
            0.004,
            gunmetal,
        );
        m.push_diamond(
            Vec3::new(sx * 0.054, 0.885, -0.065),
            Vec3::new(0.008, 0.026, 0.048),
            Quat::from_euler_yxz(0.0, 0.18, 0.0),
            crimson_core,
        );
        // Forward clamp jaws gripping the crescent blade tang
        m.push_box_rot(
            Vec3::new(sx * 0.030, 0.90, -0.175),
            Vec3::new(0.011, 0.048, 0.058),
            Quat::from_euler_yxz(0.0, 0.30, 0.0),
            0.70, 1.0, brushed_titanium,
        );
    }
    // Swept dorsal crest fin rising over the yoke
    let crest: [(Vec3, Vec3, f32, f32); 4] = [
        (Vec3::new(0.0, 0.94,  0.02), Vec3::new(0.0, 0.80,  0.60), 0.038, 0.018),
        (Vec3::new(0.0, 0.98, -0.06), Vec3::new(0.0, 0.92,  0.38), 0.048, 0.016),
        (Vec3::new(0.0, 0.99, -0.16), Vec3::new(0.0, 0.98,  0.18), 0.042, 0.014),
        (Vec3::new(0.0, 0.96, -0.26), Vec3::new(0.0, 1.00,  0.00), 0.012, 0.008),
    ];
    m.push_curved_blade(&crest, obsidian_armor, None);

    // Wicked swept rear war-pick / hawk-beak counter-spike (+Z behind head!)
    let beak: [(Vec3, Vec3, f32, f32); 5] = [
        (Vec3::new(0.0, 0.89, 0.03), Vec3::new(0.0, 0.95, 0.30), 0.052, 0.020),
        (Vec3::new(0.0, 0.92, 0.11), Vec3::new(0.0, 0.90, 0.44), 0.044, 0.015),
        (Vec3::new(0.0, 0.91, 0.18), Vec3::new(0.0, 0.82, 0.57), 0.030, 0.011),
        (Vec3::new(0.0, 0.87, 0.24), Vec3::new(0.0, 0.72, 0.69), 0.016, 0.007),
        (Vec3::new(0.0, 0.82, 0.28), Vec3::new(0.0, 0.60, 0.80), 0.004, 0.003),
    ];
    m.push_curved_blade(&beak, brushed_titanium, None);
    // Crimson inner bevel under rear beak
    m.push_cone(Vec3::new(0.0, 0.85, 0.08), Vec3::new(0.0, 0.82, 0.26), 0.012, 4, crimson_edge);

    // -------------------------------------------------------------------------
    // 4. MASSIVE SWEPT CYBER-REAPER CRESCENT BLADE (z = -0.12 .. -0.82, hooking down!)
    // Bold, clean, wide predator geometry with armored obsidian spine + titanium bevel + glowing crimson edge!
    // -------------------------------------------------------------------------
    let blade_stations: [(Vec3, Vec3, f32, f32); 11] = [
        (Vec3::new(0.0, 0.88, -0.14), Vec3::new(0.0, 0.36, -0.93), 0.105, 0.026),
        (Vec3::new(0.0, 0.88, -0.26), Vec3::new(0.0, 0.54, -0.84), 0.132, 0.024),
        (Vec3::new(0.0, 0.84, -0.39), Vec3::new(0.0, 0.68, -0.73), 0.136, 0.022),
        (Vec3::new(0.0, 0.76, -0.51), Vec3::new(0.0, 0.79, -0.61), 0.124, 0.020),
        (Vec3::new(0.0, 0.65, -0.62), Vec3::new(0.0, 0.86, -0.51), 0.108, 0.018),
        (Vec3::new(0.0, 0.52, -0.70), Vec3::new(0.0, 0.91, -0.41), 0.090, 0.015),
        (Vec3::new(0.0, 0.38, -0.76), Vec3::new(0.0, 0.95, -0.31), 0.072, 0.012),
        (Vec3::new(0.0, 0.25, -0.80), Vec3::new(0.0, 0.98, -0.19), 0.052, 0.010),
        (Vec3::new(0.0, 0.13, -0.81), Vec3::new(0.0, 0.99, -0.08), 0.032, 0.008),
        (Vec3::new(0.0, 0.03, -0.80), Vec3::new(0.0, 1.00,  0.04), 0.016, 0.005),
        (Vec3::new(0.0,-0.05, -0.77), Vec3::new(0.0, 0.98,  0.18), 0.004, 0.003),
    ];
    // Main faceted brushed-titanium blade body
    m.push_curved_blade(&blade_stations, brushed_titanium, None);

    // Armored dark-obsidian outer dorsal spine covering the top 45% of the blade chord
    let mut spine_stations: Vec<(Vec3, Vec3, f32, f32)> = Vec::with_capacity(blade_stations.len());
    for &(p, ch, hc, ht) in &blade_stations {
        let ch_n = ch.normalized();
        spine_stations.push((p + ch_n * (hc * 0.48), ch_n, (hc * 0.56).max(0.004), (ht * 1.12).max(0.004)));
    }
    m.push_curved_blade(&spine_stations, obsidian_armor, None);

    // Blazing crimson-vermilion plasma razor cutting edge along the entire concave inner crescent!
    let mut edge_stations: Vec<(Vec3, Vec3, f32, f32)> = Vec::with_capacity(blade_stations.len());
    for &(p, ch, hc, ht) in &blade_stations {
        let ch_n = ch.normalized();
        edge_stations.push((p - ch_n * (hc * 0.80), ch_n, (hc * 0.30).max(0.003), (ht * 0.45).max(0.002)));
    }
    m.push_curved_blade(&edge_stations, crimson_edge, None);

    // Wicked dorsal hawk-fin spur giving aggressive cyber-reaper silhouette (clean concave inner crescent!)
    m.push_cone(Vec3::new(0.0, 0.95, -0.34), Vec3::new(0.0, 1.04, -0.25), 0.034, 4, obsidian_armor);
    // Glowing crimson fuller heat-vents recessed into both sides of the upper blade
    for sx in [-1.0f32, 1.0] {
        m.push_box_rot(
            Vec3::new(sx * 0.017, 0.84, -0.34),
            Vec3::new(0.005, 0.016, 0.072),
            Quat::from_euler_yxz(0.0, 0.48, 0.0),
            1.0, 1.0, crimson_core,
        );
        m.push_box_rot(
            Vec3::new(sx * 0.014, 0.66, -0.57),
            Vec3::new(0.004, 0.014, 0.062),
            Quat::from_euler_yxz(0.0, 0.95, 0.0),
            1.0, 1.0, crimson_core,
        );
    }

    m
}

/// Generates a spinning 3D 10-tooth industrial **Mechanical Repair Gear Cog** dropped by defeated enemies.
/// Built centered at `(0, 0, 0)` in the XY plane so spinning around Z or Y displays crisp industrial gear teeth
/// and a luminous emerald-cyan bio-repair hub!
pub fn gen_gear_pickup_mesh() -> RichMeshData {
    let mut m = RichMeshData::new();

    let brass_gold = MatSpec::new(Vec3::new(0.76, 0.54, 0.16), 0.92);
    let steel_dark = MatSpec::new(Vec3::new(0.14, 0.16, 0.19), 0.86);
    let chrome = MatSpec::new(Vec3::new(0.56, 0.60, 0.66), 0.94);
    let bio_emerald = MatSpec::glow(Vec3::new(0.18, 0.96, 0.56), Vec3::new(0.32, 2.85, 1.35), 0.25);

    let teeth = 10usize;
    let r_mid = 0.255f32;
    let half_thick = 0.052f32;

    // 1. Machined outer toothed rim segments + 10 bold beveled gear teeth!
    for i in 0..teeth {
        let a = (i as f32 / teeth as f32) * TAU;
        let next_a = ((i + 1) as f32 / teeth as f32) * TAU;
        let mid_a = (a + next_a) * 0.5;

        // Rim arc segment connecting adjacent teeth
        let rim_pos = Vec3::new(mid_a.cos() * r_mid, mid_a.sin() * r_mid, 0.0);
        let rim_rot = Quat::from_axis_angle(Vec3::Z, mid_a);
        m.push_beveled_plate(
            rim_pos,
            Vec3::new(0.056, 0.095, half_thick),
            rim_rot,
            0.010,
            brass_gold,
        );

        // Protruding tapered gear tooth (chamfered industrial cog tooth!)
        let tooth_pos = Vec3::new(a.cos() * 0.345, a.sin() * 0.345, 0.0);
        let tooth_rot = Quat::from_axis_angle(Vec3::Z, a);
        m.push_beveled_plate(
            tooth_pos,
            Vec3::new(0.058, 0.044, half_thick * 0.90),
            tooth_rot,
            0.012,
            chrome,
        );
    }

    // 2. Recessed inner dark-steel ring & 4 radial structural spokes
    for k in 0..4 {
        let a = k as f32 * (PI * 0.5) + PI * 0.25;
        let sp_pos = Vec3::new(a.cos() * 0.145, a.sin() * 0.145, 0.0);
        m.push_box_rot(
            sp_pos,
            Vec3::new(0.105, 0.032, half_thick * 0.62),
            Quat::from_axis_angle(Vec3::Z, a),
            0.70, 0.96, steel_dark,
        );
    }

    // 3. Central heavy machined axle hub + glowing emerald bio-repair core!
    m.push_frustum(
        Vec3::new(0.0, 0.0, -half_thick * 1.15),
        Vec3::new(0.0, 0.0, half_thick * 1.15),
        Vec3::new(0.115, 0.115, 0.0),
        Vec3::new(0.115, 0.115, 0.0),
        10,
        true,
        true,
        steel_dark,
    );
    // Glowing emerald bio-repair core crystal visible from both faces!
    m.push_frustum(
        Vec3::new(0.0, 0.0, -half_thick * 1.32),
        Vec3::new(0.0, 0.0, half_thick * 1.32),
        Vec3::new(0.068, 0.068, 0.0),
        Vec3::new(0.068, 0.068, 0.0),
        8,
        true,
        true,
        bio_emerald,
    );
    // Small glowing emerald rim pips at 4 cardinal points so the spinning silhouette pops!
    for k in 0..4 {
        let a = k as f32 * (PI * 0.5);
        m.push_diamond(
            Vec3::new(a.cos() * r_mid, a.sin() * r_mid, 0.0),
            Vec3::new(0.022, 0.022, half_thick * 1.25),
            Quat::from_axis_angle(Vec3::Z, a),
            bio_emerald,
        );
    }

    m
}

/// Generates the **Edged Boomerang** modeled faithfully after `D:\Downland\EdgedBoomerang.webp`:
/// - Curved central crimson-red cloth/leather wrapped handle
/// - Asymmetrical sleek double-beveled silver/chrome crescent main blade with hooked dorsal peak
/// - Counter-curved shorter faceted silver/chrome secondary blade
///
/// Built in the horizontal `XZ` plane around `(0, 0, 0)` so spinning around `+Y` produces a
/// razor-sharp horizontal whirling boomerang disc in flight!
fn gen_boomerang_mesh() -> RichMeshData {
    let mut m = RichMeshData::new();

    // Palette matching D:\Downland\EdgedBoomerang.webp closely!
    let chrome_bright = MatSpec::new(Vec3::new(0.68, 0.72, 0.76), 0.95);
    let steel_bevel = MatSpec::new(Vec3::new(0.32, 0.36, 0.40), 0.88);
    let edge_dark = MatSpec::new(Vec3::new(0.10, 0.12, 0.14), 0.76);
    let grip_crimson = MatSpec::new(Vec3::new(0.58, 0.06, 0.04), 0.24);
    let grip_crimson_dark = MatSpec::new(Vec3::new(0.32, 0.025, 0.02), 0.20);
    let tip_glint = MatSpec::glow(Vec3::new(0.85, 0.92, 0.98), Vec3::new(0.45, 0.65, 0.85), 0.90);

    // -------------------------------------------------------------------------
    // 1. CURVED CENTRAL CRIMSON-RED WRAPPED GRIP (spans x = -0.095 .. +0.095)
    // -------------------------------------------------------------------------
    let grip_pts: [Vec3; 7] = [
        Vec3::new(-0.095, 0.0,  0.024),
        Vec3::new(-0.064, 0.0,  0.008),
        Vec3::new(-0.032, 0.0, -0.002),
        Vec3::new( 0.000, 0.0, -0.005),
        Vec3::new( 0.032, 0.0, -0.002),
        Vec3::new( 0.064, 0.0,  0.008),
        Vec3::new( 0.095, 0.0,  0.024),
    ];
    for i in 0..grip_pts.len() - 1 {
        let p0 = grip_pts[i];
        let p1 = grip_pts[i + 1];
        let mat = if i % 2 == 0 { grip_crimson } else { grip_crimson_dark };
        m.push_frustum(
            p0,
            p1,
            Vec3::new(0.024, 0.020, 0.0),
            Vec3::new(0.024, 0.020, 0.0),
            8,
            false,
            false,
            mat,
        );
        // Raised diagonal crimson cloth wrap ridges across the grip!
        let mid = (p0 + p1) * 0.5;
        let dir = (p1 - p0).normalized();
        let yaw = dir.z.atan2(dir.x);
        m.push_box_rot(
            mid,
            Vec3::new(0.009, 0.022, 0.026),
            Quat::from_euler_yxz(-yaw + 0.35, 0.0, 0.25),
            0.68, 0.96, grip_crimson,
        );
    }
    // Polished steel end-ferrules flanking the red grip
    for &(p, dir) in &[
        (Vec3::new(-0.098, 0.0, 0.026), Vec3::new(-0.90, 0.0, 0.44)),
        (Vec3::new(0.098, 0.0, 0.026), Vec3::new(0.90, 0.0, 0.44)),
    ] {
        m.push_frustum(
            p - dir * 0.012,
            p + dir * 0.012,
            Vec3::new(0.030, 0.024, 0.0),
            Vec3::new(0.034, 0.026, 0.0),
            8,
            true,
            true,
            steel_bevel,
        );
    }

    // -------------------------------------------------------------------------
    // 2. LONG ASYMMETRICAL PRIMARY CRESCENT BLADE (extends from -X end & sweeps forward/around!)
    // Exact curved scythe-wing silhouette from EdgedBoomerang.webp with dorsal spike peak!
    // -------------------------------------------------------------------------
    let long_blade: [(Vec3, Vec3, f32, f32); 9] = [
        (Vec3::new(-0.115, 0.0,  0.032), Vec3::new(-0.32, 0.0, -0.95), 0.068, 0.019),
        (Vec3::new(-0.185, 0.0,  0.048), Vec3::new(-0.15, 0.0, -0.99), 0.086, 0.018),
        (Vec3::new(-0.275, 0.0,  0.032), Vec3::new( 0.18, 0.0, -0.98), 0.092, 0.017),
        (Vec3::new(-0.355, 0.0, -0.025), Vec3::new( 0.50, 0.0, -0.86), 0.082, 0.015),
        (Vec3::new(-0.415, 0.0, -0.112), Vec3::new( 0.72, 0.0, -0.69), 0.068, 0.013),
        (Vec3::new(-0.448, 0.0, -0.215), Vec3::new( 0.86, 0.0, -0.50), 0.052, 0.011),
        (Vec3::new(-0.456, 0.0, -0.320), Vec3::new( 0.95, 0.0, -0.31), 0.036, 0.008),
        (Vec3::new(-0.444, 0.0, -0.415), Vec3::new( 0.99, 0.0, -0.10), 0.020, 0.006),
        (Vec3::new(-0.418, 0.0, -0.495), Vec3::new( 1.00, 0.0,  0.08), 0.004, 0.003),
    ];
    m.push_curved_blade(&long_blade, chrome_bright, None);

    // Contrasting faceted dark-steel inner bevel spine along the long blade
    let mut long_inner: Vec<(Vec3, Vec3, f32, f32)> = Vec::with_capacity(long_blade.len());
    for &(p, ch, hc, ht) in &long_blade {
        let ch_n = ch.normalized();
        long_inner.push((p + ch_n * (hc * 0.42), ch_n, (hc * 0.48).max(0.003), (ht * 0.88).max(0.002)));
    }
    m.push_curved_blade(&long_inner, steel_bevel, None);

    // Wicked dorsal hooked crest peak right above the long blade shoulder (iconic detail from EdgedBoomerang.webp!)
    m.push_cone(
        Vec3::new(-0.260, 0.0, 0.075),
        Vec3::new(-0.345, 0.0, 0.145),
        0.034,
        4,
        chrome_bright,
    );
    m.push_cone(
        Vec3::new(-0.132, 0.0, 0.082),
        Vec3::new(-0.165, 0.0, 0.135),
        0.024,
        4,
        steel_bevel,
    );
    // Razor bright tip highlight
    m.push_diamond(Vec3::new(-0.422, 0.0, -0.482), Vec3::new(0.009, 0.004, 0.022), Quat::from_axis_angle(Vec3::Y, -0.25), tip_glint);

    // -------------------------------------------------------------------------
    // 3. SHORTER COUNTER-CURVED SECONDARY BLADE (extends from +X end!)
    // Exact faceted compact counter-blade from EdgedBoomerang.webp!
    // -------------------------------------------------------------------------
    let short_blade: [(Vec3, Vec3, f32, f32); 6] = [
        (Vec3::new(0.112, 0.0,  0.032), Vec3::new( 0.34, 0.0, -0.94), 0.062, 0.018),
        (Vec3::new(0.178, 0.0,  0.066), Vec3::new( 0.24, 0.0, -0.97), 0.076, 0.017),
        (Vec3::new(0.248, 0.0,  0.082), Vec3::new(-0.12, 0.0, -0.99), 0.064, 0.015),
        (Vec3::new(0.312, 0.0,  0.064), Vec3::new(-0.42, 0.0, -0.91), 0.044, 0.011),
        (Vec3::new(0.362, 0.0,  0.026), Vec3::new(-0.62, 0.0, -0.78), 0.024, 0.007),
        (Vec3::new(0.402, 0.0, -0.024), Vec3::new(-0.75, 0.0, -0.66), 0.004, 0.003),
    ];
    m.push_curved_blade(&short_blade, chrome_bright, None);

    // Contrasting dark-steel bevel facet along the short counter-blade
    let mut short_inner: Vec<(Vec3, Vec3, f32, f32)> = Vec::with_capacity(short_blade.len());
    for &(p, ch, hc, ht) in &short_blade {
        let ch_n = ch.normalized();
        short_inner.push((p + ch_n * (hc * 0.42), ch_n, (hc * 0.46).max(0.003), (ht * 0.86).max(0.002)));
    }
    m.push_curved_blade(&short_inner, steel_bevel, None);

    // Sharp faceted shoulder ridge peak on short blade (matches EdgedBoomerang.webp top-right crest!)
    m.push_cone(
        Vec3::new(0.190, 0.0, 0.115),
        Vec3::new(0.215, 0.0, 0.168),
        0.028,
        4,
        chrome_bright,
    );
    // Subtle dark spine accent plates separating blade tangs from grip
    m.push_box_rot(Vec3::new(-0.128, 0.0, 0.036), Vec3::new(0.012, 0.021, 0.046), Quat::from_axis_angle(Vec3::Y, -0.35), 0.50, 0.80, edge_dark);
    m.push_box_rot(Vec3::new( 0.124, 0.0, 0.036), Vec3::new(0.012, 0.020, 0.042), Quat::from_axis_angle(Vec3::Y,  0.35), 0.50, 0.80, edge_dark);
    m.push_diamond(Vec3::new(0.394, 0.0, -0.016), Vec3::new(0.016, 0.004, 0.008), Quat::from_axis_angle(Vec3::Y, 0.65), tip_glint);

    // Keep unused PI/TAU warnings away if refactored
    let _ = (PI, TAU);
    m
}
