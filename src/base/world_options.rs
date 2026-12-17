//! Only the UI thread reads the editor. Scene consumers receive values, never editor pointers.
use std::sync::{atomic::{AtomicU32, AtomicU64, Ordering}, RwLock};

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Section { flags: u32, material: i32, color: [f32; 4] }
#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq, Debug)]
pub struct Sun { flags: u32, color: [f32; 3], brightness: f32, dir: [f32; 3], yaw: f32, pitch: f32 }
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Camera { flags: u32, settings: [f32; 3], shake: f32 }
#[repr(C)]
pub struct Editor { sections: [Section; 7], sun: Sun, camera: Camera }

struct Published {
    part: [AtomicU64; 7],
    mask: AtomicU32,
    misc: RwLock<(Sun, [f32; 4], Camera)>,
}
impl Published {
    const fn new() -> Self {
        Self { part: [const { AtomicU64::new(0) }; 7], mask: AtomicU32::new(0),
            misc: RwLock::new((Sun {flags:0,color:[0.;3],brightness:0.,dir:[0.;3],yaw:0.,pitch:0.},
                [0.;4],Camera {flags:0,settings:[0.;3],shake:0.})) }
    }
    fn publish(&self, e: &Editor) {
        let all = e.sections[0];
        let mut mask = 0;
        for (i, &s) in e.sections.iter().enumerate() {
            let tint = if s.flags & 1 == 0 && i < 4 { all } else { s };
            let mat = if s.flags & 2 == 0 && i < 4 { all } else { s };
            let flags = (tint.flags & 1) | (mat.flags & 2);
            let rgba = tint.color.map(|v| (v.clamp(0.,1.) * 255.) as u8);
            let bits = u32::from_le_bytes(rgba) as u64 | ((flags as u64) << 32) |
                (((mat.material as u16) as u64) << 48);
            self.part[i].store(bits, Ordering::Release);
            if flags != 0 { mask |= 1; }
            if flags & 2 != 0 { mask |= 2; }
        }
        if e.sections[4].flags & 1 != 0 { mask |= 4; }
        if e.sun.flags != 0 { mask |= 8; }
        *self.misc.write().unwrap_or_else(|e| e.into_inner()) = (e.sun,e.sections[4].color,e.camera);
        self.mask.store(mask, Ordering::Release);
    }
}
static WORLD: Published = Published::new();
#[no_mangle] pub extern "C" fn cycles_world_options_publish(e: &Editor) { WORLD.publish(e); }
#[no_mangle] pub extern "C" fn cycles_world_options_mask() -> u32 { WORLD.mask.load(Ordering::Acquire) }
#[no_mangle] pub extern "C" fn cycles_world_options_part(i: u32) -> u64 {
    WORLD.part.get(i as usize).map_or(0, |p| p.load(Ordering::Acquire))
}
#[no_mangle] pub extern "C" fn cycles_world_sun(out: &mut Sun) { *out = WORLD.misc.read().unwrap_or_else(|e|e.into_inner()).0; }
#[no_mangle] pub extern "C" fn cycles_world_sky(out: &mut [f32;4]) { *out = WORLD.misc.read().unwrap_or_else(|e|e.into_inner()).1; }
#[no_mangle] pub extern "C" fn cycles_world_camera(out: &mut Camera) { *out = WORLD.misc.read().unwrap_or_else(|e|e.into_inner()).2; }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_profiles_keeps_color_and_material_together_and_sky_independent() {
        let p=Published::new();
        let profile=|c:[f32;4],id| {
            let mut sections=[Section::default();7];
            sections[0]=Section { flags:3, material:id, color:c };
            sections[1]=Section { flags:2, material:51, color:[0.;4] };
            Editor { sections, sun:Sun{yaw:id as f32,pitch:-(id as f32),..Sun::default()}, camera:Camera::default() }
        };
        let a=profile([1.,0.,0.,1.],2);
        let b=profile([0.,1.,0.,1.],19);
        let read=|i:usize|p.part[i].load(Ordering::Acquire);
        p.publish(&a);
        assert_eq!(read(1)>>48,51);
        assert_eq!(read(1) as u32,0xff0000ff);
        for i in 4..7 { assert_eq!((read(i)>>32)&3,0); }
        let first=read(2); p.publish(&b); let second=read(2);
        assert_ne!(first,second);
        let barrier=std::sync::Barrier::new(2);
        std::thread::scope(|s|{
            s.spawn(||{barrier.wait();for _ in 0..5000 {
                let v=read(2); assert!(v==first || v==second);
                let sun=p.misc.read().unwrap().0; assert_eq!(sun.pitch,-sun.yaw);
            }});
            barrier.wait();for i in 0..5000{p.publish(if i%2==0{&a}else{&b});}
        });
    }
}
