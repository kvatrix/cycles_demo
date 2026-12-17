//! Map-scoped native lamps and editor. No filesystem, game pointers or graphics API.
//! Native particle-light rendering is adapted from SOURCE:MVM; see the dedicated notice.
use serde::{Deserialize,Serialize};
include!("flare.inc");
use std::sync::{Mutex, OnceLock};

pub const CAP: usize = 16;
const MAX_DRAW: usize = 512;
const HIT: f32 = 8.0; // Existing overlay hit-padding role.
const HANDLE: f32 = 72.0; // Three inherited 24 px control rows.
const RING: f32 = 40.0; // Existing minimum decoration target.

#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq,Serialize,Deserialize)]
pub struct V3 { pub x: f32, pub y: f32, pub z: f32 }
impl V3 {
    fn new(x:f32,y:f32,z:f32)->Self { Self{x,y,z} }
    fn add(self,b:Self)->Self { Self::new(self.x+b.x,self.y+b.y,self.z+b.z) }
    fn sub(self,b:Self)->Self { Self::new(self.x-b.x,self.y-b.y,self.z-b.z) }
    fn mul(self,s:f32)->Self { Self::new(self.x*s,self.y*s,self.z*s) }
    fn dot(self,b:Self)->f32 { self.x*b.x+self.y*b.y+self.z*b.z }
    fn cross(self,b:Self)->Self { Self::new(self.y*b.z-self.z*b.y,self.z*b.x-self.x*b.z,self.x*b.y-self.y*b.x) }
    fn len(self)->f32 { self.dot(self).sqrt() }
    fn unit(self)->Option<Self> { let l=self.len(); (l.is_finite()&&l>1e-6).then(||self.mul(1./l)) }
    fn finite(self)->bool { self.x.is_finite()&&self.y.is_finite()&&self.z.is_finite() }
}
fn axis(i:u32)->V3 { match i {0=>V3::new(1.,0.,0.),1=>V3::new(0.,1.,0.),_=>V3::new(0.,0.,1.)} }

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq,Serialize,Deserialize)]
pub struct Light {
    pub id:u32, pub kind:u32, pub enabled:u32, pub shadows:u32,
    pub position:V3, pub angles:V3, pub color:V3,
    pub lumens:f32, pub range:f32, pub radius:f32, pub width:f32, pub height:f32,
    pub inner:f32, pub outer:f32,
    pub fx:Optics,
}
impl Default for Light {
    fn default()->Self { Self{id:0,kind:0,enabled:1,shadows:1,position:V3::default(),angles:V3::default(),
        color:V3::new(1.,1.,1.),lumens:1500.,range:400.,radius:8.,width:64.,height:64.,inner:30.,outer:60.,fx:Optics::default()} }
}
fn valid(mut l:Light)->Option<Light> {
    if l.kind>3 || !l.fx.valid() || !l.position.finite() || !l.angles.finite() || !l.color.finite()
        || [l.lumens,l.range,l.radius,l.width,l.height,l.inner,l.outer].iter().any(|v|!v.is_finite()) {return None;}
    if l.position.len()>1_000_000. { return None; }
    l.enabled=u32::from(l.enabled!=0); l.shadows=u32::from(l.shadows!=0);
    l.color=V3::new(l.color.x.clamp(0.,1.),l.color.y.clamp(0.,1.),l.color.z.clamp(0.,1.));
    l.lumens=l.lumens.clamp(0.,100_000.); l.range=l.range.clamp(8.,4096.);
    l.radius=l.radius.clamp(0.1,128.); l.width=l.width.clamp(1.,512.); l.height=l.height.clamp(1.,512.);
    l.outer=l.outer.clamp(1.,170.); l.inner=l.inner.clamp(0.,l.outer);
    l.angles=V3::new(wrap(l.angles.x),wrap(l.angles.y),wrap(l.angles.z));
    Some(l)
}
fn wrap(v:f32)->f32 { (v+180.).rem_euclid(360.)-180. }
fn basis(a:V3)->(V3,V3,V3) {
    let (sp,cp)=a.x.to_radians().sin_cos(); let (sy,cy)=a.y.to_radians().sin_cos();
    let (sr,cr)=a.z.to_radians().sin_cos();
    let f=V3::new(cp*cy,cp*sy,-sp);
    let r=V3::new(-sy,cy,0.); let u=f.cross(r);
    (f,r.mul(cr).add(u.mul(sr)),u.mul(cr).sub(r.mul(sr)))
}
fn rotate(v:V3,a:V3,angle:f32)->V3 {
    let (s,c)=angle.to_radians().sin_cos();
    v.mul(c).add(a.cross(v).mul(s)).add(a.mul(a.dot(v)*(1.-c)))
}
fn rotated_angles(angles:V3,a:V3,delta:f32)->V3 {
    let (f,r,_)=basis(angles);let f=rotate(f,a,delta);let r=rotate(r,a,delta);
    let pitch=(-f.z).clamp(-1.,1.).asin().to_degrees();
    let yaw=f.y.atan2(f.x).to_degrees();
    let (_,r0,u0)=basis(V3::new(pitch,yaw,0.));
    V3::new(pitch,yaw,r.dot(u0).atan2(r.dot(r0)).to_degrees())
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct View { pub matrix:[f32;16], pub width:f32, pub height:f32, pub fish:crate::fisheye::Mapping }
impl View {
    fn project(&self,p:V3)->Option<V3> {
        let q=self.linear(p)?;
        let xy=self.fish.project(glam::vec2(self.width,self.height)*0.5,glam::vec2(q.x,q.y))?;
        Some(V3::new(xy.x,xy.y,q.z))
    }
    fn linear(&self,p:V3)->Option<V3> {
        let m=&self.matrix; let w=m[12]*p.x+m[13]*p.y+m[14]*p.z+m[15];
        if !p.finite()||!w.is_finite()||w<0.01 {return None;}
        let x=(1.+(m[0]*p.x+m[1]*p.y+m[2]*p.z+m[3])/w)*self.width*0.5;
        let y=(1.-(m[4]*p.x+m[5]*p.y+m[6]*p.z+m[7])/w)*self.height*0.5;
        (x.is_finite()&&y.is_finite()).then_some(V3::new(x,y,w))
    }
    fn inverse(&self)->Option<[[f32;4];4]> {
        if self.width<1.||self.height<1.||!self.width.is_finite()||!self.height.is_finite()
            ||self.matrix.iter().any(|v|!v.is_finite()) {return None;}
        let mut a=[[0f32;8];4];
        for r in 0..4 {for c in 0..4 {a[r][c]=self.matrix[r*4+c];} a[r][r+4]=1.;}
        for c in 0..4 {
            let p=(c..4).max_by(|&x,&y|a[x][c].abs().total_cmp(&a[y][c].abs()))?;
            if a[p][c].abs()<1e-10 {return None;} a.swap(c,p);
            let d=a[c][c];for k in 0..8 {a[c][k]/=d;}
            for r in 0..4 {if r!=c {let f=a[r][c];for k in 0..8 {a[r][k]-=f*a[c][k];}}}
        }
        let mut out=[[0.;4];4]; for r in 0..4 {out[r].copy_from_slice(&a[r][4..]);} Some(out)
    }
    fn ray(&self,x:f32,y:f32)->Option<(V3,V3)> {
        if !x.is_finite()||!y.is_finite(){return None;}
        let [x,y]=self.fish.source(glam::vec2(self.width,self.height)*0.5,glam::vec2(x,y))?.to_array();
        let inv=self.inverse()?;
        let unproject=|z:f32|->Option<V3> {
            let v=[x/self.width*2.-1.,1.-y/self.height*2.,z,1.];
            let mut p=[0.;4]; for r in 0..4 { for c in 0..4 {p[r]+=inv[r][c]*v[c];} }
            if p[3].abs()<1e-8 {return None;}
            let p=V3::new(p[0]/p[3],p[1]/p[3],p[2]/p[3]);p.finite().then_some(p)
        };
        let mut a=unproject(0.001)?; let mut b=unproject(0.999)?;
        // Both normal and reversed-Z matrices: positive clip W increases into the scene.
        if self.linear(a)?.z>self.linear(b)?.z {std::mem::swap(&mut a,&mut b);}
        Some((a,b.sub(a).unit()?))
    }
    fn units(&self,p:V3,pixels:f32)->Option<f32> {
        let q=self.project(p)?; let (o,d)=self.ray(q.x,q.y)?;
        let (_,dx)=self.ray(q.x+pixels,q.y).or_else(||self.ray(q.x-pixels,q.y))?;
        let t=p.sub(o).dot(d); let den=dx.dot(d);
        if t<=0.||den.abs()<1e-5{return None;}
        Some(o.add(dx.mul(t/den)).sub(p).len().max(0.01))
    }
}
fn plane(o:V3,d:V3,p:V3,n:V3)->Option<V3> {
    let den=d.dot(n);if den.abs()<1e-5{return None;}
    let t=p.sub(o).dot(n)/den;(t>=0.&&t.is_finite()).then(||o.add(d.mul(t)))
}
fn axis_parameter(o:V3,d:V3,p:V3,a:V3)->Option<f32> {
    let w=o.sub(p);let ad=a.dot(d);let den=1.-ad*ad;
    (den>0.005).then(||(a.dot(w)-ad*d.dot(w))/den)
}
fn segment_distance(p:V3,a:V3,b:V3)->f32 {
    let a=V3::new(a.x,a.y,0.);let b=V3::new(b.x,b.y,0.);let p=V3::new(p.x,p.y,0.);
    let v=b.sub(a);let t=(p.sub(a).dot(v)/v.dot(v).max(0.001)).clamp(0.,1.);
    p.sub(a.add(v.mul(t))).len()
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Draw {
    // 0 line, 1 circle, 2 square. Role: 0 ordinary, 1 selected, 2 disabled.
    pub kind:u32,pub role:u32,pub light:u32,pub handle:u32,
    pub a:[f32;2],pub b:[f32;2],pub radius:f32,pub label:u32,
}
#[derive(Clone)]
struct Gesture { slot:usize, before:Light, handle:u32, start:V3, normal:V3, start_value:f32 }
#[derive(Clone,Default)]
struct Slot { light:Option<Light>, revision:u64, owned:bool, applied:u64, status:u32, attempted:u64,visibility:f32 }
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Op {pub epoch:u64,pub revision:u64,pub slot:u32,pub action:u32,pub light:Light}
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct TraceRequest {pub epoch:u64,pub serial:u64,pub start:V3,pub end:V3}
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Input {
    pub view:View,pub x:f32,pub y:f32,
    pub menu:u32,pub focused:u32,pub blocked:u32,pub pressed:u32,pub down:u32,
    pub escape:u32,pub delete:u32,
}
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Info {
    pub epoch:u64,pub selected:u32,pub count:u32,pub tool:u32,pub placing:u32,
    pub captured:u32,pub available:u32,pub status:u32,pub pending:u32,pub shutdown:u32,
}
pub struct Editor {
    viewport:View,
    epoch:u64,next_id:u32,seq:u64,slots:[Slot;CAP],selected:u32,tool:u32,placing:Option<u32>,
    gesture:Option<Gesture>,trace:Option<TraceRequest>,trace_taken:bool,
    menu:bool,latched:bool,available:bool,status:u32,shutdown:bool,draw:Vec<Draw>,
}
impl Default for Editor {
    fn default()->Self {Self{viewport:View::default(),epoch:1,next_id:1,seq:0,slots:std::array::from_fn(|_|Slot::default()),
        selected:0,tool:0,placing:None,gesture:None,trace:None,trace_taken:false,
        menu:false,latched:false,available:false,status:0,shutdown:false,draw:Vec::with_capacity(MAX_DRAW)}}
}
impl Editor {
    fn selected_slot(&self)->Option<usize>{self.slots.iter().position(|s|s.light.is_some_and(|l|l.id==self.selected))}
    fn touch(&mut self,i:usize,l:Light){if self.slots[i].light!=Some(l) {
        if self.slots[i].light.map(|old|old.id)!=Some(l.id){self.slots[i].visibility=0.;}
        self.slots[i].light=Some(l);self.slots[i].revision=self.slots[i].revision.wrapping_add(1).max(1);self.slots[i].status=0;
    }}
    fn cancel(&mut self) {
        if let Some(g)=self.gesture.take(){self.touch(g.slot,g.before);}
        self.trace=None;self.trace_taken=false;self.placing=None;
    }
    fn reset(&mut self,epoch:u64){
        let available=self.available;let next_id=self.next_id;let shutdown=self.shutdown;
        *self=Self::default();self.epoch=epoch;self.available=available;self.next_id=next_id;self.shutdown=shutdown;
    }
    fn add(&mut self,kind:u32,p:V3,n:V3)->bool {
        if self.shutdown||kind>3{return false;}
        let Some(i)=self.slots.iter().position(|s|s.light.is_none()&&!s.owned) else {self.status=6;return false;};
        let dir=n.unit().unwrap_or(V3::new(0.,0.,1.));
        let mut l=Light{id:self.next_id,kind,position:p.add(dir.mul(if kind==3{0.5}else{8.})),
            angles:V3::new(dir.z.asin().to_degrees(),(-dir.y).atan2(-dir.x).to_degrees(),0.),
            outer:if kind==2{150.}else{60.},..Light::default()};
        if kind==3{l.color=V3::new(1.,0.85,0.65);self.tool=0;}
        self.next_id=self.next_id.wrapping_add(1).max(1);self.selected=l.id;self.touch(i,l);
        if kind==0&&(self.tool==1||self.tool==4){self.tool=0;}
        self.status=0;true
    }
    fn remove(&mut self) {
        self.cancel();
        if let Some(i)=self.selected_slot(){let s=&mut self.slots[i];s.light=None;s.revision=s.revision.wrapping_add(1).max(1);}
        self.selected=self.slots.iter().find_map(|s|s.light.map(|l|l.id)).unwrap_or(0);
        if self.selected_slot().is_some_and(|i|self.slots[i].light.unwrap().kind==0)&&(self.tool==1||self.tool==4){self.tool=0;}
    }
    fn set(&mut self,l:Light)->bool {
        if self.shutdown||self.gesture.is_some(){return false;}
        let Some(l)=valid(l) else {return false;};
        let Some(i)=self.slots.iter().position(|s|s.light.is_some_and(|v|v.id==l.id)) else{return false;};
        // Changing kind is an explicit new emitter, not a settings side effect.
        if self.slots[i].light.unwrap().kind!=l.kind{return false;}
        self.touch(i,l);true
    }
    fn command(&mut self,cmd:u32,arg:u32)->bool {
        match cmd {
            1 if arg<=4&&!self.shutdown&&self.available=>{self.cancel();self.placing=Some(arg);self.status=0;true},
            2=>{self.remove();true},
            3 if arg<=4=>{
                if self.selected_slot().is_some_and(|i|self.slots[i].light.unwrap().kind==0)&&(arg==1||arg==4){return false;}
                self.cancel();self.tool=arg;true
            },
            4=>{
                self.cancel();self.selected=arg;
                if self.selected_slot().is_some_and(|i|self.slots[i].light.unwrap().kind==3){self.tool=0;}
                if self.selected_slot().is_some_and(|i|self.slots[i].light.unwrap().kind==0)&&(self.tool==1||self.tool==4){self.tool=0;}
                self.selected_slot().is_some()
            },
            5=>{self.cancel();true},
            6=>{for s in &mut self.slots{s.attempted=0;s.status=0;}self.status=0;true},
            7=>{self.cancel();self.available=false;self.shutdown=true;for s in &mut self.slots{
                if s.light.take().is_some(){s.revision=s.revision.wrapping_add(1).max(1);}
            }true},
            _=>false,
        }
    }
    fn info(&self)->Info {
        let selected=self.selected_slot();
        Info{epoch:self.epoch,selected:self.selected,count:self.slots.iter().filter(|s|s.light.is_some()).count() as u32,
            tool:self.tool,placing:self.placing.map_or(0,|v|v+1),captured:u32::from(self.gesture.is_some()||self.trace.is_some()),
            available:u32::from(self.available),status:if self.status!=0{self.status}else{selected.map_or(0,|i|self.slots[i].status)},
            pending:u32::from(self.trace.is_some()),shutdown:u32::from(self.shutdown&&self.slots.iter().all(|s|!s.owned))}
    }
    fn ops(&mut self)->Vec<Op> {
        let mut out=Vec::with_capacity(CAP);
        for (i,s) in self.slots.iter_mut().enumerate() {
            let desired=s.light.filter(|l|l.kind!=3&&l.enabled!=0&&!self.shutdown);
            if desired.is_none() {
                if s.owned {out.push(Op{epoch:self.epoch,revision:s.revision,slot:i as u32,action:2,light:s.light.unwrap_or_default()});}
                continue;
            }
            if !self.available{continue;}
            if s.applied==s.revision&&s.owned{continue;}
            // A failed operation is retried only after an edit or explicit Retry.
            if s.attempted==s.revision&&s.status>=3{continue;}
            s.attempted=s.revision;
            out.push(Op{epoch:self.epoch,revision:s.revision,slot:i as u32,action:1,light:desired.unwrap()});
        }out
    }
    fn ack(&mut self,op:Op,status:u32,owned:bool) {
        if op.epoch!=self.epoch||op.slot as usize>=CAP{return;}
        let s=&mut self.slots[op.slot as usize];s.owned=owned;
        if status==0 {s.applied=if op.action==1{op.revision}else{0};}
        // Do not show the result of an obsolete edit as the current result.
        if op.revision==s.revision{s.status=if status==0&&owned{1}else{status};}
    }
    fn trace_result(&mut self,request:TraceRequest,hit:bool,p:V3,n:V3) {
        let Some(current)=self.trace else{return;};
        if request.epoch!=self.epoch||request.serial!=current.serial{return;}
        self.trace=None;self.trace_taken=false;
        if !self.menu||self.shutdown{return;}
        if self.placing==Some(4){
            if let Some(dir)=request.end.sub(request.start).unit(){
                if self.add(3,dir,V3::default()){
                    let i=self.selected_slot().unwrap();let mut l=self.slots[i].light.unwrap();
                    l.fx.sky=1;l.position=request.start.add(dir.mul(32768.));self.touch(i,l);self.placing=None;
                }
            }
            return;
        }
        if !hit||!p.finite()||!n.finite()||n.len()<0.5 {self.status=5;return;}
        if let Some(kind)=self.placing{if self.add(kind,p,n){self.placing=None;}}
    }
    fn push(&mut self,d:Draw){if self.draw.len()<MAX_DRAW{self.draw.push(d);}}
    fn line(&mut self,v:&View,a:V3,b:V3,id:u32,h:u32,label:u32){
        if let (Some(a),Some(b))=(v.project(a),v.project(b)){
            self.push(Draw{kind:0,role:1,light:id,handle:h,a:[a.x,a.y],b:[b.x,b.y],radius:0.,label});
        }
    }
    fn geometry(&mut self,v:&View) {
        self.draw.clear();
        for i in 0..CAP {
            let Some(l)=self.slots[i].light else{continue;};
            let Some(p)=v.marker(l) else{continue;};
            if p.x<12.||p.y<12.||p.x>v.width-12.||p.y>v.height-12.{continue;}
            let selected=l.id==self.selected;
            self.push(Draw{kind:if selected{2}else{1},role:if l.enabled==0{2}else{u32::from(selected)},
                light:l.id,handle:0,a:[p.x,p.y],b:[p.z,0.],radius:6.,..Draw::default()});
            if !selected{continue;}
            let Some(size)=v.units(l.position,HANDLE)else{continue;};
            let (f,r,u)=basis(l.angles);
            match self.tool {
                0=>for k in 0..3{self.line(v,l.position,l.position.add(axis(k).mul(size)),l.id,k+1,k+1);},
                1 if l.kind!=0=>{
                    let radius=v.units(l.position,RING).unwrap_or(size*0.5);
                    for k in 0..3 {
                        let a=axis((k+1)%3);let b=axis((k+2)%3);
                        for seg in 0..48 {let t=seg as f32*std::f32::consts::TAU/48.;
                            let t2=(seg+1)as f32*std::f32::consts::TAU/48.;
                            self.line(v,l.position.add(a.mul(t.cos()*radius)).add(b.mul(t.sin()*radius)),
                                l.position.add(a.mul(t2.cos()*radius)).add(b.mul(t2.sin()*radius)),l.id,k+4,if seg==0{k+1}else{0});
                        }
                    }
                },
                2=>{
                    let minimum=v.units(l.position,RING).unwrap_or(size*0.5);
                    if l.kind==2 {
                        self.line(v,l.position,l.position.add(r.mul((l.width*0.5).max(minimum))),l.id,7,4);
                        self.line(v,l.position,l.position.add(u.mul((l.height*0.5).max(minimum))),l.id,8,5);
                        let a=l.position.sub(r.mul(l.width*0.5)).sub(u.mul(l.height*0.5));
                        let b=a.add(r.mul(l.width));let c=b.add(u.mul(l.height));let d=c.sub(r.mul(l.width));
                        for (a,b) in [(a,b),(b,c),(c,d),(d,a)] {self.line(v,a,b,l.id,0,0);}
                    }else{self.line(v,l.position,l.position.add(r.mul(l.radius.max(minimum))),l.id,9,6);}
                },
                3=>{
                    let minimum=v.units(l.position,RING).unwrap_or(size*0.5);
                    self.line(v,l.position,l.position.add(f.mul(l.range.max(minimum))),l.id,10,7);
                },
                4 if l.kind!=0=>{
                    let reach=size;let end=l.position.add(f.mul(reach));let cone=(l.outer*0.5).to_radians();
                    let side=end.add(r.mul(cone.tan()*reach));
                    self.line(v,l.position,side,l.id,11,8);
                    self.line(v,end,side,l.id,11,0);
                },
                _=>{}
            }
        }
    }
    fn pick(&self,p:V3)->Option<(u32,u32)> {
        // Handles win over a marker only beyond its centre target.
        self.draw.iter().filter(|d|d.kind!=0)
            .filter_map(|d|{let dist=segment_distance(p,V3::new(d.a[0],d.a[1],0.),V3::new(d.a[0],d.a[1],0.));
                (dist<=d.radius+HIT).then_some((dist,d.b[0],d.light,0))})
            .min_by(|a,b|a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))).map(|(_,_,id,h)|(id,h)).or_else(||
                self.draw.iter().filter(|d|d.kind==0&&d.handle>0)
                .filter_map(|d|{let dist=segment_distance(p,V3::new(d.a[0],d.a[1],0.),V3::new(d.b[0],d.b[1],0.));
                    (dist<=HIT).then_some((dist,d.light,d.handle))})
                .min_by(|a,b|a.0.total_cmp(&b.0)).map(|(_,id,h)|(id,h)))
    }
    fn begin(&mut self,v:&View,x:f32,y:f32,h:u32) {
        let Some(slot)=self.selected_slot() else{return;};let before=self.slots[slot].light.unwrap();
        let Some((o,d))=v.ray(x,y)else{return;};
        let Some(p)=v.project(before.position)else{return;};
        let Some((_,normal))=v.ray(p.x,p.y)else{return;};
        let start=plane(o,d,before.position,normal).unwrap_or(before.position);
        let mut start_value=0.;
        if (1..=3).contains(&h){let Some(t)=axis_parameter(o,d,before.position,axis(h-1))else{return;};start_value=t;}
        if (4..=6).contains(&h) {
            let Some(p)=plane(o,d,before.position,axis(h-4))else{return;};
            let q=p.sub(before.position);start_value=q.dot(axis((h-4+2)%3)).atan2(q.dot(axis((h-4+1)%3)));
        }
        if (7..=10).contains(&h){
            let (f,r,u)=basis(before.angles);let a=match h{7|9=>r,8=>u,_=>f};
            let Some(t)=axis_parameter(o,d,before.position,a)else{return;};start_value=t;
        }
        self.gesture=Some(Gesture{slot,before,handle:h,start,normal,start_value});
    }
    fn drag(&mut self,v:&View,x:f32,y:f32) {
        let Some(g)=self.gesture.clone()else{return;};
        let Some((o,d))=v.ray(x,y)else{return;};let mut l=g.before;
        let (f,r,u)=basis(l.angles);
        match g.handle {
            0=>{if let Some(p)=plane(o,d,l.position,g.normal){l.position=l.position.add(p.sub(g.start));}},
            h @ 1..=3=>{if let Some(t)=axis_parameter(o,d,l.position,axis(h-1)){l.position=l.position.add(axis(h-1).mul(t-g.start_value));}},
            h @ 4..=6=>{
                if let Some(p)=plane(o,d,l.position,axis(h-4)){
                    let q=p.sub(l.position);let angle=q.dot(axis((h-4+2)%3)).atan2(q.dot(axis((h-4+1)%3)));
                    let delta=wrap((angle-g.start_value).to_degrees());
                    l.angles=rotated_angles(l.angles,axis(h-4),delta);
                }
            },
            h @ 7..=10=>{
                let a=match h {7|9=>r,8=>u,_=>f};
                if let Some(t)=axis_parameter(o,d,l.position,a) {
                    let delta=t-g.start_value;
                    match h {7=>l.width+=delta*2.,8=>l.height+=delta*2.,9=>l.radius+=delta,_=>l.range+=delta}
                }
            },
            11=>{
                if let Some(p)=plane(o,d,l.position,g.normal){
                    // Screen-plane angular change retains the original acquisition offset.
                    let size=v.units(l.position,HANDLE).unwrap_or(64.);
                    l.outer+=(p.sub(g.start).dot(r)/size)*60.;
                    l.inner=l.inner.min(l.outer.max(0.));
                }
            },
            _=>{}
        }
        if let Some(l)=valid(l){self.touch(g.slot,l);}
    }
    fn input(&mut self,input:Input) {
        self.menu=input.menu!=0&&input.focused!=0&&!self.shutdown;
        if !self.menu {self.cancel();self.draw.clear();self.latched=false;return;}
        self.viewport=input.view;
        if input.down==0{self.latched=false;}
        if input.escape!=0 {
            self.cancel();self.latched=input.down!=0;self.geometry(&input.view);return;
        }
        if input.delete!=0&&input.blocked==0 {self.remove();}
        self.geometry(&input.view);
        if self.gesture.is_some(){
            if input.down!=0{self.drag(&input.view,input.x,input.y);}else{self.gesture=None;}
            self.geometry(&input.view);return;
        }
        if input.pressed==0||self.latched||input.blocked!=0{return;}
        self.latched=true;
        if self.placing.is_some() {
            if self.trace.is_some(){return;}
            if let Some((o,d))=input.view.ray(input.x,input.y){
                self.seq=self.seq.wrapping_add(1).max(1);
                self.trace=Some(TraceRequest{epoch:self.epoch,serial:self.seq,start:o,end:o.add(d.mul(16380.))});
                self.trace_taken=false;
            }else{self.status=7;}
            return;
        }
        if let Some((id,h))=self.pick(V3::new(input.x,input.y,0.)){
            self.command(4,id);
            if h!=0||self.tool==0{self.begin(&input.view,input.x,input.y,h);}
        }
        self.geometry(&input.view);
    }
}

fn state()->std::sync::MutexGuard<'static,Editor>{
    static STATE:OnceLock<Mutex<Editor>>=OnceLock::new();
    STATE.get_or_init(||Mutex::new(Editor::default())).lock().unwrap_or_else(|e|e.into_inner())
}
pub fn report()->String{
    extern "C"{fn demo_lens_view(v:&mut View)->bool;}
    let mut v=View::default();let camera=unsafe{demo_lens_view(&mut v)};
    let s=state();let i=s.info();
    format!("camera={camera} trace={} count={} selected={} placing={} status={} emitted={} visible={}",
        i.available,i.count,i.selected,i.placing,i.status,s.slots.iter().filter(|x|x.owned).count(),
        s.slots.iter().filter(|x|x.light.is_some_and(|l|l.kind==3&&l.enabled!=0&&(x.visibility>0.||l.fx.occlude==0))).count())
}
pub fn place(args:&[u8])->String{
    let mut args=std::str::from_utf8(args).unwrap_or("").split_whitespace();
    let kind=match args.next(){Some("point")=>0,Some("spot")=>1,Some("area")=>2,Some("flare")=>3,Some("sun")=>4,
        _=>return "light_add point|spot|area|flare|sun x y".into()};
    let mut coordinate=||args.next()?.parse::<f32>().ok().filter(|x|(0.0..=1.).contains(x));
    let (Some(x),Some(y))=(coordinate(),coordinate())else{return "Expected normalized x y".into()};
    extern "C"{fn demo_lens_view(v:&mut View)->bool;}
    let mut v=state().viewport;
    if !unsafe{demo_lens_view(&mut v)}{return "No camera".into()}
    let mut s=state();
    if !s.menu||!s.command(1,kind){return "Open the lights page in a demo".into()}
    s.input(Input{view:v,x:x*v.width,y:y*v.height,pressed:1,menu:1,focused:1,..Default::default()});
    format!("pending={}",s.info().pending)
}
#[no_mangle] pub extern "C" fn cycles_lights_info()->Info{state().info()}
#[no_mangle] pub extern "C" fn cycles_lights_available(on:u32){let mut s=state();s.available=on!=0&&!s.shutdown;if !s.available{s.cancel();}}
#[no_mangle] pub extern "C" fn cycles_lights_release(){
    let mut s=state();s.cancel();s.menu=false;s.draw.clear();s.latched=false;
}
#[no_mangle] pub extern "C" fn cycles_lights_epoch(epoch:u64){let mut s=state();if epoch!=s.epoch{s.reset(epoch);}}
#[no_mangle] pub extern "C" fn cycles_lights_invalidate(epoch:u64){state().reset(epoch);}
#[no_mangle] pub extern "C" fn cycles_lights_rebind(){
    let mut e=state();e.cancel();e.epoch=e.epoch.wrapping_add(1);
    for s in &mut e.slots{s.owned=false;s.applied=0;s.attempted=0;s.status=0;s.visibility=0.;}
}
#[no_mangle] pub extern "C" fn cycles_lights_hit(x:f32,y:f32)->u32 {
    let s=state();u32::from(s.menu&&(s.placing.is_some()||s.gesture.is_some()||s.pick(V3::new(x,y,0.)).is_some()))
}
#[no_mangle] pub extern "C" fn cycles_lights_command(cmd:u32,arg:u32)->u32{u32::from(state().command(cmd,arg))}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_list(out:*mut Light,cap:u32)->u32 {
    if out.is_null(){return 0;}let s=state();let mut n=0;
    for l in s.slots.iter().filter_map(|s|s.light).take(cap as usize){out.add(n).write(l);n+=1;}n as u32
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_set(l:*const Light)->u32{
    if l.is_null(){return 0;}u32::from(state().set(l.read()))
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_input(input:*const Input){
    if !input.is_null(){state().input(input.read());}
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_draw(out:*mut Draw,cap:u32)->u32 {
    if out.is_null(){return 0;}let s=state();let n=s.draw.len().min(cap as usize);std::ptr::copy_nonoverlapping(s.draw.as_ptr(),out,n);n as u32
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_ops(out:*mut Op,cap:u32)->u32 {
    if out.is_null()||cap<CAP as u32{return 0;}let ops=state().ops();std::ptr::copy_nonoverlapping(ops.as_ptr(),out,ops.len());ops.len() as u32
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_ack(op:*const Op,status:u32,owned:u32){
    if !op.is_null(){state().ack(op.read(),status,owned!=0);}
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_trace(out:*mut TraceRequest)->u32 {
    if out.is_null(){return 0;}let mut s=state();if s.trace_taken{return 0;}
    if let Some(t)=s.trace{s.trace_taken=true;out.write(t);1}else{0}
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_trace_result(t:*const TraceRequest,hit:u32,p:V3,n:V3){
    if !t.is_null(){state().trace_result(t.read(),hit!=0,p,n);}
}
#[no_mangle] pub unsafe extern "C" fn cycles_lights_native_values(l:*const Light,out:*mut V3)->u32 {
    if l.is_null()||out.is_null(){return 0;}let Some(l)=valid(l.read())else{return 0;};
    let (f,_,_)=basis(l.angles);
    let cp=[l.position,V3::new(l.lumens,l.range,l.radius),f,V3::new(l.inner,l.outer,l.angles.z.to_radians()),
        V3::new(l.width,l.height,0.),l.color];
    std::ptr::copy_nonoverlapping(cp.as_ptr(),out,6);1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn view()->View {
        // Looking along +X, reversed-Z, 90 degree horizontal FOV.
        View{matrix:[0.,-1.,0.,0., 0.,0.,1.,0., 0.,0.,0.,1., 1.,0.,0.,0.],width:800.,height:600.,fish:Default::default()}
    }
    fn editor()->Editor {let mut s=Editor::default();s.available=true;s.menu=true;s.add(1,V3::new(100.,0.,-8.),V3::new(0.,0.,1.));s}
    #[test] fn projection_ray_roundtrip_and_reverse_z(){
        let v=view();for p in [V3::new(100.,0.,0.),V3::new(250.,50.,20.)]{
            let q=v.project(p).unwrap();let (o,d)=v.ray(q.x,q.y).unwrap();
            assert!(d.cross(p.sub(o)).len()<0.01);assert!(d.x>0.);
        }
        assert!(v.project(V3::new(-1.,0.,0.)).is_none());
        assert!(View::default().ray(0.,0.).is_none());
    }
    #[test] fn normal_z_ray_and_nonfinite_rejected(){
        let mut v=view();v.matrix[8]=1.;v.matrix[11]=-1.;
        let (o,d)=v.ray(400.,300.).unwrap();assert!(o.x<2.&&d.x>0.);
        assert!(v.ray(f32::NAN,0.).is_none());
        assert!(valid(Light{range:f32::INFINITY,..Light::default()}).is_none());
    }
    #[test] fn flare_ghost_continues_outside_frame(){
        let v=view();
        let mut l=Light::default();l.fx=Optics::default();
        let mut last=1.;
        for x in [800.,820.,900.,970.,1010.]{
            let q=V3::new(x,300.,100.);
            let gain=gate(q,&v);
            assert!(gain<=last);last=gain;
            let mut in_frame=0;
            sprites(l,q,&v,|s|if s.x>0.&&s.x<v.width{in_frame+=1});
            assert_eq!(in_frame>0,x<1010.);
        }
        assert_eq!(last,0.);
        assert_eq!(gate(V3::new(0.,0.,1.),&v),1.);
    }
    #[test] fn posed_player_blocks_only_between_camera_and_source(){
        let mut p=[V3::new(80.,0.,0.);19];
        p[4].z=22.;p[5].z=26.;p[6].z=32.;
        p[7]=V3::new(80.,8.,22.);p[8]=V3::new(80.,20.,22.);p[9]=V3::new(80.,31.,22.);
        for (y,z,expected) in [(0.,32.,0.),(0.,16.,0.),(20.,22.,0.),(20.,12.,1.)]{
            let o=V3::new(0.,y,z);
            assert_eq!(transmission(o,V3::new(500.,y,z),&[p]),expected);
            assert_eq!(transmission(o,V3::new(60.,y,z),&[p]),1.);
        }
        assert_eq!(transmission(p[6],p[0],&[p]),1.);
    }
    #[test] fn click_nearest_marker_and_gizmo_threshold(){
        let mut s=editor();s.geometry(&view());assert_eq!(s.pick(V3::new(400.,300.,0.)),Some((1,0)));
        assert_eq!(s.pick(V3::new(328.,300.,0.)),Some((1,2)));
        assert_eq!(s.pick(V3::new(10.,10.,0.)),None);
    }
    #[test] fn plane_drag_retains_grab_offset_cancel_restores(){
        let mut s=editor();let before=s.slots[0].light.unwrap();
        s.begin(&view(),405.,305.,0);s.drag(&view(),425.,315.);
        let after=s.slots[0].light.unwrap();assert!((after.position.y-before.position.y+5.).abs()<0.01);
        s.cancel();assert_eq!(s.slots[0].light,Some(before));
    }
    #[test] fn constrained_axis_and_parallel_guard(){
        let mut s=editor();let before=s.slots[0].light.unwrap();
        s.begin(&view(),328.,300.,2);s.drag(&view(),288.,300.);
        let after=s.slots[0].light.unwrap();assert!((after.position.y-before.position.y-10.).abs()<0.01);
        assert_eq!(after.position.x,before.position.x);
        assert!(axis_parameter(V3::default(),axis(0),axis(1),axis(0)).is_none());
    }
    #[test] fn epoch_forgets_native_indices_without_destroying_new_world(){
        let mut s=editor();let op=s.ops()[0];s.ack(op,0,true);s.reset(2);
        assert!(s.ops().is_empty());s.ack(op,0,true);assert!(!s.slots[0].owned);
    }
    #[test] fn delete_and_detach_wait_for_actual_native_release(){
        let mut s=editor();let op=s.ops()[0];s.ack(op,0,true);s.command(7,0);
        assert_eq!(s.info().shutdown,0);let del=s.ops()[0];assert_eq!(del.action,2);
        s.ack(del,4,true);assert_eq!(s.info().shutdown,0);assert_eq!(s.ops().len(),1);
        s.ack(del,0,false);assert_eq!(s.info().shutdown,1);
    }
    #[test] fn stale_apply_ack_does_not_skip_new_edit(){
        let mut s=editor();let first=s.ops()[0];let mut l=s.slots[0].light.unwrap();l.lumens=2000.;s.set(l);
        s.ack(first,0,true);let second=s.ops()[0];assert_eq!(second.light.lumens,2000.);
        s.ack(second,0,true);assert!(s.ops().is_empty());
    }
    #[test] fn failure_is_bounded_retry_is_explicit(){
        let mut s=editor();let op=s.ops()[0];s.ack(op,3,false);assert!(s.ops().is_empty());
        s.command(6,0);assert_eq!(s.ops().len(),1);
    }
    #[test] fn placement_generation_close_and_miss(){
        let mut s=Editor::default();s.available=true;s.command(1,2);
        let input=Input{view:view(),x:400.,y:300.,menu:1,focused:1,pressed:1,down:1,..Input::default()};
        s.input(input);let t=s.trace.unwrap();
        s.input(Input::default());s.trace_result(t,true,V3::new(100.,0.,0.),axis(2));assert_eq!(s.info().count,0);
        s.command(1,2);s.input(input);let t=s.trace.unwrap();s.trace_result(t,false,V3::default(),axis(2));
        assert_eq!(s.info().status,5);assert_eq!(s.info().placing,3);
    }
    #[test]fn sun_has_finite_depth_parallax_and_no_particle_handle(){
        extern "C" fn wall(a:V3,b:V3,p:&mut V3,_:&mut V3)->i32{
            if b.sub(a).len()>16384.{return -1}
            if a.x<21000.&&b.x>=21000.{*p=V3::new(21000.,0.,0.);return 1}
            0
        }
        assert!(clear_path(V3::default(),axis(1).mul(32768.),wall));
        assert!(!clear_path(V3::default(),axis(0).mul(32768.),wall));
        let mut s=Editor::default();s.available=true;assert!(s.command(1,4));
        s.input(Input{view:view(),x:400.,y:300.,menu:1,focused:1,pressed:1,down:1,..Input::default()});
        s.trace_result(s.trace.unwrap(),false,V3::default(),V3::default());
        let mut l=s.slots[0].light.unwrap();assert_eq!(l.fx.sky,1);assert!(s.ops().is_empty());
        let mut v=view();v.matrix[3]=100.;
        let x=v.marker(l).unwrap().x;assert!(x>401.&&x<402.);
        cycles_lens_distance(&v,&mut l,4096.);
        assert!((v.marker(l).unwrap().x-x).abs()<0.01);
        let mut count=0;sprites(l,v.marker(l).unwrap(),&v,|_|count+=1);
        assert!(count>10);
        let data=serde_json::to_string(&l).unwrap();
        assert_eq!(serde_json::from_str::<Light>(&data).unwrap(),l);
    }
    #[test] fn menu_close_focus_loss_release_all_editor_capture(){
        let mut s=editor();s.begin(&view(),400.,300.,0);s.drag(&view(),420.,300.);
        s.input(Input{menu:1,focused:0,..Input::default()});
        assert_eq!(s.info().captured,0);assert!(s.draw.is_empty());assert_eq!(s.slots[0].light.unwrap().position.y,0.);
    }
    #[test] fn native_parameters_color_energy_orientation_and_dimensions(){
        let l=Light{angles:V3::new(0.,90.,45.),width:100.,height:50.,..Light::default()};
        let mut cp=[V3::default();6];assert_eq!(unsafe{cycles_lights_native_values(&l,cp.as_mut_ptr())},1);
        assert!(cp[2].x.abs()<1e-5);assert!((cp[2].y-1.).abs()<1e-5);
        assert_eq!(cp[4],V3::new(100.,50.,0.));assert_eq!(cp[5],V3::new(1.,1.,1.));
    }
    #[test] fn disabled_lamp_releases_but_retains_record(){
        let mut s=editor();let op=s.ops()[0];s.ack(op,0,true);let mut l=op.light;l.enabled=0;s.set(l);
        let op=s.ops()[0];assert_eq!(op.action,2);s.ack(op,0,false);assert_eq!(s.info().count,1);
        l.enabled=1;s.set(l);assert_eq!(s.ops()[0].action,1);
    }
    #[test] fn cap_no_reuse_until_native_release(){
        let mut s=Editor::default();s.available=true;
        for _ in 0..CAP {assert!(s.add(0,axis(0).mul(100.),axis(2)));}
        for op in s.ops(){s.ack(op,0,true);}
        assert!(!s.add(0,axis(0),axis(2)));s.remove();assert!(!s.add(0,axis(0),axis(2)));
        let op=s.ops()[0];s.ack(op,0,false);assert!(s.add(0,axis(0),axis(2)));
    }
    #[test] fn world_axis_rotation_keeps_basis_and_roll(){
        let angles=V3::new(25.,40.,15.);let (f,r,u)=basis(angles);
        for a in [axis(0),axis(1),axis(2)]{
            let (f2,r2,u2)=basis(rotated_angles(angles,a,37.));
            assert!(f2.sub(rotate(f,a,37.)).len()<0.0001);
            assert!(r2.sub(rotate(r,a,37.)).len()<0.0001);
            assert!(u2.sub(rotate(u,a,37.)).len()<0.0001);
        }
    }
    #[test] fn size_drag_retains_acquisition_offset_and_reverses_at_clamp(){
        let mut s=editor();let mut light=s.slots[0].light.unwrap();light.kind=2;light.angles=V3::default();
        s.slots[0].light=Some(light);
        s.begin(&view(),272.,300.,7);s.drag(&view(),232.,300.);
        assert!((s.slots[0].light.unwrap().width-84.).abs()<0.01);
        s.drag(&view(),272.,300.);assert!((s.slots[0].light.unwrap().width-64.).abs()<0.01);
    }
    #[test] fn ffi_layout_matches_native(){
        use std::mem::size_of;
        assert_eq!(size_of::<Light>(),144);assert_eq!(size_of::<Op>(),168);
        assert_eq!(size_of::<Input>(),156);assert_eq!(size_of::<Info>(),48);
        assert_eq!(size_of::<Draw>(),40);assert_eq!(size_of::<TraceRequest>(),40);
    }
    #[test] fn distant_small_size_handle_remains_acquirable(){
        let mut s=editor();let mut l=s.slots[0].light.unwrap();
        l.position=V3::new(1000.,0.,0.);l.angles=V3::default();l.radius=0.1;
        s.slots[0].light=Some(l);s.tool=2;s.geometry(&view());
        let handle=s.draw.iter().find(|d|d.handle==9).unwrap();
        assert!((handle.a[0]-handle.b[0]).abs()>30.);
        assert_eq!(s.pick(V3::new(handle.b[0],handle.b[1],0.)),Some((l.id,9)));
    }
    #[test] fn rotate_marker_selects_without_accidental_translation(){
        let mut s=editor();s.tool=1;
        s.input(Input{view:view(),x:400.,y:300.,menu:1,focused:1,pressed:1,down:1,..Input::default()});
        assert_eq!(s.selected,1);assert!(s.gesture.is_none());
    }
    #[test] fn deleting_selection_keeps_inspector_and_handles_on_remaining_lamp(){
        let mut s=editor();s.add(0,V3::new(200.,0.,0.),V3::new(0.,0.,1.));
        s.command(4,1);s.command(3,1);s.remove();
        assert_eq!(s.selected,2);assert_eq!(s.tool,0);
        s.geometry(&view());assert!(s.draw.iter().any(|d|d.light==2&&d.kind==2));
        s.remove();assert_eq!(s.info().count,0);assert_eq!(s.selected,0);
    }
}
