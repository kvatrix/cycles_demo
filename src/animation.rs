use super::{CLIPS,WEAPONS};
use std::sync::Mutex;
pub const BANKS:[&str;3]=["Original","mazafaka_strike","CS2 2025"];
pub type Pair=(&'static [u8],&'static [u8]);
#[repr(C)]
#[derive(Clone,Copy,PartialEq,Eq)]
pub struct Profile{pub enabled:u32,pub global:i32,pub weapons:[[i32;5];WEAPONS.len()],pub grenades:super::grenades::Profile}
pub const DEFAULT:Profile=Profile{enabled:0,global:1,weapons:[[-1;5];WEAPONS.len()],grenades:super::grenades::DEFAULT};
fn part(path:&[u8])->usize{
    let s=path.rsplit(|&c|c==b'/').next().unwrap_or(path);
    if s.starts_with(b"draw"){1}else if s.starts_with(b"lookat"){2}
    else if s.starts_with(b"reload")||s.starts_with(b"empty_reload"){3}
    else if [b"shoot".as_slice(),b"dryfire",b"light_",b"heavy_",b"prepare_shoot"].iter().any(|x|s.starts_with(x)){4}else{0}
}
impl Profile{
    fn bank(&self,w:usize,a:usize)->i32{
        let [own,..]=self.weapons[w];
        let action=self.weapons[w][a];
        if action>=0{action}else if own>=0{own}else if self.enabled!=0{self.global}else{0}
    }
    fn plan(&self)->Vec<Pair>{
        let mut pairs=std::collections::BTreeMap::new();
        for &(label,clips) in &CLIPS[1..]{
            let (gun,bank)=label.split_once(" / ").unwrap();
            let w=WEAPONS.binary_search(&gun).unwrap();
            for &(a,b) in clips{
                let chosen=self.bank(w,part(a));
                let source=if chosen==1{Some(&"Legacy")}else{BANKS.get(chosen as usize)};
                if source==Some(&bank){pairs.entry(a).or_insert(b);}
            }
        }
        pairs.into_iter().collect()
    }
    pub fn command(&mut self,line:&str)->Option<String>{
        if line=="default"{*self=DEFAULT;return Some("Original".into())}
        let mut p=line.split(" / ");let first=p.next()?;let second=p.next();let third=p.next();
        let bank=|s:&str|BANKS.iter().position(|n|n.eq_ignore_ascii_case(s)).map(|i|i as i32)
            .or_else(||s.eq_ignore_ascii_case("inherit").then_some(-1));
        if p.next().is_some(){return None}
        if first=="all"||second.is_none(){
            let value=bank(second.unwrap_or(first))?;if value<0||third.is_some(){return None}
            self.enabled=1;self.global=value;
        }else{
            let w=WEAPONS.iter().position(|n|n.eq_ignore_ascii_case(first))?;
            let a=if third.is_some(){["weapon","draw","inspect","reload","attack"].iter().position(|n|n.eq_ignore_ascii_case(second.unwrap()))?}else{0};
            self.weapons[w][a]=bank(third.or(second)?)?;
        }Some(line.into())
    }
}
struct Cache{profile:Profile,mask:u8,rev:i32,pairs:Vec<Pair>}
static CACHE:Mutex<Cache>=Mutex::new(Cache{profile:DEFAULT,mask:0,rev:0,pairs:Vec::new()});
pub fn revision(p:&Profile)->i32{
    let mut c=CACHE.lock().unwrap_or_else(|e|e.into_inner());
    let mask=p.grenades.mask();
    if c.profile!=*p||c.mask!=mask{
        c.profile=*p;c.mask=mask;c.pairs=p.plan();c.pairs.extend(super::grenades::pairs(mask));
        c.rev=(c.rev%0x7fff_fffe)+1;
    }
    if c.pairs.is_empty(){0}else{c.rev}
}
pub fn pair(rev:i32,i:usize)->Option<Pair>{
    let c=CACHE.lock().unwrap_or_else(|e|e.into_inner());(rev==c.rev).then(||c.pairs.get(i).copied()).flatten()
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoClipKeepV1(rev:i32,a:*const std::ffi::c_char,b:*const std::ffi::c_char)->bool{
    if rev<=0||a.is_null()||b.is_null(){return false}
    let pair=(std::ffi::CStr::from_ptr(a).to_bytes_with_nul(),std::ffi::CStr::from_ptr(b).to_bytes_with_nul());
    let c=CACHE.lock().unwrap();c.rev==rev&&c.pairs.contains(&pair)
}
// Precaching can return before the clip is resident. Keep those rows in
// their original revision and spread loading over playback/paused frames.
#[derive(Default)]
struct Loading { rev:i32,next:u32,end:u32,frame:u64,retry:std::collections::VecDeque<(u64,u32)> }
impl Loading {
    fn begin(&mut self,rev:i32,n:usize){*self=Self{rev,end:n as u32,..Self::default()};}
    fn batch(&mut self,out:&mut [u32])->usize{
        self.frame+=1;
        for (j,index) in out.iter_mut().enumerate(){
            if self.next<self.end{*index=self.next;self.next+=1}
            else if self.retry.front().is_some_and(|v|v.0<=self.frame){*index=self.retry.pop_front().unwrap().1}
            else{return j}
        }out.len()
    }
    fn later(&mut self,rev:i32,i:u32){if self.rev==rev&&i<self.end{self.retry.push_back((self.frame+32,i));}}
}
static LOADING:std::sync::LazyLock<Mutex<Loading>>=std::sync::LazyLock::new(Default::default);
#[no_mangle]pub unsafe extern "C" fn CyclesDemoClipBatchV1(rev:i32,begin:bool,out:*mut u32,cap:usize)->usize{
    if out.is_null()||cap==0||rev<=0{return 0}
    let mut load=LOADING.lock().unwrap();
    if begin||load.rev!=rev{
        let c=CACHE.lock().unwrap();if c.rev!=rev{return 0}load.begin(rev,c.pairs.len());
    }
    load.batch(std::slice::from_raw_parts_mut(out,cap.min(8)))
}
#[no_mangle]pub extern "C" fn CyclesDemoClipLaterV1(rev:i32,row:u32){LOADING.lock().unwrap().later(rev,row);}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn late_clip_retries_once_per_backoff_and_never_leaks_into_next_bank(){
        let mut q=Loading::default();q.begin(1,14);let mut rows=[0;8];
        assert_eq!(q.batch(&mut rows),8);q.later(1,0);
        assert_eq!(q.batch(&mut rows),6);assert_eq!(&rows[..6],&[8,9,10,11,12,13]);
        for _ in 0..30{assert_eq!(q.batch(&mut rows),0)}
        assert_eq!(q.batch(&mut rows),1);assert_eq!(rows[0],0);
        q.later(1,0);q.begin(2,1);q.later(1,0);
        assert_eq!(q.batch(&mut rows),1);for _ in 0..64{assert_eq!(q.batch(&mut rows),0)}
    }
    #[test]fn simultaneous_overrides_restore_inheritance(){
        let mut p=DEFAULT;assert!(p.command("all / Critical Ops").is_none());p.command("all / CS2 2025").unwrap();
        let baseline=p.plan();assert!(baseline.len()>64);
        p.command("deagle / Original").unwrap();p.command("deagle / reload / mazafaka_strike").unwrap();
        p.command("ak47 / draw / Original").unwrap();
        let plan=p.plan();let has=|n:&str|plan.iter().any(|(a,_)|std::str::from_utf8(a).unwrap().contains(n));
        assert!(has("/reload_deagle."));assert!(!has("/draw_ak."));assert!(!has("/draw_deagle."));
        assert!(plan.iter().any(|(a,b)|a.ends_with(b"reload_deagle.vnmclip\0")&&b.starts_with(b"cycles/deagle/")));
        p.command("deagle / inherit").unwrap();p.command("deagle / reload / inherit").unwrap();p.command("ak47 / draw / inherit").unwrap();
        assert_eq!(p.plan(),baseline);
    }
}
