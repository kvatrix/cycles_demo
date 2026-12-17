//! Demo frame owns renderer changes; the UI only publishes preferences.
use std::sync::{
    atomic::{AtomicU32, Ordering::Relaxed},
    Mutex,
};

pub const FROST: u32 = 1;
pub const WETNESS: u32 = 2;
const COVERAGE: u32 = 4;
const DRYING: u32 = 8;
static REQUEST: AtomicU32 = AtomicU32::new(0);
static AVAILABLE: AtomicU32 = AtomicU32::new(0);

pub fn configure(frost: bool, wetness: bool) {
    REQUEST.store(frost as u32 | ((wetness as u32) << 1), Relaxed);
}

pub fn availability() -> u32 {
    AVAILABLE.load(Relaxed)
}

#[no_mangle]
pub extern "C" fn CyclesDemoSurfaceProfileV1(
    client: u32,
    size: u32,
    renderer: u32,
    renderer_size: u32,
    out: &mut [u32; 3],
) -> bool {
    if !matches!(renderer, 0x6AFCFDF2 | 0x6B04A82E) || renderer_size != 0x26B000 {
        return false;
    }
    // Demo editor profiles. The December client still uses the same scene
    // lookup (call at RVA C99614), exposure cache and pawn RTTI.
    *out = match (client, size) {
        (0x6AFE3E44, 0x298D000) => [0x3B7C20, 0x23AE9E0, 0x1C839D8],
        (0x6AFF8722, 0x298E000) => [0x3B7C20, 0x23AEF60, 0x1C83A18],
        (0x6B04B843 | 0x6B171503, 0x2996000) => [0x3B8D80, 0x23B5F60, 0x1C89B48],
        _ => return false,
    };
    true
}

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Values {
    frost: u32,
    trace: u32,
    coverage: f32,
    drying: f32,
}

#[derive(Default)]
struct Lease {
    world: usize,
    original: Values,
    owned: u32,
}

impl Lease {
    fn plan(&mut self, world: usize, available: u32, wanted: u32, live: Values) -> (u32, Values) {
        if self.world != world {
            *self = Self {
                world,
                ..Self::default()
            };
        }
        let mut next = live;
        let mut changed = 0;
        // If the map rewrites a field, relinquish the old baseline before reapplying.
        macro_rules! field {
            ($feature:expr, $bit:expr, $name:ident, $target:expr) => {
                if available & $feature != 0 {
                    if live.$name != $target {
                        self.owned &= !$bit;
                        if wanted & $feature != 0 {
                            self.original.$name = live.$name;
                            next.$name = $target;
                            changed |= $bit;
                        }
                    } else if wanted & $feature == 0 && self.owned & $bit != 0 {
                        next.$name = self.original.$name;
                        changed |= $bit;
                    }
                }
            };
        }
        field!(FROST, FROST, frost, 1);
        field!(WETNESS, WETNESS, trace, 1);
        field!(WETNESS, COVERAGE, coverage, 1.0);
        field!(WETNESS, DRYING, drying, 0.0);
        (changed, next)
    }
}

static LEASE: Mutex<Option<Lease>> = Mutex::new(None);
type Apply = extern "C" fn(usize, u32, &Values) -> u32;

#[no_mangle]
pub extern "C" fn CyclesDemoSurfaceFrameV1(
    playing: bool,
    world: usize,
    mut available: u32,
    live: &Values,
    apply: Apply,
) -> bool {
    let mut slot = LEASE.lock().unwrap_or_else(|e| e.into_inner());
    if world == 0 {
        AVAILABLE.store(0, Relaxed);
        *slot = None;
        return true;
    }
    let lease = slot.get_or_insert_with(Lease::default);
    if available & WETNESS == 0 {
        // The map no longer has a rain block. Never synthesize one.
        lease.owned &= FROST;
    }
    if !live.coverage.is_finite() || !live.drying.is_finite() {
        available &= !WETNESS;
    }
    let wanted = if playing { REQUEST.load(Relaxed) } else { 0 };
    let (changes, next) = lease.plan(world, available, wanted, *live);
    let done = if changes != 0 {
        apply(world, changes, &next) & changes
    } else {
        0
    };
    let acquiring = (wanted & FROST)
        | if wanted & WETNESS != 0 {
            WETNESS | COVERAGE | DRYING
        } else {
            0
        };
    lease.owned = (lease.owned & !done) | (done & acquiring);
    let failed = changes & !done;
    if failed & !FROST != 0 {
        available &= !WETNESS;
    }
    AVAILABLE.store(if playing { available & !failed } else { 0 }, Relaxed);
    lease.owned == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn apply(_: usize, changes: u32, _: &Values) -> u32 {
        changes
    }

    #[test]
    fn december_demo_pair_requires_verified_images() {
        let mut p=[0;3];
        let mut supported=|c,size,r| CyclesDemoSurfaceProfileV1(c,size,r,0x26B000,&mut p);
        assert!(supported(0x6B171503,0x2996000,0x6B04A82E));
        assert!(!supported(0x6B171504,0x2996000,0x6B04A82E));
        assert!(!supported(0x6B171503,0x2997000,0x6B04A82E));
        assert!(!supported(0x6B171503,0x2996000,0x6B04A82F));
    }

    #[test]
    fn independent_toggles_and_demo_exit() {
        let start = Values {
            coverage: 0.3,
            drying: 0.7,
            ..Values::default()
        };
        let wet = Values {
            trace: 1,
            coverage: 1.0,
            ..Values::default()
        };
        configure(true, true);
        assert!(!CyclesDemoSurfaceFrameV1(true, 17, 3, &start, apply));
        assert_eq!(availability(), 3);
        configure(false, true);
        assert!(!CyclesDemoSurfaceFrameV1(
            true,
            17,
            3,
            &Values { frost: 1, ..wet },
            apply
        ));
        assert_eq!(LEASE.lock().unwrap().as_ref().unwrap().owned, 14);
        extern "C" fn restore(_: usize, bits: u32, v: &Values) -> u32 {
            if bits == 14 && v.coverage == 0.3 && v.drying == 0.7 && v.trace == 0 {
                bits
            } else {
                0
            }
        }
        extern "C" fn failed(_: usize, _: u32, _: &Values) -> u32 {
            0
        }
        assert!(!CyclesDemoSurfaceFrameV1(false, 17, 3, &wet, failed));
        assert!(CyclesDemoSurfaceFrameV1(false, 17, 3, &wet, restore));
        assert_eq!(availability(), 0);
    }

    #[test]
    fn stock_fields_and_world_changes() {
        let mut lease = Lease::default();
        let stock = Values {
            frost: 1,
            trace: 1,
            coverage: 1.0,
            drying: 0.0,
        };
        assert_eq!(lease.plan(1, 3, 3, stock).0, 0);
        lease.owned = 15;
        let edited = Values {
            coverage: 0.5,
            ..stock
        };
        assert_eq!(lease.plan(1, 3, 0, edited).0, 11);
        assert_eq!(lease.plan(2, 3, 0, stock).0, 0);
    }
}
