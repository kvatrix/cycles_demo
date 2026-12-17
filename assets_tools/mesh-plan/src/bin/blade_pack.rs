use std::{collections::BTreeMap,env,fs,io,path::{Path,PathBuf}};
fn crc32(data:&[u8])->u32{
    let mut crc=!0u32;
    for &v in data{crc^=u32::from(v);for _ in 0..8{crc=(crc>>1)^((0u32.wrapping_sub(crc&1))&0xedb88320)}}
    !crc
}
fn main()->io::Result<()>{
    let root=PathBuf::from(env::args_os().nth(1).expect("world group root"));
    let out=PathBuf::from(env::args_os().nth(2).expect("output VPK"));
    let mut rows=BTreeMap::new();
    let mut todo=vec![root.join("weapons")];
    while let Some(dir)=todo.pop(){for f in fs::read_dir(dir)?{
        let p=f?.path();if p.is_dir(){todo.push(p);continue}
        if p.extension()!=Some("vmdl_c".as_ref()){continue}
        let folder=p.parent().unwrap().strip_prefix(&root).unwrap().to_str().unwrap().replace('\\',"/");
        rows.entry(folder).or_insert_with(BTreeMap::new).insert(p.file_stem().unwrap().to_str().unwrap().to_owned(),fs::read(p)?);
    }}
    assert!(!rows.is_empty());
    let mut tree=b"vmdl_c\0".to_vec();let mut body=vec![];
    for (dir,files) in rows{tree.extend(dir.bytes());tree.push(0);
        for (name,data) in files{
            tree.extend(name.bytes());tree.push(0);tree.extend(crc32(&data).to_le_bytes());tree.extend(0u16.to_le_bytes());
            tree.extend(0x7fffu16.to_le_bytes());tree.extend((body.len() as u32).to_le_bytes());tree.extend((data.len() as u32).to_le_bytes());
            tree.extend(0xffffu16.to_le_bytes());body.extend(data);
        }tree.push(0);
    }
    tree.extend([0,0]);let mut result=Vec::new();
    for n in [0x55aa1234u32,2,tree.len() as u32,body.len() as u32,0,0,0]{result.extend(n.to_le_bytes());}
    result.extend(tree);result.extend(body);fs::write(Path::new(&out),result)
}
