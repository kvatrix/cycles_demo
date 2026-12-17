use glam::Vec3;
#[repr(C)]
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Sun{
    pub flags:u32,pub color:[f32;3],pub brightness:f32,pub dir:[f32;3],
    pub speed:f32,pub yaw:f32,pub pitch:f32,
}
pub const DEFAULT:Sun=Sun{flags:0,color:[1.;3],brightness:1.,dir:[0.5,0.3,-1.],speed:10.,yaw:60.,pitch:10.};
impl Sun{
    pub fn light(self,tick:i32,stock:[f32;3])->(u32,[f32;3],[f32;3]){
        let mut flags=self.flags&1;
        let mut dir=Vec3::from_array(if self.flags&2!=0{self.dir}else{stock});
        if self.flags&6!=0 {
            // A zero manual direction has no heading. For animation, use the
            // map heading when available, or the editor's directional default.
            let base=dir.try_normalize().or_else(||(self.flags&4!=0).then(||
                Vec3::from_array(stock).try_normalize().unwrap_or_else(||Vec3::from_array(DEFAULT.dir).normalize())));
            if let Some(base)=base{
                flags|=2;dir=base;
                if self.flags&4!=0{
                    let phase=self.speed*tick.max(0) as f32/64.;
                    let amp=self.yaw;
                    let dyaw=if amp>=179.5{phase}else{amp*(phase/amp.max(1.)).sin()};
                    let dpitch=self.pitch*(phase.to_radians()*1.4).sin();
                    let yaw=dir.y.atan2(dir.x)+dyaw.to_radians();
                    let mut pitch=dir.z.asin()+dpitch.to_radians();
                    if dir.z<0.{pitch=pitch.clamp(-89f32.to_radians(),-3f32.to_radians());}
                    dir=Vec3::new(pitch.cos()*yaw.cos(),pitch.cos()*yaw.sin(),pitch.sin());
                }
            }
        }
        (flags,self.color.map(|c|(c*self.brightness).clamp(0.,5.)),dir.to_array())
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn paused_and_seek_use_demo_phase(){
    let s=Sun{flags:7,..DEFAULT};
    assert_eq!(s.light(420,[0.,0.,-1.]),s.light(420,[1.,0.,0.]));
    assert_ne!(s.light(0,[0.;3]).2,s.light(420,[0.;3]).2);
    assert_eq!(Sun{flags:2,dir:[0.;3],..DEFAULT}.light(420,[0.;3]).0,0);
}
#[test]fn animate_without_a_manual_heading_uses_map_or_default(){
    let s=Sun{flags:6,dir:[0.;3],..DEFAULT};let stock=[0.1,0.8,-0.5];
    assert_eq!(s.light(275,stock),Sun{flags:4,..DEFAULT}.light(275,stock));
    assert_eq!(s.light(0,[0.;3]).0,2);
    assert_ne!(s.light(128,[0.;3]).2,s.light(640,[0.;3]).2);
}}
