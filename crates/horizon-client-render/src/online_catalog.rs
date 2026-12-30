//! Online catalog client for the official Horizon mods, shaders, and resource packs registry.
//!
//! Fetches and parses [`INDEX_URL`] on a background thread, supports search filtering,
//! streams downloads into `<dir>/<filename>.part` with SHA-256 verification and atomic rename,
//! and safely uninstalls installed items.

use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Official Horizon registry index JSON.
pub const INDEX_URL: &str = "https://horizon-rust.github.io/horizon-mods/index.json";

/// Maximum index JSON size (32 MiB) accepted from the registry.
const MAX_INDEX_BYTES: u64 = 32 * 1024 * 1024;
/// Streaming copy chunk size (32 KiB).
const DOWNLOAD_CHUNK_SIZE: usize = 32 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogKind {
    Mods,
    Shaders,
    ResourcePacks,
}

impl CatalogKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mods => "Mods",
            Self::Shaders => "Shaders",
            Self::ResourcePacks => "Resource Packs",
        }
    }

    pub fn dir(self) -> &'static str {
        match self {
            Self::Mods => "horizon-mods",
            Self::Shaders => "shaderpacks",
            Self::ResourcePacks => "resourcepacks",
        }
    }

    pub fn import_code(self) -> u8 {
        match self {
            Self::Mods => 0,
            Self::Shaders => 1,
            Self::ResourcePacks => 2,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Mods),
            1 => Some(Self::Shaders),
            2 => Some(Self::ResourcePacks),
            _ => None,
        }
    }

    pub fn tab_index(self) -> usize {
        match self {
            Self::Mods => 0,
            Self::Shaders => 1,
            Self::ResourcePacks => 2,
        }
    }

    pub fn from_tab_index(idx: usize) -> Self {
        match idx {
            0 => Self::Mods,
            1 => Self::Shaders,
            2 => Self::ResourcePacks,
            _ => Self::Mods,
        }
    }

    fn from_raw_kind(raw: &str) -> Option<Self> {
        match raw {
            "mod" | "native-mod" => Some(Self::Mods),
            "shader" | "shaderpack" => Some(Self::Shaders),
            "resourcepack" => Some(Self::ResourcePacks),
            _ => None,
        }
    }

    fn fallback_extension(self, raw_kind: &str) -> &'static str {
        match self {
            Self::Mods => "hmod",
            Self::Shaders => {
                if raw_kind == "shader" {
                    "hshader"
                } else {
                    "zip"
                }
            }
            Self::ResourcePacks => "zip",
        }
    }
}

#[derive(Clone, Debug)]
pub struct CatalogItem {
    pub id: String,
    pub kind: CatalogKind,
    pub raw_kind: String,
    pub name: String,
    pub summary: String,
    pub version: String,
    pub api: String,
    pub compatible: bool,
    pub compat_note: Option<String>,
    pub download_url: String,
    pub filename: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Default)]
struct CatalogInner {
    items: Vec<CatalogItem>,
    attempted: bool,
    loading: bool,
    error: Option<String>,
    /// Currently active download: `(item_id, done_bytes, total_bytes)`.
    active_download: Option<(String, u64, u64)>,
    status_message: Option<String>,
    completed_installs: VecDeque<(CatalogKind, String)>,
    /// Cached directory listings per [`CatalogKind::tab_index`] so `draw()` avoids per-frame `read_dir`.
    installed_cache: [Option<Vec<String>>; 3],
}

pub struct CatalogState {
    inner: Arc<Mutex<CatalogInner>>,
}

impl Default for CatalogState {
    fn default() -> Self {
        Self::new()
    }
}

impl CatalogState {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(CatalogInner::default())),
        }
    }

    /// Triggers [`Self::refresh`] once if the index has not been requested yet.
    pub fn ensure_loaded(&mut self) {
        let should_fetch = {
            let guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            !guard.attempted && !guard.loading
        };
        if should_fetch {
            self.refresh();
        }
    }

    /// Fetches [`INDEX_URL`] on a background thread and updates the catalog list.
    pub fn refresh(&mut self) {
        self.invalidate_all_installed();
        {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard.loading {
                return;
            }
            guard.attempted = true;
            guard.loading = true;
            guard.error = None;
        }
        let inner = Arc::clone(&self.inner);
        let spawn = std::thread::Builder::new()
            .name("catalog-index".into())
            .spawn(move || {
                let result = fetch_index();
                let mut guard = inner
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.loading = false;
                match result {
                    Ok(items) => {
                        guard.items = items;
                        guard.error = None;
                    }
                    Err(err) => {
                        log::warn!("MoltenCraft catalog refresh failed: {err}");
                        guard.error = Some(err);
                    }
                }
            });
        if let Err(err) = spawn {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.loading = false;
            guard.error = Some(format!("Could not start catalog thread: {err}"));
        }
    }

    pub fn is_loading(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .loading
    }

    pub fn error(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .error
            .clone()
    }

    /// Invalidates the cached directory scan for one category.
    pub fn invalidate_installed(&self, kind: CatalogKind) {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .installed_cache[kind.tab_index()] = None;
    }

    /// Invalidates the cached directory scans for all categories.
    pub fn invalidate_all_installed(&self) {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .installed_cache = [None, None, None];
    }

    pub fn total_count(&self, kind: CatalogKind) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .items
            .iter()
            .filter(|item| item.kind == kind && !(cfg!(target_os = "android") && item.raw_kind == "native-mod"))
            .count()
    }

    /// Returns items of `kind` matching `query` (case-insensitive substring on name, id, summary),
    /// compatible items sorted first.
    pub fn items(&self, kind: CatalogKind, query: &str) -> Vec<CatalogItem> {
        let needle = query.trim().to_ascii_lowercase();
        let guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut out: Vec<CatalogItem> = guard
            .items
            .iter()
            .filter(|item| {
                if item.kind != kind {
                    return false;
                }
                // Desktop-only Rust source mods (`native-mod`) cannot be compiled on Android.
                if cfg!(target_os = "android") && item.raw_kind == "native-mod" {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                item.name.to_ascii_lowercase().contains(&needle)
                    || item.id.to_ascii_lowercase().contains(&needle)
                    || item.summary.to_ascii_lowercase().contains(&needle)
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            b.compatible
                .cmp(&a.compatible)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
        out
    }

    /// Cached check for whether `filename` or an entry matching `id` prefix exists in `kind.dir()`.
    pub fn is_installed_cached(&self, kind: CatalogKind, filename: &str, id: &str) -> bool {
        let mut guard = self
            .inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let idx = kind.tab_index();
        let entries = guard.installed_cache[idx].get_or_insert_with(|| scan_dir_names(kind.dir()));
        entries.iter().any(|name| {
            (is_safe_basename(filename) && name.eq_ignore_ascii_case(filename))
                || matches_id_prefix(name, id)
        })
    }

    /// Checks whether `filename` or an entry matching `id` prefix exists inside `kind.dir()`.
    pub fn is_installed(kind: CatalogKind, filename: &str, id: &str) -> bool {
        let dir = Path::new(kind.dir());
        if is_safe_basename(filename) && dir.join(filename).exists() {
            return true;
        }
        if id.is_empty() {
            return false;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            if file_name
                .to_str()
                .is_some_and(|name| matches_id_prefix(name, id))
            {
                return true;
            }
        }
        false
    }

    /// Downloads and installs `item` in a background thread, verifying SHA-256 when provided.
    pub fn install(&mut self, item: &CatalogItem) {
        if !is_safe_basename(&item.filename) || !is_http_url(&item.download_url) {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.status_message = Some(format!("Invalid catalog item: {}", item.name));
            return;
        }
        {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((ref active_id, _, _)) = guard.active_download {
                if active_id != &item.id {
                    guard.status_message = Some("Another download is already in progress".into());
                }
                return;
            }
            guard.active_download = Some((item.id.clone(), 0u64, item.size));
            guard.status_message = Some(format!("Downloading {}...", item.name));
        }
        let item = item.clone();
        let inner = Arc::clone(&self.inner);
        let spawn = std::thread::Builder::new()
            .name("catalog-download".into())
            .spawn(move || {
                let result = download_and_install(&item, &inner);
                let mut guard = inner
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                guard.active_download = None;
                match result {
                    Ok(()) => {
                        guard.installed_cache[item.kind.tab_index()] = None;
                        guard.status_message = Some(format!("Installed {}", item.name));
                        guard
                            .completed_installs
                            .push_back((item.kind, item.filename.clone()));
                    }
                    Err(err) => {
                        log::warn!("MoltenCraft catalog install failed ({}): {err}", item.id);
                        guard.status_message = Some(format!("Install failed: {err}"));
                    }
                }
            });
        if let Err(err) = spawn {
            let mut guard = self
                .inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.active_download = None;
            guard.status_message = Some(format!("Could not start download: {err}"));
        }
    }

    /// Removes an installed file or folder inside `kind.dir()`, rejecting invalid paths.
    /// Falls back to matching entries by `id` prefix when a differently-versioned file is installed.
    pub fn uninstall(kind: CatalogKind, filename: &str) -> Result<(), String> {
        Self::uninstall_with_id(kind, filename, "")
    }

    /// Removes an installed file or folder by exact `filename` or matching `id` prefix.
    pub fn uninstall_with_id(kind: CatalogKind, filename: &str, id: &str) -> Result<(), String> {
        if !is_safe_basename(filename) {
            return Err("Invalid filename".into());
        }
        let dir = Path::new(kind.dir());
        let direct = dir.join(filename);
        let target = if direct.exists() {
            direct
        } else if !id.is_empty() {
            let matched = fs::read_dir(dir).ok().and_then(|entries| {
                entries.flatten().find_map(|entry| {
                    let name = entry.file_name();
                    let s = name.to_str()?;
                    (is_safe_basename(s) && matches_id_prefix(s, id)).then(|| entry.path())
                })
            });
            match matched {
                Some(p) => p,
                None => return Err(format!("{filename} is not installed")),
            }
        } else {
            return Err(format!("{filename} is not installed"));
        };
        if target.is_dir() {
            fs::remove_dir_all(&target).map_err(|e| format!("Failed to remove {filename}: {e}"))
        } else {
            fs::remove_file(&target).map_err(|e| format!("Failed to remove {filename}: {e}"))
        }
    }

    /// Returns `(item_id, done_bytes, total_bytes)` while a download is running.
    pub fn active_download(&self) -> Option<(String, u64, u64)> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .active_download
            .clone()
    }

    pub fn status_message(&self) -> Option<String> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .status_message
            .clone()
    }

    pub fn clear_status(&self) {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .status_message = None;
    }

    pub fn take_completed_install(&mut self) -> Option<(CatalogKind, String)> {
        self.inner
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .completed_installs
            .pop_front()
    }
}

fn user_agent() -> String {
    format!("MoltenCraft/{}", env!("CARGO_PKG_VERSION"))
}

fn fetch_index() -> Result<Vec<CatalogItem>, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent(&user_agent())
        .build();
    let response = agent
        .get(INDEX_URL)
        .set("Accept", "application/json")
        .call()
        .map_err(|e| format!("Could not fetch catalog: {e}"))?;
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_INDEX_BYTES)
        .read_to_string(&mut body)
        .map_err(|e| format!("Could not read catalog response: {e}"))?;
    parse_index_json(&body)
}

fn download_and_install(
    item: &CatalogItem,
    inner: &Arc<Mutex<CatalogInner>>,
) -> Result<(), String> {
    let dir = Path::new(item.kind.dir());
    fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    let dest = dir.join(&item.filename);
    let part = dir.join(format!("{}.part", item.filename));

    let step = (|| -> Result<(), String> {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(30))
            .user_agent(&user_agent())
            .build();
        let response = agent
            .get(&item.download_url)
            .call()
            .map_err(|e| format!("Download request failed: {e}"))?;
        let total = response
            .header("Content-Length")
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&n| n > 0u64)
            .unwrap_or(item.size);
        {
            let mut guard = inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.active_download = Some((item.id.clone(), 0u64, total));
        }

        let mut reader = response.into_reader();
        let mut out = fs::File::create(&part)
            .map_err(|e| format!("Could not create {}: {e}", part.display()))?;
        let mut hasher = Sha256::new();
        let mut buf = [0u8; DOWNLOAD_CHUNK_SIZE];
        let mut done = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Network read failed: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|e| format!("Disk write failed: {e}"))?;
            hasher.update(&buf[..n]);
            done = done.saturating_add(n as u64);
            let mut guard = inner
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            guard.active_download = Some((item.id.clone(), done, total));
        }
        out.flush()
            .map_err(|e| format!("Disk flush failed: {e}"))?;
        drop(out);

        let expected = item.sha256.trim().to_ascii_lowercase();
        if !expected.is_empty() {
            let actual = hex_lower(&hasher.finalize());
            if actual != expected {
                return Err(format!("SHA-256 mismatch for {}", item.filename));
            }
        }

        if let Err(err) = fs::rename(&part, &dest) {
            if dest.is_file() {
                let _ = fs::remove_file(&dest);
                fs::rename(&part, &dest)
                    .map_err(|e| format!("Could not finalize {}: {e}", item.filename))?;
            } else {
                return Err(format!("Could not finalize {}: {err}", item.filename));
            }
        }
        Ok(())
    })();

    if step.is_err() {
        let _ = fs::remove_file(&part);
    }
    step
}

/// Parses a Horizon registry `index.json` payload into sorted [`CatalogItem`] entries.
pub fn parse_index_json(text: &str) -> Result<Vec<CatalogItem>, String> {
    let root: Value =
        serde_json::from_str(text).map_err(|e| format!("Invalid catalog JSON: {e}"))?;

    let mut revoked_ids: HashSet<String> = HashSet::new();
    let mut revoked_hashes: HashSet<(String, String)> = HashSet::new();
    if let Some(revoked) = root.get("revoked").and_then(Value::as_array) {
        for entry in revoked {
            let Some(id) = entry
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            match entry
                .get("sha256")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                Some(hash) => {
                    revoked_hashes.insert((id.to_owned(), hash.to_ascii_lowercase()));
                }
                None => {
                    revoked_ids.insert(id.to_owned());
                }
            }
        }
    }

    let projects = root
        .get("projects")
        .and_then(Value::as_array)
        .ok_or_else(|| "Catalog JSON missing projects array".to_owned())?;

    let mut items = Vec::new();
    for project in projects {
        let Some(id) = project
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        if revoked_ids.contains(id) || project.get("revoked").and_then(Value::as_bool) == Some(true)
        {
            continue;
        }
        let Some(raw_kind) = project
            .get("kind")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(kind) = CatalogKind::from_raw_kind(raw_kind) else {
            continue;
        };
        let Some(versions) = project.get("versions").and_then(Value::as_array) else {
            continue;
        };

        let chosen = versions.iter().find_map(|ver| {
            if ver.get("revoked").and_then(Value::as_bool) == Some(true) {
                return None;
            }
            let file = ver.get("file")?;
            let url = file.get("url").and_then(Value::as_str)?.trim();
            if !is_http_url(url) {
                return None;
            }
            let sha256 = file
                .get("sha256")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            if !sha256.is_empty() && revoked_hashes.contains(&(id.to_owned(), sha256.clone())) {
                return None;
            }
            let version = ver
                .get("version")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_owned();
            let api = ver
                .get("api")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_owned();
            let size = file.get("size").and_then(Value::as_u64).unwrap_or(0u64);
            let candidate_name = file
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .or_else(|| filename_from_url(url))
                .unwrap_or("");
            let filename = sanitize_filename(candidate_name, id, kind, raw_kind);
            Some((version, api, url.to_owned(), filename, size, sha256))
        });

        let Some((version, api, download_url, filename, size, sha256)) = chosen else {
            continue;
        };

        let (compatible, compat_note) = match raw_kind {
            "native-mod" => (
                !cfg!(target_os = "android"),
                Some("Desktop Rust mod".to_owned()),
            ),
            "shader" => {
                if api.is_empty() || api == "0.1" {
                    (true, None)
                } else {
                    (
                        false,
                        Some(format!(
                            "Needs Shader API {api} (use Classic .zip shaders)"
                        )),
                    )
                }
            }
            "shaderpack" => (true, Some("Classic .zip".to_owned())),
            _ => (true, None),
        };

        let name = project
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(id)
            .to_owned();
        let summary = project
            .get("summary")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                project
                    .get("description")
                    .and_then(Value::as_str)
                    .and_then(|d| d.lines().map(str::trim).find(|l| !l.is_empty()))
            })
            .unwrap_or("")
            .to_owned();

        items.push(CatalogItem {
            id: id.to_owned(),
            kind,
            raw_kind: raw_kind.to_owned(),
            name,
            summary,
            version,
            api,
            compatible,
            compat_note,
            download_url,
            filename,
            size,
            sha256,
        });
    }

    items.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    Ok(items)
}

fn scan_dir_names(dir: &str) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && !n.ends_with(".part"))
        .collect()
}

fn is_http_url(url: &str) -> bool {
    url.split_once(':').is_some_and(|(scheme, rest)| {
        (scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
            && rest.starts_with("//")
            && rest.len() > 2
    })
}

fn filename_from_url(url: &str) -> Option<&str> {
    let without_fragment = url.split('#').next().unwrap_or(url);
    let without_query = without_fragment.split('?').next().unwrap_or(without_fragment);
    without_query
        .rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
}

fn sanitize_filename(raw: &str, id: &str, kind: CatalogKind, raw_kind: &str) -> String {
    let last_segment = raw
        .rsplit(['/', '\\'])
        .find(|segment| !segment.trim().is_empty())
        .unwrap_or("");
    let cleaned = sanitize_token(last_segment);
    if is_safe_basename(&cleaned) {
        return cleaned;
    }
    let safe_id = sanitize_token(id);
    let stem = if safe_id.is_empty() {
        "item"
    } else {
        safe_id.as_str()
    };
    format!("{stem}.{}", kind.fallback_extension(raw_kind))
}

fn sanitize_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch == '/' || ch == '\\' || ch == '\0' || ch.is_control() {
            continue;
        }
        if matches!(ch, ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    while out.contains("..") {
        out = out.replace("..", "_");
    }
    out.trim().trim_start_matches('.').to_owned()
}

fn is_safe_basename(name: &str) -> bool {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || name.contains('\0')
    {
        return false;
    }
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

fn matches_id_prefix(entry_name: &str, id: &str) -> bool {
    if id.is_empty() || entry_name.starts_with('.') || entry_name.ends_with(".part") {
        return false;
    }
    let lower_name = entry_name.to_ascii_lowercase();
    let lower_id = id.to_ascii_lowercase();
    lower_name.strip_prefix(&lower_id).is_some_and(|rest| {
        rest.is_empty()
            || rest.starts_with('.')
            || rest.starts_with('-')
            || rest.starts_with('_')
    })
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_INDEX: &str = r#"{
        "schema": 1,
        "revoked": [
            { "id": "bad_mod", "sha256": null, "reason": "removed" },
            { "id": "zoom", "sha256": "deadbeef", "reason": "broken build" }
        ],
        "projects": [
            {
                "id": "zoom",
                "kind": "mod",
                "name": "Zoom",
                "summary": "Hold a key to zoom in.",
                "versions": [
                    {
                        "version": "1.1.0",
                        "file": {
                            "name": "zoom-1.1.0.hmod",
                            "url": "https://example.invalid/zoom-1.1.0.hmod",
                            "size": 100,
                            "sha256": "DEADBEEF"
                        }
                    },
                    {
                        "version": "1.0.0",
                        "file": {
                            "name": "../traversal/zoom-1.0.0.hmod",
                            "url": "https://example.invalid/zoom-1.0.0.hmod",
                            "size": 2048,
                            "sha256": "0123456789abcdef"
                        }
                    }
                ]
            },
            {
                "id": "bad_mod",
                "kind": "mod",
                "name": "Revoked Mod",
                "summary": "Should not appear.",
                "versions": [
                    {
                        "version": "1.0.0",
                        "file": {
                            "url": "https://example.invalid/bad.hmod",
                            "size": 50,
                            "sha256": "aaaa"
                        }
                    }
                ]
            },
            {
                "id": "fast_chunks",
                "kind": "native-mod",
                "name": "Fast Chunks",
                "summary": "Native chunk booster.",
                "versions": [
                    {
                        "version": "0.2.0",
                        "file": {
                            "url": "https://example.invalid/releases/fast_chunks-0.2.0.hmod?dl=1",
                            "size": 4096,
                            "sha256": "abcd"
                        }
                    }
                ]
            },
            {
                "id": "golden_hour",
                "kind": "shader",
                "name": "Golden Hour",
                "summary": "Warm sunset shader.",
                "versions": [
                    {
                        "version": "1.0.0",
                        "file": {
                            "url": "https://example.invalid/golden_hour.hshader",
                            "size": 8192,
                            "sha256": ""
                        }
                    }
                ]
            },
            {
                "id": "classic_glow",
                "kind": "shaderpack",
                "name": "Classic Glow",
                "summary": "Classic zip shader pack.",
                "versions": [
                    {
                        "version": "2.0.0",
                        "file": {
                            "url": "https://example.invalid/classic_glow.zip",
                            "size": 16384,
                            "sha256": "1111"
                        }
                    }
                ]
            },
            {
                "id": "clean_ui",
                "kind": "resourcepack",
                "name": "Clean UI",
                "summary": "Minimalist textures.",
                "versions": [
                    {
                        "version": "3.1",
                        "file": {
                            "url": "https://example.invalid/clean_ui.zip",
                            "size": 65536,
                            "sha256": "2222"
                        }
                    }
                ]
            },
            {
                "id": "skip_pack",
                "kind": "modpack",
                "name": "Skipped Modpack",
                "summary": "Not shown in these tabs.",
                "versions": [
                    {
                        "version": "1.0",
                        "file": {
                            "url": "https://example.invalid/skip.hpack",
                            "size": 128,
                            "sha256": "3333"
                        }
                    }
                ]
            },
            {
                "id": "empty_url",
                "kind": "mod",
                "name": "Empty URL",
                "summary": "No download URL.",
                "versions": [
                    {
                        "version": "1.0",
                        "file": {
                            "url": "",
                            "size": 0,
                            "sha256": ""
                        }
                    }
                ]
            }
        ]
    }"#;

    #[test]
    fn parses_kinds_filters_revoked_and_sanitizes_filenames() {
        let items = parse_index_json(SAMPLE_INDEX).expect("sample index parses");
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            ["Classic Glow", "Clean UI", "Fast Chunks", "Golden Hour", "Zoom"]
        );

        let zoom = items.iter().find(|i| i.id == "zoom").unwrap();
        assert_eq!(zoom.kind, CatalogKind::Mods);
        assert_eq!(zoom.raw_kind, "mod");
        assert_eq!(zoom.version, "1.0.0");
        assert_eq!(zoom.filename, "zoom-1.0.0.hmod");
        assert_eq!(zoom.size, 2048);

        let native = items.iter().find(|i| i.id == "fast_chunks").unwrap();
        assert_eq!(native.kind, CatalogKind::Mods);
        assert_eq!(native.raw_kind, "native-mod");
        assert_eq!(native.filename, "fast_chunks-0.2.0.hmod");

        let shader = items.iter().find(|i| i.id == "golden_hour").unwrap();
        assert_eq!(shader.kind, CatalogKind::Shaders);
        assert_eq!(shader.raw_kind, "shader");
        assert_eq!(shader.filename, "golden_hour.hshader");

        let shaderpack = items.iter().find(|i| i.id == "classic_glow").unwrap();
        assert_eq!(shaderpack.kind, CatalogKind::Shaders);
        assert_eq!(shaderpack.raw_kind, "shaderpack");
        assert_eq!(shaderpack.filename, "classic_glow.zip");

        let rpack = items.iter().find(|i| i.id == "clean_ui").unwrap();
        assert_eq!(rpack.kind, CatalogKind::ResourcePacks);
        assert_eq!(rpack.raw_kind, "resourcepack");
        assert_eq!(rpack.filename, "clean_ui.zip");
    }

    #[test]
    fn kind_helpers_and_path_safety() {
        assert_eq!(CatalogKind::Mods.dir(), "horizon-mods");
        assert_eq!(CatalogKind::Shaders.dir(), "shaderpacks");
        assert_eq!(CatalogKind::ResourcePacks.dir(), "resourcepacks");
        assert_eq!(CatalogKind::from_code(0), Some(CatalogKind::Mods));
        assert_eq!(CatalogKind::from_code(1), Some(CatalogKind::Shaders));
        assert_eq!(CatalogKind::from_code(2), Some(CatalogKind::ResourcePacks));
        assert_eq!(CatalogKind::from_code(9), None);
        assert_eq!(CatalogKind::from_tab_index(0), CatalogKind::Mods);
        assert_eq!(CatalogKind::from_tab_index(1), CatalogKind::Shaders);
        assert_eq!(CatalogKind::from_tab_index(2), CatalogKind::ResourcePacks);

        assert!(CatalogState::uninstall(CatalogKind::Mods, "../escape.hmod").is_err());
        assert!(CatalogState::uninstall(CatalogKind::Mods, "a/b.hmod").is_err());
        assert!(CatalogState::uninstall(CatalogKind::Mods, r"a\b.hmod").is_err());
        assert!(matches_id_prefix("zoom-1.0.hmod", "zoom"));
        assert!(!matches_id_prefix("zoom-1.0.hmod.part", "zoom"));
        assert!(!matches_id_prefix("zoombie.hmod", "zoom"));
    }
}
