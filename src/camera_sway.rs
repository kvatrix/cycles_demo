//! Cycles' yaw-rate filter, driven by replay time rather than the editor mouse.
#[derive(Default)]
pub struct Sway {
    owner: u32,
    tick: i32,
    time: f64,
    yaw: f32,
    roll: f32,
}

impl Sway {
    pub fn sample(&mut self, owner: u32, tick: i32, time: f64, paused: bool, yaw: f32) -> f32 {
        let dt = (time - self.time) as f32;
        if owner == 0 || owner != self.owner || tick < 0 || tick < self.tick
            || tick.saturating_sub(self.tick) > 7 || !time.is_finite() || !yaw.is_finite()
            || !self.yaw.is_finite() || !self.time.is_finite() || !(-1.0/64.0..=0.1).contains(&dt)
        {
            *self = Self {owner, tick, time, yaw, roll: 0.0};
            return 0.0;
        }
        // HLAE's interpolation fraction can rewind inside the final paused tick.
        // A real backward seek is detected by the integer tick above.
        self.tick = tick;
        if paused || dt <= 0.0 { return self.roll; }
        self.time = time;
        let turn = (yaw - self.yaw + 180.0).rem_euclid(360.0) - 180.0;
        self.yaw = yaw;
        let target = (-turn / dt * 0.012).clamp(-3.0, 3.0);
        self.roll += (target - self.roll) * (1.0 - (-10.0 * dt).exp());
        if target == 0.0 && self.roll.abs() < 0.001 { self.roll = 0.0; }
        self.roll
    }
}

// The HLAE script VM owns a single, synchronous instance of the compiled filter.
#[cfg(target_arch="wasm32")]
#[no_mangle]
pub extern "C" fn sway(owner: u32, tick: i32, time: f64, paused: bool, yaw: f32) -> f32 {
    static mut STATE: Sway = Sway {owner:0,tick:-1,time:0.0,yaw:0.0,roll:0.0};
    unsafe { (*(&raw mut STATE)).sample(owner,tick,time,paused,yaw) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn same_turn_at_recording_frame_rates() {
        for hz in [24,60,144,300] {
            let mut s = Sway::default();
            for i in 0..=hz {
                let t = f64::from(i)/f64::from(hz);
                let yaw = ((178.0 + t*120.0 + 180.0) % 360.0 - 180.0) as f32;
                let roll = s.sample(17,(t*64.) as i32,t,false,yaw);
                let expected = -1.44 * (1.0-(-10.0*t).exp());
                assert!((f64::from(roll)-expected).abs()<0.0001);
            }
        }
    }
    #[test]
    fn hold_seek_camera_cut_and_stop() {
        let mut s=Sway::default();
        s.sample(5,64,1.,false,0.);
        let v=s.sample(5,65,1.016,false,-8.);
        assert!(v>0. && v<3.);
        assert_eq!(s.sample(5,65,1.016,true,18.),v);
        assert_eq!(s.sample(5,65,1.011,true,18.),v);
        assert_eq!(s.sample(5,65,1.016,false,-8.),v);
        for i in 1..=90 {s.sample(5,65+i,1.016+f64::from(i)/64.,false,-8.);}
        assert_eq!(s.roll,0.);
        assert_eq!(s.sample(5,64,1.,false,170.),0.);
        assert_eq!(s.sample(6,65,1.016,false,-170.),0.);
        assert!(s.sample(6,66,1.032,false,-175.)>0.);
        assert_eq!(s.sample(0,66,1.032,false,0.),0.);
    }
}
