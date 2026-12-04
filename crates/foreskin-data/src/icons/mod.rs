//! Preset icon caches (FOIC `.dat`) and app graphics.
//! Port of `DataCaching/ForemanIconCacheFile.cs` and `DataCaching/IconCache.cs`.

mod foic;
mod graphics;
#[cfg(test)]
mod tests;

pub use foic::{
    DEFAULT_COMPRESSION_LEVEL, FORMAT_VERSION, MAX_NAME_BYTES, MAX_PNG_BYTES, is_foic_file, load_icon_cache, read_foic,
    write_foic,
};
pub use graphics::{decode_png, get_icon, unknown_icon};

/// One cached icon. The PNG stays encoded; turning it into a texture is the app's job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IconEntry {
    /// PNG bytes; empty when Foreman stored no bitmap for the name.
    pub png: Vec<u8>,
    /// Average color as `[a, r, g, b]` (C# `Color.ToArgb()`, most significant byte first).
    pub color: [u8; 4],
}

#[derive(Debug, thiserror::Error)]
pub enum IconError {
    #[error("Not a FOIC icon cache file.")]
    BadMagic,
    #[error("Unsupported FOIC version {0}.")]
    UnsupportedVersion(u16),
    /// The header or the payload ends before the data it announces.
    #[error("FOIC file is truncated.")]
    Truncated,
    /// The file is longer than the header says.
    #[error("FOIC file length does not match header.")]
    LengthMismatch { expected: u64, actual: u64 },
    #[error("FOIC entry count mismatch.")]
    EntryCountMismatch,
    #[error("FOIC uncompressed payload size mismatch.")]
    UncompressedSizeMismatch,
    #[error("FOIC icon name length out of range.")]
    NameLength,
    #[error("FOIC PNG length out of range.")]
    PngLength,
    #[error("Icon name length out of range: \"{0}\".")]
    WriteNameLength(String),
    #[error("PNG for \"{0}\" exceeds maximum size.")]
    WritePngTooLarge(String),
    #[error("FOIC contains the icon \"{0}\" twice.")]
    DuplicateName(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
}

pub type Result<T> = std::result::Result<T, IconError>;
