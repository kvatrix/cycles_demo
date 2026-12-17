//! Produce real, immutable skin materials with the local Workshop Tools. No
//! file in the installed game is an output. Seed and wear are part of the name.
use std::{collections::BTreeMap,env,fs,path::{Path,PathBuf},process::Command};
use serde_json::{json,Value};
type R<T>=Result<T,Box<dyn std::error::Error>>;
fn run(cmd:&mut Command)->R<()>{
    let p=cmd.status()?;if p.success(){Ok(())}else{Err(format!("{}: {p}",cmd.get_program().to_string_lossy()).into())}
}
struct Links(Vec<PathBuf>);
impl Drop for Links{
    fn drop(&mut self){for link in &self.0{
        use std::os::windows::fs::MetadataExt;
        if fs::symlink_metadata(link).is_ok_and(|m|m.file_attributes()&0x400!=0){let _=fs::remove_dir(link);}
    }}
}
fn mount(link:&Path,src:&Path)->R<()>{
    if link.exists(){
        if fs::canonicalize(link)?!=fs::canonicalize(src)?{return Err(format!("Unexpected mount: {}",link.display()).into())}
    }else{
        fs::create_dir_all(link.parent().unwrap())?;
        run(Command::new("powershell").args(["-NoProfile","-NonInteractive","-Command","$ErrorActionPreference='Stop'; New-Item -ItemType Junction -Path $env:PAINT_LINK -Target $env:PAINT_SOURCE | Out-Null"]).env("PAINT_LINK",link).env("PAINT_SOURCE",src))?;
    }Ok(())
}
fn main()->R<()>{
    let args=env::args().collect::<Vec<_>>();
    if args.len()<5{return Err("paint_prepare CS2_ROOT MODEL_PATH KIT SEED:WEAR [SEED:WEAR ...]".into())}
    let project=Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let exe=env::current_exe()?;let tools=exe.parent().unwrap();
    let shipped=tools.join("bake_paint.py").is_file();
    let dist=if shipped{tools.parent().unwrap().to_owned()}else{project.join("dist")};
    let game=PathBuf::from(&args[1]);let (model,kit)=(&args[2],&args[3]);
    let db:BTreeMap<String,Vec<(String,String)>>=serde_json::from_slice(include_bytes!("../../../finishes.json"))?;
    if !model.starts_with("weapons/models/")||!db.get(model).is_some_and(|v|v.iter().any(|x|x.0==*kit)){return Err("Unsupported model / paint kit".into())}
    let work=if shipped{dist.join("paint-cache")}else{project.join("target/paint-sdk")};let prefs=PathBuf::from(env::var_os("APPDATA").ok_or("APPDATA")?).join("Blender Foundation/Blender/5.0/scripts/addons/CS2_ASSET_MANAGER_FULL/addon_prefs.json");
    let prefs:Value=serde_json::from_slice(&fs::read(prefs)?)?;
    let src=Path::new(prefs["weapons_base_path"].as_str().ok_or("weapons_base_path")?).join(&model["weapons/models/".len()..]).with_extension("gltf");
    if !src.is_file(){return Err(format!("Missing mesh: {}",src.display()).into())}
    let mut links=Links(Vec::new());
    for side in ["game","content"]{for sub in ["core","csgo"]{let p=Path::new(side).join(sub);let link=work.join(&p);mount(&link,&game.join(&p))?;links.0.push(link);}}
    let output=work.join("game/cycles_demo");fs::create_dir_all(&output)?;
    fs::write(output.join("gameinfo.gi"),r#""GameInfo" { game "Counter-Strike 2" FileSystem { SteamAppId 730 SearchPaths { Game cycles_demo Game csgo Game core Mod cycles_demo } } }"#)?;
    let mut variants=Vec::new();
    let hash=model.bytes().chain([0]).chain(kit.bytes()).fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(b)).wrapping_mul(1099511628211));
    for arg in &args[4..]{
        let (a,b)=arg.split_once(':').ok_or("Expected SEED:WEAR")?;
        let seed:u16=a.parse()?;let wear:f32=b.parse()?;
        if seed>1000||!(0.0..=1.0).contains(&wear){return Err("Seed or wear out of range".into())}
        let rel=format!("materials/cycles_demo/paint/{hash:016x}/{seed}_{:08x}",wear.to_bits());
        variants.push(json!({"dir":work.join("content/cycles_demo").join(&rel),"rel":rel,"seed":seed,"wear":wear}));
    }
    let packet=work.join(format!("job-{}.json",std::process::id()));
    fs::write(&packet,serde_json::to_vec(&json!({"src":src,"item":model,"kit":kit,"pak":game.join("game/csgo/pak01_dir.vpk"),"cache":work.join("images"),"variants":variants}))?)?;
    let blender=env::var_os("CYCLES_BLENDER").unwrap_or_else(||r"C:\Program Files\Blender Foundation\Blender 5.0\blender.exe".into());
    let result=run(Command::new(blender).args(["-b","--factory-startup","-t","4","--python-exit-code","3","-P"])
        .arg(if shipped{tools.join("bake_paint.py")}else{project.join("assets_tools/bake_paint.py")}).arg("--").arg(&packet));
    fs::remove_file(packet)?;result?;
    for v in variants{
        let dir=Path::new(v["dir"].as_str().unwrap());let rel=v["rel"].as_str().unwrap();
        run(Command::new(game.join("game/bin/win64/resourcecompiler.exe")).arg("-game").arg(&output).args(["-nop4","-i"]).arg(dir.join("finish.vmat")))?;
        let result=output.join(rel);
        if !result.join("finish.vmat_c").is_file(){return Err("Material did not compile".into())}
        let dest=dist.join("assets").join(rel);fs::create_dir_all(&dest)?;
        for f in fs::read_dir(result)?{let f=f?;if f.path().extension().is_some_and(|x|x=="vtex_c"){fs::copy(f.path(),dest.join(f.file_name()))?;}}
        fs::copy(output.join(rel).join("finish.vmat_c"),dest.join("finish.vmat_c"))?;
        println!("{rel}/finish.vmat");
    }Ok(())
}
