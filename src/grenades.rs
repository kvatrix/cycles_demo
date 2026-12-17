//! Cycles COD12 clips, selected from the recorded POV grenade state.
use std::sync::{LazyLock,Mutex};
include!(concat!(env!("OUT_DIR"),"/grenades.rs"));
#[repr(C)]#[derive(Clone,Copy,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub struct Profile{pub enabled:u32,pub pull:i32,pub over:i32,pub middle:i32,pub under:i32}
pub const DEFAULT:Profile=Profile{enabled:0,pull:1,over:1,middle:1,under:1};
#[derive(Default)]struct Hold{weapon:u32,middle:bool}
impl Hold{
    fn update(&mut self,weapon:u32,pin:bool,strength:f32){
        if self.weapon!=weapon{self.weapon=weapon;self.middle=false;}
        if weapon!=0&&pin&&strength.is_finite(){self.middle=strength>0.25&&strength<0.75;}
    }
}
static HOLD:LazyLock<Mutex<Hold>>=LazyLock::new(Default::default);
#[no_mangle]pub extern "C" fn CyclesDemoGrenadeDefV1(def:u16)->bool{matches!(def,43|44|45)}
#[no_mangle]pub extern "C" fn CyclesDemoGrenadeContextV1(weapon:u32,pin:bool,strength:f32){
    HOLD.lock().unwrap().update(weapon,pin,strength);
}
pub fn reset(){*HOLD.lock().unwrap()=Hold::default();}
impl Profile{
    pub fn mask(&self)->u8{
        if self.enabled==0{return 0}
        let middle=HOLD.lock().unwrap().middle;
        let (over,under)=if middle{(self.middle,self.middle)}else{(self.over,self.under)};
        u8::from(self.pull!=0)|((over.clamp(0,2) as u8)<<1)|((under.clamp(0,2) as u8)<<3)|(u8::from(middle)<<5)
    }
    pub fn command(&mut self,line:&str)->Option<String>{
        if line=="state"{
            let mask=self.mask();let h=HOLD.lock().unwrap();
            return Some(format!("grenades={} pull={} over={} middle={} under={} weapon={} held_middle={} mask={} clips={}",
                self.enabled,self.pull,self.over,self.middle,self.under,h.weapon,h.middle,mask,pairs(mask).count()))
        }
        let (key,value)=line.split_once(" / ").unwrap_or((line,""));
        match key{
            "on" if value.is_empty()=>self.enabled=1,
            "off" if value.is_empty()=>self.enabled=0,
            "default" if value.is_empty()=>*self=DEFAULT,
            "pull" if matches!(value,"CS2"|"COD")=>self.pull=i32::from(value=="COD"),
            "over"|"middle"|"under"=>{
                let v=["CS2","Frag","Flash"].iter().position(|&s|s.eq_ignore_ascii_case(value))? as i32;
                match key{"over"=>self.over=v,"middle"=>self.middle=v,_=>self.under=v}
            }
            _=>return None
        }
        Some(format!("grenades={} pull={} over={} middle={} under={}",self.enabled,self.pull,self.over,self.middle,self.under))
    }
}
fn selected(mask:u8,path:&[u8])->bool{
    let path=path.strip_suffix(&[0]).unwrap_or(path);
    let mut parts=path.rsplit(|&b|b==b'/');
    let Some(name)=parts.next().and_then(|s|s.strip_suffix(b".vnmclip"))else{return false};
    let own=match parts.next(){Some(b"hegrenade")=>1,Some(b"flashbang")=>2,Some(b"smokegrenade")=>3,_=>return false};
    let pull=mask&1!=0;
    if matches!(name,b"pullpin"|b"throwcharge_high"|b"throwcharge_mid"|b"throwcharge_low"){return pull}
    let from_stock=name.strip_suffix(b"_from_stock");
    if from_stock.is_some()==pull{return false}
    let name=from_stock.unwrap_or(name);
    let mid=name.strip_suffix(b"_mid");
    if !pull&&(mid.is_some()!=(mask&32!=0)){return false}
    let name=mid.unwrap_or(name);
    let (shift,suffix)=if let Some(s)=name.strip_prefix(b"throw_overhand"){(1,s)}
        else if let Some(s)=name.strip_prefix(b"throw_underhand"){(3,s)}else{return false};
    let donor=match suffix{b""=>own,b"_m67"=>1,b"_m84"=>2,b"_ussmokegrenade"=>3,_=>return false};
    let choice=(mask>>shift)&3;choice!=0&&donor==choice
}
pub fn pairs(mask:u8)->impl Iterator<Item=super::animation::Pair>{
    GRENADE_CLIPS.iter().copied().filter(move |(_,path)|selected(mask,path))
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn every_phase_mix_has_unique_original_bindings(){
        assert_eq!(GRENADE_CLIPS.len(),60);
        for pull in [false,true]{for high in 0..3{for low in 0..3{for middle in [false,true]{
            let mask=u8::from(pull)|(high<<1)|(low<<3)|(u8::from(middle)<<5);
            let pairs:Vec<_>=pairs(mask).collect();let originals:std::collections::HashSet<_>=pairs.iter().map(|p|p.0).collect();
            assert_eq!(originals.len(),pairs.len());
            assert_eq!(pairs.len(),3*(4*usize::from(pull)+usize::from(high!=0)+usize::from(low!=0)));
            for (a,b) in pairs{
                assert!(a.starts_with(b"animation/anims/viewmodel/grenade/"));
                if a.windows(7).any(|p|p==b"/throw_"){
                    let path=std::str::from_utf8(b).unwrap();
                    assert_eq!(path.contains("_from_stock"),!pull);
                    if !pull{assert_eq!(path.contains("_mid"),middle);}
                }
            }
        }}}}
        assert_eq!(pairs(0).count(),0);
    }
    #[test]fn release_keeps_recorded_middle_strength_until_weapon_changes(){
        let mut hold=Hold::default();
        hold.update(7,true,0.5);assert!(hold.middle);
        hold.update(7,false,1.);assert!(hold.middle);
        hold.update(8,false,0.5);assert!(!hold.middle);
        hold.update(8,true,f32::NAN);assert!(!hold.middle);
    }
}
