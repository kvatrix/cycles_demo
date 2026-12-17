//! Final render masks, committed after native animation without resetting bones.
use std::{collections::HashMap,sync::{LazyLock,Mutex}};
#[repr(C)]#[derive(Clone,Copy)]pub struct Row{handle:u32,ptr:usize,mask:u64}
static MASKS:LazyLock<Mutex<HashMap<(u32,usize),u64>>>=LazyLock::new(Default::default);
#[no_mangle]pub extern "C" fn CyclesDemoGeometryBeginV1(){MASKS.lock().unwrap().clear();}
#[no_mangle]pub extern "C" fn CyclesDemoGeometryRecordV1(h:u32,p:usize,mask:u64){MASKS.lock().unwrap().insert((h,p),mask);}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoGeometryRowsV1(out:*mut Row,cap:usize)->usize{
    if out.is_null(){return 0}let m=MASKS.lock().unwrap();
    for(i,(&(handle,ptr),&mask))in m.iter().take(cap).enumerate(){*out.add(i)=Row{handle,ptr,mask};}
    m.len().min(cap)
}
