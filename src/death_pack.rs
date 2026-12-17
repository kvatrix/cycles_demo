//! Read-only MVMDANIM v9 library. Poses stay in clip space.

use glam::{Quat, Vec3};
use std::{path::Path, sync::OnceLock};

const BODIES: usize = 15;
const HEADER: usize = 28;
const ENTRY: usize = 60 + BODIES * 12;
const BODY: usize = 7 * 4;
const FRAME: usize = BODIES * BODY;
const MANUAL: u32 = 12;
const REST: [(Vec3, Quat); BODIES] = [(Vec3::ZERO, Quat::IDENTITY); BODIES];

struct Clip {
    name: String,
    source: u32,
    category: u32,
    side: u32,
    stance: u32,
    frames: usize,
    start: usize,
    base: [Vec3; BODIES],
}

struct Pack {
    bytes: Vec<u8>,
    fps: f32,
    clips: Vec<Clip>,
}

static PACK: OnceLock<Option<Pack>> = OnceLock::new();

/// The first attempt is final, including a missing or invalid file.
pub fn load(path: &Path) {
    PACK.get_or_init(|| Pack::parse(std::fs::read(path).ok()?));
}

fn pack() -> Option<&'static Pack> {
    PACK.get()?.as_ref()
}

pub fn available() -> bool {
    pack().is_some_and(|p| p.clips.iter().any(|c| c.category != MANUAL))
}

pub fn has_source(source: u32) -> bool {
    pack().is_some_and(|p| {
        p.clips
            .iter()
            .any(|c| c.source == source && c.category != MANUAL)
    })
}

pub fn pick(source: u32, category: u32, side: u32, stance: u32, key: u32) -> Option<usize> {
    pack()?.pick(source, category, side, stance, key)
}

pub fn name(index: usize) -> &'static str {
    pack()
        .and_then(|p| p.clips.get(index))
        .map_or("", |c| c.name.as_str())
}

pub fn duration(index: usize) -> f32 {
    pack().map_or(0.0, |p| p.duration(index))
}

pub fn sample(index: usize, seconds: f32) -> [(Vec3, Quat); 15] {
    pack().map_or(REST, |p| p.sample(index, seconds))
}

// Only called on complete records after validating their byte ranges.
fn word(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

fn float(data: &[u8], at: usize) -> f32 {
    f32::from_bits(word(data, at))
}

fn xyz(data: &[u8], at: usize) -> Vec3 {
    Vec3::new(float(data, at), float(data, at + 4), float(data, at + 8))
}

impl Pack {
    fn parse(bytes: Vec<u8>) -> Option<Self> {
        let header = bytes.get(..HEADER)?;
        let count = word(header, 12) as usize;
        let fps = float(header, 20);
        if &header[..8] != b"MVMDANIM"
            || word(header, 8) != 9
            || word(header, 16) != BODIES as u32
            || count > 4096
            || !(fps > 1.0 && fps < 240.0)
        {
            return None;
        }

        let payload = HEADER + count * ENTRY;
        let table = bytes.get(HEADER..payload)?;
        if (bytes.len() - payload) % 4 != 0 {
            return None;
        }
        let mut clips = Vec::with_capacity(count);
        for entry in table.chunks_exact(ENTRY) {
            let source = word(entry, 32);
            let category = word(entry, 36);
            let frames = word(entry, 40) as usize;
            let offset = word(entry, 44) as usize;
            let side = word(entry, 48);
            let stance = word(entry, 52);
            let weapon = word(entry, 56);
            let start = payload.checked_add(offset)?;
            if source >= 4
                || category > MANUAL
                || side >= 5
                || stance >= 4
                || weapon >= 4
                || frames < 2
                || offset % 4 != 0
                || frames > bytes.len().checked_sub(start)? / FRAME
            {
                return None;
            }
            let base = std::array::from_fn(|i| xyz(entry, 60 + i * 12));
            if base.iter().any(|v| !v.is_finite()) {
                return None;
            }
            let end = entry[..32].iter().position(|&b| b == 0).unwrap_or(32);
            clips.push(Clip {
                name: String::from_utf8_lossy(&entry[..end]).into_owned(),
                source,
                category,
                side,
                stance,
                frames,
                start,
                base,
            });
        }
        Some(Self { bytes, fps, clips })
    }

    fn pick(&self, source: u32, category: u32, side: u32, stance: u32, key: u32) -> Option<usize> {
        if category >= MANUAL || side >= 5 {
            return None;
        }
        // Head <-> neck, fire -> explosion, then torso and generic.
        let related = match category {
            1 => 2,
            2 => 1,
            10 => 8,
            _ => category,
        };
        let chain = [category, related, 3, 0];
        let candidates = self.clips.iter().enumerate().filter_map(|(i, c)| {
            if c.source != source || c.stance != stance {
                return None;
            }
            let area = chain.iter().position(|&tag| tag == c.category)?;
            let direction = if side != 0 && c.side == side {
                0
            } else if side == 0 || c.side == 0 {
                1
            } else {
                2
            };
            Some(((area, direction), i))
        });
        let best = candidates.clone().map(|(rank, _)| rank).min()?;
        let mut pool = candidates.filter_map(|(rank, i)| (rank == best).then_some(i));
        let count = pool.clone().count();
        pool.nth(scramble(key) as usize % count)
    }

    fn duration(&self, index: usize) -> f32 {
        self.clips
            .get(index)
            .map_or(0.0, |c| (c.frames - 1) as f32 / self.fps)
    }

    fn sample(&self, index: usize, seconds: f32) -> [(Vec3, Quat); BODIES] {
        let Some(c) = self.clips.get(index) else {
            return REST;
        };
        let last = c.frames - 1;
        let f = if seconds >= self.duration(index) {
            last as f64
        } else {
            (seconds.max(0.0) as f64 * self.fps as f64).min(last as f64)
        };
        let a = f as usize;
        let b = (a + 1).min(last);
        let t = f.fract() as f32;
        std::array::from_fn(|i| {
            let read = |frame: usize| {
                let at = c.start + frame * FRAME + i * BODY;
                let q =
                    Quat::from_array(std::array::from_fn(|j| float(&self.bytes, at + 12 + j * 4)));
                (xyz(&self.bytes, at), q)
            };
            let (da, qa) = read(a);
            let (db, qb) = read(b);
            let pos = c.base[i] + da.lerp(db, t);
            let pos = if pos.is_finite() { pos } else { c.base[i] };
            // Absolute xyzw, shortest-path normalized linear interpolation.
            let qb = if qa.dot(qb) < 0.0 { -qb } else { qb };
            let q = qa * (1.0 - t) + qb * t;
            let len = q.length_squared();
            let rot = if len.is_finite() && len > 1e-16 {
                q.normalize()
            } else {
                Quat::IDENTITY
            };
            (pos, rot)
        })
    }
}

fn scramble(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic(tags: &[[u32; 4]]) -> Vec<u8> {
        let mut bytes = b"MVMDANIM".to_vec();
        for n in [9, tags.len() as u32, 15, 2.0f32.to_bits(), 0] {
            bytes.extend(n.to_le_bytes());
        }
        for (i, &[source, category, side, stance]) in tags.iter().enumerate() {
            let mut name = [0; 32];
            name[..4].copy_from_slice(b"test");
            bytes.extend(name);
            for n in [source, category, 2, i as u32 * 840, side, stance, 0] {
                bytes.extend(n.to_le_bytes());
            }
            for body in 0..15 {
                for v in [body as f32, 10.0, 20.0] {
                    bytes.extend(v.to_le_bytes());
                }
            }
        }
        for i in 0..tags.len() {
            for (dy, z, w) in [(0.0, 0.0, 1.0), (4.0, -0.6, -0.8)] {
                for _ in 0..15 {
                    for v in [i as f32, dy, 0.0, 0.0, 0.0, z, w] {
                        bytes.extend(v.to_le_bytes());
                    }
                }
            }
        }
        bytes
    }

    #[test]
    fn samples_second_payload_with_base_and_shortest_rotation() {
        let p = Pack::parse(synthetic(&[[0; 4]; 2])).unwrap();
        assert_eq!(p.clips[1].name, "test");
        assert_eq!(p.duration(1), 0.5);
        let (pos, q) = p.sample(1, 0.25)[14];
        assert_eq!(pos, Vec3::new(15.0, 12.0, 20.0));
        let expected = Quat::from_xyzw(0.0, 0.0, 0.3, 0.9).normalize();
        assert!(q.abs_diff_eq(expected, 1e-6));
        assert_eq!(p.sample(1, -1.0)[0].0.y, 10.0);
        assert_eq!(p.sample(1, f32::NAN), p.sample(1, 0.0));
        assert_eq!(p.sample(1, 9.0)[0].0.y, 14.0);
        assert_eq!(p.sample(2, 0.0), REST);
    }

    #[test]
    fn ranks_area_before_side_and_never_relaxes_source_or_stance() {
        let p = Pack::parse(synthetic(&[
            [3, 3, 1, 2],
            [3, 2, 2, 2],
            [3, 2, 0, 2],
            [3, 2, 3, 2],
            [3, 12, 1, 1],
            [0, 8, 2, 0],
        ]))
        .unwrap();
        assert_eq!(p.pick(3, 1, 1, 2, 0), Some(2));
        assert_eq!(p.pick(3, 2, 3, 2, 0), Some(3));
        assert_eq!(p.pick(3, 5, 1, 2, 0), Some(0));
        assert_eq!(p.pick(0, 10, 4, 0, 0), Some(5));
        assert_eq!(p.pick(3, 2, 1, 1, 0), None);
        assert_eq!(p.pick(2, 2, 1, 2, 0), None);
        assert_eq!(p.pick(3, MANUAL, 1, 1, 0), None);
        assert_eq!(p.pick(3, 2, 0, 2, 0), Some(1));
        assert_eq!(p.pick(3, 2, 0, 2, 1), Some(2));
    }

    #[test]
    fn rejects_truncation_and_invalid_records() {
        let bytes = synthetic(&[[0; 4]]);
        for len in [0, 27, 267, bytes.len() - 4, bytes.len() - 1] {
            assert!(Pack::parse(bytes[..len].to_vec()).is_none());
        }
        for (at, value) in [
            (0, 0u32),
            (8, 8),
            (12, 4097),
            (16, 14),
            (20, f32::NAN.to_bits()),
            (60, 4),
            (64, 13),
            (68, 1),
            (68, u32::MAX),
            (72, 1),
            (72, u32::MAX - 3),
            (76, 5),
            (80, 4),
            (84, 4),
        ] {
            let mut bad = bytes.clone();
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(Pack::parse(bad).is_none(), "offset {at}");
        }
    }
}
