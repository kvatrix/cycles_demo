//! Skin library. Only presentation and texture lifetime belong to the native menu.
use crate::{finishes::Entry, Settings, CATALOG, FINISH_MODELS, FINISH_MODEL_ID, KNIVES, RECIPES};
use crate::{glove, AGENTS, GLOVES, GLOVE_FAMILIES, GLOVE_START};
use std::sync::{LazyLock, Mutex};
const HANDS: usize = FINISH_MODELS.len();
const PEOPLE: usize = HANDS + GLOVE_FAMILIES.len();
fn own_glove(s: &Settings, t: usize) -> i32 {
    if t == 0 {
        s.glove
    } else {
        s.personal_glove[t]
    }
}
fn family(m: usize) -> std::ops::Range<usize> {
    let f = m - HANDS;
    GLOVE_START[f]..GLOVE_START[f + 1]
}

struct Model {
    name: &'static str,
    knife: i32,
    finishes: Vec<usize>,
}

fn display_name(code: &'static str) -> &'static str {
    match code {
        "AK47" => "AK-47",
        "DEAGLE" => "Desert Eagle",
        "GLOCK18" => "Glock-18",
        "M4A1_SILENCER" => "M4A1-S",
        "USP_SILENCER" => "USP-S",
        "MP5SD" => "MP5-SD",
        "SG556" => "SG 553",
        "BIZON" => "PP-Bizon",
        "CZ75A" => "CZ75-Auto",
        "ELITE" => "Dual Berettas",
        "FIVESEVEN" => "Five-SeveN",
        "GALILAR" => "Galil AR",
        "HKP2000" => "P2000",
        "MAC10" => "MAC-10",
        "MAG7" => "MAG-7",
        "NEGEV" => "Negev",
        "NOVA" => "Nova",
        "REVOLVER" => "R8 Revolver",
        "SAWEDOFF" => "Sawed-Off",
        "SCAR20" => "SCAR-20",
        "SSG08" => "SSG 08",
        "TEC9" => "Tec-9",
        "UMP45" => "UMP-45",
        _ => code,
    }
}

static MODELS: LazyLock<Vec<Model>> = LazyLock::new(|| {
    FINISH_MODELS
        .iter()
        .enumerate()
        .map(|(model, path)| {
            let mut finishes: Vec<_> = FINISH_MODEL_ID
                .iter()
                .enumerate()
                .filter_map(|(i, &m)| (m == model).then_some(i))
                .collect();
            finishes.sort_by_cached_key(|&i| CATALOG[i].1.to_lowercase());
            let knife = KNIVES.iter().position(|k| k.1 == *path).unwrap_or(0);
            let name = if knife != 0 {
                KNIVES[knife].0
            } else {
                display_name(CATALOG[finishes[0]].0)
            };
            Model {
                name,
                knife: knife as i32,
                finishes,
            }
        })
        .collect()
});

#[repr(C)]
pub struct Browser {
    target: i32,
    model: i32,
    category: i32,
    query: [u8; 96],
    seed: f32,
    wear: f32,
    editing: u16,
}
impl Browser {
    const fn new(target: i32) -> Self {
        Self {
            target,
            model: -1,
            category: 0,
            query: [0; 96],
            seed: 0.,
            wear: 0.,
            editing: 0,
        }
    }
    fn select(&mut self, model: i32) {
        self.model = model;
        self.query.fill(0);
        self.editing = 0;
    }
    fn action(&mut self, s: &mut Settings, action: i32, value: i32) -> bool {
        let t = self.target as usize;
        if t >= s.knives.len() || s.target != self.target {
            return false;
        }
        match action {
            0 => {
                self.category = value.clamp(0, 5);
                self.select(-1);
                return false;
            }
            1 => {
                if (0..PEOPLE as i32).contains(&value) {
                    self.select(value)
                }
                return false;
            }
            2 => {
                self.select(-1);
                return false;
            }
            3 => {
                s.knives[t] = 0;
                return true;
            }
            10 if value == 0 || (PEOPLE..PEOPLE + AGENTS.len() - 1).contains(&(value as usize)) => {
                s.agents[t] = if value == 0 {
                    0
                } else {
                    value - PEOPLE as i32 + 1
                };
                return true;
            }
            _ => {}
        }
        let m = self.model as usize;
        if (HANDS..PEOPLE).contains(&m) {
            let own = own_glove(s, t) as usize;
            let in_family = family(m).contains(&own);
            let choice = match action {
                4 if family(m).contains(&(value as usize)) => value,
                5 if in_family => 0,
                9 if t != 0 && own == 0 && family(m).contains(&(s.glove as usize)) => {
                    let id = s.glove as usize;
                    s.glove_paints[t][id] = s.glove_paints[0][id];
                    s.glove
                }
                6 | 8 if in_family && glove::CyclesDemoGlovePaintableV1(own) => {
                    let p = &mut s.glove_paints[t][own];
                    if action == 6 {
                        *p = glove::DEFAULT
                    } else if self.editing == own as u16
                        && self.seed.is_finite()
                        && self.wear.is_finite()
                    {
                        p.seed = self.seed.round().clamp(0., 1000.) as u32;
                        p.wear = self.wear.clamp(0., 1.);
                    } else {
                        return false;
                    }
                    own as i32
                }
                _ => return false,
            };
            if t == 0 {
                s.glove = choice
            } else {
                s.personal_glove[t] = choice
            }
            self.editing = 0;
            return true;
        }
        let Some(model) = MODELS.get(m) else {
            return false;
        };
        let e = &mut s.finishes.0[t][m];
        match action {
            4 if FINISH_MODEL_ID.get(value as usize) == Some(&m) => {
                if model.knife > 0 {
                    s.knives[t] = model.knife
                }
                if e.id as i32 != value + 1 {
                    *e = Entry::preset(value as usize)
                }
            }
            5 => *e = Entry::EMPTY,
            6 if e.id > 0 => *e = Entry::preset(usize::from(e.id) - 1),
            7 if model.knife > 0 => s.knives[t] = model.knife,
            8 if e.id != 0
                && e.id == self.editing
                && self.seed.is_finite()
                && self.wear.is_finite() =>
            {
                let (_, lo, hi, _) = RECIPES[usize::from(e.id) - 1];
                e.seed = self.seed.round().clamp(0., 1000.) as u16;
                e.wear = self.wear.clamp(lo, hi);
            }
            9 if t != 0 && e.id == 0 && s.finishes.0[0][m].id > 0 => {
                s.finishes.0[t][m] = s.finishes.0[0][m];
                if model.knife > 0 {
                    s.knives[t] = model.knife
                }
            }
            _ => return false,
        }
        self.editing = 0;
        true
    }
}

static BROWSER: Mutex<Browser> = Mutex::new(Browser::new(-1));
extern "C" {
    fn demo_skin_panel(s: *mut Settings, b: *mut Browser, player: *const i8) -> bool;
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoSkinPanelV1(s: &mut Settings, player: *const i8) -> bool {
    let mut b = BROWSER.lock().unwrap();
    if b.target != s.target {
        *b = Browser::new(s.target)
    }
    demo_skin_panel(s, &mut *b, player)
}
#[no_mangle]
pub extern "C" fn CyclesDemoSkinActionV1(
    b: &mut Browser,
    s: &mut Settings,
    action: i32,
    value: i32,
) -> bool {
    b.action(s, action, value)
}

#[repr(C)]
pub struct Tile {
    model: i32,
    kit: i32,
    knife: i32,
    count: i32,
    name: [u8; 128],
}
fn tile(m: usize, kit: i32) -> Tile {
    let (label, knife, count) = if m >= PEOPLE {
        (AGENTS[m - PEOPLE + 1].0, 0, 0)
    } else if m >= HANDS {
        (GLOVE_FAMILIES[m - HANDS], 0, family(m).len())
    } else {
        let v = &MODELS[m];
        (v.name, v.knife, v.finishes.len())
    };
    let mut name = [0; 128];
    let n = label.len().min(name.len() - 1);
    name[..n].copy_from_slice(&label.as_bytes()[..n]);
    Tile {
        model: m as i32,
        kit,
        knife,
        count: count as i32,
        name,
    }
}
fn key(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoSkinRowsV1(
    b: &Browser,
    s: &Settings,
    assigned: bool,
    out: *mut Tile,
    cap: usize,
) -> usize {
    let Some(entries) = s.finishes.0.get(b.target as usize) else {
        return 0;
    };
    let len = b
        .query
        .iter()
        .position(|&x| x == 0)
        .unwrap_or(b.query.len());
    let q = if assigned {
        String::new()
    } else {
        key(&String::from_utf8_lossy(&b.query[..len]))
    };
    let matches = |v: &str| q.is_empty() || key(v).contains(&q);
    let mut n = 0;
    if !assigned && b.model >= 0 {
        let m = b.model as usize;
        if (HANDS..PEOPLE).contains(&m) {
            for id in family(m)
                .filter(|&i| matches(GLOVES[i].0.split_once(" / ").unwrap().1))
                .take(cap)
            {
                out.add(n).write(tile(m, id as i32));
                n += 1;
            }
            return n;
        }
        for &i in &MODELS[m].finishes {
            if n == cap {
                break;
            }
            if matches(CATALOG[i].1) {
                out.add(n).write(tile(m, i as i32));
                n += 1;
            }
        }
    } else {
        let mut visible: Vec<_> = MODELS
            .iter()
            .enumerate()
            .filter(|&(m, v)| {
                let own = entries[m].id != 0;
                if assigned {
                    return own;
                }
                let show = match b.category {
                    1 => v.knife == 0,
                    2 => v.knife > 0,
                    3 => own,
                    4 | 5 => false,
                    _ => true,
                };
                show && (matches(v.name) || matches(CATALOG[v.finishes[0]].0))
            })
            .collect();
        visible.sort_by_key(|(_, v)| (v.knife > 0, v.name));
        for (m, _) in visible.into_iter().take(cap) {
            out.add(n).write(tile(m, i32::from(entries[m].id) - 1));
            n += 1;
        }
        let t = b.target as usize;
        let only = assigned || b.category == 3;
        if only || matches!(b.category, 0 | 4) {
            let id = own_glove(s, t);
            for (f, name) in GLOVE_FAMILIES.iter().enumerate() {
                let m = HANDS + f;
                let selected = family(m).contains(&(id as usize));
                if n < cap && (!only || selected) && (matches(name) || matches("Gloves")) {
                    out.add(n).write(tile(m, if selected { id } else { -1 }));
                    n += 1;
                }
            }
        }
        if only || matches!(b.category, 0 | 5) {
            let id = s.agents[t];
            for (i, (name, _)) in AGENTS.iter().enumerate().skip(1) {
                let selected = id == i as i32;
                if n < cap && (!only || selected) && (matches(name) || matches("Agents")) {
                    out.add(n)
                        .write(tile(PEOPLE + i - 1, if selected { id } else { -1 }));
                    n += 1;
                }
            }
        }
    }
    n
}
#[no_mangle]
pub extern "C" fn CyclesDemoSkinDetailV1(
    b: &mut Browser,
    s: &Settings,
    out: &mut Tile,
    active: bool,
) {
    let m = b.model as usize;
    let t = b.target as usize;
    if (HANDS..PEOPLE).contains(&m) {
        let id = glove::desired(s, t) as usize;
        let selected = family(m).contains(&id);
        *out = tile(m, if selected { id as i32 } else { -1 });
        if selected && (!active || b.editing != id as u16) {
            let p = s.glove_paints[if own_glove(s, t) == 0 { 0 } else { t }][id];
            b.editing = id as u16;
            b.seed = p.seed as f32;
            b.wear = p.wear;
        }
        return;
    }
    let e = s.finishes.entry(t, m);
    *out = tile(m, i32::from(e.id) - 1);
    if !active || b.editing != e.id {
        b.editing = e.id;
        b.seed = e.seed as f32;
        b.wear = e.wear;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gloves_and_agents_follow_player_and_inherit_independently() {
        let mut s = *crate::SETTINGS.lock().unwrap();
        s.target = 3;
        s.glove = 21;
        s.agents[0] = 1;
        s.glove_paints[0][21].seed = 521;
        let mut b = Browser::new(3);
        b.action(&mut s, 1, (HANDS + 3) as i32);
        let mut info = tile(0, -1);
        CyclesDemoSkinDetailV1(&mut b, &s, &mut info, false);
        assert_eq!((info.kit, b.seed), (21, 521.));
        assert!(!b.action(&mut s, 4, 72));
        assert!(b.action(&mut s, 9, 0));
        CyclesDemoSkinDetailV1(&mut b, &s, &mut info, false);
        b.seed = 733.;
        b.wear = 0.43;
        assert!(b.action(&mut s, 8, 0));
        assert!(b.action(&mut s, 10, PEOPLE as i32 + 1));
        assert_eq!(
            (s.agents[0], s.agents[3], s.glove_paints[0][21].seed),
            (1, 2, 521)
        );
        b.action(&mut s, 4, 23);
        b.action(&mut s, 4, 21);
        CyclesDemoSkinDetailV1(&mut b, &s, &mut info, false);
        assert_eq!((b.seed, b.wear), (733., 0.43));
        assert!(b.action(&mut s, 5, 0));
        assert_eq!((s.personal_glove[3], s.agents[3]), (0, 2));
        assert!(b.action(&mut s, 10, 0));
        assert_eq!(s.agents[3], 0);
        b.action(&mut s, 1, (PEOPLE - 1) as i32);
        assert!(b.action(&mut s, 4, 72));
        CyclesDemoSkinDetailV1(&mut b, &s, &mut info, false);
        assert!(!b.action(&mut s, 8, 0));
    }
    #[cfg(offline_ui)]
    #[test]
    #[ignore = "set CYCLES_OFFLINE_UI and run only this test"]
    fn offline_gallery() {
        extern "C" {
            fn fixture_start(w: i32, h: i32) -> bool;
            fn fixture_frame(s: &mut Settings, x: f32, y: f32, down: bool);
            fn fixture_pixels(p: *mut u8) -> bool;
            fn fixture_stop();
        }
        let mut s = *crate::SETTINGS.lock().unwrap();
        let root = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_owned();
        let mut files=vec!["skins.png".into(), "gloves.png".into(), "agents.png".into()];
        for file in std::fs::read_dir("dist/assets/editor/deaths").unwrap(){
            files.push(std::path::Path::new("deaths").join(file.unwrap().file_name()));
        }
        for file in &files {
            let art = root.join("assets/editor").join(file);
            std::fs::create_dir_all(art.parent().unwrap()).unwrap();
            if !art.exists() {
                std::fs::hard_link(std::path::Path::new("dist/assets/editor").join(file), art)
                    .unwrap()
            }
        }
        let (w, h) = (1280, 720);
        let tmp = root.join(format!("fixture-{}", std::process::id()));
        std::fs::create_dir(&tmp).unwrap();
        std::env::set_var("APPDATA", &tmp);
        unsafe {
            assert!(fixture_start(w, h));
            let mut pixels = vec![0u8; (w * h * 4) as usize];
            for (name, x, y) in [
                ("panel", 0, 0),
                ("models", 520, 186),
                ("finishes", 270, 195),
                ("detail", 270, 195),
                ("seed", 1020, 316),
                ("wear", 980, 346),
                ("assigned", 1044, 76),
                ("reopen", 510, 232),
                ("close", 1044, 76),
                ("gloves", 710, 186),
                ("hydra", 810, 195),
                ("pair", 270, 195),
                ("seed", 1020, 316),
                ("wear", 980, 346),
                ("close", 1044, 76),
                ("glove-edit", 820, 232),
                ("close", 1044, 76),
                ("agents", 925, 186),
                ("mae", 450, 215),
                ("cards", 1044, 76),
                ("agent-edit", 510, 290),
                ("agent-reset", 260, 148),
                ("select-again", 450, 215),
                ("close", 1044, 76),
                ("visuals",300,140),
                ("physics",455,104),
                ("ragdoll-seed",993,131),
                ("type-list",840,157),
                ("baked-mode",800,205),
                ("clip-list",840,212),
                ("baked-ragdoll",950,153),
                ("enhanced",300,250),
                ("master",449,103),
                ("night",450,156),
                ("particles",760,156),
                ("settings", 300, 320),
                ("save", 550, 235),
                ("load", 890, 235),
            ] {
                for down in [false, false, x > 0, false, false, false] {
                    fixture_frame(&mut s, x as f32, y as f32, down);
                }
                if name == "reopen" {
                    let b = BROWSER.lock().unwrap();
                    assert_eq!(b.model, 0);
                    assert!(b.seed > 400. && b.wear > 0.1, "{} {}", b.seed, b.wear);
                }
                if name == "glove-edit" {
                    let b = BROWSER.lock().unwrap();
                    assert_eq!((b.model, s.glove), ((HANDS + 3) as i32, 21));
                    assert!(b.seed > 400. && b.wear > 0.1);
                }
                if name == "agent-edit" {
                    assert_eq!(BROWSER.lock().unwrap().category, 5);
                    assert_eq!(s.agents[0], 2);
                }
                if name == "agent-reset" {
                    assert_eq!(s.agents[0], 0);
                }
                if name=="physics"{assert_eq!(s.physics,1);}
                if name=="baked-mode"{assert_eq!(s.death.mode,1);}
                if name=="baked-ragdoll"{assert_eq!(s.death.clip,9);}
                if name == "save" {
                    assert_eq!(s.ragdoll_seed,1);
                    s.ragdoll_seed=0;
                    s.death=Default::default();
                    assert_eq!(s.enhanced.flags,259);
                    s.enhanced.flags=0;
                    assert!(tmp.join("cycles_demo/settings.json").exists());
                    s.finishes.0[0][0] = Entry::EMPTY;
                    s.glove = 0;
                    s.agents[0] = 0;
                    s.glove_paints[0][21] = glove::DEFAULT;
                }
                if !matches!(name,"ragdoll-seed"|"particles"|"baked-ragdoll"|"clip-list") {
                    continue;
                }
                if name=="clip-list"{
                    let mut before=vec![0u8;pixels.len()];
                    for _ in 0..3{fixture_frame(&mut s,950.,153.,false);}
                    assert!(fixture_pixels(before.as_mut_ptr()));
                    for _ in 0..28{fixture_frame(&mut s,950.,153.,false);}
                    assert!(fixture_pixels(pixels.as_mut_ptr()));
                    let moved=(98..196).filter(|y|{
                        let start=(y*1280+910)*4;
                        before[start..start+380]!=pixels[start..start+380]
                    }).count();
                    assert!(moved>10,"hover must animate the preview itself");
                }
                for _ in 0..40{fixture_frame(&mut s, 0., 0., false);}
                assert!(fixture_pixels(pixels.as_mut_ptr()));
                for p in pixels.chunks_exact_mut(4) {
                    p.swap(0, 2)
                }
                let capture=if name=="particles"{"enhanced"}else{name};
                std::fs::write(format!("verification/{capture}.bgra"), &pixels)
                    .unwrap();
            }
            extern "C"{fn demo_page(i:i32);fn demo_show(i:i32);}
            use crate::scene_lights::*;
            demo_page(5);
            cycles_lights_available(1);
            for (x,y) in [(106.,70.),(920.,330.)]{
                for down in [false,false,false,true,false,false,false]{fixture_frame(&mut s,x,y,down);}
            }
            let mut query=TraceRequest::default();
            assert_eq!(cycles_lights_trace(&mut query),1);
            cycles_lights_trace_result(&query,1,V3{x:100.,y:-43.75,z:8.33},V3{x:-1.,y:0.,z:0.});
            assert_eq!(cycles_lights_info().count,1);
            assert_eq!(snapshot()[0].kind,3);
            let mut flare=snapshot();
            flare[0].fx.occlude=0;
            restore_scene(flare);
            demo_show(0);
            s.fish.enabled=1;s.fish.circular=1;
            fixture_frame(&mut s,0.,0.,false);
            assert!(fixture_pixels(pixels.as_mut_ptr()));
            assert_eq!(pixels[0],0,"circular matte after manual optics");
            assert!(pixels.chunks_exact(4).any(|p|p[0]>80),"manual flare must survive the distortion pass");
            cycles_lights_invalidate(3);
            extern "C"{fn fixture_hud(s:&mut Settings,hud_only:bool)->bool;}
            for hud_only in [true,false]{
                assert!(fixture_hud(&mut s,hud_only));
                assert!(fixture_pixels(pixels.as_mut_ptr()));
                assert_eq!(pixels[0],if hud_only{64}else{0},"only the pre-HUD target may receive the circular matte");
                assert_eq!(pixels[4*(360*1280+640)],64);
                for (i,p) in pixels[300*5120..301*5120].chunks_exact(4).enumerate(){
                    assert_eq!(p,if i%2==0{[255,0,255,255]}else{[0,255,0,255]},"HUD pixel {i}");
                }
            }
            extern "C"{fn fixture_image(s:&mut Settings,p:*const u8,width:i32);}
            let mut chart=vec![255u8;1280*720*4];
            for (i,p) in chart.chunks_exact_mut(4).enumerate(){
                p[0]=(i%1280/5) as u8;p[1]=(i/1280/3) as u8;
            }
            s.fish.vignette=0.;
            for circle in [0,1]{
                s.fish.circular=circle;
                s.fish.stretch_x=1.65;s.fish.size=0.8;
                fixture_image(&mut s,chart.as_ptr(),1280);
                assert!(fixture_pixels(pixels.as_mut_ptr()));
                let mut map=crate::fisheye::Mapping::default();
                crate::fisheye::demo_fish_map(&s.fish,1280.,720.,&mut map);
                for (x,y) in [(640,360),(930,270),(23,80),(400,590),(1070,365),(640,60)]{
                    let i=4*(y*1280+x);
                    let dst=glam::vec2(x as f32,y as f32)+0.5;
                    if let Some(q)=map.source(glam::vec2(640.,360.),dst){
                        assert!(pixels[i].abs_diff((q.x/5.) as u8)<=1&&pixels[i+1].abs_diff((q.y/3.) as u8)<=1);
                    }else{assert_eq!(pixels[i..i+3],[0;3]);}
                }
            }
            // An achromatic step should produce a smooth spectrum near
            // the edge while neutral patches on both sides stay neutral.
            s.fish.circular=0;s.fish.strength=0.;s.fish.chromatic=1.;
            let mut step=vec![255u8;chart.len()];
            for (i,p) in step.chunks_exact_mut(4).enumerate(){
                if i%1280<1190{p[..3].fill(40);}
            }
            fixture_image(&mut s,step.as_ptr(),1280);
            assert!(fixture_pixels(pixels.as_mut_ptr()));
            let edge=&pixels[4*(360*1280+1160)..4*(360*1280+1220)];
            assert_eq!(edge[..3],[40;3]);
            assert_eq!(edge[236..239],[255;3]);
            assert!(edge.chunks_exact(4).filter(|p|p[0].abs_diff(p[2])>8&&p[0]<254&&p[0]>41).count()>=3);
            s.fish.chromatic=0.;
            fixture_image(&mut s,chart.as_ptr(),1280);
            assert!(fixture_pixels(pixels.as_mut_ptr())&&pixels==chart);
            s.fish.strength=0.65;
            s.lens.flags=3;
            fixture_frame(&mut s,0.,0.,false);
            assert!(fixture_pixels(pixels.as_mut_ptr()));
            assert!(pixels.chunks_exact(4).all(|p|p[0]<3&&p[1]<3&&p[2]<3),"flare-only must remove a flat grey frame");
            *crate::mvm::SUN.lock().unwrap()=(1.06,0.5,0.85);
            fixture_frame(&mut s,0.,0.,false);
            assert!(fixture_pixels(pixels.as_mut_ptr()));
            *crate::mvm::SUN.lock().unwrap()=(0.,0.,0.);
            assert!(pixels.chunks_exact(4).any(|p|p[0]>4),"offscreen sun must still produce ghosts");
            if let Some(path)=std::env::var_os("CYCLES_FISH_CHART"){
                let source=std::fs::read(path).unwrap();
                assert_eq!(source.len(),1280*720*4);
                s.lens.flags=0;s.physics=0;
                s.fish.command(b"circle 1 0.94 1.65 1 0.72 0.65");
                s.fish.vignette=0.12;
                demo_page(0);
                for (show,name) in [(0,"oval"),(1,"visuals-fisheye")]{
                    demo_show(show);
                    for _ in 0..3{fixture_image(&mut s,source.as_ptr(),1280);}
                    assert!(fixture_pixels(pixels.as_mut_ptr()));
                    std::fs::write(format!("verification/{name}.rgba"),&pixels).unwrap();
                }
            }
            fixture_stop();
        }
        assert!(s.finishes.0[0][0].seed > 400 && s.finishes.0[0][0].wear > 0.1);
        assert_eq!((s.glove, s.agents[0]), (21, 2));
        assert_eq!(s.ragdoll_seed,1);
        assert_eq!((s.death.mode,s.death.clip),(1,9));
        assert_eq!(s.enhanced.flags,259);
        assert!(s.glove_paints[0][21].seed > 400 && s.glove_paints[0][21].wear > 0.1);
        std::fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn browsing_and_reopening_preserve_scoped_paint() {
        let mut s = *crate::SETTINGS.lock().unwrap();
        s.target = 2;
        let mut b = Browser::new(2);
        let k = MODELS.iter().position(|m| m.name == "Karambit").unwrap();
        let other = MODELS.iter().position(|m| m.name == "Bayonet").unwrap();
        let id = MODELS[k].finishes[0];
        let old = s.knives[2];
        b.action(&mut s, 1, k as i32);
        assert_eq!(s.knives[2], old);
        assert!(!b.action(&mut s, 4, MODELS[other].finishes[0] as i32));
        assert!(b.action(&mut s, 4, id as i32));
        assert_eq!(s.knives[2], MODELS[k].knife);
        let mut info = tile(k, -1);
        CyclesDemoSkinDetailV1(&mut b, &s, &mut info, false);
        b.seed = 661.;
        b.wear = 0.25;
        assert!(b.action(&mut s, 8, 0));
        b.action(&mut s, 1, other as i32);
        b.action(&mut s, 1, k as i32);
        b.action(&mut s, 4, id as i32);
        assert_eq!(s.finishes.0[2][k].seed, 661);
        assert_eq!(s.finishes.0[0][k].id, 0);
        b.action(&mut s, 5, 0);
        assert_eq!(s.finishes.0[2][k].id, 0);
        assert_eq!(s.knives[2], MODELS[k].knife);
    }
}
