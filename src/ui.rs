//! Selection policy shared by every native combo; ImGui supplies input only.
#[path="skin_browser.rs"] mod skin_browser;
#[no_mangle]pub extern "C" fn CyclesDemoComboWheelV1(index:i32,count:i32,wheel:f32,ctrl:bool,hovered:bool)->i32{
    if count<=0{return 0}
    let index=index.clamp(0,count-1);
    if ctrl&&hovered&&wheel.is_finite()&&wheel!=0.{(index+if wheel>0.{-1}else{1}).clamp(0,count-1)}else{index}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn wheel_requires_ctrl_and_hover_and_does_not_wrap(){
        let step=CyclesDemoComboWheelV1;
        assert_eq!(step(2,5,1.,true,true),1);
        assert_eq!(step(2,5,-1.,true,true),3);
        assert_eq!(step(0,5,1.,true,true),0);
        assert_eq!(step(4,5,-1.,true,true),4);
        assert_eq!(step(2,5,1.,false,true),2);
        assert_eq!(step(2,5,1.,true,false),2);
    }
}
