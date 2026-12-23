use std::f32::consts::{PI, TAU};
use slab_math::{Quat, Vec3};

use crate::enemy_models::{MatSpec, RichMeshData};

/// Multi-material procedural 3D meshes for the 3 new SLABBREAKER v2.1 weapons:
/// - **Ricochet Deagle** (3-part articulated: Frame + Reciprocating Slide + 7-Round Mag)
/// - **Bone-Spine Reaper Scythe** (modeled after `scythe.webp`: weathered rusted crescent blade,
///   beast-skull socket, segmented vertebral spine with rib-spikes, S-curved shaft w/ claw spur, dark segmented handle)
/// - **Edged Boomerang** (modeled after `EdgedBoomerang.webp`: crimson-red wrapped central grip,
///   asymmetrical long curved faceted chrome crescent blade + shorter counter-curved faceted blade)
#[derive(Clone, Debug)]
pub struct WeaponPackMeshes {
    pub deagle_frame: RichMeshData,
    pub deagle_slide: RichMeshData,
    pub deagle_mag: RichMeshData,
    pub scythe: RichMeshData,
    pub boomerang: RichMeshData,
}

pub fn gen_weapon_pack_meshes() -> WeaponPackMeshes {
    let (deagle_frame, deagle_slide, deagle_mag) = gen_deagle_meshes();
    let scythe = gen_scythe_mesh();
    let boomerang = gen_boomerang_mesh();
    WeaponPackMeshes {
        deagle_frame,
        deagle_slide,
        deagle_mag,
        scythe,
        boomerang,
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

/// Generates the **Bone-Spine Reaper Scythe** modeled faithfully after `D:\Downland\scythe.webp`:
/// - Sweeping weathered dark-steel crescent blade with oxidized rust patches & honed bright silver inner edge
/// - Sculpted iron beast-skull socket head biting the blade tang
/// - Iconic curved bony vertebral spine with paired projecting rib-spikes along the upper neck
/// - S-curved weathered steel mid-shaft with forked claw/bone spur hook
/// - Long curved charcoal-black segmented leather-wrapped pole handle
///
/// Origin `(0, 0, 0)` sits at the mid-grip hold point; blade extends toward `-Z` at the top (`+Y`).
fn gen_scythe_mesh() -> RichMeshData {
    let mut m = RichMeshData::new();

    // Palette matching D:\Downland\scythe.webp closely!
    let weathered_steel = MatSpec::new(Vec3::new(0.24, 0.25, 0.27), 0.78);
    let honed_edge = MatSpec::new(Vec3::new(0.58, 0.60, 0.63), 0.94);
    let rust_patina = MatSpec::new(Vec3::new(0.38, 0.16, 0.06), 0.32);
    let dark_iron = MatSpec::new(Vec3::new(0.11, 0.12, 0.14), 0.80);
    let bone_pale = MatSpec::new(Vec3::new(0.40, 0.39, 0.37), 0.26);
    let bone_shadow = MatSpec::new(Vec3::new(0.18, 0.17, 0.17), 0.32);
    let grip_black = MatSpec::new(Vec3::new(0.036, 0.038, 0.042), 0.22);
    let grip_band = MatSpec::new(Vec3::new(0.075, 0.078, 0.086), 0.35);
    let edge_ember = MatSpec::glow(Vec3::new(0.68, 0.32, 0.12), Vec3::new(0.55, 0.18, 0.04), 0.70);

    // -------------------------------------------------------------------------
    // 1. LOWER CURVED SEGMENTED DARK HANDLE (y = -0.92 .. -0.02)
    // Gentle sweeping concave arc matching the long dark segmented lower shaft in scythe.webp
    // -------------------------------------------------------------------------
    let handle_pts: [Vec3; 13] = [
        Vec3::new(0.0, -0.92, 0.22),
        Vec3::new(0.0, -0.84, 0.15),
        Vec3::new(0.0, -0.75, 0.09),
        Vec3::new(0.0, -0.66, 0.04),
        Vec3::new(0.0, -0.57, 0.005),
        Vec3::new(0.0, -0.48, -0.015),
        Vec3::new(0.0, -0.39, -0.022),
        Vec3::new(0.0, -0.30, -0.018),
        Vec3::new(0.0, -0.21, -0.006),
        Vec3::new(0.0, -0.12, 0.012),
        Vec3::new(0.0, -0.03, 0.034),
        Vec3::new(0.0,  0.04, 0.056),
        Vec3::new(0.0,  0.10, 0.078),
    ];
    for i in 0..handle_pts.len() - 1 {
        let p0 = handle_pts[i];
        let p1 = handle_pts[i + 1];
        let f = i as f32 / (handle_pts.len() - 1) as f32;
        let r0 = 0.024 - f * 0.002;
        let r1 = 0.0235 - f * 0.002;
        m.push_frustum(
            p0,
            p1,
            Vec3::new(r0, r0, 0.0),
            Vec3::new(r1, r1, 0.0),
            8,
            i == 0,
            false,
            grip_black,
        );
        // Subtle segmented wrap collar ring between every handle section!
        if i > 0 {
            let dir = (p1 - p0).normalized();
            m.push_frustum(
                p0 - dir * 0.006,
                p0 + dir * 0.006,
                Vec3::new(r0 + 0.0035, r0 + 0.0035, 0.0),
                Vec3::new(r0 + 0.0035, r0 + 0.0035, 0.0),
                8,
                false,
                false,
                grip_band,
            );
        }
    }

    // -------------------------------------------------------------------------
    // 2. MID-SHAFT S-CROOK & FORKED CLAW SPUR JOINT (y = +0.10 .. +0.46)
    // Matches the distinctive S-bend metallic joint + little protruding claw hook in scythe.webp!
    // -------------------------------------------------------------------------
    let crook_pts: [Vec3; 8] = [
        Vec3::new(0.0, 0.10, 0.078),
        Vec3::new(0.0, 0.15, 0.035),
        Vec3::new(0.0, 0.21, 0.068),
        Vec3::new(0.0, 0.27, 0.092),
        Vec3::new(0.0, 0.34, 0.080),
        Vec3::new(0.0, 0.41, 0.048),
        Vec3::new(0.0, 0.48, 0.008),
        Vec3::new(0.0, 0.55, -0.022),
    ];
    for i in 0..crook_pts.len() - 1 {
        let p0 = crook_pts[i];
        let p1 = crook_pts[i + 1];
        let r0 = if i < 2 { 0.020 } else { 0.024 };
        let r1 = if i < 1 { 0.020 } else { 0.025 };
        let mat = if i == 3 { rust_patina } else { weathered_steel };
        m.push_frustum(p0, p1, Vec3::new(r0, r0, 0.0), Vec3::new(r1, r1, 0.0), 8, false, false, mat);
    }
    // Forked claw/spur hook right at the S-bend (crook_pts[2] = (0, 0.21, 0.068))
    m.push_cone(Vec3::new(0.0, 0.22, 0.078), Vec3::new(0.0, 0.29, 0.145), 0.018, 6, bone_pale);
    m.push_cone(Vec3::new(0.0, 0.23, 0.088), Vec3::new(0.0, 0.25, 0.158), 0.012, 5, weathered_steel);

    // -------------------------------------------------------------------------
    // 3. SEGMENTED BONY VERTEBRAL SPINE WITH PROJECTING RIB-SPIKES (y = +0.55 .. +0.94)
    // Signature skeletal spinal column curving forward toward the beast skull head!
    // -------------------------------------------------------------------------
    let spine_pts: [Vec3; 10] = [
        Vec3::new(0.0, 0.55, -0.022),
        Vec3::new(0.0, 0.60, -0.036),
        Vec3::new(0.0, 0.65, -0.044),
        Vec3::new(0.0, 0.70, -0.046),
        Vec3::new(0.0, 0.75, -0.042),
        Vec3::new(0.0, 0.80, -0.034),
        Vec3::new(0.0, 0.85, -0.024),
        Vec3::new(0.0, 0.89, -0.016),
        Vec3::new(0.0, 0.93, -0.010),
        Vec3::new(0.0, 0.97, -0.008),
    ];
    for i in 0..spine_pts.len() - 1 {
        let p0 = spine_pts[i];
        let p1 = spine_pts[i + 1];
        let mid = (p0 + p1) * 0.5;
        let f = i as f32 / (spine_pts.len() - 1) as f32;
        // Core bony vertebral body
        m.push_frustum(
            p0,
            p1,
            Vec3::new(0.026, 0.028, 0.0),
            Vec3::new(0.026, 0.028, 0.0),
            7,
            false,
            false,
            bone_shadow,
        );
        // Sculpted flared vertebral collar disc
        let seg_dir = (p1 - p0).normalized();
        m.push_frustum(
            mid - seg_dir * 0.011,
            mid + seg_dir * 0.011,
            Vec3::new(0.035, 0.038, 0.0),
            Vec3::new(0.033, 0.036, 0.0),
            7,
            true,
            true,
            bone_pale,
        );
        // Paired jagged rib-spikes fanning downward & forward (-Z / -Y) beneath the spine (just like scythe.webp!)
        let spike_len = 0.088 + (1.0 - (f - 0.35).abs() * 1.4).max(0.0) * 0.048;
        for sx in [-1.0f32, 1.0] {
            let base = mid + Vec3::new(sx * 0.014, -0.004, -0.018);
            let tip = base + Vec3::new(sx * 0.022, -spike_len * 0.58, -spike_len * 0.84);
            m.push_cone(base, tip, 0.014, 5, bone_pale);
        }
        // Subtle dorsal ridge tooth on outer spine back (+Z)
        let d_base = mid + Vec3::new(0.0, 0.0, 0.022);
        let d_tip = d_base + Vec3::new(0.0, 0.016, 0.036);
        m.push_cone(d_base, d_tip, 0.011, 5, dark_iron);
    }

    // -------------------------------------------------------------------------
    // 4. BEAST-SKULL IRON SOCKET HEAD (y = +0.97 .. +1.09)
    // Clamps the base of the massive crescent blade!
    // -------------------------------------------------------------------------
    let head_c = Vec3::new(0.0, 1.02, -0.015);
    m.push_ellipsoid(head_c, Vec3::new(0.056, 0.068, 0.082), Quat::from_euler_yxz(0.0, 0.25, 0.0), 4, 8, -1.0, 1.0, weathered_steel);
    // Snarling dorsal beast snout/crest facing back-upward (+Z/+Y)
    m.push_box_rot(Vec3::new(0.0, 1.055, 0.045), Vec3::new(0.038, 0.036, 0.052), Quat::from_euler_yxz(0.0, -0.28, 0.0), 0.65, 0.96, bone_pale);
    m.push_cone(Vec3::new(0.0, 1.075, 0.070), Vec3::new(0.0, 1.045, 0.125), 0.026, 6, dark_iron);
    // Sculpted jaw socket clamping the blade tang toward -Z
    m.push_beveled_plate(Vec3::new(0.0, 1.00, -0.095), Vec3::new(0.042, 0.056, 0.068), Quat::from_euler_yxz(0.0, 0.20, 0.0), 0.012, dark_iron);
    // Subtle rusted forge collar accents on cheeks
    for sx in [-1.0f32, 1.0] {
        m.push_box_rot(Vec3::new(sx * 0.046, 1.015, -0.055), Vec3::new(0.012, 0.030, 0.048), Quat::IDENTITY, 0.72, 0.98, rust_patina);
        m.push_diamond(Vec3::new(sx * 0.044, 1.055, 0.042), Vec3::new(0.010, 0.010, 0.012), Quat::IDENTITY, edge_ember);
    }

    // -------------------------------------------------------------------------
    // 5. MASSIVE SWEPT CRESCENT REAPER BLADE (curves forward -Z and hooks down!)
    // Built with smooth faceted airfoil stations + honed silver inner bevel + oxidized rust patina!
    // -------------------------------------------------------------------------
    let blade_stations: [(Vec3, Vec3, f32, f32); 10] = [
        (Vec3::new(0.0, 0.99, -0.13), Vec3::new(0.0, 0.35, -0.94), 0.095, 0.022),
        (Vec3::new(0.0, 0.95, -0.24), Vec3::new(0.0, 0.55, -0.84), 0.118, 0.020),
        (Vec3::new(0.0, 0.87, -0.36), Vec3::new(0.0, 0.68, -0.73), 0.112, 0.018),
        (Vec3::new(0.0, 0.76, -0.47), Vec3::new(0.0, 0.78, -0.62), 0.098, 0.016),
        (Vec3::new(0.0, 0.63, -0.56), Vec3::new(0.0, 0.85, -0.52), 0.084, 0.014),
        (Vec3::new(0.0, 0.49, -0.63), Vec3::new(0.0, 0.90, -0.42), 0.068, 0.012),
        (Vec3::new(0.0, 0.36, -0.67), Vec3::new(0.0, 0.94, -0.32), 0.052, 0.010),
        (Vec3::new(0.0, 0.24, -0.69), Vec3::new(0.0, 0.97, -0.22), 0.036, 0.008),
        (Vec3::new(0.0, 0.14, -0.695), Vec3::new(0.0, 0.99, -0.12), 0.020, 0.006),
        (Vec3::new(0.0, 0.06, -0.688), Vec3::new(0.0, 1.00,  0.00), 0.004, 0.003),
    ];
    m.push_curved_blade(&blade_stations, weathered_steel, None);

    // Honed bright silver-steel razor inner cutting edge following the concave crescent underside!
    let mut inner_edge: Vec<(Vec3, Vec3, f32, f32)> = Vec::with_capacity(blade_stations.len());
    for &(p, ch, hc, ht) in &blade_stations {
        let ch_n = ch.normalized();
        let edge_p = p - ch_n * (hc * 0.76);
        inner_edge.push((edge_p, ch_n, (hc * 0.36).max(0.003), (ht * 0.48).max(0.002)));
    }
    m.push_curved_blade(&inner_edge, honed_edge, None);

    // Angular hooked shoulder notch near base of inner crescent (exact detail from scythe.webp!)
    m.push_cone(
        Vec3::new(0.0, 0.87, -0.24),
        Vec3::new(0.0, 0.77, -0.27),
        0.028,
        4,
        weathered_steel,
    );

    // Weathered rust-orange patina plates along the flat sides of the blade (faithful to scythe.webp!)
    for sx in [-1.0f32, 1.0] {
        m.push_box_rot(
            Vec3::new(sx * 0.014, 0.86, -0.33),
            Vec3::new(0.005, 0.044, 0.072),
            Quat::from_euler_yxz(0.0, 0.65, 0.0),
            0.70, 0.95, rust_patina,
        );
        m.push_box_rot(
            Vec3::new(sx * 0.011, 0.62, -0.54),
            Vec3::new(0.004, 0.036, 0.062),
            Quat::from_euler_yxz(0.0, 1.05, 0.0),
            0.70, 0.95, rust_patina,
        );
    }

    // Thick forged dorsal spine rib reinforcing the convex outer curve of the blade
    for i in 0..blade_stations.len() - 2 {
        let (p0, ch0, hc0, _) = blade_stations[i];
        let (p1, ch1, hc1, _) = blade_stations[i + 1];
        let b0 = p0 + ch0.normalized() * (hc0 * 0.84);
        let b1 = p1 + ch1.normalized() * (hc1 * 0.84);
        let r0 = 0.018 * (1.0 - i as f32 * 0.09);
        let r1 = 0.018 * (1.0 - (i + 1) as f32 * 0.09);
        m.push_frustum(b0, b1, Vec3::new(r0, r0, 0.0), Vec3::new(r1, r1, 0.0), 5, false, false, dark_iron);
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
