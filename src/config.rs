//! Manual editor snapshots. Only the menu's working copy is edited; Present
//! publishes it and advances REV when the caller returns edited=true.
use super::{
    animation, finishes, glove, grenades, players::Identity, sun, Roster, Section, Settings,
    AGENTS, FINISH_MODELS, FINISH_MODEL_ID, GLOVES, KNIVES, RECIPES, REV, ROSTER, SETTINGS, SLOTS,
    WEAPONS,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{atomic::Ordering, Mutex},
};

const LIMIT: u64 = 4 << 20;
const INVALID: i32 = -2;
const IO: i32 = -1;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq)]
enum Owner {
    Steam(u64),
    Bot(usize, Vec<u8>),
}

impl Owner {
    fn identity(&self) -> Option<Identity> {
        match self {
            Self::Steam(id) if *id != 0 => Some(Identity::Steam(*id)),
            Self::Bot(slot, name)
                if (1..SLOTS).contains(slot) && name.first().is_some_and(|&b| b != 0) =>
            {
                Some(Identity::Bot(*slot, name.as_slice().try_into().ok()?))
            }
            _ => None,
        }
    }

    fn slot(&self, roster: &Roster) -> Option<usize> {
        let id = self.identity()?;
        roster.ids.iter().position(|v| *v == Some(id))
    }
}

impl From<Identity> for Owner {
    fn from(id: Identity) -> Self {
        match id {
            Identity::Steam(v) => Self::Steam(v),
            Identity::Bot(slot, name) => Self::Bot(slot, name.to_vec()),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
struct Skins {
    #[serde(default,skip_serializing_if="Option::is_none")]
    death_clip: Option<i32>,
    agent: i32,
    knife: i32,
    glove: i32,
    finishes: Vec<(u16, u16, f32)>,
    paints: Vec<(usize, u32, f32)>,
}

impl Skins {
    fn capture(s: &Settings, slot: usize) -> Self {
        Self {
            agent: s.agents[slot],
            death_clip: (s.death_clips[slot]>=0).then_some(s.death_clips[slot]),
            knife: s.knives[slot],
            glove: if slot == 0 {
                s.glove
            } else {
                s.personal_glove[slot]
            },
            finishes: s.finishes.0[slot]
                .iter()
                .filter(|e| e.id != 0)
                .map(|e| (e.id, e.seed, e.wear))
                .collect(),
            paints: s.glove_paints[slot]
                .iter()
                .enumerate()
                .filter(|(_, p)| **p != glove::DEFAULT)
                .map(|(i, p)| (i, p.seed, p.wear))
                .collect(),
        }
    }

    fn valid(&self) -> bool {
        let mut models = [false; FINISH_MODELS.len()];
        let mut gloves = [false; GLOVES.len()];
        (self.agent as usize) < AGENTS.len()
            && self.death_clip.is_none_or(|id|(0..=super::rigid_ragdoll::MAX_CLIP).contains(&id))
            && (self.knife as usize) < KNIVES.len()
            && (self.glove as usize) < GLOVES.len()
            && self.finishes.iter().all(|&(id, seed, wear)| {
                let i = (id as usize).wrapping_sub(1);
                i < RECIPES.len()
                    && !std::mem::replace(&mut models[FINISH_MODEL_ID[i]], true)
                    && seed <= 1000
                    && (RECIPES[i].1..=RECIPES[i].2).contains(&wear)
            })
            && self.paints.iter().all(|&(i, seed, wear)| {
                i < gloves.len()
                    && !std::mem::replace(&mut gloves[i], true)
                    && seed <= 1000
                    && (0.0..=1.0).contains(&wear)
            })
    }

    fn apply(&self, s: &mut Settings, slot: usize) {
        s.agents[slot] = self.agent;
        s.death_clips[slot]=self.death_clip.unwrap_or(-1);
        s.knives[slot] = self.knife;
        if slot == 0 {
            s.glove = self.glove
        } else {
            s.personal_glove[slot] = self.glove
        }
        for &(id, seed, wear) in &self.finishes {
            s.finishes.0[slot][FINISH_MODEL_ID[id as usize - 1]] =
                finishes::Entry { id, seed, wear };
        }
        for &(i, seed, wear) in &self.paints {
            s.glove_paints[slot][i] = glove::Params { seed, wear };
        }
    }
}

// Indices are only meaningful with the exact ordered asset tables.
fn catalog() -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    let mut add = |bytes: &[u8]| {
        for b in bytes.iter().chain([0].iter()) {
            hash = (hash ^ u64::from(*b)).wrapping_mul(1099511628211);
        }
    };
    for r in RECIPES {
        add(&r.3.to_le_bytes());
    }
    for r in AGENTS.iter().chain(KNIVES) {
        add(r.1.as_bytes());
    }
    for r in GLOVES {
        add(r.0.as_bytes());
    }
    for w in WEAPONS {
        add(w.as_bytes());
    }
    hash
}

type Personal = Vec<(Owner, Skins)>;
static PENDING: Mutex<Personal> = Mutex::new(Vec::new());

#[derive(Serialize, Deserialize)]
struct Snapshot {
    #[serde(default)]
    lights:Vec<super::scene_lights::Light>,
    #[serde(default)]
    shake:super::shake::Shake,
    #[serde(default)]
    lens:super::mvm::Lens,
    #[serde(default)]
    fish:super::fisheye::Fish,
    version: u32,
    catalog: u64,
    sections: [Section; 7],
    sun: sun::Sun,
    physics: u32,
    #[serde(default)]
    ragdoll_seed: i32,
    #[serde(default)]
    death:super::rigid_ragdoll::Tuning,
    #[serde(default)]
    enhanced:super::enhanced::Enhanced,
    sway: u32,
    enabled: u32,
    global: i32,
    weapons: Vec<[i32; 5]>,
    grenades: grenades::Profile,
    all: Skins,
    personal: Personal,
    target: Option<Owner>,
}

impl Snapshot {
    fn capture(s: &Settings, roster: &Roster, pending: &Personal) -> Option<Self> {
        let mut personal = pending.clone();
        for slot in 1..SLOTS {
            let row = Skins::capture(s, slot);
            if row != Skins::default() {
                personal.push((roster.ids[slot]?.into(), row));
            }
        }
        Some(Self {
            lights:super::scene_lights::snapshot(),
            shake:s.shake,
            lens:s.lens,
            fish:s.fish,
            version: 1,
            catalog: catalog(),
            sections: s.sections,
            sun: s.sun,
            physics: s.physics,
            ragdoll_seed: s.ragdoll_seed,
            death:s.death,
            enhanced:s.enhanced,
            sway: s.sway,
            enabled: s.animation.enabled,
            global: s.animation.global,
            weapons: s.animation.weapons.to_vec(),
            grenades: s.animation.grenades,
            all: Skins::capture(s, 0),
            personal,
            target: roster.ids.get(s.target as usize)?.map(Owner::from),
        })
    }

    fn valid(&self) -> bool {
        let g = self.grenades;
        let l = self.sun;
        let unit = |x: f32| (0.0..=1.0).contains(&x);
        let banks = animation::BANKS.len() as i32;
        self.version == 1
            && self.catalog == catalog()
            && self
                .sections
                .iter()
                .all(|r| r.flags <= 1 && r.material == 0 && r.color.into_iter().all(unit))
            && l.flags <= 7
            && l.color.into_iter().all(unit)
            && (0.0..=5.0).contains(&l.brightness)
            && l.dir.iter().all(|x| (-1.0..=1.0).contains(x))
            && (0.0..=90.0).contains(&l.speed)
            && (0.0..=180.0).contains(&l.yaw)
            && (0.0..=45.0).contains(&l.pitch)
            && self.physics <= 1
            && (0..=9999).contains(&self.ragdoll_seed)
            && self.death.valid()
            && super::scene_lights::valid_scene(&self.lights)
            && self.enhanced.valid()
            && self.sway <= 1
            && self.shake.valid()
            && self.lens.valid()
            && self.fish.valid()
            && self.enabled <= 1
            && (0..banks).contains(&self.global)
            && self.weapons.len() == WEAPONS.len()
            && self
                .weapons
                .iter()
                .flatten()
                .all(|v| (-1..banks).contains(v))
            && g.enabled <= 1
            && (0..=1).contains(&g.pull)
            && [g.over, g.middle, g.under]
                .iter()
                .all(|v| (0..=2).contains(v))
            && self.target.as_ref().is_none_or(|o| o.identity().is_some())
            && self.all.valid()
            && self.all.death_clip.is_none()
            && self.personal.len() < SLOTS
            && self.personal.iter().enumerate().all(|(i, (owner, row))| {
                owner.identity().is_some()
                    && row.valid()
                    && !self.personal[..i].iter().any(|(o, _)| o == owner)
            })
    }

    fn restore(self, s: &mut Settings, roster: &Roster, pending: &mut Personal) -> Result<(), i32> {
        if !self.valid() {
            return Err(INVALID);
        }
        s.sections = self.sections;
        s.sun = self.sun;
        s.physics = self.physics;
        s.ragdoll_seed = self.ragdoll_seed;
        s.death=self.death;
        super::scene_lights::restore_scene(self.lights);
        s.enhanced=self.enhanced;
        s.sway = self.sway;
        s.shake=self.shake;
        s.lens=self.lens;
        s.fish=self.fish;
        s.animation.enabled = self.enabled;
        s.animation.global = self.global;
        s.animation.weapons.copy_from_slice(&self.weapons);
        s.animation.grenades = self.grenades;
        s.target = self.target.and_then(|o| o.slot(roster)).unwrap_or(0) as i32;
        s.agents.fill(0);
        s.death_target=0;
        s.death_clips.fill(-1);
        s.knives.fill(0);
        s.personal_glove.fill(0);
        for row in &mut s.finishes.0 {
            row.fill(finishes::Entry::EMPTY);
        }
        for row in &mut s.glove_paints {
            row.fill(glove::DEFAULT);
        }
        self.all.apply(s, 0);
        *pending = self.personal;
        resolve(s, roster, pending);
        Ok(())
    }
}

fn resolve(s: &mut Settings, roster: &Roster, pending: &mut Personal) -> bool {
    let before = pending.len();
    pending.retain(|(owner, row)| {
        let Some(slot) = owner.slot(roster) else {
            return true;
        };
        row.apply(s, slot);
        false
    });
    before != pending.len()
}

pub(super) fn clear_pending() {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub(super) fn resolve_pending() {
    let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
    if pending.is_empty() {
        return;
    }
    let mut s = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    let roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
    if resolve(&mut s, &roster, &mut pending) {
        REV.fetch_add(1, Ordering::AcqRel);
    }
}

fn path() -> Result<PathBuf, i32> {
    let root = PathBuf::from(std::env::var_os("APPDATA").ok_or(IO)?);
    if !root.is_absolute() {
        return Err(IO);
    }
    Ok(root.join("cycles_demo").join("settings.json"))
}

fn save(file: &Path, snapshot: &Snapshot) -> Result<(), i32> {
    if !snapshot.valid() {
        return Err(INVALID);
    }
    let bytes = serde_json::to_vec(snapshot).map_err(|_| INVALID)?;
    if bytes.len() as u64 > LIMIT {
        return Err(INVALID);
    }
    fs::create_dir_all(file.parent().ok_or(IO)?).map_err(|_| IO)?;
    let temp = file.with_extension(format!("{}.tmp", std::process::id()));
    let mut writer = fs::File::create_new(&temp).map_err(|_| IO)?;
    let result = writer.write_all(&bytes).and_then(|_| writer.sync_all());
    drop(writer);
    result.and_then(|_| fs::rename(&temp, file)).map_err(|_| {
        let _ = fs::remove_file(&temp);
        IO
    })
}

fn load(file: &Path) -> Result<Snapshot, i32> {
    let reader = fs::File::open(file).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            0
        } else {
            IO
        }
    })?;
    let mut bytes = Vec::new();
    reader
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| IO)?;
    if bytes.len() as u64 > LIMIT {
        return Err(INVALID);
    }
    serde_json::from_slice(&bytes).map_err(|_| INVALID)
}

#[no_mangle]
pub unsafe extern "C" fn CyclesDemoConfigSaveV1(s: *const Settings) -> i32 {
    let Some(s) = s.as_ref() else { return INVALID };
    let snapshot = {
        let pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
        let roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
        Snapshot::capture(s, &roster, &pending)
    };
    snapshot
        .ok_or(INVALID)
        .and_then(|v| save(&path()?, &v))
        .map_or_else(|e| e, |_| 1)
}

#[no_mangle]
pub unsafe extern "C" fn CyclesDemoConfigLoadV1(s: *mut Settings) -> i32 {
    let Some(s) = s.as_mut() else { return INVALID };
    path()
        .and_then(|p| load(&p))
        .and_then(|v| {
            let mut pending = PENDING.lock().unwrap_or_else(|e| e.into_inner());
            let roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
            v.restore(s, &roster, &mut pending)
        })
        .map_or_else(|e| e, |_| 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::EMPTY;

    fn roster(slot: usize, steam: u64) -> Roster {
        let mut r = Roster::new();
        let mut players = [EMPTY; SLOTS];
        players[slot].steam = steam;
        players[slot].name[0] = b'A';
        r.update(&players);
        r
    }

    #[test]
    fn manual_snapshot_replaces_and_remaps() {
        let path = PathBuf::from("target").join(format!("config-test-{}.json", std::process::id()));
        assert_eq!(load(&path).err(), Some(0));
        let mut s = *SETTINGS.lock().unwrap();
        let steam = 76561198987654321;
        let r = roster(4, steam);
        save(&path, &Snapshot::capture(&s, &r, &vec![]).unwrap()).unwrap();
        s.sections[6].flags = 1;
        s.sections[6].color = [0.2, 0.3, 0.4, 1.0];
        s.sun.flags = 7;
        s.sway = 1;
        s.physics = 1;
        s.ragdoll_seed = 471;
        s.fish.enabled=1;s.fish.circular=1;s.fish.zoom=1.5;
        s.death.mode=1;
        s.death.clip=3;
        s.death.blend_out_fraction=0.28;
        s.enhanced.flags=1023;
        s.enhanced.packs=[1,2,0,2,1,0];
        s.enhanced.density=0.73;
        s.enhanced.he[1]=14500.;
        s.animation.weapons[0][3] = 2;
        s.animation.grenades.enabled = 1;
        s.target = 4;
        s.finishes.set(0, 0);
        s.finishes.set(4, 1);
        s.finishes.0[4][FINISH_MODEL_ID[1]].seed = 997;
        s.agents[4] = 1;
        s.death_clips[4]=9;
        s.knives[4] = 1;
        s.glove = 1;
        s.personal_glove[4] = 2;
        s.glove_paints[4][2] = glove::Params {
            seed: 777,
            wear: 0.15267,
        };
        let personal = Skins::capture(&s, 4);
        let all = Skins::capture(&s, 0);
        save(&path, &Snapshot::capture(&s, &r, &vec![]).unwrap()).unwrap();
        let mut pending = vec![];
        let mut out = *SETTINGS.lock().unwrap();
        out.knives[4] = 1;
        load(&path)
            .unwrap()
            .restore(&mut out, &roster(12, steam), &mut pending)
            .unwrap();
        assert!(out.sections == s.sections && out.sun == s.sun && out.animation == s.animation);
        assert_eq!((out.physics, out.sway, out.target), (1, 1, 12));
        assert_eq!(out.ragdoll_seed,471);
        assert!(out.fish==s.fish);
        assert_eq!(out.death,s.death);
        assert_eq!((out.death_clips[4],out.death_clips[12]),(-1,9));
        let mut bad=load(&path).unwrap();
        bad.death.clip=super::super::rigid_ragdoll::MAX_CLIP+1;
        assert!(bad.restore(&mut out,&roster(12,steam),&mut pending).is_err());
        assert_eq!(out.enhanced,s.enhanced);
        let mut old=serde_json::to_value(load(&path).unwrap()).unwrap();
        let death=old["death"].as_object_mut().unwrap();
        let value=death.remove("blend_out_fraction").unwrap();
        death.insert("blend_out".into(),value);
        assert_eq!(serde_json::from_value::<Snapshot>(old.clone()).unwrap().death,s.death);
        old.as_object_mut().unwrap().remove("ragdoll_seed");
        old.as_object_mut().unwrap().remove("death");
        old.as_object_mut().unwrap().remove("enhanced");
        old.as_object_mut().unwrap().remove("fish");
        let old=serde_json::from_value::<Snapshot>(old).unwrap();
        assert_eq!(old.fish.enabled,0);
        assert_eq!(old.ragdoll_seed,0);
        assert_eq!(old.death,super::super::rigid_ragdoll::Tuning::DEFAULT);
        assert_eq!(old.enhanced,super::super::enhanced::DEFAULT);
        assert!(Skins::capture(&out, 0) == all && Skins::capture(&out, 12) == personal);
        assert!(Skins::capture(&out, 4) == Skins::default());
        assert!(pending.is_empty());
        fs::write(&path, b"{").unwrap();
        assert_eq!(load(&path).err(), Some(INVALID));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn delayed_bot_requires_native_slot_and_name() {
        let mut s = *SETTINGS.lock().unwrap();
        s.agents[1] = 1;
        s.death_clips[1]=0;
        let snap = Snapshot::capture(&s, &roster(1, 0), &vec![]).unwrap();
        let mut pending = vec![];
        snap.restore(&mut s, &roster(1, 123), &mut pending).unwrap();
        assert_eq!(s.agents[1], 0);
        assert!(!resolve(&mut s, &roster(2, 0), &mut pending));
        let mut r = roster(1, 123);
        let mut rows = [EMPTY; SLOTS];
        rows[1].name[0] = b'B';
        r.update(&rows);
        assert!(!resolve(&mut s, &r, &mut pending));
        rows[1].name[0] = b'A';
        let slot = r.update(&rows)[1] as usize;
        assert!(resolve(&mut s, &r, &mut pending));
        assert_eq!(s.agents[slot], 1);
        assert_eq!(s.death_clips[slot],0);
        assert!(pending.is_empty());
    }

    #[test]
    fn invalid_load_is_transactional() {
        let mut s = *SETTINGS.lock().unwrap();
        let before = s;
        let r = roster(3, 22);
        let mut pending = vec![(Owner::Steam(44), Skins::default())];
        for i in 0..9 {
            let mut snap = Snapshot::capture(&s, &r, &pending).unwrap();
            snap.physics = 1;
            match i {
                0 => snap.version += 1,
                1 => snap.catalog ^= 1,
                2 => snap.all.finishes.push((0, 0, 0.0)),
                3 => snap.personal[0].1.paints.push((1, 1001, 0.0)),
                4 => snap.weapons[0][0] = 9,
                5 => snap.personal.push(snap.personal[0].clone()),
                6 => snap.enhanced.packs[5]=2,
                7 => snap.enhanced.distance=-200.,
                _ => snap.sun.pitch = f32::NAN,
            }
            assert_eq!(snap.restore(&mut s, &r, &mut pending), Err(INVALID));
            assert!(s == before && pending == vec![(Owner::Steam(44), Skins::default())]);
        }
    }
}
