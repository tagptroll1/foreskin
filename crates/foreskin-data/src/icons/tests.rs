use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::*;

const VANILLA: &str = "Factorio 2.0 Vanilla";
const SPACE_AGE: &str = "Factorio 2.0 Space Age";

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn preset_dat(name: &str) -> PathBuf {
    assets().join("presets").join(format!("{name}.dat"))
}

/// A file in the temp directory, removed on drop.
struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> Self {
        let name = format!("foreskin-icons-{}-{tag}.dat", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn with_bytes(tag: &str, bytes: &[u8]) -> Self {
        let file = Self::new(tag);
        fs::write(&file.0, bytes).unwrap();
        file
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn entry(png: &[u8], color: [u8; 4]) -> IconEntry {
    IconEntry {
        png: png.to_vec(),
        color,
    }
}

fn small_map() -> HashMap<String, IconEntry> {
    HashMap::from([
        ("icon.i.b".to_owned(), entry(&[1, 2, 3], [255, 10, 20, 30])),
        ("icon.i.a".to_owned(), entry(&[], [0, 0, 0, 0])),
        ("icon.i.ü".to_owned(), entry(&[9; 1000], [128, 255, 0, 1])),
    ])
}

fn written(tag: &str, icons: &HashMap<String, IconEntry>) -> Vec<u8> {
    let file = TempFile::new(tag);
    write_foic(&file.0, icons, 3).unwrap();
    fs::read(&file.0).unwrap()
}

fn read_bytes(tag: &str, bytes: &[u8]) -> Result<HashMap<String, IconEntry>> {
    let file = TempFile::with_bytes(tag, bytes);
    read_foic(&file.0, |_, _| {})
}

/// A well-formed file around an arbitrary payload.
fn wrap_payload(entry_count: u32, payload: &[u8]) -> Vec<u8> {
    let compressed = zstd::stream::encode_all(payload, 3).unwrap();
    let mut bytes = b"FOIC\x01\x00\x00\x00".to_vec();
    for word in [entry_count, payload.len() as u32, compressed.len() as u32] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    bytes.extend_from_slice(&compressed);
    bytes
}

#[test]
fn vanilla_entry_count_matches_header_and_known_icon_decodes() {
    let path = preset_dat(VANILLA);
    let header = fs::read(&path).unwrap();
    let header_count = u32::from_le_bytes(header[8..12].try_into().unwrap());

    let mut reports = Vec::new();
    let icons = read_foic(&path, |done, total| reports.push((done, total))).unwrap();

    assert_eq!(icons.len(), header_count as usize);
    assert_eq!(reports.len(), icons.len() + 1);
    assert_eq!(reports.first(), Some(&(0, header_count)));
    assert_eq!(reports.last(), Some(&(header_count, header_count)));
    let image = decode_png(&icons["icon.e.assembling-machine-1"].png).unwrap();
    assert!(image.width() > 0 && image.height() > 0);
}

#[test]
fn bundled_presets_are_valid_foic() {
    for name in [VANILLA, SPACE_AGE] {
        let path = preset_dat(name);
        assert!(is_foic_file(&path).unwrap(), "{name}");
        let icons = read_foic(&path, |_, _| {}).unwrap();
        assert!(icons.len() > 100, "{name}: {}", icons.len());
        decode_png(&icons["icon.i.iron-plate"].png).unwrap();
    }
}

#[test]
fn round_trip_small_map() {
    let icons = small_map();
    let file = TempFile::new("small");
    write_foic(&file.0, &icons, DEFAULT_COMPRESSION_LEVEL).unwrap();
    assert_eq!(read_foic(&file.0, |_, _| {}).unwrap(), icons);
}

#[test]
fn round_trip_vanilla_keeps_entries_and_payload_bytes() {
    let original = fs::read(preset_dat(VANILLA)).unwrap();
    let icons = read_foic(preset_dat(VANILLA), |_, _| {}).unwrap();
    let file = TempFile::new("vanilla");
    write_foic(&file.0, &icons, DEFAULT_COMPRESSION_LEVEL).unwrap();
    assert_eq!(read_foic(&file.0, |_, _| {}).unwrap(), icons);

    // Same header up to the compressed size, same uncompressed payload as Foreman wrote.
    let rewritten = fs::read(&file.0).unwrap();
    assert_eq!(rewritten[..16], original[..16]);
    let unpack = |bytes: &[u8]| zstd::stream::decode_all(&bytes[20..]).unwrap();
    assert!(unpack(&rewritten) == unpack(&original), "payload differs");
}

#[test]
fn layout_and_ordinal_order() {
    // U+10000 is a surrogate pair in UTF-16, so ordinal order puts it before U+E000.
    let icons = HashMap::from([
        ("\u{E000}".to_owned(), entry(&[], [1, 2, 3, 4])),
        ("\u{10000}".to_owned(), entry(&[7], [5, 6, 7, 8])),
    ]);
    let bytes = written("order", &icons);
    assert_eq!(&bytes[..12], b"FOIC\x01\x00\x00\x00\x02\x00\x00\x00");
    let payload = zstd::stream::decode_all(&bytes[20..]).unwrap();
    let mut expected = vec![2, 0, 0, 0];
    expected.extend_from_slice(b"\x04\x00\xF0\x90\x80\x80\x08\x07\x06\x05\x01\x00\x00\x00\x07");
    expected.extend_from_slice(b"\x03\x00\xEE\x80\x80\x04\x03\x02\x01\x00\x00\x00\x00");
    assert_eq!(payload, expected);
}

#[test]
fn rewriting_a_longer_file_truncates_it() {
    let file = TempFile::with_bytes("longer", &[0xAA; 4096]);
    write_foic(&file.0, &small_map(), 3).unwrap();
    assert_eq!(read_foic(&file.0, |_, _| {}).unwrap(), small_map());
}

#[test]
fn bad_magic_and_version() {
    let mut bytes = written("magic-src", &small_map());
    bytes[0] = b'X';
    assert!(matches!(read_bytes("magic", &bytes), Err(IconError::BadMagic)));
    bytes[0] = b'F';
    bytes[4] = 2;
    assert!(matches!(
        read_bytes("version", &bytes),
        Err(IconError::UnsupportedVersion(2))
    ));
}

#[test]
fn truncated_file() {
    let bytes = written("truncated-src", &small_map());
    for len in [0, 3, 19, 20, bytes.len() - 1] {
        let result = read_bytes("truncated", &bytes[..len]);
        assert!(matches!(result, Err(IconError::Truncated)), "{len}: {result:?}");
    }
    // Consistent header, but the payload ends inside an entry.
    let short = wrap_payload(1, &[1, 0, 0, 0, 5, 0, b'a']);
    assert!(matches!(read_bytes("short-payload", &short), Err(IconError::Truncated)));
}

#[test]
fn length_and_count_mismatches() {
    let bytes = written("mismatch-src", &small_map());

    let mut longer = bytes.clone();
    longer.push(0);
    assert!(matches!(
        read_bytes("longer-file", &longer),
        Err(IconError::LengthMismatch { expected, actual }) if actual == expected + 1
    ));

    let mut count = bytes.clone();
    count[8] += 1;
    assert!(matches!(
        read_bytes("count", &count),
        Err(IconError::EntryCountMismatch)
    ));

    let mut size = bytes;
    size[12] ^= 1;
    assert!(matches!(
        read_bytes("size", &size),
        Err(IconError::UncompressedSizeMismatch)
    ));
}

#[test]
fn oversize_and_empty_names_and_pngs_are_rejected() {
    let file = TempFile::new("oversize");
    let write = |name: String, png: Vec<u8>| {
        let icons = HashMap::from([(name, entry(&png, [0; 4]))]);
        write_foic(&file.0, &icons, 1)
    };
    assert!(matches!(
        write("a".repeat(MAX_NAME_BYTES + 1), vec![]),
        Err(IconError::WriteNameLength(_))
    ));
    assert!(matches!(
        write(String::new(), vec![]),
        Err(IconError::WriteNameLength(_))
    ));
    assert!(matches!(
        write("a".to_owned(), vec![0; MAX_PNG_BYTES + 1]),
        Err(IconError::WritePngTooLarge(_))
    ));
    assert!(!file.0.exists());
    write("a".repeat(MAX_NAME_BYTES), vec![0; MAX_PNG_BYTES]).unwrap();

    let mut long_name = vec![1, 0, 0, 0];
    long_name.extend_from_slice(&(MAX_NAME_BYTES as u16 + 1).to_le_bytes());
    assert!(matches!(
        read_bytes("read-name", &wrap_payload(1, &long_name)),
        Err(IconError::NameLength)
    ));

    for png_len in [MAX_PNG_BYTES as i32 + 1, -1] {
        let mut big_png = vec![1, 0, 0, 0, 1, 0, b'a', 0, 0, 0, 0];
        big_png.extend_from_slice(&png_len.to_le_bytes());
        assert!(matches!(
            read_bytes("read-png", &wrap_payload(1, &big_png)),
            Err(IconError::PngLength)
        ));
    }
}

#[test]
fn load_icon_cache_maps_progress_and_tolerates_a_missing_file() {
    let missing = TempFile::new("missing");
    assert!(load_icon_cache(&missing.0, 0, 90, |_, _| {}).unwrap().is_empty());

    let mut percents = Vec::new();
    load_icon_cache(preset_dat(VANILLA), 0, 90, |percent, text| {
        assert_eq!(text, "Loading Icons...");
        percents.push(percent);
    })
    .unwrap();
    assert_eq!(percents, (0..=90).collect::<Vec<_>>());

    let junk = TempFile::with_bytes("junk", b"junk");
    assert!(matches!(
        load_icon_cache(&junk.0, 0, 90, |_, _| {}),
        Err(IconError::BadMagic)
    ));
}

#[test]
fn app_graphics() {
    let graphics = assets().join("graphics");
    let unknown = unknown_icon(&graphics);
    assert_eq!(unknown.dimensions(), (32, 32));
    assert!(unknown.pixels().any(|p| p[3] > 0));

    let blank = get_icon(graphics.join("does-not-exist.png"), 16);
    assert_eq!(blank.dimensions(), (16, 16));
    assert!(blank.pixels().all(|p| p.0 == [0; 4]));
}
