//! Recorded attachment indices on the selected world rig. Stock files are
//! read-only. Only a requested (layout, agent, handset kind) is materialized.
use std::{
    collections::HashMap, ffi::c_void, fs,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf}, sync::{LazyLock, Mutex, OnceLock},
};

struct Model {
    name: &'static str, profile: u8, arc: u32, offset: u64, size: usize,
    crc: [u32; 3], start: usize, packed: usize, length: usize,
}
const MODELS: &[Model] = include!("assets/agent_sockets/catalog.inc");
const PATCHES: &[u8] = include_bytes!("assets/agent_sockets/patches.bin");
const HANDS: &str = "models/cycles_demo/handsets/";
const PREFIX: [&str; 3] = [
    "models/cycles_demo/sockets/v1/",
    "models/cycles_demo/handsets/sockets/v1/",
    "models/cycles_demo/handsets/legacy/sockets/v1/",
];

fn identify(path: &str) -> Option<(&'static Model, usize)> {
    let path = path.strip_suffix("_c").unwrap_or(path);
    if let Some(rest) = path.strip_prefix(HANDS) {
        let (file, kind) = rest.strip_prefix("legacy/").map_or((rest,1), |file| (file,2));
        return MODELS.iter().find(|m| m.name.rsplit('/').next()==Some(file)).map(|m| (m,kind));
    }
    let (prefix, rest) = path.split_once('/')?;
    if !matches!(prefix, "agents"|"characters") { return None }
    MODELS.iter().find(|m| m.name.strip_prefix("agents/")==Some(rest)).map(|m| (m,0))
}

fn crc32(bytes: &[u8]) -> u32 {
    static TABLE: LazyLock<[u32; 256]> = LazyLock::new(|| std::array::from_fn(|i| {
        (0..8).fold(i as u32, |v,_| (v >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(v & 1)))
    }));
    !bytes.iter().fold(!0u32, |v,&b| (v>>8)^TABLE[(v as u8 ^ b) as usize])
}

#[link(name="cabinet")]
extern "system" {
    fn CreateDecompressor(algorithm:u32, alloc:*const c_void, handle:*mut *mut c_void)->i32;
    fn Decompress(handle:*mut c_void, src:*const u8, n:usize, out:*mut u8, cap:usize, len:*mut usize)->i32;
    fn CloseDecompressor(handle:*mut c_void)->i32;
}
fn unpack(m:&Model)->Option<Vec<u8>> {
    let src=PATCHES.get(m.start..m.start+m.packed)?;
    let mut dst=vec![0;m.length];
    let mut handle=std::ptr::null_mut();
    let mut n=0;
    unsafe {
        // Windows Compression API, LZMS. One independent frame per selected rig.
        if CreateDecompressor(5,std::ptr::null(),&mut handle)==0 {return None}
        let ok=Decompress(handle,src.as_ptr(),src.len(),dst.as_mut_ptr(),dst.len(),&mut n);
        CloseDecompressor(handle);
        (ok!=0 && n==dst.len()).then_some(dst)
    }
}
fn word(b:&[u8],pos:usize)->Option<usize> {
    Some(u32::from_le_bytes(b.get(pos..pos+4)?.try_into().ok()?) as usize)
}
fn put(b:&mut [u8],pos:usize,value:usize)->Option<()> {
    b.get_mut(pos..pos+4)?.copy_from_slice(&u32::try_from(value).ok()?.to_le_bytes());
    Some(())
}
fn assemble(mut b:Vec<u8>, mut patches:&[u8], profile:u8, kind:usize)->Option<Vec<u8>> {
    let declared=word(&b,0)?;
    let table=8+word(&b,8)?;
    let count=word(&b,12)?;
    if declared>b.len() || table+12*count>declared {return None}
    let tail=b.split_off(declared);
    let (mut data,mut meshes)=(0,0);
    while !patches.is_empty() {
        let len=word(patches,4)?;
        let (row,rest)=patches.split_at_checked(8+len)?;
        patches=rest;
        if row[0]!=profile || (row[1]!=3 && row[1] as usize!=kind) {continue}
        let index=u16::from_le_bytes([row[2],row[3]]) as usize;
        if index>=count {return None}
        let header=table+12*index;
        match (&b[header..header+4],row[1]) {
            (b"MDAT",3)=>meshes+=1,
            (b"DATA",0..=2)=>data+=1,
            _=>return None,
        }
        let start=(b.len()+15)&!15;
        b.resize(start,0);
        put(&mut b,header+4,start-header-4)?;
        put(&mut b,header+8,len)?;
        b.extend_from_slice(&row[8..]);
    }
    if data!=1 || meshes==0 {return None}
    let n=b.len();
    put(&mut b,0,n)?;
    b.extend(tail);
    Some(b)
}

fn stock(game:&Path,m:&Model)->Option<Vec<u8>> {
    let mut f=fs::File::open(game.join(format!("pak01_{:03}.vpk",m.arc))).ok()?;
    f.seek(SeekFrom::Start(m.offset)).ok()?;
    let mut bytes=vec![0;m.size];
    f.read_exact(&mut bytes).ok()?;
    (crc32(&bytes)==m.crc[0]).then_some(bytes)
}
fn input(game:&Path,assets:&Path,m:&Model,kind:usize)->Option<Vec<u8>> {
    if kind==0 {return stock(game,m)}
    let file=m.name.rsplit('/').next()?;
    let dir=if kind==2 {"legacy/"}else{""};
    let bytes=fs::read(assets.join(format!("{HANDS}{dir}{file}_c"))).ok()?;
    (crc32(&bytes)==m.crc[kind]).then_some(bytes)
}

fn publish(assets:&Path,alias:&str,bytes:&[u8])->Option<()> {
    let dst=assets.join(format!("{alias}_c"));
    // Refuse redirected subdirectories before creating anything below them.
    let mut path=assets.to_owned();
    for part in alias.rsplit_once('/')?.0.split('/') {
        path.push(part);
        if !path.exists() {fs::create_dir(&path).ok()?}
        if !path.canonicalize().ok()?.starts_with(assets) {return None}
    }
    if dst.exists() {return (fs::read(dst).ok()?==bytes).then_some(())}
    let tmp=dst.with_extension(format!("tmp-{}",std::process::id()));
    let mut file=fs::OpenOptions::new().create_new(true).write(true).open(&tmp).ok()?;
    let ok=file.write_all(bytes).is_ok();
    drop(file);
    let published=ok && (fs::hard_link(&tmp,&dst).is_ok() || fs::read(&dst).is_ok_and(|b|b==bytes));
    let _=fs::remove_file(tmp);
    published.then_some(())
}

struct Roots { game:PathBuf, assets:PathBuf }
fn roots()->Option<Roots> {
    let root=crate::runtime::asset_root()?;
    let game=root.parent()?.canonicalize().ok()?;
    let assets=root.canonicalize().ok()?;
    // Install-generated aliases stay strictly inside the dedicated asset tree.
    if assets!=game.join("assets"){return None}
    Some(Roots{game,assets})
}

#[derive(Default)]
struct Cache {
    verified:HashMap<&'static str,bool>,
    variants:HashMap<(u8,&'static str,usize),Option<String>>,
}
impl Cache {
    fn prepare(&mut self,dirs:&Roots,source:&Model,target:&Model,kind:usize)->Option<String>{
        if !*self.verified.entry(source.name).or_insert_with(||stock(&dirs.game,source).is_some()) {return None}
        let key=(source.profile,target.name,kind);
        self.variants.entry(key).or_insert_with(||{
            let base=input(&dirs.game,&dirs.assets,target,kind)?;
            let bytes=assemble(base,&unpack(target)?,source.profile,kind)?;
            let alias=format!("{}{}/{}",PREFIX[kind],source.profile,target.name.rsplit('/').next()?);
            publish(&dirs.assets,&alias,&bytes)?;
            Some(alias)
        }).clone()
    }
}

/// None means no layout change. A known mismatch with missing/obsolete assets
/// retains the recorded model rather than attaching equipment to the wrong bones.
pub fn resolve(original:&str,selected:&str)->Option<String>{
    static DIRS:OnceLock<Option<Roots>>=OnceLock::new();
    static CACHE:LazyLock<Mutex<Cache>>=LazyLock::new(Default::default);
    let (source,_)=identify(original)?;
    let (target,kind)=identify(selected)?;
    if source.profile==target.profile {return None}
    let result=DIRS.get_or_init(roots).as_ref().and_then(|dirs|{
        CACHE.lock().ok()?.prepare(dirs,source,target,kind)
    });
    Some(result.unwrap_or_else(||original.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stock_and_handset_share_identity_not_asset_path(){
        let stock="agents/models/tm_phoenix/tm_phoenix.vmdl";
        let hands="models/cycles_demo/handsets/tm_phoenix.vmdl";
        let (a,_)=identify(stock).unwrap();
        let (b,k)=identify(hands).unwrap();
        assert_eq!((a.name,1),(b.name,k));
        assert_eq!(identify("characters/models/tm_phoenix/tm_phoenix.vmdl_c").unwrap().0.name,a.name);
        assert_eq!(resolve(stock,hands),None);
        assert!(identify("models/cycles_demo/handsets/../tm_phoenix.vmdl").is_none());
        assert!(identify("unknown/models/tm_phoenix/tm_phoenix.vmdl").is_none());
    }
    #[test]
    fn pack_is_complete_and_profile_specific(){
        for m in MODELS {
            let bytes=unpack(m).unwrap();
            for profile in 0..7 {
                let mut patches=bytes.as_slice();
                let mut found=[0;4];
                while !patches.is_empty(){
                    let len=word(patches,4).unwrap();
                    if patches[0]==profile {
                        found[patches[1] as usize]+=1;
                    }
                    patches=&patches[8+len..];
                }
                if profile==m.profile {assert_eq!(found,[0;4]);continue}
                assert_eq!(&found[..3],&[1,1,usize::from(m.crc[2]!=0)]);
                assert!(found[3]>0);
            }
        }
    }
    #[test]
    fn editor_cache_reuses_identical_files_and_never_replaces_foreign_data(){
        let root=Path::new("target").join(format!("socket-cache-test-{}",std::process::id()));
        fs::create_dir(&root).unwrap();
        let assets=root.canonicalize().unwrap();
        let alias="models/cycles_demo/handsets/sockets/v1/0/test.vmdl";
        assert_eq!(publish(&assets,alias,b"first"),Some(()));
        assert_eq!(publish(&assets,alias,b"first"),Some(()));
        assert_eq!(publish(&assets,alias,b"other"),None);
        assert_eq!(fs::read(assets.join(format!("{alias}_c"))).unwrap(),b"first");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    #[ignore="requires CYCLES_TEST_AGENT_GAME and dist/assets"]
    fn stock_and_handsets_all_profiles(){
        let game=PathBuf::from(std::env::var_os("CYCLES_TEST_AGENT_GAME").unwrap());
        let assets=Path::new("dist/assets").canonicalize().unwrap();
        let mut count=0;
        for m in MODELS {
            let patches=unpack(m).unwrap();
            for kind in 0..3 {
                if m.crc[kind]==0 {continue}
                let base=input(&game,&assets,m,kind).unwrap();
                let table=8+word(&base,8).unwrap();
                let blocks=word(&base,12).unwrap();
                for profile in 0..7 {
                    if profile==m.profile {continue}
                    let out=assemble(base.clone(),&patches,profile,kind).unwrap();
                    let alias=format!("{}{}/{}",PREFIX[kind],profile,m.name.rsplit('/').next().unwrap());
                    let mut changed=0;
                    for i in 0..blocks {
                        let h=table+i*12;
                        if out[h..h+12]==base[h..h+12] {continue}
                        let p=h+4+word(&out,h+4).unwrap();
                        let data=&out[p..p+word(&out,h+8).unwrap()];
                        match &out[h..h+4] {
                            b"DATA"=>assert!(data.windows(alias.len()).any(|s|s==alias.as_bytes())),
                            b"MDAT"=>changed+=1,
                            _=>panic!("unexpected block"),
                        }
                    }
                    assert!(changed>0);
                    assert_eq!(&out[word(&out,0).unwrap()..],&base[word(&base,0).unwrap()..]);
                    count+=1;
                }
            }
        }
        assert_eq!(count,996);
    }
}
