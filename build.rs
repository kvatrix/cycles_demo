fn main() {
    let dir=std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    use serde_json::{Value,json};
    let mut catalog:Vec<Value>=serde_json::from_str(&std::fs::read_to_string("catalog.json").unwrap()).unwrap();
    let packaged=catalog.len();let sources:std::collections::BTreeMap<String,Value>=serde_json::from_slice(&std::fs::read("assets_tools/paint_sources.json").unwrap()).unwrap();
    let mut recipes=Vec::new();
    let econ_ids:std::collections::BTreeMap<String,u32>=serde_json::from_slice(&std::fs::read("assets_tools/econ_kit_ids.json").unwrap()).unwrap();
    let mut econ=Vec::new();
    println!("cargo:rerun-if-changed=assets_tools/econ_kit_ids.json");
    for (model,spec) in sources {
        let kits=spec["kits"].as_array().unwrap();let weapon=model.split('/').rev().nth(1).unwrap().trim_start_matches("knife_").to_ascii_uppercase();
        for v in kits{
            let kit=v[0].as_str().unwrap();let label=v[1].as_str().unwrap();
            let label=if kits.iter().filter(|w|w[1]==v[1]).count()>1{format!("{label} ({kit})")}else{label.to_owned()};
            if let Some(r)=catalog[..packaged].iter_mut().find(|r|r["model"]==model&&r["label"]==v[1]){
                r["kit"]=v[0].clone();r["lo"]=v[3].clone();r["hi"]=v[4].clone();r["legacy"]=v[2].clone();
            }else{
                catalog.push(json!({"model":model,"weapon":weapon,"label":label,"stock":spec["stock"][usize::from(v[2].as_bool().unwrap())],"kit":kit,"lo":v[3],"hi":v[4],"legacy":v[2]}));
            }
        }
    }
    println!("cargo:rerun-if-changed=assets_tools/paint_sources.json");
    assert!(catalog.len()<=u16::MAX as usize);
    let mut cpp=String::from("static const struct{const char*weapon,*label;int group,model;float lo,hi;} catalog[]={\n");
    let mut finish_groups=Vec::new();
    let mut rust=String::from("const CATALOG:&[(&str,&str,&str)]=&[\n");
    let mut material_paths=Vec::new();
    material_paths.extend(catalog[..packaged].iter().map(|c|c["custom"].as_str().unwrap().to_owned()));
    let material_base=material_paths.len();
    let gun_models:Vec<_>=catalog.iter().map(|c|c["model"].as_str().unwrap().to_owned()).collect();
    let mut models_order=Vec::new();let mut model_ids=Vec::new();
    for c in catalog{
        let f=|k:&str|c[k].as_str().unwrap();
        let group=if f("model").starts_with("weapons/models/knife/"){"Knife"}else{f("weapon")};
        let index=finish_groups.iter().position(|g|g==group).unwrap_or_else(||{finish_groups.push(group.to_owned());finish_groups.len()-1});
        let model=models_order.iter().position(|p|p==f("model")).unwrap_or_else(||{models_order.push(f("model").to_owned());models_order.len()-1});
        model_ids.push(model);
        let (lo,hi)=(c["lo"].as_f64().unwrap() as f32,c["hi"].as_f64().unwrap() as f32);
        let hash=f("model").bytes().chain([0]).chain(f("kit").bytes()).fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(b)).wrapping_mul(1099511628211));
        recipes.push(format!("({:?},{lo:?},{hi:?},{hash}),",f("kit")));
        econ.push((econ_ids[f("kit")],c["legacy"].as_bool().unwrap()));
        cpp+=&format!("{{{:?},{:?},{index},{model},{lo:?}f,{hi:?}f}},\n",f("weapon"),f("label"));
        rust+=&format!("({:?},{:?},{:?}),\n",f("weapon"),f("label"),f("stock"));
    }
    let names=finish_groups.iter().map(|g|format!("{g:?}")).collect::<Vec<_>>().join(",");
    let knife=finish_groups.iter().position(|g|g=="Knife").unwrap();
    std::fs::write(dir.join("catalog.inc"),cpp+&format!("}};\nstatic const char* const finish_weapons[]={{{names}}};\nconstexpr int FINISH_KNIFE={knife},FINISH_MODELS={};",models_order.len())).unwrap();
    std::fs::write(dir.join("catalog.rs"),rust+&format!("];\nconst GUN_MODELS:&[&str]=&{gun_models:?};\nconst FINISH_MODELS:&[&str]=&{models_order:?};\nconst FINISH_MODEL_ID:&[usize]=&{model_ids:?};\nconst PACKAGED:usize={packaged};\nconst RECIPES:&[(&str,f32,f32,u64)]=&[{}];",recipes.join("\n"))).unwrap();
    println!("cargo:rerun-if-changed=catalog.json");
    std::fs::write(dir.join("econ_kits.rs"),format!("const ECON_KITS:&[(u32,bool)]=&{econ:?};")).unwrap();
    // The source checkout builds without the separately distributed assets.
    // Asset authors can still validate a complete local pack at build time.
    println!("cargo:rerun-if-env-changed=CYCLES_BUILD_ASSETS");
    let assets=std::env::var_os("CYCLES_BUILD_ASSETS").map(std::path::PathBuf::from);
    if let Some(root)=&assets{println!("cargo:rerun-if-changed={}",root.display());}
    let check_asset=|name:&str|{
        if let Some(root)=&assets{
            let file=root.join(name);
            assert!(file.is_file(),"Missing {}",file.display());
        }
    };
    let clips: Vec<[String;4]>=serde_json::from_str(&std::fs::read_to_string("clips.json").unwrap()).unwrap();
    let mut groups=std::collections::BTreeMap::new();
    for [weapon,bank,stock,custom] in clips {
        assert!(stock.starts_with("animation/anims/viewmodel/")&&custom.starts_with("cycles/"));
        assert!([&stock,&custom].iter().all(|p|p.ends_with(".vnmclip")&&!p.contains("..")&&p.is_ascii()));
        check_asset(&format!("{custom}_c"));
        groups.entry(format!("{weapon} / {bank}")).or_insert_with(Vec::new).push((stock,custom));
    }
    let mut rs=String::from("static CLIPS:&[(&str,&[(&[u8],&[u8])])]=&[(\"Default (demo)\",&[]),\n");
    let weapons:Vec<_>=groups.keys().map(|n|n.split_once(" / ").unwrap().0).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let weapon_rs=format!("\nconst WEAPONS:&[&str]=&{weapons:?};\n");
    let ui=format!("static const char*const anim_weapons[]={{ {} }};",weapons.iter().map(|n|format!("{n:?}")).collect::<Vec<_>>().join(","));
    for (name,rows) in groups {
        rs+=&format!("({name:?},&[");
        for (stock,custom) in rows {rs+=&format!("(b\"{stock}\\0\",b\"{custom}\\0\"),");}
        rs+="]),\n";
    }
    std::fs::write(dir.join("clips.rs"),rs+"];" + &weapon_rs).unwrap();
    std::fs::write(dir.join("clips.inc"),ui).unwrap();
    println!("cargo:rerun-if-changed=clips.json");
    let manifest=std::fs::read_to_string("assets_tools/grenades.txt").unwrap();
    let mut grenades=String::from("const GRENADE_CLIPS:&[super::animation::Pair]=&[\n");
    for line in manifest.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')){
        let row:Vec<_>=line.split('\t').collect();assert_eq!(row.len(),3);
        let (stock,custom)=(row[1],row[2]);
        assert!(stock.starts_with("animation/anims/viewmodel/grenade/")&&custom.starts_with("cycles/cod_grenades/r20261127_cod12/"));
        assert!([stock,custom].iter().all(|s|s.is_ascii()&&!s.contains("..")&&s.ends_with(".vnmclip")));
        check_asset(&format!("{custom}_c"));
        grenades+=&format!("(b\"{stock}\\0\",b\"{custom}\\0\"),\n");
    }
    std::fs::write(dir.join("grenades.rs"),grenades+"];").unwrap();
    println!("cargo:rerun-if-changed=assets_tools/grenades.txt");
    let gloves:Vec<(String,Vec<[String;2]>)>=serde_json::from_slice(&std::fs::read("gloves.json").unwrap()).unwrap();
    let mut gr=String::from("static GLOVES:&[(&str,&[(&[u8],&[u8])])]=&[(\"Default (demo)\",&[]),\n");
    let mut gu=String::from("static const char *gloves[]={\"Default (demo)\",\n");
    let mut glove_groups=vec![];let mut glove_first=vec![];let mut glove_models=vec![String::new()];
    let mut offsets=vec![0usize];let mut count=0;
    for (name, pairs) in gloves {
        let (family,finish)=name.split_once(" / ").unwrap();
        let model=if family=="Hard Knuckle"{"hardknuckle"}else{family};
        assert!(["bloodhound","brokenfang","handwrap","hardknuckle","hydra","motorcycle","slick","specialist","sporty"].contains(&model));
        glove_models.push(format!("agents/models/shared/arms/glove_{model}/glove_{model}.vmdl"));
        if glove_groups.last().map(String::as_str)!=Some(family){glove_groups.push(family.into());glove_first.push(offsets.len());}
        gu+=&format!("{finish:?},\n");gr+=&format!("({name:?},&[");
        offsets.push(count);count+=pairs.len();
        for [stock,custom] in pairs {
            material_paths.push(custom.clone());
            assert!(stock.starts_with("characters/models/shared/arms/glove_")&&stock.ends_with(".vmat"));
            assert!(custom.ends_with(".vmat"));
            if !custom.starts_with("characters/models/shared/arms/glove_hardknuckle/"){check_asset(&format!("{custom}_c"));}
            gr+=&format!("(b\"{stock}\\0\",b\"{custom}\\0\"),");
        }
        gr+="]),\n";
    }
    glove_first.push(offsets.len());
    let pretty=|s:&str|match s{"sporty"=>"Sport","slick"=>"Driver","handwrap"=>"Hand Wraps","motorcycle"=>"Moto","brokenfang"=>"Broken Fang","bloodhound"=>"Bloodhound","hydra"=>"Hydra","specialist"=>"Specialist",_=>"Hard Knuckle"};
    gu+=&format!("}};\nstatic const char*const glove_families[]={{\"Original\",{}}};\nstatic const int glove_start[]={{0,{}}};",
        glove_groups.iter().map(|s|format!("{:?}",pretty(s))).collect::<Vec<_>>().join(","),
        glove_first.iter().map(usize::to_string).collect::<Vec<_>>().join(","));
    let families=glove_groups.iter().map(|s|pretty(s)).collect::<Vec<_>>();
    std::fs::write(dir.join("gloves.rs"),gr+&format!("];\nconst GLOVE_FAMILIES:&[&str]=&{families:?};\nconst GLOVE_START:&[usize]=&{glove_first:?};\nconst GLOVE_OFFSETS:&[usize]=&{offsets:?};\nconst GLOVE_MODELS:&[&str]=&{glove_models:?};")).unwrap();std::fs::write(dir.join("gloves.inc"),gu).unwrap();
    println!("cargo:rerun-if-changed=gloves.json");
    let physics:Vec<[String;2]>=serde_json::from_slice(&std::fs::read("physics.json").unwrap()).unwrap();
    let mut phy=String::from("static PHYSICS:&[(&[u8],&[u8])]=&[");
    for [a,b] in physics{
        assert!(a.starts_with("agents/models/")&&b.starts_with("models/cycles_demo/physics/")&&[&a,&b].iter().all(|x|x.ends_with(".vmdl")&&!x.contains("..")));
        check_asset(&format!("{b}_c"));
        phy+=&format!("(b\"{a}\\0\",b\"{b}\\0\"),");
    }
    std::fs::write(dir.join("physics.rs"),phy+"];").unwrap();println!("cargo:rerun-if-changed=physics.json");
    let models:serde_json::Value=serde_json::from_slice(&std::fs::read("models.json").unwrap()).unwrap();
    let mut model_rs=String::new();let mut model_ui=String::new();
    for group in ["agents","knives"] {
        model_rs+=&format!("const {}:&[(&str,&str)]=&[(\"Default (demo)\",\"\"),\n",group.to_uppercase());
        model_ui+=&format!("static const char* {group}[]={{\"Default (demo)\",\n");
        let rows:Vec<[String;2]>=serde_json::from_value(models[group].clone()).unwrap();
        for [name,model] in &rows {
            let path=if group=="knives"{format!("weapons/models/knife/knife_{model}/weapon_knife_{model}.vmdl")}else{model.clone()};
            assert!(path.is_ascii()&&path.ends_with(".vmdl")&&!path.contains(".."));
            model_rs+=&format!("({name:?},{path:?}),\n");model_ui+=&format!("{name:?},\n");
        }
        model_rs+="];\n";model_ui+="};\n";
    }
    let mut defs:Vec<u16>=serde_json::from_value(models["knife_defs"].clone()).unwrap();
    // Every selectable family must have both native wearer layouts. Build the
    // lookup once, so selecting a glove never opens a file or formats a path
    // in the render loop. Legacy ragdolls use a matching PHYS block.
    let mut variants=String::from("const GLOVE_LAYOUTS:&[(&str,&str,&str,usize,u64)]=&[\n");
    let mut layout_ids=vec![0usize];
    let schema:Vec<(String,Vec<[String;2]>)>=serde_json::from_slice(&std::fs::read("gloves.json").unwrap()).unwrap();
    for (name,_) in &schema{
        let f=name.split_once(" / ").unwrap().0;
        layout_ids.push(["bloodhound","brokenfang","handwrap","Hard Knuckle","hydra","motorcycle","slick","specialist","sporty"].iter().position(|&g|g==f).unwrap());
    }
    let profiles:Vec<[String;2]>=serde_json::from_slice(&std::fs::read("physics.json").unwrap()).unwrap();
    let bits:std::collections::HashMap<String,[usize;2]>=serde_json::from_slice(&std::fs::read("handsets.json").unwrap()).unwrap();
    for row in models["agents"].as_array().unwrap(){
        let path=row[1].as_str().unwrap();let file=path.rsplit('/').next().unwrap();
        let dir="models/cycles_demo/handsets";let base=format!("{dir}/{file}");
        let legacy=if profiles.iter().any(|p|p[0].rsplit('/').next()==Some(file)){format!("{dir}/legacy/{file}")}else{base.clone()};
        for p in [&base,&legacy]{check_asset(&format!("{p}_c"));}
        variants+=&format!("({file:?},{base:?},{legacy:?},{},{}),\n",bits[file][0],bits[file][1]);
    }
    std::fs::write(dir.join("glove_layouts.rs"),variants+&format!("];\nconst GLOVE_LAYOUT_IDS:&[usize]=&{layout_ids:?};")).unwrap();
    println!("cargo:rerun-if-changed=handsets.json");
    assert_eq!(defs.len(),models["knives"].as_array().unwrap().len());defs.insert(0,0);
    model_rs+=&format!("const KNIFE_DEFS:&[u16]=&{defs:?};\n");
    std::fs::write(dir.join("models.rs"),model_rs).unwrap();std::fs::write(dir.join("models.inc"),model_ui).unwrap();
    println!("cargo:rerun-if-changed=models.json");
    let world:Vec<[String;3]>=serde_json::from_slice(&std::fs::read("world_knives.json").unwrap()).unwrap();
    let mut variants=String::from("const WORLD_KNIVES:&[(&str,&str,&str)]=&[\n");
    for [recorded,selected,model] in world {
        assert!(model.starts_with("models/cycles_demo/world_knives/")&&!model.contains(".."));
        check_asset(&format!("{model}_c"));
        variants+=&format!("({recorded:?},{selected:?},{model:?}),\n");
    }
    std::fs::write(dir.join("world_knives.rs"),variants+"];").unwrap();
    println!("cargo:rerun-if-changed=world_knives.json");
    let gs:Vec<(String,String,u32)>=serde_json::from_slice(&std::fs::read("world_groups.json").unwrap()).unwrap();
    let mut rs=String::from("const BLADE_GROUPS:&[(&str,&str,u32)]=&[\n");
    for (stock,target,i) in gs{
        assert!((1..64).contains(&i));
        check_asset(&format!("editor/world_groups/{stock}_c"));
        rs+=&format!("({stock:?},{target:?},{i}),\n");
    }
    std::fs::write(dir.join("blade_groups.rs"),rs+"];").unwrap();println!("cargo:rerun-if-changed=world_groups.json");
    let blade_material_base=material_paths.len();
    for row in models["knives"].as_array().unwrap(){
        let k=row[1].as_str().unwrap();material_paths.push(format!("weapons/models/knife/knife_{k}/materials/weapon_knife_{k}.vmat"));
    }
    let mut material_cpp=format!("constexpr unsigned MATERIAL_BASE={material_base},BLADE_BASE={blade_material_base};\nstatic const char* material_paths[]={{\n");
    for path in material_paths{material_cpp+=&format!("{path:?},\n");}
    std::fs::write(dir.join("material_paths.inc"),material_cpp+"};\n").unwrap();
    let mut b=cc::Build::new();
    b.cpp(true).include(dir).include("native/imgui").flag("/std:c++20").flag("/utf-8").warnings(false);
    for n in ["imgui","imgui_draw","imgui_tables","imgui_widgets","imgui_impl_win32","imgui_impl_dx11"] {
        b.file(format!("native/imgui/{n}.cpp"));
    }
    println!("cargo:rerun-if-env-changed=CYCLES_OFFLINE_UI");
    println!("cargo:rerun-if-changed=verification/offline_ui.cpp");
    println!("cargo:rustc-check-cfg=cfg(offline_ui)");
    if std::env::var_os("CYCLES_OFFLINE_UI").is_some(){
        b.define("CYCLES_OFFLINE_UI",None);
        println!("cargo:rustc-cfg=offline_ui");
        b.file("verification/offline_ui.cpp");
    }
    b.file("native/menu.cpp").file("native/runtime.cpp").compile("demo_menu");
    cc::Build::new().include("native/minhook").warnings(false)
        .files(["native/minhook/hook.c","native/minhook/buffer.c","native/minhook/trampoline.c","native/minhook/hde/hde64.c"])
        .compile("demo_hooks");
    for lib in ["d3d11","dxgi","d3dcompiler","dwmapi","imm32","gdi32","user32","ole32","windowscodecs"] {println!("cargo:rustc-link-lib={lib}");}
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-changed=host");
}
