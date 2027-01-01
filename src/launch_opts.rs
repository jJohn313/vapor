use std::collections::{HashMap, HashSet};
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

/// Mutual-exclusion domain: options in the same group contradict each other and are presented
/// as a single multi-choice (radio) step inside Guided Setup and auto-resolved on Tier 2 clicks.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ExclusiveGroup {
    GraphicsApi,
    WindowMode,
    DisplayBackend,
    HdrMode,
    SyncPrimitive,
    FrameLimiter,
}

impl ExclusiveGroup {
    pub fn title(self) -> &'static str {
        match self {
            Self::GraphicsApi => "Graphics API / Renderer",
            Self::WindowMode => "Display & Window Mode",
            Self::DisplayBackend => "Display & Compositor Path",
            Self::HdrMode => "HDR Output Path",
            Self::SyncPrimitive => "Wine / Proton Synchronization",
            Self::FrameLimiter => "Frame Rate Limiter",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::GraphicsApi => {
                "Only one rendering backend should be forced at a time. Pick Default unless you want a specific API's stability, HDR, or performance characteristics."
            }
            Self::WindowMode => {
                "Choose a single startup window presentation mode (or leave on the game's in-game setting)."
            }
            Self::DisplayBackend => {
                "Step 1: Choose how frames reach your desktop compositor first — every HDR, overlay, and resolution option below automatically adapts to this choice."
            }
            Self::HdrMode => {
                "Matched to your chosen Display Path so you never mix incompatible HDR layers (e.g. legacy ENABLE_HDR_WSI with native Wayland HDR)."
            }
            Self::SyncPrimitive => {
                "Only disable Esync/Fsync if you hit deadlocks or crashes; otherwise keep the default kernel sync."
            }
            Self::FrameLimiter => {
                "Pick one frame-pacing limiter so multiple cap layers don't fight each other."
            }
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::GraphicsApi => "RENDERER CHOICE",
            Self::WindowMode => "WINDOW MODE",
            Self::DisplayBackend => "STEP 1 · DISPLAY PATH",
            Self::HdrMode => "STEP 2 · HDR PATH",
            Self::SyncPrimitive => "SYNC MODE",
            Self::FrameLimiter => "FPS LIMITER",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::GraphicsApi => "graphics_api",
            Self::WindowMode => "window_mode",
            Self::DisplayBackend => "display_backend",
            Self::HdrMode => "hdr_mode",
            Self::SyncPrimitive => "sync_primitive",
            Self::FrameLimiter => "frame_limiter",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "graphics_api" => Some(Self::GraphicsApi),
            "window_mode" => Some(Self::WindowMode),
            "display_backend" => Some(Self::DisplayBackend),
            "hdr_mode" => Some(Self::HdrMode),
            "sync_primitive" => Some(Self::SyncPrimitive),
            "frame_limiter" => Some(Self::FrameLimiter),
            _ => None,
        }
    }
}

/// Priority & semantic classification for any discovered or curated launch option.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum SuggestionCategory {
    Fix,
    Recommended,
    Tweak,
    Troubleshoot,
}

impl SuggestionCategory {
    pub fn badge(self) -> &'static str {
        match self {
            Self::Fix => "FIX",
            Self::Recommended => "RECOMMENDED",
            Self::Tweak => "TWEAK",
            Self::Troubleshoot => "TROUBLESHOOT",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fix => "fix",
            Self::Recommended => "recommended",
            Self::Tweak => "tweak",
            Self::Troubleshoot => "troubleshoot",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "fix" => Self::Fix,
            "recommended" => Self::Recommended,
            "troubleshoot" => Self::Troubleshoot,
            _ => Self::Tweak,
        }
    }
}

/// Interactive focus mode for Guided Setup. Pivots step ordering, choice recommendations,
/// and explanations toward the user's goal WITHOUT auto-dumping opaque command packs
/// and WITHOUT hiding orthogonal useful options like HDR or mod fixes.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum GuideGoal {
    #[default]
    Balanced,
    FpsLatency,
    VisualQuality,
    LowPower,
    Troubleshoot,
}

impl GuideGoal {
    pub const ALL: &'static [GuideGoal] = &[
        GuideGoal::Balanced,
        GuideGoal::FpsLatency,
        GuideGoal::VisualQuality,
        GuideGoal::LowPower,
        GuideGoal::Troubleshoot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::FpsLatency => "Max FPS",
            Self::VisualQuality => "Visuals & HDR",
            Self::LowPower => "Low Power",
            Self::Troubleshoot => "Stability",
        }
    }

    pub fn short_hint(self) -> &'static str {
        match self {
            Self::Balanced => "Fixes first, hardware-matched defaults, clean QoL tweaks.",
            Self::FpsLatency => {
                "Pivots choices toward higher framerate & lower latency while keeping HDR and fixes available."
            }
            Self::VisualQuality => {
                "Pivots choices toward HDR, DX12/Vulkan features, and upscalers while keeping performance tools accessible."
            }
            Self::LowPower => {
                "Pivots toward frame caps, cooler thermals & battery efficiency without dropping HDR or fixes."
            }
            Self::Troubleshoot => {
                "Surfaces stability workarounds, fallback renderers, sync toggles, and debug logging."
            }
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
    pub when_to_use: String,
    pub tradeoff: Option<String>,
    pub exclusive_group: Option<ExclusiveGroup>,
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
    pub when_to_use: String,
    pub tradeoff: Option<String>,
    pub source: String,
    pub category: SuggestionCategory,
    pub exclusive_group: Option<ExclusiveGroup>,
    pub goal_affinities: Vec<GuideGoal>,
    pub customizable: bool,
}

/// Discriminated walkthrough step: either an independent option or a mutually exclusive choice card.
#[derive(Clone, Debug)]
pub enum WizardStep {
    Single(LaunchSuggestion),
    Choice {
        group: ExclusiveGroup,
        title: String,
        subtitle: String,
        options: Vec<LaunchSuggestion>,
        /// Index into `options` recommended for the currently active `GuideGoal` & hardware, or `None` for Keep Default.
        recommended_idx: Option<usize>,
        goal_reason: String,
    },
}

/// Structured PCGamingWiki technical capabilities extracted from infobox/API/Video templates.
#[derive(Clone, Debug, Default)]
pub struct PcgwCapabilities {
    pub engine: Option<String>,
    pub native_hdr: bool,
    pub supports_d3d11: Option<bool>,
    pub supports_d3d12: Option<bool>,
    pub supports_vulkan: Option<bool>,
    pub supports_opengl: Option<bool>,
    pub has_dlss: bool,
    pub has_ultrawide: bool,
}

/// Structured Valve Steam Deck Compatibility Report (`ajaxgetdeckappcompatibilityreport`).
/// Used BOTH to enrich Guided Setup advisories AND to make smarter default 0 MB Shim vs Full Steam routing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeckCompatReport {
    /// Valve `resolved_category`: 3 = Verified, 2 = Playable, 1 = Unsupported, 0 = Unknown.
    pub category: u8,
    pub requires_launcher: bool,
    pub requires_online: bool,
    pub has_anticheat_issue: bool,
    pub needs_manual_gfx: bool,
    pub small_text: bool,
    /// Valve's recommended Proton/runtime identifier (e.g. `"proton-experimental"`, `"proton-9.0-4"`, `"native"`).
    pub recommended_runtime: Option<String>,
}

impl DeckCompatReport {
    pub fn badge(&self) -> Option<&'static str> {
        match self.category {
            3 => Some("Deck: Verified"),
            2 => Some("Deck: Playable"),
            1 => Some("Deck: Unsupported"),
            _ => None,
        }
    }

    /// Returns a hard blocker reason when an offline 0 MB Goldberg shim cannot run this game
    /// (online-only singleplayer DRM, mandatory publisher launcher, or required external account).
    pub fn shim_block_reason(&self) -> Option<&'static str> {
        if self.requires_online {
            Some("Online Account / Always-Online DRM (Valve Deck Report)")
        } else if self.requires_launcher {
            Some("Third-Party Launcher Required (Valve Deck Report)")
        } else {
            None
        }
    }
}

/// Per-game best Proton runtime recommendation (to avoid broken cutscenes / codec issues or version regressions).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtonRecommendation {
    pub preferred_runtime: String,
    pub reason: String,
    pub needs_ge_codecs: bool,
}

/// Result of live per-game launch discovery across local files, `umu-protonfixes`, Lutris,
/// PCGamingWiki, Valve Steam Deck Compatibility, ProtonDB & RenoDX HDR.
#[derive(Clone, Debug, Default)]
pub struct GameLaunchIntel {
    pub suggestions: Vec<LaunchSuggestion>,
    pub protondb_tier: Option<String>,
    pub deck_compat: Option<DeckCompatReport>,
    pub renodx_hdr: Option<String>,
    pub detected_engine: Option<String>,
    pub detected_middleware: Vec<String>,
    pub detected_mod_loaders: Vec<String>,
    pub advisories: Vec<String>,
    pub native_hdr_confirmed: bool,
    pub recommended_proton: Option<ProtonRecommendation>,
    pub classification: Option<crate::launch_classifier::LaunchClassification>,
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

/// Dynamically detected local hardware, desktop session, installed Vulkan layers, and Linux gaming wrappers.
/// Designed to work generally across any Linux desktop (Hyprland, Sway/wlroots, KDE, GNOME, X11, handhelds, laptops).
#[derive(Clone, Debug)]
pub struct SystemLaunchProfile {
    pub monitor_w: u32,
    pub monitor_h: u32,
    pub refresh_hz: u32,
    pub hdr_capable: bool,
    pub vrr_capable: bool,
    pub is_wayland: bool,
    pub is_hybrid_gpu: bool,
    pub is_battery_device: bool,
    pub gpu_vendor: String,
    pub has_gamescope: bool,
    pub has_gamemode: bool,
    pub has_mangohud: bool,
    pub has_obs_vkcapture: bool,
    pub has_prime_run: bool,
    pub has_strangle: bool,
    pub has_taskset: bool,
    /// Intel hybrid CPU Performance-Core mask from `/sys/devices/cpu_core/cpus` (e.g. `"0-15"` on i7-14700K).
    pub pcore_mask: Option<String>,
    pub vulkan_layers: Vec<DiscoveredVulkanLayer>,
    pub monitor_scale: f32,
    pub has_lsfg_vk: bool,
    pub lossless_dll_path: Option<PathBuf>,
}

impl SystemLaunchProfile {
    pub fn detect() -> Self {
        let (monitor_w, monitor_h, refresh_hz, hdr_capable, vrr_capable, monitor_scale) =
            detect_primary_monitor_with_scale();
        let (gpu_vendor, is_hybrid_gpu) = detect_gpu_profile();
        let is_wayland = detect_is_wayland();
        let is_battery_device = detect_is_battery_device();
        let has_gamescope = cmd_exists("gamescope");
        let has_gamemode = cmd_exists("gamemoderun");
        let has_mangohud = cmd_exists("mangohud");
        let has_obs_vkcapture = cmd_exists("obs-gamecapture");
        let has_prime_run = cmd_exists("prime-run");
        let has_strangle = cmd_exists("strangle");
        let has_taskset = cmd_exists("taskset");
        let pcore_mask = detect_hybrid_pcore_mask();
        let vulkan_layers = discover_vulkan_layers();
        let (has_lsfg_vk, lossless_dll_path) = crate::launch_classifier::detect_lsfg_vk_and_dll();

        Self {
            monitor_w,
            monitor_h,
            refresh_hz,
            hdr_capable,
            vrr_capable,
            is_wayland,
            is_hybrid_gpu,
            is_battery_device,
            gpu_vendor,
            has_gamescope,
            has_gamemode,
            has_mangohud,
            has_obs_vkcapture,
            has_prime_run,
            has_strangle,
            has_taskset,
            pcore_mask,
            vulkan_layers,
            monitor_scale,
            has_lsfg_vk,
            lossless_dll_path,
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
        let session = if self.is_wayland { "Wayland" } else { "X11" };
        let mut rig_tags = format!(
            "{}×{} @ {} Hz · {} · {}",
            self.monitor_w, self.monitor_h, self.refresh_hz, self.gpu_vendor, session
        );
        if self.hdr_capable {
            rig_tags.push_str(" · HDR");
        }
        if self.is_battery_device {
            rig_tags.push_str(" · Portable");
        }
        format!("{rig_tags} · {tools_str}")
    }

    /// Build optional system utility suggestions dynamically from detected hardware,
    /// desktop session (Wayland vs X11), runtime target (Native Linux vs Proton),
    /// installed CLI wrappers, and ALL Vulkan overlay/post-process layer manifests on the system.
    /// Pivots ordering & recommended highlights for `goal` without dropping useful options like HDR.
    pub fn optional_utilities(&self, is_native_linux: bool, goal: GuideGoal) -> Vec<LaunchSuggestion> {
        let mut out = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();

        if self.has_gamescope {
            let target_hz = if goal == GuideGoal::LowPower && self.refresh_hz > 60 {
                60
            } else {
                self.refresh_hz
            };
            let mut gs = format!(
                "gamescope -W {} -H {} -r {} --fullscreen",
                self.monitor_w, self.monitor_h, target_hz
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
                label: format!("Gamescope ({}×{}@{}Hz)", self.monitor_w, self.monitor_h, target_hz),
                kind: TokenKind::Wrapper,
                default_token: gs,
                description: "Micro-compositor for clean fullscreen scaling, integer/FSR upscaling, frame-rate capping, and HDR/VRR passthrough.".into(),
                when_to_use: match goal {
                    GuideGoal::LowPower => "Great for capping refresh rate (-r 40 or -r 60) and rendering at a lower internal resolution (-w/-h -F fsr) to cut GPU power draw.".into(),
                    GuideGoal::VisualQuality => "Reliable HDR10 passthrough (--hdr-enabled) and clean fullscreen resolution scaling without desktop flicker.".into(),
                    GuideGoal::FpsLatency => "Isolates fullscreen games from desktop window rules and supports --immediate-flips for minimal tearing latency.".into(),
                    _ => "Use when a game misbehaves in fullscreen, needs custom stretched/scaled resolutions, or needs clean HDR/VRR passthrough.".into(),
                },
                tradeoff: Some("Runs its own nested compositor; usually not combined with PROTON_ENABLE_WAYLAND=1.".into()),
                source: "Detected Binary".into(),
                category: if matches!(goal, GuideGoal::VisualQuality | GuideGoal::LowPower) {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: Some(ExclusiveGroup::DisplayBackend),
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::LowPower, GuideGoal::FpsLatency],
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
                description: "Requests the CPU performance governor, higher I/O priority, and inhibits screensaver while the game runs.".into(),
                when_to_use: "Useful on CPU-bound titles or systems using powersave/schedutil governors to tighten 1% low frametimes.".into(),
                tradeoff: Some("Increases CPU clock speeds and idle power draw on laptops/handhelds.".into()),
                source: "Detected Binary".into(),
                category: if goal == GuideGoal::FpsLatency {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: false,
            });
        }

        if self.has_mangohud {
            seen_ids.insert("wrap:mangohud".into());
            seen_ids.insert("env:MANGOHUD".into());
            out.push(LaunchSuggestion {
                id: "wrap:mangohud".into(),
                label: "MangoHud Overlay".into(),
                kind: TokenKind::Wrapper,
                default_token: "mangohud".into(),
                description: "Lightweight Vulkan/OpenGL HUD showing real-time FPS, frametime graph, CPU/GPU load, power draw, and VRAM.".into(),
                when_to_use: "Enable to verify frame pacing, wattage/thermals, or benchmark launch tweaks.".into(),
                tradeoff: Some("Negligible overhead (<1%), though disabling overlays can help isolate rare crashes.".into()),
                source: "Detected Binary".into(),
                category: if matches!(goal, GuideGoal::FpsLatency | GuideGoal::LowPower | GuideGoal::Troubleshoot) {
                    SuggestionCategory::Tweak
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::LowPower, GuideGoal::Troubleshoot],
                customizable: false,
            });
        }

        if !is_native_linux && seen_ids.insert("env:DXVK_FRAME_RATE".into()) {
            let cap = if goal == GuideGoal::LowPower {
                if self.is_battery_device { 45 } else { 60 }
            } else {
                self.refresh_hz.min(120)
            };
            out.push(LaunchSuggestion {
                id: "env:DXVK_FRAME_RATE".into(),
                label: format!("DXVK Frame Rate Cap ({cap} FPS)"),
                kind: TokenKind::EnvVar,
                default_token: format!("DXVK_FRAME_RATE={cap}"),
                description: "Caps DirectX 9/10/11 frame rate inside DXVK with ultra-consistent frame pacing.".into(),
                when_to_use: "Ideal for cutting GPU wattage, fan noise, and coil whine, or fixing physics bugs in older games above 60 FPS.".into(),
                tradeoff: Some("Applies to DXVK (DX9–11) titles; for DX12 titles use Gamescope -r or MangoHud fps_limit instead.".into()),
                source: "DXVK Feature".into(),
                category: if goal == GuideGoal::LowPower {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: Some(ExclusiveGroup::FrameLimiter),
                goal_affinities: vec![GuideGoal::LowPower],
                customizable: true,
            });
        }

        if self.has_strangle && seen_ids.insert("wrap:strangle".into()) {
            let cap = if goal == GuideGoal::LowPower { 60 } else { self.refresh_hz };
            out.push(LaunchSuggestion {
                id: "wrap:strangle".into(),
                label: format!("libstrangle FPS Cap ({cap})"),
                kind: TokenKind::Wrapper,
                default_token: format!("strangle {cap}"),
                description: "External OpenGL/Vulkan frame rate limiter via libstrangle.".into(),
                when_to_use: "Works on both native Linux and Proton Vulkan/OpenGL games when no in-game FPS limiter exists.".into(),
                tradeoff: Some("Can add slightly more latency than an in-game limiter or Gamescope pacing.".into()),
                source: "Detected Binary".into(),
                category: if goal == GuideGoal::LowPower {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: Some(ExclusiveGroup::FrameLimiter),
                goal_affinities: vec![GuideGoal::LowPower],
                customizable: true,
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
                description: "Captures Vulkan/OpenGL frames directly into OBS Studio with minimal compositor overhead.".into(),
                when_to_use: "Enable only when recording or streaming this title in OBS Studio.".into(),
                tradeoff: Some("Unnecessary overhead when not recording.".into()),
                source: "Detected Binary".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: None,
                goal_affinities: vec![],
                customizable: false,
            });
        }

        if self.has_prime_run && (self.is_hybrid_gpu || self.gpu_vendor == "NVIDIA") {
            seen_ids.insert("wrap:prime-run".into());
            out.push(LaunchSuggestion {
                id: "wrap:prime-run".into(),
                label: "PRIME Discrete GPU Offload".into(),
                kind: TokenKind::Wrapper,
                default_token: "prime-run".into(),
                description: "Routes rendering onto the discrete NVIDIA GPU on hybrid iGPU + dGPU systems.".into(),
                when_to_use: "Use on hybrid laptops if the game accidentally launches on the integrated GPU.".into(),
                tradeoff: Some("Wakes the discrete GPU and significantly increases battery drain.".into()),
                source: "Hybrid GPU".into(),
                category: if self.is_hybrid_gpu && goal != GuideGoal::LowPower {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                customizable: false,
            });
        } else if self.is_hybrid_gpu && self.gpu_vendor != "NVIDIA" && seen_ids.insert("env:DRI_PRIME".into()) {
            out.push(LaunchSuggestion {
                id: "env:DRI_PRIME".into(),
                label: "DRI_PRIME Discrete GPU Offload".into(),
                kind: TokenKind::EnvVar,
                default_token: "DRI_PRIME=1".into(),
                description: "Selects the secondary discrete AMD/Intel GPU on Mesa hybrid-graphics systems.".into(),
                when_to_use: "Use on hybrid laptops if the game defaults to the lower-power integrated GPU.".into(),
                tradeoff: Some("Increases battery consumption compared to integrated graphics.".into()),
                source: "Hybrid GPU".into(),
                category: if goal != GuideGoal::LowPower {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                customizable: false,
            });
        }

        // Auto-discovered Vulkan layers from `/usr/share/vulkan/*_layer.d/*.json` & `~/.local/share/vulkan/...`
        for layer in &self.vulkan_layers {
            // Skip Wayland HDR WSI on X11 sessions
            if layer.env_key == "ENABLE_HDR_WSI" && !self.is_wayland {
                continue;
            }
            let id = format!("env:{}", layer.env_key);
            if !seen_ids.insert(id.clone()) {
                continue;
            }
            let doc = lookup_token_doc(TokenKind::EnvVar, &format!("{}={}", layer.env_key, layer.env_val));
            out.push(LaunchSuggestion {
                id,
                label: layer.label.clone(),
                kind: TokenKind::EnvVar,
                default_token: format!("{}={}", layer.env_key, layer.env_val),
                description: if doc.is_known {
                    doc.summary.clone()
                } else {
                    layer.description.clone()
                },
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                source: "Vulkan Layer".into(),
                category: doc.category,
                exclusive_group: doc.exclusive_group,
                goal_affinities: doc.goal_affinities,
                customizable: false,
            });
        }

        if !is_native_linux && self.hdr_capable && seen_ids.insert("env:DXVK_HDR".into()) {
            let doc = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
            out.push(LaunchSuggestion {
                id: "env:DXVK_HDR".into(),
                label: "HDR Output (DXVK_HDR=1)".into(),
                kind: TokenKind::EnvVar,
                default_token: "DXVK_HDR=1".into(),
                description: doc.summary,
                when_to_use: "Enable when the game supports native HDR (or you installed ReShade + RenoDX) on your HDR display.".into(),
                tradeoff: doc.tradeoff,
                source: "Detected Display".into(),
                category: if goal == GuideGoal::VisualQuality {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality],
                customizable: false,
            });
        }

        if self.is_wayland && self.hdr_capable && seen_ids.insert("env:ENABLE_HDR_WSI".into()) {
            out.push(LaunchSuggestion {
                id: "env:ENABLE_HDR_WSI".into(),
                label: "Wayland HDR WSI Layer".into(),
                kind: TokenKind::EnvVar,
                default_token: "ENABLE_HDR_WSI=1".into(),
                description: "Enables the Vulkan Wayland HDR WSI layer required for HDR10 output on Wayland compositors.".into(),
                when_to_use: "Pair with DXVK_HDR=1 and PROTON_ENABLE_WAYLAND=1 (or Gamescope --hdr-enabled) on HDR monitors.".into(),
                tradeoff: Some("Only active on Wayland compositors with HDR color management enabled.".into()),
                source: "Detected Display".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::Balanced],
                customizable: false,
            });
        }

        if !is_native_linux && self.gpu_vendor == "NVIDIA" && seen_ids.insert("env:PROTON_ENABLE_NVAPI".into()) {
            out.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_NVAPI".into(),
                label: "NVIDIA NVAPI / DLSS / Reflex".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_NVAPI=1".into(),
                description: "Exposes NVIDIA NVAPI to Proton games so DLSS, NVIDIA Reflex, and PhysX unlock in-game.".into(),
                when_to_use: "Recommended on NVIDIA GPUs for DLSS upscaling (Visuals/FPS) and Reflex low latency (Max FPS).".into(),
                tradeoff: Some("Rare older games crash if NVAPI is spoofed; toggle off if a title fails to boot.".into()),
                source: "Detected NVIDIA GPU".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: false,
            });
        }

        if !is_native_linux && self.gpu_vendor == "NVIDIA" && seen_ids.insert("env:PROTON_ENABLE_NGX_UPDATER".into()) {
            out.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_NGX_UPDATER".into(),
                label: "Auto-Update DLSS DLLs (NGX)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_NGX_UPDATER=1".into(),
                description: "Lets Proton pull newer NVIDIA NGX/DLSS runtime binaries for sharper upscaling and cleaner motion.".into(),
                when_to_use: "Great for DLSS games in Visuals & HDR or Max FPS mode to get newer DLSS presets automatically.".into(),
                tradeoff: Some("Requires Proton Experimental / GE-Proton and an active internet connection on first update.".into()),
                source: "Detected NVIDIA GPU".into(),
                category: if goal == GuideGoal::VisualQuality {
                    SuggestionCategory::Recommended
                } else {
                    SuggestionCategory::Tweak
                },
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency],
                customizable: false,
            });
        }

        if !is_native_linux && self.gpu_vendor == "NVIDIA" && seen_ids.insert("env:PROTON_DLSS_UPGRADE".into()) {
            out.push(LaunchSuggestion {
                id: "env:PROTON_DLSS_UPGRADE".into(),
                label: "Cutting-Edge DLSS 4 Upgrade (Proton)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_DLSS_UPGRADE=1".into(),
                description: "Auto-downloads and injects the newest NVIDIA DLSS 4 Transformer DLLs at launch (validated against your selected Proton build before launch).".into(),
                when_to_use: "Use on RTX GPUs with GE-Proton / Proton-CachyOS for sharper DLSS image quality; Vapor strips it automatically if an older Proton doesn't support it.".into(),
                tradeoff: Some("Requires GE-Proton / Proton-CachyOS (or newer Proton with DLSS upgrade support); avoid in strict anti-cheat multiplayer.".into()),
                source: "Detected NVIDIA GPU".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency],
                customizable: false,
            });
        }

        if !is_native_linux && self.gpu_vendor == "NVIDIA" && seen_ids.insert("env:DXVK_NVAPI_DRS_SETTINGS".into()) {
            out.push(LaunchSuggestion {
                id: "env:DXVK_NVAPI_DRS_SETTINGS".into(),
                label: "NVIDIA DLSS Latest Preset (DRS)".into(),
                kind: TokenKind::EnvVar,
                default_token: "DXVK_NVAPI_DRS_SETTINGS=\"NGX_DLSS_SR_OVERRIDE=on,NGX_DLSS_RR_OVERRIDE=on,NGX_DLSS_FG_OVERRIDE=on,NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION=render_preset_latest\"".into(),
                description: "Forces NVIDIA's latest DLSS Super Resolution, Ray Reconstruction & Frame Gen Transformer preset via dxvk-nvapi.".into(),
                when_to_use: "Pair with PROTON_ENABLE_NVAPI=1 on NVIDIA driver 570+ for cutting-edge DLSS Transformer presets.".into(),
                tradeoff: Some("Requires NVIDIA 570+ driver and modern dxvk-nvapi; toggle off if a title crashes on startup.".into()),
                source: "Detected NVIDIA GPU".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality],
                customizable: true,
            });
        }

        if self.gpu_vendor == "AMD" && seen_ids.insert("env:RADV_PERFTEST".into()) {
            out.push(LaunchSuggestion {
                id: "env:RADV_PERFTEST".into(),
                label: "RADV Graphics Pipeline Library".into(),
                kind: TokenKind::EnvVar,
                default_token: "RADV_PERFTEST=gpl".into(),
                description: "Enables RADV Graphics Pipeline Library (GPL) shader compilation on Mesa AMD GPUs.".into(),
                when_to_use: "Reduces DXVK shader-compilation micro-stutter on older Mesa/RADV releases.".into(),
                tradeoff: Some("Already enabled by default on newer Mesa versions; harmless if redundant.".into()),
                source: "Detected AMD GPU".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::FpsLatency],
                customizable: true,
            });
        }

        if !is_native_linux
            && self.gpu_vendor == "NVIDIA"
            && std::env::var("__GL_SHADER_DISK_CACHE_SKIP_CLEANUP").as_deref() != Ok("1")
            && seen_ids.insert("env:__GL_SHADER_DISK_CACHE_SKIP_CLEANUP".into())
        {
            out.push(LaunchSuggestion {
                id: "env:__GL_SHADER_DISK_CACHE_SKIP_CLEANUP".into(),
                label: "Keep NVIDIA Shader Cache Unlimited".into(),
                kind: TokenKind::EnvVar,
                default_token: "__GL_SHADER_DISK_CACHE_SKIP_CLEANUP=1".into(),
                description: "Prevents NVIDIA's default 1 GB shader cache cap from evicting compiled pipelines across UE5/DX12 games.".into(),
                when_to_use: "Recommended on NVIDIA GPUs when not already configured globally in ~/.config/environment.d/.".into(),
                tradeoff: Some("Shader cache folder can grow to several GB across many games.".into()),
                source: "Detected NVIDIA GPU".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::Balanced, GuideGoal::FpsLatency],
                customizable: false,
            });
        }

        if let Some(ref mask) = self.pcore_mask {
            if self.has_taskset && seen_ids.insert("wrap:taskset".into()) {
                out.push(LaunchSuggestion {
                    id: "wrap:taskset".into(),
                    label: format!("Pin to Performance Cores (taskset -c {mask})"),
                    kind: TokenKind::Wrapper,
                    default_token: format!("taskset -c {mask}"),
                    description: format!(
                        "Pins game & VKD3D/Proton threads to high-clock Performance Cores ({mask}) on hybrid Intel CPUs so Linux EEVDF doesn't schedule render threads onto slower E-cores."
                    ),
                    when_to_use: "Recommended on 12th/13th/14th-gen hybrid Intel CPUs for UE5 / DX12 titles to cut traversal stutter and improve 1% lows.".into(),
                    tradeoff: Some("Limits background shader compilation to P-cores only; toggle off if a title scales better across all E-cores.".into()),
                    source: "Hybrid Intel CPU".into(),
                    category: SuggestionCategory::Recommended,
                    exclusive_group: None,
                    goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::Balanced],
                    customizable: true,
                });
            }
        }

        if self.is_wayland {
            if !is_native_linux && seen_ids.insert("env:PROTON_ENABLE_WAYLAND".into()) {
                out.push(LaunchSuggestion {
                    id: "env:PROTON_ENABLE_WAYLAND".into(),
                    label: "Proton Native Wayland Driver".into(),
                    kind: TokenKind::EnvVar,
                    default_token: "PROTON_ENABLE_WAYLAND=1".into(),
                    description: "Runs Wine/Proton natively on Wayland instead of XWayland (lower input latency, fractional scaling, native HDR).".into(),
                    when_to_use: "Use on Proton 10 / GE-Proton when you want direct Wayland HDR or lower input latency without Gamescope.".into(),
                    tradeoff: Some("Not combined with Gamescope; Steam Overlay or mouse capture may misbehave in a few older titles.".into()),
                    source: "Wayland Session".into(),
                    category: SuggestionCategory::Tweak,
                    exclusive_group: Some(ExclusiveGroup::DisplayBackend),
                    goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                    customizable: false,
                });
            } else if is_native_linux && seen_ids.insert("env:SDL_VIDEODRIVER".into()) {
                out.push(LaunchSuggestion {
                    id: "env:SDL_VIDEODRIVER".into(),
                    label: "Native SDL Wayland Backend".into(),
                    kind: TokenKind::EnvVar,
                    default_token: "SDL_VIDEODRIVER=wayland".into(),
                    description: "Tells SDL2/SDL3 native Linux games to talk directly to Wayland instead of XWayland.".into(),
                    when_to_use: "Gives crisp HiDPI/fractional scaling and lower latency on native Linux games.".into(),
                    tradeoff: Some("Some older SDL2 builds lack Wayland support and may fail to open a window; toggle off if so.".into()),
                    source: "Wayland Session".into(),
                    category: SuggestionCategory::Tweak,
                    exclusive_group: Some(ExclusiveGroup::DisplayBackend),
                    goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                    customizable: false,
                });
            }
        }

        if !is_native_linux && goal == GuideGoal::Troubleshoot && seen_ids.insert("env:PROTON_LOG".into()) {
            out.push(LaunchSuggestion {
                id: "env:PROTON_LOG".into(),
                label: "Proton Diagnostic Log".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_LOG=1".into(),
                description: "Writes a full Wine/Proton/DXVK diagnostic log to ~/steam-<appid>.log for crash debugging.".into(),
                when_to_use: "Enable temporarily when a game crashes on launch or hangs, then inspect ~/steam-<appid>.log.".into(),
                tradeoff: Some("Generates large log files and slight disk I/O — turn off once debugging is finished.".into()),
                source: "Stability Guide".into(),
                category: SuggestionCategory::Troubleshoot,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::Troubleshoot],
                customizable: false,
            });
        }

        // Sort utilities by relevance to the active GuideGoal while preserving every option
        out.sort_by_key(|u| {
            let aligned = if u.goal_affinities.contains(&goal) { 0 } else { 1 };
            let cat_rank = match (goal, u.category) {
                (GuideGoal::Troubleshoot, SuggestionCategory::Troubleshoot) => 1,
                (_, SuggestionCategory::Fix) => 0,
                (_, SuggestionCategory::Recommended) => 1,
                (_, SuggestionCategory::Tweak) => 2,
                (_, SuggestionCategory::Troubleshoot) => 3,
            };
            (aligned, cat_rank)
        });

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

fn split_json_top_level_commas(body: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut in_str = false;
    let mut esc = false;
    let mut start = 0usize;
    for (i, b) in body.bytes().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b',' {
            parts.push(&body[start..i]);
            start = i + 1;
        }
    }
    if start <= body.len() {
        parts.push(&body[start..]);
    }
    parts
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
    crate::steam::has_cli_on_path(bin)
}

fn detect_is_wayland() -> bool {
    if std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty()) {
        return true;
    }
    std::env::var("XDG_SESSION_TYPE")
        .map(|v| v.eq_ignore_ascii_case("wayland"))
        .unwrap_or(false)
}

fn detect_is_battery_device() -> bool {
    let Ok(rd) = fs::read_dir("/sys/class/power_supply") else {
        return false;
    };
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_uppercase();
        if name.starts_with("BAT") {
            return true;
        }
    }
    false
}

/// Detect primary GPU vendor and whether multiple distinct GPUs (hybrid laptop/desktop) are present.
fn detect_gpu_profile() -> (String, bool) {
    let mut vendors: HashSet<String> = HashSet::new();
    let mut has_nvidia = false;
    let mut has_amd = false;
    let mut has_intel = false;

    if let Ok(rd) = fs::read_dir("/sys/class/drm") {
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
                    has_nvidia = true;
                    vendors.insert("NVIDIA".into());
                } else if v == "0x1002" {
                    has_amd = true;
                    vendors.insert("AMD".into());
                } else if v == "0x8086" {
                    has_intel = true;
                    vendors.insert("Intel".into());
                }
            }
        }
    }
    let primary = if has_nvidia {
        "NVIDIA".into()
    } else if has_amd {
        "AMD".into()
    } else if has_intel {
        "Intel".into()
    } else {
        "GPU".into()
    };
    (primary, vendors.len() >= 2)
}

/// General-purpose Linux display discovery across Hyprland, wlroots (`wlr-randr`), KDE (`kscreen-doctor`), and X11 (`xrandr`).
/// Parse `hyprctl monitors -j` selecting the focused (or highest-refresh real) monitor,
/// ignoring virtual `HEADLESS-*` outputs, and reading the true `"vrr"` boolean instead of guessing.
pub fn parse_hyprland_monitors_with_scale(json: &str) -> Option<(u32, u32, u32, bool, bool, f32)> {
    parse_hyprland_monitors_inner(json, true)
}

pub fn parse_hyprland_monitor_scale_from_json(json: &str) -> Option<f32> {
    parse_hyprland_monitors_inner(json, false).map(|(_, _, _, _, _, s)| s)
}

fn parse_hyprland_monitors_inner(
    json: &str,
    require_dims: bool,
) -> Option<(u32, u32, u32, bool, bool, f32)> {
    // Split top-level monitor objects `{ ... }` in `hyprctl monitors -j`
    let mut best: Option<(bool, u32, u32, u32, bool, bool, f32)> = None; // (focused, hz, w, h, hdr, vrr, scale)
    let bytes = json.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    let mut obj_start: Option<usize> = None;

    for (i, &b) in bytes.iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start.take() {
                        let obj = &json[start..=i];
                        // Skip virtual / disabled monitors (e.g. HEADLESS-REC)
                        let name = extract_json_str_simple(obj, "\"name\":\"")
                            .or_else(|| extract_json_str_simple(obj, "\"name\": \""))
                            .unwrap_or_default();
                        if name.to_uppercase().starts_with("HEADLESS")
                            || obj.contains("\"disabled\": true")
                            || obj.contains("\"disabled\":true")
                        {
                            continue;
                        }
                        let w = extract_json_num(obj, "\"width\":").unwrap_or(0.0) as u32;
                        let h = extract_json_num(obj, "\"height\":").unwrap_or(0.0) as u32;
                        if require_dims && (w < 640 || h < 480) {
                            continue;
                        }
                        let hz = extract_json_num(obj, "\"refreshRate\":")
                            .unwrap_or(60.0)
                            .round() as u32;
                        let focused =
                            obj.contains("\"focused\": true") || obj.contains("\"focused\":true");
                        let vrr = obj.contains("\"vrr\": true") || obj.contains("\"vrr\":true");
                        let hdr = {
                            let fmt = extract_json_str_simple(obj, "\"currentFormat\":\"")
                                .or_else(|| extract_json_str_simple(obj, "\"currentFormat\": \""))
                                .unwrap_or_default();
                            let cm = extract_json_str_simple(obj, "\"colorManagementPreset\":\"")
                                .or_else(|| {
                                    extract_json_str_simple(obj, "\"colorManagementPreset\": \"")
                                })
                                .unwrap_or_default()
                                .to_ascii_lowercase();
                            fmt.contains("2101010")
                                || fmt.to_ascii_lowercase().contains("10bit")
                                || cm.contains("hdr")
                                || obj.contains("\"hdr\": true")
                                || obj.contains("\"hdr\":true")
                        };
                        let scale = extract_json_num(obj, "\"scale\":")
                            .map(|s| s as f32)
                            .filter(|&s| s > 0.1)
                            .unwrap_or(1.0);
                        let replace = match best {
                            None => true,
                            Some((b_foc, b_hz, _, _, _, _, _)) => {
                                (focused && !b_foc) || (focused == b_foc && hz > b_hz)
                            }
                        };
                        if replace {
                            best = Some((focused, hz.max(60), w, h, hdr, vrr, scale));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    best.map(|(_, hz, w, h, hdr, vrr, scale)| (w, h, hz, hdr, vrr, scale))
}

pub fn parse_hyprland_monitors_json(json: &str) -> Option<(u32, u32, u32, bool, bool)> {
    parse_hyprland_monitors_with_scale(json).map(|(w, h, hz, hdr, vrr, _)| (w, h, hz, hdr, vrr))
}

/// Detect Intel hybrid CPU P-core CPU list from Linux sysfs (`/sys/devices/cpu_core/cpus`).
fn detect_hybrid_pcore_mask() -> Option<String> {
    if !Path::new("/sys/devices/cpu_atom/cpus").is_file() {
        return None;
    }
    let raw = fs::read_to_string("/sys/devices/cpu_core/cpus").ok()?;
    let trimmed = raw.trim();
    if !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit() || matches!(c, '-' | ',')) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

fn detect_primary_monitor_with_scale() -> (u32, u32, u32, bool, bool, f32) {
    // 1. Hyprland (single IPC call yields geometry, refresh rate, HDR, VRR, and fractional scale)
    if let Ok(out) = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let json = String::from_utf8_lossy(&out.stdout);
            if let Some(res) = parse_hyprland_monitors_with_scale(&json) {
                return res;
            }
        }
    }

    // 2. wlroots compositors (Sway, Niri, River, Labwc, Wayfire) via `wlr-randr`
    if let Ok(out) = Command::new("wlr-randr")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some((w, h, hz, hdr, vrr)) = parse_wlr_randr_output(&txt) {
                let scale = txt
                    .lines()
                    .find_map(|line| {
                        line.trim()
                            .strip_prefix("Scale:")
                            .and_then(|rest| rest.trim().parse::<f32>().ok())
                            .filter(|&v| v > 0.1)
                    })
                    .unwrap_or(1.0);
                return (w, h, hz, hdr, vrr, scale);
            }
        }
    }

    // 3. KDE Plasma via `kscreen-doctor -o`
    if let Ok(out) = Command::new("kscreen-doctor")
        .arg("-o")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some((w, h, hz, hdr, vrr)) = parse_kscreen_output(&txt) {
                return (w, h, hz, hdr, vrr, 1.0);
            }
        }
    }

    // 4. X11 / XWayland via `xrandr --current`
    if let Ok(out) = Command::new("xrandr")
        .arg("--current")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    {
        if out.status.success() {
            let txt = String::from_utf8_lossy(&out.stdout);
            if let Some((w, h, hz, hdr, vrr)) = parse_xrandr_output(&txt) {
                return (w, h, hz, hdr, vrr, 1.0);
            }
        }
    }

    (1920, 1080, 60, false, false, 1.0)
}

fn parse_wlr_randr_output(txt: &str) -> Option<(u32, u32, u32, bool, bool)> {
    let mut mode: Option<(u32, u32, u32)> = None;
    let mut vrr = false;
    let mut hdr = false;
    for line in txt.lines() {
        let t = line.trim();
        let low = t.to_lowercase();
        if low.contains("adaptive sync: enabled") {
            vrr = true;
        }
        if low.contains("hdr") && low.contains("enabled") {
            hdr = true;
        }
        if mode.is_none() && low.contains("(current)") {
            // e.g. `2560x1440 px, 165.000000 Hz (preferred, current)`
            if let Some((w, h)) = parse_wxh(t) {
                let hz = t
                    .split(',')
                    .nth(1)
                    .and_then(|p| p.trim().split_whitespace().next())
                    .and_then(|n| n.parse::<f32>().ok())
                    .map(|f| f.round() as u32)
                    .unwrap_or(60);
                mode = Some((w, h, hz.max(60)));
            }
        }
    }
    mode.map(|(w, h, hz)| (w, h, hz, hdr, vrr || hz >= 120))
}

fn parse_kscreen_output(txt: &str) -> Option<(u32, u32, u32, bool, bool)> {
    let mut mode: Option<(u32, u32, u32)> = None;
    let mut hdr = false;
    let mut vrr = false;
    for line in txt.lines() {
        let low = line.to_lowercase();
        if low.contains("hdr:") && low.contains("enabled") {
            hdr = true;
        }
        if low.contains("vrr:") && (low.contains("always") || low.contains("automatic")) {
            vrr = true;
        }
        if mode.is_none() {
            for tok in line.split_whitespace() {
                if tok.ends_with('*') || tok.contains("*!") {
                    let clean = tok.trim_end_matches(|c| c == '*' || c == '!');
                    if let Some((res_part, hz_part)) = clean.split_once('@') {
                        if let Some((w, h)) = parse_wxh(res_part) {
                            let hz = hz_part.parse::<f32>().ok().map(|f| f.round() as u32).unwrap_or(60);
                            mode = Some((w, h, hz.max(60)));
                            break;
                        }
                    }
                }
            }
        }
    }
    mode.map(|(w, h, hz)| (w, h, hz, hdr, vrr || hz >= 120))
}

fn parse_xrandr_output(txt: &str) -> Option<(u32, u32, u32, bool, bool)> {
    for line in txt.lines() {
        if !line.contains('*') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(res) = parts.next() else { continue };
        let Some((w, h)) = parse_wxh(res) else { continue };
        let hz = parts
            .find(|p| p.contains('*'))
            .and_then(|p| p.trim_end_matches(['*', '+']).parse::<f32>().ok())
            .map(|f| f.round() as u32)
            .unwrap_or(60);
        if w >= 640 && h >= 480 {
            return Some((w, h, hz.max(60), false, hz >= 120));
        }
    }
    None
}

fn parse_wxh(s: &str) -> Option<(u32, u32)> {
    let first = s.split_whitespace().next()?;
    let (ws, hs) = first.split_once('x')?;
    let w = ws.parse::<u32>().ok()?;
    let h = hs.parse::<u32>().ok()?;
    if w >= 640 && h >= 480 {
        Some((w, h))
    } else {
        None
    }
}

fn extract_json_num(s: &str, key: &str) -> Option<f32> {
    let pos = s.find(key)? + key.len();
    let rest = s[pos..].trim_start();
    let end = rest
        .find(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
        .unwrap_or(rest.len());
    rest[..end].parse::<f32>().ok()
}

/// Shell-aware splitter preserving double/single-quoted segments (e.g. `WINEDLLOVERRIDES="dinput8=n,b"`)
/// and backslash escapes outside single quotes.
fn split_shell_words(raw: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for c in raw.chars() {
        if escaped {
            cur.push(c);
            escaped = false;
            continue;
        }
        match quote {
            Some('\'') => {
                cur.push(c);
                if c == '\'' {
                    quote = None;
                }
            }
            Some('"') => {
                if c == '\\' {
                    cur.push(c);
                    escaped = true;
                } else {
                    cur.push(c);
                    if c == '"' {
                        quote = None;
                    }
                }
            }
            Some(q) => {
                cur.push(c);
                if c == q {
                    quote = None;
                }
            }
            None => {
                if c == '\\' {
                    cur.push(c);
                    escaped = true;
                } else if c == '"' || c == '\'' {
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

/// Curated documentation metadata for known Linux/Proton/GPU/engine launch options.
#[derive(Clone, Debug)]
struct TokenDoc {
    label: String,
    summary: String,
    when_to_use: String,
    tradeoff: Option<String>,
    category: SuggestionCategory,
    exclusive_group: Option<ExclusiveGroup>,
    goal_affinities: Vec<GuideGoal>,
    is_known: bool,
}

/// Infer mutual-exclusion group for any parsed or discovered token.
pub fn infer_exclusive_group(kind: TokenKind, id: &str, token: &str) -> Option<ExclusiveGroup> {
    let low_tok = token.to_lowercase();
    let head = low_tok.split_whitespace().next().unwrap_or(&low_tok);
    match kind {
        TokenKind::GameArg => {
            if matches!(
                head,
                "-dx11"
                    | "-d3d11"
                    | "-force-d3d11"
                    | "-dx12"
                    | "-d3d12"
                    | "-force-d3d12"
                    | "-vulkan"
                    | "--vulkan"
                    | "-force-vulkan"
                    | "-gl"
                    | "-opengl"
                    | "-force-glcore"
                    | "-force-opengl"
                    | "--rendering-driver"
            ) {
                Some(ExclusiveGroup::GraphicsApi)
            } else if matches!(
                head,
                "-fullscreen"
                    | "-windowed"
                    | "-noborder"
                    | "-borderless"
                    | "-popupwindow"
                    | "-window-mode"
            ) {
                Some(ExclusiveGroup::WindowMode)
            } else {
                None
            }
        }
        TokenKind::EnvVar => {
            let (key, val) = token
                .split_once('=')
                .unwrap_or((id.trim_start_matches("env:"), ""));
            let val_norm = val.trim().trim_matches('"').trim_matches('\'');
            // Explicit disable values (`=0`/`=false`) must not evict an active sibling toggle.
            if matches!(val_norm, "0" | "false" | "FALSE") {
                return None;
            }
            match key {
                "PROTON_USE_WINED3D" => Some(ExclusiveGroup::GraphicsApi),
                "PROTON_ENABLE_WAYLAND" | "SDL_VIDEODRIVER" => Some(ExclusiveGroup::DisplayBackend),
                // `PROTON_NO_FSYNC=1` and `PROTON_NO_ESYNC=1` can coexist (wineserver sync fallback).
                "PROTON_USE_NTSYNC" => Some(ExclusiveGroup::SyncPrimitive),
                "DXVK_HDR" | "PROTON_ENABLE_HDR" | "PROTON_FORCE_HDR" => {
                    Some(ExclusiveGroup::HdrMode)
                }
                "DXVK_FRAME_RATE" | "VKD3D_FRAME_RATE" => Some(ExclusiveGroup::FrameLimiter),
                "MANGOHUD_CONFIG" if low_tok.contains("fps_limit") => {
                    Some(ExclusiveGroup::FrameLimiter)
                }
                _ => None,
            }
        }
        TokenKind::Wrapper => {
            if head == "gamescope" {
                Some(ExclusiveGroup::DisplayBackend)
            } else if head == "strangle" {
                Some(ExclusiveGroup::FrameLimiter)
            } else {
                None
            }
        }
    }
}

fn lookup_token_doc(kind: TokenKind, token: &str) -> TokenDoc {
    let lower = token.to_lowercase();
    let head = lower.split_whitespace().next().unwrap_or(&lower);
    let eg = infer_exclusive_group(kind, "", token);

    let known = |label: &str,
                 summary: &str,
                 when: &str,
                 tradeoff: Option<&str>,
                 cat: SuggestionCategory,
                 goals: &[GuideGoal]| TokenDoc {
        label: label.to_string(),
        summary: summary.to_string(),
        when_to_use: when.to_string(),
        tradeoff: tradeoff.map(|s| s.to_string()),
        category: cat,
        exclusive_group: eg,
        goal_affinities: goals.to_vec(),
        is_known: true,
    };

    match kind {
        TokenKind::EnvVar => {
            let key = token.split('=').next().unwrap_or(token);
            match key {
                "ENABLE_HDR_WSI" => known(
                    "Legacy Wayland HDR WSI Layer",
                    "Enables the external vk-hdr-layer Vulkan shim for older compositors/Gamescope.",
                    "Only needed on legacy XWayland/KWin setups; NOT needed when using native PROTON_ENABLE_WAYLAND=1 + PROTON_ENABLE_HDR=1 on modern Hyprland/GE-Proton.",
                    Some("Stacking ENABLE_HDR_WSI=1 with native Wayland HDR can wash out or double-tonemap colors."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality],
                ),
                "PROTON_ENABLE_HDR" => known(
                    "Native Wayland HDR (GE-Proton)",
                    "Enables native Wayland wp_color_management_v1 HDR and automatically sets DXVK_HDR=1 inside GE-Proton 10/11.",
                    "Recommended HDR flag when using PROTON_ENABLE_WAYLAND=1 on HDR Wayland compositors (Hyprland cm=hdr, KWin 6).",
                    Some("Requires PROTON_ENABLE_WAYLAND=1 and an HDR-enabled compositor output."),
                    SuggestionCategory::Recommended,
                    &[GuideGoal::VisualQuality, GuideGoal::Balanced],
                ),
                "PROTON_FORCE_HDR" => known(
                    "Force Wayland HDR (GE-Proton)",
                    "Forces DXVK_HDR=1 + WAYLANDDRV_FORCE_HDR=1 on Wayland compositors that report SDR until HDR attaches (e.g. cm_auto_hdr).",
                    "Use instead of PROTON_ENABLE_HDR=1 if the in-game HDR toggle stays greyed out on Wayland.",
                    Some("Only for HDR-capable monitors under PROTON_ENABLE_WAYLAND=1."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality],
                ),
                "__GL_SHADER_DISK_CACHE_SKIP_CLEANUP" => known(
                    "NVIDIA Persistent Shader Cache",
                    "Stops NVIDIA's driver from pruning compiled Vulkan/OpenGL shader pipelines at the default ~1 GB limit.",
                    "Reduces repeat shader stutter across UE5/DX12 games (not needed if already exported via environment.d).",
                    Some("Cache size grows over time across installed games."),
                    SuggestionCategory::Recommended,
                    &[GuideGoal::Balanced, GuideGoal::FpsLatency],
                ),
                "DXVK_HDR" => known(
                    "DXVK / VKD3D HDR Metadata",
                    "Exposes HDR10 color space metadata to DirectX games via DXVK and VKD3D-Proton.",
                    "Pair with Gamescope `--hdr-enabled` (or use PROTON_ENABLE_HDR=1 on Native Wayland).",
                    Some("Requires an HDR-enabled display path (Gamescope --hdr-enabled or Native Wayland HDR)."),
                    SuggestionCategory::Recommended,
                    &[GuideGoal::VisualQuality, GuideGoal::Balanced],
                ),
                "ENABLE_VKBASALT" => known(
                    "vkBasalt Post-Processing",
                    "Enables the vkBasalt Vulkan post-processing layer (CAS sharpening, SMAA, LUTs, ReShade effects).",
                    "Use to add crisp Contrast Adaptive Sharpening (CAS) or color grading on soft TAA games.",
                    Some("Small GPU cost (~1–4%); may conflict with strict anti-cheat in competitive multiplayer."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality],
                ),
                "ENABLE_GAMESCOPE_WSI" => known(
                    "Gamescope WSI Bypass",
                    "Controls Gamescope's Vulkan WSI layer behavior.",
                    "Typically managed automatically by Gamescope; set to 0 only if troubleshooting HDR/WSI crashes.",
                    Some("Setting to 0 disables Gamescope HDR/VRR WSI integration."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_ENABLE_NVAPI" => known(
                    "NVIDIA NVAPI / DLSS / Reflex",
                    "Exposes NVIDIA NVAPI inside Proton so DLSS, NVIDIA Reflex, and PhysX unlock in-game.",
                    "Use on NVIDIA GPUs for DLSS upscaling and Reflex low-latency mode.",
                    Some("Rare older DX11 games crash if NVAPI is exposed; disable if a title fails to boot."),
                    SuggestionCategory::Recommended,
                    &[GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                ),
                "PROTON_ENABLE_NGX_UPDATER" => known(
                    "NVIDIA NGX / DLSS Updater",
                    "Allows Proton to fetch updated NVIDIA NGX / DLSS libraries automatically.",
                    "Use on NVIDIA GPUs to upgrade older in-game DLSS DLLs for better image clarity.",
                    Some("Requires Proton Experimental or GE-Proton."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::FpsLatency],
                ),
                "PROTON_DLSS_UPGRADE" => known(
                    "Cutting-Edge DLSS 4 Upgrade",
                    "Auto-upgrades game DLSS DLLs to the newest NVIDIA DLSS 4 Transformer binaries inside Proton.",
                    "Use on RTX GPUs with GE-Proton / Proton-CachyOS; automatically validated before launch.",
                    Some("Requires GE-Proton / Proton-CachyOS with DLSS upgrade support."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::FpsLatency],
                ),
                "DXVK_NVAPI_DRS_SETTINGS" => known(
                    "NVIDIA DLSS Preset Override (DRS)",
                    "Overrides NVIDIA driver profile settings (e.g. DLSS SR/RR/FG latest Transformer preset) through dxvk-nvapi.",
                    "Pair with PROTON_ENABLE_NVAPI=1 on NVIDIA 570+ drivers for cutting-edge DLSS presets.",
                    Some("Requires NVIDIA 570+ and recent dxvk-nvapi; disable if a title fails to initialize DLSS."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality],
                ),
                "PROTON_DLSS_INDICATOR" => known(
                    "NVIDIA DLSS Overlay Indicator",
                    "Displays NVIDIA's on-screen DLSS version and active preset watermark in-game.",
                    "Useful for confirming whether DLSS 4 / Transformer preset overrides took effect.",
                    Some("Shows a debug overlay in the corner until disabled."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_HIDE_NVIDIA_GPU" => known(
                    "Hide NVIDIA GPU (Proton)",
                    "Reports a generic GPU vendor to Windows games instead of NVIDIA.",
                    "Troubleshooting workaround for older games that crash or lock settings when detecting modern NVIDIA cards.",
                    Some("Disables DLSS, Reflex, and NVIDIA-specific features."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_ENABLE_WAYLAND" => known(
                    "Proton Native Wayland",
                    "Runs Wine/Proton natively on Wayland instead of XWayland.",
                    "Provides direct Wayland HDR, crisp fractional scaling, and lower input latency on Proton 10 / GE-Proton.",
                    Some("Usually not combined with Gamescope; Steam Overlay or cursor lock can misbehave in older games."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                ),
                "WINEDLLOVERRIDES" => known(
                    "Wine DLL Overrides",
                    "Overrides Windows DLL load order so Proton loads local mod-loader/shim DLLs before built-ins.",
                    "Required for BepInEx, REFramework, Special K, OptiScaler, Script Extenders, and ReShade under Proton.",
                    Some("Broken or outdated DLLs in the game folder can crash the game until removed or disabled."),
                    SuggestionCategory::Fix,
                    &[GuideGoal::Balanced, GuideGoal::Troubleshoot],
                ),
                "SDL_VIDEODRIVER" => known(
                    "SDL Video Backend",
                    "Selects the SDL display backend (`wayland` or `x11`) for native Linux games.",
                    "Use `wayland` for lower latency and crisp scaling, or `x11` if a game has cursor/window bugs on Wayland.",
                    Some("Older bundled SDL2 libraries may crash if forced to `wayland`."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::VisualQuality, GuideGoal::Troubleshoot],
                ),
                "PROTON_NO_FSYNC" => known(
                    "Disable Fsync",
                    "Disables Linux futex2/fsync synchronization in Proton and falls back to Esync or standard wineserver sync.",
                    "Troubleshooting flag if a game deadlocks, freezes randomly, or has broken audio timing.",
                    Some("Increases CPU overhead and can lower framerate in CPU-heavy games."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_NO_ESYNC" => known(
                    "Disable Esync",
                    "Disables eventfd synchronization in Proton.",
                    "Last-resort troubleshooting workaround for rare thread-starvation crashes or file-descriptor limits.",
                    Some("Noticeable CPU performance drop compared to Fsync/Esync."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_USE_NTSYNC" => known(
                    "Kernel NTSync",
                    "Uses the Linux 6.14+ kernel `ntsync` driver for native Windows NT synchronization primitives.",
                    "Can improve CPU efficiency and reduce stutter on kernels with `/dev/ntsync` and compatible Proton builds.",
                    Some("Requires kernel support and Proton/Wine NTSync support; ignored if unavailable."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::Balanced],
                ),
                "PROTON_USE_WINED3D" => known(
                    "Force WineD3D (OpenGL)",
                    "Replaces Vulkan DXVK with Wine's OpenGL DirectX translator.",
                    "Use only on very old GPUs lacking Vulkan 1.3 or to work around severe DXVK rendering bugs.",
                    Some("Much slower than DXVK and does not support DirectX 12."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_LOG" => known(
                    "Proton Debug Log",
                    "Logs Wine/Proton/DXVK diagnostics to `~/steam-<appid>.log`.",
                    "Enable temporarily when investigating crashes, missing DLLs, or hang-on-launch issues.",
                    Some("Creates large log files and adds disk I/O; disable after debugging."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "PROTON_FORCE_LARGE_ADDRESS_AWARE" => known(
                    "Force Large Address Aware",
                    "Allows 32-bit Windows games to address up to 4 GB of RAM instead of 2 GB.",
                    "Fixes out-of-memory crashes in heavily modded 32-bit games (e.g. classic Bethesda or UE3 titles).",
                    Some("No effect on 64-bit games."),
                    SuggestionCategory::Fix,
                    &[GuideGoal::Troubleshoot, GuideGoal::Balanced],
                ),
                "PROTON_LOCAL_SHADER_CACHE" => known(
                    "Per-Game Local Shader Cache",
                    "Stores compiled Vulkan shaders in the game's own prefix cache instead of a tiny shared cap.",
                    "Prevents shader cache eviction and re-stuttering when switching between many large games.",
                    Some("Uses extra disk space per game."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::Balanced],
                ),
                "PROTON_FSR4_UPGRADE" => known(
                    "FSR 4 Upgrade (Proton)",
                    "Enables Proton's FSR 3.1 → FSR 4 DLL upgrade path on supported AMD RDNA4 GPUs.",
                    "Use on AMD RX 9000 series GPUs in FSR 3.1 games for sharper AI upscaling.",
                    Some("Requires compatible Proton build and RDNA4 hardware."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::FpsLatency],
                ),
                "DXVK_FRAME_RATE" => known(
                    "DXVK Frame Rate Cap",
                    "Caps frame rate inside DXVK (DirectX 9/10/11) with even frame pacing.",
                    "Use to save battery/power, reduce heat/fan noise, or fix physics bugs in games tied to 60 FPS.",
                    Some("Only affects DXVK (DX9–11), not DX12 or native Vulkan titles."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::LowPower, GuideGoal::Troubleshoot],
                ),
                "VKD3D_FRAME_RATE" => known(
                    "VKD3D Frame Rate Cap",
                    "Caps frame rate inside VKD3D-Proton for DirectX 12 games.",
                    "Use on DX12 titles for low-power/portable gaming or smoother frame pacing.",
                    Some("Supported in newer VKD3D-Proton builds; otherwise use Gamescope -r or MangoHud."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::LowPower],
                ),
                "DXVK_HUD" => known(
                    "DXVK Built-in HUD",
                    "Displays DXVK's lightweight FPS, frametime, and pipeline compiler HUD.",
                    "Zero-dependency alternative to MangoHud for checking DXVK shader compilation and FPS.",
                    Some("Only displays on DXVK-rendered games."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::Troubleshoot],
                ),
                "DXVK_CONFIG" => known(
                    "DXVK Runtime Config",
                    "Passes inline DXVK options (e.g. `dxgi.maxFrameRate=60` or `d3d9.maxFrameLatency=1`).",
                    "Used for game-specific DXVK workarounds, latency tuning, or VRAM limits.",
                    Some("Invalid keys are ignored; misconfigured memory limits can cause texture pop-in."),
                    SuggestionCategory::Fix,
                    &[GuideGoal::Troubleshoot, GuideGoal::Balanced],
                ),
                "DXVK_ASYNC" | "DXVK_GPLASYNCCACHE" => known(
                    "DXVK Async Shader Compile",
                    "Allows patched DXVK-async builds to compile shaders asynchronously to hide stutter.",
                    "Reduces shader stutter on older DXVK-async / GE-Proton builds.",
                    Some("Ignored by mainline Valve Proton (which uses Vulkan GPL instead); may cause brief visual pop-in."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency],
                ),
                "VKD3D_CONFIG" => known(
                    "VKD3D-Proton Config",
                    "Configures DirectX 12 translation options (e.g. `dxr`, `dxr11`, `no_upload_hvv`, `force_static_cbv`).",
                    "Enable `dxr,dxr11` to unlock Ray Tracing on supported GPUs, or `no_upload_hvv` to fix VRAM stutter.",
                    Some("Enabling DXR ray tracing carries a heavy GPU cost."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::Troubleshoot],
                ),
                "VKD3D_FEATURE_LEVEL" => known(
                    "VKD3D Feature Level",
                    "Overrides the reported Direct3D 12 feature level (e.g. `12_1` or `12_2`).",
                    "Workaround when a game refuses to boot due to strict DX12 feature-level checks.",
                    Some("Spoofing unsupported hardware features can cause rendering glitches."),
                    SuggestionCategory::Troubleshoot,
                    &[GuideGoal::Troubleshoot],
                ),
                "MANGOHUD" | "MANGOHUD_CONFIG" => known(
                    "MangoHud Overlay",
                    "Enables or configures MangoHud's Vulkan/OpenGL telemetry and FPS limiter.",
                    "Use to inspect live FPS, frametimes, wattage, or set `fps_limit=60` via MANGOHUD_CONFIG.",
                    Some("Don't stack `MANGOHUD=1` with the `mangohud` wrapper simultaneously."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::LowPower],
                ),
                "RADV_PERFTEST" => known(
                    "AMD RADV Perf Flags",
                    "Enables optional AMD Mesa RADV driver features (such as `gpl`, `sam`, `rt`).",
                    "Useful on AMD GPUs for faster shader compilation or ray tracing experiments.",
                    Some("Experimental RADV flags can occasionally cause driver hangs depending on Mesa version."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                ),
                "MESA_VK_WSI_PRESENT_MODE" => known(
                    "Mesa Vulkan Present Mode",
                    "Overrides Vulkan swapchain presentation mode (`immediate`, `mailbox`, `fifo`).",
                    "Use `immediate` for minimal competitive input latency or `mailbox` for tear-free low latency on Mesa (AMD/Intel).",
                    Some("`immediate` allows screen tearing when VRR is inactive."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency],
                ),
                "PULSE_LATENCY_MSEC" | "PIPEWIRE_LATENCY" => known(
                    "Audio Buffer Latency",
                    "Adjusts PulseAudio / PipeWire audio buffer size to eliminate crackling or distorted game sound.",
                    "Set `PULSE_LATENCY_MSEC=60` if you hear audio crackles or pops under Wine/Proton.",
                    Some("Higher buffer values add a few milliseconds of audio delay."),
                    SuggestionCategory::Fix,
                    &[GuideGoal::Troubleshoot],
                ),
                "WINE_FULLSCREEN_FSR" => known(
                    "Proton Fullscreen FSR",
                    "Enables Proton's built-in AMD FSR 1.0 spatial upscaler when running below native resolution.",
                    "Boosts FPS or lowers power draw in games lacking built-in DLSS/FSR/XeSS.",
                    Some("Deprecated in favor of Gamescope `-F fsr`; only triggers when in-game res < monitor res."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::LowPower],
                ),
                "DRI_PRIME" | "__NV_PRIME_RENDER_OFFLOAD" => known(
                    "Hybrid Discrete GPU Offload",
                    "Directs rendering to the secondary discrete GPU on hybrid-graphics laptops.",
                    "Use when a game launches on the integrated GPU instead of the dedicated GPU.",
                    Some("Increases power draw and battery usage."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                ),
                "SteamDeck" => known(
                    "Steam Deck Profile Toggle",
                    "Overrides whether a game thinks it is running on a Steam Deck (`SteamDeck=0` or `SteamDeck=1`).",
                    "Set `SteamDeck=0` to unlock hidden PC graphics menus on desktop/handhelds, or `1` to enable Deck UI presets.",
                    Some("Setting `SteamDeck=0` on actual portable devices may expose heavier default graphics presets."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::LowPower, GuideGoal::Troubleshoot],
                ),
                "__GL_SHADER_DISK_CACHE" | "MESA_SHADER_CACHE_MAX_SIZE" => known(
                    "Expanded Shader Disk Cache",
                    "Enables or enlarges the GPU driver's persistent shader cache on disk.",
                    "Reduces repeated shader-compilation stutters across play sessions.",
                    Some("Uses additional disk space under `~/.cache`."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::Balanced],
                ),
                _ => TokenDoc {
                    label: key.to_string(),
                    summary: "Custom environment variable passed to the game process.".into(),
                    when_to_use: "Applies runtime overrides to Proton, Vulkan, Mesa, NVIDIA, or engine behavior.".into(),
                    tradeoff: None,
                    category: SuggestionCategory::Tweak,
                    exclusive_group: eg,
                    goal_affinities: vec![],
                    is_known: false,
                },
            }
        }
        TokenKind::Wrapper => {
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
                known(
                    &label,
                    "Gamescope micro-compositor wrapper for resolution scaling, VRR, FPS limiting, and HDR.",
                    "Great for clean fullscreen isolation, custom resolutions (-w/-h), FSR upscaling, or reliable HDR passthrough.",
                    Some("Usually not combined with PROTON_ENABLE_WAYLAND=1."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::VisualQuality, GuideGoal::LowPower, GuideGoal::FpsLatency],
                )
            } else if head == "gamemoderun" {
                known(
                    "GameMode",
                    "Switches CPU governor to performance mode and boosts I/O priority while playing.",
                    "Helps tighten frame times on CPU-bound titles.",
                    Some("Increases power draw on battery-powered laptops/handhelds."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::Balanced],
                )
            } else if head == "mangohud" {
                known(
                    "MangoHud",
                    "Real-time FPS, frametime graph, CPU/GPU usage, wattage, and VRAM overlay.",
                    "Use to monitor performance, temperatures, and frame pacing.",
                    Some("Minimal overhead (<1%)."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::LowPower, GuideGoal::Troubleshoot],
                )
            } else if head == "obs-gamecapture" {
                known(
                    "OBS Capture",
                    "Captures Vulkan/OpenGL frames directly into OBS Studio.",
                    "Enable when recording or streaming in OBS.",
                    Some("Unneeded when not capturing."),
                    SuggestionCategory::Tweak,
                    &[],
                )
            } else if head == "prime-run" {
                known(
                    "PRIME GPU Offload",
                    "Runs the game on the discrete NVIDIA GPU on hybrid laptops.",
                    "Use when games default to integrated graphics.",
                    Some("Higher battery consumption."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::FpsLatency, GuideGoal::VisualQuality],
                )
            } else if head == "strangle" {
                known(
                    "libstrangle FPS Cap",
                    "External OpenGL/Vulkan frame rate limiter.",
                    "Caps FPS to save power or smooth frame pacing on games without an in-game limiter.",
                    Some("Can add slight input latency compared to an in-game cap."),
                    SuggestionCategory::Tweak,
                    &[GuideGoal::LowPower],
                )
            } else {
                TokenDoc {
                    label: head.to_string(),
                    summary: "Custom command wrapper executed before the game binary.".into(),
                    when_to_use: "Wraps game launch with a system utility or runtime tool.".into(),
                    tradeoff: None,
                    category: SuggestionCategory::Tweak,
                    exclusive_group: eg,
                    goal_affinities: vec![],
                    is_known: false,
                }
            }
        }
        TokenKind::GameArg => match head {
            "-novid" | "-skipintro" | "-nointro" | "-skipstartscreen" | "-nosplash" => known(
                token,
                "Skips publisher logos and intro splash videos on startup.",
                "Always safe QoL tweak to boot straight into the main menu faster.",
                None,
                SuggestionCategory::Tweak,
                &[GuideGoal::Balanced, GuideGoal::FpsLatency],
            ),
            "--skip-launcher" | "--launcher-skip" | "-nolauncher" => known(
                token,
                "Bypasses the third-party publisher launcher and boots directly into the game.",
                "Saves startup time, reduces background RAM/Chromium bloat, and avoids launcher crashes on Proton/handhelds.",
                Some("May skip launcher-managed mod profiles or news feeds (use Vapor's Mod tab instead)."),
                SuggestionCategory::Recommended,
                &[GuideGoal::Balanced, GuideGoal::FpsLatency, GuideGoal::LowPower, GuideGoal::Troubleshoot],
            ),
            "-nojoy" => known(
                token,
                "Disables joystick/gamepad polling at engine startup.",
                "Common Source/competitive tweak for mouse+keyboard players to avoid controller poll hitches.",
                Some("Disables gamepad input in-game — skip if you play with a controller."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency],
            ),
            "-dx11" | "-d3d11" | "-force-d3d11" => known(
                token,
                "Forces the DirectX 11 renderer (translated via DXVK under Proton).",
                "Best when DX12 causes traversal/shader stutter, VKD3D crashes, or high VRAM usage on older GPUs.",
                Some("Disables DX12-only features like Ray Tracing, DLSS Frame Gen, and sometimes native HDR."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency, GuideGoal::Troubleshoot, GuideGoal::LowPower],
            ),
            "-dx12" | "-d3d12" | "-force-d3d12" => known(
                token,
                "Forces the DirectX 12 renderer (translated via VKD3D-Proton).",
                "Pick for native HDR, Ray Tracing, DLSS Frame Gen, and stronger multi-threaded CPU scaling on modern GPUs.",
                Some("Can exhibit heavier shader compilation stutter or higher VRAM use on some Unreal/DX12 titles."),
                SuggestionCategory::Tweak,
                &[GuideGoal::VisualQuality],
            ),
            "-vulkan" | "--vulkan" | "-force-vulkan" => known(
                token,
                "Forces the native Vulkan rendering backend.",
                "Avoids DirectX translation overhead; often delivers smoother frame pacing and lower CPU usage on Linux.",
                Some("Occasionally less tested by studios than DirectX — switch back if you notice graphical artifacts."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency, GuideGoal::LowPower, GuideGoal::Balanced],
            ),
            "-gl" | "-opengl" | "-force-glcore" | "-force-opengl" => known(
                token,
                "Forces the OpenGL rendering backend.",
                "Compatibility fallback when Vulkan or DirectX renderers fail to initialize.",
                Some("Usually slower than Vulkan/DXVK and lacks HDR/modern shader extensions."),
                SuggestionCategory::Troubleshoot,
                &[GuideGoal::Troubleshoot],
            ),
            "--rendering-driver" => known(
                token,
                "Selects the Godot engine rendering driver (`vulkan`, `opengl3`, `d3d12`).",
                "Use `vulkan` for performance or `opengl3` as a fallback on older GPUs.",
                Some("`opengl3` switches to Compatibility renderer with simpler lighting."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency, GuideGoal::Troubleshoot],
            ),
            "+fps_max" => known(
                token,
                "Sets the engine's internal maximum framerate cap (0 = uncapped).",
                "Use `0` for max competitive FPS or match your monitor/battery target (e.g. `60` or `120`) for steady frametimes.",
                Some("Uncapped FPS maximizes GPU heat and power draw."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency, GuideGoal::LowPower],
            ),
            "-console" | "-allowconsole" => known(
                token,
                "Enables the in-game developer command console.",
                "Useful for tweaking CVars, FOV, debugging quests, or benchmarking.",
                Some("Using console commands can disable achievements in some single-player games."),
                SuggestionCategory::Tweak,
                &[GuideGoal::Troubleshoot],
            ),
            "-high" => known(
                token,
                "Requests high OS scheduling priority for the game process.",
                "Can help prevent background apps from stealing CPU time on busy systems.",
                Some("Rarely causes audio or input starvation on 4-core CPUs; GameMode is usually safer on Linux."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency],
            ),
            "-useallavailablecores" => known(
                token,
                "Tells Unreal Engine to spawn worker threads across all logical CPU cores.",
                "Helpful on older UE3/UE4 builds that under-utilize high-core-count CPUs.",
                Some("Already default in newer Unreal Engine versions; harmless if ignored."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency],
            ),
            "-nothreadtimeout" => known(
                token,
                "Prevents Unreal Engine's render thread watchdog from crashing during long shader compiles or slow loads.",
                "Great stability fix if an Unreal game crashes with a hang/timeout dialog during loading screens.",
                Some("Only needed if you experience load-screen timeouts."),
                SuggestionCategory::Troubleshoot,
                &[GuideGoal::Troubleshoot],
            ),
            "-malloc=system" => known(
                token,
                "Uses the OS system memory allocator instead of the engine's bundled allocator.",
                "Occasionally improves stability or memory fragmentation in older Unreal / Bohemia games.",
                Some("Minimal impact on modern builds."),
                SuggestionCategory::Troubleshoot,
                &[GuideGoal::Troubleshoot],
            ),
            "-fullscreen" => known(
                token,
                "Launches the game in exclusive/fullscreen mode.",
                "Often yields the lowest input latency and cleanest VRR engagement.",
                Some("Alt-Tabbing can be slower than borderless window mode."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency],
            ),
            "-windowed" => known(
                token,
                "Launches the game in a standard desktop window.",
                "Useful for troubleshooting black screens, multi-monitor cursor traps, or weird aspect ratios.",
                Some("Adds window borders and compositor overhead."),
                SuggestionCategory::Troubleshoot,
                &[GuideGoal::Troubleshoot],
            ),
            "-noborder" | "-borderless" | "-popupwindow" => known(
                token,
                "Launches the game in borderless fullscreen window mode.",
                "Instant Alt-Tab switching and cleaner multi-monitor behavior on Wayland compositors.",
                Some("Some older titles only expose native HDR or G-Sync/VRR in exclusive fullscreen."),
                SuggestionCategory::Tweak,
                &[GuideGoal::Balanced, GuideGoal::Troubleshoot],
            ),
            "-window-mode" => known(
                token,
                "Unity window mode override (`exclusive` or `borderless`).",
                "Use `exclusive` for lowest latency or `borderless` for smoother Alt-Tab.",
                None,
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency, GuideGoal::Balanced],
            ),
            "-screen-width" | "-w" | "-width" => known(
                token,
                "Forces the startup display width (and paired height) on launch.",
                "Useful for ultrawide monitors, stretched competitive aspect ratios, or games stuck at an unsupported resolution.",
                Some("Overrides the in-game resolution menu on every boot."),
                SuggestionCategory::Tweak,
                &[GuideGoal::Balanced, GuideGoal::FpsLatency],
            ),
            "-refresh" | "-freq" => known(
                token,
                "Locks the game's requested monitor refresh rate (Hz).",
                "Prevents older engines from defaulting to 60 Hz on high-refresh monitors.",
                Some("Only affects games that honor legacy DirectX/Source refresh flags."),
                SuggestionCategory::Tweak,
                &[GuideGoal::FpsLatency],
            ),
            _ => TokenDoc {
                label: token.to_string(),
                summary: "Game command-line argument.".into(),
                when_to_use: "Passed directly to the game executable after `%command%`.".into(),
                tradeoff: None,
                category: SuggestionCategory::Tweak,
                exclusive_group: eg,
                goal_affinities: vec![],
                is_known: false,
            },
        },
    }
}

/// Disable any other toggle sharing `group` so mutually exclusive chips never stay active together.
pub fn apply_exclusive_group_to_toggles(
    toggles: &mut [LaunchToggle],
    active_id: &str,
    group: ExclusiveGroup,
) {
    for t in toggles.iter_mut() {
        if t.id == active_id {
            continue;
        }
        let tg = t
            .exclusive_group
            .or_else(|| infer_exclusive_group(t.kind, &t.id, &t.raw_token));
        if tg == Some(group) {
            t.enabled = false;
        }
    }
}

/// Inspect the current draft toggle list and emit concise, non-blocking dependency & soft-conflict warnings.
pub fn analyze_draft_diagnostics(
    toggles: &[LaunchToggle],
    sys: &SystemLaunchProfile,
    is_native_linux: bool,
) -> Vec<String> {
    let mut notes = Vec::new();
    let active: Vec<&LaunchToggle> = toggles.iter().filter(|t| t.enabled).collect();
    let has_id = |id: &str| active.iter().any(|t| t.id == id);
    let has_gamescope_hdr = active
        .iter()
        .any(|t| t.id == "wrap:gamescope" && t.raw_token.contains("--hdr-enabled"));

    // 1. HDR dependency & conflict guidance on Wayland
    if has_id("env:ENABLE_HDR_WSI") && (has_id("env:PROTON_ENABLE_WAYLAND") || has_id("wrap:gamescope")) {
        notes.push(
            "HDR conflict: Legacy ENABLE_HDR_WSI=1 is not needed with native PROTON_ENABLE_WAYLAND=1 (or Gamescope --hdr-enabled) and can wash out or double-tonemap colors — disable ENABLE_HDR_WSI=1."
                .into(),
        );
    } else if has_id("env:DXVK_HDR")
        && sys.is_wayland
        && !has_gamescope_hdr
        && !has_id("env:PROTON_ENABLE_WAYLAND")
        && !has_id("env:ENABLE_HDR_WSI")
    {
        notes.push(
            "HDR tip: On Wayland, pair HDR with PROTON_ENABLE_WAYLAND=1 + PROTON_ENABLE_HDR=1, OR Gamescope with --hdr-enabled."
                .into(),
        );
    }

    // 2. Gamescope + PROTON_ENABLE_WAYLAND soft conflict
    if has_id("wrap:gamescope") && has_id("env:PROTON_ENABLE_WAYLAND") {
        notes.push(
            "Conflict: Gamescope runs its own nested compositor; disable PROTON_ENABLE_WAYLAND=1 when using Gamescope."
                .into(),
        );
    }

    // 3. Duplicate MangoHud env + wrapper
    if has_id("wrap:mangohud") && has_id("env:MANGOHUD") {
        notes.push(
            "Redundant: Both `mangohud` wrapper and `MANGOHUD=1` are enabled — keep just one."
                .into(),
        );
    }

    // 4. Proton/DXVK env vars on a Native Linux game
    if is_native_linux {
        let has_proton_env = active.iter().any(|t| {
            t.kind == TokenKind::EnvVar
                && (t.id.starts_with("env:PROTON_")
                    || t.id.starts_with("env:DXVK_")
                    || t.id.starts_with("env:VKD3D_")
                    || t.id == "env:WINEDLLOVERRIDES")
        });
        if has_proton_env {
            notes.push(
                "Note: This title runs Native Linux ELF — Proton/DXVK variables are ignored unless you switch Compatibility Runtime to Proton."
                    .into(),
            );
        }
    }

    // 5. NVIDIA DLSS cutting-edge dependencies & Gamescope WSI + Frame Gen / VRR mismatch warnings
    if !is_native_linux
        && (has_id("env:PROTON_DLSS_UPGRADE")
            || has_id("env:PROTON_ENABLE_NGX_UPDATER")
            || has_id("env:DXVK_NVAPI_DRS_SETTINGS"))
        && !has_id("env:PROTON_ENABLE_NVAPI")
    {
        notes.push(
            "DLSS tip: PROTON_ENABLE_NVAPI=1 will be auto-enabled at launch because NGX/DRS/DLSS upgrade overrides require NVAPI."
                .into(),
        );
    }

    if !is_native_linux && sys.gpu_vendor == "NVIDIA" && sys.is_wayland && has_id("wrap:gamescope") {
        notes.push(
            "NVIDIA Frame Gen tip: Gamescope's WSI layer does not wrap VK_NV_low_latency2 — if this title uses DLSS Frame Gen, prefer native PROTON_ENABLE_WAYLAND=1 + ENABLE_HDR_WSI=1 + DXVK_HDR=1 without Gamescope."
                .into(),
        );
    }

    let has_gs_adaptive = active
        .iter()
        .any(|t| t.id == "wrap:gamescope" && t.raw_token.contains("--adaptive-sync"));
    if has_gs_adaptive && !sys.vrr_capable {
        notes.push(
            "VRR mismatch: Gamescope has `--adaptive-sync` enabled, but VRR is OFF on your primary monitor — remove `--adaptive-sync` or enable VRR in your compositor."
                .into(),
        );
    }

    notes
}

/// Prune engine steps that conflict with or duplicate already-active wrapper settings
/// (e.g. skip Unity/Source custom resolution when Gamescope already sets `-W/-H/-w/-h`).
pub fn prune_redundant_wizard_steps(steps: &mut Vec<WizardStep>, draft: &[LaunchToggle]) {
    let gs_sets_res = draft.iter().any(|t| {
        t.enabled
            && t.id == "wrap:gamescope"
            && (t.raw_token.contains("-W ")
                || t.raw_token.contains("-H ")
                || t.raw_token.contains("-w ")
                || t.raw_token.contains("-h "))
    });
    if !gs_sets_res {
        return;
    }
    let is_custom_res = |id: &str| matches!(id, "arg:-screen-width" | "arg:-ResX" | "arg:-w");
    let already_enabled = |id: &str| draft.iter().any(|t| t.enabled && t.id == id);
    steps.retain(|st| match st {
        WizardStep::Single(s) => !is_custom_res(&s.id) || already_enabled(&s.id),
        WizardStep::Choice { .. } => true,
    });
}

/// Insert display-only zero-width break points (`\u{200B}`) after `,` and `;` inside long
/// unspaced launch tokens (e.g. `DXVK_NVAPI_DRS_SETTINGS="..."` or `WINEDLLOVERRIDES="..."`)
/// so word-boundary text wrapping never overflows across adjacent UI columns.
pub fn format_launch_display_wrapped(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 16);
    for (idx, word) in raw.split(' ').enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        if word.len() <= 32 {
            out.push_str(word);
        } else {
            for ch in word.chars() {
                out.push(ch);
                if matches!(ch, ',' | ';') {
                    out.push('\u{200B}');
                }
            }
        }
    }
    out
}

/// Filter optional system utilities against decisions already made in earlier Guided Setup steps
/// (Display Path & HDR Path) so conflicting or duplicate toggles never appear in the Utilities grid.
pub fn filter_utilities_for_draft(
    utilities: Vec<LaunchSuggestion>,
    draft: &[LaunchToggle],
    has_display_step: bool,
    has_hdr_step: bool,
) -> Vec<LaunchSuggestion> {
    let has_wayland = draft
        .iter()
        .any(|t| t.enabled && (t.id == "env:PROTON_ENABLE_WAYLAND" || t.id == "env:SDL_VIDEODRIVER"));
    let has_gamescope = draft.iter().any(|t| t.enabled && t.id == "wrap:gamescope");
    let has_any_hdr = draft.iter().any(|t| {
        t.enabled
            && matches!(
                t.id.as_str(),
                "env:PROTON_ENABLE_HDR" | "env:PROTON_FORCE_HDR" | "env:DXVK_HDR"
            )
    });

    utilities
        .into_iter()
        .filter_map(|mut u| {
            // Display Path is already decided cleanly in Step 1
            if has_display_step
                && matches!(
                    u.id.as_str(),
                    "wrap:gamescope" | "env:PROTON_ENABLE_WAYLAND" | "env:SDL_VIDEODRIVER"
                )
            {
                return None;
            }
            // Never show legacy ENABLE_HDR_WSI when Native Wayland or Gamescope is active
            if u.id == "env:ENABLE_HDR_WSI" && (has_wayland || has_gamescope || has_hdr_step) {
                return None;
            }
            // HDR Path is already decided in Step 2
            if has_hdr_step
                && matches!(
                    u.id.as_str(),
                    "env:DXVK_HDR" | "env:PROTON_ENABLE_HDR" | "env:PROTON_FORCE_HDR"
                )
            {
                return None;
            }
            // Under Gamescope, avoid standalone MANGOHUD=1 env and clarify that MangoHud folds into `--mangoapp`
            if has_gamescope {
                if u.id == "env:MANGOHUD" {
                    return None;
                }
                if u.id == "wrap:mangohud" {
                    u.label = "MangoHud (via Gamescope --mangoapp)".into();
                    u.description =
                        "Automatically adds `--mangoapp` to your Gamescope command instead of wrapping Gamescope.".into();
                }
            }
            // Hide DXVK_HDR if PROTON_ENABLE_HDR / PROTON_FORCE_HDR is already active
            if u.id == "env:DXVK_HDR" && has_any_hdr {
                return None;
            }
            Some(u)
        })
        .collect()
}

/// Automatically reconcile downstream toggles whenever the user changes Display Path or HDR Path
/// in Guided Setup so conflicting flags never coexist in `draft`.
pub fn reconcile_dependent_toggles(draft: &mut Vec<LaunchToggle>, _sys: &SystemLaunchProfile) {
    let wayland_on = draft
        .iter()
        .any(|t| t.enabled && t.id == "env:PROTON_ENABLE_WAYLAND");
    let gamescope_on = draft.iter().any(|t| t.enabled && t.id == "wrap:gamescope");

    if wayland_on {
        // Native Wayland path: disable Gamescope & legacy ENABLE_HDR_WSI
        for t in draft.iter_mut() {
            if matches!(t.id.as_str(), "wrap:gamescope" | "env:ENABLE_HDR_WSI") {
                t.enabled = false;
            }
        }
        // Upgrade plain DXVK_HDR -> PROTON_ENABLE_HDR cleanly if no Wayland HDR toggle is active yet
        let had_dxvk_hdr = draft.iter().any(|t| t.enabled && t.id == "env:DXVK_HDR");
        let has_proton_hdr = draft.iter().any(|t| {
            t.enabled && matches!(t.id.as_str(), "env:PROTON_ENABLE_HDR" | "env:PROTON_FORCE_HDR")
        });
        if had_dxvk_hdr && !has_proton_hdr {
            for t in draft.iter_mut() {
                if t.id == "env:DXVK_HDR" {
                    t.enabled = false;
                }
            }
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_ENABLE_HDR=1");
            if let Some(ex) = draft.iter_mut().find(|t| t.id == "env:PROTON_ENABLE_HDR") {
                ex.enabled = true;
            } else {
                draft.push(LaunchToggle {
                    id: "env:PROTON_ENABLE_HDR".into(),
                    label: d.label,
                    kind: TokenKind::EnvVar,
                    raw_token: "PROTON_ENABLE_HDR=1".into(),
                    description: d.summary,
                    when_to_use: d.when_to_use,
                    tradeoff: d.tradeoff,
                    exclusive_group: Some(ExclusiveGroup::HdrMode),
                    enabled: true,
                });
            }
        }
    } else if gamescope_on {
        // Gamescope path: disable Wine Wayland & Wayland HDR & legacy ENABLE_HDR_WSI
        let had_proton_hdr = draft.iter().any(|t| {
            t.enabled && matches!(t.id.as_str(), "env:PROTON_ENABLE_HDR" | "env:PROTON_FORCE_HDR")
        });
        for t in draft.iter_mut() {
            if matches!(
                t.id.as_str(),
                "env:PROTON_ENABLE_WAYLAND"
                    | "env:PROTON_ENABLE_HDR"
                    | "env:PROTON_FORCE_HDR"
                    | "env:ENABLE_HDR_WSI"
            ) {
                t.enabled = false;
            }
        }
        // If user had Wayland HDR on and switched to Gamescope, preserve HDR intent via DXVK_HDR + --hdr-enabled
        if had_proton_hdr {
            let d = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
            if let Some(ex) = draft.iter_mut().find(|t| t.id == "env:DXVK_HDR") {
                ex.enabled = true;
            } else {
                draft.push(LaunchToggle {
                    id: "env:DXVK_HDR".into(),
                    label: d.label,
                    kind: TokenKind::EnvVar,
                    raw_token: "DXVK_HDR=1".into(),
                    description: d.summary,
                    when_to_use: d.when_to_use,
                    tradeoff: d.tradeoff,
                    exclusive_group: Some(ExclusiveGroup::HdrMode),
                    enabled: true,
                });
            }
        }
        let dxvk_hdr_on = draft.iter().any(|t| t.enabled && t.id == "env:DXVK_HDR");
        if let Some(gs) = draft.iter_mut().find(|t| t.enabled && t.id == "wrap:gamescope") {
            if dxvk_hdr_on && !gs.raw_token.contains("--hdr-enabled") {
                gs.raw_token = format!("{} --hdr-enabled", gs.raw_token.trim());
            } else if !dxvk_hdr_on && gs.raw_token.contains("--hdr-enabled") {
                gs.raw_token = gs
                    .raw_token
                    .split_whitespace()
                    .filter(|tok| *tok != "--hdr-enabled")
                    .collect::<Vec<_>>()
                    .join(" ");
            }
        }
    } else {
        // Default XWayland path: disable Wayland-only HDR flags
        for t in draft.iter_mut() {
            if matches!(t.id.as_str(), "env:PROTON_ENABLE_HDR" | "env:PROTON_FORCE_HDR") {
                t.enabled = false;
            }
        }
    }
}

/// Structured, top-to-bottom Guided Setup decision tree:
/// 1. Step 1: Display & Compositor Path (Native Wayland vs Gamescope vs Default)
/// 2. Step 2: HDR Output Path (dynamically shaped by Step 1 — e.g. `PROTON_ENABLE_HDR=1` on Native Wayland
///    vs `DXVK_HDR=1` + `--hdr-enabled` on Gamescope, never mixing `ENABLE_HDR_WSI=1`!)
/// 3. Step 3+: Game-specific API choices, upstream protonfixes & engine tweaks, automatically pruned
///    against Steps 1–2 so duplicate/conflicting steps never appear.
pub fn build_structured_wizard_steps(
    base_suggestions: &[LaunchSuggestion],
    goal: GuideGoal,
    sys: &SystemLaunchProfile,
    is_native_linux: bool,
    draft: &[LaunchToggle],
) -> Vec<WizardStep> {
    let mut ordered: Vec<WizardStep> = Vec::new();

    // --- STEP 1: Display & Compositor Path (always first when Wayland or Gamescope exists) ---
    let mut display_opts: Vec<LaunchSuggestion> = Vec::new();
    if sys.is_wayland {
        if !is_native_linux {
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_ENABLE_WAYLAND=1");
            display_opts.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_WAYLAND".into(),
                label: "Native Wayland Driver (PROTON_ENABLE_WAYLAND=1)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_WAYLAND=1".into(),
                description: d.summary,
                when_to_use: "Lowest latency, native Wayland HDR (`PROTON_ENABLE_HDR=1`), and cleanest NVIDIA DLSS Frame Gen pacing on GE-Proton 10/11.".into(),
                tradeoff: d.tradeoff,
                source: "Step 1 · Display Path".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: Some(ExclusiveGroup::DisplayBackend),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality, GuideGoal::Balanced],
                customizable: false,
            });
        } else {
            let d = lookup_token_doc(TokenKind::EnvVar, "SDL_VIDEODRIVER=wayland");
            display_opts.push(LaunchSuggestion {
                id: "env:SDL_VIDEODRIVER".into(),
                label: "Native SDL Wayland (SDL_VIDEODRIVER=wayland)".into(),
                kind: TokenKind::EnvVar,
                default_token: "SDL_VIDEODRIVER=wayland".into(),
                description: d.summary,
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Step 1 · Display Path".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: Some(ExclusiveGroup::DisplayBackend),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality, GuideGoal::Balanced],
                customizable: false,
            });
        }
    }
    if sys.has_gamescope {
        let target_hz = if goal == GuideGoal::LowPower && sys.refresh_hz > 60 {
            60
        } else {
            sys.refresh_hz
        };
        let mut gs_flags = format!(
            "gamescope -W {} -H {} -r {} --fullscreen",
            sys.monitor_w, sys.monitor_h, target_hz
        );
        if sys.vrr_capable {
            gs_flags.push_str(" --adaptive-sync");
        }
        let gs_tradeoff = if !is_native_linux && sys.gpu_vendor == "NVIDIA" && sys.is_wayland {
            "On NVIDIA Wayland, Gamescope's WSI layer does not wrap VK_NV_low_latency2 — prefer Native Wayland for DLSS Frame Gen titles."
        } else {
            "Runs a nested micro-compositor; automatically disables PROTON_ENABLE_WAYLAND and routes MangoHud via --mangoapp."
        };
        display_opts.push(LaunchSuggestion {
            id: "wrap:gamescope".into(),
            label: format!("Gamescope Compositor ({}×{} @ {}Hz)", sys.monitor_w, sys.monitor_h, target_hz),
            kind: TokenKind::Wrapper,
            default_token: gs_flags,
            description: "Isolated Valve micro-compositor for crisp scaling, strict refresh pacing, and fixing broken fullscreen/cursor lock in older games.".into(),
            when_to_use: "Best for older titles with resolution/Alt-Tab bugs, handheld FPS caps, or non-DLSS-FG games.".into(),
            tradeoff: Some(gs_tradeoff.into()),
            source: "Step 1 · Display Path".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: Some(ExclusiveGroup::DisplayBackend),
            goal_affinities: vec![GuideGoal::LowPower, GuideGoal::Troubleshoot],
            customizable: true,
        });
    }
    if !display_opts.is_empty() {
        // When the monitor supports HDR on Wayland (and user isn't in Stability/Troubleshoot or
        // Low Power mode), naturally recommend Native Wayland so HDR works end-to-end instead
        // of silently defaulting to SDR-only XWayland.
        let rec_idx = if goal == GuideGoal::LowPower && sys.has_gamescope {
            display_opts.iter().position(|o| o.id == "wrap:gamescope")
        } else if !is_native_linux
            && sys.hdr_capable
            && sys.is_wayland
            && !matches!(goal, GuideGoal::Troubleshoot)
        {
            display_opts
                .iter()
                .position(|o| o.id == "env:PROTON_ENABLE_WAYLAND")
        } else {
            None
        };
        let reason = if goal == GuideGoal::LowPower && sys.has_gamescope {
            "Low Power focus: Gamescope caps refresh cleanly; or keep default XWayland (%command%)."
        } else if !is_native_linux
            && sys.hdr_capable
            && sys.is_wayland
            && !matches!(goal, GuideGoal::Troubleshoot)
        {
            "HDR display detected: Native Wayland unlocks real HDR (PROTON_ENABLE_HDR=1 in Step 2). Default XWayland/X.Org 26.1 stays sRGB/SDR only — use it only if a launcher/anti-cheat misbehaves."
        } else {
            "XWayland (%command%) is the safest baseline for stability & multi-launcher compatibility (SDR only — pick Native Wayland or Gamescope for HDR)."
        };
        ordered.push(WizardStep::Choice {
            group: ExclusiveGroup::DisplayBackend,
            title: ExclusiveGroup::DisplayBackend.title().into(),
            subtitle: ExclusiveGroup::DisplayBackend.subtitle().into(),
            options: display_opts,
            recommended_idx: rec_idx,
            goal_reason: reason.into(),
        });
    }

    // --- STEP 2: HDR Output Path (dynamically adapted to Step 1's active choice!) ---
    let wayland_on = draft
        .iter()
        .any(|t| t.enabled && t.id == "env:PROTON_ENABLE_WAYLAND");
    let gamescope_on = draft.iter().any(|t| t.enabled && t.id == "wrap:gamescope");
    if sys.hdr_capable && !is_native_linux {
        let mut hdr_opts: Vec<LaunchSuggestion> = Vec::new();
        let (rec_idx, hdr_reason) = if wayland_on {
            let d1 = lookup_token_doc(TokenKind::EnvVar, "PROTON_ENABLE_HDR=1");
            hdr_opts.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_HDR".into(),
                label: "Native Wayland HDR (PROTON_ENABLE_HDR=1)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_HDR=1".into(),
                description: d1.summary,
                when_to_use: d1.when_to_use,
                tradeoff: d1.tradeoff,
                source: "Step 2 · Wayland HDR".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: Some(ExclusiveGroup::HdrMode),
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::Balanced],
                customizable: false,
            });
            let d2 = lookup_token_doc(TokenKind::EnvVar, "PROTON_FORCE_HDR=1");
            hdr_opts.push(LaunchSuggestion {
                id: "env:PROTON_FORCE_HDR".into(),
                label: "Force Wayland HDR (PROTON_FORCE_HDR=1)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_FORCE_HDR=1".into(),
                description: d2.summary,
                when_to_use: d2.when_to_use,
                tradeoff: d2.tradeoff,
                source: "Step 2 · Wayland HDR".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::HdrMode),
                goal_affinities: vec![GuideGoal::VisualQuality],
                customizable: false,
            });
            let rec = matches!(goal, GuideGoal::VisualQuality | GuideGoal::Balanced).then_some(0);
            (
                rec,
                "Adapted for Native Wayland: PROTON_ENABLE_HDR=1 sets DXVK_HDR=1 cleanly without legacy ENABLE_HDR_WSI=1.",
            )
        } else if gamescope_on {
            let d = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
            hdr_opts.push(LaunchSuggestion {
                id: "env:DXVK_HDR".into(),
                label: "Gamescope HDR (DXVK_HDR=1 + --hdr-enabled)".into(),
                kind: TokenKind::EnvVar,
                default_token: "DXVK_HDR=1".into(),
                description: "Enables DXVK/VKD3D HDR10 and automatically appends `--hdr-enabled` to your Gamescope command.".into(),
                when_to_use: d.when_to_use,
                tradeoff: Some("Automatically keeps ENABLE_HDR_WSI=1 and PROTON_ENABLE_WAYLAND=1 off.".into()),
                source: "Step 2 · Gamescope HDR".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: Some(ExclusiveGroup::HdrMode),
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::Balanced],
                customizable: false,
            });
            let rec = matches!(goal, GuideGoal::VisualQuality | GuideGoal::Balanced).then_some(0);
            (
                rec,
                "Adapted for Gamescope: pairs DXVK_HDR=1 with `--hdr-enabled` automatically.",
            )
        } else {
            let d = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
            hdr_opts.push(LaunchSuggestion {
                id: "env:DXVK_HDR".into(),
                label: "Expose HDR Metadata (DXVK_HDR=1 — needs Wayland/Gamescope)".into(),
                kind: TokenKind::EnvVar,
                default_token: "DXVK_HDR=1".into(),
                description: "Exposes HDR10 color-space metadata inside DXVK/VKD3D-Proton, but plain XWayland / X.Org 26.1 cannot pass HDR to your Wayland compositor on its own.".into(),
                when_to_use: "Go back to Step 1 and pick Native Wayland (PROTON_ENABLE_WAYLAND=1) or Gamescope for real HDR output.".into(),
                tradeoff: d.tradeoff,
                source: "Step 2 · HDR".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::HdrMode),
                goal_affinities: vec![GuideGoal::VisualQuality],
                customizable: false,
            });
            (
                None,
                "Plain XWayland/X.Org 26.1 is sRGB/SDR only — go back to Step 1 and select Native Wayland or Gamescope for real HDR.",
            )
        };
        ordered.push(WizardStep::Choice {
            group: ExclusiveGroup::HdrMode,
            title: ExclusiveGroup::HdrMode.title().into(),
            subtitle: ExclusiveGroup::HdrMode.subtitle().into(),
            options: hdr_opts,
            recommended_idx: rec_idx,
            goal_reason: hdr_reason.into(),
        });
    }

    // --- STEP 3+: Game-specific fixes, Graphics API & Engine tweaks (deduped against Steps 1–2) ---
    let filtered_base: Vec<LaunchSuggestion> = base_suggestions
        .iter()
        .filter(|s| {
            !matches!(
                s.id.as_str(),
                "env:PROTON_ENABLE_WAYLAND"
                    | "env:SDL_VIDEODRIVER"
                    | "wrap:gamescope"
                    | "env:DXVK_HDR"
                    | "env:PROTON_ENABLE_HDR"
                    | "env:PROTON_FORCE_HDR"
                    | "env:ENABLE_HDR_WSI"
            )
        })
        .cloned()
        .collect();

    let mut tail = build_wizard_steps(&filtered_base, goal, sys, is_native_linux);
    prune_redundant_wizard_steps(&mut tail, draft);
    ordered.extend(tail);
    ordered
}

/// Group flat discovered suggestions into conflict-free `WizardStep`s pivoted around `goal`.
/// - Suggestions sharing an `ExclusiveGroup` (with >= 2 options) collapse into ONE `WizardStep::Choice` card
///   with a goal-aware recommendation instead of asking conflicting yes/no steps back-to-back.
/// - Never drops orthogonal useful options (e.g. HDR, mod fixes, skip-intro stay in the guide regardless of goal).
pub fn build_wizard_steps(
    base_suggestions: &[LaunchSuggestion],
    goal: GuideGoal,
    sys: &SystemLaunchProfile,
    is_native_linux: bool,
) -> Vec<WizardStep> {
    let mut pool: Vec<LaunchSuggestion> = base_suggestions.to_vec();
    let mut seen_ids: HashSet<String> = pool.iter().map(|s| s.id.clone()).collect();

    // Inject goal-relevant opt-in suggestions if not already present (always optional in the guide, never auto-applied!)
    if goal == GuideGoal::Troubleshoot && !is_native_linux {
        if seen_ids.insert("env:PROTON_NO_FSYNC".into()) {
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_NO_FSYNC=1");
            pool.push(LaunchSuggestion {
                id: "env:PROTON_NO_FSYNC".into(),
                label: d.label,
                kind: TokenKind::EnvVar,
                default_token: "PROTON_NO_FSYNC=1".into(),
                description: d.summary,
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Stability Guide".into(),
                category: SuggestionCategory::Troubleshoot,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::Troubleshoot],
                customizable: false,
            });
        }
        if seen_ids.insert("env:PROTON_USE_WINED3D".into()) {
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_USE_WINED3D=1");
            pool.push(LaunchSuggestion {
                id: "env:PROTON_USE_WINED3D".into(),
                label: d.label,
                kind: TokenKind::EnvVar,
                default_token: "PROTON_USE_WINED3D=1".into(),
                description: d.summary,
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Stability Guide".into(),
                category: SuggestionCategory::Troubleshoot,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::Troubleshoot],
                customizable: false,
            });
        }
    }

    if goal == GuideGoal::LowPower && !is_native_linux && seen_ids.insert("env:DXVK_FRAME_RATE".into()) {
        let cap = if sys.is_battery_device { 45 } else { 60 };
        let d = lookup_token_doc(TokenKind::EnvVar, "DXVK_FRAME_RATE=60");
        pool.push(LaunchSuggestion {
            id: "env:DXVK_FRAME_RATE".into(),
            label: format!("DXVK Frame Rate Cap ({cap} FPS)"),
            kind: TokenKind::EnvVar,
            default_token: format!("DXVK_FRAME_RATE={cap}"),
            description: d.summary,
            when_to_use: format!(
                "Recommended for Low Power: capping to {cap} FPS drops GPU wattage, heat, and fan noise while keeping frame pacing smooth."
            ),
            tradeoff: d.tradeoff,
            source: "Low Power Guide".into(),
            category: SuggestionCategory::Recommended,
            exclusive_group: Some(ExclusiveGroup::FrameLimiter),
            goal_affinities: vec![GuideGoal::LowPower],
            customizable: true,
        });
    }

    // Separate grouped vs standalone items
    let mut group_buckets: Vec<(ExclusiveGroup, Vec<LaunchSuggestion>)> = Vec::new();
    let mut singles: Vec<LaunchSuggestion> = Vec::new();

    for item in pool {
        if let Some(g) = item.exclusive_group {
            if let Some((_, list)) = group_buckets.iter_mut().find(|(eg, _)| *eg == g) {
                list.push(item);
            } else {
                group_buckets.push((g, vec![item]));
            }
        } else {
            singles.push(item);
        }
    }

    let mut steps: Vec<(u8, u8, WizardStep)> = Vec::new();

    for (group, mut options) in group_buckets {
        if options.len() == 1 {
            let s = options.remove(0);
            let key = step_sort_key(&s, goal);
            steps.push((key.0, key.1, WizardStep::Single(s)));
        } else {
            // Order options cleanly (e.g. Vulkan, DX12, DX11, OpenGL/WineD3D)
            options.sort_by_key(|o| {
                let aligned = if o.goal_affinities.contains(&goal) { 0 } else { 1 };
                (aligned, o.category as u8)
            });
            let (recommended_idx, goal_reason) =
                pick_group_recommendation(group, &options, goal, sys);
            let has_fix = options.iter().any(|o| o.category == SuggestionCategory::Fix);
            let has_goal_match = recommended_idx.is_some();
            let primary_rank = if has_fix {
                0
            } else if has_goal_match {
                1
            } else {
                2
            };
            let secondary_rank = match group {
                ExclusiveGroup::DisplayBackend => 0,
                ExclusiveGroup::HdrMode => 1,
                ExclusiveGroup::GraphicsApi => 2,
                ExclusiveGroup::FrameLimiter => 3,
                ExclusiveGroup::WindowMode => 4,
                ExclusiveGroup::SyncPrimitive => 5,
            };
            steps.push((
                primary_rank,
                secondary_rank,
                WizardStep::Choice {
                    group,
                    title: group.title().to_string(),
                    subtitle: group.subtitle().to_string(),
                    options,
                    recommended_idx,
                    goal_reason,
                },
            ));
        }
    }

    for s in singles {
        let key = step_sort_key(&s, goal);
        steps.push((key.0, key.1, WizardStep::Single(s)));
    }

    steps.sort_by_key(|(p, s, _)| (*p, *s));
    steps.into_iter().map(|(_, _, step)| step).collect()
}

fn step_sort_key(s: &LaunchSuggestion, goal: GuideGoal) -> (u8, u8) {
    let aligned = s.goal_affinities.contains(&goal);
    let primary = match (goal, s.category) {
        (_, SuggestionCategory::Fix) => 0,
        (GuideGoal::Troubleshoot, SuggestionCategory::Troubleshoot) => 1,
        (_, SuggestionCategory::Recommended) if aligned => 1,
        (_, SuggestionCategory::Recommended) => 2,
        (_, SuggestionCategory::Tweak) if aligned => 2,
        (_, SuggestionCategory::Tweak) => 3,
        (_, SuggestionCategory::Troubleshoot) => 4,
    };
    let secondary = if aligned { 0 } else { 1 };
    (primary, secondary)
}

fn pick_group_recommendation(
    group: ExclusiveGroup,
    options: &[LaunchSuggestion],
    goal: GuideGoal,
    sys: &SystemLaunchProfile,
) -> (Option<usize>, String) {
    let find_tok = |needles: &[&str]| -> Option<usize> {
        options.iter().position(|o| {
            let low = o.default_token.to_lowercase();
            needles.iter().any(|n| low.contains(n))
        })
    };

    match group {
        ExclusiveGroup::GraphicsApi => match goal {
            GuideGoal::VisualQuality => {
                if let Some(i) = find_tok(&["-dx12", "-d3d12", "-force-d3d12"]) {
                    let extra = if sys.hdr_capable {
                        " (unlocks native HDR, Ray Tracing & modern upscalers)"
                    } else {
                        " (unlocks Ray Tracing & modern shader features)"
                    };
                    (Some(i), format!("Visuals & HDR focus: DX12 is highlighted{extra}."))
                } else if let Some(i) = find_tok(&["vulkan"]) {
                    (Some(i), "Visuals & HDR focus: Native Vulkan avoids DirectX translation overhead.".into())
                } else {
                    (None, "Visuals & HDR focus: Default renderer works well here.".into())
                }
            }
            GuideGoal::FpsLatency => {
                if let Some(i) = find_tok(&["vulkan"]) {
                    (Some(i), "Max FPS focus: Native Vulkan minimizes translation overhead and tightens frame pacing.".into())
                } else if let Some(i) = find_tok(&["-dx11", "-d3d11", "-force-d3d11"]) {
                    (Some(i), "Max FPS focus: DX11 (DXVK) frequently eliminates DX12 shader stutter and improves 1% lows.".into())
                } else {
                    (None, "Max FPS focus: Keep Default unless you experience stutter.".into())
                }
            }
            GuideGoal::LowPower => {
                if let Some(i) = find_tok(&["vulkan"]) {
                    (Some(i), "Low Power focus: Native Vulkan typically reduces CPU/GPU translation overhead.".into())
                } else if let Some(i) = find_tok(&["-dx11", "-d3d11", "-force-d3d11"]) {
                    (Some(i), "Low Power focus: DX11 generally uses less VRAM and GPU overhead than DX12.".into())
                } else {
                    (None, "Low Power focus: Keep Default and use an FPS cap for best battery savings.".into())
                }
            }
            GuideGoal::Troubleshoot => {
                if let Some(i) = find_tok(&["-dx11", "-d3d11", "-force-d3d11"]) {
                    (Some(i), "Stability focus: DX11 via DXVK is the most battle-tested fallback for VKD3D/DX12 crashes.".into())
                } else if let Some(i) = find_tok(&["wined3d", "-gl", "opengl"]) {
                    (Some(i), "Stability focus: OpenGL/WineD3D fallback can bypass Vulkan driver crashes.".into())
                } else {
                    (None, "Stability focus: Test an alternate renderer if the default crashes on launch.".into())
                }
            }
            GuideGoal::Balanced => {
                if let Some(i) = find_tok(&["vulkan"]) {
                    (Some(i), "Balanced: Native Vulkan is highlighted when supported, or keep Default if stable.".into())
                } else {
                    (None, "Balanced: Keep Default unless you specifically want DX11 stability or DX12 HDR/RT.".into())
                }
            }
        },
        ExclusiveGroup::WindowMode => match goal {
            GuideGoal::FpsLatency => (
                find_tok(&["-fullscreen", "exclusive"]),
                "Max FPS focus: Exclusive fullscreen minimizes compositor latency.".into(),
            ),
            GuideGoal::Troubleshoot => (
                find_tok(&["-borderless", "-noborder", "-windowed"]),
                "Stability focus: Borderless/windowed mode avoids fullscreen black screens and cursor traps.".into(),
            ),
            _ => (
                find_tok(&["-borderless", "-noborder"]),
                "Pick one presentation mode, or keep Default to manage it in-game.".into(),
            ),
        },
        ExclusiveGroup::FrameLimiter => match goal {
            GuideGoal::LowPower => (
                Some(0),
                "Low Power focus: Capping frame rate is the single highest-impact thermal & battery win.".into(),
            ),
            _ => (
                None,
                "Optional: Choose a single external frame limiter if the game lacks an in-game cap.".into(),
            ),
        },
        ExclusiveGroup::SyncPrimitive => match goal {
            GuideGoal::Troubleshoot => (
                find_tok(&["no_fsync"]),
                "Stability focus: Try disabling Fsync first if the game hangs or deadlocks randomly.".into(),
            ),
            _ => (None, "Keep Default unless diagnosing deadlocks or audio timing bugs.".into()),
        },
        ExclusiveGroup::DisplayBackend => (
            options.iter().position(|o| o.goal_affinities.contains(&goal)),
            "Choose at most one display path so compositors don't conflict.".into(),
        ),
        ExclusiveGroup::HdrMode => (
            options.iter().position(|o| o.goal_affinities.contains(&goal)),
            "Pick one HDR path matched to your chosen compositor.".into(),
        ),
    }
}

/// Parse ANY raw Steam launch options string into structured 1-click toggle chips.
/// Manually typed flags, env vars, and wrappers automatically become toggleable chips
/// with rich documentation and mutual-exclusion awareness.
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
                } else if w == "taskset" && i + 2 < words.len() && words[i + 1] == "-c" {
                    i += 3;
                    split_at = i;
                } else if w == "gamescope" {
                    i += 1;
                    let has_sep = words[i..].iter().any(|tok| tok == "--");
                    if has_sep {
                        while i < words.len() && words[i] != "--" {
                            i += 1;
                        }
                        if i < words.len() && words[i] == "--" {
                            i += 1;
                        }
                    } else {
                        while i < words.len() {
                            let opt = words[i].as_str();
                            if !opt.starts_with('-') {
                                break;
                            }
                            let takes_val = matches!(
                                opt,
                                "-W" | "-H"
                                    | "-w"
                                    | "-h"
                                    | "-r"
                                    | "-o"
                                    | "-S"
                                    | "-F"
                                    | "-O"
                                    | "-Y"
                                    | "--backend"
                                    | "--scaler"
                                    | "--filter"
                                    | "--sharpness"
                                    | "--fsr-sharpness"
                                    | "--nis-sharpness"
                                    | "--cursor-scale"
                                    | "--hdr-sdr-content-nits"
                                    | "--hdr-itm-target-nits"
                                    | "--hdr-itm-sdr-nits"
                                    | "--nested-width"
                                    | "--nested-height"
                                    | "--output-width"
                                    | "--output-height"
                                    | "--nested-refresh"
                                    | "--nested-unfocused-refresh"
                                    | "--framerate-limit"
                                    | "--orientation"
                                    | "--max-scale"
                                    | "--prefer-output"
                                    | "--prefer-vk-device"
                                    | "--xwayland-count"
                                    | "--wm-name"
                                    | "--display-index"
                                    | "--default-touch-mode"
                            );
                            i += if takes_val && i + 1 < words.len() { 2 } else { 1 };
                        }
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
            let doc = lookup_token_doc(TokenKind::EnvVar, w);
            out.push(LaunchToggle {
                id: format!("env:{key}"),
                label: key.to_string(),
                kind: TokenKind::EnvVar,
                raw_token: w.clone(),
                description: doc.summary,
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                exclusive_group: doc.exclusive_group,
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
            let doc = lookup_token_doc(TokenKind::Wrapper, &raw_gs);
            out.push(LaunchToggle {
                id: "wrap:gamescope".into(),
                label: doc.label,
                kind: TokenKind::Wrapper,
                raw_token: raw_gs,
                description: doc.summary,
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                exclusive_group: doc.exclusive_group,
                enabled: true,
            });
        } else if w == "strangle" && i + 1 < pre.len() {
            let raw_st = format!("strangle {}", pre[i + 1]);
            let doc = lookup_token_doc(TokenKind::Wrapper, &raw_st);
            out.push(LaunchToggle {
                id: "wrap:strangle".into(),
                label: format!("libstrangle ({})", pre[i + 1]),
                kind: TokenKind::Wrapper,
                raw_token: raw_st,
                description: doc.summary,
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                exclusive_group: doc.exclusive_group,
                enabled: true,
            });
            i += 2;
        } else if w == "taskset" && i + 2 < pre.len() && pre[i + 1] == "-c" {
            let raw_ts = format!("taskset -c {}", pre[i + 2]);
            out.push(LaunchToggle {
                id: "wrap:taskset".into(),
                label: format!("P-Core Pin ({})", pre[i + 2]),
                kind: TokenKind::Wrapper,
                raw_token: raw_ts,
                description: "Pins game & VKD3D/Proton threads to specific CPU cores (e.g. Performance Cores on hybrid Intel CPUs).".into(),
                when_to_use: "Use on hybrid Intel CPUs (12th/13th/14th gen) to prevent Linux EEVDF scheduling render threads onto slower E-cores.".into(),
                tradeoff: Some("Restricts game & background shader threads to the specified core mask.".into()),
                exclusive_group: None,
                enabled: true,
            });
            i += 3;
        } else {
            let doc = lookup_token_doc(TokenKind::Wrapper, w);
            out.push(LaunchToggle {
                id: format!("wrap:{w}"),
                label: doc.label,
                kind: TokenKind::Wrapper,
                raw_token: w.clone(),
                description: doc.summary,
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                exclusive_group: doc.exclusive_group,
                enabled: true,
            });
            i += 1;
        }
    }

    let mut j = 0;
    while j < post.len() {
        let w = &post[j];
        let is_known_bool = matches!(
            w.to_ascii_lowercase().as_str(),
            "-fullscreen"
                | "-windowed"
                | "-noborder"
                | "-borderless"
                | "-popupwindow"
                | "-novid"
                | "-dx11"
                | "-dx12"
                | "-d3d11"
                | "-d3d12"
                | "-vulkan"
                | "-gl"
                | "-opengl"
                | "-nosplash"
                | "-skipintro"
                | "-console"
                | "-dev"
                | "-high"
                | "-useallavailablecores"
                | "-nolauncher"
                | "--skip-launcher"
                | "-nojoy"
        );
        let combined = if !is_known_bool
            && (w.starts_with('+') || w.starts_with('-'))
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
        let doc = lookup_token_doc(TokenKind::GameArg, &combined);
        out.push(LaunchToggle {
            id: format!("arg:{key}"),
            label: doc.label,
            kind: TokenKind::GameArg,
            raw_token: combined,
            description: doc.summary,
            when_to_use: doc.when_to_use,
            tradeoff: doc.tradeoff,
            exclusive_group: doc.exclusive_group,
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

fn is_fully_outer_quoted(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if (first != '"' && first != '\'') || s.len() < 2 {
        return false;
    }
    let mut esc = false;
    let mut idx = first.len_utf8();
    for c in chars {
        let next_idx = idx + c.len_utf8();
        if first == '"' && esc {
            esc = false;
            idx = next_idx;
            continue;
        }
        if first == '"' && c == '\\' {
            esc = true;
            idx = next_idx;
            continue;
        }
        if c == first {
            return next_idx == s.len();
        }
        idx = next_idx;
    }
    false
}

/// Quote a shell env token (`KEY=VAL`) if `VAL` contains spaces, semicolons, or shell metacharacters
/// and is not already wrapped in a single matching outer quote pair.
fn quote_env_token_if_needed(raw: &str) -> String {
    let Some((k, v)) = raw.split_once('=') else {
        return raw.to_string();
    };
    let trimmed_v = v.trim();
    let already_quoted = is_fully_outer_quoted(trimmed_v);
    if !already_quoted
        && trimmed_v
            .chars()
            .any(|c| c.is_whitespace() || matches!(c, ';' | '&' | '|' | '$' | '(' | ')'))
    {
        let escaped = trimmed_v.replace('\\', "\\\\").replace('"', "\\\"");
        format!("{k}=\"{escaped}\"")
    } else {
        raw.to_string()
    }
}

/// Canonical wrapper tier for deterministic, crash-free Linux/Steam wrapper pipelines:
/// `0` = outer wrappers that must wrap `gamescope` (`prime-run`, `gamemoderun`),
/// `1` = `gamescope` nested compositor itself,
/// `2` = inner wrappers that must sit AFTER `gamescope --` (`mangohud`, `obs-gamecapture`, `strangle`, etc.).
fn wrapper_pipeline_tier(raw_wrapper: &str) -> u8 {
    let bin = raw_wrapper.split_whitespace().next().unwrap_or("");
    match bin {
        "prime-run" | "nvidia-offload" | "gamemoderun" => 0,
        "gamescope" => 1,
        _ => 2,
    }
}

/// Compose a valid, canonically ordered Steam launch options string from enabled toggle chips:
/// `[EnvVars] [Outer Wrappers: prime-run, gamemoderun] [gamescope ... (--mangoapp) --] [Inner Wrappers: mangohud, obs-gamecapture, strangle] %command% [GameArgs]`.
pub fn compose_launch_string(toggles: &[LaunchToggle]) -> String {
    let mut env_keys: Vec<String> = Vec::new();
    let mut env_map: HashMap<String, String> = HashMap::new();
    let mut wraps: Vec<&str> = Vec::new();
    let mut args: Vec<&str> = Vec::new();

    for t in toggles.iter().filter(|t| t.enabled) {
        match t.kind {
            TokenKind::EnvVar => {
                let key = t
                    .raw_token
                    .split('=')
                    .next()
                    .unwrap_or(&t.raw_token)
                    .to_string();
                if !env_map.contains_key(&key) {
                    env_keys.push(key.clone());
                }
                env_map.insert(key, quote_env_token_if_needed(&t.raw_token));
            }
            TokenKind::Wrapper => wraps.push(t.raw_token.as_str()),
            TokenKind::GameArg => args.push(t.raw_token.as_str()),
        }
    }

    let has_gamescope = wraps.iter().any(|w| wrapper_pipeline_tier(w) == 1);
    let wants_mangohud_wrap = wraps
        .iter()
        .any(|w| w.split_whitespace().next() == Some("mangohud"));
    let wants_mangohud_env = env_map
        .get("MANGOHUD")
        .is_some_and(|v| v.ends_with("=1") || v.ends_with("=\"1\""));
    let fold_mangoapp = has_gamescope && (wants_mangohud_wrap || wants_mangohud_env);

    if fold_mangoapp {
        env_keys.retain(|k| k != "MANGOHUD");
        env_map.remove("MANGOHUD");
    }

    let envs: Vec<String> = env_keys
        .into_iter()
        .filter_map(|k| env_map.remove(&k))
        .collect();

    let mut outer_wraps: Vec<&str> = Vec::new();
    let mut gs_wrap: Option<String> = None;
    let mut inner_wraps: Vec<&str> = Vec::new();

    for w in wraps {
        let bin = w.split_whitespace().next().unwrap_or("");
        if fold_mangoapp && bin == "mangohud" {
            continue;
        }
        match wrapper_pipeline_tier(w) {
            0 => outer_wraps.push(w),
            1 => {
                let mut trimmed = w.trim_end_matches(" --").trim().to_string();
                if fold_mangoapp && !trimmed.contains("--mangoapp") {
                    trimmed.push_str(" --mangoapp");
                }
                gs_wrap = Some(trimmed);
            }
            _ => inner_wraps.push(w),
        }
    }

    // Keep prime-run before gamemoderun deterministically
    outer_wraps.sort_by_key(|w| match w.split_whitespace().next().unwrap_or("") {
        "prime-run" | "nvidia-offload" => 0,
        "gamemoderun" => 1,
        _ => 2,
    });

    if envs.is_empty() && outer_wraps.is_empty() && gs_wrap.is_none() && inner_wraps.is_empty() && args.is_empty() {
        return String::new();
    }
    if envs.is_empty() && outer_wraps.is_empty() && gs_wrap.is_none() && inner_wraps.is_empty() {
        return args.join(" ");
    }

    let mut parts: Vec<String> = Vec::new();
    parts.extend(envs);
    for w in outer_wraps {
        parts.push(w.to_string());
    }
    if let Some(gs) = gs_wrap {
        parts.push(gs);
        parts.push("--".to_string());
    }
    for w in inner_wraps {
        parts.push(w.to_string());
    }
    parts.push("%command%".to_string());
    for a in args {
        parts.push(a.to_string());
    }
    parts.join(" ")
}

/// Capabilities inspected directly from an installed Proton runner's `proton` script on disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProtonCapabilities {
    pub supports_wayland: bool,
    pub supports_ngx_updater: bool,
    pub supports_dlss_upgrade: bool,
    pub supports_nvapi: bool,
    pub supports_ntsync: bool,
    pub is_ge_or_custom: bool,
}

/// Probe a Proton installation directory (or its `proton` binary path) to see which cutting-edge
/// environment flags that specific Proton build actually implements — zero guesswork.
pub fn inspect_proton_capabilities(proton_path: &Path) -> ProtonCapabilities {
    let dir = if proton_path.is_file() {
        proton_path.parent().unwrap_or(proton_path)
    } else {
        proton_path
    };
    let script = if proton_path.is_file() {
        proton_path.to_path_buf()
    } else {
        dir.join("proton")
    };
    let dir_low = dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    let is_ge_or_custom = dir_low.contains("ge-proton")
        || dir_low.contains("cachyos")
        || dir_low.contains("proton-em")
        || dir.join("protonfixes").is_dir();

    let src = fs::read_to_string(&script).unwrap_or_default();
    if src.is_empty() {
        return ProtonCapabilities {
            supports_nvapi: true,
            is_ge_or_custom,
            ..Default::default()
        };
    }

    ProtonCapabilities {
        supports_wayland: src.contains("PROTON_ENABLE_WAYLAND"),
        supports_ngx_updater: src.contains("PROTON_ENABLE_NGX_UPDATER"),
        supports_dlss_upgrade: src.contains("PROTON_DLSS_UPGRADE"),
        supports_nvapi: src.contains("PROTON_ENABLE_NVAPI") || src.contains("dxvk_nvapi") || src.contains("nvapi"),
        supports_ntsync: src.contains("NTSYNC") || src.contains("ntsync"),
        is_ge_or_custom,
    }
}

/// Result of pre-launch hardening & validation of raw Steam/Vapor launch options.
#[derive(Clone, Debug, Default)]
pub struct HardenedLaunch {
    pub env_vars: Vec<(String, String)>,
    pub wrapper_cmd_prefix: String,
    pub game_args: String,
    pub warnings: Vec<String>,
}

/// Harden, validate, and canonically order launch options before execution:
/// - Extracts `KEY=VAL` env vars directly (no `/bin/sh` semicolon splitting or missing-`%command%` crashes)
/// - Verifies wrapper binaries exist on `$PATH` (drops missing wrappers instead of aborting launch)
/// - Validates cutting-edge Proton/DLSS flags against the actual selected Proton script
/// - Resolves known crash pairs (`gamescope` + `PROTON_ENABLE_WAYLAND`, `gamescope` + `mangohud` -> `--mangoapp`)
/// - Ensures `PROTON_ENABLE_NVAPI=1` is present when DLSS DRS / NGX / DLSS_UPGRADE flags are active
pub fn harden_launch_options_for_exec(
    raw: &str,
    proton_bin: Option<&Path>,
    is_native_linux: bool,
    check_path: bool,
) -> HardenedLaunch {
    let mut out = HardenedLaunch::default();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return out;
    }

    let toggles = parse_launch_tokens(trimmed);
    let caps = proton_bin.map(inspect_proton_capabilities);

    let mut env_order: Vec<String> = Vec::new();
    let mut env_map: HashMap<String, String> = HashMap::new();
    let mut outer_wraps: Vec<String> = Vec::new();
    let mut gs_wrap: Option<String> = None;
    let mut inner_wraps: Vec<String> = Vec::new();
    let mut args: Vec<String> = Vec::new();

    for t in toggles {
        if !t.enabled {
            continue;
        }
        match t.kind {
            TokenKind::EnvVar => {
                let Some((k_raw, v_raw)) = t.raw_token.split_once('=') else {
                    continue;
                };
                let k = k_raw.trim().to_string();
                let v = v_raw
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                if is_native_linux
                    && (k.starts_with("PROTON_")
                        || k.starts_with("DXVK_")
                        || k.starts_with("VKD3D_")
                        || k == "WINEDLLOVERRIDES")
                {
                    out.warnings
                        .push(format!("Skipped Proton-only env `{k}` on Native Linux binary"));
                    continue;
                }
                if let Some(ref c) = caps {
                    if k == "PROTON_ENABLE_WAYLAND" && v != "0" && !c.supports_wayland {
                        out.warnings.push(
                            "Dropped PROTON_ENABLE_WAYLAND=1 (selected Proton build does not support native Wayland)"
                                .into(),
                        );
                        continue;
                    }
                    if k == "PROTON_DLSS_UPGRADE" && v != "0" && !c.supports_dlss_upgrade {
                        out.warnings.push(
                            "Dropped PROTON_DLSS_UPGRADE=1 (selected Proton build lacks DLSS upgrade hook; use GE-Proton/CachyOS)"
                                .into(),
                        );
                        continue;
                    }
                    if k == "PROTON_ENABLE_NGX_UPDATER" && v != "0" && !c.supports_ngx_updater {
                        out.warnings.push(
                            "Dropped PROTON_ENABLE_NGX_UPDATER=1 (selected Proton build does not implement NGX updater)"
                                .into(),
                        );
                        continue;
                    }
                }
                if !env_map.contains_key(&k) {
                    env_order.push(k.clone());
                }
                env_map.insert(k, v);
            }
            TokenKind::Wrapper => {
                let bin = t.raw_token.split_whitespace().next().unwrap_or("");
                if check_path && !bin.is_empty() && !cmd_exists(bin) {
                    out.warnings.push(format!(
                        "Dropped missing wrapper `{bin}` (not installed on PATH)"
                    ));
                    continue;
                }
                match wrapper_pipeline_tier(&t.raw_token) {
                    0 => outer_wraps.push(t.raw_token),
                    1 => gs_wrap = Some(t.raw_token.trim_end_matches(" --").trim().to_string()),
                    _ => inner_wraps.push(t.raw_token),
                }
            }
            TokenKind::GameArg => args.push(t.raw_token),
        }
    }

    // Conflict hardening: Gamescope + PROTON_ENABLE_WAYLAND=1 crashes/black-screens on nested compositor
    if gs_wrap.is_some() && env_map.get("PROTON_ENABLE_WAYLAND").is_some_and(|v| v != "0") {
        env_map.remove("PROTON_ENABLE_WAYLAND");
        env_order.retain(|k| k != "PROTON_ENABLE_WAYLAND");
        out.warnings.push(
            "Disabled PROTON_ENABLE_WAYLAND=1 while Gamescope is active (prevents nested compositor crash)"
                .into(),
        );
    }

    // Conflict hardening: Gamescope + MangoHud -> use `--mangoapp` instead of wrapping gamescope
    if let Some(ref mut gs) = gs_wrap {
        let had_mh_wrap = inner_wraps
            .iter()
            .any(|w| w.split_whitespace().next() == Some("mangohud"));
        let had_mh_env = env_map.get("MANGOHUD").is_some_and(|v| v == "1");
        if had_mh_wrap || had_mh_env {
            inner_wraps.retain(|w| w.split_whitespace().next() != Some("mangohud"));
            env_map.remove("MANGOHUD");
            env_order.retain(|k| k != "MANGOHUD");
            if !gs.contains("--mangoapp") {
                gs.push_str(" --mangoapp");
            }
            out.warnings
                .push("Converted MangoHud + Gamescope into `gamescope --mangoapp`".into());
        }
    }

    // Dependency hardening: DLSS cutting-edge overrides need PROTON_ENABLE_NVAPI=1
    if !is_native_linux {
        let wants_dlss_override = env_map.contains_key("PROTON_ENABLE_NGX_UPDATER")
            || env_map.contains_key("PROTON_DLSS_UPGRADE")
            || env_map.contains_key("DXVK_NVAPI_DRS_SETTINGS");
        if wants_dlss_override && !env_map.contains_key("PROTON_ENABLE_NVAPI") {
            env_order.push("PROTON_ENABLE_NVAPI".into());
            env_map.insert("PROTON_ENABLE_NVAPI".into(), "1".into());
            out.warnings.push(
                "Auto-added PROTON_ENABLE_NVAPI=1 (required by DLSS NGX/DRS/Upgrade overrides)"
                    .into(),
            );
        }
    }

    outer_wraps.sort_by_key(|w| match w.split_whitespace().next().unwrap_or("") {
        "prime-run" | "nvidia-offload" => 0,
        "gamemoderun" => 1,
        _ => 2,
    });

    let mut prefix_parts: Vec<String> = Vec::new();
    prefix_parts.extend(outer_wraps);
    if let Some(gs) = gs_wrap {
        prefix_parts.push(gs);
        prefix_parts.push("--".to_string());
    }
    prefix_parts.extend(inner_wraps);

    out.env_vars = env_order
        .into_iter()
        .filter_map(|k| env_map.remove(&k).map(|v| (k, v)))
        .collect();
    out.wrapper_cmd_prefix = prefix_parts.join(" ");
    out.game_args = args.join(" ");
    out
}

/// Result of shallow local install directory inspection (mod loaders, proxy DLLs, engines, launchers, upscaler DLLs).
#[derive(Clone, Debug, Default)]
pub struct LocalGameInspection {
    pub suggestions: Vec<LaunchSuggestion>,
    pub detected_engine: Option<String>,
    pub detected_middleware: Vec<String>,
    pub detected_mod_loaders: Vec<String>,
    pub has_reshade_or_renodx: bool,
}

/// Dynamically discover launch options & quirks across 4 live sources (zero hardcoded games):
/// 1. Local install directory inspection (proxy DLLs, mod loaders, 11+ engines, 3rd-party launchers, DLSS/FSR/XeSS DLLs)
/// 2. `Open-Wine-Components/umu-protonfixes` (`gamefixes-steam/<appid>.py`, following Git symlinks,
///    extracting multi-line comments & docstrings, `set_environment`, `append_argument`, `winedll_override`, `set_dxvk_option`)
/// 3. PCGamingWiki public MediaWiki API (`action=parse&redirects=1` + `opensearch` fallback):
///    extracts `{{API}}` supported APIs, `{{Video}}` HDR/upscaling/ultrawide, engine, command-line flags & `KEY=VAL %command%`
/// 4. ProtonDB summary API (`api/v1/reports/summaries/<appid>.json`) for live compatibility tier
pub fn fetch_dynamic_launch_intel(
    appid: u32,
    title: &str,
    install_path: Option<&Path>,
    sys: &SystemLaunchProfile,
    is_native_linux: bool,
) -> GameLaunchIntel {
    let mut intel = GameLaunchIntel::default();
    let mut seen_ids: HashSet<String> = HashSet::new();

    // 1. Live local install inspection (never cached — reacts immediately to dropped mod DLLs!)
    let mut detected_engine = None;
    let mut has_dlss = false;
    let mut has_local_reshade_or_renodx = false;
    if let Some(dir) = install_path {
        if dir.is_dir() {
            let local = inspect_local_game_quirks(dir, sys, is_native_linux);
            detected_engine = local.detected_engine;
            has_dlss = local.detected_middleware.iter().any(|m| m.contains("DLSS"));
            has_local_reshade_or_renodx = local.has_reshade_or_renodx;
            intel.detected_middleware = local.detected_middleware;
            intel.detected_mod_loaders = local.detected_mod_loaders;
            for s in local.suggestions {
                if seen_ids.insert(s.id.clone()) {
                    intel.suggestions.push(s);
                }
            }
        }
    }

    // 2. Live ProtonDB summary tier + Valve Steam Deck Compatibility Report (cached 14d)
    intel.protondb_tier = fetch_protondb_tier(appid);
    intel.deck_compat = fetch_deck_compat_report(appid);

    if let Some(ref dc) = intel.deck_compat {
        if dc.has_anticheat_issue {
            intel.advisories.push(
                "Valve Deck Report: anti-cheat restrictions detected — avoid experimental Vulkan layers / DLL overrides online."
                    .into(),
            );
        }
        if dc.requires_launcher {
            intel.advisories.push(
                "Valve Deck Report: uses a third-party launcher — official Steam is recommended unless a skip-launcher flag works."
                    .into(),
            );
        } else if dc.requires_online {
            intel.advisories.push(
                "Valve Deck Report: requires an active internet connection / external account (Full Steam recommended)."
                    .into(),
            );
        }
        if dc.needs_manual_gfx {
            intel.advisories.push(
                "Valve Deck Report: default graphics settings may need manual tuning (consider Low Power / FPS cap on portables)."
                    .into(),
            );
        }
        if dc.small_text && sys.is_battery_device {
            intel.advisories.push(
                "Valve Deck Report: small in-game text on portable displays — Gamescope scaling can help legibility."
                    .into(),
            );
        }
    }

    // 3. Upstream cached or live `umu-protonfixes` (+ Lutris fallback) + PCGamingWiki discovery
    let (upstream, pcgw_caps, cached_advisories) =
        if let Some((cached, caps, adv)) = read_cached_suggestions(appid) {
            if detected_engine.is_none() {
                detected_engine = caps.engine.clone();
            }
            (cached, caps, adv)
        } else {
            let mut fetched = Vec::new();
            let mut up_seen: HashSet<String> = HashSet::new();
            let mut caps = PcgwCapabilities::default();
            let mut adv = Vec::new();
            let mut got_protonfix = false;

            // 3a. `umu-protonfixes` (only relevant for Windows/Proton titles)
            if !is_native_linux {
                if let Some(py_src) = fetch_umu_protonfix_following_symlinks(appid) {
                    let (pf_sugs, pf_adv) = parse_umu_protonfixes_full(&py_src);
                    if !pf_sugs.is_empty() || !pf_adv.is_empty() {
                        got_protonfix = true;
                    }
                    for s in pf_sugs {
                        if up_seen.insert(s.id.clone()) {
                            fetched.push(s);
                        }
                    }
                    adv.extend(pf_adv);
                }

                // 3b. Lutris Installers API secondary fallback when `umu-protonfixes` has no entry
                if !got_protonfix {
                    if let Some(lutris_json) = fetch_lutris_installers(title) {
                        let (l_sugs, l_adv) = parse_lutris_installers_json(&lutris_json);
                        for s in l_sugs {
                            if up_seen.insert(s.id.clone()) {
                                fetched.push(s);
                            }
                        }
                        adv.extend(l_adv);
                    }
                }
            }

            // 3c. PCGamingWiki public wikitext parser (flags, env vars, API capabilities, HDR/Engine/Upscaling)
            if let Some(wikitext) = fetch_pcgw_wikitext(title) {
                let (pcgw_sugs, parsed_caps) =
                    parse_pcgw_wikitext_full(&wikitext, sys, is_native_linux);
                if detected_engine.is_none() {
                    detected_engine = parsed_caps.engine.clone();
                }
                caps = parsed_caps;
                for s in pcgw_sugs {
                    if up_seen.insert(s.id.clone()) {
                        fetched.push(s);
                    }
                }
            }

            if caps.engine.is_none() {
                caps.engine = detected_engine.clone();
            }
            write_cached_suggestions(appid, &fetched, &caps, &adv);
            (fetched, caps, adv)
        };

    for a in cached_advisories {
        if !intel.advisories.contains(&a) {
            intel.advisories.push(a);
        }
    }

    if pcgw_caps.native_hdr {
        intel.native_hdr_confirmed = true;
    }
    if pcgw_caps.has_dlss && !has_dlss {
        has_dlss = true;
        intel.detected_middleware.push("DLSS (PCGW)".into());
    }

    // Apply upstream fixes & PCGamingWiki capabilities FIRST so confirmed Native HDR always takes priority.
    for s in upstream {
        // Filter out Proton-only cached items if user switched this game to Native Linux
        if is_native_linux
            && s.kind == TokenKind::EnvVar
            && (s.id.starts_with("env:PROTON_")
                || s.id.starts_with("env:DXVK_")
                || s.id.starts_with("env:VKD3D_")
                || s.id == "env:WINEDLLOVERRIDES")
        {
            continue;
        }
        if seen_ids.insert(s.id.clone()) {
            intel.suggestions.push(s);
        }
    }

    // 3d. Curated RenoDX community HDR mod database (weekly cached single-file lookup)
    // Only propose `DXVK_HDR=1` for RenoDX when ReShade/RenoDX is actually detected locally;
    // otherwise surface it strictly as an advisory so users aren't misled into expecting automatic HDR.
    if !is_native_linux {
        if let Some(status) = lookup_renodx_hdr(title) {
            intel.renodx_hdr = Some(status.clone());
            if pcgw_caps.native_hdr {
                intel.advisories.push(format!(
                    "{status}: optional community ReShade add-on can refine native HDR tone-mapping (disable AutoHDR/RTX HDR)."
                ));
            } else if has_local_reshade_or_renodx {
                intel.advisories.push(format!(
                    "{status}: ReShade/RenoDX detected in this game's folder (disable AutoHDR/RTX HDR to avoid double tonemapping)."
                ));
                if sys.hdr_capable && seen_ids.insert("env:DXVK_HDR".into()) {
                    let doc = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
                    intel.suggestions.push(LaunchSuggestion {
                        id: "env:DXVK_HDR".into(),
                        label: "RenoDX ReShade HDR (DXVK_HDR=1)".into(),
                        kind: TokenKind::EnvVar,
                        default_token: "DXVK_HDR=1".into(),
                        description: "ReShade/RenoDX files detected locally and your display supports HDR. Enables DXVK/VKD3D HDR10 output for your installed RenoDX mod.".into(),
                        when_to_use: "Enable when using your installed ReShade (Add-on edition) + RenoDX .addon64 mod on an HDR display.".into(),
                        tradeoff: doc.tradeoff,
                        source: "Local ReShade + RenoDX".into(),
                        category: SuggestionCategory::Recommended,
                        exclusive_group: None,
                        goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::Balanced],
                        customizable: false,
                    });
                }
            } else {
                intel.advisories.push(format!(
                    "{status} mod available (not installed): requires manually installing ReShade (Add-on edition) + the RenoDX .addon64 in the game folder before enabling DXVK_HDR=1."
                ));
            }
        }
    }

    // 4. Hardware-matched DLSS / NVAPI recommendations backed by real evidence (local DLL or PCGW)
    if !is_native_linux && has_dlss && sys.gpu_vendor == "NVIDIA" {
        if seen_ids.insert("env:PROTON_ENABLE_NVAPI".into()) {
            let doc = lookup_token_doc(TokenKind::EnvVar, "PROTON_ENABLE_NVAPI=1");
            intel.suggestions.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_NVAPI".into(),
                label: "Enable NVIDIA NVAPI / DLSS".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_NVAPI=1".into(),
                description: "Confirmed DLSS support for this title and an NVIDIA GPU on your system. Exposes NVAPI so DLSS and Reflex unlock in-game.".into(),
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                source: "Detected DLSS + NVIDIA".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: false,
            });
        }
        if seen_ids.insert("env:PROTON_ENABLE_NGX_UPDATER".into()) {
            intel.suggestions.push(LaunchSuggestion {
                id: "env:PROTON_ENABLE_NGX_UPDATER".into(),
                label: "Auto-Update DLSS DLLs (NGX)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_ENABLE_NGX_UPDATER=1".into(),
                description: "Lets Proton automatically pull newer NVIDIA NGX/DLSS runtime DLLs for sharper upscaling and cleaner motion.".into(),
                when_to_use: "Recommended for DLSS games on NVIDIA RTX GPUs (Proton Experimental / GE-Proton).".into(),
                tradeoff: Some("Needs internet access on the first DLL update; safe to leave enabled afterward.".into()),
                source: "Detected DLSS + NVIDIA".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: false,
            });
        }
        if seen_ids.insert("env:PROTON_DLSS_UPGRADE".into()) {
            intel.suggestions.push(LaunchSuggestion {
                id: "env:PROTON_DLSS_UPGRADE".into(),
                label: "Cutting-Edge DLSS 4 Upgrade (Proton)".into(),
                kind: TokenKind::EnvVar,
                default_token: "PROTON_DLSS_UPGRADE=1".into(),
                description: "Auto-upgrades this game's DLSS binaries to NVIDIA's newest DLSS 4 Transformer model at launch (auto-validated against your selected Proton build).".into(),
                when_to_use: "Best image clarity & motion stability on RTX GPUs with GE-Proton / Proton-CachyOS.".into(),
                tradeoff: Some("Avoid in strict anti-cheat multiplayer; Vapor strips it automatically if your Proton lacks the hook.".into()),
                source: "Detected DLSS + NVIDIA".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: false,
            });
        }
        if seen_ids.insert("env:DXVK_NVAPI_DRS_SETTINGS".into()) {
            intel.suggestions.push(LaunchSuggestion {
                id: "env:DXVK_NVAPI_DRS_SETTINGS".into(),
                label: "NVIDIA DLSS Latest Preset (DRS)".into(),
                kind: TokenKind::EnvVar,
                default_token: "DXVK_NVAPI_DRS_SETTINGS=\"NGX_DLSS_SR_OVERRIDE=on,NGX_DLSS_RR_OVERRIDE=on,NGX_DLSS_FG_OVERRIDE=on,NGX_DLSS_SR_OVERRIDE_RENDER_PRESET_SELECTION=render_preset_latest\"".into(),
                description: "Forces NVIDIA's latest DLSS Super Resolution, Ray Reconstruction & Frame Gen Transformer preset via dxvk-nvapi.".into(),
                when_to_use: "Pair with PROTON_ENABLE_NVAPI=1 on NVIDIA driver 570+ for cutting-edge DLSS Transformer presets.".into(),
                tradeoff: Some("Requires NVIDIA 570+ driver and modern dxvk-nvapi; disable if a title crashes on startup.".into()),
                source: "Detected DLSS + NVIDIA".into(),
                category: SuggestionCategory::Recommended,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::FpsLatency, GuideGoal::Balanced],
                customizable: true,
            });
        }
    }

    // 5. Engine-documented standard options filtered by PCGamingWiki verified API capabilities
    if let Some(ref eng) = detected_engine {
        for s in engine_standard_options(eng, sys, &pcgw_caps, is_native_linux) {
            if seen_ids.insert(s.id.clone()) {
                intel.suggestions.push(s);
            }
        }
    }

    intel.detected_engine = detected_engine;
    let installed_runtimes = crate::steam::discover_proton_runtimes();
    intel.recommended_proton = recommend_best_proton(
        is_native_linux,
        intel.deck_compat.as_ref(),
        &intel.advisories,
        install_path,
        &installed_runtimes,
    );
    if let Some(ref rec) = intel.recommended_proton {
        intel.advisories.push(format!(
            "Recommended Proton: {} — {}",
            rec.preferred_runtime, rec.reason
        ));
    }

    // 6. 3-Signal Pre-Launch Classifier (Signals A: local PE/symbols, B: host/GPU/scale, C: PCGW Cargo)
    let bin_sig = install_path
        .map(crate::launch_classifier::scan_local_binary_signals)
        .unwrap_or_default();
    let pcgw_cargo = crate::launch_classifier::fetch_pcgw_cargo_capabilities(appid)
        .unwrap_or_else(|| crate::launch_classifier::PcgwCapabilities {
            video_hdr: if intel.native_hdr_confirmed {
                Some(true)
            } else {
                None
            },
            steam_input: None,
        });
    intel.classification = Some(crate::launch_classifier::classify_launch_route(
        sys,
        bin_sig,
        pcgw_cargo,
        is_native_linux,
    ));
    intel
}

/// Inspect the local game directory (shallow, fast, non-recursive) for:
/// - 15 Windows mod-loader / upscaler proxy DLLs (`dinput8`, `dxgi`, `winhttp`, `version`, `nvngx`, etc.)
/// - Known mod frameworks (`BepInEx`, `MelonLoader`, `REFramework`, `Special K`, `SKSE64`/`F4SE`/`SFSE`)
/// - 11+ engines (`Unity`, `Unreal Engine`, `Source / Source 2`, `Godot`, `RE Engine`, `Creation Engine`, `REDengine`, `id Tech`, `Ren'Py`, `RPG Maker`, `Java / JVM`)
/// - Third-party publisher launchers (`REDprelauncher`, `LariLauncher`, `dowser`, `LauncherPatcher`)
/// - Native upscaler middleware DLLs (`nvngx_dlss`, `nvngx_dlssg`, `amd_fidelityfx_dx12`, `libxess`)
pub fn inspect_local_game_quirks(
    install_dir: &Path,
    _sys: &SystemLaunchProfile,
    is_native_linux: bool,
) -> LocalGameInspection {
    let mut res = LocalGameInspection::default();
    let mut found_proxies: Vec<String> = Vec::new();
    let mut saw_red_launcher = false;
    let mut saw_larian_launcher = false;
    let mut saw_generic_launcher = false;

    const PROXY_DLLS: &[&str] = &[
        "dinput8.dll",
        "dxgi.dll",
        "version.dll",
        "winmm.dll",
        "winhttp.dll",
        "dsound.dll",
        "d3d11.dll",
        "d3d12.dll",
        "d3d9.dll",
        "dbghelp.dll",
        "xinput1_3.dll",
        "xinput1_4.dll",
        "bink2w64.dll",
        "msacm32.dll",
        "nvngx.dll",
    ];

    let mut scan_dirs = vec![install_dir.to_path_buf()];
    for sub in [
        "Game",
        "bin",
        "bin/x64",
        "bin/x64_dx12",
        "bin/x64_vk",
        "x64",
        "Binaries/Win64",
        "Engine/Binaries/Win64",
        "game/bin/win64",
        "game/bin/linuxsteamrt64",
        "Data",
        "Launcher",
    ] {
        let p = install_dir.join(sub);
        if p.is_dir() {
            scan_dirs.push(p);
        }
    }

    // Check recognizable mod-loader directories directly
    if install_dir.join("BepInEx").is_dir() {
        res.detected_mod_loaders.push("BepInEx".into());
    }
    if install_dir.join("MelonLoader").is_dir() {
        res.detected_mod_loaders.push("MelonLoader".into());
    }
    if install_dir.join("reframework").is_dir() {
        res.detected_mod_loaders.push("REFramework".into());
    }
    if install_dir.join("renpy").is_dir() && res.detected_engine.is_none() {
        res.detected_engine = Some("Ren'Py".into());
    }
    if (install_dir.join("www/js/rpg_core.js").is_file()
        || install_dir.join("js/rmmz_core.js").is_file())
        && res.detected_engine.is_none()
    {
        res.detected_engine = Some("RPG Maker".into());
    }
    if (install_dir.join("jre").is_dir() || install_dir.join("jre64").is_dir())
        && res.detected_engine.is_none()
    {
        res.detected_engine = Some("Java / JVM".into());
    }
    if install_dir.join("archive/pc/content").is_dir() && res.detected_engine.is_none() {
        res.detected_engine = Some("REDengine".into());
    }

    for dir in &scan_dirs {
        let Ok(rd) = fs::read_dir(dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let fname = entry.file_name();
            let s = fname.to_string_lossy();
            let low = s.to_lowercase();
            let path = entry.path();

            if path.is_dir() {
                if low.ends_with("_data") && res.detected_engine.is_none() {
                    res.detected_engine = Some("Unity".into());
                } else if low == "engine" && path.join("Binaries").is_dir() {
                    res.detected_engine = Some("Unreal Engine".into());
                } else if low == "larilauncher" {
                    saw_larian_launcher = true;
                } else if low == "reshade-shaders" {
                    res.has_reshade_or_renodx = true;
                    if !res.detected_mod_loaders.iter().any(|m| m == "ReShade") {
                        res.detected_mod_loaders.push("ReShade".into());
                    }
                }
            } else {
                // Engine signatures
                if low == "unityplayer.dll" || low == "unityplayer.so" {
                    res.detected_engine = Some("Unity".into());
                } else if low.ends_with("-win64-shipping.exe") {
                    res.detected_engine = Some("Unreal Engine".into());
                } else if low == "libtier0.so" || low == "tier0.dll" {
                    res.detected_engine = Some("Source / Source 2".into());
                } else if (low.ends_with(".pck") && res.detected_engine.is_none())
                    || low.contains("godot") && (low.ends_with(".exe") || low.ends_with(".x86_64"))
                {
                    if low.contains("godot") || install_dir.join("project.godot").is_file() {
                        res.detected_engine = Some("Godot".into());
                    }
                } else if low.starts_with("re_chunk_") && low.ends_with(".pak") {
                    res.detected_engine = Some("RE Engine".into());
                } else if (low.ends_with(".esm") || low == "skyrimse.exe" || low == "fallout4.exe" || low == "starfield.exe")
                    && res.detected_engine.is_none()
                {
                    res.detected_engine = Some("Creation Engine".into());
                } else if low == "redprelauncher.exe" {
                    saw_red_launcher = true;
                    if res.detected_engine.is_none() {
                        res.detected_engine = Some("REDengine".into());
                    }
                } else if low == "dowser.exe" || low == "launcherpatcher.exe" {
                    saw_generic_launcher = true;
                } else if low.contains("idtech") || low == "doometernalx64vk.exe" {
                    res.detected_engine = Some("id Tech".into());
                } else if low.starts_with("frostbite") && res.detected_engine.is_none() {
                    res.detected_engine = Some("Frostbite".into());
                }

                // Mod framework binaries
                if low == "specialk64.dll" || low == "specialk32.dll" {
                    if !res.detected_mod_loaders.iter().any(|m| m == "Special K") {
                        res.detected_mod_loaders.push("Special K".into());
                    }
                } else if low.starts_with("skse64_loader")
                    || low.starts_with("f4se_loader")
                    || low.starts_with("sfse_loader")
                {
                    if !res.detected_mod_loaders.iter().any(|m| m == "Script Extender") {
                        res.detected_mod_loaders.push("Script Extender".into());
                    }
                } else if low == "optiscaler.ini" || low == "nvngx.dll" {
                    if !res.detected_mod_loaders.iter().any(|m| m == "OptiScaler") {
                        res.detected_mod_loaders.push("OptiScaler".into());
                    }
                } else if low == "reshade.ini" || low == "reshade.log" {
                    res.has_reshade_or_renodx = true;
                    if !res.detected_mod_loaders.iter().any(|m| m == "ReShade") {
                        res.detected_mod_loaders.push("ReShade".into());
                    }
                } else if low.ends_with(".addon64") || low.ends_with(".addon32") {
                    res.has_reshade_or_renodx = true;
                    let label = if low.contains("renodx") { "RenoDX" } else { "ReShade Add-on" };
                    if !res.detected_mod_loaders.iter().any(|m| m == label) {
                        res.detected_mod_loaders.push(label.into());
                    }
                }

                // Upscaler / middleware detection
                if low == "nvngx_dlss.dll" && !res.detected_middleware.iter().any(|m| m == "DLSS") {
                    res.detected_middleware.push("DLSS".into());
                } else if low == "nvngx_dlssg.dll"
                    && !res.detected_middleware.iter().any(|m| m == "DLSS Frame Gen")
                {
                    res.detected_middleware.push("DLSS Frame Gen".into());
                } else if (low.contains("fidelityfx") || low.starts_with("ffx_fsr"))
                    && !res.detected_middleware.iter().any(|m| m == "FSR")
                {
                    res.detected_middleware.push("FSR".into());
                } else if low == "libxess.dll"
                    && !res.detected_middleware.iter().any(|m| m == "XeSS")
                {
                    res.detected_middleware.push("XeSS".into());
                }

                // Proxy DLLs requiring WINEDLLOVERRIDES under Proton
                // Note: `bink2w64.dll` ships stock with many games; only treat it as a mod proxy
                // when `bink2w64_.dll` (the renamed original used by DLL Plugin Loader) is also present.
                if !is_native_linux && PROXY_DLLS.contains(&low.as_str()) {
                    if low == "bink2w64.dll" && !dir.join("bink2w64_.dll").is_file() {
                        continue;
                    }
                    let stem = low.trim_end_matches(".dll").to_string();
                    if !found_proxies.contains(&stem) {
                        found_proxies.push(stem);
                    }
                }
            }
        }
    }

    if !found_proxies.is_empty() && !is_native_linux {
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
        let loader_note = if res.detected_mod_loaders.is_empty() {
            String::new()
        } else {
            format!(" ({} detected)", res.detected_mod_loaders.join(", "))
        };
        res.suggestions.push(LaunchSuggestion {
            id: "env:WINEDLLOVERRIDES".into(),
            label: format!("Mod Loader DLL Override ({dll_list})"),
            kind: TokenKind::EnvVar,
            default_token: format!("WINEDLLOVERRIDES=\"{override_val}\""),
            description: format!(
                "Detected local proxy DLL(s) ({dll_list}){loader_note} in this game's folder. Proton ignores mod-loader/ReShade/OptiScaler DLLs unless WINEDLLOVERRIDES is set to native,builtin."
            ),
            when_to_use: "Enable whenever you have local mods, BepInEx, REFramework, ReShade, or OptiScaler installed in this folder.".into(),
            tradeoff: Some("Outdated mod DLLs after a game patch can cause startup crashes until updated or disabled.".into()),
            source: "Local Install Scan".into(),
            category: SuggestionCategory::Fix,
            exclusive_group: None,
            goal_affinities: vec![
                GuideGoal::Balanced,
                GuideGoal::FpsLatency,
                GuideGoal::VisualQuality,
                GuideGoal::LowPower,
                GuideGoal::Troubleshoot,
            ],
            customizable: true,
        });
    }

    if saw_red_launcher || saw_larian_launcher {
        let (tok, who) = if saw_red_launcher {
            ("--launcher-skip", "CDPR REDlauncher")
        } else {
            ("--skip-launcher", "Larian Launcher")
        };
        let doc = lookup_token_doc(TokenKind::GameArg, tok);
        res.suggestions.push(LaunchSuggestion {
            id: format!("arg:{tok}"),
            label: format!("Skip {who} ({tok})"),
            kind: TokenKind::GameArg,
            default_token: tok.into(),
            description: format!("Detected {who} in the game folder. {tok} boots directly into the game executable."),
            when_to_use: doc.when_to_use,
            tradeoff: doc.tradeoff,
            source: "Local Install Scan".into(),
            category: SuggestionCategory::Recommended,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced, GuideGoal::FpsLatency, GuideGoal::LowPower, GuideGoal::Troubleshoot],
            customizable: false,
        });
    } else if saw_generic_launcher {
        let doc = lookup_token_doc(TokenKind::GameArg, "--skip-launcher");
        res.suggestions.push(LaunchSuggestion {
            id: "arg:--skip-launcher".into(),
            label: "Skip Publisher Launcher (--skip-launcher)".into(),
            kind: TokenKind::GameArg,
            default_token: "--skip-launcher".into(),
            description: "Detected a bundled third-party launcher in this folder. Many publisher launchers honor `--skip-launcher`.".into(),
            when_to_use: doc.when_to_use,
            tradeoff: Some("Not every publisher launcher accepts `--skip-launcher`; toggle off if the game ignores it.".into()),
            source: "Local Install Scan".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced, GuideGoal::LowPower],
            customizable: true,
        });
    }

    res
}

/// Engine-documented flags surfaced dynamically ONLY when that engine was detected on disk or via PCGW,
/// and filtered by PCGamingWiki verified API support so we never suggest unsupported renderers.
fn engine_standard_options(
    engine: &str,
    sys: &SystemLaunchProfile,
    caps: &PcgwCapabilities,
    is_native_linux: bool,
) -> Vec<LaunchSuggestion> {
    let low = engine.to_lowercase();
    let mut out = Vec::new();

    if low.contains("unity") {
        if caps.supports_vulkan != Some(false) {
            let d = lookup_token_doc(TokenKind::GameArg, "-force-vulkan");
            out.push(LaunchSuggestion {
                id: "arg:-force-vulkan".into(),
                label: "Force Vulkan (-force-vulkan)".into(),
                kind: TokenKind::GameArg,
                default_token: "-force-vulkan".into(),
                description: "Unity engine flag: runs Unity's native Vulkan renderer instead of DirectX/OpenGL.".into(),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Detected Unity Engine".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::LowPower],
                customizable: false,
            });
        }
        if !is_native_linux && caps.supports_d3d11 != Some(false) {
            let d = lookup_token_doc(TokenKind::GameArg, "-force-d3d11");
            out.push(LaunchSuggestion {
                id: "arg:-force-d3d11".into(),
                label: "Force DirectX 11 (-force-d3d11)".into(),
                kind: TokenKind::GameArg,
                default_token: "-force-d3d11".into(),
                description: "Unity engine flag: forces DirectX 11 (DXVK) instead of DX12/Vulkan.".into(),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Detected Unity Engine".into(),
                category: SuggestionCategory::Troubleshoot,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::Troubleshoot],
                customizable: false,
            });
        }
        out.push(LaunchSuggestion {
            id: "arg:-screen-width".into(),
            label: format!("Custom Resolution (-screen-width {} -screen-height {})", sys.monitor_w, sys.monitor_h),
            kind: TokenKind::GameArg,
            default_token: format!("-screen-width {} -screen-height {}", sys.monitor_w, sys.monitor_h),
            description: "Unity engine flag: forces exact startup resolution (pre-filled from your display).".into(),
            when_to_use: "Use when Unity boots at the wrong monitor resolution or aspect ratio.".into(),
            tradeoff: Some("Overrides the in-game resolution setting on every launch.".into()),
            source: "Detected Unity Engine".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced],
            customizable: true,
        });
    } else if low.contains("unreal") {
        // Respect PCGW API capabilities: only offer DX11 / DX12 / Vulkan if not explicitly ruled out
        if !is_native_linux && caps.supports_d3d11 != Some(false) {
            let d = lookup_token_doc(TokenKind::GameArg, "-dx11");
            out.push(LaunchSuggestion {
                id: "arg:-dx11".into(),
                label: "Force DirectX 11 (-dx11)".into(),
                kind: TokenKind::GameArg,
                default_token: "-dx11".into(),
                description: "Unreal Engine flag: forces DirectX 11 (DXVK) instead of DX12 — often fixes shader stutter or VKD3D crashes.".into(),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Detected Unreal Engine".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::Troubleshoot, GuideGoal::LowPower],
                customizable: false,
            });
        }
        if !is_native_linux && caps.supports_d3d12 != Some(false) {
            let d = lookup_token_doc(TokenKind::GameArg, "-dx12");
            out.push(LaunchSuggestion {
                id: "arg:-dx12".into(),
                label: "Force DirectX 12 (-dx12)".into(),
                kind: TokenKind::GameArg,
                default_token: "-dx12".into(),
                description: "Unreal Engine flag: forces DirectX 12 (VKD3D-Proton) to unlock HDR, Ray Tracing, or DLSS Frame Gen.".into(),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Detected Unreal Engine".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::VisualQuality],
                customizable: false,
            });
        }
        if caps.supports_vulkan == Some(true) {
            let d = lookup_token_doc(TokenKind::GameArg, "-vulkan");
            out.push(LaunchSuggestion {
                id: "arg:-vulkan".into(),
                label: "Force Vulkan (-vulkan)".into(),
                kind: TokenKind::GameArg,
                default_token: "-vulkan".into(),
                description: "Unreal Engine flag: runs native Vulkan rendering (confirmed supported by PCGamingWiki).".into(),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "Detected Unreal + PCGW".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::LowPower],
                customizable: false,
            });
        }
        let nt = lookup_token_doc(TokenKind::GameArg, "-nothreadtimeout");
        out.push(LaunchSuggestion {
            id: "arg:-nothreadtimeout".into(),
            label: "Prevent Load Timeouts (-nothreadtimeout)".into(),
            kind: TokenKind::GameArg,
            default_token: "-nothreadtimeout".into(),
            description: nt.summary,
            when_to_use: nt.when_to_use,
            tradeoff: nt.tradeoff,
            source: "Detected Unreal Engine".into(),
            category: SuggestionCategory::Troubleshoot,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Troubleshoot],
            customizable: false,
        });
    } else if low.contains("source") {
        let novid = lookup_token_doc(TokenKind::GameArg, "-novid");
        out.push(LaunchSuggestion {
            id: "arg:-novid".into(),
            label: "Skip Intro Videos (-novid)".into(),
            kind: TokenKind::GameArg,
            default_token: "-novid".into(),
            description: novid.summary,
            when_to_use: novid.when_to_use,
            tradeoff: novid.tradeoff,
            source: "Detected Source Engine".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced, GuideGoal::FpsLatency],
            customizable: false,
        });
        let nojoy = lookup_token_doc(TokenKind::GameArg, "-nojoy");
        out.push(LaunchSuggestion {
            id: "arg:-nojoy".into(),
            label: "Disable Joystick Polling (-nojoy)".into(),
            kind: TokenKind::GameArg,
            default_token: "-nojoy".into(),
            description: nojoy.summary,
            when_to_use: nojoy.when_to_use,
            tradeoff: nojoy.tradeoff,
            source: "Detected Source Engine".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::FpsLatency],
            customizable: false,
        });
        if caps.supports_vulkan == Some(true) {
            let vk = lookup_token_doc(TokenKind::GameArg, "-vulkan");
            out.push(LaunchSuggestion {
                id: "arg:-vulkan".into(),
                label: "Source Vulkan Renderer (-vulkan)".into(),
                kind: TokenKind::GameArg,
                default_token: "-vulkan".into(),
                description: vk.summary,
                when_to_use: vk.when_to_use,
                tradeoff: vk.tradeoff,
                source: "Detected Source Engine".into(),
                category: SuggestionCategory::Tweak,
                exclusive_group: Some(ExclusiveGroup::GraphicsApi),
                goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::LowPower],
                customizable: false,
            });
        }
        out.push(LaunchSuggestion {
            id: "arg:-w".into(),
            label: format!("Custom Resolution (-w {} -h {})", sys.monitor_w, sys.monitor_h),
            kind: TokenKind::GameArg,
            default_token: format!("-w {} -h {}", sys.monitor_w, sys.monitor_h),
            description: "Source engine flag: forces custom launch width & height (e.g. native or stretched 4:3).".into(),
            when_to_use: "Useful for competitive stretched resolutions or forcing exact display dimensions.".into(),
            tradeoff: Some("Overrides the in-game resolution setting on startup.".into()),
            source: "Detected Source Engine".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::Balanced],
            customizable: true,
        });
    } else if low.contains("godot") {
        let vk = lookup_token_doc(TokenKind::GameArg, "--rendering-driver");
        out.push(LaunchSuggestion {
            id: "arg:--rendering-driver-vulkan".into(),
            label: "Godot Vulkan Driver (--rendering-driver vulkan)".into(),
            kind: TokenKind::GameArg,
            default_token: "--rendering-driver vulkan".into(),
            description: "Godot engine flag: runs the modern Vulkan Forward+/Mobile renderer.".into(),
            when_to_use: vk.when_to_use,
            tradeoff: None,
            source: "Detected Godot Engine".into(),
            category: SuggestionCategory::Tweak,
            exclusive_group: Some(ExclusiveGroup::GraphicsApi),
            goal_affinities: vec![GuideGoal::FpsLatency, GuideGoal::VisualQuality],
            customizable: false,
        });
        out.push(LaunchSuggestion {
            id: "arg:--rendering-driver-opengl3".into(),
            label: "Godot OpenGL3 Fallback (--rendering-driver opengl3)".into(),
            kind: TokenKind::GameArg,
            default_token: "--rendering-driver opengl3".into(),
            description: "Godot engine flag: switches to the OpenGL3 Compatibility renderer.".into(),
            when_to_use: "Fallback if Vulkan crashes or flickers on older/integrated GPUs.".into(),
            tradeoff: Some("Uses simpler lighting and post-processing than Forward+.".into()),
            source: "Detected Godot Engine".into(),
            category: SuggestionCategory::Troubleshoot,
            exclusive_group: Some(ExclusiveGroup::GraphicsApi),
            goal_affinities: vec![GuideGoal::Troubleshoot, GuideGoal::LowPower],
            customizable: false,
        });
    }

    out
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

/// Collect consecutive `# comment` lines immediately above `idx` for richer `umu-protonfixes` rationale.
fn collect_preceding_py_comments(lines: &[&str], idx: usize) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let mut cur = idx;
    while cur > 0 {
        cur -= 1;
        let t = lines[cur].trim();
        if let Some(c) = t.strip_prefix('#') {
            let clean = c.trim();
            if !clean.is_empty() && !clean.starts_with("pylint") && !clean.starts_with("noqa") {
                parts.push(clean);
            }
        } else {
            break;
        }
    }
    if parts.is_empty() {
        None
    } else {
        parts.reverse();
        Some(parts.join(" "))
    }
}

/// Parse `umu-protonfixes` Python fix scripts (suggestions only — backwards-compatible wrapper).
pub fn parse_umu_protonfixes_py(src: &str) -> Vec<LaunchSuggestion> {
    parse_umu_protonfixes_full(src).0
}

/// Full `umu-protonfixes` parser:
/// - `util.set_environment('K', 'V')`
/// - `util.append_argument('ARG')`
/// - `util.winedll_override('dll', util.OverrideOrder.NATIVE_BUILTIN)`
/// - `util.set_dxvk_option('k', 'v')`
/// - `util.disable_esync()` / `util.disable_fsync()`
/// - `util.protontricks('verb')` -> advisory
/// - `util.replace_command('Old.exe', 'New.exe')` -> advisory
pub fn parse_umu_protonfixes_full(src: &str) -> (Vec<LaunchSuggestion>, Vec<String>) {
    let mut out = Vec::new();
    let mut advisories = Vec::new();
    let lines: Vec<&str> = src.lines().collect();

    let mut last_doc: Option<String> = None;
    let mut dxvk_opts: Vec<String> = Vec::new();
    let mut dll_overrides: Vec<String> = Vec::new();
    let mut protontricks_verbs: Vec<String> = Vec::new();
    let mut dll_comment: Option<String> = None;
    let mut dxvk_comment: Option<String> = None;

    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.trim();
        if line.starts_with("\"\"\"") {
            let clean = line.trim_matches('"').trim();
            if clean.len() > 10 {
                last_doc = Some(clean.to_string());
            }
        }
        let comment = collect_preceding_py_comments(&lines, idx).or_else(|| last_doc.clone());

        if let Some(pos) = line.find("util.set_environment(") {
            let args = extract_py_quoted_strings(&line[pos + "util.set_environment(".len()..]);
            if args.len() >= 2 && !args[0].is_empty() {
                let (k, v) = (&args[0], &args[1]);
                let token = if v.contains(' ') || v.contains(';') {
                    format!("{k}=\"{v}\"")
                } else {
                    format!("{k}={v}")
                };
                let doc = lookup_token_doc(TokenKind::EnvVar, &token);
                out.push(LaunchSuggestion {
                    id: format!("env:{k}"),
                    label: if doc.is_known { doc.label } else { k.clone() },
                    kind: TokenKind::EnvVar,
                    default_token: token,
                    description: comment.unwrap_or(doc.summary),
                    when_to_use: if doc.is_known {
                        doc.when_to_use
                    } else {
                        "Community-verified protonfix workaround for this specific game.".into()
                    },
                    tradeoff: doc.tradeoff,
                    source: "umu-protonfixes".into(),
                    category: SuggestionCategory::Fix,
                    exclusive_group: doc.exclusive_group,
                    goal_affinities: if doc.goal_affinities.is_empty() {
                        vec![GuideGoal::Balanced, GuideGoal::Troubleshoot]
                    } else {
                        doc.goal_affinities
                    },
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
                    let doc = lookup_token_doc(TokenKind::GameArg, trimmed);
                    out.push(LaunchSuggestion {
                        id: format!("arg:{key}"),
                        label: trimmed.to_string(),
                        kind: TokenKind::GameArg,
                        default_token: trimmed.to_string(),
                        description: comment.unwrap_or(doc.summary),
                        when_to_use: if doc.is_known {
                            doc.when_to_use
                        } else {
                            "Upstream umu-protonfixes launch argument to fix engine quirks on Linux.".into()
                        },
                        tradeoff: doc.tradeoff,
                        source: "umu-protonfixes".into(),
                        category: SuggestionCategory::Fix,
                        exclusive_group: doc.exclusive_group,
                        goal_affinities: if doc.goal_affinities.is_empty() {
                            vec![GuideGoal::Balanced, GuideGoal::Troubleshoot]
                        } else {
                            doc.goal_affinities
                        },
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
                if dll_comment.is_none() {
                    dll_comment = comment;
                }
            }
        } else if let Some(pos) = line.find("util.set_dxvk_option(") {
            let args = extract_py_quoted_strings(&line[pos + "util.set_dxvk_option(".len()..]);
            if args.len() >= 2 {
                dxvk_opts.push(format!("{}={}", args[0], args[1]));
                if dxvk_comment.is_none() {
                    dxvk_comment = comment;
                }
            }
        } else if line.contains("util.disable_esync(") {
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_NO_ESYNC=1");
            out.push(LaunchSuggestion {
                id: "env:PROTON_NO_ESYNC".into(),
                label: d.label,
                kind: TokenKind::EnvVar,
                default_token: "PROTON_NO_ESYNC=1".into(),
                description: comment.unwrap_or(d.summary),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "umu-protonfixes".into(),
                category: SuggestionCategory::Fix,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::Balanced, GuideGoal::Troubleshoot],
                customizable: false,
            });
        } else if line.contains("util.disable_fsync(") {
            let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_NO_FSYNC=1");
            out.push(LaunchSuggestion {
                id: "env:PROTON_NO_FSYNC".into(),
                label: d.label,
                kind: TokenKind::EnvVar,
                default_token: "PROTON_NO_FSYNC=1".into(),
                description: comment.unwrap_or(d.summary),
                when_to_use: d.when_to_use,
                tradeoff: d.tradeoff,
                source: "umu-protonfixes".into(),
                category: SuggestionCategory::Fix,
                exclusive_group: None,
                goal_affinities: vec![GuideGoal::Balanced, GuideGoal::Troubleshoot],
                customizable: false,
            });
        } else if let Some(pos) = line.find("util.protontricks(") {
            let args = extract_py_quoted_strings(&line[pos + "util.protontricks(".len()..]);
            for v in args {
                let clean = v.trim();
                if !clean.is_empty() && !protontricks_verbs.iter().any(|x| x == clean) {
                    protontricks_verbs.push(clean.to_string());
                }
            }
        } else if let Some(pos) = line.find("util.replace_command(") {
            let args = extract_py_quoted_strings(&line[pos + "util.replace_command(".len()..]);
            if args.len() >= 2 {
                advisories.push(format!(
                    "umu-protonfixes bypasses '{}' → '{}' (GE-Proton applies this automatically).",
                    args[0], args[1]
                ));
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
            description: dll_comment.or_else(|| last_doc.clone()).unwrap_or_else(|| {
                format!("Upstream umu-protonfixes DLL override ({joined}) required for stability.")
            }),
            when_to_use: "Applies upstream Proton compatibility DLL overrides for this title.".into(),
            tradeoff: None,
            source: "umu-protonfixes".into(),
            category: SuggestionCategory::Fix,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced, GuideGoal::Troubleshoot],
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
            description: dxvk_comment.or(last_doc).unwrap_or_else(|| {
                format!("Upstream umu-protonfixes DXVK workaround ({joined}).")
            }),
            when_to_use: "Applies community-verified DXVK runtime fix for this game.".into(),
            tradeoff: None,
            source: "umu-protonfixes".into(),
            category: SuggestionCategory::Fix,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Balanced, GuideGoal::Troubleshoot],
            customizable: true,
        });
    }
    if !protontricks_verbs.is_empty() {
        advisories.push(format!(
            "umu-protonfixes notes protontricks verbs: {} (auto-installed by GE-Proton / umu).",
            protontricks_verbs.join(", ")
        ));
    }
    (out, advisories)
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

    let search_url = format!(
        "https://www.pcgamingwiki.com/w/api.php?action=opensearch&search={}&limit=1&format=json",
        percent_encode(&clean_title)
    );
    let raw = curl_get_quiet(&search_url)?;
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
/// - Parses `{{API}}` (`|direct3d versions`, `|vulkan versions`, `|opengl versions`) so we never suggest unsupported APIs
/// - Reads `{{Video}}` & `{{Infobox game}}` (`|hdr = true`, `|upscaling`, `|ultrawide`, `|engine`)
/// - Extracts `{{code|...}}`, `<code>...</code>`, `KEY=VAL %command%`, and `%command% -args`
/// - Enriches all extracted tokens with `TokenDoc` (summary, when-to-use, tradeoff, exclusivity, category)
///   and ranks candidates instead of truncating blindly at the first 8 items.
pub fn parse_pcgw_wikitext_full(
    wikitext: &str,
    sys: &SystemLaunchProfile,
    is_native_linux: bool,
) -> (Vec<LaunchSuggestion>, PcgwCapabilities) {
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut current_section = String::new();
    let mut caps = PcgwCapabilities::default();

    for raw_line in wikitext.lines() {
        let line = raw_line.trim();

        if line.starts_with("==") && line.ends_with("==") {
            current_section = line.trim_matches('=').trim().to_string();
            continue;
        }

        let low = line.to_lowercase();
        if low.starts_with("|hdr") || low.starts_with("|high dynamic range") {
            if let Some((_, rhs)) = low.split_once('=') {
                let v = rhs.trim();
                if (v.starts_with("true")
                    || v.starts_with("yes")
                    || v.starts_with("limited")
                    || v.contains("|true")
                    || v.contains("|limited"))
                    && !v.starts_with("false")
                    && !v.contains("hackable")
                {
                    caps.native_hdr = true;
                }
            }
        }
        if (low.starts_with("|ultrawide") || low.starts_with("|ultra-widescreen"))
            && low.contains("= true")
        {
            caps.has_ultrawide = true;
        }
        if low.starts_with("|upscaling") && low.contains("dlss") {
            caps.has_dlss = true;
        }
        if low.starts_with("|direct3d versions") {
            if let Some((_, val)) = low.split_once('=') {
                let v = val.trim();
                if !v.is_empty() && v != "false" && v != "n/a" {
                    caps.supports_d3d11 = Some(v.contains("11"));
                    caps.supports_d3d12 = Some(v.contains("12"));
                }
            }
        }
        if low.starts_with("|vulkan versions") {
            if let Some((_, val)) = low.split_once('=') {
                let v = val.trim();
                caps.supports_vulkan = Some(!v.is_empty() && v != "false" && v != "n/a");
            }
        }
        if low.starts_with("|opengl versions") {
            if let Some((_, val)) = low.split_once('=') {
                let v = val.trim();
                caps.supports_opengl = Some(!v.is_empty() && v != "false" && v != "n/a");
            }
        }
        if caps.engine.is_none() && low.starts_with("|engine") {
            if let Some((_, val)) = line.split_once('=') {
                let clean = strip_wiki_markup(val);
                if !clean.is_empty() && clean.len() < 48 {
                    caps.engine = Some(clean);
                }
            }
        }

        // 1. Standalone `%command%` line
        if line.contains("%command%") && !line.contains("{{code|") && !line.contains("<code>") {
            let cleaned = strip_wiki_markup(line);
            extract_command_line_snippet(
                &cleaned,
                &current_section,
                sys,
                is_native_linux,
                &mut seen,
                &mut out,
            );
        }

        // 2. `{{code|...}}` and `<code>...</code>` spans
        if !line.contains("{{code|") && !line.contains("<code>") {
            continue;
        }
        let mut cursor = 0usize;
        while let Some((span_raw, next_pos)) = next_wiki_code_span(line, cursor) {
            cursor = next_pos;
            let trimmed = span_raw.trim();
            if trimmed.is_empty()
                || trimmed.len() > 90
                || trimmed.contains('\\')
                || trimmed.contains("{{")
            {
                continue;
            }

            let is_linux_env_span = looks_like_env_var(trimmed)
                && trimmed.split('=').next().is_some_and(|k| {
                    k.len() >= 3
                        && (k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                            || k.starts_with("mesa_")
                            || k.starts_with("vblank_"))
                });
            if trimmed.contains("%command%") || is_linux_env_span {
                let ctx = make_clean_context(line, &current_section);
                extract_command_line_snippet(
                    trimmed,
                    &ctx,
                    sys,
                    is_native_linux,
                    &mut seen,
                    &mut out,
                );
                continue;
            }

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

            let doc = lookup_token_doc(TokenKind::GameArg, &default_tok);
            let ctx = make_clean_context(line, &current_section);
            let final_desc = if ctx.len() >= 14 {
                ctx
            } else {
                doc.summary.clone()
            };

            let sec_low = current_section.to_lowercase();
            let category = if sec_low.contains("crash") || sec_low.contains("issue") || sec_low.contains("fix") {
                SuggestionCategory::Fix
            } else {
                doc.category
            };

            out.push(LaunchSuggestion {
                id,
                label: default_tok.clone(),
                kind: TokenKind::GameArg,
                default_token: default_tok,
                description: final_desc,
                when_to_use: doc.when_to_use,
                tradeoff: doc.tradeoff,
                source: "PCGamingWiki".into(),
                category,
                exclusive_group: doc.exclusive_group,
                goal_affinities: doc.goal_affinities,
                customizable,
            });
        }
    }

    // If PCGamingWiki confirms this title supports Native HDR AND user's display is HDR-capable,
    // surface `DXVK_HDR=1` dynamically (for Proton titles)!
    if !is_native_linux
        && caps.native_hdr
        && sys.hdr_capable
        && seen.insert("env:DXVK_HDR".into())
    {
        let doc = lookup_token_doc(TokenKind::EnvVar, "DXVK_HDR=1");
        out.push(LaunchSuggestion {
            id: "env:DXVK_HDR".into(),
            label: "Native HDR (DXVK_HDR=1)".into(),
            kind: TokenKind::EnvVar,
            default_token: "DXVK_HDR=1".into(),
            description: "PCGamingWiki confirms this title supports native HDR10 and your display is HDR-capable. Enables DXVK/VKD3D HDR output.".into(),
            when_to_use: doc.when_to_use,
            tradeoff: doc.tradeoff,
            source: "PCGamingWiki + Display".into(),
            category: SuggestionCategory::Recommended,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::VisualQuality, GuideGoal::Balanced],
            customizable: false,
        });
    }

    // Rank by signal priority rather than truncating the first 8 wiki lines arbitrarily
    out.sort_by_key(|s| (s.category as u8, if s.exclusive_group.is_some() { 0 } else { 1 }));
    out.truncate(14);

    (out, caps)
}

fn extract_command_line_snippet(
    snippet: &str,
    desc_ctx: &str,
    _sys: &SystemLaunchProfile,
    is_native_linux: bool,
    seen: &mut HashSet<String>,
    out: &mut Vec<LaunchSuggestion>,
) {
    let parsed = parse_launch_tokens(snippet);
    for tok in parsed {
        if is_native_linux
            && tok.kind == TokenKind::EnvVar
            && (tok.id.starts_with("env:PROTON_")
                || tok.id.starts_with("env:DXVK_")
                || tok.id.starts_with("env:VKD3D_")
                || tok.id == "env:WINEDLLOVERRIDES")
        {
            continue;
        }
        if !seen.insert(tok.id.clone()) {
            continue;
        }
        let doc = lookup_token_doc(tok.kind, &tok.raw_token);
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
            when_to_use: tok.when_to_use,
            tradeoff: tok.tradeoff,
            source: "PCGamingWiki".into(),
            category: doc.category,
            exclusive_group: tok.exclusive_group,
            goal_affinities: doc.goal_affinities,
            customizable: tok.raw_token.contains('=') || tok.raw_token.contains(' '),
        });
    }
}

fn make_clean_context(raw_line: &str, section: &str) -> String {
    let mut clean = strip_wiki_markup(raw_line);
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
        .args([
            "-fsSL",
            "--connect-timeout",
            "2",
            "--max-time",
            "4",
            "-A",
            "vapor/0.2",
            url,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// Instant 0 ms disk-cache read for Steam Deck Compatibility Report.
/// Returns `Some(Some(report))` on fresh positive hit, `Some(None)` on fresh negative hit,
/// or `None` when missing/stale and a network fetch is needed.
pub fn read_deck_compat_disk_cache(appid: u32) -> Option<Option<DeckCompatReport>> {
    let cache = crate::steam::app_cache_dir()
        .join("deck_compat")
        .join(format!("{appid}.txt"));
    let meta = fs::metadata(&cache).ok()?;
    let age = meta
        .modified()
        .ok()
        .and_then(|m| SystemTime::now().duration_since(m).ok())?;
    let raw = fs::read_to_string(&cache).ok()?;
    let trimmed = raw.trim();
    if trimmed == "none" {
        return (age < Duration::from_secs(6 * 3600)).then_some(None);
    }
    if age >= Duration::from_secs(14 * 86400) {
        return None;
    }
    let p: Vec<&str> = trimmed.split('\t').collect();
    if p.len() >= 6 {
        Some(Some(DeckCompatReport {
            category: p[0].parse().unwrap_or(0),
            requires_launcher: p[1] == "1",
            requires_online: p[2] == "1",
            has_anticheat_issue: p[3] == "1",
            needs_manual_gfx: p[4] == "1",
            small_text: p[5] == "1",
            recommended_runtime: p
                .get(6)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(String::from),
        }))
    } else {
        None
    }
}

/// Fetch and cache (14 days) Valve's official Steam Deck Compatibility Report for `appid`.
pub fn fetch_deck_compat_report(appid: u32) -> Option<DeckCompatReport> {
    if let Some(hit) = read_deck_compat_disk_cache(appid) {
        return hit;
    }
    let cache = crate::steam::app_cache_dir()
        .join("deck_compat")
        .join(format!("{appid}.txt"));
    let url = format!(
        "https://store.steampowered.com/saleaction/ajaxgetdeckappcompatibilityreport?nAppID={appid}"
    );
    let report = curl_get_quiet(&url).and_then(|raw| parse_deck_compat_json(&raw));
    if let Some(parent) = cache.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let Some(report) = report else {
        let _ = fs::write(&cache, "none");
        return None;
    };
    let payload = format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        report.category,
        if report.requires_launcher { "1" } else { "0" },
        if report.requires_online { "1" } else { "0" },
        if report.has_anticheat_issue { "1" } else { "0" },
        if report.needs_manual_gfx { "1" } else { "0" },
        if report.small_text { "1" } else { "0" },
        report.recommended_runtime.as_deref().unwrap_or(""),
    );
    let _ = fs::write(&cache, payload);
    Some(report)
}

/// Pure parser for Valve's `ajaxgetdeckappcompatibilityreport` JSON response.
pub fn parse_deck_compat_json(raw: &str) -> Option<DeckCompatReport> {
    if !raw.contains("\"success\":1") {
        return None;
    }
    let cat = extract_json_num(raw, "\"resolved_category\":")
        .map(|n| n.clamp(0.0, 3.0) as u8)
        .unwrap_or(0);
    let low = raw.to_lowercase();
    let requires_launcher = low.contains("launcherinteractionissues")
        || low.contains("thirdpartylauncher")
        || low.contains("externallauncher")
        || low.contains("setuplauncher");
    let requires_online = low.contains("singleplayergameplayrequiresactiveinternetconnection")
        || low.contains("firsttimesetuprequiresactiveinternetconnection")
        || low.contains("requiresactiveinternetconnection")
        || low.contains("requiresexternalaccount");
    let has_anticheat_issue = low.contains("unsupportedanticheat") || low.contains("anticheat");
    let needs_manual_gfx = low.contains("graphicssettingsneedmanualconfig")
        || low.contains("defaultconfigurationisnotperformant")
        || low.contains("performanceissues");
    let small_text = low.contains("smallinterfacetext") || low.contains("interfacetextisnotlegible");
    let recommended_runtime = extract_json_str_simple(raw, "\"recommended_runtime\":\"")
        .or_else(|| extract_json_str_simple(raw, "\"recommended_runtime\": \""))
        .filter(|s| !s.is_empty() && s != "none");

    if cat == 0
        && !requires_launcher
        && !requires_online
        && !has_anticheat_issue
        && recommended_runtime.is_none()
    {
        return None;
    }
    Some(DeckCompatReport {
        category: cat,
        requires_launcher,
        requires_online,
        has_anticheat_issue,
        needs_manual_gfx,
        small_text,
        recommended_runtime,
    })
}

fn extract_json_str_simple(raw: &str, needle: &str) -> Option<String> {
    let idx = raw.find(needle)?;
    let rest = &raw[idx + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].trim().to_string())
}

/// Fast cached-or-live lookup of `umu-protonfixes` advisories for `appid` (used for Proton recommendations).
pub fn fetch_protonfix_advisories_fast(appid: u32) -> Vec<String> {
    if appid >= 0x8000_0000 {
        return Vec::new();
    }
    if let Some((_, _, adv)) = read_cached_suggestions(appid) {
        return adv;
    }
    if let Some(py_src) = fetch_umu_protonfix_following_symlinks(appid) {
        let (_, adv) = parse_umu_protonfixes_full(&py_src);
        return adv;
    }
    Vec::new()
}

/// Recommend the best Proton runtime for a game based on:
/// 1. Media Foundation / cutscene codec indicators in `umu-protonfixes` or local video files (`.wmv`/`.bik`/`.usm`) -> GE-Proton
/// 2. Valve Deck Compatibility `recommended_runtime` -> matching installed Proton or Valve's target
/// 3. Deck Verified / Playable or modern Windows baseline -> latest installed GE-Proton / Proton Experimental
pub fn recommend_best_proton(
    is_native_linux: bool,
    deck_compat: Option<&DeckCompatReport>,
    advisories: &[String],
    install_path: Option<&Path>,
    available_runtimes: &[String],
) -> Option<ProtonRecommendation> {
    if is_native_linux {
        return None;
    }

    let latest_ge = available_runtimes
        .iter()
        .find(|r| r.to_lowercase().contains("ge-proton"))
        .cloned();
    let latest_exp = available_runtimes
        .iter()
        .find(|r| r.to_lowercase().contains("experimental"))
        .cloned();

    // 1. Check advisories (umu-protonfixes) for Media Foundation / codec / video cutscene workarounds
    let adv_codec_hit = advisories.iter().any(|a| {
        let l = a.to_lowercase();
        l.contains("mfplat")
            || l.contains("mediafoundation")
            || l.contains("wmp")
            || l.contains("quartz")
            || l.contains("lavfilters")
            || l.contains("wmv")
            || l.contains("cutscene")
            || l.contains("ge-proton applies this")
            || l.contains("amstream")
            || l.contains("xact")
    });

    // 2. Shallow scan of install_path for proprietary Windows cutscene containers (.wmv / .usm / .bik)
    let local_codec_hit = install_path
        .map(dir_has_windows_cutscene_media)
        .unwrap_or(false);

    if adv_codec_hit || local_codec_hit {
        let target = latest_ge.unwrap_or_else(|| "GE-Proton (Latest)".into());
        let reason = if adv_codec_hit {
            "umu-protonfixes requires Windows Media/codec or launcher workarounds — GE-Proton avoids broken cutscenes & crashes".into()
        } else {
            "Proprietary Windows cutscene videos (.wmv/.bik/.usm) detected — GE-Proton includes patched media codecs".into()
        };
        return Some(ProtonRecommendation {
            preferred_runtime: target,
            reason,
            needs_ge_codecs: true,
        });
    }

    // 3. Valve Deck Compatibility verified runtime
    if let Some(ref rt) = deck_compat.and_then(|d| d.recommended_runtime.as_ref()) {
        let rt_low = rt.to_lowercase();
        if rt_low == "native" {
            return None;
        }
        let mapped = if rt_low.contains("experimental") {
            latest_exp
                .or(latest_ge)
                .unwrap_or_else(|| "Proton - Experimental".into())
        } else if rt_low.contains("hotfix") {
            available_runtimes
                .iter()
                .find(|r| r.to_lowercase().contains("hotfix"))
                .cloned()
                .or(latest_exp)
                .unwrap_or_else(|| "Proton Hotfix".into())
        } else {
            // e.g. "proton-9.0-4" -> match "Proton 9.0"
            let ver_token = rt_low
                .trim_start_matches("proton-")
                .trim_start_matches("proton_")
                .split('-')
                .next()
                .unwrap_or("");
            available_runtimes
                .iter()
                .find(|r| !ver_token.is_empty() && r.to_lowercase().contains(ver_token))
                .cloned()
                .or(latest_ge)
                .unwrap_or_else(|| rt.to_string())
        };
        return Some(ProtonRecommendation {
            preferred_runtime: mapped,
            reason: format!("Valve Steam Deck verified runtime ({rt})"),
            needs_ge_codecs: false,
        });
    }

    // 4. General Windows game recommendation when Deck report exists or runtimes are installed
    let fallback_rt = latest_ge
        .or(latest_exp)
        .unwrap_or_else(|| "GE-Proton (Latest)".into());
    let reason = match deck_compat.and_then(|d| d.badge()) {
        Some(badge) => format!("{badge} · no broken cutscene codecs detected — GE-Proton / Experimental recommended"),
        None => "Best general compatibility & bundled video codecs for Windows titles".into(),
    };
    Some(ProtonRecommendation {
        preferred_runtime: fallback_rt,
        reason,
        needs_ge_codecs: false,
    })
}

/// Fast bounded check (depth <= 3, max 400 entries) for Windows-only cutscene video formats
/// that commonly render as test-pattern color bars or black screens on stock Valve Proton.
fn dir_has_windows_cutscene_media(root: &Path) -> bool {
    if !root.is_dir() {
        return false;
    }
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut scanned = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        if depth > 3 || scanned > 400 {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            scanned += 1;
            if scanned > 400 {
                break;
            }
            let p = entry.path();
            let low = entry.file_name().to_str().unwrap_or("").to_lowercase();
            if p.is_dir() {
                if depth < 3
                    && !low.starts_with('.')
                    && (low.contains("movie")
                        || low.contains("video")
                        || low.contains("cutscene")
                        || low.contains("media")
                        || low.contains("bik")
                        || low == "content"
                        || low == "data")
                {
                    stack.push((p, depth + 1));
                }
            } else if low.ends_with(".wmv") || low.ends_with(".usm") || low.ends_with(".bik") {
                return true;
            }
        }
    }
    false
}

fn slugify_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut prev_dash = false;
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

fn fetch_lutris_installers(title: &str) -> Option<String> {
    let slug = slugify_title(title);
    if slug.len() < 2 {
        return None;
    }
    let url = format!("https://lutris.net/api/installers/{slug}");
    curl_get_quiet(&url)
}

/// Secondary fallback parser for Lutris community installers JSON (`lutris.net/api/installers/<slug>`).
/// Extracts safe Wine/DXVK env overrides, `winetricks` verbs, and maintainer audio/sync notes.
pub fn parse_lutris_installers_json(raw: &str) -> (Vec<LaunchSuggestion>, Vec<String>) {
    let mut sugs = Vec::new();
    let mut adv = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    // 1. Scan explicit `"env": { "KEY": "VAL" }` blocks inside installer scripts
    let mut search_from = 0usize;
    while let Some(pos) = raw[search_from..].find("\"env\":") {
        let abs = search_from + pos + 6;
        search_from = abs;
        let rest = &raw[abs..];
        let Some(ob) = rest.find('{') else { break };
        let Some(cb) = rest[ob..].find('}') else { break };
        let body = &rest[ob + 1..ob + cb];
        for pair in split_json_top_level_commas(body) {
            if let Some((k, v)) = extract_first_json_kv(pair) {
                let k_up = k.trim();
                let v_tr = v.trim();
                if k_up.is_empty()
                    || v_tr.is_empty()
                    || v_tr.contains('$')
                    || matches!(k_up, "WINEPREFIX" | "WINEARCH" | "DXVK_STATE_CACHE_PATH" | "WINEESYNC" | "WINEFSYNC")
                {
                    continue;
                }
                let id = format!("env:{k_up}");
                if !seen.insert(id.clone()) {
                    continue;
                }
                let tok = if v_tr.contains(' ') || v_tr.contains(';') {
                    format!("{k_up}=\"{v_tr}\"")
                } else {
                    format!("{k_up}={v_tr}")
                };
                let doc = lookup_token_doc(TokenKind::EnvVar, &tok);
                sugs.push(LaunchSuggestion {
                    id,
                    label: if doc.is_known { doc.label } else { k_up.to_string() },
                    kind: TokenKind::EnvVar,
                    default_token: tok,
                    description: doc.summary,
                    when_to_use: doc.when_to_use,
                    tradeoff: doc.tradeoff,
                    source: "Lutris Installer".into(),
                    category: SuggestionCategory::Tweak,
                    exclusive_group: doc.exclusive_group,
                    goal_affinities: doc.goal_affinities,
                    customizable: true,
                });
            }
        }
    }

    // 2. Scan maintainer notes for well-known audio/sync workarounds (`PULSE_LATENCY_MSEC`, `disable ESYNC/FSYNC`)
    let upper = raw.to_uppercase();
    if upper.contains("PULSE_LATENCY_MSEC") && seen.insert("env:PULSE_LATENCY_MSEC".into()) {
        let d = lookup_token_doc(TokenKind::EnvVar, "PULSE_LATENCY_MSEC=60");
        sugs.push(LaunchSuggestion {
            id: "env:PULSE_LATENCY_MSEC".into(),
            label: d.label,
            kind: TokenKind::EnvVar,
            default_token: "PULSE_LATENCY_MSEC=60".into(),
            description: "Lutris installer notes recommend setting PULSE_LATENCY_MSEC to fix audio crackling/stutter.".into(),
            when_to_use: d.when_to_use,
            tradeoff: d.tradeoff,
            source: "Lutris Notes".into(),
            category: SuggestionCategory::Troubleshoot,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Troubleshoot],
            customizable: true,
        });
    }
    if upper.contains("DISABLE ESYNC") && seen.insert("env:PROTON_NO_ESYNC".into()) {
        let d = lookup_token_doc(TokenKind::EnvVar, "PROTON_NO_ESYNC=1");
        sugs.push(LaunchSuggestion {
            id: "env:PROTON_NO_ESYNC".into(),
            label: d.label,
            kind: TokenKind::EnvVar,
            default_token: "PROTON_NO_ESYNC=1".into(),
            description: "Lutris installer notes suggest disabling Esync if experiencing audio or crash issues.".into(),
            when_to_use: d.when_to_use,
            tradeoff: d.tradeoff,
            source: "Lutris Notes".into(),
            category: SuggestionCategory::Troubleshoot,
            exclusive_group: None,
            goal_affinities: vec![GuideGoal::Troubleshoot],
            customizable: false,
        });
    }

    // 3. Extract `winetricks` verbs as an advisory
    let mut verbs: Vec<String> = Vec::new();
    let mut pos = 0usize;
    while let Some(idx) = raw[pos..].find("\"name\":\"winetricks\"") {
        let abs = pos + idx;
        pos = abs + 19;
        let mut window_start = abs.saturating_sub(140);
        while window_start < abs && !raw.is_char_boundary(window_start) {
            window_start += 1;
        }
        let window = &raw[window_start..abs];
        if let Some(app) = extract_json_string(window, "\"app\"") {
            for v in app.split_whitespace() {
                if !matches!(v, "win10" | "win11" | "win7" | "sandbox")
                    && !verbs.iter().any(|x| x == v)
                {
                    verbs.push(v.to_string());
                }
            }
        }
    }
    if !verbs.is_empty() {
        adv.push(format!(
            "Lutris installer notes winetricks verbs: {}.",
            verbs.join(", ")
        ));
    }

    (sugs, adv)
}

fn normalize_game_key(title: &str) -> String {
    title
        .replace(['™', '®', '©', '’', '\''], "")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parse RenoDX's official `Mods.md` wiki markdown table into `(normalized_title, status_label)`.
pub fn parse_renodx_mods_md(md: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in md.lines() {
        let t = line.trim();
        if !t.starts_with('|') {
            continue;
        }
        let cols: Vec<&str> = t.split('|').collect();
        if cols.len() < 5 {
            continue;
        }
        let name = cols[1].trim();
        let status_col = cols[4].trim();
        if name.is_empty()
            || name.eq_ignore_ascii_case("Name")
            || name.starts_with(':')
            || name.starts_with('-')
        {
            continue;
        }
        let key = normalize_game_key(name);
        if key.len() < 2 {
            continue;
        }
        let status = if status_col.contains("construction") {
            "RenoDX HDR (WIP)".to_string()
        } else {
            "RenoDX HDR".to_string()
        };
        out.push((key, status));
    }
    out
}

/// Look up whether `title` has a community RenoDX HDR mod (backed by a weekly single-file cache).
/// Disk-only 0 ms RenoDX lookup (never spawns `curl`). Returns `(match, cache_is_fresh)`.
pub fn lookup_renodx_hdr_cached_only(title: &str) -> (Option<String>, bool) {
    let target = normalize_game_key(title);
    if target.len() < 2 {
        return (None, true);
    }
    let cache_path = crate::steam::app_cache_dir().join("renodx_hdr.tsv");
    let fresh = fs::metadata(&cache_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(7 * 86400));
    let found = fs::read_to_string(&cache_path).ok().and_then(|raw| {
        for line in raw.lines() {
            if let Some((k, st)) = line.split_once('\t') {
                if k == target {
                    return Some(st.to_string());
                }
            }
        }
        None
    });
    (found, fresh)
}

pub fn lookup_renodx_hdr(title: &str) -> Option<String> {
    let target = normalize_game_key(title);
    if target.len() < 2 {
        return None;
    }
    let cache_path = crate::steam::app_cache_dir().join("renodx_hdr.tsv");
    let fresh = fs::metadata(&cache_path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(7 * 86400));

    let raw = if fresh {
        fs::read_to_string(&cache_path).ok()?
    } else if let Some(md) =
        curl_get_quiet("https://raw.githubusercontent.com/wiki/clshortfuse/renodx/Mods.md")
    {
        let entries = parse_renodx_mods_md(&md);
        let mut buf = String::new();
        for (k, st) in &entries {
            buf.push_str(&format!("{k}\t{st}\n"));
        }
        if let Some(parent) = cache_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(&cache_path, &buf);
        buf
    } else {
        fs::read_to_string(&cache_path).ok()?
    };

    for line in raw.lines() {
        if let Some((k, st)) = line.split_once('\t') {
            if k == target {
                return Some(st.to_string());
            }
        }
    }
    None
}

fn cache_path_for(appid: u32) -> Option<PathBuf> {
    Some(
        crate::steam::app_cache_dir()
            .join("launch_hints_v5")
            .join(format!("{appid}.tsv")),
    )
}

fn parse_opt_bool(s: &str) -> Option<bool> {
    match s {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

fn fmt_opt_bool(b: Option<bool>) -> &'static str {
    match b {
        Some(true) => "1",
        Some(false) => "0",
        None => "-",
    }
}

fn read_cached_suggestions(
    appid: u32,
) -> Option<(Vec<LaunchSuggestion>, PcgwCapabilities, Vec<String>)> {
    let path = cache_path_for(appid)?;
    let meta = fs::metadata(&path).ok()?;
    let age = SystemTime::now().duration_since(meta.modified().ok()?).ok()?;
    if age > Duration::from_secs(7 * 86400) {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let mut out = Vec::new();
    let mut caps = PcgwCapabilities::default();
    let mut advisories = Vec::new();

    for line in raw.lines() {
        if let Some(eng) = line.strip_prefix("#ENGINE\t") {
            if !eng.trim().is_empty() {
                caps.engine = Some(eng.trim().to_string());
            }
            continue;
        }
        if let Some(adv) = line.strip_prefix("#ADV\t") {
            if !adv.trim().is_empty() {
                advisories.push(adv.trim().to_string());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("#CAPS\t") {
            let p: Vec<&str> = rest.split('\t').collect();
            if p.len() >= 7 {
                caps.native_hdr = p[0] == "1";
                caps.supports_d3d11 = parse_opt_bool(p[1]);
                caps.supports_d3d12 = parse_opt_bool(p[2]);
                caps.supports_vulkan = parse_opt_bool(p[3]);
                caps.supports_opengl = parse_opt_bool(p[4]);
                caps.has_dlss = p[5] == "1";
                caps.has_ultrawide = p[6] == "1";
            }
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 11 {
            continue;
        }
        let kind = match cols[2] {
            "env" => TokenKind::EnvVar,
            "wrap" => TokenKind::Wrapper,
            _ => TokenKind::GameArg,
        };
        let doc = lookup_token_doc(kind, cols[3]);
        out.push(LaunchSuggestion {
            id: cols[0].to_string(),
            label: cols[1].to_string(),
            kind,
            default_token: cols[3].to_string(),
            description: cols[4].to_string(),
            source: cols[5].to_string(),
            customizable: cols[6] == "1",
            category: SuggestionCategory::from_str(cols[7]),
            exclusive_group: ExclusiveGroup::from_str(cols[8]).or(doc.exclusive_group),
            when_to_use: cols[9].to_string(),
            tradeoff: if cols[10].is_empty() {
                None
            } else {
                Some(cols[10].to_string())
            },
            goal_affinities: doc.goal_affinities,
        });
    }
    Some((out, caps, advisories))
}

fn write_cached_suggestions(
    appid: u32,
    items: &[LaunchSuggestion],
    caps: &PcgwCapabilities,
    advisories: &[String],
) {
    let Some(path) = cache_path_for(appid) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let clean = |v: &str| v.replace(['\t', '\n', '\r'], " ");
    let mut buf = String::new();
    if let Some(ref eng) = caps.engine {
        buf.push_str(&format!("#ENGINE\t{}\n", clean(eng)));
    }
    for a in advisories {
        buf.push_str(&format!("#ADV\t{}\n", clean(a)));
    }
    buf.push_str(&format!(
        "#CAPS\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
        if caps.native_hdr { "1" } else { "0" },
        fmt_opt_bool(caps.supports_d3d11),
        fmt_opt_bool(caps.supports_d3d12),
        fmt_opt_bool(caps.supports_vulkan),
        fmt_opt_bool(caps.supports_opengl),
        if caps.has_dlss { "1" } else { "0" },
        if caps.has_ultrawide { "1" } else { "0" },
    ));
    for s in items {
        let k = match s.kind {
            TokenKind::EnvVar => "env",
            TokenKind::Wrapper => "wrap",
            TokenKind::GameArg => "arg",
        };
        buf.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            clean(&s.id),
            clean(&s.label),
            k,
            clean(&s.default_token),
            clean(&s.description),
            clean(&s.source),
            if s.customizable { "1" } else { "0" },
            s.category.as_str(),
            s.exclusive_group.map(|g| g.as_str()).unwrap_or(""),
            clean(&s.when_to_use),
            clean(s.tradeoff.as_deref().unwrap_or("")),
        ));
    }
    let _ = fs::write(&path, buf);
}
