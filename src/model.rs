use crate::art::{
    BANNER_H, BANNER_W, DecodedArtData, FULL_MEDIA_H, FULL_MEDIA_W, LOGO_H, LOGO_W, MEDIA_H,
    MEDIA_W, PLATE_H, PLATE_W, THUMB_H, THUMB_W, decode_achievement_emblem_raw,
    decode_game_art_raw, decode_store_full_media_bytes, decode_store_hero_bytes,
    decode_store_logo_bytes, decode_store_media_bytes, decode_store_plate_bytes,
    decode_store_thumb_bytes, drop_cold_driver_pages, find_in_librarycache,
    generate_achievement_emblem, has_fast_hero_cache, load_cached_achievement_icon,
    load_game_art_into, make_fallback_palette, make_store_placeholder_rgba,
    prefetch_achievement_icons_parallel, release_freed_heap_to_os, update_aurora_surface,
    warm_fast_hero_cache_if_needed, write_fast_hero_cache,
};
use crate::store::{
    DealsSort, DossierTab, PulseFeed, SpecTier, StoreDossierExtra, StoreDossierPatch,
    StoreFrontpage, StoreItem, StoreView, StoreWishlistResult, WishlistSort,
    fetch_store_dossier_core, fetch_store_frontpage, fetch_store_image_cached,
    fetch_store_wishlist, load_local_watchlist, prefetch_store_images_parallel,
    read_cached_store_image, save_local_watchlist, search_store_items,
    stream_store_dossier_telemetry,
};
use crate::launch_classifier::{
    LsfgSettings, PredictedDisplayTier, UpscaleMode, apply_upscale_and_lsfg_to_draft,
    bump_launch_rung, compose_rung_command, compute_upscale_presets, get_launch_rung,
    rung_label, save_launch_rung,
};
use crate::launch_opts::{
    DeckCompatReport, ExclusiveGroup, GameLaunchIntel, GuideGoal, LaunchSuggestion, LaunchToggle,
    ProtonRecommendation, SystemLaunchProfile, TokenKind, WizardStep,
    apply_exclusive_group_to_toggles, build_structured_wizard_steps, compose_launch_string,
    fetch_dynamic_launch_intel, filter_utilities_for_draft, infer_exclusive_group,
    merge_toggles_preserving_disabled, parse_launch_tokens, reconcile_dependent_toggles,
    recommend_best_proton,
};
use crate::mod_manager::{
    ArchiveInstallOutcome, ArchivePreview, BisectModEntry, BisectModKey, BisectModKind,
    BisectModRole, BisectPhase, BisectSession, GameModLayout, ModRoot, default_label_for_path,
    delete_bisect_session, delete_managed_local_mod, ensure_thunderstore_cache_async,
    install_mod_archive_selection, detect_active_protected_loaders, load_baseline_game_profile,
    load_bisect_session,
    load_custom_mod_roots, pick_directory_dialog, pick_mod_archive_dialog,
    prepare_mod_archive_preview, resolve_game_mod_layout, save_bisect_session,
    save_custom_mod_roots, scan_game_local_mods, scan_local_mod_dependencies,
    sync_baseline_mods_db_if_stale, toggle_managed_local_mod,
};
use crate::patch_chainer::{
    PatchChainerState, PatchStepStatus, PatchWorkerEvent, collect_patches_in_dir,
    delete_snapshot, pick_patch_files_dialog, pick_patch_folder_dialog, rollback_snapshot,
    run_patch_chain, save_baseline_manifest,
};
use crate::steam::{
    CachedBinaryInspection, CachedStoreMeta, CloudFileDiff, CloudStateRaw, CloudSyncReport, DOWNLOAD_REGIONS, GameDlcEntry,
    InstallDriveOption, LaunchContext, LiveDownloadTelemetry, LocalModEntry, MoveProgress,
    NextQueueDispatch, NonSteamGame,
    OrphanBloatEntry, OwnedGameStub, ProtonInstallOutcome, ProtonReleaseInfo, ShortcutSyncOutcome,
    SteamAccount, SystemReadiness, UserGameOverride, WorkshopSyncEvent,
    acknowledge_steam_interstitials_and_check_active, any_account_owned_cache_stale, app_data_dir,
    apply_download_region_live_cdp, awacy_cache_mtime_secs, check_remote_updates_cached, delete_orphan_dir, detect_system_readiness,
    discover_install_drives, discover_proton_runtimes, dispatch_move_install_folder,
    dispatch_real_download_gen, dispatch_real_game_launch, dispatch_real_uninstall,
    dispatch_toggle_dlc, dispatch_verify_game_files, download_region_name,
    ensure_steam_library_skeleton, fetch_latest_ge_proton_release, fetch_live_steam_telemetry,
    format_relative_timestamp, generate_non_steam_id, hide_non_steam_shortcut_id, home_dir,
    inspect_cloud_file_diffs, inspect_install_binary_and_ac, inspect_steam_cloud_and_saves,
    install_ge_proton_release_with_progress, install_workshop_mod_real, is_game_or_launcher_alive,
    is_known_native_vac_appid, is_proton_runtime_installed, is_workshop_sync_active, launch_non_steam_game, launch_official_steam_add_account,
    launch_official_steam_login, launch_winetricks_in_prefix, list_game_executables,
    load_appinfo_dlc_catalog, load_awacy_anticheat_map, load_binary_inspect_cache, load_cached_workshop_details,
    load_custom_non_steam_games, load_download_region_cell_id, load_goldberg_unlocked_achievements,
    load_local_achievements, load_local_app_configs, load_owned_games_catalog_ext,
    load_owned_games_for_account, load_owned_package_appids, load_primary_steamid64,
    load_steam_accounts, load_steam_shortcuts_vdf, load_user_overrides,
    log_indicates_shim_drm_failure, manifest_needs_update, measure_game_linux_disk_bloat, open_path_or_url,
    path_mtime_secs, current_download_cmd_gen, drain_aborted_dispatch_gens, next_download_cmd_gen, pause_or_stop_and_maybe_dispatch_next, pause_or_stop_download_on_steam_ex, pick_executable_dialog, parse_latest_verify_result,
    poll_live_download_telemetry,
    query_gpu_vram_mb, read_cached_drm_meta, read_config_key, read_disabled_dlcs_for_app,
    read_game_crash_log_tail, read_manifest_name, running_steam_is_offline, save_binary_inspect_cache, save_config_keys,
    save_custom_non_steam_games, save_download_region_cell_id, save_primary_steamid64,
    save_user_overrides, scan_installed_manifests, scan_orphaned_linux_bloat,
    set_loginusers_offline_mode, shutdown_steam_if_idle,
    snapshot_active_steam_account_catalog, snapshot_save_directory, steam_root,
    stop_active_session_and_reclaim, store_meta_shim_block_reason, switch_steam_autologin_on_disk,
    sync_awacy_if_stale, sync_non_steam_to_shortcuts_vdf, sync_workshop_subscriptions_headless,
    toggle_workshop_mod_on_disk, trigger_steam_cloud_push, trigger_steam_cloud_push_with_cb,
    uninstall_custom_proton_runtime,
    uninstall_workshop_mod_on_disk, user_installed_ge_proton_dirs, write_steam_compat_tool,
    write_steam_launch_options,
};
use crate::theme::GamePalette;
use crate::video::{EmbeddedVideoPlayer, VIDEO_H, VIDEO_W, VideoStatus};
use rune::{Pixels, TextEdit, Waker};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AppMode {
    #[default]
    Library,
    Store,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewTier {
    Tier1,
    Tier2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailTab {
    Overview,
    Workshop,
    Achievements,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkshopFilter {
    Installed,
    Discover,
    Local,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ModSort {
    #[default]
    Recent,
    NameAsc,
    NameDesc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterMode {
    All,
    Installed,
    Unplayed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstallState {
    Playable,
    UpdateRequired { update_mb: u32 },
    Uninstalled { install_mb: u32 },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EngineMode {
    /// Clean 0 MB Goldberg Shim — no DRM or anti-cheat blockers.
    ShimZeroMb,
    /// Online-only Anti-Cheat (EAC / BattlEye / VAC / AWACY): safe to play single-player offline
    /// via 0 MB Shim (anti-cheat & online servers never load), or via Official Steam for multiplayer.
    AntiCheatOptionalOffline { reason: String },
    /// Hard binary DRM (Valve SteamStub `.bind` section): crashes without Valve's Steam binary.
    SteamStubRequired { reason: &'static str },
}

impl EngineMode {
    pub fn supports_shim(&self) -> bool {
        !matches!(self, Self::SteamStubRequired { .. })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum CloudStatus {
    Synced,
    LocalOnly,
    Failed { reason: String },
}

impl CloudStatus {
    pub fn from_raw(raw: &CloudStateRaw) -> Self {
        match raw {
            CloudStateRaw::Synced => Self::Synced,
            CloudStateRaw::LocalOnly => Self::LocalOnly,
            CloudStateRaw::Failed(r) => Self::Failed { reason: r.clone() },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RarityTier {
    MythicUnder10,
    EpicUnder25,
    RareUnder50,
    Common,
}

impl RarityTier {
    pub fn from_pct(pct: f32) -> Self {
        if pct < 10.0 {
            Self::MythicUnder10
        } else if pct < 25.0 {
            Self::EpicUnder25
        } else if pct < 50.0 {
            Self::RareUnder50
        } else {
            Self::Common
        }
    }

    pub fn badge_text(self) -> Option<&'static str> {
        match self {
            Self::MythicUnder10 => Some("MYTHIC <10%"),
            Self::EpicUnder25 => Some("EPIC <25%"),
            Self::RareUnder50 => Some("RARE <50%"),
            Self::Common => None,
        }
    }
}

#[derive(Clone)]
pub struct Achievement {
    pub id: u32,
    pub internal_name: String,
    pub title: String,
    pub desc: String,
    pub unlocked: bool,
    pub rarity_pct: f32,
    pub icon_hash: String,
    pub icon_gray_hash: String,
    pub emblem: Option<Pixels>,
}

impl Achievement {
    pub fn rarity_tier(&self) -> RarityTier {
        RarityTier::from_pct(self.rarity_pct)
    }
}

#[derive(Clone, Debug)]
pub struct WorkshopMod {
    pub id: u64,
    pub title: String,
    pub author: String,
    pub category: String,
    pub rating: String,
    pub summary: String,
    pub workshop_url: String,
    pub size_mb: u32,
    pub subscribers: u32,
    pub favorited: u32,
    pub views: u32,
    pub updated_ts: u64,
    pub updated_label: String,
    pub installed: bool,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct GameEntry {
    pub appid: u32,
    pub title: String,
    pub developer: Option<String>,
    pub release_year: Option<u16>,
    pub is_native_linux: bool,
    pub install_state: InstallState,
    pub storage_gb: f32,
    pub last_played: String,
    pub hours_played: f32,
    pub cloud_status: CloudStatus,
    pub cloud_detail: String,
    pub runtime: String,
    pub engine_mode: EngineMode,
    pub launch_options: String,
    pub launch_toggles: Vec<LaunchToggle>,
    pub install_dir_name: String,
    pub game_path: String,
    pub saves_path: String,
    pub mods_dir: String,
    pub mod_engine_hint: Option<String>,
    pub mod_roots: Vec<ModRoot>,
    pub description: String,
    pub live_players: u32,
    pub hltb_hours: Option<f32>,
    pub achievements: Vec<Achievement>,
    pub workshop_supported: bool,
    pub mods: Vec<WorkshopMod>,
    pub local_mods: Vec<LocalModEntry>,
    pub dlcs: Vec<GameDlcEntry>,
    pub owner_steamid64: Option<u64>,
    pub owner_persona: Option<String>,
    pub is_alt_owned: bool,
    pub is_non_steam: bool,
    pub non_steam_exe: Option<String>,
    pub from_steam_shortcuts: bool,
    pub recommended_proton: Option<ProtonRecommendation>,
    pub details_hydrated: bool,
    pub palette: GamePalette,
}

#[derive(Clone)]
struct HydrateJobSpec {
    appid: u32,
    title: String,
    install_path: PathBuf,
    library_root: PathBuf,
    saves_path: String,
    build_id: u64,
    dir_mtime: u64,
    awacy_mtime: u64,
    owner_uid32: Option<u32>,
    is_non_steam: bool,
    is_native_hint: bool,
    has_explicit_runtime: bool,
    mods_dir_override: Option<String>,
    custom_dirs: Vec<(String, String)>,
    cached_drm_notice: Option<String>,
    cached_is_online_only: bool,
    shim_blocked: bool,
    binary_cache_hit: bool,
    owned_package_appids: Arc<HashSet<u32>>,
}

struct GameHydrationResult {
    appid: u32,
    is_non_steam: bool,
    has_explicit_runtime: bool,
    binary_updated: bool,
    is_native_linux: bool,
    engine_mode: Option<EngineMode>,
    mods_dir: String,
    mod_engine_hint: Option<String>,
    mod_roots: Vec<ModRoot>,
    local_mods: Vec<LocalModEntry>,
    workshop_supported: Option<bool>,
    workshop_mods: Vec<WorkshopMod>,
    achievements: Vec<Achievement>,
    cloud_status: Option<CloudStatus>,
    cloud_detail: Option<String>,
    dlcs: Vec<GameDlcEntry>,
    hltb_hours: Option<f32>,
}

#[derive(Default)]
struct HydrateQueueState {
    queue: VecDeque<HydrateJobSpec>,
    queued_ids: HashSet<u32>,
    specs_by_id: HashMap<u32, HydrateJobSpec>,
    hydrated_ids: HashSet<u32>,
    reset_gen: u64,
}

impl GameEntry {
    pub fn is_installed(&self) -> bool {
        !matches!(self.install_state, InstallState::Uninstalled { .. })
    }

    /// True when a Native Linux game also carries Anti-Cheat (VAC / EAC / BattlEye):
    /// forcing Proton swaps to Windows binaries and fails anti-cheat signature checks.
    pub fn blocks_proton_for_anticheat(&self) -> bool {
        self.is_native_linux
            && matches!(self.engine_mode, EngineMode::AntiCheatOptionalOffline { .. })
    }

    /// True when a Native Linux game currently has a forced Proton runtime in Steam/overrides.
    pub fn has_forced_proton_on_native(&self) -> bool {
        self.is_native_linux
            && !self.runtime.eq_ignore_ascii_case("Native Linux")
            && !self.runtime.eq_ignore_ascii_case("Steam Default")
            && !self.runtime.trim().is_empty()
    }

    pub fn unlocked_count(&self) -> usize {
        self.achievements.iter().filter(|a| a.unlocked).count()
    }

    pub fn installed_mods_count(&self) -> usize {
        self.mods.iter().filter(|m| m.installed).count() + self.local_mods.len()
    }
}

#[derive(Clone, Debug)]
pub struct DownloadJob {
    pub appid: u32,
    pub title: String,
    pub downloaded_mb: f32,
    pub total_mb: f32,
    pub speed_mb_s: f32,
    pub disc_mb_s: f32,
    pub pct_override: Option<f32>,
    pub eta_override_secs: Option<u32>,
    pub phase: String,
    pub is_install: bool,
    pub is_verify: bool,
    pub is_move: bool,
    pub verify_saw_active: bool,
    pub verify_idle_polls: u8,
    pub target_library: Option<PathBuf>,
    pub owner_account: Option<(String, u64)>,
    pub is_alt_account: bool,
    pub dispatched: bool,
    pub dispatched_gen: u64,
    pub prev_bytes: u64,
    pub prev_poll_t: f64,
    pub saw_active_bytes: bool,
    pub probe_in_flight: bool,
    pub user_requested: bool,
}

impl DownloadJob {
    pub fn progress(&self) -> f32 {
        if let Some(p) = self.pct_override {
            return (p / 100.0).clamp(0.0, 1.0);
        }
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        (self.downloaded_mb / self.total_mb).clamp(0.0, 1.0)
    }

    pub fn eta_seconds(&self) -> u32 {
        if let Some(eta) = self.eta_override_secs {
            return eta;
        }
        let rem = (self.total_mb - self.downloaded_mb).max(0.0);
        if self.speed_mb_s <= 0.1 {
            0
        } else {
            (rem / self.speed_mb_s).ceil() as u32
        }
    }
}

#[derive(Clone, Debug)]
pub struct ActiveSession {
    pub appid: u32,
    pub title: String,
    pub install_dir_name: String,
    pub engine_label: &'static str,
    pub ran_with_shim: bool,
    pub pid: u32,
    pub elapsed_secs: f64,
    pub vram_mb: u32,
    pub grace_until_t: f64,
    pub last_probe_t: f64,
    pub probe_in_flight: bool,
    pub switched_from_primary: bool,
}

#[derive(Clone, Debug)]
pub struct SessionProbeResult {
    pub pid: u32,
    pub alive: bool,
    pub vram_mb: u32,
}

#[derive(Clone, Debug)]
pub struct UninstallPrompt {
    pub idx: usize,
    pub appid: u32,
    pub title: String,
    pub storage_gb: f32,
    pub report: CloudSyncReport,
}

const ART_LRU_CAP: usize = 6;
const MAX_ACH_EMBLEM_SLOTS: usize = 64;
pub const DEALS_PER_PAGE: usize = 5;
pub const MAX_DEALS_TOTAL: usize = 60;
pub const MAX_THUMB_SLOTS: usize = 64;

/// Persistent network I/O jobs (replaces per-scroll / per-click `std::thread::spawn` storms).
enum ExeBrowseResult {
    AddGameExe(PathBuf),
    RunInPrefix { appid: u32, exe: PathBuf },
    ModArchiveCustomDir(PathBuf),
    PatchFiles(Vec<PathBuf>),
    PatchFolder(PathBuf),
    PatchTargetDir(PathBuf),
}

/// Interactive Mod Archive Installer modal state (selective file/folder extraction + destination picker).
pub struct ModArchiveModalState {
    pub preview: ArchivePreview,
    pub mod_name: TextEdit,
    /// Target `ModRoot.key`, `"__game_root__"`, or `"__custom__"`.
    pub target_key: String,
    pub custom_dir: TextEdit,
    /// Optional top-level archive folder to strip when extracting (e.g. `"Option A"`).
    pub strip_folder: Option<String>,
    pub file_filter: TextEdit,
}

enum ProtonUpdateMsg {
    LatestChecked(Option<ProtonReleaseInfo>),
    Progress(String),
    Installed(Result<ProtonInstallOutcome, String>),
}

enum NetIoJob {
    Telemetry {
        appid: u32,
        title: String,
        steamid64: Option<u64>,
        workshop_ids: Vec<u64>,
    },
    StoreFrontpage,
    StoreSearch {
        query: String,
        cc: String,
    },
    StoreWishlist {
        sid64: Option<u64>,
        local_ids: Vec<u32>,
        cc: String,
    },
    StoreDossier {
        appid: u32,
        title: String,
        cc: String,
    },
    LibrarySync {
        steamid64: Option<u64>,
    },
    PrefetchAchievementIcons {
        appid: u32,
        pending: Vec<(usize, u32, String, String, String, f32, bool)>,
    },
}

/// Persistent 1s/2s lightweight process, download, and disk-bloat probe jobs (zero UI stalls).
enum ProbeIoJob {
    Session {
        pid: u32,
        appid: u32,
        dir_name: String,
        ran_with_shim: bool,
        elapsed_secs: f64,
    },
    Download {
        appid: u32,
    },
    DiskBloat {
        appid: u32,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WizardPhase {
    Loading,
    Quirks,
    Utilities,
}

pub struct LaunchWizardState {
    pub idx: usize,
    pub appid: u32,
    pub title: String,
    pub is_native_linux: bool,
    pub goal: GuideGoal,
    pub phase: WizardPhase,
    pub protondb_tier: Option<String>,
    pub deck_compat: Option<DeckCompatReport>,
    pub renodx_hdr: Option<String>,
    pub detected_engine: Option<String>,
    pub detected_middleware: Vec<String>,
    pub detected_mod_loaders: Vec<String>,
    pub advisories: Vec<String>,
    pub raw_suggestions: Vec<LaunchSuggestion>,
    pub steps: Vec<WizardStep>,
    pub step_idx: usize,
    pub choice_selected: Option<usize>,
    pub step_input: TextEdit,
    pub utilities: Vec<LaunchSuggestion>,
    pub gamescope_input: TextEdit,
    pub draft_toggles: Vec<LaunchToggle>,
    pub rung: u8,
    pub predicted_tier: PredictedDisplayTier,
    pub signal_reasons: Vec<String>,
    pub upscale_panel_open: bool,
    pub upscale_mode: UpscaleMode,
    pub upscale_preset_idx: usize,
    pub upscale_sharpness: u8,
    pub lsfg: LsfgSettings,
}

#[derive(Clone, Debug)]
pub struct InstallPrompt {
    pub idx: usize,
    pub title: String,
    pub install_mb: u32,
    pub drives: Vec<InstallDriveOption>,
    pub selected_drive_idx: usize,
    pub is_move: bool,
    pub current_library: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct CloudDiffPrompt {
    pub idx: usize,
    pub appid: u32,
    pub title: String,
    pub primary_save_dir: String,
    pub diffs: Vec<CloudFileDiff>,
    pub uploading: bool,
}

pub struct TelemetryUpdate {
    pub appid: u32,
    pub meta: CachedStoreMeta,
}

pub struct DecodedArtMsg {
    pub appid: u32,
    pub seq: u64,
    pub data: DecodedArtData,
}

pub struct DecodedEmblemsMsg {
    pub appid: u32,
    pub items: Vec<(usize, u32, u32, u32, Vec<u8>)>,
}

struct CachedArt {
    appid: u32,
    data: DecodedArtData,
}

struct ArtDecodeJob {
    appid: u32,
    seq: u64,
    seed: u32,
    fallback: [[u8; 3]; 3],
}

struct EmblemDecodeJob {
    appid: u32,
    pending: Vec<(usize, u32, String, String, String, f32, bool)>,
}

#[derive(Default)]
struct ArtWorkerState {
    latest: Option<ArtDecodeJob>,
    prefetch: VecDeque<ArtDecodeJob>,
    warm_appids: VecDeque<u32>,
    emblem_job: Option<EmblemDecodeJob>,
}

enum StoreArtReq {
    Hero {
        seq: u64,
        appid: u32,
        hero_url: String,
        logo_url: String,
        header_url: String,
        fallback_colors: [[u8; 3]; 3],
    },
    Palette {
        appid: u32,
        hero_url: String,
        header_url: String,
        fallback_colors: [[u8; 3]; 3],
    },
    Plate {
        seq: u64,
        slot: usize,
        appid: u32,
        capsule_url: String,
        header_url: String,
    },
    Media {
        seq: u64,
        slot: usize,
        appid: u32,
        cache_key: String,
        url: String,
    },
    FullMedia {
        seq: u64,
        appid: u32,
        idx: usize,
        cache_key: String,
        url: String,
    },
    ThumbBatch {
        items: Vec<(usize, u32, String)>,
    },
    WarmHero {
        appid: u32,
        hero_url: String,
        logo_url: String,
        header_url: String,
        fallback_colors: [[u8; 3]; 3],
    },
}

pub enum StoreArtMsg {
    Hero {
        seq: u64,
        appid: u32,
        banner_rgba: Vec<u8>,
        logo_rgba: Option<Vec<u8>>,
        palette: GamePalette,
    },
    HeroWarm {
        appid: u32,
        banner_rgba: Vec<u8>,
        logo_rgba: Option<Vec<u8>>,
        palette: GamePalette,
    },
    Palette {
        appid: u32,
        palette: GamePalette,
    },
    Plate {
        seq: u64,
        slot: usize,
        appid: u32,
        rgba: Vec<u8>,
    },
    Media {
        seq: u64,
        slot: usize,
        appid: u32,
        rgba: Vec<u8>,
    },
    FullMedia {
        seq: u64,
        appid: u32,
        idx: usize,
        w: u32,
        h: u32,
        rgba: Vec<u8>,
    },
    Thumb {
        slot: usize,
        appid: u32,
        rgba: Vec<u8>,
    },
}

const SPOT_HERO_CACHE_CAP: usize = 4;

#[derive(Clone)]
pub struct CachedStoreHero {
    pub appid: u32,
    pub banner_rgba: Vec<u8>,
    pub logo_rgba: Option<Vec<u8>>,
    pub palette: GamePalette,
}

#[derive(Default)]
struct StoreArtQueue {
    latest_hero: Option<StoreArtReq>,
    latest_palette: Option<StoreArtReq>,
    latest_full_media: Option<StoreArtReq>,
    plates: VecDeque<StoreArtReq>,
    media: VecDeque<StoreArtReq>,
    thumbs: VecDeque<StoreArtReq>,
    warm_heroes: VecDeque<StoreArtReq>,
}

pub enum StoreNetMsg {
    Frontpage(StoreFrontpage),
    Search { query: String, items: Vec<StoreItem> },
    Wishlist(StoreWishlistResult),
    Dossier(StoreDossierExtra),
    DossierPatch { appid: u32, patch: StoreDossierPatch },
    LibrarySync(Vec<crate::steam::OwnedGameStub>),
}

pub struct StoreState {
    pub view: StoreView,
    pub prev_view: StoreView,
    pub frontpage: StoreFrontpage,
    pub frontpage_loaded: bool,
    pub frontpage_loading: bool,
    pub hide_owned: bool,
    pub spotlight_idx: usize,
    pub deals_page: usize,
    pub deals_sort: DealsSort,
    pub hovered_deal_slot: Option<usize>,
    pub pulse_feed: PulseFeed,
    pub hovered_pulse_idx: Option<usize>,
    pub active_section: u8,
    pub pending_scroll_y: Option<f32>,
    pub search_open: bool,
    pub search_input: TextEdit,
    pub search_results: Vec<StoreItem>,
    pub searching: bool,
    pub last_search_query: String,
    pub local_watchlist: Vec<u32>,
    pub steam_wishlist_ids: Vec<u32>,
    pub wishlist_items: Vec<StoreItem>,
    pub wishlist_steam_count: usize,
    pub wishlist_private: bool,
    pub wishlist_loading: bool,
    pub wishlist_sort: WishlistSort,
    pub dossier_item: Option<StoreItem>,
    pub dossier_extra: Option<StoreDossierExtra>,
    pub dossier_loading: bool,
    pub dossier_tab: DossierTab,
    pub spec_tier: SpecTier,
    pub media_page: usize,
    pub active_media_idx: Option<usize>,
    pub full_media_slot: Option<Pixels>,
    pub full_media_loaded_idx: Option<usize>,
    pub full_media_seq: u64,
    /// Lazy single fixed video surface reused in-place (0 ImageAtlas leaks across plays)
    pub video_slot: Option<Pixels>,
    pub video_player: Option<EmbeddedVideoPlayer>,
    pub video_status: VideoStatus,
    pub video_fullscreen: bool,
    pub trailer_idx: usize,
    pub pending_trailer_play: bool,
    pub dossier_cache: VecDeque<(u32, StoreDossierExtra)>,
    pub active_palette: GamePalette,
    pub palette_cache: HashMap<u32, GamePalette>,
    pub spotlight_cache: VecDeque<CachedStoreHero>,
    pub active_backdrop_appid: u32,
    pub loaded_backdrop_appid: u32,
    pub pending_backdrop: Option<(StoreItem, f64)>,
    pub hero_seq: u64,
    pub plate_seq: u64,
    pub media_seq: u64,
    /// Lazy 5 fixed 300x450 slots (up to 12 pages x 5 Weekly Deals)
    pub plate_slots: Option<[Pixels; DEALS_PER_PAGE]>,
    pub plate_appids: [u32; DEALS_PER_PAGE],
    /// Lazy 4 fixed 480x270 slots (allocated only once Dossier opens)
    pub media_slots: Option<[Pixels; 4]>,
    pub media_loaded: [bool; 4],
    /// Lazy 64 fixed 216x100 sliding-window ring thumbnail slots for Wishlist & Search rows
    pub thumb_slots: Option<Vec<Pixels>>,
    pub thumb_appids: HashMap<u32, usize>,
    pub thumb_slot_appids: [u32; MAX_THUMB_SLOTS],
    pub thumb_slot_loaded: [bool; MAX_THUMB_SLOTS],
    pub thumb_window_start: usize,
    pub wishlist_scroll_y: Arc<AtomicU32>,
}

impl StoreState {
    fn new(default_palette: GamePalette) -> Self {
        Self {
            view: StoreView::Landing,
            prev_view: StoreView::Landing,
            frontpage: StoreFrontpage::default(),
            frontpage_loaded: false,
            frontpage_loading: false,
            hide_owned: false,
            spotlight_idx: 0,
            deals_page: 0,
            deals_sort: DealsSort::TopSpecials,
            hovered_deal_slot: None,
            pulse_feed: PulseFeed::LivePlayers,
            hovered_pulse_idx: None,
            active_section: 0,
            pending_scroll_y: None,
            search_open: false,
            search_input: TextEdit::new(""),
            search_results: Vec::new(),
            searching: false,
            last_search_query: String::new(),
            local_watchlist: load_local_watchlist(),
            steam_wishlist_ids: Vec::new(),
            wishlist_items: Vec::new(),
            wishlist_steam_count: 0,
            wishlist_private: false,
            wishlist_loading: false,
            wishlist_sort: WishlistSort::Discount,
            dossier_item: None,
            dossier_extra: None,
            dossier_loading: false,
            dossier_tab: DossierTab::Overview,
            spec_tier: SpecTier::Min,
            media_page: 0,
            active_media_idx: None,
            full_media_slot: None,
            full_media_loaded_idx: None,
            full_media_seq: 0,
            video_slot: None,
            video_player: None,
            video_status: VideoStatus::default(),
            video_fullscreen: false,
            trailer_idx: 0,
            pending_trailer_play: false,
            dossier_cache: VecDeque::with_capacity(8),
            active_palette: default_palette,
            palette_cache: HashMap::new(),
            spotlight_cache: VecDeque::with_capacity(SPOT_HERO_CACHE_CAP),
            active_backdrop_appid: 0,
            loaded_backdrop_appid: 0,
            pending_backdrop: None,
            hero_seq: 0,
            plate_seq: 0,
            media_seq: 0,
            plate_slots: None,
            plate_appids: [0; DEALS_PER_PAGE],
            media_slots: None,
            media_loaded: [false; 4],
            thumb_slots: None,
            thumb_appids: HashMap::new(),
            thumb_slot_appids: [0; MAX_THUMB_SLOTS],
            thumb_slot_loaded: [false; MAX_THUMB_SLOTS],
            thumb_window_start: 0,
            wishlist_scroll_y: Arc::new(AtomicU32::new(0)),
        }
    }

    pub fn ensure_plate_slots(&mut self) -> &[Pixels; DEALS_PER_PAGE] {
        self.plate_slots.get_or_insert_with(|| {
            let slots = [
                Pixels::new(),
                Pixels::new(),
                Pixels::new(),
                Pixels::new(),
                Pixels::new(),
            ];
            for (i, slot) in slots.iter().enumerate() {
                slot.set(
                    PLATE_W,
                    PLATE_H,
                    make_store_placeholder_rgba(PLATE_W, PLATE_H, (i as u32 + 1) * 17),
                );
            }
            slots
        })
    }

    pub fn ensure_media_slots(&mut self) -> &[Pixels; 4] {
        self.media_slots.get_or_insert_with(|| {
            let slots = [Pixels::new(), Pixels::new(), Pixels::new(), Pixels::new()];
            for (i, slot) in slots.iter().enumerate() {
                slot.set(
                    MEDIA_W,
                    MEDIA_H,
                    make_store_placeholder_rgba(MEDIA_W, MEDIA_H, (i as u32 + 5) * 23),
                );
            }
            slots
        })
    }

    pub fn ensure_full_media_slot(&mut self, seed: u32) -> &Pixels {
        self.full_media_slot.get_or_insert_with(|| {
            let p = Pixels::new();
            p.set(
                FULL_MEDIA_W,
                FULL_MEDIA_H,
                make_store_placeholder_rgba(FULL_MEDIA_W, FULL_MEDIA_H, seed),
            );
            p
        })
    }

    pub fn ensure_thumb_slots(&mut self) -> &[Pixels] {
        self.thumb_slots.get_or_insert_with(|| {
            (0..MAX_THUMB_SLOTS)
                .map(|i| {
                    let p = Pixels::new();
                    p.set(
                        THUMB_W,
                        THUMB_H,
                        make_store_placeholder_rgba(THUMB_W, THUMB_H, (i as u32 + 3) * 19),
                    );
                    p
                })
                .collect()
        })
    }

    pub fn wishlist_badge_count(&self) -> usize {
        if self.steam_wishlist_ids.is_empty() && self.wishlist_items.is_empty() {
            return self.local_watchlist.len();
        }
        let mut uniq: HashSet<u32> = self.steam_wishlist_ids.iter().copied().collect();
        for item in &self.wishlist_items {
            uniq.insert(item.appid);
        }
        for &id in &self.local_watchlist {
            uniq.insert(id);
        }
        uniq.len()
    }

    pub fn current_pulse_list(&self) -> &[StoreItem] {
        match self.pulse_feed {
            PulseFeed::LivePlayers => &self.frontpage.live_players,
            PulseFeed::TopSellers => &self.frontpage.top_sellers,
            PulseFeed::NewTrending => &self.frontpage.new_trending,
        }
    }
}

pub struct AppState {
    pub app_mode: AppMode,
    pub store: StoreState,
    store_art_worker: Arc<(Mutex<StoreArtQueue>, Condvar)>,
    pub store_art_rx: Receiver<StoreArtMsg>,
    pub store_net_rx: Receiver<StoreNetMsg>,
    pub accounts: Vec<SteamAccount>,
    pub active_account_idx: usize,
    pub account_modal_open: bool,
    pub add_game_modal_open: bool,
    pub add_game_title: TextEdit,
    pub add_game_exe: TextEdit,
    pub add_game_launch_opts: TextEdit,
    pub add_game_runtime_idx: usize,
    pub has_steam_api_key: bool,
    pub has_sgdb_api_key: bool,
    pub steam_api_key_input: TextEdit,
    pub sgdb_api_key_input: TextEdit,
    pub uninstall_prompt: Option<UninstallPrompt>,
    pub install_prompt: Option<InstallPrompt>,
    pub cloud_diff_prompt: Option<CloudDiffPrompt>,
    pub moving_appid: Option<(u32, String)>,
    pub launch_wizard: Option<LaunchWizardState>,
    pub mod_archive_modal: Option<ModArchiveModalState>,
    pub patch_chainer: Option<PatchChainerState>,
    pub mod_bisector_open: bool,
    pub mod_bisector_search: TextEdit,
    pub last_bisector_search_text: String,
    pub last_mod_search_text: String,
    pub mod_bisector_pinned_only: bool,
    pub pending_bisector_scroll_reset: bool,
    pub mod_list_scroll_y: Arc<AtomicU32>,
    pub mod_list_scroll_row: Arc<AtomicU32>,
    pub mod_list_scroll_dirty: Arc<AtomicBool>,
    pub pending_mod_list_scroll_reset: bool,
    pub active_bisect: Option<BisectSession>,
    pub sys_launch_profile: SystemLaunchProfile,
    pub games: Vec<GameEntry>,
    /// All AppIDs (base games + owned DLCs) parsed offline from Steam's `appcache/packageinfo.vdf`
    pub owned_package_appids: HashSet<u32>,
    // Single fixed-size GPU texture slots (reused in-place so Rune ImageAtlas never leaks pages)
    pub active_banner: Pixels,
    pub active_logo: Pixels,
    pub active_logo_visible: bool,
    pub active_art_appid: u32,
    art_lru: VecDeque<CachedArt>,
    ach_emblem_pool: Vec<Pixels>,
    ach_slot_appid: u32,
    ach_slot_ids: [u32; MAX_ACH_EMBLEM_SLOTS],
    ach_slot_loaded: [bool; MAX_ACH_EMBLEM_SLOTS],
    ach_window_start: usize,
    pub ach_scroll_y: Arc<AtomicU32>,
    art_gen: u64,
    art_worker: Arc<(Mutex<ArtWorkerState>, Condvar)>,
    pub worker_waker: Arc<Mutex<Option<Waker>>>,
    pub overrides: HashMap<u32, UserGameOverride>,
    pub custom_mod_roots: HashMap<u32, Vec<(String, String)>>,
    pub available_runtimes: Vec<String>,
    pub selected_idx: usize,
    pub tier: ViewTier,
    pub detail_tab: DetailTab,
    pub workshop_filter: WorkshopFilter,
    pub mod_sort: ModSort,
    pub mod_search: TextEdit,
    pub mod_root_filter: Option<String>,
    pub mod_install_busy: bool,
    pub workshop_sync_appid: Option<u32>,
    pub workshop_sync_label: String,
    pub workshop_sync_manifests: Option<(usize, usize)>,
    pub selected_mod_id: Option<u64>,
    pub mod_page_open: bool,
    pub editing_mods_dir: bool,
    pub mods_dir_input: TextEdit,
    pub filter: FilterMode,
    pub search: TextEdit,
    pub offline_mode: bool,
    pub download_region_cell_id: u32,
    pub system_readiness: SystemReadiness,
    pub downloads_paused: bool,
    pub download_queue: VecDeque<DownloadJob>,
    external_dl_probe_in_flight: bool,
    last_external_dl_poll_t: f64,
    pub active_session: Option<ActiveSession>,
    pub editing_launch_opts: bool,
    pub launch_opts_input: TextEdit,
    pub proton_picker_open: bool,
    pub latest_ge_proton: Option<ProtonReleaseInfo>,
    pub proton_update_busy: bool,
    /// Persistent inline feedback inside Compatibility Runtime: `(message, is_error)`.
    pub proton_status_msg: Option<(String, bool)>,
    pub exe_picker_open: bool,
    pub exe_candidates: Vec<String>,
    pub active_prefix_mb: f32,
    pub active_shader_mb: f32,
    pub storage_hygiene_open: bool,
    pub orphan_bloat: Vec<OrphanBloatEntry>,
    pub crash_autopsy: Option<(u32, String, String)>,
    pub last_auto_bumped_rung: Option<(u32, u8, u8)>,
    pub shim_cloud_push_appid: Option<(u32, String)>,
    pub status_toast: Option<(String, f64)>,
    pub last_poll_t: f64,
    // Live 3-color Matugen Aurora state
    pub aurora_phase: f32,
    pub last_aurora_t: f64,
    pub aurora_colors: [[f32; 3]; 3],
    pub aurora_target_colors: [[f32; 3]; 3],
    pub aurora_dirty: bool,
    // Async live Steam Web API, art/emblem decode, session monitor & login completion channels
    pub waker: Option<Waker>,
    pub api_rx: Receiver<TelemetryUpdate>,
    pub art_rx: Receiver<DecodedArtMsg>,
    pub ach_rx: Receiver<DecodedEmblemsMsg>,
    pub session_rx: Receiver<SessionProbeResult>,
    pub dl_rx: Receiver<LiveDownloadTelemetry>,
    update_check_rx: Receiver<HashMap<u32, u64>>,
    move_prog_tx: Sender<MoveProgress>,
    move_prog_rx: Receiver<MoveProgress>,
    cloud_sync_tx: Sender<(u32, Result<String, String>)>,
    cloud_sync_rx: Receiver<(u32, Result<String, String>)>,
    bloat_rx: Receiver<(u32, f32, f32)>,
    pub login_done_tx: Sender<()>,
    pub login_done_rx: Receiver<()>,
    pub quirks_tx: Sender<(u32, GameLaunchIntel)>,
    pub quirks_rx: Receiver<(u32, GameLaunchIntel)>,
    mod_install_tx: Sender<(u32, Result<ArchiveInstallOutcome, String>)>,
    mod_install_rx: Receiver<(u32, Result<ArchiveInstallOutcome, String>)>,
    mod_preview_tx: Sender<Result<ArchivePreview, String>>,
    mod_preview_rx: Receiver<Result<ArchivePreview, String>>,
    workshop_sync_tx: Sender<WorkshopSyncEvent>,
    workshop_sync_rx: Receiver<WorkshopSyncEvent>,
    exe_browse_tx: Sender<ExeBrowseResult>,
    exe_browse_rx: Receiver<ExeBrowseResult>,
    patch_tx: Sender<PatchWorkerEvent>,
    patch_rx: Receiver<PatchWorkerEvent>,
    proton_update_tx: Sender<ProtonUpdateMsg>,
    proton_update_rx: Receiver<ProtonUpdateMsg>,
    net_io_tx: Sender<NetIoJob>,
    probe_io_tx: Sender<ProbeIoJob>,
    driver_pages_trimmed: bool,
    driver_trim_at_t: Option<f64>,
    last_lib_sync_t: f64,
    lib_sync_in_flight: bool,
    pub fetched_appids: HashSet<u32>,
    workshop_meta_fetched: HashSet<u32>,
    hydrate_specs: HashMap<u32, HydrateJobSpec>,
    hydrate_worker: Arc<(Mutex<HydrateQueueState>, Condvar)>,
    hydrate_rx: Receiver<GameHydrationResult>,
    hydrate_tx: Sender<GameHydrationResult>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrontDispatch {
    Skip,
    Download,
    Verify,
}

/// Pure classifier deciding whether the front queue job should be dispatched right now.
pub fn classify_front_dispatch(
    downloads_paused: bool,
    dispatched: bool,
    is_move: bool,
    is_verify: bool,
) -> FrontDispatch {
    if downloads_paused || dispatched || is_move {
        FrontDispatch::Skip
    } else if is_verify {
        FrontDispatch::Verify
    } else {
        FrontDispatch::Download
    }
}

/// Pure completion predicate with consecutive-idle debounce so transient CDP dips or preempted
/// background updates never trigger false completion + premature Steam shutdown.
pub fn should_complete_download_job(
    downloads_paused: bool,
    is_verify: bool,
    is_move: bool,
    cdp_active_for_app: bool,
    installed_on_disk: bool,
    state_flags: u32,
    saw_active_bytes: bool,
    is_install: bool,
    bytes_to_download: u64,
    bytes_downloaded: u64,
    idle_polls: u8,
) -> bool {
    if downloads_paused || is_verify || is_move || cdp_active_for_app {
        return false;
    }
    let required_idle = if saw_active_bytes {
        3
    } else if !is_install {
        // Cold-start updates can still report stale StateFlags=4 for 5–15s until CM logon finishes.
        15
    } else {
        return false;
    };
    installed_on_disk
        && state_flags == 4
        && bytes_to_download <= bytes_downloaded
        && idle_polls >= required_idle
}

impl AppState {
    pub fn new() -> Self {
        let prof_boot = std::env::var_os("VAPOR_PROFILE_BOOT").is_some();
        let t_total = std::time::Instant::now();
        sync_awacy_if_stale();
        sync_baseline_mods_db_if_stale();
        ensure_thunderstore_cache_async();
        // Run independent startup probes concurrently instead of blocking frame 1 serially
        let t_probes = std::time::Instant::now();
        let (
            accounts,
            available_runtimes,
            owned_package_appids,
            sys_launch_profile,
            system_readiness,
            overrides,
            custom_mod_roots,
            binary_inspect_cache,
        ) = std::thread::scope(|s| {
            let h_acc = s.spawn(load_steam_accounts);
            let h_rt = s.spawn(discover_proton_runtimes);
            let h_pkg = s.spawn(load_owned_package_appids);
            let h_sys = s.spawn(SystemLaunchProfile::detect);
            let h_ready = s.spawn(detect_system_readiness);
            let h_bin = s.spawn(load_binary_inspect_cache);
            let overrides = load_user_overrides();
            let custom_mod_roots = load_custom_mod_roots();
            (
                h_acc.join().unwrap_or_default(),
                h_rt.join().unwrap_or_default(),
                h_pkg.join().unwrap_or_default(),
                h_sys.join().unwrap_or_else(|_| SystemLaunchProfile::detect()),
                h_ready.join().unwrap_or_default(),
                overrides,
                custom_mod_roots,
                h_bin.join().unwrap_or_default(),
            )
        });
        if prof_boot {
            eprintln!("[vapor-boot] probes={}ms", t_probes.elapsed().as_millis());
        }
        let saved_primary = load_primary_steamid64();
        let primary_idx = saved_primary
            .and_then(|sid| accounts.iter().position(|a| a.steamid64 == sid))
            .unwrap_or(0);
        if saved_primary.is_none() {
            if let Some(first) = accounts.get(primary_idx) {
                save_primary_steamid64(first.steamid64);
            }
        }
        let offline_default = accounts
            .get(primary_idx)
            .map(|a| a.wants_offline)
            .unwrap_or(false);
        let has_steam_api_key = read_config_key("STEAM_API_KEY").is_some();
        let has_sgdb_api_key = read_config_key("STEAMGRIDDB_API_KEY").is_some();

        let (real_games, hydrate_specs) = build_real_library(
            &accounts,
            primary_idx,
            &overrides,
            &custom_mod_roots,
            &available_runtimes,
            &owned_package_appids,
            &binary_inspect_cache,
            false,
            prof_boot,
        );
        let mut games = if real_games.is_empty() {
            build_fallback_library(&available_runtimes)
        } else {
            real_games
        };

        // Decode ONLY the single currently selected game's artwork into fixed-size reused active slots
        let t_art = std::time::Instant::now();
        let active_banner = Pixels::new();
        let active_logo = Pixels::new();
        let mut active_logo_visible = false;
        let mut active_art_appid = 0;
        let mut art_lru = VecDeque::with_capacity(ART_LRU_CAP);
        if let Some(first) = games.first_mut() {
            let decoded = decode_game_art_raw(first.appid, default_seed_colors(1), 1);
            if decoded.needs_disk_cache {
                write_fast_hero_cache(first.appid, &decoded.banner_rgba);
            }
            active_banner.set(BANNER_W, BANNER_H, decoded.banner_rgba.clone());
            if let Some(ref lrgba) = decoded.logo_rgba {
                active_logo.set(LOGO_W, LOGO_H, lrgba.clone());
                active_logo_visible = true;
            }
            first.palette = decoded.palette;
            active_art_appid = first.appid;
            art_lru.push_back(CachedArt {
                appid: first.appid,
                data: decoded,
            });
            release_freed_heap_to_os();
        }
        if prof_boot {
            eprintln!("[vapor-boot] first_art={}ms", t_art.elapsed().as_millis());
        }

        let init_pal = games[0].palette;
        let init_aurora = init_pal.aurora_rgb;
        update_aurora_surface(
            &init_aurora,
            [
                init_pal.bg_deep.r * 255.0,
                init_pal.bg_deep.g * 255.0,
                init_pal.bg_deep.b * 255.0,
            ],
            0.0,
        );

        let initial_opts = games[0].launch_options.clone();
        let initial_mods_dir = games[0].mods_dir.clone();
        let first_mod = games[0]
            .mods
            .first()
            .map(|m| m.id)
            .or_else(|| games[0].local_mods.first().map(|m| m.id));

        let (api_tx, api_rx) = channel();
        let (art_tx, art_rx) = channel();
        let (ach_tx, ach_rx) = channel();
        let (session_tx, session_rx) = channel();
        let (dl_tx, dl_rx) = channel();
        let (update_check_tx, update_check_rx) = channel::<HashMap<u32, u64>>();
        let (move_prog_tx, move_prog_rx) = channel::<MoveProgress>();
        let (cloud_sync_tx, cloud_sync_rx) = channel::<(u32, Result<String, String>)>();
        let (login_done_tx, login_done_rx) = channel();
        let (quirks_tx, quirks_rx) = channel();
        let (mod_install_tx, mod_install_rx) = channel();
        let (mod_preview_tx, mod_preview_rx) = channel();
        let (workshop_sync_tx, workshop_sync_rx) = channel();
        let (exe_browse_tx, exe_browse_rx) = channel();
        let (patch_tx, patch_rx) = channel();
        let (proton_update_tx, proton_update_rx) = channel();

        // Single persistent background worker for hero art, neighbor prefetch, fast JPEG warming,
        // and achievement emblems -> eliminates multi-thread glibc malloc arena bloat!
        let warm_appids: VecDeque<u32> = games
            .iter()
            .filter(|g| g.is_installed() && !has_fast_hero_cache(g.appid))
            .take(40)
            .map(|g| g.appid)
            .collect();
        let art_worker = Arc::new((
            Mutex::new(ArtWorkerState {
                warm_appids,
                ..Default::default()
            }),
            Condvar::new(),
        ));
        let worker_waker: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
        if !cfg!(test) {
            spawn_single_art_worker(
                Arc::clone(&art_worker),
                art_tx.clone(),
                ach_tx.clone(),
                Arc::clone(&worker_waker),
            );
        }

        let (store_art_tx, store_art_rx) = channel();
        let (store_net_tx, store_net_rx) = channel();
        let (net_io_tx, net_io_rx) = channel::<NetIoJob>();
        let (probe_io_tx, probe_io_rx) = channel::<ProbeIoJob>();
        let (bloat_tx, bloat_rx) = channel::<(u32, f32, f32)>();
        let (hydrate_tx, hydrate_rx) = channel::<GameHydrationResult>();
        let mut init_hydrate_q = VecDeque::new();
        let mut init_hydrate_ids = HashSet::new();
        for g in &games {
            if let Some(spec) = hydrate_specs.get(&g.appid) {
                if init_hydrate_ids.insert(g.appid) {
                    init_hydrate_q.push_back(spec.clone());
                }
            }
        }
        let hydrate_worker = Arc::new((
            Mutex::new(HydrateQueueState {
                queue: init_hydrate_q,
                queued_ids: init_hydrate_ids,
                specs_by_id: hydrate_specs.clone(),
                hydrated_ids: HashSet::new(),
                reset_gen: 0,
            }),
            Condvar::new(),
        ));
        let store_art_worker = Arc::new((Mutex::new(StoreArtQueue::default()), Condvar::new()));
        if !cfg!(test) {
            spawn_game_hydrate_worker(
                Arc::clone(&hydrate_worker),
                hydrate_tx.clone(),
                Arc::clone(&worker_waker),
                binary_inspect_cache,
            );
            spawn_store_art_worker(
                Arc::clone(&store_art_worker),
                store_art_tx,
                Arc::clone(&worker_waker),
            );
            spawn_net_io_worker(
                net_io_rx,
                api_tx.clone(),
                store_net_tx.clone(),
                Arc::clone(&art_worker),
                Arc::clone(&worker_waker),
            );
            spawn_probe_io_worker(
                probe_io_rx,
                session_tx.clone(),
                dl_tx.clone(),
                bloat_tx,
                Arc::clone(&worker_waker),
            );
            if !offline_default {
                let waker_u = Arc::clone(&worker_waker);
                let _ = std::thread::Builder::new()
                    .name("vapor-update-check".into())
                    .spawn(move || {
                        let installed: Vec<(u32, u64, String)> = scan_installed_manifests()
                            .into_iter()
                            .filter(|m| m.appid < 0x8000_0000 && m.build_id > 0)
                            .map(|m| (m.appid, m.build_id, m.beta_key))
                            .collect();
                        if installed.is_empty() {
                            return;
                        }
                        let updates = check_remote_updates_cached(&installed);
                        if !updates.is_empty() {
                            let _ = update_check_tx.send(updates);
                            if let Ok(g) = waker_u.lock() {
                                if let Some(w) = g.as_ref() {
                                    w();
                                }
                            }
                        }
                    });
            }
        }
        let store_default_pal = games
            .first()
            .map(|g| g.palette)
            .unwrap_or_else(|| make_fallback_palette(default_seed_colors(1)));
        let store = StoreState::new(store_default_pal);

        let mut s = Self {
            app_mode: AppMode::Library,
            store,
            store_art_worker,
            store_art_rx,
            store_net_rx,
            accounts,
            active_account_idx: primary_idx,
            account_modal_open: false,
            add_game_modal_open: false,
            add_game_title: TextEdit::new(""),
            add_game_exe: TextEdit::new(""),
            add_game_launch_opts: TextEdit::new(""),
            add_game_runtime_idx: 0,
            has_steam_api_key,
            has_sgdb_api_key,
            steam_api_key_input: TextEdit::new(""),
            sgdb_api_key_input: TextEdit::new(""),
            uninstall_prompt: None,
            install_prompt: None,
            cloud_diff_prompt: None,
            moving_appid: None,
            launch_wizard: None,
            mod_archive_modal: None,
            patch_chainer: None,
            mod_bisector_open: false,
            mod_bisector_search: TextEdit::new(""),
            last_bisector_search_text: String::new(),
            last_mod_search_text: String::new(),
            mod_bisector_pinned_only: false,
            pending_bisector_scroll_reset: false,
            mod_list_scroll_y: Arc::new(AtomicU32::new(0)),
            mod_list_scroll_row: Arc::new(AtomicU32::new(0)),
            mod_list_scroll_dirty: Arc::new(AtomicBool::new(false)),
            pending_mod_list_scroll_reset: false,
            active_bisect: None,
            sys_launch_profile,
            games,
            owned_package_appids,
            active_banner,
            active_logo,
            active_logo_visible,
            active_art_appid,
            art_lru,
            ach_emblem_pool: Vec::new(),
            ach_slot_appid: 0,
            ach_slot_ids: [0; MAX_ACH_EMBLEM_SLOTS],
            ach_slot_loaded: [false; MAX_ACH_EMBLEM_SLOTS],
            ach_window_start: 0,
            ach_scroll_y: Arc::new(AtomicU32::new(0)),
            art_gen: 0,
            art_worker,
            worker_waker,
            overrides,
            custom_mod_roots,
            available_runtimes,
            selected_idx: 0,
            tier: ViewTier::Tier1,
            detail_tab: DetailTab::Overview,
            workshop_filter: WorkshopFilter::Installed,
            mod_sort: ModSort::Recent,
            mod_search: TextEdit::new(""),
            mod_root_filter: None,
            mod_install_busy: false,
            workshop_sync_appid: None,
            workshop_sync_label: String::new(),
            workshop_sync_manifests: None,
            selected_mod_id: first_mod,
            mod_page_open: false,
            editing_mods_dir: false,
            mods_dir_input: TextEdit::new(&initial_mods_dir),
            filter: FilterMode::All,
            search: TextEdit::new(""),
            offline_mode: offline_default,
            download_region_cell_id: load_download_region_cell_id(),
            system_readiness,
            downloads_paused: false,
            download_queue: VecDeque::new(),
            external_dl_probe_in_flight: false,
            last_external_dl_poll_t: 0.0,
            active_session: None,
            editing_launch_opts: false,
            launch_opts_input: TextEdit::new(&initial_opts),
            proton_picker_open: false,
            latest_ge_proton: None,
            proton_update_busy: false,
            proton_status_msg: None,
            exe_picker_open: false,
            exe_candidates: Vec::new(),
            active_prefix_mb: 0.0,
            active_shader_mb: 0.0,
            storage_hygiene_open: false,
            orphan_bloat: Vec::new(),
            crash_autopsy: None,
            last_auto_bumped_rung: None,
            shim_cloud_push_appid: None,
            status_toast: None,
            last_poll_t: 0.0,
            aurora_phase: 0.0,
            last_aurora_t: 0.0,
            aurora_colors: init_aurora,
            aurora_target_colors: init_aurora,
            aurora_dirty: false,
            waker: None,
            api_rx,
            art_rx,
            ach_rx,
            session_rx,
            dl_rx,
            update_check_rx,
            move_prog_tx,
            move_prog_rx,
            cloud_sync_tx,
            cloud_sync_rx,
            bloat_rx,
            login_done_tx,
            login_done_rx,
            quirks_tx,
            quirks_rx,
            mod_install_tx,
            mod_install_rx,
            mod_preview_tx,
            mod_preview_rx,
            workshop_sync_tx,
            workshop_sync_rx,
            exe_browse_tx,
            exe_browse_rx,
            patch_tx,
            patch_rx,
            proton_update_tx,
            proton_update_rx,
            net_io_tx,
            probe_io_tx,
            driver_pages_trimmed: false,
            driver_trim_at_t: None,
            last_lib_sync_t: -100.0,
            lib_sync_in_flight: false,
            fetched_appids: HashSet::new(),
            workshop_meta_fetched: HashSet::new(),
            hydrate_specs,
            hydrate_worker,
            hydrate_rx,
            hydrate_tx,
        };
        if !cfg!(test) {
            let ptx = s.proton_update_tx.clone();
            let pwaker = Arc::clone(&s.worker_waker);
            std::thread::spawn(move || {
                let latest = fetch_latest_ge_proton_release(false);
                let _ = ptx.send(ProtonUpdateMsg::LatestChecked(latest));
                if let Ok(guard) = pwaker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            });
            // Non-blocking startup stale-cache refresh: if owned-game caches are >6h old,
            // refresh asynchronously after the window opens instead of stalling AppState::new().
            if any_account_owned_cache_stale(&s.accounts) {
                s.lib_sync_in_flight = true;
                let primary_sid = s.active_account().map(|a| a.steamid64);
                let _ = s
                    .net_io_tx
                    .send(NetIoJob::LibrarySync { steamid64: primary_sid });
            }
        }
        s.enqueue_neighbor_prefetch(0);
        s.request_live_telemetry_for_selected();
        if prof_boot {
            eprintln!("[vapor-boot] total={}ms (games={})", t_total.elapsed().as_millis(), s.games.len());
        }
        s
    }

    pub fn active_account(&self) -> Option<&SteamAccount> {
        self.accounts.get(self.active_account_idx)
    }

    pub fn account_game_count(&self, sid64: u64) -> usize {
        self.games
            .iter()
            .filter(|g| g.owner_steamid64 == Some(sid64))
            .count()
    }

    pub fn selected_game(&self) -> &GameEntry {
        &self.games[self.selected_idx.min(self.games.len().saturating_sub(1))]
    }

    /// Active Matugen palette driving Aurora & glass tokens across both Library and Store modes.
    pub fn active_palette(&self) -> GamePalette {
        match self.app_mode {
            AppMode::Library => self.selected_game().palette,
            AppMode::Store => self.store.active_palette,
        }
    }

    pub fn is_owned_appid(&self, appid: u32) -> bool {
        appid > 0
            && (self.owned_package_appids.contains(&appid)
                || self.games.iter().any(|g| g.appid == appid))
    }

    /// Pure visual filter helpers (zero API changes): hide games already in the user's library when `hide_owned` is on.
    /// Zero-clone borrowed variants used during 60 FPS UI rendering.
    pub fn store_visible_spotlights_refs(&self) -> Vec<&StoreItem> {
        if !self.store.hide_owned {
            return self.store.frontpage.spotlights.iter().collect();
        }
        let mut out: Vec<&StoreItem> = self
            .store
            .frontpage
            .spotlights
            .iter()
            .filter(|i| !self.is_owned_appid(i.appid))
            .collect();
        if out.len() < 4 {
            for item in self
                .store
                .frontpage
                .weekly_deals
                .iter()
                .chain(self.store.frontpage.top_sellers.iter())
                .chain(self.store.frontpage.new_trending.iter())
            {
                if !self.is_owned_appid(item.appid)
                    && !item.short_desc.is_empty()
                    && !out.iter().any(|x| x.appid == item.appid)
                {
                    out.push(item);
                    if out.len() >= 4 {
                        break;
                    }
                }
            }
        }
        out
    }

    pub fn store_visible_spotlights(&self) -> Vec<StoreItem> {
        self.store_visible_spotlights_refs()
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn store_visible_deals_refs(&self) -> Vec<&StoreItem> {
        let mut deals: Vec<&StoreItem> = self
            .store
            .frontpage
            .weekly_deals
            .iter()
            .filter(|i| !self.store.hide_owned || !self.is_owned_appid(i.appid))
            .collect();
        if self.store.deals_sort == DealsSort::Deepest {
            // Stable sort: steepest discount first, preserving Steam top-seller relevance on ties.
            deals.sort_by(|a, b| b.discount_pct.cmp(&a.discount_pct));
        }
        deals.truncate(MAX_DEALS_TOTAL);
        deals
    }

    pub fn store_visible_deals(&self) -> Vec<StoreItem> {
        self.store_visible_deals_refs()
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn store_visible_deals_page_refs(&self) -> Vec<&StoreItem> {
        let all = self.store_visible_deals_refs();
        let total = all.len();
        if total == 0 {
            return Vec::new();
        }
        let max_page = total.saturating_sub(1) / DEALS_PER_PAGE;
        let page = self.store.deals_page.min(max_page);
        let start = page * DEALS_PER_PAGE;
        let end = (start + DEALS_PER_PAGE).min(total);
        all[start..end].to_vec()
    }

    pub fn store_visible_deals_page(&self) -> Vec<StoreItem> {
        self.store_visible_deals_page_refs()
            .into_iter()
            .cloned()
            .collect()
    }

    /// Rankings (Activity Pulse / Top Sellers / New & Trending) never hide owned games so ranks stay accurate.
    pub fn store_visible_pulse_refs(&self) -> Vec<&StoreItem> {
        self.store.current_pulse_list().iter().collect()
    }

    pub fn store_visible_pulse(&self) -> Vec<StoreItem> {
        self.store_visible_pulse_refs()
            .into_iter()
            .cloned()
            .collect()
    }

    pub fn store_toggle_hide_owned(&mut self) {
        self.store.hide_owned = !self.store.hide_owned;
        self.store.spotlight_idx = 0;
        self.store.deals_page = 0;
        self.store.hovered_deal_slot = None;
        self.store.hovered_pulse_idx = None;
        self.store.pending_backdrop = None;
        if self.store.view == StoreView::Landing {
            self.restore_store_spotlight_hero();
            self.enqueue_spotlight_prefetch();
            self.request_store_deals_plates_async();
        } else if self.store.view == StoreView::Wishlist {
            let sorted = self.store_visible_wishlist_sorted();
            let start = self.current_wishlist_window_start(sorted.len());
            self.request_store_thumbs_window_async(&sorted, start);
        }
    }

    pub fn store_visible_wishlist_sorted(&self) -> Vec<StoreItem> {
        let mut items: Vec<StoreItem> = self
            .store
            .wishlist_items
            .iter()
            .filter(|i| !self.store.hide_owned || !self.is_owned_appid(i.appid))
            .cloned()
            .collect();
        match self.store.wishlist_sort {
            WishlistSort::Discount => {
                items.sort_by(|a, b| {
                    b.discount_pct
                        .cmp(&a.discount_pct)
                        .then_with(|| a.final_cents.cmp(&b.final_cents))
                });
            }
            WishlistSort::Price => {
                items.sort_by(|a, b| a.final_cents.cmp(&b.final_cents));
            }
            WishlistSort::Title => {
                items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            }
        }
        items
    }

    pub fn store_set_wishlist_sort(&mut self, sort: WishlistSort) {
        if self.store.wishlist_sort != sort {
            self.store.wishlist_sort = sort;
            let sorted = self.store_visible_wishlist_sorted();
            let start = self.current_wishlist_window_start(sorted.len());
            self.request_store_thumbs_window_async(&sorted, start);
        }
    }

    pub fn open_store(&mut self) {
        self.app_mode = AppMode::Store;
        self.launch_wizard = None;
        self.install_prompt = None;
        self.uninstall_prompt = None;
        self.cloud_diff_prompt = None;
        self.account_modal_open = false;
        // Clear shared hero/logo ownership so Library art NEVER bleeds into Store views
        self.store.active_backdrop_appid = 0;
        self.store.loaded_backdrop_appid = 0;
        self.active_logo_visible = false;
        // Evict Library decoded hero LRU (~11.1 MB) while browsing Store so PSS stays under budget
        self.art_lru.clear();
        release_freed_heap_to_os();
        self.driver_trim_at_t = Some(self.last_poll_t + 2.5);
        self.store.ensure_plate_slots();
        if !self.store.frontpage_loaded && !self.store.frontpage_loading {
            self.store.frontpage_loading = true;
            if !cfg!(test) {
                let _ = self.net_io_tx.send(NetIoJob::StoreFrontpage);
            }
        } else {
            match self.store.view {
                StoreView::Dossier => {
                    if let Some(item) = self.store.dossier_item.clone() {
                        self.store_open_dossier(item);
                    } else {
                        self.store.view = StoreView::Landing;
                        self.restore_store_spotlight_hero();
                        self.enqueue_spotlight_prefetch();
                        self.request_store_deals_plates_async();
                    }
                }
                StoreView::Wishlist => {
                    self.restore_store_spotlight_hero();
                    let sorted = self.store_visible_wishlist_sorted();
                    let start = self.current_wishlist_window_start(sorted.len());
                    self.request_store_thumbs_window_async(&sorted, start);
                }
                StoreView::Search => {
                    self.restore_store_spotlight_hero();
                    let results = self.store.search_results.clone();
                    self.request_store_thumbs_async(&results);
                }
                StoreView::Landing => {
                    self.restore_store_spotlight_hero();
                    self.enqueue_spotlight_prefetch();
                    self.request_store_deals_plates_async();
                }
            }
        }
        // Also fetch Wishlist count in background if not yet hydrated
        if !self.store.wishlist_loading && self.store.wishlist_items.is_empty() {
            self.refresh_store_wishlist_async();
        }
    }

    pub fn open_library(&mut self) {
        self.store_stop_trailer();
        self.app_mode = AppMode::Library;
        self.store.search_open = false;
        self.store.pending_backdrop = None;
        self.store.active_backdrop_appid = 0;
        self.store.loaded_backdrop_appid = 0;
        // Reclaim transient Store metadata & pending art queues when returning to Library.
        // Keep GPU Pixels slots (`media_slots`, `thumb_slots`, `full_media_slot`) allocated for app
        // lifetime so Rune's ImageAtlas never leaks pages across Library <-> Store transitions.
        self.store.dossier_extra = None;
        self.store.dossier_cache.clear();
        self.store.active_media_idx = None;
        self.store.full_media_loaded_idx = None;
        self.store.media_loaded = [false; 4];
        self.store.thumb_appids.clear();
        self.store.thumb_slot_appids = [0; MAX_THUMB_SLOTS];
        self.store.thumb_slot_loaded = [false; MAX_THUMB_SLOTS];
        self.store.thumb_window_start = 0;
        self.store.spotlight_cache.clear();
        self.store.palette_cache.clear();
        self.store.search_results.clear();
        self.store.search_results.shrink_to_fit();
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.latest_hero = None;
            q.latest_palette = None;
            q.plates.clear();
            q.media.clear();
            q.thumbs.clear();
            q.warm_heroes.clear();
        }
        release_freed_heap_to_os();
        self.driver_trim_at_t = Some(self.last_poll_t + 2.0);
        // Restore Library's active artwork & Matugen palette cleanly
        let idx = self.selected_idx;
        if let Some(g) = self.games.get(idx) {
            self.aurora_target_colors = g.palette.aurora_rgb;
            self.aurora_dirty = true;
        }
        self.active_art_appid = 0;
        self.request_art_async(idx, false);
        self.last_lib_sync_t = -100.0;
    }

    pub fn open_owned_game_from_store(&mut self, appid: u32) {
        self.store_stop_trailer();
        if let Some(idx) = self.games.iter().position(|g| g.appid == appid) {
            self.app_mode = AppMode::Library;
            self.store.search_open = false;
            self.active_art_appid = 0;
            self.open_tier2(idx);
        }
    }

    pub fn hydrate_store_frontpage_sync(&mut self, fp: StoreFrontpage) {
        let hydrated_ok = !fp.live_players.is_empty() || !fp.spotlights.is_empty();
        self.store.frontpage = fp;
        self.store.frontpage_loaded = hydrated_ok;
        self.store.frontpage_loading = false;
        self.store.spotlight_idx = 0;
        self.store.deals_page = 0;
        self.store.hovered_deal_slot = None;
        self.store.hovered_pulse_idx = None;
        self.store.spotlight_cache.clear();
        if let Some(first) = self.store_visible_spotlights().first().cloned() {
            self.request_store_hero_async(&first);
        }
        self.enqueue_spotlight_prefetch();
        self.request_store_deals_plates_async();
        if matches!(
            self.store.pulse_feed,
            PulseFeed::TopSellers | PulseFeed::NewTrending
        ) {
            let items = self.store_visible_pulse();
            self.request_store_thumbs_async(&items);
        }
    }

    pub fn cache_store_spotlight_hero(
        &mut self,
        appid: u32,
        banner_rgba: Vec<u8>,
        logo_rgba: Option<Vec<u8>>,
        palette: GamePalette,
    ) {
        if let Some(pos) = self
            .store
            .spotlight_cache
            .iter()
            .position(|c| c.appid == appid)
        {
            self.store.spotlight_cache.remove(pos);
        } else if self.store.spotlight_cache.len() >= SPOT_HERO_CACHE_CAP {
            self.store.spotlight_cache.pop_front();
        }
        self.store.spotlight_cache.push_back(CachedStoreHero {
            appid,
            banner_rgba,
            logo_rgba,
            palette,
        });
    }

    pub fn enqueue_spotlight_prefetch(&mut self) {
        if cfg!(test) {
            return;
        }
        let spots = self.store_visible_spotlights();
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.warm_heroes.clear();
            for sp in spots.into_iter().take(SPOT_HERO_CACHE_CAP) {
                if !self.store.spotlight_cache.iter().any(|c| c.appid == sp.appid) {
                    q.warm_heroes.push_back(StoreArtReq::WarmHero {
                        appid: sp.appid,
                        hero_url: sp.hero_url,
                        logo_url: sp.logo_url,
                        header_url: sp.header_url,
                        fallback_colors: sp.fallback_colors,
                    });
                }
            }
            if !q.warm_heroes.is_empty() {
                self.store_art_worker.1.notify_one();
            }
        }
    }

    pub fn restore_store_spotlight_hero(&mut self) {
        let spots = self.store_visible_spotlights();
        if spots.is_empty() {
            return;
        }
        let idx = self.store.spotlight_idx.min(spots.len() - 1);
        self.store.spotlight_idx = idx;
        let sp = spots[idx].clone();
        if self.store.active_backdrop_appid != sp.appid {
            self.request_store_hero_async(&sp);
        }
    }

    pub fn store_go_home(&mut self) {
        self.store_stop_trailer();
        self.store.view = StoreView::Landing;
        self.store.search_open = false;
        self.store.hovered_deal_slot = None;
        self.store.hovered_pulse_idx = None;
        self.store.dossier_extra = None;
        self.store.active_media_idx = None;
        self.store.full_media_loaded_idx = None;
        self.store.media_loaded = [false; 4];
        release_freed_heap_to_os();
        self.restore_store_spotlight_hero();
    }

    pub fn store_select_pulse_feed(&mut self, feed: PulseFeed) {
        self.store.pulse_feed = feed;
        self.store.hovered_pulse_idx = None;
        if matches!(feed, PulseFeed::TopSellers | PulseFeed::NewTrending) {
            let items = self.store_visible_pulse();
            self.request_store_thumbs_async(&items);
        }
    }

    pub fn request_store_hero_async(&mut self, item: &StoreItem) {
        if item.appid == 0 {
            return;
        }
        self.store.hero_seq = self.store.hero_seq.wrapping_add(1);
        let seq = self.store.hero_seq;
        self.store.active_backdrop_appid = item.appid;

        // Instant zero-lag hit when switching Spotlight heroes already warmed in RAM cache
        if let Some(pos) = self
            .store
            .spotlight_cache
            .iter()
            .position(|c| c.appid == item.appid)
        {
            if let Some(hit) = self.store.spotlight_cache.remove(pos) {
                self.active_banner.set(BANNER_W, BANNER_H, hit.banner_rgba.clone());
                self.store.loaded_backdrop_appid = item.appid;
                if let Some(ref lrgba) = hit.logo_rgba {
                    self.active_logo.set(LOGO_W, LOGO_H, lrgba.clone());
                    self.active_logo_visible = true;
                } else {
                    self.active_logo_visible = false;
                }
                self.store.active_palette = hit.palette;
                self.aurora_target_colors = hit.palette.aurora_rgb;
                self.aurora_dirty = true;
                self.store.spotlight_cache.push_back(hit);
                return;
            }
        }

        self.active_logo_visible = false;

        let fallback_pal = self
            .store
            .palette_cache
            .get(&item.appid)
            .copied()
            .unwrap_or_else(|| make_fallback_palette(item.fallback_colors));
        self.store.active_palette = fallback_pal;
        self.aurora_target_colors = fallback_pal.aurora_rgb;
        self.aurora_dirty = true;
        if cfg!(test) {
            return;
        }
        let req = StoreArtReq::Hero {
            seq,
            appid: item.appid,
            hero_url: item.hero_url.clone(),
            logo_url: item.logo_url.clone(),
            header_url: item.header_url.clone(),
            fallback_colors: item.fallback_colors,
        };
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.latest_hero = Some(req);
            self.store_art_worker.1.notify_one();
        }
    }

    pub fn request_store_deals_plates_async(&mut self) {
        self.store.plate_seq = self.store.plate_seq.wrapping_add(1);
        let seq = self.store.plate_seq;
        let slice: Vec<StoreItem> = self.store_visible_deals_page();
        self.store.ensure_plate_slots();
        for slot in 0..DEALS_PER_PAGE {
            if let Some(item) = slice.get(slot) {
                if self.store.plate_appids[slot] != item.appid {
                    self.store.plate_appids[slot] = item.appid;
                    if let Some(ref slots) = self.store.plate_slots {
                        slots[slot].set(
                            PLATE_W,
                            PLATE_H,
                            make_store_placeholder_rgba(PLATE_W, PLATE_H, item.appid),
                        );
                    }
                }
            } else {
                self.store.plate_appids[slot] = 0;
            }
        }
        if cfg!(test) {
            return;
        }
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.plates.clear();
            for (slot, item) in slice.into_iter().enumerate() {
                q.plates.push_back(StoreArtReq::Plate {
                    seq,
                    slot,
                    appid: item.appid,
                    capsule_url: item.capsule_2x3_url,
                    header_url: item.header_url,
                });
            }
            self.store_art_worker.1.notify_one();
        }
    }

    pub fn request_store_thumbs_async(&mut self, items: &[StoreItem]) {
        self.request_store_thumbs_window_async(items, 0);
    }

    pub fn current_wishlist_window_start(&self, total: usize) -> usize {
        let scroll_y = f32::from_bits(self.store.wishlist_scroll_y.load(Ordering::Relaxed));
        let first_visible = ((scroll_y - 80.0).max(0.0) / 61.0) as usize;
        first_visible
            .saturating_sub(16)
            .min(total.saturating_sub(MAX_THUMB_SLOTS))
    }

    /// Sliding-window 64-slot ring pool: keeps constant ~5.4 MB GPU/RAM for arbitrarily large
    /// Wishlists (177..5000+ titles) and reuses stable `idx % MAX_THUMB_SLOTS` slots with zero flicker.
    pub fn request_store_thumbs_window_async(&mut self, items: &[StoreItem], start: usize) {
        let clamped_start = start.min(items.len().saturating_sub(MAX_THUMB_SLOTS));
        let end = (clamped_start + MAX_THUMB_SLOTS).min(items.len());
        self.store.thumb_window_start = clamped_start;
        self.store.ensure_thumb_slots();
        self.store.thumb_appids.clear();
        let mut batch = Vec::new();
        for idx in clamped_start..end {
            let item = &items[idx];
            let slot = idx % MAX_THUMB_SLOTS;
            self.store.thumb_appids.insert(item.appid, slot);
            if self.store.thumb_slot_appids[slot] == item.appid
                && self.store.thumb_slot_loaded[slot]
            {
                continue;
            }
            self.store.thumb_slot_appids[slot] = item.appid;
            self.store.thumb_slot_loaded[slot] = false;
            if let Some(ref slots) = self.store.thumb_slots {
                slots[slot].set(
                    THUMB_W,
                    THUMB_H,
                    make_store_placeholder_rgba(THUMB_W, THUMB_H, item.appid),
                );
            }
            let url = if item.header_url.is_empty() {
                format!(
                    "https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{}/header.jpg",
                    item.appid
                )
            } else {
                item.header_url.clone()
            };
            batch.push((slot, item.appid, url));
        }
        if cfg!(test) || batch.is_empty() {
            return;
        }
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.thumbs.clear();
            q.thumbs.push_back(StoreArtReq::ThumbBatch { items: batch });
            self.store_art_worker.1.notify_one();
        }
    }

    fn sync_wishlist_thumb_window(&mut self) -> bool {
        if self.app_mode != AppMode::Store || self.store.view != StoreView::Wishlist {
            return false;
        }
        let est_total = self.store.wishlist_items.len();
        if est_total <= MAX_THUMB_SLOTS {
            return false;
        }
        let scroll_y = f32::from_bits(self.store.wishlist_scroll_y.load(Ordering::Relaxed));
        let first_visible = ((scroll_y - 80.0).max(0.0) / 61.0) as usize;
        let cur_start = self.store.thumb_window_start;
        let cur_end = (cur_start + MAX_THUMB_SLOTS).min(est_total);
        let near_top = cur_start > 0 && first_visible < cur_start + 6;
        let near_bottom = cur_end < est_total && first_visible + 28 > cur_end;
        if !near_top && !near_bottom {
            return false;
        }
        let sorted = self.store_visible_wishlist_sorted();
        let total = sorted.len();
        if total <= MAX_THUMB_SLOTS {
            return false;
        }
        let desired = first_visible
            .saturating_sub(16)
            .min(total.saturating_sub(MAX_THUMB_SLOTS));
        if desired != cur_start {
            self.request_store_thumbs_window_async(&sorted, desired);
            return true;
        }
        false
    }

    /// Shift Store Matugen Aurora immediately when hovering any game card or Pulse row WITHOUT
    /// overwriting Stage 01 Spotlight's artwork/title/description.
    pub fn request_store_hover_aurora(&mut self, item: &StoreItem) {
        if let Some(&pal) = self.store.palette_cache.get(&item.appid) {
            self.store.active_palette = pal;
            self.aurora_target_colors = pal.aurora_rgb;
            self.aurora_dirty = true;
            return;
        }
        let seed_pal = make_fallback_palette(item.fallback_colors);
        self.store.active_palette = seed_pal;
        self.aurora_target_colors = seed_pal.aurora_rgb;
        self.aurora_dirty = true;
        if cfg!(test) {
            return;
        }
        if let Ok(mut q) = self.store_art_worker.0.lock() {
            q.latest_palette = Some(StoreArtReq::Palette {
                appid: item.appid,
                hero_url: item.hero_url.clone(),
                header_url: item.header_url.clone(),
                fallback_colors: item.fallback_colors,
            });
            self.store_art_worker.1.notify_one();
        }
    }

    pub fn request_store_dossier_media_async(&mut self, appid: u32, urls: &[String]) {
        self.request_store_dossier_media_page_async(appid, self.store.media_page, urls);
    }

    pub fn request_store_dossier_media_page_async(
        &mut self,
        appid: u32,
        page: usize,
        urls: &[String],
    ) {
        self.store.media_seq = self.store.media_seq.wrapping_add(1);
        let seq = self.store.media_seq;
        self.store.media_loaded = [false; 4];
        self.store.ensure_media_slots();
        let start = page.saturating_mul(4);
        for (slot, url) in urls.iter().skip(start).take(4).enumerate() {
            let global_idx = start + slot;
            if let Some(ref slots) = self.store.media_slots {
                slots[slot].set(
                    MEDIA_W,
                    MEDIA_H,
                    make_store_placeholder_rgba(MEDIA_W, MEDIA_H, appid.wrapping_add(global_idx as u32 * 31)),
                );
            }
            if !cfg!(test) {
                if let Ok(mut q) = self.store_art_worker.0.lock() {
                    if slot == 0 {
                        q.media.clear();
                    }
                    q.media.push_back(StoreArtReq::Media {
                        seq,
                        slot,
                        appid,
                        cache_key: format!("ss{global_idx}"),
                        url: url.clone(),
                    });
                }
            }
        }
        if !cfg!(test) && urls.len() > start {
            self.store_art_worker.1.notify_one();
        }
    }

    pub fn store_cycle_media_page(&mut self, delta: isize) {
        let Some(extra) = self.store.dossier_extra.as_ref() else {
            return;
        };
        let total = extra.screenshots.len();
        let pages = ((total + 3) / 4).max(1);
        let next = ((self.store.media_page as isize + delta).rem_euclid(pages as isize)) as usize;
        if next != self.store.media_page {
            self.store.media_page = next;
            let aid = extra.appid;
            let shots = extra.screenshots.clone();
            self.request_store_dossier_media_page_async(aid, next, &shots);
        }
    }

    pub fn store_open_full_media(&mut self, global_idx: usize) {
        self.store.video_fullscreen = false;
        let Some(extra) = self.store.dossier_extra.as_ref() else {
            return;
        };
        let total = extra.screenshots.len();
        if global_idx >= total {
            return;
        }
        self.store.active_media_idx = Some(global_idx);
        let target_page = global_idx / 4;
        if target_page != self.store.media_page {
            self.store.media_page = target_page;
            let aid = extra.appid;
            let shots = extra.screenshots.clone();
            self.request_store_dossier_media_page_async(aid, target_page, &shots);
        }
        let Some(extra) = self.store.dossier_extra.as_ref() else {
            return;
        };
        let aid = extra.appid;
        let full_url = extra
            .screenshots_full
            .get(global_idx)
            .or_else(|| extra.screenshots.get(global_idx))
            .cloned()
            .unwrap_or_default();
        if full_url.is_empty() {
            return;
        }
        let need_placeholder = self.store.full_media_loaded_idx != Some(global_idx);
        let pix = self
            .store
            .ensure_full_media_slot(aid.wrapping_add(global_idx as u32 * 41));
        if need_placeholder {
            pix.set(
                FULL_MEDIA_W,
                FULL_MEDIA_H,
                make_store_placeholder_rgba(
                    FULL_MEDIA_W,
                    FULL_MEDIA_H,
                    aid.wrapping_add(global_idx as u32 * 41),
                ),
            );
            self.store.full_media_loaded_idx = None;
        }
        self.store.full_media_seq = self.store.full_media_seq.wrapping_add(1);
        let seq = self.store.full_media_seq;
        if !cfg!(test) {
            if let Ok(mut q) = self.store_art_worker.0.lock() {
                q.latest_full_media = Some(StoreArtReq::FullMedia {
                    seq,
                    appid: aid,
                    idx: global_idx,
                    cache_key: format!("ssf{global_idx}"),
                    url: full_url,
                });
            }
            self.store_art_worker.1.notify_one();
        }
    }

    pub fn store_step_full_media(&mut self, delta: isize) {
        let total = self
            .store
            .dossier_extra
            .as_ref()
            .map(|e| e.screenshots.len())
            .unwrap_or(0);
        if total == 0 {
            return;
        }
        let cur = self.store.active_media_idx.unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(total as isize) as usize;
        self.store_open_full_media(next);
    }

    pub fn store_close_full_media(&mut self) {
        self.store.active_media_idx = None;
        self.store.full_media_loaded_idx = None;
        release_freed_heap_to_os();
    }

    /// Start embedded `libmpv` playback directly inside the Dossier Media trailer box.
    /// If dossier metadata is still loading, queues autoplay instead of jumping to the browser.
    pub fn store_start_trailer(&mut self) {
        let Some(item) = self.store.dossier_item.clone() else {
            return;
        };
        if self.store.dossier_loading && self.store.dossier_extra.is_none() {
            self.store.pending_trailer_play = true;
            return;
        }
        self.store.pending_trailer_play = false;
        let stream_url = self.store.dossier_extra.as_ref().and_then(|e| {
            e.trailers
                .get(self.store.trailer_idx)
                .or_else(|| e.trailers.first())
                .map(|t| t.stream_url.clone())
                .or_else(|| e.trailer_url.clone())
        });
        let Some(url) = stream_url else {
            self.open_target(&item.store_url(), &format!("{} trailer", item.name));
            return;
        };

        // Always drop any prior instance cleanly before starting a new stream
        self.store_stop_trailer();

        // Reuse one fixed Pixels slot forever so Rune's ImageAtlas never leaks pages
        let slot = self.store.video_slot.get_or_insert_with(|| {
            let p = Pixels::new();
            p.set(
                VIDEO_W,
                VIDEO_H,
                make_store_placeholder_rgba(VIDEO_W, VIDEO_H, item.appid),
            );
            p
        });
        let _ = slot;

        match EmbeddedVideoPlayer::start(
            item.appid,
            url.clone(),
            false,
            Arc::clone(&self.worker_waker),
        ) {
            Ok(player) => {
                self.store.video_status = VideoStatus::default();
                self.store.video_fullscreen = false;
                self.store.video_player = Some(player);
            }
            Err(_) => {
                self.open_target(&url, &format!("{} trailer", item.name));
            }
        }
    }

    pub fn store_cycle_trailer(&mut self, delta: isize) {
        let total = self
            .store
            .dossier_extra
            .as_ref()
            .map(|e| e.trailers.len())
            .unwrap_or(0);
        if total <= 1 {
            return;
        }
        let next = ((self.store.trailer_idx as isize + delta).rem_euclid(total as isize)) as usize;
        if next != self.store.trailer_idx {
            self.store.trailer_idx = next;
            if self.store.video_player.is_some() {
                self.store_start_trailer();
            }
        }
    }

    /// Immediately tear down `libmpv` render context + core + worker thread and return freed heap to the OS.
    pub fn store_stop_trailer(&mut self) {
        let had_video = self.store.video_player.is_some();
        self.store.video_player = None;
        self.store.video_status = VideoStatus::default();
        self.store.video_fullscreen = false;
        self.store.pending_trailer_play = false;
        if had_video {
            release_freed_heap_to_os();
            self.driver_trim_at_t = Some(self.last_poll_t + 1.0);
        }
    }

    pub fn store_toggle_trailer_pause(&mut self) {
        if let Some(ref p) = self.store.video_player {
            p.toggle_pause();
        }
    }

    pub fn store_toggle_trailer_mute(&mut self) {
        if let Some(ref p) = self.store.video_player {
            p.toggle_mute();
        }
    }

    pub fn store_seek_trailer(&mut self, delta: f64) {
        if let Some(ref p) = self.store.video_player {
            p.seek_delta(delta);
        }
    }

    pub fn store_toggle_trailer_fullscreen(&mut self) {
        if self.store.video_player.is_some() {
            self.store.active_media_idx = None;
            self.store.video_fullscreen = !self.store.video_fullscreen;
        }
    }

    /// Synchronously decode active hero/logo + current 4 deal plates + media (used by `--snap` headless scenes).
    pub fn hydrate_store_art_sync(&mut self) {
        let spots = self.store_visible_spotlights();
        if let Some(item) = match self.store.view {
            StoreView::Dossier => self.store.dossier_item.clone(),
            _ => spots.get(self.store.spotlight_idx).cloned(),
        } {
            let hero_bytes = fetch_store_image_cached(item.appid, "hero", &item.hero_url)
                .or_else(|| fetch_store_image_cached(item.appid, "hdr", &item.header_url));
            if let Some(bytes) = hero_bytes {
                if let Some((rgba, pal)) = decode_store_hero_bytes(&bytes, item.fallback_colors) {
                    self.active_banner.set(BANNER_W, BANNER_H, rgba);
                    self.store.active_backdrop_appid = item.appid;
                    self.store.loaded_backdrop_appid = item.appid;
                    self.store.active_palette = pal;
                    self.aurora_colors = pal.aurora_rgb;
                    self.aurora_target_colors = pal.aurora_rgb;
                    update_aurora_surface(
                        &self.aurora_colors,
                        [
                            pal.bg_deep.r * 255.0,
                            pal.bg_deep.g * 255.0,
                            pal.bg_deep.b * 255.0,
                        ],
                        1.4,
                    );
                }
            }
            if let Some(lbytes) = fetch_store_image_cached(item.appid, "logo", &item.logo_url) {
                if let Some(lrgba) = decode_store_logo_bytes(&lbytes) {
                    self.active_logo.set(LOGO_W, LOGO_H, lrgba);
                    self.active_logo_visible = true;
                } else {
                    self.active_logo_visible = false;
                }
            } else {
                self.active_logo_visible = false;
            }
        }
        if self.store.view == StoreView::Landing {
            self.store.ensure_plate_slots();
            let slice: Vec<StoreItem> = self.store_visible_deals_page();
            for (slot, item) in slice.iter().take(DEALS_PER_PAGE).enumerate() {
                self.store.plate_appids[slot] = item.appid;
                let pbytes = fetch_store_image_cached(item.appid, "cap23", &item.capsule_2x3_url)
                    .or_else(|| fetch_store_image_cached(item.appid, "hdr", &item.header_url));
                if let Some(bytes) = pbytes {
                    if let Some(rgba) = decode_store_plate_bytes(&bytes) {
                        if let Some(ref slots) = self.store.plate_slots {
                            slots[slot].set(PLATE_W, PLATE_H, rgba);
                        }
                    }
                }
            }
        } else if self.store.view == StoreView::Dossier {
            self.store.ensure_media_slots();
            if let Some(extra) = self.store.dossier_extra.clone() {
                let start = self.store.media_page.saturating_mul(4);
                for (slot, url) in extra.screenshots.iter().skip(start).take(4).enumerate() {
                    let gidx = start + slot;
                    if let Some(bytes) =
                        fetch_store_image_cached(extra.appid, &format!("ss{gidx}"), url)
                    {
                        if let Some(rgba) = decode_store_media_bytes(&bytes) {
                            if let Some(ref slots) = self.store.media_slots {
                                slots[slot].set(MEDIA_W, MEDIA_H, rgba);
                            }
                            self.store.media_loaded[slot] = true;
                        }
                    }
                }
                if let Some(idx) = self.store.active_media_idx {
                    if let Some(url) = extra
                        .screenshots_full
                        .get(idx)
                        .or_else(|| extra.screenshots.get(idx))
                    {
                        if let Some(bytes) =
                            fetch_store_image_cached(extra.appid, &format!("ssf{idx}"), url)
                        {
                            if let Some((w, h, rgba)) = decode_store_full_media_bytes(&bytes) {
                                let pix = self.store.ensure_full_media_slot(extra.appid);
                                pix.set(w, h, rgba);
                                self.store.full_media_loaded_idx = Some(idx);
                            }
                        }
                    }
                }
            }
        }
        release_freed_heap_to_os();
    }

    pub fn store_cycle_spotlight(&mut self, delta: isize) {
        let spots = self.store_visible_spotlights();
        let len = spots.len();
        if len == 0 {
            return;
        }
        let next = ((self.store.spotlight_idx as isize + delta).rem_euclid(len as isize)) as usize;
        self.store.spotlight_idx = next;
        if let Some(item) = spots.get(next).cloned() {
            self.request_store_hero_async(&item);
        }
    }

    pub fn store_cycle_deals_page(&mut self, delta: isize) {
        let total = self.store_visible_deals().len();
        if total <= DEALS_PER_PAGE {
            return;
        }
        let pages = total.div_ceil(DEALS_PER_PAGE);
        let next = ((self.store.deals_page as isize + delta).rem_euclid(pages as isize)) as usize;
        self.store.deals_page = next;
        self.store.hovered_deal_slot = None;
        self.request_store_deals_plates_async();
    }

    pub fn store_set_deals_sort(&mut self, sort: DealsSort) {
        if self.store.deals_sort == sort {
            return;
        }
        self.store.deals_sort = sort;
        self.store.deals_page = 0;
        self.store.hovered_deal_slot = None;
        self.request_store_deals_plates_async();
    }

    pub fn store_hover_deal_slot(&mut self, slot: Option<usize>) {
        self.store.hovered_deal_slot = slot;
        if let Some(i) = slot {
            if let Some(item) = self.store_visible_deals_page().get(i).cloned() {
                self.request_store_hover_aurora(&item);
            }
        } else if let Some(sp) = self
            .store_visible_spotlights()
            .get(self.store.spotlight_idx)
            .cloned()
        {
            self.request_store_hover_aurora(&sp);
        }
    }

    pub fn store_hover_pulse_row(&mut self, row_idx: Option<usize>) {
        self.store.hovered_pulse_idx = row_idx;
        if let Some(i) = row_idx {
            if let Some(item) = self.store_visible_pulse().get(i).cloned() {
                self.request_store_hover_aurora(&item);
            }
        }
    }

    pub fn store_jump_section(&mut self, sec: u8) {
        self.store.view = StoreView::Landing;
        self.store.active_section = sec;
        let y = match sec {
            0 => 0.0,
            1 => 652.0,
            _ => 1287.0,
        };
        self.store.pending_scroll_y = Some(y);
    }

    pub fn store_submit_search(&mut self) {
        self.store_stop_trailer();
        let q = self.store.search_input.text.trim().to_string();
        if q.len() < 2 {
            self.store.view = StoreView::Landing;
            self.store.search_open = false;
            return;
        }
        self.store.view = StoreView::Search;
        self.store.searching = true;
        self.store.last_search_query = q.clone();
        let cc = self.store.frontpage.country_code.clone();
        if !cfg!(test) {
            let _ = self.net_io_tx.send(NetIoJob::StoreSearch { query: q, cc });
        }
    }

    pub fn refresh_store_wishlist_async(&mut self) {
        self.store.wishlist_loading = true;
        let sid64 = self.active_account().map(|a| a.steamid64);
        let local_ids = self.store.local_watchlist.clone();
        let cc = self.store.frontpage.country_code.clone();
        if !cfg!(test) {
            let _ = self.net_io_tx.send(NetIoJob::StoreWishlist {
                sid64,
                local_ids,
                cc,
            });
        }
    }

    pub fn store_open_wishlist(&mut self) {
        self.store_stop_trailer();
        self.store.view = StoreView::Wishlist;
        self.store.search_open = false;
        self.store.wishlist_scroll_y.store(0, Ordering::Relaxed);
        if !self.store.wishlist_items.is_empty() {
            let sorted = self.store_visible_wishlist_sorted();
            self.request_store_thumbs_window_async(&sorted, 0);
        }
        self.refresh_store_wishlist_async();
    }

    pub fn store_toggle_watchlist(&mut self, appid: u32, title: &str) {
        if let Some(pos) = self.store.local_watchlist.iter().position(|&id| id == appid) {
            self.store.local_watchlist.remove(pos);
            if !self.store.steam_wishlist_ids.contains(&appid) {
                self.store.wishlist_items.retain(|i| i.appid != appid);
            }
            save_local_watchlist(&self.store.local_watchlist);
            self.toast(format!("Removed {title} from Watchlist"));
        } else if self.store.steam_wishlist_ids.contains(&appid) {
            self.toast(format!(
                "{title} is synced from your Steam Wishlist (manage on Steam)"
            ));
        } else {
            self.store.local_watchlist.push(appid);
            save_local_watchlist(&self.store.local_watchlist);
            self.toast(format!("Added {title} to Watchlist"));
        }
    }

    pub fn store_in_watchlist(&self, appid: u32) -> bool {
        self.store.local_watchlist.contains(&appid)
            || self.store.steam_wishlist_ids.contains(&appid)
            || self.store.wishlist_items.iter().any(|i| i.appid == appid)
    }

    pub fn store_open_dossier(&mut self, item: StoreItem) {
        self.store_stop_trailer();
        if self.store.view != StoreView::Dossier {
            self.store.prev_view = self.store.view;
        }
        self.store.view = StoreView::Dossier;
        self.store.dossier_tab = DossierTab::Overview;
        self.store.spec_tier = SpecTier::Min;
        self.store.media_page = 0;
        self.store.trailer_idx = 0;
        self.store.pending_trailer_play = false;
        self.store.active_media_idx = None;
        self.store.full_media_loaded_idx = None;
        self.store.media_loaded = [false; 4];
        self.driver_trim_at_t = Some(self.last_poll_t + 2.5);
        let appid = item.appid;
        let title = item.name.clone();
        let cc = self.store.frontpage.country_code.clone();
        self.request_store_hero_async(&item);
        self.store.dossier_item = Some(item);

        // Instant 0 ms hydration if this game's dossier was already fetched in this session
        if let Some(cached) = self
            .store
            .dossier_cache
            .iter()
            .find(|(id, _)| *id == appid)
            .map(|(_, e)| e.clone())
        {
            let shots = cached.screenshots.clone();
            self.store.dossier_extra = Some(cached);
            self.store.dossier_loading = false;
            self.request_store_dossier_media_async(appid, &shots);
            return;
        }

        self.store.dossier_extra = None;
        self.store.dossier_loading = true;
        if !cfg!(test) {
            let _ = self
                .net_io_tx
                .send(NetIoJob::StoreDossier { appid, title, cc });
        }
    }

    pub fn store_back(&mut self) {
        match self.store.view {
            StoreView::Dossier => {
                self.store_stop_trailer();
                self.store.view = self.store.prev_view;
                self.store.dossier_extra = None;
                self.store.active_media_idx = None;
                self.store.full_media_loaded_idx = None;
                self.store.media_loaded = [false; 4];
                release_freed_heap_to_os();
                if self.store.view == StoreView::Landing {
                    self.restore_store_spotlight_hero();
                }
            }
            StoreView::Search | StoreView::Wishlist => {
                self.store_go_home();
            }
            StoreView::Landing => {
                self.open_library();
            }
        }
    }

    pub fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search.text.trim().to_lowercase();
        let q_alnum: String = q.chars().filter(|c| c.is_alphanumeric()).collect();
        self.games
            .iter()
            .enumerate()
            .filter(|(_, g)| match self.filter {
                FilterMode::All => true,
                FilterMode::Installed => g.is_installed(),
                FilterMode::Unplayed => g.hours_played < 0.2,
            })
            .filter(|(_, g)| {
                if q.is_empty() {
                    return true;
                }
                if g.title.to_lowercase().contains(&q) {
                    return true;
                }
                if !q_alnum.is_empty() {
                    let title_alnum: String = g
                        .title
                        .to_lowercase()
                        .chars()
                        .filter(|c| c.is_alphanumeric())
                        .collect();
                    if title_alnum.contains(&q_alnum) {
                        return true;
                    }
                }
                g.is_alt_owned
                    && g.owner_persona
                        .as_deref()
                        .is_some_and(|p| p.to_lowercase().contains(&q))
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Release achievement `Pixels` bitmaps for a game when leaving it so inactive games hold 0 RGBA bytes.
    fn clear_achievement_emblems(&mut self, idx: usize) {
        if let Some(g) = self.games.get_mut(idx) {
            for a in &mut g.achievements {
                a.emblem = None;
            }
        }
    }

    /// Synchronously decode the selected game's hero & logo into the reused active slots (`--snap` scenes).
    pub fn load_active_art(&mut self, idx: usize) {
        if let Some(g) = self.games.get_mut(idx) {
            let appid = g.appid;
            let seed = (idx as u32) + 1;
            let (has_logo, pal) = load_game_art_into(
                &self.active_banner,
                &self.active_logo,
                appid,
                default_seed_colors(seed),
                seed,
            );
            self.active_logo_visible = has_logo;
            self.active_art_appid = appid;
            g.palette = pal;
        }
    }

    fn apply_decoded_art(&mut self, appid: u32, data: &DecodedArtData) {
        self.active_banner
            .set(BANNER_W, BANNER_H, data.banner_rgba.clone());
        if let Some(ref lrgba) = data.logo_rgba {
            self.active_logo.set(LOGO_W, LOGO_H, lrgba.clone());
            self.active_logo_visible = true;
        } else {
            self.active_logo_visible = false;
        }
        self.active_art_appid = appid;
        if let Some(g) = self.games.iter_mut().find(|g| g.appid == appid) {
            g.palette = data.palette;
        }
        self.aurora_target_colors = data.palette.aurora_rgb;
        self.aurora_dirty = true;
    }

    fn insert_art_lru(&mut self, appid: u32, data: DecodedArtData) {
        if let Some(pos) = self.art_lru.iter().position(|e| e.appid == appid) {
            self.art_lru.remove(pos);
        }
        while self.art_lru.len() >= ART_LRU_CAP {
            self.art_lru.pop_front();
        }
        self.art_lru.push_back(CachedArt { appid, data });
    }

    /// Quietly prefetch `idx + 1` and `idx - 1` into the 4-slot LRU so rapid Up/Down scrolling hits RAM in 0ms.
    fn enqueue_neighbor_prefetch(&self, idx: usize) {
        let list = self.filtered_indices();
        let Some(pos) = list.iter().position(|&i| i == idx) else {
            return;
        };
        let mut jobs = VecDeque::new();
        for neighbor_pos in [pos + 1, pos.saturating_sub(1)] {
            if neighbor_pos == pos || neighbor_pos >= list.len() {
                continue;
            }
            let nidx = list[neighbor_pos];
            let Some(g) = self.games.get(nidx) else {
                continue;
            };
            if self.art_lru.iter().any(|e| e.appid == g.appid) {
                continue;
            }
            let seed = (nidx as u32) + 1;
            jobs.push_back(ArtDecodeJob {
                appid: g.appid,
                seq: 0,
                seed,
                fallback: default_seed_colors(seed),
            });
        }
        if !jobs.is_empty() {
            let (lock, cv) = &*self.art_worker;
            if let Ok(mut st) = lock.lock() {
                st.prefetch = jobs;
                cv.notify_one();
            }
        }
    }

    /// Instant LRU hit (<0.5ms) or latest-wins single-worker decode (zero thread storms, zero arena bloat).
    fn request_art_async(&mut self, idx: usize, force_reload: bool) {
        let Some(g) = self.games.get(idx) else {
            return;
        };
        let appid = g.appid;
        if !force_reload && self.active_art_appid == appid {
            return;
        }
        if force_reload {
            if let Some(pos) = self.art_lru.iter().position(|e| e.appid == appid) {
                self.art_lru.remove(pos);
            }
        } else if let Some(pos) = self.art_lru.iter().position(|e| e.appid == appid) {
            if let Some(entry) = self.art_lru.remove(pos) {
                self.art_gen = self.art_gen.wrapping_add(1);
                self.apply_decoded_art(appid, &entry.data);
                self.art_lru.push_back(entry);
                self.enqueue_neighbor_prefetch(idx);
                return;
            }
        }

        // Cache miss: overwrite single latest-wins slot so skipped games during rapid scrolling are never decoded
        self.art_gen = self.art_gen.wrapping_add(1);
        let seq = self.art_gen;
        let seed = (idx as u32) + 1;
        let job = ArtDecodeJob {
            appid,
            seq,
            seed,
            fallback: default_seed_colors(seed),
        };
        let (lock, cv) = &*self.art_worker;
        if let Ok(mut st) = lock.lock() {
            st.latest = Some(job);
            cv.notify_one();
        }
        self.enqueue_neighbor_prefetch(idx);
    }

    /// Sliding-window 64-slot ring pool for achievement emblems (constant ~0.58 MB RAM for
    /// 1,000+ achievement games, zero slot collision between Overview and Achievements tabs).
    fn request_achievement_emblems_async(&mut self, idx: usize) {
        self.request_achievement_emblems_window_async(idx, 0);
    }

    fn request_achievement_emblems_window_async(&mut self, idx: usize, start: usize) {
        let Some(g) = self.games.get_mut(idx) else {
            return;
        };
        let appid = g.appid;
        let cap = match self.detail_tab {
            DetailTab::Overview => 3,
            DetailTab::Achievements => MAX_ACH_EMBLEM_SLOTS,
            DetailTab::Workshop => 0,
        };
        if cap == 0 || g.achievements.is_empty() {
            return;
        }
        let total = g.achievements.len();
        let clamped_start = if cap >= total {
            0
        } else {
            start.min(total.saturating_sub(cap))
        };
        let end = (clamped_start + cap).min(total);

        if self.ach_slot_appid != appid {
            self.ach_slot_appid = appid;
            self.ach_slot_ids = [0; MAX_ACH_EMBLEM_SLOTS];
            self.ach_slot_loaded = [false; MAX_ACH_EMBLEM_SLOTS];
        }
        self.ach_window_start = clamped_start;

        let mut pending = Vec::new();
        for i in clamped_start..end {
            let a = &mut g.achievements[i];
            let slot = i % MAX_ACH_EMBLEM_SLOTS;
            if self.ach_slot_ids[slot] == a.id && self.ach_slot_loaded[slot] {
                if a.emblem.is_none() {
                    if let Some(px) = self.ach_emblem_pool.get(slot) {
                        a.emblem = Some(px.clone());
                    }
                }
                continue;
            }
            self.ach_slot_ids[slot] = a.id;
            self.ach_slot_loaded[slot] = false;
            pending.push((
                slot,
                a.id,
                a.internal_name.clone(),
                a.icon_hash.clone(),
                a.icon_gray_hash.clone(),
                a.rarity_pct,
                a.unlocked,
            ));
        }
        if pending.is_empty() || cfg!(test) {
            return;
        }
        // Route CDN icon prefetch through `vapor-lib-net-io` so `vapor-art` never head-of-line
        // blocks Library hero/logo decodes waiting on curl.
        let _ = self
            .net_io_tx
            .send(NetIoJob::PrefetchAchievementIcons { appid, pending });
    }

    fn sync_achievement_emblem_window(&mut self) -> bool {
        if self.app_mode != AppMode::Library
            || self.tier != ViewTier::Tier2
            || self.detail_tab != DetailTab::Achievements
        {
            return false;
        }
        let Some(g) = self.games.get(self.selected_idx) else {
            return false;
        };
        let total = g.achievements.len();
        if total <= MAX_ACH_EMBLEM_SLOTS {
            return false;
        }
        let scroll_y = f32::from_bits(self.ach_scroll_y.load(Ordering::Relaxed));
        // 2-column grid, ~80px per row
        let first_visible = ((scroll_y.max(0.0) / 80.0) as usize) * 2;
        let cur_start = self.ach_window_start;
        let cur_end = (cur_start + MAX_ACH_EMBLEM_SLOTS).min(total);
        let near_top = cur_start > 0 && first_visible < cur_start + 8;
        let near_bottom = cur_end < total && first_visible + 32 > cur_end;
        if near_top || near_bottom {
            let desired = first_visible
                .saturating_sub(16)
                .min(total.saturating_sub(MAX_ACH_EMBLEM_SLOTS));
            if desired != cur_start {
                self.request_achievement_emblems_window_async(self.selected_idx, desired);
                return true;
            }
        }
        false
    }

    pub fn set_detail_tab(&mut self, tab: DetailTab) {
        self.detail_tab = tab;
        if tab == DetailTab::Achievements {
            self.ach_scroll_y.store(0, Ordering::Relaxed);
        }
        if matches!(tab, DetailTab::Overview | DetailTab::Achievements) {
            self.request_achievement_emblems_async(self.selected_idx);
        }
    }

    /// Synchronously hydrate achievement emblems (used only by headless `--snap` scenes).
    pub fn ensure_active_achievement_emblems(&mut self, idx: usize) {
        if let Some(g) = self.games.get_mut(idx) {
            let appid = g.appid;
            for a in &mut g.achievements {
                if a.emblem.is_none() {
                    a.emblem = Some(
                        load_cached_achievement_icon(appid, &a.internal_name, a.unlocked)
                            .unwrap_or_else(|| generate_achievement_emblem(a.id, a.rarity_pct, a.unlocked)),
                    );
                }
            }
        }
    }

    pub fn select_game(&mut self, idx: usize) {
        if idx < self.games.len() {
            let prev = self.selected_idx;
            if prev != idx {
                self.clear_achievement_emblems(prev);
            }
            self.selected_idx = idx;
            self.editing_launch_opts = false;
            self.editing_mods_dir = false;
            self.proton_picker_open = false;
            self.mod_page_open = false;
            self.launch_opts_input = TextEdit::new(&self.games[idx].launch_options);
            self.mods_dir_input = TextEdit::new(&self.games[idx].mods_dir);
            self.mod_search = TextEdit::new("");
            self.mod_root_filter = None;
            if self.games[idx].workshop_supported
                && self.workshop_filter == WorkshopFilter::Local
                && self.games[idx].local_mods.is_empty()
                && self.games[idx].mod_roots.len() < 2
            {
                self.workshop_filter = WorkshopFilter::Installed;
            }
            self.ach_scroll_y.store(0, Ordering::Relaxed);
            self.selected_mod_id = self.games[idx]
                .mods
                .first()
                .map(|m| m.id)
                .or_else(|| self.games[idx].local_mods.first().map(|m| m.id));
            self.aurora_target_colors = self.games[idx].palette.aurora_rgb;
            self.aurora_dirty = true;
            if !self.games[idx].details_hydrated {
                if !self.games[idx].is_installed() {
                    self.hydrate_uninstalled_game_cached(idx);
                } else {
                    self.prioritize_game_hydration(idx);
                }
            }
            self.request_art_async(idx, false);
            self.request_live_telemetry_for_selected();
        }
    }

    fn hydrate_uninstalled_game_cached(&mut self, idx: usize) {
        let Some(g) = self.games.get_mut(idx) else {
            return;
        };
        if g.is_installed() || g.details_hydrated {
            return;
        }
        let cached = fetch_cached_meta_only(g.appid);
        if g.developer.is_none() {
            g.developer = cached.developer;
        }
        if g.release_year.is_none() {
            g.release_year = cached.release_year;
        }
        if let Some(desc) = cached.short_desc {
            g.description = desc;
        }
        if let Some(p) = cached.live_players {
            g.live_players = p;
        }
        if let Some(ws) = cached.has_workshop {
            g.workshop_supported = ws;
        }
        if g.hltb_hours.is_none() {
            g.hltb_hours = fetch_cached_hltb_only(g.appid);
        }
        g.details_hydrated = true;
    }

    fn prioritize_game_hydration(&self, idx: usize) {
        if cfg!(test) {
            return;
        }
        let mut priority_ids = Vec::with_capacity(3);
        if let Some(g) = self.games.get(idx) {
            if g.is_installed() && !g.details_hydrated {
                priority_ids.push(g.appid);
            }
        }
        if let Some(next) = self.games.get(idx + 1) {
            if next.is_installed() && !next.details_hydrated {
                priority_ids.push(next.appid);
            }
        }
        if idx > 0 {
            if let Some(prev) = self.games.get(idx - 1) {
                if prev.is_installed() && !prev.details_hydrated {
                    priority_ids.push(prev.appid);
                }
            }
        }
        if priority_ids.is_empty() {
            return;
        }
        let (lock, cvar) = &*self.hydrate_worker;
        if let Ok(mut st) = lock.lock() {
            let mut moved = false;
            for appid in priority_ids.into_iter().rev() {
                if st.hydrated_ids.contains(&appid) {
                    continue;
                }
                let Some(spec) = st.specs_by_id.get(&appid).cloned() else {
                    continue;
                };
                if st.queued_ids.contains(&appid) {
                    st.queue.retain(|q| q.appid != appid);
                } else {
                    st.queued_ids.insert(appid);
                }
                st.queue.push_front(spec);
                moved = true;
            }
            if moved {
                cvar.notify_one();
            }
        }
    }

    pub fn ensure_game_hydrated_sync(&mut self, idx: usize) {
        let Some(appid) = self.games.get(idx).map(|g| g.appid) else {
            return;
        };
        if !self.games[idx].is_installed() {
            self.hydrate_uninstalled_game_cached(idx);
            return;
        }
        if self.games[idx].details_hydrated {
            return;
        }
        let Some(spec) = self.hydrate_specs.get(&appid).cloned() else {
            self.games[idx].details_hydrated = true;
            return;
        };
        let mut awacy_cache = None;
        let mut dlc_cache = None;
        let mut bin_cache = if !spec.binary_cache_hit {
            load_binary_inspect_cache()
        } else {
            HashMap::new()
        };
        let mut dirty_bin = false;
        let res = compute_game_hydration(
            &spec,
            &mut awacy_cache,
            &mut dlc_cache,
            &mut bin_cache,
            &mut dirty_bin,
        );
        if dirty_bin && !cfg!(test) {
            save_binary_inspect_cache(&bin_cache);
        }
        let (lock, _) = &*self.hydrate_worker;
        if let Ok(mut st) = lock.lock() {
            st.hydrated_ids.insert(appid);
            st.queued_ids.remove(&appid);
            st.queue.retain(|q| q.appid != appid);
        }
        self.apply_game_hydration(res);
    }

    fn apply_game_hydration(&mut self, res: GameHydrationResult) -> bool {
        let Some(gidx) = self.games.iter().position(|g| g.appid == res.appid) else {
            return false;
        };
        let is_selected = gidx == self.selected_idx;
        let mut ws_needs_meta = false;
        {
            let g = &mut self.games[gidx];
            if res.binary_updated {
                g.is_native_linux = res.is_native_linux;
                if let Some(em) = res.engine_mode {
                    g.engine_mode = em;
                }
                if !res.has_explicit_runtime {
                    if res.is_native_linux && g.runtime != "Native Linux" {
                        g.runtime = "Native Linux".to_string();
                    } else if !res.is_native_linux && g.runtime == "Native Linux" {
                        g.runtime = self
                            .available_runtimes
                            .first()
                            .cloned()
                            .unwrap_or_else(|| "Steam Default".to_string());
                    }
                }
            }
            if !self.overrides.contains_key(&res.appid)
                || self
                    .overrides
                    .get(&res.appid)
                    .and_then(|o| o.mods_dir.as_deref())
                    .is_none()
            {
                g.mods_dir = res.mods_dir;
            }
            g.mod_engine_hint = res.mod_engine_hint;
            g.mod_roots = res.mod_roots;
            g.local_mods = res.local_mods;
            if let Some(ws) = res.workshop_supported {
                g.workshop_supported = ws;
            }
            if !res.is_non_steam {
                g.mods = res.workshop_mods;
                g.achievements = res.achievements;
                if let Some(cs) = res.cloud_status {
                    g.cloud_status = cs;
                }
                if let Some(cd) = res.cloud_detail {
                    g.cloud_detail = cd;
                }
                g.dlcs = res.dlcs;
            }
            if g.hltb_hours.is_none() {
                g.hltb_hours = res.hltb_hours;
            }
            g.details_hydrated = true;
            if is_selected && !g.mods.is_empty() {
                ws_needs_meta = true;
            }
        }
        if is_selected {
            if !self.editing_mods_dir {
                self.mods_dir_input = TextEdit::new(&self.games[gidx].mods_dir);
            }
            if self.selected_mod_id.is_none() {
                self.selected_mod_id = self.games[gidx]
                    .mods
                    .first()
                    .map(|m| m.id)
                    .or_else(|| self.games[gidx].local_mods.first().map(|m| m.id));
            }
            if self.tier == ViewTier::Tier2 {
                self.merge_goldberg_achievements_for_game(gidx);
                self.request_achievement_emblems_async(gidx);
                self.hydrate_bisect_for_selected();
            }
            if ws_needs_meta
                && self.fetched_appids.contains(&res.appid)
                && self.workshop_meta_fetched.insert(res.appid)
                && !cfg!(test)
            {
                let g = &self.games[gidx];
                let workshop_ids: Vec<u64> = g
                    .mods
                    .iter()
                    .filter(|m| m.installed)
                    .map(|m| m.id)
                    .collect();
                if !workshop_ids.is_empty() {
                    let steamid64 = self.active_account().map(|a| a.steamid64);
                    let _ = self.net_io_tx.send(NetIoJob::Telemetry {
                        appid: g.appid,
                        title: g.title.clone(),
                        steamid64,
                        workshop_ids,
                    });
                }
            }
        }
        true
    }

    pub fn request_live_telemetry_for_selected(&mut self) {
        if cfg!(test) {
            return;
        }
        let (appid, title, workshop_ids) = {
            let game = self.selected_game();
            (
                game.appid,
                game.title.clone(),
                game.mods
                    .iter()
                    .filter(|m| m.installed)
                    .map(|m| m.id)
                    .collect::<Vec<u64>>(),
            )
        };
        if !self.fetched_appids.insert(appid) {
            return;
        }
        if !workshop_ids.is_empty() {
            self.workshop_meta_fetched.insert(appid);
        }
        let steamid64 = self.active_account().map(|a| a.steamid64);
        let _ = self.net_io_tx.send(NetIoJob::Telemetry {
            appid,
            title,
            steamid64,
            workshop_ids,
        });
    }

    pub fn open_tier2(&mut self, idx: usize) {
        self.select_game(idx);
        self.detail_tab = DetailTab::Overview;
        self.tier = ViewTier::Tier2;
        self.driver_trim_at_t = Some(self.last_poll_t + 2.5);
        self.exe_picker_open = false;
        self.exe_candidates.clear();
        self.active_prefix_mb = 0.0;
        self.active_shader_mb = 0.0;
        self.hydrate_bisect_for_selected();
        if let Some(g) = self.games.get_mut(idx) {
            let appid = g.appid;
            if !g.is_native_linux && g.recommended_proton.is_none() {
                let install_p = if !g.game_path.is_empty() {
                    Some(std::path::Path::new(g.game_path.as_str()))
                } else {
                    None
                };
                g.recommended_proton = recommend_best_proton(
                    g.is_native_linux,
                    None,
                    &[],
                    install_p,
                    &self.available_runtimes,
                );
            }
            if g.is_installed() && !cfg!(test) {
                let _ = self.probe_io_tx.send(ProbeIoJob::DiskBloat { appid });
            }
            self.merge_goldberg_achievements_for_game(idx);
        }
        self.request_achievement_emblems_async(idx);
    }

    fn merge_goldberg_achievements_for_game(&mut self, idx: usize) {
        let Some(uid) = self.active_account().map(|a| a.account_id32) else {
            return;
        };
        let Some(g) = self.games.get_mut(idx) else {
            return;
        };
        let unlocked = load_goldberg_unlocked_achievements(uid, g.appid);
        if unlocked.is_empty() {
            return;
        }
        for a in &mut g.achievements {
            if unlocked.contains(&a.internal_name) {
                a.unlocked = true;
            }
        }
    }

    pub fn open_storage_hygiene(&mut self) {
        let installed: HashSet<u32> = self
            .games
            .iter()
            .filter(|g| g.is_installed())
            .map(|g| g.appid)
            .collect();
        self.orphan_bloat = if cfg!(test) {
            Vec::new()
        } else {
            scan_orphaned_linux_bloat(&installed)
        };
        self.storage_hygiene_open = true;
    }

    pub fn reclaim_orphan_bloat(&mut self, idx: usize) {
        if idx >= self.orphan_bloat.len() {
            return;
        }
        let item = self.orphan_bloat[idx].clone();
        match delete_orphan_dir(&item.path) {
            Ok(()) => {
                self.orphan_bloat.remove(idx);
                self.toast(format!(
                    "Reclaimed {:.1} MB ({} for AppID {})",
                    item.size_mb, item.kind, item.appid
                ));
            }
            Err(e) => self.toast(format!("Cleanup failed: {e}")),
        }
    }

    pub fn snapshot_selected_saves(&mut self) {
        let g = self.selected_game().clone();
        let dir = expand_tilde(&g.saves_path);
        match snapshot_save_directory(g.appid, &g.title, &dir) {
            Ok(arc) => self.toast(format!(
                "Snapshot saved → {}",
                arc.file_name().and_then(|n| n.to_str()).unwrap_or("archive.tar.gz")
            )),
            Err(e) => self.toast(format!("Snapshot failed: {e}")),
        }
    }

    pub fn snapshot_uninstall_prompt_saves(&mut self) {
        let Some(p) = self.uninstall_prompt.clone() else {
            return;
        };
        let dir = expand_tilde(&p.report.primary_save_dir);
        match snapshot_save_directory(p.appid, &p.title, &dir) {
            Ok(arc) => self.toast(format!(
                "Backup archived → {}",
                arc.file_name().and_then(|n| n.to_str()).unwrap_or("backup.tar.gz")
            )),
            Err(e) => self.toast(format!("Backup failed: {e}")),
        }
    }

    pub fn toggle_exe_picker(&mut self) {
        if self.exe_picker_open {
            self.exe_picker_open = false;
            return;
        }
        let g = self.selected_game();
        let path = expand_tilde(&g.game_path);
        self.exe_candidates = list_game_executables(&path);
        self.exe_picker_open = true;
    }

    pub fn set_custom_exe(&mut self, exe: Option<String>) {
        let appid = self.selected_game().appid;
        self.overrides.entry(appid).or_default().custom_exe = exe.clone();
        save_user_overrides(&self.overrides);
        self.exe_picker_open = false;
        match exe {
            Some(e) => self.toast(format!("0 MB Shim executable set to {e}")),
            None => self.toast("0 MB Shim executable reset to Auto-detect".into()),
        }
    }

    pub fn push_shim_cloud_saves(&mut self) {
        if let Some((appid, title)) = self.shim_cloud_push_appid.take() {
            if !cfg!(test) {
                trigger_steam_cloud_push(appid);
            }
            self.toast(format!(
                "Pushing {title} saves to Steam Cloud via headless Steam…"
            ));
        }
    }

    pub fn back_to_tier1(&mut self) {
        self.clear_achievement_emblems(self.selected_idx);
        self.tier = ViewTier::Tier1;
        self.editing_launch_opts = false;
        self.editing_mods_dir = false;
        self.proton_picker_open = false;
        self.mod_page_open = false;
    }

    pub fn queue_position(&self, appid: u32) -> Option<usize> {
        self.download_queue.iter().position(|j| j.appid == appid)
    }

    /// Open the Install Location Picker modal before starting a fresh install.
    pub fn open_install_picker(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if self.queue_position(game.appid).is_some() {
            return;
        }
        let install_mb = match game.install_state {
            InstallState::Uninstalled { install_mb } => install_mb,
            _ => {
                self.enqueue_download_inner(idx, None);
                return;
            }
        };
        let drives = discover_install_drives();
        let needed_gb = install_mb as f32 / 1024.0;
        let selected_drive_idx = drives
            .iter()
            .position(|d| d.free_gb >= needed_gb)
            .unwrap_or(0);
        self.install_prompt = Some(InstallPrompt {
            idx,
            title: game.title.clone(),
            install_mb,
            drives,
            selected_drive_idx,
            is_move: false,
            current_library: None,
        });
    }

    pub fn open_move_folder_picker(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !game.is_installed() || game.is_non_steam {
            return;
        }
        if self.moving_appid.is_some() {
            self.toast("Another move operation is already in progress".into());
            return;
        }
        if self.active_session.as_ref().is_some_and(|s| s.appid == game.appid) {
            self.toast("Stop the game before moving its install folder".into());
            return;
        }
        if self.queue_position(game.appid).is_some() {
            self.toast("Wait for active download/verify to finish before moving".into());
            return;
        }
        let current_library = scan_installed_manifests()
            .into_iter()
            .find(|m| m.appid == game.appid)
            .map(|m| m.library_root);
        let drives = discover_install_drives();
        let install_mb = (game.storage_gb * 1024.0).round().max(100.0) as u32;
        let needed_gb = install_mb as f32 / 1024.0;
        let selected_drive_idx = drives
            .iter()
            .position(|d| {
                current_library
                    .as_ref()
                    .is_none_or(|cur| d.library_path != *cur)
                    && d.free_gb >= needed_gb
            })
            .or_else(|| {
                drives.iter().position(|d| {
                    current_library
                        .as_ref()
                        .is_none_or(|cur| d.library_path != *cur)
                })
            })
            .unwrap_or(0);
        self.install_prompt = Some(InstallPrompt {
            idx,
            title: game.title.clone(),
            install_mb,
            drives,
            selected_drive_idx,
            is_move: true,
            current_library,
        });
    }

    pub fn verify_game_files(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !game.is_installed() || game.is_non_steam {
            return;
        }
        if self.offline_mode {
            self.toast("Disable Offline Mode to verify game files with Steam".into());
            return;
        }
        if self.active_session.as_ref().is_some_and(|s| s.appid == game.appid) {
            self.toast("Close the game before verifying its files".into());
            return;
        }
        if self.queue_position(game.appid).is_some() {
            self.toast(format!("{} is already in the download queue", game.title));
            return;
        }
        let appid = game.appid;
        let title = game.title.clone();
        let total_mb = (game.storage_gb * 1024.0).max(1.0);
        let is_front = self.download_queue.is_empty();
        self.download_queue.push_back(DownloadJob {
            appid,
            title: title.clone(),
            downloaded_mb: 0.0,
            total_mb,
            speed_mb_s: 0.0,
            disc_mb_s: 0.0,
            pct_override: None,
            eta_override_secs: None,
            phase: "Verifying files…".into(),
            is_install: false,
            is_verify: true,
            is_move: false,
            verify_saw_active: false,
            verify_idle_polls: 0,
            target_library: None,
            owner_account: None,
            is_alt_account: false,
            dispatched: is_front && !self.downloads_paused,
            dispatched_gen: 0,
            prev_bytes: 0,
            prev_poll_t: self.last_poll_t,
            saw_active_bytes: false,
            probe_in_flight: false,
            user_requested: true,
        });
        if is_front && !self.downloads_paused && !cfg!(test) {
            dispatch_verify_game_files(appid);
        }
        self.toast(format!("Verifying integrity of {title}…"));
    }

    pub fn open_cloud_diff_resolver(&mut self, idx: usize) {
        self.ensure_game_hydrated_sync(idx);
        let Some(game) = self.games.get(idx).cloned() else {
            return;
        };
        let uid = self.active_account().map(|a| a.account_id32);
        let install_path = expand_tilde(&game.game_path);
        let report = inspect_steam_cloud_and_saves(
            game.appid,
            uid,
            &install_path,
            &game.saves_path,
            game.is_native_linux,
        );
        self.games[idx].cloud_status = CloudStatus::from_raw(&report.state);
        self.games[idx].cloud_detail = report.detail_note.clone();
        let diffs = inspect_cloud_file_diffs(game.appid, uid, &install_path, &game.saves_path);
        self.cloud_diff_prompt = Some(CloudDiffPrompt {
            idx,
            appid: game.appid,
            title: game.title,
            primary_save_dir: report.primary_save_dir,
            diffs,
            uploading: false,
        });
    }

    pub fn upload_cloud_diff_saves(&mut self) {
        let Some(prompt) = self.cloud_diff_prompt.as_mut() else {
            return;
        };
        if prompt.uploading {
            return;
        }
        let appid = prompt.appid;
        let title = prompt.title.clone();
        let has_conflict = prompt
            .diffs
            .iter()
            .any(|d| matches!(d.status, crate::steam::CloudDiffStatus::Conflict));
        prompt.uploading = true;
        if !cfg!(test) {
            let tx = self.cloud_sync_tx.clone();
            let waker = Arc::clone(&self.worker_waker);
            trigger_steam_cloud_push_with_cb(appid, has_conflict, move |res| {
                let _ = tx.send((appid, res));
                if let Ok(g) = waker.lock() {
                    if let Some(w) = g.as_ref() {
                        w();
                    }
                }
            });
        }
        self.toast(format!("Syncing {title} with Steam Cloud…"));
    }

    pub fn snapshot_cloud_diff_saves(&mut self) {
        let Some(prompt) = self.cloud_diff_prompt.clone() else {
            return;
        };
        let dir = expand_tilde(&prompt.primary_save_dir);
        match snapshot_save_directory(prompt.appid, &prompt.title, &dir) {
            Ok(arc) => self.toast(format!(
                "Snapshot saved → {}",
                arc.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("archive.tar.gz")
            )),
            Err(e) => self.toast(format!("Snapshot failed: {e}")),
        }
    }

    pub fn confirm_install_from_picker(&mut self) {
        let Some(prompt) = self.install_prompt.take() else {
            return;
        };
        let Some(drive) = prompt.drives.get(prompt.selected_drive_idx) else {
            if !prompt.is_move {
                self.enqueue_download_inner(prompt.idx, None);
            }
            return;
        };
        if prompt.is_move {
            if !self.download_queue.is_empty() || self.moving_appid.is_some() || self.workshop_sync_appid.is_some() {
                self.toast(
                    "Wait for active download, move, or Workshop sync to finish before moving a game".into(),
                );
                return;
            }
            if prompt
                .current_library
                .as_ref()
                .is_some_and(|cur| *cur == drive.library_path)
            {
                self.toast("Choose a different library folder to move the game".into());
                return;
            }
            let Some(game) = self.games.get(prompt.idx) else {
                return;
            };
            let appid = game.appid;
            let title = prompt.title.clone();
            let target_label = drive.label.clone();
            let target_path = drive.library_path.clone();
            if drive.library_index.is_none() {
                if let Err(err) = ensure_steam_library_skeleton(&target_path) {
                    self.toast(format!("Library creation failed: {err}"));
                    return;
                }
            }
            self.moving_appid = Some((appid, title.clone()));
            let total_mb = (game.storage_gb * 1024.0).max(1.0);
            self.download_queue.push_front(DownloadJob {
                appid,
                title: title.clone(),
                downloaded_mb: 0.0,
                total_mb,
                speed_mb_s: 0.0,
                disc_mb_s: 0.0,
                pct_override: Some(0.0),
                eta_override_secs: None,
                phase: format!("Moving to {target_label}…"),
                is_install: false,
                is_verify: false,
                is_move: true,
                verify_saw_active: false,
                verify_idle_polls: 0,
                target_library: Some(target_path.clone()),
                owner_account: None,
                is_alt_account: false,
                dispatched: true,
                dispatched_gen: 0,
                prev_bytes: 0,
                prev_poll_t: self.last_poll_t,
                saw_active_bytes: false,
                probe_in_flight: false,
                user_requested: true,
            });
            if !cfg!(test) {
                let tx = self.move_prog_tx.clone();
                let waker = Arc::clone(&self.worker_waker);
                dispatch_move_install_folder(appid, target_path, move |prog| {
                    let _ = tx.send(prog);
                    if let Ok(g) = waker.lock() {
                        if let Some(w) = g.as_ref() {
                            w();
                        }
                    }
                });
            }
            self.toast(format!("Moving {title} → {target_label} (native, no Steam)…"));
            return;
        }
        if drive.library_index.is_none() {
            if let Err(err) = ensure_steam_library_skeleton(&drive.library_path) {
                self.toast(format!("Library creation failed: {err}"));
                return;
            }
        }
        let target_label = drive.label.clone();
        let created = drive.library_index.is_none();
        let target_path = drive.library_path.clone();
        self.enqueue_download_inner(prompt.idx, Some(target_path));
        if created {
            self.toast(format!(
                "Created SteamLibrary on {target_label} — installing {}",
                prompt.title
            ));
        }
    }

    pub fn enqueue_download(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if matches!(game.install_state, InstallState::Uninstalled { .. }) {
            self.open_install_picker(idx);
            return;
        }
        self.enqueue_download_inner(idx, None);
    }

    fn enqueue_download_inner(&mut self, idx: usize, target_library: Option<PathBuf>) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if self.queue_position(game.appid).is_some() {
            return;
        }
        let (total_mb, is_install) = match game.install_state {
            InstallState::UpdateRequired { update_mb } => (update_mb.max(1) as f32, false),
            InstallState::Uninstalled { install_mb } => (install_mb as f32, true),
            InstallState::Playable => return,
        };
        let title = game.title.clone();
        let appid = game.appid;
        let primary_sid = self.active_account().map(|a| a.steamid64);
        let owner_acc = game
            .owner_steamid64
            .and_then(|sid| self.accounts.iter().find(|a| a.steamid64 == sid))
            .or_else(|| self.active_account())
            .map(|a| (a.account_name.clone(), a.steamid64, a.persona_name.clone()));
        let is_alt_account = game.is_alt_owned
            && owner_acc
                .as_ref()
                .zip(primary_sid)
                .is_some_and(|((_, sid, _), psid)| *sid != psid);
        let owner_account = owner_acc.as_ref().map(|(acc, sid, _)| (acc.clone(), *sid));

        if is_alt_account && (self.active_session.is_some() || self.workshop_sync_appid.is_some()) {
            self.toast(
                "Stop active game/Workshop sync before switching accounts to install an alt-owned game".into(),
            );
            return;
        }
        let is_front = self.download_queue.is_empty();
        self.download_queue.push_back(DownloadJob {
            appid,
            title: title.clone(),
            downloaded_mb: 0.0,
            total_mb,
            speed_mb_s: 0.0,
            disc_mb_s: 0.0,
            pct_override: None,
            eta_override_secs: None,
            phase: match (&owner_acc, is_alt_account) {
                (Some((acc, _, _)), true) if is_front => format!("Switching to @{acc}…"),
                _ => "Starting Steam…".into(),
            },
            is_install,
            is_verify: false,
            is_move: false,
            verify_saw_active: false,
            verify_idle_polls: 0,
            target_library: target_library.clone(),
            owner_account: owner_account.clone(),
            is_alt_account,
            dispatched: is_front && !self.downloads_paused,
            dispatched_gen: 0,
            prev_bytes: 0,
            prev_poll_t: self.last_poll_t,
            saw_active_bytes: false,
            probe_in_flight: false,
            user_requested: true,
        });
        if is_front && !self.downloads_paused && !cfg!(test) {
            let cmd_gen = next_download_cmd_gen();
            if let Some(front) = self.download_queue.front_mut() {
                front.dispatched_gen = cmd_gen;
            }
            dispatch_real_download_gen(appid, is_install, target_library, owner_account, cmd_gen);
        }
        let pos = self.download_queue.len() - 1;
        if pos == 0 {
            if is_alt_account {
                if let Some((_, _, persona)) = owner_acc {
                    self.toast(format!(
                        "Auto-switching Steam to {persona} · {} {title}",
                        if is_install { "installing" } else { "updating" }
                    ));
                }
            } else {
                self.toast(format!(
                    "{} {} via headless Steam",
                    if is_install { "Installing" } else { "Updating" },
                    title
                ));
            }
        } else {
            self.toast(format!(
                "Queued {title} (#{pos} in queue — will auto-switch account on handoff)"
            ));
        }
    }

    pub fn set_download_region(&mut self, cell_id: u32) {
        self.download_region_cell_id = cell_id;
        save_download_region_cell_id(cell_id);
        let name = download_region_name(cell_id);
        if !cfg!(test) {
            std::thread::spawn(move || {
                let _ = apply_download_region_live_cdp(cell_id);
            });
        }
        let suffix = if self.download_queue.is_empty() {
            "saved for next download"
        } else {
            "applied live to active Steam session"
        };
        self.toast(format!("Download region set to {name} (Cell {cell_id}) — {suffix}"));
    }

    pub fn download_region_label(&self) -> String {
        download_region_name(self.download_region_cell_id)
    }

    pub fn available_download_regions() -> &'static [(u32, &'static str)] {
        DOWNLOAD_REGIONS
    }

    pub fn toggle_pause_downloads(&mut self) {
        self.downloads_paused = !self.downloads_paused;
        let cmd_gen = next_download_cmd_gen();
        if let Some(front) = self.download_queue.front_mut() {
            if self.downloads_paused {
                if !front.is_move {
                    front.dispatched = false;
                    front.dispatched_gen = 0;
                    if !cfg!(test) {
                        pause_or_stop_download_on_steam_ex(front.appid, false, front.is_verify, None, cmd_gen);
                    }
                }
            } else {
                match classify_front_dispatch(
                    self.downloads_paused,
                    front.dispatched,
                    front.is_move,
                    front.is_verify,
                ) {
                    FrontDispatch::Verify => {
                        front.dispatched = true;
                        front.dispatched_gen = cmd_gen;
                        if !cfg!(test) {
                            dispatch_verify_game_files(front.appid);
                        }
                    }
                    FrontDispatch::Download => {
                        front.dispatched = true;
                        front.dispatched_gen = cmd_gen;
                        if !cfg!(test) {
                            dispatch_real_download_gen(
                                front.appid,
                                front.is_install,
                                front.target_library.clone(),
                                front.owner_account.clone(),
                                cmd_gen,
                            );
                        }
                    }
                    FrontDispatch::Skip => {}
                }
            }
        }
        let msg = if self.downloads_paused {
            "Downloads paused"
        } else {
            "Downloads resumed"
        };
        self.toast(msg.into());
    }

    /// Toggle global Offline/Online mode, persist `WantsOfflineMode` in Steam's `loginusers.vdf`,
    /// and stop an idle headless Steam daemon running in the opposite mode.
    pub fn toggle_offline_mode(&mut self) {
        self.offline_mode = !self.offline_mode;
        let offline = self.offline_mode;
        if !cfg!(test) {
            let _ = set_loginusers_offline_mode(offline);
            if self.active_session.is_none()
                && self.download_queue.is_empty()
                && self.workshop_sync_appid.is_none()
                && running_steam_is_offline() == Some(!offline)
            {
                let cmd_gen = current_download_cmd_gen();
                std::thread::spawn(move || {
                    if current_download_cmd_gen() == cmd_gen && !is_workshop_sync_active() {
                        let _ = shutdown_steam_if_idle();
                    }
                });
            }
        }
        self.toast(if offline {
            "Offline mode enabled".into()
        } else {
            "Online mode active".into()
        });
    }

    pub fn cancel_current_download(&mut self) {
        if let Some(job) = self.download_queue.pop_front() {
            if job.is_move {
                self.download_queue.push_front(job);
                self.toast("Cannot cancel an active folder move mid-copy".into());
                return;
            }
            let empty_now = self.download_queue.is_empty();
            if empty_now {
                self.downloads_paused = false;
            }
            let cmd_gen = next_download_cmd_gen();
            if !cfg!(test) {
                let restore_primary = if empty_now && job.is_alt_account && self.active_session.is_none() {
                    self.active_account()
                        .map(|a| (a.account_name.clone(), a.steamid64))
                } else {
                    None
                };
                let next_dispatch = if let Some(next) = self.download_queue.front_mut() {
                    if self.workshop_sync_appid.is_some() {
                        NextQueueDispatch::None
                    } else {
                        match classify_front_dispatch(
                            self.downloads_paused,
                            next.dispatched,
                            next.is_move,
                            next.is_verify,
                        ) {
                            FrontDispatch::Verify => {
                                next.dispatched = true;
                                next.dispatched_gen = cmd_gen;
                                NextQueueDispatch::Verify(next.appid)
                            }
                            FrontDispatch::Download => {
                                next.dispatched = true;
                                next.dispatched_gen = cmd_gen;
                                NextQueueDispatch::Download {
                                    appid: next.appid,
                                    is_install: next.is_install,
                                    target_library: next.target_library.clone(),
                                    owner_account: next.owner_account.clone(),
                                }
                            }
                            FrontDispatch::Skip => NextQueueDispatch::None,
                        }
                    }
                } else {
                    NextQueueDispatch::None
                };
                pause_or_stop_and_maybe_dispatch_next(
                    job.appid,
                    empty_now,
                    job.is_verify,
                    restore_primary,
                    next_dispatch,
                    cmd_gen,
                );
            }
            self.toast(format!("Cancelled download: {}", job.title));
        }
    }

    /// Step 1 of Safe Uninstall: inspect real Steam Cloud sync state & whether uninstallation
    /// will delete local saves, then open the backup-check confirmation modal.
    pub fn uninstall_game(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !game.is_installed() {
            return;
        }
        let uid = self.active_account().map(|a| a.account_id32);
        let report = inspect_steam_cloud_and_saves(
            game.appid,
            uid,
            &expand_tilde(&game.game_path),
            &game.saves_path,
            game.is_native_linux,
        );
        self.uninstall_prompt = Some(UninstallPrompt {
            idx,
            appid: game.appid,
            title: game.title.clone(),
            storage_gb: game.storage_gb,
            report,
        });
    }

    /// Step 2 of Safe Uninstall: user reviewed save sync/backup status and clicked Continue.
    pub fn confirm_uninstall_game(&mut self) {
        let Some(prompt) = self.uninstall_prompt.take() else {
            return;
        };
        if self.moving_appid.as_ref().is_some_and(|(id, _)| *id == prompt.appid)
            || self.workshop_sync_appid == Some(prompt.appid)
        {
            self.toast(format!(
                "Wait for {} move/Workshop sync to finish before uninstalling",
                prompt.title
            ));
            return;
        }
        if !cfg!(test) {
            dispatch_real_uninstall(prompt.appid);
        }
        if let Some(game) = self.games.get_mut(prompt.idx) {
            let freed_gb = game.storage_gb.max(0.1);
            let install_mb = (freed_gb * 1024.0) as u32;
            game.install_state = InstallState::Uninstalled { install_mb };
            game.storage_gb = 0.0;
        }
        self.download_queue.retain(|j| j.appid != prompt.appid);
        self.toast(format!(
            "Uninstalling {} — freeing {:.1} GB",
            prompt.title, prompt.storage_gb
        ));
    }

    pub fn launch_game(&mut self, idx: usize, force_official: bool) {
        self.ensure_game_hydrated_sync(idx);
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !matches!(game.install_state, InstallState::Playable) {
            self.enqueue_download(idx);
            return;
        }
        let use_shim = !force_official && game.engine_mode.supports_shim();
        let appid = game.appid;
        let title = game.title.clone();
        let install_dir_name = game.install_dir_name.clone();

        // Direct 0 MB Proton / Native launch for Non-Steam Games & Windows Installers
        if game.is_non_steam {
            let exe_raw = self
                .overrides
                .get(&appid)
                .and_then(|o| o.custom_exe.clone())
                .or_else(|| game.non_steam_exe.clone())
                .unwrap_or_default();
            let start_dir = expand_tilde(&game.game_path);
            let exe_path = {
                let p = expand_tilde(&exe_raw);
                if p.is_absolute() { p } else { start_dir.join(p) }
            };
            let compat_data_path = expand_tilde(&game.saves_path)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| expand_tilde(&game.saves_path));
            let is_native_run = game.runtime.eq_ignore_ascii_case("Native Linux");
            let pid = if !cfg!(test) {
                match launch_non_steam_game(
                    appid,
                    &exe_path,
                    &start_dir,
                    &compat_data_path,
                    &game.runtime,
                    &game.launch_options,
                ) {
                    Ok(p) => p,
                    Err(e) => {
                        self.toast(format!("Launch failed: {e}"));
                        return;
                    }
                }
            } else {
                41000 + (appid % 9000)
            };
            let engine_label = if is_native_run {
                "Native Linux (0 MB)"
            } else {
                "Proton (0 MB)"
            };
            let now = self.last_poll_t;
            self.art_lru.clear();
            release_freed_heap_to_os();
            self.active_session = Some(ActiveSession {
                appid,
                title: title.clone(),
                install_dir_name,
                engine_label,
                ran_with_shim: true,
                pid,
                elapsed_secs: 0.0,
                vram_mb: 0,
                grace_until_t: now + 14.0,
                last_probe_t: now,
                probe_in_flight: false,
                switched_from_primary: false,
            });
            self.toast(format!("Launched {title} via {engine_label}"));
            return;
        }

        let launch_offline = self.offline_mode
            || (matches!(game.engine_mode, EngineMode::AntiCheatOptionalOffline { .. }) && use_shim);

        // Resolve owning account (Option A: 0 MB Shim uses the owning alt's SteamID64 so saves match Cloud;
        // Play (Steam) seamlessly auto-switches to the owning alt and restores Primary on game exit!)
        let owner_acc = game
            .owner_steamid64
            .and_then(|sid| self.accounts.iter().find(|a| a.steamid64 == sid))
            .or_else(|| self.active_account());
        let primary_sid64 = self.active_account().map(|a| a.steamid64);
        let (persona_name, account_id32, steamid64, steam_account_name, auto_ready) = owner_acc
            .map(|a| {
                (
                    a.persona_name.clone(),
                    a.account_id32,
                    a.steamid64,
                    a.account_name.clone(),
                    a.auto_switch_ready(),
                )
            })
            .unwrap_or_else(|| ("Player".into(), 0, 0, String::new(), false));
        let is_alt_launch =
            game.is_alt_owned && primary_sid64.is_some_and(|psid| psid != steamid64 && steamid64 != 0);
        // Safeguard: never collide Play (Steam) with a paused/active download for another account
        // or an in-flight Workshop sync.
        if !use_shim {
            if self.workshop_sync_appid.is_some() {
                self.toast("Wait for Workshop sync to finish before launching via Steam".into());
                return;
            }
            if let Some(front_dl) = self.download_queue.front() {
                if let Some((dl_acc, dl_sid)) = &front_dl.owner_account {
                    if steamid64 != 0 && *dl_sid != steamid64 {
                        self.toast(format!(
                            "Finish/cancel {} (@{dl_acc}) download first — or use Play (Shim · Offline)",
                            front_dl.title
                        ));
                        return;
                    }
                }
            }
        }
        let needs_account_switch = !use_shim && is_alt_launch;

        let ctx = LaunchContext {
            appid,
            install_path: expand_tilde(&game.game_path),
            compat_data_path: expand_tilde(&game.saves_path)
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| expand_tilde(&game.saves_path)),
            runtime: game.runtime.clone(),
            launch_options: game.launch_options.clone(),
            is_native_linux: game.is_native_linux,
            use_shim,
            offline: launch_offline,
            persona_name: persona_name.clone(),
            account_id32,
            steamid64,
            steam_account_name: steam_account_name.clone(),
            needs_account_switch,
            custom_exe: self
                .overrides
                .get(&appid)
                .and_then(|o| o.custom_exe.clone()),
        };

        let (pid, ran_with_shim) = if !cfg!(test) {
            dispatch_real_game_launch(&ctx).unwrap_or((0, false))
        } else {
            (41000 + (appid % 9000), use_shim)
        };

        let engine_label = if ran_with_shim {
            match game.engine_mode {
                EngineMode::AntiCheatOptionalOffline { .. } => "0 MB Shim (Offline SP)",
                _ => "0 MB Shim",
            }
        } else if launch_offline {
            "Headless Steam (Offline)"
        } else {
            "Headless Steam"
        };

        let now = self.last_poll_t;
        // Release decoded Library art LRU (~11.1 MB) while the user is playing a game
        self.art_lru.clear();
        release_freed_heap_to_os();
        self.active_session = Some(ActiveSession {
            appid,
            title: title.clone(),
            install_dir_name,
            engine_label,
            ran_with_shim,
            pid,
            elapsed_secs: 0.0,
            vram_mb: 0,
            grace_until_t: now + if ran_with_shim { 14.0 } else { 35.0 },
            last_probe_t: now,
            probe_in_flight: false,
            switched_from_primary: !ran_with_shim && is_alt_launch,
        });
        let shim_missing = use_shim && !ran_with_shim;
        if shim_missing {
            self.toast(
                "0 MB Shim missing in ~/.local/share/vapor/shim/ — launched via Headless Steam"
                    .into(),
            );
        } else if !ran_with_shim && is_alt_launch {
            if auto_ready {
                self.toast(format!(
                    "Auto-switched Steam to {persona_name} · launching {title}"
                ));
            } else {
                self.toast(format!(
                    "Switching Steam to @{steam_account_name} (check 'Remember me' if prompted)"
                ));
            }
        } else if ran_with_shim && is_alt_launch {
            self.toast(format!(
                "Launched {title} via {engine_label} (Account: {persona_name})"
            ));
        } else {
            self.toast(format!("Launched {title} via {engine_label}"));
        }
    }

    pub fn terminate_session(&mut self) {
        if let Some(sess) = self.active_session.take() {
            let restore_primary = if sess.switched_from_primary {
                self.active_account()
                    .map(|a| (a.account_name.clone(), a.steamid64))
            } else {
                None
            };
            if !cfg!(test) {
                stop_active_session_and_reclaim(
                    sess.pid,
                    sess.appid,
                    sess.install_dir_name,
                    !self.download_queue.is_empty(),
                    restore_primary,
                );
            }
            self.toast(if sess.switched_from_primary {
                format!("Stopped {} — restoring Primary Steam account & freeing VRAM", sess.title)
            } else {
                format!("Stopped {} — closing Steam & reclaiming VRAM", sess.title)
            });
        }
    }

    pub fn toggle_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id && m.installed) {
                if cfg!(test) {
                    m.enabled = !m.enabled;
                } else {
                    match toggle_workshop_mod_on_disk(appid, mod_id, m.enabled) {
                        Ok(new_enabled) => {
                            m.enabled = new_enabled;
                            msg = Some(format!(
                                "{}: {}",
                                if new_enabled { "Enabled Workshop mod" } else { "Disabled Workshop mod" },
                                m.title
                            ));
                        }
                        Err(e) => msg = Some(format!("Workshop toggle failed: {e}")),
                    }
                }
            }
        }
        if let Some(m) = msg {
            self.toast(m);
        }
    }

    pub fn install_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut toast_msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                let status = if cfg!(test) {
                    "Installed mod"
                } else {
                    install_workshop_mod_real(appid, mod_id)
                };
                if cfg!(test) {
                    m.installed = true;
                    m.enabled = true;
                }
                toast_msg = Some(format!("{status}: {}", m.title));
            }
        }
        if let Some(t) = toast_msg {
            self.toast(t);
        }
    }

    pub fn uninstall_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut toast_msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id && m.installed) {
                let title = m.title.clone();
                if cfg!(test) {
                    m.installed = false;
                    m.enabled = false;
                    toast_msg = Some(format!("Uninstalled mod: {title}"));
                } else {
                    match uninstall_workshop_mod_on_disk(appid, mod_id) {
                        Ok(()) => {
                            m.installed = false;
                            m.enabled = false;
                            toast_msg = Some(format!("Removed Workshop mod from disk: {title}"));
                        }
                        Err(e) => toast_msg = Some(format!("Uninstall mod failed: {e}")),
                    }
                }
            }
        }
        if let Some(t) = toast_msg {
            self.toast(t);
        }
    }

    fn current_game_mod_layout(&self, idx: usize) -> Option<(u32, PathBuf, GameModLayout)> {
        let game = self.games.get(idx)?;
        let install_path = expand_tilde(&game.game_path);
        let legacy_ov = self
            .overrides
            .get(&game.appid)
            .and_then(|o| o.mods_dir.as_deref());
        let custom = self
            .custom_mod_roots
            .get(&game.appid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let layout = resolve_game_mod_layout(game.appid, &install_path, legacy_ov, custom);
        Some((game.appid, install_path, layout))
    }

    /// Universal multi-root & staged-package mod enable/disable on disk.
    pub fn toggle_local_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let Some((appid, install_path, layout)) = self.current_game_mod_layout(idx) else {
            return;
        };
        let Some(game) = self.games.get_mut(idx) else {
            return;
        };
        let Some(entry) = game.local_mods.iter().find(|m| m.id == mod_id).cloned() else {
            return;
        };
        match toggle_managed_local_mod(appid, &install_path, &entry) {
            Ok(new_state) => {
                game.mod_engine_hint = layout.engine_hint.clone();
                game.mod_roots = layout.roots.clone();
                game.local_mods = scan_game_local_mods(appid, &install_path, &layout);
                self.toast(format!(
                    "{}: {}",
                    if new_state { "Enabled mod" } else { "Disabled mod" },
                    entry.name
                ));
            }
            Err(e) => self.toast(format!("Mod toggle error: {e}")),
        }
    }

    pub fn delete_local_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let Some((appid, install_path, layout)) = self.current_game_mod_layout(idx) else {
            return;
        };
        let Some(game) = self.games.get_mut(idx) else {
            return;
        };
        let Some(entry) = game.local_mods.iter().find(|m| m.id == mod_id).cloned() else {
            return;
        };
        match delete_managed_local_mod(appid, &install_path, &entry) {
            Ok(()) => {
                game.mod_engine_hint = layout.engine_hint.clone();
                game.mod_roots = layout.roots.clone();
                game.local_mods = scan_game_local_mods(appid, &install_path, &layout);
                self.toast(format!("Removed local mod: {}", entry.name));
            }
            Err(e) => self.toast(format!("Delete failed: {e}")),
        }
    }

    pub fn rescan_selected_local_mods(&mut self) {
        let idx = self.selected_idx;
        let Some((appid, install_path, layout)) = self.current_game_mod_layout(idx) else {
            return;
        };
        let mut msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(first) = layout.roots.first() {
                game.mods_dir = first.abs_path.to_string_lossy().into_owned();
            }
            game.mod_engine_hint = layout.engine_hint.clone();
            game.mod_roots = layout.roots.clone();
            game.local_mods = scan_game_local_mods(appid, &install_path, &layout);
            let count = game.local_mods.len();
            let roots_n = game.mod_roots.len();
            msg = Some(format!(
                "Scanned {count} mod(s) across {roots_n} folder{}",
                if roots_n == 1 { "" } else { "s" }
            ));
        }
        if let Some(m) = msg {
            self.toast(m);
        }
    }

    /// Open native archive picker in background, sniff archive tree against the game's layout,
    /// Pick a mod archive (`.zip`/`.7z`/`.rar`/`.tar.*`), extract it into a temporary preview,
    /// and open Vapor's Interactive Mod Archive Installer modal so the user can pick exact files
    /// and choose any pre-detected, user-added, game-root, or custom destination folder.
    pub fn pick_and_install_mod_archive(&mut self) {
        if self.mod_install_busy {
            return;
        }
        let idx = self.selected_idx;
        let Some((appid, install_path, layout)) = self.current_game_mod_layout(idx) else {
            return;
        };
        if !install_path.is_dir() {
            self.toast("Game must be installed locally before installing mod archives".into());
            return;
        }
        self.mod_install_busy = true;
        let preferred_root = self.mod_root_filter.clone();
        let tx = self.mod_preview_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            let outcome = match pick_mod_archive_dialog() {
                Some(archive_path) => prepare_mod_archive_preview(
                    appid,
                    &install_path,
                    &layout,
                    &archive_path,
                    preferred_root.as_deref(),
                ),
                None => Err(String::new()), // User cancelled dialog silently
            };
            let _ = tx.send(outcome);
            if let Ok(guard) = waker.lock() {
                if let Some(w) = guard.as_ref() {
                    w();
                }
            }
        });
    }

    pub fn mod_archive_toggle_file(&mut self, file_idx: usize) {
        if let Some(ref mut m) = self.mod_archive_modal {
            if let Some(f) = m.preview.files.get_mut(file_idx) {
                f.selected = !f.selected;
            }
        }
    }

    pub fn mod_archive_toggle_folder(&mut self, folder: &str) {
        if let Some(ref mut m) = self.mod_archive_modal {
            let any_unchecked = m
                .preview
                .files
                .iter()
                .any(|f| f.top_folder == folder && !f.selected);
            for f in &mut m.preview.files {
                if f.top_folder == folder {
                    f.selected = any_unchecked;
                }
            }
        }
    }

    pub fn mod_archive_select_all(&mut self, selected: bool) {
        if let Some(ref mut m) = self.mod_archive_modal {
            for f in &mut m.preview.files {
                f.selected = selected;
            }
        }
    }

    pub fn mod_archive_select_mod_files_only(&mut self) {
        if let Some(ref mut m) = self.mod_archive_modal {
            for f in &mut m.preview.files {
                f.selected = !f.is_clutter;
            }
        }
    }

    pub fn mod_archive_toggle_strip_folder(&mut self, folder: String) {
        if let Some(ref mut m) = self.mod_archive_modal {
            if m.strip_folder.as_deref() == Some(folder.as_str()) {
                m.strip_folder = None;
            } else {
                // When stripping a specific top-level variant folder (e.g. "Option A"),
                // focus selection on that folder's non-clutter files automatically.
                for f in &mut m.preview.files {
                    f.selected = f.top_folder == folder && !f.is_clutter;
                }
                if m.preview.files.iter().all(|f| !f.selected) {
                    for f in &mut m.preview.files {
                        f.selected = f.top_folder == folder;
                    }
                }
                m.strip_folder = Some(folder);
            }
        }
    }

    pub fn mod_archive_browse_custom_dir(&mut self) {
        let start = expand_tilde(&self.selected_game().game_path);
        let tx = self.exe_browse_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            let start_opt = start.is_dir().then_some(start.as_path());
            if let Some(dir) = pick_directory_dialog("Choose Mod Destination Folder", start_opt) {
                let _ = tx.send(ExeBrowseResult::ModArchiveCustomDir(dir));
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    pub fn cancel_mod_archive_modal(&mut self) {
        if let Some(modal) = self.mod_archive_modal.take() {
            let _ = fs::remove_dir_all(&modal.preview.tmp_dir);
        }
    }

    pub fn confirm_mod_archive_install(&mut self) {
        let Some(modal) = self.mod_archive_modal.take() else {
            return;
        };
        let appid = modal.preview.appid;
        let Some(g_idx) = self.games.iter().position(|g| g.appid == appid) else {
            let _ = fs::remove_dir_all(&modal.preview.tmp_dir);
            return;
        };
        let install_path = expand_tilde(&self.games[g_idx].game_path);
        let selected_paths: Vec<String> = modal
            .preview
            .files
            .iter()
            .filter(|f| f.selected)
            .map(|f| f.rel_path.clone())
            .collect();
        if selected_paths.is_empty() {
            self.mod_archive_modal = Some(modal);
            self.toast("Check at least one file before installing".into());
            return;
        }

        let (target_abs, root_key, root_label, rel_location) = if modal.target_key == "__game_root__" {
            (
                install_path.clone(),
                "staged".to_string(),
                "Game Root".to_string(),
                "Game Root".to_string(),
            )
        } else if modal.target_key == "__custom__" {
            let raw_dir = modal.custom_dir.text.trim();
            if raw_dir.is_empty() {
                self.mod_archive_modal = Some(modal);
                self.toast("Enter or browse a custom destination folder first".into());
                return;
            }
            let abs = if raw_dir.starts_with('/') || raw_dir.starts_with("~/") {
                expand_tilde(raw_dir)
            } else {
                install_path.join(raw_dir)
            };
            let lbl = default_label_for_path(&abs);
            let rel = abs
                .strip_prefix(&install_path)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|_| abs.to_string_lossy().into_owned());
            (abs, "custom".to_string(), lbl, rel)
        } else if let Some(r) = self.games[g_idx]
            .mod_roots
            .iter()
            .find(|r| r.key == modal.target_key)
        {
            (
                r.abs_path.clone(),
                r.key.clone(),
                r.label.clone(),
                r.rel_path.clone(),
            )
        } else {
            (
                install_path.clone(),
                "staged".to_string(),
                "Game Root".to_string(),
                "Game Root".to_string(),
            )
        };

        let mod_name = modal.mod_name.text.trim().to_string();
        let strip_folder = modal.strip_folder.clone();
        let preview = modal.preview;

        self.mod_install_busy = true;
        let tx = self.mod_install_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            let res = install_mod_archive_selection(
                appid,
                &install_path,
                &preview,
                &mod_name,
                &selected_paths,
                strip_folder.as_deref(),
                &target_abs,
                &root_key,
                &root_label,
                &rel_location,
            );
            let _ = tx.send((appid, res));
            if let Ok(guard) = waker.lock() {
                if let Some(w) = guard.as_ref() {
                    w();
                }
            }
        });
    }

    pub fn rescan_local_mods(&mut self) {
        self.rescan_selected_local_mods();
    }

    pub fn save_mods_dir(&mut self) {
        self.save_mods_dir_override();
    }

    pub fn open_folder(&mut self, path: &str, label: &str) {
        self.open_target(path, label);
    }

    pub fn toggle_mod(&mut self, mod_id: u64) {
        self.toggle_workshop_mod(mod_id);
        self.toggle_local_mod(mod_id);
    }

    /// Return the active Mod Crash Bisector session for the currently selected game (if any).
    pub fn active_bisect_for_selected(&self) -> Option<&BisectSession> {
        let appid = self.selected_game().appid;
        self.active_bisect
            .as_ref()
            .filter(|b| b.appid == appid && b.phase != BisectPhase::Setup)
    }

    fn hydrate_bisect_for_selected(&mut self) {
        if cfg!(test) {
            return;
        }
        let appid = self.selected_game().appid;
        if self.active_bisect.as_ref().is_some_and(|b| b.appid == appid) {
            return;
        }
        if let Some(saved) = load_bisect_session(appid) {
            self.active_bisect = Some(saved);
        }
    }

    pub fn reset_bisector_scroll(&mut self) {
        self.pending_bisector_scroll_reset = true;
    }

    pub fn reset_mod_list_scroll(&mut self) {
        self.mod_list_scroll_y.store(0, Ordering::Relaxed);
        self.mod_list_scroll_row.store(0, Ordering::Relaxed);
        self.pending_mod_list_scroll_reset = true;
    }

    pub fn open_mod_bisector(&mut self) {
        let sel = self.selected_idx;
        self.ensure_game_hydrated_sync(sel);
        let appid = self.selected_game().appid;
        if self.active_bisect.as_ref().is_some_and(|b| b.appid == appid) {
            self.mod_bisector_search = TextEdit::new("");
            self.mod_bisector_pinned_only = false;
            self.reset_bisector_scroll();
            self.mod_bisector_open = true;
            return;
        }
        if !cfg!(test) {
            if let Some(mut saved) = load_bisect_session(appid) {
                let gp = expand_tilde(&self.selected_game().game_path);
                let prof = load_baseline_game_profile(appid);
                saved.protected_loaders = detect_active_protected_loaders(&gp, &prof);
                self.active_bisect = Some(saved);
                self.mod_bisector_search = TextEdit::new("");
                self.mod_bisector_pinned_only = false;
                self.reset_bisector_scroll();
                self.mod_bisector_open = true;
                return;
            }
        }

        let game = self.selected_game();
        let mut entries = Vec::new();
        for m in &game.local_mods {
            if m.enabled {
                entries.push(BisectModEntry {
                    key: BisectModKey {
                        kind: BisectModKind::Local,
                        id: m.id,
                    },
                    name_lower: String::new(),
                    root_lower: String::new(),
                    name: m.name.clone(),
                    root_label: m.root_label.clone(),
                    initially_enabled: true,
                    suggested_pin: false,
                    pin_reason: None,
                    role: BisectModRole::ActiveHalf,
                });
            }
        }
        for m in &game.mods {
            if m.installed && m.enabled {
                entries.push(BisectModEntry {
                    key: BisectModKey {
                        kind: BisectModKind::Workshop,
                        id: m.id,
                    },
                    name_lower: String::new(),
                    root_lower: String::new(),
                    name: m.title.clone(),
                    root_label: "Workshop".into(),
                    initially_enabled: true,
                    suggested_pin: false,
                    pin_reason: None,
                    role: BisectModRole::ActiveHalf,
                });
            }
        }
        if entries.len() < 2 {
            self.toast("Need at least 2 enabled mods to start crash bisecting".into());
            return;
        }

        let game_path = expand_tilde(&game.game_path);
        let legacy_ov = self.overrides.get(&appid).and_then(|o| o.mods_dir.as_deref());
        let custom = self
            .custom_mod_roots
            .get(&appid)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mod_roots: Vec<PathBuf> = resolve_game_mod_layout(appid, &game_path, legacy_ov, custom)
            .roots
            .into_iter()
            .map(|r| r.abs_path)
            .collect();
        let profile = load_baseline_game_profile(appid);
        let protected_loaders = detect_active_protected_loaders(&game_path, &profile);
        let local_deps = scan_local_mod_dependencies(&game_path, &mod_roots);
        let mut session = BisectSession::new_setup_with_deps(
            appid,
            entries,
            &profile.core_plugins,
            &local_deps,
        );
        session.protected_loaders = protected_loaders;
        self.active_bisect = Some(session);
        self.mod_bisector_search = TextEdit::new("");
        self.mod_bisector_pinned_only = false;
        self.reset_bisector_scroll();
        self.mod_bisector_open = true;
    }

    pub fn close_mod_bisector(&mut self) {
        self.mod_bisector_open = false;
        if self
            .active_bisect
            .as_ref()
            .is_some_and(|b| b.phase == BisectPhase::Setup)
        {
            self.active_bisect = None;
            release_freed_heap_to_os();
        }
    }

    pub fn bisect_toggle_pin(&mut self, key: BisectModKey) {
        if let Some(ref mut b) = self.active_bisect {
            b.toggle_pin(key);
        }
    }

    pub fn bisect_pin_all_suggested(&mut self) {
        if let Some(ref mut b) = self.active_bisect {
            b.pin_all_suggested();
        }
    }

    fn apply_bisect_states_to_disk(
        &mut self,
        appid: u32,
        targets: &[(BisectModKey, bool)],
    ) -> (usize, usize) {
        let Some(g_idx) = self.games.iter().position(|g| g.appid == appid) else {
            return (0, 0);
        };
        let layout_opt = self.current_game_mod_layout(g_idx);
        let Some(game) = self.games.get_mut(g_idx) else {
            return (0, 0);
        };

        let mut toggled = 0usize;
        let mut errors = 0usize;
        let mut touched_local = false;

        // O(N) lookup maps so toggling 700+ mods in large modpacks (e.g. Cyberpunk 2077) stays instant
        let local_by_id: HashMap<u64, usize> = game
            .local_mods
            .iter()
            .enumerate()
            .map(|(i, m)| (m.id, i))
            .collect();
        let ws_by_id: HashMap<u64, usize> = game
            .mods
            .iter()
            .enumerate()
            .filter(|(_, m)| m.installed)
            .map(|(i, m)| (m.id, i))
            .collect();

        for &(key, want_enabled) in targets {
            match key.kind {
                BisectModKind::Local => {
                    let Some(&li) = local_by_id.get(&key.id) else {
                        continue;
                    };
                    if game.local_mods[li].enabled == want_enabled {
                        continue;
                    }
                    if cfg!(test) {
                        game.local_mods[li].enabled = want_enabled;
                        toggled += 1;
                    } else if let Some((_, ref install_path, _)) = layout_opt {
                        let entry = game.local_mods[li].clone();
                        match toggle_managed_local_mod(appid, install_path, &entry) {
                            Ok(_) => {
                                toggled += 1;
                                touched_local = true;
                            }
                            Err(_) => errors += 1,
                        }
                    }
                }
                BisectModKind::Workshop => {
                    let Some(&wi) = ws_by_id.get(&key.id) else {
                        continue;
                    };
                    let m = &mut game.mods[wi];
                    if m.enabled == want_enabled {
                        continue;
                    }
                    if cfg!(test) {
                        m.enabled = want_enabled;
                        toggled += 1;
                    } else {
                        match toggle_workshop_mod_on_disk(appid, key.id, m.enabled) {
                            Ok(new_state) => {
                                m.enabled = new_state;
                                toggled += 1;
                            }
                            Err(_) => errors += 1,
                        }
                    }
                }
            }
        }

        if touched_local {
            if let Some((_, install_path, layout)) = layout_opt {
                game.mod_engine_hint = layout.engine_hint.clone();
                game.mod_roots = layout.roots.clone();
                game.local_mods = scan_game_local_mods(appid, &install_path, &layout);
            }
        }
        (toggled, errors)
    }

    fn persist_and_apply_active_bisect(&mut self, toast_summary: String) {
        let Some(snap) = self.active_bisect.clone() else {
            return;
        };
        if !cfg!(test) {
            if let Err(e) = save_bisect_session(&snap) {
                self.toast(format!("Failed to save bisect state: {e}"));
                return;
            }
        }
        let targets = snap.desired_enabled_states();
        let (_toggled, errors) = self.apply_bisect_states_to_disk(snap.appid, &targets);
        if errors > 0 {
            self.toast(format!("{toast_summary} ({errors} toggle error(s))"));
        } else {
            self.toast(toast_summary);
        }
    }

    pub fn bisect_start(&mut self) {
        let res = match self.active_bisect.as_mut() {
            Some(b) => b.start(),
            None => return,
        };
        if let Err(e) = res {
            self.toast(e);
            return;
        }
        let (off_n, on_n, pin_n) = self
            .active_bisect
            .as_ref()
            .map(|b| (b.disabled_half_count(), b.active_half_count(), b.pinned_count()))
            .unwrap_or((0, 0, 0));
        self.persist_and_apply_active_bisect(format!(
            "Bisect Step 1: disabled {off_n} mod(s), kept {on_n} active + {pin_n} pinned"
        ));
    }

    pub fn bisect_report_crash_gone(&mut self) {
        let Some(b) = self.active_bisect.as_mut() else {
            return;
        };
        b.report_crash_gone();
        let msg = match b.phase {
            BisectPhase::Found => format!(
                "Culprit narrowed to {} suspect mod(s)!",
                b.suspect_count()
            ),
            BisectPhase::PairwiseConflict => {
                "Pairwise conflict detected — suspect runs cleanly alone".into()
            }
            _ => format!(
                "Step {}: bisecting the disabled half ({} off, {} active)",
                b.step,
                b.disabled_half_count(),
                b.active_half_count()
            ),
        };
        self.persist_and_apply_active_bisect(msg);
    }

    pub fn bisect_report_still_crashes(&mut self) {
        let Some(b) = self.active_bisect.as_mut() else {
            return;
        };
        b.report_still_crashes();
        let msg = match b.phase {
            BisectPhase::Found if b.verified => "Culprit confirmed standalone!".into(),
            BisectPhase::Found => format!(
                "Culprit narrowed to {} suspect mod(s)!",
                b.suspect_count()
            ),
            _ => format!(
                "Step {}: bisecting the active half ({} off, {} active)",
                b.step,
                b.disabled_half_count(),
                b.active_half_count()
            ),
        };
        self.persist_and_apply_active_bisect(msg);
    }

    pub fn bisect_narrow_further(&mut self) {
        let res = match self.active_bisect.as_mut() {
            Some(b) => b.narrow_further(),
            None => return,
        };
        if let Err(e) = res {
            self.toast(e);
            return;
        }
        let step = self.active_bisect.as_ref().map(|b| b.step).unwrap_or(1);
        self.persist_and_apply_active_bisect(format!("Step {step}: narrowing remaining suspects"));
    }

    pub fn bisect_verify_alone(&mut self) {
        let Some(b) = self.active_bisect.as_mut() else {
            return;
        };
        b.start_verify_alone();
        let n = b.suspect_count();
        self.persist_and_apply_active_bisect(format!(
            "Verifying {n} suspect(s) alone with pinned baseline — launch game to confirm"
        ));
    }

    pub fn bisect_launch_test(&mut self) {
        self.mod_bisector_open = false;
        self.launch_game(self.selected_idx, false);
    }

    pub fn bisect_restore_original(&mut self) {
        let Some(snap) = self.active_bisect.take() else {
            self.mod_bisector_open = false;
            return;
        };
        let targets = snap.restore_original_states();
        let (_toggled, errors) = self.apply_bisect_states_to_disk(snap.appid, &targets);
        if !cfg!(test) {
            delete_bisect_session(snap.appid);
        }
        self.mod_bisector_open = false;
        release_freed_heap_to_os();
        if errors > 0 {
            self.toast(format!("Restored load order ({errors} toggle error(s))"));
        } else {
            self.toast("Restored original mod load order".into());
        }
    }

    pub fn bisect_disable_culprits_and_finish(&mut self) {
        let Some(snap) = self.active_bisect.take() else {
            self.mod_bisector_open = false;
            return;
        };
        let targets = snap.disable_culprits_restore_rest_states();
        let culprits = snap.suspect_count();
        let (_toggled, errors) = self.apply_bisect_states_to_disk(snap.appid, &targets);
        if !cfg!(test) {
            delete_bisect_session(snap.appid);
        }
        self.mod_bisector_open = false;
        release_freed_heap_to_os();
        if errors > 0 {
            self.toast(format!(
                "Kept {culprits} suspect(s) disabled & restored rest ({errors} error(s))"
            ));
        } else {
            self.toast(format!(
                "Disabled {culprits} culprit mod(s) and restored all other mods"
            ));
        }
    }

    pub fn install_mod(&mut self, mod_id: u64) {
        self.install_workshop_mod(mod_id);
    }

    pub fn uninstall_mod(&mut self, mod_id: u64) {
        self.uninstall_workshop_mod(mod_id);
        self.delete_local_mod(mod_id);
        self.mod_page_open = false;
    }

    pub fn open_mod_external_page(&mut self, mod_id: u64) {
        let game = self.selected_game();
        let url = game
            .mods
            .iter()
            .find(|m| m.id == mod_id)
            .map(|m| m.workshop_url.clone())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| {
                if game.workshop_supported {
                    format!("https://steamcommunity.com/app/{}/workshop/", game.appid)
                } else {
                    format!(
                        "https://www.nexusmods.com/games?search={}",
                        game.title.replace(' ', "+")
                    )
                }
            });
        self.open_target(&url, "mod page in browser");
    }

    pub fn open_steam_workshop_hub(&mut self) {
        let game = self.selected_game();
        let appid = game.appid;
        let alt_acc = if game.is_alt_owned {
            game.owner_steamid64
                .and_then(|sid| self.accounts.iter().find(|a| a.steamid64 == sid))
                .map(|a| a.account_name.clone())
        } else {
            None
        };
        let url = format!("https://steamcommunity.com/app/{appid}/workshop/");
        open_path_or_url(&url);
        if let Some(acc) = alt_acc {
            self.toast(format!(
                "Opened Workshop — sign in as @{acc} on steamcommunity.com to subscribe"
            ));
        } else {
            self.toast("Opened Steam Workshop hub in browser".into());
        }
    }

    /// Wake headless Steam in the background (auto-switching to the owning alt if needed) to pull
    /// pending web Workshop subscriptions/overwrites, update live, restore Primary, and reclaim to 0 MB.
    pub fn sync_selected_workshop(&mut self) {
        if self.workshop_sync_appid.is_some() {
            return;
        }
        let game = self.selected_game();
        let appid = game.appid;
        let is_alt_owned = game.is_alt_owned;
        let owner_sid = game.owner_steamid64;
        let game_path = expand_tilde(&game.game_path);

        let primary_info = self
            .active_account()
            .map(|a| (a.account_name.clone(), a.steamid64));
        let alt_info = if is_alt_owned {
            owner_sid
                .and_then(|sid| self.accounts.iter().find(|a| a.steamid64 == sid))
                .filter(|a| primary_info.as_ref().is_none_or(|(_, psid)| *psid != a.steamid64))
                .map(|a| (a.account_name.clone(), a.steamid64, a.persona_name.clone()))
        } else {
            None
        };

        if !self.download_queue.is_empty() {
            self.toast("Wait for active downloads to finish before syncing Workshop".into());
            return;
        }
        let keep_steam_open = self.active_session.is_some();
        if alt_info.is_some() && keep_steam_open {
            self.toast(
                "Stop active game before switching accounts to sync alt Workshop".into(),
            );
            return;
        }

        // Derive `<library_root>/steamapps/workshop/content/<appid>` from `<library_root>/steamapps/common/<dir>`
        let ws_dir = game_path
            .parent()
            .and_then(|p| p.parent())
            .map(|steamapps| steamapps.join("workshop/content").join(appid.to_string()))
            .unwrap_or_else(|| {
                home_dir()
                    .join(".local/share/Steam/steamapps/workshop/content")
                    .join(appid.to_string())
            });

        let switch_to_alt = alt_info.as_ref().map(|(acc, sid, _)| (acc.clone(), *sid));
        let restore_primary = if switch_to_alt.is_some() {
            primary_info
        } else {
            None
        };

        self.workshop_sync_appid = Some(appid);
        self.workshop_sync_label = match &alt_info {
            Some((acc, _, _)) => format!("Switching to @{acc}…"),
            None => "Waking Steam…".into(),
        };
        let tx = self.workshop_sync_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        sync_workshop_subscriptions_headless(
            appid,
            ws_dir,
            keep_steam_open,
            switch_to_alt,
            restore_primary,
            move |ev| {
                let _ = tx.send(ev);
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            },
        );
        if let Some((_, _, persona)) = alt_info {
            self.toast(format!(
                "Auto-switching headless Steam to {persona} to sync Workshop (will restore Primary & 0 MB)"
            ));
        } else {
            self.toast("Syncing Workshop via headless Steam — will reclaim to 0 MB when done".into());
        }
    }

    pub fn sign_in_via_official_steam(&mut self) {
        self.trigger_steam_sign_in();
    }

    /// Open official Steam directly on the Account Picker / Sign In prompt to link an alt account,
    /// snapshot its owned catalog on close, and restore the Primary account automatically.
    pub fn link_alt_account_via_steam(&mut self) {
        let primary_restore = self
            .active_account()
            .map(|a| (a.account_name.clone(), a.steamid64));
        let tx = self.login_done_tx.clone();
        let waker = self.waker.clone();
        launch_official_steam_add_account(primary_restore, move || {
            let _ = tx.send(());
            if let Some(w) = waker {
                w();
            }
        });
        self.account_modal_open = false;
        let tray_hint = if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            " (use Steam -> Exit in tray if minimized)"
        } else {
            ""
        };
        self.toast(format!(
            "Opened Steam Account Picker — sign into alt with 'Remember me' checked, then close Steam{tray_hint}"
        ));
    }

    pub fn refresh_steam_accounts(&mut self) {
        let saved_primary = self
            .active_account()
            .map(|a| a.steamid64)
            .or_else(load_primary_steamid64);
        self.accounts = load_steam_accounts();
        if let Some(most_recent) = self.accounts.first() {
            snapshot_active_steam_account_catalog(most_recent.steamid64, most_recent.account_id32);
        }
        self.active_account_idx = saved_primary
            .and_then(|sid| self.accounts.iter().position(|a| a.steamid64 == sid))
            .unwrap_or(0);
        self.reload_library_for_active_account(true);
        self.toast(format!(
            "Refreshed {} linked account(s) & rebuilt unified library",
            self.accounts.len()
        ));
    }

    /// Set which Steam account is your Primary account (persisted in `~/.config/steam-rust/primary_account.txt`),
    /// update Steam's default auto-login target, and reload unified library + Store Wishlist.
    pub fn switch_account(&mut self, idx: usize) {
        if idx >= self.accounts.len() {
            return;
        }
        self.active_account_idx = idx;
        let sid64 = self.accounts[idx].steamid64;
        let acc_name = self.accounts[idx].account_name.clone();
        let name = self.accounts[idx].persona_name.clone();
        save_primary_steamid64(sid64);
        if self.active_session.is_none() && !cfg!(test) {
            let _ = switch_steam_autologin_on_disk(&acc_name, sid64);
        }
        self.reload_library_for_active_account(false);
        self.store.steam_wishlist_ids.clear();
        self.store.wishlist_items.clear();
        self.refresh_store_wishlist_async();
        self.toast(format!("Primary account set to {name} — unified library updated"));
    }

    /// Force-refresh owned games catalog (e.g. after purchasing a game in browser) & disk installs.
    pub fn refresh_library(&mut self) {
        self.reload_library_for_active_account(true);
        self.last_lib_sync_t = self.last_poll_t;
        let installed = self.games.iter().filter(|g| g.is_installed()).count();
        self.toast(format!(
            "Library refreshed — {} owned · {} installed",
            self.games.len(),
            installed
        ));
    }

    pub fn merge_synced_owned_games(&mut self, stubs: Vec<OwnedGameStub>) -> usize {
        if stubs.is_empty() {
            return 0;
        }
        let account_id32 = self.active_account().map(|a| a.account_id32);
        let app_configs = load_local_app_configs(account_id32);
        let default_proton = self
            .available_runtimes
            .first()
            .cloned()
            .unwrap_or_else(|| "Steam Default".to_string());
        let prev_appid = self.games.get(self.selected_idx).map(|g| g.appid);
        let existing: HashSet<u32> = self.games.iter().map(|g| g.appid).collect();
        let primary_owner = self.active_account().cloned();
        let mut added = 0usize;
        for owned in stubs {
            if existing.contains(&owned.appid) {
                continue;
            }
            let seed = (self.games.len() + added + 1) as u32;
            self.games.push(build_uninstalled_game_entry(
                owned,
                &app_configs,
                &self.overrides,
                &default_proton,
                seed,
                primary_owner.as_ref(),
                false,
            ));
            added += 1;
        }
        if added > 0 {
            let first_uninstalled = self
                .games
                .iter()
                .position(|g| !g.is_installed())
                .unwrap_or(self.games.len());
            self.games[first_uninstalled..]
                .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
            if let Some(pid) = prev_appid {
                if let Some(next_idx) = self.games.iter().position(|g| g.appid == pid) {
                    self.selected_idx = next_idx;
                }
            }
        }
        added
    }

    fn reload_library_for_active_account(&mut self, force_owned_refresh: bool) {
        let prev_appid = self.games.get(self.selected_idx).map(|g| g.appid);
        self.owned_package_appids = load_owned_package_appids();
        let bin_cache = load_binary_inspect_cache();
        let (real, hydrate_specs) = build_real_library(
            &self.accounts,
            self.active_account_idx,
            &self.overrides,
            &self.custom_mod_roots,
            &self.available_runtimes,
            &self.owned_package_appids,
            &bin_cache,
            force_owned_refresh,
            false,
        );
        if !real.is_empty() {
            self.games = real;
            self.hydrate_specs = hydrate_specs;
            self.fetched_appids.clear();
            self.workshop_meta_fetched.clear();
            self.art_lru.clear();
            let next_idx = prev_appid
                .and_then(|id| self.games.iter().position(|g| g.appid == id))
                .unwrap_or(0);
            self.selected_idx = next_idx.min(self.games.len().saturating_sub(1));
            self.active_art_appid = 0;
            {
                let (lock, cvar) = &*self.hydrate_worker;
                if let Ok(mut st) = lock.lock() {
                    st.queue.clear();
                    st.queued_ids.clear();
                    st.hydrated_ids.clear();
                    st.specs_by_id = self.hydrate_specs.clone();
                    st.reset_gen += 1;
                    for g in &self.games {
                        if let Some(spec) = self.hydrate_specs.get(&g.appid) {
                            if st.queued_ids.insert(g.appid) {
                                st.queue.push_back(spec.clone());
                            }
                        }
                    }
                    cvar.notify_one();
                }
            }
            self.prioritize_game_hydration(self.selected_idx);
            if self.app_mode == AppMode::Library {
                self.request_art_async(self.selected_idx, false);
            }
            release_freed_heap_to_os();
        }
    }

    pub fn save_mods_dir_override(&mut self) {
        let idx = self.selected_idx;
        let new_dir = self.mods_dir_input.text.trim().to_string();
        if new_dir.is_empty() {
            self.editing_mods_dir = false;
            return;
        }
        let Some(appid) = self.games.get(idx).map(|g| g.appid) else {
            self.editing_mods_dir = false;
            return;
        };
        let install_path = expand_tilde(&self.games[idx].game_path);
        let abs_new = if new_dir.starts_with('/') || new_dir.starts_with("~/") {
            expand_tilde(&new_dir)
        } else {
            install_path.join(&new_dir)
        };
        let _ = fs::create_dir_all(&abs_new);
        let label = default_label_for_path(&abs_new);
        let entry_list = self.custom_mod_roots.entry(appid).or_default();
        if !entry_list.iter().any(|(_, p)| p == &new_dir) {
            entry_list.push((label.clone(), new_dir.clone()));
            save_custom_mod_roots(&self.custom_mod_roots);
        }
        if let Some((_, ip, layout)) = self.current_game_mod_layout(idx) {
            let added_key = layout
                .roots
                .iter()
                .find(|r| r.abs_path == abs_new)
                .map(|r| r.key.clone());
            if let Some(game) = self.games.get_mut(idx) {
                game.mod_engine_hint = layout.engine_hint.clone();
                game.mod_roots = layout.roots.clone();
                game.local_mods = scan_game_local_mods(appid, &ip, &layout);
            }
            if added_key.is_some() {
                self.mod_root_filter = added_key;
            }
        }
        self.editing_mods_dir = false;
        self.toast(format!("Added mod folder '{label}' ({new_dir})"));
    }

    /// Remove a user-added custom mod folder from Vapor's config (`mod_roots.tsv` / legacy `mods_dir`)
    /// WITHOUT deleting or modifying any files on disk.
    pub fn remove_custom_mod_root(&mut self, root_key: &str) {
        let idx = self.selected_idx;
        let Some((appid, install_path, target_root)) = self.games.get(idx).and_then(|g| {
            let r = g
                .mod_roots
                .iter()
                .find(|r| r.key == root_key && r.source == crate::mod_manager::ModRootSource::UserCustom)?
                .clone();
            Some((g.appid, expand_tilde(&g.game_path), r))
        }) else {
            return;
        };

        let mut removed_any = false;
        if let Some(list) = self.custom_mod_roots.get_mut(&appid) {
            let before = list.len();
            list.retain(|(_, p)| {
                let abs = if p.starts_with('/') || p.starts_with("~/") {
                    expand_tilde(p)
                } else {
                    install_path.join(p)
                };
                abs != target_root.abs_path && p != &target_root.rel_path
            });
            if list.len() != before {
                removed_any = true;
            }
            if list.is_empty() {
                self.custom_mod_roots.remove(&appid);
            }
        }
        if removed_any {
            save_custom_mod_roots(&self.custom_mod_roots);
        }

        // Also clear legacy `overrides.mods_dir` if it matches this custom folder
        if let Some(ov) = self.overrides.get_mut(&appid) {
            if let Some(ref legacy) = ov.mods_dir {
                let legacy_abs = if legacy.starts_with('/') || legacy.starts_with("~/") {
                    expand_tilde(legacy)
                } else {
                    install_path.join(legacy)
                };
                if legacy_abs == target_root.abs_path {
                    ov.mods_dir = None;
                    save_user_overrides(&self.overrides);
                    removed_any = true;
                }
            }
        }

        if let Some((_, ip, layout)) = self.current_game_mod_layout(idx) {
            if let Some(game) = self.games.get_mut(idx) {
                game.mod_engine_hint = layout.engine_hint.clone();
                game.mod_roots = layout.roots.clone();
                game.mods_dir = layout
                    .roots
                    .first()
                    .map(|r| r.abs_path.to_string_lossy().into_owned())
                    .unwrap_or_else(|| format!("{}/mods", game.game_path));
                game.local_mods = scan_game_local_mods(appid, &ip, &layout);
            }
        }
        if self.mod_root_filter.as_deref() == Some(root_key) {
            self.mod_root_filter = None;
        }
        if removed_any {
            self.toast(format!(
                "Removed '{}' from Vapor (folder on disk untouched)",
                target_root.label
            ));
        }
    }

    pub fn save_api_keys(&mut self) {
        let sk = self.steam_api_key_input.text.trim().to_string();
        let gk = self.sgdb_api_key_input.text.trim().to_string();
        if sk.is_empty() && gk.is_empty() {
            self.toast("Enter a Steam Web API or SteamGridDB key first".into());
            return;
        }
        match save_config_keys(
            (!sk.is_empty()).then_some(sk.as_str()),
            (!gk.is_empty()).then_some(gk.as_str()),
        ) {
            Ok(()) => {
                self.has_steam_api_key = read_config_key("STEAM_API_KEY").is_some();
                self.has_sgdb_api_key = read_config_key("STEAMGRIDDB_API_KEY").is_some();
                self.steam_api_key_input = TextEdit::new("");
                self.sgdb_api_key_input = TextEdit::new("");
                // Re-trigger live telemetry for selected game with the newly saved keys
                self.fetched_appids.clear();
                self.request_live_telemetry_for_selected();
                self.toast("Saved API keys to ~/.config/vapor/config.env (0600)".into());
            }
            Err(e) => self.toast(format!("Failed to save config.env: {e}")),
        }
    }

    pub fn save_launch_options(&mut self) {
        let idx = self.selected_idx;
        let opts = self.launch_opts_input.text.trim().to_string();
        let uid = self.active_account().map(|a| a.account_id32);
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            game.launch_toggles = merge_toggles_preserving_disabled(&opts, &game.launch_toggles);
            game.launch_options = opts.clone();
            self.overrides.entry(appid).or_default().launch_options = Some(opts.clone());
            save_user_overrides(&self.overrides);
            if !cfg!(test) {
                write_steam_launch_options(uid, appid, &opts);
            }
        }
        self.editing_launch_opts = false;
        self.toast("Saved launch options (synced to localconfig.vdf)".to_string());
    }

    /// 1-click toggle for any parsed or wizard-configured launch chip in Tier 2.
    /// Automatically disables mutually exclusive siblings (e.g. toggling `-dx12` on turns `-dx11` off).
    pub fn toggle_launch_chip(&mut self, chip_idx: usize) {
        let idx = self.selected_idx;
        let uid = self.active_account().map(|a| a.account_id32);
        let mut auto_disabled_notice: Option<String> = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(chip) = game.launch_toggles.get_mut(chip_idx) {
                chip.enabled = !chip.enabled;
                let now_enabled = chip.enabled;
                let active_id = chip.id.clone();
                let group = chip
                    .exclusive_group
                    .or_else(|| infer_exclusive_group(chip.kind, &chip.id, &chip.raw_token));
                if now_enabled {
                    if let Some(g) = group {
                        let before_on: Vec<String> = game
                            .launch_toggles
                            .iter()
                            .filter(|t| t.enabled && t.id != active_id)
                            .filter(|t| {
                                t.exclusive_group
                                    .or_else(|| infer_exclusive_group(t.kind, &t.id, &t.raw_token))
                                    == Some(g)
                            })
                            .map(|t| t.label.clone())
                            .collect();
                        if !before_on.is_empty() {
                            apply_exclusive_group_to_toggles(
                                &mut game.launch_toggles,
                                &active_id,
                                g,
                            );
                            auto_disabled_notice = Some(format!(
                                "Disabled conflicting {} option: {}",
                                g.title(),
                                before_on.join(", ")
                            ));
                        }
                    }
                }
                let composed = compose_launch_string(&game.launch_toggles);
                game.launch_options = composed.clone();
                let appid = game.appid;
                self.launch_opts_input = TextEdit::new(&composed);
                self.overrides.entry(appid).or_default().launch_options = Some(composed.clone());
                save_user_overrides(&self.overrides);
                if !cfg!(test) {
                    write_steam_launch_options(uid, appid, &composed);
                }
            }
        }
        if let Some(msg) = auto_disabled_notice {
            self.toast(msg);
        }
    }

    /// Launch the dynamic step-by-step Launch Options Walkthrough for the active game.
    pub fn open_launch_wizard(&mut self) {
        let idx = self.selected_idx;
        self.ensure_game_hydrated_sync(idx);
        let Some(game) = self.games.get(idx) else {
            return;
        };
        let appid = game.appid;
        let title = game.title.clone();
        let is_native_linux = game.is_native_linux && game.runtime == "Native Linux";
        let goal = GuideGoal::Balanced;
        let draft_toggles = if game.launch_toggles.is_empty() && !game.launch_options.is_empty() {
            parse_launch_tokens(&game.launch_options)
        } else {
            game.launch_toggles.clone()
        };
        let utilities = self
            .sys_launch_profile
            .optional_utilities(is_native_linux, goal);
        let existing_gs = draft_toggles
            .iter()
            .find(|t| t.id == "wrap:gamescope")
            .map(|t| t.raw_token.clone())
            .or_else(|| {
                utilities
                    .iter()
                    .find(|u| u.id == "wrap:gamescope")
                    .map(|u| u.default_token.clone())
            })
            .unwrap_or_default();

        let install_dir = if game.is_installed() {
            let p = expand_tilde(&game.game_path);
            if p.is_dir() { Some(p) } else { None }
        } else {
            None
        };

        self.launch_wizard = Some(LaunchWizardState {
            idx,
            appid,
            title: title.clone(),
            is_native_linux,
            goal,
            phase: WizardPhase::Loading,
            protondb_tier: None,
            deck_compat: None,
            renodx_hdr: None,
            detected_engine: None,
            detected_middleware: Vec::new(),
            detected_mod_loaders: Vec::new(),
            advisories: Vec::new(),
            raw_suggestions: Vec::new(),
            steps: Vec::new(),
            step_idx: 0,
            choice_selected: None,
            step_input: TextEdit::new(""),
            utilities,
            gamescope_input: TextEdit::new(&existing_gs),
            draft_toggles,
            rung: get_launch_rung(appid),
            predicted_tier: PredictedDisplayTier::XWaylandDefault,
            signal_reasons: Vec::new(),
            upscale_panel_open: false,
            upscale_mode: UpscaleMode::Off,
            upscale_preset_idx: 0,
            upscale_sharpness: 5,
            lsfg: LsfgSettings::default(),
        });

        let sys = self.sys_launch_profile.clone();
        let tx = self.quirks_tx.clone();
        let waker = self.waker.clone();
        if !cfg!(test) {
            std::thread::spawn(move || {
                let intel = fetch_dynamic_launch_intel(
                    appid,
                    &title,
                    install_dir.as_deref(),
                    &sys,
                    is_native_linux,
                );
                let _ = tx.send((appid, intel));
                if let Some(w) = waker {
                    w();
                }
            });
        }
    }

    /// Refine default 0 MB Shim vs Full Steam routing using Valve's official Deck Compatibility Report.
    /// Never overrides hard binary SteamStub detections, and upgrades `ShimZeroMb` when Valve confirms
    /// mandatory online auth/external launcher (Full Steam) or anti-cheat restrictions (Offline SP Shim / Steam).
    pub fn apply_deck_compat_to_game(game: &mut GameEntry, dc: &DeckCompatReport) {
        if matches!(game.engine_mode, EngineMode::ShimZeroMb) {
            if let Some(reason) = dc.shim_block_reason() {
                game.engine_mode = EngineMode::SteamStubRequired { reason };
            } else if dc.has_anticheat_issue {
                game.engine_mode = EngineMode::AntiCheatOptionalOffline {
                    reason: "Anti-Cheat (Valve Deck Report)".into(),
                };
            }
        }
    }

    /// Synchronously hydrate walkthrough suggestions (used for headless `--snap` verification & async recv).
    pub fn hydrate_launch_wizard_sync(&mut self, intel: GameLaunchIntel) {
        let sys = self.sys_launch_profile.clone();
        let mut deck_update: Option<(usize, DeckCompatReport)> = None;
        let rec_proton = intel.recommended_proton.clone();
        let mut rec_idx: Option<usize> = None;
        if let Some(wiz) = &mut self.launch_wizard {
            rec_idx = Some(wiz.idx);
            if let Some(ref dc) = intel.deck_compat {
                if wiz.appid != 0 {
                    deck_update = Some((wiz.idx, dc.clone()));
                }
            }
            wiz.protondb_tier = intel.protondb_tier;
            wiz.deck_compat = intel.deck_compat;
            wiz.renodx_hdr = intel.renodx_hdr;
            wiz.detected_engine = intel.detected_engine;
            wiz.detected_middleware = intel.detected_middleware;
            wiz.detected_mod_loaders = intel.detected_mod_loaders;
            wiz.advisories = intel.advisories;
            wiz.raw_suggestions = intel.suggestions;
            if let Some(cls) = intel.classification {
                wiz.predicted_tier = cls.predicted_tier;
                wiz.signal_reasons = cls.reasons;
            }
            wiz.rung = get_launch_rung(wiz.appid);
            Self::rebuild_wizard_dependent_flow(wiz, &sys);
            wiz.step_idx = 0;
            if !wiz.steps.is_empty() {
                Self::sync_wizard_step_input(wiz);
                wiz.phase = WizardPhase::Quirks;
            } else {
                wiz.phase = WizardPhase::Utilities;
            }
        }
        if let Some((idx, dc)) = deck_update {
            if let Some(g) = self.games.get_mut(idx) {
                Self::apply_deck_compat_to_game(g, &dc);
            }
        }
        if let (Some(idx), Some(rec)) = (rec_idx, rec_proton) {
            if let Some(g) = self.games.get_mut(idx) {
                g.recommended_proton = Some(rec);
            }
        }
    }

    /// Download, verify, and in-place upgrade the latest GE-Proton release inside `compatibilitytools.d/`.
    /// Replaces older user-installed `GE-Proton*` versions cleanly and migrates game runtimes automatically.
    pub fn trigger_ge_proton_update(&mut self) {
        if self.proton_update_busy {
            self.toast("GE-Proton update already in progress…".into());
            return;
        }
        let Some(rel) = self.latest_ge_proton.clone() else {
            self.proton_status_msg = Some(("Checking GitHub for latest GE-Proton release…".into(), false));
            self.toast("Checking GitHub for latest GE-Proton release…".into());
            let tx = self.proton_update_tx.clone();
            let waker = Arc::clone(&self.worker_waker);
            std::thread::spawn(move || {
                let latest = fetch_latest_ge_proton_release(true);
                let _ = tx.send(ProtonUpdateMsg::LatestChecked(latest));
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            });
            return;
        };
        if is_proton_runtime_installed(&rel.tag, &self.available_runtimes) {
            let msg = format!("✓ {} is already installed and up to date", rel.tag);
            self.proton_status_msg = Some((msg.clone(), false));
            self.toast(msg);
            return;
        }
        self.proton_update_busy = true;
        let older_ge = user_installed_ge_proton_dirs();
        let start_msg = if let Some(prev) = older_ge.first() {
            format!("Updating {prev} → {}: Starting download…", rel.tag)
        } else {
            format!("Installing {}: Starting download…", rel.tag)
        };
        self.proton_status_msg = Some((start_msg.clone(), false));
        self.toast(start_msg);
        let tx = self.proton_update_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            let wake = || {
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            let tx_prog = tx.clone();
            let res = install_ge_proton_release_with_progress(&rel, true, move |step| {
                let _ = tx_prog.send(ProtonUpdateMsg::Progress(step));
                wake();
            });
            let _ = tx.send(ProtonUpdateMsg::Installed(res));
            wake();
        });
    }

    /// Uninstall a user-installed custom Proton version from `~/.local/share/Steam/compatibilitytools.d/`
    /// and migrate any games pointing to it onto the newest remaining runtime (or Steam Default).
    pub fn uninstall_proton_version(&mut self, name: String) {
        if self.proton_update_busy {
            self.toast("Wait for the active GE-Proton update to finish first".into());
            return;
        }
        match uninstall_custom_proton_runtime(&name) {
            Ok(()) => {
                self.available_runtimes = discover_proton_runtimes();
                let fallback = self
                    .available_runtimes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "Steam Default".into());
                let mut migrated = 0usize;
                let mut overrides_changed = false;
                for g in &mut self.games {
                    if g.runtime == name {
                        g.runtime = if g.is_native_linux {
                            "Native Linux".into()
                        } else {
                            fallback.clone()
                        };
                        migrated += 1;
                    }
                }
                for (appid, ov) in &mut self.overrides {
                    if ov.runtime.as_deref() == Some(name.as_str()) {
                        ov.runtime = Some(fallback.clone());
                        overrides_changed = true;
                        let _ = write_steam_compat_tool(*appid, &fallback);
                    }
                }
                if overrides_changed {
                    save_user_overrides(&self.overrides);
                }
                let msg = if migrated > 0 {
                    format!("✓ Uninstalled {name} (migrated {migrated} game(s) → {fallback})")
                } else {
                    format!("✓ Uninstalled {name} from compatibilitytools.d/")
                };
                self.proton_status_msg = Some((msg.clone(), false));
                self.toast(msg);
            }
            Err(e) => {
                let msg = format!("✗ {e}");
                self.proton_status_msg = Some((msg.clone(), true));
                self.toast(msg);
            }
        }
    }

    /// Apply the recommended Proton runtime for the currently selected game (or trigger GE-Proton install if missing).
    pub fn apply_recommended_proton(&mut self) {
        let Some(rec) = self.selected_game().recommended_proton.clone() else {
            return;
        };
        if rec.preferred_runtime.starts_with("GE-Proton (Latest)") {
            self.trigger_ge_proton_update();
            return;
        }
        self.set_proton_version(rec.preferred_runtime);
    }

    /// Reconcile mutually dependent toggles (Display Path -> HDR Path -> Gamescope/MangoHud/Wayland)
    /// and rebuild the structured top-to-bottom wizard steps & filtered utilities live.
    fn rebuild_wizard_dependent_flow(wiz: &mut LaunchWizardState, sys: &SystemLaunchProfile) {
        reconcile_dependent_toggles(&mut wiz.draft_toggles, sys);
        wiz.steps = build_structured_wizard_steps(
            &wiz.raw_suggestions,
            wiz.goal,
            sys,
            wiz.is_native_linux,
            &wiz.draft_toggles,
        );
        let has_display_step = wiz.steps.iter().any(|st| {
            matches!(
                st,
                WizardStep::Choice {
                    group: ExclusiveGroup::DisplayBackend,
                    ..
                }
            )
        });
        let has_hdr_step = wiz.steps.iter().any(|st| {
            matches!(
                st,
                WizardStep::Choice {
                    group: ExclusiveGroup::HdrMode,
                    ..
                }
            )
        });
        wiz.utilities = filter_utilities_for_draft(
            sys.optional_utilities(wiz.is_native_linux, wiz.goal),
            &wiz.draft_toggles,
            has_display_step,
            has_hdr_step,
        );
        // Keep Gamescope text input synced if Gamescope was modified by HDR reconciliation
        if let Some(gs) = wiz
            .draft_toggles
            .iter()
            .find(|t| t.id == "wrap:gamescope" && t.enabled)
        {
            if wiz.gamescope_input.text.trim() != gs.raw_token.trim() {
                wiz.gamescope_input = TextEdit::new(&gs.raw_token);
            }
        }
    }

    /// Live-pivot the Guided Setup walkthrough toward a chosen goal (e.g. Max FPS, Visuals & HDR, Low Power, Stability)
    /// without discarding any draft toggles the user has already chosen and without hiding orthogonal options like HDR.
    pub fn wizard_set_goal(&mut self, goal: GuideGoal) {
        let sys = self.sys_launch_profile.clone();
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        if wiz.goal == goal {
            return;
        }
        wiz.goal = goal;
        if wiz.phase != WizardPhase::Loading {
            Self::rebuild_wizard_dependent_flow(wiz, &sys);
            if wiz.steps.is_empty() {
                wiz.phase = WizardPhase::Utilities;
                wiz.step_idx = 0;
            } else {
                if wiz.step_idx >= wiz.steps.len() {
                    wiz.step_idx = 0;
                }
                Self::sync_wizard_step_input(wiz);
            }
        } else {
            wiz.utilities = sys.optional_utilities(wiz.is_native_linux, goal);
        }
    }

    fn sync_wizard_step_input(wiz: &mut LaunchWizardState) {
        let Some(step) = wiz.steps.get(wiz.step_idx) else {
            return;
        };
        match step {
            WizardStep::Single(q) => {
                wiz.choice_selected = None;
                let val = wiz
                    .draft_toggles
                    .iter()
                    .find(|t| t.id == q.id)
                    .map(|t| t.raw_token.clone())
                    .unwrap_or_else(|| q.default_token.clone());
                wiz.step_input = TextEdit::new(&val);
            }
            WizardStep::Choice { options, .. } => {
                let active_idx = options.iter().position(|opt| {
                    wiz.draft_toggles
                        .iter()
                        .any(|t| t.id == opt.id && t.enabled)
                });
                wiz.choice_selected = active_idx;
                let val = active_idx
                    .and_then(|i| options.get(i))
                    .map(|opt| {
                        wiz.draft_toggles
                            .iter()
                            .find(|t| t.id == opt.id)
                            .map(|t| t.raw_token.clone())
                            .unwrap_or_else(|| opt.default_token.clone())
                    })
                    .unwrap_or_default();
                wiz.step_input = TextEdit::new(&val);
            }
        }
    }

    fn upsert_suggestion_in_draft(
        draft: &mut Vec<LaunchToggle>,
        q: &LaunchSuggestion,
        final_tok: String,
        group_override: Option<ExclusiveGroup>,
    ) {
        let eg = group_override.or(q.exclusive_group).or_else(|| {
            infer_exclusive_group(q.kind, &q.id, &final_tok)
        });
        if let Some(g) = eg {
            apply_exclusive_group_to_toggles(draft, &q.id, g);
        }
        if let Some(existing) = draft.iter_mut().find(|t| t.id == q.id) {
            existing.raw_token = final_tok.clone();
            existing.label = if q.kind == TokenKind::GameArg {
                final_tok
            } else {
                q.label.clone()
            };
            existing.description = q.description.clone();
            existing.when_to_use = q.when_to_use.clone();
            existing.tradeoff = q.tradeoff.clone();
            existing.exclusive_group = eg;
            existing.enabled = true;
        } else {
            draft.push(LaunchToggle {
                id: q.id.clone(),
                label: if q.kind == TokenKind::GameArg {
                    final_tok.clone()
                } else {
                    q.label.clone()
                },
                kind: q.kind,
                raw_token: final_tok,
                description: q.description.clone(),
                when_to_use: q.when_to_use.clone(),
                tradeoff: q.tradeoff.clone(),
                exclusive_group: eg,
                enabled: true,
            });
        }
    }

    /// Select an option (or `None` for Keep Default) on a `WizardStep::Choice` card, immediately updating
    /// dependent downstream steps (e.g. Display Path -> HDR Path & Utilities) and the live preview.
    pub fn wizard_select_choice(&mut self, opt_idx: Option<usize>) {
        let sys = self.sys_launch_profile.clone();
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        let Some(WizardStep::Choice { group, options, .. }) = wiz.steps.get(wiz.step_idx).cloned()
        else {
            return;
        };
        wiz.choice_selected = opt_idx;
        match opt_idx {
            None => {
                // Disable every option belonging to this exclusive group
                apply_exclusive_group_to_toggles(&mut wiz.draft_toggles, "__none__", group);
                wiz.step_input = TextEdit::new("");
            }
            Some(i) => {
                if let Some(opt) = options.get(i) {
                    let tok = wiz
                        .draft_toggles
                        .iter()
                        .find(|t| t.id == opt.id)
                        .map(|t| t.raw_token.clone())
                        .unwrap_or_else(|| opt.default_token.clone());
                    wiz.step_input = TextEdit::new(&tok);
                    Self::upsert_suggestion_in_draft(
                        &mut wiz.draft_toggles,
                        opt,
                        tok,
                        Some(group),
                    );
                }
            }
        }
        Self::rebuild_wizard_dependent_flow(wiz, &sys);
        if wiz.step_idx >= wiz.steps.len() && !wiz.steps.is_empty() {
            wiz.step_idx = wiz.steps.len() - 1;
        }
        Self::sync_wizard_step_input(wiz);
    }

    pub fn wizard_enable_current_and_next(&mut self) {
        let sys = self.sys_launch_profile.clone();
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        if let Some(step) = wiz.steps.get(wiz.step_idx).cloned() {
            match step {
                WizardStep::Single(q) => {
                    let chosen = wiz.step_input.text.trim().to_string();
                    let final_tok = if chosen.is_empty() {
                        q.default_token.clone()
                    } else {
                        chosen
                    };
                    Self::upsert_suggestion_in_draft(&mut wiz.draft_toggles, &q, final_tok, None);
                }
                WizardStep::Choice { group, options, .. } => {
                    match wiz.choice_selected {
                        None => {
                            apply_exclusive_group_to_toggles(
                                &mut wiz.draft_toggles,
                                "__none__",
                                group,
                            );
                        }
                        Some(i) => {
                            if let Some(opt) = options.get(i) {
                                let chosen = wiz.step_input.text.trim().to_string();
                                let final_tok = if chosen.is_empty() {
                                    opt.default_token.clone()
                                } else {
                                    chosen
                                };
                                Self::upsert_suggestion_in_draft(
                                    &mut wiz.draft_toggles,
                                    opt,
                                    final_tok,
                                    Some(group),
                                );
                            }
                        }
                    }
                }
            }
        }
        Self::rebuild_wizard_dependent_flow(wiz, &sys);
        if wiz.step_idx + 1 < wiz.steps.len() {
            wiz.step_idx += 1;
            Self::sync_wizard_step_input(wiz);
        } else {
            wiz.phase = WizardPhase::Utilities;
        }
    }

    pub fn wizard_skip_current(&mut self) {
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        if wiz.step_idx + 1 < wiz.steps.len() {
            wiz.step_idx += 1;
            Self::sync_wizard_step_input(wiz);
        } else {
            wiz.phase = WizardPhase::Utilities;
        }
    }

    pub fn wizard_prev_step(&mut self) {
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        if wiz.phase == WizardPhase::Utilities {
            if !wiz.steps.is_empty() {
                wiz.phase = WizardPhase::Quirks;
                wiz.step_idx = wiz.steps.len() - 1;
                Self::sync_wizard_step_input(wiz);
            }
        } else if wiz.step_idx > 0 {
            wiz.step_idx -= 1;
            Self::sync_wizard_step_input(wiz);
        }
    }

    pub fn wizard_toggle_utility(&mut self, util_idx: usize) {
        let Some(wiz) = &mut self.launch_wizard else {
            return;
        };
        let Some(u) = wiz.utilities.get(util_idx).cloned() else {
            return;
        };
        let tok = if u.id == "wrap:gamescope" && !wiz.gamescope_input.text.trim().is_empty() {
            wiz.gamescope_input.text.trim().to_string()
        } else {
            u.default_token.clone()
        };
        let mut enabling = true;
        if let Some(existing) = wiz.draft_toggles.iter_mut().find(|t| t.id == u.id) {
            existing.enabled = !existing.enabled;
            enabling = existing.enabled;
            if existing.enabled && u.id == "wrap:gamescope" {
                existing.raw_token = tok.clone();
            }
        } else {
            wiz.draft_toggles.push(LaunchToggle {
                id: u.id.clone(),
                label: u.label.clone(),
                kind: u.kind,
                raw_token: tok.clone(),
                description: u.description.clone(),
                when_to_use: u.when_to_use.clone(),
                tradeoff: u.tradeoff.clone(),
                exclusive_group: u.exclusive_group,
                enabled: true,
            });
        }
        if enabling {
            let eg = u
                .exclusive_group
                .or_else(|| infer_exclusive_group(u.kind, &u.id, &tok));
            if let Some(g) = eg {
                apply_exclusive_group_to_toggles(&mut wiz.draft_toggles, &u.id, g);
            }
        }
        let sys = self.sys_launch_profile.clone();
        Self::rebuild_wizard_dependent_flow(wiz, &sys);
    }

    pub fn wizard_sync_gamescope_input(&mut self) {
        if let Some(wiz) = &mut self.launch_wizard {
            let txt = wiz.gamescope_input.text.trim().to_string();
            if let Some(gs) = wiz.draft_toggles.iter_mut().find(|t| t.id == "wrap:gamescope") {
                if !txt.is_empty() {
                    gs.raw_token = txt;
                }
            }
        }
    }

    pub fn wizard_apply_and_save(&mut self) {
        self.wizard_sync_gamescope_input();
        let Some(wiz) = self.launch_wizard.take() else {
            return;
        };
        let uid = self.active_account().map(|a| a.account_id32);
        let composed = compose_launch_string(&wiz.draft_toggles);
        if let Some(game) = self.games.get_mut(wiz.idx) {
            game.launch_toggles = wiz.draft_toggles;
            game.launch_options = composed.clone();
            self.overrides.entry(wiz.appid).or_default().launch_options = Some(composed.clone());
            save_user_overrides(&self.overrides);
            save_launch_rung(wiz.appid, wiz.rung);
            if !cfg!(test) {
                write_steam_launch_options(uid, wiz.appid, &composed);
            }
        }
        self.launch_opts_input = TextEdit::new(&composed);
        self.toast(format!("Applied guided launch options ({})", rung_label(wiz.rung)));
    }

    /// Re-apply the active rung command onto the Guided Setup draft toggles.
    pub fn wizard_set_rung(&mut self, rung: u8) {
        let sys = self.sys_launch_profile.clone();
        let mut toast_msg: Option<String> = None;
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.rung = rung.min(3);
            let cmd = compose_rung_command(wiz.predicted_tier, wiz.rung, &sys);
            wiz.draft_toggles = parse_launch_tokens(&cmd);
            if wiz.upscale_mode != UpscaleMode::Off || wiz.lsfg.enabled {
                let presets = compute_upscale_presets(sys.monitor_w, sys.monitor_h);
                let p = presets
                    .get(wiz.upscale_preset_idx.min(presets.len() - 1))
                    .unwrap_or(&presets[0]);
                apply_upscale_and_lsfg_to_draft(
                    &mut wiz.draft_toggles,
                    &sys,
                    wiz.upscale_mode,
                    p.width,
                    p.height,
                    wiz.upscale_sharpness,
                    &wiz.lsfg,
                );
            }
            Self::rebuild_wizard_dependent_flow(wiz, &sys);
            toast_msg = Some(format!("Previewing {}", rung_label(wiz.rung)));
        }
        if let Some(msg) = toast_msg {
            self.toast(msg);
        }
    }

    fn sync_wizard_upscale_and_lsfg(&mut self) {
        let sys = self.sys_launch_profile.clone();
        if let Some(ref mut wiz) = self.launch_wizard {
            let presets = compute_upscale_presets(sys.monitor_w, sys.monitor_h);
            let p = presets
                .get(wiz.upscale_preset_idx.min(presets.len() - 1))
                .unwrap_or(&presets[0]);
            apply_upscale_and_lsfg_to_draft(
                &mut wiz.draft_toggles,
                &sys,
                wiz.upscale_mode,
                p.width,
                p.height,
                wiz.upscale_sharpness,
                &wiz.lsfg,
            );
            if let Some(gs) = wiz.draft_toggles.iter().find(|t| t.id == "wrap:gamescope" && t.enabled) {
                wiz.gamescope_input = TextEdit::new(&gs.raw_token);
            }
        }
    }

    pub fn wizard_toggle_upscale_panel(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.upscale_panel_open = !wiz.upscale_panel_open;
        }
    }

    pub fn wizard_set_upscale_mode(&mut self, mode: UpscaleMode) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.upscale_mode = mode;
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_set_upscale_preset(&mut self, idx: usize) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.upscale_preset_idx = idx;
            if wiz.upscale_mode == UpscaleMode::Off {
                wiz.upscale_mode = UpscaleMode::Fsr;
            }
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_cycle_upscale_sharpness(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.upscale_sharpness = match wiz.upscale_sharpness {
                0..=2 => 5,
                3..=6 => 10,
                7..=12 => 15,
                _ => 2,
            };
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_toggle_lsfg(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.lsfg.enabled = !wiz.lsfg.enabled;
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_cycle_lsfg_mult(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.lsfg.multiplier = match wiz.lsfg.multiplier {
                2 => 3,
                3 => 4,
                _ => 2,
            };
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_cycle_lsfg_flow(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.lsfg.flow_scale = match wiz.lsfg.flow_scale {
                100 => 75,
                75 => 50,
                _ => 100,
            };
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_toggle_lsfg_perf(&mut self) {
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.lsfg.perf_mode = !wiz.lsfg.perf_mode;
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    pub fn wizard_cycle_lsfg_cap(&mut self) {
        let hz = self.sys_launch_profile.refresh_hz.max(60);
        if let Some(ref mut wiz) = self.launch_wizard {
            wiz.lsfg.fps_cap = match wiz.lsfg.fps_cap {
                0 => 60,
                60 => hz / 2,
                v if v == hz / 2 => hz,
                _ => 0,
            };
        }
        self.sync_wizard_upscale_and_lsfg();
    }

    /// Manually advance the selected game's display/HDR rung (`"Display / HDR issue?"` button).
    pub fn report_display_hdr_issue(&mut self) {
        let Some(game) = self.games.get(self.selected_idx) else {
            return;
        };
        let appid = game.appid;
        let title = game.title.clone();
        let (old, new) = bump_launch_rung(appid);
        if new == old {
            self.toast(format!("{title} is already at Rung 3 (Clean XWayland fallback)"));
            return;
        }
        let sys = self.sys_launch_profile.clone();
        let predicted = if game.launch_options.contains("PROTON_ENABLE_HDR=1") {
            PredictedDisplayTier::WineWaylandHdr
        } else if game.launch_options.contains("--hdr-enabled") {
            PredictedDisplayTier::GamescopeHdr
        } else if game.launch_options.contains("gamescope") {
            PredictedDisplayTier::GamescopeLegacy
        } else {
            PredictedDisplayTier::XWaylandDefault
        };
        let next_cmd = compose_rung_command(predicted, new, &sys);
        let uid = self.active_account().map(|a| a.account_id32);
        if let Some(g) = self.games.get_mut(self.selected_idx) {
            g.launch_options = next_cmd.clone();
            g.launch_toggles = parse_launch_tokens(&next_cmd);
            self.overrides.entry(appid).or_default().launch_options = Some(next_cmd.clone());
            save_user_overrides(&self.overrides);
            if !cfg!(test) {
                write_steam_launch_options(uid, appid, &next_cmd);
            }
        }
        self.launch_opts_input = TextEdit::new(&next_cmd);
        self.toast(format!(
            "Display/HDR escalated for {title}: Rung {old} → Rung {new} ({})",
            rung_label(new)
        ));
    }

    pub fn undo_auto_bumped_rung(&mut self) {
        let Some((appid, old, _new)) = self.last_auto_bumped_rung.take() else {
            return;
        };
        save_launch_rung(appid, old);
        self.toast(format!("Reverted display escalation back to {}", rung_label(old)));
    }

    pub fn reset_game_display_rung(&mut self, appid: u32) {
        save_launch_rung(appid, 0);
        if self.last_auto_bumped_rung.is_some_and(|(id, _, _)| id == appid) {
            self.last_auto_bumped_rung = None;
        }
        self.toast("Reset game to Rung 0 (Predicted Optimal)".into());
    }

    /// Post-install event: re-scan Steam manifests to populate real install path, prefix,
    /// storage size, anti-cheat mode, and Steam Cloud status right when an install finishes.
    pub fn rehydrate_installed_game(&mut self, appid: u32, fallback_mb: f32) {
        let uid = self.active_account().map(|a| a.account_id32);
        let awacy_map = load_awacy_anticheat_map();
        let mf = scan_installed_manifests()
            .into_iter()
            .find(|m| m.appid == appid);

        let mut new_mods_dir_for_selected: Option<String> = None;
        let selected_appid = self.games.get(self.selected_idx).map(|g| g.appid).unwrap_or(0);

        if let Some(g) = self.games.iter_mut().find(|g| g.appid == appid) {
            g.install_state = InstallState::Playable;
            if let Some(mf) = mf {
                let insp =
                    inspect_install_binary_and_ac(appid, &mf.name, &mf.install_path, &awacy_map);
                let is_native = insp.is_native;
                g.is_native_linux = is_native;
                g.engine_mode = if let Some(reason) = insp.steamstub_drm {
                    EngineMode::SteamStubRequired { reason }
                } else if let Some(reason) = insp.anticheat {
                    EngineMode::AntiCheatOptionalOffline { reason }
                } else {
                    EngineMode::ShimZeroMb
                };
                if is_native {
                    g.runtime = "Native Linux".into();
                }
                g.install_dir_name = mf.install_dir_name.clone();
                g.game_path = mf.install_path.to_string_lossy().into_owned();
                g.saves_path = if is_native {
                    format!("~/.local/share/{}", mf.install_dir_name)
                } else {
                    format!(
                        "{}/steamapps/compatdata/{}/pfx",
                        mf.library_root.display(),
                        appid
                    )
                };
                let legacy_ov = self
                    .overrides
                    .get(&appid)
                    .and_then(|o| o.mods_dir.as_deref());
                let custom = self
                    .custom_mod_roots
                    .get(&appid)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let layout = resolve_game_mod_layout(appid, &mf.install_path, legacy_ov, custom);
                g.mods_dir = layout
                    .roots
                    .first()
                    .map(|r| r.abs_path.to_string_lossy().into_owned())
                    .unwrap_or_else(|| mf.install_path.join("mods").to_string_lossy().into_owned());
                g.mod_engine_hint = layout.engine_hint.clone();
                g.mod_roots = layout.roots.clone();
                g.local_mods = scan_game_local_mods(appid, &mf.install_path, &layout);
                let disk_gb = (mf.size_on_disk as f64 / 1_073_741_824.0) as f32;
                g.storage_gb = if disk_gb > 0.01 {
                    disk_gb
                } else {
                    (fallback_mb / 1024.0).max(0.1)
                };
                let cloud = inspect_steam_cloud_and_saves(
                    appid,
                    uid,
                    &mf.install_path,
                    &g.saves_path,
                    is_native,
                );
                g.cloud_status = CloudStatus::from_raw(&cloud.state);
                if appid == selected_appid {
                    new_mods_dir_for_selected = Some(g.mods_dir.clone());
                }
            } else if fallback_mb > 0.0 {
                g.storage_gb = (fallback_mb / 1024.0).max(0.1);
            }
        }
        if let Some(md) = new_mods_dir_for_selected {
            self.mods_dir_input = TextEdit::new(&md);
        }
    }

    pub fn set_proton_version(&mut self, version: String) {
        let idx = self.selected_idx;
        let is_clear = version.eq_ignore_ascii_case("Native Linux")
            || version.eq_ignore_ascii_case("Steam Default")
            || version.trim().is_empty();
        let mut toast_msg: Option<String> = None;
        if let Some(game) = self.games.get_mut(idx) {
            if !is_clear && game.blocks_proton_for_anticheat() {
                self.proton_picker_open = false;
                let title = game.title.clone();
                self.toast(format!(
                    "Proton blocked for {title} — Native Linux is required for VAC / Anti-Cheat"
                ));
                return;
            }
            let appid = game.appid;
            let effective = if is_clear {
                if game.is_native_linux {
                    "Native Linux".to_string()
                } else {
                    "Steam Default".to_string()
                }
            } else {
                version.clone()
            };
            game.runtime = effective.clone();
            if is_clear {
                if let Some(ov) = self.overrides.get_mut(&appid) {
                    ov.runtime = None;
                }
                toast_msg = Some(if game.is_native_linux {
                    "Restored Native Linux (removed Proton from config.vdf — VAC-safe)".into()
                } else {
                    "Reset to Steam Default (cleared config.vdf override)".into()
                });
            } else {
                self.overrides.entry(appid).or_default().runtime = Some(effective.clone());
                toast_msg = Some(format!("Runtime set to {effective} (synced to config.vdf)"));
            }
            save_user_overrides(&self.overrides);
            if !cfg!(test) {
                write_steam_compat_tool(appid, &effective);
            }
        }
        self.proton_picker_open = false;
        if let Some(msg) = toast_msg {
            self.toast(msg);
        }
    }

    pub fn toggle_game_dlc(&mut self, dlc_appid: u32) {
        let idx = self.selected_idx;
        let offline = self.offline_mode;
        let keep_steam_open = self.active_session.is_some()
            || !self.download_queue.is_empty()
            || self.workshop_sync_appid.is_some();
        let mut toast_msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            let base_appid = game.appid;
            if let Some(dlc) = game.dlcs.iter_mut().find(|d| d.appid == dlc_appid) {
                dlc.enabled = !dlc.enabled;
                let enable = dlc.enabled;
                let name = dlc.name.clone();
                dispatch_toggle_dlc(base_appid, dlc_appid, enable, offline, keep_steam_open);
                toast_msg = Some(if enable {
                    format!("Enabled DLC '{name}' — Steam will install/sync")
                } else {
                    format!("Disabled DLC '{name}' — Steam will remove DLC files")
                });
            }
        }
        if let Some(m) = toast_msg {
            self.toast(m);
        }
    }

    pub fn open_target(&mut self, path_or_url: &str, label: &str) {
        open_path_or_url(path_or_url);
        self.toast(format!("Opened {label}"));
    }

    pub fn open_add_game_modal(&mut self) {
        self.add_game_title = TextEdit::new("");
        self.add_game_exe = TextEdit::new("");
        self.add_game_launch_opts = TextEdit::new("");
        self.add_game_runtime_idx = 0;
        self.add_game_modal_open = true;
    }

    pub fn browse_add_game_exe(&mut self) {
        let tx = self.exe_browse_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            if let Some(p) = pick_executable_dialog("Select Game or Installer Executable") {
                let _ = tx.send(ExeBrowseResult::AddGameExe(p));
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    /// Run any Windows `.exe` (installer, patcher, redistributable, mod tool) directly inside
    /// the selected game's Wine/Proton prefix — zero Steam required.
    pub fn run_exe_in_selected_prefix(&mut self) {
        let appid = self.selected_game().appid;
        let tx = self.exe_browse_tx.clone();
        let waker = Arc::clone(&self.worker_waker);
        std::thread::spawn(move || {
            if let Some(p) = pick_executable_dialog("Run EXE inside Game Proton Prefix") {
                let _ = tx.send(ExeBrowseResult::RunInPrefix { appid, exe: p });
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    /// Launch `winetricks --gui` inside the selected game's Proton prefix (zero Steam/protontricks dependency).
    pub fn run_winetricks_in_selected_prefix(&mut self) {
        let g = self.selected_game().clone();
        let compat_dir = if g.saves_path.ends_with("/pfx") {
            PathBuf::from(g.saves_path.trim_end_matches("/pfx"))
        } else if g.is_non_steam {
            steam_root()
                .join("steamapps/compatdata")
                .join(g.appid.to_string())
        } else {
            PathBuf::from(&g.saves_path)
        };
        match launch_winetricks_in_prefix(&compat_dir, &g.runtime) {
            Ok(()) => self.toast(format!("Opened Winetricks for {}", g.title)),
            Err(e) => self.toast(e),
        }
    }

    /// Sync the currently selected Vapor Non-Steam game into Steam's binary `shortcuts.vdf`
    /// (so Valve's Steam client and `protontricks` both discover it).
    pub fn sync_selected_non_steam_to_steam(&mut self) {
        let idx = self.selected_idx;
        let Some(g) = self.games.get(idx).cloned() else {
            return;
        };
        if !g.is_non_steam {
            return;
        }
        let Some(uid) = self.active_account().map(|a| a.account_id32) else {
            self.toast("No Steam account linked — cannot write shortcuts.vdf".into());
            return;
        };
        let exe_path = g
            .non_steam_exe
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(&g.game_path));
        let start_dir = PathBuf::from(&g.game_path);
        let compat_data_path = if g.saves_path.ends_with("/pfx") {
            PathBuf::from(g.saves_path.trim_end_matches("/pfx"))
        } else {
            app_data_dir().join("prefixes").join(g.appid.to_string())
        };
        let entry = NonSteamGame {
            id: g.appid,
            title: g.title.clone(),
            exe_path,
            start_dir,
            compat_data_path,
            runtime: g.runtime.clone(),
            launch_options: g.launch_options.clone(),
            last_played: 0,
            from_steam_shortcuts: false,
        };
        match sync_non_steam_to_shortcuts_vdf(uid, &entry) {
            Ok(ShortcutSyncOutcome::Written) => {
                if let Some(slot) = self.games.get_mut(idx) {
                    slot.from_steam_shortcuts = true;
                }
                self.toast(format!(
                    "Synced '{}' to Steam shortcuts.vdf & compatdata/{}",
                    g.title, g.appid
                ));
            }
            Ok(ShortcutSyncOutcome::DeferredSteamRunning) => {
                self.toast(
                    "Steam is currently running (would overwrite shortcuts.vdf on exit) — close Steam and click Sync to Steam again".into(),
                );
            }
            Err(e) => self.toast(format!("shortcuts.vdf sync failed: {e}")),
        }
    }

    pub fn confirm_add_non_steam_game(&mut self, launch_now: bool) {
        let exe_str = self.add_game_exe.text.trim().to_string();
        if exe_str.is_empty() {
            self.toast("Select or enter an executable (.exe / binary) first".into());
            return;
        }
        let exe_path = expand_tilde(&exe_str);
        if !exe_path.is_file() {
            self.toast(format!("File not found: {}", exe_path.display()));
            return;
        }
        let mut title = self.add_game_title.text.trim().to_string();
        if title.is_empty() {
            title = exe_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Non-Steam Game")
                .to_string();
        }
        let runtime = self
            .available_runtimes
            .get(self.add_game_runtime_idx)
            .cloned()
            .unwrap_or_else(|| "Native Linux".into());
        let launch_options = self.add_game_launch_opts.text.trim().to_string();
        let id = generate_non_steam_id(&exe_path, &title);
        let start_dir = exe_path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        let active_uid = self.active_account().map(|a| a.account_id32);
        // Share Steam's compatdata/<id> namespace when a Steam install exists so protontricks works out of the box
        let compat_data_path = if active_uid.is_some() && steam_root().is_dir() {
            steam_root().join("steamapps/compatdata").join(id.to_string())
        } else {
            app_data_dir().join("prefixes").join(id.to_string())
        };

        let mut entry = NonSteamGame {
            id,
            title: title.clone(),
            exe_path: exe_path.clone(),
            start_dir: start_dir.clone(),
            compat_data_path: compat_data_path.clone(),
            runtime: runtime.clone(),
            launch_options: launch_options.clone(),
            last_played: 0,
            from_steam_shortcuts: false,
        };

        let mut stored = load_custom_non_steam_games();
        stored.retain(|g| g.id != id);
        stored.push(entry.clone());
        save_custom_non_steam_games(&stored);

        let sync_note = if let Some(uid) = active_uid {
            match sync_non_steam_to_shortcuts_vdf(uid, &entry) {
                Ok(ShortcutSyncOutcome::Written) => {
                    entry.from_steam_shortcuts = true;
                    " · synced to Steam shortcuts.vdf"
                }
                Ok(ShortcutSyncOutcome::DeferredSteamRunning) => {
                    " · close Steam & click Sync to Steam to write shortcuts.vdf"
                }
                Err(_) => "",
            }
        } else {
            ""
        };

        let seed = (self.games.len() + 1) as u32;
        let (built, spec) = build_non_steam_game_entry(
            entry,
            &self.overrides,
            &self.custom_mod_roots,
            &runtime,
            seed,
            Arc::new(self.owned_package_appids.clone()),
        );
        self.hydrate_specs.insert(built.appid, spec.clone());
        {
            let (lock, _) = &*self.hydrate_worker;
            if let Ok(mut st) = lock.lock() {
                st.hydrated_ids.remove(&built.appid);
                st.specs_by_id.insert(built.appid, spec);
            }
        }
        self.games.retain(|g| g.appid != id);
        self.games.insert(0, built);
        self.add_game_modal_open = false;
        self.select_game(0);
        self.toast(format!("Added Non-Steam game: {title} ({runtime}){sync_note}"));
        if launch_now {
            self.launch_game(0, false);
        }
    }

    pub fn remove_non_steam_game(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !game.is_non_steam {
            return;
        }
        let id = game.appid;
        let title = game.title.clone();
        let from_steam = game.from_steam_shortcuts;
        if from_steam {
            hide_non_steam_shortcut_id(id);
        } else {
            let mut stored = load_custom_non_steam_games();
            stored.retain(|g| g.id != id);
            save_custom_non_steam_games(&stored);
        }
        self.games.remove(idx);
        if self.games.is_empty() {
            self.games = build_fallback_library(&self.available_runtimes);
        }
        let next_idx = idx.min(self.games.len().saturating_sub(1));
        self.tier = ViewTier::Tier1;
        self.select_game(next_idx);
        self.toast(format!("Removed '{title}' from library (game files untouched)"));
    }

    /// Open the Sequential Patch Chainer wizard (STRICTLY Non-Steam / manual games only).
    pub fn open_patch_chainer_modal(&mut self) {
        let g = self.selected_game().clone();
        if !g.is_non_steam {
            self.toast("Patch Chainer is only available for manual / Non-Steam games".into());
            return;
        }
        let exe_path = g.non_steam_exe.as_deref().map(expand_tilde);
        let game_dir = exe_path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .filter(|p| p.is_dir())
            .unwrap_or_else(|| expand_tilde(&g.game_path));
        let compat_data_path = if g.saves_path.ends_with("/pfx") {
            expand_tilde(g.saves_path.trim_end_matches("/pfx"))
        } else {
            steam_root()
                .join("steamapps/compatdata")
                .join(g.appid.to_string())
        };
        let is_windows = exe_path
            .as_ref()
            .and_then(|p| p.extension().and_then(|e| e.to_str()))
            .map(|e| matches!(e.to_ascii_lowercase().as_str(), "exe" | "msi" | "bat"))
            .unwrap_or(!g.runtime.eq_ignore_ascii_case("Native Linux"));
        let runtime = if g.runtime.eq_ignore_ascii_case("Native Linux") && is_windows {
            self.available_runtimes
                .first()
                .cloned()
                .unwrap_or_else(|| g.runtime.clone())
        } else {
            g.runtime.clone()
        };
        self.patch_chainer = Some(PatchChainerState::new(
            g.appid,
            g.title,
            game_dir,
            compat_data_path,
            runtime,
            is_windows,
        ));
    }

    pub fn close_patch_chainer_modal(&mut self) {
        if self.patch_chainer.as_ref().is_some_and(|p| p.running) {
            self.toast("Patch chain is currently running — wait for the active step to exit".into());
            return;
        }
        self.patch_chainer = None;
    }

    pub fn patch_chainer_pick_files(&mut self) {
        let tx = self.exe_browse_tx.clone();
        let waker = self.worker_waker.clone();
        std::thread::spawn(move || {
            let files = pick_patch_files_dialog("Select Patch Files (.exe / .sh / .msi)");
            if !files.is_empty() {
                let _ = tx.send(ExeBrowseResult::PatchFiles(files));
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    pub fn patch_chainer_pick_folder(&mut self) {
        let tx = self.exe_browse_tx.clone();
        let waker = self.worker_waker.clone();
        std::thread::spawn(move || {
            if let Some(dir) = pick_patch_folder_dialog("Select Folder Containing Patches") {
                let _ = tx.send(ExeBrowseResult::PatchFolder(dir));
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    pub fn patch_chainer_pick_target_dir(&mut self) {
        let tx = self.exe_browse_tx.clone();
        let waker = self.worker_waker.clone();
        std::thread::spawn(move || {
            if let Some(dir) = pick_patch_folder_dialog("Select Target Game Directory") {
                let _ = tx.send(ExeBrowseResult::PatchTargetDir(dir));
                if let Ok(guard) = waker.lock() {
                    if let Some(w) = guard.as_ref() {
                        w();
                    }
                }
            }
        });
    }

    pub fn patch_chainer_move_up(&mut self, idx: usize) {
        if let Some(ref mut p) = self.patch_chainer {
            p.move_up(idx);
        }
    }

    pub fn patch_chainer_move_down(&mut self, idx: usize) {
        if let Some(ref mut p) = self.patch_chainer {
            p.move_down(idx);
        }
    }

    pub fn patch_chainer_remove(&mut self, idx: usize) {
        if let Some(ref mut p) = self.patch_chainer {
            p.remove_at(idx);
        }
    }

    pub fn patch_chainer_auto_sort(&mut self) {
        if let Some(ref mut p) = self.patch_chainer {
            if !p.running {
                p.auto_sort_queue();
                p.push_log("Queue reset to Natural/SemVer + GOG from_X_to_Y order.".into());
            }
        }
    }

    pub fn patch_chainer_toggle_verify(&mut self) {
        if let Some(ref mut p) = self.patch_chainer {
            if !p.running {
                p.verify_integrity = !p.verify_integrity;
            }
        }
    }

    pub fn patch_chainer_toggle_snapshot(&mut self) {
        if let Some(ref mut p) = self.patch_chainer {
            if !p.running {
                p.create_snapshot = !p.create_snapshot;
            }
        }
    }

    pub fn patch_chainer_start(&mut self) {
        let Some(ref mut p) = self.patch_chainer else {
            return;
        };
        if p.running || p.queue.is_empty() {
            return;
        }
        if !self.games.iter().any(|g| g.appid == p.appid && g.is_non_steam) {
            self.toast("Refused: Patch Chainer is strictly for Non-Steam games".into());
            return;
        }
        if !p.game_dir.is_dir() {
            p.push_log(format!("Target dir missing: {}", p.game_dir.display()));
            return;
        }
        p.running = true;
        p.finished = false;
        p.halted_on_error = false;
        for q in &mut p.queue {
            q.status = PatchStepStatus::Pending;
            q.integrity = None;
        }
        let appid = p.appid;
        let game_dir = p.game_dir.clone();
        let compat_data_path = p.compat_data_path.clone();
        let runtime = p.runtime.clone();
        let patches: Vec<PathBuf> = p.queue.iter().map(|q| q.path.clone()).collect();
        let verify_integrity = p.verify_integrity;
        let create_snapshot = p.create_snapshot;
        let tx = self.patch_tx.clone();
        let waker = self.worker_waker.clone();
        std::thread::spawn(move || {
            run_patch_chain(
                appid,
                game_dir,
                compat_data_path,
                runtime,
                patches,
                verify_integrity,
                create_snapshot,
                |ev| {
                    let _ = tx.send(ev);
                    if let Ok(guard) = waker.lock() {
                        if let Some(w) = guard.as_ref() {
                            w();
                        }
                    }
                },
            );
        });
    }

    pub fn patch_chainer_rollback(&mut self) {
        let Some(ref mut p) = self.patch_chainer else {
            return;
        };
        if p.running {
            return;
        }
        let Some(rec) = p.active_snapshot.clone() else {
            return;
        };
        match rollback_snapshot(&rec) {
            Ok(()) => {
                p.active_snapshot = None;
                p.push_log("Rolled back game directory to pre-chain snapshot.".into());
                self.toast("Rollback complete — restored pre-chain snapshot".into());
            }
            Err(e) => {
                p.push_log(format!("Rollback failed: {e}"));
                self.toast(format!("Rollback failed: {e}"));
            }
        }
    }

    pub fn patch_chainer_delete_snapshot(&mut self) {
        let Some(ref mut p) = self.patch_chainer else {
            return;
        };
        if p.running {
            return;
        }
        let Some(rec) = p.active_snapshot.clone() else {
            return;
        };
        match delete_snapshot(&rec) {
            Ok(()) => {
                p.active_snapshot = None;
                p.push_log("Deleted backup snapshot.".into());
            }
            Err(e) => p.push_log(format!("Delete backup failed: {e}")),
        }
    }

    pub fn patch_chainer_save_baseline(&mut self) {
        let Some(ref mut p) = self.patch_chainer else {
            return;
        };
        if p.running {
            return;
        }
        match save_baseline_manifest(p.appid, &p.game_dir) {
            Ok(info) => {
                p.baseline_info = Some(info);
                p.push_log(format!("Saved post-boot baseline ({} files).", info.1));
                self.toast(format!("Saved baseline manifest ({} files)", info.1));
            }
            Err(e) => p.push_log(format!("Baseline capture failed: {e}")),
        }
    }

    pub fn trigger_steam_sign_in(&mut self) {
        let tx = self.login_done_tx.clone();
        let waker = self.waker.clone();
        launch_official_steam_login(move || {
            let _ = tx.send(());
            if let Some(w) = waker {
                w();
            }
        });
        self.account_modal_open = false;
        let msg = if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_none() {
            "Opened Steam login — fully quit Steam (Steam -> Exit in tray) when done"
        } else {
            "Opened official Steam login — Steam will close & free VRAM when done"
        };
        self.toast(msg.into());
    }

    pub fn toast(&mut self, msg: String) {
        self.status_toast = Some((msg, self.last_poll_t + 3.2));
    }

    pub fn total_installed_gb(&self) -> f32 {
        self.games
            .iter()
            .filter(|g| g.is_installed())
            .map(|g| g.storage_gb)
            .sum()
    }

    /// Frame tick driven by Rune's `poll` callback:
    /// 1. Ingests async Steam Web API telemetry & CDN artwork updates
    /// 2. Smoothly animates the 3-color Matugen Aurora background
    /// 3. Advances active downloads & game session timers
    pub fn tick(&mut self, t: f64) -> bool {
        let dt = if self.last_poll_t == 0.0 {
            0.016
        } else {
            (t - self.last_poll_t).clamp(0.0, 0.25)
        };
        self.last_poll_t = t;
        let mut changed = false;
        if self.mod_list_scroll_dirty.swap(false, Ordering::Relaxed) {
            changed = true;
        }
        while let Ok(res) = self.hydrate_rx.try_recv() {
            if self.apply_game_hydration(res) {
                changed = true;
            }
        }

        // 0. Drain off-thread decoded hero/logo art (drop stale rapid-scroll generations, cache in 6-slot LRU)
        // Guard on AppMode::Library so background library refreshes never clobber Store's shared banner surface.
        let selected_appid = self.games.get(self.selected_idx).map(|g| g.appid).unwrap_or(0);
        while let Ok(msg) = self.art_rx.try_recv() {
            if self.app_mode != AppMode::Library {
                continue;
            }
            let is_current = msg.seq == self.art_gen && msg.appid == selected_appid;
            if is_current {
                self.apply_decoded_art(msg.appid, &msg.data);
                changed = true;
            }
            self.insert_art_lru(msg.appid, msg.data);
        }

        // 0b. Drain off-thread decoded achievement emblems for active Tier 2 game (64-slot ring pool)
        if self.sync_achievement_emblem_window() {
            changed = true;
        }
        while let Ok(msg) = self.ach_rx.try_recv() {
            if self.tier == ViewTier::Tier2
                && msg.appid == selected_appid
                && self.ach_slot_appid == msg.appid
            {
                if let Some(g) = self.games.get_mut(self.selected_idx) {
                    for (slot, id, w, h, rgba) in msg.items {
                        if slot >= MAX_ACH_EMBLEM_SLOTS || self.ach_slot_ids[slot] != id {
                            continue;
                        }
                        while self.ach_emblem_pool.len() <= slot {
                            self.ach_emblem_pool.push(Pixels::new());
                        }
                        let px = &self.ach_emblem_pool[slot];
                        px.set(w, h, rgba);
                        self.ach_slot_loaded[slot] = true;
                        if let Some(a) = g.achievements.iter_mut().find(|a| a.id == id) {
                            a.emblem = Some(px.clone());
                        }
                    }
                    changed = true;
                }
            }
        }

        // 1. Drain live Steam Web API telemetry updates
        let mut need_async_art_reload = false;
        let mut need_async_emblems = false;
        while let Ok(upd) = self.api_rx.try_recv() {
            if let Some(g) = self.games.iter_mut().find(|g| g.appid == upd.appid) {
                if let Some(p) = upd.meta.live_players {
                    g.live_players = p;
                }
                if let Some(dev) = upd.meta.developer {
                    g.developer = Some(dev);
                }
                if let Some(yr) = upd.meta.release_year {
                    g.release_year = Some(yr);
                }
                if let Some(desc) = upd.meta.short_desc {
                    g.description = desc;
                }
                if let Some(h) = upd.meta.hltb_hours {
                    g.hltb_hours = Some(h);
                }
                if let Some(ws) = upd.meta.has_workshop {
                    g.workshop_supported = ws;
                }
                if let Some(ref dc) = upd.meta.deck_compat {
                    Self::apply_deck_compat_to_game(g, dc);
                }
                if matches!(g.engine_mode, EngineMode::ShimZeroMb) {
                    if let Some(reason) = store_meta_shim_block_reason(
                        upd.meta.drm_notice.as_deref(),
                        upd.meta.is_online_only,
                    ) {
                        g.engine_mode = EngineMode::SteamStubRequired { reason };
                    }
                }
                if !g.is_native_linux {
                    let install_p = if !g.game_path.is_empty() {
                        Some(std::path::Path::new(g.game_path.as_str()))
                    } else {
                        None
                    };
                    g.recommended_proton = recommend_best_proton(
                        g.is_native_linux,
                        upd.meta.deck_compat.as_ref(),
                        &upd.meta.protonfix_advisories,
                        install_p,
                        &self.available_runtimes,
                    );
                }
                if !upd.meta.workshop_items.is_empty() {
                    for wm in &upd.meta.workshop_items {
                        if let Some(m) = g.mods.iter_mut().find(|m| m.id == wm.id) {
                            apply_workshop_meta(m, wm);
                        }
                    }
                }
                if !upd.meta.workshop_discover.is_empty() {
                    for wm in &upd.meta.workshop_discover {
                        if !g.mods.iter().any(|m| m.id == wm.id) {
                            let mut item = WorkshopMod {
                                id: wm.id,
                                title: wm.title.clone(),
                                author: if wm.author.is_empty() {
                                    "Steam Workshop".into()
                                } else {
                                    wm.author.clone()
                                },
                                category: wm.category.clone(),
                                rating: if wm.subscriptions > 0 {
                                    format!("{} subs", format_players(wm.subscriptions))
                                } else {
                                    "Workshop".into()
                                },
                                summary: wm.description.clone(),
                                workshop_url: format!(
                                    "https://steamcommunity.com/sharedfiles/filedetails/?id={}",
                                    wm.id
                                ),
                                size_mb: ((wm.file_size_bytes / (1024 * 1024)) as u32).max(1),
                                subscribers: wm.subscriptions,
                                favorited: wm.favorited,
                                views: wm.views,
                                updated_ts: wm.time_updated,
                                updated_label: format_relative_timestamp(wm.time_updated),
                                installed: false,
                                enabled: false,
                            };
                            apply_workshop_meta(&mut item, wm);
                            g.mods.push(item);
                        }
                    }
                    g.mods.sort_by(|a, b| {
                        b.installed
                            .cmp(&a.installed)
                            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                    });
                }
                let is_selected = upd.appid == selected_appid;
                let mut ach_touched = false;
                if !upd.meta.api_achievements.is_empty() {
                    ach_touched = true;
                    if g.achievements.is_empty() {
                        g.achievements = upd
                            .meta
                            .api_achievements
                            .into_iter()
                            .enumerate()
                            .map(|(i, r)| Achievement {
                                id: (i + 1) as u32,
                                internal_name: r.internal_name,
                                title: r.title,
                                desc: r.desc,
                                unlocked: r.unlocked,
                                rarity_pct: r.rarity_pct,
                                icon_hash: r.icon_hash,
                                icon_gray_hash: r.icon_gray_hash,
                                emblem: None,
                            })
                            .collect();
                    } else {
                        for r in &upd.meta.api_achievements {
                            if let Some(a) = g
                                .achievements
                                .iter_mut()
                                .find(|a| a.internal_name.eq_ignore_ascii_case(&r.internal_name))
                            {
                                a.unlocked = r.unlocked;
                                a.emblem = None;
                            }
                        }
                    }
                }
                if !upd.meta.global_rarities.is_empty() {
                    ach_touched = true;
                    for (name, pct) in &upd.meta.global_rarities {
                        if let Some(a) = g
                            .achievements
                            .iter_mut()
                            .find(|a| a.internal_name.eq_ignore_ascii_case(name))
                        {
                            a.rarity_pct = *pct;
                            a.emblem = None;
                        }
                    }
                    g.achievements
                        .sort_by(|a, b| a.rarity_pct.total_cmp(&b.rarity_pct));
                }
                if is_selected && ach_touched {
                    self.ach_slot_loaded = [false; MAX_ACH_EMBLEM_SLOTS];
                    self.ach_slot_ids = [0; MAX_ACH_EMBLEM_SLOTS];
                }
                if is_selected && upd.meta.art_updated {
                    need_async_art_reload = true;
                }
                if is_selected && self.tier == ViewTier::Tier2 && ach_touched {
                    need_async_emblems = true;
                }
                changed = true;
            }
        }
        if need_async_art_reload && self.app_mode == AppMode::Library {
            self.request_art_async(self.selected_idx, true);
        }
        if need_async_emblems {
            self.request_achievement_emblems_async(self.selected_idx);
        }

        // 1b. Drain Steam login auto-close notification -> refresh accounts immediately
        while self.login_done_rx.try_recv().is_ok() {
            let saved_primary = self
                .active_account()
                .map(|a| a.steamid64)
                .or_else(load_primary_steamid64);
            self.accounts = load_steam_accounts();
            self.active_account_idx = saved_primary
                .and_then(|sid| self.accounts.iter().position(|a| a.steamid64 == sid))
                .unwrap_or(0);
            if saved_primary.is_none() {
                if let Some(first) = self.accounts.get(self.active_account_idx) {
                    save_primary_steamid64(first.steamid64);
                }
            }
            self.reload_library_for_active_account(true);
            self.status_toast = Some((
                format!(
                    "Steam accounts synced ({} linked) — closed Steam & reclaimed VRAM",
                    self.accounts.len()
                ),
                t + 4.5,
            ));
            changed = true;
        }

        // 1b2. Drain dynamically discovered launch quirks for the active Guided Launch Wizard
        while let Ok((appid, quirks)) = self.quirks_rx.try_recv() {
            if self.launch_wizard.as_ref().is_some_and(|w| w.appid == appid) {
                self.hydrate_launch_wizard_sync(quirks);
                changed = true;
            }
        }

        // 1b2b. Drain GE-Proton release check, live progress & in-place upgrade completions
        while let Ok(msg) = self.proton_update_rx.try_recv() {
            match msg {
                ProtonUpdateMsg::LatestChecked(rel) => {
                    if rel.is_none() && self.proton_status_msg.as_ref().is_some_and(|(m, _)| m.contains("Checking GitHub")) {
                        self.proton_status_msg = Some((
                            "✗ Could not reach GitHub Releases API for GE-Proton".into(),
                            true,
                        ));
                    } else if let Some(ref r) = rel {
                        if self.proton_status_msg.as_ref().is_some_and(|(m, _)| m.contains("Checking GitHub")) {
                            if is_proton_runtime_installed(&r.tag, &self.available_runtimes) {
                                self.proton_status_msg = Some((
                                    format!("✓ {} is already the latest GE-Proton release", r.tag),
                                    false,
                                ));
                            } else {
                                self.proton_status_msg = Some((
                                    format!("Latest GE-Proton available: {} — click Update to install", r.tag),
                                    false,
                                ));
                            }
                        }
                    }
                    self.latest_ge_proton = rel;
                    changed = true;
                }
                ProtonUpdateMsg::Progress(step) => {
                    self.proton_status_msg = Some((step, false));
                    changed = true;
                }
                ProtonUpdateMsg::Installed(res) => {
                    self.proton_update_busy = false;
                    match res {
                        Ok(outcome) => {
                            self.available_runtimes = discover_proton_runtimes();
                            // Migrate games & saved overrides from replaced GE-Proton builds onto the new version
                            let mut migrated_games = 0usize;
                            let mut overrides_changed = false;
                            if !outcome.replaced.is_empty() {
                                for g in &mut self.games {
                                    if outcome.replaced.iter().any(|old| g.runtime == *old) {
                                        g.runtime = outcome.installed_name.clone();
                                        migrated_games += 1;
                                    }
                                    if let Some(ref mut rec) = g.recommended_proton {
                                        if outcome.replaced.iter().any(|old| rec.preferred_runtime == *old) {
                                            rec.preferred_runtime = outcome.installed_name.clone();
                                        }
                                    }
                                }
                                for (appid, ov) in &mut self.overrides {
                                    if let Some(ref rt) = ov.runtime {
                                        if outcome.replaced.iter().any(|old| old == rt) {
                                            ov.runtime = Some(outcome.installed_name.clone());
                                            overrides_changed = true;
                                            let _ = write_steam_compat_tool(*appid, &outcome.installed_name);
                                        }
                                    }
                                }
                                if overrides_changed {
                                    save_user_overrides(&self.overrides);
                                }
                            }
                            let msg = if !outcome.replaced.is_empty() {
                                let from = outcome.replaced.join(", ");
                                if migrated_games > 0 {
                                    format!(
                                        "✓ Updated {from} → {} (old build removed, {migrated_games} game(s) migrated)",
                                        outcome.installed_name
                                    )
                                } else {
                                    format!(
                                        "✓ Updated {from} → {} (old build removed)",
                                        outcome.installed_name
                                    )
                                }
                            } else {
                                format!(
                                    "✓ Installed {} into compatibilitytools.d/",
                                    outcome.installed_name
                                )
                            };
                            self.proton_status_msg = Some((msg.clone(), false));
                            self.status_toast = Some((msg, t + 6.0));
                        }
                        Err(e) => {
                            let msg = format!("✗ GE-Proton update failed: {e}");
                            self.proton_status_msg = Some((msg.clone(), true));
                            self.status_toast = Some((msg, t + 6.5));
                        }
                    }
                    changed = true;
                }
            }
        }

        // 1b3. Drain Store network responses & debounced hover backdrop swaps
        if let Some((item, due_t)) = self.store.pending_backdrop.clone() {
            if t >= due_t {
                self.store.pending_backdrop = None;
                if self.app_mode == AppMode::Store && self.store.active_backdrop_appid != item.appid
                {
                    self.request_store_hero_async(&item);
                    changed = true;
                }
            }
        }
        while let Ok(msg) = self.store_net_rx.try_recv() {
            match msg {
                StoreNetMsg::Frontpage(fp) => {
                    self.hydrate_store_frontpage_sync(fp);
                }
                StoreNetMsg::Search { query, items } => {
                    if query == self.store.last_search_query {
                        self.store.search_results = items;
                        self.store.searching = false;
                        let clone = self.store.search_results.clone();
                        self.request_store_thumbs_async(&clone);
                    }
                }
                StoreNetMsg::Wishlist(res) => {
                    self.store.wishlist_items = res.items;
                    self.store.steam_wishlist_ids = res.steam_ids;
                    self.store.wishlist_steam_count = res.steam_count;
                    self.store.wishlist_private = res.profile_private;
                    self.store.wishlist_loading = false;
                    if self.store.view == StoreView::Wishlist {
                        let sorted = self.store_visible_wishlist_sorted();
                        let start = self.current_wishlist_window_start(sorted.len());
                        self.request_store_thumbs_window_async(&sorted, start);
                    }
                }
                StoreNetMsg::Dossier(extra) => {
                    let aid = extra.appid;
                    if let Some(pos) = self.store.dossier_cache.iter().position(|(id, _)| *id == aid) {
                        self.store.dossier_cache.remove(pos);
                    } else if self.store.dossier_cache.len() >= 8 {
                        self.store.dossier_cache.pop_front();
                    }
                    self.store.dossier_cache.push_back((aid, extra.clone()));

                    if self
                        .store
                        .dossier_item
                        .as_ref()
                        .is_some_and(|d| d.appid == aid)
                    {
                        let shots = extra.screenshots.clone();
                        self.store.dossier_extra = Some(extra);
                        self.store.dossier_loading = false;
                        self.request_store_dossier_media_async(aid, &shots);
                        if self.store.pending_trailer_play {
                            self.store_start_trailer();
                        }
                    }
                }
                StoreNetMsg::DossierPatch { appid, patch } => {
                    if let Some((_, cached)) = self
                        .store
                        .dossier_cache
                        .iter_mut()
                        .find(|(id, _)| *id == appid)
                    {
                        cached.apply_patch(patch.clone());
                    }
                    if self
                        .store
                        .dossier_item
                        .as_ref()
                        .is_some_and(|d| d.appid == appid)
                    {
                        if let Some(ref mut extra) = self.store.dossier_extra {
                            extra.apply_patch(patch);
                        }
                    }
                }
                StoreNetMsg::LibrarySync(stubs) => {
                    self.lib_sync_in_flight = false;
                    let added = self.merge_synced_owned_games(stubs);
                    if added > 0 {
                        self.toast(format!("Synced {added} new Steam title(s) into Library"));
                    }
                }
            }
            changed = true;
        }
        if self.sync_wishlist_thumb_window() {
            changed = true;
        }
        while let Ok(msg) = self.store_art_rx.try_recv() {
            if self.app_mode != AppMode::Store {
                continue;
            }
            match msg {
                StoreArtMsg::Hero {
                    seq,
                    appid,
                    banner_rgba,
                    logo_rgba,
                    palette,
                } => {
                    if self.store.palette_cache.len() >= 256 {
                        self.store.palette_cache.clear();
                    }
                    self.store.palette_cache.insert(appid, palette);
                    let is_spot = self
                        .store_visible_spotlights_refs()
                        .iter()
                        .any(|sp| sp.appid == appid);
                    if seq == self.store.hero_seq && appid == self.store.active_backdrop_appid {
                        self.active_banner.set(BANNER_W, BANNER_H, banner_rgba.clone());
                        self.store.loaded_backdrop_appid = appid;
                        if let Some(ref lrgba) = logo_rgba {
                            self.active_logo.set(LOGO_W, LOGO_H, lrgba.clone());
                            self.active_logo_visible = true;
                        } else {
                            self.active_logo_visible = false;
                        }
                        self.store.active_palette = palette;
                        self.aurora_target_colors = palette.aurora_rgb;
                        self.aurora_dirty = true;
                        changed = true;
                    }
                    if is_spot {
                        self.cache_store_spotlight_hero(appid, banner_rgba, logo_rgba, palette);
                    }
                }
                StoreArtMsg::HeroWarm {
                    appid,
                    banner_rgba,
                    logo_rgba,
                    palette,
                } => {
                    if self.store.palette_cache.len() >= 256 {
                        self.store.palette_cache.clear();
                    }
                    self.store.palette_cache.insert(appid, palette);
                    self.cache_store_spotlight_hero(appid, banner_rgba, logo_rgba, palette);
                }
                StoreArtMsg::Palette { appid, palette } => {
                    if self.store.palette_cache.len() >= 256 {
                        self.store.palette_cache.clear();
                    }
                    self.store.palette_cache.insert(appid, palette);
                    // Apply immediately if user is still hovering this row/plate
                    let still_hovered = self
                        .store
                        .hovered_deal_slot
                        .and_then(|s| self.store_visible_deals_page_refs().get(s).map(|i| i.appid))
                        .or_else(|| {
                            self.store
                                .hovered_pulse_idx
                                .and_then(|s| self.store_visible_pulse_refs().get(s).map(|i| i.appid))
                        })
                        == Some(appid);
                    if still_hovered {
                        self.store.active_palette = palette;
                        self.aurora_target_colors = palette.aurora_rgb;
                        self.aurora_dirty = true;
                        changed = true;
                    }
                }
                StoreArtMsg::Plate {
                    seq,
                    slot,
                    appid,
                    rgba,
                } => {
                    if seq == self.store.plate_seq
                        && slot < DEALS_PER_PAGE
                        && self.store.plate_appids[slot] == appid
                    {
                        if let Some(ref slots) = self.store.plate_slots {
                            slots[slot].set(PLATE_W, PLATE_H, rgba);
                        }
                        changed = true;
                    }
                }
                StoreArtMsg::Thumb {
                    slot,
                    appid,
                    rgba,
                } => {
                    if slot < MAX_THUMB_SLOTS && self.store.thumb_slot_appids[slot] == appid {
                        self.store.thumb_slot_loaded[slot] = true;
                        if let Some(ref slots) = self.store.thumb_slots {
                            slots[slot].set(THUMB_W, THUMB_H, rgba);
                        }
                        changed = true;
                    }
                }
                StoreArtMsg::Media {
                    seq,
                    slot,
                    appid,
                    rgba,
                } => {
                    if seq == self.store.media_seq
                        && slot < 4
                        && self
                            .store
                            .dossier_item
                            .as_ref()
                            .is_some_and(|d| d.appid == appid)
                    {
                        if let Some(ref slots) = self.store.media_slots {
                            slots[slot].set(MEDIA_W, MEDIA_H, rgba);
                        }
                        self.store.media_loaded[slot] = true;
                        changed = true;
                    }
                }
                StoreArtMsg::FullMedia {
                    seq,
                    appid,
                    idx,
                    w,
                    h,
                    rgba,
                } => {
                    if seq == self.store.full_media_seq
                        && self.store.active_media_idx == Some(idx)
                        && self
                            .store
                            .dossier_item
                            .as_ref()
                            .is_some_and(|d| d.appid == appid)
                    {
                        let pix = self.store.ensure_full_media_slot(appid);
                        pix.set(w, h, rgba);
                        self.store.full_media_loaded_idx = Some(idx);
                        changed = true;
                    }
                }
            }
        }

        // 1b2. Drain embedded libmpv trailer frame & status into reused fixed 1280x720 slot
        let mut video_failed_msg: Option<String> = None;
        if let Some(ref player) = self.store.video_player {
            if let Some(rgba) = player.take_latest_frame() {
                if let Some(ref slot) = self.store.video_slot {
                    slot.set(VIDEO_W, VIDEO_H, rgba);
                }
                changed = true;
            }
            let st = player.status();
            if st.failed.is_some() {
                video_failed_msg = st.failed.clone();
            }
            if st.has_frame != self.store.video_status.has_frame
                || st.paused != self.store.video_status.paused
                || st.muted != self.store.video_status.muted
                || (st.time_pos - self.store.video_status.time_pos).abs() >= 0.4
                || (st.duration - self.store.video_status.duration).abs() >= 0.5
            {
                self.store.video_status = st;
                changed = true;
            }
        }
        if let Some(err) = video_failed_msg {
            self.store_stop_trailer();
            self.toast(format!("Embedded trailer failed ({err})"));
            changed = true;
        }

        // 1c. Drain live active session process & VRAM telemetry probes
        while let Ok(probe) = self.session_rx.try_recv() {
            let mut ended: Option<(u32, String, f64, bool, bool)> = None;
            if let Some(sess) = &mut self.active_session {
                if sess.pid == probe.pid {
                    sess.probe_in_flight = false;
                    if probe.vram_mb > 0 {
                        sess.vram_mb = probe.vram_mb;
                    }
                    if !probe.alive && t >= sess.grace_until_t {
                        ended = Some((
                            sess.appid,
                            sess.title.clone(),
                            sess.elapsed_secs,
                            sess.ran_with_shim,
                            sess.switched_from_primary,
                        ));
                    }
                    changed = true;
                }
            }
            if let Some((appid, title, elapsed_secs, ran_with_shim, switched_from_primary)) = ended {
                self.active_session = None;
                let has_dls = !self.download_queue.is_empty();
                let restore_primary = if switched_from_primary {
                    self.active_account()
                        .map(|a| (a.account_name.clone(), a.steamid64))
                } else {
                    None
                };
                if !has_dls && self.workshop_sync_appid.is_none() && !cfg!(test) {
                    let cmd_gen = current_download_cmd_gen();
                    std::thread::spawn(move || {
                        if current_download_cmd_gen() == cmd_gen
                            && !is_workshop_sync_active()
                            && shutdown_steam_if_idle()
                        {
                            if let Some((acc_name, sid64)) = restore_primary {
                                if current_download_cmd_gen() == cmd_gen
                                    && !is_workshop_sync_active()
                                {
                                    let _ = switch_steam_autologin_on_disk(&acc_name, sid64);
                                }
                            }
                        }
                    });
                }

                // 0 MB Shim lifecycle closure: track local playtime, merge Goldberg achievements,
                // learn empirically whether 0 MB Shim succeeds or fails DRM/SteamAPI checks,
                // offer 1-click Cloud push, and auto-trigger 10-second crash autopsy if it died early!
                let mut shim_auto_blocked = false;
                let crash_tail = if elapsed_secs < 20.0 && !cfg!(test) {
                    read_game_crash_log_tail(appid, 25)
                } else {
                    None
                };

                if let Some(gidx) = self.games.iter().position(|g| g.appid == appid) {
                    if elapsed_secs >= 30.0 {
                        self.games[gidx].hours_played += (elapsed_secs / 3600.0) as f32;
                        self.games[gidx].last_played = "Today".into();
                    }
                    if ran_with_shim {
                        self.merge_goldberg_achievements_for_game(gidx);
                        if elapsed_secs >= 60.0 && !self.games[gidx].is_non_steam {
                            let entry = self.overrides.entry(appid).or_default();
                            if entry.shim_compat.as_deref() != Some("verified") {
                                entry.shim_compat = Some("verified".into());
                                save_user_overrides(&self.overrides);
                            }
                        } else if !self.games[gidx].is_non_steam
                            && matches!(self.games[gidx].engine_mode, EngineMode::ShimZeroMb)
                            && (elapsed_secs < 6.0
                                || (elapsed_secs < 15.0
                                    && crash_tail
                                        .as_deref()
                                        .is_some_and(log_indicates_shim_drm_failure)))
                        {
                            self.games[gidx].engine_mode = EngineMode::SteamStubRequired {
                                reason: "0 MB Shim failed at launch — auto-switched to Official Steam",
                            };
                            let entry = self.overrides.entry(appid).or_default();
                            entry.shim_compat = Some("blocked".into());
                            save_user_overrides(&self.overrides);
                            shim_auto_blocked = true;
                        }
                        if elapsed_secs >= 15.0
                            && matches!(self.games[gidx].cloud_status, CloudStatus::Synced)
                        {
                            self.shim_cloud_push_appid = Some((appid, title.clone()));
                        }
                    }
                }

                if let Some(tail) = crash_tail {
                    self.crash_autopsy = Some((appid, title.clone(), tail));
                }

                // Idea #26: auto-increment escalation rung if a game crashes/exits within ~15s
                let mut rung_bumped_msg: Option<String> = None;
                if elapsed_secs < 15.0 && !cfg!(test) {
                    let (old_r, new_r) = bump_launch_rung(appid);
                    if new_r != old_r {
                        self.last_auto_bumped_rung = Some((appid, old_r, new_r));
                        rung_bumped_msg = Some(format!(
                            "{title} exited in {:.0}s — auto-escalated display Rung {old_r} → {new_r}",
                            elapsed_secs.max(0.0)
                        ));
                    }
                }

                let toast_msg = if let Some(rb) = rung_bumped_msg {
                    rb
                } else if shim_auto_blocked {
                    format!("{title} failed under 0 MB Shim — default switched to Play (Steam)")
                } else {
                    format!("{title} exited — Steam closed & VRAM reclaimed")
                };
                self.status_toast = Some((toast_msg, t + 4.5));
                changed = true;
            }
        }

        // 1d. Drain non-blocking live Steam download telemetry (CDP DownloadOverview + .acf)
        while let Ok(dl) = self.dl_rx.try_recv() {
            if dl.appid == 0 {
                self.external_dl_probe_in_flight = false;
            } else if let Some(j) = self.download_queue.iter_mut().find(|j| j.appid == dl.appid) {
                j.probe_in_flight = false;
            }

            // Mirror active Steam downloads/auto-updates that Vapor didn't initiate (or promote
            // whichever queued job Steam is actively running right now) — EXCEPT when the user
            // explicitly requested a different front job, so Steam background updates cannot
            // hijack Vapor's queue order.
            if dl.active_appid != 0 && !dl.active_paused {
                let blocked_by_workshop_sync = self
                    .workshop_sync_appid
                    .is_some_and(|ws| ws != dl.active_appid);
                let front_user_locked = self
                    .download_queue
                    .front()
                    .is_some_and(|f| f.user_requested && f.appid != dl.active_appid);
                let already_front = self
                    .download_queue
                    .front()
                    .is_some_and(|f| f.appid == dl.active_appid);
                if !already_front && !front_user_locked && !blocked_by_workshop_sync {
                    if let Some(pos) = self
                        .download_queue
                        .iter()
                        .position(|j| j.appid == dl.active_appid)
                    {
                        if let Some(job) = self.download_queue.remove(pos) {
                            self.download_queue.push_front(job);
                        }
                    } else {
                        let (title, fallback_total_mb) = self
                            .games
                            .iter()
                            .find(|g| g.appid == dl.active_appid)
                            .map(|g| {
                                let mb = match g.install_state {
                                    InstallState::UpdateRequired { update_mb } => update_mb as f32,
                                    InstallState::Uninstalled { install_mb } => install_mb as f32,
                                    InstallState::Playable => 0.0,
                                };
                                (g.title.clone(), mb)
                            })
                            .unwrap_or_else(|| {
                                let name = read_manifest_name(dl.active_appid)
                                    .unwrap_or_else(|| format!("App {}", dl.active_appid));
                                (name, 0.0)
                            });
                        self.download_queue.push_front(DownloadJob {
                            appid: dl.active_appid,
                            title,
                            downloaded_mb: 0.0,
                            total_mb: fallback_total_mb,
                            speed_mb_s: 0.0,
                            disc_mb_s: 0.0,
                            pct_override: None,
                            eta_override_secs: None,
                            phase: "Updating…".into(),
                            is_install: dl.active_is_install,
                            is_verify: false,
                            is_move: false,
                            verify_saw_active: false,
                            verify_idle_polls: 0,
                            target_library: None,
                            owner_account: None,
                            is_alt_account: false,
                            dispatched: true,
                            dispatched_gen: 0,
                            prev_bytes: 0,
                            prev_poll_t: self.last_poll_t,
                            saw_active_bytes: false,
                            probe_in_flight: false,
                            user_requested: false,
                        });
                    }
                    changed = true;
                }
            }

            let mut completed = false;
            if let Some(front) = self.download_queue.front_mut() {
                if front.appid == dl.appid || (dl.appid == 0 && front.appid == dl.active_appid) {
                    front.probe_in_flight = false;
                    if !dl.phase.is_empty() {
                        front.phase = dl.phase.clone();
                    }

                    if dl.cdp_active_for_app {
                        front.saw_active_bytes = true;
                        if dl.bytes_total > 0 {
                            front.total_mb = (dl.bytes_total as f64 / 1_048_576.0) as f32;
                            front.downloaded_mb = (dl.bytes_in_progress as f64 / 1_048_576.0) as f32;
                        } else if dl.manifest.bytes_to_download > 0 {
                            front.total_mb = (dl.manifest.bytes_to_download as f64 / 1_048_576.0) as f32;
                            if let Some(pct) = dl.percent_complete {
                                front.downloaded_mb = front.total_mb * (pct / 100.0);
                            }
                        }
                        front.pct_override = dl.percent_complete;
                        front.eta_override_secs = dl.eta_secs;
                        front.speed_mb_s = (dl.net_bytes_per_sec as f64 / 1_048_576.0) as f32;
                        front.disc_mb_s = (dl.disc_bytes_per_sec as f64 / 1_048_576.0) as f32;
                        front.prev_bytes = dl.bytes_in_progress.max(dl.manifest.bytes_downloaded);
                    } else if dl.manifest.bytes_to_download > 0 {
                        front.total_mb = (dl.manifest.bytes_to_download as f64 / 1_048_576.0) as f32;
                        front.downloaded_mb = (dl.manifest.bytes_downloaded as f64 / 1_048_576.0) as f32;
                        if dl.manifest.bytes_downloaded > 0 {
                            front.saw_active_bytes = true;
                            if dl.manifest.bytes_downloaded > front.prev_bytes {
                                let delta_mb = (dl.manifest.bytes_downloaded - front.prev_bytes) as f64
                                    / 1_048_576.0;
                                front.speed_mb_s = (delta_mb as f32).max(0.2);
                            }
                            front.prev_bytes = dl.manifest.bytes_downloaded;
                        }
                    }

                    if front.is_verify {
                        if dl.cdp_active_for_app || (dl.manifest.state_flags & (1024 | 512 | 256)) != 0
                        {
                            front.verify_saw_active = true;
                            front.verify_idle_polls = 0;
                        } else if front.verify_saw_active && !self.downloads_paused {
                            front.verify_idle_polls = front.verify_idle_polls.saturating_add(1);
                            if front.verify_idle_polls >= 5 {
                                completed = true;
                            }
                        }
                    } else if !front.is_move {
                        if dl.cdp_active_for_app
                            || (dl.manifest.state_flags & (1024 | 512 | 256)) != 0
                            || self.downloads_paused
                        {
                            front.verify_idle_polls = 0;
                        } else if dl.manifest.installed_on_disk
                            && dl.manifest.state_flags == 4
                            && (front.saw_active_bytes || !front.is_install)
                            && dl.manifest.bytes_to_download <= dl.manifest.bytes_downloaded
                        {
                            front.verify_idle_polls = front.verify_idle_polls.saturating_add(1);
                            if should_complete_download_job(
                                self.downloads_paused,
                                front.is_verify,
                                front.is_move,
                                dl.cdp_active_for_app,
                                dl.manifest.installed_on_disk,
                                dl.manifest.state_flags,
                                front.saw_active_bytes,
                                front.is_install,
                                dl.manifest.bytes_to_download,
                                dl.manifest.bytes_downloaded,
                                front.verify_idle_polls,
                            ) {
                                completed = true;
                            }
                        } else {
                            front.verify_idle_polls = 0;
                        }
                    }
                    changed = true;
                }
            }
            if completed {
                let done = self.download_queue.pop_front().unwrap();
                self.rehydrate_installed_game(done.appid, done.total_mb);
                if let Some(next) = self.download_queue.front_mut() {
                    if self.workshop_sync_appid.is_none() {
                        match classify_front_dispatch(
                            self.downloads_paused,
                            next.dispatched,
                            next.is_move,
                            next.is_verify,
                        ) {
                            FrontDispatch::Verify => {
                                next.dispatched = true;
                                next.dispatched_gen = 0;
                                dispatch_verify_game_files(next.appid);
                            }
                            FrontDispatch::Download => {
                                next.dispatched = true;
                                let cmd_gen = next_download_cmd_gen();
                                next.dispatched_gen = cmd_gen;
                                dispatch_real_download_gen(
                                    next.appid,
                                    next.is_install,
                                    next.target_library.clone(),
                                    next.owner_account.clone(),
                                    cmd_gen,
                                );
                            }
                            FrontDispatch::Skip => {}
                        }
                    }
                } else if self.active_session.is_none() && self.workshop_sync_appid.is_none() {
                    let cmd_gen = next_download_cmd_gen();
                    let restore_primary = if done.is_alt_account {
                        self.active_account()
                            .map(|a| (a.account_name.clone(), a.steamid64))
                    } else {
                        None
                    };
                    std::thread::spawn(move || {
                        if shutdown_steam_if_idle() {
                            if let Some((acc, sid)) = restore_primary {
                                if current_download_cmd_gen() == cmd_gen {
                                    let _ = switch_steam_autologin_on_disk(&acc, sid);
                                }
                            }
                        }
                    });
                }
                let toast_msg = if done.is_verify {
                    let summary = parse_latest_verify_result(done.appid);
                    format!("{} — {summary}", done.title)
                } else {
                    format!("{} ready to play", done.title)
                };
                self.status_toast = Some((toast_msg, t + 3.5));
                changed = true;
            }
        }

        // 1d2. Drain live native Move Install Folder progress + completion
        while let Ok(prog) = self.move_prog_rx.try_recv() {
            if let Some(job) = self
                .download_queue
                .iter_mut()
                .find(|j| j.is_move && j.appid == prog.appid)
            {
                if prog.bytes_total > 0 {
                    job.total_mb = (prog.bytes_total as f64 / 1_048_576.0) as f32;
                    job.downloaded_mb = (prog.bytes_done as f64 / 1_048_576.0) as f32;
                    let pct = (prog.bytes_done as f64 / prog.bytes_total as f64 * 100.0) as f32;
                    job.pct_override = Some(pct.clamp(0.0, 100.0));
                }
                job.disc_mb_s = prog.speed_mb_s;
                job.phase = prog.phase.clone();
            }
            if let Some(res) = prog.done {
                if let Some(pos) = self
                    .download_queue
                    .iter()
                    .position(|j| j.is_move && j.appid == prog.appid)
                {
                    self.download_queue.remove(pos);
                }
                let title = self
                    .moving_appid
                    .take()
                    .map(|(_, t)| t)
                    .unwrap_or_else(|| format!("App {}", prog.appid));
                match res {
                    Ok(lib) => {
                        let mb = self
                            .games
                            .iter()
                            .find(|g| g.appid == prog.appid)
                            .map(|g| g.storage_gb * 1024.0)
                            .unwrap_or(0.0);
                        self.rehydrate_installed_game(prog.appid, mb);
                        self.status_toast = Some((
                            format!("Moved {title} → {}", lib.to_string_lossy()),
                            t + 4.5,
                        ));
                    }
                    Err(err) => {
                        self.status_toast =
                            Some((format!("Move failed for {title}: {err}"), t + 5.0));
                    }
                }
            }
            changed = true;
        }

        // 1d2b. Drain Steam Cloud sync completion (clears uploading spinner & refreshes diff)
        while let Ok((appid, res)) = self.cloud_sync_rx.try_recv() {
            if let Some(idx) = self.games.iter().position(|g| g.appid == appid) {
                let g = self.games[idx].clone();
                let uid = self.active_account().map(|a| a.account_id32);
                let install_path = expand_tilde(&g.game_path);
                let report = inspect_steam_cloud_and_saves(
                    g.appid,
                    uid,
                    &install_path,
                    &g.saves_path,
                    g.is_native_linux,
                );
                self.games[idx].cloud_status = CloudStatus::from_raw(&report.state);
                self.games[idx].cloud_detail = report.detail_note.clone();
                if let Some(ref mut prompt) = self.cloud_diff_prompt {
                    if prompt.appid == appid {
                        prompt.uploading = false;
                        prompt.diffs = inspect_cloud_file_diffs(
                            appid,
                            uid,
                            &install_path,
                            &g.saves_path,
                        );
                    }
                }
            }
            match res {
                Ok(msg) => self.status_toast = Some((msg, t + 3.5)),
                Err(err) => self.status_toast = Some((format!("Cloud sync failed: {err}"), t + 4.5)),
            }
            changed = true;
        }

        // 1d3. Drain out-of-band remote buildid update checks (no Steam client required)
        while let Ok(updates) = self.update_check_rx.try_recv() {
            let mut found = 0usize;
            for g in &mut self.games {
                if updates.contains_key(&g.appid) && matches!(g.install_state, InstallState::Playable)
                {
                    g.install_state = InstallState::UpdateRequired { update_mb: 0 };
                    found += 1;
                }
            }
            if found > 0 {
                self.status_toast = Some((
                    format!(
                        "{found} game update{} available",
                        if found == 1 { "" } else { "s" }
                    ),
                    t + 4.0,
                ));
                changed = true;
            }
        }

        // 1e. Drain async Linux prefix + shader bloat measurement for Tier 2
        while let Ok((appid, pmb, smb)) = self.bloat_rx.try_recv() {
            if self.tier == ViewTier::Tier2 && self.selected_game().appid == appid {
                self.active_prefix_mb = pmb;
                self.active_shader_mb = smb;
                changed = true;
            }
        }

        // 1f0. Drain async mod archive extraction preview (opens Interactive Mod Archive Installer modal)
        while let Ok(res) = self.mod_preview_rx.try_recv() {
            self.mod_install_busy = false;
            match res {
                Ok(preview) => {
                    if let Some(old) = self.mod_archive_modal.take() {
                        let _ = fs::remove_dir_all(&old.preview.tmp_dir);
                    }
                    let mod_name = TextEdit::new(&preview.default_mod_name);
                    let target_key = preview.suggested_target_key.clone();
                    self.mod_archive_modal = Some(ModArchiveModalState {
                        preview,
                        mod_name,
                        target_key,
                        custom_dir: TextEdit::new(""),
                        strip_folder: None,
                        file_filter: TextEdit::new(""),
                    });
                }
                Err(e) if !e.is_empty() => {
                    self.status_toast = Some((format!("Could not read archive: {e}"), t + 4.5));
                }
                Err(_) => {}
            }
            changed = true;
        }

        // 1f. Drain async staged mod archive install results
        while let Ok((appid, res)) = self.mod_install_rx.try_recv() {
            self.mod_install_busy = false;
            match res {
                Ok(out) => {
                    if let Some(g_idx) = self.games.iter().position(|g| g.appid == appid) {
                        if let Some((_, ip, layout)) = self.current_game_mod_layout(g_idx) {
                            if let Some(g) = self.games.get_mut(g_idx) {
                                g.mod_engine_hint = layout.engine_hint.clone();
                                g.mod_roots = layout.roots.clone();
                                g.local_mods = scan_game_local_mods(appid, &ip, &layout);
                            }
                        }
                    }
                    self.status_toast = Some((
                        format!(
                            "Installed '{}' ({} file{} → {})",
                            out.mod_name,
                            out.file_count,
                            if out.file_count == 1 { "" } else { "s" },
                            out.location_summary
                        ),
                        t + 4.5,
                    ));
                }
                Err(e) if !e.is_empty() => {
                    self.status_toast = Some((format!("Archive install failed: {e}"), t + 4.5));
                }
                Err(_) => {}
            }
            changed = true;
        }

        // 1g. Drain live headless Steam Workshop subscription sync events
        while let Ok(ev) = self.workshop_sync_rx.try_recv() {
            match ev {
                WorkshopSyncEvent::Progress {
                    appid,
                    label,
                    disk_changed,
                    manifest_progress,
                } => {
                    if self.workshop_sync_appid == Some(appid) {
                        self.workshop_sync_label = label;
                        self.workshop_sync_manifests = manifest_progress;
                    }
                    if disk_changed {
                        if let Some(g) = self.games.iter_mut().find(|g| g.appid == appid) {
                            let ws_dir = expand_tilde(&g.game_path)
                                .parent()
                                .and_then(|p| p.parent())
                                .map(|sa| sa.join("workshop/content").join(appid.to_string()));
                            if let Some(dir) = ws_dir {
                                let discover: Vec<WorkshopMod> =
                                    g.mods.iter().filter(|m| !m.installed).cloned().collect();
                                let mut scanned = scan_subscribed_workshop_items(appid, &dir);
                                let installed_ids: HashSet<u64> =
                                    scanned.iter().map(|m| m.id).collect();
                                for d in discover {
                                    if !installed_ids.contains(&d.id) {
                                        scanned.push(d);
                                    }
                                }
                                g.mods = scanned;
                            }
                        }
                    }
                    changed = true;
                }
                WorkshopSyncEvent::Done {
                    appid,
                    meta_items,
                    steam_reclaimed,
                    error,
                } => {
                    if self.workshop_sync_appid == Some(appid) {
                        self.workshop_sync_appid = None;
                        self.workshop_sync_label.clear();
                        self.workshop_sync_manifests = None;
                    }
                    let mut installed_count = 0usize;
                    if let Some(g) = self.games.iter_mut().find(|g| g.appid == appid) {
                        let ws_dir = expand_tilde(&g.game_path)
                            .parent()
                            .and_then(|p| p.parent())
                            .map(|sa| sa.join("workshop/content").join(appid.to_string()));
                        if let Some(dir) = ws_dir {
                            let discover: Vec<WorkshopMod> =
                                g.mods.iter().filter(|m| !m.installed).cloned().collect();
                            let mut scanned = scan_subscribed_workshop_items(appid, &dir);
                            for wm in &meta_items {
                                if let Some(m) = scanned.iter_mut().find(|m| m.id == wm.id) {
                                    apply_workshop_meta(m, wm);
                                }
                            }
                            installed_count = scanned.len();
                            let installed_ids: HashSet<u64> =
                                scanned.iter().map(|m| m.id).collect();
                            for d in discover {
                                if !installed_ids.contains(&d.id) {
                                    scanned.push(d);
                                }
                            }
                            g.mods = scanned;
                        }
                    }
                    let toast_msg = if let Some(err) = error {
                        err
                    } else {
                        format!(
                            "Workshop synced — {installed_count} mod(s){}",
                            if steam_reclaimed {
                                " · Steam closed (0 MB)"
                            } else {
                                ""
                            }
                        )
                    };
                    self.status_toast = Some((toast_msg, t + 4.5));
                    changed = true;
                }
            }
        }

        // 1g-bis. Drain Sequential Patch Chainer worker events
        let mut patch_toast: Option<String> = None;
        while let Ok(ev) = self.patch_rx.try_recv() {
            if let Some(ref mut p) = self.patch_chainer {
                match ev {
                    PatchWorkerEvent::SnapshotReady(rec) => {
                        p.active_snapshot = Some(rec);
                    }
                    PatchWorkerEvent::SnapshotFailed(err) => {
                        patch_toast = Some(format!("Snapshot failed: {err}"));
                    }
                    PatchWorkerEvent::StepIntegrity { idx, status } => {
                        if let Some(step) = p.queue.get_mut(idx) {
                            step.integrity = Some(status);
                        }
                    }
                    PatchWorkerEvent::StepStatus { idx, status } => {
                        if let Some(step) = p.queue.get_mut(idx) {
                            step.status = status;
                        }
                    }
                    PatchWorkerEvent::Log(line) => p.push_log(line),
                    PatchWorkerEvent::ChainFinished {
                        completed,
                        total,
                        halted_on_error,
                        had_no_change_warning,
                    } => {
                        p.running = false;
                        p.finished = true;
                        p.halted_on_error = halted_on_error;
                        patch_toast = Some(if halted_on_error {
                            format!("Patch chain halted ({completed}/{total} done)")
                        } else if had_no_change_warning {
                            format!("Patch chain finished ({completed}/{total}) — check 0-change warning")
                        } else {
                            format!("Patch chain complete ({completed}/{total} applied)")
                        });
                    }
                }
            }
            changed = true;
        }
        if let Some(msg) = patch_toast {
            self.toast(msg);
        }

        // 1h. Drain async native executable picker (Add Non-Steam Game OR Run EXE in Prefix)
        while let Ok(res) = self.exe_browse_rx.try_recv() {
            match res {
                ExeBrowseResult::ModArchiveCustomDir(dir) => {
                    if let Some(ref mut m) = self.mod_archive_modal {
                        m.custom_dir = TextEdit::new(dir.to_string_lossy().into_owned());
                        m.target_key = "__custom__".into();
                    }
                    changed = true;
                }
                ExeBrowseResult::PatchFiles(files) => {
                    if let Some(ref mut p) = self.patch_chainer {
                        p.add_paths(files);
                    }
                    changed = true;
                }
                ExeBrowseResult::PatchFolder(dir) => {
                    if let Some(ref mut p) = self.patch_chainer {
                        let found = collect_patches_in_dir(&dir);
                        if found.is_empty() {
                            p.push_log(format!(
                                "No .exe/.sh/.msi patch files found in {}",
                                dir.display()
                            ));
                        } else {
                            p.add_paths(found);
                        }
                    }
                    changed = true;
                }
                ExeBrowseResult::PatchTargetDir(dir) => {
                    if let Some(ref mut p) = self.patch_chainer {
                        if !p.running {
                            p.game_dir = dir;
                            p.push_log(format!("Target dir set to {}", p.game_dir.display()));
                        }
                    }
                    changed = true;
                }
                ExeBrowseResult::AddGameExe(path) => {
                    let s = path.to_string_lossy().into_owned();
                    self.add_game_exe = TextEdit::new(&s);
                    if self.add_game_title.text.trim().is_empty() {
                        // Derive a clean human title from filename (or parent folder if filename is generic like setup.exe)
                        let stem = path
                            .file_stem()
                            .and_then(|x| x.to_str())
                            .unwrap_or("Non-Steam Game");
                        let low = stem.to_ascii_lowercase();
                        let guessed = if matches!(
                            low.as_str(),
                            "setup" | "install" | "installer" | "launcher" | "start" | "game"
                        ) {
                            path.parent()
                                .and_then(|p| p.file_name())
                                .and_then(|n| n.to_str())
                                .unwrap_or(stem)
                        } else {
                            stem
                        };
                        self.add_game_title = TextEdit::new(&guessed.replace(['_', '.'], " "));
                    }
                    let is_linux = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| !matches!(e.to_ascii_lowercase().as_str(), "exe" | "msi" | "bat"))
                        .unwrap_or(false);
                    if is_linux {
                        if let Some(nidx) = self
                            .available_runtimes
                            .iter()
                            .position(|r| r.eq_ignore_ascii_case("Native Linux"))
                        {
                            self.add_game_runtime_idx = nidx;
                        }
                    }
                    changed = true;
                }
                ExeBrowseResult::RunInPrefix { appid, exe } => {
                    if let Some(g) = self.games.iter().find(|g| g.appid == appid) {
                        let start_dir = exe
                            .parent()
                            .map(PathBuf::from)
                            .unwrap_or_else(|| expand_tilde(&g.game_path));
                        let compat = expand_tilde(&g.saves_path)
                            .parent()
                            .map(|p| p.to_path_buf())
                            .unwrap_or_else(|| expand_tilde(&g.saves_path));
                        let rt = if g.runtime.eq_ignore_ascii_case("Native Linux") {
                            self.available_runtimes
                                .first()
                                .cloned()
                                .unwrap_or_else(|| g.runtime.clone())
                        } else {
                            g.runtime.clone()
                        };
                        let name = exe
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("exe")
                            .to_string();
                        match launch_non_steam_game(appid, &exe, &start_dir, &compat, &rt, "") {
                            Ok(_) => {
                                self.status_toast = Some((
                                    format!("Running '{name}' inside {}'s {rt} prefix", g.title),
                                    t + 4.5,
                                ));
                            }
                            Err(e) => {
                                self.status_toast =
                                    Some((format!("Run EXE in prefix failed: {e}"), t + 4.5));
                            }
                        }
                        changed = true;
                    }
                }
            }
        }

        // 2. Smooth 3-color Matugen Aurora interpolation (dt-independent) + steady 60 FPS wave drift
        let lerp_k = (1.0 - (-18.0 * dt as f32).exp()).clamp(0.06, 0.55);
        let mut colors_moving = false;
        for z in 0..3 {
            for c in 0..3 {
                let curr = self.aurora_colors[z][c];
                let tgt = self.aurora_target_colors[z][c];
                let diff = tgt - curr;
                if diff.abs() > 0.4 {
                    self.aurora_colors[z][c] = curr + diff * lerp_k;
                    colors_moving = true;
                } else if diff != 0.0 {
                    self.aurora_colors[z][c] = tgt;
                    self.aurora_dirty = true;
                }
            }
        }
        let drift_due = (t - self.last_aurora_t) >= 0.0155;
        if colors_moving || self.aurora_dirty || drift_due {
            self.last_aurora_t = t;
            self.aurora_phase = (t as f32) * 0.55;
            let gp = self.active_palette();
            update_aurora_surface(
                &self.aurora_colors,
                [
                    gp.bg_deep.r * 255.0,
                    gp.bg_deep.g * 255.0,
                    gp.bg_deep.b * 255.0,
                ],
                self.aurora_phase,
            );
            self.aurora_dirty = false;
            changed = true;
        }

        if let Some((_, until)) = &self.status_toast {
            if t >= *until {
                self.status_toast = None;
                changed = true;
            }
        }

        if !self.driver_pages_trimmed && t >= 1.5 && !cfg!(test) {
            self.driver_pages_trimmed = true;
            drop_cold_driver_pages();
            release_freed_heap_to_os();
        }
        if let Some(due) = self.driver_trim_at_t {
            if t >= due && !cfg!(test) {
                self.driver_trim_at_t = None;
                drop_cold_driver_pages();
                release_freed_heap_to_os();
            }
        }

        // Background non-blocking Steam GetOwnedGames check (~1.2s after launch & every 60s)
        // so newly bought Steam games populate automatically without manual restart.
        if !self.lib_sync_in_flight && t >= 1.2 && (t - self.last_lib_sync_t) >= 60.0 && !cfg!(test)
        {
            self.last_lib_sync_t = t;
            self.lib_sync_in_flight = true;
            let _ = self.net_io_tx.send(NetIoJob::LibrarySync {
                steamid64: self.active_account().map(|a| a.steamid64),
            });
        }

        if let Some(sess) = &mut self.active_session {
            if dt > 0.0 {
                sess.elapsed_secs += dt;
                changed = true;
            }
            // Dispatch non-blocking process + GPU VRAM probe every 2.0s via persistent probe worker
            if !sess.probe_in_flight && (t - sess.last_probe_t) >= 2.0 && !cfg!(test) {
                sess.last_probe_t = t;
                sess.probe_in_flight = true;
                let _ = self.probe_io_tx.send(ProbeIoJob::Session {
                    pid: sess.pid,
                    appid: sess.appid,
                    dir_name: sess.install_dir_name.clone(),
                    ran_with_shim: sess.ran_with_shim,
                    elapsed_secs: sess.elapsed_secs,
                });
            }
        }

        if !cfg!(test) {
            let aborted_gens = drain_aborted_dispatch_gens();
            if !aborted_gens.is_empty() {
                for job in &mut self.download_queue {
                    if job.dispatched
                        && job.dispatched_gen != 0
                        && aborted_gens.contains(&job.dispatched_gen)
                    {
                        job.dispatched = false;
                        job.dispatched_gen = 0;
                    }
                }
            }
            if let Some(front) = self.download_queue.front_mut() {
                match classify_front_dispatch(
                    self.downloads_paused,
                    front.dispatched,
                    front.is_move,
                    front.is_verify,
                ) {
                    FrontDispatch::Verify => {
                        front.dispatched = true;
                        front.dispatched_gen = 0;
                        dispatch_verify_game_files(front.appid);
                    }
                    FrontDispatch::Download => {
                        front.dispatched = true;
                        let cmd_gen = next_download_cmd_gen();
                        front.dispatched_gen = cmd_gen;
                        dispatch_real_download_gen(
                            front.appid,
                            front.is_install,
                            front.target_library.clone(),
                            front.owner_account.clone(),
                            cmd_gen,
                        );
                    }
                    FrontDispatch::Skip => {}
                }
                if !self.downloads_paused
                    && !front.is_move
                    && !front.probe_in_flight
                    && (t - front.prev_poll_t) >= 1.0
                {
                    front.prev_poll_t = t;
                    front.probe_in_flight = true;
                    let _ = self.probe_io_tx.send(ProbeIoJob::Download { appid: front.appid });
                }
            } else if !self.external_dl_probe_in_flight && (t - self.last_external_dl_poll_t) >= 4.0
            {
                self.last_external_dl_poll_t = t;
                self.external_dl_probe_in_flight = true;
                let _ = self.probe_io_tx.send(ProbeIoJob::Download { appid: 0 });
            }
        }

        changed
    }
}

pub fn expand_tilde(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        home_dir().join(rest)
    } else {
        PathBuf::from(path)
    }
}

pub fn format_players(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f32 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{},{:03}", n / 1_000, n % 1_000)
    } else if n == 0 {
        "—".to_string()
    } else {
        n.to_string()
    }
}

pub fn format_eta(secs: u32) -> String {
    if secs >= 3600 {
        format!("{}h {:02}m", secs / 3600, (secs % 3600) / 60)
    } else if secs >= 60 {
        format!("{}m {:02}s", secs / 60, secs % 60)
    } else {
        format!("{}s", secs)
    }
}

/// Build the user's FULL Unified Steam library across Primary + all linked alt accounts:
/// - Installed games resolve ownership via Primary ownership precedence, falling back to
///   `appmanifest_*.acf` `LastOwner` and linked alt catalogs/localconfigs.
/// - Uninstalled games merge Primary's catalog first, then every linked alt's catalog (tagging alt-only games).
fn build_real_library(
    accounts: &[SteamAccount],
    primary_idx: usize,
    overrides: &HashMap<u32, UserGameOverride>,
    custom_mod_roots: &HashMap<u32, Vec<(String, String)>>,
    available_runtimes: &[String],
    owned_package_appids: &HashSet<u32>,
    binary_inspect_cache: &HashMap<u32, CachedBinaryInspection>,
    force_owned_refresh: bool,
    prof_boot: bool,
) -> (Vec<GameEntry>, HashMap<u32, HydrateJobSpec>) {
    if cfg!(test) {
        return (Vec::new(), HashMap::new());
    }
    let t_mf = std::time::Instant::now();
    let manifests = scan_installed_manifests();
    if prof_boot {
        eprintln!(
            "[vapor-boot] manifests={} ({}ms)",
            manifests.len(),
            t_mf.elapsed().as_millis()
        );
    }
    let primary_acc = accounts.get(primary_idx).or_else(|| accounts.first());
    let primary_sid64 = primary_acc.map(|a| a.steamid64);

    // Load per-account localconfigs & owned catalogs across ALL linked accounts
    let t_acc = std::time::Instant::now();
    let mut per_acc_configs: HashMap<u64, HashMap<u32, crate::steam::LocalAppConfig>> =
        HashMap::new();
    let mut per_acc_catalogs: Vec<(SteamAccount, Vec<OwnedGameStub>)> = Vec::new();
    let mut per_acc_owned_ids: HashMap<u64, HashSet<u32>> = HashMap::new();

    if accounts.is_empty() {
        let fallback_cat = load_owned_games_catalog_ext(None, force_owned_refresh);
        if manifests.is_empty() && fallback_cat.is_empty() {
            return (Vec::new(), HashMap::new());
        }
    } else {
        // Order: Primary first, then every linked alt
        let mut ordered: Vec<&SteamAccount> = Vec::with_capacity(accounts.len());
        if let Some(p) = primary_acc {
            ordered.push(p);
        }
        for acc in accounts {
            if Some(acc.steamid64) != primary_sid64 {
                ordered.push(acc);
            }
        }
        for acc in ordered {
            let is_primary = Some(acc.steamid64) == primary_sid64;
            let cfgs = load_local_app_configs(Some(acc.account_id32));
            let cat = load_owned_games_for_account(acc.steamid64, is_primary, force_owned_refresh);
            let mut owned_set: HashSet<u32> = cat.iter().map(|g| g.appid).collect();
            for (&aid, cfg) in &cfgs {
                // Only count per-user `localconfig.vdf` playtime (not global `config.vdf` CompatToolMapping!)
                if cfg.playtime_mins > 0 {
                    owned_set.insert(aid);
                }
            }
            // Only fall back to shared `appcache/packageinfo.vdf` when an account has no dedicated
            // per-account catalog yet (otherwise shared packageinfo bleeds alt appids onto Primary).
            if acc.most_recent && cat.is_empty() {
                for &aid in owned_package_appids {
                    owned_set.insert(aid);
                }
            }
            per_acc_configs.insert(acc.steamid64, cfgs);
            per_acc_owned_ids.insert(acc.steamid64, owned_set);
            per_acc_catalogs.push((acc.clone(), cat));
        }
    }
    if prof_boot {
        eprintln!("[vapor-boot] accounts_cfgs={}ms", t_acc.elapsed().as_millis());
    }

    let total_catalog_len: usize = per_acc_catalogs.iter().map(|(_, c)| c.len()).sum();
    if manifests.is_empty() && total_catalog_len == 0 {
        return (Vec::new(), HashMap::new());
    }

    let primary_configs = primary_sid64
        .and_then(|sid| per_acc_configs.get(&sid))
        .cloned()
        .unwrap_or_else(|| load_local_app_configs(primary_acc.map(|a| a.account_id32)));
    let default_proton = available_runtimes
        .first()
        .cloned()
        .unwrap_or_else(|| "Steam Default".to_string());

    let mut installed_ids: HashSet<u32> = manifests.iter().map(|mf| mf.appid).collect();
    let mut entries = Vec::with_capacity(manifests.len() + total_catalog_len);
    let mut hydrate_specs: HashMap<u32, HydrateJobSpec> = HashMap::with_capacity(manifests.len());
    let shared_pkg_appids = Arc::new(owned_package_appids.clone());
    let awacy_mtime = awacy_cache_mtime_secs();

    // 1. Installed games (Phase A fast path: manifests + cached binary inspect only;
    //    heavy mods/workshop/achievements/cloud/DLC hydrate eagerly on background worker post-Frame-1)
    let t_inst = std::time::Instant::now();
    for (idx, mf) in manifests.into_iter().enumerate() {
        let (entry, spec) = build_installed_game_entry(
            idx,
            mf,
            accounts,
            primary_acc,
            primary_sid64,
            &per_acc_configs,
            &per_acc_owned_ids,
            &primary_configs,
            overrides,
            custom_mod_roots,
            binary_inspect_cache,
            awacy_mtime,
            Arc::clone(&shared_pkg_appids),
            &default_proton,
        );
        hydrate_specs.insert(entry.appid, spec);
        entries.push(entry);
    }
    if prof_boot {
        eprintln!(
            "[vapor-boot] installed_entries={}ms",
            t_inst.elapsed().as_millis()
        );
    }

    // 1b. Non-Steam Games (imported from Steam's `shortcuts.vdf` + custom entries in `non_steam.tsv`)
    let t_ns = std::time::Instant::now();
    let mut non_steam_list = load_custom_non_steam_games();
    let mut seen_non_steam: HashSet<u32> = non_steam_list.iter().map(|g| g.id).collect();
    for sc in load_steam_shortcuts_vdf(primary_acc.map(|a| a.account_id32)) {
        if seen_non_steam.insert(sc.id) {
            non_steam_list.push(sc);
        }
    }
    for (ns_idx, mut ns) in non_steam_list.into_iter().enumerate() {
        if installed_ids.contains(&ns.id) {
            continue;
        }
        installed_ids.insert(ns.id);
        // Apply Steam's saved CompatToolMapping for imported shortcuts if runtime wasn't set explicitly
        if ns.runtime.is_empty() {
            if let Some(ct) = primary_configs
                .get(&ns.id)
                .and_then(|c| c.compat_tool.clone())
            {
                ns.runtime = ct;
            }
        }
        let seed = (entries.len() + ns_idx + 1) as u32;
        let (entry, spec) = build_non_steam_game_entry(
            ns,
            overrides,
            custom_mod_roots,
            &default_proton,
            seed,
            Arc::clone(&shared_pkg_appids),
        );
        hydrate_specs.insert(entry.appid, spec);
        entries.push(entry);
    }
    if prof_boot {
        eprintln!("[vapor-boot] non_steam={}ms", t_ns.elapsed().as_millis());
    }

    // 2. Uninstalled owned Steam games across Primary + all linked alts (Primary takes precedence)
    let t_un = std::time::Instant::now();
    let mut seen_uninstalled = installed_ids;
    for (acc, cat) in per_acc_catalogs {
        let is_alt = primary_sid64.is_some_and(|psid| acc.steamid64 != psid);
        let cfgs = per_acc_configs.get(&acc.steamid64).unwrap_or(&primary_configs);
        for (u_idx, owned) in cat.into_iter().enumerate() {
            if !seen_uninstalled.insert(owned.appid) {
                continue;
            }
            let seed = (entries.len() + u_idx + 1) as u32;
            entries.push(build_uninstalled_game_entry(
                owned,
                cfgs,
                overrides,
                &default_proton,
                seed,
                Some(&acc),
                is_alt,
            ));
        }
    }
    if prof_boot {
        eprintln!("[vapor-boot] uninstalled={}ms", t_un.elapsed().as_millis());
    }

    (entries, hydrate_specs)
}

fn build_uninstalled_game_entry(
    owned: OwnedGameStub,
    app_configs: &HashMap<u32, crate::steam::LocalAppConfig>,
    overrides: &HashMap<u32, UserGameOverride>,
    default_proton: &str,
    seed: u32,
    owner: Option<&SteamAccount>,
    is_alt_owned: bool,
) -> GameEntry {
    let appid = owned.appid;
    let cfg = app_configs.get(&appid);
    let ov = overrides.get(&appid);
    let mins = cfg
        .map(|c| c.playtime_mins)
        .filter(|&m| m > 0)
        .unwrap_or(owned.playtime_mins);
    let hours_played = mins as f32 / 60.0;

    let runtime = ov
        .and_then(|o| o.runtime.clone())
        .or_else(|| cfg.and_then(|c| c.compat_tool.clone()))
        .unwrap_or_else(|| default_proton.to_string());
    let launch_options = ov
        .and_then(|o| o.launch_options.clone())
        .or_else(|| cfg.map(|c| c.launch_options.clone()))
        .unwrap_or_default();

    let palette = make_fallback_palette(default_seed_colors(seed));

    GameEntry {
        appid,
        title: owned.name,
        developer: None,
        release_year: None,
        is_native_linux: false,
        install_state: InstallState::Uninstalled { install_mb: 0 },
        storage_gb: 0.0,
        last_played: "Not installed".into(),
        hours_played,
        cloud_status: CloudStatus::LocalOnly,
        cloud_detail: "Not installed locally".into(),
        runtime,
        engine_mode: EngineMode::ShimZeroMb,
        launch_toggles: parse_launch_tokens(&launch_options),
        launch_options,
        install_dir_name: String::new(),
        game_path: "Not installed locally".into(),
        saves_path: format!("~/.local/share/Steam/steamapps/compatdata/{appid}/pfx"),
        mods_dir: format!("~/.local/share/vapor/mods/{appid}"),
        mod_engine_hint: None,
        mod_roots: Vec::new(),
        description: "Owned in your Steam library (not currently installed on disk). Select to sync live store synopsis and artwork.".into(),
        live_players: 0,
        hltb_hours: None,
        achievements: Vec::new(),
        workshop_supported: false,
        mods: Vec::new(),
        local_mods: Vec::new(),
        dlcs: Vec::new(),
        owner_steamid64: owner.map(|a| a.steamid64),
        owner_persona: owner.map(|a| a.persona_name.clone()),
        is_alt_owned,
        is_non_steam: false,
        non_steam_exe: None,
        from_steam_shortcuts: false,
        recommended_proton: None,
        details_hydrated: false,
        palette,
    }
}

fn build_non_steam_game_entry(
    ns: NonSteamGame,
    overrides: &HashMap<u32, UserGameOverride>,
    custom_mod_roots: &HashMap<u32, Vec<(String, String)>>,
    default_proton: &str,
    seed: u32,
    owned_package_appids: Arc<HashSet<u32>>,
) -> (GameEntry, HydrateJobSpec) {
    let appid = ns.id;
    let ov = overrides.get(&appid);
    let is_exe = ns
        .exe_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| matches!(e.to_ascii_lowercase().as_str(), "exe" | "msi" | "bat"))
        .unwrap_or(false);
    let has_explicit_runtime = ov.and_then(|o| o.runtime.as_deref()).is_some() || !ns.runtime.is_empty();
    let runtime = ov
        .and_then(|o| o.runtime.clone())
        .or_else(|| (!ns.runtime.is_empty()).then(|| ns.runtime.clone()))
        .unwrap_or_else(|| {
            if is_exe {
                default_proton.to_string()
            } else {
                "Native Linux".to_string()
            }
        });
    let is_native = runtime.eq_ignore_ascii_case("Native Linux");
    let launch_options = ov
        .and_then(|o| o.launch_options.clone())
        .unwrap_or_else(|| ns.launch_options.clone());
    let game_dir = if ns.start_dir.is_dir() {
        ns.start_dir.clone()
    } else {
        ns.exe_path
            .parent()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    };
    let custom_dirs = custom_mod_roots
        .get(&appid)
        .cloned()
        .unwrap_or_default();
    let mods_dir = ov
        .and_then(|o| o.mods_dir.clone())
        .unwrap_or_else(|| game_dir.join("mods").to_string_lossy().into_owned());
    let saves_path = format!("{}/pfx", ns.compat_data_path.to_string_lossy());
    let install_dir_name = game_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&ns.title)
        .to_string();
    let last_played = if ns.last_played > 0 {
        format_relative_timestamp(ns.last_played)
    } else {
        "Never".into()
    };
    let palette = make_fallback_palette(default_seed_colors(seed));
    let spec = HydrateJobSpec {
        appid,
        title: ns.title.clone(),
        install_path: game_dir.clone(),
        library_root: PathBuf::new(),
        saves_path: saves_path.clone(),
        build_id: 0,
        dir_mtime: 0,
        awacy_mtime: 0,
        owner_uid32: None,
        is_non_steam: true,
        is_native_hint: is_native,
        has_explicit_runtime,
        mods_dir_override: ov.and_then(|o| o.mods_dir.clone()),
        custom_dirs,
        cached_drm_notice: None,
        cached_is_online_only: false,
        shim_blocked: false,
        binary_cache_hit: true,
        owned_package_appids,
    };

    let entry = GameEntry {
        appid,
        title: ns.title,
        developer: Some(if ns.from_steam_shortcuts {
            "Steam Shortcut".into()
        } else {
            "Non-Steam".into()
        }),
        release_year: None,
        is_native_linux: is_native,
        install_state: InstallState::Playable,
        storage_gb: 0.0,
        last_played,
        hours_played: 0.0,
        cloud_status: CloudStatus::LocalOnly,
        cloud_detail: format!("Prefix: {}", ns.compat_data_path.display()),
        runtime,
        engine_mode: EngineMode::ShimZeroMb,
        launch_toggles: parse_launch_tokens(&launch_options),
        launch_options,
        install_dir_name,
        game_path: game_dir.to_string_lossy().into_owned(),
        saves_path,
        mods_dir,
        mod_engine_hint: None,
        mod_roots: Vec::new(),
        description: format!(
            "Non-Steam executable launched directly via Proton/Native with 0 MB Steam overhead.\nTarget: {}",
            ns.exe_path.display()
        ),
        live_players: 0,
        hltb_hours: None,
        achievements: Vec::new(),
        workshop_supported: false,
        mods: Vec::new(),
        local_mods: Vec::new(),
        dlcs: Vec::new(),
        owner_steamid64: None,
        owner_persona: None,
        is_alt_owned: false,
        is_non_steam: true,
        non_steam_exe: Some(ns.exe_path.to_string_lossy().into_owned()),
        from_steam_shortcuts: ns.from_steam_shortcuts,
        recommended_proton: None,
        details_hydrated: false,
        palette,
    };
    (entry, spec)
}

fn fetch_cached_hltb_only(appid: u32) -> Option<f32> {
    let p = crate::steam::app_cache_dir()
        .join("hltb")
        .join(format!("{appid}.txt"));
    let raw = fs::read_to_string(p).ok()?;
    let h = raw.trim().parse::<f32>().ok()?;
    (h > 0.1).then_some(h)
}

fn build_installed_game_entry(
    idx: usize,
    mf: crate::steam::InstalledManifest,
    accounts: &[SteamAccount],
    primary_acc: Option<&SteamAccount>,
    primary_sid64: Option<u64>,
    per_acc_configs: &HashMap<u64, HashMap<u32, crate::steam::LocalAppConfig>>,
    per_acc_owned_ids: &HashMap<u64, HashSet<u32>>,
    primary_configs: &HashMap<u32, crate::steam::LocalAppConfig>,
    overrides: &HashMap<u32, UserGameOverride>,
    custom_mod_roots: &HashMap<u32, Vec<(String, String)>>,
    binary_inspect_cache: &HashMap<u32, CachedBinaryInspection>,
    awacy_mtime: u64,
    owned_package_appids: Arc<HashSet<u32>>,
    default_proton: &str,
) -> (GameEntry, HydrateJobSpec) {
    let appid = mf.appid;

    let owner_acc: Option<&SteamAccount> = if let Some(p_sid) = primary_sid64 {
        let primary_owns = per_acc_owned_ids
            .get(&p_sid)
            .map(|s| s.contains(&appid))
            .unwrap_or(false)
            || mf.last_owner_sid64 == Some(p_sid);
        if primary_owns {
            primary_acc
        } else if let Some(last_sid) = mf.last_owner_sid64 {
            accounts
                .iter()
                .find(|a| a.steamid64 == last_sid)
                .or(primary_acc)
        } else {
            accounts
                .iter()
                .find(|a| {
                    a.steamid64 != p_sid
                        && per_acc_owned_ids
                            .get(&a.steamid64)
                            .map(|s| s.contains(&appid))
                            .unwrap_or(false)
                })
                .or(primary_acc)
        }
    } else {
        None
    };
    let is_alt_owned = match (owner_acc, primary_sid64) {
        (Some(o), Some(p_sid)) => o.steamid64 != p_sid,
        _ => false,
    };
    let owner_uid32 = owner_acc.map(|a| a.account_id32);
    let cfg = owner_acc
        .and_then(|o| per_acc_configs.get(&o.steamid64))
        .and_then(|m| m.get(&appid))
        .or_else(|| primary_configs.get(&appid));
    let ov = overrides.get(&appid);

    let dir_mtime = path_mtime_secs(&mf.install_path);
    let cached_bin = binary_inspect_cache.get(&appid).filter(|c| {
        c.build_id == mf.build_id && c.dir_mtime == dir_mtime && c.awacy_mtime == awacy_mtime
    });
    let binary_cache_hit = cached_bin.is_some();
    let (is_native, steamstub_drm, anticheat) = if let Some(c) = cached_bin {
        (
            c.inspection.is_native,
            c.inspection.steamstub_drm,
            c.inspection.anticheat.clone(),
        )
    } else {
        (is_known_native_vac_appid(appid), None, None)
    };
    let cached = fetch_cached_meta_only(appid);
    let shim_blocked = ov.and_then(|o| o.shim_compat.as_deref()) == Some("blocked");
    let engine_mode = if shim_blocked {
        EngineMode::SteamStubRequired {
            reason: "0 MB Shim failed previously — using Official Steam",
        }
    } else if let Some(reason) = steamstub_drm {
        EngineMode::SteamStubRequired { reason }
    } else if let Some(reason) =
        store_meta_shim_block_reason(cached.drm_notice.as_deref(), cached.is_online_only)
    {
        EngineMode::SteamStubRequired { reason }
    } else if let Some(reason) = anticheat {
        EngineMode::AntiCheatOptionalOffline { reason }
    } else {
        EngineMode::ShimZeroMb
    };

    let has_explicit_runtime = ov.and_then(|o| o.runtime.as_deref()).is_some()
        || cfg.and_then(|c| c.compat_tool.as_deref()).is_some();
    let runtime = ov
        .and_then(|o| o.runtime.clone())
        .or_else(|| cfg.and_then(|c| c.compat_tool.clone()))
        .unwrap_or_else(|| {
            if is_native {
                "Native Linux".to_string()
            } else {
                default_proton.to_string()
            }
        });

    let launch_options = ov
        .and_then(|o| o.launch_options.clone())
        .or_else(|| cfg.map(|c| c.launch_options.clone()))
        .unwrap_or_default();

    let install_state = if manifest_needs_update(
        mf.state_flags,
        mf.bytes_to_download,
        mf.bytes_downloaded,
        mf.build_id,
        mf.target_build_id,
    ) {
        let rem_mb = if mf.bytes_to_download > mf.bytes_downloaded {
            ((mf.bytes_to_download.saturating_sub(mf.bytes_downloaded)) / (1024 * 1024))
                .max(1) as u32
        } else {
            0
        };
        InstallState::UpdateRequired { update_mb: rem_mb }
    } else {
        InstallState::Playable
    };

    let storage_gb = (mf.size_on_disk as f64 / 1_073_741_824.0) as f32;
    let hours_played = cfg.map(|c| c.playtime_mins as f32 / 60.0).unwrap_or(0.0);
    let last_played = format_relative_timestamp(mf.last_played);

    let game_path_str = mf.install_path.to_string_lossy().into_owned();
    let saves_path_str = if is_native {
        format!("~/.local/share/{}", mf.install_dir_name)
    } else {
        format!(
            "{}/steamapps/compatdata/{}/pfx",
            mf.library_root.to_string_lossy(),
            appid
        )
    };
    let mods_dir = ov
        .and_then(|o| o.mods_dir.clone())
        .unwrap_or_else(|| format!("{game_path_str}/mods"));
    let custom_dirs = custom_mod_roots
        .get(&appid)
        .cloned()
        .unwrap_or_default();
    let spec = HydrateJobSpec {
        appid,
        title: mf.name.clone(),
        install_path: mf.install_path,
        library_root: mf.library_root,
        saves_path: saves_path_str.clone(),
        build_id: mf.build_id,
        dir_mtime,
        awacy_mtime,
        owner_uid32,
        is_non_steam: false,
        is_native_hint: is_native,
        has_explicit_runtime,
        mods_dir_override: ov.and_then(|o| o.mods_dir.clone()),
        custom_dirs,
        cached_drm_notice: cached.drm_notice.clone(),
        cached_is_online_only: cached.is_online_only,
        shim_blocked,
        binary_cache_hit,
        owned_package_appids,
    };

    let seed = (idx as u32) + 1;
    let palette = make_fallback_palette(default_seed_colors(seed));

    let entry = GameEntry {
        appid,
        title: mf.name,
        developer: cached.developer,
        release_year: cached.release_year,
        is_native_linux: is_native,
        install_state,
        storage_gb,
        last_played,
        hours_played,
        cloud_status: CloudStatus::Synced,
        cloud_detail: "Checking Steam Cloud…".into(),
        runtime,
        engine_mode,
        launch_toggles: parse_launch_tokens(&launch_options),
        launch_options,
        install_dir_name: mf.install_dir_name,
        game_path: game_path_str,
        saves_path: saves_path_str,
        mods_dir,
        mod_engine_hint: None,
        mod_roots: Vec::new(),
        description: cached.short_desc.unwrap_or_else(|| {
            "Installed locally in Steam library. Synopsis, live players, and global achievement rarity sync automatically on selection.".into()
        }),
        live_players: cached.live_players.unwrap_or(0),
        hltb_hours: None,
        achievements: Vec::new(),
        workshop_supported: cached.has_workshop.unwrap_or(false),
        mods: Vec::new(),
        local_mods: Vec::new(),
        dlcs: Vec::new(),
        owner_steamid64: owner_acc.map(|a| a.steamid64),
        owner_persona: owner_acc.map(|a| a.persona_name.clone()),
        is_alt_owned,
        is_non_steam: false,
        non_steam_exe: None,
        from_steam_shortcuts: false,
        recommended_proton: None,
        details_hydrated: false,
        palette,
    };
    (entry, spec)
}

fn fetch_cached_meta_only(appid: u32) -> CachedStoreMeta {
    let (drm_notice, is_online_only) = read_cached_drm_meta(appid);
    let cache_file = crate::steam::app_cache_dir()
        .join("meta")
        .join(format!("{appid}.txt"));
    let Ok(cached) = fs::read_to_string(cache_file) else {
        return CachedStoreMeta {
            drm_notice,
            is_online_only,
            ..Default::default()
        };
    };
    let mut lines = cached.lines();
    let developer = lines.next().filter(|s| !s.is_empty()).map(String::from);
    let release_year = lines.next().and_then(|s| s.parse().ok());
    let has_workshop = lines.next().map(|s| s == "1");
    let desc: String = lines.collect::<Vec<_>>().join(" ");
    CachedStoreMeta {
        developer,
        release_year,
        short_desc: (!desc.is_empty()).then_some(desc),
        live_players: None,
        hltb_hours: None,
        has_workshop,
        deck_compat: None,
        global_rarities: Vec::new(),
        api_achievements: Vec::new(),
        workshop_items: Vec::new(),
        workshop_discover: Vec::new(),
        art_updated: false,
        drm_notice,
        is_online_only,
        protonfix_advisories: Vec::new(),
    }
}

fn apply_workshop_meta(m: &mut WorkshopMod, wm: &crate::steam::WorkshopItemMeta) {
    if !wm.title.is_empty() {
        m.title = wm.title.clone();
    }
    if !wm.author.is_empty() {
        m.author = wm.author.clone();
    }
    if !wm.category.is_empty() {
        m.category = wm.category.clone();
    }
    if !wm.description.is_empty() {
        m.summary = wm.description.clone();
    }
    if wm.file_size_bytes > 0 {
        m.size_mb = ((wm.file_size_bytes / (1024 * 1024)) as u32).max(1);
    }
    m.subscribers = wm.subscriptions;
    m.favorited = wm.favorited;
    m.views = wm.views;
    if wm.time_updated > 0 {
        m.updated_ts = wm.time_updated;
    }
    m.updated_label = format_relative_timestamp(wm.time_updated);
    if wm.subscriptions > 0 {
        m.rating = format!("{} subs", format_players(wm.subscriptions));
    }
}

fn scan_subscribed_workshop_items(appid: u32, ws_dir: &PathBuf) -> Vec<WorkshopMod> {
    let mut out = Vec::new();
    let cached_ws = load_cached_workshop_details(appid);

    let mut scan_dir = |dir: &PathBuf, enabled: bool| {
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let Some(id_str) = e.file_name().to_str().map(String::from) else {
                continue;
            };
            let Ok(wid) = id_str.parse::<u64>() else {
                continue;
            };
            let p = e.path();
            let dir_mtime = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let bytes = fs::read_dir(&p)
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .filter_map(|f| f.metadata().ok().map(|m| m.len()))
                .sum::<u64>();
            let size_mb = ((bytes / (1024 * 1024)) as u32).max(1);
            let mut item = WorkshopMod {
                id: wid,
                title: format!("Workshop Item #{wid}"),
                author: "Steam Workshop".into(),
                category: "Subscribed Add-on".into(),
                rating: "Syncing…".into(),
                summary: format!(
                    "Downloaded Steam Workshop package for AppID {appid} stored in workshop/content/{appid}/{wid}."
                ),
                workshop_url: format!("https://steamcommunity.com/sharedfiles/filedetails/?id={wid}"),
                size_mb,
                subscribers: 0,
                favorited: 0,
                views: 0,
                updated_ts: dir_mtime,
                updated_label: if dir_mtime > 0 {
                    format_relative_timestamp(dir_mtime)
                } else {
                    "—".into()
                },
                installed: true,
                enabled,
            };
            if let Some(wm) = cached_ws.get(&wid) {
                apply_workshop_meta(&mut item, wm);
            }
            out.push(item);
        }
    };

    scan_dir(ws_dir, true);
    scan_dir(&ws_dir.join(".disabled"), false);
    out.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    out
}

/// Single persistent background worker thread handling:
/// 1. High-priority latest-wins hero banner/logo decoding (zero skipped-game waste)
/// 2. Tier 2 achievement emblem decoding
/// 3. Neighbor (`±1`) hero prefetching into the 4-slot LRU
/// 4. Idle `hero_1280.jpg` fast thumbnail pre-warming for installed games
/// Always calls `release_freed_heap_to_os()` after decoding large PNGs so RSS stays lean.
fn spawn_single_art_worker(
    worker: Arc<(Mutex<ArtWorkerState>, Condvar)>,
    art_tx: Sender<DecodedArtMsg>,
    ach_tx: Sender<DecodedEmblemsMsg>,
    waker_slot: Arc<Mutex<Option<Waker>>>,
) {
    let wake_ui = move || {
        if let Ok(guard) = waker_slot.lock() {
            if let Some(w) = guard.as_ref() {
                w();
            }
        }
    };
    let _ = std::thread::Builder::new()
        .name("vapor-art".into())
        .spawn(move || {
            let mut last_latest_at = std::time::Instant::now() - std::time::Duration::from_secs(5);
            loop {
                enum Work {
                    Latest(ArtDecodeJob),
                    Emblems(EmblemDecodeJob),
                    Prefetch(ArtDecodeJob),
                    Warm(u32),
                }

                let next = {
                    let (lock, cv) = &*worker;
                    let mut st = match lock.lock() {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                    loop {
                        if let Some(job) = st.latest.take() {
                            last_latest_at = std::time::Instant::now();
                            break Work::Latest(job);
                        }
                        if let Some(job) = st.emblem_job.take() {
                            break Work::Emblems(job);
                        }
                        if let Some(job) = st.prefetch.pop_front() {
                            break Work::Prefetch(job);
                        }
                        if !st.warm_appids.is_empty()
                            && last_latest_at.elapsed() >= std::time::Duration::from_millis(1800)
                        {
                            if let Some(appid) = st.warm_appids.pop_front() {
                                break Work::Warm(appid);
                            }
                        } else if !st.warm_appids.is_empty() {
                            let Ok((g, _)) =
                                cv.wait_timeout(st, std::time::Duration::from_millis(450))
                            else {
                                return;
                            };
                            st = g;
                            continue;
                        }
                        st = match cv.wait(st) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                };

                match next {
                    Work::Latest(job) => {
                        let data = decode_game_art_raw(job.appid, job.fallback, job.seed);
                        let cache_copy = if data.needs_disk_cache {
                            Some(data.banner_rgba.clone())
                        } else {
                            None
                        };
                        let _ = art_tx.send(DecodedArtMsg {
                            appid: job.appid,
                            seq: job.seq,
                            data,
                        });
                        wake_ui();
                        if let Some(rgba) = cache_copy {
                            write_fast_hero_cache(job.appid, &rgba);
                            release_freed_heap_to_os();
                        }
                    }
                    Work::Emblems(job) => {
                        let items: Vec<(usize, u32, u32, u32, Vec<u8>)> = job
                            .pending
                            .into_iter()
                            .map(|(slot, id, name, ih, igh, rarity, unlocked)| {
                                let (w, h, rgba) = decode_achievement_emblem_raw(
                                    job.appid, id, &name, &ih, &igh, rarity, unlocked,
                                );
                                (slot, id, w, h, rgba)
                            })
                            .collect();
                        let _ = ach_tx.send(DecodedEmblemsMsg {
                            appid: job.appid,
                            items,
                        });
                        wake_ui();
                        release_freed_heap_to_os();
                    }
                    Work::Prefetch(job) => {
                        let data = decode_game_art_raw(job.appid, job.fallback, job.seed);
                        let cache_copy = if data.needs_disk_cache {
                            Some(data.banner_rgba.clone())
                        } else {
                            None
                        };
                        let _ = art_tx.send(DecodedArtMsg {
                            appid: job.appid,
                            seq: 0,
                            data,
                        });
                        if let Some(rgba) = cache_copy {
                            write_fast_hero_cache(job.appid, &rgba);
                            release_freed_heap_to_os();
                        }
                    }
                    Work::Warm(appid) => {
                        if warm_fast_hero_cache_if_needed(appid) {
                            release_freed_heap_to_os();
                        }
                    }
                }
            }
        });
}

fn default_seed_colors(seed: u32) -> [[u8; 3]; 3] {
    match seed % 6 {
        0 => [[16, 20, 28], [46, 68, 102], [96, 198, 250]],
        1 => [[22, 13, 15], [88, 30, 34], [244, 143, 86]],
        2 => [[16, 20, 16], [56, 66, 46], [238, 198, 92]],
        3 => [[11, 24, 28], [25, 86, 76], [88, 224, 152]],
        4 => [[18, 14, 28], [62, 28, 86], [204, 128, 255]],
        _ => [[24, 14, 18], [98, 32, 44], [248, 112, 96]],
    }
}

/// Fallback showcase library used in `cargo test` or on fresh machines without Steam installed.
fn build_fallback_library(available_runtimes: &[String]) -> Vec<GameEntry> {
    let default_proton = available_runtimes
        .first()
        .cloned()
        .unwrap_or_else(|| "Steam Default".to_string());
    let mk_ach = |id: u32, name: &str, title: &str, desc: &str, unlocked: bool, rarity_pct: f32| {
        Achievement {
            id,
            internal_name: name.into(),
            title: title.into(),
            desc: desc.into(),
            unlocked,
            rarity_pct,
            icon_hash: String::new(),
            icon_gray_hash: String::new(),
            emblem: None,
        }
    };

    let pal1 = make_fallback_palette([[22, 13, 15], [88, 30, 34], [244, 143, 86]]);
    let pal2 = make_fallback_palette([[16, 20, 16], [56, 66, 46], [238, 198, 92]]);
    let pal3 = make_fallback_palette([[11, 24, 28], [25, 86, 76], [88, 224, 152]]);

    vec![
        GameEntry {
            appid: 814380,
            title: "Sekiro: Shadows Die Twice".into(),
            developer: Some("FromSoftware".into()),
            release_year: Some(2019),
            is_native_linux: false,
            install_state: InstallState::Playable,
            storage_gb: 14.2,
            last_played: "Today".into(),
            hours_played: 84.6,
            cloud_status: CloudStatus::Synced,
            cloud_detail: "Synced (fallback test entry)".into(),
            runtime: default_proton.clone(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_toggles: parse_launch_tokens("gamemoderun mangohud %command%"),
            launch_options: "gamemoderun mangohud %command%".into(),
            install_dir_name: "Sekiro".into(),
            game_path: "~/Games/Sekiro".into(),
            saves_path: "~/.local/share/Steam/steamapps/compatdata/814380/pfx".into(),
            mods_dir: "~/Games/Sekiro/mods".into(),
            mod_engine_hint: Some("FromSoftware".into()),
            mod_roots: Vec::new(),
            description: "Carve your own clever path to vengeance in Sengoku-era Japan.".into(),
            live_players: 7842,
            hltb_hours: Some(30.0),
            achievements: vec![
                mk_ach(1, "ACH00", "Sekiro", "All achievements have been unlocked.", true, 8.4),
                mk_ach(2, "ACH01", "Master of the Prosthetic", "Upgraded all Prosthetic Tools to their pinnacle.", true, 19.7),
                mk_ach(3, "ACH02", "Sword Saint, Isshin Ashina", "Defeated Sword Saint Isshin Ashina.", true, 34.2),
                mk_ach(4, "ACH03", "Gyoubu Masataka Oniwa", "Defeated Gyoubu the Demon.", true, 61.2),
            ],
            workshop_supported: false,
            mods: Vec::new(),
            local_mods: vec![
                LocalModEntry {
                    id: 101,
                    name: "Sekiro_FPS_Unlock_Ultrawide".into(),
                    size_mb: 4,
                    enabled: true,
                    is_dir: true,
                    modified_ts: 1_760_000_000,
                    path: PathBuf::from("~/Games/Sekiro/mods/Sekiro_FPS_Unlock_Ultrawide"),
                    root_key: "mods".into(),
                    root_label: "Mods".into(),
                    rel_location: "mods".into(),
                    root_dir: PathBuf::from("~/Games/Sekiro/mods"),
                    staged_id: None,
                },
                LocalModEntry {
                    id: 102,
                    name: "Resurrection_Overhaul".into(),
                    size_mb: 148,
                    enabled: false,
                    is_dir: true,
                    modified_ts: 1_750_000_000,
                    path: PathBuf::from("~/Games/Sekiro/mods/.disabled/Resurrection_Overhaul"),
                    root_key: "mods".into(),
                    root_label: "Mods".into(),
                    rel_location: "mods".into(),
                    root_dir: PathBuf::from("~/Games/Sekiro/mods"),
                    staged_id: None,
                },
            ],
            dlcs: Vec::new(),
            owner_steamid64: None,
            owner_persona: None,
            is_alt_owned: false,
            is_non_steam: false,
            non_steam_exe: None,
            from_steam_shortcuts: false,
            recommended_proton: None,
            details_hydrated: true,
            palette: pal1,
        },
        GameEntry {
            appid: 1245620,
            title: "ELDEN RING".into(),
            developer: Some("FromSoftware".into()),
            release_year: Some(2022),
            is_native_linux: false,
            install_state: InstallState::UpdateRequired { update_mb: 1420 },
            storage_gb: 66.8,
            last_played: "3 days ago".into(),
            hours_played: 162.4,
            cloud_status: CloudStatus::Synced,
            cloud_detail: "Synced (fallback test entry)".into(),
            runtime: default_proton,
            engine_mode: EngineMode::AntiCheatOptionalOffline { reason: "Easy Anti-Cheat (EAC)".into() },
            launch_toggles: Vec::new(),
            launch_options: String::new(),
            install_dir_name: "ELDEN RING".into(),
            game_path: "~/Games/ELDEN RING".into(),
            saves_path: "~/.local/share/Steam/steamapps/compatdata/1245620/pfx".into(),
            mods_dir: "~/Games/ELDEN RING/mods".into(),
            mod_engine_hint: Some("FromSoftware".into()),
            mod_roots: Vec::new(),
            description: "Rise, Tarnished, and be guided by grace to brandish the power of the Elden Ring.".into(),
            live_players: 46910,
            hltb_hours: Some(60.0),
            achievements: vec![
                mk_ach(1, "ER01", "Elden Ring", "Obtained all achievements.", false, 9.2),
                mk_ach(2, "ER02", "Shardbearer Malenia", "Defeated Malenia, Blade of Miquella.", true, 34.9),
            ],
            workshop_supported: false,
            mods: Vec::new(),
            local_mods: Vec::new(),
            dlcs: Vec::new(),
            owner_steamid64: None,
            owner_persona: None,
            is_alt_owned: false,
            is_non_steam: false,
            non_steam_exe: None,
            from_steam_shortcuts: false,
            recommended_proton: None,
            details_hydrated: true,
            palette: pal2,
        },
        GameEntry {
            appid: 105600,
            title: "Terraria".into(),
            developer: Some("Re-Logic".into()),
            release_year: Some(2011),
            is_native_linux: true,
            install_state: InstallState::UpdateRequired { update_mb: 310 },
            storage_gb: 0.7,
            last_played: "2 weeks ago".into(),
            hours_played: 118.0,
            cloud_status: CloudStatus::Synced,
            cloud_detail: "Synced (fallback test entry)".into(),
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_toggles: Vec::new(),
            launch_options: String::new(),
            install_dir_name: "Terraria".into(),
            game_path: "~/Games/Terraria".into(),
            saves_path: "~/.local/share/Terraria".into(),
            mods_dir: "~/Games/Terraria/mods".into(),
            mod_engine_hint: None,
            mod_roots: Vec::new(),
            description: "Dig, fight, explore, build! The very world is at your fingertips.".into(),
            live_players: 31240,
            hltb_hours: Some(51.5),
            achievements: vec![
                mk_ach(1, "TR01", "Supreme Helper Minion!", "Completed 200 Angler quests.", false, 3.9),
            ],
            workshop_supported: true,
            mods: vec![
                WorkshopMod {
                    id: 2440766780,
                    title: "Calamity Texture Pack".into(),
                    author: "CalamityTeam".into(),
                    category: "Resource Pack".into(),
                    rating: "184,200 subs".into(),
                    summary: "High-contrast pixel art resprites for vanilla bosses, weapons, and biomes.".into(),
                    workshop_url: "https://steamcommunity.com/sharedfiles/filedetails/?id=2440766780".into(),
                    size_mb: 46,
                    subscribers: 184200,
                    favorited: 12400,
                    views: 642000,
                    updated_ts: 1_755_000_000,
                    updated_label: "2 months ago".into(),
                    installed: true,
                    enabled: true,
                },
            ],
            local_mods: Vec::new(),
            dlcs: Vec::new(),
            owner_steamid64: None,
            owner_persona: None,
            is_alt_owned: false,
            is_non_steam: false,
            non_steam_exe: None,
            from_steam_shortcuts: false,
            recommended_proton: None,
            details_hydrated: true,
            palette: pal3,
        },
    ]
}

fn compute_game_hydration(
    spec: &HydrateJobSpec,
    awacy_cache: &mut Option<HashMap<String, String>>,
    dlc_cache: &mut Option<crate::steam::AppInfoDlcCatalog>,
    bin_cache: &mut HashMap<u32, CachedBinaryInspection>,
    dirty_bin: &mut bool,
) -> GameHydrationResult {
    let mut binary_updated = false;
    let mut is_native_linux = spec.is_native_hint;
    let mut engine_mode = None;

    if !spec.is_non_steam && !spec.binary_cache_hit {
        let awacy_map = awacy_cache.get_or_insert_with(load_awacy_anticheat_map);
        let insp = inspect_install_binary_and_ac(
            spec.appid,
            &spec.title,
            &spec.install_path,
            awacy_map,
        );
        is_native_linux = insp.is_native;
        engine_mode = Some(if spec.shim_blocked {
            EngineMode::SteamStubRequired {
                reason: "0 MB Shim failed previously — using Official Steam",
            }
        } else if let Some(reason) = insp.steamstub_drm {
            EngineMode::SteamStubRequired { reason }
        } else if let Some(reason) = store_meta_shim_block_reason(
            spec.cached_drm_notice.as_deref(),
            spec.cached_is_online_only,
        ) {
            EngineMode::SteamStubRequired { reason }
        } else if let Some(reason) = insp.anticheat.clone() {
            EngineMode::AntiCheatOptionalOffline { reason }
        } else {
            EngineMode::ShimZeroMb
        });
        bin_cache.insert(
            spec.appid,
            CachedBinaryInspection {
                build_id: spec.build_id,
                dir_mtime: spec.dir_mtime,
                awacy_mtime: spec.awacy_mtime,
                inspection: insp,
            },
        );
        *dirty_bin = true;
        binary_updated = true;
    }

    let mod_layout = resolve_game_mod_layout(
        spec.appid,
        &spec.install_path,
        spec.mods_dir_override.as_deref(),
        &spec.custom_dirs,
    );
    let mods_dir = mod_layout
        .roots
        .first()
        .map(|r| r.abs_path.to_string_lossy().into_owned())
        .unwrap_or_else(|| {
            format!("{}/mods", spec.install_path.to_string_lossy())
        });
    let local_mods = scan_game_local_mods(spec.appid, &spec.install_path, &mod_layout);
    let hltb_hours = fetch_cached_hltb_only(spec.appid);

    if spec.is_non_steam {
        return GameHydrationResult {
            appid: spec.appid,
            is_non_steam: true,
            has_explicit_runtime: spec.has_explicit_runtime,
            binary_updated: false,
            is_native_linux,
            engine_mode: None,
            mods_dir,
            mod_engine_hint: mod_layout.engine_hint,
            mod_roots: mod_layout.roots,
            local_mods,
            workshop_supported: None,
            workshop_mods: Vec::new(),
            achievements: Vec::new(),
            cloud_status: None,
            cloud_detail: None,
            dlcs: Vec::new(),
            hltb_hours,
        };
    }

    let raw_achs = load_local_achievements(spec.appid, spec.owner_uid32);
    let achievements: Vec<Achievement> = raw_achs
        .into_iter()
        .enumerate()
        .map(|(i, r)| Achievement {
            id: (i + 1) as u32,
            internal_name: r.internal_name,
            title: r.title,
            desc: r.desc,
            unlocked: r.unlocked,
            rarity_pct: r.rarity_pct,
            icon_hash: r.icon_hash,
            icon_gray_hash: r.icon_gray_hash,
            emblem: None,
        })
        .collect();

    let cloud_report = inspect_steam_cloud_and_saves(
        spec.appid,
        spec.owner_uid32,
        &spec.install_path,
        &spec.saves_path,
        is_native_linux,
    );
    let cloud_status = Some(CloudStatus::from_raw(&cloud_report.state));
    let cloud_detail = Some(cloud_report.detail_note);

    let workshop_dir = spec
        .library_root
        .join("steamapps/workshop/content")
        .join(spec.appid.to_string());
    let workshop_supported = workshop_dir.is_dir().then_some(true);
    let workshop_mods = scan_subscribed_workshop_items(spec.appid, &workshop_dir);

    let dlc_catalog = dlc_cache.get_or_insert_with(load_appinfo_dlc_catalog);
    let manifest_path = spec
        .library_root
        .join(format!("steamapps/appmanifest_{}.acf", spec.appid));
    let disabled_dlcs = read_disabled_dlcs_for_app(&manifest_path);
    let mut dlcs: Vec<GameDlcEntry> = dlc_catalog
        .game_dlcs
        .get(&spec.appid)
        .into_iter()
        .flatten()
        .filter(|dlc_id| spec.owned_package_appids.contains(dlc_id))
        .map(|&dlc_id| GameDlcEntry {
            appid: dlc_id,
            name: dlc_catalog
                .dlc_names
                .get(&dlc_id)
                .cloned()
                .unwrap_or_else(|| format!("DLC {dlc_id}")),
            enabled: !disabled_dlcs.contains(&dlc_id),
        })
        .collect();
    dlcs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    GameHydrationResult {
        appid: spec.appid,
        is_non_steam: false,
        has_explicit_runtime: spec.has_explicit_runtime,
        binary_updated,
        is_native_linux,
        engine_mode,
        mods_dir,
        mod_engine_hint: mod_layout.engine_hint,
        mod_roots: mod_layout.roots,
        local_mods,
        workshop_supported,
        workshop_mods,
        achievements,
        cloud_status,
        cloud_detail,
        dlcs,
        hltb_hours,
    }
}

/// Single persistent background worker for Phase B eager game hydration (binary inspection misses,
/// local mods, Workshop items, achievements, Cloud status, DLCs) — zero per-game thread spawns.
fn spawn_game_hydrate_worker(
    worker: Arc<(Mutex<HydrateQueueState>, Condvar)>,
    tx: Sender<GameHydrationResult>,
    waker: Arc<Mutex<Option<Waker>>>,
    mut bin_cache: HashMap<u32, CachedBinaryInspection>,
) {
    let _ = std::thread::Builder::new()
        .name("vapor-hydrate".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            let mut awacy_cache: Option<HashMap<String, String>> = None;
            let mut dlc_cache: Option<crate::steam::AppInfoDlcCatalog> = None;
            let mut dirty_bin = false;
            let mut dirty_count = 0usize;
            let mut last_gen = 0u64;

            loop {
                let spec = {
                    let (lock, cvar) = &*worker;
                    let Ok(mut st) = lock.lock() else {
                        return;
                    };
                    loop {
                        if st.reset_gen != last_gen {
                            last_gen = st.reset_gen;
                            awacy_cache = None;
                            dlc_cache = None;
                        }
                        if let Some(next) = st.queue.pop_front() {
                            st.queued_ids.remove(&next.appid);
                            if st.hydrated_ids.contains(&next.appid) {
                                continue;
                            }
                            break next;
                        }
                        if dirty_bin {
                            drop(st);
                            save_binary_inspect_cache(&bin_cache);
                            dirty_bin = false;
                            dirty_count = 0;
                            release_freed_heap_to_os();
                            st = match lock.lock() {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                            continue;
                        }
                        drop(st);
                        release_freed_heap_to_os();
                        let Ok(st2) = lock.lock() else {
                            return;
                        };
                        if !st2.queue.is_empty() || st2.reset_gen != last_gen {
                            st = st2;
                            continue;
                        }
                        st = match cvar.wait(st2) {
                            Ok(g) => g,
                            Err(_) => return,
                        };
                    }
                };

                let prev_dirty = dirty_bin;
                let res = compute_game_hydration(
                    &spec,
                    &mut awacy_cache,
                    &mut dlc_cache,
                    &mut bin_cache,
                    &mut dirty_bin,
                );
                if dirty_bin && !prev_dirty {
                    dirty_count = 1;
                } else if dirty_bin {
                    dirty_count += 1;
                }
                if dirty_count >= 8 {
                    save_binary_inspect_cache(&bin_cache);
                    dirty_bin = false;
                    dirty_count = 0;
                }
                {
                    let (lock, _) = &*worker;
                    if let Ok(mut st) = lock.lock() {
                        st.hydrated_ids.insert(res.appid);
                    }
                }
                if tx.send(res).is_err() {
                    if dirty_bin {
                        save_binary_inspect_cache(&bin_cache);
                    }
                    return;
                }
                wake_ui();
            }
        });
}

/// Single persistent latest-wins Store artwork worker (avoids per-hover 64 MB glibc thread arenas
/// and calls `malloc_trim(0)` after every decode to keep PSS flat).
fn spawn_store_art_worker(
    worker: Arc<(Mutex<StoreArtQueue>, Condvar)>,
    tx: Sender<StoreArtMsg>,
    waker: Arc<Mutex<Option<Waker>>>,
) {
    let _ = std::thread::Builder::new()
        .name("steam-store-art".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            loop {
                let job = {
                    let (lock, cvar) = &*worker;
                    let Ok(mut q) = lock.lock() else {
                        return;
                    };
                    loop {
                        if let Some(h) = q.latest_hero.take() {
                            break h;
                        }
                        if let Some(p) = q.latest_palette.take() {
                            break p;
                        }
                        if let Some(fm) = q.latest_full_media.take() {
                            break fm;
                        }
                        if let Some(p) = q.plates.pop_front() {
                            break p;
                        }
                        if let Some(m) = q.media.pop_front() {
                            break m;
                        }
                        if let Some(t) = q.thumbs.pop_front() {
                            break t;
                        }
                        if let Some(w) = q.warm_heroes.pop_front() {
                            break w;
                        }
                        let Ok(g) = cvar.wait(q) else {
                            return;
                        };
                        q = g;
                    }
                };

                match job {
                    StoreArtReq::Hero {
                        seq,
                        appid,
                        hero_url,
                        logo_url,
                        header_url,
                        fallback_colors,
                    } => {
                        let hero_bytes = fetch_store_image_cached(appid, "hero", &hero_url)
                            .or_else(|| fetch_store_image_cached(appid, "hdr", &header_url));
                        let logo_rgba = fetch_store_image_cached(appid, "logo", &logo_url)
                            .and_then(|b| decode_store_logo_bytes(&b));
                        if let Some(bytes) = hero_bytes {
                            if let Some((banner_rgba, palette)) =
                                decode_store_hero_bytes(&bytes, fallback_colors)
                            {
                                let _ = tx.send(StoreArtMsg::Hero {
                                    seq,
                                    appid,
                                    banner_rgba,
                                    logo_rgba,
                                    palette,
                                });
                                wake_ui();
                            }
                        }
                    }
                    StoreArtReq::WarmHero {
                        appid,
                        hero_url,
                        logo_url,
                        header_url,
                        fallback_colors,
                    } => {
                        let hero_bytes = fetch_store_image_cached(appid, "hero", &hero_url)
                            .or_else(|| fetch_store_image_cached(appid, "hdr", &header_url));
                        let logo_rgba = fetch_store_image_cached(appid, "logo", &logo_url)
                            .and_then(|b| decode_store_logo_bytes(&b));
                        if let Some(bytes) = hero_bytes {
                            if let Some((banner_rgba, palette)) =
                                decode_store_hero_bytes(&bytes, fallback_colors)
                            {
                                let _ = tx.send(StoreArtMsg::HeroWarm {
                                    appid,
                                    banner_rgba,
                                    logo_rgba,
                                    palette,
                                });
                            }
                        }
                    }
                    StoreArtReq::Palette {
                        appid,
                        hero_url,
                        header_url,
                        fallback_colors,
                    } => {
                        let bytes = fetch_store_image_cached(appid, "hero", &hero_url)
                            .or_else(|| fetch_store_image_cached(appid, "hdr", &header_url));
                        if let Some(b) = bytes {
                            if let Some((_, palette)) =
                                decode_store_hero_bytes(&b, fallback_colors)
                            {
                                let _ = tx.send(StoreArtMsg::Palette { appid, palette });
                                wake_ui();
                            }
                        }
                    }
                    StoreArtReq::ThumbBatch { items } => {
                        // Stream thumbnails in fast parallel waves of 8 so the top visible rows
                        // paint within ~250 ms instead of stalling on the slowest fetch in the list.
                        for wave in items.chunks(8) {
                            if let Ok(q) = worker.0.lock() {
                                if !q.thumbs.is_empty() {
                                    break;
                                }
                            }
                            let to_fetch: Vec<(u32, &str, String)> = wave
                                .iter()
                                .filter(|(_, appid, url)| {
                                    !url.is_empty()
                                        && find_in_librarycache(
                                            *appid,
                                            &["header.jpg", "library_header.jpg"],
                                        )
                                        .is_none()
                                })
                                .map(|(_, appid, url)| (*appid, "hdr", url.clone()))
                                .collect();
                            prefetch_store_images_parallel(&to_fetch);
                            for (slot, appid, _header_url) in wave {
                                if let Ok(q) = worker.0.lock() {
                                    if !q.thumbs.is_empty() {
                                        break;
                                    }
                                }
                                let bytes = find_in_librarycache(
                                    *appid,
                                    &["header.jpg", "library_header.jpg"],
                                )
                                .and_then(|p| std::fs::read(p).ok())
                                .or_else(|| read_cached_store_image(*appid, "hdr"));
                                if let Some(b) = bytes {
                                    if let Some(rgba) = decode_store_thumb_bytes(&b) {
                                        let _ = tx.send(StoreArtMsg::Thumb {
                                            slot: *slot,
                                            appid: *appid,
                                            rgba,
                                        });
                                        wake_ui();
                                    }
                                }
                            }
                        }
                    }
                    StoreArtReq::Plate {
                        seq,
                        slot,
                        appid,
                        capsule_url,
                        header_url,
                    } => {
                        let bytes = fetch_store_image_cached(appid, "cap23", &capsule_url)
                            .or_else(|| fetch_store_image_cached(appid, "hdr", &header_url));
                        if let Some(b) = bytes {
                            if let Some(rgba) = decode_store_plate_bytes(&b) {
                                let _ = tx.send(StoreArtMsg::Plate {
                                    seq,
                                    slot,
                                    appid,
                                    rgba,
                                });
                                wake_ui();
                            }
                        }
                    }
                    StoreArtReq::Media {
                        seq,
                        slot,
                        appid,
                        cache_key,
                        url,
                    } => {
                        if let Some(b) = fetch_store_image_cached(appid, &cache_key, &url) {
                            if let Some(rgba) = decode_store_media_bytes(&b) {
                                let _ = tx.send(StoreArtMsg::Media {
                                    seq,
                                    slot,
                                    appid,
                                    rgba,
                                });
                                wake_ui();
                            }
                        }
                    }
                    StoreArtReq::FullMedia {
                        seq,
                        appid,
                        idx,
                        cache_key,
                        url,
                    } => {
                        if let Some(b) = fetch_store_image_cached(appid, &cache_key, &url) {
                            if let Some((w, h, rgba)) = decode_store_full_media_bytes(&b) {
                                let _ = tx.send(StoreArtMsg::FullMedia {
                                    seq,
                                    appid,
                                    idx,
                                    w,
                                    h,
                                    rgba,
                                });
                                wake_ui();
                            }
                        }
                    }
                }
                release_freed_heap_to_os();
            }
        });
}

/// Split persistent network I/O workers:
/// - `vapor-lib-net-io`: Library telemetry & catalog sync (coalesces rapid scrolling)
/// - `vapor-store-net-io`: Store frontpage, search, wishlist & dossiers (coalesces rapid game clicks)
/// Eliminates head-of-line blocking between Library and Store pages while avoiding thread-spawn storms.
fn spawn_net_io_worker(
    rx: Receiver<NetIoJob>,
    api_tx: Sender<TelemetryUpdate>,
    store_net_tx: Sender<StoreNetMsg>,
    art_worker: Arc<(Mutex<ArtWorkerState>, Condvar)>,
    waker: Arc<Mutex<Option<Waker>>>,
) {
    let (lib_tx, lib_rx) = channel::<NetIoJob>();
    let (store_tx, store_rx) = channel::<NetIoJob>();
    let (dossier_tx, dossier_rx) = channel::<(u32, String, String)>();

    // Lightweight router thread distributes jobs into Library, Store Browse, and Priority Dossier lanes
    let _ = std::thread::Builder::new()
        .name("vapor-net-router".into())
        .spawn(move || {
            while let Ok(job) = rx.recv() {
                match job {
                    NetIoJob::Telemetry { .. }
                    | NetIoJob::LibrarySync { .. }
                    | NetIoJob::PrefetchAchievementIcons { .. } => {
                        let _ = lib_tx.send(job);
                    }
                    NetIoJob::StoreDossier { appid, title, cc } => {
                        let _ = dossier_tx.send((appid, title, cc));
                    }
                    _ => {
                        let _ = store_tx.send(job);
                    }
                }
            }
        });

    // Dedicated Library telemetry worker
    let api_tx_lib = api_tx.clone();
    let store_tx_lib = store_net_tx.clone();
    let art_worker_lib = Arc::clone(&art_worker);
    let waker_lib = Arc::clone(&waker);
    let _ = std::thread::Builder::new()
        .name("vapor-lib-net-io".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker_lib.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            while let Ok(mut job) = lib_rx.recv() {
                // Coalesce bursty Telemetry jobs during fast Library scrolling (keep latest!)
                if matches!(job, NetIoJob::Telemetry { .. }) {
                    while let Ok(next) = lib_rx.try_recv() {
                        if matches!(next, NetIoJob::Telemetry { .. }) {
                            job = next;
                        } else {
                            run_net_io_job(next, &api_tx_lib, &store_tx_lib, &art_worker_lib, &wake_ui);
                        }
                    }
                }
                run_net_io_job(job, &api_tx_lib, &store_tx_lib, &art_worker_lib, &wake_ui);
                release_freed_heap_to_os();
            }
        });

    // Single persistent Priority Store Dossier enrich worker (latest-wins slot, avoids thread storms)
    let dossier_gen = Arc::new(AtomicU64::new(0));
    let enrich_slot: Arc<(Mutex<Option<(u64, u32, String)>>, Condvar)> =
        Arc::new((Mutex::new(None), Condvar::new()));
    {
        let enrich_slot = Arc::clone(&enrich_slot);
        let patch_tx = store_net_tx.clone();
        let patch_waker = Arc::clone(&waker);
        let patch_gen = Arc::clone(&dossier_gen);
        let _ = std::thread::Builder::new()
            .name("vapor-dossier-enrich".into())
            .spawn(move || {
                loop {
                    let (my_gen, appid, title) = {
                        let (lock, cvar) = &*enrich_slot;
                        let Ok(mut g) = lock.lock() else {
                            return;
                        };
                        loop {
                            if let Some(req) = g.take() {
                                break req;
                            }
                            let Ok(g2) = cvar.wait(g) else {
                                return;
                            };
                            g = g2;
                        }
                    };
                    if patch_gen.load(Ordering::SeqCst) != my_gen {
                        continue;
                    }
                    stream_store_dossier_telemetry(appid, &title, |patch| {
                        if patch_gen.load(Ordering::SeqCst) != my_gen {
                            return;
                        }
                        let _ = patch_tx.send(StoreNetMsg::DossierPatch { appid, patch });
                        if let Ok(guard) = patch_waker.lock() {
                            if let Some(ref w) = *guard {
                                w();
                            }
                        }
                    });
                    release_freed_heap_to_os();
                }
            });
    }

    // Dedicated Priority Store Dossier worker (never head-of-line blocked by StoreFrontpage/Wishlist,
    // and Phase 2 secondary telemetry streams asynchronously in a generation-guarded background wave)
    let dossier_net_tx = store_net_tx.clone();
    let waker_dossier = Arc::clone(&waker);
    let _ = std::thread::Builder::new()
        .name("vapor-dossier-net-io".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker_dossier.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            while let Ok(mut req) = dossier_rx.recv() {
                // Coalesce rapid clicks so only the latest clicked game loads
                while let Ok(next) = dossier_rx.try_recv() {
                    req = next;
                }
                let (appid, title, cc) = req;
                let my_gen = dossier_gen.fetch_add(1, Ordering::SeqCst) + 1;

                // Phase 1: Immediate core render (appdetails + 0 ms disk-cached telemetry)
                let core = fetch_store_dossier_core(appid, &title, &cc);
                if dossier_gen.load(Ordering::SeqCst) != my_gen {
                    continue;
                }
                let _ = dossier_net_tx.send(StoreNetMsg::Dossier(core));
                wake_ui();

                // Phase 2: Hand off to persistent latest-wins enrichment worker (never blocks next click)
                let (lock, cvar) = &*enrich_slot;
                if let Ok(mut g) = lock.lock() {
                    *g = Some((my_gen, appid, title));
                    cvar.notify_one();
                }
                release_freed_heap_to_os();
            }
        });

    // Dedicated Store Browse worker (Frontpage / Wishlist / Search)
    let art_worker_store = Arc::clone(&art_worker);
    let _ = std::thread::Builder::new()
        .name("vapor-store-net-io".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            while let Ok(mut job) = store_rx.recv() {
                if matches!(job, NetIoJob::StoreSearch { .. }) {
                    while let Ok(next) = store_rx.try_recv() {
                        if matches!(next, NetIoJob::StoreSearch { .. }) {
                            job = next;
                        } else {
                            run_net_io_job(next, &api_tx, &store_net_tx, &art_worker_store, &wake_ui);
                        }
                    }
                }
                run_net_io_job(job, &api_tx, &store_net_tx, &art_worker_store, &wake_ui);
                release_freed_heap_to_os();
            }
        });
}

fn run_net_io_job(
    job: NetIoJob,
    api_tx: &Sender<TelemetryUpdate>,
    store_net_tx: &Sender<StoreNetMsg>,
    art_worker: &Arc<(Mutex<ArtWorkerState>, Condvar)>,
    wake_ui: &impl Fn(),
) {
    match job {
        NetIoJob::Telemetry {
            appid,
            title,
            steamid64,
            workshop_ids,
        } => {
            let need_art = find_in_librarycache(
                appid,
                &[
                    "sgdb_hero.png",
                    "sgdb_hero.jpg",
                    "sgdb_hero.webp",
                    "library_hero_2x.jpg",
                    "library_hero.jpg",
                    "header.jpg",
                ],
            )
            .is_none();
            let meta = fetch_live_steam_telemetry(appid, &title, steamid64, need_art, &workshop_ids);
            let _ = api_tx.send(TelemetryUpdate { appid, meta });
            wake_ui();
        }
        NetIoJob::StoreFrontpage => {
            let fp = fetch_store_frontpage();
            let _ = store_net_tx.send(StoreNetMsg::Frontpage(fp));
            wake_ui();
        }
        NetIoJob::StoreSearch { query, cc } => {
            let items = search_store_items(&query, &cc);
            let _ = store_net_tx.send(StoreNetMsg::Search { query, items });
            wake_ui();
        }
        NetIoJob::StoreWishlist {
            sid64,
            local_ids,
            cc,
        } => {
            let res = fetch_store_wishlist(sid64, &local_ids, &cc);
            let _ = store_net_tx.send(StoreNetMsg::Wishlist(res));
            wake_ui();
        }
        NetIoJob::StoreDossier { .. } => {
            // Handled directly by the priority `vapor-dossier-net-io` lane in the router.
        }
        NetIoJob::PrefetchAchievementIcons { appid, pending } => {
            let fetch_list: Vec<(String, String, String, bool)> = pending
                .iter()
                .map(|(_, _, name, ih, igh, _, unlocked)| {
                    (name.clone(), ih.clone(), igh.clone(), *unlocked)
                })
                .collect();
            prefetch_achievement_icons_parallel(appid, &fetch_list);
            let (lock, cv) = &**art_worker;
            if let Ok(mut st) = lock.lock() {
                st.emblem_job = Some(EmblemDecodeJob { appid, pending });
                cv.notify_one();
            }
        }
        NetIoJob::LibrarySync { steamid64 } => {
            let accounts = load_steam_accounts();
            let mut merged: HashMap<u32, OwnedGameStub> = HashMap::new();
            if accounts.is_empty() {
                for stub in load_owned_games_catalog_ext(steamid64, true) {
                    merged.insert(stub.appid, stub);
                }
            } else {
                for acc in &accounts {
                    let is_primary = steamid64.is_some_and(|sid| sid == acc.steamid64) || acc.most_recent;
                    for stub in load_owned_games_for_account(acc.steamid64, is_primary, true) {
                        merged.entry(stub.appid).or_insert(stub);
                    }
                }
            }
            let stubs: Vec<OwnedGameStub> = merged.into_values().collect();
            let _ = store_net_tx.send(StoreNetMsg::LibrarySync(stubs));
            wake_ui();
        }
    }
}

/// Single persistent probe worker for 1s download telemetry and 2s active-session VRAM checks.
fn spawn_probe_io_worker(
    rx: Receiver<ProbeIoJob>,
    session_tx: Sender<SessionProbeResult>,
    dl_tx: Sender<LiveDownloadTelemetry>,
    bloat_tx: Sender<(u32, f32, f32)>,
    waker: Arc<Mutex<Option<Waker>>>,
) {
    let _ = std::thread::Builder::new()
        .name("steam-probe-io".into())
        .spawn(move || {
            let wake_ui = || {
                if let Ok(guard) = waker.lock() {
                    if let Some(ref w) = *guard {
                        w();
                    }
                }
            };
            while let Ok(job) = rx.recv() {
                match job {
                    ProbeIoJob::Session {
                        pid,
                        appid,
                        dir_name,
                        ran_with_shim,
                        elapsed_secs,
                    } => {
                        let mut alive = is_game_or_launcher_alive(pid, appid, &dir_name);
                        if !alive && !ran_with_shim && elapsed_secs < 120.0 {
                            alive = acknowledge_steam_interstitials_and_check_active(appid);
                        }
                        let vram_mb = if alive { query_gpu_vram_mb() } else { 0 };
                        let _ = session_tx.send(SessionProbeResult {
                            pid,
                            alive,
                            vram_mb,
                        });
                        wake_ui();
                    }
                    ProbeIoJob::Download { appid } => {
                        let res = poll_live_download_telemetry(appid);
                        let _ = dl_tx.send(res);
                        wake_ui();
                    }
                    ProbeIoJob::DiskBloat { appid } => {
                        let audit = measure_game_linux_disk_bloat(appid);
                        let _ = bloat_tx.send((appid, audit.prefix_mb, audit.shader_mb));
                        wake_ui();
                    }
                }
            }
        });
}
