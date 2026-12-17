//! cargo run --release --example bake_deaths -- C:\COD_3D\mw2_xanims
//! Dense local CAST curves from the attached MW2 export. Bake absolute
//! Cycles body rotations and pelvis displacement, preserving source timing.
use glam::{Quat,Vec3 as V};
use std::{collections::HashMap,fs,path::PathBuf};
include!("../src/base/death_catalog.inc");
include!("../src/base/rig_profile.inc");
type Bone=(String,i32,V3,Q,V3,Q);
type V3=[f32;3];
type Q=[f32;4];
fn word(b:&[u8])->usize{u32::from_le_bytes(b[..4].try_into().unwrap()) as usize}
fn f(b:&[u8])->f32{f32::from_bits(word(b) as u32)}
fn props(b:&[u8])->(HashMap<&str,&[u8]>,usize){
    let mut at=24;
    let mut out=HashMap::new();
    for _ in 0..word(&b[16..]){
        let ty=&b[at..at+2];
        let len=u16::from_le_bytes(b[at+2..at+4].try_into().unwrap()) as usize;
        let count=word(&b[at+4..]);
        at+=8;
        let name=std::str::from_utf8(&b[at..at+len]).unwrap();
        at+=len;
        let n=match ty{
            b"s\0"=>b[at..].iter().position(|x|*x==0).unwrap()+1,
            b"b\0"=>count,b"i\0"|b"f\0"=>4*count,b"4v"=>16*count,_=>panic!("{ty:?}")
        };
        out.insert(name,&b[at..at+n]);
        at+=n;
    }
    (out,at)
}
fn text(b:&[u8])->&str{std::str::from_utf8(b.strip_suffix(&[0]).unwrap()).unwrap()}
fn main(){
    let folder=PathBuf::from(std::env::args_os().nth(1).expect("MW2 cast directory"));
    let json:serde_json::Value=serde_json::from_slice(&fs::read(folder.join("binds/body_us_army_assault_a.json")).unwrap()).unwrap();
    let bones:Vec<Bone>=serde_json::from_value(json["bones"].clone()).unwrap();
    let find=|s:&str|bones.iter().position(|b|b.0==s).unwrap();
    let ids=["j_mainroot","j_hip_ri","j_knee_ri","j_hip_le","j_knee_le","j_ankle_le",
        "j_spinelower","j_spine4","j_shoulder_ri","j_elbow_ri","j_shoulder_le","j_elbow_le",
        "j_wrist_le","j_wrist_ri","j_head","j_ankle_ri"].map(find);
    let (map,corr)=rig("agents/models/tm_leet/tm_leet_variantf.vmdl").unwrap();
    let reference=include_bytes!("../src/assets/rig_test_pose.bin");
    let row=|s:&str|&reference[map.iter().position(|b|b.0==s).unwrap()*32..];
    let pos=|s:&str|V::new(f(row(s)),f(&row(s)[4..]),f(&row(s)[8..]));
    let axis:[Quat;16]=std::array::from_fn(|i|{
        let b=row(NAMES[i]);
        let q=Quat::from_array(std::array::from_fn(|j|f(&b[16+4*j..])));
        (q*Quat::from_array(corr[i])).normalize()
    });
    let scale=pos("pelvis").z/bones[ids[0]].4[2];
    let mut out=Vec::new();
    let mut seen=std::collections::HashSet::new();
    for name in TAKES{
        let data=fs::read(folder.join(format!("{name}.cast"))).unwrap();
        assert!(seen.insert(data.clone()),"Duplicate CAST: {name}");
        assert_eq!(&data[..4],b"cast");
        let anim=&data[40..];
        assert_eq!(&anim[..4],b"anim");
        let (header,mut at)=props(anim);
        let fps=f(header["fr"]);
        let mut curves=HashMap::new();
        let mut n=0;
        for _ in 0..word(&anim[20..]){
            let node=&anim[at..];
            at+=word(&node[4..]);
            if &node[..4]!=b"curv"{continue}
            let (p,_)=props(node);
            let key=text(p["kp"]);
            assert_eq!(text(p["m"]),if key=="rq"{"absolute"}else{"relative"});
            let count=p["kb"].len()/4;
            if n==0{n=count;}
            assert_eq!(n,count);
            assert!(p["kb"].chunks_exact(4).enumerate().all(|(i,k)|word(k)==i));
            curves.insert((text(p["nn"]),key),p["kv"]);
        }
        assert!(ids.iter().all(|&i|curves.contains_key(&(bones[i].0.as_str(),"rq"))),"{name}: missing track");
        let mut frames=Vec::new();
        let mut origin=V::ZERO;
        let mut first_yaw=Quat::IDENTITY;
        let mut landing=None;
        for k in 0..n{
            let mut xyz=vec![V::ZERO;bones.len()];
            let mut qs=vec![Quat::IDENTITY;bones.len()];
            for (i,(bone,parent,p,q,_,_)) in bones.iter().enumerate(){
                let get=|key|curves.get(&(bone.as_str(),key));
                let t=V::from(*p)+V::from_array(["tx","ty","tz"].map(|a|get(a).map_or(0.,|b|f(&b[k*4..]))));
                let r=Quat::from_array(get("rq").map_or(*q,|b|std::array::from_fn(|j|f(&b[16*k+4*j..])))).normalize();
                let (p0,q0)=if *parent<0{(V::ZERO,Quat::IDENTITY)}else{(xyz[*parent as usize],qs[*parent as usize])};
                xyz[i]=p0+q0*t;
                qs[i]=(q0*r).normalize();
            }
            if k==0{
                origin=xyz[ids[0]];
                let side=xyz[ids[3]]-xyz[ids[1]];
                first_yaw=Quat::from_rotation_z(side.x.atan2(side.y));
            }
            let root=first_yaw*(xyz[ids[0]]-origin)*scale;
            let mut rot:[Quat;16]=std::array::from_fn(|i|{
                let j=ids[i];
                (qs[j]*Quat::from_array(bones[j].5).normalize().conjugate()*axis[i]).normalize()
            });
            for (i,c) in [(1,2),(2,15),(3,4),(4,5),(8,9),(9,13),(10,11),(11,12)]{
                let a=axis[i].conjugate()*(pos(NAMES[c])-pos(NAMES[i])).normalize();
                let b=(xyz[ids[c]]-xyz[ids[i]]).normalize();
                let fit=Quat::from_rotation_arc(rot[i]*a,b);
                rot[i]=(fit*rot[i]).normalize();
                // End links have no child to aim at. Carry the forearm/shin
                // correction through so it cannot change the local wrist/ankle.
                if matches!(c,5|12|13|15){rot[c]=(fit*rot[c]).normalize();}
            }
            let rot=rot.map(|q|(first_yaw*q).normalize());
            assert!(root.is_finite()&&rot.iter().all(|q|q.is_finite()));
            frames.push((root,rot));
            if landing.is_none()&&xyz[ids[0]].z*scale<13.&&k as f32/fps>0.45{landing=Some(k);}
        }
        // Keep the gesture, not a held ground pose or a return to idle.
        let end=landing.unwrap_or(n-1).min(n-1);
        println!("{name}: {end}/{} at {fps} fps, pelvis {:.1} -> {:.1}, travel {:.1}",n-1,origin.z*scale,origin.z*scale+frames[end].0.z,frames[end].0.truncate().length());
        out.extend(fps.to_le_bytes());
        out.extend(((end+1) as u32).to_le_bytes());
        for (root,rot) in &frames[..=end]{
            for x in root.to_array().into_iter().chain(rot.iter().flat_map(|q|q.to_array())){out.extend(x.to_le_bytes());}
        }
    }
    fs::write("src/assets/mw2_deaths.bin",out).unwrap();
}
