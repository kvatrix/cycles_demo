//! Optional meshes are invisible without an editor-supplied material for the
//! exact held world weapon. HUD and dropped items stay independent.
use std::{collections::HashMap,ffi::{c_char,CStr},sync::{LazyLock,Mutex}};
include!(concat!(env!("OUT_DIR"),"/blade_groups.rs"));
type Key=(u32,usize);
#[derive(Clone,Copy)]struct Applied{knife:usize,original:u64,last:u64}
static OWNED:LazyLock<Mutex<HashMap<Key,Applied>>>=LazyLock::new(Default::default);
pub fn clear(){OWNED.lock().unwrap().clear()}
pub fn keys()->Vec<Key>{OWNED.lock().unwrap().keys().copied().collect()}
fn group(source:&str,target:&str)->Option<u32>{BLADE_GROUPS.iter().find_map(|&(s,t,i)|(s==source&&t==target).then_some(i))}
pub fn draw(key:Key,source:&str,current:u64,planned:u64)->u64{
    if current==0{return current}
    let Some(a)=OWNED.lock().unwrap().get(&key).copied()else{return current};
    if a.last==planned&&group(source,super::KNIVES[a.knife].1).map(|g|1u64<<g)==Some(planned){
        planned
    }else{current}
}
#[no_mangle]pub extern "C" fn CyclesDemoBladeNeededV1(index:usize)->bool{
    super::SETTINGS.lock().unwrap().knives.contains(&(index as i32+1))
}
#[no_mangle]pub extern "C" fn CyclesDemoBladeMaterialV1(handle:u32,base:usize)->usize{
    let a=OWNED.lock().unwrap().iter().find_map(|(&(h,_),v)|(h==handle).then_some(*v));
    a.map_or(0,|a|base+a.knife)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoWorldBladeV1(h:u32,p:usize,slot:usize,path:*const c_char,mask:u64)->u64{
    let key=(h,p);
    if path.is_null(){OWNED.lock().unwrap().remove(&key);return mask}
    let source=CStr::from_ptr(path).to_str().unwrap_or("");
    let want=if mask!=0&&slot>0&&slot<super::SLOTS&&source.starts_with("weapons/models/knife/"){
        let s=super::SETTINGS.lock().unwrap();let k=super::choice(&s.knives,slot) as usize;
        group(source,super::KNIVES[k].1).map(|g|(k,1u64<<g))
    }else{None};
    let mut m=OWNED.lock().unwrap();
    if let Some((knife,last))=want{
        let original=m.get(&key).filter(|v|v.last==mask).map_or(mask,|v|v.original);
        m.insert(key,Applied{knife,original,last});
        super::geometry::CyclesDemoGeometryRecordV1(h,p,last);
        last
    }else{m.remove(&key).filter(|v|v.last==mask).map_or(mask,|v|v.original)}
}
#[cfg(test)]mod tests{use super::*;#[test]fn recorded_and_selected_blades_must_share_a_rig(){
    let stock="weapons/models/knife/knife_default_ct/weapon_knife_default_ct.vmdl";
    let selected=|name|super::super::KNIVES.iter().find(|k|k.0==name).unwrap().1;
    assert!(group(stock,selected("Karambit")).is_some());assert_eq!(group(stock,selected("Shadow Daggers")),None);
    assert_eq!(group(selected("Karambit"),selected("Karambit")),None);
}
#[test]fn late_blade_draw_respects_holster_and_released_lease(){
    let key=(0xffff1111,123);
    let &(source,target,g)=BLADE_GROUPS.first().unwrap();
    let knife=super::super::KNIVES.iter().position(|k|k.1==target).unwrap();
    let last=1u64<<g;
    OWNED.lock().unwrap().insert(key,Applied{knife,original:1,last});
    assert_eq!(draw(key,source,0,last),0);
    assert_eq!(draw(key,source,1,last),last);
    OWNED.lock().unwrap().remove(&key);
    assert_eq!(draw(key,source,1,last),1);
}}
