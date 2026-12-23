use slab_math::Rng;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum UpgradeId {
    HeavyRecoil,
    ThermiteCylinder,
    HydraulicOverdrive,
    SeismicSlabs,
    CyanReflex,
    DoubleTapRelay,
}

impl UpgradeId {
    pub const ALL: [UpgradeId; 6] = [
        Self::HeavyRecoil,
        Self::ThermiteCylinder,
        Self::HydraulicOverdrive,
        Self::SeismicSlabs,
        Self::CyanReflex,
        Self::DoubleTapRelay,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::HeavyRecoil => "HEAVY RECOIL",
            Self::ThermiteCylinder => "THERMITE CYL",
            Self::HydraulicOverdrive => "HYDRO KICK",
            Self::SeismicSlabs => "SEISMIC SLUG",
            Self::CyanReflex => "CYAN REFLEX",
            Self::DoubleTapRelay => "FAST CHAMBER",
        }
    }

    pub fn desc(self) -> &'static str {
        match self {
            Self::HeavyRecoil => "+45% JUMP BLAST",
            Self::ThermiteCylinder => "+60% THROW BOOM",
            Self::HydraulicOverdrive => "+50% KICK FORCE",
            Self::SeismicSlabs => "+55% SLAB DMG",
            Self::CyanReflex => "LONGER SLOW-MO",
            Self::DoubleTapRelay => "FASTER FIRE/RELOAD",
        }
    }
}

pub fn draft_upgrade_cards(rng: &mut Rng, _depth: u32) -> [UpgradeId; 3] {
    let mut pool = UpgradeId::ALL;
    for i in (1..pool.len()).rev() {
        let j = rng.range_i32(0, (i + 1) as i32) as usize;
        pool.swap(i, j);
    }
    [pool[0], pool[1], pool[2]]
}
