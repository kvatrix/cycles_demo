//! Use the draw mesh for which the assigned material was authored. Only own
//! the body bits; scope glass, other model groups and a hidden body stay recorded.
use super::Settings;
use std::{collections::HashMap,ffi::{c_char,CStr},sync::{LazyLock,Mutex}};
type Key=(u32,usize);
type Leases=HashMap<Key,(u64,u64)>;
static OWNED:LazyLock<Mutex<Leases>>=LazyLock::new(||Mutex::new(HashMap::new()));
pub fn clear(){OWNED.lock().unwrap().clear()}
pub fn keys()->Vec<Key>{OWNED.lock().unwrap().keys().copied().collect()}
pub fn selection(s:&Settings,slot:usize,model:&str)->Option<usize>{
    s.finishes.for_path(slot,model)
}
fn apply(m:&mut Leases,key:Key,current:u64,desired:Option<u64>)->u64{
    let body=current&7;
    if let Some(next)=desired.filter(|_|matches!(body,1|2)){
        if let Some((old,previous))=m.get_mut(&key){
            if body!=*previous{*old=body}*previous=next;
        }else if body!=next{m.insert(key,(body,next));}
        (current&!7)|next
    }else{
        m.remove(&key).filter(|&(_,previous)|body==previous).map_or(current,|(old,_)|(current&!7)|old)
    }
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGunMeshV1(handle:u32,ptr:usize,slot:usize,path:*const c_char,mask:u64)->u64{
    let key=(handle,ptr);
    if path.is_null(){OWNED.lock().unwrap().remove(&key);return mask}
    let want=if slot>0&&slot<super::SLOTS{
        let s=super::SETTINGS.lock().unwrap();
        CStr::from_ptr(path).to_str().ok().filter(|p|!p.contains("/knife/"))
            .and_then(|p|selection(&s,slot,p))
            .and_then(|i|s.finishes.entry(slot,super::FINISH_MODEL_ID[i]).econ())
            .map(|p|if p.legacy{2}else{1})
    }else{None};
    let next=apply(&mut OWNED.lock().unwrap(),key,mask,want);
    if want.is_some()&&matches!(mask&7,1|2){
        super::geometry::CyclesDemoGeometryRecordV1(handle,ptr,next);
    }
    next
}
// Animation can holster the weapon or change accessory groups between roster
// and draw. Only the visible HD/legacy body belongs to a finish.
fn draw_body(m:&mut Leases,key:Key,current:u64,planned:u64)->u64{
    if !matches!(planned&7,1|2){return current}
    apply(m,key,current,Some(planned&7))
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGeometryResolveV1(h:u32,p:usize,path:*const c_char,current:u64,planned:u64)->u64{
    if path.is_null(){return current}
    let Ok(model)=CStr::from_ptr(path).to_str()else{return current};
    if model.starts_with("models/cycles_demo/handsets/"){return planned}
    if model.starts_with("weapons/models/knife/"){
        return super::world_blade::draw((h,p),model,current,planned)
    }
    if super::FINISH_MODELS.contains(&model){
        draw_body(&mut OWNED.lock().unwrap(),(h,p),current,planned)
    }else{current}
}
#[cfg(test)]mod tests{
    use super::*;
    use crate::{CATALOG,GUN_MODELS};
    #[test]fn animation_has_final_say_on_weapon_visibility_and_accessories(){
        let mut m=Leases::new();let key=(17,41);
        assert_eq!(apply(&mut m,key,10,Some(2)),10);
        assert_eq!(draw_body(&mut m,key,17,10),18);
        assert_eq!(apply(&mut m,key,18,None),17);
        for hidden in [0,8,12]{
            assert_eq!(apply(&mut m,key,9,Some(2)),10);
            assert_eq!(draw_body(&mut m,key,hidden,10),hidden);
            assert!(m.is_empty());
        }
    }
    #[test]fn personal_legacy_skin_beats_global_hd_only_on_that_gun(){
        let mut s=*crate::SETTINGS.lock().unwrap();
        let id=|w,l|CATALOG.iter().position(|c|c.0==w&&c.1==l).unwrap();
        let (hd,legacy,glock)=(id("DEAGLE","Blaze"),id("DEAGLE","Blue Ply"),id("GLOCK18","AXIA"));
        s.finishes=crate::finishes::Assignments::EMPTY;
        s.finishes.set(0,hd);s.finishes.set(0,glock);s.finishes.set(4,legacy);
        assert_eq!(selection(&s,4,GUN_MODELS[hd]),Some(legacy));
        assert_eq!(selection(&s,5,GUN_MODELS[hd]),Some(hd));
        assert_eq!(selection(&s,4,GUN_MODELS[glock]),Some(glock));
    }
    #[test]fn hidden_or_reassigned_world_weapon_is_never_unhidden_on_reset(){
        let mut m=Leases::new();let k=(17,41);
        assert_eq!(apply(&mut m,k,9,Some(2)),10);
        assert_eq!(apply(&mut m,k,10,None),9);
        assert_eq!(apply(&mut m,k,1,Some(2)),2);
        assert_eq!(apply(&mut m,k,4,Some(2)),4);
        assert_eq!(apply(&mut m,k,4,None),4);assert!(m.is_empty());
    }
}
