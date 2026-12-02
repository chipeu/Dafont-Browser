use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub page_url: String,
    pub license: String,
    pub status: String,
    pub error: Option<String>,
    pub downloaded_at: Option<u64>,
    pub sha256: Option<String>,
    pub bytes: u64,
    pub font_count: usize,
    pub installed_count: usize,
    #[serde(default)]
    pub download_total: Option<u64>,
    #[serde(default)]
    pub processed_fonts: usize,
    #[serde(default)]
    pub installed_at: Option<u64>,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub author: String,
}

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub pack_id: String,
    pub name: String,
    pub page_url: String,
    pub license: String,
    pub category: String,
    pub first_downloaded_at: u64,
    pub downloaded_at: u64,
    pub installed_at: Option<u64>,
    pub bytes: u64,
    pub font_count: usize,
    pub downloads: u32,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Preference {
    pub family: String,
    pub favorite: bool,
    pub pinned: bool,
    pub projects: Vec<String>,
    #[serde(default)]
    pub catalog: Option<crate::catalog::CatalogFont>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Installation {
    pub path: String,
    pub full_name: String,
    pub sha256: String,
    pub pack_id: String,
    pub installed_at: Option<u64>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub theme: String,
    pub retention_days: u32,
    #[serde(default = "enabled")]
    pub adblock_enabled: bool,
    #[serde(default = "enabled")]
    pub smooth_scrolling: bool,
}
fn enabled() -> bool {
    true
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            retention_days: 7,
            adblock_enabled: true,
            smooth_scrolling: true,
        }
    }
}

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub packs: Vec<Pack>,
    pub settings: Settings,
    #[serde(default)]
    pub cache_bytes: u64,
    #[serde(default)]
    pub cache_packs: usize,
    #[serde(default)]
    pub operation: Option<Operation>,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
    #[serde(default)]
    pub preferences: std::collections::BTreeMap<String, Preference>,
    #[serde(default)]
    pub projects: Vec<String>,
    #[serde(default)]
    pub installations: Vec<Installation>,
    #[serde(default)]
    pub removals: Vec<crate::manager::Removal>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    pub action: String,
    pub ids: Vec<String>,
    pub completed: usize,
    pub total: usize,
    pub errors: usize,
    pub running: bool,
}

pub struct Store {
    pub root: PathBuf,
    pub data: Snapshot,
}
impl Store {
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("cache"))?;
        let state_path = root.join("state.json");
        if !state_path.exists() && root.join("state.bak").exists() {
            fs::copy(root.join("state.bak"), &state_path)?;
        }
        let data = if state_path.exists() {
            match serde_json::from_slice(&fs::read(&state_path)?) {
                Ok(data) => data,
                Err(_) => {
                    fs::copy(
                        &state_path,
                        root.join(format!("state-recovery-{}.json", now())),
                    )?;
                    Snapshot::default()
                }
            }
        } else {
            Snapshot::default()
        };
        let mut store = Self { root, data };
        store.data.operation = None;
        // The journal is written before touching Windows; recover it if state was interrupted.
        if let Ok(backups) = fs::read_dir(store.root.join("font-backups")) {
            for backup in backups.flatten().take(20000) {
                if !backup.file_type().is_ok_and(|kind| kind.is_dir()) {
                    continue;
                }
                let journal = backup.path().join("removal.json");
                if !fs::metadata(&journal).is_ok_and(|m| m.len() <= 1024 * 1024) {
                    continue;
                }
                if let Ok(bytes) = fs::read(journal) {
                    if let Ok(removal) = serde_json::from_slice::<crate::manager::Removal>(&bytes) {
                        if backup.file_name().to_string_lossy() == removal.id
                            && !store.data.removals.iter().any(|r| r.id == removal.id)
                        {
                            store.data.removals.push(removal);
                        }
                    }
                }
            }
        }
        let legacy = store.data.packs.clone();
        for pack in &legacy {
            if pack.downloaded_at.is_some()
                && !store.data.history.iter().any(|h| h.pack_id == pack.id)
            {
                store.record_download(pack, false);
            }
        }
        for p in &mut store.data.packs {
            if p.status == "downloading" || p.status == "installing" {
                p.status = if p.sha256.is_some() {
                    "downloaded"
                } else {
                    "queued"
                }
                .into();
                p.error = Some("The last operation was interrupted. You can try again.".into());
            }
        }
        store.clear_cache(false)?;
        store.save()?;
        Ok(store)
    }
    pub fn cache_path(&self, id: &str) -> PathBuf {
        self.root.join("cache").join(format!("{id}.zip"))
    }
    pub fn refresh_cache_totals(&mut self) -> Result<()> {
        self.data.cache_bytes = 0;
        self.data.cache_packs = 0;
        for entry in fs::read_dir(self.root.join("cache"))? {
            let entry = entry?;
            if entry.file_type()?.is_file() && entry.path().extension().is_some_and(|e| e == "zip")
            {
                self.data.cache_bytes += entry.metadata()?.len();
                self.data.cache_packs += 1;
            }
        }
        Ok(())
    }
    pub fn save(&self) -> Result<()> {
        atomic_write(
            &self.root.join("state.json"),
            &serde_json::to_vec_pretty(&self.data)?,
        )
    }
    pub fn add(&mut self, id: &str, name: &str, license: &str) -> Result<()> {
        validate_id(id)?;
        if self.data.packs.iter().any(|p| p.id == id) {
            return Ok(());
        }
        if self.data.packs.len() >= 1000 {
            bail!("The cart is full. Remove some packs first.");
        }
        let mut pack = Pack {
            id: id.into(),
            name: name.chars().take(160).collect(),
            page_url: format!("https://www.dafont.com/{}.font", id.replace('_', "-")),
            license: license.chars().take(200).collect(),
            status: "queued".into(),
            error: None,
            downloaded_at: None,
            sha256: None,
            bytes: 0,
            font_count: 0,
            installed_count: 0,
            download_total: None,
            processed_fonts: 0,
            installed_at: None,
            category: String::new(),
            author: String::new(),
        };
        let path = self.cache_path(id);
        if path.exists() && fs::metadata(&path)?.len() <= crate::fonts::MAX_ZIP {
            if let Ok(bytes) = fs::read(&path) {
                if let Ok(fonts) = crate::fonts::inspect_zip(&bytes) {
                    pack.sha256 = Some(crate::fonts::digest(&bytes));
                    pack.bytes = bytes.len() as u64;
                    pack.font_count = fonts.len();
                    pack.status = "downloaded".into();
                    pack.downloaded_at = Some(
                        fs::metadata(path)?
                            .modified()?
                            .duration_since(UNIX_EPOCH)
                            .unwrap_or_default()
                            .as_secs(),
                    );
                }
            }
        }
        self.data.packs.push(pack);
        self.save()
    }
    pub fn record_download(&mut self, pack: &Pack, repeat: bool) {
        let Some(date) = pack.downloaded_at else {
            return;
        };
        if let Some(entry) = self.data.history.iter_mut().find(|h| h.pack_id == pack.id) {
            entry.name = pack.name.clone();
            entry.page_url = pack.page_url.clone();
            entry.license = pack.license.clone();
            entry.category = pack.category.clone();
            entry.downloaded_at = date;
            entry.bytes = pack.bytes;
            entry.font_count = pack.font_count;
            if repeat {
                entry.downloads = entry.downloads.saturating_add(1);
            }
        } else {
            self.data.history.push(HistoryEntry {
                pack_id: pack.id.clone(),
                name: pack.name.clone(),
                page_url: pack.page_url.clone(),
                license: pack.license.clone(),
                category: pack.category.clone(),
                first_downloaded_at: date,
                downloaded_at: date,
                installed_at: pack.installed_at,
                bytes: pack.bytes,
                font_count: pack.font_count,
                downloads: 1,
            });
        }
    }
    pub fn clear_cache(&mut self, manual: bool) -> Result<()> {
        let days = self.data.settings.retention_days;
        for p in &mut self.data.packs {
            validate_id(&p.id)?;
            let path = self.root.join("cache").join(format!("{}.zip", p.id));
            let expired = days > 0
                && p.downloaded_at
                    .is_some_and(|t| now().saturating_sub(t) >= u64::from(days) * 86400);
            if manual || expired || (p.sha256.is_some() && !path.exists()) {
                if path.exists() {
                    fs::remove_file(path)?;
                }
                p.sha256 = None;
                p.downloaded_at = None;
                p.bytes = 0;
                p.font_count = 0;
                p.status = if p.installed_count > 0 {
                    "installed"
                } else {
                    "queued"
                }
                .into();
                p.error = None;
            }
        }
        // Only app-owned cache filenames are eligible; never follow directory trees.
        for entry in fs::read_dir(self.root.join("cache"))? {
            let entry = entry?;
            let path = entry.path();
            if !entry.file_type()?.is_file() {
                continue;
            }
            let part = path.extension().is_some_and(|e| e == "part");
            let zip = path.extension().is_some_and(|e| e == "zip")
                && path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| validate_id(s).is_ok());
            let expired = days > 0
                && entry
                    .metadata()?
                    .modified()?
                    .elapsed()
                    .unwrap_or_default()
                    .as_secs()
                    >= u64::from(days) * 86400;
            if part || (zip && (manual || expired)) {
                fs::remove_file(path)?;
            }
        }
        self.refresh_cache_totals()?;
        self.save()
    }
}

pub fn validate_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.len() > 160
        || !id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    {
        bail!("Invalid DaFont font identifier.");
    }
    Ok(())
}

pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let temp = path.with_extension("tmp");
    let mut f = fs::File::create(&temp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    // Keep a recoverable backup and replace state in one Windows filesystem operation.
    let backup = path.with_extension("bak");
    if path.exists() {
        fs::copy(path, &backup)?;
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let from: Vec<u16> = temp.as_os_str().encode_wide().chain(Some(0)).collect();
        let to: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
        if unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(std::io::Error::last_os_error()).context("Could not save app state");
        }
    }
    #[cfg(not(windows))]
    fs::rename(&temp, path).context("Could not save app state")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_cannot_escape_cache() {
        for id in ["../x", "a/b", "A", "", "a?f=x", "x\\y", "a:b"] {
            assert!(validate_id(id).is_err(), "{id}");
        }
        assert!(validate_id("bebas_neue").is_ok());
    }
    #[test]
    fn cart_persists_and_deduplicates() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().into()).unwrap();
        s.add("test_font", "Test", "Demo").unwrap();
        s.add("test_font", "Test", "Demo").unwrap();
        assert_eq!(Store::open(dir.path().into()).unwrap().data.packs.len(), 1);
    }
    #[test]
    fn expiry_does_not_remove_installed_record_or_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().into()).unwrap();
        s.add("test", "Test", "").unwrap();
        fs::write(s.cache_path("test"), b"zip").unwrap();
        fs::write(s.root.join("cache/keep.txt"), b"keep").unwrap();
        let p = &mut s.data.packs[0];
        p.downloaded_at = Some(0);
        p.sha256 = Some("hash".into());
        p.installed_count = 2;
        s.clear_cache(false).unwrap();
        assert!(!s.cache_path("test").exists());
        assert!(s.root.join("cache/keep.txt").exists());
        assert_eq!(s.data.packs[0].status, "installed");
    }
    #[test]
    fn manual_clear_removes_detached_zips_but_not_unrelated_files() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path().into()).unwrap();
        fs::write(s.cache_path("removed_pack"), b"old zip").unwrap();
        fs::write(s.root.join("cache/keep.txt"), b"keep").unwrap();
        s.clear_cache(true).unwrap();
        assert!(!s.cache_path("removed_pack").exists());
        assert!(s.root.join("cache/keep.txt").exists());
        assert_eq!(s.data.cache_bytes, 0);
    }
    #[test]
    fn history_survives_cache_clear_collection_removal_and_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path().into()).unwrap();
        store.add("history_font", "History Font", "Demo").unwrap();
        let mut pack = store.data.packs[0].clone();
        pack.downloaded_at = Some(123);
        pack.bytes = 400;
        pack.font_count = 2;
        store.record_download(&pack, true);
        pack.downloaded_at = Some(456);
        store.record_download(&pack, true);
        store.data.packs.clear();
        store.clear_cache(true).unwrap();
        let reopened = Store::open(dir.path().into()).unwrap();
        let history = &reopened.data.history[0];
        assert_eq!(history.first_downloaded_at, 123);
        assert_eq!(history.downloaded_at, 456);
        assert_eq!(history.downloads, 2);
        assert_eq!(history.font_count, 2);
        assert_eq!(history.installed_at, None);
    }
    #[test]
    fn old_downloads_migrate_before_cache_expiry() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path().into()).unwrap();
        store.add("old", "Old", "").unwrap();
        store.data.packs[0].downloaded_at = Some(123);
        store.save().unwrap();
        let reopened = Store::open(dir.path().into()).unwrap();
        assert_eq!(reopened.data.history[0].downloaded_at, 123);
        assert_eq!(
            Store::open(dir.path().into()).unwrap().data.history.len(),
            1
        );
    }
}
