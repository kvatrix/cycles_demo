//! Native compositor transactions. Selections and original-value leases live
//! here; the host only reads/writes ABI fields and owns game allocations.
use std::{collections::HashMap,ffi::{c_char,CStr},sync::{LazyLock,Mutex,atomic::{AtomicBool,Ordering::*}}};
use super::{finishes::Entry,DEMO,SETTINGS,SLOTS,FINISH_MODELS,KNIVES};
#[repr(C)]#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub struct Vector{pub size:u64,pub ptr:usize,pub alloc:i32,pub grow:i32}
#[repr(C)]#[derive(Clone,Copy)]
pub struct Snapshot{pub fields:[u32;8],pub list:Vector,pub mats:i32,pub requests:i32,pub peer_mats:i32,pub peer_requests:i32,pub data:[[u8;72];64]}
impl Default for Snapshot{fn default()->Self{Self{fields:[0;8],list:Vector::default(),mats:0,requests:0,peer_mats:0,peer_requests:0,data:[[0;72];64]}}}
#[repr(C)]#[derive(Default)]
pub struct Plan{pub fields:[u32;8],pub restore:Vector,pub count:u32,pub action:u32,pub free:usize,pub data:VecBuffer}
#[repr(transparent)]pub struct VecBuffer([[u8;72];64]);
impl Default for VecBuffer{fn default()->Self{Self([[0;72];64])}}
type Key=(u32,usize);
struct Lease{original:Snapshot,last:[u32;8],ours:usize,entry:Entry,slot:usize,seen:u64,next:u64,applied:bool,ready:bool,detached:bool}
struct View{entry:Entry,source:u32,model:String,seen:u64,next:u64,ready:bool}
#[derive(Default)]struct World{leases:HashMap<Key,Lease>,views:HashMap<Key,View>,frame:u64,changes:u64,errors:u64,applies:u64,retries:u64}
static WORLD:LazyLock<Mutex<World>>=LazyLock::new(Default::default);
static READY:AtomicBool=AtomicBool::new(false);
fn desired(slot:usize,path:&str)->Entry{
    if !DEMO.load(Acquire)||slot==0||slot>=SLOTS{return Entry::EMPTY}
    let s=SETTINGS.lock().unwrap();
    let model=if path.starts_with("weapons/models/knife/"){
        let k=super::choice(&s.knives,slot) as usize;
        if k>0{KNIVES[k].1}else{path}
    }else{path};
    FINISH_MODELS.iter().position(|&p|p==model).map_or(Entry::EMPTY,|m|s.finishes.entry(slot,m))
}
fn attrs(old:&Snapshot,e:Entry)->Option<(VecBuffer,u32)>{
    let p=e.econ().unwrap();let mut out=VecBuffer::default();let mut n=0;
    for row in old.data.iter().take(old.list.size.min(64) as usize){
        let id=u16::from_le_bytes([row[48],row[49]]);
        if !(6..=8).contains(&id){if n==61{return None}out.0[n]=*row;n+=1;}
    }
    for (id,value) in [(6,p.kit as f32),(7,p.seed as f32),(8,p.wear)]{
        let r=&mut out.0[n];r[48..50].copy_from_slice(&(id as u16).to_le_bytes());
        r[52..56].copy_from_slice(&value.to_le_bytes());r[56..60].copy_from_slice(&value.to_le_bytes());n+=1;
    }Some((out,n as u32))
}
fn painted_attrs(cur:&Snapshot,e:Entry)->bool{
    let Some(p)=e.econ()else{return false};
    [(6,p.kit as f32),(7,p.seed as f32),(8,p.wear)].into_iter().all(|(id,value)|{
        let mut found=false;
        for row in cur.data.iter().take(cur.list.size.min(64)as usize){
            if u16::from_le_bytes([row[48],row[49]])==id{
                if found||row[52..56]!=value.to_le_bytes(){return false}
                found=true;
            }
        }found
    })
}
fn plan(w:&mut World,key:Key,slot:usize,e:Entry,cur:Snapshot)->Plan{
    let mut out=Plan::default();
    if e.id==0&&!w.leases.contains_key(&key){return out}
    if e.id!=0&&e.econ().is_none(){return out}
    // Both consumers may retain this item's inputs while a request is pending.
    if cur.requests>0||cur.peer_requests>0{
        if let Some(l)=w.leases.get_mut(&key){l.seen=w.frame;l.ready=false;}
        return out
    }
    let l=w.leases.entry(key).or_insert_with(||Lease{original:cur,last:cur.fields,ours:0,entry:Entry::EMPTY,slot,seen:0,next:0,applied:false,ready:false,detached:false});
    l.seen=w.frame;l.slot=slot;
    for i in 0..8{if cur.fields[i]!=l.last[i]{l.original.fields[i]=cur.fields[i];}}
    if cur.list.ptr!=l.ours||l.ours==0{l.original.list=cur.list;l.original.data=cur.data;}
    if e.id==0{
        out.fields=cur.fields;
        for i in 0..8{if cur.fields[i]==l.last[i]{out.fields[i]=l.original.fields[i];}}
        out.restore=if cur.list.ptr==l.ours&&l.ours!=0{l.original.list}else{cur.list};
        out.free=if cur.list.ptr==l.ours{l.ours}else{0};out.action=2;
        return out
    }
    let p=e.econ().unwrap();let mut f=cur.fields;
    f[..7].copy_from_slice(&[p.kit,p.seed as u32,p.wear.to_bits(),u32::MAX,1,0,1]);
    if e.id>=super::glove::PAINT_BASE{f[7]=super::glove::def((e.id-super::glove::PAINT_BASE)as i32).unwrap_or(cur.fields[7]);}
    let inputs_same=l.applied&&l.entry==e&&cur.list.ptr==l.ours&&painted_attrs(&cur,e);
    let material_ready=cur.mats>0||l.detached&&e.id>=super::glove::PAINT_BASE;
    // Recorded fallback fields are resent by playback. Reassert them without
    // destroying an already matching composite and exposing its stock material.
    if inputs_same&&cur.fields!=f{
        out.fields=f;out.restore=cur.list;out.action=4;
        l.ready=material_ready;return out
    }
    let same=inputs_same&&cur.fields==f;
    l.ready=same&&material_ready&&cur.requests==0;
    if same{
        if material_ready||w.frame<l.next{return out}
        out.fields=f;out.restore=cur.list;out.action=3;l.next=w.frame+32;return out
    }
    let Some((data,count))=attrs(&l.original,e)else{return out};
    out.fields=f;out.data=data;out.count=count;
    out.free=if cur.list.ptr==l.ours{l.ours}else{0};out.action=1;
    l.entry=e;l.applied=false;l.detached=false;l.next=w.frame+32;out
}
#[no_mangle]pub extern "C" fn CyclesDemoGloveDetachedV1(h:u32,p:usize){
    if let Some(l)=WORLD.lock().unwrap().leases.get_mut(&(h,p)){
        if l.applied&&l.entry.id>=super::glove::PAINT_BASE{l.detached=true;l.ready=true;}
    }
}
#[no_mangle]pub extern "C" fn CyclesDemoEconBeginV1(ready:bool){READY.store(ready,Release);WORLD.lock().unwrap().frame+=1;}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconPlanV1(h:u32,p:usize,slot:usize,path:*const c_char,cur:*const Snapshot,out:*mut Plan){
    if cur.is_null()||out.is_null(){return}
    let e=if path.is_null(){Entry::EMPTY}else{desired(slot,CStr::from_ptr(path).to_str().unwrap_or(""))};
    *out=plan(&mut WORLD.lock().unwrap(),(h,p),slot,e,*cur);
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGlovePlanV1(h:u32,p:usize,slot:usize,cur:*const Snapshot,out:*mut Plan){
    if cur.is_null()||out.is_null(){return}
    let e=super::glove::paint(slot);
    *out=plan(&mut WORLD.lock().unwrap(),(h,p),slot,e,*cur);
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconCommitV1(h:u32,p:usize,plan:*const Plan,ptr:usize,ok:bool){
    if plan.is_null(){return}let plan=&*plan;let mut w=WORLD.lock().unwrap();
    if ok&&plan.action==2{w.leases.remove(&(h,p));w.changes+=1;return}
    if let Some(l)=w.leases.get_mut(&(h,p)){if ptr!=0{l.ours=ptr;l.last=plan.fields;}l.applied=ok;}
    if ok{w.changes+=1;if plan.action==1{w.applies+=1;}if plan.action==3{w.retries+=1;}}else{w.errors+=1;}
}
#[no_mangle]pub extern "C" fn CyclesDemoEconForgetV1(h:u32,p:usize){WORLD.lock().unwrap().leases.remove(&(h,p));}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconOwnedV1(out:*mut super::ModelKey,cap:usize,all:bool)->usize{
    if out.is_null(){return 0}let w=WORLD.lock().unwrap();let mut n=0;
    for (&(handle,ptr),l) in &w.leases{if (all||l.seen!=w.frame)&&n<cap{*out.add(n)=super::ModelKey{handle,ptr};n+=1;}}n
}
#[no_mangle]pub extern "C" fn CyclesDemoPaintStatusV1(id:u16,seed:u16,wear:f32,_retry:bool)->i32{
    if id==0{return 0}if !READY.load(Acquire){return 2}
    let e=Entry{id,seed,wear};let w=WORLD.lock().unwrap();
    if w.leases.iter().any(|(&(h,_),l)|l.entry==e&&l.ready&&w.views.values().filter(|v|v.source==h).all(|v|v.entry==e&&v.ready)){0}else{1}
}
#[no_mangle]pub extern "C" fn CyclesDemoEconPaintedV1(h:u32,p:usize)->bool{
    WORLD.lock().unwrap().leases.get(&(h,p)).is_some_and(|l|l.applied&&l.entry.id!=0)
}
#[no_mangle]pub extern "C" fn CyclesDemoEconIdleV1()->bool{
    let w=WORLD.lock().unwrap();w.leases.is_empty()&&w.views.is_empty()
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconPeerV1(source:u32,out:*mut super::ModelKey)->bool{
    if out.is_null(){return false}
    let w=WORLD.lock().unwrap();
    if let Some((&(handle,ptr),_))=w.views.iter().find(|(_,v)|v.source==source){*out=super::ModelKey{handle,ptr};true}else{false}
}
pub fn report()->String{let w=WORLD.lock().unwrap();format!("native={} owned={} views={} changes={} errors={} applies={} retries={}",READY.load(Acquire)as u8,w.leases.len(),w.views.len(),w.changes,w.errors,w.applies,w.retries)}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconDrawV1(h:u32,root:u32,name:*const c_char)->u32{
    if name.is_null(){return 0}let Ok(name)=CStr::from_ptr(name).to_str()else{return 0};
    let w=WORLD.lock().unwrap();
    let source=w.views.iter().find_map(|(&(handle,_),v)|(handle==h).then_some(v.source)).unwrap_or(h);
    w.leases.iter().find_map(|(&(handle,_),l)|{
        if handle!=source&&handle!=root||!l.applied||l.entry.id>=super::glove::PAINT_BASE{return None}
        let i=l.entry.id.checked_sub(1)? as usize;let stock=super::CATALOG.get(i)?.2;
        (name==stock||name.starts_with("compmat_")).then_some(handle)
    }).unwrap_or(0)
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconModelV1(h:u32,p:usize,out:*mut u8,cap:usize,mask:*mut u64)->bool{
    if out.is_null()||cap==0||mask.is_null(){return false}
    let w=WORLD.lock().unwrap();
    let Some(l)=w.leases.get(&(h,p))else{return false};
    let path=if l.entry.id>=super::glove::PAINT_BASE{
        let Some(&p)=super::GLOVE_MODELS.get((l.entry.id-super::glove::PAINT_BASE) as usize)else{return false};p
    }else{
        let Some(i)=l.entry.id.checked_sub(1)else{return false};
        let Some(&m)=super::FINISH_MODEL_ID.get(i as usize)else{return false};FINISH_MODELS[m]
    };let model=path.as_bytes();
    if model.len()>=cap{return false}
    *mask=if l.entry.id>=super::glove::PAINT_BASE{3}else if path.contains("/knife/")||!l.entry.econ().is_some_and(|p|p.legacy){1}else{2};
    std::ptr::copy_nonoverlapping(model.as_ptr(),out,model.len());*out.add(model.len())=0;true
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconViewV1(h:u32,p:usize,source:u32,slot:usize,path:*const c_char,model:*const c_char,mats:i32,requests:i32)->u32{
    let path=if path.is_null(){""}else{CStr::from_ptr(path).to_str().unwrap_or("")};
    let model=if model.is_null(){""}else{CStr::from_ptr(model).to_str().unwrap_or("")};
    let entry=desired(slot,path);
    view_plan(&mut WORLD.lock().unwrap(),(h,p),source,entry,model,mats,requests)
}
fn view_plan(w:&mut World,key:Key,source:u32,entry:Entry,model:&str,mats:i32,requests:i32)->u32{
    let frame=w.frame;
    if let Some(v)=w.views.get_mut(&key){v.seen=frame;}
    if entry.id==0{
        if source!=0&&w.leases.keys().any(|&(h,_)|h==source){return 0}
        return if w.views.contains_key(&key)&&requests==0{2}else{0}
    }
    // A changed UI selection is not yet an item revision. Wait for the world
    // transaction before using its inputs or acknowledging that revision in HUD.
    if !w.leases.iter().any(|(&(h,_),l)|h==source&&l.entry==entry&&l.applied&&l.ready){return 0}
    let v=w.views.entry(key).or_insert_with(||View{entry:Entry::EMPTY,source:0,model:String::new(),seen:0,next:0,ready:false});
    v.seen=frame;
    v.ready=v.entry==entry&&v.source==source&&v.model==model&&mats>0&&requests==0;
    if requests>0{return 0}
    if v.entry==entry&&v.source==source&&v.model==model&&(mats>0||frame<v.next){return 0}
    v.entry=entry;v.source=source;v.model=model.to_owned();v.next=frame+32;v.ready=false;1
}
#[no_mangle]pub extern "C" fn CyclesDemoEconViewCommitV1(h:u32,p:usize,action:u32,ok:bool){
    let mut w=WORLD.lock().unwrap();
    if ok&&action==2{w.views.remove(&(h,p));}
    if !ok{w.errors+=1;}
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoEconViewsV1(out:*mut super::ModelKey,cap:usize,all:bool)->usize{
    if out.is_null(){return 0}let w=WORLD.lock().unwrap();let mut n=0;
    for (&(handle,ptr),v) in &w.views{if(all||v.seen!=w.frame)&&n<cap{*out.add(n)=super::ModelKey{handle,ptr};n+=1;}}n
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn retained_glove_pair_does_not_restart_an_agent_composite(){
        let mut w=World::default();let mut cur=Snapshot::default();
        let id=super::super::GLOVES.iter().position(|g|g.0=="hydra / Mangrove").unwrap();
        let e=Entry{id:super::super::glove::PAINT_BASE+id as u16,seed:0,wear:0.06};
        let a=plan(&mut w,(1,2),3,e,cur);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.last=a.fields;l.ours=100;l.applied=true;l.detached=true;}
        cur.fields=a.fields;cur.list=Vector{ptr:100,size:a.count as u64,..Vector::default()};cur.data=a.data.0;
        w.frame=1000;assert_eq!(plan(&mut w,(1,2),3,e,cur).action,0);assert!(w.leases[&(1,2)].ready);
        let next=Entry{seed:661,..e};assert_eq!(plan(&mut w,(1,2),3,next,cur).action,1);assert!(!w.leases[&(1,2)].detached);
        assert_eq!(plan(&mut w,(1,2),0,Entry::EMPTY,cur).action,2);
    }
    #[test]fn restore_keeps_a_new_demo_value_and_preserves_other_attributes(){
        let mut w=World::default();let mut cur=Snapshot::default();cur.fields=[1,7,0.2f32.to_bits(),5,0,1,0,7];
        cur.list=Vector{size:1,ptr:12,alloc:1,grow:0};cur.data[0][48]=113;cur.data[0][52..56].copy_from_slice(&17u32.to_le_bytes());
        let e=Entry::preset(0);let a=plan(&mut w,(1,2),3,e,cur);
        assert_eq!(a.action,1);assert_eq!(a.count,4);assert_eq!(a.data.0[0],cur.data[0]);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.last=a.fields;l.ours=100;l.applied=true;}
        cur.fields=a.fields;cur.list.ptr=100;cur.list.size=a.count as u64;cur.data=a.data.0;
        assert_eq!(plan(&mut w,(1,2),3,e,cur).action,0);
        cur.fields[0]=1234;
        let r=plan(&mut w,(1,2),0,Entry::EMPTY,cur);
        assert_eq!(r.fields[0],1234);assert_eq!(r.fields[3],5);assert_eq!(r.restore.ptr,12);assert_eq!(r.free,100);
        cur.list.ptr=200;
        let r=plan(&mut w,(1,2),0,Entry::EMPTY,cur);assert_eq!(r.restore.ptr,200);assert_eq!(r.free,0);
    }
    #[test]fn pending_hud_keeps_inputs_attached_until_reset_is_safe(){
        let mut w=World::default();let mut cur=Snapshot::default();let e=Entry::preset(0);
        let a=plan(&mut w,(1,2),3,e,cur);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.last=a.fields;l.ours=100;l.applied=true;}
        cur.fields=a.fields;cur.list=Vector{ptr:100,size:a.count as u64,..Vector::default()};cur.data=a.data.0;
        cur.mats=1;cur.peer_requests=1;
        assert_eq!(plan(&mut w,(1,2),0,Entry::EMPTY,cur).action,0);
        assert_eq!(w.leases[&(1,2)].ours,100);
        cur.peer_mats=1;
        assert_eq!(plan(&mut w,(1,2),0,Entry::EMPTY,cur).action,0);
        cur.peer_requests=0;cur.peer_mats=1;
        assert_eq!(plan(&mut w,(1,2),0,Entry::EMPTY,cur).action,2);
    }
    #[test]fn hud_waits_for_item_revision_and_keeps_its_pending_request(){
        let mut w=World::default();let first=Entry::preset(0);
        let second=Entry{seed:661,..first};
        plan(&mut w,(1,2),3,first,Snapshot::default());
        w.leases.get_mut(&(1,2)).unwrap().applied=true;
        assert_eq!(view_plan(&mut w,(4,5),1,first,"knife",0,0),0);
        w.leases.get_mut(&(1,2)).unwrap().ready=true;
        assert_eq!(view_plan(&mut w,(4,5),1,first,"knife",0,0),1);
        assert_eq!(view_plan(&mut w,(4,5),1,second,"knife",1,0),0);
        assert!(w.views[&(4,5)].entry==first);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.entry=second;l.applied=true;}
        assert_eq!(view_plan(&mut w,(4,5),1,second,"knife",1,1),0);
        assert_eq!(view_plan(&mut w,(4,5),1,second,"knife",1,0),1);
        assert!(w.views[&(4,5)].entry==second);
    }
    #[test]fn native_attribute_edits_are_detected_even_when_pointer_does_not_change(){
        let mut w=World::default();let mut cur=Snapshot::default();let e=Entry::preset(0);
        let a=plan(&mut w,(1,2),3,e,cur);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.last=a.fields;l.ours=100;l.applied=true;}
        cur.fields=a.fields;cur.list=Vector{ptr:100,size:a.count as u64,..Vector::default()};cur.data=a.data.0;cur.mats=1;
        assert_eq!(plan(&mut w,(1,2),3,e,cur).action,0);
        cur.data[1][52..56].copy_from_slice(&99f32.to_le_bytes());
        assert_eq!(plan(&mut w,(1,2),3,e,cur).action,1);
    }
    #[test]fn a_full_native_attribute_list_is_never_truncated(){
        let mut cur=Snapshot::default();cur.list.size=62;
        for (i,r) in cur.data.iter_mut().enumerate(){r[48..50].copy_from_slice(&(100+i as u16).to_le_bytes());}
        assert!(attrs(&cur,Entry::preset(0)).is_none());
    }
    #[test]fn resent_fallback_fields_do_not_discard_matching_materials(){
        let mut w=World::default();let mut cur=Snapshot::default();let e=Entry::preset(0);
        let a=plan(&mut w,(1,2),3,e,cur);
        {let l=w.leases.get_mut(&(1,2)).unwrap();l.last=a.fields;l.ours=100;l.applied=true;}
        cur.fields=a.fields;cur.list=Vector{ptr:100,size:a.count as u64,..Vector::default()};cur.data=a.data.0;cur.mats=1;
        cur.fields[0]=0;cur.fields[3]=15;
        let repair=plan(&mut w,(1,2),3,e,cur);
        assert_eq!(repair.action,4);assert_eq!(repair.restore.ptr,100);assert_eq!(repair.free,0);
        assert!(w.leases[&(1,2)].ready);
    }
}
