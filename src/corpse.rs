//! While the copy warms up, render its first clip poses on compatible native
//! scene palettes. Switch ownership after the copy submits a colour mesh.
use super::{AGENTS,rigid_ragdoll::{self as rig,Bone,Replay,Hit}};
use std::{collections::{HashMap,HashSet},ffi::{c_char,c_void,CStr,CString},sync::{Mutex,LazyLock}};
extern "C" {
    fn demo_corpse_spawn(slot:u32,model:*const c_char,p:*const [f32;3])->u32;
    fn demo_corpse_move(slot:u32,h:u32,p:*const [f32;3],pose:*const Bone,count:usize)->bool;
    fn demo_corpse_remove(slot:u32,h:u32);
    fn demo_corpse_alive(h:u32)->bool;
    fn demo_corpse_sweep(ctx:*mut c_void,a:*const [f32;3],b:*const [f32;3],r:f32,h:*mut Hit)->bool;
    fn demo_corpse_status(out:*mut c_char,cap:usize);
    fn demo_corpse_inspect(h:u32,out:*mut c_char,cap:usize);
}
#[derive(Default,Copy,Clone,PartialEq)]
struct Take{seed:i32,tuning:rig::Tuning}
#[derive(Default)]struct Life{source:u32,owner:u64,tick:i32,time:f64,path:String,bind:Vec<Bone>,v:[f32;3],copy:u32,born:i32,steps:u32,take:Take,clip:&'static str,phase:&'static str}
struct Clip{
    owner:u64,born:i32,start:f64,path:String,v:[f32;3],
    take:Take,force:[f32;3],hit:i32,replay:Replay,
}
// Only owned transforms, never a game pointer or pawn handle. Keep recent
// deaths across seeks, and discard them at demo end or editor unload.
static CLIPS:Mutex<std::collections::VecDeque<Clip>>=Mutex::new(std::collections::VecDeque::new());
fn clip_index(clips:&std::collections::VecDeque<Clip>,owner:u64,t:i32,path:&str,take:Take,live_sample:bool)->Option<usize>{
    clips.iter().enumerate().filter(|(_,c)|c.owner==owner&&c.path==path&&
        (if live_sample{-2..=2}else{0..=960}).contains(&(t-c.born)))
        .min_by_key(|(_,c)|(t.abs_diff(c.born),c.take!=take)).map(|(i,_)|i)
}
fn elapsed(t:i32,born:i32,now:f64,start:f64)->f64{
    let ticks=(t-born+1) as f64/64.;
    let clock=now-start;
    if (clock-ticks).abs()<=2./64.{clock.max(0.)}else{ticks}
}
// After a direct seek onto a body, the engine can rebuild the original
// model. Look up the already recorded take without writing to that pawn.
fn selected_agent(steam:u64,slot:usize)->Option<&'static str>{
    let id={
        let r=super::ROSTER.lock().ok()?;
        r.ids.iter().position(|v|match v {
            Some(super::players::Identity::Steam(s))=>steam!=0&&steam==*s,
            Some(super::players::Identity::Bot(i,_))=>steam==0&&slot==*i,
            None=>false
        }).unwrap_or(0)
    };
    let s=super::SETTINGS.lock().ok()?;
    AGENTS.get(super::choice(&s.agents,id) as usize).map(|a|a.1).filter(|p|!p.is_empty())
}
#[derive(Default)]struct Draw{source:u32,native:u32,copy:u32,pose:Vec<Bone>,origin:[f32;3],seed:i32,submitted:bool,attempts:u32,alias:u32,ao:u32,eye_ids:Option<[usize;4]>,eyes:Option<[(glam::Vec3,glam::Quat);3]>,
    clip_model:Option<&'static str>,source_match:bool,native_match:bool,prepared:bool,starting:bool}
struct World{last:i32,time:f64,on:bool,take:Take,clips:[i32;65],slots:[Life;65]}
static WORLD:LazyLock<Mutex<World>>=LazyLock::new(||Mutex::new(World{last:-1,time:0.,on:false,take:Take::default(),clips:[-1;65],slots:std::array::from_fn(|_|Life::default())}));
fn player_take(mut take:Take,clips:&[i32;65],r:&super::players::Roster,owner:u64,slot:usize)->Take{
    use super::players::Identity;
    if take.tuning.mode==1{
        let id=r.ids.iter().enumerate().position(|(i,id)|match id{
            Some(Identity::Steam(s))=>owner==*s,
            Some(Identity::Bot(native,name))=>owner==slot as u64&&*native==slot&&r.rows[i].name==*name,
            None=>false
        });
        if let Some(clip)=id.map(|i|clips[i]).filter(|&v|v>=0){take.tuning.clip=clip;}
    }
    take
}
static DRAW:LazyLock<Mutex<[Draw;65]>>=LazyLock::new(||Mutex::new(std::array::from_fn(|_|Draw::default())));
static RETIRED:LazyLock<Mutex<HashSet<u32>>>=LazyLock::new(||Mutex::new(HashSet::new()));
static AO:LazyLock<Mutex<HashMap<usize,u32>>>=LazyLock::new(||Mutex::new(HashMap::new()));
static STATUS:Mutex<&str>=Mutex::new("Waiting for a new death");
fn status(s:&'static str){*STATUS.lock().unwrap()=s;}
#[no_mangle]
pub extern "C" fn CyclesDemoSubmittedSeedV1(seed:i32)->i32{
    let d=DRAW.lock().unwrap();
    let mut count=0;
    for v in d.iter(){
        if v.submitted&&v.copy!=0&&!v.pose.is_empty(){
            if v.seed!=seed{return -1}
            count+=1;
        }
    }
    count
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoPlayingClipV1(tuning:&rig::Tuning,out:&mut [u8;96]){
    out.fill(0);
    let Ok(w)=WORLD.try_lock()else{return};
    let Ok(d)=DRAW.try_lock()else{return};
    let latest=w.slots.iter().zip(d.iter()).filter(|(s,v)|s.copy!=0&&v.submitted&&v.copy==s.copy)
        .max_by_key(|(s,_)|s.born);
    let label=match latest{
        Some((s,_)) if s.take.tuning.mode==tuning.mode=>format!("{}  /  {}",s.clip,s.phase),
        Some(_)=>"Updating clip...".into(),
        None=>return,
    };
    let n=label.len().min(out.len()-1);
    out[..n].copy_from_slice(&label.as_bytes()[..n]);
}
pub fn report()->String{
    let mut buf=[0i8;512];unsafe{demo_corpse_status(buf.as_mut_ptr(),buf.len())};
    let native=unsafe{CStr::from_ptr(buf.as_ptr())}.to_string_lossy();
    let w=WORLD.lock().unwrap();let d=DRAW.lock().unwrap();let mut detail=String::new();
    for (slot,v) in d.iter().enumerate().filter(|(_,v)|v.copy!=0){
        detail.push_str(&format!(" seed={} born={} clip={:?} phase={:?}",w.slots[slot].take.seed,w.slots[slot].born,w.slots[slot].clip,w.slots[slot].phase));
        let mut b=[0i8;512];unsafe{demo_corpse_inspect(v.copy,b.as_mut_ptr(),b.len())};
        detail.push_str(&format!(" copy={}:{} pose={} attempts={} alias={} ao={} eyes={} origin={:?}",v.copy,unsafe{CStr::from_ptr(b.as_ptr())}.to_string_lossy(),v.pose.len(),v.attempts,v.alias,v.ao,v.eyes.is_some(),v.origin));
        if let Some((_,ids))=rig::joint_ids(&w.slots[slot].path){
            if let Some(head)=v.pose.get(ids[6] as usize){detail.push_str(&format!(" head={:?} headq={:?}",head.p,head.q));}
        }
    }
    format!("{}; time={:.6} samples={} copies={} posed={} steps={} {native}{detail}",*STATUS.lock().unwrap(),w.time,w.slots.iter().filter(|s|!s.bind.is_empty()).count(),d.iter().filter(|v|v.copy!=0).count(),d.iter().filter(|v|v.submitted).count(),w.slots.iter().map(|s|s.steps).sum::<u32>())
}
unsafe fn release(slot:usize,s:&mut Life){
    let copy=std::mem::take(&mut DRAW.lock().unwrap()[slot]).copy;
    if copy!=0{RETIRED.lock().unwrap().insert(copy);demo_corpse_remove(slot as u32,copy)}
    *s=Life::default();
}
pub(crate) fn canonical(p:&str)->Option<&'static str>{
    if !["agents/models/","characters/models/","models/cycles_demo/handsets/","models/cycles_demo/sockets/"].iter().any(|a|p.starts_with(a)){return None}
    AGENTS.iter().find(|a|!a.1.is_empty()&&a.1.rsplit('/').next()==p.rsplit('/').next()).map(|a|a.1)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseCountV1(p:*const c_char)->usize{
    if p.is_null(){return 0}CStr::from_ptr(p).to_str().ok().and_then(canonical).and_then(rig::joint_ids).map_or(0,|a|a.0)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseBeginV2(t:i32,available:bool,time:f64)->bool{
    RETIRED.lock().unwrap().retain(|&h|demo_corpse_alive(h));
    let (enabled,clips,take)={let s=super::SETTINGS.lock().unwrap();(t>=0&&s.physics!=0,s.death_clips,Take{
        seed:s.ragdoll_seed,tuning:if s.death.mode==0{rig::Tuning::DEFAULT}else{s.death}
    })};
    let mut w=WORLD.lock().unwrap();
    if t<0&&w.last>=0{CLIPS.lock().unwrap().clear()}
    w.take=take;
    w.clips=clips;
    if !enabled||!available||t<w.last||t-w.last>32{
        if w.on{for(i,s)in w.slots.iter_mut().enumerate(){release(i,s)}}
        status(if enabled&&!available{"Copy or collision service unavailable"}else{"Waiting for a new death"});
    }
    w.time=if time.is_finite()&&time>=0.{time}else{t as f64/64.};
    w.on=enabled&&available;w.last=t;w.on
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseResetV1(){
    let mut w=WORLD.lock().unwrap();for(i,s)in w.slots.iter_mut().enumerate(){release(i,s)}w.on=false;w.last=-1;
    CLIPS.lock().unwrap().clear();rig::cycles_rig_clear_samples();status("Waiting for a new death");
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseSourceV1(slot:usize)->u32{WORLD.lock().unwrap().slots.get(slot).map_or(0,|s|s.source)}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseLiveV1(out:&mut [u32;65])->i32{
    let w=WORLD.lock().unwrap();
    if !w.on||w.take.tuning.mode!=1{return -1}
    for (dst,s) in out.iter_mut().zip(&w.slots){
        *dst=if s.copy==0&&!s.bind.is_empty()&&s.tick==w.last{s.source}else{0};
    }
    w.last
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseCreatedV1(slot:u32,h:u32){if let Some(s)=DRAW.lock().unwrap().get_mut(slot as usize){s.copy=h;}}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpsePawnV1(slot:usize,source:u32,native:u32,t:i32,alive:bool,path:*const c_char,bones:*const Bone,count:usize,vel:*const [f32;3],force:*const [f32;3],hit:i32,steam:u64){
    if slot==0||slot>=65{return}let mut w=WORLD.lock().unwrap();if !w.on{return}let now=w.time;
    let World{take,clips,slots,..}=&mut *w;
    let s=&mut slots[slot];
    if source!=s.source||(alive&&s.copy!=0){release(slot,s);s.source=source;}
    if source==0{return}
    if s.owner==0||alive{s.owner=if steam!=0{steam}else{slot as u64}}
    let owner=s.owner;
    if alive{
        if (s.tick==t&&!s.bind.is_empty())||bones.is_null()||path.is_null()||vel.is_null()||!(19..=256).contains(&count){return}
        let Ok(p)=CStr::from_ptr(path).to_str()else{return};let Some(p)=canonical(p)else{return};let Some((n,ids))=rig::joint_ids(p)else{return};
        if count!=n{return}let pose=std::slice::from_raw_parts(bones,count);
        if !rig::usable_sample(pose,&ids){return}
        s.tick=t;s.path.clear();s.path.push_str(p);s.bind.clear();s.bind.extend_from_slice(pose);s.v=*vel;
        return
    }
    let take=player_take(*take,clips,&super::ROSTER.lock().unwrap(),owner,slot);
    let seed=take.seed;
    let mut clips=CLIPS.lock().unwrap();
    let fresh=s.copy==0&&!s.bind.is_empty()&&(0..=16).contains(&(t-s.tick));
    if s.copy==0&&!fresh{
        if path.is_null(){return}
        let Some(p)=CStr::from_ptr(path).to_str().ok().and_then(canonical)else{return};
        s.path=selected_agent(steam,slot).unwrap_or(p).to_owned();
    }
    let Some((_,ids))=rig::joint_ids(&s.path)else{return};
    let lookup=if s.copy==0{t}else{s.born};
    let cached=clip_index(&clips,owner,lookup,&s.path,take,fresh||s.copy!=0);
    let impulse=force.as_ref().copied().unwrap_or_default();
    let valid=glam::Vec3::from(impulse).length_squared();
    let late=cached.is_some_and(|i|!clips[i].replay.has_impact()&&t.abs_diff(clips[i].born)<=2&&valid.is_finite()&&valid>=0.001);
    if let Some(i)=cached{
        let c=&clips[i];
        if s.copy==0{s.bind.clone_from(&c.replay.skin);s.v=c.v;s.born=c.born;}
    }else if fresh{s.born=t}else{return}
    if t-s.born>960{release(slot,s);return}
    let index=if let Some(i)=cached.filter(|&i|clips[i].take==take&&!late){i}else{
        let (start,hit,force)=match cached{
            Some(i) if !late=>(clips[i].start,clips[i].hit,clips[i].force),
            Some(i)=>(clips[i].start,hit,impulse),
            None=>(now-1./64.,hit,impulse),
        };
        let Some(mut replay)=Replay::new(&s.path,&s.bind,&ids,s.v,owner,s.born,seed,hit,force)else{
            status("Initial pose rejected");return
        };
        replay.start_clip(take.tuning,s.v,owner,s.born,seed,hit,force);
        if late{clips.retain(|c|c.owner!=owner||c.born!=s.born||c.path!=s.path)}
        if clips.len()>=96{
            // Evict old takes first, never another currently playing body.
            if let Some(i)=clips.iter().position(|c|(c.owner==owner&&c.take!=take)||!(0..=960).contains(&(t-c.born))){clips.remove(i);}
            else{clips.pop_front();}
        }
        clips.push_back(Clip{owner,born:s.born,start,path:s.path.clone(),v:s.v,take,force,hit,replay});
        clips.len()-1
    };
    let c=&mut clips[index];
    if s.copy==0{
        let p=CString::new(s.path.clone()).unwrap();
        let origin=s.bind[ids[0] as usize].p;
        s.copy=demo_corpse_spawn(slot as u32,p.as_ptr(),&origin);
        if s.copy==0{status("Local prop creation failed");release(slot,s);return}
        {let mut d=DRAW.lock().unwrap();d[slot].copy=s.copy;d[slot].eye_ids=rig::eye_ids(&s.path);}
    }
    {let mut d=DRAW.lock().unwrap();
        if d[slot].native!=native{d[slot].native_match=false;}
        d[slot].native=native;d[slot].source=source;
    }
    if s.steps>0&&s.tick==t&&s.time==now&&s.take==take&&!late{return}
    let mut pose=vec![Bone::default();c.replay.skin.len()];
    let seconds=elapsed(t,s.born,now,c.start);
    let Ok(steps)=c.replay.at(seconds,native as usize as *mut c_void,demo_corpse_sweep,&mut pose)else{
        clips.remove(index);status("Map collision query failed");release(slot,s);return
    };
    s.clip=c.replay.clip_name();
    s.phase=c.replay.phase(seconds);
    drop(clips);
    s.steps=steps;s.take=take;s.tick=t;s.time=now;let origin=pose[ids[0] as usize].p;
    if !demo_corpse_move(slot as u32,s.copy,&origin,pose.as_ptr(),pose.len()){status("Copy lost");release(slot,s);return}
    let mut d=DRAW.lock().unwrap();let draw=&mut d[slot];
    draw.pose=pose;draw.origin=origin;draw.seed=seed;
    draw.clip_model=if take.tuning.mode==1{canonical(&s.path)}else{None};
    draw.starting=t.abs_diff(s.born)<=2;
    draw.source_match=draw.clip_model.is_some()&&!path.is_null()&&CStr::from_ptr(path).to_str().ok().and_then(canonical)==draw.clip_model;
    draw.native_match=native==source&&draw.source_match;
    status("Custom body");
}
// CS2 may create the separate client ragdoll inside its frame callback,
// after the game-thread death sample. Bind that handle before rendering.
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseNativeV1(slot:usize,source:u32,native:u32,path:*const c_char){
    let mut d=DRAW.lock().unwrap();
    let Some(s)=d.get_mut(slot)else{return};
    if s.source!=source||s.copy==0||matches!(native,0|u32::MAX){return}
    s.native=native;
    s.native_match=s.clip_model.is_some()&&!path.is_null()&&CStr::from_ptr(path).to_str().ok().and_then(canonical)==s.clip_model;
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpsePreparedV1(h:u32){
    if let Some(s)=DRAW.lock().unwrap().iter_mut().find(|s|s.copy==h&&h!=0){s.prepared=true;}
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseCopyV1(slot:usize)->u32{DRAW.lock().unwrap().get(slot).map_or(0,|s|s.copy)}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseRestV1(h:u32,bones:*const Bone,count:usize){
    if bones.is_null()||count>256{return}
    let mut d=DRAW.lock().unwrap();
    let Some(s)=d.iter_mut().find(|s|s.copy==h&&h!=0&&s.eyes.is_none())else{return};
    let Some(ids)=s.eye_ids else{return};if ids.iter().any(|&i|i>=count){return}
    let bones=std::slice::from_raw_parts(bones,count);
    let head=bones[ids[0]];let q=glam::Quat::from_array(head.q);let p=glam::Vec3::from_array(head.p);
    if !p.is_finite()||!(0.9..1.1).contains(&q.length_squared()){return}
    let eyes=std::array::from_fn(|i|{
        let b=bones[ids[i+1]];
        (q.conjugate()*(glam::Vec3::from_array(b.p)-p),q.conjugate()*glam::Quat::from_array(b.q))
    });
    if eyes.iter().any(|(p,q)|!p.is_finite()||!q.is_finite()||!(0.9..1.1).contains(&q.length_squared())){return}
    if eyes[..2].iter().any(|(p,_)|!(2.5..8.).contains(&p.length())){return}
    s.eyes=Some(eyes);
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseAoBindV1(proxy:usize,h:u32){
    let mut ao=AO.lock().unwrap();
    // A living pawn's AO proxy can be cached before its death. Remember that
    // owner now, but decide visibility only when its posed copy is submitted.
    if proxy!=0&&!matches!(h,0|u32::MAX){
        if ao.len()<4096||ao.contains_key(&proxy){ao.insert(proxy,h);}
    }else{ao.remove(&proxy);}
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseAoHiddenV1(proxy:usize)->bool{
    let h=AO.lock().unwrap().get(&proxy).copied();
    let Some(h)=h else{return false};
    let mut d=DRAW.lock().unwrap();
    if let Some(s)=d.iter_mut().find(|s|s.submitted&&(s.source==h||s.native==h)){
        s.ao=s.ao.saturating_add(1);true
    }else{false}
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseFlagsV1(h:u32,flags:u64)->u64{
    if RETIRED.lock().unwrap().contains(&h){return flags|(1<<60)}
    if DRAW.lock().unwrap().iter().any(|s|s.copy==h&&h!=0&&!s.pose.is_empty()){flags&!(1<<60)}else{flags}
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpsePoseV1(h:u32,out:*mut Bone,cap:usize,origin:*mut [f32;3],rendering:bool)->i32{
    let mut borrowed=false;
    CyclesDemoCorpsePoseV2(h,out,cap,origin,rendering,&mut borrowed)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpsePoseV2(h:u32,out:*mut Bone,cap:usize,origin:*mut [f32;3],rendering:bool,borrowed:&mut bool)->i32{
    *borrowed=false;
    if h==0||h==u32::MAX{return 0}
    if RETIRED.lock().unwrap().contains(&h){return -1}
    let mut d=DRAW.lock().unwrap();
    for s in d.iter_mut(){
        if rendering&&s.copy!=0&&s.copy&0x7fff==h&0x7fff{s.alias=h;}
        let bridge=s.source==h||s.native==h;
        if bridge{
            if s.submitted{return -1}
            if s.clip_model.is_none()||s.pose.is_empty(){return 0}
            if !(s.source==h&&s.source_match||s.native==h&&s.native_match){
                return if s.prepared&&s.starting{-1}else{0}
            }
        }
        if s.copy==h||bridge{
        if rendering&&!bridge{s.attempts=s.attempts.saturating_add(1);}
        if s.pose.is_empty()||s.pose.len()>cap||out.is_null()||origin.is_null()||(!bridge&&s.eye_ids.is_some()&&s.eyes.is_none()){return -1}
        std::ptr::copy_nonoverlapping(s.pose.as_ptr(),out,s.pose.len());
        // The live pawn can leave shader-only eye bones stale. Anchor the copy's
        // native eye bind to its solved head rather than replaying those values.
        if let (Some(ids),Some(eyes))=(s.eye_ids,s.eyes){
            let head=s.pose[ids[0]];let q=glam::Quat::from_array(head.q);
            for (i,(p,r)) in eyes.iter().enumerate(){
                let b=&mut *out.add(ids[i+1]);b.p=(glam::Vec3::from_array(head.p)+q*(*p)).to_array();b.q=(q*(*r)).normalize().to_array();
            }
        }
        *origin=s.origin;
        *borrowed=bridge;
        return s.pose.len() as i32
    }}0
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseDrawV1(h:u32,out:*mut Bone,cap:usize,origin:*mut [f32;3])->i32{
    CyclesDemoCorpsePoseV1(h,out,cap,origin,true)
}
#[no_mangle]pub extern "C" fn CyclesDemoCorpseSubmittedV1(h:u32,ok:bool){if let Some(d)=DRAW.lock().unwrap().iter_mut().find(|s|s.copy==h){d.submitted=ok;if !ok{d.prepared=false}}}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseEmittedV1(h:u32,before:i32,after:i32,layer:*const c_char){
    if layer.is_null()||before<0||after<=before{return}
    let Ok(layer)=CStr::from_ptr(layer).to_str()else{return};
    if layer.contains("Forward"){CyclesDemoCorpseSubmittedV1(h,true)}
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoCorpseMatricesV1(pose:*const Bone,n:usize,out:*mut [f32;12])->bool{
    if pose.is_null()||out.is_null()||n==0||n>256{return false}
    let p=std::slice::from_raw_parts(pose,n);
    if p.iter().any(|b|b.p.iter().chain(b.q.iter()).any(|f|!f.is_finite())||!(0.9..1.1).contains(&b.q.iter().map(|f|f*f).sum::<f32>())){return false}
    for(b,m)in p.iter().zip(std::slice::from_raw_parts_mut(out,n)){
        let [x,y,z,w]=b.q;let [px,py,pz]=b.p;
        *m=[1.-2.*(y*y+z*z),2.*(x*y-w*z),2.*(x*z+w*y),px,
            2.*(x*y+w*z),1.-2.*(x*x+z*z),2.*(y*z-w*x),py,
            2.*(x*z-w*y),2.*(y*z+w*x),1.-2.*(x*x+y*y),pz];
    }true
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn different_players_can_inherit_force_auto_or_override_on_the_same_tick(){
        let mut r=super::super::players::Roster::new();
        let mut rows=[super::super::players::EMPTY;65];
        for i in 1..=3{rows[i].steam=500+i as u64;rows[i].name[0]=i as u8;}
        r.update(&rows);
        rows.swap(1,3);r.update(&rows);
        let mut clips=[-1;65];clips[1]=9;clips[2]=0;
        let mut base=Take::default();base.tuning.mode=1;base.tuning.clip=4;
        assert_eq!(player_take(base,&clips,&r,501,3).tuning.clip,9);
        assert_eq!(player_take(base,&clips,&r,502,2).tuning.clip,0);
        assert_eq!(player_take(base,&clips,&r,503,1).tuning.clip,4);
        base.tuning.mode=0;
        assert!(player_take(base,&clips,&r,501,3)==base);
    }
    #[test]fn first_clip_pose_reaches_late_native_before_copy_colour_pass(){
        let path=c"agents/models/tm_leet/tm_leet_variantf.vmdl";
        let model=canonical(path.to_str().unwrap()).unwrap();
        let (pose,ids)=rig::tests::fixture(glam::Quat::IDENTITY,glam::Vec3::Z*64.);
        let mut out=vec![Bone::default();pose.len()];
        let mut origin=[0.;3];let mut borrowed=false;
        let head=ids[6] as usize;
        let expected=pose[head].p;
        DRAW.lock().unwrap()[42]=Draw{source:501,native:501,copy:502,clip_model:Some(model),
            source_match:true,starting:true,pose,..Default::default()};
        unsafe{
            CyclesDemoCorpseNativeV1(42,501,503,path.as_ptr());
            for h in [501,503]{
                assert_eq!(CyclesDemoCorpsePoseV2(h,out.as_mut_ptr(),out.len(),&mut origin,true,&mut borrowed),out.len() as i32);
                assert!(borrowed);assert_eq!(out[head].p,expected);
            }
            CyclesDemoCorpseNativeV1(42,501,503,c"other.vmdl".as_ptr());
            assert_eq!(CyclesDemoCorpseDrawV1(503,out.as_mut_ptr(),out.len(),&mut origin),0);
            CyclesDemoCorpsePreparedV1(502);
            assert_eq!(CyclesDemoCorpseDrawV1(503,out.as_mut_ptr(),out.len(),&mut origin),-1);
            CyclesDemoCorpseEmittedV1(502,0,1,c"Characters Forward".as_ptr());
            assert_eq!(CyclesDemoCorpseDrawV1(501,out.as_mut_ptr(),out.len(),&mut origin),-1);
            assert_eq!(CyclesDemoCorpsePoseV2(502,out.as_mut_ptr(),out.len(),&mut origin,true,&mut borrowed),out.len() as i32);
            assert!(!borrowed);
        }
        DRAW.lock().unwrap()[42]=Draw::default();
    }
    #[test]fn a_copy_must_submit_before_the_original_is_hidden(){
        CyclesDemoCorpseAoBindV1(0xcafe,23);
        let mut d=DRAW.lock().unwrap();d[1]=Draw{source:23,native:24,copy:25,..Default::default()};drop(d);
        unsafe{
            assert_eq!(CyclesDemoCorpseDrawV1(23,std::ptr::null_mut(),0,std::ptr::null_mut()),0);
            let mut native=[Bone::default();4];
            for b in &mut native{b.q=[0.,0.,0.,1.];}
            native[1].p=[3.,1.,2.];native[2].p=[3.,-1.,2.];native[3].p=[100.,0.,0.];
            let mut pose=native;
            pose[0].p=[10.,20.,30.];
            pose[0].q=glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2).to_array();
            for b in &mut pose[1..]{b.p=[999.;3];}
            {let mut d=DRAW.lock().unwrap();d[1].pose=pose.to_vec();d[1].eye_ids=Some([0,1,2,3]);}
            CyclesDemoCorpseRestV1(25,native.as_ptr(),native.len());
            let mut out=[Bone::default();4];let mut origin=[0.;3];
            assert_eq!(CyclesDemoCorpsePoseV1(25,out.as_mut_ptr(),4,&mut origin,false),4);
            assert!(glam::Vec3::from(out[1].p).distance(glam::vec3(9.,23.,32.))<0.001);
            assert!(glam::Vec3::from(out[2].p).distance(glam::vec3(11.,23.,32.))<0.001);
            assert_eq!(out[0].p,pose[0].p);
            DRAW.lock().unwrap()[1]=Draw{source:23,native:24,copy:25,..Default::default()};
            assert_eq!(CyclesDemoCorpseDrawV1(25,std::ptr::null_mut(),0,std::ptr::null_mut()),-1);
            let hidden=0x300042c100000001;
            assert_eq!(CyclesDemoCorpseFlagsV1(25,hidden),hidden);
            DRAW.lock().unwrap()[1].pose=vec![Bone::default()];
            assert_eq!(CyclesDemoCorpseFlagsV1(25,hidden),hidden&!(1<<60));
            assert_eq!(CyclesDemoCorpseFlagsV1(23,hidden),hidden);
            assert!(!CyclesDemoCorpseAoHiddenV1(0xcafe));
            CyclesDemoCorpseEmittedV1(25,2,2,c"Characters Forward".as_ptr());
            CyclesDemoCorpseEmittedV1(25,2,3,c"Shadow".as_ptr());
            assert_eq!(CyclesDemoCorpseDrawV1(23,std::ptr::null_mut(),0,std::ptr::null_mut()),0);
            CyclesDemoCorpseEmittedV1(25,2,3,c"Characters Forward".as_ptr());
            assert_eq!(CyclesDemoCorpseDrawV1(24,std::ptr::null_mut(),0,std::ptr::null_mut()),-1);
            assert!(CyclesDemoCorpseAoHiddenV1(0xcafe));
            CyclesDemoCorpseSubmittedV1(25,false);
            assert!(!CyclesDemoCorpseAoHiddenV1(0xcafe));
            CyclesDemoCorpseAoBindV1(0xcafe,35);
            assert!(!CyclesDemoCorpseAoHiddenV1(0xcafe));
            RETIRED.lock().unwrap().insert(25);
            assert_eq!(CyclesDemoCorpseFlagsV1(25,hidden&!(1<<60)),hidden);
            assert_eq!(CyclesDemoCorpseDrawV1(25,std::ptr::null_mut(),0,std::ptr::null_mut()),-1);
            RETIRED.lock().unwrap().remove(&25);
            assert_eq!(CyclesDemoCorpseDrawV1(23,std::ptr::null_mut(),0,std::ptr::null_mut()),0);
        }
        DRAW.lock().unwrap()[1]=Draw::default();
    }
    #[test]fn seek_uses_the_same_actor_model_and_most_recent_take(){
        let path="agents/models/tm_leet/tm_leet_variantf.vmdl";
        let (bind,ids)=rig::tests::fixture(glam::Quat::IDENTITY,glam::Vec3::Z*45.);
        let take=|owner,born,seed|Clip{owner,born,start:0.,path:path.into(),v:[0.;3],
            take:Take{seed,..Default::default()},force:[0.;3],hit:-1,replay:Replay::new(path,&bind,&ids,[0.;3],owner,born,seed,-1,[0.;3]).unwrap()};
        let clips=[take(1,100,1),take(1,100,2),take(2,120,1),take(1,300,1)].into();
        let clip_index=|clips,owner,t,path,seed,live|super::clip_index(clips,owner,t,path,Take{seed,..Default::default()},live);
        assert_eq!(clip_index(&clips,1,118,path,2,false),Some(1));
        assert_eq!(clip_index(&clips,1,118,path,2,true),None);
        assert_eq!(clip_index(&clips,1,102,path,1,true),Some(0));
        assert_eq!(clip_index(&clips,1,301,path,2,false),Some(3));
        assert_eq!(clip_index(&clips,1,99,path,1,false),None);
        assert_eq!(clip_index(&clips,3,121,path,1,false),None);
        assert_eq!(clip_index(&clips,1,121,"another",1,false),None);
        assert_eq!(clip_index(&clips,1,1261,path,1,false),None);
    }
    #[test]fn scene_matrices_keep_world_translation_and_reject_invalid_pose(){
        let mut b=Bone::default();b.p=[10.,20.,30.];b.q=[0.,0.,0.,1.];let mut m=[0.;12];
        unsafe{
            assert!(CyclesDemoCorpseMatricesV1(&b,1,&mut m));assert_eq!(m,[1.,0.,0.,10.,0.,1.,0.,20.,0.,0.,1.,30.]);
            b.q=[0.;4];let before=m;assert!(!CyclesDemoCorpseMatricesV1(&b,1,&mut m));assert_eq!(m,before);
        }
    }
}
