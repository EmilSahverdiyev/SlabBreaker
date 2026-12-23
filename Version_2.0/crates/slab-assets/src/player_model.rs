use std::f32::consts::TAU;
use slab_math::{Quat, Vec3};

use crate::enemy_models::{MatSpec, RichMeshData};

/// Articulated 14-part multi-material procedural player character & break-action revolver
/// ("Breacher Exo-Droid"): fuses agile exposed-hydraulic android anatomy (boxy twin-lens
/// camera head + swept-back angular ear-antennae, hydraulic spine/ribs, crimson hazard
/// stripes, slate-blue circular knee gyros) with monumental beveled matte-concrete/ceramic
/// brutalist exosuit armor (arching pauldrons, geometric chest cuirass, massive heavily-plated
/// left hydraulic parry gauntlet, chunky sculpted shin greaves & sabaton boots).
///
/// Coordinate convention: stands on `y = 0.0`, total height ~`1.90m`, facing `-Z`,
/// character RIGHT = `+X`, LEFT = `-X`. Every sub-mesh is sculpted in its own local
/// pivot space for clean hierarchical animation and close-up FPS rendering.
#[derive(Clone, Debug)]
pub struct PlayerRigMeshes {
    /// Pivot at (0.0, 0.96, 0.0): armored brutalist pelvis/waist block, dark hip axle bar, rear hydraulic stabilizer & crimson stripe accents
    pub pelvis: RichMeshData,
    /// Pivot at (0.0, 1.06, 0.0) (waist/abdomen hinge): exposed dark hydraulic spine & segmented abdominal ribs w/ weathered crimson stripes, sculpted chamfered matte-concrete chest cuirass, glowing cyan-white sternum reactor slit, high armored gorget collar, iconic broad beveled brutalist pauldrons (multi-panel cracked seams + crimson hazard stripes), rear dorsal thruster/gyro pack + exposed mechanical vertebrae.
    pub torso: RichMeshData,
    /// Pivot at (0.0, 1.66, -0.02) (neck base): exposed mechanical hydraulic neck pistons + rectangular boxy camera-sensor droid head + recessed dark optic frame + twin bright glowing cyan stacked camera lenses + small amber laser rangefinder lens + swept-back dual angular ear-antenna fins.
    pub head: RichMeshData,
    /// Pivot at (-0.42, 1.50, 0.0) (left shoulder): lean dark alloy shoulder ball + exposed hydraulic bicep pistons + beveled ceramic upper-arm plate w/ crimson stripe; extends down to elbow at (0.0, -0.32, 0.0).
    pub left_upper_arm: RichMeshData,
    /// Pivot at elbow (0.0, -0.32, 0.0) relative to left shoulder: MASSIVE heavily-plated brutalist concrete-ceramic HYDRAULIC PARRY GAUNTLET extending downward-forward to fist/palm at (0.0, -0.34, -0.14). Layered chamfered stone-ceramic armor plates with dark seam grooves, crimson tactical wrist cuff, glowing electric-cyan knuckle shock-vents & palm deflector core, articulated heavy mechanical fingers + thumb.
    pub left_forearm_gauntlet: RichMeshData,
    /// Pivot at (+0.42, 1.50, 0.0) (right shoulder): exposed actuator upper arm + beveled ceramic shield + crimson band; extends to elbow at (0.0, -0.32, 0.0).
    pub right_upper_arm: RichMeshData,
    /// Pivot at elbow (0.0, -0.32, 0.0) relative to right shoulder: sleek brutalist chamfered vambrace + hydraulic wrist + mechanical trigger-hand ready to grip the revolver at hand pivot (0.0, -0.32, -0.12).
    pub right_forearm_hand: RichMeshData,
    /// Pivot at (-0.17, 0.94, 0.0) (left hip): segmented overlapping thigh armor plates + dark exposed inner hydraulic femur + circular slate-blue/cyan mechanical knee gyro joint at (0.0, -0.44, 0.0).
    pub left_thigh: RichMeshData,
    /// Pivot at knee (0.0, -0.44, 0.0) relative to left hip: chunky sculpted brutalist matte-concrete shin greave + hydraulic calf piston + heavy armored shock-absorber sabaton boot (sole at y = -0.50 so 0.94 - 0.44 - 0.50 = 0.00!).
    pub left_shin_boot: RichMeshData,
    /// Mirror of left_thigh at (+0.17, 0.94, 0.0), knee at (0.0, -0.44, 0.0).
    pub right_thigh: RichMeshData,
    /// Mirror of left_shin_boot at knee (0.0, -0.44, 0.0) relative to right hip (sole at y = -0.50).
    pub right_shin_boot: RichMeshData,
    /// Detailed multi-material articulated Revolver Receiver (points along -Z in view/hand space, grip/frame/hammer/trigger/cyan tritium rear sights, break-hinge pin at (0.0, -0.025, -0.095)).
    pub revolver_receiver: RichMeshData,
    /// Detailed multi-material articulated Revolver Barrel Assembly pivoted AT THE HINGE (0.0, -0.025, -0.095) so rotating around +X breaks the barrel open cleanly! Includes heavy machined octagonal barrel shroud, ventilated upper sight rib, crimson stripe tactical band, glowing cyan front blade sight, underlug compensator & extractor rod.
    pub revolver_barrel: RichMeshData,
    /// Detailed multi-material articulated 6-Shot Fluted Cylinder pivoted at its own center (0.0, 0.0, 0.0) (mounts at (0.0, 0.012, -0.042) in receiver space, or at (0.0, 0.037, 0.053) relative to barrel hinge during break-open!). Includes 16-seg fluted dark-titanium/brass drum, 6 visible recessed brass cartridge rims/chambers with subtle warm inner glow, central star extractor axle.
    pub revolver_cylinder: RichMeshData,
}

/// Generates the full 14-part articulated "Breacher Exo-Droid" player rig and break-action revolver.
pub fn gen_player_rig() -> PlayerRigMeshes {
    // True sRGB->Linear calibrated PBR palette for ACES Filmic lighting:
    // Model-2 brutalist matte concrete-ceramic plates (NOT mirror chrome)
    let ceramic_light = MatSpec::new(Vec3::new(0.46, 0.48, 0.49), 0.24);
    let ceramic_bright = MatSpec::new(Vec3::new(0.54, 0.56, 0.57), 0.22);
    let ceramic_mid = MatSpec::new(Vec3::new(0.28, 0.30, 0.32), 0.30);
    let seam_dark = MatSpec::new(Vec3::new(0.022, 0.026, 0.032), 0.42);

    // Model-1 exposed hydraulic android chassis
    let gunmetal = MatSpec::new(Vec3::new(0.035, 0.042, 0.050), 0.85);
    let graphite = MatSpec::new(Vec3::new(0.062, 0.072, 0.084), 0.72);
    let titanium = MatSpec::new(Vec3::new(0.24, 0.27, 0.31), 0.88);

    // Model-1 weathered crimson-rust tactical hazard stripes & slate-blue gyro accents
    let crimson = MatSpec::new(Vec3::new(0.42, 0.045, 0.030), 0.30);
    let slate_blue = MatSpec::new(Vec3::new(0.06, 0.14, 0.34), 0.65);

    // Revolver metallurgy
    let dark_steel = MatSpec::new(Vec3::new(0.048, 0.054, 0.064), 0.88);
    let brass = MatSpec::new(Vec3::new(0.62, 0.40, 0.12), 0.90);
    let grip_rubber = MatSpec::new(Vec3::new(0.028, 0.030, 0.034), 0.18);

    // HDR emissive optics, sternum reactor, parry core & weapon sights
    let cyan_glow = MatSpec::glow(Vec3::new(0.22, 0.88, 1.0), Vec3::new(0.45, 2.8, 3.6), 0.20);
    let cyan_hot = MatSpec::glow(Vec3::new(0.68, 0.96, 1.0), Vec3::new(1.05, 3.8, 4.6), 0.15);
    let amber_glow = MatSpec::glow(Vec3::new(1.0, 0.55, 0.10), Vec3::new(2.8, 1.1, 0.12), 0.20);
    let chamber_warm = MatSpec::glow(Vec3::new(0.88, 0.46, 0.10), Vec3::new(1.10, 0.42, 0.06), 0.40);

    // =========================================================================
    // 1. PELVIS — Pivot at (0.0, 0.96, 0.0)
    // =========================================================================
    let mut pelvis = RichMeshData::new();
    // Dark structural inner chassis block + waist gimbal collar (meets torso at local y = +0.10)
    pelvis.push_box_rot(Vec3::new(0.0, 0.01, 0.0), Vec3::new(0.145, 0.072, 0.102), Quat::IDENTITY, 0.62, 0.92, gunmetal);
    pelvis.push_frustum(
        Vec3::new(0.0, 0.055, 0.01),
        Vec3::new(0.0, 0.125, 0.01),
        Vec3::new(0.115, 0.095, 0.0),
        Vec3::new(0.102, 0.084, 0.0),
        8, true, true, gunmetal,
    );
    // Sculpted brutalist matte-concrete codpiece & belt buckle
    pelvis.push_beveled_plate(
        Vec3::new(0.0, -0.025, -0.105),
        Vec3::new(0.078, 0.088, 0.042),
        Quat::from_euler_yxz(0.0, 0.16, 0.0),
        0.016,
        ceramic_light,
    );
    pelvis.push_box_rot(Vec3::new(0.0, -0.015, -0.145), Vec3::new(0.010, 0.062, 0.008), Quat::from_euler_yxz(0.0, 0.16, 0.0), 0.4, 0.6, seam_dark);
    pelvis.push_box_rot(
        Vec3::new(0.0, 0.062, -0.116),
        Vec3::new(0.102, 0.028, 0.028),
        Quat::IDENTITY,
        0.72, 0.98, ceramic_mid,
    );
    // Crimson tactical waist chevron & subtle cyan belt status pip
    pelvis.push_box_rot(Vec3::new(0.0, 0.064, -0.144), Vec3::new(0.048, 0.014, 0.008), Quat::IDENTITY, 0.78, 0.98, crimson);
    pelvis.push_box_rot(Vec3::new(0.0, 0.064, -0.150), Vec3::new(0.014, 0.006, 0.006), Quat::IDENTITY, 0.95, 1.0, cyan_glow);

    // Exposed mechanical hip axle bar running across hips at local y = -0.02 (world y = 0.94)
    pelvis.push_frustum(
        Vec3::new(-0.215, -0.02, 0.0),
        Vec3::new(0.215, -0.02, 0.0),
        Vec3::new(0.052, 0.052, 0.0),
        Vec3::new(0.052, 0.052, 0.0),
        8, false, false, gunmetal,
    );
    for sx in [-1.0f32, 1.0] {
        // Side brutalist hip skirt plates with crimson tactical stripe & slate-blue hip gyro accent
        pelvis.push_box_rot(
            Vec3::new(sx * 0.172, 0.038, -0.010),
            Vec3::new(0.032, 0.068, 0.112),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.22),
            0.72, 1.0, ceramic_light,
        );
        pelvis.push_box_rot(
            Vec3::new(sx * 0.202, 0.046, -0.012),
            Vec3::new(0.008, 0.016, 0.088),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.22),
            0.80, 1.0, crimson,
        );
        // Circular slate-blue hip axle end-cap ring
        pelvis.push_frustum(
            Vec3::new(sx * 0.195, -0.02, 0.0),
            Vec3::new(sx * 0.222, -0.02, 0.0),
            Vec3::new(0.046, 0.046, 0.0),
            Vec3::new(0.038, 0.038, 0.0),
            8, false, true, slate_blue,
        );
    }
    // Rear hydraulic pelvis stabilizer block + twin diagonal titanium pistons
    pelvis.push_box_rot(
        Vec3::new(0.0, 0.018, 0.112),
        Vec3::new(0.112, 0.068, 0.036),
        Quat::from_euler_yxz(0.0, -0.14, 0.0),
        0.68, 0.96, ceramic_mid,
    );
    pelvis.push_box_rot(Vec3::new(0.0, 0.055, 0.148), Vec3::new(0.072, 0.012, 0.008), Quat::IDENTITY, 0.78, 0.96, crimson);
    for sx in [-1.0f32, 1.0] {
        pelvis.push_frustum(
            Vec3::new(sx * 0.072, 0.085, 0.112),
            Vec3::new(sx * 0.125, -0.025, 0.082),
            Vec3::new(0.015, 0.015, 0.0),
            Vec3::new(0.013, 0.013, 0.0),
            6, false, false, titanium,
        );
    }

    // =========================================================================
    // 2. TORSO — Pivot at (0.0, 1.06, 0.0) (waist/abdomen hinge)
    // Children in torso-local space:
    //   head = (0.0, +0.60, -0.02), shoulders = (±0.42, +0.44, 0.0)
    // =========================================================================
    let mut torso = RichMeshData::new();

    // Exposed Model-1 dark hydraulic spine column + twin front/rear titanium abdominal pistons
    torso.push_frustum(
        Vec3::new(0.0, -0.03, 0.035),
        Vec3::new(0.0, 0.58, 0.045),
        Vec3::new(0.068, 0.058, 0.0),
        Vec3::new(0.062, 0.054, 0.0),
        8, false, false, gunmetal,
    );
    for sx in [-1.0f32, 1.0] {
        // Front abdominal hydraulic piston
        torso.push_frustum(
            Vec3::new(sx * 0.082, -0.015, -0.048),
            Vec3::new(sx * 0.115, 0.235, -0.055),
            Vec3::new(0.020, 0.020, 0.0),
            Vec3::new(0.018, 0.018, 0.0),
            6, false, false, titanium,
        );
        // Rear oblique stabilizer piston
        torso.push_frustum(
            Vec3::new(sx * 0.088, -0.01, 0.065),
            Vec3::new(sx * 0.122, 0.255, 0.085),
            Vec3::new(0.018, 0.018, 0.0),
            Vec3::new(0.016, 0.016, 0.0),
            6, false, false, titanium,
        );
    }

    // Model-1 segmented overlapping metallic/ceramic abdominal rib plates with crimson stripes
    for r in 0..4 {
        let f = r as f32;
        let ry = 0.028 + f * 0.052;
        let rw = 0.105 + f * 0.013;
        let rz = -0.095 - f * 0.008;
        let rib_mat = if r % 2 == 0 { ceramic_mid } else { ceramic_light };
        torso.push_box_rot(
            Vec3::new(0.0, ry, rz),
            Vec3::new(rw, 0.018, 0.026),
            Quat::from_euler_yxz(0.0, 0.08, 0.0),
            0.66, 0.96, rib_mat,
        );
        // Angled side rib bands with Model-1 weathered crimson hazard stripes on mid ribs
        for sx in [-1.0f32, 1.0] {
            let side_mat = if r == 1 || r == 2 { crimson } else { ceramic_mid };
            torso.push_box_rot(
                Vec3::new(sx * (rw + 0.022), ry + 0.004, -0.028),
                Vec3::new(0.022, 0.017, 0.064),
                Quat::from_euler_yxz(sx * -0.25, 0.0, sx * 0.12),
                0.68, 0.96, side_mat,
            );
        }
    }

    // Inner dark structural thorax chassis core
    torso.push_box_rot(Vec3::new(0.0, 0.405, 0.010), Vec3::new(0.215, 0.165, 0.132), Quat::IDENTITY, 0.58, 0.90, gunmetal);

    // Model-2 sculpted chamfered matte-concrete chest cuirass
    for sx in [-1.0f32, 1.0] {
        // Broad beveled geometric pectoral armor slabs
        torso.push_beveled_plate(
            Vec3::new(sx * 0.128, 0.415, -0.116),
            Vec3::new(0.118, 0.124, 0.066),
            Quat::from_euler_yxz(sx * -0.22, -0.12, sx * -0.08),
            0.022,
            ceramic_light,
        );
        // Upper clavicle armor facet
        torso.push_box_rot(
            Vec3::new(sx * 0.145, 0.525, -0.092),
            Vec3::new(0.104, 0.048, 0.062),
            Quat::from_euler_yxz(sx * -0.20, -0.18, sx * -0.16),
            0.76, 1.0, ceramic_bright,
        );
        // Deep brutalist diagonal seam crack groove separating upper & main chest plates
        torso.push_box_rot(
            Vec3::new(sx * 0.138, 0.480, -0.168),
            Vec3::new(0.082, 0.008, 0.012),
            Quat::from_euler_yxz(sx * -0.22, -0.12, sx * -0.20),
            0.30, 0.50, seam_dark,
        );
        // Model-1 weathered vertical crimson-rust tactical chest hazard stripe
        torso.push_box_rot(
            Vec3::new(sx * 0.192, 0.425, -0.152),
            Vec3::new(0.024, 0.072, 0.014),
            Quat::from_euler_yxz(sx * -0.28, -0.10, sx * -0.08),
            0.78, 1.0, crimson,
        );
        // Side ribcage ceramic armor gussets
        torso.push_box_rot(
            Vec3::new(sx * 0.222, 0.355, -0.015),
            Vec3::new(0.034, 0.115, 0.108),
            Quat::from_euler_yxz(0.0, 0.0, sx * 0.12),
            0.68, 0.96, ceramic_mid,
        );
    }
    // Lower sternum geometric V-plate
    torso.push_beveled_plate(
        Vec3::new(0.0, 0.268, -0.142),
        Vec3::new(0.112, 0.065, 0.046),
        Quat::from_euler_yxz(0.0, 0.18, 0.0),
        0.016,
        ceramic_mid,
    );

    // GLOWING CYAN-WHITE STERNUM REACTOR SLIT (signature cybernetic focal core!)
    torso.push_box_rot(Vec3::new(0.0, 0.415, -0.162), Vec3::new(0.046, 0.092, 0.026), Quat::IDENTITY, 0.55, 0.85, gunmetal);
    torso.push_box_rot(Vec3::new(0.0, 0.415, -0.186), Vec3::new(0.016, 0.074, 0.014), Quat::IDENTITY, 0.95, 1.0, cyan_glow);
    torso.push_box_rot(Vec3::new(0.0, 0.415, -0.196), Vec3::new(0.007, 0.056, 0.008), Quat::IDENTITY, 1.0, 1.0, cyan_hot);
    for sx in [-1.0f32, 1.0] {
        // Flanking micro cyan gyro vents on lower sternum
        torso.push_box_rot(
            Vec3::new(sx * 0.064, 0.305, -0.182),
            Vec3::new(0.026, 0.007, 0.008),
            Quat::from_euler_yxz(sx * -0.15, 0.15, sx * 0.28),
            0.95, 1.0, cyan_glow,
        );
    }

    // High armored brutalist gorget collar & dark neck socket at local (0.0, +0.60, -0.02)
    torso.push_frustum(
        Vec3::new(0.0, 0.54, -0.01),
        Vec3::new(0.0, 0.615, -0.02),
        Vec3::new(0.076, 0.076, 0.0),
        Vec3::new(0.064, 0.064, 0.0),
        8, false, true, gunmetal,
    );
    for sx in [-1.0f32, 1.0] {
        torso.push_box_rot(
            Vec3::new(sx * 0.128, 0.588, -0.010),
            Vec3::new(0.032, 0.052, 0.088),
            Quat::from_euler_yxz(sx * 0.12, 0.0, sx * -0.22),
            0.74, 1.0, ceramic_light,
        );
    }
    torso.push_box_rot(
        Vec3::new(0.0, 0.608, 0.092),
        Vec3::new(0.115, 0.054, 0.032),
        Quat::from_euler_yxz(0.0, -0.18, 0.0),
        0.72, 0.98, ceramic_mid,
    );

    // ICONIC BROAD BEVELED MODEL-2 BRUTALIST PAULDRONS (multi-panel cracked seams + Model-1 crimson stripes!)
    // Arches heroically above arm pivots (±0.42, +0.44, 0.0) while framing the droid head cleanly!
    for sx in [-1.0f32, 1.0] {
        // Dark shoulder socket bridge connecting torso cleanly to arm pivot (sx * 0.42, 0.44, 0.0)
        torso.push_frustum(
            Vec3::new(sx * 0.21, 0.44, 0.0),
            Vec3::new(sx * 0.40, 0.44, 0.0),
            Vec3::new(0.078, 0.078, 0.0),
            Vec3::new(0.072, 0.072, 0.0),
            8, false, false, gunmetal,
        );
        // Inner dark mounting yoke beneath the monumental concrete pauldron
        torso.push_box_rot(
            Vec3::new(sx * 0.36, 0.54, 0.0),
            Vec3::new(0.115, 0.044, 0.125),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.38),
            0.55, 0.85, gunmetal,
        );
        // Primary monumental overarching beveled matte-concrete pauldron shell
        torso.push_beveled_plate(
            Vec3::new(sx * 0.385, 0.588, -0.005),
            Vec3::new(0.155, 0.056, 0.155),
            Quat::from_euler_yxz(sx * 0.06, -0.04, sx * -0.44),
            0.022,
            ceramic_light,
        );
        // High-arching inner pauldron crest slab (signature silhouette of Model 2!)
        torso.push_beveled_plate(
            Vec3::new(sx * 0.292, 0.652, 0.002),
            Vec3::new(0.078, 0.036, 0.136),
            Quat::from_euler_yxz(sx * 0.04, -0.04, sx * -0.62),
            0.014,
            ceramic_bright,
        );
        // Outer flared brutalist skirt armor panel
        torso.push_beveled_plate(
            Vec3::new(sx * 0.482, 0.498, -0.005),
            Vec3::new(0.062, 0.095, 0.142),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.20),
            0.018,
            ceramic_light,
        );
        // Front beveled cheek shield closing the pauldron boxiness
        torso.push_box_rot(
            Vec3::new(sx * 0.420, 0.545, -0.126),
            Vec3::new(0.095, 0.062, 0.032),
            Quat::from_euler_yxz(sx * -0.25, -0.12, sx * -0.35),
            0.70, 0.96, ceramic_mid,
        );
        // Dark cracked brutalist panel-seam grooves etched across the concrete pauldron
        torso.push_box_rot(
            Vec3::new(sx * 0.375, 0.638, -0.010),
            Vec3::new(0.010, 0.014, 0.148),
            Quat::from_euler_yxz(sx * 0.22, -0.04, sx * -0.46),
            0.30, 0.50, seam_dark,
        );
        torso.push_box_rot(
            Vec3::new(sx * 0.455, 0.562, 0.010),
            Vec3::new(0.078, 0.010, 0.142),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.36),
            0.30, 0.50, seam_dark,
        );
        // Model-1 weathered crimson-rust tactical hazard stripes wrapping outer pauldron
        torso.push_box_rot(
            Vec3::new(sx * 0.525, 0.512, -0.055),
            Vec3::new(0.022, 0.074, 0.034),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.20),
            0.80, 1.0, crimson,
        );
        torso.push_box_rot(
            Vec3::new(sx * 0.435, 0.612, -0.105),
            Vec3::new(0.075, 0.022, 0.022),
            Quat::from_euler_yxz(sx * 0.08, -0.05, sx * -0.44),
            0.80, 1.0, crimson,
        );
        // Subtle glowing cyan shoulder-edge beacon notch
        torso.push_box_rot(
            Vec3::new(sx * 0.538, 0.460, -0.095),
            Vec3::new(0.008, 0.024, 0.012),
            Quat::from_euler_yxz(0.0, 0.0, sx * -0.20),
            0.95, 1.0, cyan_glow,
        );
    }

    // REAR DORSAL THRUSTER / GYRO PACK + EXPOSED MECHANICAL VERTEBRAE (360° hero detail!)
    for v in 0..5 {
        let vy = 0.065 + v as f32 * 0.072;
        let vz = 0.125 + (v as f32 * 0.007);
        torso.push_box_rot(
            Vec3::new(0.0, vy, vz),
            Vec3::new(0.044 - v as f32 * 0.002, 0.022, 0.032),
            Quat::from_euler_yxz(0.0, -0.24, 0.0),
            0.70, 0.98, titanium,
        );
    }
    // Brutalist concrete dorsal pack housing
    torso.push_beveled_plate(
        Vec3::new(0.0, 0.435, 0.182),
        Vec3::new(0.168, 0.140, 0.068),
        Quat::from_euler_yxz(0.0, -0.06, 0.0),
        0.020,
        ceramic_mid,
    );
    torso.push_box_rot(
        Vec3::new(0.0, 0.515, 0.192),
        Vec3::new(0.155, 0.052, 0.062),
        Quat::from_euler_yxz(0.0, -0.14, 0.0),
        0.74, 1.0, ceramic_light,
    );
    // Glowing dorsal gyro core diamond in recessed dark housing
    torso.push_box_rot(Vec3::new(0.0, 0.435, 0.248), Vec3::new(0.052, 0.058, 0.016), Quat::IDENTITY, 0.55, 0.85, gunmetal);
    torso.push_diamond(Vec3::new(0.0, 0.435, 0.260), Vec3::new(0.028, 0.038, 0.014), Quat::IDENTITY, cyan_glow);
    // Twin angled dash/jump thruster pods on dorsal flanks
    for sx in [-1.0f32, 1.0] {
        torso.push_box_rot(
            Vec3::new(sx * 0.148, 0.425, 0.215),
            Vec3::new(0.058, 0.108, 0.060),
            Quat::from_euler_yxz(sx * 0.16, -0.18, sx * -0.12),
            0.72, 1.0, ceramic_light,
        );
        torso.push_box_rot(
            Vec3::new(sx * 0.168, 0.455, 0.268),
            Vec3::new(0.034, 0.020, 0.010),
            Quat::from_euler_yxz(sx * 0.16, -0.18, sx * -0.12),
            0.80, 1.0, crimson,
        );
        // Dark angled exhaust nozzle + glowing cyan pilot thruster core
        torso.push_frustum(
            Vec3::new(sx * 0.152, 0.345, 0.228),
            Vec3::new(sx * 0.170, 0.265, 0.268),
            Vec3::new(0.040, 0.040, 0.0),
            Vec3::new(0.050, 0.050, 0.0),
            8, false, true, gunmetal,
        );
        torso.push_frustum(
            Vec3::new(sx * 0.164, 0.285, 0.258),
            Vec3::new(sx * 0.171, 0.260, 0.270),
            Vec3::new(0.030, 0.030, 0.0),
            Vec3::new(0.028, 0.028, 0.0),
            6, false, true, cyan_glow,
        );
    }

    // =========================================================================
    // 3. HEAD — Pivot at (0.0, 1.66, -0.02) (neck base)
    // Crown at local y = +0.24 -> world height = 1.90m!
    // =========================================================================
    let mut head = RichMeshData::new();

    // Exposed Model-1 mechanical hydraulic neck pistons & cervical spine
    head.push_frustum(
        Vec3::new(0.0, -0.02, 0.005),
        Vec3::new(0.0, 0.105, -0.005),
        Vec3::new(0.036, 0.036, 0.0),
        Vec3::new(0.032, 0.032, 0.0),
        8, false, false, gunmetal,
    );
    head.push_frustum(
        Vec3::new(0.0, -0.015, 0.0),
        Vec3::new(0.0, 0.015, 0.0),
        Vec3::new(0.056, 0.056, 0.0),
        Vec3::new(0.050, 0.050, 0.0),
        8, false, true, graphite,
    );
    for sx in [-1.0f32, 1.0] {
        head.push_frustum(
            Vec3::new(sx * 0.044, -0.01, -0.022),
            Vec3::new(sx * 0.032, 0.095, -0.028),
            Vec3::new(0.013, 0.013, 0.0),
            Vec3::new(0.011, 0.011, 0.0),
            6, false, false, titanium,
        );
    }
    head.push_frustum(
        Vec3::new(0.0, -0.01, 0.042),
        Vec3::new(0.0, 0.098, 0.038),
        Vec3::new(0.018, 0.018, 0.0),
        Vec3::new(0.016, 0.016, 0.0),
        6, false, false, gunmetal,
    );

    // Model-1 iconic rectangular boxy camera-sensor droid head (local y = +0.08..+0.24)
    head.push_beveled_plate(Vec3::new(0.0, 0.162, 0.004), Vec3::new(0.088, 0.076, 0.092), Quat::IDENTITY, 0.014, ceramic_mid);
    // Crisp beveled light-concrete top brow visor hood (crown at y = +0.240!)
    head.push_box_rot(Vec3::new(0.0, 0.222, -0.012), Vec3::new(0.092, 0.018, 0.098), Quat::IDENTITY, 0.78, 1.0, ceramic_light);
    head.push_box_rot(Vec3::new(0.0, 0.236, -0.078), Vec3::new(0.038, 0.007, 0.026), Quat::IDENTITY, 0.80, 1.0, crimson);
    // Armored side cheek cowls + weathered crimson tactical stripes
    for sx in [-1.0f32, 1.0] {
        head.push_box_rot(
            Vec3::new(sx * 0.088, 0.162, -0.006),
            Vec3::new(0.015, 0.064, 0.082),
            Quat::IDENTITY,
            0.74, 1.0, ceramic_light,
        );
        head.push_box_rot(
            Vec3::new(sx * 0.102, 0.188, -0.038),
            Vec3::new(0.005, 0.014, 0.042),
            Quat::IDENTITY,
            0.80, 1.0, crimson,
        );
    }
    // Chin guard & rear radiator cooling block
    head.push_box_rot(Vec3::new(0.0, 0.094, -0.032), Vec3::new(0.074, 0.018, 0.068), Quat::IDENTITY, 0.68, 0.94, ceramic_mid);
    head.push_box_rot(Vec3::new(0.0, 0.164, 0.096), Vec3::new(0.068, 0.058, 0.018), Quat::IDENTITY, 0.58, 0.86, graphite);
    head.push_box_rot(Vec3::new(0.0, 0.194, 0.114), Vec3::new(0.028, 0.007, 0.006), Quat::IDENTITY, 0.9, 1.0, amber_glow);

    // Deep recessed dark optic face frame (front face at z = -0.085..-0.108)
    head.push_box_rot(Vec3::new(0.0, 0.162, -0.088), Vec3::new(0.074, 0.060, 0.014), Quat::IDENTITY, 0.30, 0.55, gunmetal);
    // Protective outer optic hood rails (top, bottom, left, right)
    head.push_box_rot(Vec3::new(0.0, 0.214, -0.104), Vec3::new(0.082, 0.011, 0.014), Quat::IDENTITY, 0.60, 0.90, graphite);
    head.push_box_rot(Vec3::new(0.0, 0.110, -0.104), Vec3::new(0.082, 0.011, 0.014), Quat::IDENTITY, 0.60, 0.90, graphite);
    for sx in [-1.0f32, 1.0] {
        head.push_box_rot(Vec3::new(sx * 0.076, 0.162, -0.104), Vec3::new(0.010, 0.056, 0.014), Quat::IDENTITY, 0.60, 0.90, graphite);
    }

    // Twin bright glowing cyan stacked camera lenses (iconic Model-1 face, crisp flat optical glass discs!)
    // Upper primary circular camera lens
    head.push_frustum(
        Vec3::new(0.0, 0.184, -0.094),
        Vec3::new(0.0, 0.184, -0.118),
        Vec3::new(0.025, 0.025, 0.0),
        Vec3::new(0.023, 0.023, 0.0),
        10, false, true, titanium,
    );
    head.push_frustum(
        Vec3::new(0.0, 0.184, -0.116),
        Vec3::new(0.0, 0.184, -0.121),
        Vec3::new(0.018, 0.018, 0.0),
        Vec3::new(0.017, 0.017, 0.0),
        8, false, true, cyan_glow,
    );
    head.push_diamond(Vec3::new(0.0, 0.184, -0.122), Vec3::new(0.009, 0.009, 0.004), Quat::IDENTITY, cyan_hot);

    // Lower secondary circular camera lens
    head.push_frustum(
        Vec3::new(0.0, 0.136, -0.094),
        Vec3::new(0.0, 0.136, -0.115),
        Vec3::new(0.021, 0.021, 0.0),
        Vec3::new(0.019, 0.019, 0.0),
        8, false, true, titanium,
    );
    head.push_frustum(
        Vec3::new(0.0, 0.136, -0.113),
        Vec3::new(0.0, 0.136, -0.118),
        Vec3::new(0.014, 0.014, 0.0),
        Vec3::new(0.013, 0.013, 0.0),
        8, false, true, cyan_glow,
    );
    head.push_diamond(Vec3::new(0.0, 0.136, -0.119), Vec3::new(0.007, 0.007, 0.003), Quat::IDENTITY, cyan_hot);

    // Small amber laser rangefinder lens (right optic cheek) + dark sensor vent (left cheek)
    head.push_frustum(
        Vec3::new(0.048, 0.184, -0.095),
        Vec3::new(0.048, 0.184, -0.114),
        Vec3::new(0.013, 0.013, 0.0),
        Vec3::new(0.011, 0.011, 0.0),
        6, false, true, gunmetal,
    );
    head.push_diamond(Vec3::new(0.048, 0.184, -0.115), Vec3::new(0.008, 0.008, 0.004), Quat::IDENTITY, amber_glow);
    head.push_box_rot(Vec3::new(-0.048, 0.144, -0.100), Vec3::new(0.016, 0.022, 0.008), Quat::IDENTITY, 0.40, 0.65, graphite);

    // ICONIC SWEPT-BACK DUAL ANGULAR EAR-ANTENNA FINS (signature Model-1 silhouette!)
    for sx in [-1.0f32, 1.0] {
        // Circular mechanical ear gimbal mount
        head.push_frustum(
            Vec3::new(sx * 0.094, 0.168, 0.006),
            Vec3::new(sx * 0.118, 0.168, 0.006),
            Vec3::new(0.036, 0.036, 0.0),
            Vec3::new(0.030, 0.030, 0.0),
            8, false, true, graphite,
        );
        // Swept-back angular faceted fin blade (dark graphite with crisp bevels)
        let ear_stations = [
            (Vec3::new(sx * 0.112, 0.170, 0.014), Vec3::new(0.0, 0.82, -0.57), 0.034, 0.015),
            (Vec3::new(sx * 0.134, 0.214, 0.076), Vec3::new(0.0, 0.80, -0.60), 0.038, 0.014),
            (Vec3::new(sx * 0.154, 0.262, 0.138), Vec3::new(0.0, 0.78, -0.62), 0.026, 0.011),
            (Vec3::new(sx * 0.166, 0.292, 0.172), Vec3::new(0.0, 0.78, -0.62), 0.010, 0.006),
        ];
        head.push_curved_blade(&ear_stations, graphite, None);
        // Inner titanium antenna reinforcement spine
        head.push_frustum(
            Vec3::new(sx * 0.108, 0.168, 0.018),
            Vec3::new(sx * 0.150, 0.254, 0.130),
            Vec3::new(0.009, 0.009, 0.0),
            Vec3::new(0.007, 0.007, 0.0),
            5, false, false, titanium,
        );
        // Weathered crimson-amber tip accent cap
        head.push_box_rot(
            Vec3::new(sx * 0.156, 0.268, 0.144),
            Vec3::new(0.013, 0.018, 0.026),
            Quat::from_euler_yxz(sx * 0.18, 0.65, sx * -0.15),
            0.80, 1.0, crimson,
        );
        head.push_box_rot(
            Vec3::new(sx * 0.165, 0.288, 0.168),
            Vec3::new(0.008, 0.010, 0.012),
            Quat::from_euler_yxz(sx * 0.18, 0.65, sx * -0.15),
            0.95, 1.0, amber_glow,
        );
    }

    // =========================================================================
    // 4 & 6. UPPER ARMS — Pivots at (±0.42, 1.50, 0.0), elbows at (0.0, -0.32, 0.0)
    // =========================================================================
    let build_upper_arm = |side: f32| -> RichMeshData {
        let mut ua = RichMeshData::new();
        // Inner shoulder plug seating seamlessly into torso shoulder socket + dark alloy ball joint
        ua.push_frustum(
            Vec3::new(-side * 0.055, 0.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.062, 0.062, 0.0),
            Vec3::new(0.066, 0.066, 0.0),
            6, false, false, gunmetal,
        );
        ua.push_ellipsoid(Vec3::ZERO, Vec3::splat(0.072), Quat::IDENTITY, 3, 8, -1.0, 1.0, gunmetal);
        // Exposed inner dark humerus chassis shaft down to elbow (0.0, -0.32, 0.0)
        ua.push_frustum(
            Vec3::new(0.0, -0.02, 0.0),
            Vec3::new(0.0, -0.32, 0.0),
            Vec3::new(0.044, 0.044, 0.0),
            Vec3::new(0.040, 0.040, 0.0),
            6, false, false, gunmetal,
        );
        // Twin exposed brushed titanium hydraulic bicep pistons (front & rear)
        for sz in [-1.0f32, 1.0] {
            ua.push_frustum(
                Vec3::new(side * 0.014, -0.035, sz * 0.046),
                Vec3::new(side * 0.010, -0.290, sz * 0.040),
                Vec3::new(0.014, 0.014, 0.0),
                Vec3::new(0.013, 0.013, 0.0),
                5, false, false, titanium,
            );
        }
        // Beveled matte-concrete outer upper-arm armor shield plate + seam + crimson tactical stripe
        ua.push_beveled_plate(
            Vec3::new(side * 0.056, -0.158, 0.0),
            Vec3::new(0.034, 0.112, 0.064),
            Quat::from_euler_yxz(0.0, 0.0, side * -0.06),
            0.012,
            ceramic_light,
        );
        ua.push_box_rot(
            Vec3::new(side * 0.088, -0.158, 0.0),
            Vec3::new(0.006, 0.010, 0.060),
            Quat::IDENTITY,
            0.30, 0.50, seam_dark,
        );
        ua.push_box_rot(
            Vec3::new(side * 0.090, -0.115, -0.004),
            Vec3::new(0.007, 0.024, 0.058),
            Quat::IDENTITY,
            0.80, 1.0, crimson,
        );
        // Dark mechanical elbow hinge drum centered exactly at (0.0, -0.32, 0.0)
        ua.push_frustum(
            Vec3::new(-0.062, -0.32, 0.0),
            Vec3::new(0.062, -0.32, 0.0),
            Vec3::new(0.056, 0.056, 0.0),
            Vec3::new(0.056, 0.056, 0.0),
            8, true, true, gunmetal,
        );
        ua.push_frustum(
            Vec3::new(side * 0.058, -0.32, 0.0),
            Vec3::new(side * 0.074, -0.32, 0.0),
            Vec3::new(0.030, 0.030, 0.0),
            Vec3::new(0.026, 0.026, 0.0),
            6, false, true, titanium,
        );
        ua
    };
    let left_upper_arm = build_upper_arm(-1.0);
    let right_upper_arm = build_upper_arm(1.0);

    // =========================================================================
    // 5. LEFT FOREARM HYDRAULIC PARRY GAUNTLET — Pivot at elbow (0.0, -0.32, 0.0)
    // Extends downward-forward to fist/palm center at (0.0, -0.34, -0.14).
    // Model-2 MASSIVE heavily-plated brutalist concrete-ceramic slam/parry gauntlet!
    // =========================================================================
    let mut left_forearm_gauntlet = RichMeshData::new();
    {
        let palm_target = Vec3::new(0.0, -0.34, -0.14);
        let arm_len = palm_target.length(); // ~0.3677m
        let arm_pitch = (0.14f32).atan2(0.34); // +0.3906 rad: rotates -Y toward (-0.925 Y, -0.381 Z)
        let arm_rot = Quat::from_axis_angle(Vec3::X, arm_pitch);
        let pt = |lx: f32, ly: f32, lz: f32| -> Vec3 { arm_rot.rotate(Vec3::new(lx, ly, lz)) };
        let rot_l = |yaw: f32, pitch: f32, roll: f32| -> Quat {
            arm_rot.mul(Quat::from_euler_yxz(yaw, pitch, roll))
        };

        // Heavy dark gunmetal inner hydraulic forearm core + twin thick titanium drive rams
        left_forearm_gauntlet.push_frustum(
            pt(0.0, 0.01, 0.0),
            pt(0.0, -arm_len + 0.02, 0.0),
            Vec3::new(0.068, 0.068, 0.0),
            Vec3::new(0.072, 0.072, 0.0),
            8, false, false, gunmetal,
        );
        for sx in [-1.0f32, 1.0] {
            left_forearm_gauntlet.push_frustum(
                pt(sx * 0.044, -0.02, -0.056),
                pt(sx * 0.042, -0.305, -0.058),
                Vec3::new(0.017, 0.017, 0.0),
                Vec3::new(0.016, 0.016, 0.0),
                5, false, false, titanium,
            );
        }

        // Heavy cantilevered brutalist concrete elbow parry shield ridge (+Z ulna spur)
        left_forearm_gauntlet.push_beveled_plate(
            pt(-0.012, 0.012, 0.088),
            Vec3::new(0.072, 0.072, 0.044),
            rot_l(0.0, -0.22, 0.08),
            0.016,
            ceramic_light,
        );
        left_forearm_gauntlet.push_box_rot(
            pt(-0.012, -0.035, 0.112),
            Vec3::new(0.046, 0.045, 0.026),
            rot_l(0.0, -0.32, 0.0),
            0.70, 0.96, ceramic_mid,
        );

        // Tier 1 (Upper flared monumental stone-ceramic carapace, ly = -0.10)
        left_forearm_gauntlet.push_beveled_plate(
            pt(-0.076, -0.105, 0.012),
            Vec3::new(0.046, 0.088, 0.098),
            rot_l(0.06, 0.0, 0.14),
            0.016,
            ceramic_light,
        );
        left_forearm_gauntlet.push_box_rot(
            pt(-0.010, -0.105, 0.082),
            Vec3::new(0.084, 0.084, 0.042),
            rot_l(0.0, -0.08, 0.0),
            0.68, 0.96, ceramic_mid,
        );
        // Inner-front upper ceramic plate
        left_forearm_gauntlet.push_box_rot(
            pt(0.052, -0.115, 0.012),
            Vec3::new(0.036, 0.076, 0.078),
            rot_l(0.0, 0.0, -0.10),
            0.68, 0.96, ceramic_mid,
        );

        // Tier 2 (Mid MASSIVE flared brutalist buckler slam-plates, ly = -0.21)
        left_forearm_gauntlet.push_beveled_plate(
            pt(-0.094, -0.212, 0.005),
            Vec3::new(0.048, 0.086, 0.104),
            rot_l(0.04, 0.0, 0.08),
            0.018,
            ceramic_bright,
        );
        left_forearm_gauntlet.push_beveled_plate(
            pt(-0.014, -0.212, 0.086),
            Vec3::new(0.090, 0.082, 0.044),
            rot_l(0.0, 0.06, 0.0),
            0.016,
            ceramic_light,
        );
        left_forearm_gauntlet.push_box_rot(
            pt(-0.022, -0.205, -0.072),
            Vec3::new(0.072, 0.076, 0.036),
            rot_l(0.0, -0.08, 0.08),
            0.72, 0.98, ceramic_light,
        );

        // Deep dark recessed concrete panel-seam grooves across the heavy gauntlet carapace
        left_forearm_gauntlet.push_box_rot(pt(-0.125, -0.160, 0.006), Vec3::new(0.014, 0.010, 0.098), rot_l(0.04, 0.0, 0.12), 0.30, 0.50, seam_dark);
        left_forearm_gauntlet.push_box_rot(pt(-0.014, -0.160, 0.118), Vec3::new(0.086, 0.010, 0.014), arm_rot, 0.30, 0.50, seam_dark);
        left_forearm_gauntlet.push_box_rot(pt(-0.128, -0.218, 0.036), Vec3::new(0.014, 0.076, 0.009), rot_l(0.0, 0.28, 0.0), 0.30, 0.50, seam_dark);

        // 3 GLOWING ELECTRIC-CYAN KINETIC SHOCK-VENTS embedded along outer gauntlet buckler!
        for vi in 0..3 {
            let vy = -0.125 - vi as f32 * 0.056;
            left_forearm_gauntlet.push_box_rot(pt(-0.132, vy, -0.022), Vec3::new(0.010, 0.018, 0.032), arm_rot, 0.45, 0.70, gunmetal);
            left_forearm_gauntlet.push_box_rot(pt(-0.140, vy, -0.022), Vec3::new(0.006, 0.011, 0.024), arm_rot, 0.95, 1.0, cyan_glow);
        }

        // WEATHERED CRIMSON TACTICAL WRIST CUFF (ly = -0.295) framed by dark hydraulic clamps
        left_forearm_gauntlet.push_box_rot(
            pt(-0.012, -0.298, 0.002),
            Vec3::new(0.094, 0.034, 0.090),
            arm_rot,
            0.76, 1.0, crimson,
        );
        left_forearm_gauntlet.push_box_rot(pt(-0.012, -0.268, 0.002), Vec3::new(0.098, 0.010, 0.094), arm_rot, 0.55, 0.85, gunmetal);
        left_forearm_gauntlet.push_box_rot(pt(-0.012, -0.326, 0.002), Vec3::new(0.094, 0.010, 0.088), arm_rot, 0.55, 0.85, gunmetal);

        // ARMORED FIST / PALM centered right at ly = -arm_len ((0.0, -0.34, -0.14))!
        // Heavy dorsal concrete-ceramic metacarpal knuckle plate
        left_forearm_gauntlet.push_beveled_plate(
            pt(-0.044, -arm_len, 0.0),
            Vec3::new(0.040, 0.058, 0.072),
            arm_rot,
            0.014,
            ceramic_light,
        );
        // Dark mechanical palm frame + outer knuckle bumper
        left_forearm_gauntlet.push_box_rot(
            pt(0.014, -arm_len, 0.0),
            Vec3::new(0.034, 0.054, 0.066),
            arm_rot,
            0.55, 0.85, gunmetal,
        );
        // GLOWING ELECTRIC-CYAN KNUCKLE SHOCK-EMITTER BAR across armored fist knuckles!
        left_forearm_gauntlet.push_box_rot(pt(-0.082, -arm_len - 0.032, 0.0), Vec3::new(0.012, 0.014, 0.062), arm_rot, 0.95, 1.0, cyan_glow);
        left_forearm_gauntlet.push_box_rot(pt(-0.089, -arm_len - 0.032, 0.0), Vec3::new(0.006, 0.007, 0.052), arm_rot, 1.0, 1.0, cyan_hot);

        // GLOWING ELECTRIC-CYAN PALM DEFLECTOR CORE (hero focal point in FPS parry sweep!)
        left_forearm_gauntlet.push_frustum(
            pt(0.038, -arm_len, -0.004),
            pt(0.058, -arm_len, -0.004),
            Vec3::new(0.044, 0.044, 0.0),
            Vec3::new(0.040, 0.040, 0.0),
            8, false, true, titanium,
        );
        left_forearm_gauntlet.push_frustum(
            pt(0.055, -arm_len, -0.004),
            pt(0.063, -arm_len, -0.004),
            Vec3::new(0.030, 0.030, 0.0),
            Vec3::new(0.028, 0.028, 0.0),
            8, false, true, cyan_glow,
        );
        left_forearm_gauntlet.push_diamond(
            pt(0.064, -arm_len, -0.004),
            Vec3::new(0.006, 0.016, 0.016),
            arm_rot,
            cyan_hot,
        );

        // 4 ARTICULATED HEAVY MECHANICAL FINGERS (proximal + curved distal armored phalanges!)
        let finger_z: [f32; 4] = [-0.048, -0.016, 0.016, 0.048];
        let finger_len: [f32; 4] = [0.054, 0.062, 0.058, 0.048];
        for (fi, (&fz, &flen)) in finger_z.iter().zip(finger_len.iter()).enumerate() {
            let kn_y = -arm_len - 0.052;
            // Knuckle pivot block
            left_forearm_gauntlet.push_box_rot(
                pt(-0.034, kn_y, fz),
                Vec3::new(0.014, 0.014, 0.012),
                arm_rot,
                0.55, 0.85, gunmetal,
            );
            // Proximal armored phalanx angled gently inward (ready to slam or deflect!)
            let curl1 = 0.24 + (fi as f32) * 0.04;
            let p1_len = flen * 0.56;
            let mid_x = -0.022 + curl1.sin() * p1_len;
            let mid_y = kn_y - curl1.cos() * p1_len;
            left_forearm_gauntlet.push_box_rot(
                pt((-0.026 + mid_x) * 0.5, (kn_y + mid_y) * 0.5, fz),
                Vec3::new(0.014, p1_len * 0.52, 0.013),
                rot_l(0.0, 0.0, curl1),
                0.70, 0.98, ceramic_light,
            );
            // Distal curled armored fingertip
            let curl2 = curl1 + 0.42;
            let p2_len = flen * 0.50;
            let tip_x = mid_x + curl2.sin() * p2_len;
            let tip_y = mid_y - curl2.cos() * p2_len;
            left_forearm_gauntlet.push_box_rot(
                pt((mid_x + tip_x) * 0.5, (mid_y + tip_y) * 0.5, fz),
                Vec3::new(0.012, p2_len * 0.52, 0.011),
                rot_l(0.0, 0.0, curl2),
                0.62, 0.92, gunmetal,
            );
        }

        // Heavy armored opposable thumb curving forward-inward from front palm edge
        left_forearm_gauntlet.push_box_rot(
            pt(0.022, -arm_len - 0.016, -0.072),
            Vec3::new(0.018, 0.028, 0.018),
            rot_l(0.30, -0.35, 0.35),
            0.70, 0.98, ceramic_light,
        );
        left_forearm_gauntlet.push_box_rot(
            pt(0.042, -arm_len - 0.056, -0.082),
            Vec3::new(0.014, 0.024, 0.014),
            rot_l(0.25, -0.15, 0.58),
            0.62, 0.92, gunmetal,
        );
    }

    // =========================================================================
    // 7. RIGHT FOREARM + MECHANICAL TRIGGER HAND — Pivot at elbow (0.0, -0.32, 0.0)
    // Hand grip pivot at (0.0, -0.32, -0.12). Sleek brutalist vambrace + trigger hand.
    // =========================================================================
    let mut right_forearm_hand = RichMeshData::new();
    {
        let hand_target = Vec3::new(0.0, -0.32, -0.12);
        let arm_len = hand_target.length(); // ~0.3418m
        let arm_pitch = (0.12f32).atan2(0.32); // +0.3588 rad
        let arm_rot = Quat::from_axis_angle(Vec3::X, arm_pitch);
        let pt = |lx: f32, ly: f32, lz: f32| -> Vec3 { arm_rot.rotate(Vec3::new(lx, ly, lz)) };
        let rot_l = |yaw: f32, pitch: f32, roll: f32| -> Quat {
            arm_rot.mul(Quat::from_euler_yxz(yaw, pitch, roll))
        };

        // Dark gunmetal inner forearm actuator frame + twin brushed titanium wrist pistons
        right_forearm_hand.push_frustum(
            pt(0.0, 0.01, 0.0),
            pt(0.0, -0.295, 0.0),
            Vec3::new(0.048, 0.048, 0.0),
            Vec3::new(0.038, 0.038, 0.0),
            6, false, false, gunmetal,
        );
        for sz in [-1.0f32, 1.0] {
            right_forearm_hand.push_frustum(
                pt(-0.032, -0.025, sz * 0.024),
                pt(-0.026, -0.275, sz * 0.020),
                Vec3::new(0.011, 0.011, 0.0),
                Vec3::new(0.010, 0.010, 0.0),
                5, false, false, titanium,
            );
        }

        // Sleek chamfered brutalist concrete vambrace outer armor plates
        right_forearm_hand.push_beveled_plate(
            pt(0.042, -0.135, 0.010),
            Vec3::new(0.032, 0.115, 0.058),
            rot_l(0.0, 0.0, -0.08),
            0.012,
            ceramic_light,
        );
        right_forearm_hand.push_box_rot(
            pt(0.008, -0.110, 0.056),
            Vec3::new(0.044, 0.102, 0.026),
            rot_l(0.0, -0.12, 0.0),
            0.68, 0.96, ceramic_mid,
        );
        // Dark seam groove, weathered crimson band & cyan wrist telemetry strip
        right_forearm_hand.push_box_rot(pt(0.072, -0.145, 0.010), Vec3::new(0.006, 0.009, 0.054), arm_rot, 0.30, 0.50, seam_dark);
        right_forearm_hand.push_box_rot(pt(0.073, -0.088, 0.008), Vec3::new(0.007, 0.022, 0.054), arm_rot, 0.80, 1.0, crimson);
        right_forearm_hand.push_box_rot(pt(0.072, -0.205, -0.010), Vec3::new(0.007, 0.032, 0.010), arm_rot, 0.95, 1.0, cyan_glow);

        // Brushed titanium hydraulic wrist ball joint
        right_forearm_hand.push_ellipsoid(pt(0.0, -0.295, 0.0), Vec3::splat(0.038), arm_rot, 3, 6, -1.0, 1.0, titanium);

        // Mechanical trigger-hand centered right at hand pivot ly = -arm_len ((0.0, -0.32, -0.12))!
        right_forearm_hand.push_box_rot(
            pt(0.024, -arm_len, 0.0),
            Vec3::new(0.022, 0.042, 0.046),
            arm_rot,
            0.72, 1.0, ceramic_light,
        );
        right_forearm_hand.push_box_rot(pt(-0.008, -arm_len, 0.0), Vec3::new(0.020, 0.040, 0.042), arm_rot, 0.55, 0.85, gunmetal);
        // 3 curled grip fingers (middle, ring, pinky wrapping around revolver grip)
        for (fi, &fz) in [-0.008f32, 0.016, 0.038].iter().enumerate() {
            let y_f = -arm_len - 0.044;
            right_forearm_hand.push_box_rot(
                pt(0.006, y_f - 0.012, fz),
                Vec3::new(0.010, 0.018, 0.009),
                rot_l(0.0, 0.0, -0.45 - fi as f32 * 0.05),
                0.66, 0.94, ceramic_mid,
            );
            right_forearm_hand.push_box_rot(
                pt(-0.016, y_f - 0.024, fz),
                Vec3::new(0.016, 0.009, 0.008),
                rot_l(0.0, 0.0, -0.12),
                0.58, 0.86, gunmetal,
            );
        }
        // Extended trigger index finger poised along -Z
        right_forearm_hand.push_box_rot(
            pt(0.010, -arm_len - 0.038, -0.048),
            Vec3::new(0.009, 0.009, 0.028),
            rot_l(0.10, -0.15, 0.0),
            0.70, 0.98, titanium,
        );
        // Opposable mechanical thumb curving over inner grip side
        right_forearm_hand.push_box_rot(
            pt(-0.022, -arm_len - 0.012, -0.046),
            Vec3::new(0.012, 0.022, 0.013),
            rot_l(-0.30, -0.42, -0.35),
            0.66, 0.94, ceramic_light,
        );
    }

    // =========================================================================
    // 8 & 10. LEFT & RIGHT THIGHS — Pivots at (±0.17, 0.94, 0.0)
    // Knee joint centered cleanly at (0.0, -0.44, 0.0).
    // =========================================================================
    let build_thigh = |side: f32| -> RichMeshData {
        let mut th = RichMeshData::new();
        // Hip ball joint seating cleanly onto pelvis hip axle
        th.push_ellipsoid(Vec3::ZERO, Vec3::splat(0.072), Quat::IDENTITY, 3, 8, -1.0, 1.0, gunmetal);
        // Exposed Model-1 dark hydraulic inner femur chassis (y = 0.0 .. -0.44)
        th.push_frustum(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, -0.44, 0.0),
            Vec3::new(0.056, 0.056, 0.0),
            Vec3::new(0.048, 0.048, 0.0),
            8, false, false, gunmetal,
        );
        // Twin exposed brushed titanium hydraulic femur pistons (inner-front & outer-rear)
        th.push_frustum(
            Vec3::new(-side * 0.042, -0.04, -0.042),
            Vec3::new(-side * 0.036, -0.39, -0.034),
            Vec3::new(0.016, 0.016, 0.0),
            Vec3::new(0.015, 0.015, 0.0),
            5, false, false, titanium,
        );
        th.push_frustum(
            Vec3::new(side * 0.028, -0.05, 0.062),
            Vec3::new(side * 0.024, -0.40, 0.052),
            Vec3::new(0.015, 0.015, 0.0),
            Vec3::new(0.014, 0.014, 0.0),
            5, false, false, titanium,
        );

        // Model-1 SEGMENTED OVERLAPPING THIGH ARMOR PLATES (4 stacked beveled bands!)
        for bi in 0..4 {
            let f = bi as f32;
            let by = -0.072 - f * 0.082;
            let taper = 1.0 - f * 0.06;
            let plate_mat = if bi % 2 == 0 { ceramic_light } else { ceramic_mid };
            // Front-outer overlapping curved thigh plate (hero top 2 beveled, lower 2 crisp faceted)
            if bi < 2 {
                th.push_beveled_plate(
                    Vec3::new(side * 0.020, by, -0.064 * taper),
                    Vec3::new(0.078 * taper, 0.036, 0.038 * taper),
                    Quat::from_euler_yxz(side * -0.18, 0.14, 0.0),
                    0.010,
                    plate_mat,
                );
            } else {
                th.push_box_rot(
                    Vec3::new(side * 0.020, by, -0.064 * taper),
                    Vec3::new(0.078 * taper, 0.036, 0.038 * taper),
                    Quat::from_euler_yxz(side * -0.18, 0.14, 0.0),
                    0.72, 1.0, plate_mat,
                );
            }
            // Outer lateral thigh wrap band
            th.push_box_rot(
                Vec3::new(side * 0.076 * taper, by + 0.004, -0.004),
                Vec3::new(0.028 * taper, 0.034, 0.068 * taper),
                Quat::from_euler_yxz(0.0, 0.0, side * -0.08),
                0.70, 0.98, plate_mat,
            );
        }
        // Rear hamstring armor guard
        th.push_box_rot(
            Vec3::new(0.0, -0.20, 0.064),
            Vec3::new(0.062, 0.132, 0.028),
            Quat::IDENTITY,
            0.66, 0.94, ceramic_mid,
        );
        // Model-1 slate-blue upper outer hip gyro patch + crimson upper thigh hazard stripe
        th.push_box_rot(
            Vec3::new(side * 0.098, -0.068, -0.010),
            Vec3::new(0.012, 0.036, 0.044),
            Quat::IDENTITY,
            0.78, 1.0, slate_blue,
        );
        th.push_box_rot(
            Vec3::new(side * 0.092, -0.150, -0.024),
            Vec3::new(0.010, 0.022, 0.056),
            Quat::IDENTITY,
            0.80, 1.0, crimson,
        );

        // CIRCULAR SLATE-BLUE / CYAN MECHANICAL KNEE GYRO JOINT at (0.0, -0.44, 0.0)!
        th.push_frustum(
            Vec3::new(-0.074, -0.44, 0.0),
            Vec3::new(0.074, -0.44, 0.0),
            Vec3::new(0.058, 0.058, 0.0),
            Vec3::new(0.058, 0.058, 0.0),
            8, true, true, gunmetal,
        );
        // Signature circular slate-blue outer knee gyro housing ring
        th.push_frustum(
            Vec3::new(side * 0.066, -0.44, 0.0),
            Vec3::new(side * 0.088, -0.44, 0.0),
            Vec3::new(0.056, 0.056, 0.0),
            Vec3::new(0.050, 0.050, 0.0),
            8, false, true, slate_blue,
        );
        // Brushed titanium inner bearing ring + glowing electric-cyan gyro core dot
        th.push_frustum(
            Vec3::new(side * 0.084, -0.44, 0.0),
            Vec3::new(side * 0.094, -0.44, 0.0),
            Vec3::new(0.032, 0.032, 0.0),
            Vec3::new(0.028, 0.028, 0.0),
            8, false, true, titanium,
        );
        th.push_diamond(
            Vec3::new(side * 0.095, -0.44, 0.0),
            Vec3::new(0.006, 0.017, 0.017),
            Quat::IDENTITY,
            cyan_glow,
        );
        th
    };
    let left_thigh = build_thigh(-1.0);
    let right_thigh = build_thigh(1.0);

    // =========================================================================
    // 9 & 11. LEFT & RIGHT SHIN-BOOTS — Pivot at knee (0.0, -0.44, 0.0) relative to hip
    // Ground alignment: boot sole rests cleanly at local y = -0.500
    // so world ground = 0.94 - 0.44 - 0.50 = 0.000!
    // =========================================================================
    let build_shin_boot = |side: f32| -> RichMeshData {
        let mut sh = RichMeshData::new();

        // Protruding sculpted brutalist concrete geometric knee cap guard
        sh.push_beveled_plate(
            Vec3::new(0.0, -0.006, -0.082),
            Vec3::new(0.064, 0.068, 0.038),
            Quat::from_euler_yxz(0.0, 0.14, 0.0),
            0.014,
            ceramic_bright,
        );
        sh.push_box_rot(Vec3::new(0.0, -0.006, -0.118), Vec3::new(0.044, 0.008, 0.008), Quat::from_euler_yxz(0.0, 0.14, 0.0), 0.30, 0.50, seam_dark);

        // Exposed inner dark mechanical tibia shaft (y = 0.0 .. -0.43)
        sh.push_frustum(
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, -0.43, 0.0),
            Vec3::new(0.048, 0.050, 0.0),
            Vec3::new(0.046, 0.048, 0.0),
            6, false, false, gunmetal,
        );

        // Model-2 CHUNKY SCULPTED BRUTALIST MATTE-CONCRETE SHIN GREAVE
        // Upper broad beveled anterior shin plate
        sh.push_beveled_plate(
            Vec3::new(0.0, -0.165, -0.058),
            Vec3::new(0.072, 0.118, 0.056),
            Quat::from_euler_yxz(0.0, 0.06, 0.0),
            0.016,
            ceramic_light,
        );
        // Lower flared ankle-guard shin plate (chunky geometric brutalist taper!)
        sh.push_box_rot(
            Vec3::new(0.0, -0.325, -0.052),
            Vec3::new(0.078, 0.088, 0.060),
            Quat::from_euler_yxz(0.0, -0.06, 0.0),
            0.70, 0.98, ceramic_light,
        );
        // Dark vertical brutalist seam crease & horizontal joint groove across front greave
        sh.push_box_rot(Vec3::new(0.0, -0.235, -0.112), Vec3::new(0.009, 0.165, 0.008), Quat::IDENTITY, 0.30, 0.50, seam_dark);
        sh.push_box_rot(Vec3::new(0.0, -0.258, -0.110), Vec3::new(0.068, 0.009, 0.008), Quat::IDENTITY, 0.30, 0.50, seam_dark);

        // Outer & inner sculpted concrete calf armor panels + crimson tactical stripe + cyan vent
        sh.push_box_rot(
            Vec3::new(side * 0.066, -0.210, 0.008),
            Vec3::new(0.036, 0.148, 0.068),
            Quat::from_euler_yxz(0.0, 0.0, side * -0.06),
            0.68, 0.96, ceramic_mid,
        );
        sh.push_box_rot(
            Vec3::new(-side * 0.058, -0.215, 0.004),
            Vec3::new(0.030, 0.135, 0.062),
            Quat::from_euler_yxz(0.0, 0.0, side * 0.05),
            0.66, 0.94, ceramic_mid,
        );
        sh.push_box_rot(
            Vec3::new(side * 0.100, -0.135, -0.008),
            Vec3::new(0.007, 0.026, 0.052),
            Quat::IDENTITY,
            0.80, 1.0, crimson,
        );
        sh.push_box_rot(
            Vec3::new(side * 0.100, -0.285, -0.022),
            Vec3::new(0.007, 0.032, 0.012),
            Quat::IDENTITY,
            0.95, 1.0, cyan_glow,
        );

        // Exposed rear brushed titanium HYDRAULIC CALF SHOCK PISTON + calf guard housing
        sh.push_box_rot(
            Vec3::new(0.0, -0.145, 0.072),
            Vec3::new(0.056, 0.088, 0.032),
            Quat::from_euler_yxz(0.0, -0.12, 0.0),
            0.68, 0.94, ceramic_mid,
        );
        sh.push_frustum(
            Vec3::new(0.0, -0.065, 0.082),
            Vec3::new(0.0, -0.435, 0.084),
            Vec3::new(0.018, 0.018, 0.0),
            Vec3::new(0.015, 0.015, 0.0),
            6, false, false, titanium,
        );

        // Ankle shock-absorber axle + circular slate-blue outer ankle gyro bolt
        sh.push_frustum(
            Vec3::new(-0.078, -0.415, 0.0),
            Vec3::new(0.078, -0.415, 0.0),
            Vec3::new(0.038, 0.038, 0.0),
            Vec3::new(0.038, 0.038, 0.0),
            6, false, false, gunmetal,
        );
        sh.push_frustum(
            Vec3::new(side * 0.074, -0.415, 0.0),
            Vec3::new(side * 0.090, -0.415, 0.0),
            Vec3::new(0.034, 0.034, 0.0),
            Vec3::new(0.028, 0.028, 0.0),
            8, false, true, slate_blue,
        );

        // HEAVY ARMORED SHOCK-ABSORBER SABATON BOOT (sole flush at y = -0.500 EXACT!)
        // Flat heavy shock-absorber dark gunmetal sole plate: center -0.486, half_y 0.014 -> bottom = -0.500!
        sh.push_box_rot(
            Vec3::new(0.0, -0.486, -0.030),
            Vec3::new(0.082, 0.014, 0.138),
            Quat::IDENTITY,
            0.48, 0.78, gunmetal,
        );
        // Sculpted brutalist matte-concrete armored instep & wide beveled sabaton toe cap
        sh.push_beveled_plate(
            Vec3::new(0.0, -0.445, -0.086),
            Vec3::new(0.078, 0.036, 0.082),
            Quat::IDENTITY,
            0.014,
            ceramic_light,
        );
        sh.push_box_rot(
            Vec3::new(0.0, -0.422, -0.042),
            Vec3::new(0.072, 0.034, 0.056),
            Quat::from_euler_yxz(0.0, 0.22, 0.0),
            0.76, 1.0, ceramic_bright,
        );
        // Toe seam & weathered crimson instep hazard band
        sh.push_box_rot(Vec3::new(0.0, -0.445, -0.165), Vec3::new(0.058, 0.010, 0.008), Quat::IDENTITY, 0.30, 0.50, seam_dark);
        sh.push_box_rot(Vec3::new(0.0, -0.412, -0.092), Vec3::new(0.048, 0.012, 0.018), Quat::from_euler_yxz(0.0, 0.22, 0.0), 0.80, 1.0, crimson);
        // Heavy rear heel stabilizer block (center -0.456, half_y 0.042 -> bottom = -0.498 >= -0.500!)
        sh.push_box_rot(
            Vec3::new(0.0, -0.456, 0.074),
            Vec3::new(0.068, 0.042, 0.038),
            Quat::IDENTITY,
            0.66, 0.94, ceramic_mid,
        );
        sh
    };
    let left_shin_boot = build_shin_boot(-1.0);
    let right_shin_boot = build_shin_boot(1.0);

    // =========================================================================
    // 12. REVOLVER RECEIVER — Points along -Z, break-hinge pin at (0.0, -0.025, -0.095)
    // =========================================================================
    let hinge = Vec3::new(0.0, -0.025, -0.095);
    let mut revolver_receiver = RichMeshData::new();
    // Bottom receiver bridge under cylinder terminating cleanly at hinge knuckle
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, -0.038, -0.032),
        Vec3::new(0.024, 0.013, 0.064),
        Quat::IDENTITY,
        0.58, 0.88, dark_steel,
    );
    // Machined break-hinge knuckle & brushed titanium hinge pin right at (0.0, -0.025, -0.095)
    revolver_receiver.push_frustum(
        hinge + Vec3::new(-0.026, 0.0, 0.0),
        hinge + Vec3::new(0.026, 0.0, 0.0),
        Vec3::new(0.013, 0.013, 0.0),
        Vec3::new(0.013, 0.013, 0.0),
        8, false, false, dark_steel,
    );
    revolver_receiver.push_frustum(
        hinge + Vec3::new(-0.030, 0.0, 0.0),
        hinge + Vec3::new(0.030, 0.0, 0.0),
        Vec3::new(0.007, 0.007, 0.0),
        Vec3::new(0.007, 0.007, 0.0),
        6, true, true, titanium,
    );
    // Heavy standing breech / recoil shield behind cylinder
    revolver_receiver.push_beveled_plate(
        Vec3::new(0.0, 0.014, 0.024),
        Vec3::new(0.034, 0.050, 0.018),
        Quat::IDENTITY,
        0.006,
        dark_steel,
    );
    // Brutalist concrete-ceramic side receiver cheek plates (ties gun visually to Exo-Droid!)
    for sx in [-1.0f32, 1.0] {
        revolver_receiver.push_box_rot(
            Vec3::new(sx * 0.034, 0.012, 0.022),
            Vec3::new(0.006, 0.036, 0.016),
            Quat::IDENTITY,
            0.70, 0.96, ceramic_mid,
        );
    }
    // Top rear break-action locking latch & twin rear iron sight ears + CYAN TRITIUM SIGHT DOTS!
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, 0.066, 0.018),
        Vec3::new(0.022, 0.010, 0.016),
        Quat::IDENTITY,
        0.74, 0.98, titanium,
    );
    for sx in [-1.0f32, 1.0] {
        revolver_receiver.push_box_rot(
            Vec3::new(sx * 0.019, 0.078, 0.026),
            Vec3::new(0.006, 0.012, 0.014),
            Quat::IDENTITY,
            0.75, 1.0, dark_steel,
        );
        // Glowing cyan tritium rear sight pip
        revolver_receiver.push_box_rot(
            Vec3::new(sx * 0.019, 0.080, 0.041),
            Vec3::new(0.0035, 0.0035, 0.003),
            Quat::IDENTITY,
            1.0, 1.0, cyan_glow,
        );
    }
    // Sculpted brushed titanium mechanical hammer spur
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, 0.070, 0.050),
        Vec3::new(0.009, 0.022, 0.016),
        Quat::from_euler_yxz(0.0, -0.36, 0.0),
        0.78, 1.0, titanium,
    );
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, 0.086, 0.064),
        Vec3::new(0.011, 0.006, 0.012),
        Quat::from_euler_yxz(0.0, -0.18, 0.0),
        0.82, 1.0, titanium,
    );
    // Ergonomic angled heavy brutalist grip + dark rubber scales + crimson medallion + steel pommel
    let grip_rot = Quat::from_euler_yxz(0.0, 0.22, 0.0);
    revolver_receiver.push_beveled_plate(
        Vec3::new(0.0, -0.104, 0.064),
        Vec3::new(0.021, 0.080, 0.034),
        grip_rot,
        0.006,
        dark_steel,
    );
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, -0.108, 0.066),
        Vec3::new(0.026, 0.062, 0.026),
        grip_rot,
        0.48, 0.78, grip_rubber,
    );
    for sx in [-1.0f32, 1.0] {
        revolver_receiver.push_box_rot(
            Vec3::new(sx * 0.027, -0.098, 0.064),
            Vec3::new(0.003, 0.022, 0.012),
            grip_rot,
            0.80, 1.0, crimson,
        );
    }
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, -0.184, 0.082),
        Vec3::new(0.025, 0.010, 0.038),
        grip_rot,
        0.65, 0.95, titanium,
    );
    // Machined trigger guard loop & curved brushed titanium trigger
    revolver_receiver.push_box_rot(Vec3::new(0.0, -0.078, -0.016), Vec3::new(0.010, 0.005, 0.048), Quat::IDENTITY, 0.65, 0.90, dark_steel);
    revolver_receiver.push_box_rot(Vec3::new(0.0, -0.058, -0.060), Vec3::new(0.010, 0.020, 0.006), Quat::IDENTITY, 0.65, 0.90, dark_steel);
    revolver_receiver.push_box_rot(Vec3::new(0.0, -0.064, 0.028), Vec3::new(0.010, 0.016, 0.006), Quat::IDENTITY, 0.65, 0.90, dark_steel);
    revolver_receiver.push_box_rot(
        Vec3::new(0.0, -0.056, 0.002),
        Vec3::new(0.005, 0.016, 0.006),
        Quat::from_euler_yxz(0.0, 0.25, 0.0),
        0.82, 1.0, titanium,
    );

    // =========================================================================
    // 13. REVOLVER BARREL ASSEMBLY — Pivoted AT THE HINGE (0.0, -0.025, -0.095)
    // Every coordinate is written relative to `hinge` (`p_rec - hinge`) so
    // rotating around +X breaks the barrel & top strap open cleanly!
    // =========================================================================
    let mut revolver_barrel = RichMeshData::new();
    let from_rec = |p: Vec3| -> Vec3 { p - hinge };

    // Twin hinge fork lugs embracing local origin (0.0, 0.0, 0.0) seamlessly
    for sx in [-1.0f32, 1.0] {
        revolver_barrel.push_frustum(
            Vec3::new(sx * 0.019, 0.0, 0.0),
            Vec3::new(sx * 0.029, 0.0, 0.0),
            Vec3::new(0.016, 0.016, 0.0),
            Vec3::new(0.016, 0.016, 0.0),
            6, false, true, dark_steel,
        );
    }
    // Top-break upper receiver strap spanning back over the cylinder to the standing breech
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.064, -0.044)),
        Vec3::new(0.024, 0.012, 0.056),
        Quat::IDENTITY,
        0.66, 0.96, dark_steel,
    );
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.072, 0.004)),
        Vec3::new(0.016, 0.007, 0.010),
        Quat::IDENTITY,
        0.80, 1.0, titanium,
    );
    // Vertical barrel breech block connecting hinge up to barrel & top strap
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.022, -0.102)),
        Vec3::new(0.028, 0.046, 0.016),
        Quat::IDENTITY,
        0.64, 0.94, dark_steel,
    );

    // Heavy machined octagonal barrel shroud + brutalist ceramic flank armor plates
    revolver_barrel.push_frustum(
        from_rec(Vec3::new(0.0, 0.034, -0.105)),
        from_rec(Vec3::new(0.0, 0.034, -0.468)),
        Vec3::new(0.032, 0.036, 0.0),
        Vec3::new(0.029, 0.033, 0.0),
        8, true, true, dark_steel,
    );
    // Sculpted matte-concrete side barrel shroud plates
    for sx in [-1.0f32, 1.0] {
        revolver_barrel.push_box_rot(
            from_rec(Vec3::new(sx * 0.028, 0.034, -0.270)),
            Vec3::new(0.008, 0.024, 0.145),
            Quat::IDENTITY,
            0.74, 1.0, ceramic_light,
        );
        // Subtle cyan electromagnetic rail-inductor flank vents near front barrel
        revolver_barrel.push_box_rot(
            from_rec(Vec3::new(sx * 0.035, 0.034, -0.355)),
            Vec3::new(0.003, 0.007, 0.042),
            Quat::IDENTITY,
            0.95, 1.0, cyan_glow,
        );
    }
    // Weathered CRIMSON STRIPE tactical band wrapping mid-barrel!
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.034, -0.228)),
        Vec3::new(0.038, 0.028, 0.022),
        Quat::IDENTITY,
        0.80, 1.0, crimson,
    );
    // Heavy machined muzzle crown & dark recessed bore port
    revolver_barrel.push_frustum(
        from_rec(Vec3::new(0.0, 0.034, -0.464)),
        from_rec(Vec3::new(0.0, 0.034, -0.482)),
        Vec3::new(0.027, 0.027, 0.0),
        Vec3::new(0.024, 0.024, 0.0),
        8, false, true, titanium,
    );
    revolver_barrel.push_frustum(
        from_rec(Vec3::new(0.0, 0.034, -0.478)),
        from_rec(Vec3::new(0.0, 0.034, -0.486)),
        Vec3::new(0.015, 0.015, 0.0),
        Vec3::new(0.015, 0.015, 0.0),
        8, false, true, seam_dark,
    );

    // Ventilated upper sight rib with 4 machined cooling bridge posts
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.082, -0.252)),
        Vec3::new(0.013, 0.007, 0.192),
        Quat::IDENTITY,
        0.74, 1.0, dark_steel,
    );
    for &pz in &[-0.125f32, -0.215, -0.305, -0.395] {
        revolver_barrel.push_box_rot(
            from_rec(Vec3::new(0.0, 0.072, pz)),
            Vec3::new(0.010, 0.007, 0.014),
            Quat::IDENTITY,
            0.55, 0.85, dark_steel,
        );
    }
    // Glowing CYAN FRONT BLADE SIGHT on armored ramp
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.095, -0.422)),
        Vec3::new(0.006, 0.012, 0.016),
        Quat::from_euler_yxz(0.0, -0.22, 0.0),
        0.75, 1.0, dark_steel,
    );
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, 0.100, -0.412)),
        Vec3::new(0.004, 0.009, 0.005),
        Quat::IDENTITY,
        1.0, 1.0, cyan_hot,
    );

    // Heavy underlug recoil compensator + brushed titanium extractor rod
    revolver_barrel.push_box_rot(
        from_rec(Vec3::new(0.0, -0.010, -0.275)),
        Vec3::new(0.020, 0.016, 0.148),
        Quat::IDENTITY,
        0.58, 0.88, dark_steel,
    );
    revolver_barrel.push_frustum(
        from_rec(Vec3::new(0.0, -0.012, -0.108)),
        from_rec(Vec3::new(0.0, -0.012, -0.388)),
        Vec3::new(0.009, 0.009, 0.0),
        Vec3::new(0.009, 0.009, 0.0),
        6, false, true, titanium,
    );

    // =========================================================================
    // 14. REVOLVER 6-SHOT FLUTED CYLINDER — Pivoted at its own center (0, 0, 0)
    // Mounts at (0.0, 0.012, -0.042) in receiver space, or at (0.0, 0.037, 0.053)
    // relative to barrel hinge during break-open reload!
    // =========================================================================
    let mut revolver_cylinder = RichMeshData::new();
    // 16-segment dark-titanium central cylinder drum core
    revolver_cylinder.push_frustum(
        Vec3::new(0.0, 0.0, -0.044),
        Vec3::new(0.0, 0.0, 0.044),
        Vec3::new(0.033, 0.033, 0.0),
        Vec3::new(0.033, 0.033, 0.0),
        16, true, true, dark_steel,
    );
    // Front & rear machined brass cylinder shoulder bands
    for sz in [-1.0f32, 1.0] {
        revolver_cylinder.push_frustum(
            Vec3::new(0.0, 0.0, sz * 0.036),
            Vec3::new(0.0, 0.0, sz * 0.043),
            Vec3::new(0.0385, 0.0385, 0.0),
            Vec3::new(0.0375, 0.0375, 0.0),
            12, false, true, brass,
        );
    }
    // 6 sculpted outer fluted titanium rib lobes + 6 recessed brass cartridge chambers with warm glow!
    for i in 0..6 {
        // Outer titanium flute rib ridge between chambers
        let rib_ang = ((i as f32 + 0.5) / 6.0) * TAU;
        let rx = rib_ang.cos() * 0.0275;
        let ry = rib_ang.sin() * 0.0275;
        revolver_cylinder.push_frustum(
            Vec3::new(rx, ry, -0.041),
            Vec3::new(rx, ry, 0.041),
            Vec3::new(0.0115, 0.0115, 0.0),
            Vec3::new(0.0115, 0.0115, 0.0),
            5, false, false, titanium,
        );

        // Recessed brass cartridge chamber at 60-degree intervals
        let ch_ang = (i as f32 / 6.0) * TAU;
        let cx = ch_ang.cos() * 0.0255;
        let cy = ch_ang.sin() * 0.0255;
        // Brass cartridge body with visible flared rear rim flange
        revolver_cylinder.push_frustum(
            Vec3::new(cx, cy, -0.045),
            Vec3::new(cx, cy, 0.048),
            Vec3::new(0.0102, 0.0102, 0.0),
            Vec3::new(0.0116, 0.0116, 0.0),
            6, true, true, brass,
        );
        // Subtle warm glowing primer / chamber charge cores visible front & rear!
        revolver_cylinder.push_diamond(
            Vec3::new(cx, cy, 0.049),
            Vec3::new(0.006, 0.006, 0.003),
            Quat::IDENTITY,
            chamber_warm,
        );
        revolver_cylinder.push_diamond(
            Vec3::new(cx, cy, -0.046),
            Vec3::new(0.0065, 0.0065, 0.003),
            Quat::IDENTITY,
            chamber_warm,
        );
    }
    // Central brushed titanium star extractor axle + 6-pointed rear star extractor prongs
    revolver_cylinder.push_frustum(
        Vec3::new(0.0, 0.0, -0.054),
        Vec3::new(0.0, 0.0, 0.056),
        Vec3::new(0.0085, 0.0085, 0.0),
        Vec3::new(0.0085, 0.0085, 0.0),
        6, true, true, titanium,
    );
    for i in 0..6 {
        let ang = ((i as f32 + 0.5) / 6.0) * TAU;
        revolver_cylinder.push_box_rot(
            Vec3::new(ang.cos() * 0.011, ang.sin() * 0.011, 0.047),
            Vec3::new(0.006, 0.003, 0.003),
            Quat::from_axis_angle(Vec3::Z, ang),
            0.80, 1.0, titanium,
        );
    }

    PlayerRigMeshes {
        pelvis,
        torso,
        head,
        left_upper_arm,
        left_forearm_gauntlet,
        right_upper_arm,
        right_forearm_hand,
        left_thigh,
        left_shin_boot,
        right_thigh,
        right_shin_boot,
        revolver_receiver,
        revolver_barrel,
        revolver_cylinder,
    }
}
