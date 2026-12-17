//! Historical bake implementation, excluded from the DLL (see econ.rs).
//! Material IDs are immutable within one editor session. Two players can use
//! different patterns of the same kit, including while another bake completes.
use super::{finishes::Entry,DEMO,SETTINGS,GUN_MODELS,RECIPES,REV};
use std::{collections::{HashSet,HashMap},ffi::{CString,c_char,c_void,OsString},os::windows::{ffi::OsStringExt,process::CommandExt},path::{Path,PathBuf},process::{Child,Command,Stdio},sync::{LazyLock,Mutex,atomic::Ordering::*}};
pub const BASE:usize=1<<20;
#[derive(Clone,Copy,Hash,PartialEq,Eq,Debug)]struct Key(u16,u16,u32);
impl Key{
    fn of(e:Entry)->Option<Self>{if e.id==0||e.packaged(){None}else{Some(Self(e.id,e.seed,e.wear.to_bits()))}}
    fn path(self)->String{format!("materials/cycles_demo/paint/{:016x}/{}_{:08x}/finish.vmat",RECIPES[self.0 as usize-1].3,self.1,self.2)}
}
#[derive(Default)]struct Cache{
    ids:HashMap<Key,usize>,paths:Vec<CString>,active:HashSet<Key>,failed:HashSet<Key>,running:Option<(Key,Child)>,revision:u32,
}
static CACHE:LazyLock<Mutex<Cache>>=LazyLock::new(Default::default);
pub fn material(entry:Entry)->Option<usize>{
    if entry.packaged(){return Some(entry.id as usize)}
    let k=Key::of(entry)?;CACHE.lock().unwrap().ids.get(&k).map(|i|BASE+i)
}
#[no_mangle]pub extern "C" fn CyclesDemoPaintCountV1()->usize{CACHE.lock().unwrap().paths.len()}
#[no_mangle]pub extern "C" fn CyclesDemoPaintPathV1(index:usize)->*const c_char{
    let c=CACHE.lock().unwrap();if !c.active.iter().any(|k|c.ids.get(k)==Some(&index)){return std::ptr::null()}
    c.paths.get(index).map_or(std::ptr::null(),|p|p.as_ptr())
}
// 0 = nothing pending; 1 = preparing; 2 = failed (explicit retry).
#[no_mangle]pub extern "C" fn CyclesDemoPaintStatusV1(id:u16,seed:u16,wear:f32,retry:bool)->i32{
    let Some(key)=Key::of(Entry{id,seed,wear})else{return 0};
    let mut c=CACHE.lock().unwrap();if c.ids.contains_key(&key){return 0}
    if retry&&c.failed.remove(&key){c.revision=0;}
    if c.failed.contains(&key){2}else{1}
}
pub unsafe fn dist(module:*mut c_void)->Option<PathBuf>{
    extern "system"{fn GetModuleFileNameW(module:*mut c_void,buf:*mut u16,size:u32)->u32;}
    let mut buf=[0u16;32768];let n=GetModuleFileNameW(module,buf.as_mut_ptr(),buf.len() as u32) as usize;
    if n==0||n>=buf.len(){return None}PathBuf::from(OsString::from_wide(&buf[..n])).parent().map(Path::to_owned)
}
pub fn step(dist:&Path){
    let revision=REV.load(Acquire);
    // Do not take SETTINGS while holding CACHE: draw readers take them in the
    // opposite order. An obsolete job can populate disk but not another slot.
    let update={CACHE.lock().unwrap().revision!=revision};
    let wants=update.then(||if DEMO.load(Acquire){
        SETTINGS.lock().unwrap().finishes.0.iter().flatten().filter_map(|e|Key::of(*e)).collect::<HashSet<_>>()
    }else{HashSet::new()});
    let mut c=CACHE.lock().unwrap();
    if let Some(wants)=wants{if c.active!=wants{c.active=wants;REV.fetch_add(1,AcqRel);}c.revision=revision;}
    if let Some((k,proc))=c.running.as_mut(){
        let k=*k;
        match proc.try_wait(){Ok(None)=>return,Ok(Some(s)) if s.success()&&dist.join("assets").join(k.path()+"_c").is_file()=>{},_=>{c.failed.insert(k);}}
        c.running=None;
    }
    if !update&&c.active.iter().all(|k|c.ids.contains_key(k)||c.failed.contains(k)){return}
    let active=c.active.clone();
    let mut changed=false;
    for k in active{
        if c.ids.contains_key(&k)||c.failed.contains(&k){continue}
        let rel=k.path();
        if dist.join("assets").join(rel.clone()+"_c").is_file(){
            let i=c.paths.len();c.paths.push(CString::new(rel).unwrap());c.ids.insert(k,i);changed=true;continue
        }
        if c.running.is_some(){continue}
        let i=k.0 as usize-1;
        let child=std::env::current_exe().ok().and_then(|p|p.ancestors().nth(4).map(Path::to_owned)).and_then(|root|{
            Command::new(dist.join("tools/paint_prepare.exe")).arg(root).arg(GUN_MODELS[i]).arg(RECIPES[i].0)
                .arg(format!("{}:{}",k.1,f32::from_bits(k.2))).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                .creation_flags(0x08000000).spawn().ok()
        });
        if let Some(proc)=child{c.running=Some((k,proc));}else{c.failed.insert(k);}
    }
    if changed{REV.fetch_add(1,AcqRel);}
}
