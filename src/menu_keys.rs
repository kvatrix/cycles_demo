use std::{path::PathBuf, sync::{LazyLock,Mutex}};

type Chord = [u8;4];
const DEFAULT: [Chord;2] = [[0x2d,0,0,0],[0x11,0x12,0,0]];
struct Keys {
    bindings:[Chord;2], down:[bool;256], capture:Option<usize>, longest:Chord,
    fired:bool, save_status:i32,
}
impl Keys {
    fn new(bindings:[Chord;2])->Self{
        Self{bindings,down:[false;256],capture:None,longest:[0;4],fired:false,save_status:0}
    }
    fn reset_input(&mut self){
        self.down=[false;256];self.capture=None;self.longest=[0;4];self.fired=false;
    }
    fn event(&mut self,key:u8,down:bool)->i32{
        if key<8 { return 0; }
        self.down[key as usize]=down;
        if let Some(i)=self.capture{
            let mut current=[0;4];let mut n=0;
            for (vk,_) in self.down.iter().enumerate().filter(|(_,down)|**down).take(4){
                current[n]=vk as u8;n+=1;
            }
            if n>self.longest.iter().filter(|&&k|k!=0).count(){self.longest=current;}
            if n==0&&self.longest[0]!=0 {
                let one=self.longest[1]==0;
                if !(one&&self.longest[0]==0x1b) {
                    let bind=if one&&self.longest[0]==0x08{[0;4]}else{self.longest};
                    if bind[0]!=0||self.bindings[1-i][0]!=0 {self.bindings[i]=bind;self.save_status=0;}
                }
                self.capture=None;self.longest=[0;4];self.fired=false;
            }
            return 1;
        }
        let matched=self.bindings.iter().any(|chord|chord[0]!=0&&chord.iter().filter(|&&vk|vk!=0).all(|&vk|self.down[vk as usize]));
        let toggle=matched&&!self.fired;
        self.fired=matched;
        if toggle{2}else if matched{1}else{0}
    }
}
fn path()->Option<PathBuf>{Some(PathBuf::from(std::env::var_os("APPDATA")?).join("cycles_demo").join("menu.keys"))}
fn read_bindings()->[Chord;2]{
    let Some(data)=path().and_then(|path|std::fs::read(path).ok())else{return DEFAULT};
    if data.len()!=12||data[..4]!=*b"CDK1"{return DEFAULT}
    let a:Chord=data[4..8].try_into().unwrap();let b:Chord=data[8..12].try_into().unwrap();
    let valid=|c:Chord|c.into_iter().skip_while(|&k|k>=8).all(|k|k==0);
    if (a[0]!=0||b[0]!=0)&&valid(a)&&valid(b){[a,b]}else{DEFAULT}
}
static KEYS:LazyLock<Mutex<Keys>>=LazyLock::new(||Mutex::new(Keys::new(read_bindings())));
#[no_mangle]pub extern "C" fn CyclesDemoKeyEventV1(key:u32,down:bool)->i32{
    let mut keys=KEYS.lock().unwrap_or_else(|e|e.into_inner());
    if key==0{keys.reset_input();return 0}
    let key=match key {0xa0|0xa1=>0x10,0xa2|0xa3=>0x11,0xa4|0xa5=>0x12,k=>k};
    u8::try_from(key).ok().map_or(0,|key|keys.event(key,down))
}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoMenuKeysV1(out:&mut [Chord;2],state:&mut i32)->i32{
    let keys=KEYS.lock().unwrap_or_else(|e|e.into_inner());*out=keys.bindings;*state=keys.save_status;
    keys.capture.map_or(-1,|i|i as i32)
}
#[no_mangle]pub extern "C" fn CyclesDemoCaptureKeyV1(index:i32){
    let mut keys=KEYS.lock().unwrap_or_else(|e|e.into_inner());keys.reset_input();
    if (0..2).contains(&index){keys.capture=Some(index as usize);}
}
#[no_mangle]pub extern "C" fn CyclesDemoResetMenuKeysV1(){
    let mut keys=KEYS.lock().unwrap_or_else(|e|e.into_inner());*keys=Keys::new(DEFAULT);
}
#[no_mangle]pub extern "C" fn CyclesDemoSaveMenuKeysV1(){
    let mut keys=KEYS.lock().unwrap_or_else(|e|e.into_inner());let mut bytes=Vec::from(*b"CDK1");
    for chord in keys.bindings{bytes.extend(chord);}
    let saved=path().and_then(|p|{
        std::fs::create_dir_all(p.parent()?).ok()?;
        let tmp=p.with_extension("pending");std::fs::write(&tmp,&bytes).ok()?;
        std::fs::rename(tmp,p).ok()
    }).is_some();
    keys.save_status=if saved{1}else{-1};
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn chord_commits_on_release_and_toggles_once(){
        let mut k=Keys::new(DEFAULT);k.capture=Some(0);k.event(17,true);k.event(0x78,true);k.event(17,false);k.event(0x78,false);
        assert_eq!(k.bindings[0],[17,0x78,0,0]);assert_eq!(k.event(17,true),0);
        assert_eq!(k.event(0x78,true),2);assert_eq!(k.event(0x78,true),1);
    }
    #[test]fn escape_cancels_and_last_binding_cannot_be_cleared(){
        let mut k=Keys::new([[0x2d,0,0,0],[0;4]]);
        for vk in [8,27]{k.capture=Some(0);k.event(vk,true);k.event(vk,false);assert_eq!(k.bindings[0][0],0x2d);}
    }
}
