// SPDX-License-Identifier: GPL-3.0-or-later
//! 3-Signal Pre-Launch Classifier, Deterministic HDR Router, 4-Rung Escalation State Machine,
//! and Gamescope FSR/NIS + `lsfg-vk` configuration helpers (Ideas #26 & #31).

use crate::launch_opts::{LaunchToggle, SystemLaunchProfile, TokenKind};
use crate::steam::{app_config_dir, discover_library_folders};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_SCAN_BYTES_PER_EXE: usize = 24 * 1024 * 1024;
const MAX_SCAN_EXES: usize = 3;
const PCGW_CACHE_TTL_SECS: u64 = 14 * 24 * 3600;

/// Signal A: offline PE header + bounded byte-window scan of a game's main executable(s).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalBinarySignals {
    pub scanned_exes: usize,
    pub is_32bit_legacy: bool,
    pub uses_dx9_or_opengl: bool,
    pub has_modern_api: bool,
    pub has_third_party_launcher_or_ac: bool,
    pub has_set_color_space1: bool,
    pub has_vk_ext_hdr_metadata: bool,
    pub has_nvapi_hdr: bool,
}

impl LocalBinarySignals {
    pub fn has_any_hdr_symbol(&self) -> bool {
        self.has_set_color_space1 || self.has_vk_ext_hdr_metadata || self.has_nvapi_hdr
    }

    pub fn is_modern_hdr_only(&self) -> bool {
        (self.has_set_color_space1 || self.has_vk_ext_hdr_metadata) && !self.has_nvapi_hdr
    }
}

/// Signal C: structured capabilities fetched from PCGamingWiki Cargo API (cached 14d).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PcgwCapabilities {
    pub video_hdr: Option<bool>,
    pub steam_input: Option<String>,
}

/// Deterministic display/compositor route predicted by Signals A + B + C.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PredictedDisplayTier {
    /// Clean `%command%` baseline for stability & multi-launcher compatibility.
    XWaylandDefault,
    /// Native Wine-Wayland HDR (`PROTON_ENABLE_WAYLAND=1 PROTON_ENABLE_HDR=1`).
    WineWaylandHdr,
    /// Nested Gamescope HDR (`DXVK_HDR=1 gamescope -W -H -r -f --hdr-enabled`).
    GamescopeHdr,
    /// Nested Gamescope borderless + cursor grab (`gamescope -b --force-grab-cursor`).
    GamescopeCompat,
    /// Nested Gamescope for legacy 32-bit/DX9/OpenGL or fractional Wayland scaling.
    GamescopeLegacy,
}

impl PredictedDisplayTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::XWaylandDefault => "XWayland (Default)",
            Self::WineWaylandHdr => "Wine-Wayland HDR",
            Self::GamescopeHdr => "Gamescope HDR",
            Self::GamescopeCompat => "Gamescope Compat",
            Self::GamescopeLegacy => "Gamescope Legacy",
        }
    }
}

/// Full classifier result surfaced in Guided Setup & persisted rung metadata.
#[derive(Clone, Debug)]
pub struct LaunchClassification {
    pub predicted_tier: PredictedDisplayTier,
    #[allow(dead_code)]
    pub binary: LocalBinarySignals,
    #[allow(dead_code)]
    pub pcgw: PcgwCapabilities,
    pub reasons: Vec<String>,
}

/// Expandable Gamescope spatial upscaler mode (Idea #31).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpscaleMode {
    Off,
    Fsr,
    Nis,
}

impl UpscaleMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Fsr => "FSR 1.0",
            Self::Nis => "NIS",
        }
    }

    pub fn flag_val(self) -> Option<&'static str> {
        match self {
            Self::Off => None,
            Self::Fsr => Some("fsr"),
            Self::Nis => Some("nis"),
        }
    }
}

/// Dynamically computed render resolution preset for Gamescope FSR/NIS.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpscalePreset {
    pub label: String,
    pub width: u32,
    pub height: u32,
}

/// Optional headless `lsfg-vk` frame generation settings (Idea #31).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LsfgSettings {
    pub enabled: bool,
    pub multiplier: u8,
    pub flow_scale: u8,
    pub perf_mode: bool,
    pub fps_cap: u32,
}

impl Default for LsfgSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            multiplier: 2,
            flow_scale: 100,
            perf_mode: false,
            fps_cap: 0,
        }
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Signal A: Offline PE Header + Bounded Byte-Window Scan
// ---------------------------------------------------------------------------

/// Parse the COFF machine field of a Windows PE header: returns `Some(true)` for PE32 (0x014c),
/// `Some(false)` for PE32+ (0x8664 / 0xAA64), or `None` if not a valid PE image.
pub fn parse_pe_is_32bit(bytes: &[u8]) -> Option<bool> {
    if bytes.len() < 0x40 || &bytes[0..2] != b"MZ" {
        return None;
    }
    let pe_off = u32::from_le_bytes([bytes[0x3c], bytes[0x3d], bytes[0x3e], bytes[0x3f]]) as usize;
    if pe_off + 6 > bytes.len() || &bytes[pe_off..pe_off + 4] != b"PE\0\0" {
        return None;
    }
    let machine = u16::from_le_bytes([bytes[pe_off + 4], bytes[pe_off + 5]]);
    match machine {
        0x014c => Some(true),
        0x8664 | 0xaa64 => Some(false),
        _ => None,
    }
}

fn contains_bytes_ci(haystack: &[u8], needle_lower: &[u8]) -> bool {
    if needle_lower.is_empty() || haystack.len() < needle_lower.len() {
        return false;
    }
    let first = needle_lower[0];
    let limit = haystack.len() - needle_lower.len();
    let mut i = 0;
    while i <= limit {
        let b = haystack[i].to_ascii_lowercase();
        if b == first {
            let mut matched = true;
            for j in 1..needle_lower.len() {
                if haystack[i + j].to_ascii_lowercase() != needle_lower[j] {
                    matched = false;
                    break;
                }
            }
            if matched {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn scan_bytes_into_signals(bytes: &[u8], sig: &mut LocalBinarySignals) {
    if parse_pe_is_32bit(bytes) == Some(true) {
        sig.is_32bit_legacy = true;
    }
    if contains_bytes_ci(bytes, b"setcolorspace1") {
        sig.has_set_color_space1 = true;
    }
    if contains_bytes_ci(bytes, b"vk_ext_hdr_metadata") {
        sig.has_vk_ext_hdr_metadata = true;
    }
    if contains_bytes_ci(bytes, b"nvapi_disp_hdrcolorcontrol") {
        sig.has_nvapi_hdr = true;
    }
    if contains_bytes_ci(bytes, b"d3d12.dll")
        || contains_bytes_ci(bytes, b"d3d11.dll")
        || contains_bytes_ci(bytes, b"vulkan-1.dll")
    {
        sig.has_modern_api = true;
    }
    if contains_bytes_ci(bytes, b"d3d9.dll")
        || contains_bytes_ci(bytes, b"opengl32.dll")
        || contains_bytes_ci(bytes, b"ddraw.dll")
    {
        sig.uses_dx9_or_opengl = true;
    }
    if contains_bytes_ci(bytes, b"easyanticheat")
        || contains_bytes_ci(bytes, b"battleye")
        || contains_bytes_ci(bytes, b"ubisoftconnect")
        || contains_bytes_ci(bytes, b"uplay_r")
        || contains_bytes_ci(bytes, b"eadesktop")
        || contains_bytes_ci(bytes, b"originthinsetup")
    {
        sig.has_third_party_launcher_or_ac = true;
    }
}

fn binary_cache_path() -> PathBuf {
    app_config_dir().join("binary_signals_cache.tsv")
}

fn load_binary_cache(key: &str) -> Option<LocalBinarySignals> {
    let raw = fs::read_to_string(binary_cache_path()).ok()?;
    for line in raw.lines() {
        let mut cols = line.split('\t');
        if cols.next()? != key {
            continue;
        }
        let bits = cols.next()?.parse::<u32>().ok()?;
        let scanned_exes = cols.next().and_then(|s| s.parse().ok()).unwrap_or(1);
        return Some(LocalBinarySignals {
            scanned_exes,
            is_32bit_legacy: bits & 1 != 0,
            uses_dx9_or_opengl: bits & 2 != 0,
            has_modern_api: bits & 4 != 0,
            has_third_party_launcher_or_ac: bits & 8 != 0,
            has_set_color_space1: bits & 16 != 0,
            has_vk_ext_hdr_metadata: bits & 32 != 0,
            has_nvapi_hdr: bits & 64 != 0,
        });
    }
    None
}

fn save_binary_cache(key: &str, sig: &LocalBinarySignals) {
    let bits: u32 = (sig.is_32bit_legacy as u32)
        | ((sig.uses_dx9_or_opengl as u32) << 1)
        | ((sig.has_modern_api as u32) << 2)
        | ((sig.has_third_party_launcher_or_ac as u32) << 3)
        | ((sig.has_set_color_space1 as u32) << 4)
        | ((sig.has_vk_ext_hdr_metadata as u32) << 5)
        | ((sig.has_nvapi_hdr as u32) << 6);
    let path = binary_cache_path();
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .map(|s| {
            s.lines()
                .filter(|l| !l.starts_with(&format!("{key}\t")))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    lines.push(format!("{key}\t{bits}\t{}", sig.scanned_exes));
    if lines.len() > 256 {
        let drop_n = lines.len() - 256;
        lines.drain(0..drop_n);
    }
    let _ = fs::create_dir_all(app_config_dir());
    let _ = fs::write(&path, lines.join("\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
}

fn collect_candidate_exes(install_dir: &Path) -> Vec<(PathBuf, u64, u64)> {
    let mut found: Vec<(PathBuf, u64, u64)> = Vec::new();
    let skip_names = ["unins000.exe", "uninstall.exe", "vcredist", "dxsetup", "crashhandler", "unitycrashhandler"];
    let mut stack = vec![(install_dir.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let p = entry.path();
            let Ok(ft) = entry.file_type() else {
                continue;
            };
            if ft.is_dir() {
                if depth < 2 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let name = p
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if name.contains("easyanticheat")
                || name.contains("eac_launcher")
                || name.contains("battleye")
                || name.contains("uplay")
                || name.contains("ubisoft")
                || name.contains("eadesktop")
            {
                // Still record exe size for sorting; folder scan below also sets AC flag.
            }
            if !name.ends_with(".exe") || skip_names.iter().any(|s| name.contains(s)) {
                continue;
            }
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if meta.file_type().is_symlink() {
                    continue;
                }
                let mtime = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                found.push((p, meta.len(), mtime));
            }
        }
    }
    // Prefer largest executables (main game binaries) first.
    found.sort_by(|a, b| b.1.cmp(&a.1));
    found.truncate(MAX_SCAN_EXES);
    found
}

/// Signal A: scan up to 3 largest `.exe` files (bounded 24 MB window each, cached by size+mtime)
/// plus shallow directory markers for third-party launchers / anti-cheat.
pub fn scan_local_binary_signals(install_dir: &Path) -> LocalBinarySignals {
    if !install_dir.is_dir() {
        return LocalBinarySignals::default();
    }
    let exes = collect_candidate_exes(install_dir);
    let cache_key = format!(
        "{}:{}",
        install_dir.to_string_lossy(),
        exes.iter()
            .map(|(p, sz, mt)| format!(
                "{}={sz}:{mt}",
                p.file_name().unwrap_or_default().to_string_lossy()
            ))
            .collect::<Vec<_>>()
            .join(",")
    );
    if let Some(cached) = load_binary_cache(&cache_key) {
        return cached;
    }

    let mut sig = LocalBinarySignals {
        scanned_exes: exes.len(),
        ..Default::default()
    };

    // Fast filename-level AC / launcher check
    if let Ok(rd) = fs::read_dir(install_dir) {
        for entry in rd.flatten() {
            let n = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if n.contains("easyanticheat")
                || n.contains("battleye")
                || n.contains("eadesktop")
                || n.contains("uplay")
                || n.contains("ubisoft")
                || n.contains("origin")
            {
                sig.has_third_party_launcher_or_ac = true;
            }
        }
    }

    let mut buf = Vec::new();
    for (exe_path, sz, _) in exes {
        let Ok(f) = File::open(&exe_path) else {
            continue;
        };
        let to_read = (sz as usize).min(MAX_SCAN_BYTES_PER_EXE);
        buf.clear();
        buf.reserve(to_read);
        let _ = f.take(to_read as u64).read_to_end(&mut buf);
        scan_bytes_into_signals(&buf, &mut sig);
    }

    // Legacy classification only applies if modern DX12/DX11/Vulkan imports weren't seen
    if sig.has_modern_api {
        sig.uses_dx9_or_opengl = false;
    }
    save_binary_cache(&cache_key, &sig);
    sig
}

// ---------------------------------------------------------------------------
// Signal B: Fractional Scaling & lsfg-vk / Lossless Scaling Discovery
// ---------------------------------------------------------------------------

/// Parse `"scale": 1.25` from the focused / best real output in `hyprctl monitors -j`.
pub fn parse_hyprland_monitor_scale(json: &str) -> f32 {
    crate::launch_opts::parse_hyprland_monitor_scale_from_json(json).unwrap_or(1.0)
}

pub fn detect_monitor_scale() -> f32 {
    if let Ok(out) = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            return parse_hyprland_monitor_scale(&String::from_utf8_lossy(&out.stdout));
        }
    }
    if let Ok(out) = Command::new("wlr-randr")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                if let Some(rest) = line.trim().strip_prefix("Scale:") {
                    if let Ok(v) = rest.trim().parse::<f32>() {
                        if v > 0.1 {
                            return v;
                        }
                    }
                }
            }
        }
    }
    1.0
}

/// Auto-detect installed `lsfg-vk` Vulkan layer JSON and Steam's `Lossless.dll`.
pub fn detect_lsfg_vk_and_dll() -> (bool, Option<PathBuf>) {
    let mut layer_dirs = vec![
        PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
        PathBuf::from("/usr/share/vulkan/explicit_layer.d"),
    ];
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        layer_dirs.push(home.join(".local/share/vulkan/implicit_layer.d"));
        layer_dirs.push(home.join(".local/share/vulkan/explicit_layer.d"));
    }
    let has_layer = layer_dirs.into_iter().any(|d| {
        fs::read_dir(d)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .any(|e| {
                let n = e.file_name().to_string_lossy().to_ascii_lowercase();
                n.contains("lsfg") && n.ends_with(".json")
            })
    });

    let mut dll_path: Option<PathBuf> = None;
    for lib in discover_library_folders() {
        let cand = lib.join("steamapps/common/Lossless Scaling/Lossless.dll");
        if cand.is_file() {
            dll_path = Some(cand);
            break;
        }
    }
    (has_layer, dll_path)
}

fn parse_json_number_field(json: &str, key: &str) -> Option<f64> {
    let idx = json.find(key)?;
    let rest = json[idx + key.len()..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

fn parse_json_string_field(json: &str, key: &str) -> Option<String> {
    let idx = json.find(key)?;
    let rest = json[idx + key.len()..].trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

// ---------------------------------------------------------------------------
// Signal C: PCGamingWiki Cargo API (Video.HDR & Input.Steam_Input, cached 14d)
// ---------------------------------------------------------------------------

pub fn parse_pcgw_cargo_json(json: &str) -> PcgwCapabilities {
    let mut caps = PcgwCapabilities::default();
    // Scope matches to the first `"title":{...}` object when present so unrelated fields
    // elsewhere in the response cannot spoof HDR / Steam Input metadata.
    let scope = json
        .find("\"title\":")
        .map(|i| &json[i..])
        .unwrap_or(json);
    if let Some(hdr_raw) = parse_json_string_field(scope, "\"HDR\":") {
        let low = hdr_raw.trim().to_ascii_lowercase();
        caps.video_hdr = match low.as_str() {
            "true" | "yes" | "limited" | "native" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        };
    }
    if let Some(si) = parse_json_string_field(scope, "\"Steam Input\":")
        .or_else(|| parse_json_string_field(scope, "\"Steam_Input\":"))
    {
        let trimmed = si.trim();
        if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("null") {
            caps.steam_input = Some(trimmed.to_string());
        }
    }
    caps
}

fn pcgw_cargo_cache_path() -> PathBuf {
    app_config_dir().join("pcgw_cargo_cache.tsv")
}

fn load_pcgw_cargo_cache(appid: u32) -> Option<PcgwCapabilities> {
    let raw = fs::read_to_string(pcgw_cargo_cache_path()).ok()?;
    let now = now_unix_secs();
    for line in raw.lines() {
        let mut cols = line.split('\t');
        let id = cols.next()?.parse::<u32>().ok()?;
        if id != appid {
            continue;
        }
        let ts = cols.next()?.parse::<u64>().ok()?;
        if now.saturating_sub(ts) > PCGW_CACHE_TTL_SECS {
            return None;
        }
        let video_hdr = match cols.next().unwrap_or("") {
            "1" => Some(true),
            "0" => Some(false),
            _ => None,
        };
        let steam_input = cols
            .next()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        return Some(PcgwCapabilities {
            video_hdr,
            steam_input,
        });
    }
    None
}

fn save_pcgw_cargo_cache(appid: u32, caps: &PcgwCapabilities) {
    let path = pcgw_cargo_cache_path();
    let prefix = format!("{appid}\t");
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .map(|s| {
            s.lines()
                .filter(|l| !l.starts_with(&prefix))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let hdr_code = match caps.video_hdr {
        Some(true) => "1",
        Some(false) => "0",
        None => "",
    };
    let si = caps.steam_input.as_deref().unwrap_or("").replace('\t', " ");
    lines.push(format!("{appid}\t{}\t{hdr_code}\t{si}", now_unix_secs()));
    let _ = fs::create_dir_all(app_config_dir());
    let _ = fs::write(&path, lines.join("\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
}

/// Query PCGamingWiki Cargo API for `Video.HDR` and `Input.Steam_Input` by Steam AppID.
pub fn fetch_pcgw_cargo_capabilities(appid: u32) -> Option<PcgwCapabilities> {
    if appid == 0 || appid >= 2_000_000_000 {
        return None;
    }
    if let Some(cached) = load_pcgw_cargo_cache(appid) {
        return Some(cached);
    }
    let url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=cargoquery&tables=Infobox_game,Video,Input&join_on=Infobox_game._pageID=Video._pageID,Infobox_game._pageID=Input._pageID&fields=Video.HDR,Input.Steam_Input&where=Infobox_game.Steam_AppID%20HOLDS%20%22{appid}%22&format=json"
    );
    let out = Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "4",
            "--max-time",
            "6",
            &url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json = String::from_utf8_lossy(&out.stdout);
    let caps = parse_pcgw_cargo_json(&json);
    save_pcgw_cargo_cache(appid, &caps);
    Some(caps)
}

// ---------------------------------------------------------------------------
// 3-Signal Classifier & Deterministic HDR Routing (Idea #26)
// ---------------------------------------------------------------------------

pub fn classify_launch_route(
    sys: &SystemLaunchProfile,
    binary: LocalBinarySignals,
    pcgw: PcgwCapabilities,
    is_native_linux: bool,
) -> LaunchClassification {
    let mut reasons: Vec<String> = Vec::new();
    let is_nvidia = sys.gpu_vendor.eq_ignore_ascii_case("NVIDIA");
    let is_fractional = (sys.monitor_scale - 1.0).abs() > 0.02;

    if is_native_linux {
        reasons.push("Native Linux title → XWayland/default baseline".into());
        return LaunchClassification {
            predicted_tier: PredictedDisplayTier::XWaylandDefault,
            binary,
            pcgw,
            reasons,
        };
    }

    // 1. Third-party launcher / anti-cheat -> XWayland baseline for stability
    if binary.has_third_party_launcher_or_ac {
        reasons.push("Signal A: Anti-cheat / third-party launcher detected → XWayland baseline".into());
        return LaunchClassification {
            predicted_tier: PredictedDisplayTier::XWaylandDefault,
            binary,
            pcgw,
            reasons,
        };
    }

    // 2. Deterministic HDR routing (when monitor & compositor support HDR)
    if sys.hdr_capable && sys.is_wayland {
        if binary.is_modern_hdr_only() && pcgw.video_hdr != Some(false) {
            reasons.push(
                "Signal A+C: Modern DX12/Vulkan HDR (SetColorSpace1 / VK_EXT_hdr_metadata) → Wine-Wayland HDR".into(),
            );
            return LaunchClassification {
                predicted_tier: PredictedDisplayTier::WineWaylandHdr,
                binary,
                pcgw,
                reasons,
            };
        }
        if binary.has_nvapi_hdr && pcgw.video_hdr != Some(false) {
            if is_nvidia {
                reasons.push(
                    "Signal A+B: NVAPI / boot-probed HDR on NVIDIA → Wine-Wayland HDR (avoids nested Gamescope)".into(),
                );
                return LaunchClassification {
                    predicted_tier: PredictedDisplayTier::WineWaylandHdr,
                    binary,
                    pcgw,
                    reasons,
                };
            }
            if sys.has_gamescope {
                reasons.push("Signal A+C: Legacy NVAPI HDR → Gamescope HDR".into());
                return LaunchClassification {
                    predicted_tier: PredictedDisplayTier::GamescopeHdr,
                    binary,
                    pcgw,
                    reasons,
                };
            }
            reasons.push(
                "Signal A+C: Legacy NVAPI HDR (gamescope unavailable) → Wine-Wayland HDR".into(),
            );
            return LaunchClassification {
                predicted_tier: PredictedDisplayTier::WineWaylandHdr,
                binary,
                pcgw,
                reasons,
            };
        }
        if pcgw.video_hdr == Some(true) {
            reasons.push("Signal C: PCGamingWiki verified HDR → Wine-Wayland HDR".into());
            return LaunchClassification {
                predicted_tier: PredictedDisplayTier::WineWaylandHdr,
                binary,
                pcgw,
                reasons,
            };
        }
    }

    // 3. Legacy 32-bit / DX9 / OpenGL -> Gamescope (unless NVIDIA discourages nested Gamescope)
    if (binary.is_32bit_legacy || binary.uses_dx9_or_opengl) && sys.has_gamescope && !is_nvidia {
        reasons.push("Signal A: Legacy 32-bit / DX9 / OpenGL → Gamescope".into());
        return LaunchClassification {
            predicted_tier: PredictedDisplayTier::GamescopeLegacy,
            binary,
            pcgw,
            reasons,
        };
    }

    // 4. Fractional Wayland scaling bias -> Gamescope on non-NVIDIA
    if sys.is_wayland && is_fractional && sys.has_gamescope && !is_nvidia {
        reasons.push(format!(
            "Signal B: Fractional scaling ({:.2}x) on Wayland → Gamescope",
            sys.monitor_scale
        ));
        return LaunchClassification {
            predicted_tier: PredictedDisplayTier::GamescopeLegacy,
            binary,
            pcgw,
            reasons,
        };
    }

    // 5. Default baseline: XWayland (%command%)
    if is_nvidia && (is_fractional || binary.is_32bit_legacy) {
        reasons.push("Signal B: NVIDIA GPU bias away from nested Gamescope → XWayland default".into());
    } else {
        reasons.push("Baseline: XWayland (%command%) for stability & launcher compatibility".into());
    }
    LaunchClassification {
        predicted_tier: PredictedDisplayTier::XWaylandDefault,
        binary,
        pcgw,
        reasons,
    }
}

// ---------------------------------------------------------------------------
// 4-Rung Escalation State Machine & Persistence (`launch_rungs.tsv`)
// ---------------------------------------------------------------------------

pub fn rung_label(rung: u8) -> &'static str {
    match rung {
        0 => "Rung 0 · Predicted Optimal",
        1 => "Rung 1 · Swap Compositor",
        2 => "Rung 2 · Gamescope Compat",
        _ => "Rung 3 · Clean XWayland",
    }
}

/// Resolve the effective display tier for a given `(predicted_tier, rung)`.
pub fn effective_tier_for_rung(
    predicted: PredictedDisplayTier,
    rung: u8,
) -> PredictedDisplayTier {
    match rung {
        0 => predicted,
        1 => match predicted {
            PredictedDisplayTier::WineWaylandHdr => PredictedDisplayTier::GamescopeHdr,
            PredictedDisplayTier::GamescopeHdr => PredictedDisplayTier::WineWaylandHdr,
            PredictedDisplayTier::GamescopeLegacy | PredictedDisplayTier::GamescopeCompat => {
                PredictedDisplayTier::XWaylandDefault
            }
            PredictedDisplayTier::XWaylandDefault => PredictedDisplayTier::GamescopeCompat,
        },
        2 => PredictedDisplayTier::GamescopeCompat,
        _ => PredictedDisplayTier::XWaylandDefault,
    }
}

/// Build the launch option string for a resolved `(predicted_tier, rung)`.
pub fn compose_rung_command(
    predicted: PredictedDisplayTier,
    rung: u8,
    sys: &SystemLaunchProfile,
) -> String {
    let eff = effective_tier_for_rung(predicted, rung);
    let vrr = if sys.vrr_capable {
        " --adaptive-sync"
    } else {
        ""
    };
    match eff {
        PredictedDisplayTier::XWaylandDefault => String::new(),
        PredictedDisplayTier::WineWaylandHdr => {
            "PROTON_ENABLE_WAYLAND=1 PROTON_ENABLE_HDR=1 %command%".into()
        }
        PredictedDisplayTier::GamescopeHdr => {
            if sys.has_gamescope {
                format!(
                    "DXVK_HDR=1 gamescope -W {} -H {} -r {} -f --hdr-enabled{} -- %command%",
                    sys.monitor_w, sys.monitor_h, sys.refresh_hz, vrr
                )
            } else {
                "PROTON_ENABLE_WAYLAND=1 PROTON_ENABLE_HDR=1 %command%".into()
            }
        }
        PredictedDisplayTier::GamescopeCompat => {
            if sys.has_gamescope {
                format!(
                    "gamescope -W {} -H {} -r {} -b --force-grab-cursor{} -- %command%",
                    sys.monitor_w, sys.monitor_h, sys.refresh_hz, vrr
                )
            } else {
                String::new()
            }
        }
        PredictedDisplayTier::GamescopeLegacy => {
            if sys.has_gamescope {
                format!(
                    "gamescope -W {} -H {} -r {} -f{} -- %command%",
                    sys.monitor_w, sys.monitor_h, sys.refresh_hz, vrr
                )
            } else {
                String::new()
            }
        }
    }
}

fn rungs_store_path() -> PathBuf {
    app_config_dir().join("launch_rungs.tsv")
}

pub fn load_launch_rungs() -> HashMap<u32, u8> {
    let mut map = HashMap::new();
    let Ok(raw) = fs::read_to_string(rungs_store_path()) else {
        return map;
    };
    for line in raw.lines() {
        let mut cols = line.split('\t');
        if let (Some(id), Some(r)) = (
            cols.next().and_then(|s| s.parse::<u32>().ok()),
            cols.next().and_then(|s| s.parse::<u8>().ok()),
        ) {
            map.insert(id, r.min(3));
        }
    }
    map
}

pub fn save_launch_rung(appid: u32, rung: u8) {
    let mut map = load_launch_rungs();
    let clamped = rung.min(3);
    if clamped == 0 {
        map.remove(&appid);
    } else {
        map.insert(appid, clamped);
    }
    let _ = fs::create_dir_all(app_config_dir());
    let mut lines: Vec<String> = map.iter().map(|(k, v)| format!("{k}\t{v}")).collect();
    lines.sort();
    let _ = fs::write(rungs_store_path(), lines.join("\n"));
}

pub fn get_launch_rung(appid: u32) -> u8 {
    load_launch_rungs().get(&appid).copied().unwrap_or(0)
}

pub fn bump_launch_rung(appid: u32) -> (u8, u8) {
    let old = get_launch_rung(appid);
    let new = (old + 1).min(3);
    save_launch_rung(appid, new);
    (old, new)
}

// ---------------------------------------------------------------------------
// Idea #31: Gamescope FSR/NIS Dynamic Presets + Optional `lsfg-vk` Helpers
// ---------------------------------------------------------------------------

fn round_even(v: f32) -> u32 {
    let n = v.round() as u32;
    (n & !1).max(2)
}

/// Build dynamic resolution presets scaled from the detected monitor resolution
/// (Ultra Quality 77%, Quality 67%, Balanced 58%, Performance 50%) plus 1080p/720p.
pub fn compute_upscale_presets(monitor_w: u32, monitor_h: u32) -> Vec<UpscalePreset> {
    let ratios = [
        ("Ultra Quality (77%)", 0.77_f32),
        ("Quality (67%)", 0.67_f32),
        ("Balanced (58%)", 0.58_f32),
        ("Performance (50%)", 0.50_f32),
    ];
    let mut presets: Vec<UpscalePreset> = Vec::new();
    for (name, r) in ratios {
        let w = round_even(monitor_w as f32 * r);
        let h = round_even(monitor_h as f32 * r);
        if w < monitor_w && h < monitor_h {
            presets.push(UpscalePreset {
                label: format!("{name} · {w}×{h}"),
                width: w,
                height: h,
            });
        }
    }
    for (label, fw, fh) in [("1080p Fixed", 1920u32, 1080u32), ("720p Fixed", 1280u32, 720u32)] {
        if fw < monitor_w && fh < monitor_h && !presets.iter().any(|p| p.width == fw && p.height == fh)
        {
            presets.push(UpscalePreset {
                label: format!("{label} · {fw}×{fh}"),
                width: fw,
                height: fh,
            });
        }
    }
    if presets.is_empty() {
        presets.push(UpscalePreset {
            label: format!("720p · 1280×720"),
            width: 1280,
            height: 720,
        });
    }
    presets
}

fn upsert_toggle(
    toggles: &mut Vec<LaunchToggle>,
    id: &str,
    label: &str,
    raw_token: String,
    kind: TokenKind,
    description: &str,
) {
    if let Some(existing) = toggles.iter_mut().find(|t| t.id == id) {
        existing.raw_token = raw_token;
        existing.enabled = true;
    } else {
        toggles.push(LaunchToggle {
            id: id.into(),
            label: label.into(),
            kind,
            raw_token,
            description: description.into(),
            when_to_use: "Configured via Upscaling & Frame Gen panel.".into(),
            tradeoff: None,
            exclusive_group: None,
            enabled: true,
        });
    }
}

fn disable_toggle(toggles: &mut Vec<LaunchToggle>, id: &str) {
    if let Some(existing) = toggles.iter_mut().find(|t| t.id == id) {
        existing.enabled = false;
    }
}

/// Apply Gamescope FSR/NIS spatial upscaling flags and optional `lsfg-vk` env vars
/// cleanly onto a Guided Setup draft token list.
pub fn apply_upscale_and_lsfg_to_draft(
    toggles: &mut Vec<LaunchToggle>,
    sys: &SystemLaunchProfile,
    mode: UpscaleMode,
    render_w: u32,
    render_h: u32,
    sharpness: u8,
    lsfg: &LsfgSettings,
) {
    if let Some(filter) = mode.flag_val() {
        if sys.has_gamescope {
            let vrr = if sys.vrr_capable {
                " --adaptive-sync"
            } else {
                ""
            };
            let sharp = if mode == UpscaleMode::Fsr {
                format!(" --fsr-sharpness {}", sharpness.min(20))
            } else {
                String::new()
            };
            let gs_tok = format!(
                "gamescope -w {render_w} -h {render_h} -W {} -H {} -r {} -f -F {filter}{sharp}{vrr}",
                sys.monitor_w, sys.monitor_h, sys.refresh_hz
            );
            // Gamescope replaces PROTON_ENABLE_WAYLAND
            disable_toggle(toggles, "env:PROTON_ENABLE_WAYLAND");
            upsert_toggle(
                toggles,
                "wrap:gamescope",
                "Gamescope Upscaling",
                gs_tok,
                TokenKind::Wrapper,
                "Spatial upscaling via Gamescope FSR/NIS.",
            );
        }
    }

    let lsfg_ready = sys.has_lsfg_vk && sys.lossless_dll_path.is_some();
    if lsfg.enabled && lsfg_ready {
        let dll = sys
            .lossless_dll_path
            .as_ref()
            .map(|p| {
                let raw = p.to_string_lossy();
                let mut esc = String::with_capacity(raw.len());
                for ch in raw.chars() {
                    if matches!(ch, '\n' | '\r' | '\0') {
                        continue;
                    }
                    if matches!(ch, '\\' | '"' | '$' | '`') {
                        esc.push('\\');
                    }
                    esc.push(ch);
                }
                esc
            })
            .unwrap_or_default();
        upsert_toggle(
            toggles,
            "env:ENABLE_LSFG",
            "Enable lsfg-vk",
            "ENABLE_LSFG=1".into(),
            TokenKind::EnvVar,
            "Enables headless lsfg-vk Vulkan frame generation layer.",
        );
        upsert_toggle(
            toggles,
            "env:LSFGVK_ENV",
            "lsfg-vk Environment Mode",
            "LSFGVK_ENV=1".into(),
            TokenKind::EnvVar,
            "Instructs lsfg-vk to read settings from environment variables.",
        );
        upsert_toggle(
            toggles,
            "env:LSFG_DLL_PATH",
            "Lossless.dll Path",
            format!("LSFG_DLL_PATH=\"{dll}\""),
            TokenKind::EnvVar,
            "Path to Steam's Lossless Scaling DLL.",
        );
        upsert_toggle(
            toggles,
            "env:LSFG_MULTIPLIER",
            "LSFG Multiplier",
            format!("LSFG_MULTIPLIER={}", lsfg.multiplier.clamp(2, 4)),
            TokenKind::EnvVar,
            "Frame generation multiplier (2x–4x).",
        );
        upsert_toggle(
            toggles,
            "env:LSFG_FLOW_SCALE",
            "LSFG Flow Scale",
            format!(
                "LSFG_FLOW_SCALE={:.2}",
                (lsfg.flow_scale.clamp(25, 100) as f32) / 100.0
            ),
            TokenKind::EnvVar,
            "Optical flow estimation resolution scale.",
        );
        if lsfg.perf_mode {
            upsert_toggle(
                toggles,
                "env:LSFG_PERF_MODE",
                "LSFG Performance Mode",
                "LSFG_PERF_MODE=1".into(),
                TokenKind::EnvVar,
                "Lighter frame-gen shader pass for lower GPU cost.",
            );
        } else {
            disable_toggle(toggles, "env:LSFG_PERF_MODE");
        }
        if lsfg.fps_cap > 0 {
            upsert_toggle(
                toggles,
                "env:LSFG_FPS_LIMIT",
                "LSFG FPS Cap",
                format!("LSFG_FPS_LIMIT={}", lsfg.fps_cap),
                TokenKind::EnvVar,
                "Optional FPS cap for steady frame-gen pacing.",
            );
        } else {
            disable_toggle(toggles, "env:LSFG_FPS_LIMIT");
        }
    } else if !lsfg.enabled {
        for id in [
            "env:ENABLE_LSFG",
            "env:LSFGVK_ENV",
            "env:LSFG_DLL_PATH",
            "env:LSFG_MULTIPLIER",
            "env:LSFG_FLOW_SCALE",
            "env:LSFG_PERF_MODE",
            "env:LSFG_FPS_LIMIT",
        ] {
            disable_toggle(toggles, id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_sys(vendor: &str, hdr: bool, scale: f32, has_gs: bool) -> SystemLaunchProfile {
        SystemLaunchProfile {
            monitor_w: 2560,
            monitor_h: 1440,
            refresh_hz: 165,
            hdr_capable: hdr,
            vrr_capable: true,
            is_wayland: true,
            is_hybrid_gpu: false,
            is_battery_device: false,
            gpu_vendor: vendor.into(),
            has_gamescope: has_gs,
            has_gamemode: false,
            has_mangohud: false,
            has_obs_vkcapture: false,
            has_prime_run: false,
            has_strangle: false,
            has_taskset: false,
            pcore_mask: None,
            vulkan_layers: Vec::new(),
            monitor_scale: scale,
            has_lsfg_vk: false,
            lossless_dll_path: None,
        }
    }

    #[test]
    fn parses_pe32_and_pe32_plus_headers() {
        let mut pe32 = vec![0u8; 0x80];
        pe32[0..2].copy_from_slice(b"MZ");
        pe32[0x3c] = 0x40;
        pe32[0x40..0x44].copy_from_slice(b"PE\0\0");
        pe32[0x44..0x46].copy_from_slice(&0x014cu16.to_le_bytes());
        assert_eq!(parse_pe_is_32bit(&pe32), Some(true));

        pe32[0x44..0x46].copy_from_slice(&0x8664u16.to_le_bytes());
        assert_eq!(parse_pe_is_32bit(&pe32), Some(false));
    }

    #[test]
    fn parses_hyprland_fractional_scale() {
        let json = r#"[
          {"name":"HEADLESS-1","focused":false,"scale":1.0},
          {"name":"DP-1","focused":true,"scale":1.25}
        ]"#;
        assert!((parse_hyprland_monitor_scale(json) - 1.25).abs() < 0.001);
    }

    #[test]
    fn parses_pcgw_cargo_json() {
        let j = r#"{"cargoquery":[{"title":{"HDR":"true","Steam Input":"full"}}]}"#;
        let c = parse_pcgw_cargo_json(j);
        assert_eq!(c.video_hdr, Some(true));
        assert_eq!(c.steam_input.as_deref(), Some("full"));
    }

    #[test]
    fn deterministic_hdr_and_default_routing() {
        let amd = test_sys("AMD", true, 1.0, true);
        let nv = test_sys("NVIDIA", true, 1.25, true);

        // Plain DX11 game -> XWayland default
        let plain = classify_launch_route(&amd, LocalBinarySignals::default(), PcgwCapabilities::default(), false);
        assert_eq!(plain.predicted_tier, PredictedDisplayTier::XWaylandDefault);

        // Modern HDR (SetColorSpace1, no NVAPI) -> Wine-Wayland HDR
        let mod_hdr = LocalBinarySignals {
            has_set_color_space1: true,
            ..Default::default()
        };
        assert_eq!(
            classify_launch_route(&amd, mod_hdr, PcgwCapabilities::default(), false).predicted_tier,
            PredictedDisplayTier::WineWaylandHdr
        );

        // Legacy NVAPI HDR on AMD -> Gamescope HDR
        let nvapi_hdr = LocalBinarySignals {
            has_nvapi_hdr: true,
            ..Default::default()
        };
        assert_eq!(
            classify_launch_route(&amd, nvapi_hdr.clone(), PcgwCapabilities::default(), false).predicted_tier,
            PredictedDisplayTier::GamescopeHdr
        );

        // NVIDIA fractional scale bias -> XWayland (not nested Gamescope)
        let frac = classify_launch_route(&nv, LocalBinarySignals::default(), PcgwCapabilities::default(), false);
        assert_eq!(frac.predicted_tier, PredictedDisplayTier::XWaylandDefault);
    }

    #[test]
    fn rung_state_machine_transitions() {
        assert_eq!(
            effective_tier_for_rung(PredictedDisplayTier::WineWaylandHdr, 1),
            PredictedDisplayTier::GamescopeHdr
        );
        assert_eq!(
            effective_tier_for_rung(PredictedDisplayTier::GamescopeHdr, 1),
            PredictedDisplayTier::WineWaylandHdr
        );
        assert_eq!(
            effective_tier_for_rung(PredictedDisplayTier::WineWaylandHdr, 2),
            PredictedDisplayTier::GamescopeCompat
        );
        assert_eq!(
            effective_tier_for_rung(PredictedDisplayTier::WineWaylandHdr, 3),
            PredictedDisplayTier::XWaylandDefault
        );
    }

    #[test]
    fn computes_dynamic_upscale_presets() {
        let presets = compute_upscale_presets(2560, 1440);
        assert_eq!(presets[0].width, 1970); // 2560*0.77=1971.2 -> round even = 1970
        assert_eq!(presets[0].height, 1108);
        assert!(presets.iter().any(|p| p.width == 1920 && p.height == 1080));
        assert!(presets.iter().any(|p| p.width == 1280 && p.height == 720));
    }

    #[test]
    fn applies_gamescope_fsr_and_respects_missing_lsfg() {
        let mut sys = test_sys("AMD", true, 1.0, true);
        let mut toggles = vec![LaunchToggle {
            id: "env:PROTON_ENABLE_WAYLAND".into(),
            label: "Wayland".into(),
            kind: TokenKind::EnvVar,
            raw_token: "PROTON_ENABLE_WAYLAND=1".into(),
            description: String::new(),
            when_to_use: String::new(),
            tradeoff: None,
            exclusive_group: None,
            enabled: true,
        }];
        let lsfg = LsfgSettings {
            enabled: true,
            multiplier: 2,
            flow_scale: 75,
            perf_mode: true,
            fps_cap: 120,
        };
        apply_upscale_and_lsfg_to_draft(&mut toggles, &sys, UpscaleMode::Fsr, 1716, 964, 5, &lsfg);
        assert!(!toggles.iter().any(|t| t.id == "env:PROTON_ENABLE_WAYLAND" && t.enabled));
        assert!(toggles.iter().any(|t| t.id == "wrap:gamescope" && t.raw_token.contains("-F fsr")));
        // Missing layer/dll -> no ENABLE_LSFG injected
        assert!(!toggles.iter().any(|t| t.id == "env:ENABLE_LSFG" && t.enabled));

        // Now pretend both layer and DLL exist
        sys.has_lsfg_vk = true;
        sys.lossless_dll_path = Some(PathBuf::from("/games/Lossless.dll"));
        apply_upscale_and_lsfg_to_draft(&mut toggles, &sys, UpscaleMode::Nis, 1920, 1080, 5, &lsfg);
        assert!(toggles.iter().any(|t| t.id == "env:ENABLE_LSFG" && t.enabled));
        assert!(toggles.iter().any(|t| t.id == "env:LSFG_MULTIPLIER" && t.raw_token == "LSFG_MULTIPLIER=2"));
        assert!(toggles.iter().any(|t| t.id == "env:LSFG_FPS_LIMIT" && t.raw_token == "LSFG_FPS_LIMIT=120"));
    }

    #[test]
    fn hdr_respects_pcgw_false_and_missing_gamescope() {
        let amd_no_gs = test_sys("AMD", true, 1.0, false);
        let nvapi_hdr = LocalBinarySignals {
            has_nvapi_hdr: true,
            ..Default::default()
        };
        let modern_hdr = LocalBinarySignals {
            has_set_color_space1: true,
            ..Default::default()
        };
        let pcgw_false = PcgwCapabilities {
            video_hdr: Some(false),
            ..Default::default()
        };

        assert_eq!(
            classify_launch_route(&amd_no_gs, nvapi_hdr.clone(), pcgw_false.clone(), false)
                .predicted_tier,
            PredictedDisplayTier::XWaylandDefault
        );
        assert_eq!(
            classify_launch_route(&amd_no_gs, modern_hdr, pcgw_false, false).predicted_tier,
            PredictedDisplayTier::XWaylandDefault
        );
        assert_eq!(
            classify_launch_route(&amd_no_gs, nvapi_hdr, PcgwCapabilities::default(), false)
                .predicted_tier,
            PredictedDisplayTier::WineWaylandHdr
        );
    }
}
