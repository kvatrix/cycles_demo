//! Offline planner used by assets_tools/socket_plan.rs. Slot numbers come from
//! the recording; every transform (including fallback sockets) is the new rig's.
pub fn plan<'a>(original: &[&'a str], selected: &[&'a str]) -> Option<Vec<(&'a str, usize)>> {
    let mut slots = Vec::new();
    for &name in original {
        let fallback = match name {
            "primary_smg" => "primary",
            "defusekit" => "c4",
            _ => name,
        };
        let i = selected.iter().position(|&s| s == name)
            .or_else(|| selected.iter().position(|&s| s == fallback))?;
        slots.push((name, i));
    }
    for (i, &name) in selected.iter().enumerate() {
        if !original.contains(&name) { slots.push((name, i)); }
    }
    Some(slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keep_recorded_indices_and_append_extras() {
        let slots = plan(&["primary_smg","defusekit","knife"], &["knife","primary","c4","pistol"]).unwrap();
        assert_eq!(slots, [("primary_smg",1),("defusekit",2),("knife",0),("primary",1),("c4",2),("pistol",3)]);
        assert!(plan(&["weapon"], &["knife"]).is_none());
    }
}
