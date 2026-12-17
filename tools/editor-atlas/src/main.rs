//! From cycles_demo: cargo run --release --manifest-path tools/editor-atlas/Cargo.toml -- <pak01_dir.vpk> <generated catalog.rs>
//! For gloves only, replace <generated catalog.rs> with --gloves.
use image::{imageops, RgbaImage};
use serde_json::Value;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};

const W: u32 = 192;
const H: u32 = 112;
const COLS: u32 = 32;

fn u16at(b: &[u8], i: usize) -> usize {
    u16::from_le_bytes(b[i..i + 2].try_into().unwrap()) as usize
}
fn u32at(b: &[u8], i: usize) -> usize {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as usize
}
fn string<'a>(b: &'a [u8], i: &mut usize) -> &'a str {
    let start = *i;
    *i += b[start..].iter().position(|&x| x == 0).unwrap() + 1;
    std::str::from_utf8(&b[start..*i - 1]).unwrap()
}
struct Entry {
    part: usize,
    offset: usize,
    len: usize,
}
fn index(b: &[u8]) -> HashMap<&str, Entry> {
    assert_eq!(u32at(b, 0), 0x55aa1234);
    assert_eq!(u32at(b, 4), 2);
    let mut i = 28;
    let mut result = HashMap::new();
    loop {
        let ext = string(b, &mut i);
        if ext.is_empty() {
            break;
        }
        loop {
            let folder = string(b, &mut i);
            if folder.is_empty() {
                break;
            }
            loop {
                let name = string(b, &mut i);
                if name.is_empty() {
                    break;
                }
                let preload = u16at(b, i + 4);
                if ext == "vtex_c"
                    && matches!(
                        folder,
                        "panorama/images/econ/default_generated"
                            | "panorama/images/econ/weapons/base_weapons"
                    )
                {
                    assert_eq!(preload, 0);
                    result.insert(
                        name,
                        Entry {
                            part: u16at(b, i + 6),
                            offset: u32at(b, i + 8),
                            len: u32at(b, i + 12),
                        },
                    );
                }
                i += 18 + preload;
            }
        }
    }
    result
}

fn texture(b: &[u8]) -> RgbaImage {
    let block = (0..u32at(b, 12))
        .map(|n| 8 + u32at(b, 8) + 12 * n)
        .find(|&i| &b[i..i + 4] == b"DATA")
        .unwrap();
    let d = block + 4 + u32at(b, block + 4);
    let (w, h) = (u16at(b, d + 20), u16at(b, d + 22));
    let mut size = w * h * 4;
    let extras = d + 32 + u32at(b, d + 32);
    for j in 0..u32at(b, d + 36) {
        let i = extras + j * 12;
        if u32at(b, i) == 4 {
            let offset = i + 4 + u32at(b, i + 4);
            size = u32at(b, offset + 4 + u32at(b, offset + 4));
        }
    }
    if b[d + 26] == 16 {
        return image::load_from_memory(&b[u32at(b, 0)..])
            .unwrap()
            .into_rgba8();
    }
    let data = &b[b.len() - size..];
    let mut pixels = if size == w * h * 4 {
        data.to_vec()
    } else {
        lz4_flex::decompress(data, w * h * 4).unwrap()
    };
    assert_eq!(pixels.len(), w * h * 4, "format {}", b[d + 26]);
    match b[d + 26] {
        28 => pixels.chunks_exact_mut(4).for_each(|bgra| bgra.swap(0, 2)),
        4 => (),
        format => panic!("unsupported inventory texture format {format}"),
    }
    RgbaImage::from_raw(w as u32, h as u32, pixels).unwrap()
}
fn tile(mut img: RgbaImage) -> RgbaImage {
    let (mut l, mut t) = img.dimensions();
    let (mut r, mut b) = (0, 0);
    for (x, y, p) in img.enumerate_pixels_mut() {
        if p[3] > 15 {
            l = l.min(x);
            t = t.min(y);
            r = r.max(x + 1);
            b = b.max(y + 1)
        }
        for i in 0..3 {
            p[i] = ((p[i] as u16 * p[3] as u16 + 127) / 255) as u8;
        }
    }
    assert!(r > l && b > t);
    let scale = ((W - 8) as f32 / (r - l) as f32).min((H - 8) as f32 / (b - t) as f32);
    let mut scaled = imageops::resize(
        &*imageops::crop_imm(&img, l, t, r - l, b - t),
        ((r - l) as f32 * scale).round() as u32,
        ((b - t) as f32 * scale).round() as u32,
        imageops::FilterType::Lanczos3,
    );
    for p in scaled.pixels_mut() {
        if p[3] != 0 {
            for i in 0..3 {
                p[i] = ((p[i] as u16 * 255) / p[3] as u16).min(255) as u8;
            }
        }
    }
    scaled
}
fn glove_keys() -> Vec<String> {
    // build.rs emits IDs in gloves.json order, starting a family at each boundary.
    let rows: Vec<(String, Value)> =
        serde_json::from_slice(&fs::read("gloves.json").unwrap()).unwrap();
    let kits: Value =
        serde_json::from_slice(&fs::read("assets_tools/finishes.json").unwrap()).unwrap();
    let mut previews = Vec::new();
    let mut finishes = Vec::new();
    let mut previous = "";
    for (name, _) in &rows {
        let (family, finish) = name.split_once(" / ").unwrap();
        let key = if family == "Hard Knuckle" {
            match finish {
                "Olive" | "Black" => "ct_gloves_png".to_owned(),
                _ => panic!("unknown {name}"),
            }
        } else {
            let model = format!("agents/models/shared/arms/glove_{family}/glove_{family}.vmdl");
            let kit = kits[model]
                .as_array()
                .unwrap()
                .iter()
                .find(|pair| pair[1] == finish)
                .unwrap_or_else(|| panic!("missing {name}"));
            let base = match family {
                "bloodhound" | "brokenfang" | "hydra" => format!("studded_{family}_gloves"),
                "handwrap" => "leather_handwraps".to_owned(),
                _ => format!("{family}_gloves"),
            };
            format!("{base}_{}_light_png", kit[0].as_str().unwrap())
        };
        if family != previous {
            previews.push(key.clone());
            previous = family;
        }
        finishes.push(key);
    }
    assert_eq!((previews.len(), finishes.len()), (9, 73));
    previews.extend(finishes);
    previews
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let pak = Path::new(&args[1]);
    let dir = fs::read(pak).unwrap();
    let entries = index(&dir);
    if args[2] == "--gloves" {
        let keys = glove_keys();
        let mut atlas = render(pak, &entries, &keys, 10);
        // The VPK has no black Hard Knuckle inventory icon. Keep the olive
        // silhouette and specular highlights, darkening the leather midtones.
        assert_eq!(keys[81], "ct_gloves_png");
        let mut black = imageops::crop_imm(&atlas, W, 8 * H, W, H).to_image();
        for p in black.pixels_mut() {
            let y = (54 * p[0] as u32 + 183 * p[1] as u32 + 19 * p[2] as u32) >> 8;
            let gray = ((y + 2 * y * y / 255) / 3) as u8;
            p.0[..3].fill(gray);
        }
        imageops::replace(&mut atlas, &black, W.into(), (8 * H).into());
        atlas.save("dist/assets/editor/gloves.png").unwrap();
        println!("9 previews; 71 finish icons, Hard Knuckle Olive = CT base, Black = recolor");
        return;
    }
    let catalog = fs::read_to_string(&args[2]).unwrap();
    let array = |name: &str| {
        catalog
            .split_once(&format!("const {name}:"))
            .unwrap()
            .1
            .split_once("=&")
            .unwrap()
            .1
            .split_once(';')
            .unwrap()
            .0
    };
    let models: Vec<String> = serde_json::from_str(array("FINISH_MODELS")).unwrap();
    let ids: Vec<usize> = serde_json::from_str(array("FINISH_MODEL_ID")).unwrap();
    let kits: Vec<_> = array("RECIPES")
        .split("(\"")
        .skip(1)
        .map(|s| s.split_once('"').unwrap().0)
        .collect();
    assert_eq!(ids.len(), kits.len());
    let cache: Value =
        serde_json::from_slice(&fs::read("dist/paint-cache/images/catalog.json").unwrap()).unwrap();
    let names: Vec<_> = models
        .iter()
        .map(|model| {
            let path = model
                .strip_prefix("weapons/models/")
                .unwrap()
                .rsplit_once('/')
                .unwrap()
                .0;
            cache["weapons"]
                .as_object()
                .unwrap()
                .iter()
                .find(|(_, v)| v["model"] == path)
                .unwrap()
                .0
        })
        .collect();
    let mut keys: Vec<_> = names.iter().map(|n| format!("{n}_png")).collect();
    for (&id, kit) in ids.iter().zip(kits) {
        keys.push(format!("{}_{}_light_png", names[id], kit));
    }
    println!("models={} finishes={}", models.len(), ids.len());
    render(pak, &entries, &keys, COLS)
        .save("dist/assets/editor/skins.png")
        .unwrap();
}

fn render(pak: &Path, entries: &HashMap<&str, Entry>, keys: &[String], cols: u32) -> RgbaImage {
    let mut order: Vec<_> = keys.iter().enumerate().collect();
    let missing: Vec<_> = keys
        .iter()
        .filter(|k| !entries.contains_key(k.as_str()))
        .collect();
    println!(
        "slots={} missing={} {:?}",
        keys.len(),
        missing.len(),
        &missing[..missing.len().min(12)]
    );
    assert!(missing.is_empty());
    order.sort_by_key(|(_, key)| {
        let e = &entries[key.as_str()];
        (e.part, e.offset)
    });
    let mut atlas = RgbaImage::new(cols * W, (keys.len() as u32).div_ceil(cols) * H);
    let mut files = HashMap::new();
    for (slot, key) in order {
        let e = &entries[key.as_str()];
        let f = files.entry(e.part).or_insert_with(|| {
            File::open(pak.with_file_name(format!("pak01_{:03}.vpk", e.part))).unwrap()
        });
        f.seek(SeekFrom::Start(e.offset as u64)).unwrap();
        let mut bytes = vec![0; e.len];
        f.read_exact(&mut bytes).unwrap();
        let icon = tile(texture(&bytes));
        let slot = slot as u32;
        imageops::replace(
            &mut atlas,
            &icon,
            (slot % cols * W + (W - icon.width()) / 2).into(),
            (slot / cols * H + (H - icon.height()) / 2).into(),
        );
    }
    println!("{} x {}", atlas.width(), atlas.height());
    atlas
}
