//! Local cosmetic reaction profiles, keyed to the victim of a specific death.
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Weapon {
    Unknown,
    Pistol,
    HeavyPistol,
    Smg,
    Rifle,
    HeavyRifle,
    Sniper,
    Awp,
    Shotgun,
    Knife,
    Other,
}

impl Weapon {
    pub(crate) fn gain(self) -> f32 {
        match self {
            Self::Pistol => 0.77,
            Self::HeavyPistol => 1.03,
            Self::Smg => 0.88,
            Self::Rifle => 1.17,
            Self::HeavyRifle => 1.28,
            Self::Sniper => 1.42,
            Self::Awp => 1.88,
            Self::Shotgun => 1.44,
            Self::Knife => 0.,
            Self::Unknown | Self::Other => 1.,
        }
    }
    pub(crate) fn ballistic(self) -> bool {
        !matches!(self, Self::Unknown | Self::Knife | Self::Other)
    }
}

fn weapon(name: &[u8]) -> Weapon {
    use Weapon::*;
    match name.strip_prefix(b"weapon_").unwrap_or(name) {
        b"awp" => Awp,
        b"ssg08" | b"scar20" | b"g3sg1" => Sniper,
        b"deagle" | b"revolver" => HeavyPistol,
        b"glock" | b"hkp2000" | b"usp_silencer" | b"usp_silencer_off" | b"p250" | b"fiveseven" | b"tec9" | b"cz75a"
        | b"elite" => Pistol,
        b"mac10" | b"mp9" | b"mp7" | b"mp5sd" | b"ump45" | b"bizon" | b"p90" => Smg,
        b"ak47" | b"m4a1" | b"m4a1_silencer" | b"m4a1_silencer_off" | b"famas" | b"galilar" | b"aug" | b"sg556" => Rifle,
        b"negev" | b"m249" => HeavyRifle,
        b"nova" | b"xm1014" | b"mag7" | b"sawedoff" => Shotgun,
        b"" => Unknown,
        b"bayonet" | b"knife" | b"knifegg" => Knife,
        n if n.starts_with(b"knife_") => Knife,
        _ => Other,
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Impact {
    victim: u32,
    attacker: u32,
    at: u64,
    pub weapon: Weapon,
    pub group: i32,
    pub direction: [f32; 3],
    finished: bool,
}

const WINDOW_MS: u64 = 500;
static EVENTS: Mutex<[Option<Impact>; 64]> = Mutex::new([None; 64]);

fn store(entries: &mut [Option<Impact>], mut impact: Impact) {
    let existing = entries.iter().position(|x| x.is_some_and(|v| v.victim == impact.victim));
    if let Some(old) = existing.and_then(|i| entries[i]) {
        if old.attacker == impact.attacker && old.at.abs_diff(impact.at) <= 220 {
            if impact.group == 0 {
                impact.group = old.group;
            } else if old.finished && old.group == 1 {
                impact.group = 1;
            }
            if impact.weapon == Weapon::Unknown {
                impact.weapon = old.weapon;
            } else if old.finished && old.weapon != Weapon::Unknown {
                impact.weapon = old.weapon;
            }
            if impact.direction == [0.; 3] {
                impact.direction = old.direction;
            }
            impact.finished |= old.finished;
        }
    }
    if let Some(i) = existing.or_else(|| entries.iter().enumerate().min_by_key(|(_, e)| e.map(|v| v.at)).map(|(i, _)| i)) {
        entries[i] = Some(impact);
    }
}

fn lookup(entries: &[Option<Impact>], victim: u32, born: u64, now: u64) -> Option<Impact> {
    entries.iter().flatten().find(|e| {
        e.victim == victim && e.at.abs_diff(born) <= WINDOW_MS && now.saturating_sub(e.at) <= WINDOW_MS
    }).copied()
}

pub(crate) fn find(victim: u32, born: u64, now: u64) -> Option<Impact> {
    EVENTS.lock().ok().and_then(|e| lookup(&*e, victim, born, now))
}

#[no_mangle]
pub unsafe extern "C" fn cycles_rig_record_impact(
    victim: u32, attacker: u32, now: u64, name: *const u8, size: usize,
    group: i32, direction: &[f32; 3], finished: bool,
) {
    if victim == 0 || victim == u32::MAX || name.is_null() || size > 64 {
        return;
    }
    let mut dir = *direction;
    if !dir.iter().all(|x| x.is_finite()) {
        dir = [0.; 3];
    }
    if let Ok(mut entries) = EVENTS.lock() {
        store(&mut *entries, Impact {
            victim, attacker, at: now, weapon: weapon(std::slice::from_raw_parts(name, size)),
            group: if (1..=7).contains(&group) { group } else { 0 },
            direction: dir, finished,
        });
    }
}

#[no_mangle]
pub extern "C" fn cycles_rig_forget_impact(victim: u32) {
    if let Ok(mut entries) = EVENTS.lock() {
        for e in &mut *entries {
            if victim == 0 || e.is_some_and(|v| v.victim == victim) { *e = None; }
        }
    }
}

#[test]
fn impact_lifetime_and_event_order() {
    let mut events = [None; 3];
    let hurt = Impact { victim: 0x101, attacker: 0x38, at: 100, weapon: weapon(b"glock"), group: 4, direction: [1., 0., 0.], finished: false };
    let death = Impact { at: 105, weapon: weapon(b"weapon_awp"), group: 0, finished: true, ..hurt };
    for order in [[hurt, death], [death, hurt]] {
        for e in order { store(&mut events, e); }
        let found = lookup(&events, 0x101, 101, 120).unwrap();
        assert_eq!((found.weapon, found.group), (Weapon::Awp, 4));
    }
    assert!(lookup(&events, 0x201, 101, 120).is_none());
    assert!(lookup(&events, 0x101, 800, 800).is_none());
    let elsewhere = Impact { attacker: 0x49, at: 110, group: 0, ..death };
    store(&mut events, elsewhere);
    assert_eq!(lookup(&events, 0x101, 110, 120).unwrap().group, 0);
    assert!(Weapon::Awp.gain() > 2. * Weapon::Pistol.gain());
}
