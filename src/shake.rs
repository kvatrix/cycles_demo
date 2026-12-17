// Same pure function in offline tests and in HLAE's synchronous view event.
fn noise(t:f64,seed:u32)->f64{
    let value=|i:i32|{
        let mut h=(i as u32).wrapping_add(seed.wrapping_mul(0x9e3779b9));
        h=(h^(h>>16)).wrapping_mul(0x7feb352d);
        h=(h^(h>>15)).wrapping_mul(0x846ca68b);
        (h^(h>>16)) as f64/2147483648.-1.
    };
    let i=t.floor() as i32;
    let x=t-i as f64;
    let a=value(i);
    a+(value(i.wrapping_add(1))-a)*x*x*x*(x*(x*6.-15.)+10.)
}
#[no_mangle]
pub extern "C" fn shake(time:f64,seed:u32,channel:u32,frequency:f64,detail:f64)->f64{
    let t=time*frequency;
    let k=seed.wrapping_mul(31).wrapping_add(channel);
    (noise(t,k)+detail*(noise(t*2.13,k^921)*0.55+noise(t*4.27,k^345)*0.25))/(1.+detail*0.8)
}
#[cfg(not(target_arch="wasm32"))]
mod settings{
    #[repr(C)]
    #[derive(serde::Serialize,serde::Deserialize,Clone,Copy,PartialEq)]
    #[serde(default)]
    pub struct Shake{
        pub enabled:u32,seed:i32,amount:f32,speed:f32,detail:f32,
        position:[f32;3],angles:[f32;3],fov:f32,
        freecam:u32,
    }
    impl Shake{
        pub const DEFAULT:Self=Self{enabled:0,seed:1,amount:1.,speed:2.5,detail:0.35,
            position:[0.12,0.3,0.22],angles:[0.18,0.23,0.28],fov:0.,freecam:1};
        pub fn valid(self)->bool{
            self.enabled<=1&&self.freecam<=1&&(0..=9999).contains(&self.seed)&&(0.0..=5.).contains(&self.amount)
            &&(0.05..=30.).contains(&self.speed)&&(0.0..=1.).contains(&self.detail)
            &&self.position.into_iter().chain(self.angles).chain([self.fov]).all(|x|(0.0..=20.).contains(&x))
        }
    }
    impl Default for Shake{fn default()->Self{Self::DEFAULT}}
    #[no_mangle]pub extern "C" fn demo_shake_params(out:&mut Shake,zoom:&mut f32)->bool{
        let s=crate::SETTINGS.lock().unwrap();
        *zoom=s.fish.camera_zoom();
        *out=s.shake;
        if out.enabled==0||!out.valid(){
            if *zoom==1.{return false}
            *out=Shake{enabled:1,amount:0.,..Shake::DEFAULT};
        }
        if *zoom>1.{out.freecam=1;}
        true
    }
}
#[cfg(not(target_arch="wasm32"))]pub use settings::Shake;
#[test]fn stable_subframe_sample_after_seek(){
    let sample=|t,k|shake(t,k,1,3.,0.4);
    let a=sample(15.125,7);
    assert_ne!(a,sample(15.125,8));
    assert_ne!(a,sample(15.126,7));
    assert_eq!(a,sample(15.125,7));
    assert!((sample(20.-0.00001,7)-sample(20.+0.00001,7)).abs()<0.001);
}
