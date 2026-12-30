use super::*;

#[test]
fn round_trips_tdesktop_theme_zip_with_wallpaper() {
    let original = TdesktopThemeArchive {
        colors_palette: "windowBg: #17212b;\nwindowFg: #f5f5f5;\n".repeat(40),
        wallpaper: Some(ThemeWallpaper {
            file_name: "tiled.png".to_owned(),
            bytes: vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4],
            tiled: true,
        }),
    };
    let zipped = write_tdesktop_theme(&original).unwrap();
    let decoded = read_tdesktop_theme(&zipped).unwrap();
    assert_eq!(decoded, original);
}

#[test]
fn rejects_truncated_corrupt_crc_and_zip_bomb_archives() {
    // Truncated / non-ZIP
    assert!(matches!(
        read_tdesktop_theme(b"not a zip"),
        Err(ThemeError::InvalidArchive(_))
    ));

    // Corrupt CRC
    let archive = TdesktopThemeArchive {
        colors_palette: "windowBg: #17212b;\n".to_owned(),
        wallpaper: None,
    };
    let mut zipped = write_tdesktop_theme(&archive).unwrap();
    // Flip a byte inside the local payload area
    let payload_idx = 30 + "colors.tdesktop-theme".len();
    zipped[payload_idx] ^= 0xff;
    assert!(matches!(
        read_tdesktop_theme(&zipped),
        Err(ThemeError::InvalidArchive(_))
    ));

    // Zip bomb: craft a compressed entry claiming small uncompressed size in header
    // while actually inflating past MAX_PALETTE_BYTES.
    let bomb_raw = vec![b' '; MAX_PALETTE_BYTES + 4096];
    let mut enc = DeflateEncoder::new(Vec::new(), Compression::best());
    enc.write_all(&bomb_raw).unwrap();
    let comp = enc.finish().unwrap();
    let name = b"colors.tdesktop-theme";
    let crc = crc32_ieee(&bomb_raw);
    let mut fake_zip = Vec::new();
    // Local header (lies about uncomp_size = 16)
    fake_zip.extend_from_slice(&SIG_LOCAL_HEADER.to_le_bytes());
    fake_zip.extend_from_slice(&20u16.to_le_bytes());
    fake_zip.extend_from_slice(&0u16.to_le_bytes());
    fake_zip.extend_from_slice(&8u16.to_le_bytes());
    fake_zip.extend_from_slice(&0u32.to_le_bytes());
    fake_zip.extend_from_slice(&crc.to_le_bytes());
    fake_zip.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    fake_zip.extend_from_slice(&16u32.to_le_bytes());
    fake_zip.extend_from_slice(&(name.len() as u16).to_le_bytes());
    fake_zip.extend_from_slice(&0u16.to_le_bytes());
    fake_zip.extend_from_slice(name);
    fake_zip.extend_from_slice(&comp);
    let cd_offset = fake_zip.len() as u32;
    let mut cd = Vec::new();
    cd.extend_from_slice(&SIG_CENTRAL_DIR.to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&20u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&8u16.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(&crc.to_le_bytes());
    cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
    cd.extend_from_slice(&16u32.to_le_bytes());
    cd.extend_from_slice(&(name.len() as u16).to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u16.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(&0u32.to_le_bytes());
    cd.extend_from_slice(name);
    let cd_size = cd.len() as u32;
    fake_zip.extend_from_slice(&cd);
    fake_zip.extend_from_slice(&SIG_EOCD.to_le_bytes());
    fake_zip.extend_from_slice(&0u32.to_le_bytes());
    fake_zip.extend_from_slice(&1u16.to_le_bytes());
    fake_zip.extend_from_slice(&1u16.to_le_bytes());
    fake_zip.extend_from_slice(&cd_size.to_le_bytes());
    fake_zip.extend_from_slice(&cd_offset.to_le_bytes());
    fake_zip.extend_from_slice(&0u16.to_le_bytes());

    assert!(matches!(
        read_tdesktop_theme(&fake_zip),
        Err(ThemeError::ArchiveLimitExceeded(_))
    ));
}

#[test]
fn writer_enforces_palette_and_combined_size_limits_and_flat_names() {
    // Rejects nested directory paths in wallpaper name, allows benign double dots.
    let nested = TdesktopThemeArchive {
        colors_palette: "windowBg: #17212b;\n".to_owned(),
        wallpaper: Some(ThemeWallpaper {
            file_name: "sub/background.png".to_owned(),
            bytes: vec![1, 2, 3],
            tiled: false,
        }),
    };
    assert!(matches!(
        write_tdesktop_theme(&nested),
        Err(ThemeError::InvalidArchive(_))
    ));

    let double_dot = TdesktopThemeArchive {
        colors_palette: "windowBg: #17212b;\n".to_owned(),
        wallpaper: Some(ThemeWallpaper {
            file_name: "bg..v2.png".to_owned(),
            bytes: vec![1, 2, 3],
            tiled: false,
        }),
    };
    assert!(write_tdesktop_theme(&double_dot).is_ok());

    // Rejects palette > MAX_PALETTE_BYTES.
    let huge_palette = TdesktopThemeArchive {
        colors_palette: " ".repeat(MAX_PALETTE_BYTES + 1),
        wallpaper: None,
    };
    assert!(matches!(
        write_tdesktop_theme(&huge_palette),
        Err(ThemeError::ArchiveLimitExceeded(_))
    ));

    // Rejects combined uncompressed > MAX_TOTAL_UNCOMPRESSED.
    let combined_overflow = TdesktopThemeArchive {
        colors_palette: " ".repeat(1024),
        wallpaper: Some(ThemeWallpaper {
            file_name: "background.png".to_owned(),
            bytes: vec![0u8; MAX_TOTAL_UNCOMPRESSED],
            tiled: false,
        }),
    };
    assert!(matches!(
        write_tdesktop_theme(&combined_overflow),
        Err(ThemeError::ArchiveLimitExceeded(_))
    ));
}
