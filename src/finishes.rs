//! One assignment per player identity and recorded/selected model. A catalog
//! row is a value, never a bit position. Zero inherits the all-players row.
use super::{FINISH_MODELS,FINISH_MODEL_ID,RECIPES,SLOTS};
include!(concat!(env!("OUT_DIR"),"/econ_kits.rs"));
#[derive(Copy,Clone,Debug,PartialEq)]
pub struct EconPaint{pub kit:u32,pub seed:u16,pub wear:f32,pub legacy:bool}
#[repr(C)]
#[derive(Default,Copy,Clone,PartialEq)]
pub struct Entry{pub id:u16,pub seed:u16,pub wear:f32}
impl Entry{
    pub fn econ(self)->Option<EconPaint>{
        if self.id>=super::glove::PAINT_BASE{return super::glove::econ(self)}
        let i=usize::from(self.id).checked_sub(1)?;
        let &(kit,legacy)=ECON_KITS.get(i)?;
        let (_,lo,hi,_)=RECIPES[i];
        (self.seed<=1000&&(lo..=hi).contains(&self.wear))
            .then_some(EconPaint{kit,seed:self.seed,wear:self.wear,legacy})
    }
    pub const EMPTY:Self=Self{id:0,seed:0,wear:0.};
    pub fn preset(kit:usize)->Self{let (_,lo,hi,_)=RECIPES[kit];Self{id:kit as u16+1,seed:0,wear:0.05f32.clamp(lo,hi)}}
    pub fn packaged(self)->bool{self.id>0&&usize::from(self.id)<=super::PACKAGED&&self==Self::preset(self.id as usize-1)}
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn econ_ids_do_not_depend_on_the_menu_row(){
        for (name,id,legacy) in [("aa_fade",38,false),("aq_oiled",44,true),("aa_flames",37,false),("cu_deagle_replica",945,true)]{
            for (i,_) in RECIPES.iter().enumerate().filter(|(_,r)|r.0==name){
                let mut e=Entry::preset(i);e.seed=661;
                assert_eq!(e.econ(),Some(EconPaint{kit:id,seed:661,wear:e.wear,legacy}));
            }
            assert!(RECIPES.iter().any(|r|r.0==name));
        }
        assert!(Entry::EMPTY.econ().is_none());
        assert!(Entry{wear:f32::NAN,..Entry::preset(0)}.econ().is_none());
    }
}
pub type Row=[Entry;FINISH_MODELS.len()];
#[repr(transparent)]
#[derive(Copy,Clone,PartialEq)]
pub struct Assignments(pub [Row;SLOTS]);
impl Assignments{
    pub const EMPTY:Self=Self([[Entry::EMPTY;FINISH_MODELS.len()];SLOTS]);
    pub fn set(&mut self,slot:usize,kit:usize){self.0[slot][FINISH_MODEL_ID[kit]]=Entry::preset(kit);}
    pub fn entry(&self,slot:usize,m:usize)->Entry{
        self.0.get(slot).map(|r|r[m]).filter(|e|e.id!=0).unwrap_or(self.0[0][m])
    }
    pub fn by_model(&self,slot:usize,m:usize)->Option<usize>{
        usize::from(self.entry(slot,m).id).checked_sub(1)
    }
    pub fn for_path(&self,slot:usize,p:&str)->Option<usize>{
        self.by_model(slot,FINISH_MODELS.iter().position(|v|*v==p)?)
    }
    pub fn count(&self,slot:usize)->usize{self.0.get(slot).map_or(0,|r|r.iter().filter(|v|v.id!=0).count())}
}
