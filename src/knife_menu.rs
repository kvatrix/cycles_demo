use super::{world_source,FINISH_MODELS,KNIVES,SLOTS};
use std::{ffi::{c_char,CStr},sync::atomic::{AtomicU32,Ordering::Relaxed}};
const UNKNOWN:u32=u32::MAX;
static REQUEST:AtomicU32=AtomicU32::new(UNKNOWN);
static INVENTORY:[AtomicU32;SLOTS]=[const{AtomicU32::new(UNKNOWN)};SLOTS];
pub fn clear(){REQUEST.store(UNKNOWN,Relaxed);for v in &INVENTORY{v.store(UNKNOWN,Relaxed)}}
#[no_mangle] pub extern "C" fn CyclesDemoTakeKnifeQueryV1()->u32{REQUEST.swap(UNKNOWN,Relaxed)}
#[no_mangle] pub unsafe extern "C" fn CyclesDemoRecordedKnifeV1(slot:usize,model:*const c_char){
    let Some(entry)=INVENTORY.get(slot)else{return};
    let known=if model.is_null(){None}else{CStr::from_ptr(model).to_str().ok().and_then(|p|{
        let p=world_source(p).unwrap_or(p);
        if p.starts_with("weapons/models/knife/knife_default_"){Some(0)}
        else{KNIVES.iter().position(|k|k.1==p).map(|i|i as u32)}
    })};
    entry.store(known.unwrap_or(UNKNOWN),Relaxed);
}
fn options(index:u32)->i32{
    KNIVES.get(index as usize).and_then(|k|FINISH_MODELS.iter().position(|&p|k.1==p)).map_or(0,|i|1+i as i32)
}
// -1 means no recorded knife available; zero means this model has no packaged finish.
#[no_mangle] pub extern "C" fn CyclesDemoKnifeFinishModelV1(slot:usize,assigned:i32)->i32{
    if assigned>0{return options(assigned as u32)}
    if slot==0||slot>=SLOTS{return -1}
    REQUEST.store(slot as u32,Relaxed);
    let index=INVENTORY[slot].load(Relaxed);if index==UNKNOWN{-1}else{options(index)}
}
#[cfg(test)]mod tests{use super::*;#[test]fn changing_knife_cannot_offer_another_knifes_material(){
    let for_knife=|s|options(KNIVES.iter().position(|k|k.0==s).unwrap() as u32);
    let kar=for_knife("Karambit");let nom=for_knife("Nomad");
    let rows=|m|crate::FINISH_MODEL_ID.iter().filter(|&&i|i as i32+1==m).count();
    assert!(rows(kar)>1&&rows(nom)>2);assert_ne!(kar,nom);assert_eq!(options(0),0);
}}
