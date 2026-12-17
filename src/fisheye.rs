//! Equisolid projection. Use the same radial transform for the shader, scene
//! markers and picking; the underlying demo camera remains rectilinear.
use glam::Vec2;
use serde::{Deserialize,Serialize};
use std::sync::atomic::{AtomicBool,Ordering};
use std::sync::Mutex;

#[repr(C)]
#[derive(Clone,Copy,PartialEq,Serialize,Deserialize)]
#[serde(default)]
pub struct Fish {
    pub enabled:u32, pub circular:i32, pub strength:f32, pub zoom:f32,
    pub chromatic:f32, pub vignette:f32,
    pub size:f32, pub stretch_x:f32, pub stretch_y:f32, pub asymmetry:f32,
}
impl Default for Fish { fn default()->Self {Self::DEFAULT} }
impl Fish {
    pub const DEFAULT:Self=Self{enabled:0,circular:0,strength:0.65,zoom:1.,chromatic:0.,vignette:0.12,
        size:1.,stretch_x:1.,stretch_y:1.,asymmetry:0.45};
    pub fn valid(self)->bool{
        self.enabled<=1&&(0..=1).contains(&self.circular)&&(1.0..=2.5).contains(&self.zoom)
            &&[self.size,self.stretch_x,self.stretch_y].into_iter().all(|x|(0.25..=3.).contains(&x))
            &&[self.strength,self.chromatic,self.vignette,self.asymmetry].into_iter().all(|x|(0.0..=1.).contains(&x))
    }
    pub fn camera_zoom(self)->f32{if self.enabled!=0&&self.valid(){self.zoom}else{1.}}
    pub fn command(&mut self,arg:&[u8])->String{
        let mut args=std::str::from_utf8(arg).unwrap_or("").split_whitespace();
        let mut f=*self;
        let usage="fisheye off|on|circle [zoom size stretchX stretchY chromatic asymmetry strength]";
        match args.next(){
            Some("off")=>f.enabled=0,
            Some(mode @ ("on"|"circle"))=>{f.enabled=1;f.circular=(mode=="circle") as i32;}
            _=>return usage.into(),
        }
        for field in [&mut f.zoom,&mut f.size,&mut f.stretch_x,&mut f.stretch_y,&mut f.chromatic,&mut f.asymmetry,&mut f.strength]{
            let Some(s)=args.next()else{break};
            let Ok(value)=s.parse()else{return usage.into()};
            *field=value;
        }
        if args.next().is_some()||!f.valid(){return usage.into()}
        *self=f;
        format!("fisheye={} circular={} zoom={} size={} stretch={}x{} chromatic={} asymmetry={}",
            f.enabled,f.circular,f.zoom,f.size,f.stretch_x,f.stretch_y,f.chromatic,f.asymmetry)
    }
}

// Only skip the fallback crop after the camera bridge actually dispatched
// the view script. Standalone previews without HLAE still support zoom.
static OPTICAL:AtomicBool=AtomicBool::new(false);
#[no_mangle]pub extern "C" fn demo_optical_zoom(active:bool){OPTICAL.store(active,Ordering::Release);}
#[no_mangle]pub extern "C" fn demo_optical_active()->bool{OPTICAL.load(Ordering::Acquire)}

// The main scene's final colour pass and Present are two different points
// in the frame. Never use Present as a fallback for a missed scene pass.
struct SceneFrame{
    pending:bool,
    applied:Option<Mapping>,
    dimensions:[u32;2],
    fish:Fish,
    lens:crate::mvm::Lens,
    misses:u32,
}
static SCENE:Mutex<SceneFrame>=Mutex::new(SceneFrame{
    pending:false,applied:None,dimensions:[0;2],fish:Fish::DEFAULT,
    lens:crate::mvm::Lens::DEFAULT,misses:0,
});
#[no_mangle]pub extern "C" fn demo_world_request(f:&Fish,l:&crate::mvm::Lens,w:u32,h:u32,playing:bool)->bool{
    let mut scene=SCENE.lock().unwrap();
    let active=playing&&f.enabled!=0&&f.valid()&&w>0&&h>0;
    let misses=if !active{0}else if scene.pending{scene.misses.saturating_add(1)}else{scene.misses};
    *scene=SceneFrame{pending:active,applied:None,dimensions:[w,h],fish:*f,lens:*l,misses};
    active
}
#[no_mangle]pub extern "C" fn demo_world_begin(w:u32,h:u32,map:&mut Mapping,lens:&mut crate::mvm::Lens)->bool{
    let mut scene=SCENE.lock().unwrap();
    if !scene.pending||scene.dimensions!=[w,h]{return false}
    scene.pending=false;
    demo_fish_map(&scene.fish,w as f32,h as f32,map);
    *lens=scene.lens;
    scene.applied=Some(*map);
    scene.misses=0;
    true
}
#[no_mangle]pub extern "C" fn demo_world_result(map:&mut Mapping)->bool{
    let scene=SCENE.lock().unwrap();
    *map=scene.applied.unwrap_or_default();
    scene.applied.is_some()
}
#[no_mangle]pub extern "C" fn demo_world_missing()->bool{SCENE.lock().unwrap().misses>=4}
#[no_mangle]pub unsafe extern "C" fn demo_world_shader(name:*const u8,n:usize)->bool{
    let name=std::slice::from_raw_parts(name,n);
    let file=name.rsplit(|c|matches!(c,b'/'|b'\\')).next().unwrap_or_default();
    file.strip_suffix(&[0]).unwrap_or(file)==b"post_process.vfx_ps"
}

// 430..670 nm. Overlapping sensor responses, normalized per channel so a
// uniform patch keeps its colour. Relative dispersion follows 1/lambda²
// (Cauchy's approximation), with green as the reference wavelength.
#[no_mangle]pub extern "C" fn demo_fish_spectrum(out:&mut [[f32;4];17]){
    static TABLE:std::sync::OnceLock<[[f32;4];17]>=std::sync::OnceLock::new();
    *out=*TABLE.get_or_init(||{
        let mut rows=std::array::from_fn(|i|{
            let nm=430.+15.*i as f32;
            let response=|center:f32,width:f32|(-0.5*((nm-center)/width).powi(2)).exp();
            [response(608.,42.),response(545.,35.),response(463.,32.),(1.-(545./nm).powi(2))*3.5]
        });
        for channel in 0..3{
            let sum:f32=rows.iter().map(|r|r[channel]).sum();
            for r in &mut rows{r[channel]/=sum;}
        }
        rows
    });
}

#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Mapping{
    radius:f32, bend:f32, sine:f32, zoom:f32,
    circle:f32, chromatic:f32, vignette:f32, asymmetry:f32,
    axes:[f32;2],source_axes:[f32;2],
}
#[no_mangle]pub extern "C" fn demo_fish_reset(f:&mut Fish){*f=Fish{enabled:1,..Fish::DEFAULT};}
#[no_mangle]pub extern "C" fn demo_fish_map(f:&Fish,w:f32,h:f32,out:&mut Mapping){
    *out=Mapping::default();
    if f.enabled==0||!f.valid()||w<1.||h<1.{return}
    if f.circular==0&&f.zoom==1.&&f.strength==0.&&f.chromatic==0.&&f.vignette==0.{return}
    // At 1.36 radians only 27% of the linear source density survived
    // near the centre. Bound that magnification even with Strength at 1.
    let angle=f.strength*1.08;
    let radius=if f.circular!=0{w.min(h)}else{w.hypot(h)}*0.5;
    let axes=if f.circular!=0{[f.size*f.stretch_x,f.size*f.stretch_y]}else{[1.,1.]};
    // A wide aperture can use the side pixels of a wide sensor, instead
    // of enlarging the central square. Size remains independent of zoom.
    let source_axes=if f.circular!=0{
        [f.stretch_x.clamp(1.,w/w.min(h)),f.stretch_y.clamp(1.,h/w.min(h))]
    }else{[1.,1.]};
    *out=Mapping{radius,bend:angle.tan(),sine:(angle*0.5).sin(),zoom:if demo_optical_active(){1.}else{f.zoom},
        circle:f.circular as f32,chromatic:f.chromatic*0.012,vignette:f.vignette,asymmetry:f.asymmetry,axes,source_axes};
}
impl Mapping{
    pub fn project(self,center:Vec2,src:Vec2)->Option<Vec2>{
        if self.radius==0.{return Some(src)}
        let p=(src-center)/self.radius/Vec2::from(self.source_axes);
        let r=p.length();
        let scale=if r==0.||self.sine==0.{1.}else{((r*self.bend).atan()*0.5).sin()/(r*self.sine)};
        let dst=p*scale*self.zoom;
        if self.circle>0.&&dst.length_squared()>1.{return None}
        Some(center+dst*self.radius*Vec2::from(self.axes))
    }
    pub fn source(self,center:Vec2,dst:Vec2)->Option<Vec2>{
        if self.radius==0.{return Some(dst)}
        let p=(dst-center)/self.radius/Vec2::from(self.axes);
        if self.circle>0.&&p.length_squared()>1.{return None}
        let p=p/self.zoom;
        let r=p.length();
        let scale=if r==0.||self.bend==0.{1.}else{(2.*(r*self.sine).asin()).tan()/(r*self.bend)};
        let src=center+p*scale*self.radius*Vec2::from(self.source_axes);
        src.is_finite().then_some(src)
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn wide_lens_uses_the_sensor_width_and_preserves_centre_aspect(){
        let mut m=Mapping::default();
        let f=Fish{enabled:1,circular:1,stretch_x:1.65,size:0.94,..Fish::DEFAULT};
        demo_fish_map(&f,1280.,720.,&mut m);
        let c=glam::vec2(640.,360.);
        let right=m.source(c,c+Vec2::X*558.).unwrap();
        assert!(right.x>1232.); // central-square crop would end at 1000
        let x=m.source(c,c+Vec2::X*5.).unwrap().x-c.x;
        let y=m.source(c,c+Vec2::Y*5.).unwrap().y-c.y;
        assert!((x-y).abs()<0.001&&x>4.);
    }
    #[test]fn oval_and_scene_zoom_are_independent(){
        let mut m=Mapping::default();
        let mut f=Fish::DEFAULT;
        f.command(b"circle 1.8 0.8 1.75 1 0.5 0.4");
        demo_fish_map(&f,1280.,720.,&mut m);
        let c=glam::vec2(640.,360.);
        let d=c+glam::vec2(470.,0.);
        let src=m.source(c,d).unwrap();
        assert!(m.project(c,src).unwrap().distance(d)<0.001);
        assert!(m.source(c,c+glam::vec2(0.,290.)).is_none());
        f.zoom=1.;
        demo_fish_map(&f,1280.,720.,&mut m);
        assert!(m.source(c,d).unwrap().x>src.x);
        assert!(m.source(c,c+glam::vec2(505.,0.)).is_none());
        let old=f;
        f.command(b"circle 2 1 NaN");assert!(old==f);
    }
    #[test]fn screen_points_match_scene_rays(){
        for (w,h) in [(1280.,720.),(3440.,1440.),(720.,1280.)]{
            let c=Vec2::new(w,h)*0.5;
            for circular in [0,1]{for strength in [0.,0.65,1.]{for zoom in [1.,1.8]{
                let mut m=Mapping::default();
                demo_fish_map(&Fish{enabled:1,circular,strength,zoom,..Default::default()},w,h,&mut m);
                for d in [c,Vec2::ZERO,c*0.75,c+Vec2::new(240.,-190.)]{
                    if let Some(p)=m.source(c,d){
                        assert!(p.cmpge(Vec2::splat(-0.005)).all()&&p.cmple(c*2.+0.005).all());
                        assert!(m.project(c,p).unwrap().distance(d)<0.005);
                    }else{assert_eq!(circular,1);}
                }
            }}}
        }
    }
}
