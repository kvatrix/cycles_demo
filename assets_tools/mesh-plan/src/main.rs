//! Offline ModelDoc mesh transplant. Preserve the actor's bone/graph indexes;
//! map the wearable's existing weighted render bones into that skeleton.
use serde_json::{json,Value};
use std::io::{self,BufRead};
fn numbers(v:&Value)->Vec<usize>{
    v.as_array().unwrap().iter().map(|n|n.as_u64().unwrap() as usize).collect()
}
fn names(v:&Value)->Vec<&str>{v.as_array().unwrap().iter().map(|s|s.as_str().unwrap()).collect()}
fn plan(a:&Value,g:&Value)->Value{
    let actor=names(&a["bones"]);let donor=names(&g["bones"]);
    let parent=g["parents"].as_array().unwrap();
    let bind=|i:usize|{
        let name=donor[i];
        actor.iter().position(|s|s.eq_ignore_ascii_case(name)).or_else(||{
            // Moto's extra hand sockets follow their corresponding hand.
            if !matches!(name,"attachHand_L"|"attachHand_R"){return None}
            let p=donor[parent[i].as_u64()? as usize];
            actor.iter().position(|s|s.eq_ignore_ascii_case(p))
        }).unwrap_or_else(||panic!("no matching bone for {name}"))
    };
    let targets=names(&a["meshes"]);let sources=names(&g["meshes"]);
    let base=numbers(&a["remap"]);let new=numbers(&g["remap"]);
    let mut a_starts=numbers(&a["starts"]);a_starts.push(base.len());
    let mut g_starts=numbers(&g["starts"]);g_starts.push(new.len());
    let mut starts=Vec::new();let mut table=Vec::new();let mut swaps=Vec::new();
    for(i,&s) in targets.iter().enumerate(){
        starts.push(table.len());
        let donor=match s{"thirdperson_default_gloves"=>Some("worldmodel"),"firstperson_default_gloves_arms"=>Some("viewmodel"),_=>None};
        if let Some(mesh)=donor{
            let j=sources.iter().position(|&x|x==mesh).unwrap();
            table.extend(new[g_starts[j]..g_starts[j+1]].iter().copied().map(bind));
            swaps.push([i,j]);
        }else{table.extend_from_slice(&base[a_starts[i]..a_starts[i+1]]);}
    }
    assert_eq!(swaps.len(),2);assert_eq!(starts.len(),targets.len());
    json!({"swaps":swaps,"starts":starts,"remap":table})
}
fn layouts(a:&Value,gloves:&[Value])->Value{
    let mut starts=numbers(&a["starts"]);let mut remap=numbers(&a["remap"]);
    let mut masks=numbers(&a["masks"]);let mut groups=names(&a["groups"]).into_iter().map(String::from).collect::<Vec<_>>();
    let n=masks.len();let mut meshes=Vec::new();
    for (f,g) in gloves.iter().enumerate(){
        let spec=plan(a,g);let mut offsets=numbers(&spec["starts"]);let sub=numbers(&spec["remap"]);offsets.push(sub.len());
        for swap in spec["swaps"].as_array().unwrap(){
            let ij=numbers(swap);let (i,j)=(ij[0],ij[1]);let bit=groups.len();assert!(bit<32&&j<2);
            // Expand the same native body group. Preserve defuse kit and other
            // independent pieces; only the appropriate body/sleeve accompanies a hand mesh.
            let stock=a["masks"][i].as_u64().unwrap() as usize;assert!(stock.is_power_of_two());
            for k in 0..n{if k!=i&&(a["masks"][k].as_u64().unwrap() as usize)&stock!=0{masks[k]|=1<<bit;}}
            let value=4+2*f+j;groups.push(format!("first_or_third_person_@{value}_#&cycles_{f}_{j}"));
            starts.push(remap.len());remap.extend_from_slice(&sub[offsets[i]..offsets[i+1]]);
            masks.push(1<<bit);meshes.push([f,j,i]);
        }
    }
    json!({"starts":starts,"remap":remap,"groups":groups,"masks":masks,"meshes":meshes})
}
fn main(){
    for line in io::stdin().lock().lines(){let v:Value=serde_json::from_str(&line.unwrap()).unwrap();println!("{}",layouts(&v[0],v[1].as_array().unwrap()));}
}
