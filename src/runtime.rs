//! The editor owns its runtime, independently of HLAE's version or exports.
use std::{ffi::{c_void,c_char,CStr},sync::atomic::{AtomicBool,AtomicU32,Ordering::*},time::Duration};
use std::{os::windows::ffi::{OsStrExt,OsStringExt},path::PathBuf,sync::OnceLock};
static LIVE:AtomicBool=AtomicBool::new(false);
static STATUS:AtomicU32=AtomicU32::new(0);
extern "C"{
    fn demo_runtime_install(module:*mut c_void)->u32;
    fn demo_runtime_stop()->bool;
    fn demo_runtime_release(module:*mut c_void);
    fn demo_runtime_thread(module:*mut c_void)->bool;
}
#[no_mangle]
pub unsafe extern "system" fn DllMain(module:*mut c_void,reason:u32,_reserved:*mut c_void)->i32{
    if reason==1 {return demo_runtime_thread(module) as i32}
    1
}
#[no_mangle]
pub unsafe extern "C" fn cycles_runtime_main(module:*mut c_void){
    if let Some(dir)=asset_root(){
        super::death_pack::load(&dir.join("editor/ragdoll/ragdoll_animations.mvmanim"));
    }
    LIVE.store(true,Release);
    loop{
        let status=demo_runtime_install(module);STATUS.store(status,Release);
        if super::UNLOAD.load(Acquire){
            if demo_runtime_stop(){break;}
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    LIVE.store(false,Release);demo_runtime_release(module);
}
pub(crate) fn asset_root()->Option<&'static PathBuf>{
    static PATH:OnceLock<Option<PathBuf>>=OnceLock::new();
    PATH.get_or_init(||{
        let exe=std::env::current_exe().ok()?;
        if cfg!(offline_ui){return Some(exe.parent()?.join("assets"))}
        // Steam's x64 executable is game/bin/win64/cs2.exe, even when
        // the launcher and editor DLL live on another drive.
        let win64=exe.parent()?;
        let bin=win64.parent()?;
        if !exe.file_name()?.eq_ignore_ascii_case("cs2.exe")
            || !win64.file_name()?.eq_ignore_ascii_case("win64")
            || !bin.file_name()?.eq_ignore_ascii_case("bin"){return None}
        Some(bin.parent()?.join("csgo").join("assets"))
    }).as_ref()
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoAssetPathV1(relative:*const u16,out:*mut u16,capacity:usize)->bool{
    if relative.is_null() || out.is_null() || capacity==0{return false}
    let Some(root)=asset_root()else{return false};
    let len=(0..512).find(|&i|*relative.add(i)==0);
    let Some(len)=len else{return false};
    let part=std::ffi::OsString::from_wide(std::slice::from_raw_parts(relative,len));
    let path=root.join(part);
    for (i,unit) in path.as_os_str().encode_wide().chain([0]).enumerate(){
        if i==capacity{return false}
        out.add(i).write(unit);
    }
    true
}
pub fn status()->u32{STATUS.load(Acquire)}
#[no_mangle]pub extern "C" fn CyclesDemoRuntimeStatusV1()->u32{status()}
#[no_mangle]pub unsafe extern "C" fn CyclesDemoLineV1(line:*const c_char,out:*mut u8,cap:u32)->i32{
    if line.is_null(){return 0}
    let bytes=CStr::from_ptr(line).to_bytes();let split=bytes.iter().position(u8::is_ascii_whitespace).unwrap_or(bytes.len());
    let (op,arg)=bytes.split_at(split);
    let arg=arg.trim_ascii();
    let arg=if arg.len()>=2&&arg[0]==b'"'&&arg[arg.len()-1]==b'"'{&arg[1..arg.len()-1]}else{arg};
    let (Ok(op),Ok(arg))=(std::ffi::CString::new(op),std::ffi::CString::new(arg))else{return 0};
    super::CineStageControlV1(op.as_ptr(),arg.as_ptr(),out,cap)
}
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoScanV1(base:*const u8,size:usize,pattern:*const c_char)->usize{
    if base.is_null()||pattern.is_null()||size>1024*1024*1024{return 0}
    let Ok(pattern)=CStr::from_ptr(pattern).to_str()else{return 0};
    let wanted:Option<Vec<Option<u8>>>=pattern.split_ascii_whitespace().map(|b|if b=="?"||b=="??"{Some(None)}else{u8::from_str_radix(b,16).ok().map(Some)}).collect();
    let Some(wanted)=wanted.filter(|w|!w.is_empty())else{return 0};
    let bytes=std::slice::from_raw_parts(base,size);
    let mut found=None;
    for (i,window) in bytes.windows(wanted.len()).enumerate(){
        if window.iter().zip(&wanted).all(|(&b,w)|w.is_none_or(|w|b==w)){
            if found.is_some(){return 0}
            found=Some(base as usize+i);
        }
    }
    found.unwrap_or(0)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn pattern_requires_one_unambiguous_match(){
        let bytes=[0x48,0x11,0x89,0x48,0x22,0x89];
        unsafe{
            assert_eq!(CyclesDemoScanV1(bytes.as_ptr(),bytes.len(),c"48 ?? 89".as_ptr()),0);
            assert_eq!(CyclesDemoScanV1(bytes.as_ptr(),bytes.len(),c"48 22 89".as_ptr()),bytes.as_ptr() as usize+3);
            assert_eq!(CyclesDemoScanV1(bytes.as_ptr(),bytes.len(),c"broken".as_ptr()),0);
        }
    }
    #[test]fn repeated_rip_references_must_agree_on_one_global(){
        let mut bytes=[0x48,0x8b,0x0d,13,0,0,0,0x48,0x8b,0x0d,6,0,0,0];
        unsafe{
            assert_eq!(CyclesDemoScanRipV1(bytes.as_ptr(),bytes.len(),c"48 8b 0d ?? ?? ?? ??".as_ptr()),bytes.as_ptr() as usize+20);
            bytes[10]=7;
            assert_eq!(CyclesDemoScanRipV1(bytes.as_ptr(),bytes.len(),c"48 8b 0d ?? ?? ?? ??".as_ptr()),0);
        }
    }
}
// Several spawn sites may reference the same manager. Accept agreement on the
// RIP target, never an arbitrary first match among different globals.
#[no_mangle]pub unsafe extern "C" fn CyclesDemoScanRipV1(base:*const u8,size:usize,pattern:*const c_char)->usize{
    if base.is_null()||pattern.is_null()||size>1024*1024*1024{return 0}
    let Ok(pattern)=CStr::from_ptr(pattern).to_str()else{return 0};
    let wanted:Option<Vec<Option<u8>>>=pattern.split_ascii_whitespace().map(|b|if b=="?"||b=="??"{Some(None)}else{u8::from_str_radix(b,16).ok().map(Some)}).collect();
    let Some(wanted)=wanted.filter(|w|w.len()>=7)else{return 0};
    let mut found=None;
    for(i,w)in std::slice::from_raw_parts(base,size).windows(wanted.len()).enumerate(){
        if !w.iter().zip(&wanted).all(|(&b,v)|v.is_none_or(|v|v==b)){continue}
        let target=(base as usize+i+7).wrapping_add_signed(i32::from_le_bytes(w[3..7].try_into().unwrap()) as isize);
        if found.is_some_and(|v|v!=target){return 0}found=Some(target);
    }found.unwrap_or(0)
}
