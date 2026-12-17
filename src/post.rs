//! BotoxPost demo controls. MIT, copyright 2026 koolaid; see native/post.inc.
use std::sync::{atomic::Ordering::Acquire, Mutex};

pub const DEFAULT_COLOR: [f32; 3] = [160.0 / 255.0, 175.0 / 255.0, 210.0 / 255.0];
const FOG_ENABLED: u32 = 0x6E0F_AD7E;

const fn fog_key(value: u32) -> u64 {
    let key = ((FOG_ENABLED as u64) << 32) | value as u64;
    let key = (key ^ (key >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let key = (key ^ (key >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    key ^ (key >> 31)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct FogParams {
    range_key: u32,
    falloff_key: u32,
    color_key: u32,
    combo_key: u32,
    enable_xor: u64,
    range: [f32; 4],
    falloff: [f32; 4],
    color: [f32; 4],
}
const _: [(); 72] = [(); std::mem::size_of::<FogParams>()];

struct Post {
    exposure: f32,
    fog: Option<FogParams>,
}

static POST: Mutex<Post> = Mutex::new(Post {
    exposure: 0.0,
    fog: None,
});

fn unit(x: f32, default: f32) -> f32 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        default
    }
}

pub fn configure(
    night: bool,
    darkness: f32,
    fog: bool,
    color: [f32; 3],
    density: f32,
    anisotropy: f32,
    distance: f32,
) {
    let exposure = if night {
        (-4.0 * unit(darkness, 0.5)).exp2()
    } else {
        0.0
    };
    let fog = fog.then(|| {
        let distance = if distance.is_finite() {
            distance.clamp(500.0, 20_000.0)
        } else {
            8000.0
        };
        let [r, g, b] = std::array::from_fn(|i| unit(color[i], DEFAULT_COLOR[i]));
        FogParams {
            range_key: 0x4B01_FF63,
            falloff_key: 0x0AA4_9C2A,
            color_key: 0xFBF6_448D,
            combo_key: FOG_ENABLED,
            enable_xor: fog_key(0) ^ fog_key(1),
            range: [0.0, distance, 0.0, 0.0],
            falloff: [
                unit(density, 0.5),
                0.5 + unit(anisotropy, 0.5) * 8.0,
                0.0,
                0.0,
            ],
            color: [r, g, b, 0.0],
        }
    });
    *POST.lock().unwrap_or_else(|e| e.into_inner()) = Post { exposure, fog };
}

fn playing() -> bool {
    crate::DEMO.load(Acquire) && !crate::UNLOAD.load(Acquire)
}

#[no_mangle]
pub extern "C" fn CyclesDemoPostExposureV1() -> f32 {
    if !playing() {
        return 0.0;
    }
    POST.lock().unwrap_or_else(|e| e.into_inner()).exposure
}

#[no_mangle]
pub extern "C" fn CyclesDemoPostFogV1(out: Option<&mut FogParams>) -> bool {
    if !playing() {
        return false;
    }
    let Some(out) = out else { return false };
    let Some(fog) = POST.lock().unwrap_or_else(|e| e.into_inner()).fog else {
        return false;
    };
    *out = fog;
    true
}
