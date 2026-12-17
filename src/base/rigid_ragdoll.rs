//! Articulated rigid bodies in Source world units. No game objects owned here.
use crate::ragdoll_impact::{self, Weapon};
use glam::{EulerRot, Quat, Vec3 as V};
use std::ffi::{c_char, c_void, CStr};
use std::sync::Mutex;
use std::time::Instant;
include!("rig_profile.inc");
include!("skin_rest.inc");
#[path="death_motion.rs"] mod death_motion;
pub use death_motion::{Tuning,MAX_CLIP};
const H: f32 = 1. / 120.;
const JOINT_NAMES: [&str; 19] = [
    "pelvis",
    "spine_0",
    "spine_1",
    "spine_2",
    "spine_3",
    "neck_0",
    "head_0",
    "arm_upper_l",
    "arm_lower_l",
    "hand_l",
    "arm_upper_r",
    "arm_lower_r",
    "hand_r",
    "leg_upper_l",
    "leg_lower_l",
    "ankle_l",
    "leg_upper_r",
    "leg_lower_r",
    "ankle_r",
];
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Bone {
    pub(crate) p: [f32; 3],
    scale: f32,
    pub(crate) q: [f32; 4],
}
pub(crate) fn joint_ids(model:&str)->Option<(usize,[i32;19])>{
    let (map,_)=rig(model)?;
    let mut ids=[0;19];for(i,&n)in JOINT_NAMES.iter().enumerate(){ids[i]=map.iter().position(|b|b.0==n)? as i32;}
    Some((map.len(),ids))
}
// Reject a mixed animation palette before it can replace the last usable
// live sample. Lengths are from the shared humanoid rig, in Source units.
pub(crate) fn usable_limbs(pose:&[Bone],ids:&[i32;19])->bool{
    let pos=|i:usize|V::from(pose[ids[i] as usize].p);
    for (first,upper,lower) in [(7,11.79,11.08),(10,11.79,11.08),(13,17.90,16.94),(16,17.90,16.94)]{
        for (i,len) in [(first,upper),(first+1,lower)]{
            if !(0.85..=1.15).contains(&(pos(i).distance(pos(i+1))/len)){return false}
        }
    }
    true
}
pub(crate) fn usable_sample(pose:&[Bone],ids:&[i32;19])->bool{
    ids.iter().all(|&id|pose.get(id as usize).is_some_and(|b|
        V::from(b.p).is_finite() && (0.8..1.2).contains(&Quat::from_array(b.q).length_squared())
    )) && usable_limbs(pose,ids)
}

// Low-detail live poses can have old world transforms in otherwise valid
// skinning slots. Repair once, parent first, BEFORE choosing sole/palm centres.
// Physics, the native bridge and the copy must all use this same bind pose.
fn skin_bind(path:&str, live:&[Bone], ids:&[i32;19])->Option<Vec<Bone>> {
    let map=rig(path)?.0;
    let links=skin_ids(path)?;
    if links.len()!=map.len() || live.len()!=map.len() || !usable_sample(live,ids){return None}
    let mut skin=live.to_vec();
    for (i,&link) in links.iter().enumerate(){
        let name=map[i].0;
        let (parent,offset,rest)=LINKS[link as usize];
        let parent=parent as usize;
        let mut b=live[i];
        let q=Quat::from_array(b.q);
        let valid_q=(0.8..1.2).contains(&q.length_squared());
        b.scale=1.;
        if valid_q{b.q=q.normalize().to_array();}
        if matches!(name,"pelvis"|"root_motion"|"wpnpivot"|"wpn"){
            // These have independent animation channels, not fixed skin offsets.
            if !valid_q || !V::from(b.p).is_finite(){b=live[ids[0] as usize];b.scale=1.;}
        }else{
            let p=skin[parent];
            let rotation=Quat::from_array(p.q);
            let expected=V::from(p.p)+rotation*V::from(offset);
            let toe=matches!(name,"ball_l"|"ball_r");
            let core=ids.contains(&(i as i32)) || matches!(name,"clavicle_l"|"clavicle_r");
            let error=V::from(b.p).distance_squared(expected);
            let stale=!error.is_finite() || error>0.25*0.25;
            // Keep the live articulation, including curled fingers and sleeve
            // twist, when it belongs to this parent. Boots are rigid in CAST.
            if !core || stale {b.p=expected.into();}
            if toe || !valid_q || (stale && !core){
                b.q=(rotation*Quat::from_array(rest)).normalize().to_array();
            }
        }
        skin[i]=b;
    }
    Some(skin)
}
pub(crate) fn eye_ids(model:&str)->Option<[usize;4]>{
    let (map,_)=rig(model)?;
    let index=|name|map.iter().position(|b|b.0==name);
    Some([index("head_0")?,index("eyeball_l")?,index("eyeball_r")?,index("eye_target")?])
}
#[repr(C)]
#[derive(Default)]
pub struct Hit {
    end: [f32; 3],
    normal: [f32; 3],
    kind: i32,
}
type Sweep =
    unsafe extern "C" fn(*mut c_void, *const [f32; 3], *const [f32; 3], f32, *mut Hit) -> bool;
#[derive(Clone, Copy, Default)]
struct X {
    p: V,
    q: Quat,
}
impl X {
    fn mix(self,to:X,t:f32)->X{
        X{p:self.p.lerp(to.p,t),q:self.q.slerp(to.q,t).normalize()}
    }
    fn point(self, x: V) -> V {
        self.p + self.q * x
    }
    fn local(self, x: V) -> V {
        self.q.conjugate() * (x - self.p)
    }
}
#[derive(Clone, Copy, Default)]
struct Part {
    x: X,
    old: X,
    v: V,
    w: V,
    im: f32,
    ii: V,
    r: f32,
    points: [V; 6],
    count: usize,
}
impl Part {
    fn inertia(self, v: V) -> V {
        self.x.q * (self.ii * (self.x.q.conjugate() * v))
    }
    fn weight(self, r: V, n: V) -> f32 {
        let a = r.cross(n);
        self.im + a.dot(self.inertia(a))
    }
    fn rotate(&mut self, d: V) {
        self.x.q = (Quat::from_scaled_axis(d.clamp_length_max(0.28)) * self.x.q).normalize()
    }
    fn impulse(&mut self, r: V, j: V) {
        self.x.p += j * self.im;
        self.rotate(self.inertia(r.cross(j)))
    }
}
#[derive(Clone, Copy, Default)]
struct Joint {
    a: V,
    b: V,
}
#[derive(Clone, Copy)]
struct Contact {
    id: usize,
    local: V,
    plane: V,
    n: V,
}
pub struct Body {
    parts: [Part; 16],
    joints: [Joint; 16],
    bind: [X; 16],
    indices: [usize; 16],
    map: &'static [(&'static str, u8)],
    acc: f32,
    quiet: u32,
    settled_steps:u32,
    ticks: u32,
    launched: bool,
    quiet_pose: [X; 16],
    display:DisplayPose,
}
struct DisplayPose{
    from:[X;16],to:[X;16],cached:[X;16],start:f64,span:f64,stamp:u64,
}
impl DisplayPose{
    fn new(x:[X;16],now:f64)->Self{Self{from:x,to:x,cached:x,start:now,span:0.,stamp:u64::MAX}}
    fn at(&self,time:f64)->[X;16]{
        if self.span<=0.{return self.to}
        let a=((time-self.start)/self.span).clamp(0.,1.) as f32;
        std::array::from_fn(|i|self.from[i].mix(self.to[i],a))
    }
    fn publish(&mut self,to:[X;16],now:f64,paused:bool){
        let current=self.at(now);self.span=(now-self.start).clamp(0.,0.10);self.start=now;
        self.from=current;self.to=if paused{current}else{to};
    }
    fn sample(&mut self,stamp:u64)->[X;16]{
        if stamp!=self.stamp{self.cached=self.at(stamp as f64*1e-9);self.stamp=stamp;}
        self.cached
    }
}
fn nanos()->u64{
    static ORIGIN:std::sync::OnceLock<Instant>=std::sync::OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}
static RENDER_STAMP:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
#[no_mangle]
pub extern "C" fn cycles_rig_now()->f64{nanos() as f64*1e-9}
#[no_mangle]
pub extern "C" fn cycles_rig_present(){
    RENDER_STAMP.store(nanos(),std::sync::atomic::Ordering::Release);
}
fn swing(q: Quat) -> V {
    (if q.w < 0. { -q } else { q }).to_scaled_axis()
}
fn joint_error(i: usize, rel: Quat) -> V {
    let lo = V::from(PARAM[i].4) * std::f32::consts::PI / 180.;
    let hi = V::from(PARAM[i].5) * std::f32::consts::PI / 180.;
    if i == 2 || i == 4 {
        let n = if i == 2 { V::Y } else { V::Z };
        let t = V::from_array([rel.x, rel.y, rel.z]).dot(n);
        let a = 2. * (if rel.w < 0. { -t } else { t }).atan2(rel.w.abs());
        return swing(Quat::from_axis_angle(n, a.clamp(0., hi.dot(n))) * rel.conjugate());
    }
    let (x, y, z) = rel.to_euler(EulerRot::XYZ);
    let primary = V::new(x, y, z);
    if primary.cmpge(lo).all() && primary.cmple(hi).all() {
        return V::ZERO;
    }
    let wrap = |v: f32| {
        (v + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
    };
    let bound = |v: V| {
        let c = v.clamp(lo, hi);
        swing(Quat::from_euler(EulerRot::XYZ, c.x, c.y, c.z) * rel.conjugate())
    };
    let a = bound(V::new(x, y, z));
    let b = bound(V::new(
        wrap(x + std::f32::consts::PI),
        wrap(std::f32::consts::PI - y),
        wrap(z + std::f32::consts::PI),
    ));
    if a.length_squared() <= b.length_squared() {
        a
    } else {
        b
    }
}
// A clip at full weight bypasses the iterative joint solver. Apply its
// wrist/ankle limits in the parent frame, also on fractional render samples.
fn limit_tip(i:usize,parent:Quat,q:Quat)->Quat{
    let reference=parent*Quat::from_array(REST_REL[i]);
    let rel=(reference.conjugate()*q).normalize();
    let err=joint_error(i,rel);
    if err.length_squared()<1e-12 {q}
    else {(reference*Quat::from_scaled_axis(err)*rel).normalize()}
}
fn closest(a: V, b: V, c: V, d: V) -> (V, V) {
    let u = b - a;
    let v = d - c;
    let r = a - c;
    let uu = u.length_squared().max(1e-8);
    let vv = v.length_squared().max(1e-8);
    let uv = u.dot(v);
    let ur = u.dot(r);
    let vr = v.dot(r);
    let det = uu * vv - uv * uv;
    let s = if det > 1e-6 * uu * vv {
        ((uv * vr - ur * vv) / det).clamp(0., 1.)
    } else {
        0.
    };
    let t = ((uv * s + vr) / vv).clamp(0., 1.);
    (a + u * ((uv * t - ur) / uu).clamp(0., 1.), c + v * t)
}
impl Body {
    fn new(name: &str, bones: &[Bone], ids: &[i32; 19], velocity: V) -> Option<Self> {
        let alias = name
            .strip_prefix("characters/models/")
            .map(|p| format!("agents/models/{p}"));
        let (map, corr) = rig(name).or_else(|| alias.as_deref().and_then(rig))?;
        if map.len() != bones.len() || !velocity.is_finite() {
            return None;
        }
        for (i, n) in JOINT_NAMES.iter().enumerate() {
            if map.get(ids[i] as usize)?.0 != *n {
                return None;
            }
        }
        if bones.iter().any(|b| {
            !V::from(b.p).is_finite()
                || !(0.8..1.2).contains(&Quat::from_array(b.q).length_squared())
                || !b.scale.is_finite()
        }) {
            return None;
        }
        let index = |n: &str| map.iter().position(|e| e.0 == n);
        let pos = |n: &str| index(n).map(|i| V::from(bones[i].p));
        let mut s = Body {
            parts: [Part::default(); 16],
            joints: [Joint::default(); 16],
            bind: [X::default(); 16],
            indices: [0; 16],
            map,
            acc: 0.,
            quiet: 0,
            settled_steps:0,
            ticks: 0,
            launched: false,
            quiet_pose: [X::default(); 16],
            display:DisplayPose::new([X::default();16],cycles_rig_now()),
        };
        let targets = [
            "spine_0",
            "leg_lower_r",
            "ankle_r",
            "leg_lower_l",
            "ankle_l",
            "ball_l",
            "spine_2",
            "neck_0",
            "arm_lower_r",
            "hand_r",
            "arm_lower_l",
            "hand_l",
            "finger_middle_0_l",
            "finger_middle_0_r",
            "head_0",
            "ball_r",
        ];
        let side = (pos("leg_upper_l")? - pos("leg_upper_r")?).normalize_or_zero();
        let height = (pos("head_0")? - pos("neck_0")?).length();
        for i in 0..16 {
            let idx = index(NAMES[i])?;
            s.indices[i] = idx;
            let start = V::from(bones[idx].p);
            let q = (Quat::from_array(bones[idx].q) * Quat::from_array(corr[i])).normalize();
            let along = if i == 14 {
                (start - pos("neck_0")?).normalize_or_zero() * height.clamp(3., 6.)
            } else {
                pos(targets[i]).unwrap_or(
                    start
                        + (start - pos(NAMES[PARAM[i].0.max(0) as usize])?).normalize_or_zero()
                            * 4.,
                ) - start
            };
            if along.length() > 48. {
                return None;
            }
            let center = start + along * 0.5;
            let x = X { p: center, q };
            s.bind[i] = x;
            let rad = [
                5., 4., 3., 4., 3., 2., 5., 6., 3., 2.5, 3., 2.5, 2., 2., 4., 2.,
            ][i];
            let mut pts = [V::ZERO; 6];
            let tip = along * 0.38;
            pts[0] = x.local(center - tip);
            pts[1] = x.local(center + tip);
            pts[2] = V::ZERO;
            let mut count = 3;
            if matches!(i, 0 | 6 | 7 | 5 | 15) {
                let lateral = if i == 5 || i == 15 {
                    // Sole width follows the FOOT (including its initial roll), not the pelvis.
                    let down = pos(if i == 5 { "leg_lower_l" } else { "leg_lower_r" })? - start;
                    along.cross(down).normalize_or_zero() * 1.4
                } else {
                    side * if i == 7 { 4.5 } else { 3. }
                };
                for (j, delta) in [-tip - lateral, -tip + lateral, tip - lateral, tip + lateral]
                    .into_iter()
                    .enumerate()
                {
                    pts[j + 2] = x.local(center + delta);
                }
                count = 6;
            }
            let im = PARAM[i].1.recip();
            let mut ext = V::splat(rad);
            for p in &pts[..count] {
                ext = ext.max(p.abs() + rad);
            }
            let e = ext * ext;
            let ii = 3. * im / V::new(e.y + e.z, e.x + e.z, e.x + e.y);
            s.parts[i] = Part {
                x,
                old: x,
                v: velocity.clamp_length_max(500.),
                w: V::ZERO,
                im,
                ii,
                r: rad,
                points: pts,
                count,
            };
            if i != 0 {
                s.joints[i] = Joint {
                    a: s.parts[PARAM[i].0 as usize].x.local(start),
                    b: x.local(start),
                };
            }
        }
        s.display=DisplayPose::new(s.bind,cycles_rig_now());
        Some(s)
    }
    fn joint(&mut self, i: usize) {
        let parent = PARAM[i].0 as usize;
        let j = self.joints[i];
        let (left, right) = self.parts.split_at_mut(i);
        let a = &mut left[parent];
        let b = &mut right[0];
        let reference = a.x.q * Quat::from_array(REST_REL[i]);
        let rel = (reference.conjugate() * b.x.q).normalize();
        let err = reference * joint_error(i, rel);
        if err.length_squared() > 1e-9 {
            let n = err.normalize_or_zero();
            let wa = a.inertia(n);
            let wb = b.inertia(n);
            let den = n.dot(wa + wb);
            if den > 1e-9 {
                let amount = err.length().min(0.36) / den;
                a.rotate(-wa * amount);
                b.rotate(wb * amount);
            }
        }
        // Three scalar rows retain leverage for an off-centre joint near a contact.
        for n in [V::X, V::Y, V::Z] {
            let ra = a.x.q * j.a;
            let rb = b.x.q * j.b;
            let dist = (b.x.p + rb - a.x.p - ra).dot(n);
            let imp = n * (dist.clamp(-4., 4.) / (a.weight(ra, n) + b.weight(rb, n)));
            a.impulse(ra, imp);
            b.impulse(rb, -imp);
        }
    }
    fn separation(&mut self, a: usize, b: usize) {
        let (l, r) = self.parts.split_at_mut(b);
        let a = &mut l[a];
        let b = &mut r[0];
        let gap = a.r + b.r;
        if a.x.p.distance_squared(b.x.p)
            > (gap + a.points[0].length() + b.points[0].length() + 6.).powi(2)
        {
            return;
        }
        let (x, y) = closest(
            a.x.point(a.points[0]),
            a.x.point(a.points[1]),
            b.x.point(b.points[0]),
            b.x.point(b.points[1]),
        );
        let d = y - x;
        let len = d.length();
        if len >= gap {
            return;
        }
        let n = if len > 0.001 {
            d / len
        } else {
            (b.x.p - a.x.p).try_normalize().unwrap_or(V::X)
        };
        let (ra, rb) = (x - a.x.p, y - b.x.p);
        let imp = n * ((gap - len).min(2.) / (a.weight(ra, n) + b.weight(rb, n)));
        a.impulse(ra, -imp);
        b.impulse(rb, imp);
    }
    fn step(
        &mut self,
        mut trace: impl FnMut(V, V, f32) -> Result<Option<(V, V)>, ()>,
    ) -> Result<(), ()> {
        if self.quiet >= 90 {
            return Ok(());
        }
        let mut contacts = Vec::with_capacity(64);
        for (i, b) in self.parts.iter_mut().enumerate() {
            b.old = b.x;
            b.v.z -= 800. * H;
            b.x.p += b.v * H;
            b.rotate(b.w * H);
            for &local in &b.points[..b.count] {
                if let Some((plane, n)) =
                    trace(b.old.point(local), b.x.point(local) - V::Z * 0.10, b.r)?
                {
                    contacts.push(Contact {
                        id: i,
                        local,
                        plane,
                        n,
                    });
                }
            }
        }
        for k in 0..24 {
            for row in 1..16 {
                self.joint(if k % 2 == 0 { row } else { 16 - row });
            }
            if k % 3 == 0 {
                for &(a, b) in PAIRS {
                    self.separation(a, b);
                }
            }
            if k == 12 {
                for (i, b) in self.parts.iter().enumerate() {
                    for &local in &b.points[..b.count] {
                        let a = b.old.point(local);
                        let e = b.x.point(local);
                        if a.distance_squared(e) < 0.0625
                            || contacts.iter().any(|c| c.id == i && c.local == local)
                        {
                            continue;
                        }
                        if let Some((plane, n)) = trace(a, e - V::Z * 0.1, b.r)? {
                            contacts.push(Contact {
                                id: i,
                                local,
                                plane,
                                n,
                            });
                        }
                    }
                }
            }
            for c in &contacts {
                let b = &mut self.parts[c.id];
                let r = b.x.q * c.local;
                let dep = (c.plane - b.x.p - r).dot(c.n);
                if dep <= 0. {
                    continue;
                }
                let lambda = dep.min(4.) / b.weight(r, c.n);
                b.impulse(r, c.n * lambda);
                let slip = b.x.point(c.local) - b.old.point(c.local);
                let tangent = slip - c.n * slip.dot(c.n);
                if let Some(t) = tangent.try_normalize() {
                    b.impulse(
                        r,
                        -t * (tangent.length() / b.weight(r, t)).min(lambda * 0.65),
                    );
                }
            }
        }
        // Retain the validated local envelope at the end of the tick. Correct
        // orientation about the child anchor (not its centre); moving the entire
        // distal subtree together leaves its internal anchors undisturbed.
        for i in 1..16 {
            let a = self.parts[PARAM[i].0 as usize].x;
            let b = self.parts[i].x;
            let reference = a.q * Quat::from_array(REST_REL[i]);
            let error = reference * joint_error(i, (reference.conjugate() * b.q).normalize());
            if error.length_squared() < 0.000075 {
                continue;
            }
            let pivot = b.point(self.joints[i].b);
            let rot = Quat::from_scaled_axis(error);
            for j in i..16 {
                let mut k = j;
                while k > i {
                    k = PARAM[k].0 as usize;
                }
                if k == i {
                    let x = &mut self.parts[j].x;
                    x.p = pivot + rot * (x.p - pivot);
                    x.q = (rot * x.q).normalize();
                }
            }
        }
        let mut slow = contacts.iter().any(|c| c.n.z > 0.35);
        let mut supported = [false; 16];
        for c in &contacts {
            if c.n.z > 0.35 {
                supported[c.id] = true;
            }
        }
        let resting = supported.iter().filter(|&&v| v).count() >= 3;
        // A torso lying across several shallow contacts may creep as joint and
        // contact projections alternate. Detect low *per-step* motion too;
        // the old displacement window restarted indefinitely during that creep.
        let mut shallow=0u16;
        let mut low_hips=false;
        let mut low_chest=false;
        for c in &contacts {
            if c.n.z<0.93 {continue}
            shallow|=1<<c.id;
            let surface=c.plane-c.n*(self.parts[c.id].r*c.n.abs().element_sum());
            low_hips|=(self.parts[0].x.p-surface).dot(c.n).abs()<11.;
            low_chest|=(self.parts[7].x.p-surface).dot(c.n).abs()<14.;
        }
        let mut settled=shallow.count_ones()>=3 && low_hips && low_chest &&
            shallow & ((1<<0)|(1<<6)|(1<<7)|(1<<8)|(1<<10))!=0;
        let mut drift_energy = 0.;
        for (i, b) in self.parts.iter_mut().enumerate() {
            b.v = ((b.x.p - b.old.p) / H).clamp_length_max(700.) / (1. + PARAM[i].2 * H);
            b.w = (swing(b.x.q * b.old.q.conjugate()) / H).clamp_length_max(18.)
                / (1. + PARAM[i].3 * H);
            settled &= b.v.length_squared()<14.*14. && b.w.length_squared()<0.9*0.9;
            if resting && supported[i] && b.v.length_squared() < 35. * 35. && b.w.length_squared() < 2.5 * 2.5 {
                // Rolling resistance after several links have taken load. Do not
                // feed tiny contact/anchor projection errors back as launch speed.
                // Let unsupported limbs finish dropping under gravity. Damping
                // them in midair stretches that last rotation over many seconds.
                b.v *= 0.48;
                b.w *= 0.48;
            }
            if !b.x.p.is_finite() || !b.x.q.is_finite() {
                return Err(());
            }
            if self.quiet == 0 {
                self.quiet_pose[i] = b.x;
            }
            let hold = self.quiet_pose[i];
            let shift = b.x.p.distance_squared(hold.p);
            let spin = 1. - b.x.q.dot(hold.q).abs().min(1.).powi(2);
            let reach = b.points[0].length() + b.r;
            drift_energy += (shift + 4. * spin * reach * reach) * PARAM[i].1;
            slow &= shift < 3. * 3. && spin < 0.06 && b.v.length_squared() < 100.;
        }
        slow &= drift_energy < 300. * 0.65 * 0.65;
        self.quiet = if slow { self.quiet + 1 } else { 0 };
        self.settled_steps=if settled {self.settled_steps+1} else {0};
        if self.settled_steps>=36 {self.quiet=90;}
        if self.quiet>=90 {
            for p in &mut self.parts {p.old=p.x;p.v=V::ZERO;p.w=V::ZERO;}
        }
        self.ticks += 1;
        Ok(())
    }
    fn pose_at(&self, bones:&[X;16],bind: &[Bone], out: &mut [Bone]) {
        // Contacts leave residual joint gaps; interpolating centres and
        // orientations separately can introduce another gap. Rejoin the
        // render pose parent-first, without feeding corrections into physics.
        let mut linked=*bones;
        for i in 1..linked.len(){
            let parent=linked[PARAM[i].0 as usize];
            let joint=self.joints[i];
            if matches!(i,5|12|13|15){
                linked[i].q=limit_tip(i,parent.q,linked[i].q);
            }
            linked[i].p=parent.point(joint.a)-linked[i].q*joint.b;
        }
        for ((dst, src), &(_, id)) in out.iter_mut().zip(bind).zip(self.map) {
            let i = id as usize;
            let x = linked[i];
            let rotation = x.q * self.bind[i].q.conjugate();
            *dst = Bone {
                p: (x.p + rotation * (V::from(src.p) - self.bind[i].p)).into(),
                q: (rotation * Quat::from_array(src.q)).normalize().to_array(),
                scale: src.scale,
            };
        }
    }
    #[cfg(test)]
    fn pose(&self,bind:&[Bone],out:&mut [Bone]){self.pose_at(&self.parts.map(|b|b.x),bind,out)}
    // Replay poses use the simulated demo time, never the live Present clock.
    #[cfg(test)]
    pub fn replay_pose(&self,bind:&[Bone],out:&mut [Bone]){
        let fraction=(self.acc/H).clamp(0.,1.);
        let target=self.parts.map(|p|if self.quiet>=90{p.x}else{p.old.mix(p.x,fraction)});
        self.pose_at(&target,bind,out);
    }
}
// One continuous curve per recorded death. Sampling old frames never touches
// the live collision scene or integrates the same contact a second time.
pub struct Replay {
    body: Box<Body>,
    pub(crate) skin:Vec<Bone>,
    frames: Vec<[X;16]>,
    motion:Option<death_motion::Motion>,
}
impl Replay {
    pub fn new(path:&str,bind:&[Bone],ids:&[i32;19],velocity:[f32;3],owner:u64,born:i32,seed:i32,hit:i32,force:[f32;3])->Option<Self>{
        let skin=skin_bind(path,bind,ids)?;
        let mut body=Box::new(Body::new(path,&skin,ids,V::from(velocity).clamp_length_max(500.))?);
        let key=(owner as u32)^((owner>>32) as u32)^(seed as u32).wrapping_mul(0x9e3779b9);
        vary_fall(&mut body,key as u64,born as u32);
        // Demo playback supplies a world-space damage impulse, not the live
        // weapon-event queue. Never invent a ray when it is absent.
        let bone=if (0..bind.len() as i32).contains(&hit){hit}else{ids[3]};
        unsafe{cycles_rig_hit(&mut body,bone,&force);}
        if seed!=0 {
            // Adjacent takes lean in distinct directions. Apply after the hit's
            // angular clamp so a large recorded impulse cannot erase the take.
            // Rigid rotation around the mass centre preserves linear momentum
            // and gives both sides of each joint the same anchor velocity.
            let phase=(owner^(owner>>32)^born as u64) as u32;
            let angle=(phase.wrapping_mul(0x9e3779b9) as f64/4294967296.
                + seed as f64*0.3819660112501051)*std::f64::consts::TAU;
            let (y,x)=angle.sin_cos();
            let spin=V::new(x as f32*2.15,y as f32*2.15,if seed&1==0{1.35}else{-1.35});
            let center=body.parts.iter().zip(PARAM).map(|(p,k)|p.x.p*k.1).sum::<V>()
                /PARAM.iter().map(|k|k.1).sum::<f32>();
            for p in &mut body.parts{
                p.w+=spin;
                p.v+=spin.cross(p.x.p-center);
            }
        }
        let frames=vec![body.parts.map(|p|p.x)];
        Some(Self{body,skin,frames,motion:None})
    }
    pub fn start_clip(&mut self,tuning:Tuning,velocity:[f32;3],owner:u64,born:i32,seed:i32,hit:i32,force:[f32;3]){
        let key=(owner as u32^(owner>>32) as u32^(born as u32).wrapping_mul(0x9e3779b9)).wrapping_add(seed as u32);
        self.motion=death_motion::Motion::new(&self.body,tuning,velocity.into(),key,hit,force.into());
    }
    pub fn clip_name(&self)->&'static str{self.motion.as_ref().map_or("Physics",|m|m.name())}
    pub fn phase(&self,seconds:f64)->&'static str{
        self.motion.as_ref().map_or("Physics",|m|m.phase(seconds.max(0.) as f32))
    }
    pub fn has_impact(&self)->bool{self.body.launched}
    pub unsafe fn at(&mut self,seconds:f64,ctx:*mut c_void,trace:Sweep,out:&mut [Bone])->Result<u32,()>{
        // The clip has a known next sample. Bracket the requested time
        // instead of displaying the preceding physics interval at death.
        let phase=seconds.clamp(0.,15.1)*120.+if self.motion.is_some(){1.}else{0.};
        let step=phase.floor() as usize;
        while self.frames.len()<=step && self.body.quiet<90 {
            let contact=|a,b,r|swept_contact(a,b,r,|a,b,r|{
                let mut h=Hit::default();
                if !trace(ctx,&a.to_array(),&b.to_array(),r,&mut h){return Err(())}
                Ok(h)
            });
            if let Some(m)=&mut self.motion{
                let t=(self.frames.len()-1) as f32*H;
                if m.play_free(&mut self.body,t,contact)?{
                    self.frames.push(self.body.parts.map(|p|p.x));
                    continue
                }
                m.drive(&mut self.body,t);
            }
            self.body.step(contact)?;
            self.frames.push(self.body.parts.map(|p|p.x));
        }
        let last=self.frames.len()-1;
        let i=step.min(last);
        let prev=i.saturating_sub(1);
        let pose=if i==last && self.body.quiet>=90 {self.frames[i]}else{
            std::array::from_fn(|j|self.frames[prev][j].mix(self.frames[i][j],phase.fract() as f32))
        };
        self.body.pose_at(&pose,&self.skin,out);
        Ok(i as u32)
    }
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_render(body:&mut Body,bind:*const Bone,out:*mut Bone){
    let bones=body.display.sample(RENDER_STAMP.load(std::sync::atomic::Ordering::Acquire));
    let n=body.map.len();body.pose_at(&bones,std::slice::from_raw_parts(bind,n),std::slice::from_raw_parts_mut(out,n));
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_new(
    path: *const c_char,
    b: *const Bone,
    n: i32,
    ids: *const [i32; 19],
    vel: *const [f32; 3],
    key: u64,
    death_time: f32,
    sim_time: f32,
) -> *mut Body {
    if path.is_null() || b.is_null() || ids.is_null() || vel.is_null() || !(19..=256).contains(&n) {
        return std::ptr::null_mut();
    }
    let path = CStr::from_ptr(path)
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    let model = path.strip_suffix("_c").unwrap_or(&path);
    let tick = game_tick(death_time).or_else(|| game_tick(sim_time)).unwrap_or(0);
    let native = V::from(*vel);
    Body::new(
        model,
        std::slice::from_raw_parts(b, n as usize),
        &*ids,
        if native.is_finite() { native } else { V::ZERO },
    )
    .map_or(std::ptr::null_mut(), |mut s| {
        if let Ok(mut samples) = SAMPLES.lock() {
            if let Some(slot) = samples
                .iter_mut()
                .find(|h| h.as_ref().is_some_and(|v| v.key == key))
            {
                if let Some(h) = slot.take().filter(|h| fresh(tick,h.tick)) {
                    if let Some(v)=h.velocity {
                        for p in &mut s.parts { p.v=v; }
                    }
                    if let Some(p)=h.bones.filter(|p|fresh(tick,p.tick)) {
                        inherit_pose(&mut s,&p.old,&p.pose,p.dt,h.velocity.is_some() || native.length_squared()>1.);
                    }
                }
            }
        }
        vary_fall(&mut s,key,tick);
        Box::into_raw(Box::new(s))
    })
}
#[derive(Clone, Copy)]
struct Sample {
    key: u64,
    tick: u32,
    velocity: Option<V>,
    bones: Option<PosePair>,
}
#[derive(Clone, Copy)]
struct PosePair {
    tick: u32,
    old: [Bone; 16],
    pose: [Bone; 16],
    dt: f32,
}
static SAMPLES: Mutex<[Option<Sample>; 64]> = Mutex::new([None; 64]);
fn game_tick(t:f32)->Option<u32>{
    (t.is_finite() && t>0.).then(||(t*64.).round() as u32)
}
fn fresh(at:u32,prev:u32)->bool { at.checked_sub(prev).is_some_and(|age|age<=9) }

// Only recorded entity identity and game tick select the variation.
// Sample once at birth; other bodies, playback order and render FPS cannot reseed it.
fn vary_fall(body:&mut Body,key:u64,tick:u32){
    let mut state=(key as u32 as u64)<<32 | u64::from(tick);
    let mut signed=|| {
        state=state.wrapping_add(0x9E3779B97F4A7C15);
        let mut x=state;
        x=(x^(x>>30)).wrapping_mul(0xBF58476D1CE4E5B9);
        x=(x^(x>>27)).wrapping_mul(0x94D049BB133111EB);
        (((x^(x>>31))>>40) as f32)*(2./16777216.)-1.
    };
    let local=V::new(signed()*0.52,signed()*0.52,signed()*0.32);
    let spin=body.bind[0].q*local;
    let mut angular=[spin;16];
    let mut linear=[V::ZERO;16];
    for i in 1..16 {
        let parent=PARAM[i].0 as usize;
        let a=body.bind[parent];
        let b=body.bind[i];
        // Bend about the profile's actual hinge axes (different on each side).
        let local=match i {
            8|10=>V::new(signed()*2.2,signed()*3.6,signed()*3.6),
            9|2=>V::Y*signed()*if i==9 {4.2} else {2.4},
            11|4=>V::Z*signed()*if i==11 {4.2} else {2.4},
            1=>V::new(signed()*0.6,signed()*2.,signed()*0.7),
            3=>V::new(signed()*0.6,signed()*0.7,signed()*2.),
            _=>V::ZERO,
        };
        angular[i]=angular[parent]+(a.q*Quat::from_array(REST_REL[i]))*local;
        // Both links must give their shared anchor the same linear velocity.
        linear[i]=linear[parent]+angular[parent].cross(a.q*body.joints[i].a)
            -angular[i].cross(b.q*body.joints[i].b);
    }
    let mean=linear.iter().zip(PARAM).map(|(&v,k)|v*k.1).sum::<V>()
        /PARAM.iter().map(|k|k.1).sum::<f32>();
    for (i,p) in body.parts.iter_mut().enumerate() {
        p.w+=angular[i];
        p.v+=linear[i]-mean;
    }
}
#[no_mangle]
pub extern "C" fn cycles_rig_forget_sample(slot:u32){
    if let Ok(mut h)=SAMPLES.lock(){if let Some(s)=h.get_mut(slot as usize){*s=None;}}
}
#[no_mangle]
pub extern "C" fn cycles_rig_clear_samples() {
    if let Ok(mut h) = SAMPLES.lock() {
        h.fill(None);
    }
}
#[no_mangle]
pub extern "C" fn cycles_rig_sample_due(slot: u32, key: u64, time:f32, velocity:&[f32;3]) -> bool {
    let Some(tick)=game_tick(time) else{return false};
    let Ok(mut h)=SAMPLES.lock() else{return false};
    let Some(entry)=h.get_mut(slot as usize) else{return false};
    if entry.is_some_and(|s|s.key!=key || !fresh(tick,s.tick)){*entry=None;}
    let s=entry.get_or_insert(Sample{key,tick,velocity:None,bones:None});
    let v=V::from(*velocity);
    s.tick=tick;
    s.velocity=v.is_finite().then(||v.clamp_length_max(500.));
    s.bones.is_none_or(|p|tick.saturating_sub(p.tick)>=2)
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_sample(slot: u32, key: u64, pose: &[Bone; 19],time:f32) {
    if slot >= 64 {
        return;
    }
    let Ok(mut h) = SAMPLES.lock() else { return };
    let Some(s)=h[slot as usize].as_mut().filter(|s|s.key==key&&Some(s.tick)==game_tick(time)) else{return};
    let p = [0, 16, 17, 13, 14, 15, 1, 3, 10, 11, 7, 8, 9, 12, 6, 18].map(|i| pose[i]);
    let prev = s.bones.filter(|p|fresh(s.tick,p.tick));
    s.bones = Some(PosePair {
        tick:s.tick,
        pose: p,
        old: prev.map_or(p, |s| s.pose),
        dt: prev.map_or(0., |p| (s.tick-p.tick) as f32/64.),
    });
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_drop(body: *mut Body) {
    if !body.is_null() {
        drop(Box::from_raw(body));
    }
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_hit(body: &mut Body, bone: i32, force: &[f32; 3]) -> bool {
    let Some(&(_, id)) = body.map.get(bone as usize) else {
        return false;
    };
    let v = V::from(*force);
    if body.launched || !v.is_finite() || v.length_squared() < 0.001 {
        return false;
    }
    let push = v.normalize() * (v.length() * 0.015).clamp(20., 160.);
    let hit = body.parts[id as usize].x.p;
    for (i, b) in body.parts.iter_mut().enumerate() {
        b.v = (b.v + push * if i == id as usize { 2.35 } else { 0.85 }).clamp_length_max(500.);
        b.w = (b.w + b.inertia((hit - b.x.p).cross(push / b.im)) * 0.18).clamp_length_max(8.);
    }
    body.launched = true;
    body.quiet = 0;
    body.settled_steps = 0;
    true
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Strike {
    Head,
    Shoulder(usize),
    Torso,
    Limb(usize),
}

fn strike(mapped: Option<(&str, u8)>, group: i32) -> Strike {
    let (name, id) = mapped.unwrap_or(("", 7));
    let id = id as usize;
    if group == 1 || (group == 0 && (id == 14 || name.starts_with("head_"))) {
        return Strike::Head;
    }
    if group == 4 || group == 5 {
        let shoulder = if group == 4 { 10 } else { 8 };
        return if (id == shoulder + 1 || id == if group == 4 { 12 } else { 13 })
            && !name.starts_with("clavicle_")
        {
            Strike::Limb(id)
        } else {
            Strike::Shoulder(shoulder)
        };
    }
    if group == 6 || group == 7 {
        let leg = if group == 6 { 3 } else { 1 };
        return Strike::Limb(if id == leg || id == leg + 1 { id } else { leg });
    }
    match id {
        8 | 10 => Strike::Shoulder(id),
        7 if name.starts_with("clavicle_l") || name.starts_with("scapula_l") => Strike::Shoulder(10),
        7 if name.starts_with("clavicle_r") || name.starts_with("scapula_r") => Strike::Shoulder(8),
        1..=5 | 9 | 11..=13 | 15 => Strike::Limb(id),
        _ => Strike::Torso,
    }
}

fn cinematic_hit(body: &mut Body, at: Strike, dir: V, power: Weapon, strength: f32) {
    let s = strength.clamp(0., 2.);
    let g = power.gain();
    let center = body.parts.iter().zip(PARAM).map(|(p, k)| p.x.p * k.1).sum::<V>()
        / PARAM.iter().map(|k| k.1).sum::<f32>();
    let side = (body.parts[10].x.p - body.parts[8].x.p).normalize_or_zero();
    let upper = (body.parts[14].x.p - body.parts[0].x.p).normalize_or_zero();
    // dir is already unit length. Normalizing its XY projection separately
    // turns even a nearly vertical event into a strong sideways impulse.
    let direction = dir;
    let (hit, translation, lift, pitch, yaw, local) = match at {
        Strike::Head => (14, 70. + 42. * s, 14. + 22. * s, 1.45 + 1.40 * s, 0., 24. * s),
        Strike::Shoulder(id) => (id, 58. + 38. * s, 10. + 21. * s, 0.75 + 0.45 * s, 2.6 + 2.0 * s, 22. * s),
        Strike::Torso => (7, 57. + 32. * s, 8. + 13. * s, 0.95 + 0.65 * s, 0., 12. * s),
        Strike::Limb(id) => (id, 40. + 27. * s, 5. + 10. * s, 0.6 + 0.55 * s, 0., 16. * s),
    };
    let contact = body.parts[hit].x.p;
    let arm = contact - center;
    let pitch_axis = match at {
        Strike::Head => upper.cross(direction).normalize_or_zero(),
        Strike::Shoulder(_) => upper.cross(direction).normalize_or_zero(),
        _ => arm.cross(direction).normalize_or_zero(),
    };
    let yaw_axis = if let Strike::Shoulder(id) = at {
        // Use the actual off-centre lever arm; mirrored shoulders produce opposite turns.
        let shoulder_side = if id == 10 { side } else { -side };
        V::Z * shoulder_side.cross(direction).z
    } else { V::ZERO };
    let angular = ((pitch_axis * pitch + yaw_axis * yaw) * g).clamp_length_max(10.);
    let common = (direction * translation + V::Z * lift) * g;
    for (i, p) in body.parts.iter_mut().enumerate() {
        let snap = if i == hit { direction * (local * g) } else { V::ZERO };
        p.v = (p.v + common + angular.cross(p.x.p - center) + snap).clamp_length_max(650.);
        p.w = (p.w + angular).clamp_length_max(12.);
    }
    body.launched = true;
    body.quiet = 0;
    body.settled_steps = 0;
}

#[no_mangle]
pub unsafe extern "C" fn cycles_rig_death_hit(
    body: &mut Body, bone: i32, force: &[f32; 3], victim: u32, born: u64, now: u64, strength: f32,
) -> bool {
    if body.launched || !strength.is_finite() {
        return false;
    }
    // The corpse can precede the weapon event. A raw force alone cannot
    // distinguish a shot from a knife; gravity continues while the host retries.
    let Some(event) = ragdoll_impact::find(victim, born, now) else {return false};
    let power=event.weapon;
    if power==Weapon::Unknown {return false}
    if power==Weapon::Knife {
        body.launched=true;
        return true;
    }
    let native = V::from(*force);
    let native = (native.is_finite() && native.length_squared() >= 0.001)
        .then(|| native.try_normalize()).flatten();
    let ray=power.ballistic().then(||V::from(event.direction));
    let dir=match (native,ray) {
        (Some(n),Some(ray))=>{
            // Event geometry is a body-centre estimate, not an exact hit point.
            // Keep the native direction on close/agreed shots; use the event
            // only when the two disagree clearly at a meaningful separation.
            let d=ray.try_normalize();
            // Body-centre uncertainty subtends a wider angle at short range.
            // At distance, preserve small native deviations (about 15 degrees).
            let outside=|range:f32,alignment:f32| range>=16. &&
                alignment<range/range.hypot(24_f32.max(range*0.27));
            let wrong=d.is_some_and(|d| outside(ray.length(),n.dot(d)) ||
                (n.truncate().length_squared()>0.09 && outside(ray.truncate().length(),
                    n.truncate().normalize().dot(ray.truncate().normalize_or_zero()))));
            if wrong {d} else {Some(n)}
        }
        (None,Some(ray))=>ray.try_normalize(),
        (n,None)=>n,
    };
    let Some(dir) = dir else { return false };
    if strength <= 0. || power == Weapon::Other {
        let v = (dir * native.map_or(4600., |_| V::from(*force).length())).into();
        return cycles_rig_hit(body, bone, &v);
    }
    let at = strike(body.map.get(bone as usize).copied(), event.group);
    cinematic_hit(body, at, dir, power, strength);
    true
}
fn inherit_pose(
    body: &mut Body,
    prev: &[Bone; 16],
    last: &[Bone; 16],
    dt: f32,
    has_translation:bool,
) {
    if !(0.008..=0.12).contains(&dt) {
        return;
    }
    let mut speeds=[V::ZERO;16];
    let mut measured=[false;16];
    let mut mass=0.;
    let mut mean=V::ZERO;
    for i in 0..16 {
        let p = V::from(prev[i].p);
        let q = Quat::from_array(prev[i].q);
        let e = V::from(last[i].p);
        let t = Quat::from_array(last[i].q);
        if !p.is_finite()
            || !e.is_finite()
            || e.distance(p) > 45.
            || !(0.9..1.1).contains(&q.length_squared())
            || !(0.9..1.1).contains(&t.length_squared())
        {
            continue;
        }
        let b = &mut body.parts[i];
        b.w = (swing((t * q.conjugate()).normalize()) / dt).clamp_length_max(12.);
        speeds[i] = ((e - p) / dt + b.w.cross(b.x.p - e)).clamp_length_max(500.);
        measured[i]=true;
        mass+=PARAM[i].1;
        mean+=speeds[i]*PARAM[i].1;
    }
    if mass>0. {
        // Bone positions are in world space. Keep gait relative to the body's
        // centre of mass; do not add the run twice or erase it with a frozen pose.
        let shared=if has_translation {mean/mass} else {V::ZERO};
        for (i,b) in body.parts.iter_mut().enumerate(){
            if measured[i]{b.v+=speeds[i]-shared;}
        }
    }
}
fn swept_contact(a:V,b:V,r:f32,mut sweep:impl FnMut(V,V,f32)->Result<Hit,()>)
    ->Result<Option<(V,V)>,()> {
    let mut h=sweep(a,b,r)?;
    if h.kind==0 {return Ok(None)}
    let overlap=h.kind==2;
    if overlap {
        // A start-solid result says nothing about a contact plane. Ask once
        // from outside the overlap; never turn the incoming velocity into a
        // surface normal. Bias the fallback upward to resolve grazing a floor.
        let back=(a-b).normalize_or_zero();
        let outward=V::from(h.normal).try_normalize()
            .unwrap_or_else(||(back+V::Z*0.5).try_normalize().unwrap_or(V::Z));
        h=sweep(a+outward*(r+0.25),b,r)?;
        if h.kind!=1 {return Ok(None)}
    }
    let e=V::from(h.end);
    if !e.is_finite(){return Err(())}
    let n=V::from(h.normal).try_normalize().ok_or(())?;
    if overlap && ((b-a).dot(n)>0. || (b-e).dot(n)>0.015) {
        return Ok(None); // already exiting, or the offset sweep found an unrelated face
    }
    let mut plane=e;
    if overlap {
        let depth=(e-a).dot(n);
        if depth>0.5 {
            // A sweep from an offset origin can cross a separate lip. Check
            // from the actual sample with an inset box. For an axis-aligned
            // cube, reducing the half extent by dr changes support by dr*|n|_1.
            let inner=r*0.25;
            let inset=(r-inner)*n.abs().element_sum();
            let check=sweep(a,b-n*(inset+0.05),inner)?;
            let Some(cn)=V::from(check.normal).try_normalize() else{return Ok(None)};
            if cn.dot(n)<0.98 {return Ok(None)}
            match check.kind {
                1=>{
                    let ce=V::from(check.end);
                    if !ce.is_finite() || ((ce-e).dot(n)+inset).abs()>0.25 {return Ok(None)}
                }
                2 if depth>=inset-0.05=>{} // actual smaller box is embedded too
                _=>return Ok(None)
            }
            // Resolve genuine initial penetration gradually. A one-step
            // positional jump otherwise becomes a large launch velocity.
            plane=e-n*(depth-0.5);
        }
    }
    Ok(Some((plane+n*0.015,n)))
}
#[no_mangle]
pub unsafe extern "C" fn cycles_rig_frame(
    body: &mut Body,
    dt: f32,
    ctx: *mut c_void,
    trace: Sweep,
    bind: *const Bone,
    out: *mut Bone,
    ticks: &mut u32,
    sleep: &mut bool,
) -> bool {
    if !dt.is_finite() || dt < 0. || bind.is_null() || out.is_null() {
        return false;
    }
    body.acc += dt.min(0.05);
    while body.acc >= H {
        body.acc -= H;
        if body
            .step(|a, b, r| swept_contact(a,b,r,|a,b,r| {
                let mut h = Hit::default();
                if !trace(ctx, &a.to_array(), &b.to_array(), r, &mut h) {
                    return Err(());
                }
                Ok(h)
            }))
            .is_err()
        {
            return false;
        }
    }
    let fraction=(body.acc/H).clamp(0.,1.);
    let target=body.parts.map(|p|if body.quiet>=90{p.x}else{p.old.mix(p.x,fraction)});
    body.display.publish(target,cycles_rig_now(),dt==0.);
    cycles_rig_render(body,bind,out);
    *ticks = body.ticks;
    *sleep = body.quiet >= 90;
    true
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    const NAME: &str = "agents/models/tm_leet/tm_leet_variantf.vmdl";
    #[test]
    fn sas_rejects_split_wrist_and_repairs_stale_sleeve_by_name(){
        const SAS:&str="agents/models/ctm_sas/ctm_sas.vmdl";
        let (source,_)=fixture(Quat::IDENTITY,V::new(-682.,-2045.,94.));
        let original=rig(NAME).unwrap().0;
        let map=rig(SAS).unwrap().0;
        let (_,ids)=joint_ids(SAS).unwrap();
        let mut bind:Vec<_>=map.iter().map(|&(name,_)|{
            source[original.iter().position(|v|v.0==name).unwrap_or(1)]
        }).collect();
        let wrist=ids[9] as usize;
        let elbow=ids[8] as usize;
        let sleeve=map.iter().position(|v|v.0=="arm_lower_l_twist1").unwrap();
        assert!(usable_limbs(&bind,&ids));
        bind[wrist].p[0]+=30.;
        assert!(!usable_limbs(&bind,&ids));
        bind[wrist].p[0]-=30.;
        bind[sleeve].p=[0.;3];
        let mut r=Replay::new(SAS,&bind,&ids,[0.;3],3,123,1,-1,[0.;3]).unwrap();
        unsafe extern "C" fn free(_: *mut c_void,_:*const [f32;3],_:*const [f32;3],_:f32,_:*mut Hit)->bool{true}
        let mut pose=bind.clone();
        for time in [0.,0.153,0.25,0.153]{
            unsafe{r.at(time,std::ptr::null_mut(),free,&mut pose).unwrap();}
            let target=V::from(pose[elbow].p).lerp(pose[wrist].p.into(),2./3.);
            assert!(target.distance(pose[sleeve].p.into())<0.001);
            assert!(usable_limbs(&pose,&ids));
        }
    }
    #[test]
    fn replay_limb_lengths_survive_contacts_and_subframes(){
        unsafe extern "C" fn corner(_: *mut c_void,a:*const [f32;3],b:*const [f32;3],r:f32,h:*mut Hit)->bool{
            let (a,b)=(V::from(*a),V::from(*b));
            let mut first=2.;
            for (n,d) in [(V::Z,0.),(-V::X,-24.)]{
                let speed=(a-b).dot(n);
                if speed<=0.||b.dot(n)>=d+r{continue}
                let t=((a.dot(n)-d-r)/speed).clamp(0.,1.);
                if t<first{
                    let p=a.lerp(b,t);
                    *h=Hit{kind:1,normal:n.into(),end:(p+n*(d+r-p.dot(n))).into()};
                    first=t;
                }
            }
            true
        }
        let (bind,ids)=fixture(Quat::from_rotation_z(0.7),V::Z*3.);
        let mut worst=[0f32;2];
        for seed in [0,1,2,471,9999]{
            let mut r=Replay::new(NAME,&bind,&ids,[125.,35.,0.],42,1862,seed,ids[9],[9000.,1200.,-2200.]).unwrap();
            let mut pose=bind.clone();
            let length=|p:&[Bone],a:usize,b:usize|V::from(p[ids[a] as usize].p).distance(p[ids[b] as usize].p.into());
            for frame in (0..=600).chain((0..600).rev().step_by(7)){
                unsafe{r.at(frame as f64/240.,std::ptr::null_mut(),corner,&mut pose).unwrap();}
                for first in [7,10,13,16]{
                    for i in first..first+2{
                        let error=(length(&pose,i,i+1)-length(&bind,i,i+1)).abs();
                        worst[frame%2]=worst[frame%2].max(error);
                    }
                }
            }
        }
        println!("Maximum limb length error (step / half step): {worst:?}");
        assert!(worst.into_iter().all(|e|e<0.001));
    }
    #[test]
    fn adjacent_seeds_change_visible_motion_not_just_float_bits(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*2.);
        for force in [[0.;3],[12000.,0.,0.]]{
            let run=|seed|{
                let mut r=Replay::new(NAME,&bind,&ids,[0.,30.,0.],76561198033569231,1862,seed,ids[6],force).unwrap();
                let mut samples=Vec::new();
                for step in 1..=240{
                    plane_step(&mut r.body,V::Z);
                    if [24,48,240].contains(&step){
                        let parts=&r.body.parts;
                        samples.push([12,13,5,15,14].map(|i|parts[i].x.p-parts[0].x.p));
                    }
                }
                samples
            };
            let mut last=run(0);
            let mut min=[f32::MAX;3];
            for seed in 1..=12{
                let next=run(seed);
                for i in 0..3{
                    let delta=(0..5).map(|k|next[i][k].distance(last[i][k])).fold(0.,f32::max);
                    min[i]=min[i].min(delta);
                }
                last=next;
            }
            println!("force {force:?}, smallest tip shifts at 0.2/0.4/2 s: {min:?}");
            assert!(min[0]>5.&&min[1]>8.&&min[2]>5.);
            assert_eq!(last,run(12));
        }
    }
    #[test]
    fn replay_scrub_reuses_contacts_and_preserves_every_bone(){
        unsafe extern "C" fn floor(ctx:*mut c_void,a:*const [f32;3],b:*const [f32;3],r:f32,h:*mut Hit)->bool{
            let count=&mut *ctx.cast::<usize>();*count+=1;
            let (a,b)=(V::from(*a),V::from(*b));
            if b.z<r&&b.z<a.z{
                let p=a.lerp(b,((a.z-r)/(a.z-b.z)).clamp(0.,1.));
                *h=Hit{end:[p.x,p.y,r],normal:[0.,0.,1.],kind:1};
            }
            true
        }
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*45.);
        let make=|seed|Replay::new(NAME,&bind,&ids,[0.,30.,0.],76561198033569231,1862,seed,ids[6],[4800.,0.,0.]).unwrap();
        let sample=|r:&mut Replay,t:f64,count:&mut usize|{
            let mut out=bind.clone();
            unsafe{r.at(t,(count as *mut usize).cast(),floor,&mut out).unwrap();}
            out.into_iter().map(|b|(b.p,b.q,b.scale)).collect::<Vec<_>>()
        };
        let mut a=make(42);let mut n=0;
        let at=sample(&mut a,0.48325,&mut n);
        sample(&mut a,1.7,&mut n);
        assert!(n>0);
        let previous=n;
        assert_eq!(at,sample(&mut a,0.48325,&mut n));
        assert_ne!(at,sample(&mut a,0.48375,&mut n));
        assert_eq!(n,previous);
        let mut b=make(42);
        for i in 1..90{sample(&mut b,i as f64/200.,&mut n);}
        assert_eq!(at,sample(&mut b,0.48325,&mut n));
        assert_ne!(at,sample(&mut make(43),0.48325,&mut n));
        assert_eq!(at,sample(&mut make(42),0.48325,&mut n));
    }
    #[test]
    fn replay_uses_recorded_damage_direction_and_bone_without_live_events(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*45.);
        let make=|force,hit|Replay::new(NAME,&bind,&ids,[0.;3],2,1234,17,hit,force).unwrap();
        let baseline=make([0.;3],ids[6]);
        assert!(!baseline.has_impact());
        assert!(!make([f32::NAN,0.,0.],-1).has_impact());
        for dir in [V::X,-V::X,V::new(0.,0.6,-0.8)]{
            let head=make((dir*4000.).into(),ids[6]);
            let leg=make((dir*4000.).into(),ids[13]);
            let delta=head.body.parts[14].v-baseline.body.parts[14].v;
            assert!(delta.normalize().dot(dir)>0.9999);
            assert!(delta.length()>(leg.body.parts[14].v-baseline.body.parts[14].v).length());
        }
    }
    #[test]
    fn replay_pose_advances_and_holds_without_a_present_clock(){
        let (bind,ids)=fixture(Quat::IDENTITY,V::Z*100.);
        let mut body=Body::new(NAME,&bind,&ids,V::X*30.).unwrap();
        let mut pose=bind.clone();
        for _ in 0..30{body.step(|_,_,_|Ok(None)).unwrap();}
        body.replay_pose(&bind,&mut pose);
        let p=pose[ids[0] as usize].p;
        assert!(p[0]>bind[ids[0] as usize].p[0]+3. && p[2]<bind[ids[0] as usize].p[2]-3.);
        let mut held=bind.clone();body.replay_pose(&bind,&mut held);
        assert!(pose.iter().zip(&held).all(|(a,b)|a.p==b.p&&a.q==b.q));
    }
    fn plane_step(b:&mut Body,n:V){
        b.step(|a,e,r|{
            let h=r*n.abs().element_sum();let gap=e.dot(n)-h;
            if gap>=0. || (e-a).dot(n)>=0. {return Ok(None)}
            let t=((a.dot(n)-h)/(a-e).dot(n)).clamp(0.,1.);
            let p=a.lerp(e,t);
            Ok(Some((p+n*(h-p.dot(n)),n)))
        }).unwrap();
    }
    #[test]
    fn resting_on_floor_or_shallow_grade_stops_creeping(){
        for grade in [0.,0.12,0.24] {
            let n=V::new(0.,grade,1.).normalize();
            let (bones,ids)=fixture(Quat::from_rotation_x(1.4),V::Z*18.);
            let mut b=Body::new(NAME,&bones,&ids,V::Y*15.).unwrap();
            for _ in 0..600 {plane_step(&mut b,n);}
            let settled=b.parts.map(|p|(p.x.p,p.x.q));
            for _ in 0..600 {plane_step(&mut b,n);}
            assert!(settled==b.parts.map(|p|(p.x.p,p.x.q)),"grade {grade}, physics steps {}, pelvis drift {}",b.ticks,settled[0].0.distance(b.parts[0].x.p));
        }
    }
    #[test]
    fn sliding_down_a_steep_face_does_not_sleep(){
        let n=V::new(0.,2.,1.).normalize();
        let (bones,ids)=fixture(Quat::from_rotation_x(1.4),V::Z*18.);
        let mut b=Body::new(NAME,&bones,&ids,V::ZERO).unwrap();
        for _ in 0..240 {plane_step(&mut b,n);}
        let start=b.parts[0].x.p;
        for _ in 0..120 {plane_step(&mut b,n);}
        assert!(b.quiet<90 && (b.parts[0].x.p-start).dot(V::new(0.,1.,-2.).normalize())>20.);
    }
    #[test]
    fn conflicting_horizontal_force_does_not_reverse_death_impulse() {
        let (bones,ids)=fixture(Quat::IDENTITY,V::Z*80.);
        for (i,native) in [-V::X,V::Y,V::new(1.,0.25,0.).normalize(),
                           V::new(0.5,0.866,0.),V::new(0.32,0.,0.95)].into_iter().enumerate() {
            let victim=0xf011+i as u32;
            let running=V::Y*145.;
            let mut body=Body::new(NAME,&bones,&ids,running).unwrap();
            unsafe{
                ragdoll_impact::cycles_rig_record_impact(victim,7,705,b"ak47".as_ptr(),4,2,&[240.,0.,0.],true);
                assert!(cycles_rig_death_hit(&mut body,ids[3],&(native*4200.).to_array(),victim,700,710,1.));
            }
            let delta=body.parts.iter().zip(PARAM).map(|(p,k)|(p.v-running)*k.1).sum::<V>()
                /PARAM.iter().map(|k|k.1).sum::<f32>();
            assert!(delta.x>80. && delta.z<40. && if i==2 {delta.y>10.} else {delta.y.abs()<5.},"impulse {delta:?}");
            ragdoll_impact::cycles_rig_forget_impact(victim);
        }
    }
    #[test]
    fn knife_death_matches_an_unpushed_fall_even_when_the_event_is_late() {
        let (bones,ids)=fixture(Quat::IDENTITY,V::ZERO);
        for (i,(speed,strength,name)) in [(0.,1.,&b"knife"[..]),(0.,0.,&b"weapon_bayonet"[..]),
                                          (210.,2.,&b"weapon_knife_butterfly"[..])].into_iter().enumerate() {
            let victim=0xf160+i as u32;
            let make=||{
                let mut b=Body::new(NAME,&bones,&ids,V::X*speed).unwrap();
                vary_fall(&mut b,victim.into(),6401);
                b
            };
            let mut body=make();
            let mut control=make();
            let force=[0.,5200.,1400.];
            unsafe {
                assert!(!cycles_rig_death_hit(&mut body,ids[3],&force,victim,800,875,strength));
            }
            for _ in 0..9 {plane_step(&mut body,V::Z);plane_step(&mut control,V::Z);}
            unsafe {
                ragdoll_impact::cycles_rig_record_impact(victim,7,880,name.as_ptr(),name.len(),3,&[0.,30.,0.],true);
                assert!(cycles_rig_death_hit(&mut body,ids[3],&force,victim,800,885,strength));
            }
            assert_eq!(body.parts.map(|p|(p.v,p.w)),control.parts.map(|p|(p.v,p.w)));
            for _ in 0..1000 {plane_step(&mut body,V::Z);plane_step(&mut control,V::Z);}
            assert_eq!(body.parts.map(|p|(p.x.p,p.x.q)),control.parts.map(|p|(p.x.p,p.x.q)));
            ragdoll_impact::cycles_rig_forget_impact(victim);
        }
    }
    #[test]
    fn offset_probe_hitting_a_disconnected_face_cannot_kick_the_body_back(){
        let start=V::ZERO;let end=V::X*0.2;let r=4.;
        // Original hull starts overlapped at the neck; the shifted sweep
        // crosses a separate lip. The smaller hull on the actual path is clear.
        let c=swept_contact(start,end,r,|a,_,radius|{
            Ok(if radius<r{Hit::default()}
               else if a==start{Hit{kind:2,end:a.into(),normal:(-V::X).into()}}
               else{Hit{kind:1,end:(-V::X*3.).into(),normal:(-V::X).into()}})
        }).unwrap();
        assert!(c.is_none(),"unrelated surface: {c:?}");
    }
    #[test]
    fn initial_overlap_recovers_real_surfaces_and_allows_exit() {
        for normal in [V::Z,V::X,V::new(0.8,0.,0.6),-V::Z] {
            let tangent=V::Y;
            let radius=4.;
            let support=radius*normal.abs().element_sum();
            let start=normal*(support-0.1);
            let sweep=|a:V,b:V,r:f32| {
                let extent=r*normal.abs().element_sum(); // native sweep is an axis-aligned box
                let from=a.dot(normal)-extent;let to=b.dot(normal)-extent;
                if from<0. {Ok(Hit{kind:2,end:a.into(),normal:normal.into()})}
                else if to<0. {Ok(Hit{kind:1,end:a.lerp(b,from/(from-to)).into(),normal:normal.into()})}
                else {Ok(Hit::default())}
            };
            let (point,n)=swept_contact(start,start+tangent-normal*0.1,radius,sweep).unwrap().unwrap();
            assert!(n.dot(normal)>0.999 && n.dot(tangent).abs()<1e-6);
            assert!((point.dot(n)-support-0.015).abs()<1e-4);
            assert!(swept_contact(start,start+normal*0.05,radius,sweep).unwrap().is_none());
            for depth in [1.5,3.2] {
                let deep=normal*(support-depth);
                let (point,n)=swept_contact(deep,deep+tangent-normal*0.1,radius,sweep).unwrap().unwrap();
                assert!(((point-deep).dot(n)-0.515).abs()<1e-4);
            }
        }
    }
    #[test]
    fn near_vertical_hit_has_no_artificial_sideways_launch() {
        let (bones,ids)=fixture(Quat::IDENTITY,V::Z*80.);
        let mut b=Body::new(NAME,&bones,&ids,V::ZERO).unwrap();
        cinematic_hit(&mut b,Strike::Torso,V::new(0.02,0.,1.).normalize(),Weapon::Rifle,1.);
        let mean=b.parts.iter().zip(PARAM).map(|(p,k)|p.v*k.1).sum::<V>()/PARAM.iter().map(|k|k.1).sum::<f32>();
        assert!(mean.z>90. && mean.truncate().length()<4.);
    }
    #[test]
    fn ambiguous_upper_body_overlap_is_not_a_world_anchor() {
        let (bones,ids)=fixture(Quat::IDENTITY,V::Z*160.);
        let run=|overlap:bool|{
            let mut b=Body::new(NAME,&bones,&ids,V::X*210.).unwrap();
            let head=b.parts[14].x.p;
            let mut overlaps=0;
            for _ in 0..24{
                b.step(|a,end,r| swept_contact(a,end,r,|a,_,radius| {
                    if overlap && radius==4. && a.z>head.z-12. {
                        overlaps+=1;
                        Ok(Hit{kind:2,end:a.into(),normal:[0.;3]})
                    } else {Ok(Hit::default())}
                })).unwrap();
            }
            assert!(!overlap||overlaps>0);
            (b.parts[14].x.p-head,b.parts[0].x.p)
        };
        let free=run(false);let overlap=run(true);
        assert!(free.0.x>30.);
        assert!(free.0.distance(overlap.0)<0.01 && free.1.distance(overlap.1)<0.01,
                "head displacement: free {:?}, overlap {:?}",free.0,overlap.0);
    }
    #[test]
    fn half_speed_render_frames_share_shadow_pose() {
        // 32 game updates and 256 display frames per real second; 120 Hz physics.
        let mut display=DisplayPose::new([X::default();16],0.);
        let mut acc=0f32;let mut ticks=0;let mut prev=0.;
        let mut lo=f32::MAX;let mut hi=0f32;
        for f in 1..=256 {
            let now=f as f64/256.;
            let stamp=(now*1e9) as u64;
            if f%8==0 {
                acc+=(1./32.)*0.5;
                while acc>=H {acc-=H;ticks+=1;}
                let x=X{p:V::X*((ticks-1) as f32*H+acc),q:Quat::from_rotation_z(ticks as f32*H)};
                display.publish([x;16],now,false);
            }
            let p=display.sample(stamp)[0];
            assert_eq!(p.p,display.sample(stamp)[0].p);
            if f>32 {lo=lo.min(p.p.x-prev);hi=hi.max(p.p.x-prev);}
            prev=p.p.x;
        }
        assert!((59..=60).contains(&ticks));
        assert!(lo>0.0018&&hi<0.0021,"half-speed steps {lo}..{hi}");
        let old=display.sample(1_000_000_000)[0];
        display.publish([X{p:V::splat(10.),q:Quat::IDENTITY};16],1.,true);
        assert_eq!(old.p,display.sample(1_000_000_000)[0].p); // same frame, later shadow pass
        assert!(old.p.distance(display.sample(1_500_000_000)[0].p)<1e-6);
    }
    pub(crate) fn fixture(turn: Quat, offset: V) -> (Vec<Bone>, [i32; 19]) {
        let map = rig(NAME).unwrap().0;
        let bytes = include_bytes!("../assets/rig_test_pose.bin");
        let bones = bytes
            .chunks_exact(32)
            .map(|b| {
                let f: Vec<_> = b
                    .chunks_exact(4)
                    .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
                    .collect();
                Bone {
                    p: (turn * V::new(f[0], f[1], f[2]) + offset).into(),
                    scale: 1.,
                    q: (turn * Quat::from_xyzw(f[4], f[5], f[6], f[7])).to_array(),
                }
            })
            .collect();
        (
            bones,
            JOINT_NAMES.map(|n| map.iter().position(|v| v.0 == n).unwrap() as i32),
        )
    }
    fn errors(b: &Body) -> (f32, f32) {
        let (mut gap, mut angle) = (0f32, 0f32);
        for i in 1..16 {
            let a = b.parts[PARAM[i].0 as usize].x;
            let c = b.parts[i].x;
            gap = gap.max(a.point(b.joints[i].a).distance(c.point(b.joints[i].b)));
            angle = angle.max(
                joint_error(i, (a.q * Quat::from_array(REST_REL[i])).conjugate() * c.q)
                    .length()
                    .to_degrees(),
            );
        }
        (gap, angle)
    }
    #[test]
    fn cinematic_head_launch_separates_awp_from_pistol() {
        let (bones, ids) = fixture(Quat::IDENTITY, V::new(0., 0., 90.));
        let direction = ((V::from(bones[ids[7] as usize].p) - V::from(bones[ids[10] as usize].p))
            .cross(V::Z)).normalize();
        let (mut travel, mut lift) = ([0.; 2], [0.; 2]);
        for (i, name) in [b"weapon_awp".as_slice(), b"glock"].into_iter().enumerate() {
            let mut body = Body::new(NAME, &bones, &ids, V::ZERO).unwrap();
            let victim = 0x50100 + i as u32;
            unsafe {
                assert!(!cycles_rig_death_hit(&mut body, ids[6], &direction.to_array(), victim, 100, 109, 1.));
                ragdoll_impact::cycles_rig_record_impact(victim, 9, 110, name.as_ptr(), name.len(), 1, &direction.to_array(), true);
                assert!(cycles_rig_death_hit(&mut body, ids[3], &[0.; 3], victim, 100, 110, 1.));
                assert!(!cycles_rig_death_hit(&mut body, ids[6], &direction.to_array(), victim, 100, 111, 1.));
            }
            assert!(body.parts[14].v.dot(direction) > body.parts[15].v.dot(direction));
            let head = body.parts[14].x.p;
            let root = body.parts[0].x.p;
            for _ in 0..24 {
                body.step(|_, _, _| Ok(None)).unwrap();
            }
            travel[i] = (body.parts[14].x.p - head).dot(direction);
            lift[i] = body.parts[0].x.p.z - root.z;
            let (gap, angle) = errors(&body);
            assert!(gap < 2.5 && angle < 1.);
            ragdoll_impact::cycles_rig_forget_impact(victim);
        }
        println!("Head travel after 200 ms: AWP {:.1}, pistol {:.1}; root lift {:.1} / {:.1}", travel[0], travel[1], lift[0], lift[1]);
        assert!(travel[0] > travel[1] * 1.65 && lift[0] > lift[1] + 4.);
    }

    #[test]
    fn mirrored_shoulders_turn_in_opposite_directions() {
        let (bones, ids) = fixture(Quat::IDENTITY, V::new(0., 0., 90.));
        let mut turn = [0.; 2];
        for (i, (idx, group)) in [(7,4), (10,5)].into_iter().enumerate() {
            let mut body = Body::new(NAME, &bones, &ids, V::ZERO).unwrap();
            let side = (body.parts[10].x.p - body.parts[8].x.p).normalize();
            let direction = side.cross(V::Z).normalize();
            let at = strike(body.map.get(ids[idx] as usize).copied(), group);
            assert_eq!(at, Strike::Shoulder(if i == 0 { 10 } else { 8 }));
            cinematic_hit(&mut body, at, direction, Weapon::Rifle, 1.);
            assert!((body.parts[0].w.z).abs() > 4.);
            for _ in 0..28 { body.step(|_, _, _| Ok(None)).unwrap(); }
            turn[i] = swing(body.parts[0].x.q * body.bind[0].q.conjugate()).z.to_degrees();
            assert!(errors(&body).1 < 1.);
        }
        println!("Shoulder roll in world yaw after 233 ms: {:.1} / {:.1} degrees", turn[0],turn[1]);
        assert!(turn[0] < -25. && turn[1] > 25.);
    }

    #[test]
    fn cinematic_max_impact_respects_joints_on_landing() {
        let (bones, ids) = fixture(Quat::IDENTITY, V::new(0., 0., 40.));
        let mut body = Body::new(NAME, &bones, &ids, V::ZERO).unwrap();
        cinematic_hit(&mut body, Strike::Head, V::X, Weapon::Awp, 2.);
        for _ in 0..450 {
            body.step(|_, end, radius| {
                Ok((end.z < radius).then_some((V::new(end.x, end.y, radius), V::Z)))
            }).unwrap();
            let (gap, angle) = errors(&body);
            assert!(gap < 2.5 && angle < 1., "anchor {gap:.2}, limit {angle:.2}");
        }
        assert!(errors(&body).0 < 0.65);
    }
    #[test]
    fn captured_bind_and_mesh_remain_rigid() {
        let (bones, ids) = fixture(Quat::from_rotation_z(1.4), V::new(13., 15., 37.));
        let mut b = Body::new(NAME, &bones, &ids, V::ZERO).unwrap();
        let mut out = bones.clone();
        b.pose(&bones, &mut out);
        for (a, z) in bones.iter().zip(&out) {
            assert!(V::from(a.p).distance(z.p.into()) < 1e-4);
        }
        assert!(errors(&b).1 < 0.01);
        let boot = b.indices[5];
        let calf = b.indices[4];
        b.parts[5].x.q = Quat::from_rotation_y(0.3) * b.parts[5].x.q;
        b.pose(&bones, &mut out);
        assert!(
            Quat::from_array(out[calf].q)
                .dot(Quat::from_array(bones[calf].q))
                .abs()
                > 0.9999
        );
        assert!(
            Quat::from_array(out[boot].q)
                .dot(Quat::from_array(bones[boot].q))
                .abs()
                < 0.995
        );
    }
    #[test]
    fn motion_is_per_link_and_not_reused_across_lives() {
        let (bones, ids) = fixture(Quat::IDENTITY, V::ZERO);
        let mut p = ids.map(|i| bones[i as usize]);
        let prev = p;
        p[9].p[0] += 3.;
        p[9].q = (Quat::from_rotation_x(0.15) * Quat::from_array(p[9].q)).to_array();
        let key = 0xb901;
        let mut baseline=Body::new(NAME,&bones,&ids,V::ZERO).unwrap();
        vary_fall(&mut baseline,key,64);
        let map16 = |v: &[Bone; 19]| {
            [0, 16, 17, 13, 14, 15, 1, 3, 10, 11, 7, 8, 9, 12, 6, 18].map(|i| v[i])
        };
        SAMPLES.lock().unwrap()[61] = Some(Sample {
            key,
            tick:64,velocity:Some(V::ZERO),
            bones:Some(PosePair{tick:64,pose:map16(&p),old:map16(&prev),dt:0.033}),
        });
        let name = std::ffi::CString::new(NAME).unwrap();
        unsafe {
            for life in 0..2 {
                let ptr = cycles_rig_new(
                    name.as_ptr(),
                    bones.as_ptr(),
                    bones.len() as i32,
                    &ids,
                    &[0.; 3],
                    key,1.,1.,
                );
                assert!(!ptr.is_null());
                let s = &*ptr;
                if life == 0 {
                    assert!((s.parts[12].w-baseline.parts[12].w).length() > 4. &&
                            (s.parts[12].v-baseline.parts[12].v).length() > 50.);
                } else {
                    assert_eq!(s.parts[12].w,baseline.parts[12].w);
                    assert_eq!(s.parts[12].v,baseline.parts[12].v);
                }
                assert!(s.parts[0].w.length()<0.82);
                cycles_rig_drop(ptr);
            }
        }
    }
    #[test]
    fn same_death_rewinds_but_another_death_lands_differently(){
        let (bones,ids)=fixture(Quat::IDENTITY,V::Z*18.);
        let run=|tick|{
            let mut b=Body::new(NAME,&bones,&ids,V::ZERO).unwrap();
            vary_fall(&mut b,0xc007,tick);
            cinematic_hit(&mut b,Strike::Torso,V::X,Weapon::Rifle,1.);
            let mut frames=Vec::new();
            for t in 0..1600 {
                plane_step(&mut b,V::Z);
                if t%10==9 || b.quiet>=90 {frames.push(b.parts.map(|p|(p.x.p,p.x.q)));}
                if b.quiet>=90 {break}
            }
            assert!(b.quiet>=90,"death tick {tick} never settled");
            frames
        };
        let a=run(6401);let b=run(6902);
        assert_eq!(a,run(6401));
        // Compare extremities in torso space, so a different landing location
        // or whole-body roll cannot satisfy the pose-diversity check.
        let tips=|frames:&Vec<[(V,Quat);16]>| {
            let f=frames.last().unwrap();
            [12,13,5,15].map(|i|f[0].1.conjugate()*(f[i].0-f[0].0))
        };
        let poses=[tips(&a),tips(&b),tips(&run(7001))];
        for i in 0..3 {for j in 0..i {
            let distances=[0,1,2,3].map(|k|poses[i][k].distance(poses[j][k]));
            assert!(distances[0].max(distances[1])>2. && distances[2].max(distances[3])>1.,
                    "relative hand/foot displacement: {distances:?}");
        }}
    }
    #[test]
    fn run_is_carried_once_even_if_the_death_pose_and_native_velocity_freeze(){
        let (bones,ids)=fixture(Quat::IDENTITY,V::Z*50.);
        let pose=ids.map(|i|bones[i as usize]);
        let name=std::ffi::CString::new(NAME).unwrap();
        let key=0xc032;let slot=50;
        let run=|run_speed:f32,pose_speed:f32,death_tick:u32|{
            let v=[run_speed,0.,0.];
            cycles_rig_forget_sample(slot);
            for tick in [64,66] {
                let time=tick as f32/64.;
                assert!(cycles_rig_sample_due(slot,key,time,&v));
                let mut p=pose;
                for b in &mut p{b.p[0]+=(tick-64) as f32/64.*pose_speed;}
                unsafe {cycles_rig_sample(slot,key,&p,time);}
            }
            unsafe {
                let ptr=cycles_rig_new(name.as_ptr(),bones.as_ptr(),bones.len() as i32,&ids,&[0.;3],key,death_tick as f32/64.,death_tick as f32/64.);
                assert!(!ptr.is_null());
                let mut b=Box::from_raw(ptr);
                let mean=b.parts.iter().zip(PARAM).map(|(p,k)|p.v.x*k.1).sum::<f32>()/PARAM.iter().map(|k|k.1).sum::<f32>();
                let start=b.parts[0].x.p;
                for _ in 0..18 {b.step(|_,_,_|Ok(None)).unwrap();}
                (mean,b.parts[0].x.p.x-start.x)
            }
        };
        let frozen=run(220.,0.,67);
        let moving=run(220.,220.,67);
        let stopped=run(0.,0.,67);
        let old=run(220.,220.,100);
        assert!((frozen.0-220.).abs()<0.01 && (moving.0-220.).abs()<0.01);
        assert!(frozen.1>25. && (frozen.1-moving.1).abs()<0.1);
        assert!(stopped.0.abs()<0.01 && old.0.abs()<0.01);
    }
    #[test]
    fn three_landings_straddle_a_curb() {
        for roll in [0.25, 1.12, -1.45] {
            let (bones, ids) = fixture(Quat::from_rotation_x(roll), V::new(0., 0., 40.));
            let mut b = Body::new(NAME, &bones, &ids, V::new(25., 0., 0.)).unwrap();
            let head = b.indices[14] as i32;
            unsafe {
                assert!(cycles_rig_hit(&mut b, head, &[0., -5200., 0.]));
            }
            let (mut worst_gap, mut worst_angle) = (0f32, 0f32);
            for _ in 0..1200 {
                b.step(|a, e, r| {
                    // Continuous sweep against floor, curb top and its vertical face;
                    // a lateral impact must not teleport the foot onto the upper plane.
                    let mut t = 1.01;
                    let mut hit = None;
                    for (n, d, face) in [(V::Z, r, 0), (V::Z, 8. + r, 1), (-V::Y, r, 2)] {
                        let gap = n.dot(e) - d;
                        let approach = n.dot(a - e);
                        if gap > 0. || approach <= 0. {
                            continue;
                        }
                        let u = ((n.dot(a) - d) / approach).clamp(0., 1.);
                        let q = a.lerp(e, u);
                        if (face == 1 && q.y < -r) || (face == 2 && q.z > 8. + r) || u >= t {
                            continue;
                        }
                        t = u;
                        hit = Some((q + n * (d - n.dot(q)), n));
                    }
                    Ok(hit)
                })
                .unwrap();
                let (g, a) = errors(&b);
                worst_gap = worst_gap.max(g);
                worst_angle = worst_angle.max(a);
                for (knee, n) in [(2, V::Y), (4, V::Z)] {
                    let q = (b.parts[PARAM[knee].0 as usize].x.q
                        * Quat::from_array(REST_REL[knee]))
                    .conjugate()
                        * b.parts[knee].x.q;
                    assert!((q * n).dot(n) > 0.9998, "knee axis left parent hinge");
                    let aa = swing(q).dot(n).to_degrees();
                    assert!((-0.6..110.6).contains(&aa));
                }
            }
            let (gap, angle) = errors(&b);
            let mut pen = 0f32;
            for part in &b.parts {
                for &local in &part.points[..part.count] {
                    let p = part.x.point(local);
                    pen = pen.max((if p.y >= 0. { 8. } else { 0. }) + part.r - p.z);
                }
            }
            println!("roll {roll}: gap {gap:.3}, angle {angle:.2}, pen {pen:.3}; worst gap {worst_gap:.2}, angle {worst_angle:.2}; quiet {}",b.quiet);
            assert!(gap < 0.65 && angle < 1. && pen < 0.5 && worst_gap < 2.5 && worst_angle < 1.);
            assert!(
                b.quiet >= 90,
                "body did not settle on the curb; speeds {:?}",
                b.parts.map(|p| (p.v.length(), p.w.length()))
            );
        }
    }
}
