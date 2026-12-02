use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use unicode_normalization::UnicodeNormalization;

pub const FONT_KEY: &str = "Software\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
pub fn family_key(name: &str) -> String {
    name.nfkc()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn path_key(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\").to_lowercase()
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Face {
    pub family: String,
    pub full_name: String,
    pub style: String,
    pub postscript: String,
    pub weight: u16,
    pub italic: bool,
    pub index: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub path: String,
    pub format: String,
    pub scope: String,
    pub registered_names: Vec<String>,
    pub faces: Vec<Face>,
    pub health: String,
    pub issue: Option<String>,
    pub bytes: u64,
    pub removable: bool,
    pub registered: bool,
    pub fingerprint: Option<String>,
    #[serde(default)]
    pub windows_check: Option<String>,
}
#[derive(Clone, Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub fonts: Vec<Entry>,
    pub scanned_at: u64,
    pub warnings: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Registration {
    pub name: String,
    pub bytes: Vec<u8>,
    pub kind: u32,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Removal {
    pub id: String,
    pub family: String,
    pub original_path: String,
    pub backup_path: Option<String>,
    pub sha256: Option<String>,
    pub registrations: Vec<Registration>,
    pub removed_at: u64,
    pub restored: bool,
    #[serde(default)]
    pub applied: bool,
}
struct Cached {
    stamp: (u64, u128),
    entry: Entry,
}
#[derive(Default)]
pub struct Manager {
    pub entries: Mutex<Vec<Entry>>,
    cache: Mutex<BTreeMap<String, Cached>>,
    pub gate: tokio::sync::Mutex<()>,
    pub preview_gate: tokio::sync::Mutex<()>,
}

#[derive(Default)]
struct Source {
    path: PathBuf,
    user: Vec<String>,
    system: Vec<String>,
    in_user_dir: bool,
}

fn font_name(face: &ttf_parser::Face<'_>, ids: &[u16]) -> Option<String> {
    ids.iter()
        .find_map(|id| {
            face.names()
                .into_iter()
                .filter(|n| n.name_id == *id)
                .find_map(|n| n.to_string())
        })
        .map(|name| name.chars().filter(|c| !c.is_control()).take(256).collect())
}
fn fallback_faces(names: &[String], path: &Path) -> Vec<Face> {
    let label = names.first().cloned().unwrap_or_else(|| {
        path.file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into()
    });
    let label = label
        .trim_end_matches(" (TrueType)")
        .trim_end_matches(" (OpenType)");
    label
        .split(" & ")
        .map(|name| Face {
            family: name.into(),
            full_name: name.into(),
            style: "Unknown".into(),
            postscript: String::new(),
            weight: 400,
            italic: false,
            index: 0,
        })
        .collect()
}
fn inspect(source: &Source) -> Entry {
    let key = path_key(&source.path);
    let scope = if source.system.is_empty() && source.in_user_dir {
        "user"
    } else if !source.system.is_empty() {
        "allUsers"
    } else if !source.user.is_empty() {
        "user"
    } else {
        "system"
    };
    let registered_names = source
        .user
        .iter()
        .chain(&source.system)
        .cloned()
        .collect::<Vec<_>>();
    let ext = source
        .path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase();
    let mut entry = Entry {
        id: crate::fonts::digest(key.as_bytes())[..24].into(),
        path: source.path.to_string_lossy().into(),
        format: ext,
        scope: scope.into(),
        registered_names: registered_names.clone(),
        faces: fallback_faces(&registered_names, &source.path),
        health: "healthy".into(),
        issue: None,
        bytes: 0,
        removable: scope == "user",
        registered: !registered_names.is_empty(),
        fingerprint: None,
        windows_check: None,
    };
    if key.starts_with("\\\\") {
        entry.health = "unverified".into();
        entry.issue = Some("Network font paths are not read automatically.".into());
        entry.removable = false;
        return entry;
    }
    let meta = match fs::symlink_metadata(&source.path) {
        Ok(m) => m,
        Err(e) => {
            entry.health = "broken".into();
            entry.issue = Some(if e.kind() == std::io::ErrorKind::NotFound {
                "The registered font file is missing.".into()
            } else {
                format!("The font file could not be read: {e}")
            });
            return entry;
        }
    };
    entry.bytes = meta.len();
    if entry.scope == "user" && !source.in_user_dir {
        entry.removable = false;
    }
    if !meta.is_file() || meta.file_type().is_symlink() {
        entry.health = "unverified".into();
        entry.issue = Some("The font path is not a regular file.".into());
        entry.removable = false;
        return entry;
    }
    if meta.len() > 96 * 1024 * 1024 {
        entry.health = "unverified".into();
        entry.issue = Some("This large font was not fully validated.".into());
        return entry;
    }
    if !matches!(entry.format.as_str(), "TTF" | "OTF" | "TTC" | "OTC") {
        entry.health = "unverified".into();
        entry.issue = Some("Legacy font format; use Windows to inspect it.".into());
        return entry;
    }
    let data = match fs::read(&source.path) {
        Ok(data) => data,
        Err(e) => {
            entry.health = "broken".into();
            entry.issue = Some(format!("The font file could not be read: {e}"));
            return entry;
        }
    };
    let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1);
    if count == 0 || count > 256 {
        entry.health = "broken".into();
        entry.issue = Some("The font collection header is invalid.".into());
        return entry;
    }
    let mut faces = Vec::new();
    for index in 0..count {
        let face = match ttf_parser::Face::parse(&data, index) {
            Ok(f) => f,
            Err(e) => {
                entry.health = if !entry.registered
                    && matches!(e, ttf_parser::FaceParsingError::UnknownMagic)
                {
                    "unverified"
                } else {
                    "broken"
                }
                .into();
                entry.issue = Some(if entry.health == "unverified" {
                    "This unregistered file is not a recognized font. It may be system metadata; no repair is suggested.".into()
                } else {
                    format!("Font structure could not be read ({e:?}).")
                });
                return entry;
            }
        };
        if face.number_of_glyphs() == 0 {
            entry.health = "broken".into();
            entry.issue = Some("This font contains no glyphs.".into());
            return entry;
        }
        let family = font_name(&face, &[16, 1]).unwrap_or_else(|| entry.faces[0].family.clone());
        let full_name = font_name(&face, &[4]).unwrap_or_else(|| family.clone());
        faces.push(Face {
            family,
            full_name,
            style: font_name(&face, &[17, 2]).unwrap_or_else(|| "Regular".into()),
            postscript: font_name(&face, &[6]).unwrap_or_default(),
            weight: face.weight().to_number(),
            italic: face.is_italic(),
            index,
        });
    }
    entry.faces = faces;
    entry.fingerprint = Some(crate::fonts::digest(&data));
    if ttf_parser::fonts_in_collection(&data).is_none() {
        if let Err(e) = crate::fonts::inspect_font(data) {
            entry.health = "warning".into();
            entry.issue = Some(format!("Validation warning: {e}"));
        }
    }
    if !entry.registered && entry.health == "healthy" {
        entry.health = "warning".into();
        entry.issue = Some("Font file found without a Windows registration.".into());
    }
    entry
}

#[cfg(windows)]
fn expanded_path(value: &str, user: bool, user_root: &Path, system_root: &Path) -> PathBuf {
    let mut expanded = value.trim_matches('"').to_string();
    for (name, replacement) in std::env::vars() {
        expanded = expanded.replace(&format!("%{name}%"), &replacement);
    }
    let path = PathBuf::from(expanded);
    if path.is_absolute() {
        path
    } else if user && user_root.join(&path).exists() {
        user_root.join(path)
    } else {
        system_root.join(path)
    }
}

#[cfg(windows)]
pub fn roots() -> Result<(PathBuf, PathBuf)> {
    let user = std::env::var_os("LOCALAPPDATA").context("Windows LOCALAPPDATA is unavailable")?;
    let windows = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    Ok((
        PathBuf::from(user).join("Microsoft/Windows/Fonts"),
        PathBuf::from(windows).join("Fonts"),
    ))
}

#[cfg(windows)]
pub fn scan(manager: &Manager) -> Result<Scan> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        RegKey,
    };
    let (user_root, system_root) = roots()?;
    let mut sources: BTreeMap<String, Source> = BTreeMap::new();
    let mut warnings = Vec::new();
    for (hive, user) in [(HKEY_CURRENT_USER, true), (HKEY_LOCAL_MACHINE, false)] {
        match RegKey::predef(hive).open_subkey(FONT_KEY) {
            Ok(registry) => {
                for value in registry.enum_values() {
                    let (name, _) = match value {
                        Ok(v) => v,
                        Err(_) => {
                            warnings
                                .push("Some Windows font registrations could not be read.".into());
                            continue;
                        }
                    };
                    let Ok(value) = registry.get_value::<String, _>(&name) else {
                        continue;
                    };
                    if value.len() > 32768 {
                        continue;
                    }
                    let path = expanded_path(&value, user, &user_root, &system_root);
                    let source = sources.entry(path_key(&path)).or_insert_with(|| Source {
                        path: path.clone(),
                        ..Source::default()
                    });
                    if user {
                        source.user.push(name);
                    } else {
                        source.system.push(name);
                    }
                    source.in_user_dir = path.starts_with(&user_root);
                }
            }
            Err(e) => {
                if !user {
                    warnings.push(format!("All-user registrations could not be read: {e}"));
                }
            }
        }
    }
    for (root, user) in [(&user_root, true), (&system_root, false)] {
        if let Ok(files) = fs::read_dir(root) {
            for file in files.flatten() {
                let path = file.path();
                let ext = path
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase();
                if !matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc" | "fon" | "fnt") {
                    continue;
                }
                sources.entry(path_key(&path)).or_insert(Source {
                    path,
                    in_user_dir: user,
                    ..Source::default()
                });
            }
        }
    }
    if sources.len() > 20000 {
        warnings.push("The scan reached its 20,000-file limit. Some fonts are not shown.".into());
    }
    let mut fonts = Vec::new();
    let mut cache = manager.cache.lock().unwrap();
    let mut live = HashSet::new();
    for (key, source) in sources.into_iter().take(20000) {
        live.insert(key.clone());
        let stamp = fs::metadata(&source.path)
            .ok()
            .map(|m| {
                (
                    m.len(),
                    m.modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|t| t.as_nanos())
                        .unwrap_or(0),
                )
            })
            .unwrap_or((0, 0));
        let names = source
            .user
            .iter()
            .chain(&source.system)
            .cloned()
            .collect::<Vec<_>>();
        let entry = if let Some(cached) = cache.get(&key).filter(|c| {
            c.stamp == stamp
                && c.entry.registered_names == names
                && c.entry.scope
                    == if !source.system.is_empty() {
                        "allUsers"
                    } else if source.in_user_dir || !source.user.is_empty() {
                        "user"
                    } else {
                        "system"
                    }
        }) {
            cached.entry.clone()
        } else {
            let mut entry = inspect(&source);
            if entry.bytes > 0
                && matches!(entry.format.as_str(), "TTF" | "OTF" | "TTC" | "OTC")
                && entry.health != "unverified"
            {
                match windows_font_check(&source.path) {
                    Ok(true) => {
                        entry.windows_check =
                            Some("Windows loaded each face and read sampled glyph metrics.".into());
                        if entry.health == "broken" {
                            entry.health = "warning".into();
                            entry.issue = Some("Windows can open this font, but the structural parser could not fully validate it.".into());
                        }
                    }
                    Ok(false) => {
                        entry.windows_check = Some(
                            "Windows does not recognize a supported font format in this file."
                                .into(),
                        );
                        if entry.health != "broken" {
                            entry.health = "unverified".into();
                            entry.issue = entry.windows_check.clone();
                        }
                    }
                    Err(e) => {
                        entry.windows_check = Some(format!("Windows font check failed: {e}"));
                        entry.health = "broken".into();
                        entry.issue = entry.windows_check.clone();
                    }
                }
            }
            cache.insert(
                key,
                Cached {
                    stamp,
                    entry: entry.clone(),
                },
            );
            entry
        };
        fonts.push(entry);
    }
    cache.retain(|key, _| live.contains(key));
    fonts.sort_by(|a, b| {
        a.faces[0]
            .family
            .to_lowercase()
            .cmp(&b.faces[0].family.to_lowercase())
    });
    *manager.entries.lock().unwrap() = fonts.clone();
    Ok(Scan {
        fonts,
        scanned_at: crate::model::now(),
        warnings,
    })
}

#[cfg(not(windows))]
pub fn scan(_: &Manager) -> Result<Scan> {
    bail!("Font management is available on Windows.")
}

pub fn find(manager: &Manager, id: &str) -> Result<Entry> {
    manager
        .entries
        .lock()
        .unwrap()
        .iter()
        .find(|f| f.id == id)
        .cloned()
        .context("Font not found. Refresh Manage and try again.")
}

// File references and faces are process-local and released here. Nothing is installed.
#[cfg(windows)]
fn windows_font_check(path: &Path) -> Result<bool> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{core::PCWSTR, Win32::Graphics::DirectWrite::*};
    let wide = path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    unsafe {
        let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let file = factory.CreateFontFileReference(PCWSTR(wide.as_ptr()), None)?;
        let mut supported = windows::core::BOOL(0);
        let mut file_type = DWRITE_FONT_FILE_TYPE_UNKNOWN;
        let mut face_type = DWRITE_FONT_FACE_TYPE_UNKNOWN;
        let mut count = 0;
        file.Analyze(
            &mut supported,
            &mut file_type,
            Some(&mut face_type),
            &mut count,
        )?;
        if !supported.as_bool() {
            return Ok(false);
        }
        if count == 0 || count > 256 {
            bail!("Invalid face count reported by Windows.");
        }
        for i in 0..count {
            let face = factory.CreateFontFace(
                face_type,
                &[Some(file.clone())],
                i,
                DWRITE_FONT_SIMULATIONS_NONE,
            )?;
            let glyphs = face.GetGlyphCount();
            if glyphs == 0 {
                bail!("Windows found no glyphs.");
            }
            let sample_count = 32u32.min(u32::from(glyphs));
            let indices = (0..sample_count)
                .map(|n| {
                    (n * u32::from(glyphs.saturating_sub(1)) / (sample_count - 1).max(1)) as u16
                })
                .collect::<Vec<_>>();
            let mut metrics = vec![DWRITE_GLYPH_METRICS::default(); indices.len()];
            face.GetDesignGlyphMetrics(
                indices.as_ptr(),
                indices.len() as u32,
                metrics.as_mut_ptr(),
                false,
            )?;
        }
    }
    Ok(true)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewCheck {
    pub missing: String,
}
pub fn preview_check(entry: &Entry, index: u32, sample: &str) -> Result<PreviewCheck> {
    if !matches!(entry.format.as_str(), "TTF" | "OTF" | "TTC" | "OTC") {
        bail!("Character coverage is unavailable for this format.");
    }
    let path = Path::new(&entry.path);
    if path_key(path).starts_with("\\\\") {
        bail!("Network paths are not read automatically.");
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        bail!("Preview requires a regular font file.");
    }
    if metadata.len() > 96 * 1024 * 1024 {
        bail!("Font exceeds the preview check size limit.");
    }
    let data = fs::read(path)?;
    let face = ttf_parser::Face::parse(&data, index)
        .map_err(|e| anyhow::anyhow!("Font structure could not be read ({e:?})."))?;
    let mut missing = String::new();
    for ch in sample.chars().take(160).filter(|c| {
        !c.is_whitespace()
            && !c.is_control()
            && !matches!(*c, '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}')
    }) {
        if face.glyph_index(ch).is_none() && !missing.contains(ch) {
            missing.push(ch);
        }
    }
    Ok(PreviewCheck { missing })
}

fn file_hash(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = f.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
fn owned_file(path: &Path, user_root: &Path) -> Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.file_type().is_symlink() {
        bail!("This font path cannot be changed safely.");
    }
    let root = fs::canonicalize(user_root)?;
    let actual = fs::canonicalize(path)?;
    #[cfg(windows)]
    {
        let windows = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| "C:/Windows".into());
        if let Ok(windows) = fs::canonicalize(windows) {
            if root.starts_with(windows) {
                bail!("Use Windows font settings for this location.");
            }
        }
    }
    Ok(actual.starts_with(root))
}
fn backup_file(root: &Path, removal: &Removal) -> Result<PathBuf> {
    if removal.id.is_empty()
        || removal.id.len() > 128
        || !removal
            .id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        bail!("Invalid font backup identifier.");
    }
    Ok(root.join("font-backups").join(&removal.id).join("font.bin"))
}

#[cfg(windows)]
fn registrations_for(
    registry: &winreg::RegKey,
    path: &Path,
    user_root: &Path,
    system_root: &Path,
) -> Result<Vec<Registration>> {
    let mut entries = Vec::new();
    for value in registry.enum_values() {
        let (name, raw) = value?;
        if let Ok(value) = registry.get_value::<String, _>(&name) {
            if path_key(&expanded_path(&value, true, user_root, system_root)) == path_key(path) {
                entries.push(Registration {
                    name,
                    bytes: raw.bytes,
                    kind: raw.vtype as u32,
                });
            }
        }
    }
    Ok(entries)
}

#[cfg(windows)]
pub fn prepare_removal(entry: &Entry, root: &Path) -> Result<Removal> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    if !entry.removable || entry.scope != "user" {
        bail!("Use Windows font settings to manage this font.");
    }
    let (user_root, system_root) = roots()?;
    if Path::new(&entry.path).exists() && !owned_file(Path::new(&entry.path), &user_root)? {
        bail!("Use Windows font settings for fonts stored outside your account font folder.");
    }
    let (registry, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(FONT_KEY)?;
    prepare_with(entry, root, &user_root, &system_root, &registry)
}

#[cfg(windows)]
fn prepare_with(
    entry: &Entry,
    root: &Path,
    user_root: &Path,
    system_root: &Path,
    registry: &winreg::RegKey,
) -> Result<Removal> {
    let path = PathBuf::from(&entry.path);
    let registrations = registrations_for(registry, &path, user_root, system_root)?;
    if registrations.is_empty() && !path.exists() {
        bail!("This font is already removed. Refresh Manage.");
    }
    let id = format!(
        "{}-{}",
        entry.id,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    );
    let mut removal = Removal {
        id,
        family: entry
            .faces
            .first()
            .map(|f| f.family.clone())
            .unwrap_or_else(|| "Font".into()),
        original_path: entry.path.clone(),
        backup_path: None,
        sha256: None,
        registrations,
        removed_at: crate::model::now(),
        restored: false,
        applied: false,
    };
    fs::create_dir_all(root.join("font-backups").join(&removal.id))?;
    if owned_file(&path, user_root)? {
        let destination = backup_file(root, &removal)?;
        fs::create_dir_all(destination.parent().unwrap())?;
        // Reserve the backup filename so a previous backup is never overwritten.
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&destination)?;
        let mut original = fs::File::open(&path)?;
        std::io::copy(&mut original, &mut output)?;
        output.sync_all()?;
        drop(output);
        let original_hash = file_hash(&path)?;
        if file_hash(&destination)? != original_hash {
            bail!("Backup verification failed. The font has not been changed.");
        }
        removal.sha256 = Some(original_hash);
        removal.backup_path = Some(destination.to_string_lossy().into());
    }
    crate::model::atomic_write(
        &root
            .join("font-backups")
            .join(&removal.id)
            .join("removal.json"),
        &serde_json::to_vec_pretty(&removal)?,
    )?;
    Ok(removal)
}

#[cfg(windows)]
fn raw_value(value: &Registration) -> Result<winreg::RegValue> {
    use winreg::enums::{REG_EXPAND_SZ, REG_SZ};
    let vtype = if value.kind == REG_SZ as u32 {
        REG_SZ
    } else if value.kind == REG_EXPAND_SZ as u32 {
        REG_EXPAND_SZ
    } else {
        bail!("Unsupported font registration type.");
    };
    Ok(winreg::RegValue {
        bytes: value.bytes.clone(),
        vtype,
    })
}

#[cfg(windows)]
fn font_resource(path: &Path, add: bool, flags: u32) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{AddFontResourceExW, RemoveFontResourceExW};
    let wide = path
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect::<Vec<_>>();
    unsafe {
        if add {
            AddFontResourceExW(wide.as_ptr(), flags, std::ptr::null()) != 0
        } else {
            RemoveFontResourceExW(wide.as_ptr(), flags, std::ptr::null()) != 0
        }
    }
}
#[cfg(windows)]
fn refresh_fonts() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_FONTCHANGE,
    };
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

#[cfg(windows)]
pub fn apply_removal(removal: &Removal, root: &Path) -> Result<()> {
    use winreg::{
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
        RegKey,
    };
    let (user_root, system_root) = roots()?;
    if let Ok(system) = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(FONT_KEY) {
        if !registrations_for(
            &system,
            Path::new(&removal.original_path),
            &user_root,
            &system_root,
        )?
        .is_empty()
        {
            bail!("This font is now registered for all users. Use Windows font settings.");
        }
    }
    let (registry, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(FONT_KEY)?;
    apply_with(removal, root, &user_root, &registry, 0)?;
    refresh_fonts();
    Ok(())
}

#[cfg(windows)]
fn apply_with(
    removal: &Removal,
    root: &Path,
    user_root: &Path,
    registry: &winreg::RegKey,
    flags: u32,
) -> Result<()> {
    let path = Path::new(&removal.original_path);
    for registration in &removal.registrations {
        let current = registry
            .get_raw_value(&registration.name)
            .context("The registration changed. Refresh Manage before uninstalling.")?;
        if current.bytes != registration.bytes || current.vtype as u32 != registration.kind {
            bail!("The font registration changed. Refresh Manage before uninstalling.");
        }
    }
    let remove_file = removal.backup_path.is_some();
    if remove_file {
        let backup = backup_file(root, removal)?;
        if !owned_file(path, user_root)?
            || Some(file_hash(path)?) != removal.sha256
            || Some(file_hash(&backup)?) != removal.sha256
        {
            bail!("The font or backup changed. No font was removed.");
        }
    }
    let unloaded = if remove_file {
        font_resource(path, false, flags)
    } else {
        false
    };
    let mut deleted: Vec<&Registration> = Vec::new();
    let result = (|| -> Result<()> {
        for registration in &removal.registrations {
            registry.delete_value(&registration.name)?;
            deleted.push(registration);
        }
        if remove_file {
            fs::remove_file(path).context(
                "Windows is still using this font. Close apps that use it, then try again.",
            )?;
        }
        Ok(())
    })();
    if let Err(e) = result {
        for registration in deleted {
            let _ = registry.set_raw_value(&registration.name, &raw_value(registration)?);
        }
        if unloaded {
            font_resource(path, true, flags);
        }
        return Err(e);
    }
    Ok(())
}

#[cfg(windows)]
pub fn restore(removal: &Removal, root: &Path) -> Result<()> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let (user_root, _) = roots()?;
    let (registry, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(FONT_KEY)?;
    restore_with(removal, root, &user_root, &registry, 0)?;
    refresh_fonts();
    Ok(())
}

#[cfg(windows)]
fn restore_with(
    removal: &Removal,
    root: &Path,
    user_root: &Path,
    registry: &winreg::RegKey,
    flags: u32,
) -> Result<()> {
    let path = Path::new(&removal.original_path);
    for registration in &removal.registrations {
        match registry.get_raw_value(&registration.name) {
            Ok(value)
                if value.bytes == registration.bytes
                    && value.vtype.clone() as u32 == registration.kind => {}
            Ok(_) => {
                bail!("A different font now uses this registration. Existing fonts were kept.")
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let mut created = false;
    if removal.backup_path.is_some() {
        let backup = backup_file(root, removal)?;
        if Some(file_hash(&backup)?) != removal.sha256 {
            bail!("Font backup integrity check failed.");
        }
        fs::create_dir_all(user_root)?;
        let parent = fs::canonicalize(path.parent().context("Invalid original font path")?)?;
        if !parent.starts_with(fs::canonicalize(user_root)?) {
            bail!("The original path is outside your Windows font folder.");
        }
        if path.exists() {
            if !owned_file(path, user_root)? || Some(file_hash(path)?) != removal.sha256 {
                bail!("A different font file exists at this path. It was kept.");
            }
        } else {
            let mut source = fs::File::open(&backup)?;
            let mut destination = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?;
            if let Err(e) =
                std::io::copy(&mut source, &mut destination).and_then(|_| destination.sync_all())
            {
                drop(destination);
                let _ = fs::remove_file(path);
                return Err(e.into());
            }
            created = true;
        }
    }
    let mut added: Vec<&Registration> = Vec::new();
    let result = (|| -> Result<()> {
        for registration in &removal.registrations {
            if registry.get_raw_value(&registration.name).is_err() {
                registry.set_raw_value(&registration.name, &raw_value(registration)?)?;
                added.push(registration);
            }
        }
        // Restoring a broken font restores its previous state; Windows may still reject loading it.
        if path.exists() && removal.backup_path.is_some() && (created || !added.is_empty()) {
            font_resource(path, true, flags);
        }
        Ok(())
    })();
    if let Err(e) = result {
        for value in added {
            let _ = registry.delete_value(&value.name);
        }
        if created {
            let _ = fs::remove_file(path);
        }
        return Err(e);
    }
    Ok(())
}

#[cfg(windows)]
pub fn open_folder(entry: &Entry) -> Result<()> {
    let path = PathBuf::from(&entry.path);
    if !path.exists() {
        bail!("The font file is missing.");
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", path.display()))
        .spawn()?;
    Ok(())
}

#[cfg(windows)]
pub fn windows_settings() -> Result<()> {
    std::process::Command::new("explorer.exe")
        .arg("ms-settings:fonts")
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn prepare_removal(_: &Entry, _: &Path) -> Result<Removal> {
    bail!("Windows only")
}
#[cfg(not(windows))]
pub fn apply_removal(_: &Removal, _: &Path) -> Result<()> {
    bail!("Windows only")
}
#[cfg(not(windows))]
pub fn restore(_: &Removal, _: &Path) -> Result<()> {
    bail!("Windows only")
}
#[cfg(not(windows))]
pub fn open_folder(_: &Entry) -> Result<()> {
    bail!("Windows only")
}
#[cfg(not(windows))]
pub fn windows_settings() -> Result<()> {
    bail!("Windows only")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_preserve_family_identity() {
        assert_eq!(family_key("Bebas Neue"), family_key("BEBAS-NEUE"));
        assert_ne!(family_key("Cambria"), family_key("Cambria Math"));
    }
    #[test]
    fn missing_and_unreadable_fonts_are_visible() {
        let source = Source {
            path: PathBuf::from("Z:/not-a-real-folder/missing.ttf"),
            user: vec!["Missing (TrueType)".into()],
            ..Source::default()
        };
        let font = inspect(&source);
        assert_eq!(font.health, "broken");
        assert_eq!(font.faces[0].family, "Missing");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.ttf");
        fs::write(&path, b"not a font").unwrap();
        let font = inspect(&Source {
            path,
            user: vec!["Bad font (TrueType)".into()],
            in_user_dir: true,
            ..Source::default()
        });
        assert_eq!(font.health, "broken");
    }
    #[cfg(windows)]
    #[test]
    fn isolated_uninstall_restore_and_conflicts_preserve_original_bytes() {
        use winreg::{enums::HKEY_CURRENT_USER, RegKey};
        let root = tempfile::tempdir().unwrap();
        let user = root.path().join("user-fonts");
        fs::create_dir(&user).unwrap();
        let key_path = format!(
            "Software\\DafontBrowserTests\\manager-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let hive = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hive.create_subkey(&key_path).unwrap();
        let path = user.join("fixture.ttf");
        let original = b"isolated broken font fixture";
        fs::write(&path, original).unwrap();
        key.set_value("Fixture (TrueType)", &path.to_string_lossy().as_ref())
            .unwrap();
        let entry = inspect(&Source {
            path: path.clone(),
            user: vec!["Fixture (TrueType)".into()],
            in_user_dir: true,
            ..Source::default()
        });
        let plan = prepare_with(
            &entry,
            root.path(),
            &user,
            &root.path().join("system"),
            &key,
        )
        .unwrap();
        assert_eq!(
            fs::read(backup_file(root.path(), &plan).unwrap()).unwrap(),
            original
        );
        fs::write(&path, b"changed").unwrap();
        assert!(apply_with(&plan, root.path(), &user, &key, 16).is_err());
        assert!(key.get_raw_value("Fixture (TrueType)").is_ok());
        fs::write(&path, original).unwrap();
        apply_with(&plan, root.path(), &user, &key, 16).unwrap();
        assert!(!path.exists());
        assert!(key.get_raw_value("Fixture (TrueType)").is_err());
        key.set_value("Fixture (TrueType)", &"different.ttf")
            .unwrap();
        assert!(restore_with(&plan, root.path(), &user, &key, 16).is_err());
        assert!(!path.exists());
        key.delete_value("Fixture (TrueType)").unwrap();
        restore_with(&plan, root.path(), &user, &key, 16).unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
        restore_with(&plan, root.path(), &user, &key, 16).unwrap();
        let second = prepare_with(
            &entry,
            root.path(),
            &user,
            &root.path().join("system"),
            &key,
        )
        .unwrap();
        fs::write(
            backup_file(root.path(), &second).unwrap(),
            b"tampered backup",
        )
        .unwrap();
        assert!(apply_with(&second, root.path(), &user, &key, 16).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        drop(key);
        hive.delete_subkey_all(&key_path).unwrap();
    }
    #[cfg(windows)]
    #[test]
    fn native_scan_is_read_only_and_includes_windows_collection_faces() {
        let result = scan(&Manager::default()).unwrap();
        assert!(!result.fonts.is_empty());
        assert!(result
            .fonts
            .iter()
            .any(|f| f.format == "TTC" && f.faces.len() > 1));
        assert!(result
            .fonts
            .iter()
            .filter(|f| f.scope != "user")
            .all(|f| !f.removable));
    }
    #[test]
    fn unregistered_non_font_files_are_not_reported_as_broken_installed_fonts() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("metadata.ttf");
        fs::write(&path, b"not actually font data").unwrap();
        let result = inspect(&Source {
            path,
            ..Source::default()
        });
        assert_eq!(result.health, "unverified");
        assert!(!result.registered);
    }
    #[cfg(windows)]
    #[test]
    fn windows_loader_and_sample_coverage_are_distinct_checks() {
        let path = PathBuf::from("C:/Windows/Fonts/arial.ttf");
        assert!(windows_font_check(&path).unwrap());
        let entry = inspect(&Source {
            path,
            system: vec!["Arial (TrueType)".into()],
            ..Source::default()
        });
        let result = preview_check(&entry, 0, "Aa123\u{10ffff}").unwrap();
        assert_eq!(result.missing, "\u{10ffff}");
        let root = tempfile::tempdir().unwrap();
        let bad = root.path().join("bad.ttf");
        fs::write(&bad, b"invalid font").unwrap();
        assert!(!windows_font_check(&bad).unwrap_or(false));
    }
}
