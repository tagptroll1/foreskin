//! FOIC v1 layout, all integers little endian:
//! header (20 bytes): "FOIC", u16 version, u16 reserved, u32 entry count,
//! u32 uncompressed size, u32 compressed size; then one zstd frame holding
//! i32 count and per entry: u16 name length, UTF-8 name, i32 ARGB, i32 PNG length, PNG.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

use super::{IconEntry, IconError, Result};

pub const FORMAT_VERSION: u16 = 1;
pub const MAX_NAME_BYTES: usize = 512;
pub const MAX_PNG_BYTES: usize = 4 * 1024 * 1024;
pub const DEFAULT_COMPRESSION_LEVEL: i32 = 19;

const MAGIC: &[u8; 4] = b"FOIC";
const HEADER_SIZE: usize = 20;

struct Header {
    entry_count: u32,
    uncompressed_size: u32,
    compressed_size: u32,
}

/// True when the file is at least a header long and starts with the FOIC magic.
pub fn is_foic_file(path: impl AsRef<Path>) -> Result<bool> {
    let mut file = File::open(path)?;
    if file.metadata()?.len() < HEADER_SIZE as u64 {
        return Ok(false);
    }
    let mut magic = [0; 4];
    file.read_exact(&mut magic)?;
    Ok(&magic == MAGIC)
}

/// Reads a whole icon cache. `progress` gets `(decoded, total)`: once with 0, then per entry.
pub fn read_foic(path: impl AsRef<Path>, mut progress: impl FnMut(u32, u32)) -> Result<HashMap<String, IconEntry>> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();

    let mut bytes = [0; HEADER_SIZE];
    file.read_exact(&mut bytes).map_err(eof_is_truncated)?;
    let header = parse_header(&bytes)?;

    let expected = HEADER_SIZE as u64 + u64::from(header.compressed_size);
    if file_len < expected {
        return Err(IconError::Truncated);
    }
    if file_len > expected {
        return Err(IconError::LengthMismatch {
            expected,
            actual: file_len,
        });
    }

    progress(0, header.entry_count);
    let payload = zstd::stream::read::Decoder::new(file)?;
    parse_payload(payload, &header, &mut progress)
}

fn parse_header(bytes: &[u8; HEADER_SIZE]) -> Result<Header> {
    if &bytes[..4] != MAGIC {
        return Err(IconError::BadMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != FORMAT_VERSION {
        return Err(IconError::UnsupportedVersion(version));
    }
    let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
    Ok(Header {
        entry_count: word(8),
        uncompressed_size: word(12),
        compressed_size: word(16),
    })
}

fn parse_payload(
    mut payload: impl Read,
    header: &Header,
    progress: &mut impl FnMut(u32, u32),
) -> Result<HashMap<String, IconEntry>> {
    let count = i32::from_le_bytes(read_array(&mut payload)?);
    if u32::try_from(count) != Ok(header.entry_count) {
        return Err(IconError::EntryCountMismatch);
    }
    let count = header.entry_count;
    let mut bytes_read: u64 = 4;

    // The count is untrusted: do not preallocate more than a large preset needs.
    let mut icons = HashMap::with_capacity(count.min(8192) as usize);
    for index in 0..count {
        let name_len = usize::from(u16::from_le_bytes(read_array(&mut payload)?));
        if name_len == 0 || name_len > MAX_NAME_BYTES {
            return Err(IconError::NameLength);
        }
        let name = read_vec(&mut payload, name_len)?;
        // Invalid UTF-8 becomes U+FFFD, as `Encoding.UTF8.GetString` does.
        let name = String::from_utf8_lossy(&name).into_owned();
        let color = u32::from_le_bytes(read_array(&mut payload)?).to_be_bytes();
        let png_len = i32::from_le_bytes(read_array(&mut payload)?);
        let png_len = usize::try_from(png_len)
            .ok()
            .filter(|&len| len <= MAX_PNG_BYTES)
            .ok_or(IconError::PngLength)?;
        let png = read_vec(&mut payload, png_len)?;
        bytes_read += (2 + name_len + 4 + 4 + png_len) as u64;

        match icons.entry(name) {
            Entry::Occupied(entry) => return Err(IconError::DuplicateName(entry.key().clone())),
            Entry::Vacant(entry) => entry.insert(IconEntry { png, color }),
        };
        progress(index + 1, count);
    }

    if bytes_read != u64::from(header.uncompressed_size) {
        return Err(IconError::UncompressedSizeMismatch);
    }
    Ok(icons)
}

fn eof_is_truncated(error: io::Error) -> IconError {
    if error.kind() == io::ErrorKind::UnexpectedEof {
        IconError::Truncated
    } else {
        IconError::Io(error)
    }
}

fn read_array<const N: usize>(reader: &mut impl Read) -> Result<[u8; N]> {
    let mut buffer = [0; N];
    reader.read_exact(&mut buffer).map_err(eof_is_truncated)?;
    Ok(buffer)
}

fn read_vec(reader: &mut impl Read, len: usize) -> Result<Vec<u8>> {
    let mut buffer = vec![0; len];
    reader.read_exact(&mut buffer).map_err(eof_is_truncated)?;
    Ok(buffer)
}

/// Writes `icons` in Foreman's order. All limits are checked before the file is touched.
pub fn write_foic(path: impl AsRef<Path>, icons: &HashMap<String, IconEntry>, level: i32) -> Result<()> {
    let mut entries: Vec<(&String, &IconEntry)> = icons.iter().collect();
    // `StringComparer.Ordinal` orders by UTF-16 code units, not by UTF-8 bytes.
    entries.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));

    let entry_count = entries.len() as u32;
    let mut payload = Vec::new();
    payload.extend_from_slice(&entry_count.to_le_bytes());
    for (name, icon) in entries {
        if name.is_empty() || name.len() > MAX_NAME_BYTES {
            return Err(IconError::WriteNameLength(name.clone()));
        }
        if icon.png.len() > MAX_PNG_BYTES {
            return Err(IconError::WritePngTooLarge(name.clone()));
        }
        payload.extend_from_slice(&(name.len() as u16).to_le_bytes());
        payload.extend_from_slice(name.as_bytes());
        payload.extend_from_slice(&u32::from_be_bytes(icon.color).to_le_bytes());
        payload.extend_from_slice(&(icon.png.len() as u32).to_le_bytes());
        payload.extend_from_slice(&icon.png);
    }

    let compressed = zstd::stream::encode_all(payload.as_slice(), level)?;

    let mut header = Vec::with_capacity(HEADER_SIZE);
    header.extend_from_slice(MAGIC);
    header.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    header.extend_from_slice(&0u16.to_le_bytes());
    header.extend_from_slice(&entry_count.to_le_bytes());
    header.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    header.extend_from_slice(&(compressed.len() as u32).to_le_bytes());

    let mut file = File::create(path)?;
    file.write_all(&header)?;
    file.write_all(&compressed)?;
    Ok(())
}

/// `IconCache.LoadIconCache`: a missing file is an empty cache; `progress` gets whole percents
/// mapped into `start..=end`, each only once. On error the app shows Foreman's
/// "Icon cache unreadable" message and continues with an empty cache.
pub fn load_icon_cache(
    path: impl AsRef<Path>,
    start_percent: i32,
    end_percent: i32,
    mut progress: impl FnMut(i32, &str),
) -> Result<HashMap<String, IconEntry>> {
    let path = path.as_ref();
    if !path.is_file() {
        return Ok(HashMap::new());
    }
    if !is_foic_file(path)? {
        return Err(IconError::BadMagic);
    }
    let mut last = start_percent - 1;
    read_foic(path, |decoded, total| {
        let fraction = f64::from(decoded) / f64::from(total.max(1));
        let percent = start_percent + (f64::from(end_percent - start_percent) * fraction) as i32;
        if percent > last {
            last = percent;
            progress(percent, "Loading Icons...");
        }
    })
}
