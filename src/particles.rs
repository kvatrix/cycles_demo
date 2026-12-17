//! Demo-only mapping. No engine handles or resource pointers are stored in Rust.
use std::sync::Mutex;
pub struct Row {source:&'static str,category:usize,on:u32,modern:u32,hybrid:u32,no_trails:u32}
include!("particle_catalog.rs");
const NONE:u32=u32::MAX;
#[derive(Default)]
struct Selection {modes:[i32;6],queue:Vec<u32>}
impl Selection {
    fn set(&mut self,modes:[i32;6]){
        if self.modes==modes{return}
        self.modes=modes;
        self.queue.clear();
        let mut add=|id:u32|if (id as usize)<TARGETS.len()&&!self.queue.contains(&id){self.queue.push(id)};
        for r in ROWS{
            match modes[r.category]{
                1=>{add(r.on);add(r.hybrid);add(r.no_trails)},
                2=>add(r.modern),_=>{}
            }
        }
        if modes[1]!=0{
            for &(_,a,b) in TRACERS{add(if modes[1]==2{b}else{a})}
            add(if modes[1]==2{TRACER_DEFAULT.1}else{TRACER_DEFAULT.0});
        }
        self.queue.reverse();
    }
    fn select(&self,name:&str,tick:u32)->u32{
        let n=name.strip_suffix("_c").unwrap_or(name);
        if let Some(r)=ROWS.iter().find(|r|r.source==n){
            return match self.modes[r.category]{
                1 if r.hybrid!=NONE&&tick.wrapping_mul(0x9e3779b9)>>31!=0=>r.hybrid,
                1 if r.no_trails!=NONE&&tick%10>=6=>r.no_trails,
                1=>r.on,2=>r.modern,_=>NONE
            }
        }
        if self.modes[1]!=0&&n.contains("tracer")&&!n.contains("taser")&&!n.contains("blood")
            &&(n.starts_with("particles/weapons/cs_weapon_fx/")||n.starts_with("particles/unified_weapon_fx/")){
            let (a,b)=TRACERS.iter().find(|(k,_,_)|n.contains(k)).map(|&(_,a,b)|(a,b)).unwrap_or(TRACER_DEFAULT);
            return if self.modes[1]==2{b}else{a}
        }
        NONE
    }
}
static STATE:Mutex<Selection>=Mutex::new(Selection{modes:[0;6],queue:Vec::new()});
pub fn configure(enabled:bool,modes:[i32;6]){
    STATE.lock().unwrap().set(if enabled{modes}else{[0;6]});
}
#[no_mangle]
pub extern "C" fn CyclesDemoParticlesWantedV1()->bool{
    STATE.lock().unwrap().modes!=[0;6]
}
#[no_mangle]
pub extern "C" fn CyclesDemoParticleNextV1()->u32{STATE.lock().unwrap().queue.pop().unwrap_or(NONE)}
#[no_mangle]
pub extern "C" fn CyclesDemoParticlePathV1(id:u32)->*const u8{
    TARGETS.get(id as usize).map_or(std::ptr::null(),|p|p.as_ptr())
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoParticleChoiceV1(p:*const u8,n:usize)->u32{
    use std::sync::atomic::Ordering::Acquire;
    if p.is_null()||n>259||!super::DEMO.load(Acquire){return NONE}
    let Ok(s)=std::str::from_utf8(std::slice::from_raw_parts(p,n))else{return NONE};
    let state=STATE.lock().unwrap();
    let tick=super::TICK.load(Acquire) as u32;
    if s.bytes().any(|b|b.is_ascii_uppercase()||b==b'\\'){
        state.select(&s.to_ascii_lowercase().replace('\\',"/"),tick)
    }else{state.select(s,tick)}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn selected_packs_only_request_packaged_targets(){
        let mut state=Selection::default();
        for modes in [[1;6],[2,2,0,2,0,0],[0;6]]{
            state.set(modes);
            for row in ROWS{
                for t in 0..20{
                    let id=state.select(row.source,t);
                    if modes[row.category]==0{assert_eq!(id,NONE)}
                    if id!=NONE{assert!(state.queue.contains(&id))}
                }
            }
            assert_eq!(state.select("particles/ui/tracer.vpcf",0),NONE);
            for &id in &state.queue{
                let path=std::ffi::CStr::from_bytes_with_nul(TARGETS[id as usize]).unwrap().to_str().unwrap();
                assert!(std::path::Path::new(&format!("dist/assets/{path}_c")).is_file(),"{path}");
            }
        }
        assert!(state.queue.is_empty());
    }
}
