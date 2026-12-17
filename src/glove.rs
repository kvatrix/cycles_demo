use std::{collections::HashMap,sync::{LazyLock,Mutex}};
use std::sync::atomic::{AtomicI32,Ordering::{Acquire,Release}};
use super::{GLOVES,GLOVE_OFFSETS,Settings,SLOTS};
include!(concat!(env!("OUT_DIR"),"/glove_layouts.rs"));
type Key=(u32,usize);
type Fields=[u32;4]; // def, quality, initialized, ID high
type Originals=HashMap<Key,(Fields,Fields)>;
const KITS:&[u32]=&[0,10008,10006,10039,10007,10085,10087,10088,10086,10056,10036,10084,10053,10083,10081,10055,10082,10009,10054,10021,10010,10060,10057,10058,10059,10080,10079,10027,10028,10024,10077,10049,10052,10078,10026,10051,10050,10072,10015,10016,10040,10042,10041,10013,10043,10071,10044,10069,10070,10062,10033,10061,10034,10063,10068,10030,10035,10066,10065,10064,10067,10045,10019,10074,10046,10038,10047,10037,10075,10073,10018,10048,0,0];
pub const PAINT_BASE:u16=32768;
#[repr(C)]#[derive(Clone,Copy,PartialEq)]pub struct Params{pub seed:u32,pub wear:f32}
pub const DEFAULT:Params=Params{seed:0,wear:0.06};
pub type Paints=[[Params;super::GLOVES.len()];SLOTS];
pub const PAINTS:Paints=[[DEFAULT;super::GLOVES.len()];SLOTS];
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGloveRecipeV1(path:*const std::ffi::c_char,out:*mut u8,cap:usize)->bool{
    if path.is_null()||out.is_null(){return false}
    let Ok(path)=std::ffi::CStr::from_ptr(path).to_str()else{return false};
    let Some(file)=path.rsplit('/').next().filter(|p|p.ends_with(".vcompmat")&&!p.contains("missing"))else{return false};
    let path=format!("gloves/paints/{file}");if path.len()>=cap{return false}
    std::ptr::copy_nonoverlapping(path.as_ptr(),out,path.len());*out.add(path.len())=0;true
}
pub fn econ(e:super::finishes::Entry)->Option<super::finishes::EconPaint>{
    let i=e.id.checked_sub(PAINT_BASE)? as usize;let &kit=KITS.get(i)?;
    (kit!=0&&e.seed<=1000&&(0.0..=1.).contains(&e.wear)).then_some(super::finishes::EconPaint{kit,seed:e.seed,wear:e.wear,legacy:false})
}
pub fn paint(slot:usize)->super::finishes::Entry{
    if slot==0||slot>=SLOTS{return super::finishes::Entry::EMPTY}
    let s=super::SETTINGS.lock().unwrap();let id=active(slot) as usize;
    if id==0||KITS.get(id).copied().unwrap_or(0)==0{return super::finishes::Entry::EMPTY}
    let owner=if s.personal_glove[slot]!=0{slot}else{0};let p=s.glove_paints[owner][id];
    super::finishes::Entry{id:PAINT_BASE+id as u16,seed:p.seed.min(1000) as u16,wear:p.wear.clamp(0.,1.)}
}
#[no_mangle]pub extern "C" fn CyclesDemoGlovePaintableV1(id:usize)->bool{KITS.get(id).is_some_and(|&k|k!=0)}
static PARTS:LazyLock<Mutex<HashMap<u32,usize>>>=LazyLock::new(Default::default);
#[no_mangle]pub extern "C" fn CyclesDemoGlovePartV1(h:u32,slot:usize){PARTS.lock().unwrap().insert(h,slot);}
#[no_mangle]pub extern "C" fn CyclesDemoGloveHiddenV1(h:u32)->bool{
    PARTS.lock().unwrap().get(&h).is_some_and(|&s|active(s)>0)
}
static OWNED:LazyLock<Mutex<Originals>>=LazyLock::new(||Mutex::new(HashMap::new()));
static ACTIVE:[AtomicI32;SLOTS]=[const{AtomicI32::new(0)};SLOTS];
static PREVIOUS:[AtomicI32;SLOTS]=[const{AtomicI32::new(0)};SLOTS];
pub fn active(slot:usize)->i32{ACTIVE.get(slot).unwrap_or(&ACTIVE[0]).load(Acquire)}
pub fn previous(slot:usize)->i32{PREVIOUS.get(slot).unwrap_or(&PREVIOUS[0]).load(Acquire)}
pub fn desired(s:&Settings,slot:usize)->i32{s.personal_glove.get(slot).copied().filter(|&v|v!=0).unwrap_or(s.glove)}
fn same_layout(a:i32,b:i32)->bool{a==b||a>0&&b>0&&GLOVE_LAYOUT_IDS.get(a as usize)==GLOVE_LAYOUT_IDS.get(b as usize)}
fn pair_ready(id:i32,ready:&[u8])->bool {
    if id==0{return true}
    let i=id as usize;
    GLOVES.get(i).and_then(|(_,pairs)|ready.get(GLOVE_OFFSETS[i]..GLOVE_OFFSETS[i]+pairs.len()))
        .is_some_and(|pair|!pair.is_empty()&&pair.iter().all(|&r|r!=0))
}
pub fn publish(s:&Settings,stepped:bool,ready:&[u8])->bool{
    let mut changed=false;
    for (i,v) in ACTIVE.iter().enumerate(){
        let next=desired(s,i);let old=v.load(Acquire);
        if next!=old&&(stepped||same_layout(old,next))&&pair_ready(next,ready){
            // Mesh draws for the outgoing layout may already be queued. Keep
            // its matching finish available while the new layout takes over.
            if !same_layout(old,next){PREVIOUS[i].store(if next!=0{old}else{0},Release);}
            v.store(next,Release);changed=true;
        }
    }changed
}
pub fn any()->bool{ACTIVE.iter().any(|v|v.load(Acquire)!=0)}
#[no_mangle]pub extern "C" fn CyclesDemoGlovePendingV1(slot:usize,id:i32)->bool{!same_layout(active(slot),id)}
pub fn def(id:i32)->Option<u32>{
    let fam=GLOVES.get(id as usize)?.0.split_once(" / ")?.0;
    Some(match fam{"brokenfang"=>4725,"bloodhound"=>5027,"Hard Knuckle"=>5029,"sporty"=>5030,"slick"=>5031,
        "handwrap"=>5032,"motorcycle"=>5033,"specialist"=>5034,"hydra"=>5035,_=>return None})
}
pub fn variant(model:&str,preset:i32,legacy:bool)->Option<&'static str>{
    if preset<=0{return None}
    GLOVE_LAYOUT_IDS.get(preset as usize)?;
    if !(model.starts_with("agents/models/")||model.starts_with("characters/models/")||model.starts_with("models/cycles_demo/")){return None}
    let file=model.rsplit('/').next()?;
    let &(_,stock,custom,_,_)=GLOVE_LAYOUTS.iter().find(|r|r.0==file)?;
    Some(if legacy{custom}else{stock})
}
fn group_mask(first:usize,extras:u64,family:usize,hud:bool,separate:bool,mask:u64)->u64 {
    let bit=if separate {
        // The four stock body groups may follow or precede the defuse kit.
        // Select "hide_default_gloves" in THIS view; the attachment owns both hands.
        let groups=((1u64<<first)-1)&!extras;
        let index=if hud{3}else{1};
        (0..first).filter(|&i|groups&(1<<i)!=0).nth(index).expect("stock hand group")
    }else{first+2*family+usize::from(hud)};
    (mask&extras)|(1<<bit)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoHandGroupV2(slot:usize,hud:bool,separate:bool,path:*const std::ffi::c_char,mask:u64)->u64{
    if path.is_null(){return mask}
    let Ok(p)=std::ffi::CStr::from_ptr(path).to_str()else{return mask};
    if !p.starts_with("models/cycles_demo/handsets/"){return mask}
    let Some(layout)=GLOVE_LAYOUTS.iter().find(|r|Some(r.0)==p.rsplit('/').next())else{return mask};
    let preset=active(slot);if preset<=0{return mask}
    group_mask(layout.3,layout.4,GLOVE_LAYOUT_IDS[preset as usize],hud,separate,mask)
}
pub fn clear(){for v in ACTIVE.iter().chain(PREVIOUS.iter()){v.store(0,Release);}OWNED.lock().unwrap_or_else(|e|e.into_inner()).clear();PARTS.lock().unwrap().clear();}
fn update(map:&mut Originals,key:Key,current:Fields,want:Option<u32>)->Fields{
    if let Some(d)=want{
        let applied=[d,3,1,u32::MAX];
        let saved=if let Some(&(mut orig,prev))=map.get(&key){
            for i in 0..4{if current[i]!=prev[i]{orig[i]=current[i];}}orig
        }else{current};
        map.insert(key,(saved,applied));applied
    }else if let Some((orig,prev))=map.remove(&key){
        std::array::from_fn(|i|if current[i]==prev[i]{orig[i]}else{current[i]})
    }else{current}
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGloveFieldsV1(handle:u32,ptr:usize,slot:u32,values:*mut Fields)->bool{
    let key=(handle,ptr);
    let want=if slot<65{def(active(slot as usize))}else{None};
    let mut map=OWNED.lock().unwrap_or_else(|e|e.into_inner());
    if values.is_null(){map.remove(&key);return false}
    let current=*values;
    *values=update(&mut map,key,current,want);
    *values!=current
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGloveOwnedV1(out:*mut super::ModelKey,cap:usize)->usize{
    if out.is_null(){return 0}
    let m=OWNED.lock().unwrap_or_else(|e|e.into_inner());
    for(i,&(handle,ptr))in m.keys().take(cap).enumerate(){*out.add(i)=super::ModelKey{handle,ptr};}
    m.len().min(cap)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn native_glove_catalog_and_parameter_identity(){
        assert_eq!(KITS.len(),GLOVES.len());
        for (name,kit) in [("sporty / Vice",10048),("hydra / Case Hardened",10060),("slick / Crimson Weave",10016)]{
            let id=GLOVES.iter().position(|g|g.0==name).unwrap();
            let e=super::super::finishes::Entry{id:PAINT_BASE+id as u16,seed:661,wear:0.9};
            let p=econ(e).unwrap();assert_eq!((p.kit,p.seed,p.wear),(kit,661,0.9));
            assert!(econ(super::super::finishes::Entry{wear:f32::NAN,..e}).is_none());
        }
        assert!(!CyclesDemoGlovePaintableV1(GLOVES.len()-1));
    }
    #[test]fn world_attachment_and_embedded_pov_are_independent(){
        for &(_,_,_,first,extras) in GLOVE_LAYOUTS{
            let base=(1u64<<first)-1;let stock=base&!extras;assert_eq!(stock.count_ones(),4);
            for family in 0..9{for hud in [false,true]{
                let embedded=group_mask(first,extras,family,hud,false,u64::MAX);
                let external=group_mask(first,extras,family,hud,true,embedded);
                assert_eq!(external&!base,0);assert_eq!((external&stock).count_ones(),1);
                assert_eq!(external&extras,extras);assert_eq!(embedded&stock,0);
                assert_ne!(external,group_mask(first,extras,family,!hud,true,embedded));
                assert_eq!(group_mask(first,extras,family,hud,false,external),embedded);
            }}
        }
    }
    #[test]fn hand_pair_never_commits_half_ready(){
        let i=GLOVES.iter().position(|g|g.0=="slick / Crimson Weave").unwrap();
        let a=GLOVE_OFFSETS[i];let mut ready=vec![0;a+2];
        ready[a+1]=1;assert!(!pair_ready(i as i32,&ready));
        ready[a]=1;assert!(pair_ready(i as i32,&ready));
        assert!(!pair_ready(i as i32,&ready[..a+1]));assert!(pair_ready(0,&[]));
    }
    #[test]fn embedded_layout_keeps_wearer_and_global_physics(){
        let a=GLOVES.iter().position(|g|g.0=="sporty / Vice").unwrap() as i32;
        let b=GLOVES.iter().position(|g|g.0=="sporty / Hedge Maze").unwrap() as i32;
        let p="characters/models/ctm_sas/ctm_sas.vmdl";
        assert_eq!(variant(p,a,false),variant(p,b,false));
        assert_eq!(variant(p,a,true),Some("models/cycles_demo/handsets/legacy/ctm_sas.vmdl"));
        assert!(variant(p,0,true).is_none());assert!(variant("custom/fake/ctm_sas.vmdl",a,false).is_none());
    }
    #[test]fn glove_reset_preserves_new_demo_fields_and_other_players(){
        let mut m=Originals::new();let a=(7,20);let b=(17,90);
        let stock=[5028,1,0,77];let other=[5029,2,1,88];
        let sport=update(&mut m,a,stock,Some(5030));
        let driver=update(&mut m,b,other,Some(5031));
        let mut tick=sport;tick[0]=5029;
        let mut next=update(&mut m,a,tick,Some(5032));next[3]=13;
        assert_eq!(update(&mut m,a,next,None),[5029,1,0,13]);
        assert_eq!(update(&mut m,b,driver,None),other);
        assert!(m.is_empty());
    }
}
