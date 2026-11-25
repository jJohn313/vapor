use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TokenKind {
    EnvVar,
    Wrapper,
    GameArg,
}

impl TokenKind {
    pub fn badge(self) -> &'static str {
        match self {
            TokenKind::EnvVar => "ENV VAR",
            TokenKind::Wrapper => "WRAPPER",
            TokenKind::GameArg => "GAME ARG",
        }
    }
}

/// One parsed or suggested launch option that renders as a 1-click toggle chip in Tier 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaunchToggle {
    pub id: String,
    pub label: String,
    pub kind: TokenKind,
    pub raw_token: String,
    pub description: String,
    pub enabled: bool,
}

/// A dynamically discovered per-game quirk or community option from `umu-protonfixes` or PCGamingWiki.
#[derive(Clone, Debug)]
pub struct LaunchSuggestion {
    pub id: String,
    pub label: String,
    pub kind: TokenKind,
    pub default_token: String,
    pub description: String,
    pub source: String,
    pub customizable: bool,
}

/// Dynamically detected local hardware & installed Linux gaming utilities (zero hardcoding).
#[derive(Clone, Debug)]
pub struct SystemLaunchProfile {
    pub monitor_w: u32,
    pub monitor_h: u32,
    pub refresh_hz: u32,
    pub hdr_capable: bool,
    pub vrr_capable: bool,
    pub gpu_vendor: String,
    pub has_gamescope: bool,
    pub has_gamemode: bool,
    pub has_mangohud: bool,
}

impl SystemLaunchProfile {
    pub fn detect() -> Self {
        let (monitor_w, monitor_h, refresh_hz, hdr_capable, vrr_capable) = detect_primary_monitor();
        let gpu_vendor = detect_gpu_vendor();
        let has_gamescope = cmd_exists("gamescope");
        let has_gamemode = cmd_exists("gamemoderun");
        let has_mangohud = cmd_exists("mangohud");

        Self {
            monitor_w,
            monitor_h,
            refresh_hz,
            hdr_capable,
            vrr_capable,
            gpu_vendor,
            has_gamescope,
            has_gamemode,
            has_mangohud,
        }
    }

    pub fn summary_line(&self) -> String {
        let mut tools = Vec::new();
        if self.has_gamescope {
            tools.push("gamescope");
        }
        if self.has_gamemode {
            tools.push("gamemode");
        }
        if self.has_mangohud {
            tools.push("mangohud");
        }
        let tools_str = if tools.is_empty() {
            "no wrappers detected".into()
        } else {
            tools.join(" · ")
        };
        format!(
            "{}×{} @ {} Hz · {} · {}",
            self.monitor_w, self.monitor_h, self.refresh_hz, self.gpu_vendor, tools_str
        )
    }

    /// Build optional system utility suggestions dynamically from detected hardware & installed binaries.
    pub fn optional_utilities(&self) -> Vec<LaunchSuggestion> {
        let mut out = Vec::new();
        if self.has_gamescope {
            let mut gs = format!(
                "gamescope -W {} -H {} -r {} --fullscreen",
                self.monitor_w, self.monitor_h, self.refresh_hz
            );
            if self.vrr_capable {
                gs.push_str(" --adaptive-sync");
            }
            if self.hdr_capable {
                gs.push_str(" --hdr-enabled");
            }
            out.push(LaunchSuggestion {
                id: "wrap:gamescope".into(),
                label: format!("Gamescope ({}×{}@{}Hz)", self.monitor_w, self.monitor_h, self.refresh_hz),
                kind: TokenKind::Wrapper,
                default_token: gs,
                description: "Micro-compositor for clean fullscreen scaling, custom render resolutions (-w/-h -S stretch), frame pacing, and HDR/VRR passthrough.".into(),
                source: "Detected System".into(),
                customizable: true,
            });
        }
        if self.has_gamemode {
            out.push(LaunchSuggestion {
                id: "wrap:gamemoderun".into(),
                label: "GameMode".into(),
                kind: TokenKind::Wrapper,
                default_token: "gamemoderun".into(),
                description: "Switches CPU governor to performance mode and raises I/O priority while the game is running.".into(),
                source: "Detected System".into(),
                customizable: false,
            });
        }
        if self.has_mangohud {
            out.push(LaunchSuggestion {
                id: "wrap:mangohud".into(),
                label: "MangoHud".into(),
                kind: TokenKind::Wrapper,
                default_token: "mangohud".into(),
                description: "Lightweight Vulkan/OpenGL overlay showing real-time FPS, frametime graph, CPU/GPU load, and VRAM.".into(),
                source: "Detected System".into(),
                customizable: false,
            });
        }
        if self.hdr_capable {
            out.push(LaunchSuggestion {
                id: "env:ENABLE_HDR_WSI".into(),
                label: "HDR WSI Layer".into(),
                kind: TokenKind::EnvVar,
                default_token: "ENABLE_HDR_WSI=1".into(),
                description: "Enables the Vulkan Wayland HDR WSI layer required for HDR10 output on Wayland compositors.".into(),
                source: "Detected Display".into(),
                customizable: false,
            });
        }
        if self.gpu_vendor == "NVIDIA" {
            out.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_NVAPI".into(),
                label: "NVIDIA NVAPI / DLSS".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_NVAPI=1".into(),
                description: "Exposes NVIDIA NVAPI to Proton games so DLSS, Reflex, and PhysX options unlock in-game.".into(),
                source: "Detected NVIDIA GPU".into(),
                customizable: false,
            });
        }
        out.push(LaunchSuggestion {
            id: "env:PROTON_ENABLE_WAYLAND".into(),
            label: "Native Wayland Driver".into(),
            kind: TokenKind::EnvVar,
            default_token: "PROTON_ENABLE_WAYLAND=1".into(),
            description: "Runs Wine/Proton natively on Wayland instead of XWayland (lower latency & native HDR on newer Proton).".into(),
            source: "Proton Feature".into(),
            customizable: false,
        });
        out
    }
}

fn cmd_exists(bin: &str) -> bool {
    Command::new("which")
        .arg(bin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn detect_gpu_vendor() -> String {
    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
        let mut fallback = None;
        for entry in rd.flatten() {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            if !s.starts_with("card") || s.contains('-') {
                continue;
            }
            let vpath = entry.path().join("device/vendor");
            if let Ok(raw) = fs::read_to_string(vpath) {
                let v = raw.trim().to_lowercase();
                if v == "0x10de" {
                    return "NVIDIA".into();
                } else if v == "0x1002" {
                    fallback = Some("AMD".to_string());
                } else if v == "0x8086" && fallback.is_none() {
                    fallback = Some("Intel".to_string());
                }
            }
        }
        if let Some(f) = fallback {
            return f;
        }
    }
    "GPU".into()
}

fn detect_primary_monitor() -> (u32, u32, u32, bool, bool) {
    if let Ok(out) = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let json = String::from_utf8_lossy(&out.stdout);
            let w = extract_json_num(&json, "\"width\":").unwrap_or(1920.0) as u32;
            let h = extract_json_num(&json, "\"height\":").unwrap_or(1080.0) as u32;
            let hz = extract_json_num(&json, "\"refreshRate\":").unwrap_or(60.0).round() as u32;
            let hdr = json.contains("hdr") || json.contains("HDR") || json.contains("10bit");
            let vrr = json.contains("\"vrr\": true") || json.contains("\"vrr\":true") || hz >= 120;
            if w >= 640 && h >= 480 {
                return (w, h, hz.max(60), hdr, vrr);
            }
        }
    }
    (1920, 1080, 60, false, false)
}

fn extract_json_num(s: &str, key: &str) -> Option<f32> {
    let pos = s.find(key)? + key.len();
    let rest = s[pos..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

/// Shell-aware splitter preserving double/single-quoted segments (e.g. `WINEDLLOVERRIDES="dinput8=n,b"`).
fn split_shell_words(raw: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '"' || c == '\'' {
                    quote = Some(c);
                    cur.push(c);
                } else if c.is_whitespace() {
                    if !cur.is_empty() {
                        words.push(std::mem::take(&mut cur));
                    }
                } else {
                    cur.push(c);
                }
            }
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

fn looks_like_env_var(word: &str) -> bool {
    if let Some((k, _)) = word.split_once('=') {
        !k.is_empty()
            && !k.starts_with('-')
            && !k.starts_with('+')
            && k.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
    } else {
        false
    }
}

fn describe_known_token(kind: TokenKind, token: &str) -> (String, String) {
    let lower = token.to_lowercase();
    match kind {
        TokenKind::EnvVar => {
            let key = token.split('=').next().unwrap_or(token);
            let desc = match key {
                "ENABLE_HDR_WSI" => "Enables Vulkan Wayland HDR WSI passthrough.",
                "PROTON_ENABLE_NVAPI" => "Enables NVIDIA NVAPI / DLSS / Reflex inside Proton.",
                "PROTON_ENABLE_WAYLAND" => "Uses Proton's native Wayland driver instead of XWayland.",
                "WINEDLLOVERRIDES" => "Overrides DLL load order (commonly used for mods/shims).",
                "PROTON_NO_ESYNC" => "Disables Esync eventfd synchronization.",
                "PROTON_NO_FSYNC" => "Disables Fsync futex synchronization.",
                "PROTON_USE_WINED3D" => "Uses OpenGL WineD3D instead of Vulkan DXVK.",
                "DXVK_HUD" => "Displays DXVK performance HUD overlay.",
                "MANGOHUD" => "Enables MangoHud overlay via environment variable.",
                "VKD3D_CONFIG" => "Configures VKD3D-Proton DirectX 12 translation options.",
                _ => "Custom environment variable passed to the game.",
            };
            (key.to_string(), desc.to_string())
        }
        TokenKind::Wrapper => {
            let head = token.split_whitespace().next().unwrap_or(token);
            if head == "gamescope" {
                let mut res_hint = String::new();
                let ws: Vec<&str> = token.split_whitespace().collect();
                let mut rw = None;
                let mut rh = None;
                let mut ow = None;
                let mut oh = None;
                let mut r = None;
                for i in 0..ws.len() {
                    if i + 1 < ws.len() {
                        match ws[i] {
                            "-w" => rw = Some(ws[i + 1]),
                            "-h" => rh = Some(ws[i + 1]),
                            "-W" => ow = Some(ws[i + 1]),
                            "-H" => oh = Some(ws[i + 1]),
                            "-r" => r = Some(ws[i + 1]),
                            _ => {}
                        }
                    }
                }
                if let (Some(w), Some(h)) = (rw, rh) {
                    res_hint = format!("{w}×{h}");
                    if let (Some(w2), Some(h2)) = (ow, oh) {
                        res_hint.push_str(&format!("→{w2}×{h2}"));
                    }
                } else if let (Some(w2), Some(h2)) = (ow, oh) {
                    res_hint = format!("{w2}×{h2}");
                }
                if let Some(hz) = r {
                    if !res_hint.is_empty() {
                        res_hint.push('@');
                    }
                    res_hint.push_str(hz);
                    res_hint.push_str("Hz");
                }
                let label = if res_hint.is_empty() {
                    "Gamescope".into()
                } else {
                    format!("Gamescope ({res_hint})")
                };
                (
                    label,
                    "Gamescope micro-compositor wrapper for scaling, VRR, and HDR.".into(),
                )
            } else if head == "gamemoderun" {
                (
                    "GameMode".into(),
                    "Performance CPU governor & priority wrapper.".into(),
                )
            } else if head == "mangohud" {
                (
                    "MangoHud".into(),
                    "Real-time FPS / frametime / VRAM HUD overlay.".into(),
                )
            } else {
                (head.to_string(), "Custom command wrapper.".into())
            }
        }
        TokenKind::GameArg => {
            let desc = if lower == "-novid" || lower == "-skipintro" || lower == "-nointro" {
                "Skips intro splash videos on startup."
            } else if lower == "-nojoy" {
                "Disables joystick/gamepad polling to save RAM & avoid input stalls."
            } else if lower.starts_with("+fps_max") {
                "Sets the engine's maximum frame rate cap (0 = uncapped)."
            } else if lower == "-dx11" || lower == "-d3d11" {
                "Forces DirectX 11 rendering backend."
            } else if lower == "-dx12" || lower == "-d3d12" {
                "Forces DirectX 12 rendering backend."
            } else if lower == "-vulkan" {
                "Forces native Vulkan rendering backend."
            } else if lower == "-console" {
                "Enables the in-game developer console."
            } else if lower == "-high" {
                "Requests high OS process priority."
            } else if lower == "-windowed" || lower == "-noborder" || lower == "-fullscreen" {
                "Controls game window / display presentation mode."
            } else {
                "Game command-line argument."
            };
            (token.to_string(), desc.to_string())
        }
    }
}

/// Parse ANY raw Steam launch options string into structured 1-click toggle chips.
/// Manually typed flags, env vars, and wrappers automatically become toggleable chips.
pub fn parse_launch_tokens(raw: &str) -> Vec<LaunchToggle> {
    let words = split_shell_words(raw.trim());
    if words.is_empty() {
        return Vec::new();
    }

    let cmd_pos = words.iter().position(|w| w == "%command%");
    let (pre, post): (&[String], &[String]) = match cmd_pos {
        Some(pos) => (&words[..pos], &words[pos + 1..]),
        None => {
            // Heuristic when user omitted `%command%`: split leading env/wrappers from game args
            let mut split_at = 0;
            let mut i = 0;
            while i < words.len() {
                let w = &words[i];
                if w == "env" {
                    i += 1;
                    split_at = i;
                } else if looks_like_env_var(w) {
                    i += 1;
                    split_at = i;
                } else if matches!(w.as_str(), "gamemoderun" | "mangohud" | "prime-run") {
                    i += 1;
                    split_at = i;
                } else if w == "gamescope" {
                    i += 1;
                    while i < words.len() && words[i] != "--" {
                        i += 1;
                    }
                    if i < words.len() && words[i] == "--" {
                        i += 1;
                    }
                    split_at = i;
                } else {
                    break;
                }
            }
            (&words[..split_at], &words[split_at..])
        }
    };

    let mut out = Vec::new();
    let mut i = 0;
    while i < pre.len() {
        let w = &pre[i];
        if w == "env" || w == "--" {
            i += 1;
            continue;
        }
        if looks_like_env_var(w) {
            let key = w.split('=').next().unwrap_or(w);
            let (label, desc) = describe_known_token(TokenKind::EnvVar, w);
            out.push(LaunchToggle {
                id: format!("env:{key}"),
                label,
                kind: TokenKind::EnvVar,
                raw_token: w.clone(),
                description: desc,
                enabled: true,
            });
            i += 1;
        } else if w == "gamescope" {
            let start = i;
            i += 1;
            while i < pre.len() && pre[i] != "--" {
                i += 1;
            }
            let raw_gs = pre[start..i].join(" ");
            if i < pre.len() && pre[i] == "--" {
                i += 1;
            }
            let (label, desc) = describe_known_token(TokenKind::Wrapper, &raw_gs);
            out.push(LaunchToggle {
                id: "wrap:gamescope".into(),
                label,
                kind: TokenKind::Wrapper,
                raw_token: raw_gs,
                description: desc,
                enabled: true,
            });
        } else {
            let (label, desc) = describe_known_token(TokenKind::Wrapper, w);
            out.push(LaunchToggle {
                id: format!("wrap:{w}"),
                label,
                kind: TokenKind::Wrapper,
                raw_token: w.clone(),
                description: desc,
                enabled: true,
            });
            i += 1;
        }
    }

    let mut j = 0;
    while j < post.len() {
        let w = &post[j];
        // Pair `-flag value` or `+cvar value` when next word isn't another flag
        let combined = if (w.starts_with('+') || w.starts_with('-'))
            && j + 1 < post.len()
            && !post[j + 1].starts_with('-')
            && !post[j + 1].starts_with('+')
        {
            let pair = format!("{w} {}", post[j + 1]);
            j += 2;
            pair
        } else {
            j += 1;
            w.clone()
        };
        let key = combined
            .split_whitespace()
            .next()
            .unwrap_or(&combined)
            .to_lowercase();
        let (label, desc) = describe_known_token(TokenKind::GameArg, &combined);
        out.push(LaunchToggle {
            id: format!("arg:{key}"),
            label,
            kind: TokenKind::GameArg,
            raw_token: combined,
            description: desc,
            enabled: true,
        });
    }

    out
}

/// Merge newly parsed active launch options with previously toggled-off chips so
/// disabled chips remain 1-click re-enableable in Tier 2.
pub fn merge_toggles_preserving_disabled(raw: &str, previous: &[LaunchToggle]) -> Vec<LaunchToggle> {
    let mut parsed = parse_launch_tokens(raw);
    let active_ids: HashSet<String> = parsed.iter().map(|t| t.id.clone()).collect();
    for old in previous {
        if !old.enabled && !active_ids.contains(&old.id) {
            parsed.push(old.clone());
        }
    }
    parsed
}

/// Compose a valid, properly ordered Steam launch options string from enabled toggle chips.
pub fn compose_launch_string(toggles: &[LaunchToggle]) -> String {
    let envs: Vec<&str> = toggles
        .iter()
        .filter(|t| t.enabled && t.kind == TokenKind::EnvVar)
        .map(|t| t.raw_token.as_str())
        .collect();
    let wraps: Vec<&str> = toggles
        .iter()
        .filter(|t| t.enabled && t.kind == TokenKind::Wrapper)
        .map(|t| t.raw_token.as_str())
        .collect();
    let args: Vec<&str> = toggles
        .iter()
        .filter(|t| t.enabled && t.kind == TokenKind::GameArg)
        .map(|t| t.raw_token.as_str())
        .collect();

    if envs.is_empty() && wraps.is_empty() && args.is_empty() {
        return String::new();
    }

    // If only plain game arguments are active, Steam accepts them directly without `%command%`
    if envs.is_empty() && wraps.is_empty() {
        return args.join(" ");
    }

    let mut parts: Vec<String> = Vec::new();
    for e in envs {
        parts.push(e.to_string());
    }
    // Order non-gamescope wrappers (gamemoderun, mangohud) before gamescope so `--` sits right before `%command%`
    let mut gs_wrap: Option<&str> = None;
    for w in wraps {
        if w.starts_with("gamescope") {
            gs_wrap = Some(w);
        } else {
            parts.push(w.to_string());
        }
    }
    if let Some(gs) = gs_wrap {
        let trimmed = gs.trim_end_matches(" --").trim();
        parts.push(trimmed.to_string());
        parts.push("--".to_string());
    }
    parts.push("%command%".to_string());
    for a in args {
        parts.push(a.to_string());
    }
    parts.join(" ")
}

/// Dynamically fetch per-game quirks & community launch flags from:
/// 1. `Open-Wine-Components/umu-protonfixes` (`gamefixes-steam/<appid>.py`)
/// 2. PCGamingWiki public MediaWiki `action=parse&redirects=1` API
/// Cached for 7 days at `~/.cache/steam-rust/launch_hints/<appid>.tsv`.
pub fn fetch_dynamic_launch_quirks(
    appid: u32,
    title: &str,
    sys: &SystemLaunchProfile,
) -> Vec<LaunchSuggestion> {
    if let Some(cached) = read_cached_suggestions(appid) {
        return cached;
    }

    let mut out = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Live `Open-Wine-Components/umu-protonfixes` per-AppID script
    let pf_url = format!(
        "https://raw.githubusercontent.com/Open-Wine-Components/umu-protonfixes/master/gamefixes-steam/{appid}.py"
    );
    if let Some(py_src) = curl_get_quiet(&pf_url) {
        for s in parse_umu_protonfixes_py(&py_src) {
            if seen_ids.insert(s.id.clone()) {
                out.push(s);
            }
        }
    }

    // 2. Live PCGamingWiki MediaWiki `action=parse` -> wikitext command-line argument extraction
    if let Some(wikitext) = fetch_pcgw_wikitext(title) {
        for s in parse_pcgw_command_args(&wikitext, sys) {
            if seen_ids.insert(s.id.clone()) {
                out.push(s);
            }
        }
    }

    write_cached_suggestions(appid, &out);
    out
}

/// Parse `util.set_environment(...)` and `util.append_argument(...)` from a live `umu-protonfixes` Python file.
pub fn parse_umu_protonfixes_py(src: &str) -> Vec<LaunchSuggestion> {
    let mut out = Vec::new();
    let lines: Vec<&str> = src.lines().collect();
    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim();
        let comment = idx
            .checked_sub(1)
            .and_then(|p| lines.get(p))
            .map(|l| l.trim())
            .filter(|l| l.starts_with('#'))
            .map(|l| l.trim_start_matches('#').trim().to_string());

        if let Some(pos) = line.find("util.set_environment(") {
            let rest = &line[pos + "util.set_environment(".len()..];
            let args = extract_py_quoted_strings(rest);
            if args.len() >= 2 && !args[0].is_empty() {
                let k = &args[0];
                let v = &args[1];
                let token = if v.contains(' ') || v.contains(';') {
                    format!("{k}=\"{v}\"")
                } else {
                    format!("{k}={v}")
                };
                let desc = comment.unwrap_or_else(|| {
                    format!("Upstream umu-protonfixes workaround setting {k} for this title.")
                });
                out.push(LaunchSuggestion {
                    id: format!("env:{k}"),
                    label: k.clone(),
                    kind: TokenKind::EnvVar,
                    default_token: token,
                    description: desc,
                    source: "umu-protonfixes".into(),
                    customizable: true,
                });
            }
        } else if let Some(pos) = line.find("util.append_argument(") {
            let rest = &line[pos + "util.append_argument(".len()..];
            let args = extract_py_quoted_strings(rest);
            if let Some(arg) = args.first() {
                let trimmed = arg.trim();
                if !trimmed.is_empty() {
                    let key = trimmed
                        .split_whitespace()
                        .next()
                        .unwrap_or(trimmed)
                        .to_lowercase();
                    let desc = comment.unwrap_or_else(|| {
                        "Upstream umu-protonfixes launch argument to fix engine quirks on Linux."
                            .into()
                    });
                    out.push(LaunchSuggestion {
                        id: format!("arg:{key}"),
                        label: trimmed.to_string(),
                        kind: TokenKind::GameArg,
                        default_token: trimmed.to_string(),
                        description: desc,
                        source: "umu-protonfixes".into(),
                        customizable: trimmed.contains(' '),
                    });
                }
            }
        }
    }
    out
}

fn extract_py_quoted_strings(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == ')' {
            break;
        }
        if c == '\'' || c == '"' {
            let q = c;
            let mut val = String::new();
            for ch in chars.by_ref() {
                if ch == q {
                    break;
                }
                val.push(ch);
            }
            out.push(val);
        }
    }
    out
}

fn fetch_pcgw_wikitext(title: &str) -> Option<String> {
    let clean_title: String = title
        .replace(['™', '®', '©'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if clean_title.is_empty() {
        return None;
    }

    let try_parse = |page_name: &str| -> Option<String> {
        let encoded_page = percent_encode(&page_name.replace(' ', "_"));
        let parse_url = format!(
            "https://www.pcgamingwiki.com/w/api.php?action=parse&page={encoded_page}&redirects=1&prop=wikitext&format=json"
        );
        let parsed = curl_get_quiet(&parse_url)?;
        if parsed.contains("\"error\":") {
            return None;
        }
        let wt_key = "\"*\":\"";
        let wt_start = parsed.find(wt_key)? + wt_key.len();
        let mut wt = String::new();
        let mut escaped = false;
        for ch in parsed[wt_start..].chars() {
            if escaped {
                match ch {
                    'n' => wt.push('\n'),
                    't' => wt.push('\t'),
                    '"' => wt.push('"'),
                    '\\' => wt.push('\\'),
                    other => wt.push(other),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                break;
            } else {
                wt.push(ch);
            }
        }
        Some(wt)
    };

    if let Some(wt) = try_parse(&clean_title) {
        return Some(wt);
    }

    // Fallback: resolve canonical page title via public MediaWiki opensearch
    let search_url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=opensearch&search={}&limit=1&format=json",
        percent_encode(&clean_title)
    );
    let raw = curl_get_quiet(&search_url)?;
    // opensearch returns: ["query",["Exact Page Title"],[""],["url"]]
    let first_arr = raw.find("[\"")?;
    let second_arr = raw[first_arr + 2..].find("[\"")? + first_arr + 4;
    let end = raw[second_arr..].find('"')? + second_arr;
    let resolved = decode_json_escapes(&raw[second_arr..end]);
    if resolved.is_empty() {
        return None;
    }
    try_parse(&resolved)
}

/// Dynamically extract documented game command-line flags & their real descriptions from PCGamingWiki wikitext.
pub fn parse_pcgw_command_args(wikitext: &str, sys: &SystemLaunchProfile) -> Vec<LaunchSuggestion> {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    for raw_line in wikitext.lines() {
        let line = raw_line.trim();
        let has_code = line.contains("{{code|") || line.contains("<code>");
        if !has_code {
            continue;
        }
        let mut cursor = 0usize;
        while let Some((flag_raw, next_pos)) = next_wiki_code_span(line, cursor) {
            cursor = next_pos;
            let trimmed = flag_raw.trim();
            // Also recognize documented Source/engine cvar `fps_max` on framerate note lines -> `+fps_max 0`
            let normalized = if trimmed == "fps_max" && line.to_lowercase().contains("fps") {
                "+fps_max 0".to_string()
            } else {
                trimmed.to_string()
            };
            let trimmed = normalized.as_str();
            if !(trimmed.starts_with('-') || trimmed.starts_with('+')) || trimmed.len() < 3 || trimmed.len() > 48 {
                continue;
            }
            // Skip CLI flags with weird punctuation or file paths
            if trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains('|') {
                continue;
            }
            let head = trimmed.split_whitespace().next().unwrap_or(trimmed);
            if !head
                .chars()
                .skip(1)
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                continue;
            }

            // Substitute resolution/refresh placeholders dynamically using the user's real monitor telemetry
            let mut default_tok = trimmed.to_string();
            let mut customizable = default_tok.contains('<')
                || default_tok.contains('[')
                || default_tok.contains(' ')
                || matches!(head, "-w" | "-h" | "-width" | "-height" | "-refresh" | "-freq" | "+fps_max");

            if default_tok.contains("<width>") || head == "-w" || head == "-width" {
                default_tok = format!("{head} {}", sys.monitor_w);
                customizable = true;
            } else if default_tok.contains("<height>") || head == "-h" || head == "-height" {
                default_tok = format!("{head} {}", sys.monitor_h);
                customizable = true;
            } else if head == "-refresh" || head == "-freq" {
                default_tok = format!("{head} {}", sys.refresh_hz);
                customizable = true;
            } else if head == "+fps_max" {
                default_tok = "+fps_max 0".into();
                customizable = true;
            } else if default_tok.contains('<') {
                // Generic placeholder -> strip placeholder brackets cleanly
                default_tok = default_tok.replace(['<', '>'], "");
                customizable = true;
            }

            let id = format!("arg:{}", head.to_lowercase());
            if !seen.insert(id.clone()) {
                continue;
            }

            // Clean wiki markup on this line for the plain-English description
            let clean_desc = strip_wiki_markup(line);
            let desc = if clean_desc.len() >= 14 {
                clean_desc.chars().take(180).collect()
            } else {
                describe_known_token(TokenKind::GameArg, &default_tok).1
            };

            out.push(LaunchSuggestion {
                id,
                label: default_tok.clone(),
                kind: TokenKind::GameArg,
                default_token: default_tok,
                description: desc,
                source: "PCGamingWiki".into(),
                customizable,
            });
            if out.len() >= 8 {
                return out;
            }
        }
    }
    out
}

fn next_wiki_code_span(line: &str, from: usize) -> Option<(&str, usize)> {
    let slice = &line[from..];
    let p1 = slice.find("{{code|");
    let p2 = slice.find("<code>");
    match (p1, p2) {
        (Some(a), b) if b.is_none_or(|bi| a <= bi) => {
            let start = from + a + "{{code|".len();
            let end = line[start..].find("}}")? + start;
            Some((&line[start..end], end + 2))
        }
        (_, Some(b)) => {
            let start = from + b + "<code>".len();
            let end = line[start..].find("</code>")? + start;
            Some((&line[start..end], end + 7))
        }
        _ => None,
    }
}

fn strip_wiki_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ref = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for tc in chars.by_ref() {
                if tc == '>' {
                    break;
                }
                tag.push(tc);
            }
            if tag.starts_with("ref") && !tag.ends_with('/') {
                in_ref = true;
            } else if tag.starts_with("/ref") {
                in_ref = false;
            }
            continue;
        }
        if in_ref {
            continue;
        }
        if c == '{' && chars.peek() == Some(&'{') {
            chars.next();
            let mut inner = String::new();
            while let Some(ic) = chars.next() {
                if ic == '}' && chars.peek() == Some(&'}') {
                    chars.next();
                    break;
                }
                inner.push(ic);
            }
            if let Some(val) = inner.strip_prefix("code|") {
                out.push_str(val);
            } else if let Some(last) = inner.split('|').last() {
                if !inner.starts_with("Ref") && !inner.starts_with("Cite") {
                    out.push_str(last);
                }
            }
            continue;
        }
        if c == '[' || c == ']' || c == '\'' || c == '*' || c == '|' {
            continue;
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_json_escapes(s: &str) -> String {
    s.replace("\\/", "/").replace("\\\"", "\"")
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn curl_get_quiet(url: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "5", "-A", "steam-rust/0.1", url])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn cache_path_for(appid: u32) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        PathBuf::from(home)
            .join(".cache/steam-rust/launch_hints")
            .join(format!("{appid}.tsv")),
    )
}

fn read_cached_suggestions(appid: u32) -> Option<Vec<LaunchSuggestion>> {
    let path = cache_path_for(appid)?;
    let meta = fs::metadata(&path).ok()?;
    let age = SystemTime::now().duration_since(meta.modified().ok()?).ok()?;
    if age > Duration::from_secs(7 * 86400) {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let mut out = Vec::new();
    for line in raw.lines() {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 7 {
            continue;
        }
        let kind = match cols[2] {
            "env" => TokenKind::EnvVar,
            "wrap" => TokenKind::Wrapper,
            _ => TokenKind::GameArg,
        };
        out.push(LaunchSuggestion {
            id: cols[0].to_string(),
            label: cols[1].to_string(),
            kind,
            default_token: cols[3].to_string(),
            description: cols[4].to_string(),
            source: cols[5].to_string(),
            customizable: cols[6] == "1",
        });
    }
    Some(out)
}

fn write_cached_suggestions(appid: u32, items: &[LaunchSuggestion]) {
    let Some(path) = cache_path_for(appid) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut buf = String::new();
    for s in items {
        let k = match s.kind {
            TokenKind::EnvVar => "env",
            TokenKind::Wrapper => "wrap",
            TokenKind::GameArg => "arg",
        };
        let clean = |v: &str| v.replace(['\t', '\n', '\r'], " ");
        buf.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            clean(&s.id),
            clean(&s.label),
            k,
            clean(&s.default_token),
            clean(&s.description),
            clean(&s.source),
            if s.customizable { "1" } else { "0" }
        ));
    }
    let _ = fs::write(&path, buf);
}
