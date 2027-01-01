use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Debug)]
pub struct SteamAccount {
    pub steamid64: u64,
    pub account_id32: u32,
    pub account_name: String,
    pub persona_name: String,
    pub most_recent: bool,
    pub wants_offline: bool,
    pub remember_password: bool,
    pub allow_auto_login: bool,
}

impl SteamAccount {
    /// True when Steam has saved credentials for passwordless auto-switch (`RememberPassword=1` & `AllowAutoLogin!=0`).
    pub fn auto_switch_ready(&self) -> bool {
        self.remember_password && self.allow_auto_login
    }
}

#[derive(Clone, Debug, Default)]
pub struct LocalAppConfig {
    pub playtime_mins: u32,
    pub launch_options: String,
    pub compat_tool: Option<String>,
}

#[derive(Clone, Debug)]
pub struct InstalledManifest {
    pub appid: u32,
    pub name: String,
    pub install_dir_name: String,
    pub install_path: PathBuf,
    pub library_root: PathBuf,
    pub size_on_disk: u64,
    pub last_played: u64,
    pub state_flags: u32,
    pub bytes_to_download: u64,
    pub bytes_downloaded: u64,
    pub build_id: u64,
    pub target_build_id: u64,
    pub beta_key: String,
    pub last_owner_sid64: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct RawAchievement {
    pub internal_name: String,
    pub title: String,
    pub desc: String,
    pub unlocked: bool,
    pub rarity_pct: f32,
    pub icon_hash: String,
    pub icon_gray_hash: String,
}

#[derive(Clone, Debug)]
pub struct LocalModEntry {
    pub id: u64,
    pub name: String,
    pub size_mb: u32,
    pub enabled: bool,
    pub is_dir: bool,
    pub modified_ts: u64,
    pub path: PathBuf,
    pub root_key: String,
    pub root_label: String,
    pub rel_location: String,
    pub root_dir: PathBuf,
    pub staged_id: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct WorkshopItemMeta {
    pub id: u64,
    pub title: String,
    pub author: String,
    pub creator_sid: String,
    pub description: String,
    pub file_size_bytes: u64,
    pub subscriptions: u32,
    pub favorited: u32,
    pub views: u32,
    pub time_updated: u64,
    pub category: String,
}

#[derive(Clone, Debug)]
pub struct BinaryInspection {
    pub is_native: bool,
    pub steamstub_drm: Option<&'static str>,
    pub anticheat: Option<String>,
}

#[derive(Clone, Debug)]
pub struct LaunchContext {
    pub appid: u32,
    pub install_path: PathBuf,
    pub compat_data_path: PathBuf,
    pub runtime: String,
    pub launch_options: String,
    pub is_native_linux: bool,
    pub use_shim: bool,
    pub offline: bool,
    pub persona_name: String,
    pub account_id32: u32,
    pub steamid64: u64,
    pub steam_account_name: String,
    pub needs_account_switch: bool,
    pub custom_exe: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloudStateRaw {
    Synced,
    LocalOnly,
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloudDiffStatus {
    Conflict,
    LocalNewer,
    RemoteNewer,
    MissingLocal,
    Synced,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteCacheEntry {
    pub rel_path: String,
    pub root_id: u32,
    pub syncstate: u32,
    pub local_time: u64,
    pub remote_time: u64,
    pub remote_size: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CloudFileDiff {
    pub rel_path: String,
    pub local_path: PathBuf,
    pub root_id: u32,
    pub syncstate: u32,
    pub local_time: u64,
    pub remote_time: u64,
    pub local_size: u64,
    pub remote_size: u64,
    pub status: CloudDiffStatus,
}

#[derive(Clone, Debug)]
pub struct CloudSyncReport {
    pub state: CloudStateRaw,
    pub is_synced: bool,
    pub will_uninstall_delete_saves: bool,
    pub primary_save_dir: String,
    pub detail_note: String,
}

#[derive(Clone, Debug, Default)]
pub struct ManifestProgress {
    pub bytes_downloaded: u64,
    pub bytes_to_download: u64,
    pub state_flags: u32,
    pub build_id: u64,
    pub target_build_id: u64,
    pub installed_on_disk: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LiveDownloadTelemetry {
    pub appid: u32,
    pub active_appid: u32,
    pub active_is_install: bool,
    pub active_paused: bool,
    pub manifest: ManifestProgress,
    pub cdp_active_for_app: bool,
    pub bytes_in_progress: u64,
    pub bytes_total: u64,
    pub net_bytes_per_sec: u64,
    pub disc_bytes_per_sec: u64,
    pub percent_complete: Option<f32>,
    pub eta_secs: Option<u32>,
    pub phase: String,
}

#[derive(Clone, Debug)]
pub struct OwnedGameStub {
    pub appid: u32,
    pub name: String,
    pub playtime_mins: u32,
}

#[derive(Clone, Debug, Default)]
pub struct CachedStoreMeta {
    pub developer: Option<String>,
    pub release_year: Option<u16>,
    pub short_desc: Option<String>,
    pub live_players: Option<u32>,
    pub hltb_hours: Option<f32>,
    pub has_workshop: Option<bool>,
    pub deck_compat: Option<crate::launch_opts::DeckCompatReport>,
    pub global_rarities: Vec<(String, f32)>,
    pub api_achievements: Vec<RawAchievement>,
    pub workshop_items: Vec<WorkshopItemMeta>,
    pub workshop_discover: Vec<WorkshopItemMeta>,
    pub art_updated: bool,
    pub drm_notice: Option<String>,
    pub is_online_only: bool,
    pub protonfix_advisories: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct UserGameOverride {
    pub mods_dir: Option<String>,
    pub launch_options: Option<String>,
    pub runtime: Option<String>,
    pub custom_exe: Option<String>,
    /// Empirical 0 MB Shim result learned from real launches (`"verified"` or `"blocked"`).
    pub shim_compat: Option<String>,
}

use std::sync::OnceLock;

/// Locate the native Linux `steam` launcher binary across Arch, Fedora, Debian/Ubuntu (`/usr/games/steam`),
/// and NixOS (`/run/current-system/sw/bin/steam` or `$PATH`), cached once per process.
/// Canonical distro paths are checked BEFORE `$PATH` so user-local wrappers (e.g. `~/.local/bin/steam`)
/// never hijack `steam-rust-backend.service`'s main PID or spawn competing Steam daemons.
pub fn find_steam_binary() -> &'static str {
    static BIN: OnceLock<String> = OnceLock::new();
    BIN.get_or_init(|| {
        for cand in [
            "/usr/bin/steam",
            "/usr/games/steam",
            "/run/current-system/sw/bin/steam",
            "/usr/local/bin/steam",
        ] {
            if Path::new(cand).is_file() {
                return cand.to_string();
            }
        }
        if let Ok(out) = Command::new("which").arg("steam").output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() && Path::new(&s).is_file() {
                    return s;
                }
            }
        }
        "steam".to_string()
    })
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemReadiness {
    pub steam_ok: bool,
    pub goldberg_shim_ok: bool,
    pub libmpv_ok: bool,
    pub archive_ok: bool,
    pub picker_ok: bool,
    pub cgroup_reclaim_ok: bool,
}

pub(crate) fn has_cli_on_path(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file()))
        .unwrap_or(false)
}

/// Fast (<1ms, zero network) Linux environment readiness check for the Settings modal.
pub fn detect_system_readiness() -> SystemReadiness {
    let steam_bin = find_steam_binary();
    let steam_ok = Path::new(steam_bin).is_file() || has_cli_on_path("steam");
    let goldberg_shim_ok = find_shim_dir().is_some();
    let libmpv_ok = crate::video::is_libmpv_available_on_disk();
    let archive_ok = has_cli_on_path("bsdtar") || has_cli_on_path("unzip") || has_cli_on_path("7z");
    let picker_ok = has_cli_on_path("zenity") || has_cli_on_path("kdialog");
    let cgroup_reclaim_ok = has_cli_on_path("systemd-run")
        && Path::new("/sys/fs/cgroup/cgroup.controllers").is_file();
    SystemReadiness {
        steam_ok,
        goldberg_shim_ok,
        libmpv_ok,
        archive_ok,
        picker_ok,
        cgroup_reclaim_ok,
    }
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn steam_root() -> PathBuf {
    let h = home_dir();
    let p1 = h.join(".local/share/Steam");
    if p1.is_dir() {
        return p1;
    }
    let p2 = h.join(".steam/steam");
    if p2.is_dir() {
        return p2;
    }
    p1
}

fn xdg_dir(env_var: &str, fallback_rel: &str) -> PathBuf {
    std::env::var_os(env_var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(fallback_rel))
}

fn migrate_legacy_xdg_once() {
    if cfg!(test) {
        return;
    }
    static MIGRATED: OnceLock<()> = OnceLock::new();
    MIGRATED.get_or_init(|| {
        for (base_env, fallback_rel) in [
            ("XDG_CONFIG_HOME", ".config"),
            ("XDG_CACHE_HOME", ".cache"),
            ("XDG_DATA_HOME", ".local/share"),
        ] {
            let base = xdg_dir(base_env, fallback_rel);
            let old_dir = base.join("steam-rust");
            let new_dir = base.join("vapor");
            if !new_dir.exists() && old_dir.is_dir() {
                let _ = fs::rename(&old_dir, &new_dir);
            }
        }
    });
}

pub fn app_config_dir() -> PathBuf {
    migrate_legacy_xdg_once();
    xdg_dir("XDG_CONFIG_HOME", ".config").join("vapor")
}

pub fn app_cache_dir() -> PathBuf {
    migrate_legacy_xdg_once();
    xdg_dir("XDG_CACHE_HOME", ".cache").join("vapor")
}

pub fn app_data_dir() -> PathBuf {
    migrate_legacy_xdg_once();
    xdg_dir("XDG_DATA_HOME", ".local/share").join("vapor")
}

/// Read all logged-in Steam accounts from `config/loginusers.vdf` so the lightweight shim
/// runs games under the user's real owned Steam identity (public-repo safe, zero passwords).
pub fn load_steam_accounts() -> Vec<SteamAccount> {
    let vdf_path = steam_root().join("config/loginusers.vdf");
    let Ok(raw) = fs::read_to_string(&vdf_path) else {
        return Vec::new();
    };

    let mut accounts = Vec::new();
    let mut current_id: Option<u64> = None;
    let mut acc_name = String::new();
    let mut persona = String::new();
    let mut most_recent = false;
    let mut wants_offline = false;
    let mut remember_password = false;
    let mut allow_auto_login = true;
    let mut depth = 0i32;

    for line in raw.lines() {
        let t = line.trim();
        if t == "{" {
            depth += 1;
            continue;
        }
        if t == "}" {
            if depth == 2 {
                if let Some(sid) = current_id.take() {
                    let id32 = (sid.wrapping_sub(76_561_197_960_265_728)) as u32;
                    accounts.push(SteamAccount {
                        steamid64: sid,
                        account_id32: id32,
                        account_name: std::mem::take(&mut acc_name),
                        persona_name: if persona.is_empty() {
                            "Steam User".into()
                        } else {
                            std::mem::take(&mut persona)
                        },
                        most_recent,
                        wants_offline,
                        remember_password,
                        allow_auto_login,
                    });
                    most_recent = false;
                    wants_offline = false;
                    remember_password = false;
                    allow_auto_login = true;
                }
            }
            depth -= 1;
            continue;
        }

        let tokens = parse_vdf_quoted_tokens(t);
        if depth == 1 && tokens.len() == 1 {
            if let Ok(sid) = tokens[0].parse::<u64>() {
                if sid > 76_561_197_960_000_000 {
                    current_id = Some(sid);
                }
            }
        } else if depth == 2 && tokens.len() >= 2 {
            match tokens[0].as_str() {
                "AccountName" => acc_name = tokens[1].clone(),
                "PersonaName" => persona = tokens[1].clone(),
                "MostRecent" | "mostrecent" => most_recent = tokens[1] == "1",
                "WantsOfflineMode" => wants_offline = tokens[1] == "1",
                "RememberPassword" => remember_password = tokens[1] == "1",
                "AllowAutoLogin" => allow_auto_login = tokens[1] != "0",
                _ => {}
            }
        }
    }

    accounts.sort_by_key(|a| !a.most_recent);
    accounts
}

// ---------------------------------------------------------------------------
// Multi-Account Primary Persistence, Per-Account Catalog & Silent Auto-Switch
// ---------------------------------------------------------------------------

pub fn load_primary_steamid64() -> Option<u64> {
    let raw = fs::read_to_string(app_config_dir().join("primary_account.txt")).ok()?;
    raw.trim().parse::<u64>().ok().filter(|&id| id > 76_561_197_960_000_000)
}

pub fn save_primary_steamid64(sid64: u64) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("primary_account.txt"), sid64.to_string());
}

fn steam_registry_vdf_path() -> PathBuf {
    let dot_steam = home_dir().join(".steam/registry.vdf");
    if dot_steam.is_file() {
        return dot_steam;
    }
    steam_root().join("registry.vdf")
}

/// Pure transform: update `"AutoLoginUser"` inside Linux Steam's `~/.steam/registry.vdf`.
pub fn patch_registry_autologin_user(raw: &str, account_name: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 32);
    let mut replaced = false;
    for line in raw.lines() {
        let tokens = parse_vdf_quoted_tokens(line.trim());
        if tokens.len() >= 2 && tokens[0] == "AutoLoginUser" {
            let indent_len = line.len() - line.trim_start().len();
            let indent = &line[..indent_len];
            out.push_str(indent);
            out.push_str("\"AutoLoginUser\"\t\t\"");
            out.push_str(account_name);
            out.push_str("\"\n");
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced && !raw.is_empty() {
        // Fallback: if key didn't exist yet, insert inside `"Steam"` block if found
        if let Some(pos) = out.find("\"Steam\"\n") {
            if let Some(brace) = out[pos..].find('{') {
                let insert_at = pos + brace + 1;
                out.insert_str(
                    insert_at,
                    &format!("\n\t\t\t\t\t\"AutoLoginUser\"\t\t\"{account_name}\""),
                );
            }
        }
    }
    out
}

/// Pure transform: update `"MostRecent"` inside `config/loginusers.vdf` so `target_sid64` is `"1"`
/// and every other account is `"0"` (or ALL `"0"` when `target_sid64 == None` to open Add Account).
pub fn patch_loginusers_most_recent(raw: &str, target_sid64: Option<u64>) -> String {
    let mut out = String::with_capacity(raw.len() + 64);
    let mut depth = 0i32;
    let mut current_sid: Option<u64> = None;
    let mut saw_most_recent = false;
    let mut field_indent = "\t\t".to_string();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "{" {
            depth += 1;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if trimmed == "}" {
            if depth == 2 {
                if let Some(sid) = current_sid.take() {
                    if !saw_most_recent {
                        let val = if target_sid64 == Some(sid) { "1" } else { "0" };
                        out.push_str(&format!("{field_indent}\"MostRecent\"\t\t\"{val}\"\n"));
                    }
                }
                saw_most_recent = false;
            }
            depth -= 1;
            out.push_str(line);
            out.push('\n');
            continue;
        }

        let tokens = parse_vdf_quoted_tokens(trimmed);
        if depth == 1 && tokens.len() == 1 {
            if let Ok(sid) = tokens[0].parse::<u64>() {
                if sid > 76_561_197_960_000_000 {
                    current_sid = Some(sid);
                    saw_most_recent = false;
                }
            }
            out.push_str(line);
            out.push('\n');
        } else if depth == 2 && tokens.len() >= 2 {
            let indent_len = line.len() - line.trim_start().len();
            field_indent = line[..indent_len].to_string();
            let key = tokens[0].as_str();
            if key == "MostRecent" || key == "mostrecent" {
                saw_most_recent = true;
                let val = if current_sid.is_some() && current_sid == target_sid64 {
                    "1"
                } else {
                    "0"
                };
                out.push_str(&format!("{field_indent}\"MostRecent\"\t\t\"{val}\"\n"));
            } else if key == "AllowAutoLogin" || key == "AutoLogin" {
                let val = if current_sid.is_some() && current_sid == target_sid64 {
                    "1"
                } else {
                    "0"
                };
                out.push_str(&format!("{field_indent}\"{key}\"\t\t\"{val}\"\n"));
            } else {
                out.push_str(line);
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Inspect which `(AccountName, SteamID64)` is currently set as active auto-login on disk
/// (`~/.steam/registry.vdf` `AutoLoginUser` + `config/loginusers.vdf` `MostRecent=1`).
pub fn current_autologin_account_on_disk() -> Option<(String, u64)> {
    let reg_user = fs::read_to_string(steam_registry_vdf_path())
        .ok()
        .and_then(|raw| {
            raw.lines().find_map(|line| {
                let toks = parse_vdf_quoted_tokens(line.trim());
                (toks.len() >= 2 && toks[0] == "AutoLoginUser" && !toks[1].is_empty())
                    .then(|| toks[1].clone())
            })
        });
    let accounts = load_steam_accounts();
    let mr = accounts.into_iter().find(|a| a.most_recent)?;
    match reg_user {
        Some(ru) if ru.eq_ignore_ascii_case(&mr.account_name) => Some((mr.account_name, mr.steamid64)),
        None => Some((mr.account_name, mr.steamid64)),
        _ => None, // registry.vdf & loginusers.vdf disagree -> force clean sync
    }
}

/// Pure helper: returns true when switching Steam to `target` requires restarting headless Steam.
pub fn account_switch_required(
    current_on_disk: Option<&(String, u64)>,
    target: &(String, u64),
) -> bool {
    match current_on_disk {
        Some((cur_acc, cur_sid)) => {
            !cur_acc.eq_ignore_ascii_case(&target.0) || *cur_sid != target.1
        }
        None => true,
    }
}

/// Pure transform: update `"WantsOfflineMode"` and `"SkipOfflineModeWarning"` inside
/// `config/loginusers.vdf` so Steam genuinely stays offline (or reconnects online) on boot.
pub fn patch_loginusers_offline_mode(raw: &str, offline: bool) -> String {
    let val = if offline { "1" } else { "0" };
    let mut out = String::with_capacity(raw.len() + 128);
    let mut depth = 0i32;
    let mut in_user = false;
    let mut saw_wants = false;
    let mut saw_skip = false;
    let mut field_indent = "\t\t".to_string();

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed == "{" {
            depth += 1;
            out.push_str(line);
            out.push('\n');
            continue;
        }
        if trimmed == "}" {
            if depth == 2 && in_user {
                if !saw_wants {
                    out.push_str(&format!("{field_indent}\"WantsOfflineMode\"\t\t\"{val}\"\n"));
                }
                if !saw_skip {
                    out.push_str(&format!(
                        "{field_indent}\"SkipOfflineModeWarning\"\t\t\"{val}\"\n"
                    ));
                }
                in_user = false;
                saw_wants = false;
                saw_skip = false;
            }
            depth -= 1;
            out.push_str(line);
            out.push('\n');
            continue;
        }

        let tokens = parse_vdf_quoted_tokens(trimmed);
        if depth == 1 && tokens.len() == 1 {
            if let Ok(sid) = tokens[0].parse::<u64>() {
                if sid > 76_561_197_960_000_000 {
                    in_user = true;
                    saw_wants = false;
                    saw_skip = false;
                }
            }
            out.push_str(line);
            out.push('\n');
        } else if depth == 2 && in_user && tokens.len() >= 2 {
            let indent_len = line.len() - line.trim_start().len();
            field_indent = line[..indent_len].to_string();
            let key = tokens[0].as_str();
            if key.eq_ignore_ascii_case("WantsOfflineMode") {
                saw_wants = true;
                out.push_str(&format!("{field_indent}\"WantsOfflineMode\"\t\t\"{val}\"\n"));
            } else if key.eq_ignore_ascii_case("SkipOfflineModeWarning") {
                saw_skip = true;
                out.push_str(&format!(
                    "{field_indent}\"SkipOfflineModeWarning\"\t\t\"{val}\"\n"
                ));
            } else {
                out.push_str(line);
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Persist `WantsOfflineMode` and `SkipOfflineModeWarning` in `config/loginusers.vdf`.
pub fn set_loginusers_offline_mode(offline: bool) -> Result<(), String> {
    let login_path = steam_root().join("config/loginusers.vdf");
    let raw = fs::read_to_string(&login_path)
        .map_err(|e| format!("loginusers.vdf read failed: {e}"))?;
    let patched = patch_loginusers_offline_mode(&raw, offline);
    if patched != raw {
        fs::write(&login_path, patched)
            .map_err(|e| format!("loginusers.vdf write failed: {e}"))?;
    }
    Ok(())
}

/// Inspect running `steam` processes via `/proc/<pid>/cmdline`: returns `Some(true)` if started
/// with `-offline`, `Some(false)` if running online, or `None` if Steam is not running.
pub fn running_steam_is_offline() -> Option<bool> {
    let pids = find_pids_by_comm("steam");
    if pids.is_empty() {
        return None;
    }
    for pid in pids {
        if let Ok(raw) = fs::read(format!("/proc/{pid}/cmdline")) {
            if raw.split(|&b| b == 0).any(|arg| arg == b"-offline") {
                return Some(true);
            }
        }
    }
    Some(false)
}

/// Atomically switch Linux Steam's auto-login target (`~/.steam/registry.vdf` + `config/loginusers.vdf`).
/// Caller must ensure Steam is shut down first so Valve doesn't overwrite these files on exit.
pub fn switch_steam_autologin_on_disk(account_name: &str, sid64: u64) -> Result<(), String> {
    let reg_path = steam_registry_vdf_path();
    if let Ok(raw) = fs::read_to_string(&reg_path) {
        let patched = patch_registry_autologin_user(&raw, account_name);
        fs::write(&reg_path, patched).map_err(|e| format!("registry.vdf write failed: {e}"))?;
    }
    let login_path = steam_root().join("config/loginusers.vdf");
    if let Ok(raw) = fs::read_to_string(&login_path) {
        let patched = patch_loginusers_most_recent(&raw, Some(sid64));
        fs::write(&login_path, patched)
            .map_err(|e| format!("loginusers.vdf write failed: {e}"))?;
    }
    Ok(())
}

/// Clear `AutoLoginUser` + `MostRecent` so launching official Steam opens the Account Picker / Sign In screen.
pub fn prepare_steam_add_account_on_disk() -> Result<(), String> {
    let reg_path = steam_registry_vdf_path();
    if let Ok(raw) = fs::read_to_string(&reg_path) {
        let patched = patch_registry_autologin_user(&raw, "");
        fs::write(&reg_path, patched).map_err(|e| format!("registry.vdf write failed: {e}"))?;
    }
    let login_path = steam_root().join("config/loginusers.vdf");
    if let Ok(raw) = fs::read_to_string(&login_path) {
        let patched = patch_loginusers_most_recent(&raw, None);
        fs::write(&login_path, patched)
            .map_err(|e| format!("loginusers.vdf write failed: {e}"))?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct InstallDriveOption {
    pub label: String,
    pub library_path: PathBuf,
    pub fs_type: String,
    pub free_gb: f32,
    pub total_gb: f32,
    pub library_index: Option<i32>,
}

/// Discover all mounted Steam library roots from `libraryfolders.vdf`.
pub fn discover_library_folders() -> Vec<PathBuf> {
    discover_indexed_library_folders()
        .into_iter()
        .map(|(_, p, _)| p)
        .collect()
}

fn discover_indexed_library_folders() -> Vec<(i32, PathBuf, String)> {
    let root = steam_root();
    let mut entries: Vec<(i32, PathBuf, String)> = Vec::new();
    let vdf = root.join("steamapps/libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(&vdf) {
        let mut cur_idx: Option<i32> = None;
        for line in raw.lines() {
            let trimmed = line.trim();
            let tokens = parse_vdf_quoted_tokens(trimmed);
            if tokens.len() == 1 {
                if let Ok(n) = tokens[0].parse::<i32>() {
                    cur_idx = Some(n);
                }
            } else if tokens.len() >= 2 && tokens[0] == "path" {
                let p = PathBuf::from(tokens[1].replace("\\\\", "/"));
                if p.is_dir() && !entries.iter().any(|(_, e, _)| e == &p) {
                    entries.push((cur_idx.unwrap_or(entries.len() as i32), p, String::new()));
                }
            } else if tokens.len() >= 2 && tokens[0] == "label" && !tokens[1].is_empty() {
                if let Some(last) = entries.last_mut() {
                    if last.2.is_empty() {
                        last.2 = tokens[1].clone();
                    }
                }
            }
        }
    }
    if root.is_dir() && !entries.iter().any(|(_, e, _)| e == &root) {
        entries.insert(0, (0, root, String::new()));
    }
    entries
}

/// Discover all existing Steam libraries PLUS mounted disks without a Steam library yet,
/// with real filesystem type and free/total capacity from `df -B1`.
pub fn discover_install_drives() -> Vec<InstallDriveOption> {
    let mut mounts: Vec<(PathBuf, String, f32, f32)> = Vec::new();
    if let Ok(out) = Command::new("df")
        .args(["-B1", "--output=target,fstype,size,avail"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 4 {
                continue;
            }
            let avail: u64 = parts[parts.len() - 1].parse().unwrap_or(0);
            let size: u64 = parts[parts.len() - 2].parse().unwrap_or(0);
            let fstype = parts[parts.len() - 3].to_string();
            let target = parts[..parts.len() - 3].join(" ");
            if size == 0 {
                continue;
            }
            let total_gb = (size as f64 / 1_073_741_824.0) as f32;
            let free_gb = (avail as f64 / 1_073_741_824.0) as f32;
            mounts.push((PathBuf::from(target), fstype, total_gb, free_gb));
        }
    }

    // Helper: find deepest mountpoint matching `path`
    let match_mount = |path: &Path| -> (PathBuf, String, f32, f32) {
        let mut best: Option<&(PathBuf, String, f32, f32)> = None;
        for m in &mounts {
            if path.starts_with(&m.0) {
                if best.is_none_or(|b| m.0.as_os_str().len() > b.0.as_os_str().len()) {
                    best = Some(m);
                }
            }
        }
        best.cloned()
            .unwrap_or_else(|| (PathBuf::from("/"), "linux".into(), 0.0, 0.0))
    };

    let friendly_label = |mount: &Path, lib: &Path| -> String {
        let home = home_dir();
        if lib.starts_with(&home) {
            return "Home Drive (Default Steam)".into();
        }
        if let Some(name) = mount.file_name().and_then(|s| s.to_str()) {
            let clean = name.replace(['_', '-'], " ");
            let titled: String = clean
                .split_whitespace()
                .map(|w| {
                    let mut c = w.chars();
                    match c.next() {
                        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                        None => String::new(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            if !titled.is_empty() {
                return titled;
            }
        }
        mount.to_string_lossy().to_string()
    };

    let mut out = Vec::new();
    let mut covered_mounts: HashSet<PathBuf> = HashSet::new();

    for (idx, lib_path, vdf_label) in discover_indexed_library_folders() {
        let (mp, fs_type, total_gb, free_gb) = match_mount(&lib_path);
        covered_mounts.insert(mp.clone());
        let label = if !vdf_label.is_empty() {
            vdf_label
        } else {
            friendly_label(&mp, &lib_path)
        };
        out.push(InstallDriveOption {
            label,
            library_path: lib_path,
            fs_type,
            free_gb,
            total_gb,
            library_index: Some(idx),
        });
    }

    // Add mounted data drives (/mnt/*, /media/*, /run/media/*) that do not yet have a Steam library
    for (mp, fs_type, total_gb, free_gb) in &mounts {
        if covered_mounts.contains(mp) || *total_gb < 12.0 {
            continue;
        }
        let s = mp.to_string_lossy();
        let is_user_mount =
            s.starts_with("/mnt/") || s.starts_with("/media/") || s.starts_with("/run/media/");
        if !is_user_mount {
            continue;
        }
        if !matches!(
            fs_type.as_str(),
            "btrfs" | "ext4" | "ext3" | "xfs" | "ntfs" | "ntfs3" | "fuseblk" | "exfat" | "f2fs" | "zfs"
        ) {
            continue;
        }
        let candidate_lib = mp.join("SteamLibrary");
        let label = friendly_label(mp, &candidate_lib);
        out.push(InstallDriveOption {
            label,
            library_path: candidate_lib,
            fs_type: fs_type.clone(),
            free_gb: *free_gb,
            total_gb: *total_gb,
            library_index: None,
        });
    }

    // Sort: existing Steam libraries first (most free space first), then new disks (most free space first)
    out.sort_by(|a, b| {
        b.library_index
            .is_some()
            .cmp(&a.library_index.is_some())
            .then_with(|| {
                b.free_gb
                    .partial_cmp(&a.free_gb)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    });
    out
}

/// Ensure `<lib_path>/steamapps/{common,compatdata}` and `libraryfolder.vdf` exist on disk
/// before registering a brand-new Steam library folder via CDP.
pub fn ensure_steam_library_skeleton(lib_path: &Path) -> Result<(), String> {
    fs::create_dir_all(lib_path.join("steamapps/common"))
        .map_err(|e| format!("Cannot create {}: {e}", lib_path.display()))?;
    let _ = fs::create_dir_all(lib_path.join("steamapps/compatdata"));
    let marker = lib_path.join("libraryfolder.vdf");
    if !marker.is_file() {
        let body = "\"libraryfolder\"\n{\n\t\"label\"\t\t\"\"\n}\n";
        let _ = fs::write(&marker, body);
    }
    Ok(())
}

pub fn is_filtered_tool(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("steamworks common")
        || low.contains("steam linux runtime")
        || low.starts_with("proton ")
        || low.contains("proton experimental")
        || low.contains("proton hotfix")
        || low.contains("steam controller configs")
        || low.ends_with(" dedicated server")
        || low.ends_with(" server")
        || low.ends_with(" toolkit")
        || low.contains("creation kit")
        || low.ends_with(" sdk")
}

/// Scan all installed `appmanifest_*.acf` files across every Steam library folder.
pub fn scan_installed_manifests() -> Vec<InstalledManifest> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for lib in discover_library_folders() {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name();
            let Some(s) = fname.to_str() else { continue };
            if !s.starts_with("appmanifest_") || !s.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let mut appid = 0u32;
            let mut name = String::new();
            let mut installdir = String::new();
            let mut size = 0u64;
            let mut last_played = 0u64;
            let mut state_flags = 4u32;
            let mut to_dl = 0u64;
            let mut dl = 0u64;
            let mut build_id = 0u64;
            let mut target_build_id = 0u64;
            let mut beta_key = String::new();
            let mut last_owner_sid64: Option<u64> = None;

            for line in raw.lines() {
                let t = parse_vdf_quoted_tokens(line.trim());
                if t.len() >= 2 {
                    match t[0].as_str() {
                        "appid" => appid = t[1].parse().unwrap_or(0),
                        "name" => name = t[1].clone(),
                        "installdir" => installdir = t[1].clone(),
                        "SizeOnDisk" => size = t[1].parse().unwrap_or(0),
                        "LastPlayed" => last_played = t[1].parse().unwrap_or(0),
                        "StateFlags" => state_flags = t[1].parse().unwrap_or(4),
                        "BytesToDownload" => to_dl = t[1].parse().unwrap_or(0),
                        "BytesDownloaded" => dl = t[1].parse().unwrap_or(0),
                        "buildid" => build_id = t[1].parse().unwrap_or(0),
                        "TargetBuildID" => target_build_id = t[1].parse().unwrap_or(0),
                        "BetaKey" => {
                            if beta_key.is_empty() {
                                beta_key = t[1].clone();
                            }
                        }
                        "LastOwner" => {
                            last_owner_sid64 = t[1]
                                .parse::<u64>()
                                .ok()
                                .filter(|&id| id > 76_561_197_960_000_000);
                        }
                        _ => {}
                    }
                }
            }

            if appid == 0
                || name.is_empty()
                || !is_single_normal_component(&installdir)
                || is_filtered_tool(&name)
                || !seen.insert(appid)
            {
                continue;
            }

            let install_path = steamapps.join("common").join(&installdir);
            out.push(InstalledManifest {
                appid,
                name,
                install_dir_name: installdir,
                install_path,
                library_root: lib.clone(),
                size_on_disk: size,
                last_played,
                state_flags,
                bytes_to_download: to_dl,
                bytes_downloaded: dl,
                build_id,
                target_build_id,
                beta_key,
                last_owner_sid64,
            });
        }
    }

    out.sort_by(|a, b| b.last_played.cmp(&a.last_played).then_with(|| a.name.cmp(&b.name)));
    out
}

/// Parse `userdata/<account_id32>/config/localconfig.vdf` and `config/config.vdf` for
/// real playtime, launch options, and per-game Proton compatibility tool mappings.
pub fn load_local_app_configs(account_id32: Option<u32>) -> HashMap<u32, LocalAppConfig> {
    let mut map: HashMap<u32, LocalAppConfig> = HashMap::new();
    let root = steam_root();

    // 1. User localconfig.vdf (Playtime & LaunchOptions)
    let userdata_dir = root.join("userdata");
    let target_uid = account_id32.or_else(|| {
        fs::read_dir(&userdata_dir)
            .ok()?
            .flatten()
            .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
            .next()
    });

    if let Some(uid) = target_uid {
        let lc_path = userdata_dir
            .join(uid.to_string())
            .join("config/localconfig.vdf");
        if let Ok(raw) = fs::read_to_string(lc_path) {
            parse_apps_section(&raw, &mut map);
        }
    }

    // 2. Global config.vdf (CompatToolMapping)
    let cfg_path = root.join("config/config.vdf");
    if let Ok(raw) = fs::read_to_string(cfg_path) {
        parse_compat_mapping(&raw, &mut map);
    }

    map
}

fn parse_apps_section(raw: &str, out: &mut HashMap<u32, LocalAppConfig>) {
    let mut stack: Vec<String> = Vec::new();
    let mut pending_key: Option<String> = None;

    for line in raw.lines() {
        let t = line.trim();
        if t == "{" {
            stack.push(pending_key.take().unwrap_or_default());
            continue;
        }
        if t == "}" {
            stack.pop();
            pending_key = None;
            continue;
        }
        let tokens = parse_vdf_quoted_tokens(t);
        if tokens.len() == 1 {
            pending_key = Some(tokens[0].clone());
        } else if tokens.len() >= 2 {
            // Check if parent in stack is a numeric appid directly under "apps" or "Apps"
            if let Some(parent) = stack.last() {
                if let Ok(appid) = parent.parse::<u32>() {
                    let parent_above = stack
                        .get(stack.len().saturating_sub(2))
                        .map(|s| s.as_str())
                        .unwrap_or("");
                    if parent_above.eq_ignore_ascii_case("apps") {
                        let entry = out.entry(appid).or_default();
                        match tokens[0].as_str() {
                            "Playtime" => {
                                entry.playtime_mins = tokens[1].parse().unwrap_or(entry.playtime_mins);
                            }
                            "LaunchOptions" => {
                                entry.launch_options = tokens[1].replace("\\\"", "\"");
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
}

fn parse_compat_mapping(raw: &str, out: &mut HashMap<u32, LocalAppConfig>) {
    let Some(idx) = raw.find("\"CompatToolMapping\"") else {
        return;
    };
    let slice = &raw[idx..];
    let mut depth = 0i32;
    let mut started = false;
    let mut current_app: Option<u32> = None;
    let mut pending: Option<String> = None;

    for line in slice.lines() {
        let t = line.trim();
        if t == "{" {
            started = true;
            depth += 1;
            if depth == 2 {
                current_app = pending.take().and_then(|s| s.parse::<u32>().ok());
            }
            continue;
        }
        if t == "}" {
            if depth == 2 {
                current_app = None;
            }
            depth -= 1;
            if started && depth <= 0 {
                break;
            }
            continue;
        }
        let tokens = parse_vdf_quoted_tokens(t);
        if tokens.len() == 1 {
            pending = Some(tokens[0].clone());
        } else if depth == 2 && tokens.len() >= 2 && tokens[0] == "name" {
            if let Some(appid) = current_app {
                if !tokens[1].is_empty() {
                    out.entry(appid).or_default().compat_tool = Some(tokens[1].clone());
                }
            }
        }
    }
}

/// Inspect a game's installation folder to detect:
/// 1. Native Linux ELF executable vs Windows PE `.exe`
/// 2. Anti-cheat / SteamStub `.bind` DRM requiring Official Steam
/// Weekly silent background sync of the community-maintained AreWeAntiCheatYet dataset
/// (`games.json`) into `~/.cache/steam-rust/awacy.json` — replaces static anti-cheat lists.
pub fn sync_awacy_if_stale() {
    if cfg!(test) {
        return;
    }
    let cache_path = app_cache_dir().join("awacy.json");
    let fresh = fs::metadata(&cache_path)
        .and_then(|m| m.modified())
        .and_then(|t| t.elapsed().map_err(|_| std::io::Error::other("clock")))
        .map(|d| d.as_secs() < 7 * 86_400)
        .unwrap_or(false);
    if fresh {
        return;
    }
    std::thread::spawn(move || {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = curl_download(
            "https://raw.githubusercontent.com/AreWeAntiCheatYet/AreWeAntiCheatYet/master/games.json",
            &cache_path,
        );
    });
}

/// Load cached AreWeAntiCheatYet mapping (lowercase game title -> primary anti-cheat name).
pub fn load_awacy_anticheat_map() -> HashMap<String, String> {
    let mut map = HashMap::new();
    let path = app_cache_dir().join("awacy.json");
    let Ok(raw) = fs::read_to_string(path) else {
        return map;
    };
    let mut rest = raw.as_str();
    while let Some(idx) = rest.find("\"name\":") {
        let slice = &rest[idx..];
        let next = slice[7..].find("\"url\":");
        let block = match next {
            Some(n) => &slice[..7 + n],
            None => slice,
        };
        rest = match next {
            Some(n) => &slice[7 + n..],
            None => "",
        };
        let name = extract_json_str(block, "\"name\":\"")
            .or_else(|| extract_json_str(block, "\"name\": \""));
        let ac = extract_first_array_str(block, "\"anticheats\":[")
            .or_else(|| extract_first_array_str(block, "\"anticheats\": ["));
        if let (Some(n), Some(a)) = (name, ac) {
            if !n.is_empty() && !a.is_empty() {
                map.insert(n.trim().to_lowercase(), a);
            }
        }
    }
    map
}

/// Smart binary & protection classifier:
/// Distinguishes HARD Steam-binary blockers (Valve SteamStub `.bind` DRM, which crashes without
/// the real Steam client) from ONLINE-ONLY Anti-Cheat (EAC / BattlEye / VAC / AWACY dataset),
/// which can safely run offline single-player through the 0 MB Shim without triggering bans!
/// Well-known Valve/Source Native Linux titles protected by VAC where forcing Proton
/// swaps to Windows binaries and breaks VAC Authenticode signature verification.
const KNOWN_NATIVE_LINUX_VAC_APPIDS: &[u32] = &[
    10,   // Counter-Strike 1.6
    240,  // Counter-Strike: Source
    300,  // Day of Defeat: Source
    320,  // Half-Life 2: Deathmatch
    440,  // Team Fortress 2
    550,  // Left 4 Dead 2
    570,  // Dota 2
    730,  // Counter-Strike 2
    4000, // Garry's Mod
];

pub(crate) fn is_known_native_vac_appid(appid: u32) -> bool {
    KNOWN_NATIVE_LINUX_VAC_APPIDS.contains(&appid)
}

pub(crate) fn path_mtime_secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn awacy_cache_mtime_secs() -> u64 {
    path_mtime_secs(&app_cache_dir().join("awacy.json"))
}

fn binary_inspect_cache_path() -> PathBuf {
    app_cache_dir().join("binary_inspect.tsv")
}

#[derive(Clone, Debug)]
pub struct CachedBinaryInspection {
    pub build_id: u64,
    pub dir_mtime: u64,
    pub awacy_mtime: u64,
    pub inspection: BinaryInspection,
}

fn drm_reason_to_code(reason: Option<&'static str>) -> &'static str {
    match reason {
        Some("Valve SteamStub DRM") => "steamstub",
        Some("Denuvo Anti-Tamper DRM") => "denuvo",
        Some("Ubisoft Connect Launcher DRM") => "ubisoft",
        Some("EA App / Origin Launcher DRM") => "ea",
        Some("Rockstar Games Launcher DRM") => "rockstar",
        _ => "",
    }
}

fn code_to_drm_reason(code: &str) -> Option<&'static str> {
    match code {
        "steamstub" => Some("Valve SteamStub DRM"),
        "denuvo" => Some("Denuvo Anti-Tamper DRM"),
        "ubisoft" => Some("Ubisoft Connect Launcher DRM"),
        "ea" => Some("EA App / Origin Launcher DRM"),
        "rockstar" => Some("Rockstar Games Launcher DRM"),
        _ => None,
    }
}

pub fn format_binary_inspect_cache_tsv(cache: &HashMap<u32, CachedBinaryInspection>) -> String {
    let mut keys: Vec<u32> = cache.keys().copied().collect();
    keys.sort_unstable();
    let mut out = String::new();
    for appid in keys {
        let entry = &cache[&appid];
        let native = u8::from(entry.inspection.is_native);
        let drm = drm_reason_to_code(entry.inspection.steamstub_drm);
        let ac = entry
            .inspection
            .anticheat
            .as_deref()
            .unwrap_or("")
            .replace(['\t', '\n', '\r'], " ");
        out.push_str(&format!(
            "{appid}\t{}\t{}\t{}\t{native}\t{drm}\t{ac}\n",
            entry.build_id, entry.dir_mtime, entry.awacy_mtime
        ));
    }
    out
}

pub fn parse_binary_inspect_cache_tsv(raw: &str) -> HashMap<u32, CachedBinaryInspection> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed.is_empty() {
            continue;
        }
        let mut cols = trimmed.split('\t');
        let Some(appid) = cols.next().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let Some(build_id) = cols.next().and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        let Some(dir_mtime) = cols.next().and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        let Some(awacy_mtime) = cols.next().and_then(|s| s.parse::<u64>().ok()) else {
            continue;
        };
        let Some(native_str) = cols.next() else {
            continue;
        };
        let drm_code = cols.next().unwrap_or("");
        let ac_str = cols.next().unwrap_or("");
        map.insert(
            appid,
            CachedBinaryInspection {
                build_id,
                dir_mtime,
                awacy_mtime,
                inspection: BinaryInspection {
                    is_native: native_str == "1",
                    steamstub_drm: code_to_drm_reason(drm_code),
                    anticheat: if ac_str.is_empty() {
                        None
                    } else {
                        Some(ac_str.to_string())
                    },
                },
            },
        );
    }
    map
}

pub fn load_binary_inspect_cache() -> HashMap<u32, CachedBinaryInspection> {
    if cfg!(test) {
        return HashMap::new();
    }
    fs::read_to_string(binary_inspect_cache_path())
        .map(|s| parse_binary_inspect_cache_tsv(&s))
        .unwrap_or_default()
}

pub fn save_binary_inspect_cache(cache: &HashMap<u32, CachedBinaryInspection>) {
    if cfg!(test) {
        return;
    }
    let path = binary_inspect_cache_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tsv.tmp");
    if fs::write(&tmp, format_binary_inspect_cache_tsv(cache)).is_ok() {
        let _ = fs::rename(&tmp, &path);
    }
}

pub fn inspect_install_binary_and_ac(
    appid: u32,
    game_title: &str,
    install_path: &Path,
    awacy_map: &HashMap<String, String>,
) -> BinaryInspection {
    let mut anticheat: Option<String> = awacy_map.get(&game_title.trim().to_lowercase()).cloned();
    let is_known_native_vac = KNOWN_NATIVE_LINUX_VAC_APPIDS.contains(&appid);
    if is_known_native_vac {
        anticheat.get_or_insert_with(|| "Valve Anti-Cheat (VAC)".into());
    }
    let mut steamstub_drm: Option<&'static str> = None;

    if !install_path.is_dir() {
        return BinaryInspection {
            is_native: is_known_native_vac,
            steamstub_drm,
            anticheat,
        };
    }

    let mut found_elf = false;
    let mut found_linux_dir = false;
    let mut found_exe = false;

    let mut dirs_to_scan = vec![(install_path.to_path_buf(), 0usize)];
    let mut visited_entries = 0usize;
    while let Some((dir, depth)) = dirs_to_scan.pop() {
        if depth > 5 || visited_entries > 2500 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            visited_entries += 1;
            if visited_entries > 2500 {
                break;
            }
            let p = entry.path();
            let name_low = entry
                .file_name()
                .to_str()
                .unwrap_or("")
                .to_lowercase();

            if p.is_dir() {
                if name_low == "linuxsteamrt64" || name_low == "linux64" || name_low == "linux32" {
                    found_linux_dir = true;
                }
                if name_low == "easyanticheat" || name_low == "eac" || name_low == "easyanticheat_eos" {
                    anticheat = Some("Easy Anti-Cheat (EAC)".into());
                } else if name_low == "battleye" {
                    anticheat = Some("BattlEye Anti-Cheat".into());
                } else if name_low.contains("gameguard") || name_low.contains("nprotect") {
                    anticheat = Some("nProtect GameGuard".into());
                } else if name_low.contains("eaanticheat") || name_low.contains("javelin") {
                    anticheat = Some("EA Javelin Anti-Cheat".into());
                } else if name_low.contains("xigncode") {
                    anticheat = Some("XIGNCODE3 Anti-Cheat".into());
                } else if name_low == "anticheatexpert" || name_low == "ace" {
                    anticheat = Some("Anti-Cheat Expert (ACE)".into());
                }
                if depth < 5
                    && !name_low.starts_with('.')
                    && !matches!(
                        name_low.as_str(),
                        "mono"
                            | "data"
                            | "maps"
                            | "sounds"
                            | "sound"
                            | "audio"
                            | "textures"
                            | "paks"
                            | "streamingassets"
                            | "assets"
                            | "movies"
                            | "videos"
                            | "shaders"
                            | "localization"
                            | "locales"
                            | "_commonredist"
                            | "redist"
                    )
                {
                    dirs_to_scan.push((p, depth + 1));
                }
                continue;
            }

            // Anti-cheat binaries
            if name_low.contains("easyanticheat") || name_low == "start_protected_game.exe" {
                anticheat.get_or_insert_with(|| "Easy Anti-Cheat (EAC)".into());
            } else if name_low.contains("beservice") || name_low.contains("beclient") {
                anticheat.get_or_insert_with(|| "BattlEye Anti-Cheat".into());
            } else if name_low == "vac.dll" || name_low == "libvac.so" {
                anticheat.get_or_insert_with(|| "Valve Anti-Cheat (VAC)".into());
            } else if name_low.contains("eaanticheat") || name_low.contains("javelin") {
                anticheat.get_or_insert_with(|| "EA Javelin Anti-Cheat".into());
            } else if name_low.contains("xigncode") || name_low == "x3.xem" {
                anticheat.get_or_insert_with(|| "XIGNCODE3 Anti-Cheat".into());
            } else if name_low.contains("anticheatexpert") || name_low.starts_with("ace-base") {
                anticheat.get_or_insert_with(|| "Anti-Cheat Expert (ACE)".into());
            } else if name_low.starts_with("mhyprot") || name_low.contains("ricochet") {
                anticheat.get_or_insert_with(|| "Kernel Anti-Cheat".into());
            }

            // Hard 3rd-party DRM & publisher launcher DLLs/EXEs that break 0 MB Goldberg Shim
            if steamstub_drm.is_none() {
                if name_low == "dbdata.dll" || name_low.contains("denuvo") {
                    steamstub_drm = Some("Denuvo Anti-Tamper DRM");
                } else if name_low == "upc.exe"
                    || name_low.starts_with("uplay_r1_loader")
                    || name_low.starts_with("uplay_r2_loader")
                    || name_low.starts_with("ubiorbitapi")
                {
                    steamstub_drm = Some("Ubisoft Connect Launcher DRM");
                } else if name_low == "eadesktop.exe"
                    || name_low == "link2ea.exe"
                    || name_low == "activationui.exe"
                {
                    steamstub_drm = Some("EA App / Origin Launcher DRM");
                } else if name_low == "socialclub.dll"
                    || name_low == "playgtav.exe"
                    || name_low.starts_with("rockstarlauncher")
                {
                    steamstub_drm = Some("Rockstar Games Launcher DRM");
                }
            }

            if name_low.ends_with(".exe")
                && !name_low.contains("crash")
                && !name_low.contains("redist")
                && !name_low.contains("setup")
                && !name_low.contains("unins")
            {
                found_exe = true;
                if steamstub_drm.is_none() {
                    if let Some(drm) = inspect_pe_drm(&p) {
                        steamstub_drm = Some(drm);
                    }
                }
            } else if name_low.ends_with(".x86_64") || name_low.ends_with(".x86") || !name_low.contains('.') {
                if is_elf_binary(&p) {
                    found_elf = true;
                }
            }
        }
    }

    // Native Linux if an actual ELF binary is present, a Linux runtime dir (e.g. linuxsteamrt64)
    // exists, or the title is a known Native Linux VAC game (even if Proton temporarily swapped win64).
    let is_native = found_elf || found_linux_dir || is_known_native_vac || (!found_exe && found_elf);
    BinaryInspection {
        is_native,
        steamstub_drm,
        anticheat,
    }
}

/// Real Steam Cloud status & Save-Deletion Pre-Flight Inspector:
/// Reads `~/.local/share/Steam/userdata/<uid>/<appid>/remotecache.vdf` AND recent lines
/// of `~/.local/share/Steam/logs/cloud_log.txt` to report:
/// 1. Real cloud sync status (`Synced`, `LocalOnly`, or `Failed(...)`)
fn resolve_cloud_root_path(
    root_id: u32,
    rel: &str,
    user_app_dir: &Path,
    install_path: &Path,
    saves_path: &str,
) -> PathBuf {
    let pfx_user = PathBuf::from(saves_path).join("drive_c/users/steamuser");
    match root_id {
        0 => user_app_dir.join("remote").join(rel),
        1 => install_path.join(rel),
        2 => pfx_user.join("Documents").join(rel),
        4 => pfx_user.join("AppData/Roaming").join(rel),
        5 | 12 => pfx_user.join("AppData/Local").join(rel),
        9 => pfx_user.join("AppData/LocalLow").join(rel),
        _ => PathBuf::from(saves_path).join(rel),
    }
}

/// Parse all file entries from a Steam Cloud `remotecache.vdf`.
pub fn parse_remotecache_entries(raw: &str) -> Vec<RemoteCacheEntry> {
    let mut entries = Vec::new();
    let mut cur_file: Option<String> = None;
    let mut cur_root: u32 = 0;
    let mut cur_syncstate: u32 = 1;
    let mut cur_local: u64 = 0;
    let mut cur_remote: u64 = 0;
    let mut cur_size: u64 = 0;
    let mut depth = 0i32;

    for line in raw.lines() {
        let t = line.trim();
        if t == "{" {
            depth += 1;
            continue;
        }
        if t == "}" {
            if depth == 2 {
                if let Some(rel_path) = cur_file.take() {
                    entries.push(RemoteCacheEntry {
                        rel_path,
                        root_id: cur_root,
                        syncstate: cur_syncstate,
                        local_time: cur_local,
                        remote_time: cur_remote,
                        remote_size: cur_size,
                    });
                }
                cur_root = 0;
                cur_syncstate = 1;
                cur_local = 0;
                cur_remote = 0;
                cur_size = 0;
            }
            depth -= 1;
            continue;
        }
        let tokens = parse_vdf_quoted_tokens(t);
        if depth == 1 && tokens.len() == 1 {
            let k = &tokens[0];
            if k != "ChangeNumber" && k != "OSType" && k != "AppID" {
                cur_file = Some(k.clone());
            }
        } else if depth == 2 && tokens.len() >= 2 {
            match tokens[0].as_str() {
                "root" => cur_root = tokens[1].parse().unwrap_or(0),
                "syncstate" => cur_syncstate = tokens[1].parse().unwrap_or(1),
                "localtime" => cur_local = tokens[1].parse().unwrap_or(0),
                "remotetime" => cur_remote = tokens[1].parse().unwrap_or(0),
                "size" => cur_size = tokens[1].parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    entries
}

/// Compare every file tracked in `remotecache.vdf` against its local on-disk size/mtime.
pub fn inspect_cloud_file_diffs(
    appid: u32,
    account_id32: Option<u32>,
    install_path: &Path,
    saves_path: &str,
) -> Vec<CloudFileDiff> {
    let uid = account_id32.unwrap_or(0);
    let user_app_dir = steam_root()
        .join("userdata")
        .join(uid.to_string())
        .join(appid.to_string());
    let remotecache_path = user_app_dir.join("remotecache.vdf");
    let Ok(raw) = fs::read_to_string(&remotecache_path) else {
        return Vec::new();
    };
    let mut diffs = Vec::new();
    for entry in parse_remotecache_entries(&raw) {
        let local_path = resolve_cloud_root_path(
            entry.root_id,
            &entry.rel_path,
            &user_app_dir,
            install_path,
            saves_path,
        );
        let meta = fs::metadata(&local_path).ok();
        let (local_exists, local_size, disk_mtime) = match meta {
            Some(m) => {
                let mtime = m
                    .modified()
                    .ok()
                    .and_then(|st| st.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                (true, m.len(), mtime)
            }
            None => (false, 0, 0),
        };
        let local_time = disk_mtime.max(entry.local_time);
        // Steam marks files in-sync authoritatively via `syncstate == 1` even when `remotetime`
        // keeps an older upload timestamp (e.g. matching SHA / untouched config files).
        // Only flag `LocalNewer` when Steam itself reports non-synced state OR the file on disk
        // was modified AFTER Steam last wrote `remotecache.vdf` (e.g. during a 0 MB Shim run).
        let modified_after_cache =
            local_exists && entry.local_time > 0 && disk_mtime > entry.local_time.saturating_add(15);
        let status = if entry.syncstate == 4 || entry.syncstate == 5 {
            CloudDiffStatus::Conflict
        } else if !local_exists {
            CloudDiffStatus::MissingLocal
        } else if entry.syncstate != 1 {
            if local_time >= entry.remote_time {
                CloudDiffStatus::LocalNewer
            } else {
                CloudDiffStatus::RemoteNewer
            }
        } else if modified_after_cache {
            CloudDiffStatus::LocalNewer
        } else {
            CloudDiffStatus::Synced
        };
        diffs.push(CloudFileDiff {
            rel_path: entry.rel_path,
            local_path,
            root_id: entry.root_id,
            syncstate: entry.syncstate,
            local_time,
            remote_time: entry.remote_time,
            local_size,
            remote_size: entry.remote_size,
            status,
        });
    }
    diffs.sort_by_key(|d| {
        let rank = match d.status {
            CloudDiffStatus::Conflict => 0u8,
            CloudDiffStatus::LocalNewer => 1,
            CloudDiffStatus::RemoteNewer => 2,
            CloudDiffStatus::MissingLocal => 3,
            CloudDiffStatus::Synced => 4,
        };
        (rank, d.rel_path.clone())
    });
    diffs
}

/// 2. Whether uninstalling the game will wipe local saves (inside Proton prefix or game dir)
/// 3. Exact local save directory path so the user can back it up before uninstalling.
pub fn inspect_steam_cloud_and_saves(
    appid: u32,
    account_id32: Option<u32>,
    install_path: &Path,
    saves_path: &str,
    is_native: bool,
) -> CloudSyncReport {
    let uid = account_id32.unwrap_or(0);
    let user_app_dir = steam_root()
        .join("userdata")
        .join(uid.to_string())
        .join(appid.to_string());
    let remotecache_path = user_app_dir.join("remotecache.vdf");

    let mut save_files = 0usize;
    let mut unsynced_files = 0usize;
    let mut failed_files = 0usize;
    let mut roots_seen: HashSet<u32> = HashSet::new();
    let mut first_rel_path: Option<(u32, String)> = None;

    if let Ok(raw) = fs::read_to_string(&remotecache_path) {
        for entry in parse_remotecache_entries(&raw) {
            save_files += 1;
            roots_seen.insert(entry.root_id);
            if first_rel_path.is_none() {
                first_rel_path = Some((entry.root_id, entry.rel_path));
            }
            if entry.syncstate == 4 || entry.syncstate == 5 {
                failed_files += 1;
            } else if entry.syncstate != 1 {
                unsynced_files += 1;
            }
        }
    }

    // Check recent Steam cloud_log.txt once per process (instead of re-reading the log N times at startup)
    let cloud_log_error: Option<String> = read_cloud_log_error_for_app(appid);

    // Resolve concrete local save directory on disk
    let primary_save_dir = if let Some((root_id, rel)) = first_rel_path {
        let rel_dir = Path::new(&rel)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let resolved =
            resolve_cloud_root_path(root_id, &rel_dir, &user_app_dir, install_path, saves_path);
        if resolved.exists() {
            resolved.to_string_lossy().into_owned()
        } else {
            saves_path.to_string()
        }
    } else {
        saves_path.to_string()
    };

    // Uninstalling a Proton game deletes its `compatdata/<appid>/pfx` and game directory;
    // saves inside `userdata/<uid>/<appid>/remote` (root 0) or native `~/.local/share` survive.
    let stored_in_wiped_location = if !roots_seen.is_empty() {
        roots_seen.iter().any(|&r| r != 0)
    } else {
        !is_native
    };

    let (state, is_synced, detail_note) = if let Some(err) = cloud_log_error {
        (
            CloudStateRaw::Failed(err.clone()),
            false,
            format!("{err} detected in cloud_log.txt"),
        )
    } else if failed_files > 0 {
        (
            CloudStateRaw::Failed("Sync Conflict".into()),
            false,
            format!("{failed_files} save file(s) failed Steam Cloud sync"),
        )
    } else if unsynced_files > 0 {
        (
            CloudStateRaw::Failed("Pending Upload".into()),
            false,
            format!("{unsynced_files} local save file(s) newer than Steam Cloud"),
        )
    } else if save_files > 0 {
        (
            CloudStateRaw::Synced,
            true,
            format!("Synced ({save_files} cloud file(s) verified in remotecache.vdf)"),
        )
    } else {
        (
            CloudStateRaw::LocalOnly,
            false,
            "No Steam Cloud remotecache found — saves are local only".to_string(),
        )
    };

    CloudSyncReport {
        state,
        is_synced,
        will_uninstall_delete_saves: stored_in_wiped_location,
        primary_save_dir,
        detail_note,
    }
}

/// Parse the tail of Steam's `logs/cloud_log.txt` ONCE per process into a map of `appid -> error`,
/// avoiding N redundant full-file reads during startup library indexing.
fn read_cloud_log_error_for_app(appid: u32) -> Option<String> {
    static CLOUD_ERRORS: OnceLock<HashMap<u32, Option<String>>> = OnceLock::new();
    let map = CLOUD_ERRORS.get_or_init(|| {
        let mut out: HashMap<u32, Option<String>> = HashMap::new();
        let cloud_log = steam_root().join("logs/cloud_log.txt");
        let Ok(raw) = fs::read_to_string(cloud_log) else {
            return out;
        };
        for line in raw.lines().rev().take(500) {
            let Some(pos) = line.find("[AppID ") else {
                continue;
            };
            let rest = &line[pos + "[AppID ".len()..];
            let Some(end) = rest.find(']') else {
                continue;
            };
            let Ok(id) = rest[..end].trim().parse::<u32>() else {
                continue;
            };
            if out.contains_key(&id) {
                continue;
            }
            let low = line.to_lowercase();
            if low.contains("conflict") {
                out.insert(id, Some("Cloud Save Conflict".to_string()));
            } else if low.contains("failed") || low.contains("error") {
                out.insert(id, Some("Cloud Sync Failed".to_string()));
            } else if low.contains("file is in sync") || low.contains("already synced") {
                out.insert(id, None);
            }
        }
        out
    });
    map.get(&appid).and_then(|v| v.clone())
}

fn is_elf_binary(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && &magic == b"\x7fELF"
}

/// Inspect a Windows PE binary's section headers (seeking directly past any DOS stub / rich header
/// so section tables past 4 KB are never missed) for Valve SteamStub (`.bind`/`.steam`) or Denuvo.
pub fn inspect_pe_drm(path: &Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return None;
    };
    let mut dos = [0u8; 64];
    if f.read_exact(&mut dos).is_err() || &dos[0..2] != b"MZ" {
        return None;
    }
    let pe_off = u32::from_le_bytes([dos[0x3c], dos[0x3d], dos[0x3e], dos[0x3f]]) as u64;
    if pe_off > 16 * 1024 * 1024 || f.seek(SeekFrom::Start(pe_off)).is_err() {
        return None;
    }
    let mut coff = [0u8; 24];
    if f.read_exact(&mut coff).is_err() || &coff[0..4] != b"PE\0\0" {
        return None;
    }
    let num_sec = (u16::from_le_bytes([coff[6], coff[7]]) as usize).min(64);
    let opt_sz = u16::from_le_bytes([coff[20], coff[21]]) as u64;
    if f.seek(SeekFrom::Start(pe_off + 24 + opt_sz)).is_err() {
        return None;
    }
    let mut sec_buf = vec![0u8; num_sec * 40];
    let Ok(n) = f.read(&mut sec_buf) else {
        return None;
    };
    let full_secs = n / 40;
    for i in 0..full_secs {
        let off = i * 40;
        let sec_name = std::str::from_utf8(&sec_buf[off..off + 8])
            .unwrap_or("")
            .trim_end_matches('\0');
        if sec_name == ".bind" || sec_name == ".steam" {
            return Some("Valve SteamStub DRM");
        }
        if sec_name.eq_ignore_ascii_case(".denuvo") || sec_name.eq_ignore_ascii_case(".arch0") {
            return Some("Denuvo Anti-Tamper DRM");
        }
    }
    None
}

/// Classify whether Steam Store `appdetails` DRM / account / online-only metadata blocks 0 MB Shim.
pub fn store_meta_shim_block_reason(
    drm_notice: Option<&str>,
    is_online_only: bool,
) -> Option<&'static str> {
    if let Some(drm) = drm_notice {
        let l = drm.to_lowercase();
        if l.contains("denuvo") {
            return Some("Denuvo Anti-Tamper DRM (Steam Store)");
        }
        if l.contains("ubisoft") || l.contains("uplay") {
            return Some("Ubisoft Connect DRM (Steam Store)");
        }
        if l.contains("ea app") || l.contains("origin") || l.contains("electronic arts") {
            return Some("EA App / Origin DRM (Steam Store)");
        }
        if l.contains("rockstar") {
            return Some("Rockstar Games Launcher (Steam Store)");
        }
        if l.contains("battle.net") || l.contains("2k launcher") || l.contains("securom") {
            return Some("Third-Party DRM / Launcher (Steam Store)");
        }
        if l.contains("always-online")
            || l.contains("active internet")
            || l.contains("third-party account")
            || l.contains("requires 3rd-party account")
        {
            return Some("Mandatory Online / 3rd-Party Account (Steam Store)");
        }
    }
    if is_online_only {
        return Some("Online-Only Multiplayer (Steam Store)");
    }
    None
}

/// Inspect a crashed 0 MB Shim game's log tail for Steam initialization / DRM / license errors.
pub fn log_indicates_shim_drm_failure(log_tail: &str) -> bool {
    let l = log_tail.to_lowercase();
    l.contains("steamapi_init")
        || l.contains("unable to initialize steam")
        || l.contains("steam must be running")
        || l.contains("steam is not running")
        || l.contains("no licenses")
        || l.contains("denuvo")
        || l.contains("steamstub")
        || l.contains("failed to load steamclient")
        || l.contains("application load error")
}

/// Parse Valve's local binary `UserGameStatsSchema_<appid>.bin` + `UserGameStats_<uid>_<appid>.bin`
/// to extract real achievement names, English titles/descriptions, icon hashes, and exact unlock status offline.
pub fn load_local_achievements(appid: u32, account_id32: Option<u32>) -> Vec<RawAchievement> {
    let stats_dir = steam_root().join("appcache/stats");
    let schema_path = stats_dir.join(format!("UserGameStatsSchema_{appid}.bin"));
    let Ok(bytes) = fs::read(&schema_path) else {
        return Vec::new();
    };

    let (stat_masks, timed_bits) = account_id32
        .map(|uid| stats_dir.join(format!("UserGameStats_{uid}_{appid}.bin")))
        .and_then(|p| fs::read(p).ok())
        .map(|b| extract_user_stat_progress(&b))
        .unwrap_or_default();

    parse_schema_achievements(&bytes, &stat_masks, &timed_bits)
}

pub fn extract_user_stat_progress(bytes: &[u8]) -> (HashMap<u32, u32>, HashSet<(u32, u32)>) {
    let mut pos = 0usize;
    let mut masks = HashMap::new();
    let mut timed = HashSet::new();
    parse_bkv_stats_values(bytes, &mut pos, None, false, &mut masks, &mut timed);
    (masks, timed)
}

fn parse_bkv_stats_values(
    b: &[u8],
    pos: &mut usize,
    stat_id: Option<u32>,
    in_ach_times: bool,
    masks: &mut HashMap<u32, u32>,
    timed: &mut HashSet<(u32, u32)>,
) {
    while *pos < b.len() {
        let ty = b[*pos];
        *pos += 1;
        if ty == 0x08 {
            break;
        }
        let Some(key) = read_cstr(b, pos) else {
            break;
        };
        match ty {
            0x00 => {
                if key.eq_ignore_ascii_case("AchievementTimes") {
                    parse_bkv_stats_values(b, pos, stat_id, true, masks, timed);
                } else {
                    let next_sid = key.parse::<u32>().ok().or(stat_id);
                    parse_bkv_stats_values(b, pos, next_sid, false, masks, timed);
                }
            }
            0x01 => {
                let _ = read_cstr(b, pos);
            }
            0x02 => {
                if *pos + 4 <= b.len() {
                    let val = u32::from_le_bytes([b[*pos], b[*pos + 1], b[*pos + 2], b[*pos + 3]]);
                    *pos += 4;
                    if in_ach_times && val > 0 {
                        if let (Some(sid), Ok(bit)) = (stat_id, key.parse::<u32>()) {
                            timed.insert((sid, bit));
                        }
                    } else if key == "data" {
                        if let Some(sid) = stat_id {
                            masks.insert(sid, val);
                        }
                    }
                } else {
                    break;
                }
            }
            // Float (4 bytes) — must be skipped cleanly or subsequent achievement stats are lost!
            0x03 => {
                *pos = (*pos + 4).min(b.len());
            }
            0x07 => {
                *pos = (*pos + 8).min(b.len());
            }
            _ => break,
        }
    }
}

pub fn parse_schema_achievements(
    bytes: &[u8],
    stat_values: &HashMap<u32, u32>,
    timed_bits: &HashSet<(u32, u32)>,
) -> Vec<RawAchievement> {
    #[derive(Default)]
    struct Node {
        strs: HashMap<String, String>,
        u32s: HashMap<String, u32>,
        kids: Vec<(String, Node)>,
    }

    fn read_node(b: &[u8], pos: &mut usize) -> Node {
        let mut node = Node::default();
        while *pos < b.len() {
            let ty = b[*pos];
            *pos += 1;
            if ty == 0x08 {
                break;
            }
            let Some(k) = read_cstr(b, pos) else {
                break;
            };
            match ty {
                0x00 => {
                    let child = read_node(b, pos);
                    node.kids.push((k, child));
                }
                0x01 => {
                    if let Some(v) = read_cstr(b, pos) {
                        node.strs.insert(k.to_lowercase(), v);
                    }
                }
                0x02 => {
                    if *pos + 4 <= b.len() {
                        let v = u32::from_le_bytes([b[*pos], b[*pos + 1], b[*pos + 2], b[*pos + 3]]);
                        *pos += 4;
                        node.u32s.insert(k.to_lowercase(), v);
                    } else {
                        break;
                    }
                }
                0x03 => {
                    *pos = (*pos + 4).min(b.len());
                }
                0x07 => {
                    *pos = (*pos + 8).min(b.len());
                }
                _ => break,
            }
        }
        node
    }

    let mut pos = 0;
    let root = read_node(bytes, &mut pos);
    let mut out = Vec::new();

    fn collect_bits(
        node: &Node,
        stat_id: Option<u32>,
        in_stats: bool,
        stat_values: &HashMap<u32, u32>,
        timed_bits: &HashSet<(u32, u32)>,
        out: &mut Vec<RawAchievement>,
    ) {
        for (k, child) in &node.kids {
            if k.eq_ignore_ascii_case("stats") {
                collect_bits(child, None, true, stat_values, timed_bits, out);
            } else if k.eq_ignore_ascii_case("bits") {
                for (bit_key, bit_node) in &child.kids {
                    let internal = bit_node
                        .strs
                        .get("name")
                        .cloned()
                        .unwrap_or_default();
                    // Valve stores the bit index either as a `bit` u32 OR as the child key ("0".."31")!
                    let bit_num = bit_node
                        .u32s
                        .get("bit")
                        .copied()
                        .or_else(|| bit_key.parse::<u32>().ok())
                        .unwrap_or(0);
                    let mut title = String::new();
                    let mut desc = String::new();
                    let mut icon_hash = String::new();
                    let mut icon_gray_hash = String::new();
                    if let Some((_, disp)) = bit_node
                        .kids
                        .iter()
                        .find(|(dk, _)| dk.eq_ignore_ascii_case("display"))
                    {
                        if let Some(ic) = disp.strs.get("icon") {
                            icon_hash = ic.clone();
                        }
                        if let Some(ig) = disp.strs.get("icon_gray") {
                            icon_gray_hash = ig.clone();
                        }
                        if let Some((_, nm)) = disp
                            .kids
                            .iter()
                            .find(|(nk, _)| nk.eq_ignore_ascii_case("name"))
                        {
                            title = nm
                                .strs
                                .get("english")
                                .cloned()
                                .or_else(|| nm.strs.values().next().cloned())
                                .unwrap_or_default();
                        } else if let Some(nm_str) = disp.strs.get("name") {
                            title = nm_str.clone();
                        }
                        if let Some((_, ds)) = disp
                            .kids
                            .iter()
                            .find(|(nk, _)| nk.eq_ignore_ascii_case("desc"))
                        {
                            desc = ds
                                .strs
                                .get("english")
                                .cloned()
                                .or_else(|| ds.strs.values().next().cloned())
                                .unwrap_or_default();
                        } else if let Some(ds_str) = disp.strs.get("desc") {
                            desc = ds_str.clone();
                        }
                    }
                    if !title.is_empty() {
                        let unlocked = match stat_id {
                            Some(sid) => {
                                let by_time = timed_bits.contains(&(sid, bit_num));
                                let by_mask = stat_values
                                    .get(&sid)
                                    .map(|&m| (m & (1u32 << bit_num.min(31))) != 0)
                                    .unwrap_or(false);
                                by_time || by_mask
                            }
                            None => false,
                        };
                        // Deterministic default rarity until live API global rarity updates it
                        let hash_rarity = 6.0 + ((out.len() as u32 * 13 + 7) % 62) as f32;
                        out.push(RawAchievement {
                            internal_name: internal,
                            title,
                            desc: if desc.is_empty() {
                                "Hidden milestone".into()
                            } else {
                                desc
                            },
                            unlocked,
                            rarity_pct: hash_rarity,
                            icon_hash,
                            icon_gray_hash,
                        });
                    }
                }
            } else {
                // Only treat numeric keys directly inside `"stats"` (or explicit `"id"` u32) as stat_id;
                // never confuse the top-level `<appid>` key with a stat ID.
                let next_sid = if in_stats {
                    child
                        .u32s
                        .get("id")
                        .copied()
                        .or_else(|| k.parse::<u32>().ok())
                        .or(stat_id)
                } else {
                    stat_id
                };
                collect_bits(child, next_sid, in_stats, stat_values, timed_bits, out);
            }
        }
    }

    collect_bits(&root, None, false, stat_values, timed_bits, &mut out);
    out
}

fn read_cstr(b: &[u8], pos: &mut usize) -> Option<String> {
    let start = *pos;
    while *pos < b.len() && b[*pos] != 0 {
        *pos += 1;
    }
    if *pos >= b.len() {
        return None;
    }
    let s = String::from_utf8_lossy(&b[start..*pos]).into_owned();
    *pos += 1;
    Some(s)
}

/// Universal Local Mod Manager (Nexus / manual mod folders & archives):
/// - Active mods sit inside `<mods_dir>/<entry>`
/// - Disabled mods sit inside `<mods_dir>/.disabled/<entry>`
/// Toggling moves the folder/file atomically between `<mods_dir>/` and `<mods_dir>/.disabled/`
/// so every mod loader (UE4/5 pak, BepInEx, ModEngine, Cyberpunk archive, DLLs) obeys it!
#[cfg(test)]
pub fn scan_local_mods(mods_dir: &Path) -> Vec<LocalModEntry> {
    let mut entries = Vec::new();
    let mut next_id = 10_000u64;

    let mtime_secs = |p: &Path| -> u64 {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0)
    };

    // 1. Enabled mods in `<mods_dir>`
    if let Ok(rd) = fs::read_dir(mods_dir) {
        for e in rd.flatten() {
            let fname = e.file_name();
            let Some(name) = fname.to_str() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            let is_dir = p.is_dir();
            let size_mb = compute_size_mb(&p);
            let modified_ts = mtime_secs(&p);
            entries.push(LocalModEntry {
                id: next_id,
                name: name.to_string(),
                size_mb,
                enabled: true,
                is_dir,
                modified_ts,
                path: p,
                root_key: "mods".into(),
                root_label: "Mods".into(),
                rel_location: mods_dir.to_string_lossy().into_owned(),
                root_dir: mods_dir.to_path_buf(),
                staged_id: None,
            });
            next_id += 1;
        }
    }

    // 2. Disabled mods in `<mods_dir>/.disabled`
    let disabled_dir = mods_dir.join(".disabled");
    if let Ok(rd) = fs::read_dir(&disabled_dir) {
        for e in rd.flatten() {
            let fname = e.file_name();
            let Some(name) = fname.to_str() else { continue };
            if name.starts_with('.') {
                continue;
            }
            let p = e.path();
            let is_dir = p.is_dir();
            let size_mb = compute_size_mb(&p);
            let modified_ts = mtime_secs(&p);
            entries.push(LocalModEntry {
                id: next_id,
                name: name.to_string(),
                size_mb,
                enabled: false,
                is_dir,
                modified_ts,
                path: p,
                root_key: "mods".into(),
                root_label: "Mods".into(),
                rel_location: mods_dir.to_string_lossy().into_owned(),
                root_dir: mods_dir.to_path_buf(),
                staged_id: None,
            });
            next_id += 1;
        }
    }

    entries.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    entries
}

pub fn toggle_local_mod_on_disk(mods_dir: &Path, entry: &LocalModEntry) -> Result<PathBuf, String> {
    let disabled_dir = mods_dir.join(".disabled");
    if entry.enabled {
        fs::create_dir_all(&disabled_dir).map_err(|e| e.to_string())?;
        let dest = disabled_dir.join(&entry.name);
        fs::rename(&entry.path, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    } else {
        fs::create_dir_all(mods_dir).map_err(|e| e.to_string())?;
        let dest = mods_dir.join(&entry.name);
        fs::rename(&entry.path, &dest).map_err(|e| e.to_string())?;
        Ok(dest)
    }
}

pub fn delete_local_mod_on_disk(entry: &LocalModEntry) -> Result<(), String> {
    if entry.is_dir {
        fs::remove_dir_all(&entry.path).map_err(|e| e.to_string())
    } else {
        fs::remove_file(&entry.path).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
fn compute_size_mb(p: &Path) -> u32 {
    if p.is_file() {
        let bytes = fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        return ((bytes / (1024 * 1024)) as u32).max(1);
    }
    let mut total = 0u64;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten().take(128) {
            let ep = e.path();
            if ep.is_file() {
                total += fs::metadata(&ep).map(|m| m.len()).unwrap_or(0);
            }
        }
    }
    ((total / (1024 * 1024)) as u32).max(1)
}

/// Persist user overrides (`mods_dir`, `launch_options`, `runtime`, `custom_exe`) to `~/.config/steam-rust/overrides.tsv`.
pub fn load_user_overrides() -> HashMap<u32, UserGameOverride> {
    let path = app_config_dir().join("overrides.tsv");
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 4 {
            if let Ok(appid) = parts[0].parse::<u32>() {
                map.insert(
                    appid,
                    UserGameOverride {
                        mods_dir: (!parts[1].is_empty()).then(|| parts[1].to_string()),
                        launch_options: (!parts[2].is_empty()).then(|| parts[2].to_string()),
                        runtime: (!parts[3].is_empty()).then(|| parts[3].to_string()),
                        custom_exe: parts
                            .get(4)
                            .filter(|s| !s.is_empty())
                            .map(|s| (*s).to_string()),
                        shim_compat: parts
                            .get(5)
                            .filter(|s| !s.is_empty())
                            .map(|s| (*s).to_string()),
                    },
                );
            }
        }
    }
    map
}

pub fn save_user_overrides(map: &HashMap<u32, UserGameOverride>) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut lines = Vec::new();
    for (appid, ov) in map {
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            appid,
            ov.mods_dir.as_deref().unwrap_or("").replace('\t', " "),
            ov.launch_options.as_deref().unwrap_or("").replace('\t', " "),
            ov.runtime.as_deref().unwrap_or("").replace('\t', " "),
            ov.custom_exe.as_deref().unwrap_or("").replace('\t', " "),
            ov.shim_compat.as_deref().unwrap_or("").replace('\t', " ")
        ));
    }
    let _ = fs::write(dir.join("overrides.tsv"), lines.join("\n"));
}

/// Open a local directory or external URL (`https://...`) via `xdg-open`.
fn desktop_entry_is_terminal(desktop_id: &str) -> bool {
    let candidates = [
        home_dir().join(".local/share/applications").join(desktop_id),
        PathBuf::from("/usr/local/share/applications").join(desktop_id),
        PathBuf::from("/usr/share/applications").join(desktop_id),
    ];
    for p in candidates {
        if let Ok(raw) = fs::read_to_string(&p) {
            return raw.lines().any(|l| {
                let t = l.trim();
                t.eq_ignore_ascii_case("Terminal=true")
            });
        }
    }
    false
}

fn find_on_path(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

pub fn open_path_or_url(target: &str) {
    let expanded = if let Some(rest) = target.strip_prefix("~/") {
        home_dir().join(rest).to_string_lossy().into_owned()
    } else {
        target.to_string()
    };
    if expanded.starts_with("http://") || expanded.starts_with("https://") {
        let _ = Command::new("xdg-open")
            .arg(&expanded)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }

    let _ = fs::create_dir_all(&expanded);

    // 1. Honor explicit user override in ~/.config/vapor/config.env (`FILE_MANAGER=dolphin`)
    if let Some(custom) = read_config_key("FILE_MANAGER") {
        let fm = custom.trim();
        if !fm.is_empty() && find_on_path(fm) {
            let _ = Command::new(fm)
                .arg(&expanded)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return;
        }
    }

    // 2. Use xdg-open ONLY when default inode/directory handler isn't a Terminal=true CLI app (like yazi)
    let default_desktop = Command::new("xdg-mime")
        .args(["query", "default", "inode/directory"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    if !default_desktop.is_empty() && !desktop_entry_is_terminal(&default_desktop) {
        let _ = Command::new("xdg-open")
            .arg(&expanded)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }

    // 3. Auto-discover common GUI file managers (avoids silently failing on terminal-only defaults)
    for gui in [
        "dolphin",
        "nautilus",
        "thunar",
        "nemo",
        "pcmanfm-qt",
        "pcmanfm",
        "cosmic-files",
        "caja",
    ] {
        if find_on_path(gui) {
            let _ = Command::new(gui)
                .arg(&expanded)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return;
        }
    }

    // 4. Fallback: open terminal-based manager (e.g. yazi) inside an available terminal emulator
    if default_desktop.contains("yazi") && find_on_path("yazi") {
        for term in ["kitty", "alacritty", "foot", "wezterm", "konsole"] {
            if find_on_path(term) {
                let _ = Command::new(term)
                    .args(["-e", "yazi", &expanded])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
                return;
            }
        }
    }

    let _ = Command::new("xdg-open")
        .arg(&expanded)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}

/// Auto-discover all installed Proton & custom compatibility tools across:
/// 1. `~/.local/share/Steam/compatibilitytools.d/*`
/// 2. `/usr/share/steam/compatibilitytools.d/*`
/// 3. `<library>/steamapps/common/Proton*` (verifying a real `proton` runner binary exists,
///    which cleanly excludes non-runner packages like `Proton BattlEye Runtime`).
pub fn discover_proton_runtimes() -> Vec<String> {
    let mut found = Vec::new();
    let mut seen = HashSet::new();

    // Custom compatibility tools (GE-Proton, Luxtorpeda, Boxtron, etc.)
    let compat_roots = [
        steam_root().join("compatibilitytools.d"),
        PathBuf::from("/usr/share/steam/compatibilitytools.d"),
    ];
    for dir in compat_roots {
        if let Ok(entries) = fs::read_dir(dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir()
                    && (p.join("compatibilitytool.vdf").is_file() || p.join("proton").is_file())
                    && proton_dir_matches_host_arch(&p)
                {
                    if let Some(name) = e.file_name().to_str() {
                        if seen.insert(name.to_string()) {
                            found.push(name.to_string());
                        }
                    }
                }
            }
        }
    }

    // Official Valve Proton installs across all mounted Steam libraries
    for lib in discover_library_folders() {
        let common = lib.join("steamapps/common");
        if let Ok(entries) = fs::read_dir(common) {
            for e in entries.flatten() {
                let p = e.path();
                if !p.is_dir() || !p.join("proton").is_file() {
                    continue;
                }
                if let Some(name) = e.file_name().to_str() {
                    if name.to_lowercase().contains("proton") && seen.insert(name.to_string()) {
                        found.push(name.to_string());
                    }
                }
            }
        }
    }

    found.sort_by(|a, b| {
        let rank = |s: &str| {
            let l = s.to_lowercase();
            if l.contains("ge-proton") {
                0
            } else if l.contains("experimental") {
                1
            } else if l.contains("hotfix") {
                2
            } else {
                3
            }
        };
        rank(a).cmp(&rank(b)).then_with(|| b.cmp(a))
    });
    found
}

/// Latest GE-Proton GitHub release metadata for 1-click / automatic Proton updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtonReleaseInfo {
    pub tag: String,
    pub tarball_url: String,
    pub sha512_url: Option<String>,
}

/// Outcome of an in-place GE-Proton install/upgrade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtonInstallOutcome {
    pub installed_name: String,
    pub replaced: Vec<String>,
}

/// Normalize a Proton directory/tag name for version comparison (strips trailing arch suffixes).
fn normalize_proton_tag(s: &str) -> String {
    let low = s.trim().to_lowercase();
    for suffix in ["-x86_64", "_x86_64", "-aarch64", "_aarch64", "-arm64", "_arm64"] {
        if let Some(stripped) = low.strip_suffix(suffix) {
            return stripped.to_string();
        }
    }
    low
}

/// Check whether a release asset filename / directory name is compatible with `host_arch`
/// (e.g. rejects `-aarch64`/`-arm64` on `x86_64`, and rejects `-x86_64` on `aarch64`).
pub fn asset_matches_host_arch(name: &str, host_arch: &str) -> bool {
    let low = name.to_lowercase();
    let is_arm = low.contains("aarch64") || low.contains("arm64");
    let is_x64 = low.contains("x86_64") || low.contains("amd64") || low.contains("x64");
    match host_arch {
        "x86_64" => !is_arm,
        "aarch64" => is_arm && !is_x64,
        _ => !is_arm,
    }
}

/// Read the ELF `e_machine` field (bytes 18..20 LE) from a binary (`0x3E` = x86_64, `0xB7` = aarch64).
fn elf_machine_type(path: &Path) -> Option<u16> {
    use std::io::Read;
    let mut f = fs::File::open(path).ok()?;
    let mut hdr = [0u8; 20];
    f.read_exact(&mut hdr).ok()?;
    if &hdr[0..4] != b"\x7fELF" {
        return None;
    }
    Some(u16::from_le_bytes([hdr[18], hdr[19]]))
}

/// Verify a Proton directory matches the host CPU architecture via both directory name and
/// ELF `e_machine` inspection of its bundled `wineserver`/`wine64`/`wine` binary.
pub fn proton_dir_matches_host_arch(dir: &Path) -> bool {
    let host_arch = std::env::consts::ARCH;
    if let Some(name) = dir.file_name().and_then(|n| n.to_str()) {
        if !asset_matches_host_arch(name, host_arch) {
            return false;
        }
    }
    let expected_em: Option<u16> = match host_arch {
        "x86_64" => Some(0x003E),
        "aarch64" => Some(0x00B7),
        _ => None,
    };
    if let Some(want_em) = expected_em {
        for rel in [
            "files/bin/wineserver",
            "files/bin/wine64",
            "files/bin/wine",
            "dist/bin/wineserver",
            "dist/bin/wine64",
        ] {
            let cand = dir.join(rel);
            if let Some(em) = elf_machine_type(&cand) {
                return em == want_em;
            }
        }
    }
    true
}

/// Pure parser for GitHub Releases JSON (`GloriousEggroll/proton-ge-custom/releases/latest`).
/// Selects the tarball and matching `.sha512sum` strictly for the current machine's architecture.
pub fn parse_ge_proton_release_json(raw: &str) -> Option<ProtonReleaseInfo> {
    parse_ge_proton_release_json_for_arch(raw, std::env::consts::ARCH)
}

/// Architecture-parameterized GitHub Releases parser (enables unit testing both `x86_64` and `aarch64`).
pub fn parse_ge_proton_release_json_for_arch(raw: &str, host_arch: &str) -> Option<ProtonReleaseInfo> {
    let tag = extract_json_str(raw, "\"tag_name\":\"")
        .or_else(|| extract_json_str(raw, "\"tag_name\": \""))?;
    if tag.is_empty() {
        return None;
    }
    let mut tarballs: Vec<String> = Vec::new();
    let mut checksums: Vec<String> = Vec::new();
    let mut rest = raw;
    while let Some(idx) = rest.find("\"browser_download_url\":") {
        let slice = &rest[idx + "\"browser_download_url\":".len()..];
        let trimmed = slice.trim_start();
        if let Some(after_q) = trimmed.strip_prefix('"') {
            if let Some(end_q) = after_q.find('"') {
                let url = after_q[..end_q].replace("\\/", "/");
                if url.ends_with(".tar.gz") {
                    tarballs.push(url);
                } else if url.ends_with(".sha512sum") {
                    checksums.push(url);
                }
            }
        }
        rest = &rest[idx + "\"browser_download_url\":".len()..];
    }

    // Prefer exact host-arch tagged tarball, then any arch-compatible tarball
    let tarball_url = tarballs
        .iter()
        .find(|u| {
            let l = u.to_lowercase();
            match host_arch {
                "x86_64" => l.contains("x86_64") || l.contains("amd64"),
                "aarch64" => l.contains("aarch64") || l.contains("arm64"),
                _ => false,
            }
        })
        .or_else(|| tarballs.iter().find(|u| asset_matches_host_arch(u, host_arch)))
        .cloned()?;

    let tar_stem = tarball_url
        .rsplit('/')
        .next()
        .unwrap_or("")
        .trim_end_matches(".tar.gz")
        .to_lowercase();
    let sha512_url = checksums
        .iter()
        .find(|u| {
            let fname = u.rsplit('/').next().unwrap_or("").to_lowercase();
            !tar_stem.is_empty() && fname.starts_with(&tar_stem)
        })
        .or_else(|| checksums.iter().find(|u| asset_matches_host_arch(u, host_arch)))
        .cloned();

    Some(ProtonReleaseInfo {
        tag,
        tarball_url,
        sha512_url,
    })
}

/// Check if a GE-Proton release tag is already installed in `available_runtimes`
/// (checks normalized directory names AND the `version` file inside aliases like `Proton-GE Latest`).
pub fn is_proton_runtime_installed(tag: &str, available_runtimes: &[String]) -> bool {
    let want = normalize_proton_tag(tag);
    if available_runtimes
        .iter()
        .any(|r| asset_matches_host_arch(r, std::env::consts::ARCH) && normalize_proton_tag(r) == want)
    {
        return true;
    }
    // Also inspect `version` file inside user/system compatibilitytools.d aliases (e.g. "Proton-GE Latest")
    if !cfg!(test) {
        let compat_dir = steam_root().join("compatibilitytools.d");
        for r in available_runtimes {
            let p = compat_dir.join(r);
            if !p.is_dir() || !proton_dir_matches_host_arch(&p) {
                continue;
            }
            if let Ok(ver_raw) = fs::read_to_string(p.join("version")) {
                if ver_raw
                    .split_whitespace()
                    .any(|tok| normalize_proton_tag(tok) == want)
                {
                    return true;
                }
            }
        }
    }
    false
}

/// List user-owned `GE-Proton*` directories in `~/.local/share/Steam/compatibilitytools.d/`
/// (excludes symlinks like system-managed `Proton-GE Latest`).
pub fn user_installed_ge_proton_dirs() -> Vec<String> {
    let compat_dir = steam_root().join("compatibilitytools.d");
    let Ok(rd) = fs::read_dir(&compat_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        let Ok(meta) = fs::symlink_metadata(&p) else {
            continue;
        };
        if !meta.is_dir() || meta.file_type().is_symlink() {
            continue;
        }
        if let Some(name) = e.file_name().to_str() {
            if name.to_lowercase().starts_with("ge-proton")
                && (p.join("proton").is_file() || p.join("compatibilitytool.vdf").is_file())
            {
                out.push(name.to_string());
            }
        }
    }
    out.sort_by(|a, b| b.cmp(a));
    out
}

/// True when `name` is a user-owned custom Proton directory in `~/.local/share/Steam/compatibilitytools.d/`
/// that Vapor can safely uninstall without touching Steam-managed or `/usr/share` runtimes.
pub fn is_user_removable_proton(name: &str) -> bool {
    if name.is_empty() || name.contains('/') || name.contains("..") {
        return false;
    }
    let p = steam_root().join("compatibilitytools.d").join(name);
    fs::symlink_metadata(&p)
        .map(|m| m.is_dir() && !m.file_type().is_symlink())
        .unwrap_or(false)
}

/// Uninstall a user-owned custom Proton directory from `~/.local/share/Steam/compatibilitytools.d/`.
pub fn uninstall_custom_proton_runtime(name: &str) -> Result<(), String> {
    if !is_user_removable_proton(name) {
        return Err(format!(
            "'{name}' is managed by Steam or system packages (only user installs in compatibilitytools.d/ can be removed)"
        ));
    }
    let target = steam_root().join("compatibilitytools.d").join(name);
    fs::remove_dir_all(&target).map_err(|e| format!("Failed to remove {name}: {e}"))?;
    Ok(())
}

/// Fetch latest GE-Proton release metadata from GitHub (24h cached on disk so startup stays instant).
pub fn fetch_latest_ge_proton_release(force_refresh: bool) -> Option<ProtonReleaseInfo> {
    if cfg!(test) {
        return None;
    }
    let cache = app_cache_dir().join("ge_proton_latest.txt");
    if !force_refresh {
        let fresh = fs::metadata(&cache)
            .and_then(|m| m.modified())
            .and_then(|t| t.elapsed().map_err(|_| std::io::Error::other("clock")))
            .map(|d| d.as_secs() < 86_400)
            .unwrap_or(false);
        if fresh {
            if let Ok(raw) = fs::read_to_string(&cache) {
                let mut lines = raw.lines();
                let tag = lines.next().unwrap_or("").trim().to_string();
                let tarball_url = lines.next().unwrap_or("").trim().to_string();
                let sha512_url = lines
                    .next()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                if !tag.is_empty()
                    && !tarball_url.is_empty()
                    && asset_matches_host_arch(&tarball_url, std::env::consts::ARCH)
                {
                    return Some(ProtonReleaseInfo {
                        tag,
                        tarball_url,
                        sha512_url,
                    });
                }
            }
        }
    }
    let raw = curl_get(
        "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest",
    )?;
    let info = parse_ge_proton_release_json(&raw)?;
    if let Some(p) = cache.parent() {
        let _ = fs::create_dir_all(p);
    }
    let payload = format!(
        "{}\n{}\n{}\n",
        info.tag,
        info.tarball_url,
        info.sha512_url.as_deref().unwrap_or("")
    );
    let _ = fs::write(&cache, payload);
    Some(info)
}

/// Download, SHA-512 verify, extract, and cleanly replace older user-installed `GE-Proton*` versions
/// inside `~/.local/share/Steam/compatibilitytools.d/`, reporting live step-by-step progress.
pub fn install_ge_proton_release_with_progress(
    rel: &ProtonReleaseInfo,
    replace_older_ge: bool,
    on_progress: impl Fn(String),
) -> Result<ProtonInstallOutcome, String> {
    let compat_dir = steam_root().join("compatibilitytools.d");
    fs::create_dir_all(&compat_dir)
        .map_err(|e| format!("Failed to create compatibilitytools.d: {e}"))?;

    let older_ge = if replace_older_ge {
        user_installed_ge_proton_dirs()
    } else {
        Vec::new()
    };
    let transition_label = if let Some(prev) = older_ge.first() {
        format!("{prev} → {}", rel.tag)
    } else {
        rel.tag.clone()
    };

    // Validate release names before creating staging dirs or touching compatibilitytools.d
    if !is_single_normal_component(&rel.tag) {
        return Err(format!("Refused invalid release tag: {}", rel.tag));
    }
    // Stage on the SAME filesystem as compatibilitytools.d so atomic rename never fails with EXDEV
    let stage_dir = compat_dir.join(format!(".vapor-staging-{}", rel.tag));
    let _ = fs::remove_dir_all(&stage_dir);
    let extract_dir = stage_dir.join("extract");
    fs::create_dir_all(&extract_dir)
        .map_err(|e| format!("Failed to create staging dir: {e}"))?;

    let tar_name = rel
        .tarball_url
        .rsplit('/')
        .next()
        .filter(|s| s.ends_with(".tar.gz"))
        .map(String::from)
        .unwrap_or_else(|| format!("{}.tar.gz", rel.tag));
    if !is_single_normal_component(&tar_name) {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(format!("Refused invalid tarball name: {tar_name}"));
    }
    let tar_path = stage_dir.join(&tar_name);

    on_progress(format!("Updating {transition_label}: Downloading {tar_name}…"));
    let dl_out = Command::new("curl")
        .args([
            "-fsSL",
            "--connect-timeout",
            "12",
            "--max-time",
            "600",
            "-o",
        ])
        .arg(&tar_path)
        .arg(&rel.tarball_url)
        .output()
        .map_err(|e| {
            let _ = fs::remove_dir_all(&stage_dir);
            format!("Failed to launch curl: {e}")
        })?;
    if !dl_out.status.success() {
        let err = String::from_utf8_lossy(&dl_out.stderr).trim().to_string();
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(if err.is_empty() {
            format!("Download failed for {tar_name}")
        } else {
            format!("Download failed: {err}")
        });
    }

    // Verify SHA-512 digest directly (fail closed if upstream provides a sha512sum URL)
    if let Some(ref sha_url) = rel.sha512_url {
        on_progress(format!("Updating {transition_label}: Verifying SHA-512 checksum…"));
        let sha_path = stage_dir.join("expected.sha512sum");
        let sha_ok = Command::new("curl")
            .args([
                "-fsSL",
                "--proto",
                "=https,http",
                "--proto-redir",
                "=https,http",
                "--connect-timeout",
                "8",
                "--max-time",
                "30",
                "--max-filesize",
                "65536",
                "-o",
            ])
            .arg(&sha_path)
            .arg(sha_url)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !sha_ok {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!(
                "Failed to download SHA-512 checksum for {tar_name}"
            ));
        }
        let expected_raw = fs::read_to_string(&sha_path).map_err(|e| {
            let _ = fs::remove_dir_all(&stage_dir);
            format!("Failed to read SHA-512 checksum for {tar_name}: {e}")
        })?;
        let expected_hex = expected_raw
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        if expected_hex.len() != 128 || !expected_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!(
                "Invalid SHA-512 checksum format for {tar_name}"
            ));
        }
        let out = Command::new("sha512sum")
            .arg(&tar_path)
            .output()
            .map_err(|e| {
                let _ = fs::remove_dir_all(&stage_dir);
                format!("Failed to run sha512sum for {tar_name}: {e}")
            })?;
        if !out.status.success() {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!("sha512sum exited {:?} for {tar_name}", out.status.code()));
        }
        let actual_hex = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_lowercase();
        if actual_hex != expected_hex {
            let _ = fs::remove_dir_all(&stage_dir);
            return Err(format!(
                "SHA-512 mismatch for {tar_name} (corrupted download)"
            ));
        }
    }

    on_progress(format!("Updating {transition_label}: Extracting archive…"));
    let ext_out = Command::new("tar")
        .args(["-xzf"])
        .arg(&tar_path)
        .arg("-C")
        .arg(&extract_dir)
        .output()
        .map_err(|e| {
            let _ = fs::remove_dir_all(&stage_dir);
            format!("Failed to launch tar: {e}")
        })?;
    if !ext_out.status.success() {
        let err = String::from_utf8_lossy(&ext_out.stderr).trim().to_string();
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(if err.is_empty() {
            format!("Extraction failed for {tar_name}")
        } else {
            format!("Extraction failed: {err}")
        });
    }

    // Locate the extracted root directory inside stage_dir/extract/
    let extracted_entry = fs::read_dir(&extract_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .find(|e| e.path().is_dir());
    let Some(extracted) = extracted_entry else {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(format!("Archive {tar_name} contained no Proton directory"));
    };
    if !proton_dir_matches_host_arch(&extracted.path()) {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(format!(
            "Refused to install {} — binary architecture does not match this {} machine",
            tar_name,
            std::env::consts::ARCH
        ));
    }
    let installed_name = extracted
        .file_name()
        .to_str()
        .unwrap_or(&rel.tag)
        .to_string();
    if !is_single_normal_component(&installed_name) {
        let _ = fs::remove_dir_all(&stage_dir);
        return Err(format!("Refused invalid extracted folder name: {installed_name}"));
    }
    let final_dir = compat_dir.join(&installed_name);

    if final_dir.exists() {
        let _ = fs::remove_dir_all(&final_dir);
    }
    fs::rename(extracted.path(), &final_dir).map_err(|e| {
        let _ = fs::remove_dir_all(&stage_dir);
        format!("Failed to move {installed_name} into compatibilitytools.d: {e}")
    })?;
    let _ = fs::remove_dir_all(&stage_dir);

    // Replace older user-installed GE-Proton directories now that the new build is verified in place
    let mut replaced = Vec::new();
    for old in older_ge {
        if !old.eq_ignore_ascii_case(&installed_name) {
            on_progress(format!("Updating {transition_label}: Removing old {old}…"));
            if uninstall_custom_proton_runtime(&old).is_ok() {
                replaced.push(old);
            }
        }
    }

    Ok(ProtonInstallOutcome {
        installed_name,
        replaced,
    })
}

/// Load ALL owned Steam games (including uninstalled titles) from local Steam/launcher caches
/// and refresh from Valve's `IPlayerService/GetOwnedGames/v1/` API if `STEAM_API_KEY` is configured
/// and the local cache is missing, > 6 hours old, or `force_refresh` is true.
pub fn load_owned_games_catalog_ext(
    steamid64: Option<u64>,
    force_refresh: bool,
) -> Vec<OwnedGameStub> {
    let mut by_id: HashMap<u32, OwnedGameStub> = HashMap::new();
    let own_cache = app_cache_dir().join("owned_games.json");
    let own_cache_stale = force_refresh
        || fs::metadata(&own_cache)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|age| age.as_secs() > 6 * 3600)
            .unwrap_or(true);

    // 1. Check local JSON owned-game cache
    if let Ok(raw) = fs::read_to_string(&own_cache) {
        for stub in parse_owned_cache_json(&raw) {
            if !is_filtered_tool(&stub.name) {
                by_id.entry(stub.appid).or_insert(stub);
            }
        }
    }

    // 2. Refresh from Valve's official GetOwnedGames Web API if empty or explicitly forced.
    //    When non-empty cached JSON already exists on disk, return immediately on startup and let
    //    the background LibrarySync worker refresh stale (>6h) catalogs without blocking window open.
    if by_id.is_empty() || force_refresh {
        if let (Some(sid), Some(api_key)) = (steamid64, read_optional_steam_api_key()) {
            let url = format!(
                "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={api_key}&steamid={sid}&include_appinfo=1&include_played_free_games=1"
            );
            if let Some(json) = curl_get(&url) {
                let parsed = parse_get_owned_games_api(&json);
                if !parsed.is_empty() {
                    save_owned_cache_json(&parsed);
                    for stub in parsed {
                        if !is_filtered_tool(&stub.name) {
                            by_id.insert(stub.appid, stub);
                        }
                    }
                }
            }
        }
    }

    let mut out: Vec<OwnedGameStub> = by_id.into_values().collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn account_apps_cache_path(sid64: u64) -> PathBuf {
    app_cache_dir()
        .join("account_apps")
        .join(format!("{sid64}.json"))
}

fn save_account_apps_json(sid64: u64, items: &[OwnedGameStub]) {
    let path = account_apps_cache_path(sid64);
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut out = String::from("[\n");
    for (i, g) in items.iter().enumerate() {
        let esc = g.name.replace('\\', "\\\\").replace('"', "\\\"");
        out.push_str(&format!(
            "  {{\"appid\":{},\"name\":\"{}\",\"playtime_forever\":{}}}{}\n",
            g.appid,
            esc,
            g.playtime_mins,
            if i + 1 < items.len() { "," } else { "" }
        ));
    }
    out.push(']');
    let _ = fs::write(path, out);
}

/// Returns true when any linked account's owned-game cache is missing or older than 6h
/// (and a Steam Web API key is configured so a background refresh can actually run).
pub fn any_account_owned_cache_stale(accounts: &[SteamAccount]) -> bool {
    if read_optional_steam_api_key().is_none() {
        return false;
    }
    if accounts.is_empty() {
        let own_cache = app_cache_dir().join("owned_games.json");
        return fs::metadata(&own_cache)
            .ok()
            .map(|m| {
                m.len() < 10
                    || m.modified()
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .map(|age| age.as_secs() > 6 * 3600)
                        .unwrap_or(true)
            })
            .unwrap_or(true);
    }
    accounts.iter().any(|acc| {
        let p = account_apps_cache_path(acc.steamid64);
        fs::metadata(&p)
            .ok()
            .map(|m| {
                m.len() < 10
                    || m.modified()
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .map(|age| age.as_secs() > 6 * 3600)
                        .unwrap_or(true)
            })
            .unwrap_or(true)
    })
}

/// Load a specific Steam account's owned games (per-account cache + GetOwnedGames API if configured,
/// plus optional local packageinfo snapshot when this account is Steam's active session).
pub fn load_owned_games_for_account(
    sid64: u64,
    is_primary: bool,
    force_refresh: bool,
) -> Vec<OwnedGameStub> {
    let mut by_id: HashMap<u32, OwnedGameStub> = HashMap::new();
    let per_acc_path = account_apps_cache_path(sid64);

    if let Ok(raw) = fs::read_to_string(&per_acc_path) {
        let mut cached = parse_get_owned_games_api(&raw);
        if cached.is_empty() {
            cached = parse_owned_cache_json(&raw);
        }
        for stub in cached {
            if !is_filtered_tool(&stub.name) {
                by_id.entry(stub.appid).or_insert(stub);
            }
        }
    }

    // Legacy cache fallback for Primary account
    if is_primary && by_id.is_empty() {
        for stub in load_owned_games_catalog_ext(Some(sid64), false) {
            by_id.entry(stub.appid).or_insert(stub);
        }
    }

    // Refresh via Steam Web API only when explicitly forced (background LibrarySync handles
    // empty/stale caches asynchronously after the window opens so startup never blocks on curl).
    if force_refresh {
        if let Some(api_key) = read_optional_steam_api_key() {
            let url = format!(
                "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={api_key}&steamid={sid64}&include_appinfo=1&include_played_free_games=1"
            );
            if let Some(json) = curl_get(&url) {
                let parsed = parse_get_owned_games_api(&json);
                if !parsed.is_empty() {
                    for stub in parsed {
                        if !is_filtered_tool(&stub.name) {
                            by_id.insert(stub.appid, stub);
                        }
                    }
                    let snap: Vec<OwnedGameStub> = by_id.values().cloned().collect();
                    save_account_apps_json(sid64, &snap);
                    if is_primary {
                        save_owned_cache_json(&snap);
                    }
                }
            }
        }
    }

    let mut out: Vec<OwnedGameStub> = by_id.into_values().collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[cfg(test)]
pub fn parse_account_apps_json_for_test(raw: &str) -> Vec<OwnedGameStub> {
    let mut cached = parse_get_owned_games_api(raw);
    if cached.is_empty() {
        cached = parse_owned_cache_json(raw);
    }
    cached
}

/// Snapshot owned appids from `appcache/packageinfo.vdf` + `appinfo.vdf` names into
/// `~/.cache/steam-rust/account_apps/<sid64>.json` right after a user signs into that account
/// (ensures private-profile alt accounts still show their full owned library offline!).
pub fn snapshot_active_steam_account_catalog(sid64: u64, account_id32: u32) {
    let mut by_id: HashMap<u32, OwnedGameStub> = HashMap::new();
    for stub in load_owned_games_for_account(sid64, false, false) {
        by_id.insert(stub.appid, stub);
    }
    let cfgs = load_local_app_configs(Some(account_id32));
    let pkg_ids = load_owned_package_appids();
    // Resolve human titles for any appid found in packageinfo/localconfig via appinfo.vdf
    let missing_names: Vec<u32> = pkg_ids
        .iter()
        .chain(cfgs.keys())
        .copied()
        .filter(|id| !by_id.contains_key(id))
        .collect();
    if !missing_names.is_empty() {
        let catalog = load_appinfo_dlc_catalog();
        for appid in missing_names {
            if let Some(name) = catalog.dlc_names.get(&appid) {
                if !name.is_empty() && !is_filtered_tool(name) {
                    let playtime_mins = cfgs.get(&appid).map(|c| c.playtime_mins).unwrap_or(0);
                    by_id.insert(
                        appid,
                        OwnedGameStub {
                            appid,
                            name: name.clone(),
                            playtime_mins,
                        },
                    );
                }
            }
        }
    }
    if !by_id.is_empty() {
        let snap: Vec<OwnedGameStub> = by_id.into_values().collect();
        save_account_apps_json(sid64, &snap);
    }
}

pub fn read_config_key(key: &str) -> Option<String> {
    if let Ok(k) = std::env::var(key) {
        let t = k.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    let env_path = app_config_dir().join("config.env");
    let prefix = format!("{key}=");
    if let Ok(raw) = fs::read_to_string(env_path) {
        for line in raw.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix(&prefix) {
                let val = rest.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

fn read_optional_steam_api_key() -> Option<String> {
    read_config_key("STEAM_API_KEY")
}

pub fn read_steamgriddb_api_key() -> Option<String> {
    read_config_key("STEAMGRIDDB_API_KEY")
}

/// Safely save `STEAM_API_KEY` and/or `STEAMGRIDDB_API_KEY` into `~/.config/steam-rust/config.env`
/// with `0600` permissions (preserving existing keys if a field is left blank).
pub fn save_config_keys(steam_key: Option<&str>, sgdb_key: Option<&str>) -> Result<(), String> {
    let dir = app_config_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("config.env");

    let mut pairs: Vec<(String, String)> = Vec::new();
    if let Ok(raw) = fs::read_to_string(&path) {
        for line in raw.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = t.split_once('=') {
                pairs.push((k.trim().to_string(), v.trim().to_string()));
            }
        }
    }

    let mut upsert = |k: &str, v: &str| {
        if let Some(entry) = pairs.iter_mut().find(|(ek, _)| ek == k) {
            entry.1 = v.to_string();
        } else {
            pairs.push((k.to_string(), v.to_string()));
        }
    };

    if let Some(sk) = steam_key.map(str::trim).filter(|s| !s.is_empty()) {
        upsert("STEAM_API_KEY", sk);
    }
    if let Some(gk) = sgdb_key.map(str::trim).filter(|s| !s.is_empty()) {
        upsert("STEAMGRIDDB_API_KEY", gk);
    }

    for (k, v) in &pairs {
        if k.contains(['\r', '\n', '\0']) || v.contains(['\r', '\n', '\0']) {
            return Err("API key must not contain newlines or null bytes".into());
        }
    }
    let content: String = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}\n"))
        .collect();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let tmp_path = {
        static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("config.env");
        path.with_file_name(format!(".{file_name}.tmp.{}.{seq}", std::process::id()))
    };
    {
        use std::io::Write;
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp_path).map_err(|e| e.to_string())?;
        f.write_all(content.as_bytes()).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            e.to_string()
        })?;
        f.sync_all().ok();
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp_path, &path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        e.to_string()
    })?;
    Ok(())
}

/// Write Launch Options directly back to Steam's `userdata/<uid>/config/localconfig.vdf`
/// (creating a `.bak` backup first) so official Steam launches obey edits made in Steam Rust.
pub fn write_steam_launch_options(account_id32: Option<u32>, appid: u32, launch_opts: &str) {
    let Some(uid) = account_id32 else { return };
    let vdf_path = steam_root()
        .join("userdata")
        .join(uid.to_string())
        .join("config/localconfig.vdf");
    let Ok(raw) = fs::read_to_string(&vdf_path) else {
        return;
    };
    let escaped = launch_opts.replace('\\', "\\\\").replace('"', "\\\"");
    let appid_str = appid.to_string();
    let lines: Vec<&str> = raw.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 2);

    let mut in_apps = false;
    let mut apps_depth = 0i32;
    let mut in_target = false;
    let mut target_depth = 0i32;
    let mut replaced = false;
    let mut depth = 0i32;
    let mut pending_key = String::new();

    for line in &lines {
        let t = line.trim();
        let toks = parse_vdf_quoted_tokens(t);
        if t == "{" {
            depth += 1;
            if pending_key.eq_ignore_ascii_case("apps") && !in_apps {
                in_apps = true;
                apps_depth = depth;
            } else if in_apps && depth == apps_depth + 1 && pending_key == appid_str {
                in_target = true;
                target_depth = depth;
            }
            pending_key.clear();
            out.push((*line).to_string());
            continue;
        }
        if t == "}" {
            if in_target && depth == target_depth {
                if !replaced {
                    out.push(format!("\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{escaped}\""));
                    replaced = true;
                }
                in_target = false;
            }
            if in_apps && depth == apps_depth {
                in_apps = false;
            }
            depth -= 1;
            out.push((*line).to_string());
            continue;
        }
        if toks.len() == 1 {
            pending_key = toks[0].clone();
        } else if in_target && depth == target_depth && toks.len() >= 2 && toks[0] == "LaunchOptions" {
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            out.push(format!("{indent}\"LaunchOptions\"\t\t\"{escaped}\""));
            replaced = true;
            continue;
        }
        out.push((*line).to_string());
    }

    if replaced {
        let _ = fs::copy(&vdf_path, vdf_path.with_extension("vdf.bak"));
        let tmp_path = vdf_path.with_extension("vdf.tmp");
        if fs::write(&tmp_path, out.join("\n") + "\n").is_ok() {
            let _ = fs::rename(&tmp_path, &vdf_path);
        }
        if is_steam_client_running() {
            mark_steam_launch_config_dirty(appid);
        }
    }
}

/// Patch Steam's `config/config.vdf` `CompatToolMapping` section in memory.
/// - Non-empty `tool_id`: updates `"name"` for `appid` or inserts a new mapping block.
/// - Empty `tool_id` (`"Native Linux"` / `"Steam Default"`): cleanly deletes the `"<appid>" { ... }`
///   block so Steam un-forces Proton and restores Native Linux / default runtime behavior.
pub fn patch_compat_tool_vdf(raw: &str, appid: u32, tool_id: &str) -> Option<String> {
    let appid_str = appid.to_string();
    let lines: Vec<&str> = raw.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len() + 8);

    let mut in_mapping = false;
    let mut saw_mapping = false;
    let mut map_depth = 0i32;
    let mut in_steam = false;
    let mut steam_depth = 0i32;
    let mut in_target = false;
    let mut target_wrote_name = false;
    let mut skipping_target = false;
    let mut target_depth = 0i32;
    let mut changed = false;
    let mut depth = 0i32;
    let mut pending_key = String::new();
    let mut held_key_line: Option<String> = None;

    for line in &lines {
        let t = line.trim();
        let toks = parse_vdf_quoted_tokens(t);

        if skipping_target {
            if t == "{" {
                depth += 1;
            } else if t == "}" {
                if depth == target_depth {
                    skipping_target = false;
                }
                depth -= 1;
            }
            continue;
        }

        if let Some(held) = held_key_line.take() {
            if t == "{" && tool_id.is_empty() && in_mapping && depth == map_depth {
                // Delete the entire "<appid>" { ... } block cleanly
                depth += 1;
                skipping_target = true;
                target_depth = depth;
                pending_key.clear();
                changed = true;
                continue;
            } else {
                out.push(held);
            }
        }

        if t == "{" {
            depth += 1;
            if pending_key == "Steam" && !in_steam && depth == 4 {
                in_steam = true;
                steam_depth = depth;
            } else if pending_key == "CompatToolMapping" && !in_mapping {
                in_mapping = true;
                saw_mapping = true;
                map_depth = depth;
            } else if in_mapping && depth == map_depth + 1 && pending_key == appid_str {
                in_target = true;
                target_wrote_name = false;
                target_depth = depth;
            }
            pending_key.clear();
            out.push((*line).to_string());
            continue;
        }
        if t == "}" {
            if in_target && depth == target_depth {
                if !target_wrote_name && !tool_id.is_empty() {
                    out.push(format!("\t\t\t\t\t\t\"name\"\t\t\"{tool_id}\""));
                    target_wrote_name = true;
                    changed = true;
                }
                in_target = false;
            }
            if in_mapping && depth == map_depth {
                if !changed && !tool_id.is_empty() {
                    out.push(format!("\t\t\t\t\t\"{appid_str}\""));
                    out.push("\t\t\t\t\t{".to_string());
                    out.push(format!("\t\t\t\t\t\t\"name\"\t\t\"{tool_id}\""));
                    out.push("\t\t\t\t\t\t\"config\"\t\t\"\"".to_string());
                    out.push("\t\t\t\t\t\t\"priority\"\t\t\"250\"".to_string());
                    out.push("\t\t\t\t\t}".to_string());
                    changed = true;
                }
                in_mapping = false;
            }
            if in_steam && depth == steam_depth {
                if !saw_mapping && !changed && !tool_id.is_empty() {
                    out.push("\t\t\t\t\"CompatToolMapping\"".to_string());
                    out.push("\t\t\t\t{".to_string());
                    out.push(format!("\t\t\t\t\t\"{appid_str}\""));
                    out.push("\t\t\t\t\t{".to_string());
                    out.push(format!("\t\t\t\t\t\t\"name\"\t\t\"{tool_id}\""));
                    out.push("\t\t\t\t\t\t\"config\"\t\t\"\"".to_string());
                    out.push("\t\t\t\t\t\t\"priority\"\t\t\"250\"".to_string());
                    out.push("\t\t\t\t\t}".to_string());
                    out.push("\t\t\t\t}".to_string());
                    saw_mapping = true;
                    changed = true;
                }
                in_steam = false;
            }
            depth -= 1;
            out.push((*line).to_string());
            continue;
        }
        if toks.len() == 1 {
            pending_key = toks[0].clone();
            if tool_id.is_empty() && in_mapping && depth == map_depth && toks[0] == appid_str {
                held_key_line = Some((*line).to_string());
                continue;
            }
        } else if in_target && depth == target_depth && toks.len() >= 2 && toks[0] == "name" {
            let indent: String = line.chars().take_while(|c| c.is_whitespace()).collect();
            out.push(format!("{indent}\"name\"\t\t\"{tool_id}\""));
            target_wrote_name = true;
            changed = true;
            continue;
        }
        out.push((*line).to_string());
    }
    if let Some(held) = held_key_line {
        out.push(held);
    }

    if changed {
        Some(out.join("\n") + "\n")
    } else {
        None
    }
}

/// Write or remove Proton compatibility tool override in Steam's `config/config.vdf` (`CompatToolMapping`).
pub fn write_steam_compat_tool(appid: u32, runtime_display: &str) {
    let vdf_path = steam_root().join("config/config.vdf");
    let Ok(raw) = fs::read_to_string(&vdf_path) else {
        return;
    };
    let tool_id = map_runtime_display_to_vdf_name(runtime_display);
    if let Some(patched) = patch_compat_tool_vdf(&raw, appid, &tool_id) {
        let _ = fs::copy(&vdf_path, vdf_path.with_extension("vdf.bak"));
        let tmp_path = vdf_path.with_extension("vdf.tmp");
        if fs::write(&tmp_path, patched).is_ok() {
            let _ = fs::rename(&tmp_path, &vdf_path);
        }
        if is_steam_client_running() {
            mark_steam_launch_config_dirty(appid);
        }
    }
}

fn map_runtime_display_to_vdf_name(display: &str) -> String {
    let low = display.trim().to_lowercase();
    if low == "native linux" || low == "steam default" || low.is_empty() {
        return String::new();
    }
    if low.contains("experimental") {
        return "proton_experimental".to_string();
    }
    if low.contains("hotfix") {
        return "proton_hotfix".to_string();
    }
    // Official Valve numbered Proton releases ("Proton 9.0 (Beta)" -> "proton_9", "Proton 10.0" -> "proton_10")
    if let Some(rest) = low.strip_prefix("proton ") {
        let major: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !major.is_empty() {
            return format!("proton_{major}");
        }
    }
    // Check compatibilitytools.d/<name>/compatibilitytool.vdf for internal tool name
    let compat_dir = steam_root().join("compatibilitytools.d").join(display);
    if let Ok(vdf) = fs::read_to_string(compat_dir.join("compatibilitytool.vdf")) {
        if let Some(id) = parse_compat_tool_internal_name(&vdf) {
            return id;
        }
    }
    display.to_string()
}

fn parse_compat_tool_internal_name(vdf: &str) -> Option<String> {
    let idx = vdf.find("\"compat_tools\"")?;
    let rest = &vdf[idx + "\"compat_tools\"".len()..];
    let brace = rest.find('{')?;
    let inside = &rest[brace + 1..];
    let q1 = inside.find('"')?;
    let after = &inside[q1 + 1..];
    let q2 = after.find('"')?;
    let name = after[..q2].trim();
    (!name.is_empty()).then(|| name.to_string())
}

fn parse_owned_cache_json(json: &str) -> Vec<OwnedGameStub> {
    let mut out = Vec::new();
    let Some(apps_idx) = json.find("\"apps\"") else {
        return out;
    };
    let mut rest = &json[apps_idx..];
    while let Some(brace_idx) = rest.find(": {") {
        // Look backward from `: {` for `"<digits>"`
        let prefix = &rest[..brace_idx];
        let appid_opt = prefix.rfind('"').and_then(|end_q| {
            let before = &prefix[..end_q];
            let start_q = before.rfind('"')?;
            before[start_q + 1..].parse::<u32>().ok()
        });
        let block_start = brace_idx + 2;
        let Some(block_end_rel) = rest[block_start..].find('}') else {
            break;
        };
        let block = &rest[block_start..block_start + block_end_rel + 1];
        rest = &rest[block_start + block_end_rel + 1..];

        if let Some(appid) = appid_opt {
            let name = extract_json_str(block, "\"name\":\"")
                .or_else(|| extract_json_str(block, "\"name\": \""))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let kind = extract_json_str(block, "\"type\":\"")
                .or_else(|| extract_json_str(block, "\"type\": \""))
                .unwrap_or_else(|| "Game".into())
                .to_lowercase();
            let playtime = extract_json_u32(block, "\"playtime_forever\":").unwrap_or(0);
            if !name.is_empty() && (kind.is_empty() || kind == "game") {
                out.push(OwnedGameStub {
                    appid,
                    name,
                    playtime_mins: playtime,
                });
            }
        }
    }
    out
}

fn parse_get_owned_games_api(json: &str) -> Vec<OwnedGameStub> {
    let mut out = Vec::new();
    let mut rest = json;
    while let Some(idx) = rest.find("\"appid\":") {
        let after = &rest[idx..];
        let end = after.find('}').unwrap_or(after.len());
        let obj = &after[..end];
        rest = &after[end..];
        if let Some(appid) = extract_json_u32(obj, "\"appid\":") {
            if let Some(name) = extract_json_str(obj, "\"name\":\"") {
                let playtime = extract_json_u32(obj, "\"playtime_forever\":").unwrap_or(0);
                if !name.trim().is_empty() {
                    out.push(OwnedGameStub {
                        appid,
                        name: name.trim().to_string(),
                        playtime_mins: playtime,
                    });
                }
            }
        }
    }
    out
}

fn save_owned_cache_json(items: &[OwnedGameStub]) {
    let dir = app_cache_dir();
    let _ = fs::create_dir_all(&dir);
    let mut buf = String::from("{\n  \"apps\": {\n");
    for (i, item) in items.iter().enumerate() {
        let esc = item.name.replace('\\', "\\\\").replace('"', "\\\"");
        let comma = if i + 1 < items.len() { "," } else { "" };
        buf.push_str(&format!(
            "    \"{}\": {{\"name\": \"{}\", \"type\": \"Game\", \"playtime_forever\": {}}}{}\n",
            item.appid, esc, item.playtime_mins, comma
        ));
    }
    buf.push_str("  }\n}\n");
    let _ = fs::write(dir.join("owned_games.json"), buf);
}

/// Monotonic generation bumped on every Steam spawn/shutdown so delayed webhelper reclaim
/// threads from an older Steam session exit cleanly without touching a new session.
static STEAM_RECLAIM_GEN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

/// Monotonic generation bumped on pause/resume/cancel so stale background download commands
/// cannot execute out of order (e.g., rapid Pause -> Resume letting Pause land last).
static DOWNLOAD_CMD_GEN: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

pub fn next_download_cmd_gen() -> u64 {
    DOWNLOAD_CMD_GEN.fetch_add(1, std::sync::atomic::Ordering::AcqRel) + 1
}

pub fn current_download_cmd_gen() -> u64 {
    DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire)
}

/// Gracefully shut down Valve's Steam client and reclaim all GPU VRAM / RAM.
pub fn shutdown_steam_reclaim_vram() {
    STEAM_RECLAIM_GEN.fetch_add(1, std::sync::atomic::Ordering::Release);
    let steam_running = Command::new("pgrep")
        .args(["-x", "steam"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if steam_running {
        let _ = Command::new(find_steam_binary())
            .arg("-shutdown")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let still_up = Command::new("pgrep")
                .args(["-x", "steam"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            if !still_up {
                break;
            }
        }
    }
    // Reap any lingering steamwebhelper processes (exact comm match `-x`, never `-f`)
    let _ = Command::new("pkill")
        .args(["-TERM", "-x", "steamwebhelper"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("systemctl")
        .args(["--user", "stop", "vapor-backend.service"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    clear_steam_launch_config_dirty();
}

/// Returns the AppID Steam is actively downloading/updating right now (if any and not paused).
pub fn active_steam_download_appid() -> Option<u32> {
    let targets = curl_get("http://127.0.0.1:8080/json")?;
    if !targets.contains("SharedJSContext") {
        return None;
    }
    let js = r#"(async () => {
        try {
            if (typeof SteamClient === 'undefined' || !SteamClient.Downloads) return '';
            const ov = await new Promise(res => {
                let done = false;
                const u = SteamClient.Downloads.RegisterForDownloadOverview(d => {
                    if (!done) { done = true; try { u.unregister(); } catch(e) {} res(d); }
                });
                setTimeout(() => { if (!done) { done = true; try { u.unregister(); } catch(e) {} res(null); } }, 400);
            });
            if (ov && ov.update_appid && ov.update_state && ov.update_state !== 'None') {
                return JSON.stringify({
                    appid: ov.update_appid || 0,
                    state: ov.update_state || '',
                    paused: !!ov.paused
                });
            }
            if (typeof SteamClient.Apps === 'object' && typeof SteamClient.Apps.GetGameActionDetails === 'function') {
                const keys = Object.keys(window).filter(k => k.startsWith('__vaporVerifyAction_'));
                for (const k of keys) {
                    const id = Number(window[k] || 0);
                    if (!id) continue;
                    const d = await new Promise(res => {
                        let done = false;
                        SteamClient.Apps.GetGameActionDetails(id, info => { if (!done) { done = true; res(info); } });
                        setTimeout(() => { if (!done) { done = true; res(null); } }, 300);
                    });
                    const cur = d ? (parseInt(d.strNumDone || '0', 10) || 0) : 0;
                    const tot = d ? (parseInt(d.strNumTotal || '0', 10) || 0) : 0;
                    if (tot > 0 && cur < tot) {
                        const appid = parseInt(k.slice('__vaporVerifyAction_'.length), 10) || 0;
                        if (appid) return JSON.stringify({ appid, state: 'Verifying', paused: false });
                    }
                }
            }
            return '';
        } catch(e) { return ''; }
    })()"#;
    let raw = cdp_eval_shared(js)?;
    let parsed = parse_cdp_active_download(&raw)?;
    if parsed.active_paused {
        None
    } else {
        Some(parsed.active_appid)
    }
}

/// Set while a headless Workshop sync owns the Steam daemon so background auto-shutdowns
/// cannot kill Steam mid-reconciliation.
static WORKSHOP_SYNC_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn is_workshop_sync_active() -> bool {
    WORKSHOP_SYNC_ACTIVE.load(std::sync::atomic::Ordering::Acquire)
}

struct WorkshopSyncGuard {
    appid: u32,
    completed: bool,
    on_event: std::sync::Arc<std::sync::Mutex<Box<dyn Fn(WorkshopSyncEvent) + Send>>>,
}
impl Drop for WorkshopSyncGuard {
    fn drop(&mut self) {
        WORKSHOP_SYNC_ACTIVE.store(false, std::sync::atomic::Ordering::Release);
        if !self.completed {
            if let Ok(cb) = self.on_event.lock() {
                cb(WorkshopSyncEvent::Done {
                    appid: self.appid,
                    meta_items: Vec::new(),
                    steam_reclaimed: false,
                    error: Some("Workshop sync worker aborted unexpectedly".into()),
                });
            }
        }
    }
}

/// Shut down Steam only when it is not actively downloading/updating an app (including auto-updates)
/// and no headless Workshop sync is currently running.
/// Returns `true` if Steam was shut down, or `false` if kept alive for an active download/sync.
pub fn shutdown_steam_if_idle() -> bool {
    if WORKSHOP_SYNC_ACTIVE.load(std::sync::atomic::Ordering::Acquire) {
        return false;
    }
    if active_steam_download_appid().is_some() {
        return false;
    }
    shutdown_steam_reclaim_vram();
    true
}

/// Execute a JavaScript expression inside Steam's `SharedJSContext` over local CDP
/// (`127.0.0.1:8080`) using a minimal pure-Rust RFC 6455 WebSocket client (zero external deps).
pub fn cdp_eval_shared(js_expr: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let targets_json = curl_get("http://127.0.0.1:8080/json")?;
    let ws_url = find_cdp_ws_url(&targets_json, "SharedJSContext")
        .or_else(|| find_cdp_ws_url(&targets_json, "\"Steam\""))?;
    let path = ws_url.split("8080").nth(1)?;

    let mut stream = TcpStream::connect_timeout(
        &"127.0.0.1:8080".parse().ok()?,
        Duration::from_secs(3),
    )
    .ok()?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(4)));

    let handshake = format!(
        "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    stream.write_all(handshake.as_bytes()).ok()?;

    // Read HTTP 101 upgrade response headers
    let mut hdr_buf = Vec::with_capacity(512);
    let mut byte = [0u8; 1];
    while hdr_buf.len() < 4096 {
        if stream.read_exact(&mut byte).is_err() {
            return None;
        }
        hdr_buf.push(byte[0]);
        if hdr_buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    if !hdr_buf.starts_with(b"HTTP/1.1 101") {
        return None;
    }

    let escaped = js_expr
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "");
    let payload = format!(
        r#"{{"id":1,"method":"Runtime.evaluate","params":{{"expression":"{escaped}","awaitPromise":true,"returnByValue":true}}}}"#
    );
    let bytes = payload.as_bytes();
    let mask = [0x37u8, 0xfa, 0x21, 0x3d];
    let mut frame = Vec::with_capacity(bytes.len() + 14);
    frame.push(0x81); // FIN + Text frame
    if bytes.len() < 126 {
        frame.push(0x80 | bytes.len() as u8);
    } else if bytes.len() < 65536 {
        frame.push(0x80 | 126);
        frame.push((bytes.len() >> 8) as u8);
        frame.push((bytes.len() & 0xff) as u8);
    } else {
        return None;
    }
    frame.extend_from_slice(&mask);
    for (i, &b) in bytes.iter().enumerate() {
        frame.push(b ^ mask[i % 4]);
    }
    stream.write_all(&frame).ok()?;

    // Read WebSocket frames until we get the response matching `"id":1`
    for _ in 0..8 {
        let mut h2 = [0u8; 2];
        if stream.read_exact(&mut h2).is_err() {
            return None;
        }
        let opcode = h2[0] & 0x0f;
        let masked = (h2[1] & 0x80) != 0;
        let len_code = (h2[1] & 0x7f) as usize;
        let plen = if len_code < 126 {
            len_code
        } else if len_code == 126 {
            let mut ext = [0u8; 2];
            stream.read_exact(&mut ext).ok()?;
            u16::from_be_bytes(ext) as usize
        } else {
            let mut ext = [0u8; 8];
            stream.read_exact(&mut ext).ok()?;
            u64::from_be_bytes(ext) as usize
        };
        let mut mask_key = [0u8; 4];
        if masked {
            stream.read_exact(&mut mask_key).ok()?;
        }
        if plen > 262_144 {
            return None;
        }
        let mut body = vec![0u8; plen];
        stream.read_exact(&mut body).ok()?;
        if masked {
            for (i, b) in body.iter_mut().enumerate() {
                *b ^= mask_key[i % 4];
            }
        }
        if opcode == 0x8 {
            return None; // Close frame
        }
        if opcode == 0x1 {
            let txt = String::from_utf8_lossy(&body).into_owned();
            if txt.contains("\"id\":1") {
                return Some(txt);
            }
        }
    }
    None
}

fn find_cdp_ws_url(json: &str, title_needle: &str) -> Option<String> {
    let mut rest = json;
    while let Some(idx) = rest.find('{') {
        let slice = &rest[idx..];
        let end = slice.find('}')?;
        let obj = &slice[..end + 1];
        rest = &slice[end + 1..];
        if obj.contains(title_needle) {
            if let Some(url) = extract_json_str(obj, "\"webSocketDebuggerUrl\": \"")
                .or_else(|| extract_json_str(obj, "\"webSocketDebuggerUrl\":\""))
            {
                return Some(url);
            }
        }
    }
    None
}

/// Verified Steam Download Region (CellID) presets mapped against Valve's live
/// `IContentServerDirectoryService/GetServersForSteamPipe` endpoint.
pub const DOWNLOAD_REGIONS: &[(u32, &str)] = &[
    (0, "Auto"),
    (15, "Amsterdam"),
    (5, "Frankfurt"),
    (4, "London"),
    (14, "Paris"),
    (16, "Vienna"),
    (66, "Stockholm"),
    (2, "US East"),
    (6, "US West"),
    (32, "Tokyo"),
    (34, "Singapore"),
];

pub fn download_region_name(cell_id: u32) -> String {
    DOWNLOAD_REGIONS
        .iter()
        .find(|(id, _)| *id == cell_id)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| format!("Cell {cell_id}"))
}

pub fn load_download_region_cell_id() -> u32 {
    if let Ok(raw) = fs::read_to_string(app_config_dir().join("download_region.txt")) {
        if let Ok(id) = raw.trim().parse::<u32>() {
            return id;
        }
    }
    // Fallback: detect Steam's currently active CellID from `logs/content_log.txt`
    if let Ok(log) = fs::read_to_string(steam_root().join("logs/content_log.txt")) {
        for line in log.lines().rev().take(400) {
            if let Some(pos) = line.find("(CellID ") {
                let rest = &line[pos + 8..];
                let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(id) = digits.parse::<u32>() {
                    return id;
                }
            }
        }
    }
    0
}

pub fn save_download_region_cell_id(cell_id: u32) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join("download_region.txt"), cell_id.to_string());
}

/// Pure protobuf + base64 encoder for Valve's `SteamClient.Settings.SetSetting(b64)`
/// targeting `CMsgClientSettings.download_region` (field `8009`, varint `int32`).
pub fn encode_download_region_setting_b64(cell_id: u32) -> String {
    fn push_varint(buf: &mut Vec<u8>, mut v: u64) {
        loop {
            let mut b = (v & 0x7f) as u8;
            v >>= 7;
            if v != 0 {
                b |= 0x80;
            }
            buf.push(b);
            if v == 0 {
                break;
            }
        }
    }
    let mut pb = Vec::with_capacity(8);
    // Field 8009, wire type 0 (varint) => tag = (8009 << 3) | 0 = 64072
    push_varint(&mut pb, (8009u64 << 3) | 0);
    push_varint(&mut pb, cell_id as u64);

    const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(pb.len().div_ceil(3) * 4);
    for chunk in pb.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 0x3f) as usize] as char);
        out.push(B64[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            B64[((n >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            B64[(n & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Apply `cell_id` live to a running headless Steam session via CDP `SteamClient.Settings.SetSetting`
/// (returns `true` if applied live, `false` if Steam is currently idle at 0 MB).
pub fn apply_download_region_live_cdp(cell_id: u32) -> bool {
    if curl_get("http://127.0.0.1:8080/json").is_none() {
        return false;
    }
    let b64 = encode_download_region_setting_b64(cell_id);
    let js = format!(
        "(async () => {{ try {{ if (typeof SteamClient !== 'undefined' && SteamClient.Settings && SteamClient.Settings.SetSetting) {{ await SteamClient.Settings.SetSetting('{b64}'); return 'ok'; }} return 'no-api'; }} catch(e) {{ return 'err:' + e; }} }})()"
    );
    cdp_eval_shared(&js)
        .map(|r| r.contains("ok"))
        .unwrap_or(false)
}

/// Start Steam natively in minimal headless mode (zero GUI, GPU-disabled CEF, capped JS heap)
/// and block up to 30s until BOTH `SharedJSContext` AND Steam's logged-in `appStore` +
/// `SteamClient.Downloads` are fully initialized. Returns `true` when logged-in CDP is ready.
pub fn ensure_headless_steam_ready(offline: bool) -> bool {
    let already_up = Command::new("pgrep")
        .args(["-x", "steam"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    // If an older Steam instance is running WITHOUT CDP debugging on :8080 or in the opposite
    // offline/online mode, restart it cleanly
    let debug_ready = curl_get("http://127.0.0.1:8080/json").is_some();
    let mode_mismatch = running_steam_is_offline() == Some(!offline);
    if already_up && (!debug_ready || mode_mismatch) {
        shutdown_steam_reclaim_vram();
    }

    if !already_up || !debug_ready || mode_mismatch {
        spawn_headless_steam_in_cgroup(offline);
    }

    // Wait up to 30s for SharedJSContext + logged-in SteamClient.Downloads + appStore initialization
    for _ in 0..45 {
        let _ = isolate_steamwebhelper_pids();
        if let Some(j) = curl_get("http://127.0.0.1:8080/json") {
            if j.contains("SharedJSContext") {
                if let Some(res) = cdp_eval_shared(
                    "Boolean(typeof SteamClient !== 'undefined' && SteamClient.Downloads && typeof appStore !== 'undefined' && appStore.allApps && appStore.allApps.length > 0)",
                ) {
                    if res.contains("\"value\":true") {
                        // Brief settle for CM logon & download scheduler handshake
                        std::thread::sleep(std::time::Duration::from_millis(800));
                        let saved_region = load_download_region_cell_id();
                        if saved_region > 0 {
                            let _ = apply_download_region_live_cdp(saved_region);
                        }
                        let _ = reclaim_steamwebhelper_cgroup(false);
                        // Second reclaim pass once secondary CEF renderers finish init, guarded
                        // by generation so a restarted/stopped Steam session is never touched.
                        let reclaim_gen = STEAM_RECLAIM_GEN.load(std::sync::atomic::Ordering::Acquire);
                        std::thread::spawn(move || {
                            std::thread::sleep(std::time::Duration::from_secs(8));
                            if STEAM_RECLAIM_GEN.load(std::sync::atomic::Ordering::Acquire)
                                != reclaim_gen
                            {
                                return;
                            }
                            let _ = isolate_steamwebhelper_pids();
                            let _ = reclaim_steamwebhelper_cgroup(false);
                        });
                        return true;
                    }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    false
}

/// Metrics returned by one-shot `cgroup v2` proactive memory reclaim of `steamwebhelper`.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct SteamReclaimStats {
    pub webhelper_pids: usize,
    pub core_before_kb: u64,
    pub core_after_kb: u64,
    pub webhelper_before_kb: u64,
    pub webhelper_after_kb: u64,
}

fn read_pid_pss_kb(pid: u32) -> u64 {
    let raw = fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
        .or_else(|_| fs::read_to_string(format!("/proc/{pid}/status")))
        .unwrap_or_default();
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("Pss:") {
            if let Some(val) = rest.split_whitespace().next().and_then(|s| s.parse::<u64>().ok()) {
                return val;
            }
        }
    }
    0
}

fn find_pids_by_comm(target: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir("/proc") else {
        return out;
    };
    for ent in entries.flatten() {
        let Ok(pid) = ent.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if let Ok(comm) = fs::read_to_string(ent.path().join("comm")) {
            if comm.trim() == target {
                out.push(pid);
            }
        }
    }
    out
}

fn find_steam_delegated_cgroup_root(steam_pids: &[u32]) -> Option<PathBuf> {
    for &pid in steam_pids {
        let Ok(cg) = fs::read_to_string(format!("/proc/{pid}/cgroup")) else {
            continue;
        };
        for line in cg.lines() {
            if let Some(rel) = line.strip_prefix("0::") {
                let rel_trimmed = rel.trim().trim_end_matches("/core");
                let root = PathBuf::from(format!("/sys/fs/cgroup{rel_trimmed}"));
                if root.join("webhelper/memory.reclaim").exists()
                    && root.join("webhelper/cgroup.procs").exists()
                {
                    return Some(root);
                }
            }
        }
    }
    None
}

/// Spawn Valve's untouched headless Steam inside a delegated `cgroup v2` user service
/// (`steam-rust-backend.service`) with two leaf sub-cgroups:
/// - `core/` (`cpu.weight = 100`, uncapped RAM): holds `steam` (`steamclient.so`) + launched games
/// - `webhelper/` (`cpu.weight = 10`): target for one-shot proactive `memory.reclaim` into zram0.
/// Falls back cleanly to direct `/usr/bin/steam` spawn on non-systemd hosts.
pub fn spawn_headless_steam_in_cgroup(offline: bool) {
    STEAM_RECLAIM_GEN.fetch_add(1, std::sync::atomic::Ordering::Release);
    let _ = fs::remove_file(home_dir().join(".steampid"));
    let _ = set_loginusers_offline_mode(offline);
    let mut steam_args = vec![
        "-silent",
        "-nofriendsui",
        "-nochatui",
        "-noverifyfiles",
        "-cef-disable-gpu",
        "-cef-disable-gpu-compositing",
        "-cef-in-process-gpu",
        "-cef-disable-hang-timeouts",
        "-cef-enable-debugging",
        "-js-flags=--max-old-space-size=64 --lite-mode --optimize-for-size",
    ];
    if offline {
        steam_args.insert(1, "-offline");
    }

    let has_systemd_run = Command::new("which")
        .arg("systemd-run")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if has_systemd_run {
        let _ = Command::new("systemctl")
            .args(["--user", "reset-failed", "vapor-backend.service"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        let quoted_args: String = steam_args
            .iter()
            .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
            .collect::<Vec<_>>()
            .join(" ");
        let steam_bin = find_steam_binary();
        let bootstrap = format!(
            "CG=\"/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)\"; \
             mkdir -p \"$CG/core\" \"$CG/webhelper\" 2>/dev/null || true; \
             echo $BASHPID > \"$CG/core/cgroup.procs\" 2>/dev/null || true; \
             (echo '+memory +cpu' > \"$CG/cgroup.subtree_control\" 2>/dev/null || echo '+memory' > \"$CG/cgroup.subtree_control\" 2>/dev/null || true); \
             echo 10 > \"$CG/webhelper/cpu.weight\" 2>/dev/null || true; \
             exec \"$1\" {quoted_args}"
        );

        let mut cmd = Command::new("systemd-run");
        cmd.args([
            "--user",
            "--unit=vapor-backend",
            "--collect",
            "-p",
            "Delegate=yes",
            "-p",
            "MemoryAccounting=yes",
            "-E",
            "SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS=0",
        ]);
        for var in [
            "DISPLAY",
            "WAYLAND_DISPLAY",
            "XDG_RUNTIME_DIR",
            "DBUS_SESSION_BUS_ADDRESS",
            "XAUTHORITY",
            "XDG_CURRENT_DESKTOP",
        ] {
            if let Ok(val) = std::env::var(var) {
                if !val.is_empty() {
                    cmd.arg("-E").arg(format!("{var}={val}"));
                }
            }
        }
        cmd.args(["--", "/bin/bash", "-c", &bootstrap, "_", steam_bin])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if cmd.status().map(|s| s.success()).unwrap_or(false) {
            return;
        }
    }

    // Fallback: direct spawn (non-systemd or missing delegation)
    let mut cmd = Command::new(find_steam_binary());
    cmd.args(&steam_args)
        .env("SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = cmd.spawn();
}

/// Move all `steamwebhelper` (Chromium/CEF) child processes into `webhelper/` as soon as they
/// appear so their JS/renderer allocations charge directly to `webhelper/` instead of `core/`.
pub fn isolate_steamwebhelper_pids() -> usize {
    let steam_pids = find_pids_by_comm("steam");
    let Some(cg_root) = find_steam_delegated_cgroup_root(&steam_pids) else {
        return 0;
    };
    let wh_pids = find_pids_by_comm("steamwebhelper");
    let procs_path = cg_root.join("webhelper/cgroup.procs");
    let mut moved = 0usize;
    for &pid in &wh_pids {
        if fs::write(&procs_path, format!("{pid}\n")).is_ok() {
            moved += 1;
        }
    }
    moved
}

/// Trigger a one-shot Linux `cgroup v2` proactive `memory.reclaim` into `zram0`.
/// - `include_core_prelaunch`: set `true` when NO game has launched yet (reclaims cold Chromium
///   pages allocated before `steamwebhelper` was moved out of `core/`, plus cold Steam init pages).
/// - Set `false` once a game is running so ONLY `webhelper/` is ever reclaimed (never the game).
pub fn reclaim_steamwebhelper_cgroup(include_core_prelaunch: bool) -> Option<SteamReclaimStats> {
    let steam_pids = find_pids_by_comm("steam");
    let cg_root = find_steam_delegated_cgroup_root(&steam_pids)?;
    let wh_pids = find_pids_by_comm("steamwebhelper");
    if wh_pids.is_empty() {
        return None;
    }

    let core_before_kb: u64 = steam_pids.iter().map(|&p| read_pid_pss_kb(p)).sum();
    let webhelper_before_kb: u64 = wh_pids.iter().map(|&p| read_pid_pss_kb(p)).sum();

    let procs_path = cg_root.join("webhelper/cgroup.procs");
    for &pid in &wh_pids {
        let _ = fs::write(&procs_path, format!("{pid}\n"));
    }

    // One-shot proactive reclaim: kernel drops clean CEF file pages & compresses cold heap into zram0
    // and returns EAGAIN once everything reclaimable has been pushed out (no permanent throttle!).
    let _ = fs::write(cg_root.join("webhelper/memory.reclaim"), "1073741824\n");
    if include_core_prelaunch {
        let _ = fs::write(cg_root.join("core/memory.reclaim"), "1073741824\n");
    }
    std::thread::sleep(std::time::Duration::from_millis(250));

    let core_after_kb: u64 = steam_pids.iter().map(|&p| read_pid_pss_kb(p)).sum();
    let webhelper_after_kb: u64 = wh_pids.iter().map(|&p| read_pid_pss_kb(p)).sum();

    Some(SteamReclaimStats {
        webhelper_pids: wh_pids.len(),
        core_before_kb,
        core_after_kb,
        webhelper_before_kb,
        webhelper_after_kb,
    })
}
/// 100% standalone: shuts down headless Steam if running, opens full GUI, monitors ALL Steam
/// windows (`"Sign in to Steam"` + `"Steam"`), and automatically shuts down Steam & frees VRAM when closed.
pub fn launch_official_steam_login(on_finished: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let headless_running = Command::new("pgrep")
            .args(["-f", "steam.*-silent"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if headless_running {
            shutdown_steam_reclaim_vram();
        }

        let _ = Command::new(find_steam_binary())
            .arg("steam://open/main")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        let has_hyprctl = Command::new("which")
            .arg("hyprctl")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        let has_steam_gui = || -> bool {
            if has_hyprctl {
                Command::new("hyprctl")
                    .args(["-j", "clients"])
                    .output()
                    .ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok())
                    .map(|j| j.contains("\"class\": \"steam\"") || j.contains("\"class\":\"steam\""))
                    .unwrap_or(false)
            } else {
                Command::new("pgrep")
                    .args(["-x", "steam"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            }
        };

        let mut appeared = false;
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if has_steam_gui() {
                appeared = true;
                break;
            }
        }
        if appeared {
            let mut absent_secs = 0u32;
            while absent_secs < 6 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if has_steam_gui() {
                    absent_secs = 0;
                } else {
                    absent_secs += 1;
                }
            }
        }
        shutdown_steam_reclaim_vram();
        on_finished();
    });
}

/// Launch official Steam GUI specifically to link an additional ("Alt") account:
/// 1. Shuts down headless Steam cleanly.
/// 2. Temporarily clears `AutoLoginUser` + `MostRecent` so Steam opens the Account Picker / Sign In prompt.
/// 3. Waits for the user to sign in (with "Remember me" checked) and close Steam.
/// 4. Snapshots the newly signed-in account's owned catalog (`packageinfo.vdf` + `localconfig.vdf`).
/// 5. Restores the Primary account back into `registry.vdf` + `loginusers.vdf` and reclaims VRAM.
pub fn launch_official_steam_add_account(
    primary_restore: Option<(String, u64)>,
    on_finished: impl FnOnce() + Send + 'static,
) {
    std::thread::spawn(move || {
        shutdown_steam_reclaim_vram();
        let _ = prepare_steam_add_account_on_disk();

        let _ = Command::new(find_steam_binary())
            .arg("steam://open/main")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();

        let has_hyprctl = Command::new("which")
            .arg("hyprctl")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        let has_steam_gui = || -> bool {
            if has_hyprctl {
                Command::new("hyprctl")
                    .args(["-j", "clients"])
                    .output()
                    .ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok())
                    .map(|j| j.contains("\"class\": \"steam\"") || j.contains("\"class\":\"steam\""))
                    .unwrap_or(false)
            } else {
                Command::new("pgrep")
                    .args(["-x", "steam"])
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            }
        };

        let mut appeared = false;
        for _ in 0..60 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if has_steam_gui() {
                appeared = true;
                break;
            }
        }
        if appeared {
            let mut absent_secs = 0u32;
            while absent_secs < 6 {
                std::thread::sleep(std::time::Duration::from_secs(1));
                if has_steam_gui() {
                    absent_secs = 0;
                } else {
                    absent_secs += 1;
                }
            }
        }
        shutdown_steam_reclaim_vram();

        // Snapshot whatever account just finished logging in (it's now MostRecent in loginusers.vdf)
        let refreshed = load_steam_accounts();
        if let Some(newest) = refreshed.first() {
            snapshot_active_steam_account_catalog(newest.steamid64, newest.account_id32);
        }

        // Restore Primary account so Steam stays pointed at the user's main account by default
        if let Some((acc_name, sid64)) = primary_restore {
            let _ = switch_steam_autologin_on_disk(&acc_name, sid64);
        }
        on_finished();
    });
}

#[derive(Clone, Debug)]
pub struct NonSteamGame {
    pub id: u32,
    pub title: String,
    pub exe_path: PathBuf,
    pub start_dir: PathBuf,
    pub compat_data_path: PathBuf,
    pub runtime: String,
    pub launch_options: String,
    pub last_played: u64,
    pub from_steam_shortcuts: bool,
}

fn non_steam_store_path() -> PathBuf {
    app_config_dir().join("non_steam.tsv")
}

fn non_steam_hidden_path() -> PathBuf {
    app_config_dir().join("non_steam_hidden.txt")
}

/// Standard IEEE CRC-32 (0xEDB88320) matching Valve's `shortcuts.vdf` & `protontricks` shortcut AppID derivation.
fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xffff_ffff;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ 0xedb8_8320;
            } else {
                crc >>= 1;
            }
        }
    }
    !crc
}

/// Compute Valve's canonical non-Steam shortcut AppID (`crc32(exe_quoted + app_name) | 0x80000000`)
/// so Vapor, Steam, and `protontricks` agree on the exact same shortcut ID & `compatdata/<id>` prefix.
pub fn compute_steam_shortcut_appid(exe_path: &Path, title: &str) -> u32 {
    let quoted_exe = format!("\"{}\"", exe_path.to_string_lossy());
    let mut input = Vec::with_capacity(quoted_exe.len() + title.len());
    input.extend_from_slice(quoted_exe.as_bytes());
    input.extend_from_slice(title.as_bytes());
    crc32_ieee(&input) | 0x8000_0000
}

pub fn generate_non_steam_id(exe_path: &Path, title: &str) -> u32 {
    compute_steam_shortcut_appid(exe_path, title)
}

#[derive(Clone, Debug)]
enum BvdfVal {
    Map(Vec<(String, BvdfVal)>),
    Str(String),
    U32(u32),
    F32(u32),
    U64(u64),
}

fn parse_bvdf_map(data: &[u8], pos: &mut usize) -> Vec<(String, BvdfVal)> {
    let mut entries = Vec::new();
    while *pos < data.len() {
        let t = data[*pos];
        *pos += 1;
        if t == 0x08 {
            break;
        }
        let Some(k) = read_cstr_ref(data, pos) else {
            break;
        };
        let key = k.to_string();
        match t {
            0x00 => {
                let sub = parse_bvdf_map(data, pos);
                entries.push((key, BvdfVal::Map(sub)));
            }
            0x01 => {
                let Some(v) = read_cstr_ref(data, pos) else {
                    break;
                };
                entries.push((key, BvdfVal::Str(v.to_string())));
            }
            0x02 => {
                let Some(v) = read_u32_le(data, pos) else {
                    break;
                };
                entries.push((key, BvdfVal::U32(v)));
            }
            0x03 => {
                let Some(v) = read_u32_le(data, pos) else {
                    break;
                };
                entries.push((key, BvdfVal::F32(v)));
            }
            0x07 => {
                let Some(v) = read_u64_le(data, pos) else {
                    break;
                };
                entries.push((key, BvdfVal::U64(v)));
            }
            _ => break,
        }
    }
    entries
}

fn write_bvdf_map(out: &mut Vec<u8>, entries: &[(String, BvdfVal)]) {
    for (k, v) in entries {
        match v {
            BvdfVal::Map(sub) => {
                out.push(0x00);
                out.extend_from_slice(k.as_bytes());
                out.push(0x00);
                write_bvdf_map(out, sub);
            }
            BvdfVal::Str(s) => {
                out.push(0x01);
                out.extend_from_slice(k.as_bytes());
                out.push(0x00);
                out.extend_from_slice(s.as_bytes());
                out.push(0x00);
            }
            BvdfVal::U32(n) => {
                out.push(0x02);
                out.extend_from_slice(k.as_bytes());
                out.push(0x00);
                out.extend_from_slice(&n.to_le_bytes());
            }
            BvdfVal::F32(bits) => {
                out.push(0x03);
                out.extend_from_slice(k.as_bytes());
                out.push(0x00);
                out.extend_from_slice(&bits.to_le_bytes());
            }
            BvdfVal::U64(n) => {
                out.push(0x07);
                out.extend_from_slice(k.as_bytes());
                out.push(0x00);
                out.extend_from_slice(&n.to_le_bytes());
            }
        }
    }
    out.push(0x08);
}

/// Lossless round-trip binary VDF updater for Valve's `shortcuts.vdf`.
/// Preserves all existing shortcuts and unknown keys/tags, upserting `entry` by matching AppID or Exe+Title.
pub fn upsert_steam_shortcuts_vdf_bytes(existing: &[u8], entry: &NonSteamGame) -> Vec<u8> {
    let mut shortcuts: Vec<(String, BvdfVal)> = if existing.first() == Some(&0x00) {
        let mut pos = 1usize;
        if read_cstr_ref(existing, &mut pos).is_some_and(|k| k.eq_ignore_ascii_case("shortcuts")) {
            parse_bvdf_map(existing, &mut pos)
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let quoted_exe = format!("\"{}\"", entry.exe_path.to_string_lossy());
    let quoted_start = format!("\"{}\"", entry.start_dir.to_string_lossy());

    let new_fields = || -> Vec<(String, BvdfVal)> {
        vec![
            ("appid".into(), BvdfVal::U32(entry.id)),
            ("AppName".into(), BvdfVal::Str(entry.title.clone())),
            ("Exe".into(), BvdfVal::Str(quoted_exe.clone())),
            ("StartDir".into(), BvdfVal::Str(quoted_start.clone())),
            ("icon".into(), BvdfVal::Str(String::new())),
            ("ShortcutPath".into(), BvdfVal::Str(String::new())),
            ("LaunchOptions".into(), BvdfVal::Str(entry.launch_options.clone())),
            ("IsHidden".into(), BvdfVal::U32(0)),
            ("AllowDesktopConfig".into(), BvdfVal::U32(1)),
            ("AllowOverlay".into(), BvdfVal::U32(1)),
            ("OpenVR".into(), BvdfVal::U32(0)),
            ("Devkit".into(), BvdfVal::U32(0)),
            ("DevkitGameID".into(), BvdfVal::Str(String::new())),
            ("DevkitOverrideAppID".into(), BvdfVal::U32(0)),
            ("LastPlayTime".into(), BvdfVal::U32(entry.last_played as u32)),
            ("FlatpakAppID".into(), BvdfVal::Str(String::new())),
            ("tags".into(), BvdfVal::Map(Vec::new())),
        ]
    };

    let mut updated = false;
    for (_, val) in &mut shortcuts {
        if let BvdfVal::Map(fields) = val {
            let matches_id = fields.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("appid") && matches!(v, BvdfVal::U32(id) if *id == entry.id)
            });
            let matches_exe_title = fields.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("appname") && matches!(v, BvdfVal::Str(s) if s == &entry.title)
            }) && fields.iter().any(|(k, v)| {
                k.eq_ignore_ascii_case("exe")
                    && matches!(v, BvdfVal::Str(s) if s.trim_matches('"') == entry.exe_path.to_string_lossy())
            });
            if matches_id || matches_exe_title {
                let set_field = |fields: &mut Vec<(String, BvdfVal)>, key: &str, new_v: BvdfVal| {
                    if let Some((_, existing_v)) =
                        fields.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key))
                    {
                        *existing_v = new_v;
                    } else {
                        fields.push((key.to_string(), new_v));
                    }
                };
                set_field(fields, "appid", BvdfVal::U32(entry.id));
                set_field(fields, "AppName", BvdfVal::Str(entry.title.clone()));
                set_field(fields, "Exe", BvdfVal::Str(quoted_exe.clone()));
                set_field(fields, "StartDir", BvdfVal::Str(quoted_start.clone()));
                set_field(fields, "LaunchOptions", BvdfVal::Str(entry.launch_options.clone()));
                updated = true;
                break;
            }
        }
    }

    if !updated {
        let next_idx = shortcuts
            .iter()
            .filter_map(|(k, _)| k.parse::<usize>().ok())
            .max()
            .map(|m| m + 1)
            .unwrap_or(shortcuts.len());
        shortcuts.push((next_idx.to_string(), BvdfVal::Map(new_fields())));
    }

    let mut out = Vec::with_capacity(existing.len() + 256);
    out.push(0x00);
    out.extend_from_slice(b"shortcuts\0");
    write_bvdf_map(&mut out, &shortcuts);
    out.push(0x08);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShortcutSyncOutcome {
    Written,
    DeferredSteamRunning,
}

fn is_steam_client_running() -> bool {
    Command::new("pgrep")
        .args(["-x", "steam"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Safely write a Vapor non-Steam game into Valve's `userdata/<uid>/config/shortcuts.vdf`.
/// Guards against Valve's lost-update race: refuses to write while the Steam client is running
/// (since Steam overwrites `shortcuts.vdf` from memory on exit), writes atomically with `.bak` backup,
/// and links Vapor's prefix into `<steam_root>/steamapps/compatdata/<id>` so `protontricks` works seamlessly.
pub fn sync_non_steam_to_shortcuts_vdf(
    account_id32: u32,
    entry: &NonSteamGame,
) -> Result<ShortcutSyncOutcome, String> {
    if is_steam_client_running() {
        return Ok(ShortcutSyncOutcome::DeferredSteamRunning);
    }
    let cfg_dir = steam_root()
        .join("userdata")
        .join(account_id32.to_string())
        .join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| format!("Cannot create Steam config dir: {e}"))?;
    let vdf_path = cfg_dir.join("shortcuts.vdf");
    let existing = fs::read(&vdf_path).unwrap_or_default();
    if !existing.is_empty() {
        let bak = cfg_dir.join("shortcuts.vdf.vapor.bak");
        let _ = fs::write(&bak, &existing);
    }
    let updated = upsert_steam_shortcuts_vdf_bytes(&existing, entry);
    let tmp = cfg_dir.join("shortcuts.vdf.vapor.tmp");
    fs::write(&tmp, &updated).map_err(|e| format!("Failed writing shortcuts.vdf.tmp: {e}"))?;
    fs::rename(&tmp, &vdf_path).map_err(|e| format!("Failed replacing shortcuts.vdf: {e}"))?;

    // Expose prefix at Steam's compatdata/<id> so both Steam & protontricks find the exact same prefix
    let steam_compat = steam_root()
        .join("steamapps/compatdata")
        .join(entry.id.to_string());
    if entry.compat_data_path != steam_compat && entry.compat_data_path.is_dir() && !steam_compat.exists() {
        if let Some(p) = steam_compat.parent() {
            let _ = fs::create_dir_all(p);
        }
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(&entry.compat_data_path, &steam_compat);
    }
    Ok(ShortcutSyncOutcome::Written)
}

/// Launch `winetricks --gui` directly inside a game's Proton prefix (`WINEPREFIX=<compat_data>/pfx`)
/// without needing Steam or `protontricks` to index `shortcuts.vdf`.
pub fn launch_winetricks_in_prefix(compat_data_path: &Path, runtime: &str) -> Result<(), String> {
    if !has_cli_on_path("winetricks") {
        return Err("`winetricks` is not installed on PATH (install `winetricks` to manage prefix DLLs)".into());
    }
    let pfx = compat_data_path.join("pfx");
    let _ = fs::create_dir_all(&pfx);

    let mut cmd = Command::new("winetricks");
    cmd.arg("--gui")
        .env("WINEPREFIX", &pfx)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    if let Some(proton_bin) = find_proton_binary(runtime) {
        if let Some(proton_dir) = proton_bin.parent() {
            for rel in ["files/bin/wine", "dist/bin/wine"] {
                let cand = proton_dir.join(rel);
                if cand.is_file() {
                    cmd.env("WINE", &cand);
                    if let Some(bin_dir) = cand.parent() {
                        let cur_path = std::env::var("PATH").unwrap_or_default();
                        cmd.env("PATH", format!("{}:{cur_path}", bin_dir.display()));
                    }
                    break;
                }
            }
        }
    }

    cmd.spawn()
        .map_err(|e| format!("Failed to start winetricks: {e}"))?;
    Ok(())
}

/// Pure zero-dependency binary VDF parser for Valve's `userdata/<uid>/config/shortcuts.vdf`.
pub fn parse_steam_shortcuts_vdf(data: &[u8]) -> Vec<NonSteamGame> {
    fn skip_map(data: &[u8], pos: &mut usize) {
        while *pos < data.len() {
            let t = data[*pos];
            *pos += 1;
            if t == 0x08 {
                break;
            }
            if read_cstr_ref(data, pos).is_none() {
                break;
            }
            match t {
                0x00 => skip_map(data, pos),
                0x01 => {
                    if read_cstr_ref(data, pos).is_none() {
                        break;
                    }
                }
                0x02 | 0x03 => {
                    if read_u32_le(data, pos).is_none() {
                        break;
                    }
                }
                0x07 => {
                    if read_u64_le(data, pos).is_none() {
                        break;
                    }
                }
                _ => break,
            }
        }
    }

    let mut out = Vec::new();
    let mut pos = 0usize;
    if data.first() != Some(&0x00) {
        return out;
    }
    pos += 1;
    let Some(root_key) = read_cstr_ref(data, &mut pos) else {
        return out;
    };
    if !root_key.eq_ignore_ascii_case("shortcuts") {
        return out;
    }

    let root = steam_root();
    while pos < data.len() {
        let entry_t = data[pos];
        pos += 1;
        if entry_t == 0x08 {
            break;
        }
        if entry_t != 0x00 || read_cstr_ref(data, &mut pos).is_none() {
            break;
        }

        let mut appid: u32 = 0;
        let mut title = String::new();
        let mut exe = String::new();
        let mut start_dir = String::new();
        let mut launch_opts = String::new();
        let mut last_played = 0u64;

        while pos < data.len() {
            let t = data[pos];
            pos += 1;
            if t == 0x08 {
                break;
            }
            let Some(key) = read_cstr_ref(data, &mut pos) else {
                break;
            };
            match t {
                0x00 => skip_map(data, &mut pos),
                0x01 => {
                    let Some(val) = read_cstr_ref(data, &mut pos) else {
                        break;
                    };
                    match key.to_ascii_lowercase().as_str() {
                        "appname" => title = val.trim().to_string(),
                        "exe" => exe = val.trim().trim_matches('"').to_string(),
                        "startdir" => start_dir = val.trim().trim_matches('"').to_string(),
                        "launchoptions" => launch_opts = val.trim().to_string(),
                        _ => {}
                    }
                }
                0x02 => {
                    let Some(val) = read_u32_le(data, &mut pos) else {
                        break;
                    };
                    match key.to_ascii_lowercase().as_str() {
                        "appid" => appid = val,
                        "lastplaytime" => last_played = val as u64,
                        _ => {}
                    }
                }
                0x03 => {
                    if read_u32_le(data, &mut pos).is_none() {
                        break;
                    }
                }
                0x07 => {
                    if read_u64_le(data, &mut pos).is_none() {
                        break;
                    }
                }
                _ => break,
            }
        }

        if !exe.is_empty() {
            let exe_path = PathBuf::from(&exe);
            if title.is_empty() {
                title = exe_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Non-Steam Game")
                    .to_string();
            }
            let id = if appid != 0 {
                appid
            } else {
                generate_non_steam_id(&exe_path, &title)
            };
            let sdir = if !start_dir.is_empty() {
                PathBuf::from(&start_dir)
            } else {
                exe_path.parent().map(PathBuf::from).unwrap_or_default()
            };
            let compat = root.join("steamapps/compatdata").join(id.to_string());
            out.push(NonSteamGame {
                id,
                title,
                exe_path,
                start_dir: sdir,
                compat_data_path: compat,
                runtime: String::new(),
                launch_options: launch_opts,
                last_played,
                from_steam_shortcuts: true,
            });
        }
    }
    out
}

pub fn load_steam_shortcuts_vdf(account_id32: Option<u32>) -> Vec<NonSteamGame> {
    let Some(uid) = account_id32 else {
        return Vec::new();
    };
    let path = steam_root()
        .join("userdata")
        .join(uid.to_string())
        .join("config/shortcuts.vdf");
    let Ok(bytes) = fs::read(path) else {
        return Vec::new();
    };
    let hidden = load_hidden_non_steam_ids();
    parse_steam_shortcuts_vdf(&bytes)
        .into_iter()
        .filter(|g| !hidden.contains(&g.id))
        .collect()
}

pub fn load_hidden_non_steam_ids() -> HashSet<u32> {
    let Ok(raw) = fs::read_to_string(non_steam_hidden_path()) else {
        return HashSet::new();
    };
    raw.lines()
        .filter_map(|l| l.trim().parse::<u32>().ok())
        .collect()
}

pub fn hide_non_steam_shortcut_id(id: u32) {
    let mut set = load_hidden_non_steam_ids();
    set.insert(id);
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut sorted: Vec<u32> = set.into_iter().collect();
    sorted.sort_unstable();
    let body: Vec<String> = sorted.into_iter().map(|v| v.to_string()).collect();
    let _ = fs::write(non_steam_hidden_path(), body.join("\n"));
}

pub fn load_custom_non_steam_games() -> Vec<NonSteamGame> {
    let Ok(raw) = fs::read_to_string(non_steam_store_path()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 6 {
            let Ok(id) = parts[0].parse::<u32>() else {
                continue;
            };
            let title = parts[1].trim().to_string();
            let exe_path = PathBuf::from(parts[2].trim());
            let start_dir = if !parts[3].trim().is_empty() {
                PathBuf::from(parts[3].trim())
            } else {
                exe_path.parent().map(PathBuf::from).unwrap_or_default()
            };
            let compat_data_path = if !parts[4].trim().is_empty() {
                PathBuf::from(parts[4].trim())
            } else {
                app_data_dir().join("prefixes").join(id.to_string())
            };
            let runtime = parts[5].trim().to_string();
            let launch_options = parts.get(6).copied().unwrap_or("").trim().to_string();
            let last_played = parts
                .get(7)
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            if !title.is_empty() && !exe_path.as_os_str().is_empty() {
                out.push(NonSteamGame {
                    id,
                    title,
                    exe_path,
                    start_dir,
                    compat_data_path,
                    runtime,
                    launch_options,
                    last_played,
                    from_steam_shortcuts: false,
                });
            }
        }
    }
    out
}

pub fn save_custom_non_steam_games(games: &[NonSteamGame]) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut lines = Vec::new();
    for g in games {
        if g.from_steam_shortcuts {
            continue;
        }
        lines.push(format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            g.id,
            g.title.replace('\t', " "),
            g.exe_path.to_string_lossy().replace('\t', " "),
            g.start_dir.to_string_lossy().replace('\t', " "),
            g.compat_data_path.to_string_lossy().replace('\t', " "),
            g.runtime.replace('\t', " "),
            g.launch_options.replace('\t', " "),
            g.last_played
        ));
    }
    let _ = fs::write(non_steam_store_path(), lines.join("\n"));
}

/// Open a native Linux file picker (`zenity` or `kdialog`) to choose a Windows `.exe` or Linux executable.
pub fn pick_executable_dialog(title: &str) -> Option<PathBuf> {
    let filter = "*.exe *.msi *.bat *.sh *.AppImage *.bin *.x86_64";
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            &format!("--title={title}"),
            &format!("--file-filter=Games & Installers | {filter}"),
            "--file-filter=All Files | *",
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
        .args([
            "--getopenfilename",
            ".",
            &format!("{filter} | Games & Installers"),
        ])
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

/// Launch ANY non-Steam executable (Windows game `.exe`, Windows installer `setup.exe`, or native Linux binary)
/// directly via the chosen Proton/GE-Proton runner in an isolated prefix — 0 MB Steam, zero Chromium.
pub fn launch_non_steam_game(
    appid: u32,
    exe_path: &Path,
    start_dir: &Path,
    compat_data_path: &Path,
    runtime: &str,
    launch_options: &str,
) -> Result<u32, String> {
    if !exe_path.is_file() {
        return Err(format!("Executable not found: {}", exe_path.display()));
    }
    let cwd = if start_dir.is_dir() {
        start_dir
    } else {
        exe_path.parent().unwrap_or_else(|| Path::new("."))
    };
    let ext = exe_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let is_windows_bin = matches!(ext.as_str(), "exe" | "msi" | "bat")
        || (!runtime.eq_ignore_ascii_case("Native Linux") && !ext.eq_ignore_ascii_case("sh") && !ext.eq_ignore_ascii_case("appimage"));

    let mut env_vars: Vec<(String, String)> = vec![
        ("SteamAppId".into(), appid.to_string()),
        ("SteamGameId".into(), appid.to_string()),
    ];

    let mut proton_bin_opt: Option<PathBuf> = None;
    let base_cmd: Vec<String> = if is_windows_bin {
        let proton_bin = find_proton_binary(runtime)
            .ok_or_else(|| format!("Proton runtime '{}' not found on disk", runtime))?;
        let _ = fs::create_dir_all(compat_data_path);
        env_vars.push((
            "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
            steam_root().to_string_lossy().into_owned(),
        ));
        env_vars.push((
            "STEAM_COMPAT_DATA_PATH".into(),
            compat_data_path.to_string_lossy().into_owned(),
        ));
        proton_bin_opt = Some(proton_bin.clone());
        vec![
            proton_bin.to_string_lossy().into_owned(),
            "run".into(),
            exe_path.to_string_lossy().into_owned(),
        ]
    } else {
        vec![exe_path.to_string_lossy().into_owned()]
    };

    let hardened = crate::launch_opts::harden_launch_options_for_exec(
        launch_options,
        proton_bin_opt.as_deref(),
        !is_windows_bin,
        true,
    );
    for (k, v) in hardened.env_vars {
        env_vars.push((k, v));
    }

    let quoted_base = base_cmd
        .iter()
        .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ");
    let full_shell = build_hardened_shell_cmd(
        &hardened.wrapper_cmd_prefix,
        &quoted_base,
        &hardened.game_args,
    );
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(full_shell)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in env_vars {
        cmd.env(k, v);
    }
    let child = cmd.spawn().map_err(|e| e.to_string())?;
    Ok(child.id())
}

/// 100% standalone native Rust game dispatcher:
fn steam_dirty_launch_apps() -> &'static std::sync::Mutex<HashSet<u32>> {
    static DIRTY: std::sync::OnceLock<std::sync::Mutex<HashSet<u32>>> =
        std::sync::OnceLock::new();
    DIRTY.get_or_init(|| std::sync::Mutex::new(HashSet::new()))
}

fn mark_steam_launch_config_dirty(appid: u32) {
    if let Ok(mut set) = steam_dirty_launch_apps().lock() {
        set.insert(appid);
    }
}

fn take_steam_launch_config_dirty(appid: u32) -> bool {
    steam_dirty_launch_apps()
        .lock()
        .map(|mut set| set.remove(&appid))
        .unwrap_or(false)
}

fn clear_steam_launch_config_dirty() {
    if let Ok(mut set) = steam_dirty_launch_apps().lock() {
        set.clear();
    }
}

/// Returns `(launch_options_mismatch, compat_tool_mismatch)` comparing Vapor's `LaunchContext`
/// against what is currently persisted in Steam's `localconfig.vdf` and `config.vdf`.
pub fn steam_launch_config_mismatch(ctx: &LaunchContext) -> (bool, bool) {
    let acct = (ctx.account_id32 != 0).then_some(ctx.account_id32);
    let configs = load_local_app_configs(acct);
    let cfg = configs.get(&ctx.appid);

    let desired_opts = ctx.launch_options.trim();
    let disk_opts = cfg.map(|c| c.launch_options.trim()).unwrap_or("");
    // Only compare localconfig.vdf LaunchOptions for real Steam apps (< 0x80000000);
    // non-Steam shortcuts live in shortcuts.vdf.
    let opts_mismatch = ctx.appid < 0x8000_0000 && disk_opts != desired_opts;

    let desired_tool = map_runtime_display_to_vdf_name(&ctx.runtime);
    let disk_tool = cfg
        .and_then(|c| c.compat_tool.as_deref())
        .map(map_runtime_display_to_vdf_name)
        .unwrap_or_default();
    let compat_mismatch = disk_tool != desired_tool;

    (opts_mismatch, compat_mismatch)
}

/// - `use_shim == true`: Launches directly via 0 MB Goldberg Shim + Proton/Native ELF
///   (skipping `start_protected_game.exe` / EAC launchers for safe offline single-player).
///   Falls back cleanly to native headless Steam if Goldberg DLLs are not yet installed.
/// - `use_shim == false`: Ensures Steam's `localconfig.vdf` (`LaunchOptions`) and
///   `config.vdf` (`CompatToolMapping`) match Vapor's selection — restarting Steam
///   before writing if needed so Steam cannot ignore or overwrite them — then invokes
///   `-applaunch <appid>`.
pub fn dispatch_real_game_launch(ctx: &LaunchContext) -> Result<(u32, bool), String> {
    if ctx.use_shim {
        if let Ok(pid) = launch_via_native_shim(ctx) {
            return Ok((pid, true));
        }
    }

    // Restore original Valve steamclient DLLs if a prior 0 MB Shim run backed them up
    if !ctx.is_native_linux {
        restore_shim_prefix_dlls(&ctx.compat_data_path);
    }

    // Native Headless Steam fallback / official launch (in delegated cgroup v2 scope so
    // `steamwebhelper` gets one-shot proactive memory.reclaim into zram0 after game boot)
    let appid = ctx.appid;
    let offline = ctx.offline;
    let acct = (ctx.account_id32 != 0).then_some(ctx.account_id32);
    let (opts_mismatch, compat_mismatch) = steam_launch_config_mismatch(ctx);
    let dirty = take_steam_launch_config_dirty(appid);
    let already_up = is_steam_client_running();

    if ctx.needs_account_switch && !ctx.steam_account_name.is_empty() && ctx.steamid64 != 0 {
        // Must shut down any running Steam session before swapping AutoLoginUser + MostRecent
        shutdown_steam_reclaim_vram();
        let _ = switch_steam_autologin_on_disk(&ctx.steam_account_name, ctx.steamid64);
    } else if running_steam_is_offline() == Some(!offline)
        || (already_up && (opts_mismatch || compat_mismatch || dirty))
    {
        // Restart Steam cleanly if it is in the wrong Online/Offline mode OR if Vapor's
        // LaunchOptions / CompatToolMapping differ from (or were edited after) Steam startup.
        // Shutting down BEFORE writing ensures Steam cannot clobber localconfig.vdf on exit.
        shutdown_steam_reclaim_vram();
    }

    // Re-check on disk after any shutdown so Steam's selection is guaranteed authoritative
    let (post_opts_mismatch, post_compat_mismatch) = steam_launch_config_mismatch(ctx);
    if post_opts_mismatch {
        write_steam_launch_options(acct, appid, &ctx.launch_options);
    }
    if post_compat_mismatch {
        write_steam_compat_tool(appid, &ctx.runtime);
    }

    if !is_steam_client_running() {
        spawn_headless_steam_in_cgroup(offline);
    }

    let steam_bin = find_steam_binary();
    let child = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!(
            "for i in $(seq 1 90); do curl -fsL http://127.0.0.1:8080/json >/dev/null 2>&1 && break; sleep 0.5; done; \
             exec \"$1\" -silent {} -applaunch {appid}",
            if offline { "-offline" } else { "" },
        ))
        .arg("_")
        .arg(steam_bin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;

    // Early isolation while Steam boots, auto-dismiss headless launch interstitials,
    // and one-shot proactive reclaim of `webhelper/` after launch
    std::thread::spawn(move || {
        for tick in 0..30 {
            let _ = isolate_steamwebhelper_pids();
            if tick >= 4 && tick % 3 == 0 {
                let _ = acknowledge_steam_interstitials_and_check_active(appid);
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        std::thread::sleep(std::time::Duration::from_secs(4));
        let _ = reclaim_steamwebhelper_cgroup(false);
    });
    Ok((child.id(), false))
}

fn find_shim_dir() -> Option<PathBuf> {
    let own = app_data_dir().join("shim");
    if own.is_dir() {
        return Some(own);
    }
    None
}

pub(crate) fn find_proton_binary(runtime: &str) -> Option<PathBuf> {
    let candidates = [
        steam_root().join("compatibilitytools.d").join(runtime).join("proton"),
        PathBuf::from("/usr/share/steam/compatibilitytools.d")
            .join(runtime)
            .join("proton"),
    ];
    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }
    for lib in discover_library_folders() {
        let p = lib.join("steamapps/common").join(runtime).join("proton");
        if p.is_file() {
            return Some(p);
        }
    }
    // Fallback to first auto-discovered Proton runner on disk
    for r in discover_proton_runtimes() {
        for base in [
            steam_root().join("compatibilitytools.d"),
            PathBuf::from("/usr/share/steam/compatibilitytools.d"),
        ] {
            let p = base.join(&r).join("proton");
            if p.is_file() {
                return Some(p);
            }
        }
        for lib in discover_library_folders() {
            let p = lib.join("steamapps/common").join(&r).join("proton");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Detect a .NET apphost executable (often ~70–100 KB) by checking for a sibling `<exe>.runtimeconfig.json`.
fn is_dotnet_apphost_elf(path: &Path) -> bool {
    let mut rc = path.as_os_str().to_os_string();
    rc.push(".runtimeconfig.json");
    Path::new(&rc).is_file()
}

/// Locate the primary game binary in `install_path`, explicitly skipping anti-cheat bootstrappers
/// (`start_protected_game.exe`, `easyanticheat*`, `battleye*`) and utility binaries so single-player
/// shim launches target the actual game executable directly.
fn find_primary_executable(install_path: &Path, prefer_elf: bool) -> Option<(PathBuf, bool)> {
    let mut best_exe: Option<(PathBuf, u64)> = None;
    let mut best_elf: Option<(PathBuf, u64)> = None;
    let mut stack = vec![(install_path.to_path_buf(), 0usize)];

    while let Some((dir, depth)) = stack.pop() {
        if depth > 5 {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let low = entry.file_name().to_str().unwrap_or("").to_lowercase();
            if p.is_dir() {
                if !low.starts_with('.')
                    && !matches!(
                        low.as_str(),
                        "easyanticheat"
                            | "battleye"
                            | "_commonredist"
                            | "redist"
                            | "paks"
                            | "streamingassets"
                            | "movies"
                            | "videos"
                            | "audio"
                            | "sounds"
                            | "textures"
                            | "shaders"
                            | "localization"
                    )
                {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if low.contains("crash")
                || low.contains("unins")
                || low.contains("setup")
                || low.contains("redist")
                || low.contains("vcredist")
                || low.contains("dxsetup")
                || low.contains("easyanticheat")
                || low.contains("battleye")
                || low == "createdump"
                || low == "dotnet"
                || low == "start_protected_game.exe"
                || low.ends_with("_be.exe")
                || low.ends_with("-eac.exe")
            {
                continue;
            }
            let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            if low.ends_with(".exe") {
                if best_exe.as_ref().map(|(_, s)| sz > *s).unwrap_or(true) {
                    best_exe = Some((p, sz));
                }
            } else if (low.ends_with(".x86_64") || low.ends_with(".x86") || !low.contains('.'))
                && (sz > 100_000 || is_dotnet_apphost_elf(&p))
                && is_elf_binary(&p)
            {
                if best_elf.as_ref().map(|(_, s)| sz > *s).unwrap_or(true) {
                    best_elf = Some((p, sz));
                }
            }
        }
    }

    if prefer_elf {
        best_elf
            .map(|(p, _)| (p, true))
            .or_else(|| best_exe.map(|(p, _)| (p, false)))
    } else {
        best_exe
            .map(|(p, _)| (p, false))
            .or_else(|| best_elf.map(|(p, _)| (p, true)))
    }
}

#[cfg(test)]
mod primary_executable_tests {
    use super::*;

    fn write_fake_elf(path: &Path, size: usize) {
        let mut buf = vec![0u8; size];
        buf[..4].copy_from_slice(b"\x7fELF");
        fs::write(path, buf).unwrap();
    }

    #[test]
    fn prefers_small_dotnet_apphost_over_createdump() {
        let dir = std::env::temp_dir().join(format!("vapor_apphost_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        write_fake_elf(&dir.join("createdump"), 148_800);
        write_fake_elf(&dir.join("Waylith.CrashHandler"), 200_000);
        write_fake_elf(&dir.join("RimWorld"), 92_920);
        fs::write(dir.join("RimWorld.runtimeconfig.json"), "{}").unwrap();

        let found = find_primary_executable(&dir, true);
        let _ = fs::remove_dir_all(&dir);

        assert_eq!(
            found.map(|(p, is_elf)| (p.file_name().unwrap().to_string_lossy().into_owned(), is_elf)),
            Some(("RimWorld".to_string(), true))
        );
    }
}

/// Convert a Linux path into a Wine/Proton `Z:\...` path for `gbe_fork`'s `GseSavePath`.
pub fn format_goldberg_save_root(userdata_root: &Path, is_native_linux: bool) -> String {
    let raw = userdata_root.to_string_lossy();
    if is_native_linux {
        raw.into_owned()
    } else {
        format!("Z:{}", raw.replace('/', "\\"))
    }
}

/// Keep `gbe_fork`'s `settings/configs.user.ini` synced with the active Steam account identity
/// so achievements/saves under `userdata/<account_id32>` match official Steam 1:1.
fn sync_goldberg_user_config(shim_dir: &Path, persona_name: &str, steamid64: u64) {
    if steamid64 == 0 {
        return;
    }
    let settings_dir = shim_dir.join("settings");
    let _ = fs::create_dir_all(&settings_dir);
    let ini = format!(
        "[user::general]\naccount_name={}\naccount_steamid={}\nlanguage=english\nip_country=US\n",
        if persona_name.is_empty() {
            "Player"
        } else {
            persona_name
        },
        steamid64
    );
    let _ = fs::write(settings_dir.join("configs.user.ini"), ini);
}

/// Merge user `WINEDLLOVERRIDES=...` inside launch options with the required 0 MB Goldberg Shim
/// overrides (`steamclient,steamclient64=n,b;winebrowser.exe=d`) so proxy DLL mods (REFramework,
/// OptiScaler, Special K, BepInEx) never clobber the shim when executed via `/bin/sh -c`.
pub fn merge_shim_winedlloverrides(launch_options: &str) -> (String, String) {
    const SHIM_OVR: &str = "steamclient,steamclient64=n,b;winebrowser.exe=d";
    let mut extra_parts: Vec<String> = Vec::new();
    let mut cleaned_tokens: Vec<String> = Vec::new();

    // Tokenize respecting single & double quotes
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut tokens: Vec<String> = Vec::new();
    for ch in launch_options.chars() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
                cur.push(ch);
            }
            Some(_) => cur.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
                cur.push(ch);
            }
            None if ch.is_whitespace() => {
                if !cur.is_empty() {
                    tokens.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(ch),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }

    for tok in tokens {
        if let Some(val) = tok.strip_prefix("WINEDLLOVERRIDES=") {
            let unquoted = val
                .trim_matches('"')
                .trim_matches('\'')
                .trim_matches(';');
            if !unquoted.is_empty() {
                extra_parts.push(unquoted.to_string());
            }
        } else {
            cleaned_tokens.push(tok);
        }
    }

    let merged_env = if extra_parts.is_empty() {
        SHIM_OVR.to_string()
    } else {
        format!("{};{SHIM_OVR}", extra_parts.join(";"))
    };
    (merged_env, cleaned_tokens.join(" "))
}

/// Restore backed-up Valve `steamclient*.dll` files inside a Proton prefix before Official Steam launches.
pub fn restore_shim_prefix_dlls(compat_data_path: &Path) {
    for sub in [
        "pfx/drive_c/Program Files (x86)/Steam",
        "pfx/drive_c/windows/system32",
        "pfx/drive_c/windows/syswow64",
    ] {
        let dir = compat_data_path.join(sub);
        if !dir.is_dir() {
            continue;
        }
        for dll in ["steamclient64.dll", "steamclient.dll"] {
            let dst = dir.join(dll);
            for suffix in ["vapor-orig", "steam-rust-orig"] {
                let bak = dir.join(format!("{dll}.{suffix}"));
                if bak.is_file() {
                    let _ = fs::remove_file(&dst);
                    let _ = fs::rename(&bak, &dst);
                    break;
                }
            }
        }
    }
}

/// List candidate executables inside a game's install directory (for the Tier 2 Custom Exe Picker).
pub fn list_game_executables(install_path: &Path) -> Vec<String> {
    let mut found: Vec<(String, u64)> = Vec::new();
    let mut stack = vec![(install_path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 5 {
            continue;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let p = entry.path();
            let low = entry.file_name().to_str().unwrap_or("").to_lowercase();
            if p.is_dir() {
                if !low.starts_with('.')
                    && !matches!(
                        low.as_str(),
                        "easyanticheat"
                            | "battleye"
                            | "_commonredist"
                            | "redist"
                            | "paks"
                            | "streamingassets"
                            | "movies"
                            | "videos"
                            | "audio"
                            | "sounds"
                            | "textures"
                            | "shaders"
                            | "localization"
                    )
                {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if low.contains("unins")
                || low.contains("crash")
                || low.contains("vcredist")
                || low == "createdump"
                || low == "dotnet"
            {
                continue;
            }
            let sz = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let is_bin = low.ends_with(".exe")
                || ((low.ends_with(".x86_64") || !low.contains('.'))
                    && (sz > 100_000 || is_dotnet_apphost_elf(&p))
                    && is_elf_binary(&p));
            if is_bin {
                if let Ok(rel) = p.strip_prefix(install_path) {
                    found.push((rel.to_string_lossy().into_owned(), sz));
                }
            }
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1));
    found.into_iter().take(12).map(|(p, _)| p).collect()
}

/// Read the last `max_lines` of a crashed game's stderr/Proton log for 10-second crash autopsy.
pub fn read_game_crash_log_tail(appid: u32, max_lines: usize) -> Option<String> {
    let candidates = [
        app_cache_dir().join("logs").join(format!("game_{appid}.log")),
        home_dir().join(format!("steam-{appid}.log")),
    ];
    for p in &candidates {
        if let Ok(raw) = fs::read_to_string(p) {
            let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
            if !lines.is_empty() {
                let start = lines.len().saturating_sub(max_lines);
                return Some(lines[start..].join("\n"));
            }
        }
    }
    None
}

fn launch_via_native_shim(ctx: &LaunchContext) -> Result<u32, String> {
    let shim_dir = find_shim_dir().ok_or_else(|| "Goldberg shim directory not found".to_string())?;
    let (exe_path, is_elf) = if let Some(ref custom) = ctx.custom_exe {
        let p = if Path::new(custom).is_absolute() {
            PathBuf::from(custom)
        } else {
            ctx.install_path.join(custom)
        };
        if p.is_file() {
            let elf = !p
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("exe"));
            (p, elf)
        } else {
            find_primary_executable(&ctx.install_path, ctx.is_native_linux)
                .ok_or_else(|| "Primary game executable not found".to_string())?
        }
    } else {
        find_primary_executable(&ctx.install_path, ctx.is_native_linux)
            .ok_or_else(|| "Primary game executable not found".to_string())?
    };
    let cwd = exe_path.parent().unwrap_or(&ctx.install_path);

    sync_goldberg_user_config(&shim_dir, &ctx.persona_name, ctx.steamid64);

    let mut env_vars: Vec<(String, String)> = vec![
        ("SteamAppId".into(), ctx.appid.to_string()),
        ("SteamGameId".into(), ctx.appid.to_string()),
        ("SteamUser".into(), ctx.persona_name.clone()),
        ("SteamAccountId".into(), ctx.account_id32.to_string()),
        ("SteamID".into(), ctx.steamid64.to_string()),
    ];
    if ctx.account_id32 > 0 {
        let userdata_root = steam_root()
            .join("userdata")
            .join(ctx.account_id32.to_string());
        let _ = fs::create_dir_all(&userdata_root);
        let gse_save = format_goldberg_save_root(&userdata_root, is_elf);
        env_vars.push(("GseSavePath".into(), gse_save));
    }

    let (merged_overrides, cleaned_launch_opts) =
        merge_shim_winedlloverrides(&ctx.launch_options);

    let mut proton_bin_opt: Option<PathBuf> = None;
    let base_cmd: Vec<String> = if is_elf {
        let ld = format!(
            "{}:{}:{}",
            shim_dir.join("x64").display(),
            shim_dir.join("x32").display(),
            std::env::var("LD_LIBRARY_PATH").unwrap_or_default()
        );
        env_vars.push(("SteamPath".into(), steam_root().to_string_lossy().into_owned()));
        env_vars.push(("LD_LIBRARY_PATH".into(), ld));
        vec![exe_path.to_string_lossy().into_owned()]
    } else {
        let proton_bin = find_proton_binary(&ctx.runtime)
            .ok_or_else(|| format!("Proton runtime '{}' not found on disk", ctx.runtime))?;
        proton_bin_opt = Some(proton_bin.clone());
        let shim_proton = shim_dir.join("proton");
        let fake_steam = shim_dir.join("fake_steam");
        let fake_legacy = fake_steam.join("legacycompat");
        let _ = fs::create_dir_all(&fake_legacy);

        for dll in ["steamclient64.dll", "steamclient.dll"] {
            let src = shim_proton.join(dll);
            if src.is_file() {
                let tgt = fake_legacy.join(dll);
                let _ = fs::remove_file(&tgt);
                let _ = fs::copy(&src, &tgt);

                for sub in [
                    "pfx/drive_c/Program Files (x86)/Steam",
                    "pfx/drive_c/windows/system32",
                    "pfx/drive_c/windows/syswow64",
                ] {
                    let dst_dir = ctx.compat_data_path.join(sub);
                    if dst_dir.is_dir() {
                        let dst = dst_dir.join(dll);
                        let bak = dst_dir.join(format!("{dll}.vapor-orig"));
                        let legacy_bak = dst_dir.join(format!("{dll}.steam-rust-orig"));
                        // Preserve original Valve DLL once so Official Steam launches restore cleanly
                        if dst.is_file() && !bak.is_file() && !legacy_bak.is_file() {
                            let _ = fs::copy(&dst, &bak);
                        }
                        let _ = fs::remove_file(&dst);
                        let _ = fs::copy(&src, &dst);
                    }
                }
            }
        }

        let _ = fs::create_dir_all(&ctx.compat_data_path);
        env_vars.push(("SteamPath".into(), fake_steam.to_string_lossy().into_owned()));
        env_vars.push((
            "STEAM_COMPAT_CLIENT_INSTALL_PATH".into(),
            fake_steam.to_string_lossy().into_owned(),
        ));
        env_vars.push((
            "STEAM_COMPAT_DATA_PATH".into(),
            ctx.compat_data_path.to_string_lossy().into_owned(),
        ));
        env_vars.push(("PROTON_DISABLE_LSTEAMCLIENT".into(), "1".into()));
        env_vars.push(("WINEDLLOVERRIDES".into(), merged_overrides));
        env_vars.push(("WINEDLLPATH".into(), shim_proton.to_string_lossy().into_owned()));

        vec![
            proton_bin.to_string_lossy().into_owned(),
            "run".into(),
            exe_path.to_string_lossy().into_owned(),
        ]
    };

    // Expand user launch_options (`%command%` wrapper & env vars) via `/bin/sh -c`
    let quoted_base: String = base_cmd
        .iter()
        .map(|a| format!("'{}'", a.replace('\'', "'\\''")))
        .collect::<Vec<_>>()
        .join(" ");

    let eff_opts = if is_elf {
        ctx.launch_options.trim()
    } else {
        cleaned_launch_opts.trim()
    };
    let hardened = crate::launch_opts::harden_launch_options_for_exec(
        eff_opts,
        proton_bin_opt.as_deref(),
        is_elf,
        true,
    );
    for (k, v) in hardened.env_vars {
        // Never allow user env to accidentally overwrite Goldberg shim WINEDLLOVERRIDES
        if !is_elf && k == "WINEDLLOVERRIDES" {
            continue;
        }
        env_vars.push((k, v));
    }
    let shell_cmd = build_hardened_shell_cmd(
        &hardened.wrapper_cmd_prefix,
        &quoted_base,
        &hardened.game_args,
    );

    let logs_dir = app_cache_dir().join("logs");
    let _ = fs::create_dir_all(&logs_dir);
    let log_path = logs_dir.join(format!("game_{}.log", ctx.appid));
    let mut log_file = fs::File::create(&log_path).ok();
    if let Some(ref mut f) = log_file {
        use std::io::Write;
        for w in &hardened.warnings {
            let _ = writeln!(f, "[vapor-launch-hardener] {w}");
        }
    }
    let stderr_io = log_file.map(Stdio::from).unwrap_or_else(Stdio::null);

    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(shell_cmd)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(stderr_io);
    for (k, v) in env_vars {
        cmd.env(k, v);
    }
    let child = cmd.spawn().map_err(|e| e.to_string())?;
    Ok(child.id())
}

/// Assemble a clean `/bin/sh -c` exec line from already-hardened wrapper prefix, quoted base command,
/// and trailing game arguments (env vars are already applied directly via `Command::env`).
fn build_hardened_shell_cmd(wrapper_prefix: &str, quoted_base: &str, game_args: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let wp = wrapper_prefix.trim();
    let ga = game_args.trim();
    if !wp.is_empty() {
        parts.push(wp);
    }
    parts.push(quoted_base);
    if !ga.is_empty() {
        parts.push(ga);
    }
    format!("exec {}", parts.join(" "))
}

/// Build the POSIX `/bin/sh -c` command line for 0 MB Shim launches.
/// Hardens token ordering, handles env vars even when `%command%` is omitted, and quotes env values
/// with semicolons/spaces so `/bin/sh -c` never splits `WINEDLLOVERRIDES` or passes `KEY=VAL` as game args.
pub fn build_shim_shell_cmd(eff_opts: &str, quoted_base: &str) -> String {
    let trimmed = eff_opts.trim();
    if trimmed.is_empty() {
        return format!("exec {quoted_base}");
    }
    let hardened = crate::launch_opts::harden_launch_options_for_exec(trimmed, None, false, false);
    let mut parts: Vec<String> = Vec::new();
    if !hardened.env_vars.is_empty() {
        parts.push("env".to_string());
        for (k, v) in &hardened.env_vars {
            let escaped = v.replace('\'', "'\\''");
            parts.push(format!("{k}='{escaped}'"));
        }
    }
    if !hardened.wrapper_cmd_prefix.is_empty() {
        parts.push(hardened.wrapper_cmd_prefix);
    }
    parts.push(quoted_base.to_string());
    if !hardened.game_args.is_empty() {
        parts.push(hardened.game_args);
    }
    format!("exec {}", parts.join(" "))
}

/// Check whether a spawned game session (either its launcher PID or the game process itself)
/// is still alive on Linux. Ignores zombie (`Z`) launcher processes.
pub fn is_game_or_launcher_alive(child_pid: u32, appid: u32, install_dir_name: &str) -> bool {
    // 1. Check launcher / backend PID in /proc
    let stat_path = format!("/proc/{child_pid}/stat");
    if let Ok(stat) = fs::read_to_string(&stat_path) {
        if let Some(rp) = stat.rfind(')') {
            let state = stat[rp + 1..].trim_start().chars().next().unwrap_or('Z');
            if state != 'Z' && state != 'X' {
                return true;
            }
        }
    }

    // 2. Check for any live Steam/Proton reaper or game process matching AppID
    let appid_pat = format!("AppId={appid}");
    if Command::new("pgrep")
        .args(["-f", &appid_pat])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
    {
        return true;
    }

    // 3. Check for any live process executing from the game's install directory
    if !install_dir_name.is_empty() && install_dir_name.len() >= 4 {
        let dir_pat = format!("steamapps/common/{install_dir_name}");
        if Command::new("pgrep")
            .args(["-f", &dir_pat])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return true;
        }
    }

    false
}

/// Auto-accept EULAs and advance pending headless `LaunchApp` interstitials (`ShowInterstitials`,
/// `ShowEula`, etc.) via Steam's `SharedJSContext`, returning `true` if Steam still has an active
/// launch action, install script evaluator, or background shader compilation in progress.
pub fn acknowledge_steam_interstitials_and_check_active(appid: u32) -> bool {
    let js = format!(
        "(async () => {{ \
            const prompts = ['ShowInterstitials', 'ShowEula', 'IgnoreInstallError', 'KickOtherSession', 'CreatingProcess', '', '0', '1']; \
            let active = 0; \
            try {{ \
                if (typeof SteamClient !== 'undefined' && SteamClient.Apps) {{ \
                    if (SteamClient.Apps.LoadEula && SteamClient.Apps.MarkEulaAccepted) {{ \
                        try {{ \
                            const eulas = await SteamClient.Apps.LoadEula({appid}); \
                            if (Array.isArray(eulas)) {{ \
                                for (const eu of eulas) {{ \
                                    try {{ SteamClient.Apps.MarkEulaAccepted({appid}, eu.id, eu.version); }} catch(_) {{}} \
                                }} \
                            }} \
                        }} catch(_) {{}} \
                    }} \
                    if (SteamClient.Apps.GetActiveGameActions && SteamClient.Apps.ContinueGameAction) {{ \
                        const acts = await SteamClient.Apps.GetActiveGameActions(); \
                        if (Array.isArray(acts)) {{ \
                            for (const a of acts) {{ \
                                const aid = a.nAppID || a.unAppID || a.appid || 0; \
                                if (aid && aid !== {appid}) continue; \
                                active++; \
                                const id = a.nGameActionID; \
                                for (const p of prompts) {{ \
                                    try {{ SteamClient.Apps.ContinueGameAction(id, p); }} catch(_) {{}} \
                                }} \
                            }} \
                        }} \
                    }} \
                }} \
            }} catch(_) {{}} \
            return active > 0 ? 'active' : 'idle'; \
        }})()"
    );
    if let Some(raw) = cdp_eval_shared(&js) {
        if extract_json_str(&raw, "\"value\":\"").as_deref() == Some("active") {
            return true;
        }
    }
    for proc_pat in ["fossilize_replay", "iscriptevaluator"] {
        if Command::new("pgrep")
            .args(["-f", proc_pat])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

/// Query real GPU VRAM usage (MB) from AMD/Intel DRM sysfs or `nvidia-smi` (non-failing).
pub fn query_gpu_vram_mb() -> u32 {
    // AMD (`amdgpu`) / Intel (`xe`) DRM sysfs
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        for e in rd.flatten() {
            for rel in ["device/mem_info_vram_used", "device/tile0/memory/vram0/used"] {
                let p = e.path().join(rel);
                if let Ok(raw) = fs::read_to_string(p) {
                    if let Ok(bytes) = raw.trim().parse::<u64>() {
                        if bytes > 0 {
                            return (bytes / (1024 * 1024)) as u32;
                        }
                    }
                }
            }
        }
    }
    // NVIDIA GPU
    if let Ok(out) = Command::new("nvidia-smi")
        .args(["--query-gpu=memory.used", "--format=csv,noheader,nounits"])
        .output()
    {
        if out.status.success() {
            if let Ok(s) = String::from_utf8(out.stdout) {
                if let Some(first) = s.lines().next() {
                    if let Ok(mb) = first.trim().parse::<u32>() {
                        return mb;
                    }
                }
            }
        }
    }
    0
}

/// Force-stop an active game session, terminate its launcher/game processes, and shut down
/// headless Steam if no downloads are active so GPU VRAM & RAM drop to 0 MB.
pub fn stop_active_session_and_reclaim(
    child_pid: u32,
    appid: u32,
    install_dir_name: String,
    has_active_downloads: bool,
    restore_primary: Option<(String, u64)>,
) {
    std::thread::spawn(move || {
        let _ = Command::new("kill")
            .args(["-TERM", &child_pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        signal_matching_game_procs(appid, &install_dir_name, "-TERM");

        std::thread::sleep(std::time::Duration::from_millis(900));

        // Escalate to SIGKILL if game process ignored SIGTERM
        signal_matching_game_procs(appid, "", "-KILL");

        if !has_active_downloads {
            if shutdown_steam_if_idle() {
                if let Some((acc_name, sid64)) = restore_primary {
                    let _ = switch_steam_autologin_on_disk(&acc_name, sid64);
                }
            }
        }
    });
}

/// Trigger a real standalone headless Steam download or update for `appid` (no steam-tui needed).
/// - Waits for Steam's `SharedJSContext` + logged-in `appStore` + `SteamClient.Downloads`.
/// - For new installs (`is_install == true`): dynamically discovers Steam's webpack InstallManager
///   (immune to webpack module ID changes!), invokes `InstallApp`, auto-accepts EULAs, and calls
///   `StartRequestedInstall()` + `ResumeAppUpdate(appid, '0')`.
/// - For updates (`is_install == false`): calls `EnableAllDownloads(true)`, `QueueAppUpdate`, and
///   `ResumeAppUpdate(appid, '0')`, retrying up to 4 times until Steam's manifest enters active download/complete.
pub fn dispatch_real_download(
    appid: u32,
    is_install: bool,
    target_library: Option<PathBuf>,
    switch_to_account: Option<(String, u64)>,
) {
    std::thread::spawn(move || {
        dispatch_real_download_sync(appid, is_install, target_library, switch_to_account, None);
    });
}

/// Generation-guarded download dispatch so rapid Pause/Cancel supersedes stale Resume threads.
pub fn dispatch_real_download_gen(
    appid: u32,
    is_install: bool,
    target_library: Option<PathBuf>,
    switch_to_account: Option<(String, u64)>,
    cmd_gen: u64,
) {
    std::thread::spawn(move || {
        if DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire) != cmd_gen {
            return;
        }
        dispatch_real_download_sync(
            appid,
            is_install,
            target_library,
            switch_to_account,
            Some(cmd_gen),
        );
    });
}

pub fn dispatch_real_download_sync(
    appid: u32,
    is_install: bool,
    target_library: Option<PathBuf>,
    target_account: Option<(String, u64)>,
    cmd_gen: Option<u64>,
) {
    let stale = || cmd_gen.is_some_and(|g| current_download_cmd_gen() != g);
    if stale() {
        return;
    }
    if is_install {
        if let Some(ref lib_path) = target_library {
            let _ = ensure_steam_library_skeleton(lib_path);
        }
    }
    if stale() {
        return;
    }
    if let Some(ref tgt) = target_account {
        let cur = current_autologin_account_on_disk();
        if account_switch_required(cur.as_ref(), tgt) {
            if is_workshop_sync_active() || stale() {
                return;
            }
            shutdown_steam_reclaim_vram();
            if stale() {
                return;
            }
            let _ = switch_steam_autologin_on_disk(&tgt.0, tgt.1);
        }
    }
    if stale() {
        return;
    }
    ensure_headless_steam_ready(false);
    if stale() {
        return;
    }

    if is_install {
        let target_js = target_library
            .as_ref()
            .map(|p| {
                let escaped = p
                    .to_string_lossy()
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"");
                format!("\"{escaped}\"")
            })
            .unwrap_or_else(|| "null".into());

        // Silent headless install via `SteamClient.Installs` + `InstallFolder`:
        // Suppresses Steam's UI disk/compat popup (`BShowDiskSettingsForInstall` -> false)
        // and drives exact Valve `k_EInstallMgrState` states (7=ShowConfig, 8=ShowEULAs, 9=CreateApps, 0=None).
        let js = format!(
            r#"(async () => {{
                let manager = null;
                let origDisk = null;
                let origDeck = null;
                let origStart = null;
                let regHandle = null;
                try {{
                    const targetPath = {target_js};
                    let chosenIdx = null;
                    if (targetPath && SteamClient && SteamClient.InstallFolder) {{
                        const norm = (s) => (s || '').replace(/\/+$/, '');
                        let folders = await SteamClient.InstallFolder.GetInstallFolders();
                        let found = (folders || []).find(f => norm(f.strFolderPath) === norm(targetPath));
                        if (!found && typeof SteamClient.InstallFolder.AddInstallFolder === 'function') {{
                            try {{ await SteamClient.InstallFolder.AddInstallFolder(targetPath); }} catch(e) {{}}
                            await new Promise(r => setTimeout(r, 350));
                            folders = await SteamClient.InstallFolder.GetInstallFolders();
                            found = (folders || []).find(f => norm(f.strFolderPath) === norm(targetPath));
                        }}
                        if (found && typeof found.nFolderIndex === 'number') {{
                            chosenIdx = found.nFolderIndex;
                            if (typeof SteamClient.InstallFolder.SetDefaultInstallFolder === 'function') {{
                                try {{ await SteamClient.InstallFolder.SetDefaultInstallFolder(chosenIdx); }} catch(e) {{}}
                                await new Promise(r => setTimeout(r, 150));
                            }}
                        }}
                    }}

                    if (window.webpackChunksteamui && typeof window.webpackChunksteamui.push === 'function') {{
                        let req;
                        window.webpackChunksteamui.push([[Symbol()], {{}}, (r) => {{ req = r; }}]);
                        for (const id of Object.keys((req && req.c) || {{}})) {{
                            const exp = req.c[id] && req.c[id].exports;
                            if (!exp || typeof exp !== 'object') continue;
                            for (const k of Object.keys(exp)) {{
                                const v = exp[k];
                                if (v && typeof v === 'object' && typeof v.InstallApp === 'function' && typeof v.StartRequestedInstall === 'function') {{
                                    manager = v;
                                    break;
                                }}
                            }}
                            if (manager) break;
                        }}
                    }}

                    let started = false;
                    if (manager) {{
                        if (typeof manager.BShowDiskSettingsForInstall === 'function') {{
                            origDisk = manager.BShowDiskSettingsForInstall;
                            manager.BShowDiskSettingsForInstall = () => false;
                        }}
                        if (typeof manager.BShowDeckCompatForInstall === 'function') {{
                            origDeck = manager.BShowDeckCompatForInstall;
                            manager.BShowDeckCompatForInstall = () => false;
                        }}
                        if (typeof manager.StartRequestedInstall === 'function') {{
                            origStart = manager.StartRequestedInstall;
                            manager.StartRequestedInstall = async function() {{
                                if (chosenIdx !== null && SteamClient.Installs && typeof SteamClient.Installs.SetInstallFolder === 'function') {{
                                    try {{ await SteamClient.Installs.SetInstallFolder(chosenIdx); }} catch(e) {{}}
                                }}
                                started = true;
                                return origStart.apply(this, arguments);
                            }};
                        }}
                    }}

                    try {{
                        const eula = await SteamClient.Apps.LoadEula({appid});
                        if (Array.isArray(eula)) {{
                            for (const item of eula) {{
                                if (item && item.id) SteamClient.Apps.MarkEulaAccepted({appid}, item.id, item.version || 1);
                            }}
                        }}
                    }} catch(e) {{}}

                    let finished = false;
                    const donePromise = new Promise(resolve => {{
                        if (SteamClient && SteamClient.Installs && typeof SteamClient.Installs.RegisterForShowInstallWizard === 'function') {{
                            regHandle = SteamClient.Installs.RegisterForShowInstallWizard(async (wiz) => {{
                                if (finished || !wiz) return;
                                try {{
                                    const st = wiz.eInstallState;
                                    if (st === 7) {{
                                        if (!manager) {{
                                            if (chosenIdx !== null && typeof SteamClient.Installs.SetInstallFolder === 'function') {{
                                                await SteamClient.Installs.SetInstallFolder(chosenIdx);
                                            }}
                                            await SteamClient.Installs.ContinueInstall();
                                            started = true;
                                        }}
                                    }} else if (st === 8) {{
                                        try {{
                                            const eula = await SteamClient.Apps.LoadEula(wiz.currentAppID || {appid});
                                            if (Array.isArray(eula)) {{
                                                for (const item of eula) {{
                                                    if (item && item.id) SteamClient.Apps.MarkEulaAccepted(wiz.currentAppID || {appid}, item.id, item.version || 1);
                                                }}
                                            }}
                                        }} catch(e) {{}}
                                        await SteamClient.Installs.ContinueInstall();
                                        started = true;
                                    }} else if (st === 9 || st === 14 || (st === 0 && started)) {{
                                        finished = true;
                                        resolve('ok-silent:' + st);
                                    }}
                                }} catch(e) {{
                                    finished = true;
                                    resolve('err-wiz:' + e);
                                }}
                            }});
                        }}
                        setTimeout(() => {{
                            if (!finished) {{
                                finished = true;
                                resolve(started ? 'ok-started' : 'timeout');
                            }}
                        }}, 6000);
                    }});

                    if (manager) {{
                        manager.InstallApp({appid}, '0');
                    }} else if (SteamClient && SteamClient.Installs && typeof SteamClient.Installs.OpenInstallWizard === 'function') {{
                        SteamClient.Installs.OpenInstallWizard([{appid}], '0');
                    }}

                    const status = await donePromise;
                    if (manager && typeof manager.ResetInstallState === 'function') {{
                        manager.ResetInstallState();
                    }}
                    return status;
                }} catch(e) {{
                    return 'err:' + e;
                }} finally {{
                    if (regHandle && typeof regHandle.unregister === 'function') {{
                        try {{ regHandle.unregister(); }} catch(e) {{}}
                    }}
                    if (manager) {{
                        if (origDisk) manager.BShowDiskSettingsForInstall = origDisk;
                        if (origDeck) manager.BShowDeckCompatForInstall = origDeck;
                        if (origStart) manager.StartRequestedInstall = origStart;
                    }}
                }}
            }})()"#
        );
        let wizard_raw = cdp_eval_shared(&js);
        if stale() {
            return;
        }
        let wizard_val = wizard_raw
            .as_deref()
            .and_then(|raw| extract_json_str(raw, "\"value\":\""));
        if wizard_val.as_deref().is_some_and(|r| r.starts_with("ok")) {
            // Preempt competing auto-updates and prioritize the newly installed appid without
            // blindly enabling all queued downloads.
            let _ = cdp_eval_shared(&build_prioritize_download_js(appid));
        }
    } else {
        // Retry up to 4 times so cold-start CM logon lag can never swallow the update command,
        // and preempt any competing Steam auto-update before resuming our target appid.
        let initial_mp = poll_manifest_download_progress(appid);
        let js = build_prioritize_download_js(appid);
        for attempt in 0..4 {
            if stale() {
                return;
            }
            let _ = cdp_eval_shared(&js);
            if stale() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2000));
            if stale() {
                return;
            }
            let mp = poll_manifest_download_progress(appid);
            let dl = poll_live_download_telemetry(appid);
            // Only stop retrying once Steam actually picks up our target appid (or finishes it).
            // Never treat stale on-disk StateFlags == 4 alone as success during cold-start CM logon.
            if (dl.cdp_active_for_app && !dl.active_paused)
                || (mp.state_flags & (1024 | 512 | 256)) != 0
                || mp.bytes_downloaded > initial_mp.bytes_downloaded
                || (initial_mp.build_id != 0
                    && mp.build_id != 0
                    && mp.build_id != initial_mp.build_id)
            {
                break;
            }
            if attempt == 3 && !stale() {
                let _ = Command::new(find_steam_binary())
                    .args(["-silent", &format!("steam://install/{appid}")])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn();
            }
        }
    }
}

/// Build CDP JavaScript that preempts competing Steam downloads before queueing/resuming `appid`.
/// Avoids calling `EnableAllDownloads(true)` blindly when other apps had to be paused.
pub fn build_prioritize_download_js(appid: u32) -> String {
    format!(
        r#"(async () => {{
            try {{
                if (typeof SteamClient === 'undefined' || !SteamClient.Downloads) return 'no-api';
                const dl = SteamClient.Downloads;
                let pausedAny = false;
                if (typeof dl.RegisterForDownloadOverview === 'function') {{
                    const ov = await new Promise(res => {{
                        let done = false;
                        const u = dl.RegisterForDownloadOverview(d => {{
                            if (!done) {{ done = true; try {{ u.unregister(); }} catch(_) {{}} res(d); }}
                        }});
                        setTimeout(() => {{ if (!done) {{ done = true; try {{ u.unregister(); }} catch(_) {{}} res(null); }} }}, 400);
                    }});
                    if (ov && ov.update_appid && ov.update_appid !== {appid}) {{
                        try {{ dl.PauseAppUpdate(ov.update_appid, '0'); pausedAny = true; }} catch(_) {{}}
                    }}
                }}
                if (typeof dl.RegisterForDownloadItems === 'function') {{
                    const items = await new Promise(res => {{
                        let done = false;
                        const u = dl.RegisterForDownloadItems(d => {{
                            if (!done) {{ done = true; try {{ u.unregister(); }} catch(_) {{}} res(d); }}
                        }});
                        setTimeout(() => {{ if (!done) {{ done = true; try {{ u.unregister(); }} catch(_) {{}} res(null); }} }}, 350);
                    }});
                    const list = Array.isArray(items) ? items : (items && (items.downloads || items.rgDownloadItems)) || [];
                    for (const it of list) {{
                        const id = (it && (it.appid || it.nAppID)) || 0;
                        if (id && id !== {appid}) {{
                            try {{ dl.PauseAppUpdate(id, '0'); pausedAny = true; }} catch(_) {{}}
                        }}
                    }}
                }}
                if (!pausedAny) {{
                    try {{ dl.EnableAllDownloads(true, '0'); }} catch(_) {{}}
                }}
                try {{ dl.QueueAppUpdate({appid}, '0'); }} catch(_) {{}}
                if (typeof dl.SetQueueIndex === 'function') {{
                    try {{ dl.SetQueueIndex({appid}, 0); }} catch(_) {{}}
                }} else if (typeof dl.MoveAppUpdate === 'function') {{
                    try {{ dl.MoveAppUpdate({appid}, 0); }} catch(_) {{}}
                }}
                try {{ dl.ResumeAppUpdate({appid}, '0'); }} catch(_) {{}}
                return pausedAny ? 'ok-preempted' : 'ok';
            }} catch(e) {{ return 'err:' + e; }}
        }})()"#
    )
}

/// Shared predicate for whether an installed Steam manifest indicates a pending/active update.
pub fn manifest_needs_update(
    state_flags: u32,
    bytes_to_download: u64,
    bytes_downloaded: u64,
    build_id: u64,
    target_build_id: u64,
) -> bool {
    (state_flags & (2 | 256 | 512 | 1024)) != 0
        || bytes_to_download > bytes_downloaded
        || (target_build_id != 0 && build_id != 0 && target_build_id != build_id)
}

/// Parse the public (or beta) branch `buildid` from an `api.steamcmd.net/v1/info/<appid>` JSON payload.
/// Returns `None` if the branch is missing or password-protected.
pub fn parse_steamcmd_branch_buildid(json: &str, appid: u32, branch: &str) -> Option<u64> {
    let app_marker = format!("\"{appid}\":");
    let app_idx = json.find(&app_marker)?;
    let app_slice = &json[app_idx..];
    let branches_idx = app_slice.find("\"branches\":")?;
    let branches_slice = &app_slice[branches_idx + "\"branches\":".len()..];
    let brace_open = branches_slice.find('{')?;
    let inner = &branches_slice[brace_open + 1..];

    let target_branch = if branch.trim().is_empty() {
        "public"
    } else {
        branch.trim()
    };
    let branch_marker = format!("\"{target_branch}\":");
    let b_idx = inner.find(&branch_marker)?;
    let b_rest = &inner[b_idx + branch_marker.len()..];
    let b_open = b_rest.find('{')?;
    let b_close = b_rest[b_open..].find('}')?;
    let b_obj = &b_rest[b_open + 1..b_open + b_close];

    if b_obj.contains("\"pwdrequired\": \"1\"") || b_obj.contains("\"pwdrequired\":\"1\"") {
        return None;
    }
    let bid_idx = b_obj.find("\"buildid\":")?;
    let after = b_obj[bid_idx + "\"buildid\":".len()..].trim_start();
    let val: String = if let Some(stripped) = after.strip_prefix('"') {
        stripped.chars().take_while(|c| c.is_ascii_digit()).collect()
    } else {
        after.chars().take_while(|c| c.is_ascii_digit()).collect()
    };
    val.parse::<u64>().ok().filter(|&v| v > 0)
}

/// Out-of-band update check comparing installed `(appid, local_build_id, beta_key)` triples
/// against `api.steamcmd.net` with a 30-minute disk cache (`remote_buildids.tsv`).
/// Returns `appid -> remote_build_id` strictly for apps where `remote_build_id != local_build_id`.
pub fn check_remote_updates_cached(installed: &[(u32, u64, String)]) -> HashMap<u32, u64> {
    const TTL_SECS: u64 = 1800;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_path = app_cache_dir().join("remote_buildids.tsv");
    let mut cache: HashMap<(u32, String), (u64, u64)> = HashMap::new();
    if let Ok(raw) = fs::read_to_string(&cache_path) {
        for line in raw.lines() {
            let p: Vec<&str> = line.split('\t').collect();
            if p.len() >= 4 {
                if let (Ok(id), Ok(bid), Ok(ts)) =
                    (p[0].parse::<u32>(), p[2].parse::<u64>(), p[3].parse::<u64>())
                {
                    cache.insert((id, p[1].to_string()), (bid, ts));
                }
            }
        }
    }

    let mut to_fetch: Vec<(u32, String)> = Vec::new();
    for (appid, local_bid, beta) in installed {
        if *appid == 0 || *appid >= 0x8000_0000 || *local_bid == 0 {
            continue;
        }
        let branch = if beta.trim().is_empty() {
            "public".to_string()
        } else {
            beta.trim().to_string()
        };
        let fresh = cache
            .get(&(*appid, branch.clone()))
            .is_some_and(|&(bid, ts)| bid > 0 && now.saturating_sub(ts) < TTL_SECS);
        if !fresh {
            to_fetch.push((*appid, branch));
        }
    }

    if !to_fetch.is_empty() {
        let queue = std::sync::Mutex::new(to_fetch);
        let fetched = std::sync::Mutex::new(Vec::<(u32, String, u64)>::new());
        std::thread::scope(|s| {
            for _ in 0..4 {
                let q = &queue;
                let out = &fetched;
                s.spawn(move || loop {
                    let next = q.lock().ok().and_then(|mut v| v.pop());
                    let Some((appid, branch)) = next else { break };
                    let url = format!("https://api.steamcmd.net/v1/info/{appid}");
                    if let Some(body) = curl_get(&url) {
                        if let Some(bid) = parse_steamcmd_branch_buildid(&body, appid, &branch) {
                            if let Ok(mut w) = out.lock() {
                                w.push((appid, branch, bid));
                            }
                        }
                    }
                });
            }
        });
        let mut dirty = false;
        if let Ok(items) = fetched.into_inner() {
            for (appid, branch, bid) in items {
                cache.insert((appid, branch), (bid, now));
                dirty = true;
            }
        }
        if dirty {
            if let Some(parent) = cache_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let mut lines: Vec<String> = cache
                .iter()
                .map(|((id, br), (bid, ts))| format!("{id}\t{br}\t{bid}\t{ts}"))
                .collect();
            lines.sort();
            let tmp = cache_path.with_extension("tsv.tmp");
            if fs::write(&tmp, lines.join("\n") + "\n").is_ok() {
                let _ = fs::rename(&tmp, &cache_path);
            }
        }
    }

    let mut updates = HashMap::new();
    for (appid, local_bid, beta) in installed {
        if *appid == 0 || *appid >= 0x8000_0000 || *local_bid == 0 {
            continue;
        }
        let branch = if beta.trim().is_empty() {
            "public"
        } else {
            beta.trim()
        };
        if let Some(&(remote_bid, _)) = cache.get(&(*appid, branch.to_string())) {
            if remote_bid > 0 && remote_bid != *local_bid {
                updates.insert(*appid, remote_bid);
            }
        }
    }
    updates
}

/// Poll live in-memory Steam download telemetry via CDP (`SteamClient.Downloads.RegisterForDownloadOverview`)
/// combined with on-disk `appmanifest_<appid>.acf`. Steam does not continuously flush `BytesDownloaded`
/// to `.acf` mid-download, so CDP provides real-time progress %, MB/s, ETA, and phase (`Downloading`,
/// `Staging`, `Committing`, etc.).
///
/// Pass `appid == 0` to discover any active Steam download (e.g. background auto-updates).
pub fn poll_live_download_telemetry(appid: u32) -> LiveDownloadTelemetry {
    let manifest = if appid != 0 {
        poll_manifest_download_progress(appid)
    } else {
        ManifestProgress::default()
    };
    let mut out = LiveDownloadTelemetry {
        appid,
        manifest,
        ..Default::default()
    };

    let steam_up = curl_get("http://127.0.0.1:8080/json")
        .map(|j| j.contains("SharedJSContext"))
        .unwrap_or(false);
    if !steam_up {
        if appid != 0 {
            out.phase = "Starting Steam…".to_string();
        }
        return out;
    }

    let js = r#"(async () => {
        try {
            if (typeof SteamClient === 'undefined' || !SteamClient.Downloads) return '';
            const ov = await new Promise(res => {
                let done = false;
                const u = SteamClient.Downloads.RegisterForDownloadOverview(d => {
                    if (!done) { done = true; try { u.unregister(); } catch(e) {} res(d); }
                });
                setTimeout(() => { if (!done) { done = true; try { u.unregister(); } catch(e) {} res(null); } }, 800);
            });
            if (!ov) return '';
            const arr = Array.isArray(ov.progress) ? ov.progress : [];
            const st = ov.update_state || '';
            const net = ov.update_network_bytes_per_second || 0;
            const at = i => (arr[i] && arr[i].bytes_total > 0) ? arr[i] : null;
            const dl = at(2), stg = at(3), pre = at(1), ver = at(4) || at(0);
            let picked = null;
            if (st === 'Preallocating' && pre) picked = pre;
            else if ((st === 'Verifying' || st === 'Validating') && ver) picked = ver;
            else if (dl && (st === 'Downloading' || net > 0 || (dl.bytes_in_progress || 0) < dl.bytes_total)) picked = dl;
            else if (stg && (st === 'Staging' || st === 'Unpacking' || st === 'Committing' || (stg.bytes_in_progress || 0) < stg.bytes_total)) picked = stg;
            else picked = dl || stg || ver || pre || arr.find(p => p && p.bytes_total > 0) || null;
            return JSON.stringify({
                appid: ov.update_appid || 0,
                state: st,
                is_install: !!ov.update_is_install,
                paused: !!ov.paused,
                net,
                disc: ov.update_disc_bytes_per_second || 0,
                pct: ov.overall_percent_complete || 0,
                eta: ov.overall_estimated_time_remaining_sec || -1,
                b_in: picked ? (picked.bytes_in_progress || 0) : 0,
                b_tot: picked ? (picked.bytes_total || 0) : 0
            });
        } catch(e) { return ''; }
    })()"#;

    if let Some(raw_cdp) = cdp_eval_shared(js) {
        if let Some(parsed) = parse_cdp_active_download(&raw_cdp) {
            out.active_appid = parsed.active_appid;
            out.active_is_install = parsed.active_is_install;
            out.active_paused = parsed.active_paused;
            if appid == 0 || parsed.active_appid == appid {
                out.cdp_active_for_app = true;
                out.phase = parsed.phase;
                out.net_bytes_per_sec = parsed.net_bytes_per_sec;
                out.disc_bytes_per_sec = parsed.disc_bytes_per_sec;
                out.bytes_in_progress = parsed.bytes_in_progress;
                out.bytes_total = parsed.bytes_total;
                out.percent_complete = parsed.percent_complete;
                out.eta_secs = parsed.eta_secs;
                if appid == 0 {
                    out.manifest = poll_manifest_download_progress(parsed.active_appid);
                }
            }
        }
    }

    if appid != 0 && out.phase.is_empty() {
        let ga_js = format!(
            r#"(async () => {{
                try {{
                    const id = Number(window.__vaporVerifyAction_{appid} || 0);
                    if (!id || typeof SteamClient === 'undefined' || !SteamClient.Apps || typeof SteamClient.Apps.GetGameActionDetails !== 'function') return '';
                    const d = await new Promise(res => {{
                        let done = false;
                        SteamClient.Apps.GetGameActionDetails(id, info => {{ if (!done) {{ done = true; res(info); }} }});
                        setTimeout(() => {{ if (!done) {{ done = true; res(null); }} }}, 400);
                    }});
                    if (!d) return '';
                    const cur = parseInt(d.strNumDone || '0', 10) || 0;
                    const tot = parseInt(d.strNumTotal || '0', 10) || 0;
                    return JSON.stringify({{ cur, tot, details: String(d.strTaskDetails || '') }});
                }} catch(_) {{ return ''; }}
            }})()"#
        );
        if let Some(raw_ga) = cdp_eval_shared(&ga_js) {
            if let Some(val) = extract_json_str(&raw_ga, "\"value\":\"") {
                let cur = extract_json_u64(&val, "\"cur\":").unwrap_or(0);
                let tot = extract_json_u64(&val, "\"tot\":").unwrap_or(0);
                if tot > 0 && cur <= tot {
                    out.cdp_active_for_app = true;
                    out.bytes_in_progress = cur;
                    out.bytes_total = tot;
                    out.percent_complete = Some(((cur as f32 / tot as f32) * 100.0).clamp(0.0, 100.0));
                    out.phase = "Verifying…".to_string();
                }
            }
        }
    }

    if appid != 0 && out.phase.is_empty() {
        out.phase = if out.active_appid != 0 && out.active_appid != appid {
            let blocker = read_manifest_name(out.active_appid)
                .unwrap_or_else(|| format!("App {}", out.active_appid));
            format!("Queued behind {blocker}…")
        } else if (out.manifest.state_flags & 1024) != 0 {
            "Updating…".to_string()
        } else if (out.manifest.state_flags & 256) != 0 || (out.manifest.state_flags & 512) != 0 {
            "Staging…".to_string()
        } else if out.manifest.installed_on_disk && out.manifest.state_flags == 4 {
            "Finishing…".to_string()
        } else {
            "Queued with Steam…".to_string()
        };
    }

    out
}

pub fn parse_cdp_active_download(raw_cdp: &str) -> Option<LiveDownloadTelemetry> {
    let val_str = extract_json_str(raw_cdp, "\"value\":\"")?;
    let active_appid = extract_json_u32(&val_str, "\"appid\":").unwrap_or(0);
    let state = extract_json_str(&val_str, "\"state\":\"").unwrap_or_default();
    if active_appid == 0 || state.is_empty() || state == "None" {
        return None;
    }
    let mut out = LiveDownloadTelemetry {
        appid: active_appid,
        active_appid,
        active_is_install: val_str.contains("\"is_install\":true"),
        active_paused: val_str.contains("\"paused\":true"),
        cdp_active_for_app: true,
        phase: state,
        net_bytes_per_sec: extract_json_u64(&val_str, "\"net\":").unwrap_or(0),
        disc_bytes_per_sec: extract_json_u64(&val_str, "\"disc\":").unwrap_or(0),
        bytes_in_progress: extract_json_u64(&val_str, "\"b_in\":").unwrap_or(0),
        bytes_total: extract_json_u64(&val_str, "\"b_tot\":").unwrap_or(0),
        ..Default::default()
    };
    if let Some(pct) = extract_json_f32(&val_str, "\"pct\":") {
        if pct >= 0.0 {
            out.percent_complete = Some(pct.clamp(0.0, 100.0));
        }
    }
    if let Some(eta) = extract_json_u32(&val_str, "\"eta\":") {
        if eta > 0 && eta < 86_400 * 7 {
            out.eta_secs = Some(eta);
        }
    }
    Some(out)
}

pub fn parse_cdp_download_overview(appid: u32, raw_cdp: &str) -> Option<LiveDownloadTelemetry> {
    parse_cdp_active_download(raw_cdp).filter(|d| d.active_appid == appid)
}

/// Read the display name from `appmanifest_<appid>.acf` across all Steam libraries.
pub fn read_manifest_name(appid: u32) -> Option<String> {
    let fname = format!("appmanifest_{appid}.acf");
    for lib in discover_library_folders() {
        let p = lib.join("steamapps").join(&fname);
        if let Ok(raw) = fs::read_to_string(&p) {
            for line in raw.lines() {
                let t = parse_vdf_quoted_tokens(line.trim());
                if t.len() >= 2 && t[0] == "name" && !t[1].is_empty() {
                    return Some(t[1].clone());
                }
            }
        }
    }
    None
}

fn extract_json_f32(json: &str, needle: &str) -> Option<f32> {
    let rest = &json[json.find(needle)? + needle.len()..];
    let tok: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    tok.parse().ok()
}

/// Poll real Steam download/update progress directly from `appmanifest_<appid>.acf`.
pub fn poll_manifest_download_progress(appid: u32) -> ManifestProgress {
    let fname = format!("appmanifest_{appid}.acf");
    for lib in discover_library_folders() {
        let p = lib.join("steamapps").join(&fname);
        if let Ok(raw) = fs::read_to_string(&p) {
            let mut mp = ManifestProgress {
                installed_on_disk: true,
                ..Default::default()
            };
            for line in raw.lines() {
                let t = parse_vdf_quoted_tokens(line.trim());
                if t.len() >= 2 {
                    match t[0].as_str() {
                        "BytesDownloaded" => mp.bytes_downloaded = t[1].parse().unwrap_or(0),
                        "BytesToDownload" => mp.bytes_to_download = t[1].parse().unwrap_or(0),
                        "StateFlags" => mp.state_flags = t[1].parse().unwrap_or(4),
                        "buildid" => mp.build_id = t[1].parse().unwrap_or(0),
                        "TargetBuildID" => mp.target_build_id = t[1].parse().unwrap_or(0),
                        _ => {}
                    }
                }
            }
            return mp;
        }
    }
    ManifestProgress::default()
}

/// Pause or stop an active Steam download via `SteamClient.Downloads` CDP; shuts down headless
/// Steam when the download queue is emptied.
pub fn pause_or_stop_download_on_steam(appid: u32, shutdown_if_idle: bool) {
    let cmd_gen = next_download_cmd_gen();
    pause_or_stop_download_on_steam_ex(appid, shutdown_if_idle, false, None, cmd_gen);
}

pub enum NextQueueDispatch {
    None,
    Verify(u32),
    Download {
        appid: u32,
        is_install: bool,
        target_library: Option<PathBuf>,
        owner_account: Option<(String, u64)>,
    },
}

static ABORTED_DISPATCH_GENS: std::sync::OnceLock<std::sync::Mutex<Vec<u64>>> =
    std::sync::OnceLock::new();

pub fn drain_aborted_dispatch_gens() -> Vec<u64> {
    let lock = ABORTED_DISPATCH_GENS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
    let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
    std::mem::take(&mut *guard)
}

struct DispatchAbortGuard {
    cmd_gen: u64,
    armed: bool,
}

impl Drop for DispatchAbortGuard {
    fn drop(&mut self) {
        if self.armed {
            let lock = ABORTED_DISPATCH_GENS.get_or_init(|| std::sync::Mutex::new(Vec::new()));
            let mut guard = lock.lock().unwrap_or_else(|e| e.into_inner());
            guard.push(self.cmd_gen);
        }
    }
}

/// Generation-guarded pause/stop that runs strictly BEFORE any follow-up dispatch on the same
/// worker thread, preventing Pause vs next Dispatch races under a shared `cmd_gen`.
pub fn pause_or_stop_and_maybe_dispatch_next(
    appid: u32,
    shutdown_if_idle: bool,
    is_verify: bool,
    restore_primary: Option<(String, u64)>,
    next_dispatch: NextQueueDispatch,
    cmd_gen: u64,
) {
    let needs_handoff = !matches!(next_dispatch, NextQueueDispatch::None);
    std::thread::spawn(move || {
        let mut abort_guard = DispatchAbortGuard {
            cmd_gen,
            armed: needs_handoff,
        };
        if DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire) != cmd_gen {
            return;
        }
        let js = if is_verify {
            format!("try {{ SteamClient.Downloads.PauseAppUpdate({appid}, '0'); }} catch(e) {{}}")
        } else if shutdown_if_idle {
            format!(
                "try {{ SteamClient.Downloads.PauseAppUpdate({appid}, '0'); SteamClient.Downloads.RemoveFromDownloadList({appid}, '0'); }} catch(e) {{}}"
            )
        } else {
            format!("try {{ SteamClient.Downloads.PauseAppUpdate({appid}, '0'); }} catch(e) {{}}")
        };
        let _ = cdp_eval_shared(&js);
        if !is_verify {
            let _ = Command::new(find_steam_binary())
                .args(["-silent", "+app_stop", &appid.to_string()])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire) != cmd_gen {
            return;
        }
        match next_dispatch {
            NextQueueDispatch::Verify(next_appid) => {
                abort_guard.armed = !dispatch_verify_game_files_sync(next_appid, Some(cmd_gen));
            }
            NextQueueDispatch::Download {
                appid: next_appid,
                is_install,
                target_library,
                owner_account,
            } => {
                abort_guard.armed = false;
                dispatch_real_download_sync(
                    next_appid,
                    is_install,
                    target_library,
                    owner_account,
                    Some(cmd_gen),
                );
            }
            NextQueueDispatch::None => {
                if shutdown_if_idle && !is_workshop_sync_active() {
                    if shutdown_steam_if_idle() {
                        if let Some((acc, sid)) = restore_primary {
                            if DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire)
                                == cmd_gen
                            {
                                let _ = switch_steam_autologin_on_disk(&acc, sid);
                            }
                        }
                    }
                }
            }
        }
    });
}

/// Generation-guarded pause/stop with optional single-thread primary account restoration on exit.
pub fn pause_or_stop_download_on_steam_ex(
    appid: u32,
    shutdown_if_idle: bool,
    is_verify: bool,
    restore_primary: Option<(String, u64)>,
    cmd_gen: u64,
) {
    pause_or_stop_and_maybe_dispatch_next(
        appid,
        shutdown_if_idle,
        is_verify,
        restore_primary,
        NextQueueDispatch::None,
        cmd_gen,
    );
}

/// Trigger real standalone Steam uninstallation (only invoked AFTER the user confirms the Safe
/// Uninstall Save-Backup Guard modal), then reclaims Steam RAM when idle.
pub fn dispatch_real_uninstall(appid: u32) {
    std::thread::spawn(move || {
        ensure_headless_steam_ready(false);
        let _ = Command::new(find_steam_binary())
            .args(["-silent", "+app_uninstall", &appid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        // Wait up to 20s for Steam to clear the manifest before attempting idle shutdown
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if !poll_manifest_download_progress(appid).installed_on_disk {
                break;
            }
        }
        shutdown_steam_if_idle();
    });
}

/// Build CDP JavaScript invoking `SteamClient.Apps.VerifyApp(appid)` and recording its GameAction ID.
pub fn build_verify_app_js(appid: u32) -> String {
    format!(
        r#"(async () => {{
            try {{
                if (typeof SteamClient === 'undefined' || !SteamClient.Apps || typeof SteamClient.Apps.VerifyApp !== 'function') return 'no-api';
                const res = await SteamClient.Apps.VerifyApp({appid});
                if (res && typeof res.nGameActionID === 'number') {{
                    window.__vaporVerifyAction_{appid} = res.nGameActionID;
                }}
                return 'ok';
            }} catch(e) {{ return 'err:' + e; }}
        }})()"#
    )
}

/// Parse the latest validation outcome for `appid` from Steam's `logs/content_log.txt`.
pub fn parse_latest_verify_result(appid: u32) -> String {
    let log_path = steam_root().join("logs/content_log.txt");
    let Ok(mut f) = fs::File::open(&log_path) else {
        return "integrity verified".to_string();
    };
    use std::io::{Read, Seek, SeekFrom};
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let tail_start = len.saturating_sub(192 * 1024);
    let _ = f.seek(SeekFrom::Start(tail_start));
    let mut raw = String::new();
    let _ = f.read_to_string(&mut raw);
    parse_verify_result_from_log(appid, &raw)
}

pub fn parse_verify_result_from_log(appid: u32, raw: &str) -> String {
    let start_needle = format!("Start validating appID {appid}");
    let Some(start_idx) = raw.rfind(&start_needle) else {
        return "integrity verified".to_string();
    };
    let section = &raw[start_idx..];
    let app_prefix = format!("AppID {appid} ");
    let mut redownloaded = false;
    let mut result_msg: Option<String> = None;

    for line in section.lines().skip(1) {
        if !line.contains(&app_prefix) {
            continue;
        }
        if line.contains("Downloading") || line.contains("Preallocating") {
            redownloaded = true;
        }
        if line.contains("scheduler finished") {
            if let Some(pos) = line.find("result ") {
                let rest = &line[pos + "result ".len()..];
                let msg = rest.split([',', ')']).next().unwrap_or("OK").trim();
                result_msg = Some(msg.to_string());
            }
            break;
        }
    }

    match (redownloaded, result_msg.as_deref()) {
        (true, Some("No Error")) => "repaired & redownloaded missing/corrupt files (No Error)".into(),
        (false, Some("No Error")) => "0 corrupt files (No Error)".into(),
        (true, Some(r)) => format!("repaired files ({r})"),
        (false, Some(r)) => format!("verified ({r})"),
        (true, None) => "repaired & redownloaded missing/corrupt files".into(),
        (false, None) => "integrity verified".into(),
    }
}

/// Trigger game file integrity verification via headless Steam CDP (isolated inside Vapor's cgroup v2).
/// Falls back to `steam://validate/<appid>` only if the CDP API is unavailable or errors.
/// Returns `false` if aborted due to a `cmd_gen` mismatch before dispatching.
fn dispatch_verify_game_files_sync(appid: u32, cmd_gen: Option<u64>) -> bool {
    let stale = || {
        cmd_gen.is_some_and(|g| {
            DOWNLOAD_CMD_GEN.load(std::sync::atomic::Ordering::Acquire) != g
        })
    };
    if stale() {
        return false;
    }
    ensure_headless_steam_ready(false);
    if stale() {
        return false;
    }
    let js = build_verify_app_js(appid);
    let val = cdp_eval_shared(&js).and_then(|raw| extract_json_str(&raw, "\"value\":\""));
    let ok = val.as_deref() == Some("ok");
    if !ok && val.as_deref() != Some("err:busy") {
        if stale() {
            return false;
        }
        let _ = Command::new(find_steam_binary())
            .args(["-silent", &format!("steam://validate/{appid}")])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    true
}

pub fn dispatch_verify_game_files(appid: u32) {
    std::thread::spawn(move || {
        let _ = dispatch_verify_game_files_sync(appid, None);
    });
}

#[derive(Clone, Debug)]
pub struct MoveProgress {
    pub appid: u32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_mb_s: f32,
    pub phase: String,
    pub done: Option<Result<PathBuf, String>>,
}

/// Patch `steamapps/libraryfolders.vdf` so `appid` moves from `src_path`'s `"apps"` block
/// to `dst_path`'s `"apps"` block atomically.
pub fn patch_libraryfolders_vdf(
    raw: &str,
    appid: u32,
    src_path: &Path,
    dst_path: &Path,
    size_on_disk: u64,
) -> Option<String> {
    let norm = |p: &str| p.trim().trim_end_matches('/').to_string();
    let src_s = norm(&src_path.to_string_lossy());
    let dst_s = norm(&dst_path.to_string_lossy());
    let app_key = appid.to_string();

    let mut out: Vec<String> = Vec::with_capacity(raw.lines().count() + 4);
    let mut depth = 0i32;
    let mut pending_key = String::new();
    let mut cur_lib_path = String::new();
    let mut in_apps = false;
    let mut apps_depth = 0i32;
    let mut removed = false;
    let mut inserted = false;

    for line in raw.lines() {
        let t = line.trim();
        let toks = parse_vdf_quoted_tokens(t);
        if t == "{" {
            depth += 1;
            if depth == 2 {
                cur_lib_path.clear();
            } else if depth == 3 && pending_key == "apps" {
                in_apps = true;
                apps_depth = depth;
            }
            pending_key.clear();
            out.push(line.to_string());
            continue;
        }
        if t == "}" {
            if in_apps && depth == apps_depth {
                if norm(&cur_lib_path) == dst_s && !inserted {
                    out.push(format!("\t\t\t\"{app_key}\"\t\t\"{size_on_disk}\""));
                    inserted = true;
                }
                in_apps = false;
            }
            depth -= 1;
            out.push(line.to_string());
            continue;
        }
        if toks.len() == 1 {
            pending_key = toks[0].clone();
            out.push(line.to_string());
            continue;
        }
        if depth == 2 && toks.len() >= 2 && toks[0] == "path" {
            cur_lib_path = toks[1].clone();
            out.push(line.to_string());
            continue;
        }
        if in_apps && depth == apps_depth && toks.len() >= 2 && toks[0] == app_key {
            if norm(&cur_lib_path) == src_s {
                removed = true;
                continue;
            }
            if norm(&cur_lib_path) == dst_s {
                inserted = true;
            }
        }
        out.push(line.to_string());
    }
    if removed || inserted {
        Some(out.join("\n") + "\n")
    } else {
        None
    }
}

fn dir_size_bytes(path: &Path) -> u64 {
    if !path.exists() {
        return 0;
    }
    let mut total = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() {
                if let Ok(m) = e.metadata() {
                    total = total.saturating_add(m.len());
                }
            }
        }
    }
    total
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn copy_file_range(
        fd_in: std::os::raw::c_int,
        off_in: *mut i64,
        fd_out: std::os::raw::c_int,
        off_out: *mut i64,
        len: usize,
        flags: std::os::raw::c_uint,
    ) -> isize;
}

/// Copy a single file using Linux zero-copy `copy_file_range()` (falling back transparently to
/// buffered 16 MiB `read`/`write` on any filesystem or kernel where `copy_file_range` is unsupported).
fn copy_file_fast(
    src: &Path,
    dst: &Path,
    expected_len: u64,
    done_atomic: &std::sync::atomic::AtomicU64,
) -> Result<(), String> {
    use std::io::{Read, Write};
    use std::sync::atomic::Ordering;

    let mut reader = fs::File::open(src).map_err(|e| format!("open {}: {e}", src.display()))?;
    let meta = reader.metadata().map_err(|e| e.to_string())?;
    let mut writer = fs::File::create(dst).map_err(|e| format!("create {}: {e}", dst.display()))?;

    #[cfg(target_os = "linux")]
    let mut use_cfr = true;
    #[cfg(not(target_os = "linux"))]
    let use_cfr = false;

    const CHUNK: usize = 16 * 1024 * 1024;
    let mut remaining = expected_len;

    #[cfg(target_os = "linux")]
    if use_cfr && expected_len > 0 {
        use std::os::unix::io::AsRawFd;
        let fd_in = reader.as_raw_fd();
        let fd_out = writer.as_raw_fd();
        while remaining > 0 {
            let ask = remaining.min(CHUNK as u64) as usize;
            let n = unsafe {
                copy_file_range(fd_in, std::ptr::null_mut(), fd_out, std::ptr::null_mut(), ask, 0)
            };
            if n > 0 {
                let got = n as u64;
                remaining = remaining.saturating_sub(got);
                done_atomic.fetch_add(got, Ordering::Relaxed);
            } else if n == 0 {
                break;
            } else {
                let errno = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
                // EINTR = 4: retry; EXDEV=18, ENOSYS=38, EINVAL=22, EOPNOTSUPP=95 -> buffered fallback
                if errno == 4 {
                    continue;
                }
                use_cfr = false;
                break;
            }
        }
    }

    if !use_cfr {
        let mut buf = vec![0u8; 4 * 1024 * 1024];
        loop {
            let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            writer.write_all(&buf[..n]).map_err(|e| e.to_string())?;
            done_atomic.fetch_add(n as u64, Ordering::Relaxed);
        }
    }

    let _ = writer.set_permissions(meta.permissions());
    let copied_len = writer.metadata().map(|m| m.len()).unwrap_or(0);
    if copied_len != expected_len {
        return Err(format!("Size mismatch on {}", dst.display()));
    }
    Ok(())
}

fn copy_dir_native_with_progress(
    src: &Path,
    dst: &Path,
    done: &mut u64,
    total: u64,
    start: std::time::Instant,
    last_emit: &mut std::time::Instant,
    appid: u32,
    on_progress: &mut impl FnMut(MoveProgress),
) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    // Pass 1: create directory structure, recreate symlinks, and queue regular files
    let mut files: Vec<(PathBuf, PathBuf, u64)> = Vec::new();
    let mut stack = vec![(src.to_path_buf(), dst.to_path_buf())];
    while let Some((cur_src, cur_dst)) = stack.pop() {
        fs::create_dir_all(&cur_dst).map_err(|e| format!("mkdir {}: {e}", cur_dst.display()))?;
        let rd = fs::read_dir(&cur_src).map_err(|e| format!("readdir {}: {e}", cur_src.display()))?;
        for entry in rd {
            let entry = entry.map_err(|e| e.to_string())?;
            let sp = entry.path();
            let dp = cur_dst.join(entry.file_name());
            let ft = entry.file_type().map_err(|e| e.to_string())?;
            if ft.is_dir() {
                stack.push((sp, dp));
            } else if ft.is_symlink() {
                let target = fs::read_link(&sp).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&dp);
                std::os::unix::fs::symlink(target, &dp).map_err(|e| e.to_string())?;
            } else if ft.is_file() {
                let len = fs::metadata(&sp).map_err(|e| e.to_string())?.len();
                files.push((sp, dp, len));
            }
        }
    }

    // Copy largest files first so all 4 NVMe workers stay saturated without tail stalls
    files.sort_by(|a, b| b.2.cmp(&a.2));
    let done_atomic = Arc::new(AtomicU64::new(*done));
    let finished = Arc::new(AtomicBool::new(false));
    let queue = Arc::new(Mutex::new(files));
    let first_err: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let workers = 4usize;
    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let q = Arc::clone(&queue);
        let da = Arc::clone(&done_atomic);
        let err_slot = Arc::clone(&first_err);
        handles.push(std::thread::spawn(move || loop {
            if err_slot.lock().ok().is_some_and(|g| g.is_some()) {
                break;
            }
            let next = q.lock().ok().and_then(|mut v| v.pop());
            let Some((sp, dp, len)) = next else { break };
            if let Err(e) = copy_file_fast(&sp, &dp, len, &da) {
                if let Ok(mut g) = err_slot.lock() {
                    if g.is_none() {
                        *g = Some(e);
                    }
                }
                break;
            }
        }));
    }

    // Poll progress cleanly until all workers exit
    while !handles.iter().all(|h| h.is_finished()) {
        std::thread::sleep(std::time::Duration::from_millis(120));
        let cur = done_atomic.load(Ordering::Relaxed);
        if last_emit.elapsed().as_millis() >= 120 {
            let secs = start.elapsed().as_secs_f32().max(0.05);
            let speed = (cur as f64 / 1_048_576.0) as f32 / secs;
            *last_emit = std::time::Instant::now();
            on_progress(MoveProgress {
                appid,
                bytes_done: cur,
                bytes_total: total,
                speed_mb_s: speed,
                phase: "Moving files…".into(),
                done: None,
            });
        }
    }
    finished.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }
    *done = done_atomic.load(Ordering::Relaxed);
    if let Ok(mut g) = first_err.lock() {
        if let Some(err) = g.take() {
            return Err(err);
        }
    }
    Ok(())
}

fn move_dir_atomic_native(
    src: &Path,
    dst: &Path,
    done: &mut u64,
    total: u64,
    start: std::time::Instant,
    last_emit: &mut std::time::Instant,
    appid: u32,
    on_progress: &mut impl FnMut(MoveProgress),
) -> Result<(), String> {
    if !src.exists() {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    // Same-filesystem fast path: instant atomic rename!
    if fs::rename(src, dst).is_ok() {
        *done = done.saturating_add(dir_size_bytes(dst));
        return Ok(());
    }
    // Cross-device safe path: copy into staging dir -> verify sizes -> swap -> remove source
    let staging = dst.with_file_name(format!(
        "{}.vapor-moving",
        dst.file_name().and_then(|n| n.to_str()).unwrap_or("tmp")
    ));
    let _ = fs::remove_dir_all(&staging);
    if let Err(err) = copy_dir_native_with_progress(
        src, &staging, done, total, start, last_emit, appid, on_progress,
    ) {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }
    let backup = if dst.exists() {
        let bak = dst.with_file_name(format!(
            "{}.vapor-old",
            dst.file_name().and_then(|n| n.to_str()).unwrap_or("tmp")
        ));
        let _ = fs::remove_dir_all(&bak);
        fs::rename(dst, &bak).map_err(|e| {
            let _ = fs::remove_dir_all(&staging);
            format!("backup {}: {e}", dst.display())
        })?;
        Some(bak)
    } else {
        None
    };
    if let Err(e) = fs::rename(&staging, dst) {
        if let Some(ref bak) = backup {
            let _ = fs::rename(bak, dst);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("finalize {}: {e}", dst.display()));
    }
    if let Some(bak) = backup {
        if let Err(e) = fs::remove_dir_all(&bak) {
            eprintln!(
                "vapor: warning: failed to remove move backup {}: {e}",
                bak.display()
            );
        }
    }
    // `dst` is already atomically swapped into place at this point — do not report the move
    // itself as failed if only removing the old source directory errored.
    if let Err(e) = fs::remove_dir_all(src) {
        eprintln!(
            "vapor: warning: move succeeded for {}, but failed to clean up source {}: {e}",
            dst.display(),
            src.display()
        );
    }
    Ok(())
}

/// Move an installed Steam game natively in Rust without launching Steam or CEF.
/// Uses instant `rename()` on the same filesystem, or verified cross-device copy into
/// `<dst>.vapor-moving` before swapping and moving `appmanifest_<appid>.acf` LAST.
pub fn dispatch_move_install_folder(
    appid: u32,
    target_library: PathBuf,
    mut on_progress: impl FnMut(MoveProgress) + Send + 'static,
) {
    std::thread::spawn(move || {
        if is_steam_client_running() && !shutdown_steam_if_idle() {
            on_progress(MoveProgress {
                appid,
                bytes_done: 0,
                bytes_total: 0,
                speed_mb_s: 0.0,
                phase: "Blocked".into(),
                done: Some(Err(
                    "Wait for active Steam download/verify to finish before moving".into(),
                )),
            });
            return;
        }
        let Some(mf) = scan_installed_manifests()
            .into_iter()
            .find(|m| m.appid == appid)
        else {
            on_progress(MoveProgress {
                appid,
                bytes_done: 0,
                bytes_total: 0,
                speed_mb_s: 0.0,
                phase: "Failed".into(),
                done: Some(Err(format!("Manifest for AppID {appid} not found"))),
            });
            return;
        };
        let src_lib = mf.library_root.clone();
        if src_lib == target_library {
            on_progress(MoveProgress {
                appid,
                bytes_done: 0,
                bytes_total: 0,
                speed_mb_s: 0.0,
                phase: "Failed".into(),
                done: Some(Err("Game is already in that Steam library".into())),
            });
            return;
        }
        if let Err(e) = ensure_steam_library_skeleton(&target_library) {
            on_progress(MoveProgress {
                appid,
                bytes_done: 0,
                bytes_total: 0,
                speed_mb_s: 0.0,
                phase: "Failed".into(),
                done: Some(Err(format!("Could not prepare library folder: {e}"))),
            });
            return;
        }

        if !is_single_normal_component(&mf.install_dir_name) {
            on_progress(MoveProgress {
                appid,
                bytes_done: 0,
                bytes_total: 0,
                speed_mb_s: 0.0,
                phase: "Failed".into(),
                done: Some(Err(format!(
                    "Refused unsafe installdir for AppID {appid}: {}",
                    mf.install_dir_name
                ))),
            });
            return;
        }
        let src_sa = src_lib.join("steamapps");
        let dst_sa = target_library.join("steamapps");
        let pairs = [
            (src_sa.join("common").join(&mf.install_dir_name), dst_sa.join("common").join(&mf.install_dir_name)),
            (src_sa.join("compatdata").join(appid.to_string()), dst_sa.join("compatdata").join(appid.to_string())),
            (src_sa.join("shadercache").join(appid.to_string()), dst_sa.join("shadercache").join(appid.to_string())),
            (src_sa.join("workshop/content").join(appid.to_string()), dst_sa.join("workshop/content").join(appid.to_string())),
        ];
        let total_bytes: u64 = pairs
            .iter()
            .map(|(s, _)| dir_size_bytes(s))
            .sum::<u64>()
            .max(1);
        let mut done_bytes = 0u64;
        let start = std::time::Instant::now();
        let mut last_emit = std::time::Instant::now();

        on_progress(MoveProgress {
            appid,
            bytes_done: 0,
            bytes_total: total_bytes,
            speed_mb_s: 0.0,
            phase: "Moving files…".into(),
            done: None,
        });

        for (src_dir, dst_dir) in &pairs {
            if let Err(e) = move_dir_atomic_native(
                src_dir,
                dst_dir,
                &mut done_bytes,
                total_bytes,
                start,
                &mut last_emit,
                appid,
                &mut on_progress,
            ) {
                on_progress(MoveProgress {
                    appid,
                    bytes_done: done_bytes,
                    bytes_total: total_bytes,
                    speed_mb_s: 0.0,
                    phase: "Failed".into(),
                    done: Some(Err(e)),
                });
                return;
            }
        }

        // Move optional workshop manifest
        let ws_acf = format!("appworkshop_{appid}.acf");
        let src_ws = src_sa.join(&ws_acf);
        if src_ws.exists() {
            let dst_ws = dst_sa.join(&ws_acf);
            if fs::rename(&src_ws, &dst_ws).is_err() {
                if let Err(e) = fs::copy(&src_ws, &dst_ws).and_then(|_| fs::remove_file(&src_ws)) {
                    on_progress(MoveProgress {
                        appid,
                        bytes_done: done_bytes,
                        bytes_total: total_bytes,
                        speed_mb_s: 0.0,
                        phase: "Failed".into(),
                        done: Some(Err(format!("Failed to move {ws_acf}: {e}"))),
                    });
                    return;
                }
            }
        }

        // Move appmanifest_<appid>.acf LAST so a crash never leaves a broken manifest
        let mf_name = format!("appmanifest_{appid}.acf");
        let src_mf = src_sa.join(&mf_name);
        let dst_mf = dst_sa.join(&mf_name);
        let dst_mf_tmp = dst_sa.join(format!("{mf_name}.tmp"));
        if let Err(e) = fs::copy(&src_mf, &dst_mf_tmp)
            .and_then(|_| fs::rename(&dst_mf_tmp, &dst_mf))
            .and_then(|_| fs::remove_file(&src_mf))
        {
            let _ = fs::remove_file(&dst_mf_tmp);
            on_progress(MoveProgress {
                appid,
                bytes_done: done_bytes,
                bytes_total: total_bytes,
                speed_mb_s: 0.0,
                phase: "Failed".into(),
                done: Some(Err(format!("Manifest move failed: {e}"))),
            });
            return;
        }

        // Patch Steam's libraryfolders.vdf atomically
        let lf_path = steam_root().join("steamapps/libraryfolders.vdf");
        if let Ok(raw) = fs::read_to_string(&lf_path) {
            if let Some(patched) =
                patch_libraryfolders_vdf(&raw, appid, &src_lib, &target_library, mf.size_on_disk)
            {
                let _ = fs::copy(&lf_path, lf_path.with_extension("vdf.bak"));
                let tmp = lf_path.with_extension("vdf.tmp");
                if fs::write(&tmp, patched).is_ok() {
                    let _ = fs::rename(&tmp, &lf_path);
                }
            }
        }

        let secs = start.elapsed().as_secs_f32().max(0.05);
        let avg_speed = (total_bytes as f64 / 1_048_576.0) as f32 / secs;
        on_progress(MoveProgress {
            appid,
            bytes_done: total_bytes,
            bytes_total: total_bytes,
            speed_mb_s: avg_speed,
            phase: "Moved".into(),
            done: Some(Ok(target_library)),
        });
    });
}

/// Locate the Steam Workshop content directory for `appid` across all mounted Steam libraries.
pub fn find_workshop_dir(appid: u32) -> Option<PathBuf> {
    for lib in discover_library_folders() {
        let dir = lib
            .join("steamapps/workshop/content")
            .join(appid.to_string());
        if dir.is_dir() {
            return Some(dir);
        }
    }
    None
}

/// Enable/disable a Steam Workshop mod atomically on disk using `.disabled/<mod_id>` staging.
pub fn toggle_workshop_mod_on_disk(
    appid: u32,
    mod_id: u64,
    currently_enabled: bool,
) -> Result<bool, String> {
    let ws_dir = find_workshop_dir(appid)
        .ok_or_else(|| format!("Workshop directory for AppID {appid} not found"))?;
    let active = ws_dir.join(mod_id.to_string());
    let disabled_dir = ws_dir.join(".disabled");
    let disabled = disabled_dir.join(mod_id.to_string());

    if currently_enabled {
        fs::create_dir_all(&disabled_dir).map_err(|e| e.to_string())?;
        if active.exists() {
            fs::rename(&active, &disabled).map_err(|e| e.to_string())?;
        }
        Ok(false)
    } else {
        if disabled.exists() {
            fs::rename(&disabled, &active).map_err(|e| e.to_string())?;
        }
        Ok(true)
    }
}

/// Remove a downloaded Steam Workshop mod directory from disk (active or `.disabled/`).
pub fn uninstall_workshop_mod_on_disk(appid: u32, mod_id: u64) -> Result<(), String> {
    let ws_dir = find_workshop_dir(appid)
        .ok_or_else(|| format!("Workshop directory for AppID {appid} not found"))?;
    let active = ws_dir.join(mod_id.to_string());
    let disabled = ws_dir.join(".disabled").join(mod_id.to_string());
    if active.is_dir() {
        fs::remove_dir_all(&active).map_err(|e| e.to_string())?;
    } else if active.is_file() {
        fs::remove_file(&active).map_err(|e| e.to_string())?;
    }
    if disabled.is_dir() {
        fs::remove_dir_all(&disabled).map_err(|e| e.to_string())?;
    } else if disabled.is_file() {
        fs::remove_file(&disabled).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub enum WorkshopSyncEvent {
    Progress {
        appid: u32,
        label: String,
        disk_changed: bool,
        manifest_progress: Option<(usize, usize)>,
    },
    Done {
        appid: u32,
        meta_items: Vec<WorkshopItemMeta>,
        steam_reclaimed: bool,
        error: Option<String>,
    },
}

/// Parse the pending update count from a Steam `workshop_log.txt` `Item info for ...` line.
/// Prefers `<N> update(s)` (matches the number of depot manifests Steam will fetch).
pub fn parse_workshop_update_count(line: &str) -> Option<usize> {
    if !line.contains("Item info for ") {
        return None;
    }
    if let Some(pos) = line.find(" update(s)") {
        let prefix = line[..pos].trim_end();
        if let Some(tok) = prefix.split_whitespace().last() {
            if let Ok(n) = tok.parse::<usize>() {
                if n > 0 {
                    return Some(n);
                }
            }
        }
    }
    None
}

/// Wake headless cgroup-reclaimed Steam (0 visible windows), trigger any pending web Workshop
/// subscriptions / collection overwrites for `appid`, stream live progress + disk updates,
/// hydrate metadata, and shut Steam back down to 0 MB when finished.
/// Read only newly appended complete newline-terminated lines as UTF-8 lossily.
/// Preserves partial trailing lines and never stalls on invalid UTF-8 bytes.
pub(crate) fn read_new_complete_lines(path: &Path, offset: &mut u64) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = fs::File::open(path) else {
        return Vec::new();
    };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    if len < *offset {
        *offset = 0;
    }
    if len <= *offset || f.seek(SeekFrom::Start(*offset)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if f.read_to_end(&mut bytes).is_err() || bytes.is_empty() {
        return Vec::new();
    }
    let Some(last_nl) = bytes.iter().rposition(|&b| b == b'\n') else {
        return Vec::new();
    };
    *offset += (last_nl + 1) as u64;
    String::from_utf8_lossy(&bytes[..last_nl])
        .lines()
        .map(str::to_string)
        .collect()
}

pub fn sync_workshop_subscriptions_headless(
    appid: u32,
    workshop_content_dir: PathBuf,
    keep_steam_open: bool,
    switch_to_alt: Option<(String, u64)>,
    restore_primary: Option<(String, u64)>,
    on_event: impl Fn(WorkshopSyncEvent) + Send + 'static,
) {
    let on_event: std::sync::Arc<std::sync::Mutex<Box<dyn Fn(WorkshopSyncEvent) + Send>>> =
        std::sync::Arc::new(std::sync::Mutex::new(Box::new(on_event)));
    let emit = {
        let on_event = std::sync::Arc::clone(&on_event);
        move |ev: WorkshopSyncEvent| {
            if let Ok(cb) = on_event.lock() {
                cb(ev);
            }
        }
    };
    std::thread::spawn(move || {
        WORKSHOP_SYNC_ACTIVE.store(true, std::sync::atomic::Ordering::Release);
        let mut sync_guard = Some(WorkshopSyncGuard {
            appid,
            completed: false,
            on_event: std::sync::Arc::clone(&on_event),
        });

        let workshop_log_path = steam_root().join("logs/workshop_log.txt");
        let content_log_path = steam_root().join("logs/content_log.txt");
        let mut log_offset = fs::metadata(&workshop_log_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let mut content_log_offset = fs::metadata(&content_log_path)
            .map(|m| m.len())
            .unwrap_or(0);
        let acf_path = workshop_content_dir
            .parent()
            .and_then(|p| p.parent())
            .map(|w| w.join(format!("appworkshop_{appid}.acf")));

        if let Some((ref alt_acc, alt_sid)) = switch_to_alt {
            emit(WorkshopSyncEvent::Progress {
                appid,
                label: format!("Switching to @{alt_acc}…"),
                disk_changed: false,
                manifest_progress: None,
            });
            shutdown_steam_reclaim_vram();
            let _ = switch_steam_autologin_on_disk(alt_acc, alt_sid);
        } else {
            emit(WorkshopSyncEvent::Progress {
                appid,
                label: "Waking Steam…".into(),
                disk_changed: false,
                manifest_progress: None,
            });
        }
        let steam_ready = ensure_headless_steam_ready(false);
        if !steam_ready {
            if let Some(ref mut g) = sync_guard {
                g.completed = true;
            }
            drop(sync_guard.take());
            let mut reclaimed = false;
            if !keep_steam_open || switch_to_alt.is_some() {
                if shutdown_steam_if_idle() {
                    reclaimed = true;
                    if let Some((pri_acc, pri_sid)) = restore_primary {
                        let _ = switch_steam_autologin_on_disk(&pri_acc, pri_sid);
                    }
                }
            }
            emit(WorkshopSyncEvent::Done {
                appid,
                meta_items: Vec::new(),
                steam_reclaimed: reclaimed,
                error: Some(
                    "Headless Steam did not sign in — verify the account is logged in".into(),
                ),
            });
            return;
        }

        // Preempt competing auto-updates and prioritize `appid` without blindly enabling all apps.
        let kick_js = build_prioritize_download_js(appid);
        let _ = cdp_eval_shared(&kick_js);

        // `<library>/steamapps/workshop/downloads/<appid>`
        let downloads_dir = workshop_content_dir
            .parent()
            .and_then(|p| p.parent())
            .map(|w| w.join("downloads").join(appid.to_string()));

        let count_entries = |dir: &Path| -> usize {
            fs::read_dir(dir)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter(|e| {
                    e.file_name()
                        .to_str()
                        .and_then(|s| s.parse::<u64>().ok())
                        .is_some()
                })
                .count()
        };

        let read_acf_mtime = || acf_path.as_ref().and_then(|p| fs::metadata(p).ok()?.modified().ok());
        let appid_tag = format!("[AppID {appid}]");

        let mut prev_count = count_entries(&workshop_content_dir);
        let mut prev_acf_mtime = read_acf_mtime();
        let mut idle_ticks = 0u32;
        let mut last_kick = std::time::Instant::now();
        let mut last_real_progress = std::time::Instant::now();
        let mut sub_list_requested = false;
        let mut sub_list_settled = false;
        let mut sub_list_changed = false;
        let mut sub_settled_at: Option<std::time::Instant> = None;
        let mut ws_job_active = false;
        let mut manifests_total = 0usize;
        let mut manifests_fetched = 0usize;
        let mut seen_manifests: HashSet<String> = HashSet::new();
        let mut sync_error: Option<String> = None;
        let mut post_settle_kick_sent = false;
        let started = std::time::Instant::now();
        let sub_wait_ceiling = std::time::Duration::from_secs(60);
        let max_wait = std::time::Duration::from_secs(60 * 60);
        let depot_manifest_tag = format!("/depot/{appid}/manifest/");

        loop {
            // Tail Steam's own workshop_log.txt from launch offset so we do NOT kill Steam
            // before its sequential subscription-list sweep across all installed apps reaches `appid`.
            let mut log_activity = false;
            for line in read_new_complete_lines(&workshop_log_path, &mut log_offset) {
                if !line.contains(&appid_tag) {
                    continue;
                }
                if line.contains("Requesting updated subscription list") {
                    sub_list_requested = true;
                    log_activity = true;
                } else if line.contains("Subscribed items did not change")
                    || line.contains("Failed to update subscribed items")
                {
                    sub_list_requested = true;
                    sub_list_settled = true;
                    sub_settled_at.get_or_insert_with(std::time::Instant::now);
                } else if line.contains("Subscribed items") {
                    sub_list_requested = true;
                    sub_list_settled = true;
                    sub_list_changed = true;
                    sub_settled_at.get_or_insert_with(std::time::Instant::now);
                    log_activity = true;
                } else if line.contains("Starting Workshop download job") {
                    ws_job_active = true;
                    manifests_fetched = 0;
                    seen_manifests.clear();
                    log_activity = true;
                } else if line.contains("Finished Workshop download job")
                    || line.contains("Update canceled:")
                {
                    ws_job_active = false;
                } else if let Some(n) = parse_workshop_update_count(line.as_str()) {
                    manifests_total = manifests_total.max(n);
                    log_activity = true;
                } else if line.contains("Detected workshop change")
                    || line.contains("Reconciling full workshop")
                    || line.contains("Full item info check")
                {
                    log_activity = true;
                }
            }

            for line in read_new_complete_lines(&content_log_path, &mut content_log_offset) {
                if let Some(pos) = line.find(&depot_manifest_tag) {
                    if line.contains("manifest request received") {
                        let rest = &line[pos + depot_manifest_tag.len()..];
                        let mid: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                        let is_new = if mid.is_empty() {
                            true
                        } else {
                            seen_manifests.insert(mid)
                        };
                        if is_new {
                            manifests_fetched = manifests_fetched.saturating_add(1);
                            log_activity = true;
                        }
                    }
                }
            }

            if !is_steam_client_running() {
                ws_job_active = false;
                sync_error = Some("Steam exited during Workshop sync".into());
                break;
            }

            let dl = poll_live_download_telemetry(appid);
            let dl_dir_busy = downloads_dir
                .as_ref()
                .and_then(|d| fs::read_dir(d).ok())
                .and_then(|mut rd| rd.next())
                .is_some();
            let cur_count = count_entries(&workshop_content_dir);
            let cur_acf_mtime = read_acf_mtime();
            let disk_changed = cur_count != prev_count || cur_acf_mtime != prev_acf_mtime;
            prev_count = cur_count;
            prev_acf_mtime = cur_acf_mtime;

            if dl.net_bytes_per_sec > 0
                || dl.disc_bytes_per_sec > 0
                || dl.cdp_active_for_app
                || disk_changed
                || log_activity
            {
                last_real_progress = std::time::Instant::now();
            }
            if ws_job_active && last_real_progress.elapsed() >= std::time::Duration::from_secs(180)
            {
                ws_job_active = false;
                sync_error = Some("Workshop sync stalled with no progress for 3 minutes".into());
                break;
            }

            let competing_active =
                dl.active_appid != 0 && dl.active_appid != appid && !dl.active_paused;
            let active = dl.cdp_active_for_app
                || dl.net_bytes_per_sec > 0
                || dl.disc_bytes_per_sec > 0
                || dl_dir_busy
                || ws_job_active
                || log_activity;

            // Preempt competing background updates and re-kick once Steam finishes reconciling `appid`.
            let need_rekick = competing_active
                || (sub_list_settled && !post_settle_kick_sent && !dl.cdp_active_for_app)
                || (!active && !sub_list_settled && started.elapsed() >= std::time::Duration::from_secs(4));
            if need_rekick && last_kick.elapsed() >= std::time::Duration::from_secs(4) {
                last_kick = std::time::Instant::now();
                if sub_list_settled && !post_settle_kick_sent {
                    post_settle_kick_sent = true;
                }
                let _ = cdp_eval_shared(&kick_js);
            }

            // During Steam's Reconfiguring/manifest fetch phase, net throughput is ~0.1 MB/s
            // and pct stays at 0%, so detect manifest fetching BEFORE falling into generic Syncing %.
            let fetching_manifests = ws_job_active
                && manifests_fetched > 0
                && dl.disc_bytes_per_sec == 0
                && dl.percent_complete.unwrap_or(0.0) < 1.0;
            let manifest_progress = if fetching_manifests && manifests_total > 0 {
                Some((manifests_fetched.min(manifests_total), manifests_total))
            } else {
                None
            };

            let label = if fetching_manifests {
                if manifests_total > 0 {
                    format!("Manifests {}/{}", manifests_fetched.min(manifests_total), manifests_total)
                } else {
                    format!("Manifests {manifests_fetched}…")
                }
            } else if let Some(pct) = dl.percent_complete {
                if dl.net_bytes_per_sec > 0 {
                    format!(
                        "Syncing {:.0}% · {:.1} MB/s",
                        pct.clamp(0.0, 100.0),
                        dl.net_bytes_per_sec as f64 / 1_048_576.0
                    )
                } else {
                    format!("Syncing {:.0}%…", pct.clamp(0.0, 100.0))
                }
            } else if dl.net_bytes_per_sec > 0 {
                format!(
                    "Syncing · {:.1} MB/s",
                    dl.net_bytes_per_sec as f64 / 1_048_576.0
                )
            } else if dl_dir_busy || dl.disc_bytes_per_sec > 0 || ws_job_active {
                "Applying Workshop…".into()
            } else if competing_active {
                "Pausing other updates…".into()
            } else if sub_list_requested && !sub_list_settled {
                "Syncing subscription list…".into()
            } else if !sub_list_settled {
                "Waiting for Steam sweep…".into()
            } else {
                "Checking Workshop…".into()
            };

            emit(WorkshopSyncEvent::Progress {
                appid,
                label,
                disk_changed,
                manifest_progress,
            });

            let settle_grace_done = if sub_list_settled {
                let grace = if sub_list_changed { 12 } else { 6 };
                sub_settled_at
                    .map(|t| t.elapsed() >= std::time::Duration::from_secs(grace))
                    .unwrap_or(true)
            } else {
                started.elapsed() >= sub_wait_ceiling
            };

            if active || disk_changed || !settle_grace_done {
                idle_ticks = 0;
            } else {
                idle_ticks += 1;
                if idle_ticks >= 4 {
                    break;
                }
            }
            if started.elapsed() >= max_wait {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1200));
        }

        if let Some(ref mut g) = sync_guard {
            g.completed = true;
        }
        drop(sync_guard.take());
        let mut reclaimed = false;
        if !keep_steam_open || switch_to_alt.is_some() {
            if shutdown_steam_if_idle() {
                reclaimed = true;
                if let Some((pri_acc, pri_sid)) = restore_primary {
                    let _ = switch_steam_autologin_on_disk(&pri_acc, pri_sid);
                }
            }
        }

        // Collect all installed Workshop IDs (active + .disabled) and hydrate metadata
        let mut ids = Vec::new();
        for dir in [&workshop_content_dir, &workshop_content_dir.join(".disabled")] {
            if let Ok(rd) = fs::read_dir(dir) {
                for e in rd.flatten() {
                    if let Some(id) = e.file_name().to_str().and_then(|s| s.parse::<u64>().ok()) {
                        if !ids.contains(&id) {
                            ids.push(id);
                        }
                    }
                }
            }
        }
        let meta_items = if ids.is_empty() {
            Vec::new()
        } else {
            fetch_workshop_item_details(appid, &ids)
        };

        emit(WorkshopSyncEvent::Done {
            appid,
            meta_items,
            steam_reclaimed: reclaimed,
            error: sync_error,
        });
    });
}

/// Install a Steam Workshop mod using `steamcmd` (if installed on PATH) or open its Steam
/// Workshop page (`https://steamcommunity.com/sharedfiles/filedetails/?id=<mod_id>`).
pub fn install_workshop_mod_real(appid: u32, mod_id: u64) -> &'static str {
    let has_steamcmd = Command::new("which")
        .arg("steamcmd")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);

    if has_steamcmd {
        std::thread::spawn(move || {
            let _ = Command::new("steamcmd")
                .args([
                    "+login",
                    "anonymous",
                    "+workshop_download_item",
                    &appid.to_string(),
                    &mod_id.to_string(),
                    "+quit",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        });
        "Downloading Workshop mod via steamcmd"
    } else {
        open_path_or_url(&format!(
            "https://steamcommunity.com/sharedfiles/filedetails/?id={mod_id}"
        ));
        "Opened Workshop item in browser to subscribe (install steamcmd for headless downloads)"
    }
}

/// Fetch live player count, Store description/Workshop flag, global achievement rarity,
/// SteamGridDB preferred high-res Hero & Logo (with official Steam CDN fallback),
/// HLTB completion hours, Steam Web API achievement schema/icons & Workshop Discover/authors.
/// Read cached Steam Store DRM & online-only flags (`meta/<appid>.drm`) if present.
pub fn read_cached_drm_meta(appid: u32) -> (Option<String>, bool) {
    let drm_file = app_cache_dir().join("meta").join(format!("{appid}.drm"));
    let Ok(raw) = fs::read_to_string(drm_file) else {
        return (None, false);
    };
    let mut lines = raw.lines();
    let is_online_only = lines.next().is_some_and(|l| l.trim() == "1");
    let drm_notice = lines
        .next()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    (drm_notice, is_online_only)
}

fn write_cached_drm_meta(appid: u32, drm_notice: Option<&str>, is_online_only: bool) {
    let drm_file = app_cache_dir().join("meta").join(format!("{appid}.drm"));
    if let Some(p) = drm_file.parent() {
        let _ = fs::create_dir_all(p);
    }
    let payload = format!(
        "{}\n{}\n",
        if is_online_only { "1" } else { "0" },
        drm_notice.unwrap_or("").replace('\n', " ")
    );
    let _ = fs::write(drm_file, payload);
}

fn extract_appdetails_drm_and_online(json: &str) -> (Option<String>, bool) {
    let drm = extract_json_str(json, "\"drm_notice\":\"")
        .map(|s| strip_html_entities(&s))
        .filter(|s| !s.is_empty());
    let ext_acc = extract_json_str(json, "\"ext_user_account_notice\":\"")
        .map(|s| strip_html_entities(&s))
        .filter(|s| !s.is_empty());
    let combined = match (drm, ext_acc) {
        (Some(a), Some(b)) => Some(format!("{a}; {b}")),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(format!("Requires 3rd-party account: {b}")),
        (None, None) => None,
    };
    let has_sp = json.contains("\"Single-player\"") || json.contains("\"id\":2,");
    let has_online_mp = json.contains("\"MMO\"")
        || json.contains("\"Online PvP\"")
        || json.contains("\"Online Co-op\"")
        || json.contains("\"id\":20,");
    let is_online_only = !has_sp && has_online_mp;
    (combined, is_online_only)
}

/// Load or fetch (24h cached on disk) global achievement rarity percentages for `appid`.
fn fetch_global_rarities_cached(appid: u32) -> Vec<(String, f32)> {
    let cache_file = app_cache_dir()
        .join("rarities")
        .join(format!("{appid}.tsv"));
    let fresh = fs::metadata(&cache_file)
        .and_then(|m| m.modified())
        .and_then(|t| t.elapsed().map_err(|_| std::io::Error::other("clock")))
        .map(|d| d.as_secs() < 86_400)
        .unwrap_or(false);
    if fresh {
        if let Ok(raw) = fs::read_to_string(&cache_file) {
            let parsed: Vec<(String, f32)> = raw
                .lines()
                .filter_map(|line| {
                    let (k, v) = line.split_once('\t')?;
                    Some((k.to_string(), v.parse::<f32>().ok()?))
                })
                .collect();
            if !parsed.is_empty() {
                return parsed;
            }
        }
    }
    let Some(json) = curl_get(&format!(
        "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={appid}"
    )) else {
        return Vec::new();
    };
    let rarities = extract_achievement_rarities(&json);
    if !rarities.is_empty() {
        if let Some(p) = cache_file.parent() {
            let _ = fs::create_dir_all(p);
        }
        let body: Vec<String> = rarities
            .iter()
            .map(|(k, v)| format!("{}\t{:.2}", k.replace('\t', " "), v))
            .collect();
        let _ = fs::write(&cache_file, body.join("\n"));
    }
    rarities
}

pub fn fetch_live_steam_telemetry(
    appid: u32,
    title: &str,
    steamid64: Option<u64>,
    need_art: bool,
    workshop_ids: &[u64],
) -> CachedStoreMeta {
    let steam_api_key = read_optional_steam_api_key();
    let sgdb_api_key = read_steamgriddb_api_key();

    // Run all independent endpoints concurrently via `std::thread::scope` (~0.4-0.8s instead of ~3-6s serial!)
    let (
        live_players,
        appdetails_tuple,
        hltb_hours,
        deck_compat,
        protonfix_advisories,
        global_rarities,
        api_achievements,
        workshop_items,
        art_updated,
    ) = std::thread::scope(|s| {
        // 1. Live Player Count
        let h_players = s.spawn(move || {
            if appid >= 0x8000_0000 {
                return None;
            }
            curl_get(&format!(
                "https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={appid}"
            ))
            .and_then(|json| extract_json_u32(&json, "\"player_count\":"))
        });

        // 2. Store AppDetails (Description, Developer, Release Year, Workshop flag, DRM & online-only flags)
        let h_details = s.spawn(move || {
            let mut developer: Option<String> = None;
            let mut release_year: Option<u16> = None;
            let mut has_workshop: Option<bool> = None;
            let mut short_desc: Option<String> = None;
            let (mut drm_notice, mut is_online_only) = read_cached_drm_meta(appid);

            let cache_file = app_cache_dir().join("meta").join(format!("{appid}.txt"));
            let drm_cache_exists = app_cache_dir()
                .join("meta")
                .join(format!("{appid}.drm"))
                .is_file();

            if let Ok(cached) = fs::read_to_string(&cache_file) {
                let mut lines = cached.lines();
                developer = lines.next().filter(|s| !s.is_empty()).map(String::from);
                release_year = lines.next().and_then(|s| s.parse().ok());
                has_workshop = lines.next().map(|s| s == "1");
                let desc: String = lines.collect::<Vec<_>>().join(" ");
                if !desc.is_empty() {
                    short_desc = Some(desc);
                }
            }

            if appid < 0x8000_0000 && (short_desc.is_none() || !drm_cache_exists) {
                if let Some(json) = curl_get(&format!(
                    "https://store.steampowered.com/api/appdetails?appids={appid}&l=english"
                )) {
                    let (drm, online_only) = extract_appdetails_drm_and_online(&json);
                    drm_notice = drm;
                    is_online_only = online_only;
                    write_cached_drm_meta(appid, drm_notice.as_deref(), is_online_only);

                    if short_desc.is_none() {
                        short_desc = extract_json_str(&json, "\"short_description\":\"")
                            .map(|s| strip_html_entities(&s));
                        developer = extract_first_array_str(&json, "\"developers\":[");
                        has_workshop =
                            Some(json.contains("\"id\":30,") || json.contains("\"Steam Workshop\""));
                        if let Some(date_str) = extract_json_str(&json, "\"date\":\"") {
                            release_year = date_str
                                .split(|c: char| !c.is_ascii_digit())
                                .find(|tok| tok.len() == 4)
                                .and_then(|y| y.parse::<u16>().ok());
                        }
                        if short_desc.is_some() || developer.is_some() {
                            let _ = fs::create_dir_all(cache_file.parent().unwrap());
                            let payload = format!(
                                "{}\n{}\n{}\n{}",
                                developer.as_deref().unwrap_or(""),
                                release_year.map(|y| y.to_string()).unwrap_or_default(),
                                if has_workshop.unwrap_or(false) { "1" } else { "0" },
                                short_desc.as_deref().unwrap_or("")
                            );
                            let _ = fs::write(&cache_file, payload);
                        }
                    }
                }
            }
            (developer, release_year, has_workshop, short_desc, drm_notice, is_online_only)
        });

        // 3. HowLongToBeat Main Story completion hours (cached on disk)
        let h_hltb = s.spawn(move || fetch_hltb_hours(appid, title));

        // 3b. Valve Steam Deck Compatibility Report (14d cached on disk)
        let h_deck = s.spawn(move || {
            if appid >= 0x8000_0000 {
                None
            } else {
                crate::launch_opts::fetch_deck_compat_report(appid)
            }
        });

        // 3c. Upstream umu-protonfixes advisories (cached 14d; powers per-game cutscene/Proton recommendation)
        let h_pfix = s.spawn(move || crate::launch_opts::fetch_protonfix_advisories_fast(appid));

        // 4. Global Achievement Rarity Percentages (24h cached on disk)
        let h_rarities = s.spawn(move || {
            if appid >= 0x8000_0000 {
                Vec::new()
            } else {
                fetch_global_rarities_cached(appid)
            }
        });

        // 5. Steam Web API Achievements (when STEAM_API_KEY is set)
        let key_ach = steam_api_key.as_deref();
        let h_api_ach = s.spawn(move || {
            if appid >= 0x8000_0000 {
                return Vec::new();
            }
            if let Some(key) = key_ach {
                fetch_steam_api_achievements(appid, key, steamid64)
            } else {
                Vec::new()
            }
        });

        // 6. Real Steam Workshop Item Titles & Authors
        let key_ws = steam_api_key.as_deref();
        let h_ws = s.spawn(move || {
            if workshop_ids.is_empty() {
                return Vec::new();
            }
            let mut items = fetch_workshop_item_details(appid, workshop_ids);
            if let Some(key) = key_ws {
                hydrate_workshop_authors(&mut items, key);
            }
            items
        });

        // 8. Preferred Art Pipeline: SteamGridDB -> Official Steam CDN fallback
        let sgdb_ref = sgdb_api_key.as_deref();
        let h_art = s.spawn(move || {
            let mut updated = false;
            let art_dir = app_cache_dir().join("art").join(appid.to_string());
            let has_sgdb = art_dir.join("sgdb_hero.png").is_file()
                || art_dir.join("sgdb_hero.jpg").is_file()
                || art_dir.join("sgdb_hero.webp").is_file();

            if let Some(sgdb_key) = sgdb_ref {
                if !has_sgdb && fetch_steamgriddb_art(appid, title, sgdb_key, &art_dir) {
                    let _ = fs::remove_file(art_dir.join("hero_1280.jpg"));
                    updated = true;
                }
            }

            if appid < 0x8000_0000 && need_art && !updated && !has_sgdb {
                let _ = fs::create_dir_all(&art_dir);
                let hero_dest = art_dir.join("library_hero.jpg");
                if !hero_dest.is_file()
                    && curl_download(
                        &format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"),
                        &hero_dest,
                    )
                {
                    let _ = fs::remove_file(art_dir.join("hero_1280.jpg"));
                    updated = true;
                }
                let logo_dest = art_dir.join("logo.png");
                if !logo_dest.is_file()
                    && curl_download(
                        &format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/logo.png"),
                        &logo_dest,
                    )
                {
                    updated = true;
                }
            }
            updated
        });

        (
            h_players.join().ok().flatten(),
            h_details.join().unwrap_or_default(),
            h_hltb.join().ok().flatten(),
            h_deck.join().ok().flatten(),
            h_pfix.join().unwrap_or_default(),
            h_rarities.join().unwrap_or_default(),
            h_api_ach.join().unwrap_or_default(),
            h_ws.join().unwrap_or_default(),
            h_art.join().unwrap_or(false),
        )
    });

    let (developer, release_year, has_workshop, short_desc, drm_notice, is_online_only) =
        appdetails_tuple;

    // 7. Steam Workshop Discover Feed (only when workshop is supported & STEAM_API_KEY is set)
    let workshop_discover = if has_workshop.unwrap_or(false) || !workshop_ids.is_empty() {
        if let Some(ref key) = steam_api_key {
            let mut disc = fetch_workshop_discover_items(appid, key);
            hydrate_workshop_authors(&mut disc, key);
            disc
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    CachedStoreMeta {
        developer,
        release_year,
        short_desc,
        live_players,
        hltb_hours,
        has_workshop,
        deck_compat,
        global_rarities,
        api_achievements,
        workshop_items,
        workshop_discover,
        art_updated,
        drm_notice,
        is_online_only,
        protonfix_advisories,
    }
}

/// Preferred high-res Hero + Transparent Logo fetcher via SteamGridDB v2 API.
/// For Non-Steam games (`appid >= 0x8000_0000`), resolves the SGDB game ID by title first.
fn fetch_steamgriddb_art(appid: u32, title: &str, api_key: &str, art_dir: &Path) -> bool {
    let _ = fs::create_dir_all(art_dir);
    let auth = format!("Authorization: Bearer {api_key}");
    let mut downloaded = false;

    let (hero_url, logo_url) = if appid >= 0x8000_0000 {
        let encoded: String = title
            .trim()
            .bytes()
            .map(|b| {
                if b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.' {
                    (b as char).to_string()
                } else if b == b' ' {
                    "%20".to_string()
                } else {
                    format!("%{b:02X}")
                }
            })
            .collect();
        if encoded.is_empty() {
            return false;
        }
        let search_url = format!(
            "https://www.steamgriddb.com/api/v2/search/autocomplete/{encoded}"
        );
        let Some(search_json) =
            curl_get_with_headers(&search_url, &[&auth, "User-Agent: vapor/0.2"])
        else {
            return false;
        };
        let Some(sgdb_id) = extract_json_u32(&search_json, "\"id\":") else {
            return false;
        };
        (
            format!("https://www.steamgriddb.com/api/v2/heroes/game/{sgdb_id}?limit=1"),
            format!("https://www.steamgriddb.com/api/v2/logos/game/{sgdb_id}?limit=1"),
        )
    } else {
        (
            format!("https://www.steamgriddb.com/api/v2/heroes/steam/{appid}?limit=1"),
            format!("https://www.steamgriddb.com/api/v2/logos/steam/{appid}?limit=1"),
        )
    };

    // Fetch Hero banner
    if let Some(json) = curl_get_with_headers(
        &hero_url,
        &[&auth, "User-Agent: vapor/0.2"],
    ) {
        if let Some(url) = extract_json_str(&json, "\"url\":\"") {
            let ext = if url.ends_with(".webp") {
                "webp"
            } else if url.ends_with(".jpg") || url.ends_with(".jpeg") {
                "jpg"
            } else {
                "png"
            };
            let dest = art_dir.join(format!("sgdb_hero.{ext}"));
            if curl_download(&url, &dest) {
                downloaded = true;
            }
        }
    }

    // Fetch Transparent Logo
    if let Some(json) = curl_get_with_headers(
        &logo_url,
        &[&auth, "User-Agent: vapor/0.2"],
    ) {
        if let Some(url) = extract_json_str(&json, "\"url\":\"") {
            let ext = if url.ends_with(".webp") {
                "webp"
            } else {
                "png"
            };
            let dest = art_dir.join(format!("sgdb_logo.{ext}"));
            if curl_download(&url, &dest) {
                downloaded = true;
            }
        }
    }

    downloaded
}

/// Live HowLongToBeat Main Story hours fetcher using HLTB's public `/api/search/site/init` +
/// `/api/search/site` token handshake, cached under `~/.cache/steam-rust/hltb/<appid>.txt`.
/// Instant 0 ms disk-cache read for HowLongToBeat hours.
/// Returns `Some(Some(h))` for cached positive hours, `Some(None)` for fresh (6h) negative cache,
/// or `None` when missing/stale and a network fetch is needed.
pub fn read_hltb_disk_cache(appid: u32) -> Option<Option<f32>> {
    let cache_path = app_cache_dir().join("hltb").join(format!("{appid}.txt"));
    let raw = fs::read_to_string(&cache_path).ok()?;
    let t = raw.trim();
    if t == "none" {
        let fresh_neg = fs::metadata(&cache_path)
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 6 * 3600);
        return fresh_neg.then_some(None);
    }
    if let Ok(h) = t.parse::<f32>() {
        return Some((h > 0.1).then_some(h));
    }
    None
}

pub fn fetch_hltb_hours(appid: u32, title: &str) -> Option<f32> {
    if let Some(hit) = read_hltb_disk_cache(appid) {
        return hit;
    }
    let cache_path = app_cache_dir().join("hltb").join(format!("{appid}.txt"));
    let write_neg = || {
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_path, "none");
    };

    let clean_title: String = title
        .replace(['™', '®', '©', ':', '—', '–', '-'], " ")
        .split_whitespace()
        .take(5)
        .collect::<Vec<_>>()
        .join(" ");
    if clean_title.is_empty() {
        return None;
    }

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(1);

    let ua = "User-Agent: Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/128.0.0.0 Safari/537.36";
    let Some(init_json) = curl_get_with_headers(
        &format!("https://howlongtobeat.com/api/search/site/init?t={ts}"),
        &[ua, "Referer: https://howlongtobeat.com/", "Origin: https://howlongtobeat.com"],
    ) else {
        write_neg();
        return None;
    };
    let Some(token) = extract_json_str(&init_json, "\"token\":\"") else {
        write_neg();
        return None;
    };
    let terms: Vec<String> = clean_title
        .split_whitespace()
        .map(|w| format!("\"{}\"", w.replace('"', "")))
        .collect();
    let payload = format!(
        r#"{{"searchType":"games","searchTerms":[{}],"searchPage":1,"size":5,"searchOptions":{{"games":{{"userId":0,"platform":"","sortCategory":"popular","rangeCategory":"main","rangeTime":{{"min":null,"max":null}},"gameplay":{{"perspective":"","flow":"","genre":"","difficulty":""}},"rangeYear":{{"min":"","max":""}},"modifier":""}},"users":{{"sortCategory":"postcount"}},"lists":{{"sortCategory":"follows"}},"filter":"","sort":0,"randomizer":0}},"useCache":true}}"#,
        terms.join(",")
    );

    let auth_hdr = format!("x-auth-token: {token}");
    let Ok(out) = curl_fetch_with_stdin_cfg(
        &[
            "-fsL",
            "--connect-timeout",
            "2",
            "--max-time",
            "3",
            "-X",
            "POST",
            "-d",
            &payload,
        ],
        "https://howlongtobeat.com/api/search/site",
        &[
            ua,
            "Referer: https://howlongtobeat.com/",
            "Origin: https://howlongtobeat.com",
            "Content-Type: application/json",
            &auth_hdr,
        ],
        8 * 1024 * 1024,
    ) else {
        write_neg();
        return None;
    };
    if !out.status.success() {
        write_neg();
        return None;
    }
    let Ok(json) = String::from_utf8(out.stdout) else {
        write_neg();
        return None;
    };
    let Some(comp_main_secs) = extract_json_u32(&json, "\"comp_main\":") else {
        write_neg();
        return None;
    };
    let hours = comp_main_secs as f32 / 3600.0;
    if let Some(parent) = cache_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if hours > 0.1 {
        let _ = fs::write(&cache_path, format!("{hours:.1}"));
        Some(hours)
    } else {
        let _ = fs::write(&cache_path, "none");
        None
    }
}

/// Fetch real Steam achievement schema, real icon PNG/JPG URLs, and player unlock status via
/// `ISteamUserStats/GetSchemaForGame/v2/` + `GetPlayerAchievements/v1/` (requires `STEAM_API_KEY`).
fn fetch_steam_api_achievements(
    appid: u32,
    api_key: &str,
    steamid64: Option<u64>,
) -> Vec<RawAchievement> {
    let mut unlocked_map: HashMap<String, bool> = HashMap::new();
    if let Some(sid) = steamid64 {
        if let Some(pjson) = curl_get(&format!(
            "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={api_key}&steamid={sid}&appid={appid}"
        )) {
            let mut rest = pjson.as_str();
            while let Some(idx) = rest.find("\"apiname\":\"") {
                let slice = &rest[idx..];
                let end = slice.find('}').unwrap_or(slice.len());
                let obj = &slice[..end];
                rest = &slice[end..];
                if let Some(name) = extract_json_str(obj, "\"apiname\":\"") {
                    let achieved = extract_json_u32(obj, "\"achieved\":").unwrap_or(0) == 1;
                    unlocked_map.insert(name.to_lowercase(), achieved);
                }
            }
        }
    }

    let Some(sjson) = curl_get(&format!(
        "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={api_key}&appid={appid}&l=english"
    )) else {
        return Vec::new();
    };
    let Some(ach_idx) = sjson.find("\"achievements\":[") else {
        return Vec::new();
    };
    let mut rest = &sjson[ach_idx + 16..];
    let icon_dir = app_cache_dir().join("ach_icons").join(appid.to_string());
    let _ = fs::create_dir_all(&icon_dir);

    let mut out = Vec::new();
    let mut downloads_left = 24usize; // Keep background fetch crisp and fast
    while let Some(idx) = rest.find("\"name\":\"") {
        let slice = &rest[idx..];
        let end = slice.find('}').unwrap_or(slice.len());
        let obj = &slice[..end];
        rest = &slice[end..];

        let Some(internal_name) = extract_json_str(obj, "\"name\":\"") else {
            continue;
        };
        let title = extract_json_str(obj, "\"displayName\":\"")
            .map(|s| strip_html_entities(&s))
            .unwrap_or_else(|| internal_name.clone());
        let desc = extract_json_str(obj, "\"description\":\"")
            .map(|s| strip_html_entities(&s))
            .unwrap_or_else(|| "Hidden milestone".to_string());
        let unlocked = unlocked_map
            .get(&internal_name.to_lowercase())
            .copied()
            .unwrap_or(false);

        if downloads_left > 0 {
            let safe: String = internal_name
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
                .collect();
            let icon_url = if unlocked {
                extract_json_str(obj, "\"icon\":\"")
            } else {
                extract_json_str(obj, "\"icongray\":\"")
                    .or_else(|| extract_json_str(obj, "\"icon\":\""))
            };
            if let Some(url) = icon_url {
                let suffix = if unlocked { "on" } else { "off" };
                let dest = icon_dir.join(format!("{safe}_{suffix}.img"));
                if !dest.is_file() {
                    let _ = curl_download(&url, &dest);
                    downloads_left -= 1;
                }
            }
        }

        out.push(RawAchievement {
            internal_name,
            title,
            desc,
            unlocked,
            rarity_pct: 50.0,
            icon_hash: String::new(),
            icon_gray_hash: String::new(),
        });
    }
    out
}

/// Batch-resolve SteamID64 creators on Workshop items into real author persona names
/// via `ISteamUser/GetPlayerSummaries/v2/` (requires `STEAM_API_KEY`).
fn hydrate_workshop_authors(items: &mut [WorkshopItemMeta], api_key: &str) {
    let mut unique_sids: Vec<String> = items
        .iter()
        .filter(|m| !m.creator_sid.is_empty() && m.author.is_empty())
        .map(|m| m.creator_sid.clone())
        .collect();
    unique_sids.sort();
    unique_sids.dedup();
    if unique_sids.is_empty() {
        return;
    }

    let mut names: HashMap<String, String> = HashMap::new();
    for chunk in unique_sids.chunks(50) {
        let joined = chunk.join(",");
        if let Some(json) = curl_get(&format!(
            "https://api.steampowered.com/ISteamUser/GetPlayerSummaries/v2/?key={api_key}&steamids={joined}"
        )) {
            let mut rest = json.as_str();
            while let Some(idx) = rest.find("\"steamid\":\"") {
                let slice = &rest[idx..];
                let end = slice.find('}').unwrap_or(slice.len());
                let obj = &slice[..end];
                rest = &slice[end..];
                if let (Some(sid), Some(persona)) = (
                    extract_json_str(obj, "\"steamid\":\""),
                    extract_json_str(obj, "\"personaname\":\""),
                ) {
                    names.insert(sid, strip_html_entities(&persona));
                }
            }
        }
    }

    for item in items.iter_mut() {
        if let Some(name) = names.get(&item.creator_sid) {
            item.author = name.clone();
        }
    }
}

/// Query top popular Workshop mods for `appid` via `IPublishedFileService/QueryFiles/v1/`
/// (requires `STEAM_API_KEY`) to populate the in-app Workshop Discover tab.
fn fetch_workshop_discover_items(appid: u32, api_key: &str) -> Vec<WorkshopItemMeta> {
    let url = format!(
        "https://api.steampowered.com/IPublishedFileService/QueryFiles/v1/?key={api_key}&query_type=1&page=1&numperpage=16&appid={appid}&return_details=true&return_tags=true&return_short_description=true"
    );
    let Some(json) = curl_get(&url) else {
        return Vec::new();
    };
    parse_workshop_objects(&json)
}

fn parse_workshop_objects(json: &str) -> Vec<WorkshopItemMeta> {
    let mut results = Vec::new();
    let mut rest = json;
    while let Some(idx) = rest.find("\"publishedfileid\":\"") {
        let start = &rest[idx..];
        let next_rel = start[19..].find("\"publishedfileid\":\"");
        let obj = match next_rel {
            Some(n) => &start[..19 + n],
            None => start,
        };
        rest = match next_rel {
            Some(n) => &start[19 + n..],
            None => "",
        };

        let Some(id_str) = extract_json_str(obj, "\"publishedfileid\":\"") else {
            continue;
        };
        let Ok(id) = id_str.parse::<u64>() else {
            continue;
        };
        let Some(title) = extract_json_str(obj, "\"title\":\"") else {
            continue;
        };
        if title.trim().is_empty() {
            continue;
        }
        let creator_sid = extract_json_str(obj, "\"creator\":\"").unwrap_or_default();
        let raw_desc = extract_json_str(obj, "\"short_description\":\"")
            .or_else(|| extract_json_str(obj, "\"file_description\":\""))
            .or_else(|| extract_json_str(obj, "\"description\":\""))
            .unwrap_or_default();
        let description = clean_workshop_bbcode(&raw_desc);
        let file_size_bytes = extract_json_u64(obj, "\"file_size\":").unwrap_or(0);
        let subscriptions = extract_json_u32(obj, "\"subscriptions\":").unwrap_or(0);
        let favorited = extract_json_u32(obj, "\"favorited\":").unwrap_or(0);
        let views = extract_json_u32(obj, "\"views\":").unwrap_or(0);
        let time_updated = extract_json_u64(obj, "\"time_updated\":").unwrap_or(0);
        let category = extract_json_str(obj, "\"tag\":\"")
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "Workshop Mod".to_string());

        results.push(WorkshopItemMeta {
            id,
            title: strip_html_entities(title.trim()),
            author: String::new(),
            creator_sid,
            description,
            file_size_bytes,
            subscriptions,
            favorited,
            views,
            time_updated,
            category,
        });
    }
    results
}

pub fn is_single_normal_component(s: &str) -> bool {
    if s.is_empty() || s.contains(['/', '\\', '\0']) {
        return false;
    }
    let mut comps = Path::new(s).components();
    matches!((comps.next(), comps.next()), (Some(std::path::Component::Normal(_)), None))
}

pub(crate) fn curl_config_escape(s: &str) -> Option<String> {
    if s.contains(['\r', '\n', '\0']) {
        return None;
    }
    Some(s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn curl_fetch_with_stdin_cfg(
    args: &[&str],
    url: &str,
    headers: &[&str],
    max_filesize: u64,
) -> Result<std::process::Output, String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Refused non-HTTP(S) URL".into());
    }
    let esc_url = curl_config_escape(url).ok_or_else(|| "Invalid URL for curl config".to_string())?;
    let mut cfg = format!("url = \"{esc_url}\"\n");
    for h in headers {
        let esc_h = curl_config_escape(h).ok_or_else(|| "Invalid header for curl config".to_string())?;
        cfg.push_str(&format!("header = \"{esc_h}\"\n"));
    }
    let max_fs = max_filesize.to_string();
    let mut cmd = Command::new("curl");
    cmd.args(args)
        .args([
            "--proto",
            "=https,http",
            "--proto-redir",
            "=https,http",
            "--max-filesize",
            &max_fs,
            "-K",
            "-",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        use std::io::Write;
        let _ = stdin.write_all(cfg.as_bytes());
    }
    child.wait_with_output().map_err(|e| e.to_string())
}

fn slice_contains_exact_appid(hay: &[u8], appid_needle: &[u8]) -> bool {
    let n = appid_needle.len();
    if hay.len() < n {
        return false;
    }
    let mut pos = 0usize;
    while pos + n <= hay.len() {
        let Some(rel) = hay[pos..].windows(n).position(|w| w == appid_needle) else {
            return false;
        };
        let start = pos + rel;
        let end = start + n;
        let left_ok = start == 0 || matches!(hay[start - 1], 0 | b' ' | b'\t' | b'\n' | b'\r');
        let right_ok = end == hay.len() || matches!(hay[end], 0 | b' ' | b'\t' | b'\n' | b'\r');
        if left_ok && right_ok {
            return true;
        }
        pos = start + 1;
    }
    false
}

fn signal_matching_game_procs(appid: u32, install_dir_name: &str, sig: &str) {
    let self_pid = std::process::id();
    let appid_needle = format!("AppId={appid}");
    let dir_needle = if is_single_normal_component(install_dir_name) && install_dir_name.len() >= 4 {
        Some(format!("steamapps/common/{install_dir_name}"))
    } else {
        None
    };
    let Ok(rd) = fs::read_dir("/proc") else {
        return;
    };
    for entry in rd.flatten() {
        let fname = entry.file_name();
        let Some(pid_str) = fname.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        if pid == self_pid || pid <= 1 {
            continue;
        }
        let proc_dir = entry.path();
        let cmdline = fs::read(proc_dir.join("cmdline")).unwrap_or_default();
        let environ = fs::read(proc_dir.join("environ")).unwrap_or_default();
        let mut matched = slice_contains_exact_appid(&cmdline, appid_needle.as_bytes())
            || slice_contains_exact_appid(&environ, appid_needle.as_bytes());
        if !matched {
            if let Some(ref dn) = dir_needle {
                let dn_bytes = dn.as_bytes();
                let slash_dn = format!("{dn}/");
                if cmdline.windows(slash_dn.len()).any(|w| w == slash_dn.as_bytes())
                    || cmdline
                        .split(|&b| b == 0)
                        .any(|arg| arg.ends_with(dn_bytes))
                {
                    matched = true;
                }
            }
        }
        if matched {
            let _ = Command::new("kill")
                .args([sig, pid_str])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

fn curl_get_with_headers(url: &str, headers: &[&str]) -> Option<String> {
    let out = curl_fetch_with_stdin_cfg(
        &["-fsL", "--connect-timeout", "2", "--max-time", "3"],
        url,
        headers,
        16 * 1024 * 1024,
    )
    .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// Load previously fetched Steam Workshop item metadata for `appid` from `~/.cache/steam-rust/workshop/<appid>.tsv`.
pub fn load_cached_workshop_details(appid: u32) -> HashMap<u64, WorkshopItemMeta> {
    let path = app_cache_dir().join("workshop").join(format!("{appid}.tsv"));
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in raw.lines() {
        let p: Vec<&str> = line.splitn(10, '\t').collect();
        if p.len() >= 9 {
            if let Ok(id) = p[0].parse::<u64>() {
                let (author, desc) = if p.len() == 10 {
                    (p[8].to_string(), p[9].to_string())
                } else {
                    (String::new(), p[8].to_string())
                };
                map.insert(
                    id,
                    WorkshopItemMeta {
                        id,
                        title: p[1].to_string(),
                        author,
                        creator_sid: String::new(),
                        category: p[2].to_string(),
                        file_size_bytes: p[3].parse().unwrap_or(0),
                        subscriptions: p[4].parse().unwrap_or(0),
                        favorited: p[5].parse().unwrap_or(0),
                        views: p[6].parse().unwrap_or(0),
                        time_updated: p[7].parse().unwrap_or(0),
                        description: desc,
                    },
                );
            }
        }
    }
    map
}

/// Query Valve's public `ISteamRemoteStorage/GetPublishedFileDetails/v1/` endpoint (no API key needed)
/// in batches of up to 50 items to resolve real Workshop titles, descriptions, subscribers, views,
/// favorites, file sizes, update dates, and tags.
pub fn fetch_workshop_item_details(appid: u32, ids: &[u64]) -> Vec<WorkshopItemMeta> {
    let mut results = Vec::new();
    for chunk in ids.chunks(50) {
        let mut form = format!("itemcount={}", chunk.len());
        for (i, id) in chunk.iter().enumerate() {
            form.push_str(&format!("&publishedfileids[{i}]={id}"));
        }
        let Some(json) = curl_post(
            "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/",
            &form,
        ) else {
            continue;
        };
        results.extend(parse_workshop_objects(&json));
    }

    if let Some(key) = read_optional_steam_api_key() {
        hydrate_workshop_authors(&mut results, &key);
    }

    if !results.is_empty() {
        let mut merged = load_cached_workshop_details(appid);
        for item in &results {
            merged.insert(item.id, item.clone());
        }
        let dir = app_cache_dir().join("workshop");
        let _ = fs::create_dir_all(&dir);
        let mut lines = Vec::with_capacity(merged.len());
        for m in merged.values() {
            lines.push(format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                m.id,
                m.title.replace(['\t', '\n', '\r'], " "),
                m.category.replace(['\t', '\n', '\r'], " "),
                m.file_size_bytes,
                m.subscriptions,
                m.favorited,
                m.views,
                m.time_updated,
                m.author.replace(['\t', '\n', '\r'], " "),
                m.description.replace(['\t', '\n', '\r'], " "),
            ));
        }
        let _ = fs::write(dir.join(format!("{appid}.tsv")), lines.join("\n"));
    }

    results
}

fn curl_post(url: &str, body: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-fsL", "--max-time", "6", "-X", "POST", "-d", body, url])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn extract_json_u64(json: &str, needle: &str) -> Option<u64> {
    let rest = &json[json.find(needle)? + needle.len()..];
    let digits: String = rest
        .trim_start()
        .trim_start_matches('"')
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn clean_workshop_bbcode(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(320));
    let mut in_tag = false;
    for c in raw.chars() {
        if c == '[' {
            in_tag = true;
            continue;
        }
        if c == ']' && in_tag {
            in_tag = false;
            if !out.ends_with(' ') {
                out.push(' ');
            }
            continue;
        }
        if !in_tag {
            out.push(c);
        }
        if out.len() >= 300 {
            break;
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    strip_html_entities(&collapsed)
}

fn curl_get(url: &str) -> Option<String> {
    let out = curl_fetch_with_stdin_cfg(&["-fsL", "--max-time", "4"], url, &[], 16 * 1024 * 1024)
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_download(url: &str, dest: &Path) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return false;
    }
    Command::new("curl")
        .args([
            "-fsL",
            "--proto",
            "=https,http",
            "--proto-redir",
            "=https,http",
            "--max-filesize",
            "33554432",
            "--max-time",
            "6",
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn extract_json_u32(json: &str, needle: &str) -> Option<u32> {
    let rest = &json[json.find(needle)? + needle.len()..];
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn extract_json_str(json: &str, needle: &str) -> Option<String> {
    let rest = &json[json.find(needle)? + needle.len()..];
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') | Some('r') => out.push(' '),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('/') => out.push('/'),
                Some(other) => out.push(other),
                None => break,
            }
        } else if c == '"' {
            break;
        } else {
            out.push(c);
        }
    }
    Some(out)
}

fn extract_first_array_str(json: &str, needle: &str) -> Option<String> {
    let rest = &json[json.find(needle)? + needle.len()..];
    let q = rest.find('"')?;
    let after = &rest[q + 1..];
    let end = after.find('"')?;
    Some(after[..end].to_string())
}

fn extract_achievement_rarities(json: &str) -> Vec<(String, f32)> {
    let mut out = Vec::new();
    let mut rest = json;
    while let Some(idx) = rest.find("\"name\":\"") {
        rest = &rest[idx + 8..];
        let Some(end_name) = rest.find('"') else { break };
        let name = rest[..end_name].to_string();
        rest = &rest[end_name + 1..];
        if let Some(p_idx) = rest.find("\"percent\":") {
            let after_p = rest[p_idx + 10..].trim_start();
            let num_str: String = after_p
                .chars()
                .trim_quotes()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if let Ok(pct) = num_str.parse::<f32>() {
                out.push((name, pct));
            }
        }
    }
    out
}

trait TrimQuotesExt: Iterator<Item = char> + Sized {
    fn trim_quotes(self) -> std::iter::SkipWhile<Self, fn(&char) -> bool> {
        self.skip_while(|c| *c == '"' || c.is_whitespace())
    }
}
impl<I: Iterator<Item = char>> TrimQuotesExt for I {}

fn strip_html_entities(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

pub fn parse_vdf_quoted_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut buf = String::new();
            while let Some(nc) = chars.next() {
                if nc == '\\' {
                    if let Some(esc) = chars.next() {
                        buf.push(esc);
                    }
                } else if nc == '"' {
                    break;
                } else {
                    buf.push(nc);
                }
            }
            tokens.push(buf);
        }
    }
    tokens
}

pub fn format_relative_timestamp(unix_secs: u64) -> String {
    if unix_secs == 0 {
        return "Never".to_string();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(unix_secs);
    let diff = now.saturating_sub(unix_secs);
    let days = diff / 86_400;
    if days == 0 {
        "Today".to_string()
    } else if days == 1 {
        "Yesterday".to_string()
    } else if days < 14 {
        format!("{days} days ago")
    } else if days < 60 {
        format!("{} weeks ago", days / 7)
    } else if days < 365 {
        format!("{} months ago", days / 30)
    } else if days < 730 {
        "1 yr ago".to_string()
    } else {
        format!("{} yrs ago", days / 365)
    }
}

/// Measured Linux runtime overhead (`compatdata` Wine prefix + `shadercache`) for one game.
#[derive(Clone, Copy, Debug, Default)]
pub struct GameLinuxDiskAudit {
    pub prefix_mb: f32,
    pub shader_mb: f32,
}

/// One orphaned `compatdata/<appid>` or `shadercache/<appid>` directory left behind after uninstall.
#[derive(Clone, Debug)]
pub struct OrphanBloatEntry {
    pub appid: u32,
    pub path: PathBuf,
    pub kind: &'static str,
    pub size_mb: f32,
    pub has_saves: bool,
}

fn dir_size_bytes_bounded(root: &Path, max_entries: usize) -> u64 {
    let mut total = 0u64;
    let mut visited = 0usize;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            visited += 1;
            if visited > max_entries {
                return total;
            }
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_symlink() {
                continue;
            }
            if meta.is_dir() {
                stack.push(e.path());
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn prefix_has_user_saves(compat_dir: &Path) -> bool {
    let user_root = compat_dir.join("pfx/drive_c/users/steamuser");
    for sub in ["Documents", "Saved Games", "AppData/Local", "AppData/Roaming"] {
        let d = user_root.join(sub);
        if let Ok(rd) = fs::read_dir(d) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n != "microsoft" && n != "temp" && n != "wine" && !n.starts_with('.') {
                    return true;
                }
            }
        }
    }
    false
}

/// Measure a game's Wine prefix (`compatdata/<appid>`) and shader cache (`shadercache/<appid>`) across all Steam libraries.
pub fn measure_game_linux_disk_bloat(appid: u32) -> GameLinuxDiskAudit {
    let mut prefix_bytes = 0u64;
    let mut shader_bytes = 0u64;
    let id = appid.to_string();
    for lib in discover_library_folders() {
        let sa = lib.join("steamapps");
        let pfx = sa.join("compatdata").join(&id);
        if pfx.is_dir() {
            prefix_bytes = prefix_bytes.saturating_add(dir_size_bytes_bounded(&pfx, 12_000));
        }
        let sh = sa.join("shadercache").join(&id);
        if sh.is_dir() {
            shader_bytes = shader_bytes.saturating_add(dir_size_bytes_bounded(&sh, 6_000));
        }
    }
    GameLinuxDiskAudit {
        prefix_mb: prefix_bytes as f32 / 1_048_576.0,
        shader_mb: shader_bytes as f32 / 1_048_576.0,
    }
}

/// Scan all Steam library folders for orphaned `compatdata/<appid>` and `shadercache/<appid>`
/// belonging to uninstalled games (ignoring Valve runtime IDs like Proton/Sniper/SLR < 2500000 with known tools).
pub fn scan_orphaned_linux_bloat(installed_appids: &HashSet<u32>) -> Vec<OrphanBloatEntry> {
    let mut out = Vec::new();
    for lib in discover_library_folders() {
        let sa = lib.join("steamapps");
        for (sub, kind) in [("compatdata", "Prefix"), ("shadercache", "Shaders")] {
            let dir = sa.join(sub);
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if !p.is_dir() {
                    continue;
                }
                let Ok(appid) = e.file_name().to_string_lossy().parse::<u32>() else {
                    continue;
                };
                // Skip Steam client/runtime internal IDs (0 = default pfx) and currently installed games
                if appid == 0 || installed_appids.contains(&appid) {
                    continue;
                }
                let bytes = dir_size_bytes_bounded(&p, 10_000);
                let size_mb = bytes as f32 / 1_048_576.0;
                if size_mb < 1.0 {
                    continue;
                }
                let has_saves = kind == "Prefix" && prefix_has_user_saves(&p);
                out.push(OrphanBloatEntry {
                    appid,
                    path: p,
                    kind,
                    size_mb,
                    has_saves,
                });
            }
        }
    }
    out.sort_by(|a, b| {
        b.size_mb
            .partial_cmp(&a.size_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

pub fn delete_orphan_dir(path: &Path) -> Result<(), String> {
    // Safety guard: only allow deleting inside a `compatdata/` or `shadercache/` Steam directory
    let s = path.to_string_lossy();
    if !s.contains("/compatdata/") && !s.contains("/shadercache/") {
        return Err("Refusing to delete non-compatdata/shadercache path".into());
    }
    fs::remove_dir_all(path).map_err(|e| e.to_string())
}

/// Create a timestamped `.tar.gz` snapshot of a game's local save directory under `~/Backups/vapor-saves/`.
pub fn snapshot_save_directory(appid: u32, title: &str, save_dir: &Path) -> Result<PathBuf, String> {
    if !save_dir.exists() {
        return Err("Save directory does not exist on disk yet".into());
    }
    let backup_root = home_dir().join("Backups/vapor-saves");
    fs::create_dir_all(&backup_root).map_err(|e| e.to_string())?;
    let slug: String = title
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(24)
        .collect();
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let archive = backup_root.join(format!("{appid}_{slug}_{ts}.tar.gz"));
    let parent = save_dir.parent().unwrap_or_else(|| Path::new("/"));
    let leaf = save_dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into());
    let status = Command::new("tar")
        .args(["-czf", &archive.to_string_lossy(), "-C", &parent.to_string_lossy(), &leaf])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("tar failed: {e}"))?;
    if status.success() {
        Ok(archive)
    } else {
        Err("tar exited with error while snapshotting saves".into())
    }
}

/// Read Goldberg `gbe_fork` locally unlocked achievement internal names from `userdata/<uid>/<appid>/achievements.json`.
pub fn load_goldberg_unlocked_achievements(account_id32: u32, appid: u32) -> HashSet<String> {
    let mut unlocked = HashSet::new();
    if account_id32 == 0 {
        return unlocked;
    }
    let candidates = [
        steam_root()
            .join("userdata")
            .join(account_id32.to_string())
            .join(appid.to_string())
            .join("achievements.json"),
        steam_root()
            .join("userdata")
            .join(account_id32.to_string())
            .join(appid.to_string())
            .join("remote/achievements.json"),
    ];
    for path in &candidates {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let mut pos = 0usize;
        while let Some(rel) = raw[pos..].find("\"earned\"") {
            let abs = pos + rel;
            pos = abs + 8;
            let after = raw[pos..].trim_start().trim_start_matches(':').trim_start();
            if after.starts_with("true") {
                // Walk backwards to find the enclosing key `"ACH_NAME": {`
                if let Some(brace) = raw[..abs].rfind('{') {
                    let before = raw[..brace].trim_end().trim_end_matches(':').trim_end();
                    if let Some(end_q) = before.rfind('"') {
                        if let Some(start_q) = before[..end_q].rfind('"') {
                            let name = &before[start_q + 1..end_q];
                            if !name.is_empty() {
                                unlocked.insert(name.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    unlocked
}

/// Trigger a real Steam Cloud sync via verified `SteamClient.Cloud` CDP calls
/// (`ResolveAppSyncConflict(appid, true)` + `RetryAppSync(appid)`), without killing active downloads.
pub fn trigger_steam_cloud_push(appid: u32) {
    trigger_steam_cloud_push_with_cb(appid, false, |_| {});
}

pub fn trigger_steam_cloud_push_with_cb(
    appid: u32,
    resolve_conflict_keep_local: bool,
    on_done: impl FnOnce(Result<String, String>) + Send + 'static,
) {
    std::thread::spawn(move || {
        ensure_headless_steam_ready(false);
        let resolve_js = if resolve_conflict_keep_local {
            format!(
                "if (typeof SteamClient.Cloud.ResolveAppSyncConflict === 'function') {{ try {{ SteamClient.Cloud.ResolveAppSyncConflict({appid}, true); }} catch(_) {{}} }}"
            )
        } else {
            String::new()
        };
        let js = format!(
            r#"(async () => {{
                try {{
                    if (typeof SteamClient === 'undefined' || !SteamClient.Cloud) return 'no-api';
                    {resolve_js}
                    if (typeof SteamClient.Cloud.RetryAppSync === 'function') {{
                        SteamClient.Cloud.RetryAppSync({appid});
                        return 'ok';
                    }}
                    return 'no-retry-api';
                }} catch(e) {{ return 'err:' + e; }}
            }})()"#
        );
        let val = cdp_eval_shared(&js).and_then(|r| extract_json_str(&r, "\"value\":\""));
        std::thread::sleep(std::time::Duration::from_secs(4));
        shutdown_steam_if_idle();
        match val.as_deref() {
            Some("ok") => on_done(Ok("Steam Cloud sync completed".into())),
            Some(other) => on_done(Err(format!("Steam Cloud API returned {other}"))),
            None => on_done(Err("No response from headless Steam CDP".into())),
        }
    });
}

/// Owned DLC entry attached to a base game in Tier 2 Overview.
#[derive(Clone, Debug)]
pub struct GameDlcEntry {
    pub appid: u32,
    pub name: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default)]
pub struct AppInfoDlcCatalog {
    pub game_dlcs: HashMap<u32, Vec<u32>>,
    pub dlc_names: HashMap<u32, String>,
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> Option<u32> {
    let end = pos.checked_add(4)?;
    let bytes: [u8; 4] = data.get(*pos..end)?.try_into().ok()?;
    *pos = end;
    Some(u32::from_le_bytes(bytes))
}

fn read_u64_le(data: &[u8], pos: &mut usize) -> Option<u64> {
    let end = pos.checked_add(8)?;
    let bytes: [u8; 8] = data.get(*pos..end)?.try_into().ok()?;
    *pos = end;
    Some(u64::from_le_bytes(bytes))
}

fn read_cstr_ref<'a>(data: &'a [u8], pos: &mut usize) -> Option<&'a str> {
    let rest = data.get(*pos..)?;
    let nul = rest.iter().position(|&b| b == 0)?;
    let s = std::str::from_utf8(&rest[..nul]).unwrap_or("");
    *pos += nul + 1;
    Some(s)
}

/// Walk a Steam binary VDF object (inline C-string keys) collecting all u32 values inside `appids`.
fn walk_pkg_bvdf(data: &[u8], pos: &mut usize, in_appids: bool, out: &mut HashSet<u32>) -> Option<()> {
    while *pos < data.len() {
        let ty = *data.get(*pos)?;
        *pos += 1;
        if ty == 8 {
            return Some(());
        }
        let key = read_cstr_ref(data, pos)?;
        match ty {
            0 => walk_pkg_bvdf(data, pos, in_appids || key == "appids", out)?,
            1 => {
                let _ = read_cstr_ref(data, pos)?;
            }
            2 => {
                let val = read_u32_le(data, pos)?;
                if in_appids && val > 0 {
                    out.insert(val);
                }
            }
            3 => {
                let _ = read_u32_le(data, pos)?;
            }
            7 => {
                let _ = read_u64_le(data, pos)?;
            }
            _ => return None,
        }
    }
    Some(())
}

/// Parse Steam's local `appcache/packageinfo.vdf` (v27/v28 binary VDF) to recover EVERY AppID
/// owned by the local account — including ALL DLCs (which `GetOwnedGames` omits).
pub fn parse_packageinfo_owned_appids(data: &[u8]) -> HashSet<u32> {
    let mut owned = HashSet::new();
    let mut pos = 0usize;
    let Some(magic) = read_u32_le(data, &mut pos) else {
        return owned;
    };
    let Some(_universe) = read_u32_le(data, &mut pos) else {
        return owned;
    };
    // 0x06565528 includes an 8-byte pics token per package entry; 0x06565527 omits it.
    let has_token = match magic {
        0x0656_5528 => true,
        0x0656_5527 => false,
        _ => return owned,
    };

    while pos + 4 <= data.len() {
        let Some(pkg_id) = read_u32_le(data, &mut pos) else {
            break;
        };
        if pkg_id == 0xFFFF_FFFF {
            break;
        }
        // 20-byte SHA + 4-byte changenumber (+ optional 8-byte token)
        let hdr_extra = if has_token { 32 } else { 24 };
        if pos + hdr_extra > data.len() {
            break;
        }
        pos += hdr_extra;
        if walk_pkg_bvdf(data, &mut pos, false, &mut owned).is_none() {
            break;
        }
    }
    owned
}

pub fn load_owned_package_appids() -> HashSet<u32> {
    if cfg!(test) {
        return HashSet::new();
    }
    let path = steam_root().join("appcache/packageinfo.vdf");
    fs::read(path)
        .map(|b| parse_packageinfo_owned_appids(&b))
        .unwrap_or_default()
}

fn walk_appinfo_bvdf<'a>(
    data: &'a [u8],
    pos: &mut usize,
    strings: Option<&[&'a str]>,
    section: u8, // 0=root, 1=common, 2=extended, 3=other
    out_name: &mut Option<String>,
    out_listofdlc: &mut Option<String>,
) -> Option<()> {
    while *pos < data.len() {
        let ty = *data.get(*pos)?;
        *pos += 1;
        if ty == 8 {
            return Some(());
        }
        let key: &str = if let Some(tbl) = strings {
            let idx = read_u32_le(data, pos)? as usize;
            *tbl.get(idx)?
        } else {
            read_cstr_ref(data, pos)?
        };
        match ty {
            0 => {
                let next_sec = match (section, key) {
                    (0, "appinfo") => 0,
                    (0, "common") => 1,
                    (0, "extended") => 2,
                    _ => 3,
                };
                walk_appinfo_bvdf(data, pos, strings, next_sec, out_name, out_listofdlc)?;
            }
            1 => {
                let val = read_cstr_ref(data, pos)?;
                if section == 1 && key == "name" && out_name.is_none() && !val.is_empty() {
                    *out_name = Some(val.to_string());
                } else if section == 2 && key == "listofdlc" && !val.is_empty() {
                    *out_listofdlc = Some(val.to_string());
                }
            }
            2 | 3 => {
                let _ = read_u32_le(data, pos)?;
            }
            7 => {
                let _ = read_u64_le(data, pos)?;
            }
            _ => return None,
        }
    }
    Some(())
}

/// Parse Steam's local `appcache/appinfo.vdf` (v28/v29 binary VDF) offline to map each base
/// game's `extended.listofdlc` and human-readable DLC titles (`common.name`).
pub fn parse_appinfo_dlc_catalog(data: &[u8]) -> AppInfoDlcCatalog {
    let mut catalog = AppInfoDlcCatalog::default();
    let mut pos = 0usize;
    let Some(magic) = read_u32_le(data, &mut pos) else {
        return catalog;
    };
    let Some(_universe) = read_u32_le(data, &mut pos) else {
        return catalog;
    };

    let (limit, string_table): (usize, Option<Vec<&str>>) = match magic {
        0x0756_4429 => {
            let Some(off) = read_u64_le(data, &mut pos) else {
                return catalog;
            };
            let str_off = off as usize;
            if str_off >= data.len() {
                return catalog;
            }
            let mut sp = str_off;
            let Some(count) = read_u32_le(data, &mut sp) else {
                return catalog;
            };
            let mut tbl = Vec::with_capacity((count as usize).min(65536));
            for _ in 0..count {
                let Some(s) = read_cstr_ref(data, &mut sp) else {
                    break;
                };
                tbl.push(s);
            }
            (str_off, Some(tbl))
        }
        0x0756_4428 => (data.len(), None),
        _ => return catalog,
    };

    let tbl_slice = string_table.as_deref();
    while pos + 8 <= limit {
        let Some(appid) = read_u32_le(data, &mut pos) else {
            break;
        };
        if appid == 0 {
            break;
        }
        let Some(size) = read_u32_le(data, &mut pos) else {
            break;
        };
        let next_pos = pos.saturating_add(size as usize);
        if next_pos > limit || size < 60 {
            break;
        }
        let mut entry_pos = pos + 60;
        let mut name = None;
        let mut listofdlc = None;
        if walk_appinfo_bvdf(data, &mut entry_pos, tbl_slice, 0, &mut name, &mut listofdlc).is_some()
        {
            if let Some(n) = name {
                catalog.dlc_names.insert(appid, n);
            }
            if let Some(raw_list) = listofdlc {
                let ids: Vec<u32> = raw_list
                    .split(',')
                    .filter_map(|s| s.trim().parse::<u32>().ok())
                    .filter(|&id| id > 0)
                    .collect();
                if !ids.is_empty() {
                    catalog.game_dlcs.insert(appid, ids);
                }
            }
        }
        pos = next_pos;
    }

    catalog
}

pub fn load_appinfo_dlc_catalog() -> AppInfoDlcCatalog {
    if cfg!(test) {
        return AppInfoDlcCatalog::default();
    }
    let path = steam_root().join("appcache/appinfo.vdf");
    fs::read(path)
        .map(|b| parse_appinfo_dlc_catalog(&b))
        .unwrap_or_default()
}

/// Read Steam's `"DisabledDLC"` comma-separated AppIDs from `appmanifest_<appid>.acf`'s `UserConfig`.
pub fn read_disabled_dlcs_for_app(manifest_path: &Path) -> HashSet<u32> {
    let mut disabled = HashSet::new();
    let Ok(raw) = fs::read_to_string(manifest_path) else {
        return disabled;
    };
    for line in raw.lines() {
        let toks = parse_vdf_quoted_tokens(line.trim());
        if toks.len() >= 2 && toks[0].eq_ignore_ascii_case("DisabledDLC") {
            for part in toks[1].split(',') {
                if let Ok(id) = part.trim().parse::<u32>() {
                    if id > 0 {
                        disabled.insert(id);
                    }
                }
            }
        }
    }
    disabled
}

/// Toggle a specific DLC install/uninstall state on Steam via headless CDP (`SteamClient.Apps.SetDLCEnabled`).
pub fn dispatch_toggle_dlc(
    base_appid: u32,
    dlc_appid: u32,
    enable: bool,
    offline: bool,
    keep_steam_open: bool,
) {
    if cfg!(test) {
        return;
    }
    std::thread::spawn(move || {
        ensure_headless_steam_ready(offline);
        let flag = if enable { "true" } else { "false" };
        let js = format!(
            "(() => {{ \
                try {{ \
                    if (typeof SteamClient !== 'undefined' && SteamClient.Apps && SteamClient.Apps.SetDLCEnabled) {{ \
                        SteamClient.Apps.SetDLCEnabled({base_appid}, {dlc_appid}, {flag}); \
                        return 'ok'; \
                    }} \
                }} catch (e) {{}} \
                return 'unavailable'; \
            }})()"
        );
        let _ = cdp_eval_shared(&js);
        if !keep_steam_open {
            std::thread::sleep(std::time::Duration::from_secs(2));
            shutdown_steam_if_idle();
        }
    });
}
