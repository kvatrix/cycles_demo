//! Animation camera curves and playback. The host supplies native bones/events only.
use std::{ffi::{c_char,CStr},sync::{Mutex,atomic::{AtomicBool,AtomicU32,Ordering}}};
struct Curve{weapon:String,clip:String,set:i32,fps:f32,angles:Vec<f32>}
impl Curve{
    fn duration(&self)->f64{(self.angles.len()/3-1) as f64/self.fps as f64}
    fn sample(&self,t:f64,out:&mut [f32;3])->bool{
        let fr=(if t<0.0{0.0}else{t})*self.fps as f64;
        if fr>=(self.angles.len()/3-1) as f64{return false}
        let i=fr as usize;let a=(fr-i as f64) as f32;
        for k in 0..3{out[k]=self.angles[i*3+k]*(1.0-a)+self.angles[(i+1)*3+k]*a}true
    }
}
struct State{curves:Vec<Curve>,play:Option<usize>,at:f64,event:f32,from:[f32;3],from_at:f64,last:[f32;3],on:bool}
static STATE:Mutex<State>=Mutex::new(State{curves:Vec::new(),play:None,at:0.0,event:-1.0,from:[0.0;3],from_at:-1.0,last:[0.0;3],on:false});
static LAST:[AtomicU32;3]=[AtomicU32::new(0),AtomicU32::new(0),AtomicU32::new(0)];
static ON:AtomicBool=AtomicBool::new(false);
#[repr(C)]
#[derive(Clone,Copy)]
pub struct Watch{weapon:u64,clip:i32,state:i32,reload:u8,time:f32}
const EMPTY_WATCH:Watch=Watch{weapon:0,clip:-1,state:-1,reload:0,time:0.0};
struct Events{previous:Watch,event:f32,fresh:bool,shot:bool,next_step:u64}
static EVENTS:Mutex<Events>=Mutex::new(Events{previous:EMPTY_WATCH,event:-1.0,fresh:false,shot:false,next_step:0});
#[repr(C)]
pub struct Event {previous:Watch,kind:i32,at:f32}
#[no_mangle]
pub extern "C" fn cycles_anim_events_begin(now:&Watch,variation:f32,known:bool)->Event{
    let mut s=EVENTS.lock().unwrap_or_else(|e|e.into_inner());
    s.fresh=(now.state!=s.previous.state||now.time!=s.previous.time)&&now.time!=s.event;
    let kind=if s.fresh&&now.weapon!=0{match now.state{11=>1,100=>if now.clip==0{2}else{3},1000=>if known&&variation>=2.0/3.0{4}else{5},_=>0}}else{0};
    if kind!=0{s.event=now.time}
    s.shot=kind==2||kind==3;
    Event{previous:s.previous,kind,at:now.time}
}
#[no_mangle]
pub extern "C" fn cycles_anim_events_end(now:&Watch,shells:bool,reload_curve:bool)->Event{
    let mut s=EVENTS.lock().unwrap_or_else(|e|e.into_inner());
    let mut kind=0;let mut at=-1.0;
    if now.weapon!=0&&now.weapon==s.previous.weapon{
        if now.reload!=0&&s.previous.reload==0{kind=if shells{6}else if now.clip==0{7}else{8};if s.fresh{at=now.time}}
        else if now.reload==0&&s.previous.reload!=0&&shells&&reload_curve{kind=9}
        else if !s.shot&&now.reload==0&&now.clip>=0&&now.clip<s.previous.clip{kind=if now.clip==0{2}else{3}}
    }
    let previous=s.previous;s.previous=*now;Event{previous,kind,at}
}
#[no_mangle]
pub extern "C" fn cycles_anim_events_reset(stamp:bool){
    let mut s=EVENTS.lock().unwrap_or_else(|e|e.into_inner());
    s.previous=EMPTY_WATCH;
    if stamp{s.event=-1.0;}
    // Legacy StopEvents leaves the deduplication stamp intact across a temporary holster gap.
}
#[no_mangle]
pub extern "C" fn cycles_anim_step_due(changed:bool,now:u64)->bool{
    changed||now>=EVENTS.lock().unwrap_or_else(|e|e.into_inner()).next_step
}
#[no_mangle]
pub extern "C" fn cycles_anim_step_after(now:u64,pending:bool,reset:bool){
    EVENTS.lock().unwrap_or_else(|e|e.into_inner()).next_step=if reset{0}else{now+if pending{16}else{250}};
}
unsafe fn text<'a>(p:*const c_char)-> &'a str{if p.is_null(){""}else{CStr::from_ptr(p).to_str().unwrap_or("")}}
fn find(s:&State,weapon:&str,clip:&str,set:i32)->Option<usize>{s.curves.iter().position(|c|c.set==set&&c.weapon==weapon&&c.clip==clip)}
#[no_mangle]
pub extern "C" fn cycles_anim_curves_clear(){
    let mut s=STATE.lock().unwrap_or_else(|e|e.into_inner());s.curves.clear();s.play=None;
}
#[no_mangle]
pub unsafe extern "C" fn cycles_anim_curves_read(data:*const c_char,set:i32){
    let mut curves=Vec::new();
    for line in text(data).lines(){
        if line.is_empty()||line.starts_with('#'){continue}
        let mut parts=line.split_whitespace();
        let (Some(weapon),Some(clip),Some(fps),Some(frames))=(parts.next(),parts.next(),parts.next(),parts.next())else{continue};
        let (Ok(fps),Ok(frames))=(fps.parse::<f32>(),frames.parse::<usize>())else{continue};
        if weapon.len()>63||clip.len()>63||frames<=1||!(fps>0.0){continue}
        let Some(count)=frames.checked_mul(3)else{continue};
        let angles:Vec<f32>=parts.take(count).map_while(|p|p.parse().ok()).collect();
        if angles.len()==count{curves.push(Curve{weapon:weapon.into(),clip:clip.into(),set,fps,angles})}
    }
    STATE.lock().unwrap_or_else(|e|e.into_inner()).curves.extend(curves);
}
#[no_mangle]
pub extern "C" fn cycles_anim_curves_count()->usize{STATE.lock().unwrap_or_else(|e|e.into_inner()).curves.len()}
#[no_mangle]
pub unsafe extern "C" fn cycles_anim_curve_exists(weapon:*const c_char,clip:*const c_char,set:i32)->bool{
    find(&STATE.lock().unwrap_or_else(|e|e.into_inner()),text(weapon),text(clip),set).is_some()
}
#[repr(C)]
pub struct Meta{pub active:i32,pub set:i32,pub weapon:[u8;64],pub clip:[u8;64]}
#[no_mangle]
pub extern "C" fn cycles_anim_curve_meta()->Meta{
    let s=STATE.lock().unwrap_or_else(|e|e.into_inner());let mut out=Meta{active:0,set:0,weapon:[0;64],clip:[0;64]};
    if let Some(c)=s.play.map(|i|&s.curves[i]){
        out.active=1;out.set=c.set;out.weapon[..c.weapon.len()].copy_from_slice(c.weapon.as_bytes());out.clip[..c.clip.len()].copy_from_slice(c.clip.as_bytes());
    }out
}
#[no_mangle]
pub extern "C" fn cycles_anim_curve_stop(reset:bool){
    let mut s=STATE.lock().unwrap_or_else(|e|e.into_inner());s.play=None;
    if reset{s.event=-1.0;s.from_at=-1.0;s.on=false;ON.store(false,Ordering::Release)}
}
fn play(s:&mut State,weapon:&str,clip:&str,set:i32,at:f32,ct:f32,now:f64)->bool{
    if set==2{s.play=None;return false}
    let index=find(s,weapon,clip,set).or_else(||{
        if let Some(base)=clip.strip_suffix("_empty"){find(s,weapon,base,set)}
        else if clip=="lookat02"{find(s,weapon,"lookat01",set)}else{None}
    });
    let Some(i)=index else{s.play=None;return false};
    let back=if at>=0.0&&ct>=0.0{((ct-at) as f64).clamp(0.0,0.5)}else{0.0};
    if s.play==Some(i)&&at>=0.0&&s.event>=0.0&&(at-s.event).abs()<0.1{s.at=now-back;s.event=at;return false}
    s.from=if s.on{s.last}else{[0.0;3]};s.from_at=now;s.play=Some(i);s.at=now-back;s.event=at;true
}
#[no_mangle]
pub unsafe extern "C" fn cycles_anim_curve_play(weapon:*const c_char,clip:*const c_char,set:i32,at:f32,ct:f32,now:f64)->bool{
    play(&mut STATE.lock().unwrap_or_else(|e|e.into_inner()),text(weapon),text(clip),set,at,ct,now)
}
fn sample(s:&mut State,now:f64,reloading:bool,loop_set:i32){
    let mut a=[0.0;3];let mut on=false;
    if let Some(mut i)=s.play{
        on=s.curves[i].sample(now-s.at,&mut a);
        for _ in 0..8{
            if on||!reloading||!matches!(s.curves[i].clip.as_str(),"reload_intro"|"reload_loop"){break}
            let Some(next)=find(s,&s.curves[i].weapon,"reload_loop",loop_set)else{break};
            if s.curves[next].duration()<=0.0{break}
            s.at+=s.curves[i].duration();s.play=Some(next);i=next;
            on=s.curves[i].sample(now-s.at,&mut a);
        }if !on{s.play=None}
    }
    let ft=now-s.from_at;
    let fade=if s.from_at>=0.0&&ft<0.12{(1.0-ft/0.12) as f32}else{0.0};
    for i in 0..3{s.last[i]=a[i]+s.from[i]*fade;LAST[i].store(s.last[i].to_bits(),Ordering::Relaxed);}
    s.on=on||fade>0.0;ON.store(s.on,Ordering::Release);
}
#[no_mangle]
pub extern "C" fn cycles_anim_curve_sample(now:f64,gain:f32,advance:bool,reloading:bool,loop_set:i32,out:&mut [f32;3])->bool{
    if advance{let mut s=STATE.lock().unwrap_or_else(|e|e.into_inner());sample(&mut s,now,reloading,loop_set);}
    if !ON.load(Ordering::Acquire){return false}
    for i in 0..3{out[i]=f32::from_bits(LAST[i].load(Ordering::Relaxed))*gain;}true
}
#[no_mangle]
pub extern "C" fn cycles_anim_bone_angles(w:&[f32;4],e:&[f32;4],gain:f32,out:&mut [f32;3])->bool{
    let x=w[3]*e[0]-w[0]*e[3]-w[1]*e[2]+w[2]*e[1];
    let y=w[3]*e[1]+w[0]*e[2]-w[1]*e[3]-w[2]*e[0];
    let z=w[3]*e[2]-w[0]*e[1]+w[1]*e[0]-w[2]*e[3];
    let s=w[3]*e[3]+w[0]*e[0]+w[1]*e[1]+w[2]*e[2];
    let n=x*x+y*y+z*z+s*s;if !n.is_finite()||n<0.9||n>1.1{return false}
    let (fx,fy,fz)=(1.0-2.0*(y*y+z*z),2.0*(x*y+s*z),2.0*(x*z-s*y));
    let (lz,uz)=(2.0*(y*z+s*x),1.0-2.0*(x*x+y*y));
    let a=[(-fz).atan2((fx*fx+fy*fy).sqrt())*57.2957795,fy.atan2(fx)*57.2957795,lz.atan2(uz)*57.2957795];
    if a.iter().any(|v|v.abs()>25.0){return false}
    for i in 0..3{out[i]=a[i]*gain}true
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn restamp_fallback_fade_and_reload_loop(){
        let mut s=State{curves:vec![
            Curve{weapon:"x".into(),clip:"reload_intro".into(),set:0,fps:10.0,angles:vec![0.0,0.0,0.0,1.0,2.0,3.0]},
            Curve{weapon:"x".into(),clip:"reload_loop".into(),set:0,fps:10.0,angles:vec![2.0,4.0,6.0,4.0,8.0,12.0]}],
            play:None,at:0.0,event:-1.0,from:[0.0;3],from_at:-1.0,last:[0.0;3],on:false};
        assert!(play(&mut s,"x","reload_intro",0,1.0,1.0,10.0));
        assert!(!play(&mut s,"x","reload_intro",0,1.0,1.02,10.02));
        sample(&mut s,10.15,true,0);assert_eq!(s.play,Some(1));assert!((s.last[0]-3.0).abs()<1e-4);
        sample(&mut s,20.0,false,0);assert!(!s.on);
    }
}
