// SPDX-License-Identifier: GPL-3.0-or-later
//! Sequential Patch Chainer — strictly for manually added / external Non-Steam games.
//!
//! Targets GOG offline installers, physical disc copies + archived patches, itch.io,
//! and standalone builds. Never modifies or renames patch files on disk (preserves
//! multi-part installers like `patch.exe` + `patch-1.bin`).

use crate::steam::{app_config_dir, find_proton_binary, has_cli_on_path, steam_root};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

/// Per-file fingerprint used for pre/post patch manifest diffs and post-boot baselines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileFingerprint {
    pub size: u64,
    pub mtime_ns: u128,
    pub hash: u64,
}

/// Summary of target game directory changes produced by a single patch step.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ManifestDiff {
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    pub sample_paths: Vec<String>,
}

impl ManifestDiff {
    pub fn total_changed(&self) -> usize {
        self.added + self.modified + self.removed
    }
}

/// Outcome of pre-run integrity checks on a single patch file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntegrityStatus {
    Passed(String),
    Skipped(String),
    Failed(String),
}

/// Execution state of a queued patch item inside the wizard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatchStepStatus {
    Pending,
    Checking,
    Running,
    Done {
        changed_files: usize,
        note: String,
    },
    /// Patch exited 0, but 0 files changed in the target game directory.
    WarningNoChanges(String),
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct QueuedPatch {
    pub path: PathBuf,
    pub name: String,
    pub status: PatchStepStatus,
    pub integrity: Option<IntegrityStatus>,
}

impl QueuedPatch {
    pub fn from_path(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("patch")
            .to_string();
        Self {
            path,
            name,
            status: PatchStepStatus::Pending,
            integrity: None,
        }
    }
}

/// Persisted metadata for the latest pre-chain backup snapshot for a Non-Steam game.
#[derive(Clone, Debug)]
pub struct SnapshotRecord {
    pub appid: u32,
    pub game_dir: PathBuf,
    pub snapshot_dir: PathBuf,
    pub created_ts: u64,
}

/// Messages streamed from the background patch worker thread back to `AppState`.
#[derive(Clone, Debug)]
pub enum PatchWorkerEvent {
    SnapshotReady(SnapshotRecord),
    SnapshotFailed(String),
    StepIntegrity {
        idx: usize,
        status: IntegrityStatus,
    },
    StepStatus {
        idx: usize,
        status: PatchStepStatus,
    },
    Log(String),
    ChainFinished {
        completed: usize,
        total: usize,
        halted_on_error: bool,
        had_no_change_warning: bool,
    },
}

/// Interactive Sequential Patch Chainer modal state (Non-Steam games only).
#[derive(Clone, Debug)]
pub struct PatchChainerState {
    pub appid: u32,
    pub title: String,
    pub game_dir: PathBuf,
    pub compat_data_path: PathBuf,
    pub runtime: String,
    pub is_windows: bool,
    pub queue: Vec<QueuedPatch>,
    pub verify_integrity: bool,
    pub create_snapshot: bool,
    pub running: bool,
    pub finished: bool,
    pub halted_on_error: bool,
    pub active_snapshot: Option<SnapshotRecord>,
    pub baseline_info: Option<(u64, usize)>,
    pub logs: Vec<String>,
}

impl PatchChainerState {
    pub fn new(
        appid: u32,
        title: String,
        game_dir: PathBuf,
        compat_data_path: PathBuf,
        runtime: String,
        is_windows: bool,
    ) -> Self {
        let active_snapshot = load_snapshot_record(appid).filter(|r| r.snapshot_dir.is_dir());
        let baseline_info = load_baseline_summary(appid);
        Self {
            appid,
            title,
            game_dir,
            compat_data_path,
            runtime,
            is_windows,
            queue: Vec::new(),
            verify_integrity: true,
            create_snapshot: true,
            running: false,
            finished: false,
            halted_on_error: false,
            active_snapshot,
            baseline_info,
            logs: Vec::new(),
        }
    }

    pub fn push_log(&mut self, line: String) {
        self.logs.push(line);
        if self.logs.len() > 80 {
            let overflow = self.logs.len() - 80;
            self.logs.drain(0..overflow);
        }
    }

    pub fn add_paths(&mut self, paths: Vec<PathBuf>) {
        let mut added = 0usize;
        for p in paths {
            if !p.is_file() || !is_supported_patch_file(&p) {
                continue;
            }
            if !self.queue.iter().any(|q| q.path == p) {
                self.queue.push(QueuedPatch::from_path(p));
                added += 1;
            }
        }
        if added > 0 {
            self.auto_sort_queue();
            self.finished = false;
            self.halted_on_error = false;
            self.push_log(format!("Queued {added} patch file(s) (auto-sorted)."));
        }
    }

    pub fn auto_sort_queue(&mut self) {
        let mut paths: Vec<PathBuf> = self.queue.drain(..).map(|q| q.path).collect();
        sort_patch_paths(&mut paths);
        self.queue = paths.into_iter().map(QueuedPatch::from_path).collect();
    }

    pub fn move_up(&mut self, idx: usize) {
        if !self.running && idx > 0 && idx < self.queue.len() {
            self.queue.swap(idx, idx - 1);
        }
    }

    pub fn move_down(&mut self, idx: usize) {
        if !self.running && idx + 1 < self.queue.len() {
            self.queue.swap(idx, idx + 1);
        }
    }

    pub fn remove_at(&mut self, idx: usize) {
        if !self.running && idx < self.queue.len() {
            self.queue.remove(idx);
        }
    }
}

pub fn is_supported_patch_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "sh" | "msi")
}

/// Collect patch installers from a folder (non-recursive; ignores `.bin` / checksum sidecars).
pub fn collect_patches_in_dir(dir: &Path) -> Vec<PathBuf> {
    let Ok(rd) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_supported_patch_file(p))
        .collect();
    sort_patch_paths(&mut out);
    out
}

fn sanitize_dialog_title(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .filter(|c| !c.is_control())
        .collect();
    cleaned.trim_start_matches('-').to_string()
}

/// Native Linux file picker returning 1..N patch files (`.exe` / `.sh` / `.msi`).
pub fn pick_patch_files_dialog(title: &str) -> Vec<PathBuf> {
    let filter = "*.exe *.sh *.msi";
    let safe_title = sanitize_dialog_title(title);
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            "--multiple",
            "--separator=\n",
            &format!("--title={safe_title}"),
            &format!("--file-filter=Patch Installers | {filter}"),
            "--file-filter=All Files | *",
        ])
        .output()
    {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .collect();
        }
        return Vec::new();
    }
    if let Ok(out) = Command::new("kdialog")
        .args([
            "--getopenfilename",
            "--multiple",
            "--separate-output",
            ".",
            &format!("{filter} | Patch Installers"),
        ])
        .output()
    {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(|l| l.trim())
                .filter(|l| !l.is_empty())
                .map(PathBuf::from)
                .collect();
        }
    }
    Vec::new()
}

/// Native Linux directory picker for selecting a folder full of patches.
pub fn pick_patch_folder_dialog(title: &str) -> Option<PathBuf> {
    let safe_title = sanitize_dialog_title(title);
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            "--directory",
            &format!("--title={safe_title}"),
        ])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
        return None;
    }
    if let Ok(out) = Command::new("kdialog")
        .args(["--getexistingdirectory", "."])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Sorting: Natural/SemVer + GOG `from_X_to_Y` chain heuristics
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum NatPart {
    Num(u64),
    Text(String),
}

fn natural_key(s: &str) -> Vec<NatPart> {
    let mut parts = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut val: u64 = 0;
            while let Some(&d) = chars.peek() {
                if let Some(digit) = d.to_digit(10) {
                    val = val.saturating_mul(10).saturating_add(digit as u64);
                    chars.next();
                } else {
                    break;
                }
            }
            parts.push(NatPart::Num(val));
        } else {
            let mut buf = String::new();
            while let Some(&ch) = chars.peek() {
                if ch.is_ascii_digit() {
                    break;
                }
                buf.push(ch.to_ascii_lowercase());
                chars.next();
            }
            parts.push(NatPart::Text(buf));
        }
    }
    parts
}

/// Extract GOG-style `(<from>, <to>)` version tokens from names like:
/// `patch_game_1.0.0_to_1.1.0.exe`, `patch_1.2_to_1.3_(12345).sh`, `update_v1.0_to_v1.2.exe`.
pub fn parse_from_to_versions(filename: &str) -> Option<(String, String)> {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);
    let lower = stem.to_ascii_lowercase();
    let marker_idx = lower.find("_to_")?;
    let before = &stem[..marker_idx];
    let after = &stem[marker_idx + 4..];

    let from_raw = before
        .rsplit(|c: char| matches!(c, '_' | '-' | ' '))
        .find(|tok| tok.chars().any(|c| c.is_ascii_digit()))?;
    let to_raw = after
        .split(|c: char| matches!(c, '_' | '-' | ' ' | '('))
        .find(|tok| !tok.is_empty() && tok.chars().any(|c| c.is_ascii_digit()))?;

    let from_norm = normalize_version_token(from_raw);
    let to_norm = normalize_version_token(to_raw);
    if from_norm.is_empty() || to_norm.is_empty() {
        return None;
    }
    Some((from_norm, to_norm))
}

fn normalize_version_token(tok: &str) -> String {
    let trimmed = tok.trim().trim_start_matches(['v', 'V']);
    trimmed
        .trim_end_matches('.')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '.')
        .collect::<String>()
        .to_ascii_lowercase()
}

/// Sort patch files oldest -> newest using GOG `from_X_to_Y` chain linkage first,
/// falling back to Natural/SemVer filename ordering. Never renames files on disk.
pub fn sort_patch_paths(paths: &mut Vec<PathBuf>) {
    if paths.len() <= 1 {
        return;
    }
    // Start with deterministic natural/SemVer ordering.
    paths.sort_by(|a, b| {
        let ka = natural_key(&a.file_name().unwrap_or_default().to_string_lossy());
        let kb = natural_key(&b.file_name().unwrap_or_default().to_string_lossy());
        ka.cmp(&kb)
    });

    // Build `from -> to` chain ordering for entries matching `X_to_Y`.
    let parsed: Vec<Option<(String, String)>> = paths
        .iter()
        .map(|p| parse_from_to_versions(&p.file_name().unwrap_or_default().to_string_lossy()))
        .collect();

    if parsed.iter().filter(|x| x.is_some()).count() < 2 {
        return;
    }

    // Kahn's topological sort where edge i -> j means i.to == j.from.
    let n = paths.len();
    let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut indeg: Vec<usize> = vec![0; n];
    for i in 0..n {
        let Some((_, ref to_i)) = parsed[i] else {
            continue;
        };
        for j in 0..n {
            if i == j {
                continue;
            }
            if let Some((ref from_j, _)) = parsed[j] {
                if to_i == from_j {
                    adj[i].push(j);
                    indeg[j] += 1;
                }
            }
        }
    }

    let mut remaining: Vec<usize> = (0..n).collect();
    let mut ordered: Vec<usize> = Vec::with_capacity(n);
    while !remaining.is_empty() {
        // Prefer lowest natural-sorted index with in-degree 0.
        let pick_pos = remaining
            .iter()
            .position(|&idx| indeg[idx] == 0)
            .unwrap_or(0);
        let u = remaining.remove(pick_pos);
        ordered.push(u);
        for &v in &adj[u] {
            indeg[v] = indeg[v].saturating_sub(1);
        }
    }

    let old = paths.clone();
    *paths = ordered.into_iter().map(|i| old[i].clone()).collect();
}

// ---------------------------------------------------------------------------
// Pre-run integrity checks (sidecar .md5/.sha256 + Inno / Makeself --check)
// ---------------------------------------------------------------------------

/// Parse a sidecar checksum file line for an expected hex digest matching `target_name`.
pub fn parse_checksum_for_file(content: &str, target_name: &str) -> Option<String> {
    let target_lower = target_name.to_ascii_lowercase();
    let entries: Vec<&str> = content
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    // Accept a bare hash only when the sidecar file contains a single hash entry
    // (e.g., `<patch>.sha256` / `<patch>.md5`), never as a wildcard inside multi-entry sums.
    if entries.len() == 1 {
        let only = entries[0];
        if !only.contains(' ') && !only.contains('\t') && is_hex_digest(only) {
            return Some(only.to_ascii_lowercase());
        }
    }
    for line in entries {
        // GNU format: `<hex>  <filename>` or `<hex> *<filename>`
        let mut split = line.split_whitespace();
        let Some(hash) = split.next() else {
            continue;
        };
        let rest = line[hash.len()..].trim().trim_start_matches('*');
        if rest.is_empty() {
            continue;
        }
        let listed_name = Path::new(rest)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(rest)
            .to_ascii_lowercase();
        if is_hex_digest(hash) && listed_name == target_lower {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn is_hex_digest(s: &str) -> bool {
    (s.len() == 32 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn find_sidecar_checksum(patch: &Path) -> Option<(String, String)> {
    let file_name = patch.file_name()?.to_str()?;
    let dir = patch.parent()?;
    let candidates: Vec<(PathBuf, &str)> = vec![
        (PathBuf::from(format!("{}.sha256", patch.display())), "sha256sum"),
        (patch.with_extension("sha256"), "sha256sum"),
        (dir.join("SHA256SUMS"), "sha256sum"),
        (PathBuf::from(format!("{}.md5", patch.display())), "md5sum"),
        (patch.with_extension("md5"), "md5sum"),
        (dir.join("MD5SUMS"), "md5sum"),
    ];
    for (cand, tool) in candidates {
        if !cand.is_file() {
            continue;
        }
        if let Ok(content) = fs::read_to_string(&cand) {
            if let Some(expected) = parse_checksum_for_file(&content, file_name) {
                return Some((tool.to_string(), expected));
            }
        }
    }
    None
}


/// Run sidecar checksum + built-in installer self-test (`innoextract --test` / `./patch.sh --check`).
pub fn verify_patch_integrity(patch: &Path) -> IntegrityStatus {
    if !patch.is_file() {
        return IntegrityStatus::Failed(format!("File not found: {}", patch.display()));
    }

    // 1. Sidecar .sha256 / .md5 check if present
    if let Some((tool, expected)) = find_sidecar_checksum(patch) {
        if has_cli_on_path(&tool) {
            match Command::new(&tool).arg(patch).output() {
                Ok(out) if out.status.success() => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let actual = stdout
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    if actual != expected {
                        return IntegrityStatus::Failed(format!(
                            "{tool} mismatch (expected {}, got {})",
                            &expected[..expected.len().min(12)],
                            &actual[..actual.len().min(12)]
                        ));
                    }
                    return IntegrityStatus::Passed(format!("{tool} verified"));
                }
                Ok(out) => {
                    return IntegrityStatus::Failed(format!(
                        "{tool} exited {:?}",
                        out.status.code()
                    ));
                }
                Err(e) => {
                    return IntegrityStatus::Failed(format!("{tool} failed: {e}"));
                }
            }
        }
    }

    // 2. Built-in self-integrity checks where supported
    let ext = patch
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "exe" && has_cli_on_path("innoextract") {
        if let Ok(out) = Command::new("innoextract")
            .args(["--test", &patch.to_string_lossy()])
            .output()
        {
            if out.status.success() {
                return IntegrityStatus::Passed("innoextract --test passed".into());
            }
            let combined = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
            .to_ascii_lowercase();
            // Non-Inno .exe installers are fine — only fail if Inno Setup itself failed verification.
            if !combined.contains("not a supported inno")
                && !combined.contains("not an inno")
                && !combined.contains("stream error")
            {
                return IntegrityStatus::Failed("innoextract --test reported corruption".into());
            }
            return IntegrityStatus::Skipped("non-Inno .exe (no sidecar hash)".into());
        }
    }

    if ext == "sh" {
        return IntegrityStatus::Skipped("shell installer (no sidecar hash)".into());
    }

    IntegrityStatus::Skipped("no sidecar hash / self-check tool".into())
}

// ---------------------------------------------------------------------------
// File Manifest Fingerprinting & Diff (fast streaming hash, zero extra crates)
// ---------------------------------------------------------------------------

const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const FULL_HASH_LIMIT: u64 = 16 * 1024 * 1024;
const SAMPLE_CHUNK: usize = 64 * 1024;

fn fnv_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fingerprint_file(path: &Path) -> std::io::Result<FileFingerprint> {
    let meta = fs::symlink_metadata(path)?;
    if meta.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "refusing to follow symlink during fingerprinting",
        ));
    }
    let size = meta.len();
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    let mut f = File::open(path)?;
    let mut hash = FNV_OFFSET;
    let mut buf = vec![0u8; SAMPLE_CHUNK];

    if size <= FULL_HASH_LIMIT {
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            fnv_update(&mut hash, &buf[..n]);
        }
    } else {
        // Large asset packs: hash size + head + middle + tail chunks for sub-second speed.
        fnv_update(&mut hash, &size.to_le_bytes());
        for pos in [0u64, size / 2, size.saturating_sub(SAMPLE_CHUNK as u64)] {
            f.seek(SeekFrom::Start(pos))?;
            let n = f.read(&mut buf)?;
            fnv_update(&mut hash, &buf[..n]);
        }
    }

    Ok(FileFingerprint {
        size,
        mtime_ns,
        hash,
    })
}

pub fn fingerprint_dir(root: &Path) -> BTreeMap<String, FileFingerprint> {
    let mut map = BTreeMap::new();
    if !root.is_dir() {
        return map;
    }
    walk_fingerprint(root, root, &mut map);
    map
}

fn walk_fingerprint(base: &Path, dir: &Path, out: &mut BTreeMap<String, FileFingerprint>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if name_s.starts_with(".vapor_patch_backup_") {
            continue;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            walk_fingerprint(base, &path, out);
        } else if ft.is_file() {
            if let (Ok(rel), Ok(fp)) = (path.strip_prefix(base), fingerprint_file(&path)) {
                out.insert(rel.to_string_lossy().into_owned(), fp);
            }
        }
    }
}

pub fn diff_manifests(
    before: &BTreeMap<String, FileFingerprint>,
    after: &BTreeMap<String, FileFingerprint>,
) -> ManifestDiff {
    let mut diff = ManifestDiff::default();
    for (rel, fp_after) in after {
        match before.get(rel) {
            None => {
                diff.added += 1;
                if diff.sample_paths.len() < 5 {
                    diff.sample_paths.push(format!("+{rel}"));
                }
            }
            Some(fp_before) => {
                if fp_before.size != fp_after.size || fp_before.hash != fp_after.hash {
                    diff.modified += 1;
                    if diff.sample_paths.len() < 5 {
                        diff.sample_paths.push(format!("~{rel}"));
                    }
                }
            }
        }
    }
    for rel in before.keys() {
        if !after.contains_key(rel) {
            diff.removed += 1;
            if diff.sample_paths.len() < 5 {
                diff.sample_paths.push(format!("-{rel}"));
            }
        }
    }
    diff
}

// ---------------------------------------------------------------------------
// Pre-chain CoW Snapshot & 1-Click Rollback + Persisted State/Baselines
// ---------------------------------------------------------------------------

fn patch_state_dir() -> PathBuf {
    app_config_dir().join("patch_state")
}

fn patch_baselines_dir() -> PathBuf {
    app_config_dir().join("patch_baselines")
}

fn snapshot_meta_path(appid: u32) -> PathBuf {
    patch_state_dir().join(format!("{appid}.snapshot"))
}

fn baseline_path(appid: u32) -> PathBuf {
    patch_baselines_dir().join(format!("{appid}.tsv"))
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn validate_snapshot_dir(
    path: &Path,
    expected_prefix: &str,
    expected_parent: Option<&Path>,
) -> Result<PathBuf, String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Cannot inspect snapshot path {}: {e}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err(format!(
            "Refusing destructive op on non-directory or symlink: {}",
            path.display()
        ));
    }
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if !name.starts_with(expected_prefix) {
        return Err(format!(
            "Refusing destructive op on unexpected directory name: {}",
            path.display()
        ));
    }
    let canon = fs::canonicalize(path)
        .map_err(|e| format!("Cannot resolve snapshot path {}: {e}", path.display()))?;
    if canon.components().count() < 3 {
        return Err(format!(
            "Refusing destructive op too close to filesystem root: {}",
            canon.display()
        ));
    }
    if let Some(exp_parent) = expected_parent {
        let canon_exp = fs::canonicalize(exp_parent).map_err(|e| {
            format!(
                "Cannot resolve expected parent {}: {e}",
                exp_parent.display()
            )
        })?;
        if canon.parent() != Some(canon_exp.as_path()) {
            return Err(format!(
                "Snapshot {} is outside expected parent {}",
                canon.display(),
                canon_exp.display()
            ));
        }
    }
    Ok(canon)
}

/// Create a sibling CoW snapshot (`cp -a --reflink=auto`) on the same filesystem so Btrfs/XFS
/// produce an instant zero-copy clone.
pub fn create_cow_snapshot(appid: u32, game_dir: &Path) -> Result<SnapshotRecord, String> {
    let game_meta = fs::symlink_metadata(game_dir)
        .map_err(|_| format!("Game directory not found: {}", game_dir.display()))?;
    if game_meta.file_type().is_symlink() || !game_meta.file_type().is_dir() {
        return Err(format!("Game directory not a real directory: {}", game_dir.display()));
    }
    let parent = game_dir
        .parent()
        .ok_or_else(|| "Cannot snapshot filesystem root".to_string())?;
    let ts = now_unix_secs();
    let snap_dir = parent.join(format!(".vapor_patch_backup_{appid}_{ts}"));
    if fs::symlink_metadata(&snap_dir).is_ok() {
        let safe_existing = validate_snapshot_dir(&snap_dir, ".vapor_patch_backup_", Some(parent))?;
        let _ = fs::remove_dir_all(&safe_existing);
    }

    let status = Command::new("cp")
        .args([
            "-a",
            "--reflink=auto",
            "--",
            &game_dir.to_string_lossy(),
            &snap_dir.to_string_lossy(),
        ])
        .status()
        .map_err(|e| format!("Failed to invoke cp --reflink=auto: {e}"))?;
    if !status.success() {
        if let Ok(safe_snap) = validate_snapshot_dir(&snap_dir, ".vapor_patch_backup_", Some(parent)) {
            let _ = fs::remove_dir_all(&safe_snap);
        }
        return Err(format!("Snapshot failed with exit code {:?}", status.code()));
    }

    // Remove previous backup for this appid only after the new snapshot succeeded.
    if let Some(prev) = load_snapshot_record(appid) {
        if prev.snapshot_dir != snap_dir {
            if let Ok(safe_prev) =
                validate_snapshot_dir(&prev.snapshot_dir, ".vapor_patch_backup_", Some(parent))
            {
                let _ = fs::remove_dir_all(&safe_prev);
            }
        }
    }

    let rec = SnapshotRecord {
        appid,
        game_dir: game_dir.to_path_buf(),
        snapshot_dir: snap_dir,
        created_ts: ts,
    };
    save_snapshot_record(&rec)?;
    Ok(rec)
}

/// Atomically swap the pre-chain snapshot back in place of `game_dir`.
pub fn rollback_snapshot(rec: &SnapshotRecord) -> Result<(), String> {
    let parent = rec
        .game_dir
        .parent()
        .ok_or_else(|| "Invalid game directory path".to_string())?;
    let safe_snap = validate_snapshot_dir(&rec.snapshot_dir, ".vapor_patch_backup_", Some(parent))?;
    let trash_dir = parent.join(format!(".vapor_patch_failed_{}_{}", rec.appid, now_unix_secs()));
    if fs::symlink_metadata(&trash_dir).is_ok() {
        let safe_trash = validate_snapshot_dir(&trash_dir, ".vapor_patch_failed_", Some(parent))?;
        let _ = fs::remove_dir_all(&safe_trash);
    }

    let game_exists = match fs::symlink_metadata(&rec.game_dir) {
        Ok(m) => {
            if m.file_type().is_symlink() {
                return Err(format!(
                    "Refusing rollback onto symlinked game dir: {}",
                    rec.game_dir.display()
                ));
            }
            true
        }
        Err(_) => false,
    };
    if game_exists {
        fs::rename(&rec.game_dir, &trash_dir)
            .map_err(|e| format!("Failed to move broken game dir aside: {e}"))?;
    }
    if let Err(e) = fs::rename(&safe_snap, &rec.game_dir) {
        // Best-effort undo if moving snapshot back failed.
        if fs::symlink_metadata(&trash_dir).is_ok() {
            let _ = fs::rename(&trash_dir, &rec.game_dir);
        }
        return Err(format!("Failed to restore snapshot: {e}"));
    }
    if let Ok(safe_trash) = validate_snapshot_dir(&trash_dir, ".vapor_patch_failed_", Some(parent)) {
        let _ = fs::remove_dir_all(&safe_trash);
    }
    let _ = fs::remove_file(snapshot_meta_path(rec.appid));
    Ok(())
}

pub fn delete_snapshot(rec: &SnapshotRecord) -> Result<(), String> {
    if fs::symlink_metadata(&rec.snapshot_dir).is_ok() {
        let parent = rec
            .game_dir
            .parent()
            .ok_or_else(|| "Invalid game directory path".to_string())?;
        let safe_snap =
            validate_snapshot_dir(&rec.snapshot_dir, ".vapor_patch_backup_", Some(parent))?;
        fs::remove_dir_all(&safe_snap)
            .map_err(|e| format!("Failed to remove backup: {e}"))?;
    }
    let _ = fs::remove_file(snapshot_meta_path(rec.appid));
    Ok(())
}

fn save_snapshot_record(rec: &SnapshotRecord) -> Result<(), String> {
    let dir = patch_state_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let body = format!(
        "{}\n{}\n{}\n",
        rec.created_ts,
        rec.game_dir.to_string_lossy(),
        rec.snapshot_dir.to_string_lossy()
    );
    fs::write(snapshot_meta_path(rec.appid), body).map_err(|e| e.to_string())
}

pub fn load_snapshot_record(appid: u32) -> Option<SnapshotRecord> {
    let raw = fs::read_to_string(snapshot_meta_path(appid)).ok()?;
    let mut lines = raw.lines();
    let created_ts = lines.next()?.trim().parse::<u64>().ok()?;
    let game_dir = PathBuf::from(lines.next()?);
    let snapshot_dir = PathBuf::from(lines.next()?);
    Some(SnapshotRecord {
        appid,
        game_dir,
        snapshot_dir,
        created_ts,
    })
}

/// Capture and save a post-boot baseline manifest once the user confirms the patched game works.
pub fn save_baseline_manifest(appid: u32, game_dir: &Path) -> Result<(u64, usize), String> {
    let manifest = fingerprint_dir(game_dir);
    let dir = patch_baselines_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let ts = now_unix_secs();
    let mut body = format!("# ts={ts}\n");
    for (rel, fp) in &manifest {
        body.push_str(&format!("{}\t{}\t{:016x}\n", rel, fp.size, fp.hash));
    }
    fs::write(baseline_path(appid), body).map_err(|e| e.to_string())?;
    Ok((ts, manifest.len()))
}

pub fn load_baseline_summary(appid: u32) -> Option<(u64, usize)> {
    let f = File::open(baseline_path(appid)).ok()?;
    let reader = BufReader::new(f);
    let mut ts = 0u64;
    let mut count = 0usize;
    for line in reader.lines().map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("# ts=") {
            ts = rest.trim().parse::<u64>().unwrap_or(0);
        } else if !line.trim().is_empty() {
            count += 1;
        }
    }
    Some((ts, count))
}

// ---------------------------------------------------------------------------
// Sequential Execution (blocks per step inside target WINEPREFIX / game dir)
// ---------------------------------------------------------------------------

pub fn run_patch_chain(
    appid: u32,
    game_dir: PathBuf,
    compat_data_path: PathBuf,
    runtime: String,
    patches: Vec<PathBuf>,
    verify_integrity: bool,
    create_snapshot: bool,
    mut emit: impl FnMut(PatchWorkerEvent),
) {
    let total = patches.len();
    if total == 0 {
        emit(PatchWorkerEvent::ChainFinished {
            completed: 0,
            total: 0,
            halted_on_error: false,
            had_no_change_warning: false,
        });
        return;
    }

    if create_snapshot {
        emit(PatchWorkerEvent::Log(format!(
            "Creating CoW snapshot (cp --reflink=auto) of {}...",
            game_dir.display()
        )));
        match create_cow_snapshot(appid, &game_dir) {
            Ok(rec) => {
                emit(PatchWorkerEvent::Log(format!(
                    "Snapshot ready: {}",
                    rec.snapshot_dir.display()
                )));
                emit(PatchWorkerEvent::SnapshotReady(rec));
            }
            Err(e) => {
                emit(PatchWorkerEvent::SnapshotFailed(e.clone()));
                emit(PatchWorkerEvent::Log(format!("Snapshot failed — aborting: {e}")));
                emit(PatchWorkerEvent::ChainFinished {
                    completed: 0,
                    total,
                    halted_on_error: true,
                    had_no_change_warning: false,
                });
                return;
            }
        }
    }

    let mut completed = 0usize;
    let mut halted_on_error = false;
    let mut had_no_change_warning = false;

    for (idx, patch) in patches.iter().enumerate() {
        let name = patch
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("patch")
            .to_string();

        let mut verified_checksum = false;
        if verify_integrity {
            emit(PatchWorkerEvent::StepStatus {
                idx,
                status: PatchStepStatus::Checking,
            });
            let integrity = verify_patch_integrity(patch);
            verified_checksum = matches!(integrity, IntegrityStatus::Passed(_));
            emit(PatchWorkerEvent::StepIntegrity {
                idx,
                status: integrity.clone(),
            });
            if let IntegrityStatus::Failed(reason) = integrity {
                emit(PatchWorkerEvent::StepStatus {
                    idx,
                    status: PatchStepStatus::Failed(format!("Integrity check failed: {reason}")),
                });
                emit(PatchWorkerEvent::Log(format!(
                    "[{}/{total}] HALTED {name}: {reason}",
                    idx + 1
                )));
                halted_on_error = true;
                break;
            }
        }

        let before = fingerprint_dir(&game_dir);
        emit(PatchWorkerEvent::StepStatus {
            idx,
            status: PatchStepStatus::Running,
        });
        emit(PatchWorkerEvent::Log(format!(
            "[{}/{total}] Running {name}...",
            idx + 1
        )));

        let run_res = execute_single_patch(
            appid,
            patch,
            &game_dir,
            &compat_data_path,
            &runtime,
            verified_checksum,
        );
        match run_res {
            Ok(()) => {
                let after = fingerprint_dir(&game_dir);
                let diff = diff_manifests(&before, &after);
                let total_changed = diff.total_changed();
                if total_changed == 0 {
                    let msg = "Exited 0, but 0 files changed in game dir (wrong path inside WINEPREFIX?)".to_string();
                    emit(PatchWorkerEvent::StepStatus {
                        idx,
                        status: PatchStepStatus::WarningNoChanges(msg.clone()),
                    });
                    emit(PatchWorkerEvent::Log(format!(
                        "[{}/{total}] WARNING {name}: {msg}",
                        idx + 1
                    )));
                    had_no_change_warning = true;
                    completed += 1;
                } else {
                    let note = format!(
                        "+{} ~{} -{} files",
                        diff.added, diff.modified, diff.removed
                    );
                    emit(PatchWorkerEvent::StepStatus {
                        idx,
                        status: PatchStepStatus::Done {
                            changed_files: total_changed,
                            note: note.clone(),
                        },
                    });
                    emit(PatchWorkerEvent::Log(format!(
                        "[{}/{total}] OK {name}: {note}",
                        idx + 1
                    )));
                    completed += 1;
                }
            }
            Err(e) => {
                emit(PatchWorkerEvent::StepStatus {
                    idx,
                    status: PatchStepStatus::Failed(e.clone()),
                });
                emit(PatchWorkerEvent::Log(format!(
                    "[{}/{total}] FAILED {name}: {e}",
                    idx + 1
                )));
                halted_on_error = true;
                break;
            }
        }
    }

    emit(PatchWorkerEvent::ChainFinished {
        completed,
        total,
        halted_on_error,
        had_no_change_warning,
    });
}

fn execute_single_patch(
    appid: u32,
    patch: &Path,
    game_dir: &Path,
    compat_data_path: &Path,
    runtime: &str,
    verified_checksum: bool,
) -> Result<(), String> {
    let ext = patch
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut cmd = if matches!(ext.as_str(), "exe" | "msi") {
        let proton_bin = find_proton_binary(runtime)
            .ok_or_else(|| format!("Proton runtime '{runtime}' not found on disk"))?;
        let _ = fs::create_dir_all(compat_data_path);
        let mut c = Command::new(proton_bin);
        c.arg("waitforexitandrun")
            .arg(patch)
            .env("SteamAppId", appid.to_string())
            .env("SteamGameId", appid.to_string())
            .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam_root())
            .env("STEAM_COMPAT_DATA_PATH", compat_data_path);
        c
    } else if ext == "sh" {
        if !verified_checksum {
            return Err(
                "Refusing to execute unverified .sh patch (enable integrity check and provide a matching .sha256/.md5 sidecar)".into(),
            );
        }
        let mut c = Command::new("sh");
        c.arg(patch);
        c
    } else {
        return Err(format!("Unsupported patch format: {}", patch.display()));
    };

    let status = cmd
        .current_dir(game_dir)
        .stdin(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to spawn patch: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("Patch exited with code {:?}", status.code()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_temp_dir(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "vapor_patch_test_{}_{}_{}",
            label,
            std::process::id(),
            now_unix_secs()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn natural_semver_sort_orders_numeric_segments() {
        let mut paths = vec![
            PathBuf::from("/p/patch_1.10.exe"),
            PathBuf::from("/p/patch_1.2.exe"),
            PathBuf::from("/p/patch_1.0.exe"),
            PathBuf::from("/p/patch_2.0.exe"),
        ];
        sort_patch_paths(&mut paths);
        let names: Vec<_> = paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec!["patch_1.0.exe", "patch_1.2.exe", "patch_1.10.exe", "patch_2.0.exe"]
        );
    }

    #[test]
    fn gog_from_to_sort_links_chain_versions() {
        let mut paths = vec![
            PathBuf::from("/p/patch_game_1.2_to_2.0_(999).sh"),
            PathBuf::from("/p/patch_game_1.0_to_1.1_(100).sh"),
            PathBuf::from("/p/patch_game_1.1_to_1.2_(200).sh"),
        ];
        sort_patch_paths(&mut paths);
        let names: Vec<_> = paths
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "patch_game_1.0_to_1.1_(100).sh",
                "patch_game_1.1_to_1.2_(200).sh",
                "patch_game_1.2_to_2.0_(999).sh",
            ]
        );
    }

    #[test]
    fn parse_checksum_supports_bare_and_gnu_formats() {
        let sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(parse_checksum_for_file(sha, "patch.exe"), Some(sha.into()));
        let sums = format!(
            "0000000000000000000000000000000000000000000000000000000000000000  other.exe\n{sha} *patch.exe\n"
        );
        assert_eq!(parse_checksum_for_file(&sums, "patch.exe"), Some(sha.into()));
        // Bare hash inside a multi-entry sums file must NOT act as a wildcard.
        let bad_sums = format!(
            "{sha}\n0000000000000000000000000000000000000000000000000000000000000000  other.exe\n"
        );
        assert_eq!(parse_checksum_for_file(&bad_sums, "arbitrary.sh"), None);
    }

    #[test]
    fn delete_snapshot_rejects_outside_parent_or_bad_prefix() {
        let parent = make_temp_dir("snap-guard");
        let game = parent.join("MyGame");
        let unrelated = make_temp_dir("snap-unrelated");
        fs::create_dir_all(&game).unwrap();
        let rec = SnapshotRecord {
            appid: 42,
            game_dir: game,
            snapshot_dir: unrelated.clone(),
            created_ts: 1,
        };
        assert!(delete_snapshot(&rec).is_err());
        assert!(unrelated.exists(), "unrelated dir must not be deleted");
        let _ = fs::remove_dir_all(&parent);
        let _ = fs::remove_dir_all(&unrelated);
    }

    #[test]
    fn execute_single_patch_refuses_unverified_shell_script() {
        let parent = make_temp_dir("sh-gate");
        let script = parent.join("patch.sh");
        fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
        let res = execute_single_patch(42, &script, &parent, &parent, "Proton", false);
        assert!(res.is_err());
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn collect_patches_ignores_bin_and_sidecars() {
        let dir = make_temp_dir("collect");
        fs::write(dir.join("patch.exe"), b"exe").unwrap();
        fs::write(dir.join("patch-1.bin"), b"bin").unwrap();
        fs::write(dir.join("patch.exe.sha256"), b"hash").unwrap();
        fs::write(dir.join("update.sh"), b"#!/bin/sh\n").unwrap();
        let found = collect_patches_in_dir(&dir);
        let names: Vec<_> = found
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["patch.exe", "update.sh"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn manifest_diff_detects_in_place_same_size_changes() {
        let dir = make_temp_dir("diff");
        let bin = dir.join("game.bin");
        fs::write(&bin, b"AAAA").unwrap();
        let before = fingerprint_dir(&dir);

        // Overwrite with exact same length
        let mut f = File::create(&bin).unwrap();
        f.write_all(b"BBBB").unwrap();
        let added = dir.join("new.dll");
        fs::write(&added, b"x").unwrap();

        let after = fingerprint_dir(&dir);
        let diff = diff_manifests(&before, &after);
        assert_eq!(diff.added, 1);
        assert_eq!(diff.modified, 1);
        assert_eq!(diff.removed, 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_and_rollback_restores_original_state() {
        let parent = make_temp_dir("snap");
        let game = parent.join("MyGame");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("data.txt"), b"v1").unwrap();

        let rec = create_cow_snapshot(999_888_777, &game).unwrap();
        fs::write(game.join("data.txt"), b"broken-v2").unwrap();
        fs::write(game.join("bad.tmp"), b"trash").unwrap();

        rollback_snapshot(&rec).unwrap();
        assert_eq!(fs::read(game.join("data.txt")).unwrap(), b"v1");
        assert!(!game.join("bad.tmp").exists());
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn verify_patch_integrity_never_executes_shell_scripts() {
        let parent = make_temp_dir("sh-noexec");
        let marker = parent.join("pwned");
        let script = parent.join("patch.sh");
        let body = format!("#!/bin/sh\n# fake --check marker\ntouch '{}'\n", marker.display());
        fs::write(&script, body).unwrap();

        let status = verify_patch_integrity(&script);
        assert!(
            matches!(status, IntegrityStatus::Skipped(_)),
            "expected Skipped for .sh without sidecar hash, got {status:?}"
        );
        assert!(!marker.exists(), "verify_patch_integrity must NOT execute .sh files");
        let _ = fs::remove_dir_all(&parent);
    }
}
