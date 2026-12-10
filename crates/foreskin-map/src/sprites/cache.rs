//! Sprites on disk: `<data dir>/maps/sprites/<mod set hash>.fsprites`, zstd-compressed: the
//! length of a JSON header (`u32`, little endian), the header, then the PNG files it lists.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::Variant;

/// Raised whenever sprites are made differently, so older caches are made again.
const FORMAT: u32 = 1;
/// Larger lengths in a file mean it is damaged.
const MAX_LENGTH: u32 = 256 * 1024 * 1024;

/// A cropped picture and where it goes.
#[derive(Debug, Clone, PartialEq)]
pub struct SpriteImage {
    pub png: Vec<u8>,
    /// Pixels.
    pub width: u32,
    pub height: u32,
    /// Size on the map, in tiles.
    pub size: [f32; 2],
    /// Centre relative to the entity's position, in tiles.
    pub shift: [f32; 2],
}

/// The sprites of the entities of one mod set.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpriteSet {
    images: Vec<SpriteImage>,
    /// Entity name, then variant, to an index into `images`.
    entities: BTreeMap<String, BTreeMap<Variant, u32>>,
}

impl SpriteSet {
    /// `None` where the entity has no sprite.
    pub fn get(&self, entity: &str, variant: Variant) -> Option<&SpriteImage> {
        let index = *self.entities.get(entity)?.get(&variant)?;
        self.images.get(index as usize)
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub(super) fn add_image(&mut self, image: SpriteImage) -> u32 {
        self.images.push(image);
        (self.images.len() - 1) as u32
    }

    pub(super) fn insert(&mut self, entity: &str, variant: Variant, image: u32) {
        self.entities
            .entry(entity.to_string())
            .or_default()
            .insert(variant, image);
    }
}

#[derive(Serialize, Deserialize)]
struct Header {
    format: u32,
    entities: Vec<(String, Variant, u32)>,
    images: Vec<ImageHeader>,
}

#[derive(Serialize, Deserialize)]
struct ImageHeader {
    bytes: u32,
    width: u32,
    height: u32,
    size: [f32; 2],
    shift: [f32; 2],
}

/// FNV-1a over the sorted `name@version` list: the same on every run and build.
fn mod_set_hash(mods: &BTreeMap<String, String>) -> u64 {
    mods.iter()
        .flat_map(|(name, version)| [name.as_str(), "@", version, "\n"])
        .flat_map(str::bytes)
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
        })
}

pub fn path(data_dir: &Path, mods: &BTreeMap<String, String>) -> PathBuf {
    let name = format!("{:016x}.fsprites", mod_set_hash(mods));
    data_dir.join("maps").join("sprites").join(name)
}

/// The cached sprites of a mod set. An unreadable or outdated cache is a miss.
pub fn load(data_dir: &Path, mods: &BTreeMap<String, String>) -> Option<SpriteSet> {
    let path = path(data_dir, mods);
    match read(&path) {
        Ok(set) => set,
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("Ignoring the sprite cache {}: {error}", path.display());
            }
            None
        }
    }
}

fn read_block(reader: &mut impl Read, length: u32) -> io::Result<Vec<u8>> {
    if length > MAX_LENGTH {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "a length is too large"));
    }
    let mut block = vec![0; length as usize];
    reader.read_exact(&mut block)?;
    Ok(block)
}

/// `None` for another format.
fn read(path: &Path) -> io::Result<Option<SpriteSet>> {
    let mut reader = zstd::Decoder::new(File::open(path)?)?;
    let mut length = [0; 4];
    reader.read_exact(&mut length)?;
    let header = read_block(&mut reader, u32::from_le_bytes(length))?;
    let header: Header = serde_json::from_slice(&header)?;
    if header.format != FORMAT {
        return Ok(None);
    }
    let mut set = SpriteSet::default();
    for image in header.images {
        let png = read_block(&mut reader, image.bytes)?;
        set.add_image(SpriteImage {
            png,
            width: image.width,
            height: image.height,
            size: image.size,
            shift: image.shift,
        });
    }
    for (entity, variant, image) in header.entities {
        set.insert(&entity, variant, image);
    }
    Ok(Some(set))
}

pub fn store(data_dir: &Path, mods: &BTreeMap<String, String>, set: &SpriteSet) -> io::Result<()> {
    let path = path(data_dir, mods);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut entities = Vec::new();
    for (name, variants) in &set.entities {
        entities.extend(variants.iter().map(|(v, image)| (name.clone(), *v, *image)));
    }
    let header = Header {
        format: FORMAT,
        entities,
        images: set
            .images
            .iter()
            .map(|image| ImageHeader {
                bytes: image.png.len() as u32,
                width: image.width,
                height: image.height,
                size: image.size,
                shift: image.shift,
            })
            .collect(),
    };
    let header = serde_json::to_vec(&header)?;
    // Written aside and renamed, so a crash never leaves half a cache.
    let partial = path.with_extension("fsprites.part");
    // The images are compressed already.
    let mut writer = zstd::Encoder::new(File::create(&partial)?, 1)?;
    writer.write_all(&(header.len() as u32).to_le_bytes())?;
    writer.write_all(&header)?;
    for image in &set.images {
        writer.write_all(&image.png)?;
    }
    writer.finish()?;
    fs::rename(partial, path)
}
