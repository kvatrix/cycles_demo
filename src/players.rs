use std::collections::HashMap;
#[path="agent_sockets.rs"]
mod agent_sockets;

pub const SLOTS: usize = 65;

// A model reset can restart animation on a demo-owned corpse. Defer even
// restores until respawn or seek; a missing roster entry says nothing about life.
#[no_mangle]
pub extern "C" fn CyclesDemoCosmeticWritableV1(pawn: bool, health: i32, life: u8) -> bool {
    !pawn || (health > 0 && life == 0)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Player {
    pub steam: u64,
    pub pawn: u32,
    pub weapon: u32,
    pub name: [u8; 64],
}
pub const EMPTY: Player = Player { steam: 0, pawn: 0, weapon: 0, name: [0; 64] };

#[derive(Clone, Copy, Eq, PartialEq)]
pub(crate) enum Identity {
    Steam(u64),
    Bot(usize, [u8; 64]),
}

pub struct Roster {
    pub(crate) ids: [Option<Identity>; SLOTS],
    pub rows: [Player; SLOTS],
}
impl Roster {
    pub const fn new() -> Self {
        Self { ids: [None; SLOTS], rows: [EMPTY; SLOTS] }
    }
    pub fn update(&mut self, rows: &[Player; SLOTS]) -> [u32; SLOTS] {
        self.rows = [EMPTY; SLOTS];
        let mut slots = [0; SLOTS];
        for (native, player) in rows.iter().enumerate().skip(1) {
            if player.name[0] == 0 { continue; }
            let id = if player.steam == 0 { Identity::Bot(native, player.name) } else { Identity::Steam(player.steam) };
            let slot = self.ids.iter().position(|x| *x == Some(id))
                .or_else(|| self.ids[native].is_none().then_some(native))
                .or_else(|| (1..SLOTS).find(|&i| self.ids[i].is_none()));
            if let Some(slot) = slot {
                self.ids[slot] = Some(id);
                self.rows[slot] = *player;
                slots[native] = slot as u32;
            }
        }
        slots
    }
}

#[derive(Default)]
pub struct Models {
    owned: HashMap<(u32, usize), Lease>,
}
struct Lease { original: String, applied: String }
#[derive(Default)]
pub struct KnifeClasses{
    owned:HashMap<(u32,usize),((u16,u32),(u16,u32))>,
    animated:HashMap<(u32,usize),bool>,
}
impl KnifeClasses{
    pub fn choose(&mut self,key:(u32,usize),current:(u16,u32),wanted:Option<(u16,u32)>)->Option<(u16,u32)>{
        if let Some(want)=wanted{
            if want==current{return None}
            let before=self.owned.get(&key).filter(|x|x.1==current).map_or(current,|x|x.0);
            self.owned.insert(key,(before,want));Some(want)
        }else{self.owned.remove(&key).filter(|x|x.1==current).map(|x|x.0)}
    }
    pub fn present(&mut self,key:(u32,usize),current:(u16,u32),wanted:Option<(u16,u32)>,animated:bool)->Option<(u16,u32)>{
        let switched=if wanted.is_some(){self.animated.insert(key,animated)!=Some(animated)}else{self.animated.remove(&key);false};
        self.choose(key,current,wanted).or_else(||if switched{wanted}else{None})
    }
    pub fn keys(&self)->impl Iterator<Item=(u32,usize)>+'_ {self.owned.keys().copied()}
    pub fn contains(&self,key:(u32,usize))->bool{self.owned.contains_key(&key)}
    pub fn forget(&mut self,key:(u32,usize)){self.owned.remove(&key);self.animated.remove(&key);}
}
pub fn subclass_token(def:u16)->u32{
    const M:u32=0x5bd1e995;
    let digits=def.to_string();let bytes=digits.as_bytes();
    let mut hash=0x31415926^(bytes.len() as u32);
    let mut words=bytes.chunks_exact(4);
    for word in &mut words{
        let mut k=u32::from_le_bytes(word.try_into().unwrap()).wrapping_mul(M);
        k=(k^(k>>24)).wrapping_mul(M);hash=hash.wrapping_mul(M)^k;
    }
    let tail=words.remainder();
    if !tail.is_empty(){
        for (i,b) in tail.iter().enumerate(){hash^=(*b as u32)<<(8*i);}
        hash=hash.wrapping_mul(M);
    }
    hash^=hash>>13;hash=hash.wrapping_mul(M);hash^(hash>>15)
}
impl Models {
    pub fn apply_for_kind(&mut self, entity:(u32,usize), current:&str, want:Option<&str>, kind:u32)->Option<String>{
        let variant=if kind==1 {
            want.and_then(|selected|agent_sockets::resolve(self.original(entity,current),selected))
        }else{None};
        self.apply(entity,current,variant.as_deref().or(want))
    }
    pub fn original<'a>(&'a self, entity: (u32, usize), current: &'a str) -> &'a str {
        self.owned.get(&entity).filter(|x| x.applied == current).map_or(current, |x| &x.original)
    }
    pub fn apply(&mut self, entity: (u32, usize), current: &str, want: Option<&str>) -> Option<String> {
        if let Some(want) = want.filter(|&want| want != current) {
            let original = self.original(entity, current).to_owned();
            self.owned.insert(entity, Lease { original, applied: want.to_owned() });
            Some(want.to_owned())
        } else if want.is_none() {
            self.owned.remove(&entity).filter(|x| x.applied == current).map(|x| x.original)
        } else {
            None
        }
    }
    pub fn keys(&self) -> impl Iterator<Item = (u32, usize)> + '_ { self.owned.keys().copied() }
    pub fn forget(&mut self, entity: (u32, usize)) { self.owned.remove(&entity); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_and_glove_restore_wait_for_both_live_fields(){
        let allowed=CyclesDemoCosmeticWritableV1;
        assert!(allowed(false,0,0));
        assert!(!allowed(true,0,0));
        assert!(!allowed(true,100,1));
        assert!(!allowed(true,-1,2));
        assert!(allowed(true,100,0));
    }
    fn player(steam: u64, pawn: u32, name: u8) -> Player {
        let mut p = EMPTY; p.steam = steam; p.pawn = pawn; p.name[0] = name; p
    }
    #[test]
    fn network_model_reset_is_repaired_on_every_render_frame(){
        let mut models=Models::default();let e=(42,100);
        for _ in 0..20{
            assert_eq!(models.apply(e,"stock",Some("custom")).as_deref(),Some("custom"));
            assert!(models.apply(e,"custom",Some("custom")).is_none());
        }
        assert_eq!(models.apply(e,"custom",None).as_deref(),Some("stock"));
    }
    #[test]
    fn seek_keeps_identity_across_slot_and_pawn_rebuild() {
        let mut r = Roster::new();
        let mut rows = [EMPTY; SLOTS]; rows[4] = player(123, 400, b'A'); rows[5] = player(0, 500, b'B');
        assert_eq!(r.update(&rows)[4], 4);
        r.update(&[EMPTY; SLOTS]);
        rows[4] = player(456, 420, b'A'); rows[9] = player(123, 900, b'C');
        let slots = r.update(&rows);
        assert_eq!(slots[9], 4); assert_eq!(slots[5], 5); assert_ne!(slots[4], 4);
    }
    #[test]
    fn bots_with_the_same_name_keep_separate_slots() {
        let mut r = Roster::new();
        let mut rows = [EMPTY; SLOTS]; rows[3] = player(0, 30, b'A'); rows[4] = player(0, 40, b'A');
        assert_eq!(&r.update(&rows)[3..5], &[3,4]);
        r.update(&[EMPTY; SLOTS]);
        rows[3].pawn = 31; rows[4].pawn = 41;
        assert_eq!(&r.update(&rows)[3..5], &[3,4]);
    }
    #[test]
    fn latest_demo_model_survives_seek_and_reset() {
        let mut models = Models::default(); let e = (420, 10);
        assert_eq!(models.apply(e, "stock", Some("custom")).as_deref(), Some("custom"));
        assert_eq!(models.apply(e, "custom", Some("legacy")).as_deref(), Some("legacy"));
        assert_eq!(models.apply(e, "stock2", Some("legacy")).as_deref(), Some("legacy"));
        assert_eq!(models.apply(e, "legacy", None).as_deref(), Some("stock2"));
        assert_eq!(models.apply((421, 10), "custom", None), None);
    }
    #[test]
    fn knife_class_restores_owned_value_but_not_an_engine_change(){
        let mut k=KnifeClasses::default();let id=(42,20);let stock=(42,subclass_token(42));let custom=(507,subclass_token(507));
        assert_eq!(k.choose(id,stock,Some(custom)),Some(custom));
        assert_eq!(k.choose(id,custom,None),Some(stock));
        k.choose(id,stock,Some(custom));
        assert_eq!(k.choose(id,(59,subclass_token(59)),None),None);
    }
    #[test]fn world_keeps_the_paint_definition_and_camera_cuts_refresh_the_graph(){
        let mut k=KnifeClasses::default();let id=(42,20);let stock=(42,subclass_token(42));let custom=(507,stock.1);
        assert_eq!(k.present(id,stock,Some(custom),false),Some(custom));
        assert_eq!(k.present(id,custom,Some(custom),false),None);
        assert_eq!(k.present(id,custom,Some(custom),true),Some(custom));
        assert_eq!(k.present(id,custom,Some(custom),true),None);
        assert_eq!(k.present(id,custom,Some(custom),false),Some(custom));
        assert_eq!(k.present(id,custom,None,false),Some(stock));
    }
}
