use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::{Cursor, Read},
    path::Path,
};

pub const MAX_ZIP: u64 = 64 * 1024 * 1024;
const MAX_EXPANDED: u64 = 128 * 1024 * 1024;
const MAX_FONT: u64 = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct Font {
    pub bytes: Vec<u8>,
    pub full_name: String,
    pub extension: &'static str,
    pub hash: String,
}
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub fn inspect_zip(bytes: &[u8]) -> Result<Vec<Font>> {
    if bytes.len() as u64 > MAX_ZIP {
        bail!("This pack is larger than the 64 MB limit.");
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .context("The download is not a valid ZIP pack. Try downloading again.")?;
    if zip.len() > 4096 {
        bail!("This ZIP contains too many files.");
    }
    let mut fonts = Vec::new();
    let mut total = 0u64;
    let mut seen = HashSet::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.enclosed_name().is_none() || entry.is_symlink() {
            bail!("The ZIP contains an unsafe file path.");
        }
        total = total
            .checked_add(entry.size())
            .context("Invalid ZIP size")?;
        if total > MAX_EXPANDED {
            bail!("This ZIP expands beyond the 128 MB limit.");
        }
        let ext = Path::new(entry.name())
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if entry.is_dir() || !matches!(ext.as_str(), "ttf" | "otf") {
            continue;
        }
        if entry.size() > MAX_FONT {
            bail!("A font exceeds the 32 MB limit.");
        }
        let mut data = Vec::new();
        (&mut entry)
            .take(MAX_FONT + 1)
            .read_to_end(&mut data)
            .context("The ZIP is damaged (CRC or decompression failed).")?;
        if data.len() as u64 > MAX_FONT {
            bail!("A font exceeds the size limit.");
        }
        let font =
            inspect_font(data).with_context(|| format!("{} is not a valid font", entry.name()))?;
        if seen.insert(font.hash.clone()) {
            fonts.push(font);
        }
    }
    if fonts.is_empty() {
        bail!("This pack contains no supported TTF or OTF fonts.");
    }
    Ok(fonts)
}

pub fn inspect_font(bytes: Vec<u8>) -> Result<Font> {
    // Check the sfnt directory before passing bytes to a parser or Windows.
    if bytes.len() < 12 || !matches!(&bytes[..4], b"\0\x01\0\0" | b"OTTO" | b"true") {
        bail!("Unsupported or damaged font header.");
    }
    let tables = u16::from_be_bytes([bytes[4], bytes[5]]) as usize;
    if tables == 0 || 12 + tables * 16 > bytes.len() {
        bail!("Truncated font table directory.");
    }
    let directory_end = 12 + tables * 16;
    let mut ranges = Vec::new();
    let mut tags = HashSet::new();
    for table in bytes[12..directory_end].chunks_exact(16) {
        if !tags.insert(table[..4].to_vec()) {
            bail!("Duplicate font table.");
        }
        let offset = u32::from_be_bytes(table[8..12].try_into()?) as usize;
        let len = u32::from_be_bytes(table[12..16].try_into()?) as usize;
        if offset.checked_add(len).is_none_or(|end| end > bytes.len())
            || (len > 0 && offset < directory_end)
        {
            bail!("A font table points outside the file.");
        }
        if len > 0 {
            ranges.push((offset, offset + len));
        }
        let expected = u32::from_be_bytes(table[4..8].try_into()?);
        let is_head = &table[..4] == b"head";
        let mut checksum = 0u32;
        for (index, word) in bytes[offset..offset + len].chunks(4).enumerate() {
            // The head table checksum is computed with checkSumAdjustment set to zero.
            let mut padded = [0u8; 4];
            if !(is_head && index == 2) {
                padded[..word.len()].copy_from_slice(word);
            }
            checksum = checksum.wrapping_add(u32::from_be_bytes(padded));
        }
        if checksum != expected {
            bail!("A font table checksum is invalid; the original file was left unchanged.");
        }
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|r| r[0].1 > r[1].0) {
        bail!("Font tables overlap.");
    }
    let face = ttf_parser::Face::parse(&bytes, 0)
        .map_err(|e| anyhow::anyhow!("Font parser rejected the file: {e:?}"))?;
    if face.number_of_glyphs() == 0 {
        bail!("The font contains no glyphs.");
    }
    let full_name = face
        .names()
        .into_iter()
        .filter(|n| n.name_id == ttf_parser::name_id::FULL_NAME)
        .find_map(|n| n.to_string())
        .context("The font has no readable full name.")?;
    if full_name.trim().is_empty() || full_name.len() > 512 || full_name.contains('\0') {
        bail!("The font name is invalid.");
    }
    let extension = if &bytes[..4] == b"OTTO" { "otf" } else { "ttf" };
    let hash = digest(&bytes);
    Ok(Font {
        bytes,
        full_name,
        extension,
        hash,
    })
}

#[cfg(windows)]
pub fn install_with_progress(
    fonts: &[Font],
    mut progress: impl FnMut(usize, usize),
) -> Result<(usize, usize, Vec<crate::model::Installation>)> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE},
        RegKey,
    };
    let dir = std::env::var_os("LOCALAPPDATA").context("Windows LOCALAPPDATA is unavailable.")?;
    let dir = std::path::PathBuf::from(dir).join("Microsoft/Windows/Fonts");
    fs::create_dir_all(&dir)?;
    let key_path = "Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(key_path, KEY_READ | KEY_WRITE)?;
    let system = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(key_path, KEY_READ)
        .ok();
    let mut receipts = Vec::new();
    let (count, skipped) = install_into_recorded(
        fonts,
        &dir,
        &key,
        system.as_ref(),
        0,
        &mut progress,
        &mut receipts,
    )?;
    Ok((count, skipped, receipts))
}

fn registered_name_contains_face(registered: &str, full_name: &str) -> bool {
    let registered = registered.trim().to_lowercase();
    let full_name = full_name.trim().to_lowercase();
    let base = registered
        .strip_suffix(" (truetype)")
        .or_else(|| registered.strip_suffix(" (opentype)"))
        .unwrap_or(&registered);
    // Windows registers TTC members together, e.g. "Cambria & Cambria Math".
    // Be conservative: an apparent member match protects the existing registration.
    base == full_name || base.split('&').any(|member| member.trim() == full_name)
}

#[cfg(windows)]
fn install_into_recorded(
    fonts: &[Font],
    dir: &Path,
    key: &winreg::RegKey,
    system: Option<&winreg::RegKey>,
    flags: u32,
    progress: &mut impl FnMut(usize, usize),
    receipts: &mut Vec<crate::model::Installation>,
) -> Result<(usize, usize)> {
    use std::{io::Write, os::windows::ffi::OsStrExt};
    use windows_sys::Win32::{
        Graphics::Gdi::{AddFontResourceExW, RemoveFontResourceExW},
        UI::WindowsAndMessaging::{
            SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_FONTCHANGE,
        },
    };
    fs::create_dir_all(dir)?;
    let mut added: Vec<(String, std::path::PathBuf, Vec<u16>)> = Vec::new();
    let mut skipped = 0;
    let result = (|| -> Result<()> {
        progress(0, fonts.len());
        for (index, font) in fonts.iter().enumerate() {
            let reg_name = format!(
                "{} ({})",
                font.full_name,
                if font.extension == "otf" {
                    "OpenType"
                } else {
                    "TrueType"
                }
            );
            // A name match in either registry hive protects the existing font, even if bytes differ.
            let already_present = [key].into_iter().chain(system).any(|k| {
                k.enum_values()
                    .filter_map(Result::ok)
                    .any(|(name, _)| registered_name_contains_face(&name, &font.full_name))
            });
            if already_present {
                skipped += 1;
                progress(index + 1, fonts.len());
                continue;
            }
            let dest = dir.join(format!("DafontBrowser-{}.{}", font.hash, font.extension));
            if dest.exists() {
                bail!(
                    "An unregistered file already exists for {}. Existing files were preserved.",
                    font.full_name
                );
            }
            let temp = dir.join(format!(".DafontBrowser-{}.tmp", font.hash));
            let mut output = fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temp)?;
            let staged = (|| -> Result<()> {
                output.write_all(&font.bytes)?;
                output.sync_all()?;
                Ok(())
            })();
            drop(output);
            if let Err(e) = staged {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
            if digest(&fs::read(&temp)?) != font.hash {
                let _ = fs::remove_file(&temp);
                bail!("Font integrity verification failed before installation.");
            }
            if let Err(e) = fs::rename(&temp, &dest) {
                let _ = fs::remove_file(&temp);
                return Err(e.into());
            }
            let wide: Vec<u16> = dest.as_os_str().encode_wide().chain(Some(0)).collect();
            if unsafe { AddFontResourceExW(wide.as_ptr(), flags, std::ptr::null()) } == 0 {
                let _ = fs::remove_file(&dest);
                bail!(
                    "Windows rejected {}. No existing fonts were changed.",
                    font.full_name
                );
            }
            if let Err(e) = key.set_value(&reg_name, &dest.to_string_lossy().as_ref()) {
                unsafe {
                    RemoveFontResourceExW(wide.as_ptr(), flags, std::ptr::null());
                }
                let _ = fs::remove_file(&dest);
                return Err(e.into());
            }
            added.push((reg_name, dest, wide));
            progress(index + 1, fonts.len());
        }
        Ok(())
    })();
    if let Err(e) = result {
        for (name, dest, wide) in added.iter().rev() {
            let _ = key.delete_value(name);
            unsafe {
                RemoveFontResourceExW(wide.as_ptr(), flags, std::ptr::null());
            }
            let _ = fs::remove_file(dest);
        }
        if flags == 0 {
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_FONTCHANGE,
                    0,
                    0,
                    SMTO_ABORTIFHUNG,
                    1000,
                    std::ptr::null_mut(),
                );
            }
        }
        return Err(e);
    }
    if flags == 0 {
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_FONTCHANGE,
                0,
                0,
                SMTO_ABORTIFHUNG,
                1000,
                std::ptr::null_mut(),
            );
        }
    }
    for (_, path, _) in &added {
        if let Some(font) = fonts.iter().find(|f| {
            path.file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .ends_with(&f.hash)
        }) {
            receipts.push(crate::model::Installation {
                path: path.to_string_lossy().into(),
                full_name: font.full_name.clone(),
                sha256: font.hash.clone(),
                pack_id: String::new(),
                installed_at: Some(crate::model::now()),
            });
        }
    }
    Ok((added.len(), skipped))
}

#[cfg(not(windows))]
pub fn install_with_progress(
    _: &[Font],
    _: impl FnMut(usize, usize),
) -> Result<(usize, usize, Vec<crate::model::Installation>)> {
    bail!("Font installation is available on Windows only.")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn existing_collection_faces_are_recognized_without_substring_matches() {
        for name in ["Cambria", "Cambria Math", "CAMBRIA MATH"] {
            assert!(registered_name_contains_face(
                "Cambria & Cambria Math (TrueType)",
                name
            ));
        }
        assert!(registered_name_contains_face("Arial (OpenType)", "Arial"));
        assert!(!registered_name_contains_face(
            "Cambria & Cambria Math (TrueType)",
            "Cam"
        ));
        assert!(!registered_name_contains_face(
            "Cambria & Cambria Math (TrueType)",
            "Cambria Bold"
        ));
    }
    #[test]
    fn rejects_truncated_and_disguised_fonts() {
        for b in [
            vec![],
            b"MZ executable".to_vec(),
            b"OTTO\0\x01\0\0\0\0\0\0".to_vec(),
        ] {
            assert!(inspect_font(b).is_err());
        }
    }
    #[test]
    fn rejects_html_instead_of_zip() {
        assert!(inspect_zip(b"<html>Access denied</html>").is_err());
    }
    #[test]
    fn rejects_zip_traversal() {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        z.start_file("../evil.ttf", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"fake").unwrap();
        assert!(inspect_zip(&z.finish().unwrap().into_inner())
            .unwrap_err()
            .to_string()
            .contains("unsafe"));
    }
    #[test]
    fn real_windows_font_is_valid_and_bit_corruption_is_rejected() {
        let path = std::path::Path::new("C:/Windows/Fonts/arial.ttf");
        if !path.exists() {
            return;
        }
        let original = fs::read(path).unwrap();
        let valid = inspect_font(original.clone()).unwrap();
        assert_eq!(valid.bytes, original);
        let mut corrupted = original;
        let offset = u32::from_be_bytes(corrupted[20..24].try_into().unwrap()) as usize;
        corrupted[offset] ^= 1;
        assert!(inspect_font(corrupted).is_err());
    }
    #[test]
    #[ignore = "requires a locally downloaded, unbundled DaFont sample"]
    fn real_dafont_pack_validates_without_modifying_font_bytes() {
        let bytes = fs::read("../artifacts/bebas_neue.zip").unwrap();
        let result = inspect_zip(&bytes).unwrap();
        assert!(!result.is_empty());
        for font in result {
            assert_eq!(digest(&font.bytes), font.hash);
        }
    }
    #[test]
    #[cfg(windows)]
    fn windows_private_install_batch_duplicates_and_rollback_preserve_bytes() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Graphics::Gdi::{RemoveFontResourceExW, FR_PRIVATE};
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let font_paths = ["C:/Windows/Fonts/arial.ttf", "C:/Windows/Fonts/arialbd.ttf"];
        if !font_paths.iter().all(|p| Path::new(p).exists()) {
            return;
        }
        let fonts = font_paths
            .iter()
            .map(|p| inspect_font(fs::read(p).unwrap()).unwrap())
            .collect::<Vec<_>>();
        let temp = tempfile::tempdir().unwrap();
        let key_path = format!(
            "Software\\DafontBrowserTests\\{}",
            temp.path().file_name().unwrap().to_string_lossy()
        );
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = root.create_subkey(&key_path).unwrap();
        let dir = temp.path().join("fonts");
        // A composite Windows collection registration must protect every named member.
        let existing_collection = temp.path().join("existing-collection.ttc");
        let existing_bytes = b"existing font file stays untouched";
        fs::write(&existing_collection, existing_bytes).unwrap();
        let composite = format!("{} & {} (TrueType)", fonts[0].full_name, fonts[1].full_name);
        let original_value = existing_collection.to_string_lossy().to_string();
        key.set_value(&composite, &original_value).unwrap();
        let mut progress_points = Vec::new();
        assert_eq!(
            install_into(&fonts, &dir, &key, None, FR_PRIVATE, &mut |done, total| {
                progress_points.push((done, total))
            })
            .unwrap(),
            (0, 2)
        );
        assert_eq!(progress_points, vec![(0, 2), (1, 2), (2, 2)]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(fs::read(&existing_collection).unwrap(), existing_bytes);
        assert_eq!(
            key.get_value::<String, _>(&composite).unwrap(),
            original_value
        );
        assert_eq!(key.enum_values().count(), 1);
        key.delete_value(&composite).unwrap();
        // Same installer, isolated directory and registry key, private GDI scope.
        assert_eq!(
            install_into(&fonts[..1], &dir, &key, None, FR_PRIVATE, &mut |_, _| {}).unwrap(),
            (1, 0)
        );
        assert_eq!(
            install_into(&fonts, &dir, &key, None, FR_PRIVATE, &mut |_, _| {}).unwrap(),
            (1, 1)
        );
        assert_eq!(
            install_into(&fonts, &dir, &key, None, FR_PRIVATE, &mut |_, _| {}).unwrap(),
            (0, 2)
        );
        for font in &fonts {
            let path = dir.join(format!("DafontBrowser-{}.{}", font.hash, font.extension));
            assert_eq!(fs::read(&path).unwrap(), font.bytes);
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            assert_ne!(
                unsafe { RemoveFontResourceExW(wide.as_ptr(), FR_PRIVATE, std::ptr::null()) },
                0
            );
            fs::remove_file(path).unwrap();
        }
        for item in key
            .enum_values()
            .collect::<std::io::Result<Vec<_>>>()
            .unwrap()
        {
            key.delete_value(item.0).unwrap();
        }
        let invalid = Font {
            bytes: b"invalid font".to_vec(),
            full_name: "Invalid Test Font".into(),
            extension: "ttf",
            hash: digest(b"invalid font"),
        };
        let first = inspect_font(fonts[0].bytes.clone()).unwrap();
        assert!(install_into(
            &[first, invalid],
            &dir,
            &key,
            None,
            FR_PRIVATE,
            &mut |_, _| {}
        )
        .is_err());
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        assert_eq!(key.enum_values().count(), 0);
        drop(key);
        root.delete_subkey_all(&key_path).unwrap();
    }
}

#[cfg(all(test, windows))]
fn install_into(
    fonts: &[Font],
    dir: &Path,
    key: &winreg::RegKey,
    system: Option<&winreg::RegKey>,
    flags: u32,
    progress: &mut impl FnMut(usize, usize),
) -> Result<(usize, usize)> {
    install_into_recorded(fonts, dir, key, system, flags, progress, &mut Vec::new())
}
