// T6Iris tracked-source optics, expressed as additive primitives in screen space.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Serialize,Deserialize)]
pub struct Optics {
    sky:u32, pub(crate) occlude:u32, rays:i32, ghosts:i32,
    intensity:f32, glow:f32, size:f32, ray_amount:f32, length:f32, rotation:f32,
    streak:f32, stretch:f32, ghost_amount:f32, spacing:f32, halo:f32, halo_size:f32,
}
impl Default for Optics {
    fn default()->Self {Self{sky:0,occlude:1,rays:8,ghosts:6,intensity:1.,glow:0.6,size:0.12,
        ray_amount:0.6,length:0.35,rotation:0.,streak:0.,stretch:0.6,ghost_amount:0.35,
        spacing:0.3,halo:0.,halo_size:0.35}}
}
impl Optics{
    fn valid(self)->bool{
        self.sky<=1&&self.occlude<=1&&(0..=24).contains(&self.rays)&&(0..=16).contains(&self.ghosts)
        &&(-180.0..=180.).contains(&self.rotation)
        &&[self.intensity,self.glow,self.size,self.ray_amount,self.length,self.streak,self.stretch,
           self.ghost_amount,self.spacing,self.halo,self.halo_size].iter().all(|x|(0.0..=8.).contains(x))
    }
}
pub fn snapshot()->Vec<Light>{state().slots.iter().filter_map(|s|s.light).collect()}
pub fn valid_scene(ls:&[Light])->bool{
    ls.len()<=CAP&&ls.iter().all(|l|valid(*l).is_some()&&(l.fx.sky==0||l.kind==3))
}
pub fn restore_scene(ls:Vec<Light>){
    let mut e=state();
    e.cancel();e.selected=0;e.tool=0;e.status=0;
    for i in 0..CAP{
        if let Some(mut l)=ls.get(i).copied().and_then(valid){
            l.id=e.next_id;e.next_id=e.next_id.wrapping_add(1).max(1);
            if i==0{e.selected=l.id;}
            e.touch(i,l);
        }else{e.slots[i].light=None;}
    }
}
impl View{
    fn marker(&self,l:Light)->Option<V3>{
        self.project(l.position)
    }
}
#[no_mangle]pub extern "C" fn cycles_lens_distance(v:&View,l:&mut Light,distance:f32)->f32{
    let Some(q)=v.project(l.position)else{return 0.};
    let Some((o,d))=v.ray(q.x,q.y)else{return 0.};
    if (1.0..=200000.).contains(&distance){l.position=o.add(d.mul(distance));}
    l.position.sub(o).len()
}
#[no_mangle]pub extern "C" fn cycles_lens_preset(l:&mut Light,p:i32){
    let mut f=Optics{sky:l.fx.sky,occlude:l.fx.occlude,..Default::default()};
    l.color=match p{
        1=>{f.glow=0.8;f.size=0.08;f.ray_amount=1.;f.length=0.6;f.ghosts=3;f.ghost_amount=0.15;V3::new(1.,0.95,0.85)},
        2=>{f.glow=0.5;f.size=0.08;f.rays=0;f.streak=1.;f.stretch=1.2;f.ghosts=5;f.ghost_amount=0.25;V3::new(0.55,0.7,1.)},
        3=>{f.halo=0.8;f.rays=0;f.ghosts=9;V3::new(1.,0.7,0.5)},
        _=>V3::new(1.,0.85,0.65)
    };l.fx=f;
}
type Ray=extern "C" fn(V3,V3,&mut V3,&mut V3)->i32;
// The native hull adapter accepts a maximum of 16384 units per query.
// Leave headroom for FP rounding and stop once outside the engine world.
fn clear_path(o:V3,end:V3,ray:Ray)->bool{
    let delta=end.sub(o);
    let Some(dir)=delta.unit()else{return false};
    let mut limit=delta.len();
    for (p,d) in [(o.x,dir.x),(o.y,dir.y),(o.z,dir.z)]{
        if d.abs()>1e-6{limit=limit.min((65534.*d.signum()-p)/d);}
    }
    let mut t=0.;
    while t<limit{
        let next=(t+16000.).min(limit);
        let (mut p,mut n)=(V3::default(),V3::default());
        match ray(o.add(dir.mul(t)),o.add(dir.mul(next)),&mut p,&mut n){
            0=>t=next,
            1=>return p.sub(end).len()<0.25,
            _=>return false,
        }
    }
    limit>0.
}
type Pose=[V3;19];
#[no_mangle]pub unsafe extern "C" fn demo_lens_joints(path:*const std::ffi::c_char,out:&mut [i32;19])->bool{
    if path.is_null(){return false}
    let Some((_,ids))=std::ffi::CStr::from_ptr(path).to_str().ok()
        .and_then(crate::corpse::canonical).and_then(crate::rigid_ragdoll::joint_ids) else{return false};
    *out=ids;true
}
fn smooth(t:f32)->f32{
    let x=t.clamp(0.,1.);x*x*(3.-2.*x)
}
// Retain the true projected position for ghosts, halo and streaks. Fade only
// outside the film gate, over 35% of the shorter dimension.
fn gate(q:V3,v:&View)->f32{
    let x=(-q.x).max(q.x-v.width).max(0.);
    let y=(-q.y).max(q.y-v.height).max(0.);
    1.-smooth(x.hypot(y)/(0.35*v.width.min(v.height)))
}
fn transmission(o:V3,end:V3,poses:&[Pose])->f32{
    // Joint indices follow rigid_ragdoll::JOINT_NAMES. Use separate limbs
    // rather than the movement hull, which also fills the gaps between them.
    const PARTS:[(usize,usize,f32);18]=[
        (0,2,7.5),(2,4,8.),(7,10,5.),(4,5,4.),(5,6,4.),(6,6,5.3),
        (7,8,3.8),(8,9,3.1),(10,11,3.8),(11,12,3.1),
        (0,13,5.),(13,14,4.7),(14,15,3.6),(15,15,4.),
        (0,16,5.),(16,17,4.7),(17,18,3.6),(18,18,4.)];
    let delta=end.sub(o);
    let len=delta.len();
    let Some(d)=delta.unit()else{return 0.};
    let mut gain=1f32;
    for p in poses{
        // Skip invalid palettes and the body carrying the POV camera.
        if p[6].sub(o).len()<13.||!(10.0..=50.).contains(&p[6].sub(p[0]).len()){continue}
        let rel=p[0].sub(o);
        if rel.sub(d.mul(rel.dot(d).clamp(0.,len))).len()>66.{continue}
        for (i,j,r) in PARTS{
            let a=p[i].sub(o);let b=p[j].sub(p[i]);
            if !a.finite()||!b.finite()||b.len()>32.{continue}
            // Closest points on the finite camera-source and bone segments.
            let side=b.sub(d.mul(b.dot(d)));
            let t=(-a.dot(side)/side.dot(side).max(1e-8)).clamp(0.,1.);
            let along=a.add(b.mul(t)).dot(d).clamp(0.,len);
            let diff=a.sub(d.mul(along));
            let t=(-diff.dot(b)/b.dot(b).max(1e-8)).clamp(0.,1.);
            let gap=diff.add(b.mul(t)).len()-r;
            gain=gain.min(smooth(gap+0.5));
            if gain==0.{return 0.}
        }
    }
    gain
}
#[no_mangle]pub extern "C" fn cycles_lens_trace(view:&View,ray:Ray){
    use crate::mvm;
    let auto=crate::SETTINGS.lock().unwrap().lens;
    extern "C"{fn demo_lens_poses(poses:*mut Pose)->u32;}
    let mut poses=[[V3::default();19];64];
    let mut count=None;
    let mut visibility=|o:V3,end:V3|{
        if !clear_path(o,end,ray){return 0.}
        let n=*count.get_or_insert_with(||unsafe{demo_lens_poses(poses.as_mut_ptr()) as usize});
        transmission(o,end,&poses[..n])
    };
    let mut sun=(0.,0.,0.);
    if auto.flags&1!=0&&auto.sun>0.{
        let [x,y,z]=*mvm::DIR.lock().unwrap();
        let mut v=*view;for i in [3,7,11,15]{v.matrix[i]=0.;}
        if let Some(q)=v.project(V3::new(-x,-y,-z)){
            let (u,w)=(q.x/view.width,q.y/view.height);
            let fade=gate(q,view);
            if fade>0.{
                if let Some((o,d))=view.ray(q.x,q.y){
                    sun=(u,w,fade*visibility(o,o.add(d.mul(32768.))));
                }
            }
        }
    }
    *mvm::SUN.lock().unwrap()=sun;
    let mut t=TraceRequest::default();
    if unsafe{cycles_lights_trace(&mut t)}!=0{
        let (mut p,mut n)=(V3::default(),V3::default());
        let result=ray(t.start,t.end,&mut p,&mut n);
        let mut s=state();
        if result==0&&s.placing==Some(3){s.placing=Some(4);}
        s.trace_result(t,result==1,p,n);
    }
    let items={let e=state();e.slots.each_ref().map(|s|s.light)};
    for (i,l) in items.into_iter().enumerate(){
        let Some(l)=l.filter(|l|l.kind==3&&l.enabled!=0&&l.fx.occlude!=0)else{continue};
        let visible=view.linear(l.position).filter(|q|gate(*q,view)>0.)
            .and_then(|q|view.ray(q.x,q.y)).map_or(0.,|(o,_)|visibility(o,l.position));
        let mut e=state();let s=&mut e.slots[i];
        if s.light==Some(l){s.visibility=visible;}
    }
}
#[repr(C)]#[derive(Clone,Copy,Default)]
pub struct Sprite{x:f32,y:f32,rx:f32,ry:f32,angle:f32,rgb:V3,alpha:f32,sides:u32,ring:f32}
fn sprites(l:Light,q:V3,v:&View,mut emit:impl FnMut(Sprite)){
    let f=l.fx;let h=v.height;
    let gain=f.intensity*gate(q,v);
    if gain<=0.{return}
    let c=l.color;
    let mut draw=|p:V3,rx:f32,ry:f32,angle:f32,rgb:V3,a:f32,sides:u32,ring:f32|{
        if a*gain>0.001&&rx>0.&&ry>0.{emit(Sprite{x:p.x,y:p.y,rx:rx*h,ry:ry*h,angle,rgb,alpha:(a*gain).min(1.),sides,ring})}
    };
    for (s,a) in [(1.,0.2),(0.5,0.35),(0.2,0.7),(0.07,1.5)]{
        draw(q,f.size*s,f.size*s,0.,c,f.glow*a,48,0.);
    }
    let rot=f.rotation.to_radians();
    for i in 0..f.rays{
        let a=rot+i as f32*std::f32::consts::TAU/f.rays as f32;
        let len=f.length*if i%2==0{0.5}else{0.32};
        let p=q.add(V3::new(a.cos(),a.sin(),0.).mul(len*h*0.5));
        draw(p,len*0.5,0.0025,a,c,f.ray_amount*0.55,4,0.);
    }
    for (w,a) in [(0.015,0.15),(0.003,0.65),(0.001,1.)]{
        draw(q,f.stretch*0.5,w,rot,V3::new(0.45,0.65,1.),f.streak*a,24,0.);
    }
    let axis=V3::new(v.width*0.5-q.x,h*0.5-q.y,0.);
    for i in 0..f.ghosts{
        let p=q.add(axis.mul((i+1) as f32*f.spacing));
        let r=[0.018,0.046,0.012,0.072,0.024][i as usize%5];
        let tint=[c,V3::new(c.z,c.x,c.y),V3::new(c.y,c.z,c.x)][i as usize%3];
        draw(p,r,r,rot,tint,f.ghost_amount*0.27,6,0.);
        draw(p,r,r,rot,tint,f.ghost_amount*0.15,6,0.93);
    }
    for (i,tint) in [V3::new(1.,0.3,0.1),V3::new(0.3,1.,0.4),V3::new(0.3,0.5,1.)].into_iter().enumerate(){
        let r=f.halo_size*(1.-i as f32*0.025);
        draw(q.add(axis.mul(0.5)),r,r,0.,tint,f.halo*0.22,96,0.92);
    }
}
#[no_mangle]pub unsafe extern "C" fn cycles_lens_draw(v:&View,out:*mut Sprite,cap:usize)->usize{
    let mut n=0;
    for s in &state().slots{
        let Some(mut l)=s.light.filter(|l|l.kind==3&&l.enabled!=0)else{continue};
        if l.fx.occlude!=0{l.fx.intensity*=s.visibility;}
        if let Some(q)=v.linear(l.position){sprites(l,q,v,|p|if n<cap{out.add(n).write(p);n+=1});}
    }n
}
