//! World overrides must never consume item-preview/compositor materials.
fn part(name:&str)->i32{
    let n=name.replace('\\',"/").to_ascii_lowercase();
    if ["characters/","weapons/","weapon/","particles/","particle/","effects/","sprites/",
        "stickers/","sticker/","decals/","keychains/","keychain/","charms/","charm/",
        "ui/","panorama/","ui menu composite","composite","preview","inspect",
        "inventory/","compmat","compositematerial","generated/","_rt_"].iter().any(|s|n.contains(s)){return -2}
    if n.contains("/sun/")||n.contains("/sun_"){return 6}
    if n.contains("/cloud")||n.contains("_cloud"){return 5}
    if ["skybox","sky/","skydome","sky_dome"].iter().any(|s|n.contains(s)){return 4}
    if ["foliage","vegetation","leaves","nature/","grass","tree_","/tree","trees","plant_","/plant"]
        .iter().any(|s|n.contains(s)){return 3}
    if ["/props/","/props_","/prop_"].iter().any(|s|n.contains(s)){return 2}
    // Missing names cannot establish that a runtime material belongs to the map.
    if n.is_empty(){-2}else{1}
}
#[no_mangle]
pub unsafe extern "C" fn cycles_world_material_part(name:*const u8,len:usize)->i32{
    if name.is_null()||len==0||len>2048{return -2}
    std::str::from_utf8(std::slice::from_raw_parts(name,len)).map(part).unwrap_or(-2)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn preview_composites_and_decor_never_inherit_world_alpha_or_replacement(){
        for name in ["ui menu composite [weapon_ak47]0","materials\\UI\\inspect\\background.vmat",
            "materials/models/weapons/v_ak47.vmat","materials/models/items/keychains/charm.vmat",
            "materials/models/stickers/sticker_markup.vmat","composite_123","", "materials/panorama/item.vmat",
            "compmat_17","[compmat_63]","materials/generated/paint_4","_rt_WeaponPreview"]{
            assert_eq!(part(name),-2,"{name}");
        }
        assert_eq!(part("materials/de_dust2/wall.vmat"),1);
        assert_eq!(part("materials/models/props/de_dust2/crate.vmat"),2);
        assert_eq!(part("materials/nature/grass.vmat"),3);
        assert_eq!(part("materials/skybox/sky.vmat"),4);
        assert_eq!(part("materials/clouds/cloud.vmat"),5);
        assert_eq!(part("materials/sky/sun_disc.vmat"),6);
    }
    #[test]fn equipment_is_excluded_even_when_its_material_name_looks_like_world(){
        for name in ["weapon_ak47","csgo_viewmodel","csgo_previewmodel","cs_player","econ_wearable","csgo_weapon_preview"]{
            assert!(unsafe{cycles_world_entity_excluded(name.as_ptr(),name.len())});
        }
        for name in ["prop_static","worldspawn","func_brush","prop_physics",""]{
            assert!(!unsafe{cycles_world_entity_excluded(name.as_ptr(),name.len())});
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn cycles_world_entity_excluded(name:*const u8,len:usize)->bool{
    if name.is_null()||len==0||len>2048{return false}
    let Ok(name)=std::str::from_utf8(std::slice::from_raw_parts(name,len))else{return true};
    let name=name.to_ascii_lowercase();
    ["weapon","viewmodel","preview","cs_player","econ","wearable","keychain","charm","ragdoll"]
        .iter().any(|s|name.contains(s))
}
