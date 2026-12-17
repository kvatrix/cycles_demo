//! SourceMVM sky presets. Rotation follows the demo clock, including pauses.
use std::{
    ffi::{c_char, CStr},
    sync::Mutex,
    time::{Duration, Instant},
};

const PRESETS: [(&CStr, &CStr); 15] = [
    (c"Map default", c""),
    (c"Mirage", c"materials/skybox/sky_de_mirage.vmat"),
    (c"Dust II", c"materials/skybox/sky_de_dust2.vmat"),
    (c"Nuke", c"materials/skybox/sky_de_nuke.vmat"),
    (c"Vertigo", c"materials/skybox/sky_de_vertigo.vmat"),
    (c"Overpass", c"materials/skybox/sky_de_overpass_01.vmat"),
    (c"Anubis", c"materials/skybox/sky_de_annubis.vmat"),
    (c"Train", c"materials/skybox/sky_de_train03.vmat"),
    (c"Aztec", c"materials/skybox/sky_hr_aztec_02.vmat"),
    (c"Baggage", c"materials/skybox/sky_ar_baggage_01.vmat"),
    (
        c"Daylight",
        c"materials/skybox/sky_cs15_daylight01_hdr.vmat",
    ),
    (c"Cloudy", c"materials/skybox/sky_csgo_cloudy01.vmat"),
    (c"Overcast", c"materials/skybox/sky_overcast_01.vmat"),
    (c"Rainy night", c"materials/skybox/sky_rain_night_01.vmat"),
    (c"Black", c"materials/skybox/sky_black.vmat"),
];

#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Sky {
    pub flags: u32,
    pub preset: u32,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub exposure: f32,
    pub speed: f32,
}
pub const DEFAULT: Sky = Sky {
    flags: 0,
    preset: 0,
    yaw: 0.,
    pitch: 0.,
    roll: 0.,
    exposure: 0.,
    speed: 5.,
};
impl Default for Sky {
    fn default() -> Self {
        DEFAULT
    }
}

impl Sky {
    pub fn valid(self) -> bool {
        self.flags & !7 == 0
            && (self.preset as usize) < PRESETS.len()
            && self.pitch.abs() <= 90.
            && self.exposure.abs() <= 8.
            && [self.yaw, self.roll, self.speed]
                .iter()
                .all(|v| v.abs() <= 180.)
    }

    fn apply(self, tick: i32, m: &mut [f32; 12], rgb: &mut [f32; 3]) -> bool {
        if !m.iter().all(|x| x.is_finite()) {
            return false;
        }
        let color = rgb.map(|x| x * self.exposure.exp2());
        if !color.iter().all(|x| x.is_finite()) {
            return false;
        }
        let mut yaw = self.yaw;
        if self.flags & 4 != 0 {
            yaw += (self.speed as f64 * tick as f64 / 64. % 360.) as f32;
        }
        let (sy, cy) = yaw.to_radians().sin_cos();
        let (sp, cp) = self.pitch.to_radians().sin_cos();
        let (sr, cr) = self.roll.to_radians().sin_cos();
        // The renderer transposes the authored basis. Compose Rz Ry Rx
        // in that space and transpose back without touching translation.
        let r = [
            [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
            [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
            [-sp, cp * sr, cp * cr],
        ];
        let mut out = *m;
        for col in 0..3 {
            for other in 0..=col {
                let dot: f32 = (0..3).map(|i| m[4 * i + col] * m[4 * i + other]).sum();
                if (dot - (col == other) as u8 as f32).abs() > 0.02 {
                    return false;
                }
            }
            let x = if self.flags & 2 != 0 { -m[col] } else { m[col] };
            for i in 0..3 {
                out[4 * i + col] = x * r[0][i] + m[4 + col] * r[1][i] + m[8 + col] * r[2][i];
            }
        }
        *m = out;
        *rgb = color;
        true
    }
}

struct State {
    settings: Sky,
    tick: Option<i32>,
    retry: Option<Instant>,
}
static STATE: Mutex<State> = Mutex::new(State {
    settings: DEFAULT,
    tick: None,
    retry: None,
});
fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn set(settings: Sky) {
    let mut s = state();
    let settings = if settings.valid() { settings } else { DEFAULT };
    if s.settings.flags & 1 != settings.flags & 1 || s.settings.preset != settings.preset {
        s.tick = None;
        s.retry = None;
    }
    s.settings = settings;
}

#[no_mangle]
pub extern "C" fn CyclesDemoSkyLabelV1(index: u32) -> *const c_char {
    PRESETS
        .get(index as usize)
        .map_or(std::ptr::null(), |p| p.0.as_ptr())
}

#[no_mangle]
pub extern "C" fn CyclesDemoSkyFrameV1(demo: bool, tick: i32, seek: bool) -> u32 {
    let mut s = state();
    s.tick = (demo && !seek && tick >= 0 && s.settings.flags & 1 != 0).then_some(tick);
    if s.tick.is_none() {
        s.retry = None;
        return u32::MAX;
    }
    s.settings.preset
}

#[no_mangle]
pub extern "C" fn CyclesDemoSkyResourceV1(preset: u32) -> *const c_char {
    let mut s = state();
    if s.tick.is_none()
        || preset == 0
        || preset != s.settings.preset
        || s.retry
            .is_some_and(|t| t.elapsed() < Duration::from_millis(500))
    {
        return std::ptr::null();
    }
    s.retry = Some(Instant::now());
    PRESETS[preset as usize].1.as_ptr()
}

// Native passes private copies, never borrowed engine memory.
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoSkyApplyV1(
    preset: u32,
    m: *mut [f32; 12],
    rgb: *mut [f32; 3],
) -> bool {
    let s = state();
    let (Some(tick), Some(m), Some(rgb)) = (s.tick, m.as_mut(), rgb.as_mut()) else {
        return false;
    };
    preset == s.settings.preset && s.settings.apply(tick, m, rgb)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BASIS: [f32; 12] = [1., 0., 0., 7., 0., 1., 0., 8., 0., 0., 1., 9.];
    #[test]
    fn demo_lifetime_and_phase() {
        set(Sky {
            flags: 5,
            speed: 90.,
            exposure: 1.,
            ..DEFAULT
        });
        let draw = || {
            let (mut m, mut rgb) = (BASIS, [1.; 3]);
            unsafe { CyclesDemoSkyApplyV1(0, &mut m, &mut rgb) }.then_some((m, rgb))
        };
        CyclesDemoSkyFrameV1(false, 64, false);
        assert!(draw().is_none());
        CyclesDemoSkyFrameV1(true, 64, false);
        let (m, rgb) = draw().unwrap();
        assert_eq!(rgb, [2.; 3]);
        assert!((m[1] - 1.).abs() < 1e-5 && (m[4] + 1.).abs() < 1e-5);
        assert_eq!([m[3], m[7], m[11]], [7., 8., 9.]);
        CyclesDemoSkyFrameV1(true, 0, true);
        assert!(draw().is_none());
        CyclesDemoSkyFrameV1(true, 0, false);
        assert_eq!(draw().unwrap().0, BASIS);
        CyclesDemoSkyFrameV1(true, 64, false);
        assert_eq!(draw(), Some((m, rgb)));
        set(DEFAULT);
        assert!(draw().is_none());
    }
    #[test]
    fn bad_basis_does_not_partially_edit() {
        let (mut m, mut rgb) = (BASIS, [1.; 3]);
        m[10] = 0.;
        let before = m;
        assert!(!Sky {
            flags: 3,
            exposure: 2.,
            ..DEFAULT
        }
        .apply(0, &mut m, &mut rgb));
        assert_eq!((m, rgb), (before, [1.; 3]));
        assert!(!Sky {
            pitch: f32::NAN,
            ..DEFAULT
        }
        .valid());
        assert!(!Sky {
            preset: 15,
            ..DEFAULT
        }
        .valid());
    }
}
