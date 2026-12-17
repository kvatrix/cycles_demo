//! Clip-space sampling and solid playback, adapted from SourceMVM's
//! DeathAnimationsMath. The demo solver owns collision response throughout.
use super::{Body,Quat,V,X,H,PARAM,swing,limit_tip};
use crate::death_pack;

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub struct Tuning {
    pub mode:i32,
    pub clip:i32,
    pub blend_in:f32,
    // Older presets stored seconds in 0..1. Keep their normalized slider
    // position on migration, e.g. the old 0.15 s default becomes 15%.
    #[serde(alias="blend_out")]
    pub blend_out_fraction:f32,
    pub strength:f32,
}
impl Tuning {
    pub const DEFAULT:Self=Self{mode:0,clip:0,blend_in:0.1,blend_out_fraction:0.15,strength:1.};
    pub fn valid(self)->bool{
        (0..=1).contains(&self.mode)&&(0..=MAX_CLIP).contains(&self.clip)
            &&(0.0..=1.).contains(&self.blend_in)&&(0.0..=1.).contains(&self.blend_out_fraction)
            &&(0.1..=1.).contains(&self.strength)
    }
}
impl Default for Tuning{fn default()->Self{Self::DEFAULT}}

#[no_mangle]
pub extern "C" fn CyclesDemoDeathBanksV1()->u32{
    if !death_pack::available(){return 0}
    (0..4).fold(0,|mask,i|mask|((death_pack::has_source(i) as u32)<<i))
}

include!("death_catalog.inc");
pub const MAX_CLIP:i32=TAKES.len() as i32+4;
fn take_index(id:i32)->Option<usize>{
    match id{1..=4=>Some((id-1) as usize),9..=MAX_CLIP=>Some((id-5) as usize),_=>None}
}
#[no_mangle]
pub extern "C" fn CyclesDemoDeathNameV1(id:i32,out:&mut [u8;48])->bool{
    let Some(i)=take_index(id)else{return false};
    let s=TAKES[i].as_bytes();
    out.fill(0);out[..s.len()].copy_from_slice(s);true
}
const ORDER:[usize;15]=[3,4,1,2,14,0,7,10,11,8,9,12,13,5,15];
// Blender Asset Manager v1 sheets: eight 128px frames per row at 10 fps.
const PREVIEW_FRAMES:[i32;TAKES.len()]=[22,21,32,20,32,20,28,27,26,32,30,21,27,21,24,19,32,22,26,19];
#[no_mangle]
pub extern "C" fn CyclesDemoDeathPreviewV1(id:i32,elapsed:f64,rows:&mut i32)->i32{
    let Some(i)=take_index(id)else{return -1};
    let count=PREVIEW_FRAMES[i];
    if elapsed<0.{*rows=3;return i as i32}
    *rows=(count+7)/8;
    (elapsed*10.) as i32%count
}
fn yaw(side:V)->f32{(-side.x).atan2(side.y)}
fn smooth(t:f32)->f32{let u=t.clamp(0.,1.);u*u*(3.-2.*u)}
struct Cast{fps:f32,frames:Vec<(V,[Quat;16])>}
impl Cast{
    fn duration(&self)->f32{(self.frames.len()-1) as f32/self.fps}
    fn sample(&self,t:f32)->(V,[Quat;16]){
        let f=(t*self.fps).clamp(0.,(self.frames.len()-1) as f32);
        let i=(f as usize).min(self.frames.len()-2);
        let u=f-i as f32;
        let (p,a)=self.frames[i];let (q,b)=self.frames[i+1];
        (p.lerp(q,u),std::array::from_fn(|j|a[j].slerp(b[j],u).normalize()))
    }
}
fn builtins()->&'static [Cast;TAKES.len()]{
    static BANK:std::sync::OnceLock<[Cast;TAKES.len()]>=std::sync::OnceLock::new();
    BANK.get_or_init(||{
        let mut words=include_bytes!("../assets/mw2_deaths.bin").chunks_exact(4);
        let mut read=||f32::from_le_bytes(words.next().unwrap().try_into().unwrap());
        std::array::from_fn(|_|{
            let fps=read();let n=read().to_bits();
            let frames=(0..n).map(|_|(V::new(read(),read(),read()),
                std::array::from_fn(|_|Quat::from_xyzw(read(),read(),read(),read())))).collect();
            Cast{fps,frames}
        })
    })
}
fn track_velocity(current:V,feed:V,error:V,accel:f32,limit:f32)->V{
    let gain=(0.25/H).min((2.*accel/error.length().max(1e-6)).sqrt());
    let drive=(feed+error*gain).clamp_length_max(limit);
    (current+(drive-current).clamp_length_max(accel*H)).clamp_length_max(limit)
}
enum Track{
    Original(usize),
    Pack{index:usize,base:V},
}
pub(super) struct Motion{
    tuning:Tuning,track:Track,rotation:Quat,carry:V,end:f32,
    previous:[X;16],lift:f32,wall:V,wall_hits:u8,fade_start:Option<f32>,
}
impl Motion{
    pub(super) fn new(body:&Body,tuning:Tuning,velocity:V,key:u32,hit:i32,force:V)->Option<Self>{
        if tuning.mode==0||!tuning.valid(){return None}
        let b=&body.bind;
        let hip=|i:usize|b[i].point(body.joints[i].b);
        let facing=yaw(hip(3)-hip(1));
        let mut rotation=Quat::from_rotation_z(facing);
        let incoming=rotation.conjugate()*-force;
        let side=if !incoming.is_finite()||incoming.truncate().length_squared()<0.001{0}
            else if incoming.x.abs()>=incoming.y.abs(){if incoming.x>0.{1}else{2}}
            else if incoming.y>0.{3}else{4};
        let category=match body.map.get(hit as usize).copied(){
            Some(("neck_0",_))=>2,Some((_,14))=>1,Some((_,10|11|12))=>4,Some((_,8|9|13))=>5,
            Some((_,3|4|5))=>6,Some((_,1|2|15))=>7,Some(_)=>3,None=>0
        };
        let stance=if b[0].p.z-hip(5).z.min(hip(15).z)<27.{1}
            else if velocity.truncate().length()>130.{3}else{0};
        let pick=|source|death_pack::pick(source,category,side,stance,key);
        let external=match tuning.clip{
            0=>(0..4).find_map(|i|pick((key.wrapping_add(i))%4)),
            5..=8=>pick((tuning.clip-5) as u32),
            _=>None,
        };
        let (track,end)=if let Some(index)=external{
            let start=death_pack::sample(index,0.);
            rotation=Quat::from_rotation_z(facing-yaw(start[0].0-start[2].0));
            (Track::Pack{index,base:start[5].0},death_pack::duration(index).min(12.))
        }else{
            let id=take_index(tuning.clip).unwrap_or_else(||{
                let pool:&[usize]=match (stance,category,side){
                    (1,_,_)=>&[14,15],(3,_,_)=>&[11,12,13],
                    (_,1|2,_)=>&[4,5,6],(_,4|5,_)=>&[2,3,18],(_,6|7,_)=>&[8,10,16],
                    (_,_,1)=>&[0,7,9,17],(_,_,2)=>&[1,10],(_,_,3|4)=>&[2,3,18],
                    // The rooftop take needs a ledge; keep it manual.
                    _=>&[0,1,2,3,7,8,9,10,16,17,18],
                };
                pool[key as usize%pool.len()]
            });
            // Vary the approach angle without reversing the recorded hit side.
            let phase=key.wrapping_mul(0x9e3779b9) as f32/u32::MAX as f32;
            rotation*=Quat::from_rotation_z((phase-0.5)*0.72);
            (Track::Original(id),builtins()[id].duration())
        };
        let carry=if body.launched {body.parts.iter().zip(PARAM).map(|(p,k)|p.v*k.1).sum::<V>()
            /PARAM.iter().map(|k|k.1).sum::<f32>()}else{velocity};
        Some(Self{tuning,track,rotation,carry:carry.clamp_length_max(400.),end,previous:*b,lift:0.,
            wall:V::ZERO,wall_hits:0,fade_start:None})
    }
    pub(super) fn name(&self)->&'static str{
        match self.track{Track::Original(i)=>TAKES[i],Track::Pack{index,..}=>death_pack::name(index)}
    }
    fn target(&self,body:&Body,t:f32)->[X;16]{
        let mut pose=body.bind;
        let rot=self.rotation;
        match self.track{
            Track::Original(id)=>{
                let (root,angles)=builtins()[id].sample(t);
                pose[0].p+=rot*root;
                for (p,q) in pose.iter_mut().zip(angles){p.q=(rot*q).normalize();}
            }
            Track::Pack{index,base}=>{
                let sampled=death_pack::sample(index,t);
                for (j,i) in ORDER.into_iter().enumerate(){
                    pose[i].p=body.bind[0].p+rot*(sampled[j].0-base);
                    pose[i].q=(rot*sampled[j].1).normalize();
                }
                // Fit the clip's body centres to the editor's shorter/longer
                // links. Preserve authored twist and steer the link toward
                // the sampled child anchor, never stretch a skinning bone.
                for i in [1,2,3,4,8,9,10,11,7]{
                    let child=match i{1=>2,2=>15,3=>4,4=>5,8=>9,9=>13,10=>11,11=>12,_=>14};
                    let j=body.joints[child];
                    let start=pose[i].point(body.joints[i].b);
                    let to=pose[child].point(j.b)-start;
                    let from=pose[i].point(j.a)-start;
                    if let (Some(a),Some(b))=(from.try_normalize(),to.try_normalize()){
                        let fit=Quat::from_rotation_arc(a,b);
                        pose[i].q=(fit*pose[i].q).normalize();
                        if matches!(child,5|12|13|15){pose[child].q=(fit*pose[child].q).normalize();}
                    }
                }
                // Cycles splits the SourceMVM pelvis-to-chest link in two.
                let lower=pose[0].q*Quat::from_array(super::REST_REL[6]);
                let upper=pose[7].q*Quat::from_array(super::REST_REL[7]).conjugate();
                pose[6].q=lower.slerp(upper,0.5).normalize();
            }
        }
        let blend=smooth(t/self.tuning.blend_in.max(H));
        let target=pose;
        for i in 0..16{
            pose[i]=body.bind[i].mix(target[i],blend);
            if i==0{
                pose[i].p+=self.carry*(0.08*(1.-(-t/0.08).exp())*(1.-blend));
            }else{
                let j=body.joints[i];
                let parent=PARAM[i].0 as usize;
                if matches!(i,5|12|13|15){
                    // Opposite shortest arcs in world space can fold a boot
                    // through its shin during blend-in. Blend the local joint.
                    let from=body.bind[parent].q.conjugate()*body.bind[i].q;
                    let to=target[parent].q.conjugate()*limit_tip(i,target[parent].q,target[i].q);
                    let q=(pose[parent].q*from.slerp(to,blend)).normalize();
                    pose[i].q=limit_tip(i,pose[parent].q,q);
                }
                pose[i].p=pose[parent].point(j.a)-pose[i].q*j.b;
            }
        }
        for x in &mut pose{x.p+=self.wall+V::Z*self.lift;}
        pose
    }
    fn fade_duration(&self)->f32{self.end*self.tuning.blend_out_fraction}
    fn weight(&self,t:f32)->f32{
        if t>=self.end{return 0.}
        let fade=self.fade_duration();
        let mut weight=self.tuning.strength;
        if fade>0.{weight*=smooth((self.end-t)/fade);}
        if let Some(start)=self.fade_start{
            if t>=start{weight*=if fade>0.{1.-smooth((t-start)/fade)}else{0.};}
        }
        weight
    }
    pub(super) fn phase(&self,t:f32)->&'static str{
        if self.weight(t)<=0.001{"Physics"}else if t>=self.end-self.fade_duration()||self.fade_start.is_some_and(|s|t>=s){"Blend out"}
        else if t<self.tuning.blend_in{"Blend in"}else if self.tuning.strength<0.999{"Drive"}else{"Clip"}
    }
    // At full weight play the actual sample, including its finite-difference
    // velocity. Resolve ground support as one translation of the linked pose.
    pub(super) fn play_free(&mut self,body:&mut Body,t:f32,
        mut contact:impl FnMut(V,V,f32)->Result<Option<(V,V)>,()>)->Result<bool,()>{
        if self.weight(t)<0.999{return Ok(false)}
        let mut next=self.target(body,(t+H).min(self.end));
        let decay=self.lift.min(H*24.);
        let mut lift=0f32;
        let mut shift=V::ZERO;
        for x in &mut next{x.p.z-=decay;}
        for (i,(p,x)) in body.parts.iter().zip(next).enumerate(){
            for &local in &p.points[..p.count]{
                let end=x.point(local);
                if let Some((plane,n))=contact(p.x.point(local),end,p.r)?{
                    if n.z>=0.7{lift=lift.max((plane-end).dot(n)/n.z);}
                    else if matches!(i,0|6|7|14){
                        let horizontal=V::new(n.x,n.y,0.);
                        let depth=(plane-end-shift).dot(n);
                        if depth>0. && horizontal.length_squared()>0.1{
                            shift+=horizontal*(depth/horizontal.length_squared());
                        }
                    }
                }
            }
        }
        lift=lift.min(2.).min((8.-self.lift+decay).max(0.));
        self.lift+=lift-decay;
        self.wall+=shift;
        if t>=4./64. && shift.length_squared()>0.0001 && self.wall.length()>4.{
            self.wall_hits+=1;
            if self.wall_hits>=2{self.fade_start.get_or_insert(t+H);}
        }else{self.wall_hits=0;}
        for x in &mut next{x.p+=shift+V::Z*lift;}
        for (p,x) in body.parts.iter_mut().zip(next){
            p.old=p.x;
            let dt=(self.end-t).clamp(0.0001,H);
            p.v=((x.p-p.x.p)/dt).clamp_length_max(600.);
            p.w=(swing(x.q*p.x.q.conjugate())/dt).clamp_length_max(1440f32.to_radians());
            p.x=x;
        }
        body.quiet=0;
        body.settled_steps=0;
        body.ticks+=1;
        self.previous=next;
        Ok(true)
    }
    pub(super) fn drive(&mut self,body:&mut Body,t:f32){
        if self.weight(t)<=0.001{return}
        let next=self.target(body,(t+H).min(self.end));
        let power=self.weight(t).powi(2);
        for i in 0..16{
            let p=&mut body.parts[i];
            let old=self.previous[i];
            let error=old.p-p.x.p;
            p.v=track_velocity(p.v,(next[i].p-old.p)/H,error,6000.*power,2500.);
            p.w=track_velocity(p.w,swing(next[i].q*old.q.conjugate())/H,
                swing(old.q*p.x.q.conjugate()),15000f32.to_radians()*power,3600f32.to_radians());
        }
        self.previous=next;
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use super::super::{tests::fixture,Hit,Replay};
    use std::ffi::c_void;
    const MODEL:&str="agents/models/tm_leet/tm_leet_variantf.vmdl";
    unsafe extern "C" fn floor(_: *mut c_void,a:*const [f32;3],b:*const [f32;3],r:f32,h:*mut Hit)->bool{
        let (a,b)=(V::from(*a),V::from(*b));
        if b.z<r&&b.z<a.z{
            let hit=a.lerp(b,((a.z-r)/(a.z-b.z)).clamp(0.,1.));
            *h=Hit{end:[hit.x,hit.y,r],normal:[0.,0.,1.],kind:1};
        }
        true
    }
    #[test]
    fn tumbleforward_keeps_both_boot_tips_on_the_ankles(){
        let (mut bind,ids)=fixture(Quat::from_rotation_z(1.7),V::new(1220.,-960.,0.));
        let map=super::super::rig(MODEL).unwrap().0;
        let toes=["ball_l","ball_r"].map(|n|map.iter().position(|v|v.0==n).unwrap());
        // A previous LOD sample can be finite, have a unit quaternion and pass
        // every long-bone length check, yet be nowhere near this frame's ankle.
        bind[toes[0]].p[0]+=22.;
        bind[toes[1]].q=Quat::from_rotation_z(2.8).to_array();
        let mut r=Replay::new(MODEL,&bind,&ids,[0.;3],34,800,0,-1,[0.;3]).unwrap();
        r.start_clip(Tuning{mode:1,clip:2,..Default::default()},[0.;3],34,800,0,-1,[0.;3]);
        assert_eq!(r.clip_name(),"stand_death_tumbleforward");
        let mut pose=bind.clone();
        let mut worst=0f32;
        for frame in (0..=660).chain((0..660).rev().step_by(5)){
            unsafe{r.at(frame as f64/240.,std::ptr::null_mut(),floor,&mut pose).unwrap();}
            for (toe,index,side) in [(toes[0],15,1.),(toes[1],18,-1.)]{
                let ankle=pose[ids[index] as usize];
                let q=Quat::from_array(ankle.q);
                let local=q.conjugate()*(V::from(pose[toe].p)-V::from(ankle.p));
                worst=worst.max(local.distance(V::X*(side*6.33)));
                assert!(worst<0.002,"frame {frame}, {} local offset {local:?}",map[toe].0);
                let rel=q.conjugate()*Quat::from_array(pose[toe].q);
                assert!(rel.dot(Quat::from_rotation_z(0.502)).abs()>0.99999);
            }
        }
        println!("Maximum boot offset error: {worst}");
    }
    #[test]
    fn full_skin_survives_missing_lod_bones_across_agents_and_clips(){
        use super::super::{rig,joint_ids,skin_ids,LINKS,Bone,joint_error,REST_REL};
        let (reference,_)=fixture(Quat::from_rotation_z(-0.88),V::new(1225.,-1165.,0.));
        let source=rig(MODEL).unwrap().0;
        let mut worst=0f32;
        let mut tested=0;
        for (index,&(_,path)) in crate::AGENTS.iter().skip(1).enumerate(){
            let (map,correction)=rig(path).unwrap();
            let links=skin_ids(path).unwrap();
            let (_,ids)=joint_ids(path).unwrap();
            let mut bind:Vec<_>=map.iter().map(|&(name,_)|{
                source.iter().position(|v|v.0==name).map_or_else(Bone::default,|i|reference[i])
            }).collect();
            for (i,&(name,_)) in map.iter().enumerate(){
                if ids.contains(&(i as i32)) || matches!(name,"root_motion"|"wpnpivot"|"wpn"|"clavicle_l"|"clavicle_r"){continue}
                if i%2==0{bind[i].p[1]-=72.;}
                else{bind[i]=Bone{p:[f32::NAN;3],q:[0.;4],scale:f32::NAN};}
            }
            let clip=(1..=4).chain(9..=MAX_CLIP).nth(index%TAKES.len()).unwrap();
            let mut r=Replay::new(path,&bind,&ids,[0.;3],34,800,0,-1,[0.;3]).unwrap();
            r.start_clip(Tuning{mode:1,clip,..Default::default()},[0.;3],34,800,0,-1,[0.;3]);
            let end=r.motion.as_ref().unwrap().end as f64;
            let mut pose=bind.clone();
            let mut matrices=vec![[0f32;12];map.len()];
            let mut paused=None;
            for t in [0.,0.047,0.163,end*0.68,end*0.93,end+0.38,0.163,0.163]{
                unsafe{
                    r.at(t,std::ptr::null_mut(),floor,&mut pose).unwrap();
                    assert!(crate::corpse::CyclesDemoCorpseMatricesV1(pose.as_ptr(),pose.len(),matrices.as_mut_ptr()));
                }
                if t==0.163{
                    if let Some(ref previous)=paused{assert_eq!(previous,&matrices);}
                    paused=Some(matrices.clone());
                }
                for (i,&link) in links.iter().enumerate(){
                    let (p,v,_)=LINKS[link as usize];
                    if matches!(map[i].0,"root_motion"|"pelvis"|"wpnpivot"|"wpn"){continue}
                    let m=matrices[p as usize];
                    let point=|k|m[k]*v[0]+m[k+1]*v[1]+m[k+2]*v[2]+m[k+3];
                    let expected=V::new(point(0),point(4),point(8));
                    let error=expected.distance(pose[i].p.into());
                    assert!(error<0.004,"{path} clip {clip} t={t} {} error={error}",map[i].0);
                    worst=worst.max(error);
                }
                let part=|i:usize|Quat::from_array(pose[r.body.indices[i]].q)*Quat::from_array(correction[i]);
                for i in [5,12,13,15]{
                    let neutral=part(PARAM[i].0 as usize)*Quat::from_array(REST_REL[i]);
                    let rel=(neutral.conjugate()*part(i)).normalize();
                    assert!(joint_error(i,rel).length()<0.0001,"{path} clip {clip}, joint {i} t={t}");
                }
            }
            tested+=1;
        }
        assert!(tested>=TAKES.len());
        println!("{tested} player models / {} clips, worst skin offset error: {worst}",TAKES.len());
    }
    #[test]
    fn percentage_tracks_actual_playable_length_including_trimmed_clips(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::ZERO);
        let b=Body::new(MODEL,&bind,&ids,V::ZERO).unwrap();
        for clip in (1..=4).chain(9..=MAX_CLIP){
            let tuning=Tuning{mode:1,clip,blend_out_fraction:0.2,..Default::default()};
            let mut m=Motion::new(&b,tuning,V::ZERO,0,-1,V::ZERO).unwrap();
            assert_eq!(m.phase(m.end*0.79),"Clip");
            assert_eq!(m.phase(m.end*0.81),"Blend out");
            assert!((m.weight(m.end*0.9)-0.5).abs()<0.00001);
            assert_eq!(m.weight(m.end),0.);
            m.tuning.blend_out_fraction=0.;
            assert_eq!(m.weight(m.end*0.999),1.);
            m.tuning.blend_out_fraction=1.;
            assert!((m.weight(m.end*0.5)-0.5).abs()<0.00001);
        }
    }
    #[test]
    fn clip_overrides_live_arm_and_survives_seek_to_published_bones(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::new(-682.,-2045.,94.));
        let mut raised=bind.clone();
        let map=super::super::rig(MODEL).unwrap().0;
        let pivot=V::from(bind[ids[7] as usize].p);
        let rot=Quat::from_rotation_y(-1.6);
        for (bone,(_,part)) in raised.iter_mut().zip(map){
            if matches!(*part,10..=12){
                bone.p=(pivot+rot*(V::from(bone.p)-pivot)).into();
                bone.q=(rot*Quat::from_array(bone.q)).to_array();
            }
        }
        assert!(V::from(raised[ids[9] as usize].p).distance(bind[ids[9] as usize].p.into())>10.);
        let sample=|input:&[super::super::Bone],clip|{
            let mut r=Replay::new(MODEL,input,&ids,[0.;3],34,800,0,ids[3],[0.;3]).unwrap();
            r.start_clip(Tuning{mode:1,clip,..Default::default()},[0.;3],34,800,0,ids[3],[0.;3]);
            let mut pose=input.to_vec();
            let mut at=|t|{
                unsafe{r.at(t,std::ptr::null_mut(),floor,&mut pose).unwrap();}
                let keys=[7,8,9,6].map(|i|V::from(pose[ids[i] as usize].p));
                (keys,r.phase(t))
            };
            let mid=at(0.50);
            assert_eq!(mid.1,"Clip");
            assert_eq!(at(2.6).1,"Physics");
            assert_eq!(at(0.50),mid);
            mid.0
        };
        let a=sample(&bind,9);
        let b=sample(&raised,9);
        let other=sample(&raised,2);
        for i in 0..4{assert!(a[i].distance(b[i])<0.01,"{a:?} vs {b:?}");}
        let wrist=b[2].distance(other[2]);
        let head=b[3].distance(other[3]);
        assert!(wrist>10.&&head>10.,"wrist {wrist}, head {head}");
    }
    #[test]
    fn moving_clip_keeps_authored_rotations_on_ground(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::ZERO);
        for clip in (1..=4).chain(9..=MAX_CLIP){
            let v=[185.,32.,0.];
            let mut r=Replay::new(MODEL,&bind,&ids,v,34,800,17,ids[3],[9000.,0.,0.]).unwrap();
            r.start_clip(Tuning{mode:1,clip,..Default::default()},v,34,800,17,ids[3],[9000.,0.,0.]);
            if clip==9{assert_eq!(r.clip_name(),"stand_death_face");}
            let mut pose=bind.clone();
            let m=r.motion.as_ref().unwrap();
            let last=((m.end-m.fade_duration())*120.).floor() as usize;
            for step in [18,(18+last)/2,last]{
                unsafe{r.at(step as f64/120.,std::ptr::null_mut(),floor,&mut pose).unwrap();}
                let target=r.motion.as_ref().unwrap().target(&r.body,step as f32*H);
                let error=[0,7,8,10,14].map(|i|target[i].q.angle_between(r.frames[step][i].q));
                assert!(error.iter().all(|e|*e<0.003),"clip {clip} step {step}: {error:?}");
            }
        }
    }
    #[test]
    fn clip_to_physics_has_continuous_motion_and_deterministic_seek(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*2.);
        let make=|clip,seed|{
            let tuning=Tuning{mode:1,clip,..Default::default()};
            let mut r=Replay::new(MODEL,&bind,&ids,[0.;3],34,800,seed,ids[3],[0.;3]).unwrap();
            r.start_clip(tuning,[0.;3],34,800,seed,ids[3],[0.;3]);
            r
        };
        let sample=|r:&mut Replay,t:f64|{
            let mut pose=bind.clone();
            unsafe{r.at(t,std::ptr::null_mut(),floor,&mut pose).unwrap();}
            assert!(super::super::usable_limbs(&pose,&ids));
            pose.into_iter().map(|b|(b.p,b.q)).collect::<Vec<_>>()
        };
        let mut gestures=Vec::new();
        for id in (1..=4).chain(9..=MAX_CLIP){
            let mut r=make(id,17);
            let end=r.motion.as_ref().unwrap().end as f64;
            let first=sample(&mut r,0.);
            let mid=sample(&mut r,0.24);
            assert_ne!(first,mid);
            let later=sample(&mut r,0.42);
            let points=|p:&Vec<([f32;3],[f32;4])>|[6,9,12,15,18].map(|i|V::from(p[ids[i] as usize].0));
            gestures.push((id,[points(&mid),points(&later)]));
            let before=sample(&mut r,end);
            let after=sample(&mut r,end+H as f64);
            assert_ne!(before,after);
            for i in ids{
                assert!(V::from(before[i as usize].0).distance(after[i as usize].0.into())<6.);
            }
            assert!(r.motion.as_ref().unwrap().end>0.22);
            let settled=(end+0.8).max(2.4);
            let final_pose=sample(&mut r,settled);
            assert_ne!(final_pose,after);
            assert_eq!(mid,sample(&mut r,0.24));
            assert_eq!(final_pose,sample(&mut make(id,17),settled));
            assert_ne!(mid,sample(&mut make(id,18),0.24));
        }
        let mut least=f32::MAX;
        for (i,(a,p)) in gestures.iter().enumerate(){for (b,q) in &gestures[..i]{
            let delta=p.iter().flatten().zip(q.iter().flatten()).map(|(x,y)|x.distance(*y)).fold(0f32,f32::max);
            assert!(delta>3.,"duplicate gestures {a} and {b}: {delta}");
            least=least.min(delta);
        }}
        println!("{} clips: closest pair peak separation {least:.2}",gestures.len());
    }
    #[test]
    fn free_release_preserves_last_velocity_and_stops_steering(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*30.);
        let mut b=Body::new(MODEL,&bind,&ids,V::ZERO).unwrap();
        let tuning=Tuning{mode:1,clip:1,blend_out_fraction:0.,..Default::default()};
        let mut m=Motion::new(&b,tuning,V::ZERO,13,ids[3],V::X).unwrap();
        for i in 0..120{
            let t=i as f32*H;
            if t>=m.end{break}
            assert!(m.play_free(&mut b,t,|_,_,_|Ok(None)).unwrap());
            let target=m.target(&b,(t+H).min(m.end));
            for (p,x) in b.parts.iter().zip(target){
                assert_eq!((p.x.p,p.x.q),(x.p,x.q));
            }
        }
        assert_eq!(m.end,14./30.);
        let v=b.parts.map(|p|(p.v,p.w));
        assert!(v[0].0.length()>5.);
        m.drive(&mut b,m.end);
        assert_eq!(b.parts.map(|p|(p.v,p.w)),v);
    }
}
