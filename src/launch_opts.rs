use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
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

/// A dynamically discovered per-game quirk, mod-loader override, or community option.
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

/// Result of live per-game launch discovery across local files, `umu-protonfixes`, PCGamingWiki & ProtonDB.
#[derive(Clone, Debug, Default)]
pub struct GameLaunchIntel {
    pub suggestions: Vec<LaunchSuggestion>,
    pub protondb_tier: Option<String>,
    pub detected_engine: Option<String>,
}

/// One Vulkan overlay/post-processing layer auto-discovered from system Vulkan layer JSON manifests
/// (`/usr/share/vulkan/{implicit,explicit}_layer.d/*.json`, `~/.local/share/vulkan/...`).
#[derive(Clone, Debug)]
pub struct DiscoveredVulkanLayer {
    pub label: String,
    pub env_key: String,
    pub env_val: String,
    pub description: String,
}

/// Dynamically detected local hardware, installed Vulkan layers, and Linux gaming wrappers (zero hardcoding).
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
    pub has_obs_vkcapture: bool,
    pub has_prime_run: bool,
    pub has_strangle: bool,
    pub vulkan_layers: Vec<DiscoveredVulkanLayer>,
}

impl SystemLaunchProfile {
    pub fn detect() -> Self {
        let (monitor_w, monitor_h, refresh_hz, hdr_capable, vrr_capable) = detect_primary_monitor();
        let gpu_vendor = detect_gpu_vendor();
        let has_gamescope = cmd_exists("gamescope");
        let has_gamemode = cmd_exists("gamemoderun");
        let has_mangohud = cmd_exists("mangohud");
        let has_obs_vkcapture = cmd_exists("obs-gamecapture");
        let has_prime_run = cmd_exists("prime-run");
        let has_strangle = cmd_exists("strangle");
        let vulkan_layers = discover_vulkan_layers();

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
            has_obs_vkcapture,
            has_prime_run,
            has_strangle,
            vulkan_layers,
        }
    }

    pub fn summary_line(&self) -> String {
        let mut tools: Vec<String> = Vec::new();
        if self.has_gamescope {
            tools.push("gamescope".into());
        }
        if self.has_gamemode {
            tools.push("gamemode".into());
        }
        if self.has_mangohud {
            tools.push("mangohud".into());
        }
        if self.has_obs_vkcapture {
            tools.push("obs-gamecapture".into());
        }
        if self.has_prime_run {
            tools.push("prime-run".into());
        }
        if self.has_strangle {
            tools.push("strangle".into());
        }
        for l in &self.vulkan_layers {
            let short = l.label.to_lowercase();
            if !tools.iter().any(|t| short.contains(t)) {
                tools.push(l.label.clone());
            }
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

    /// Build optional system utility suggestions dynamically from detected hardware,
    /// installed CLI wrappers, and ALL Vulkan overlay/post-process layer manifests on the system.
    pub fn optional_utilities(&self) -> Vec<LaunchSuggestion> {
        let mut out = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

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
            seen_ids.insert("wrap:gamescope".into());
            out.push(LaunchSuggestion {
                id: "wrap:gamescope".into(),
                label: format!("Gamescope ({}×{}@{}Hz)", self.monitor_w, self.monitor_h, self.refresh_hz),
                kind: TokenKind::Wrapper,
                default_token: gs,
                description: "Micro-compositor for clean fullscreen scaling, custom render resolutions (-w/-h -S stretch), frame pacing, and HDR/VRR passthrough.".into(),
                source: "Detected Binary".into(),
                customizable: true,
            });
        }
        if self.has_gamemode {
            seen_ids.insert("wrap:gamemoderun".into());
            out.push(LaunchSuggestion {
                id: "wrap:gamemoderun".into(),
                label: "GameMode".into(),
                kind: TokenKind::Wrapper,
                default_token: "gamemoderun".into(),
                description: "Switches CPU governor to performance mode and raises I/O priority while the game is running.".into(),
                source: "Detected Binary".into(),
                customizable: false,
            });
        }
        if self.has_mangohud {
            seen_ids.insert("wrap:mangohud".into());
            seen_ids.insert("env:MANGOHUD".into());
            out.push(LaunchSuggestion {
                id: "wrap:mangohud".into(),
                label: "MangoHud".into(),
                kind: TokenKind::Wrapper,
                default_token: "mangohud".into(),
                description: "Lightweight Vulkan/OpenGL overlay showing real-time FPS, frametime graph, CPU/GPU load, and VRAM.".into(),
                source: "Detected Binary".into(),
                customizable: false,
            });
        }
        if self.has_obs_vkcapture {
            seen_ids.insert("wrap:obs-gamecapture".into());
            seen_ids.insert("env:OBS_VKCAPTURE".into());
            out.push(LaunchSuggestion {
                id: "wrap:obs-gamecapture".into(),
                label: "OBS Game Capture".into(),
                kind: TokenKind::Wrapper,
                default_token: "obs-gamecapture".into(),
                description: "Captures Vulkan/OpenGL frames directly into OBS Studio with minimal overhead.".into(),
                source: "Detected Binary".into(),
                customizable: false,
            });
        }
        if self.has_prime_run {
            seen_ids.insert("wrap:prime-run".into());
            out.push(LaunchSuggestion {
                id: "wrap:prime-run".into(),
                label: "PRIME GPU Offload".into(),
                kind: TokenKind::Wrapper,
                default_token: "prime-run".into(),
                description: "Offloads rendering onto the discrete GPU on hybrid graphics systems.".into(),
                source: "Detected Binary".into(),
                customizable: false,
            });
        }
        if self.has_strangle {
            seen_ids.insert("wrap:strangle".into());
            out.push(LaunchSuggestion {
                id: "wrap:strangle".into(),
                label: format!("libstrangle FPS Cap ({})", self.refresh_hz),
                kind: TokenKind::Wrapper,
                default_token: format!("strangle {}", self.refresh_hz),
                description: "External OpenGL/Vulkan frame rate limiter via libstrangle.".into(),
                source: "Detected Binary".into(),
                customizable: true,
            });
        }

        // Auto-discovered Vulkan layers from `/usr/share/vulkan/*_layer.d/*.json` & `~/.local/share/vulkan/...`
        // (e.g. vkBasalt, Lossless Scaling lsfg-vk, HDR WSI, Gamescope WSI, RenderDoc, MangoHud, etc.)
        for layer in &self.vulkan_layers {
            let id = format!("env:{}", layer.env_key);
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            out.push(LaunchSuggestion {
                id,
                label: layer.label.clone(),
                kind: TokenKind::EnvVar,
                default_token: format!("{}={}", layer.env_key, layer.env_val),
                description: layer.description.clone(),
                source: "Vulkan Layer".into(),
                customizable: false,
            });
        }

        if self.hdr_capable && seen_ids.insert("env:ENABLE_HDR_WSI".into()) {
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
        if self.gpu_vendor == "NVIDIA" && seen_ids.insert("env:PROTON_ENABLE_NVAPI".into()) {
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
        if seen_ids.insert("env:PROTON_ENABLE_WAYLAND".into()) {
            out.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_WAYLAND".into(),
                label: "Native Wayland Driver".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_WAYLAND=1".into(),
                description: "Runs Wine/Proton natively on Wayland instead of XWayland (lower latency & native HDR on newer Proton).".into(),
                source: "Proton Feature".into(),
                customizable: false,
            });
        }
        out
    }
}

/// Automatically discover ALL user-facing Vulkan overlay/post-processing layers installed on this Linux system
/// by parsing the official Khronos JSON manifests in `/usr/share/vulkan/{implicit,explicit}_layer.d/`
/// and `~/.local/share/vulkan/{implicit,explicit}_layer.d/`.
pub fn discover_vulkan_layers() -> Vec<DiscoveredVulkanLayer> {
    let mut dirs = vec![
        PathBuf::from("/usr/share/vulkan/implicit_layer.d"),
        PathBuf::from("/usr/share/vulkan/explicit_layer.d"),
        PathBuf::from("/etc/vulkan/implicit_layer.d"),
        PathBuf::from("/etc/vulkan/explicit_layer.d"),
    ];
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        dirs.push(h.join(".local/share/vulkan/implicit_layer.d"));
        dirs.push(h.join(".local/share/vulkan/explicit_layer.d"));
    }

    let mut out = Vec::new();
    let mut seen_env: HashSet<String> = HashSet::new();

    for dir in dirs {
        let Ok(rd) = fs::read_dir(&dir) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        paths.sort();
        for path in paths {
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(&path) else {
                continue;
            };
            let Some(layer) = parse_vulkan_layer_manifest(&raw) else {
                continue;
            };
            if seen_env.insert(layer.env_key.clone()) {
                out.push(layer);
            }
        }
    }
    out
}

/// Parse a Khronos Vulkan layer `.json` manifest to extract its `enable_environment` toggle & description.
/// Filters out internal Valve Steam layers (steamoverlay, steamfossilize) and GPU driver plumbing layers.
pub fn parse_vulkan_layer_manifest(raw: &str) -> Option<DiscoveredVulkanLayer> {
    let name = extract_json_string(raw, "\"name\"")?;
    let low_name = name.to_lowercase();
    if low_name.contains("steam_overlay")
        || low_name.contains("steam_fossilize")
        || low_name.contains("mesa_device_select")
        || low_name.contains("nv_optimus")
        || low_name.contains("amd_switchable")
        || low_name.contains("intel_nullhw")
    {
        return None;
    }

    // Extract `"enable_environment": { "KEY": "VAL" }`
    let env_pos = raw.find("\"enable_environment\"")?;
    let brace_start = raw[env_pos..].find('{')? + env_pos + 1;
    let brace_end = raw[brace_start..].find('}')? + brace_start;
    let env_body = &raw[brace_start..brace_end];
    let (env_key, env_val) = extract_first_json_kv(env_body)?;
    if env_key.is_empty() || env_key.starts_with("ENABLE_VK_LAYER_VALVE_") {
        return None;
    }

    let desc = extract_json_string(raw, "\"description\"")
        .filter(|d| !d.trim().is_empty())
        .unwrap_or_else(|| format!("Installed Vulkan layer ({name})"));

    let label = prettify_vulkan_layer_label(&name, &env_key);
    Some(DiscoveredVulkanLayer {
        label,
        env_key,
        env_val,
        description: desc,
    })
}

fn prettify_vulkan_layer_label(layer_name: &str, env_key: &str) -> String {
    let low = layer_name.to_lowercase();
    if low.contains("vkbasalt") {
        return "vkBasalt Post-Processing".into();
    }
    if low.contains("mangohud") {
        return "MangoHud Overlay".into();
    }
    if low.contains("gamescope_wsi") {
        return "Gamescope WSI Bypass".into();
    }
    if low.contains("hdr_wsi") {
        return "Wayland HDR WSI".into();
    }
    if low.contains("obs_vkcapture") {
        return "OBS Vulkan Capture".into();
    }
    if low.contains("lsfg") {
        return "Lossless Scaling (lsfg-vk)".into();
    }
    // Generic fallback from layer name (`VK_LAYER_FOO_bar_x86_64` -> `Foo Bar`)
    let stripped = layer_name
        .trim_start_matches("VK_LAYER_")
        .trim_start_matches("VkLayer_")
        .trim_end_matches("_x86_64")
        .trim_end_matches("_x86")
        .trim_end_matches("_64")
        .trim_end_matches("_32");
    let words: Vec<String> = stripped
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect();
    if words.is_empty() {
        env_key.to_string()
    } else {
        words.join(" ")
    }
}

fn extract_json_string(raw: &str, key: &str) -> Option<String> {
    let pos = raw.find(key)? + key.len();
    let colon = raw[pos..].find(':')? + pos + 1;
    let q1 = raw[colon..].find('"')? + colon + 1;
    let mut out = String::new();
    let mut esc = false;
    for c in raw[q1..].chars() {
        if esc {
            out.push(c);
            esc = false;
        } else if c == '\\' {
            esc = true;
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn extract_first_json_kv(body: &str) -> Option<(String, String)> {
    let q1 = body.find('"')? + 1;
    let q2 = body[q1..].find('"')? + q1;
    let key = body[q1..q2].to_string();
    let colon = body[q2 + 1..].find(':')? + q2 + 2;
    let rest = body[colon..].trim_start();
    if let Some(after) = rest.strip_prefix('"') {
        let end = after.find('"')?;
        Some((key, after[..end].to_string()))
    } else {
        let end = rest
            .find(|c: char| c == ',' || c == '}' || c.is_whitespace())
            .unwrap_or(rest.len());
        Some((key, rest[..end].to_string()))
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
    for c in raw.chars() {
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
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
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
                "DXVK_HDR" => "Exposes HDR10 color space to DirectX games via DXVK/VKD3D.",
                "ENABLE_VKBASALT" => "Enables vkBasalt post-processing / CAS sharpening layer.",
                "ENABLE_GAMESCOPE_WSI" => "Enables Gamescope WSI XWayland bypass layer.",
                "PROTON_ENABLE_NVAPI" => "Enables NVIDIA NVAPI / DLSS / Reflex inside Proton.",
                "PROTON_ENABLE_WAYLAND" => "Uses Proton's native Wayland driver instead of XWayland.",
                "WINEDLLOVERRIDES" => "Overrides DLL load order (used for mod loaders & shims).",
                "SDL_VIDEODRIVER" => "Selects SDL display backend (e.g. wayland or x11).",
                "PROTON_NO_ESYNC" => "Disables Esync eventfd synchronization.",
                "PROTON_NO_FSYNC" => "Disables Fsync futex synchronization.",
                "PROTON_USE_WINED3D" => "Uses OpenGL WineD3D instead of Vulkan DXVK.",
                "DXVK_HUD" => "Displays DXVK performance HUD overlay.",
                "DXVK_CONFIG" => "Passes runtime DXVK configuration tweaks.",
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
                let (mut rw, mut rh, mut ow, mut oh, mut r) = (None, None, None, None, None);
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
            } else if head == "obs-gamecapture" {
                (
                    "OBS Capture".into(),
                    "Direct Vulkan/OpenGL capture into OBS Studio.".into(),
                )
            } else {
                (head.to_string(), "Custom command wrapper.".into())
            }
        }
        TokenKind::GameArg => {
            let desc = if lower == "-novid"
                || lower == "-skipintro"
                || lower == "-nointro"
                || lower == "-skipstartscreen"
            {
                "Skips intro splash videos on startup."
            } else if lower == "--skip-launcher" || lower == "--launcher-skip" {
                "Bypasses the third-party publisher launcher and boots directly into the game."
            } else if lower == "-nojoy" {
                "Disables joystick/gamepad polling to save RAM & avoid input stalls."
            } else if lower.starts_with("+fps_max") {
                "Sets the engine's maximum frame rate cap (0 = uncapped)."
            } else if lower == "-dx11" || lower == "-d3d11" || lower == "-force-d3d11" {
                "Forces DirectX 11 rendering backend."
            } else if lower == "-dx12" || lower == "-d3d12" || lower == "-force-d3d12" {
                "Forces DirectX 12 rendering backend."
            } else if lower == "-vulkan" || lower == "--vulkan" || lower == "-force-vulkan" {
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
            let mut split_at = 0;
            let mut i = 0;
            while i < words.len() {
                let w = &words[i];
                if w == "env" || looks_like_env_var(w) {
                    i += 1;
                    split_at = i;
                } else if matches!(
                    w.as_str(),
                    "gamemoderun" | "mangohud" | "prime-run" | "obs-gamecapture"
                ) {
                    i += 1;
                    split_at = i;
                } else if w == "strangle" && i + 1 < words.len() {
                    i += 2;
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
        } else if w == "strangle" && i + 1 < pre.len() {
            let raw_st = format!("strangle {}", pre[i + 1]);
            out.push(LaunchToggle {
                id: "wrap:strangle".into(),
                label: format!("libstrangle ({})", pre[i + 1]),
                kind: TokenKind::Wrapper,
                raw_token: raw_st,
                description: "External OpenGL/Vulkan frame rate limiter.".into(),
                enabled: true,
            });
            i += 2;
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
    if envs.is_empty() && wraps.is_empty() {
        return args.join(" ");
    }

    let mut parts: Vec<String> = Vec::new();
    for e in envs {
        parts.push(e.to_string());
    }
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

/// Dynamically discover launch options & quirks across 4 live sources (zero hardcoded games):
/// 1. Local install directory inspection (mod proxy DLLs like `dinput8.dll`/`dxgi.dll`/`version.dll`
///    requiring `WINEDLLOVERRIDES` + engine detection: Unity / Unreal / Source)
/// 2. `Open-Wine-Components/umu-protonfixes` (`gamefixes-steam/<appid>.py`, following Git symlinks,
///    extracting docstrings, `set_environment`, `append_argument`, `winedll_override`, `set_dxvk_option`)
/// 3. PCGamingWiki public MediaWiki API (`action=parse&redirects=1` + `opensearch` fallback):
///    extracts command-line flags, `KEY=VAL %command%` fixes, section-contextual descriptions,
///    and infobox properties (native HDR, ultrawide quirks, engine)
/// 4. ProtonDB summary API (`api/v1/reports/summaries/<appid>.json`) for live compatibility tier
pub fn fetch_dynamic_launch_intel(
    appid: u32,
    title: &str,
    install_path: Option<&Path>,
    sys: &SystemLaunchProfile,
) -> GameLaunchIntel {
    let mut intel = GameLaunchIntel::default();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Live local install inspection (never cached — reacts instantly when you drop a mod DLL!)
    let mut detected_engine = None;
    if let Some(dir) = install_path {
        if dir.is_dir() {
            let (local_sugs, eng) = inspect_local_game_quirks(dir, sys);
            detected_engine = eng;
            for s in local_sugs {
                if seen_ids.insert(s.id.clone()) {
                    intel.suggestions.push(s);
                }
            }
        }
    }

    // 2. Live ProtonDB summary tier
    intel.protondb_tier = fetch_protondb_tier(appid);

    // 3. Upstream cached or live `umu-protonfixes` + PCGamingWiki discovery
    let upstream = if let Some((cached, cached_eng)) = read_cached_suggestions(appid) {
        if detected_engine.is_none() {
            detected_engine = cached_eng;
        }
        cached
    } else {
        let mut fetched = Vec::new();
        let mut up_seen: HashSet<String> = HashSet::new();

        // 3a. `umu-protonfixes` (with Git symlink resolution!)
        if let Some(py_src) = fetch_umu_protonfix_following_symlinks(appid) {
            for s in parse_umu_protonfixes_py(&py_src) {
                if up_seen.insert(s.id.clone()) {
                    fetched.push(s);
                }
            }
        }

        // 3b. PCGamingWiki public wikitext parser (flags, env vars, Fixbox, HDR/Ultrawide/Engine infobox)
        if let Some(wikitext) = fetch_pcgw_wikitext(title) {
            let (pcgw_sugs, pcgw_eng) = parse_pcgw_wikitext_full(&wikitext, sys);
            if detected_engine.is_none() {
                detected_engine = pcgw_eng;
            }
            for s in pcgw_sugs {
                if up_seen.insert(s.id.clone()) {
                    fetched.push(s);
                }
            }
        }

        write_cached_suggestions(appid, &fetched, detected_engine.as_deref());
        fetched
    };

    for s in upstream {
        if seen_ids.insert(s.id.clone()) {
            intel.suggestions.push(s);
        }
    }

    // 4. If an engine was discovered dynamically (from local files or PCGW) and few engine-specific
    //    options were listed yet, surface that engine's standard documented flags dynamically
    if let Some(ref eng) = detected_engine {
        for s in engine_standard_options(eng, sys) {
            if seen_ids.insert(s.id.clone()) {
                intel.suggestions.push(s);
            }
        }
    }

    intel.detected_engine = detected_engine;
    intel
}

/// Inspect the local game directory for:
/// - Known Windows mod-loader proxy DLLs (`dinput8.dll`, `dxgi.dll`, `version.dll`, `winmm.dll`, etc.)
///   that require `WINEDLLOVERRIDES="<dll>=n,b"` under Proton
/// - Engine signatures (`Unity`, `Unreal Engine`, `Source / Source 2`)
pub fn inspect_local_game_quirks(
    install_dir: &Path,
    _sys: &SystemLaunchProfile,
) -> (Vec<LaunchSuggestion>, Option<String>) {
    let mut out = Vec::new();
    let mut found_proxies: Vec<String> = Vec::new();
    let mut engine: Option<String> = None;

    const PROXY_DLLS: &[&str] = &[
        "dinput8.dll",
        "dxgi.dll",
        "version.dll",
        "winmm.dll",
        "dsound.dll",
        "d3d11.dll",
        "d3d9.dll",
        "xinput1_3.dll",
        "bink2w64.dll",
    ];

    // Check root + 1–2 common binary subdirs (Game/, Binaries/Win64/, bin/x64/) without deep recursion
    let mut scan_dirs = vec![install_dir.to_path_buf()];
    for sub in [
        "Game",
        "bin",
        "bin/x64",
        "Binaries/Win64",
        "game/bin/win64",
        "game/bin/linuxsteamrt64",
    ] {
        let p = install_dir.join(sub);
        if p.is_dir() {
            scan_dirs.push(p);
        }
    }

    for dir in &scan_dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let fname = entry.file_name();
            let s = fname.to_string_lossy();
            let low = s.to_lowercase();
            if entry.path().is_dir() {
                if low.ends_with("_data") && engine.is_none() {
                    engine = Some("Unity".into());
                } else if low == "engine" && entry.path().join("Binaries").is_dir() {
                    engine = Some("Unreal Engine".into());
                }
            } else {
                if low == "unityplayer.dll" || low == "unityplayer.so" {
                    engine = Some("Unity".into());
                } else if low.ends_with("-win64-shipping.exe") {
                    engine = Some("Unreal Engine".into());
                } else if low == "libtier0.so" || low == "tier0.dll" {
                    engine = Some("Source / Source 2".into());
                }
                if PROXY_DLLS.contains(&low.as_str()) {
                    let stem = low.trim_end_matches(".dll").to_string();
                    if !found_proxies.contains(&stem) {
                        found_proxies.push(stem);
                    }
                }
            }
        }
    }

    if !found_proxies.is_empty() {
        found_proxies.sort();
        let override_val = found_proxies
            .iter()
            .map(|d| format!("{d}=n,b"))
            .collect::<Vec<_>>()
            .join(";");
        let dll_list = found_proxies
            .iter()
            .map(|d| format!("{d}.dll"))
            .collect::<Vec<_>>()
            .join(", ");
        out.push(LaunchSuggestion {
            id: "env:WINEDLLOVERRIDES".into(),
            label: format!("Mod Loader DLL Override ({dll_list})"),
            kind: TokenKind::EnvVar,
            default_token: format!("WINEDLLOVERRIDES=\"{override_val}\""),
            description: format!(
                "Detected local proxy DLL(s) ({dll_list}) in this game's folder. Proton ignores mod-loader/ReShade DLLs unless WINEDLLOVERRIDES is set to native,builtin."
            ),
            source: "Local Install Scan".into(),
            customizable: true,
        });
    }

    (out, engine)
}

/// Engine-documented flags surfaced dynamically ONLY when that engine was detected on disk or via PCGW.
fn engine_standard_options(engine: &str, sys: &SystemLaunchProfile) -> Vec<LaunchSuggestion> {
    let low = engine.to_lowercase();
    if low.contains("unity") {
        vec![
            LaunchSuggestion {
                id: "arg:-force-vulkan".into(),
                label: "-force-vulkan".into(),
                kind: TokenKind::GameArg,
                default_token: "-force-vulkan".into(),
                description: "Unity engine flag: runs the game using Unity's native Vulkan renderer instead of DirectX/OpenGL.".into(),
                source: "Detected Unity Engine".into(),
                customizable: false,
            },
            LaunchSuggestion {
                id: "arg:-screen-width".into(),
                label: format!("Custom Resolution (-screen-width {} -screen-height {})", sys.monitor_w, sys.monitor_h),
                kind: TokenKind::GameArg,
                default_token: format!("-screen-width {} -screen-height {}", sys.monitor_w, sys.monitor_h),
                description: "Unity engine flag: forces exact startup resolution (pre-filled from your monitor; edit for custom aspect ratios).".into(),
                source: "Detected Unity Engine".into(),
                customizable: true,
            },
        ]
    } else if low.contains("unreal") {
        vec![
            LaunchSuggestion {
                id: "arg:-dx11".into(),
                label: "-dx11".into(),
                kind: TokenKind::GameArg,
                default_token: "-dx11".into(),
                description: "Unreal Engine flag: forces DirectX 11 (DXVK) instead of DX12 — often fixes shader stutter or VKD3D crashes.".into(),
                source: "Detected Unreal Engine".into(),
                customizable: false,
            },
            LaunchSuggestion {
                id: "arg:-dx12".into(),
                label: "-dx12".into(),
                kind: TokenKind::GameArg,
                default_token: "-dx12".into(),
                description: "Unreal Engine flag: forces DirectX 12 (VKD3D-Proton) to unlock HDR, DLSS, or higher multi-threaded throughput.".into(),
                source: "Detected Unreal Engine".into(),
                customizable: false,
            },
        ]
    } else if low.contains("source") {
        vec![
            LaunchSuggestion {
                id: "arg:-novid".into(),
                label: "-novid".into(),
                kind: TokenKind::GameArg,
                default_token: "-novid".into(),
                description: "Source engine flag: skips startup intro videos immediately.".into(),
                source: "Detected Source Engine".into(),
                customizable: false,
            },
            LaunchSuggestion {
                id: "arg:-nojoy".into(),
                label: "-nojoy".into(),
                kind: TokenKind::GameArg,
                default_token: "-nojoy".into(),
                description: "Source engine flag: disables joystick/gamepad polling to avoid input hitches and save memory.".into(),
                source: "Detected Source Engine".into(),
                customizable: false,
            },
            LaunchSuggestion {
                id: "arg:-w".into(),
                label: format!("Custom Resolution (-w {} -h {})", sys.monitor_w, sys.monitor_h),
                kind: TokenKind::GameArg,
                default_token: format!("-w {} -h {}", sys.monitor_w, sys.monitor_h),
                description: "Source engine flag: forces custom launch width & height (e.g. -w 1920 -h 1080 or stretched 4:3).".into(),
                source: "Detected Source Engine".into(),
                customizable: true,
            },
        ]
    } else {
        Vec::new()
    }
}

fn fetch_protondb_tier(appid: u32) -> Option<String> {
    let url = format!("https://www.protondb.com/api/v1/reports/summaries/{appid}.json");
    let raw = curl_get_quiet(&url)?;
    let tier = extract_json_string(&raw, "\"tier\"")?;
    let mut c = tier.chars();
    let titled = match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => return None,
    };
    Some(titled)
}

/// Fetch `gamefixes-steam/<appid>.py` from `Open-Wine-Components/umu-protonfixes`,
/// automatically following Git symlink files (e.g. `377160.py` -> `22330.py`).
fn fetch_umu_protonfix_following_symlinks(appid: u32) -> Option<String> {
    let mut target = format!("{appid}.py");
    for _ in 0..3 {
        let url = format!(
            "https://raw.githubusercontent.com/Open-Wine-Components/umu-protonfixes/master/gamefixes-steam/{target}"
        );
        let body = curl_get_quiet(&url)?;
        let trimmed = body.trim();
        if !trimmed.contains('\n') && !trimmed.contains(' ') && trimmed.ends_with(".py") {
            target = trimmed.trim_start_matches("./").to_string();
            continue;
        }
        return Some(body);
    }
    None
}

/// Parse `umu-protonfixes` Python fix scripts:
/// - `util.set_environment('K', 'V')`
/// - `util.append_argument('ARG')`
/// - `util.winedll_override('dll', util.OverrideOrder.NATIVE_BUILTIN)`
/// - `util.set_dxvk_option('k', 'v')`
/// Uses nearby `# comments` OR Python `"""docstrings"""` for plain-English descriptions.
pub fn parse_umu_protonfixes_py(src: &str) -> Vec<LaunchSuggestion> {
    let mut out = Vec::new();
    let lines: Vec<&str> = src.lines().collect();

    // Capture module/function docstring as contextual description
    let mut last_doc: Option<String> = None;
    let mut dxvk_opts: Vec<String> = Vec::new();
    let mut dll_overrides: Vec<String> = Vec::new();

    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim();
        if line.starts_with("\"\"\"") {
            let clean = line.trim_matches('"').trim();
            if clean.len() > 10 {
                last_doc = Some(clean.to_string());
            }
        }
        let comment = idx
            .checked_sub(1)
            .and_then(|p| lines.get(p))
            .map(|l| l.trim())
            .filter(|l| l.starts_with('#'))
            .map(|l| l.trim_start_matches('#').trim().to_string())
            .or_else(|| last_doc.clone());

        if let Some(pos) = line.find("util.set_environment(") {
            let args = extract_py_quoted_strings(&line[pos + "util.set_environment(".len()..]);
            if args.len() >= 2 && !args[0].is_empty() {
                let (k, v) = (&args[0], &args[1]);
                let token = if v.contains(' ') || v.contains(';') {
                    format!("{k}=\"{v}\"")
                } else {
                    format!("{k}={v}")
                };
                out.push(LaunchSuggestion {
                    id: format!("env:{k}"),
                    label: k.clone(),
                    kind: TokenKind::EnvVar,
                    default_token: token,
                    description: comment.unwrap_or_else(|| {
                        format!("Upstream umu-protonfixes workaround setting {k} for this title.")
                    }),
                    source: "umu-protonfixes".into(),
                    customizable: true,
                });
            }
        } else if let Some(pos) = line.find("util.append_argument(") {
            let args = extract_py_quoted_strings(&line[pos + "util.append_argument(".len()..]);
            if let Some(arg) = args.first() {
                let trimmed = arg.trim();
                if !trimmed.is_empty() {
                    let key = trimmed
                        .split_whitespace()
                        .next()
                        .unwrap_or(trimmed)
                        .to_lowercase();
                    out.push(LaunchSuggestion {
                        id: format!("arg:{key}"),
                        label: trimmed.to_string(),
                        kind: TokenKind::GameArg,
                        default_token: trimmed.to_string(),
                        description: comment.unwrap_or_else(|| {
                            "Upstream umu-protonfixes launch argument to fix engine quirks on Linux."
                                .into()
                        }),
                        source: "umu-protonfixes".into(),
                        customizable: trimmed.contains(' '),
                    });
                }
            }
        } else if let Some(pos) = line.find("util.winedll_override(") {
            let rest = &line[pos + "util.winedll_override(".len()..];
            let args = extract_py_quoted_strings(rest);
            if let Some(dll) = args.first() {
                let mode = if rest.contains("DISABLED") {
                    ""
                } else if rest.contains("BUILTIN_NATIVE") {
                    "b,n"
                } else if rest.contains("NATIVE") && !rest.contains("BUILTIN") {
                    "n"
                } else {
                    "n,b"
                };
                dll_overrides.push(format!("{dll}={mode}"));
            }
        } else if let Some(pos) = line.find("util.set_dxvk_option(") {
            let args = extract_py_quoted_strings(&line[pos + "util.set_dxvk_option(".len()..]);
            if args.len() >= 2 {
                dxvk_opts.push(format!("{}={}", args[0], args[1]));
            }
        }
    }

    if !dll_overrides.is_empty() {
        let joined = dll_overrides.join(";");
        out.push(LaunchSuggestion {
            id: "env:WINEDLLOVERRIDES".into(),
            label: "WINEDLLOVERRIDES (protonfix)".into(),
            kind: TokenKind::EnvVar,
            default_token: format!("WINEDLLOVERRIDES=\"{joined}\""),
            description: last_doc.clone().unwrap_or_else(|| {
                format!("Upstream umu-protonfixes DLL override ({joined}) required for stability.")
            }),
            source: "umu-protonfixes".into(),
            customizable: true,
        });
    }
    if !dxvk_opts.is_empty() {
        let joined = dxvk_opts.join("; ");
        out.push(LaunchSuggestion {
            id: "env:DXVK_CONFIG".into(),
            label: "DXVK_CONFIG (protonfix)".into(),
            kind: TokenKind::EnvVar,
            default_token: format!("DXVK_CONFIG=\"{joined}\""),
            description: last_doc.unwrap_or_else(|| {
                format!("Upstream umu-protonfixes DXVK workaround ({joined}).")
            }),
            source: "umu-protonfixes".into(),
            customizable: true,
        });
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

    // Fallback: resolve canonical page title (e.g. `NieR:Automata` -> `NieR: Automata`) via opensearch
    let search_url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=opensearch&search={}&limit=1&format=json",
        percent_encode(&clean_title)
    );
    let raw = curl_get_quiet(&search_url)?;
    // opensearch JSON: ["query",["Resolved Title"],[""],["https://..."]]
    if let Some(comma) = raw.find(",[") {
        let rest = &raw[comma + 2..];
        if let Some(after_q) = rest.strip_prefix('"') {
            if let Some(end) = after_q.find('"') {
                let resolved = decode_json_escapes(&after_q[..end]);
                if !resolved.is_empty() {
                    return try_parse(&resolved);
                }
            }
        }
    }
    None
}

/// Full dynamic PCGamingWiki wikitext analyzer:
/// - Tracks `===Section Headings===` for clean plain-English context
/// - Extracts `{{code|...}}`, `<code>...</code>`, `KEY=VAL %command%`, and `%command% -args`
/// - Reads Infobox/Video metadata (`|hdr = true`, `|engine = ...`) for hardware-aware recommendations
pub fn parse_pcgw_wikitext_full(
    wikitext: &str,
    sys: &SystemLaunchProfile,
) -> (Vec<LaunchSuggestion>, Option<String>) {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut current_section = String::new();
    let mut detected_engine: Option<String> = None;
    let mut native_hdr_supported = false;

    for raw_line in wikitext.lines() {
        let line = raw_line.trim();

        // Track Wiki section headings (`==Video==`, `===Vulkan===`, `===Skip intro videos===`)
        if line.starts_with("==") && line.ends_with("==") {
            current_section = line.trim_matches('=').trim().to_string();
            continue;
        }

        // Infobox / Video properties
        let low = line.to_lowercase();
        if low.starts_with("|hdr") && low.contains("= true") {
            native_hdr_supported = true;
        }
        if detected_engine.is_none() && low.starts_with("|engine") {
            if let Some((_, val)) = line.split_once('=') {
                let clean = strip_wiki_markup(val);
                if !clean.is_empty() && clean.len() < 48 {
                    detected_engine = Some(clean);
                }
            }
        }

        // 1. Standalone `%command%` line (e.g. Project Zomboid: `%command% -cachedir="..."`)
        if line.contains("%command%") && !line.contains("{{code|") && !line.contains("<code>") {
            let cleaned = strip_wiki_markup(line);
            extract_command_line_snippet(&cleaned, &current_section, sys, &mut seen, &mut out);
        }

        // 2. `{{code|...}}` and `<code>...</code>` spans
        if !line.contains("{{code|") && !line.contains("<code>") {
            continue;
        }
        let mut cursor = 0usize;
        while let Some((span_raw, next_pos)) = next_wiki_code_span(line, cursor) {
            cursor = next_pos;
            let trimmed = span_raw.trim();
            if trimmed.is_empty() || trimmed.len() > 90 || trimmed.contains('\\') || trimmed.contains("{{") {
                continue;
            }

            // Handle `ENV=VAL %command%` or uppercase/Mesa Linux env vars inside `<code>`
            // (avoids mistaking lowercase game INI keys like `direct_mode=sbs` for Linux env vars)
            let is_linux_env_span = looks_like_env_var(trimmed)
                && trimmed.split('=').next().is_some_and(|k| {
                    k.len() >= 3
                        && (k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                            || k.starts_with("mesa_")
                            || k.starts_with("vblank_"))
                });
            if trimmed.contains("%command%") || is_linux_env_span {
                let ctx = make_clean_context(line, &current_section);
                extract_command_line_snippet(trimmed, &ctx, sys, &mut seen, &mut out);
                continue;
            }

            // Recognize documented Source/engine cvar `fps_max` on framerate note lines -> `+fps_max 0`
            let normalized = if trimmed == "fps_max" && low.contains("fps") {
                "+fps_max 0".to_string()
            } else {
                trimmed.to_string()
            };
            let trimmed = normalized.as_str();
            if !(trimmed.starts_with('-') || trimmed.starts_with('+')) || trimmed.len() < 3 {
                continue;
            }
            if trimmed.contains('/') || trimmed.contains('|') {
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

            let mut default_tok = trimmed.to_string();
            let mut customizable = default_tok.contains('<')
                || default_tok.contains('[')
                || default_tok.contains(' ')
                || matches!(
                    head,
                    "-w" | "-h" | "-width" | "-height" | "-refresh" | "-freq" | "+fps_max"
                );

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
                default_tok = default_tok.replace(['<', '>'], "");
                customizable = true;
            }

            let id = format!("arg:{}", head.to_lowercase());
            if !seen.insert(id.clone()) {
                continue;
            }

            let desc = make_clean_context(line, &current_section);
            let final_desc = if desc.len() >= 14 {
                desc
            } else {
                describe_known_token(TokenKind::GameArg, &default_tok).1
            };

            out.push(LaunchSuggestion {
                id,
                label: default_tok.clone(),
                kind: TokenKind::GameArg,
                default_token: default_tok,
                description: final_desc,
                source: "PCGamingWiki".into(),
                customizable,
            });
            if out.len() >= 8 {
                break;
            }
        }
    }

    // If PCGamingWiki confirms this title supports Native HDR AND user's display is HDR-capable,
    // surface `DXVK_HDR=1` dynamically!
    if native_hdr_supported && sys.hdr_capable && seen.insert("env:DXVK_HDR".into()) {
        out.push(LaunchSuggestion {
            id: "env:DXVK_HDR".into(),
            label: "Native HDR (DXVK_HDR=1)".into(),
            kind: TokenKind::EnvVar,
            default_token: "DXVK_HDR=1".into(),
            description: "PCGamingWiki confirms this title supports native HDR10 and your monitor is HDR-capable. Enables DXVK/VKD3D HDR output.".into(),
            source: "PCGamingWiki + Display".into(),
            customizable: false,
        });
    }

    (out, detected_engine)
}

fn extract_command_line_snippet(
    snippet: &str,
    desc_ctx: &str,
    _sys: &SystemLaunchProfile,
    seen: &mut HashSet<String>,
    out: &mut Vec<LaunchSuggestion>,
) {
    let parsed = parse_launch_tokens(snippet);
    for tok in parsed {
        if !seen.insert(tok.id.clone()) {
            continue;
        }
        let desc = if desc_ctx.len() >= 14 {
            desc_ctx.chars().take(180).collect()
        } else {
            tok.description
        };
        out.push(LaunchSuggestion {
            id: tok.id,
            label: tok.label,
            kind: tok.kind,
            default_token: tok.raw_token.clone(),
            description: desc,
            source: "PCGamingWiki".into(),
            customizable: tok.raw_token.contains('=') || tok.raw_token.contains(' '),
        });
        if out.len() >= 8 {
            break;
        }
    }
}

fn make_clean_context(raw_line: &str, section: &str) -> String {
    let mut clean = strip_wiki_markup(raw_line);
    // Strip infobox parameter prefix like `120 fps notes = ` or `vulkan notes = `
    if let Some((lhs, rhs)) = clean.split_once(" = ") {
        if lhs.len() < 32 && !lhs.contains('.') {
            clean = rhs.trim().to_string();
        }
    }
    let low = clean.to_lowercase();
    let generic = low.starts_with("type in ") || low.starts_with("enter ") || clean.len() < 22;
    let combined = if !section.is_empty() && generic {
        format!("{section}: {clean}")
    } else if !section.is_empty() && !low.contains(&section.to_lowercase()) {
        format!("[{section}] {clean}")
    } else {
        clean
    };
    combined.chars().take(190).collect()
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
                if !inner.starts_with("Ref") && !inner.starts_with("Cite") && !inner.starts_with("cn") {
                    out.push_str(last);
                }
            }
            continue;
        }
        if c == '[' || c == ']' || c == '\'' || c == '*' || c == '|' || c == '#' {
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
            .join(".cache/steam-rust/launch_hints_v2")
            .join(format!("{appid}.tsv")),
    )
}

fn read_cached_suggestions(appid: u32) -> Option<(Vec<LaunchSuggestion>, Option<String>)> {
    let path = cache_path_for(appid)?;
    let meta = fs::metadata(&path).ok()?;
    let age = SystemTime::now().duration_since(meta.modified().ok()?).ok()?;
    if age > Duration::from_secs(7 * 86400) {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let mut out = Vec::new();
    let mut engine = None;
    for line in raw.lines() {
        if let Some(eng) = line.strip_prefix("#ENGINE\t") {
            if !eng.trim().is_empty() {
                engine = Some(eng.trim().to_string());
            }
            continue;
        }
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
    Some((out, engine))
}

fn write_cached_suggestions(appid: u32, items: &[LaunchSuggestion], engine: Option<&str>) {
    let Some(path) = cache_path_for(appid) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut buf = String::new();
    if let Some(eng) = engine {
        buf.push_str(&format!("#ENGINE\t{}\n", eng.replace(['\t', '\n', '\r'], " ")));
    }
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
