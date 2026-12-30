//! Bounded pure-Rust ZIP reader and writer for `.tdesktop-theme` archives.
//!
//! Telegram Desktop `.tdesktop-theme` files are standard ZIP archives containing
//! `colors.tdesktop-theme` (UTF-8 palette text) and an optional background image
//! (`background.jpg`, `background.png`, `tiled.jpg`, or `tiled.png`).
//!
//! Every extraction enforces strict bounds (`MAX_ENTRIES`, `MAX_TOTAL_UNCOMPRESSED`,
//! `MAX_PALETTE_BYTES`) and verifies IEEE CRC-32 checksums so hostile zip bombs or
//! corrupted files fail cleanly without excessive memory allocation.

use std::io::{Read, Write};

use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};

use crate::ThemeError;

/// Maximum ZIP entries allowed in a `.tdesktop-theme` archive.
pub const MAX_ENTRIES: usize = 32;
/// Maximum total uncompressed bytes across all extracted entries (16 MiB).
pub const MAX_TOTAL_UNCOMPRESSED: usize = 16 * 1024 * 1024;
/// Maximum uncompressed size of `colors.tdesktop-theme` (1 MiB).
pub const MAX_PALETTE_BYTES: usize = 1024 * 1024;

const SIG_LOCAL_HEADER: u32 = 0x0403_4b50;
const SIG_CENTRAL_DIR: u32 = 0x0201_4b50;
const SIG_EOCD: u32 = 0x0605_4b50;

/// Optional wallpaper asset embedded inside a `.tdesktop-theme` archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeWallpaper {
    /// Original file name (`background.jpg`, `background.png`, `tiled.jpg`, or `tiled.png`).
    pub file_name: String,
    /// Raw image bytes.
    pub bytes: Vec<u8>,
    /// True when the wallpaper should tile (`tiled.*`) instead of cover (`background.*`).
    pub tiled: bool,
}

/// Decoded contents of a `.tdesktop-theme` ZIP archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TdesktopThemeArchive {
    /// Raw UTF-8 contents of `colors.tdesktop-theme`.
    pub colors_palette: String,
    /// Optional embedded wallpaper image.
    pub wallpaper: Option<ThemeWallpaper>,
}

/// Pure-Rust IEEE 802.3 CRC-32 checksum (standard ZIP CRC).
pub fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320u32 & mask);
        }
    }
    !crc
}

fn read_u16(buf: &[u8], offset: usize) -> Result<u16, ThemeError> {
    let end = offset
        .checked_add(2)
        .ok_or_else(|| ThemeError::InvalidArchive("u16 offset overflow".to_owned()))?;
    let slice = buf
        .get(offset..end)
        .ok_or_else(|| ThemeError::InvalidArchive("truncated u16".to_owned()))?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32(buf: &[u8], offset: usize) -> Result<u32, ThemeError> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| ThemeError::InvalidArchive("u32 offset overflow".to_owned()))?;
    let slice = buf
        .get(offset..end)
        .ok_or_else(|| ThemeError::InvalidArchive("truncated u32".to_owned()))?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn find_eocd(data: &[u8]) -> Result<usize, ThemeError> {
    if data.len() < 22 {
        return Err(ThemeError::InvalidArchive(
            "file too short to be a ZIP archive".to_owned(),
        ));
    }
    let min_pos = data.len().saturating_sub(22 + 65_535);
    let mut pos = data.len() - 22;
    loop {
        if read_u32(data, pos)? == SIG_EOCD {
            let comment_len = usize::from(read_u16(data, pos + 20)?);
            if pos.checked_add(22).and_then(|v| v.checked_add(comment_len)) == Some(data.len()) {
                return Ok(pos);
            }
        }
        if pos == min_pos {
            break;
        }
        pos -= 1;
    }
    Err(ThemeError::InvalidArchive(
        "missing ZIP end-of-central-directory record".to_owned(),
    ))
}

/// Only flat file names are permitted inside `.tdesktop-theme` archives.
fn is_safe_entry_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.chars().any(char::is_control)
}

/// Reads and validates a `.tdesktop-theme` ZIP archive from `data`.
pub fn read_tdesktop_theme(data: &[u8]) -> Result<TdesktopThemeArchive, ThemeError> {
    let eocd_pos = find_eocd(data)?;
    let entry_count = usize::from(read_u16(data, eocd_pos + 10)?);
    if entry_count > MAX_ENTRIES {
        return Err(ThemeError::ArchiveLimitExceeded(format!(
            "archive has {entry_count} entries (max {MAX_ENTRIES})"
        )));
    }
    let cd_size = read_u32(data, eocd_pos + 12)? as usize;
    let cd_offset = read_u32(data, eocd_pos + 16)? as usize;
    let cd_end = cd_offset
        .checked_add(cd_size)
        .filter(|&end| end <= eocd_pos)
        .ok_or_else(|| ThemeError::InvalidArchive("central directory out of bounds".to_owned()))?;

    let mut colors_palette: Option<String> = None;
    let mut wallpaper: Option<ThemeWallpaper> = None;
    let mut total_uncompressed = 0usize;
    let mut cursor = cd_offset;

    for _ in 0..entry_count {
        let Some(header_end) = cursor.checked_add(46) else {
            return Err(ThemeError::InvalidArchive(
                "central directory offset overflow".to_owned(),
            ));
        };
        if header_end > cd_end || read_u32(data, cursor)? != SIG_CENTRAL_DIR {
            return Err(ThemeError::InvalidArchive(
                "corrupt central directory header".to_owned(),
            ));
        }
        let method = read_u16(data, cursor + 10)?;
        let expected_crc = read_u32(data, cursor + 16)?;
        let comp_size = read_u32(data, cursor + 20)? as usize;
        let uncomp_size = read_u32(data, cursor + 24)? as usize;
        let name_len = usize::from(read_u16(data, cursor + 28)?);
        let extra_len = usize::from(read_u16(data, cursor + 30)?);
        let comment_len = usize::from(read_u16(data, cursor + 32)?);
        let local_offset = read_u32(data, cursor + 42)? as usize;

        let Some(name_end) = header_end.checked_add(name_len) else {
            return Err(ThemeError::InvalidArchive(
                "central directory name overflow".to_owned(),
            ));
        };
        let Some(next_cursor) = name_end
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
        else {
            return Err(ThemeError::InvalidArchive(
                "central directory entry overflow".to_owned(),
            ));
        };
        if next_cursor > cd_end {
            return Err(ThemeError::InvalidArchive(
                "central directory entry truncated".to_owned(),
            ));
        }
        let name = std::str::from_utf8(&data[header_end..name_end])
            .map_err(|_| ThemeError::InvalidArchive("non-UTF-8 entry name".to_owned()))?;
        cursor = next_cursor;

        if !is_safe_entry_name(name) {
            return Err(ThemeError::InvalidArchive(format!(
                "unsafe entry path `{name}`"
            )));
        }

        let lower = name.to_ascii_lowercase();
        let is_colors = lower == "colors.tdesktop-theme";
        let wallpaper_kind = match lower.as_str() {
            "background.jpg" | "background.jpeg" | "background.png" => Some(false),
            "tiled.jpg" | "tiled.jpeg" | "tiled.png" => Some(true),
            _ => None,
        };
        if !is_colors && wallpaper_kind.is_none() {
            continue;
        }

        let entry_limit = if is_colors {
            MAX_PALETTE_BYTES
        } else {
            MAX_TOTAL_UNCOMPRESSED.saturating_sub(total_uncompressed)
        };
        if uncomp_size > entry_limit
            || total_uncompressed.saturating_add(uncomp_size) > MAX_TOTAL_UNCOMPRESSED
        {
            return Err(ThemeError::ArchiveLimitExceeded(format!(
                "entry `{name}` exceeds uncompressed size limit"
            )));
        }

        let Some(local_header_end) = local_offset.checked_add(30) else {
            return Err(ThemeError::InvalidArchive(format!(
                "local file header overflow for `{name}`"
            )));
        };
        if local_header_end > data.len() || read_u32(data, local_offset)? != SIG_LOCAL_HEADER {
            return Err(ThemeError::InvalidArchive(format!(
                "corrupt local file header for `{name}`"
            )));
        }
        let l_name_len = usize::from(read_u16(data, local_offset + 26)?);
        let l_extra_len = usize::from(read_u16(data, local_offset + 28)?);
        let Some(data_start) = local_header_end
            .checked_add(l_name_len)
            .and_then(|v| v.checked_add(l_extra_len))
        else {
            return Err(ThemeError::InvalidArchive(format!(
                "local payload offset overflow for `{name}`"
            )));
        };
        let data_end = data_start
            .checked_add(comp_size)
            .filter(|&end| end <= data.len())
            .ok_or_else(|| {
                ThemeError::InvalidArchive(format!("compressed payload out of bounds for `{name}`"))
            })?;
        let payload = &data[data_start..data_end];

        let decoded = match method {
            0 => {
                if payload.len() > entry_limit {
                    return Err(ThemeError::ArchiveLimitExceeded(format!(
                        "stored entry `{name}` exceeds limit"
                    )));
                }
                payload.to_vec()
            }
            8 => {
                let mut decoder = DeflateDecoder::new(payload).take((entry_limit + 1) as u64);
                // Cap initial pre-allocation so a forged header cannot force a 16 MiB alloc.
                let mut out = Vec::with_capacity(uncomp_size.min(entry_limit).min(64 * 1024));
                decoder.read_to_end(&mut out).map_err(|e| {
                    ThemeError::InvalidArchive(format!("deflate decode failed for `{name}`: {e}"))
                })?;
                if out.len() > entry_limit {
                    return Err(ThemeError::ArchiveLimitExceeded(format!(
                        "deflated entry `{name}` exceeded {entry_limit} bytes (zip bomb guard)"
                    )));
                }
                out
            }
            other => {
                return Err(ThemeError::InvalidArchive(format!(
                    "unsupported ZIP compression method {other} for `{name}`"
                )));
            }
        };

        total_uncompressed = total_uncompressed.saturating_add(decoded.len());
        if total_uncompressed > MAX_TOTAL_UNCOMPRESSED {
            return Err(ThemeError::ArchiveLimitExceeded(
                "total uncompressed bytes exceeded 16 MiB".to_owned(),
            ));
        }
        if crc32_ieee(&decoded) != expected_crc {
            return Err(ThemeError::InvalidArchive(format!(
                "CRC-32 mismatch for `{name}`"
            )));
        }

        if is_colors {
            let text = String::from_utf8(decoded).map_err(|_| {
                ThemeError::InvalidArchive("colors.tdesktop-theme is not valid UTF-8".to_owned())
            })?;
            colors_palette = Some(text);
        } else if let Some(tiled) = wallpaper_kind {
            wallpaper = Some(ThemeWallpaper {
                file_name: name.to_owned(),
                bytes: decoded,
                tiled,
            });
        }
    }

    let colors_palette = colors_palette.ok_or(ThemeError::MissingColorsFile)?;
    Ok(TdesktopThemeArchive {
        colors_palette,
        wallpaper,
    })
}

/// Writes a [`TdesktopThemeArchive`] into a valid Deflate-compressed `.tdesktop-theme` ZIP byte buffer.
pub fn write_tdesktop_theme(archive: &TdesktopThemeArchive) -> Result<Vec<u8>, ThemeError> {
    if archive.colors_palette.len() > MAX_PALETTE_BYTES {
        return Err(ThemeError::ArchiveLimitExceeded(format!(
            "`colors.tdesktop-theme` exceeds max palette size ({MAX_PALETTE_BYTES} bytes)"
        )));
    }
    let mut entries: Vec<(&str, &[u8])> =
        vec![("colors.tdesktop-theme", archive.colors_palette.as_bytes())];
    let mut total_uncompressed = archive.colors_palette.len();
    if let Some(wp) = &archive.wallpaper {
        if !is_safe_entry_name(&wp.file_name) {
            return Err(ThemeError::InvalidArchive(format!(
                "unsafe wallpaper name `{}`",
                wp.file_name
            )));
        }
        total_uncompressed = total_uncompressed.saturating_add(wp.bytes.len());
        entries.push((&wp.file_name, &wp.bytes));
    }
    if total_uncompressed > MAX_TOTAL_UNCOMPRESSED {
        return Err(ThemeError::ArchiveLimitExceeded(format!(
            "total uncompressed bytes ({total_uncompressed}) exceeds {MAX_TOTAL_UNCOMPRESSED}"
        )));
    }

    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, raw) in &entries {
        let crc = crc32_ieee(raw);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(raw)
            .map_err(|e| ThemeError::Io(e.to_string()))?;
        let compressed = encoder
            .finish()
            .map_err(|e| ThemeError::Io(e.to_string()))?;
        let (method, payload): (u16, &[u8]) = if compressed.len() < raw.len() {
            (8, &compressed)
        } else {
            (0, raw)
        };

        let local_offset = u32::try_from(out.len())
            .map_err(|_| ThemeError::ArchiveLimitExceeded("archive offset overflow".to_owned()))?;
        let payload_len = u32::try_from(payload.len())
            .map_err(|_| ThemeError::ArchiveLimitExceeded("payload size overflow".to_owned()))?;
        let raw_len = u32::try_from(raw.len())
            .map_err(|_| ThemeError::ArchiveLimitExceeded("entry size overflow".to_owned()))?;
        let name_bytes = name.as_bytes();
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| ThemeError::InvalidArchive(format!("entry name too long: `{name}`")))?;

        // Local file header
        out.extend_from_slice(&SIG_LOCAL_HEADER.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&raw_len.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(payload);

        // Central directory entry
        central.extend_from_slice(&SIG_CENTRAL_DIR.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&payload_len.to_le_bytes());
        central.extend_from_slice(&raw_len.to_le_bytes());
        central.extend_from_slice(&name_len.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra len
        central.extend_from_slice(&0u16.to_le_bytes()); // comment len
        central.extend_from_slice(&0u16.to_le_bytes()); // disk number
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attr
        central.extend_from_slice(&0u32.to_le_bytes()); // external attr
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = u32::try_from(out.len()).map_err(|_| {
        ThemeError::ArchiveLimitExceeded("central directory offset overflow".into())
    })?;
    let cd_size = u32::try_from(central.len())
        .map_err(|_| ThemeError::ArchiveLimitExceeded("central directory size overflow".into()))?;
    let entry_count = u16::try_from(entries.len())
        .map_err(|_| ThemeError::ArchiveLimitExceeded("entry count overflow".into()))?;
    out.extend_from_slice(&central);

    // End of central directory
    out.extend_from_slice(&SIG_EOCD.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&entry_count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len
    Ok(out)
}

#[cfg(test)]
mod tests;
