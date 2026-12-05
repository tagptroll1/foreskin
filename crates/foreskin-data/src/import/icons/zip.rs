//! The part of the zip format mod archives need: the central directory (with zip64) and
//! stored or deflated entries.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use flate2::read::DeflateDecoder;

const END_OF_DIRECTORY: u32 = 0x0605_4b50;
const ZIP64_END: u32 = 0x0606_4b50;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
const DIRECTORY_ENTRY: u32 = 0x0201_4b50;
const LOCAL_HEADER: u32 = 0x0403_4b50;

/// No image or mod file Foreman reads comes close to this.
const MAX_ENTRY: u64 = 256 * 1024 * 1024;

#[derive(Debug, Clone)]
pub(super) struct ZipEntry {
    /// Path inside the archive, `/` separated; folders end in `/`.
    pub name: String,
    method: u16,
    compressed: u64,
    offset: u64,
}

pub(super) struct ZipArchive {
    file: File,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Little endian number of `N` bytes at `at`.
fn number<const N: usize>(bytes: &[u8], at: usize) -> io::Result<u64> {
    let slice = bytes
        .get(at..at + N)
        .ok_or_else(|| invalid("zip record is truncated"))?;
    Ok(slice.iter().rev().fold(0, |value, &b| (value << 8) | u64::from(b)))
}

fn read_at(file: &mut File, offset: u64, length: u64) -> io::Result<Vec<u8>> {
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(length).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != length {
        return Err(invalid("zip file is truncated"));
    }
    Ok(bytes)
}

/// Offset and size of the central directory.
fn find_directory(file: &mut File) -> io::Result<(u64, u64)> {
    let length = file.metadata()?.len();
    let tail_length = length.min(22 + 0xffff);
    let tail = read_at(file, length - tail_length, tail_length)?;
    let end = (0..tail.len().saturating_sub(21))
        .rev()
        .find(|&at| number::<4>(&tail, at).ok() == Some(u64::from(END_OF_DIRECTORY)))
        .ok_or_else(|| invalid("not a zip file"))?;
    let size = number::<4>(&tail, end + 12)?;
    let offset = number::<4>(&tail, end + 16)?;
    if size != 0xffff_ffff && offset != 0xffff_ffff && number::<2>(&tail, end + 10)? != 0xffff {
        return Ok((offset, size));
    }
    let locator = (length - tail_length + end as u64)
        .checked_sub(20)
        .ok_or_else(|| invalid("zip64 locator is missing"))?;
    let locator = read_at(file, locator, 20)?;
    if number::<4>(&locator, 0)? != u64::from(ZIP64_LOCATOR) {
        // The fields really had these values.
        return Ok((offset, size));
    }
    let record = read_at(file, number::<8>(&locator, 8)?, 56)?;
    if number::<4>(&record, 0)? != u64::from(ZIP64_END) {
        return Err(invalid("bad zip64 record"));
    }
    Ok((number::<8>(&record, 48)?, number::<8>(&record, 40)?))
}

/// Replaces the saturated 32 bit fields by those of the zip64 extra field.
fn apply_zip64(extra: &[u8], fields: [&mut u64; 3]) -> io::Result<()> {
    let mut at = 0;
    while at + 4 <= extra.len() {
        let id = number::<2>(extra, at)?;
        let length = number::<2>(extra, at + 2)? as usize;
        if id == 1 {
            let mut next = at + 4;
            for field in fields {
                if *field == 0xffff_ffff {
                    *field = number::<8>(extra, next)?;
                    next += 8;
                }
            }
            break;
        }
        at += 4 + length;
    }
    Ok(())
}

impl ZipArchive {
    pub fn open(path: &Path) -> io::Result<(Self, Vec<ZipEntry>)> {
        let mut file = File::open(path)?;
        let (offset, size) = find_directory(&mut file)?;
        if size > MAX_ENTRY {
            return Err(invalid("zip directory is too large"));
        }
        let directory = read_at(&mut file, offset, size)?;
        let mut entries = Vec::new();
        let mut at = 0;
        while at < directory.len() {
            if number::<4>(&directory, at)? != u64::from(DIRECTORY_ENTRY) {
                return Err(invalid("bad zip directory entry"));
            }
            let method = number::<2>(&directory, at + 10)? as u16;
            let mut compressed = number::<4>(&directory, at + 20)?;
            let mut uncompressed = number::<4>(&directory, at + 24)?;
            let name_length = number::<2>(&directory, at + 28)? as usize;
            let extra_length = number::<2>(&directory, at + 30)? as usize;
            let comment_length = number::<2>(&directory, at + 32)? as usize;
            let mut header = number::<4>(&directory, at + 42)?;
            let name_at = at + 46;
            let extra_at = name_at + name_length;
            let name = directory.get(name_at..extra_at);
            let extra = directory.get(extra_at..extra_at + extra_length);
            let (Some(name), Some(extra)) = (name, extra) else {
                return Err(invalid("zip directory is truncated"));
            };
            apply_zip64(extra, [&mut uncompressed, &mut compressed, &mut header])?;
            entries.push(ZipEntry {
                name: String::from_utf8_lossy(name).replace('\\', "/"),
                method,
                compressed,
                offset: header,
            });
            at = extra_at + extra_length + comment_length;
        }
        Ok((Self { file }, entries))
    }

    pub fn read(&mut self, entry: &ZipEntry) -> io::Result<Vec<u8>> {
        let header = read_at(&mut self.file, entry.offset, 30)?;
        if number::<4>(&header, 0)? != u64::from(LOCAL_HEADER) {
            return Err(invalid("bad zip local header"));
        }
        let skip = 30 + number::<2>(&header, 26)? + number::<2>(&header, 28)?;
        if entry.compressed > MAX_ENTRY {
            return Err(invalid("zip entry is too large"));
        }
        let data = read_at(&mut self.file, entry.offset + skip, entry.compressed)?;
        match entry.method {
            0 => Ok(data),
            8 => {
                let mut bytes = Vec::new();
                DeflateDecoder::new(data.as_slice())
                    .take(MAX_ENTRY)
                    .read_to_end(&mut bytes)?;
                Ok(bytes)
            }
            _ => Err(invalid("unsupported zip compression")),
        }
    }
}
