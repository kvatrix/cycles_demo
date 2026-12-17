//! Demo light snapshots. All times are absolute demo ticks (64 Hz).
use std::sync::{Mutex, MutexGuard};

const FLASH: [f32; 4] = [0.35, 12000., 350., 16.];
const HE: [f32; 4] = [0.3, 9000., 650., 48.];
const LIMIT: usize = 32;
type Point = [f32; 3];

#[derive(Default)]
struct Settings {
    mask: u32,
    reset: u32,
    params: [[f32; 4]; 2],
    available: u32,
}
static SETTINGS: Mutex<Settings> = Mutex::new(Settings {
    mask: 0,
    reset: 0,
    params: [FLASH, HE],
    available: 0,
});
fn settings() -> MutexGuard<'static, Settings> {
    SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
}

fn clean(mut p: [f32; 4], fallback: [f32; 4]) -> [f32; 4] {
    for (i, (lo, hi)) in [(0.05, 5.), (0., 100000.), (8., 2048.), (0.1, 128.)]
        .into_iter()
        .enumerate()
    {
        p[i] = if p[i].is_finite() {
            p[i].clamp(lo, hi)
        } else {
            fallback[i]
        };
    }
    p
}

pub fn configure(
    enabled: bool,
    flash: bool,
    he: bool,
    molly: bool,
    flash_params: [f32; 4],
    he_params: [f32; 4],
) {
    let mask = if enabled {
        flash as u32 | (he as u32) << 1 | (molly as u32) << 2
    } else {
        0
    };
    let mut s = settings();
    s.reset |= s.mask & !mask;
    s.mask = mask;
    s.params = [clean(flash_params, FLASH), clean(he_params, HE)];
}

/// Ready routes, not requested routes: Flash=1, HE=2, Molotov=4.
pub fn availability() -> u32 {
    settings().available
}
pub fn clear() {
    let mut s = settings();
    s.reset = 7;
    s.available = 0;
}

#[repr(C)]
pub struct Event {
    sequence: u64,
    kind: u32,
    tick: i32,
    position: Point,
}
#[repr(C)]
pub struct Sample {
    handle: u32,
    kind: u32,
    begin: i32,
    count: u32,
    lifetime: f32,
    ending: u32,
    positions: [Point; 64],
    burning: [u8; 64],
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Light {
    id: u64,
    effect: u32,
    position: Point,
    energy: Point,
    normal: Point,
}
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Burst(u32, u64),
    Fire(u32, u32, i32, u32),
}
impl Source {
    fn bit(self) -> u32 {
        match self {
            Self::Burst(k, _) => 1 << (k - 1),
            Self::Fire(..) => 4,
        }
    }
}
#[derive(Clone, Copy)]
struct Cue {
    source: Source,
    born: f64,
    seen: f64,
    params: [f32; 4],
    light: Light,
}
#[derive(Default)]
struct Timeline {
    clock: Option<(i32, u64)>,
    serial: u64,
    slots: [Option<Cue>; LIMIT],
    recent: std::collections::VecDeque<Source>,
}
static TIMELINE: std::sync::LazyLock<Mutex<Timeline>> =
    std::sync::LazyLock::new(|| Mutex::new(Timeline::default()));

fn valid(p: Point) -> bool {
    p.iter().all(|v| v.is_finite() && v.abs() <= 32768.)
}
fn distance(a: Point, b: Point) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}
// SourceMVM farthest-first seeds, then snap centroids to actual burning cells.
fn anchors(points: &[Point]) -> Vec<Point> {
    if points.len() <= 4 {
        return points.to_vec();
    }
    let mut seeds = vec![points[0]];
    for _ in 1..4 {
        let mut far = 0.;
        let mut best = points[0];
        for &p in points {
            let d = seeds
                .iter()
                .map(|&q| distance(p, q))
                .fold(f32::INFINITY, f32::min);
            if d > far {
                far = d;
                best = p;
            }
        }
        if far < 1. {
            break;
        }
        seeds.push(best);
    }
    for _ in 0..4 {
        let mut groups = vec![Vec::new(); seeds.len()];
        for &p in points {
            let i = (0..seeds.len())
                .min_by(|&a, &b| distance(p, seeds[a]).total_cmp(&distance(p, seeds[b])))
                .unwrap();
            groups[i].push(p);
        }
        for (seed, g) in seeds.iter_mut().zip(groups) {
            if g.is_empty() {
                continue;
            }
            let c = std::array::from_fn(|i| g.iter().map(|p| p[i]).sum::<f32>() / g.len() as f32);
            *seed = *g
                .iter()
                .min_by(|&&a, &&b| distance(a, c).total_cmp(&distance(b, c)))
                .unwrap();
        }
    }
    seeds
}
fn smooth(t: f64) -> f32 {
    let t = t.clamp(0., 1.) as f32;
    t * t * (3. - 2. * t)
}
fn fire(t: f64, seed: u32) -> f32 {
    let value = |cell: u32| {
        let mut h = cell ^ seed;
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846ca68b);
        h ^= h >> 16;
        (h & 0xffff) as f32 / 32767.5 - 1.
    };
    let noise = |t: f64| {
        let i = t.floor() as u32;
        value(i) + (value(i + 1) - value(i)) * smooth(t.fract())
    };
    0.88 + 0.30 * noise(t * 6.1) + 0.14 * noise(t * 12.7) + 0.10 * noise(t * 1.9)
}
impl Timeline {
    fn add(&mut self, mut cue: Cue) {
        if let Some(slot) = self.slots.iter_mut().find(|s| s.is_none()) {
            self.serial = self.serial.wrapping_add(1).max(1);
            cue.light.id = self.serial;
            *slot = Some(cue);
        }
    }
    fn sample(&mut self, s: &Sample, t: f64) {
        if matches!(s.handle, 0 | u32::MAX) || s.kind > 2 || s.count > 64 || s.ending != 0 {
            return;
        }
        let area = s.kind == 0;
        let begin = if area { s.begin } else { 0 };
        let born = if area { begin as f64 / 64. } else { t };
        if area
            && (begin <= 0 || !s.lifetime.is_finite() || t < born || t >= born + s.lifetime as f64)
        {
            return;
        }
        let cells: Vec<_> = s.positions[..s.count as usize]
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(i, p)| (valid(p) && (!area || s.burning[i] != 0)).then_some(p))
            .collect();
        if cells.is_empty() {
            return;
        }
        let points = if area {
            anchors(&cells)
        } else {
            vec![cells[0]]
        };
        let faces = if area { 2 } else { 1 };
        let params = if area {
            let power = (1000. + 100. * cells.len() as f32 / points.len() as f32).min(2800.);
            [0., power * 0.35 / (points.len() * faces) as f32, 260., 48.]
        } else {
            [0., 900., 220., 16.]
        };
        for (i, mut position) in points.into_iter().enumerate() {
            if area {
                position[2] += 24.;
            }
            for f in 0..faces {
                let source = Source::Fire(s.handle, s.kind, begin, (i * faces + f) as u32);
                if let Some(c) = self.slots.iter_mut().flatten().find(|c| c.source == source) {
                    c.seen = t;
                    c.light.position = position;
                    c.params = params;
                } else {
                    let normal = [0., 0., if f == 0 { -1. } else { 1. }];
                    self.add(Cue {
                        source,
                        born,
                        seen: t,
                        params,
                        light: Light {
                            position,
                            normal,
                            effect: if area { 2 } else { 1 },
                            ..Light::default()
                        },
                    });
                }
            }
        }
    }
    fn frame(
        &mut self,
        tick: i32,
        seek: u64,
        s: &Settings,
        events: &[Event],
        samples: &[Sample],
        out: &mut [Light; LIMIT],
    ) {
        out.fill(Light::default());
        let t = tick as f64 / 64.;
        let jump = self.clock.is_some_and(|(prev, key)| {
            key != seek || tick < prev || tick.saturating_sub(prev) > 64
        });
        self.clock = Some((tick, seek));
        let mask = s.mask & s.available;
        let reset = if jump { 7 } else { s.reset | !mask };
        self.recent.retain(|k| k.bit() & reset == 0);
        for slot in &mut self.slots {
            if let Some(c) = slot {
                if c.source.bit() & reset != 0
                    || (matches!(c.source, Source::Burst(..)) && t - c.born >= c.params[0] as f64)
                {
                    *slot = None;
                }
            }
        }
        for e in events {
            if !(1..=2).contains(&e.kind)
                || e.sequence == 0
                || !valid(e.position)
                || e.tick < 0
                || !(0..=16).contains(&tick.saturating_sub(e.tick))
            {
                continue;
            }
            let source = Source::Burst(e.kind, e.sequence);
            if mask & source.bit() == 0 || self.recent.contains(&source) {
                continue;
            }
            let born = e.tick as f64 / 64.;
            let params = s.params[e.kind as usize - 1];
            if t - born >= params[0] as f64 {
                continue;
            }
            if self.recent.len() == 128 {
                self.recent.pop_front();
            }
            self.recent.push_back(source);
            self.add(Cue {
                source,
                born,
                seen: t,
                params,
                light: Light {
                    effect: e.kind - 1,
                    position: e.position,
                    ..Light::default()
                },
            });
        }
        if mask & 4 != 0 {
            for sample in samples {
                self.sample(sample, t);
            }
        }
        for (slot, dst) in self.slots.iter_mut().zip(out) {
            let Some(c) = *slot else { continue };
            let [life, power, range, radius] = c.params;
            let gain = match c.source {
                Source::Burst(..) => (1. - (t - c.born) as f32 / life).clamp(0., 1.).powi(2),
                Source::Fire(handle, _, _, i) => {
                    if t - c.seen >= 0.24 {
                        *slot = None;
                        continue;
                    }
                    let envelope =
                        smooth((t - c.born) / 0.18) * (1. - smooth((t - c.seen - 0.06) / 0.18));
                    envelope
                        * (0.85 * fire(t, handle)
                            + 0.15 * fire(t, handle ^ 0x9e3779b9u32.wrapping_mul(i + 1)))
                }
            };
            *dst = Light {
                energy: [power * gain, range, radius],
                ..c.light
            };
        }
    }
}

#[no_mangle]
pub extern "C" fn CyclesDemoBurstsWantedV1() -> u32 {
    settings().mask
}
#[no_mangle]
pub extern "C" fn CyclesDemoBurstsClearV1() {
    clear();
    *TIMELINE.lock().unwrap_or_else(|e| e.into_inner()) = Timeline::default();
}
#[no_mangle]
pub extern "C" fn CyclesDemoBurstsReadyV1(mask: u32) {
    settings().available = mask & 7;
}

/// # Safety
/// Native game thread supplies fixed-size non-overlapping input and output buffers.
#[no_mangle]
pub unsafe extern "C" fn CyclesDemoBurstsFrameV1(
    tick: i32,
    seek: u64,
    ready: u32,
    events: &[Event; 64],
    n: u32,
    samples: &[Sample; 64],
    m: u32,
    out: &mut [Light; LIMIT],
) {
    let mut s = settings();
    s.available = if tick < 0 { 0 } else { ready & 7 };
    TIMELINE.lock().unwrap_or_else(|e| e.into_inner()).frame(
        tick,
        seek,
        &s,
        &events[..n.min(64) as usize],
        &samples[..m.min(64) as usize],
        out,
    );
    s.reset = 0;
}

#[cfg(test)]
mod tests {
    use super::*;
    fn enabled() -> Settings {
        Settings {
            mask: 7,
            reset: 0,
            params: [FLASH, HE],
            available: 7,
        }
    }
    #[test]
    fn replay_pause_seek_and_disable() {
        let mut state = Timeline::default();
        let mut out = [Light::default(); LIMIT];
        let mut s = enabled();
        let events = [1, 2].map(|kind| Event {
            sequence: 42,
            kind,
            tick: 640,
            position: [1., 2., 3.],
        });
        state.frame(640, 1, &s, &events, &[], &mut out);
        assert_eq!(out[0].energy, [12000., 350., 16.]);
        assert_eq!(out[1].energy, [9000., 650., 48.]);
        let id = out[0].id;
        state.frame(640, 1, &s, &events, &[], &mut out);
        assert_eq!(out[0].id, id);
        assert_eq!(out[2].id, 0);
        state.frame(648, 1, &s, &[], &[], &mut out);
        assert!((out[0].energy[0] - 12000. * (1. - 0.125 / 0.35f32).powi(2)).abs() < 0.01);
        s.mask = 1;
        state.frame(648, 1, &s, &[], &[], &mut out);
        assert_eq!(out[1].id, 0);
        state.frame(648, 2, &s, &[], &[], &mut out);
        assert_eq!(out[0].id, 0);
        state.frame(640, 2, &s, &events, &[], &mut out);
        assert_ne!(out[0].id, id);
        state.frame(663, 2, &s, &[], &[], &mut out);
        assert_eq!(out[0].id, 0);
    }
    #[test]
    fn burning_cells_form_opposing_faces_and_fade_after_removal() {
        let mut state = Timeline::default();
        let mut out = [Light::default(); LIMIT];
        let mut sample = Sample {
            handle: 123,
            kind: 0,
            begin: 640,
            count: 6,
            lifetime: 7.,
            ending: 0,
            positions: [[0.; 3]; 64],
            burning: [1; 64],
        };
        for i in 0..6 {
            sample.positions[i][0] = i as f32 * 100.;
        }
        state.frame(704, 1, &enabled(), &[], &[sample], &mut out);
        assert_eq!(out.iter().filter(|l| l.id != 0).count(), 8);
        for pair in out[..8].chunks_exact(2) {
            assert_eq!(pair[0].position, pair[1].position);
            assert_eq!(pair[0].position[2], 24.);
            assert_eq!(pair[0].normal[2], -pair[1].normal[2]);
            assert!(pair[0].energy[0] > 0.);
        }
        state.frame(720, 1, &enabled(), &[], &[], &mut out);
        assert!(out.iter().all(|l| l.id == 0));
    }
}
