//! Shared snapshot of the demo-only effect controls. Configuration is kept
//! separate from transient renderer state (resources, clocks and light bursts).
use serde::{Deserialize,Serialize};

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Enhanced {
    pub flags:u32,
    pub darkness:f32,
    pub fog_color:[f32;3],
    pub density:f32,
    pub anisotropy:f32,
    pub distance:f32,
    pub packs:[i32;6],
    pub flash:[f32;4],
    pub he:[f32;4],
    pub sky:i32,
    pub yaw:f32,
    pub tilt:f32,
    pub roll:f32,
    pub exposure:f32,
    pub speed:f32,
}
pub const DEFAULT:Enhanced=Enhanced{
    flags:0,darkness:0.5,fog_color:[160./255.,175./255.,210./255.],
    density:0.5,anisotropy:0.5,distance:8000.,packs:[1;6],
    flash:[0.35,12000.,350.,16.],he:[0.3,9000.,650.,48.],
    sky:0,yaw:0.,tilt:0.,roll:0.,exposure:0.,speed:1.,
};
impl Default for Enhanced{fn default()->Self{DEFAULT}}
impl Enhanced {
    pub fn valid(&self)->bool{
        let unit=|v:f32|(0.0..=1.).contains(&v);
        let light=|[time,lumens,range,radius]:[f32;4]|{
            (0.05..=5.).contains(&time)&&(0.0..=100000.).contains(&lumens)
            &&(8.0..=2048.).contains(&range)&&(0.1..=128.).contains(&radius)
        };
        self.flags<4096 && unit(self.darkness)&&self.fog_color.into_iter().all(unit)
            && unit(self.density)&&unit(self.anisotropy)&&(500.0..=20000.).contains(&self.distance)
            && self.packs.into_iter().zip([2,2,1,2,1,1]).all(|(m,max)|(0..=max).contains(&m))
            && light(self.flash)&&light(self.he)&&(0..15).contains(&self.sky)
            && [self.yaw,self.roll,self.speed].into_iter().all(|v|v.abs()<=180.)
            && self.tilt.abs()<=90.&&self.exposure.abs()<=8.
    }
    fn active(self,playing:bool)->Self{
        if playing&&self.flags&1!=0&&self.valid(){self}else{DEFAULT}
    }
    pub fn publish(self,playing:bool){
        let c=self.active(playing);
        let on=|mask:u32|c.flags&mask!=0;
        super::post::configure(on(2),c.darkness,on(4),c.fog_color,c.density,c.anisotropy,c.distance);
        super::surface::configure(on(8),on(16));
        super::sky::set(super::sky::Sky{flags:(c.flags>>5)&7,preset:c.sky as u32,yaw:c.yaw,
            pitch:c.tilt,roll:c.roll,exposure:c.exposure,speed:c.speed});
        super::bursts::configure(on(256),on(512),on(1024),on(2048),c.flash,c.he);
        super::particles::configure(on(256),c.packs);
    }
}
#[no_mangle]
pub extern "C" fn CyclesDemoEnhancedReadyV1()->u32{
    let r=super::runtime::status();
    ((r&48)>>3)|((super::surface::availability()&3)<<3)|((r&64)>>1)
        |((r&128)<<1)|(super::bursts::availability()<<9)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn only_playback_can_activate_enhancements(){
        let mut c=Enhanced{flags:0b111111111111,..DEFAULT};
        assert_eq!(c.active(true),c);
        assert_eq!(c.active(false),DEFAULT);
        c.flags&=!1;
        assert_eq!(c.active(true),DEFAULT);
        c.flags|=1;
        c.packs[4]=2;
        assert!(!c.valid());
        c.packs[4]=1;
        c.flash[1]=f32::INFINITY;
        assert!(!c.valid());
    }
}
