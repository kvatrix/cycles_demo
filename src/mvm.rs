//! SOURCE:MVM LensFxMath preset values. See dist/SOURCE-MVM-LICENSE.txt.
use serde::{Deserialize,Serialize};
#[repr(C)]
#[derive(Clone,Copy,PartialEq,Serialize,Deserialize)]
pub struct Lens {
    pub flags:u32,pub intensity:f32,threshold:f32,ghosts:f32,halo:f32,
    streak:f32,length:f32,spikes:f32,blades:f32,glow:f32,dirt:f32,pub sun:f32,
    tint:u32,streak_tint:u32,
}
impl Lens{
    pub const DEFAULT:Self=Self{flags:0,intensity:1.,threshold:0.85,ghosts:5.,halo:0.5,
        streak:0.8,length:0.6,spikes:0.5,blades:6.,glow:0.5,dirt:0.2,sun:1.,tint:0,streak_tint:0};
    pub fn valid(self)->bool{
        self.flags<8&&self.tint<8&&self.streak_tint<6
        &&(0.75..=1.).contains(&self.threshold)&&(0.05..=1.).contains(&self.length)
        &&(0.0..=8.).contains(&self.ghosts)&&(3.0..=12.).contains(&self.blades)
        &&(0.0..=1.).contains(&self.dirt)
        &&[self.intensity,self.halo,self.sun].iter().all(|x|(0.0..=2.).contains(x))
        &&[self.glow,self.streak,self.spikes].iter().all(|x|(0.0..=3.).contains(x))
    }
}
impl Default for Lens{fn default()->Self{Self::DEFAULT}}
#[no_mangle]pub extern "C" fn demo_mvm_preset(l:&mut Lens,i:i32){
    let b=Lens{flags:l.flags&3,..Lens::DEFAULT};
    *l=match i{
        1=>Lens{ghosts:2.,halo:0.1,streak:2.,length:0.9,spikes:0.,glow:0.6,dirt:0.1,tint:3,..b},
        2=>Lens{ghosts:8.,halo:1.2,streak:0.,spikes:0.,glow:0.3,dirt:0.15,..b},
        3=>Lens{ghosts:1.,halo:0.,streak:0.,spikes:2.,glow:0.4,tint:1,..b},
        4=>Lens{ghosts:0.,halo:0.,streak:0.,spikes:0.,glow:2.,threshold:0.75,dirt:0.,tint:5,..b},
        _=>b
    };
}
const COLORS:[u32;14]=[0xffd9b8,0xffffff,0xffc857,0xb8d4ff,0x7fe0d4,0xffa6c4,0xc4a6ff,0xff8a5c,
    0x5c94ff,0x5cf0ff,0xffffff,0xffb14d,0xff5c5c,0xff5cd8];
#[no_mangle]pub extern "C" fn demo_mvm_enabled()->bool{crate::SETTINGS.lock().unwrap().lens.flags&1!=0}
#[no_mangle]pub extern "C" fn demo_mvm_swatch(i:u32,out:&mut [f32;4]){*out=demo_mvm_colour(i);}
fn demo_mvm_colour(i:u32)->[f32;4]{
    let c=COLORS[i.min(13) as usize];
    [(c>>16) as f32/255.,((c>>8)&255) as f32/255.,(c&255) as f32/255.,1.]
}
#[no_mangle]pub extern "C" fn demo_mvm_constants(l:&Lens,k:&mut [[f32;4];33],w:u32,h:u32){
    let f=((1.-l.threshold)/0.2).clamp(0.,1.);
    k[4]=[w as f32,h as f32,0.,0.];
    k[12]=[l.intensity*f*f*(3.-2.*f),l.threshold,l.ghosts,l.halo];
    k[13]=[l.streak,l.length,l.spikes,l.blades];
    k[14]=[l.glow,l.dirt,0.,((l.flags>>1)&1) as f32];
    k[15]=demo_mvm_colour(l.tint);k[16]=demo_mvm_colour(8+l.streak_tint);
    k[17]=[w.div_ceil(4) as f32,h.div_ceil(4) as f32,w.div_ceil(8) as f32,h.div_ceil(8) as f32];
    k[20]=[0.,1.,w as f32/h as f32,0.];
    let sun=*SUN.lock().unwrap();
    k[32]=[sun.0,sun.1,l.sun*sun.2,(l.flags&4|1) as f32];
}
pub static SUN:std::sync::Mutex<(f32,f32,f32)>=std::sync::Mutex::new((0.,0.,0.));
pub static DIR:std::sync::Mutex<[f32;3]>=std::sync::Mutex::new([0.;3]);
#[no_mangle]pub extern "C" fn demo_lens_sun(dir:&[f32;3]){*DIR.lock().unwrap()=*dir;}
