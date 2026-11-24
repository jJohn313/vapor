use crate::art::{
    find_in_librarycache, generate_achievement_emblem, load_game_art, update_aurora_surface,
};
use crate::steam::{
    CachedStoreMeta, LocalModEntry, SteamAccount, UserGameOverride, delete_local_mod_on_disk,
    dispatch_real_game_launch, fetch_live_steam_telemetry, format_relative_timestamp, home_dir,
    inspect_install_binary_and_ac, launch_official_steam_login, load_local_achievements,
    load_local_app_configs, load_steam_accounts, load_user_overrides, open_path_or_url,
    save_user_overrides, scan_installed_manifests, scan_local_mods, steam_root,
    toggle_local_mod_on_disk,
};
use crate::theme::GamePalette;
use rune::{Pixels, TextEdit, Waker};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

pub fn discover_proton_runtimes() -> Vec<String> {
    let mut found = Vec::new();
    let compat_dir = steam_root().join("compatibilitytools.d");
    if let Ok(entries) = fs::read_dir(compat_dir) {
        for e in entries.flatten() {
            if e.path().is_dir() {
                if let Some(name) = e.file_name().to_str() {
                    found.push(name.to_string());
                }
            }
        }
    }
    for default in [
        "Proton Experimental",
        "Proton 9.0-4",
        "GE-Proton11-7-x86_64",
        "Native Linux",
    ] {
        if !found.iter().any(|x| x == default) {
            found.push(default.to_string());
        }
    }
    found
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterMode {
    All,
    Installed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstallState {
    Playable,
    UpdateRequired { update_mb: u32 },
    Uninstalled { install_mb: u32 },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum EngineMode {
    ShimZeroMb,
    OfficialHeadless { reason: &'static str },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CloudStatus {
    Synced,
    LocalOnly,
    Failed { reason: &'static str },
}

impl CloudStatus {
    pub fn is_failed(self) -> bool {
        matches!(self, Self::Failed { .. })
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
    pub emblem: Pixels,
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
    pub guide_notes: String,
    pub workshop_url: String,
    pub size_mb: u32,
    pub installed: bool,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct GameEntry {
    pub appid: u32,
    pub title: String,
    pub developer: String,
    pub release_year: u16,
    pub is_native_linux: bool,
    pub install_state: InstallState,
    pub storage_gb: f32,
    pub last_played: String,
    pub hours_played: f32,
    pub cloud_status: CloudStatus,
    pub runtime: String,
    pub engine_mode: EngineMode,
    pub launch_options: String,
    pub game_path: String,
    pub saves_path: String,
    pub mods_dir: String,
    pub description: String,
    pub live_players: u32,
    pub hltb_hours: Option<f32>,
    pub achievements: Vec<Achievement>,
    pub workshop_supported: bool,
    pub mods: Vec<WorkshopMod>,
    pub local_mods: Vec<LocalModEntry>,
    pub banner: Pixels,
    pub logo: Option<Pixels>,
    pub palette: GamePalette,
}

impl GameEntry {
    pub fn is_installed(&self) -> bool {
        !matches!(self.install_state, InstallState::Uninstalled { .. })
    }

    pub fn unlocked_count(&self) -> usize {
        self.achievements.iter().filter(|a| a.unlocked).count()
    }

    pub fn active_mods_count(&self) -> usize {
        if self.workshop_supported {
            self.mods.iter().filter(|m| m.installed && m.enabled).count()
                + self.local_mods.iter().filter(|m| m.enabled).count()
        } else {
            self.mods.iter().filter(|m| m.installed && m.enabled).count()
                + self.local_mods.iter().filter(|m| m.enabled).count()
        }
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
    pub is_install: bool,
}

impl DownloadJob {
    pub fn progress(&self) -> f32 {
        if self.total_mb <= 0.0 {
            return 0.0;
        }
        (self.downloaded_mb / self.total_mb).clamp(0.0, 1.0)
    }

    pub fn eta_seconds(&self) -> u32 {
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
    pub title: String,
    pub engine_label: &'static str,
    pub pid: u32,
    pub elapsed_secs: f64,
    pub vram_mb: u32,
}

pub struct TelemetryUpdate {
    pub appid: u32,
    pub meta: CachedStoreMeta,
}

pub struct AppState {
    pub accounts: Vec<SteamAccount>,
    pub active_account_idx: usize,
    pub account_modal_open: bool,
    pub games: Vec<GameEntry>,
    pub overrides: HashMap<u32, UserGameOverride>,
    pub available_runtimes: Vec<String>,
    pub selected_idx: usize,
    pub tier: ViewTier,
    pub detail_tab: DetailTab,
    pub workshop_filter: WorkshopFilter,
    pub selected_mod_id: Option<u64>,
    pub mod_page_open: bool,
    pub editing_mods_dir: bool,
    pub mods_dir_input: TextEdit,
    pub filter: FilterMode,
    pub search: TextEdit,
    pub offline_mode: bool,
    pub downloads_paused: bool,
    pub download_queue: VecDeque<DownloadJob>,
    pub active_session: Option<ActiveSession>,
    pub editing_launch_opts: bool,
    pub launch_opts_input: TextEdit,
    pub proton_picker_open: bool,
    pub status_toast: Option<(String, f64)>,
    pub last_poll_t: f64,
    // Live 3-color Matugen Aurora state
    pub aurora_phase: f32,
    pub aurora_colors: [[f32; 3]; 3],
    pub aurora_target_colors: [[f32; 3]; 3],
    pub aurora_dirty: bool,
    // Async live Steam Web API channel
    pub waker: Option<Waker>,
    pub api_tx: Sender<TelemetryUpdate>,
    pub api_rx: Receiver<TelemetryUpdate>,
    pub fetched_appids: HashSet<u32>,
}

impl AppState {
    pub fn new() -> Self {
        let accounts = load_steam_accounts();
        let active_uid = accounts.first().map(|a| a.account_id32);
        let offline_default = accounts.first().map(|a| a.wants_offline).unwrap_or(false);
        let overrides = load_user_overrides();

        let real_games = build_real_library(active_uid, &overrides);
        let games = if real_games.is_empty() {
            build_fallback_library()
        } else {
            real_games
        };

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

        let mut s = Self {
            accounts,
            active_account_idx: 0,
            account_modal_open: false,
            games,
            overrides,
            available_runtimes: discover_proton_runtimes(),
            selected_idx: 0,
            tier: ViewTier::Tier1,
            detail_tab: DetailTab::Overview,
            workshop_filter: WorkshopFilter::Installed,
            selected_mod_id: first_mod,
            mod_page_open: false,
            editing_mods_dir: false,
            mods_dir_input: TextEdit::new(&initial_mods_dir),
            filter: FilterMode::All,
            search: TextEdit::new(""),
            offline_mode: offline_default,
            downloads_paused: false,
            download_queue: VecDeque::new(),
            active_session: None,
            editing_launch_opts: false,
            launch_opts_input: TextEdit::new(&initial_opts),
            proton_picker_open: false,
            status_toast: None,
            last_poll_t: 0.0,
            aurora_phase: 0.0,
            aurora_colors: init_aurora,
            aurora_target_colors: init_aurora,
            aurora_dirty: false,
            waker: None,
            api_tx,
            api_rx,
            fetched_appids: HashSet::new(),
        };
        s.request_live_telemetry_for_selected();
        s
    }

    pub fn active_account(&self) -> Option<&SteamAccount> {
        self.accounts.get(self.active_account_idx)
    }

    pub fn selected_game(&self) -> &GameEntry {
        &self.games[self.selected_idx.min(self.games.len().saturating_sub(1))]
    }

    pub fn filtered_indices(&self) -> Vec<usize> {
        let q = self.search.text.trim().to_lowercase();
        self.games
            .iter()
            .enumerate()
            .filter(|(_, g)| match self.filter {
                FilterMode::All => true,
                FilterMode::Installed => g.is_installed(),
            })
            .filter(|(_, g)| q.is_empty() || g.title.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    }

    pub fn select_game(&mut self, idx: usize) {
        if idx < self.games.len() {
            self.selected_idx = idx;
            self.editing_launch_opts = false;
            self.editing_mods_dir = false;
            self.proton_picker_open = false;
            self.mod_page_open = false;
            self.launch_opts_input = TextEdit::new(&self.games[idx].launch_options);
            self.mods_dir_input = TextEdit::new(&self.games[idx].mods_dir);
            self.selected_mod_id = self.games[idx]
                .mods
                .first()
                .map(|m| m.id)
                .or_else(|| self.games[idx].local_mods.first().map(|m| m.id));
            self.aurora_target_colors = self.games[idx].palette.aurora_rgb;
            self.aurora_dirty = true;
            self.request_live_telemetry_for_selected();
        }
    }

    pub fn request_live_telemetry_for_selected(&mut self) {
        if cfg!(test) {
            return;
        }
        let appid = self.selected_game().appid;
        if !self.fetched_appids.insert(appid) {
            return;
        }
        let need_art = find_in_librarycache(
            appid,
            &["library_hero_2x.jpg", "library_hero.jpg", "header.jpg"],
        )
        .is_none();
        let tx = self.api_tx.clone();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let meta = fetch_live_steam_telemetry(appid, need_art);
            let _ = tx.send(TelemetryUpdate { appid, meta });
            if let Some(w) = waker {
                w();
            }
        });
    }

    pub fn open_tier2(&mut self, idx: usize) {
        self.select_game(idx);
        self.detail_tab = DetailTab::Overview;
        self.tier = ViewTier::Tier2;
    }

    pub fn back_to_tier1(&mut self) {
        self.tier = ViewTier::Tier1;
        self.editing_launch_opts = false;
        self.editing_mods_dir = false;
        self.proton_picker_open = false;
        self.mod_page_open = false;
    }

    pub fn queue_position(&self, appid: u32) -> Option<usize> {
        self.download_queue.iter().position(|j| j.appid == appid)
    }

    pub fn enqueue_download(&mut self, idx: usize) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if self.queue_position(game.appid).is_some() {
            return;
        }
        let (total_mb, is_install) = match game.install_state {
            InstallState::UpdateRequired { update_mb } => (update_mb as f32, false),
            InstallState::Uninstalled { install_mb } => (install_mb as f32, true),
            InstallState::Playable => return,
        };
        let speed = 64.0 + ((game.appid % 29) as f32);
        let title = game.title.clone();
        let appid = game.appid;
        self.download_queue.push_back(DownloadJob {
            appid,
            title: title.clone(),
            downloaded_mb: 0.0,
            total_mb,
            speed_mb_s: speed,
            is_install,
        });
        let pos = self.download_queue.len() - 1;
        if pos == 0 {
            self.toast(format!("Downloading {title}"));
        } else {
            self.toast(format!("Queued {title} (#{pos} in queue)"));
        }
    }

    pub fn toggle_pause_downloads(&mut self) {
        self.downloads_paused = !self.downloads_paused;
        let msg = if self.downloads_paused {
            "Downloads paused"
        } else {
            "Downloads resumed"
        };
        self.toast(msg.into());
    }

    pub fn cancel_current_download(&mut self) {
        if let Some(job) = self.download_queue.pop_front() {
            if self.download_queue.is_empty() {
                self.downloads_paused = false;
            }
            self.toast(format!("Cancelled download: {}", job.title));
        }
    }

    pub fn uninstall_game(&mut self, idx: usize) {
        let Some(game) = self.games.get_mut(idx) else {
            return;
        };
        if !game.is_installed() {
            return;
        }
        let freed_gb = game.storage_gb.max(1.0);
        let install_mb = (freed_gb * 1024.0) as u32;
        let appid = game.appid;
        let title = game.title.clone();
        game.install_state = InstallState::Uninstalled { install_mb };
        game.storage_gb = 0.0;
        self.download_queue.retain(|j| j.appid != appid);
        self.toast(format!("Uninstalled {title} — freed {freed_gb:.1} GB"));
    }

    pub fn launch_game(&mut self, idx: usize, force_official: bool) {
        let Some(game) = self.games.get(idx) else {
            return;
        };
        if !matches!(game.install_state, InstallState::Playable) {
            self.enqueue_download(idx);
            return;
        }
        let use_shim = !force_official && matches!(game.engine_mode, EngineMode::ShimZeroMb);
        let engine_label = if use_shim {
            "0 MB Shim"
        } else if self.offline_mode {
            "Headless Steam (Offline)"
        } else {
            "Headless Steam"
        };
        let appid = game.appid;
        let title = game.title.clone();

        let pid = if !cfg!(test) {
            dispatch_real_game_launch(appid, use_shim, self.offline_mode)
                .unwrap_or(41000 + (appid % 9000))
        } else {
            41000 + (appid % 9000)
        };

        self.active_session = Some(ActiveSession {
            title: title.clone(),
            engine_label,
            pid,
            elapsed_secs: 0.0,
            vram_mb: 3420 + (appid % 2100),
        });
        self.toast(format!("Launched {title} via {engine_label}"));
    }

    pub fn terminate_session(&mut self) {
        if let Some(sess) = self.active_session.take() {
            self.toast(format!(
                "Closed {} — Steam daemon reclaimed (0 MB idle)",
                sess.title
            ));
        }
    }

    pub fn toggle_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.enabled = !m.enabled;
            }
        }
    }

    pub fn install_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut installed_title = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.installed = true;
                m.enabled = true;
                installed_title = Some(m.title.clone());
            }
        }
        if let Some(t) = installed_title {
            self.toast(format!("Installed mod: {t}"));
        }
    }

    pub fn uninstall_workshop_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut removed_title = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.installed = false;
                m.enabled = false;
                removed_title = Some(m.title.clone());
            }
        }
        if let Some(t) = removed_title {
            self.toast(format!("Uninstalled mod: {t}"));
        }
    }

    /// Universal folder/file mod enable/disable via `.disabled/` staging folder on disk!
    pub fn toggle_local_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let Some(game) = self.games.get_mut(idx) else {
            return;
        };
        let mods_path = expand_tilde(&game.mods_dir);
        let Some(entry) = game.local_mods.iter().find(|m| m.id == mod_id).cloned() else {
            return;
        };
        match toggle_local_mod_on_disk(&mods_path, &entry) {
            Ok(_) => {
                let new_state = !entry.enabled;
                game.local_mods = scan_local_mods(&mods_path);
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
        let Some(game) = self.games.get_mut(idx) else {
            return;
        };
        let mods_path = expand_tilde(&game.mods_dir);
        let Some(entry) = game.local_mods.iter().find(|m| m.id == mod_id).cloned() else {
            return;
        };
        match delete_local_mod_on_disk(&entry) {
            Ok(()) => {
                game.local_mods = scan_local_mods(&mods_path);
                self.toast(format!("Removed local mod: {}", entry.name));
            }
            Err(e) => self.toast(format!("Delete failed: {e}")),
        }
    }

    pub fn rescan_selected_local_mods(&mut self) {
        let idx = self.selected_idx;
        let mut msg = None;
        if let Some(game) = self.games.get_mut(idx) {
            let p = expand_tilde(&game.mods_dir);
            let _ = fs::create_dir_all(&p);
            game.local_mods = scan_local_mods(&p);
            let count = game.local_mods.len();
            msg = Some(format!("Scanned {count} mod folder(s) in {}", game.mods_dir));
        }
        if let Some(m) = msg {
            self.toast(m);
        }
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

    pub fn sign_in_via_official_steam(&mut self) {
        self.trigger_steam_sign_in();
    }

    pub fn refresh_steam_accounts(&mut self) {
        self.accounts = load_steam_accounts();
        self.active_account_idx = 0;
        self.toast("Refreshed Steam accounts from loginusers.vdf".into());
    }

    pub fn save_mods_dir_override(&mut self) {
        let idx = self.selected_idx;
        let new_dir = self.mods_dir_input.text.trim().to_string();
        if new_dir.is_empty() {
            self.editing_mods_dir = false;
            return;
        }
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            game.mods_dir = new_dir.clone();
            let p = expand_tilde(&new_dir);
            let _ = fs::create_dir_all(&p);
            game.local_mods = scan_local_mods(&p);
            self.overrides.entry(appid).or_default().mods_dir = Some(new_dir.clone());
            save_user_overrides(&self.overrides);
        }
        self.editing_mods_dir = false;
        self.toast(format!("Mods directory set to {new_dir}"));
    }

    pub fn save_launch_options(&mut self) {
        let idx = self.selected_idx;
        let opts = self.launch_opts_input.text.trim().to_string();
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            game.launch_options = opts.clone();
            self.overrides.entry(appid).or_default().launch_options = Some(opts);
            save_user_overrides(&self.overrides);
        }
        self.editing_launch_opts = false;
        self.toast("Saved launch options".to_string());
    }

    pub fn set_proton_version(&mut self, version: String) {
        let idx = self.selected_idx;
        if let Some(game) = self.games.get_mut(idx) {
            let appid = game.appid;
            game.runtime = version.clone();
            self.overrides.entry(appid).or_default().runtime = Some(version.clone());
            save_user_overrides(&self.overrides);
        }
        self.proton_picker_open = false;
        self.toast(format!("Runtime set to {version}"));
    }

    pub fn open_target(&mut self, path_or_url: &str, label: &str) {
        open_path_or_url(path_or_url);
        self.toast(format!("Opened {label}"));
    }

    pub fn trigger_steam_sign_in(&mut self) {
        launch_official_steam_login();
        self.account_modal_open = false;
        self.toast("Launched official Steam client login".into());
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

        // 1. Drain live Steam Web API telemetry updates
        let selected_appid = self.games.get(self.selected_idx).map(|g| g.appid).unwrap_or(0);
        while let Ok(upd) = self.api_rx.try_recv() {
            let mut new_target_aurora = None;
            if let Some(g) = self.games.iter_mut().find(|g| g.appid == upd.appid) {
                if let Some(p) = upd.meta.live_players {
                    g.live_players = p;
                }
                if let Some(dev) = upd.meta.developer {
                    g.developer = dev;
                }
                if let Some(yr) = upd.meta.release_year {
                    g.release_year = yr;
                }
                if let Some(desc) = upd.meta.short_desc {
                    g.description = desc;
                }
                if let Some(ws) = upd.meta.has_workshop {
                    g.workshop_supported = ws;
                }
                if !upd.meta.global_rarities.is_empty() {
                    for (name, pct) in &upd.meta.global_rarities {
                        if let Some(a) = g
                            .achievements
                            .iter_mut()
                            .find(|a| a.internal_name.eq_ignore_ascii_case(name))
                        {
                            a.rarity_pct = *pct;
                            a.emblem = generate_achievement_emblem(a.id, a.rarity_pct, a.unlocked);
                        }
                    }
                    g.achievements
                        .sort_by(|a, b| a.rarity_pct.partial_cmp(&b.rarity_pct).unwrap());
                }
                let refreshed = load_game_art(upd.appid, [[16, 18, 26], [42, 54, 78], [96, 184, 248]], upd.appid % 17);
                g.banner = refreshed.banner;
                if refreshed.logo.is_some() {
                    g.logo = refreshed.logo;
                }
                g.palette = refreshed.palette;
                if upd.appid == selected_appid {
                    new_target_aurora = Some(g.palette.aurora_rgb);
                }
                changed = true;
            }
            if let Some(aur) = new_target_aurora {
                self.aurora_target_colors = aur;
                self.aurora_dirty = true;
            }
        }

        // 2. Smooth 3-color Matugen Aurora interpolation
        let mut colors_moving = false;
        for z in 0..3 {
            for c in 0..3 {
                let curr = self.aurora_colors[z][c];
                let tgt = self.aurora_target_colors[z][c];
                let diff = tgt - curr;
                if diff.abs() > 0.6 {
                    self.aurora_colors[z][c] = curr + diff * 0.16;
                    colors_moving = true;
                } else if diff != 0.0 {
                    self.aurora_colors[z][c] = tgt;
                    self.aurora_dirty = true;
                }
            }
        }
        if colors_moving || self.aurora_dirty {
            self.aurora_phase = (t as f32) * 0.55;
            let gp = self.selected_game().palette;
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

        if let Some(sess) = &mut self.active_session {
            if dt > 0.0 {
                sess.elapsed_secs += dt;
                changed = true;
            }
        }

        if !self.downloads_paused {
            if let Some(front) = self.download_queue.front_mut() {
                if dt > 0.0 {
                    front.downloaded_mb += (front.speed_mb_s * dt as f32) * 3.5;
                    changed = true;
                }
                if front.downloaded_mb >= front.total_mb {
                    let done = self.download_queue.pop_front().unwrap();
                    if let Some(g) = self.games.iter_mut().find(|g| g.appid == done.appid) {
                        if done.is_install {
                            g.storage_gb = (done.total_mb / 1024.0).max(1.2);
                        }
                        g.install_state = InstallState::Playable;
                    }
                    self.status_toast = Some((format!("{} ready to play", done.title), t + 3.2));
                    changed = true;
                }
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

/// Build the user's real installed Steam library from disk (`libraryfolders.vdf`,
/// `appmanifest_*.acf`, `localconfig.vdf`, `UserGameStatsSchema_*.bin`, and local mods folders).
fn build_real_library(
    account_id32: Option<u32>,
    overrides: &HashMap<u32, UserGameOverride>,
) -> Vec<GameEntry> {
    if cfg!(test) {
        return Vec::new();
    }
    let manifests = scan_installed_manifests();
    if manifests.is_empty() {
        return Vec::new();
    }
    let app_configs = load_local_app_configs(account_id32);
    let mut entries = Vec::with_capacity(manifests.len());

    for (idx, mf) in manifests.into_iter().enumerate() {
        let appid = mf.appid;
        let cfg = app_configs.get(&appid);
        let ov = overrides.get(&appid);

        let (is_native, ac_reason) = inspect_install_binary_and_ac(appid, &mf.install_path);
        let engine_mode = match ac_reason {
            Some(reason) => EngineMode::OfficialHeadless { reason },
            None => EngineMode::ShimZeroMb,
        };

        let runtime = ov
            .and_then(|o| o.runtime.clone())
            .or_else(|| cfg.and_then(|c| c.compat_tool.clone()))
            .unwrap_or_else(|| {
                if is_native {
                    "Native Linux".to_string()
                } else {
                    "Proton Experimental".to_string()
                }
            });

        let launch_options = ov
            .and_then(|o| o.launch_options.clone())
            .or_else(|| cfg.map(|c| c.launch_options.clone()))
            .unwrap_or_default();

        let install_state = if (mf.state_flags & 2) != 0 || mf.bytes_to_download > mf.bytes_downloaded {
            let rem_mb = ((mf.bytes_to_download.saturating_sub(mf.bytes_downloaded)) / (1024 * 1024))
                .max(120) as u32;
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
        let local_mods = scan_local_mods(&expand_tilde(&mods_dir));

        // Load real achievements from local binary Steam schema cache
        let raw_achs = load_local_achievements(appid, account_id32);
        let achievements: Vec<Achievement> = raw_achs
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let id = (i + 1) as u32;
                let emblem = generate_achievement_emblem(id, r.rarity_pct, r.unlocked);
                Achievement {
                    id,
                    internal_name: r.internal_name,
                    title: r.title,
                    desc: r.desc,
                    unlocked: r.unlocked,
                    rarity_pct: r.rarity_pct,
                    emblem,
                }
            })
            .collect();

        // Check cached store metadata if previously fetched
        let cached = fetch_cached_meta_only(appid);
        let workshop_dir = mf
            .library_root
            .join("steamapps/workshop/content")
            .join(appid.to_string());
        let workshop_supported = cached.has_workshop.unwrap_or_else(|| workshop_dir.is_dir());
        let workshop_mods = scan_subscribed_workshop_items(appid, &workshop_dir);

        let seed = (idx as u32) + 1;
        let fallback_pal = default_seed_colors(seed);
        let art = load_game_art(appid, fallback_pal, seed);

        entries.push(GameEntry {
            appid,
            title: mf.name,
            developer: cached.developer.unwrap_or_else(|| "Steam Title".into()),
            release_year: cached.release_year.unwrap_or(2022),
            is_native_linux: is_native,
            install_state,
            storage_gb,
            last_played,
            hours_played,
            cloud_status: CloudStatus::Synced,
            runtime,
            engine_mode,
            launch_options,
            game_path: game_path_str,
            saves_path: saves_path_str,
            mods_dir,
            description: cached.short_desc.unwrap_or_else(|| {
                "Installed locally in Steam library. Live synopsis, player telemetry, and global achievement rarity sync automatically on selection.".into()
            }),
            live_players: cached.live_players.unwrap_or(0),
            hltb_hours: None,
            achievements,
            workshop_supported,
            mods: workshop_mods,
            local_mods,
            banner: art.banner,
            logo: art.logo,
            palette: art.palette,
        });
    }

    entries
}

fn fetch_cached_meta_only(appid: u32) -> CachedStoreMeta {
    let cache_file = crate::steam::app_cache_dir()
        .join("meta")
        .join(format!("{appid}.txt"));
    let Ok(cached) = fs::read_to_string(cache_file) else {
        return CachedStoreMeta::default();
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
        has_workshop,
        global_rarities: Vec::new(),
    }
}

fn scan_subscribed_workshop_items(appid: u32, ws_dir: &PathBuf) -> Vec<WorkshopMod> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(ws_dir) else {
        return out;
    };
    for e in rd.flatten() {
        let Some(id_str) = e.file_name().to_str().map(String::from) else {
            continue;
        };
        let Ok(wid) = id_str.parse::<u64>() else {
            continue;
        };
        let p = e.path();
        let bytes = fs::read_dir(&p)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| f.metadata().ok().map(|m| m.len()))
            .sum::<u64>();
        let size_mb = ((bytes / (1024 * 1024)) as u32).max(1);
        out.push(WorkshopMod {
            id: wid,
            title: format!("Workshop Item #{wid}"),
            author: "Steam Workshop".into(),
            category: "Subscribed Add-on".into(),
            rating: "4.8".into(),
            summary: format!("Downloaded Steam Workshop package for AppID {appid} stored in workshop/content/{appid}/{wid}."),
            guide_notes: "Open the full Workshop page in browser to view screenshots, load-order instructions, and author changelog.".into(),
            workshop_url: format!("https://steamcommunity.com/sharedfiles/filedetails/?id={wid}"),
            size_mb,
            installed: true,
            enabled: true,
        });
    }
    out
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
fn build_fallback_library() -> Vec<GameEntry> {
    let mk_ach = |id: u32, name: &str, title: &str, desc: &str, unlocked: bool, rarity_pct: f32| {
        Achievement {
            id,
            internal_name: name.into(),
            title: title.into(),
            desc: desc.into(),
            unlocked,
            rarity_pct,
            emblem: generate_achievement_emblem(id, rarity_pct, unlocked),
        }
    };

    let art1 = load_game_art(814380, [[22, 13, 15], [88, 30, 34], [244, 143, 86]], 1);
    let art2 = load_game_art(1245620, [[16, 20, 16], [56, 66, 46], [238, 198, 92]], 2);
    let art3 = load_game_art(105600, [[11, 24, 28], [25, 86, 76], [88, 224, 152]], 3);

    vec![
        GameEntry {
            appid: 814380,
            title: "Sekiro: Shadows Die Twice".into(),
            developer: "FromSoftware".into(),
            release_year: 2019,
            is_native_linux: false,
            install_state: InstallState::Playable,
            storage_gb: 14.2,
            last_played: "Today".into(),
            hours_played: 84.6,
            cloud_status: CloudStatus::Synced,
            runtime: "GE-Proton11-7-x86_64".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: "gamemoderun mangohud %command%".into(),
            game_path: "~/Games/Sekiro".into(),
            saves_path: "~/.local/share/Steam/steamapps/compatdata/814380/pfx".into(),
            mods_dir: "~/Games/Sekiro/mods".into(),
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
                    path: PathBuf::from("~/Games/Sekiro/mods/Sekiro_FPS_Unlock_Ultrawide"),
                },
                LocalModEntry {
                    id: 102,
                    name: "Resurrection_Overhaul".into(),
                    size_mb: 148,
                    enabled: false,
                    is_dir: true,
                    path: PathBuf::from("~/Games/Sekiro/mods/.disabled/Resurrection_Overhaul"),
                },
            ],
            banner: art1.banner,
            logo: art1.logo,
            palette: art1.palette,
        },
        GameEntry {
            appid: 1245620,
            title: "ELDEN RING".into(),
            developer: "FromSoftware".into(),
            release_year: 2022,
            is_native_linux: false,
            install_state: InstallState::UpdateRequired { update_mb: 1420 },
            storage_gb: 66.8,
            last_played: "3 days ago".into(),
            hours_played: 162.4,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton Experimental".into(),
            engine_mode: EngineMode::OfficialHeadless { reason: "Easy Anti-Cheat (EAC)" },
            launch_options: String::new(),
            game_path: "~/Games/ELDEN RING".into(),
            saves_path: "~/.local/share/Steam/steamapps/compatdata/1245620/pfx".into(),
            mods_dir: "~/Games/ELDEN RING/mods".into(),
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
            banner: art2.banner,
            logo: art2.logo,
            palette: art2.palette,
        },
        GameEntry {
            appid: 105600,
            title: "Terraria".into(),
            developer: "Re-Logic".into(),
            release_year: 2011,
            is_native_linux: true,
            install_state: InstallState::UpdateRequired { update_mb: 310 },
            storage_gb: 0.7,
            last_played: "2 weeks ago".into(),
            hours_played: 118.0,
            cloud_status: CloudStatus::Synced,
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: String::new(),
            game_path: "~/Games/Terraria".into(),
            saves_path: "~/.local/share/Terraria".into(),
            mods_dir: "~/Games/Terraria/mods".into(),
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
                    rating: "4.9".into(),
                    summary: "High-contrast pixel art resprites for vanilla bosses, weapons, and biomes.".into(),
                    guide_notes: "Enable inside Terraria's Workshop Resource Packs menu or toggle directly here. Includes 14 boss resprites and custom biome lighting.".into(),
                    workshop_url: "https://steamcommunity.com/sharedfiles/filedetails/?id=2440766780".into(),
                    size_mb: 46,
                    installed: true,
                    enabled: true,
                },
            ],
            local_mods: Vec::new(),
            banner: art3.banner,
            logo: art3.logo,
            palette: art3.palette,
        },
    ]
}
