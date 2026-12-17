#[path="base/rigid_ragdoll.rs"] mod rigid_ragdoll;
#[path="base/ragdoll_impact.rs"] mod ragdoll_impact;
mod corpse;
mod death_pack;
mod enhanced;
mod post;
mod surface;
mod sky;
mod bursts;
mod scene_lights;
mod shake;
mod mvm;
mod fisheye;
mod particles;
#[path="base/weapon_anims.rs"] mod weapon_anims;
#[path="base/world_options.rs"] mod world_options;
#[path="base/world_material.rs"] mod world_material;
mod players;
mod config;
mod animation;
mod grenades;
mod glove;
mod ui;
mod geometry;
mod gun_mesh;
mod finishes;
mod econ;
mod knife_menu;
mod world_blade;
mod menu_keys;
mod sun;
#[cfg(test)] mod camera_sway;
mod runtime;
use players::{KnifeClasses,Models,Player,Roster,SLOTS};
use std::{ffi::{c_char,c_void,CStr},sync::{Mutex,atomic::{AtomicBool,AtomicI32,AtomicU32,Ordering::*}}};
static DEMO:AtomicBool=AtomicBool::new(false);
static TICK:AtomicI32=AtomicI32::new(-1);
static REV:AtomicU32=AtomicU32::new(1);
static FRAMES:AtomicU32=AtomicU32::new(0);
static PRESENTS:AtomicU32=AtomicU32::new(0);
include!(concat!(env!("OUT_DIR"),"/catalog.rs"));
include!(concat!(env!("OUT_DIR"),"/clips.rs"));
include!(concat!(env!("OUT_DIR"),"/gloves.rs"));
include!(concat!(env!("OUT_DIR"),"/physics.rs"));
include!(concat!(env!("OUT_DIR"),"/models.rs"));
include!(concat!(env!("OUT_DIR"),"/world_knives.rs"));
static CLIP_COUNT:AtomicU32=AtomicU32::new(0);
static PROBE:AtomicBool=AtomicBool::new(false);
static GLOVE_NAMES:Mutex<Vec<String>>=Mutex::new(Vec::new());
#[repr(C)]
#[derive(Clone,Copy,PartialEq,serde::Serialize,serde::Deserialize)]
pub struct Section { flags:u32, material:i32,color:[f32;4] }
#[repr(C)]
#[derive(Clone,Copy,PartialEq)]
pub struct Settings { sections:[Section;7],finishes:finishes::Assignments,animation:animation::Profile,target:i32,glove:i32,personal_glove:[i32;65],agents:[i32;65],knives:[i32;65],physics:u32,sun:sun::Sun,sway:u32,glove_paints:glove::Paints,ragdoll_seed:i32,enhanced:enhanced::Enhanced,death:rigid_ragdoll::Tuning,
    death_target:i32,death_clips:[i32;65],shake:shake::Shake,lens:mvm::Lens,fish:fisheye::Fish }
static SETTINGS:Mutex<Settings>=Mutex::new(Settings{sections:[Section{flags:0,material:0,color:[1.;4]};7],finishes:finishes::Assignments::EMPTY,animation:animation::DEFAULT,target:0,glove:0,personal_glove:[0;65],agents:[0;65],knives:[0;65],physics:0,sun:sun::DEFAULT,sway:0,glove_paints:glove::PAINTS,ragdoll_seed:0,enhanced:enhanced::DEFAULT,death:rigid_ragdoll::Tuning::DEFAULT,
    death_target:0,death_clips:[-1;65],shake:shake::Shake::DEFAULT,lens:mvm::Lens::DEFAULT,fish:fisheye::Fish::DEFAULT});
#[no_mangle]pub extern "C" fn CyclesDemoWantsSwayV1()->bool{DEMO.load(Acquire)&&SETTINGS.lock().unwrap_or_else(|e|e.into_inner()).sway!=0}
static UNLOAD:AtomicBool=AtomicBool::new(false);
static SUN_HITS:AtomicU32=AtomicU32::new(0);
#[no_mangle]pub extern "C" fn CyclesDemoRequestUnloadV1(){UNLOAD.store(true,Release);}
#[no_mangle]pub extern "C" fn CyclesDemoTakeUnloadV1()->bool{UNLOAD.swap(false,AcqRel)}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoSunV1(stock:*const [f32;3],col:*mut [f32;3],dir:*mut [f32;3])->u32{
    if !DEMO.load(Acquire)||stock.is_null()||col.is_null()||dir.is_null(){return 0}
    let sun=SETTINGS.lock().unwrap_or_else(|e|e.into_inner()).sun;
    if sun.flags==0{return 0}
    let (mask,color,direction)=sun.light(TICK.load(Acquire),*stock);
    *col=color;*dir=direction;
    if mask!=0{SUN_HITS.fetch_add(1,Relaxed);}
    mask
}
static ROSTER:Mutex<Roster>=Mutex::new(Roster::new());
static MODELS:std::sync::LazyLock<Mutex<Models>>=std::sync::LazyLock::new(||Mutex::new(Models::default()));
static KNIFE_CLASSES:std::sync::LazyLock<Mutex<KnifeClasses>>=std::sync::LazyLock::new(||Mutex::new(KnifeClasses::default()));
static KNIFE_CHANGES:AtomicU32=AtomicU32::new(0);
static KNIFE_GRAPH:AtomicBool=AtomicBool::new(true);
type KnifeItemLease=std::collections::HashMap<(u32,usize),[u32;5]>;
static KNIFE_ITEMS:std::sync::LazyLock<Mutex<KnifeItemLease>>=std::sync::LazyLock::new(||Mutex::new(Default::default()));
#[no_mangle]pub unsafe extern "C" fn CyclesDemoKnifeItemV2(handle:u32,ptr:usize,enable:bool,values:*mut [u32;5])->u32{
    if values.is_null(){return 0}
    const APPLIED:[u32;5]=[u32::MAX,1,0,1,3];
    let mut items=KNIFE_ITEMS.lock().unwrap_or_else(|e|e.into_inner());let key=(handle,ptr);let current=*values;
    if enable{
        let saved=items.entry(key).or_insert(current);
        for i in 0..5{if current[i]!=APPLIED[i]{saved[i]=current[i];}}
        *values=APPLIED;
    }else if let Some(saved)=items.remove(&key){
        for i in 0..5{if current[i]==APPLIED[i]{(*values)[i]=saved[i];}}
    }
    (0..5).fold(0,|mask,i|mask|((current[i]!=(*values)[i]) as u32)<<i)
}
static MODEL_READY:AtomicBool=AtomicBool::new(false);
static MODEL_CHANGES:AtomicU32=AtomicU32::new(0);
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoRosterV2(rows:*const [Player;SLOTS], slots:*mut [u32;SLOTS]){
    if !rows.is_null()&&!slots.is_null(){*slots=ROSTER.lock().unwrap_or_else(|e|e.into_inner()).update(&*rows);}
}
#[no_mangle]
pub extern "C" fn CyclesDemoOwnerV1(entity:u32,root:u32)->i32{
    ROSTER.lock().unwrap_or_else(|e|e.into_inner()).rows.iter().position(|p|p.pawn!=0&&(p.pawn==entity||p.pawn==root||!matches!(p.weapon,0|u32::MAX)&&(p.weapon==entity||p.weapon==root))).unwrap_or(0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoNamesV1(out:*mut [[u8;64];65]){
    if !out.is_null(){*out=ROSTER.lock().unwrap_or_else(|e|e.into_inner()).rows.map(|p|p.name);}
}
#[no_mangle]
pub extern "C" fn CyclesDemoClipSetV1()->i32 {
    if DEMO.load(Acquire){animation::revision(&SETTINGS.lock().unwrap_or_else(|e|e.into_inner()).animation)}else{0}
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoClipPairV1(set:i32,index:u32,stock:*mut *const u8,custom:*mut *const u8)->bool{
    if !DEMO.load(Acquire)||stock.is_null()||custom.is_null(){return false}
    let Some((a,b))=animation::pair(set,index as usize) else{return false};
    *stock=a.as_ptr();*custom=b.as_ptr();true
}
#[no_mangle]
pub extern "C" fn CyclesDemoClipCountV1(n:u32){CLIP_COUNT.store(n,Release);}

fn choice(values:&[i32;SLOTS],slot:usize)->i32 {
    match values.get(slot).copied().unwrap_or(0) {0=>values[0], id=>id}
}
// A HUD attachment created on equip can inherit our world mesh before it has
// ever had its own lease. The world-only mesh must never become its POV model.
fn world_source(model:&str)->Option<&'static str>{
    model.starts_with("models/cycles_demo/world_knives/").then(||WORLD_KNIVES.iter().find(|r|r.2==model).map(|r|r.0)).flatten()
}
// Source 2 observer mode (not the numeric spec_mode console argument).
// The in-eye player's held weapon drives their viewmodel while it is hidden
// from the world camera; leave its source rig alone for the full deploy.
#[no_mangle]pub extern "C" fn CyclesDemoEyePawnV1(mode:u8,local:u32,target:u32)->u32{
    match mode{0=>local,2=>target,_=>0}
}
fn rag_model(model:&str)->Option<&'static str>{
    let file=model.rsplit('/').next()?;
    PHYSICS.iter().find_map(|(stock,addon)|{
        let stock=std::str::from_utf8(&stock[..stock.len()-1]).ok()?;
        (stock.rsplit('/').next()==Some(file)).then(||std::str::from_utf8(&addon[..addon.len()-1]).unwrap())
    })
}
#[no_mangle]
pub extern "C" fn CyclesDemoModelsWantV1(slot:u32)->u32{
    let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());let slot=slot as usize;
    u32::from(choice(&s.agents,slot)!=0||s.physics!=0) | (u32::from(choice(&s.knives,slot)!=0)<<1)
        |(u32::from(glove::active(slot)!=0)<<2)|(u32::from(s.finishes.count(0)>0||s.finishes.count(slot)>0)<<3)
}
#[no_mangle]
pub extern "C" fn CyclesDemoModelReadyV1(ok:bool){MODEL_READY.store(ok,Release);}
#[no_mangle]
pub extern "C" fn CyclesDemoModelChangedV1(){MODEL_CHANGES.fetch_add(1,Relaxed);}
#[repr(C)]
pub struct ModelKey {handle:u32,ptr:usize}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoModelsOwnedV1(out:*mut ModelKey,cap:usize)->usize{
    if out.is_null(){return 0}
    let models=MODELS.lock().unwrap_or_else(|e|e.into_inner());let knives=KNIFE_CLASSES.lock().unwrap_or_else(|e|e.into_inner());let mut n=0;
    for (handle,ptr) in models.keys().chain(knives.keys()).chain(gun_mesh::keys()).chain(world_blade::keys()){
        if n==cap{break}
        if !(0..n).any(|i|(*out.add(i)).handle==handle&&(*out.add(i)).ptr==ptr){
            *out.add(n)=ModelKey{handle,ptr};n+=1;
        }
    }
    n
}
#[no_mangle]pub extern "C" fn CyclesDemoKnifeChangedV1(){KNIFE_CHANGES.fetch_add(1,Relaxed);}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoKnifeClassV1(handle:u32,ptr:usize,slot:u32,mode:u32,def:u16,sub:u32,out:*mut u32)->u16{
    let key=(handle,ptr);let mut knives=KNIFE_CLASSES.lock().unwrap_or_else(|e|e.into_inner());
    if mode==2{
        knives.forget(key);
        KNIFE_ITEMS.lock().unwrap_or_else(|e|e.into_inner()).remove(&key);
        return 0
    }
    if mode==3{return knives.contains(key) as u16}
    if out.is_null(){return 0}
    // Source 2 selects its own knife graph from the item's runtime subclass.
    let wanted=if matches!(mode,1|4)&&DEMO.load(Acquire)&&KNIFE_GRAPH.load(Acquire)&&(matches!(def,42|59)||def!=0&&KNIFE_DEFS.contains(&def)){
        let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
        KNIFE_DEFS.get(choice(&s.knives,slot as usize) as usize).copied().filter(|&d|d!=0)
            .map(|d|(d,sub))
    }else{None};
    if let Some((d,recorded))=knives.present(key,(def,sub),wanted,mode==1){
        *out=if wanted.is_some()&&mode==1{players::subclass_token(d)}else{recorded};d
    }else{0}
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoModelV1(handle:u32,ptr:usize,slot:u32,kind:u32,current:*const c_char,out:*mut u8,cap:usize)->bool{
    let mut models=MODELS.lock().unwrap_or_else(|e|e.into_inner());
    let entity=(handle,ptr);
    if current.is_null(){models.forget(entity);return false}
    if out.is_null()||cap<260{return false}
    let Ok(current)=CStr::from_ptr(current).to_str()else{return false};
    if current.len()>255 || !current.ends_with(".vmdl"){return false}
    let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());let slot=slot as usize;
    let original=models.original(entity,current);
    let world_source=world_source(original);
    // Ragdolls use a separately posed copy; the recorded pawn keeps its PHYS block.
    let preset=glove::active(slot);
    let want=match kind {
        1|5 if original.starts_with("agents/models/")||original.starts_with("characters/models/")||original.starts_with("models/cycles_demo/")=>{
            let agent=AGENTS.get(choice(&s.agents,slot) as usize).map(|x|x.1).filter(|x|!x.is_empty());
            let base=agent.unwrap_or(original);
            glove::variant(base,preset,false).or(agent)
        },
        2|3 if original.starts_with("weapons/models/knife/")||world_source.is_some()=>{
            let recorded=world_source.unwrap_or(original);
            let selected=KNIVES.get(choice(&s.knives,slot) as usize).map(|x|x.1).filter(|x|!x.is_empty());
            if kind==3{selected.or(world_source)}else{selected.and_then(|s|WORLD_KNIVES.iter().find(|r|r.0==recorded&&r.1==s).map(|r|r.2))}
        },
        4 if original.contains("/shared/arms/glove_")&&!original.contains("collision")=>{
            GLOVE_MODELS.get(preset as usize).copied().filter(|s|!s.is_empty())
        },
        _=>None,
    };
    drop(s);
    if let Some(path)=models.apply_for_kind(entity,current,want,kind){
        let path=if kind==0{self::world_source(&path).unwrap_or(&path)}else{&path};
        std::ptr::copy_nonoverlapping(path.as_ptr(),out,path.len());*out.add(path.len())=0;true
    }else{false}
}
extern "C"{fn demo_draw(swap:*mut c_void,s:*mut Settings,tick:i32)->i32;fn demo_input(w:*mut c_void,m:u32,wp:usize,lp:isize)->i32;fn demo_show(show:i32);}
pub const VERSION: u32 = 1;

#[no_mangle]
pub extern "C" fn CyclesDemoVersion() -> u32 { VERSION }
#[no_mangle]
pub extern "C" fn CyclesDemoShutdownV1(){
    extern "C"{fn demo_shutdown();}
    DEMO.store(false,Release);unsafe{demo_shutdown();}
}

#[no_mangle]
pub unsafe extern "C" fn CyclesDemoGloveCommitV1(ready:*const u8,n:usize,stepped:bool){
    if !ready.is_null()&&DEMO.load(Acquire)&&glove::publish(&SETTINGS.lock().unwrap_or_else(|e|e.into_inner()),stepped,std::slice::from_raw_parts(ready,n)){REV.fetch_add(1,AcqRel);}
}
#[no_mangle]
pub extern "C" fn CyclesDemoFrameV1(on:i32,tick:i32){
    FRAMES.fetch_add(1,Relaxed);
    let old=TICK.swap(tick,AcqRel);
    let changed=DEMO.swap(on!=0,AcqRel)!=(on!=0);
    let effects=SETTINGS.lock().unwrap_or_else(|e|e.into_inner()).enhanced;
    effects.publish(on!=0);
    if changed&&on==0{
        glove::clear();gun_mesh::clear();world_blade::clear();knife_menu::clear();
        KNIFE_ITEMS.lock().unwrap_or_else(|e|e.into_inner()).clear();
        *MODELS.lock().unwrap_or_else(|e|e.into_inner())=Models::default();
        *KNIFE_CLASSES.lock().unwrap_or_else(|e|e.into_inner())=KnifeClasses::default();
        *ROSTER.lock().unwrap_or_else(|e|e.into_inner())=Roster::new();
        config::clear_pending();
        let mut s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());s.finishes.0[1..].fill([finishes::Entry::EMPTY;FINISH_MODELS.len()]);s.personal_glove=[0;65];s.target=0;
        s.agents[1..].fill(0);s.knives[1..].fill(0);
        s.death_target=0;s.death_clips.fill(-1);
        s.glove_paints[1..].fill([glove::DEFAULT;GLOVES.len()]);
    }
    if changed||tick<old {grenades::reset();rigid_ragdoll::cycles_rig_clear_samples();weapon_anims::cycles_anim_events_reset(true);weapon_anims::cycles_anim_curve_stop(true);REV.fetch_add(1,AcqRel);}
    else if tick.saturating_sub(old)>32{grenades::reset();}
}
#[no_mangle]
pub unsafe extern "C" fn CineStagePresentV1(swap:*mut c_void){
    PRESENTS.fetch_add(1,Relaxed);
    if swap.is_null(){return}
    config::resolve_pending();
    let mut copy=*SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
    if demo_draw(swap,&mut copy,TICK.load(Acquire))!=0 {
        *SETTINGS.lock().unwrap_or_else(|e|e.into_inner())=copy;REV.fetch_add(1,AcqRel);
    }
}
#[no_mangle]
pub unsafe extern "C" fn CineStageControlV1(op:*const c_char,arg:*const c_char,out:*mut u8,cap:u32)->i32{
    if op.is_null()||arg.is_null()||out.is_null()||cap==0{return 0}
    let op=CStr::from_ptr(op).to_bytes();let arg=CStr::from_ptr(arg).to_bytes();
    if op==b"ragdoll_state"{
        let msg=corpse::report();let n=msg.len().min(cap as usize-1);
        std::ptr::copy_nonoverlapping(msg.as_ptr(),out,n);*out.add(n)=0;return 1
    }
    if op==b"menu"&&(arg==b"hide"||arg==b"show"){demo_show((arg==b"show") as i32);}
    let page=match arg{b"world"=>Some(0),b"skins"=>Some(1),b"settings"=>Some(2),b"animations"=>Some(3),b"enhanced"=>Some(4),b"lights"=>Some(5),_=>None};
    if op==b"page"{if let Some(i)=page{extern "C"{fn demo_page(i:i32);}demo_page(i);}}
    let mut s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
    let msg=match(op,arg){
        (b"status",_)=>format!("demo={} tick={} frames={} presents={} finish={} world={} bindings={} runtime={} animation={} glove={}",DEMO.load(Acquire) as u8,TICK.load(Acquire),FRAMES.load(Relaxed),PRESENTS.load(Relaxed),s.finishes.count(s.target as usize),s.sections[0].flags,CLIP_COUNT.load(Acquire),runtime::status(),if s.animation.enabled!=0{animation::BANKS[s.animation.global as usize]}else{"Original"},GLOVES[s.glove as usize].0),
        (b"menu",b"hide"|b"show")=>"menu updated".into(),
        (b"page",_) if page.is_some()=>"page selected".into(),
        (b"shake",b"on"|b"off")=>{s.shake.enabled=u32::from(arg==b"on");format!("camera shake {}",s.shake.enabled)},
        (b"lights",_)=>scene_lights::report(),
        (b"fisheye",_)=>s.fish.command(arg),
        (b"light_add",_)=>scene_lights::place(arg),
        (b"auto_flare",b"on"|b"off"|b"only")=>{
            s.lens.flags=match arg{b"on"=>1,b"only"=>3,_=>0};
            format!("auto flare {}",s.lens.flags)
        },
        (b"close",_)=>{CyclesDemoRequestUnloadV1();"unload scheduled".into()},
        (b"sun_status",_)=>format!("sun={} light_calls={}",s.sun.flags,SUN_HITS.load(Relaxed)),
        (b"sway",b"on"|b"off")=>{s.sway=u32::from(arg==b"on");format!("camera sway {}",if s.sway!=0{"on"}else{"off"})},
        (b"resources",_)=>{
            extern "C"{fn demo_runtime_resources(out:*mut c_char,cap:u32);}
            let mut buf=[0u8;4096];demo_runtime_resources(buf.as_mut_ptr().cast(),buf.len() as u32);
            CStr::from_ptr(buf.as_ptr().cast()).to_string_lossy().into_owned()
        },
        (b"held_state",_) if DEMO.load(Acquire)=>{
            extern "C"{fn demo_held_snapshot(pawn:u32,weapon:u32,out:*mut c_char,cap:usize);}
            let row=ROSTER.lock().unwrap().rows[s.target as usize];let mut buf=[0u8;768];
            demo_held_snapshot(row.pawn,row.weapon,buf.as_mut_ptr().cast(),buf.len());
            CStr::from_ptr(buf.as_ptr().cast()).to_string_lossy().into_owned()
        },
        (b"glove_state",_) if DEMO.load(Acquire)=>{
            extern "C"{fn demo_glove_snapshot(pawn:u32,out:*mut c_char,cap:usize);}
            let row=ROSTER.lock().unwrap().rows[s.target as usize];let mut buf=[0u8;1500];
            demo_glove_snapshot(row.pawn,buf.as_mut_ptr().cast(),buf.len());CStr::from_ptr(buf.as_ptr().cast()).to_string_lossy().into_owned()
        },
        (b"inventory_state",_) if DEMO.load(Acquire)=>{
            extern "C"{fn demo_inventory_snapshot(pawn:u32,out:*mut c_char,cap:usize);}
            let row=ROSTER.lock().unwrap().rows[s.target as usize];let mut buf=[0u8;3500];
            demo_inventory_snapshot(row.pawn,buf.as_mut_ptr().cast(),buf.len());CStr::from_ptr(buf.as_ptr().cast()).to_string_lossy().into_owned()
        },
        _ if !DEMO.load(Acquire)=>"Start demo playback first".into(),
        (b"sun",b"default"|b"warm"|b"cool"|b"dark")=>{
            let c=match arg{b"warm"=>[1.,0.42,0.14],b"cool"=>[0.26,0.53,1.],b"dark"=>[0.;3],_=>[1.;3]};
            s.sun.color=c;if arg==b"default"{s.sun.flags&=!1;s.sun.brightness=1.}else{s.sun.flags|=1;}
            "sun colour updated".into()
        },
        (b"shadows",b"default"|b"east"|b"west"|b"animate")=>{
            match arg {
                b"east"=>{s.sun.flags=(s.sun.flags&1)|2;s.sun.dir=[0.9,0.,-0.6];},
                b"west"=>{s.sun.flags=(s.sun.flags&1)|2;s.sun.dir=[-0.9,0.,-0.6];},
                b"animate"=>s.sun.flags|=4,
                _=>s.sun.flags&=1,
            }"shadows updated".into()
        },
        (b"knife_graph",b"stock"|b"native")=>{
            KNIFE_GRAPH.store(arg==b"native",Release);
            if arg==b"native"{"selected knife animations enabled"}else{"stock knife animations (comparison)"}.into()
        },
        (b"models",_)=>{let t=s.target as usize;format!("ready={} changes={} target={} agent={} knife={} ragdoll={} knife_classes={}",MODEL_READY.load(Acquire) as u8,MODEL_CHANGES.load(Relaxed),t,AGENTS[choice(&s.agents,t) as usize].0,KNIVES[choice(&s.knives,t) as usize].0,s.physics,KNIFE_CHANGES.load(Relaxed))},
        (b"agent"|b"knife",v)=>{
            let list=if op==b"agent"{AGENTS}else{KNIVES};let name=std::str::from_utf8(v).unwrap_or("");
            if let Some(i)=if name=="default"{Some(0)}else{list.iter().position(|(n,_)|n.eq_ignore_ascii_case(name))}{
                let t=s.target as usize;if op==b"agent"{s.agents[t]=i as i32}else{s.knives[t]=i as i32};REV.fetch_add(1,AcqRel);list[i].0.into()
            }else{list.iter().map(|(n,_)|*n).collect::<Vec<_>>().join(" | ")}
        },
        (b"ragdoll_clip",v)=>{
            if let Some(clip)=std::str::from_utf8(v).ok().and_then(|s|s.parse::<i32>().ok()).filter(|v|(0..=rigid_ragdoll::MAX_CLIP).contains(v)){
                s.physics=1;s.death.mode=1;s.death.clip=clip;
                format!("ragdoll_clip={clip}")
            }else if v==b"off"{
                s.death.mode=0;"ragdoll_clip=off".into()
            }else{format!("Expected ragdoll_clip 0..{} or off",rigid_ragdoll::MAX_CLIP)}
        },
        (b"ragdoll_seed",v)=>{
            if let Some(seed)=std::str::from_utf8(v).ok().and_then(|s|s.parse::<i32>().ok()).filter(|s|(0..=9999).contains(s)){
                s.ragdoll_seed=seed;
                format!("ragdoll_seed={seed}")
            }else{"Expected ragdoll_seed 0..9999".into()}
        },
        (b"physics"|b"ragdoll",b"legacy"|b"default"|b"stock")=>{
            s.physics=(arg==b"legacy") as u32;if s.physics!=0{"Legacy (all players)"}else{"Original (all players)"}.into()
        },
        (b"hand_probe",b"begin"|b"end")=>{let on=arg==b"begin";PROBE.store(on,Release);GLOVE_NAMES.lock().unwrap_or_else(|e|e.into_inner()).clear();REV.fetch_add(1,AcqRel);if on{"collecting visible hand material names in memory".into()}else{"cleared".into()}},
        (b"hand_probe",i)=>{let names=GLOVE_NAMES.lock().unwrap_or_else(|e|e.into_inner());std::str::from_utf8(i).ok().and_then(|v|v.parse::<usize>().ok()).and_then(|i|names.get(i).cloned()).unwrap_or_else(||format!("count={}",names.len()))},
        (b"animation",v)=>{
            let arg=std::str::from_utf8(v).unwrap_or("");
            s.animation.command(arg).unwrap_or_else(||"Use all / bank, weapon / bank, or weapon / action / bank".into())
        },
        (b"grenades",v)=>{
            let arg=std::str::from_utf8(v).unwrap_or("");
            s.animation.grenades.command(arg).unwrap_or_else(||"grenades on/off/default | pull / CS2/COD | over/middle/under / CS2/Frag/Flash".into())
        },
        (b"glove",v)=>{
            let arg=std::str::from_utf8(v).unwrap_or("");
            if let Some(i)=if arg=="default"{Some(0)}else{GLOVES.iter().position(|(n,_)|n.eq_ignore_ascii_case(arg))}{let t=s.target as usize;if t==0{s.glove=i as i32}else{s.personal_glove[t]=i as i32};REV.fetch_add(1,AcqRel);GLOVES[i].0.to_owned()}else{"Use glove \"family / finish\" or default".into()}
        },
        (b"glove_paint",v)=>{
            let t=s.target as usize;let id=glove::desired(&s,t) as usize;
            let owner=if t>0&&s.personal_glove[t]==0{0}else{t};
            let values=std::str::from_utf8(v).unwrap_or("").split_whitespace().collect::<Vec<_>>();
            if values.len()==2{
                if let (Ok(seed),Ok(wear))=(values[0].parse::<u32>(),values[1].parse::<f32>()){
                    if seed<=1000&&wear.is_finite()&&(0.0..=1.).contains(&wear)&&glove::CyclesDemoGlovePaintableV1(id){
                        s.glove_paints[owner][id]=glove::Params{seed,wear};REV.fetch_add(1,AcqRel);
                    }
                }
            }
            let p=s.glove_paints[owner][id];format!("glove={} seed={} wear={:.3}",GLOVES[id].0,p.seed,p.wear)
        },
        (b"world",b"cool"|b"default")=>{s.sections[0].flags=u32::from(arg==b"cool");if arg==b"cool"{s.sections[0].color=[0.48,0.61,0.90,1.];}REV.fetch_add(1,AcqRel);"world colour updated".into()},
        (b"players",_)=>ROSTER.lock().unwrap_or_else(|e|e.into_inner()).rows.iter().enumerate().filter(|(_,p)|p.name[0]!=0).map(|(i,p)|format!("{}:{}",i,String::from_utf8_lossy(&p.name[..p.name.iter().position(|c|*c==0).unwrap_or(64)]))).collect::<Vec<_>>().join(", "),
        (b"target",id)=>{
            let roster=ROSTER.lock().unwrap_or_else(|e|e.into_inner());
            let target=std::str::from_utf8(id).ok().and_then(|id|{
                if let Some(steam)=id.strip_prefix("steam:"){let steam=steam.parse::<u64>().ok().filter(|&id|id!=0)?;roster.rows.iter().position(|p|p.steam==steam)}
                else{id.parse::<usize>().ok().filter(|&i|i<SLOTS&&(i==0||roster.rows[i].name[0]!=0))}
            });
            if let Some(t)=target{s.target=t as i32;format!("target {t}")}else{"Use player slot from players; 0 = all".into()}
        },
        (b"finish",b"default")=>{let t=s.target as usize;s.finishes.0[t].fill(finishes::Entry::EMPTY);REV.fetch_add(1,AcqRel);"finishes restored".into()},
        (b"paint_id",v)=>{
            let query=std::str::from_utf8(v).unwrap_or("");
            query.split_once('/').and_then(|(weapon,kit)|CATALOG.iter().zip(RECIPES).position(|(row,r)|row.0.eq_ignore_ascii_case(weapon.trim())&&r.0==kit.trim())).map_or_else(||"Unknown weapon / kit".into(),|i|format!("paint_id={}",i+1))
        },
        (b"paint_state",v)=>{
            std::str::from_utf8(v).ok().and_then(|p|p.parse::<usize>().ok()).and_then(|i|i.checked_sub(1)).and_then(|i|FINISH_MODEL_ID.get(i))
                .map(|&m|{let e=s.finishes.entry(s.target as usize,m);let kit=e.econ().map_or(0,|p|p.kit);format!("selected={} seed={} wear={} state={} econ_kit={} {}",e.id,e.seed,e.wear,econ::CyclesDemoPaintStatusV1(e.id,e.seed,e.wear,false),kit,econ::report())}).unwrap_or_else(||"Unknown ID".into())
        },
        (b"paint",v)=>{
            let args=std::str::from_utf8(v).unwrap_or("").split_whitespace().collect::<Vec<_>>();
            let entry=(||{let [id,seed,wear]=args.as_slice()else{return None};let k=id.parse::<usize>().ok()?.checked_sub(1)?;
                let (_,lo,hi,_)=*RECIPES.get(k)?;let seed=seed.parse::<u16>().ok()?;let wear=wear.parse::<f32>().ok()?;
                (seed<=1000&&(lo..=hi).contains(&wear)).then_some((k,finishes::Entry{id:(k+1) as u16,seed,wear}))})();
            if let Some((k,entry))=entry{let t=s.target as usize;s.finishes.0[t][FINISH_MODEL_ID[k]]=entry;REV.fetch_add(1,AcqRel);format!("{} | {} seed={} wear={}",CATALOG[k].0,CATALOG[k].1,entry.seed,entry.wear)}
            else{"Use paint ID SEED WEAR within the kit range".into()}
        },
        (b"finish",id)=>match std::str::from_utf8(id).ok().and_then(|s|s.parse::<usize>().ok()).filter(|i|*i>0&&*i<=CATALOG.len()){
            Some(i)=>{let (gun,label,_)=CATALOG[i-1];let t=s.target as usize;s.finishes.set(t,i-1);REV.fetch_add(1,AcqRel);format!("{gun} | {label}")},
            None=>format!("Use finish 1..{} or default",CATALOG.len())
        },
        _=>"status | models | page world/skins | players | target SLOT | agent NAME | knife NAME | finish ID/default | ragdoll legacy/default/stock | animation \"weapon / bank\" | glove \"family / finish\" | world cool/default | sway on/off | menu show/hide | unload".into()
    };
    let n=msg.len().min(cap as usize-1);std::ptr::copy_nonoverlapping(msg.as_ptr(),out,n);*out.add(n)=0;1
}
#[no_mangle]
pub unsafe extern "C" fn CineStageMessageV1(w:*mut c_void,m:u32,wp:usize,lp:isize)->i32{
    demo_input(w,m,wp,lp)
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoStyleRevisionV2(known:u32,wanted:*mut u8,n:usize)->u32{
    if !DEMO.load(Acquire)||wanted.is_null()||n!=PACKAGED{return 0}
    let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
    let rev=REV.load(Acquire);
    if known==rev{return rev}
    let out=std::slice::from_raw_parts_mut(wanted,n);out.fill(0);
    let any=s.finishes.0.iter().flatten().any(|e|e.id!=0);
    if any||s.knives.iter().any(|&k|k!=0)||glove::any()||s.glove!=0||s.personal_glove.iter().any(|&g|g!=0)||PROBE.load(Acquire)||s.sections.iter().any(|s|s.flags!=0){rev}else{0}
}
#[no_mangle]
pub extern "C" fn CyclesDemoGloveDrawNeededV1(index:u32)->bool{
    let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
    (0..SLOTS).flat_map(|i|[glove::desired(&s,i),glove::active(i),glove::previous(i)]).any(|g|{
        let i=g as usize;
        GLOVES.get(i).is_some_and(|(_,pairs)|(GLOVE_OFFSETS[i]..GLOVE_OFFSETS[i]+pairs.len()).contains(&(index as usize)))
    })
}
fn glove_style(slot:i32,name:&str)->u64 {
    [glove::active(slot as usize),glove::previous(slot as usize)].into_iter().find_map(|id|{
        let id=id as usize;GLOVES.get(id)?.1.iter().position(|(stock,_)|name.as_bytes().eq_ignore_ascii_case(&stock[..stock.len()-1]))
           .map(|j|((1+PACKAGED+GLOVE_OFFSETS[id]+j) as u64)<<40)
    }).unwrap_or(0)
}
fn style(s:&Settings,name:&str,player:bool)->u64{
    // Weapon finishes are native econ composites, not render-material swaps.
    if player{return 0}
    let id=unsafe{world_material::cycles_world_material_part(name.as_ptr(),name.len())};
    if !(1..=6).contains(&id){return 0}
    let local=s.sections[id as usize];let all=s.sections[0];
    let tint=if id<4&&local.flags&1==0{all}else{local};
    let rgb=tint.color.map(|c|(c.clamp(0.,1.)*255.).round() as u8);
    if tint.flags&1!=0{(1u64<<32)|u32::from_le_bytes([rgb[0],rgb[1],rgb[2],0])as u64}else{0}
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoMaterialV1(name:*const c_char,player:i32)->u64{
    CyclesDemoMaterialV2(name,player,0)
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoMaterialV2(name:*const c_char,player:i32,slot:i32)->u64{
    if !DEMO.load(Acquire)||name.is_null(){return 0}
    let Ok(name)=CStr::from_ptr(name).to_str()else{return 0};
    if PROBE.load(Acquire)&&["glove","hands","/arms/","compmat_"].iter().any(|p|name.contains(p)){
        let mut names=GLOVE_NAMES.lock().unwrap_or_else(|e|e.into_inner());
        let entry=format!("slot={slot} {name}");
        if names.len()<128&&name.len()<400&&!names.iter().any(|n|n==&entry){names.push(entry);}
    }
    let s=SETTINGS.lock().unwrap_or_else(|e|e.into_inner());
    if name.contains("/arms/glove_"){return glove_style(slot,name)}
    style(&s,name,player!=0)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn supported_ragdoll_profiles_only(){
        assert!(rag_model("characters/models/ctm_sas/ctm_sas.vmdl").is_some());
        assert!(rag_model("agents/models/unsupported/unsupported.vmdl").is_none());
    }
    #[test]fn knife_item_flags_restore_only_owned_values(){
        let key=0x12345678;
        let mut flags=[17,0,1,0,0];
        unsafe{
            assert_eq!(CyclesDemoKnifeItemV2(key,1,true,&mut flags),0b11111);
            assert_eq!(flags,[u32::MAX,1,0,1,3]);
            assert_eq!(CyclesDemoKnifeItemV2(key,1,true,&mut flags),0);
            assert_eq!(CyclesDemoKnifeItemV2(key,1,false,&mut flags),0b11111);
            assert_eq!(flags,[17,0,1,0,0]);
            CyclesDemoKnifeItemV2(key,1,true,&mut flags);
            flags=[18,1,0,0,0];
            assert_eq!(CyclesDemoKnifeItemV2(key,1,false,&mut flags),0b00110);
            assert_eq!(flags,[18,0,1,0,0]);
            CyclesDemoKnifeItemV2(key,1,true,&mut flags);
            flags[0]=19; // A demo update replaced this field between frames.
            assert_eq!(CyclesDemoKnifeItemV2(key,1,true,&mut flags),0b00001);
            assert_eq!(CyclesDemoKnifeItemV2(key,1,false,&mut flags),0b11111);
            assert_eq!(flags,[19,0,1,0,0]);
        }
    }
    #[test]fn world_cannot_recolour_a_held_weapon_or_scope(){
        let mut s=*SETTINGS.lock().unwrap();s.sections[0].flags=3;let idx=CATALOG.iter().position(|c|c.0=="KARAMBIT").unwrap();s.finishes.set(0,idx);
        assert_eq!(style(&s,"weapons/models/shared/materials/scope/shared_scope_lens.vmat",true),0);
        assert_eq!(style(&s,"weapons/models/knife/knife_karambit/materials/weapon_knife_karambit.vmat",true),0);
        assert_eq!(style(&s,"materials/maps/dust/wall.vmat",false)>>40,0);
        assert_ne!(style(&s,"materials/maps/dust/wall.vmat",false),0);
        assert_eq!(style(&s,"materials/maps/dust/wall.vmat",true),0);
    }
}
