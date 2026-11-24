use crate::art::load_game_art;
use crate::theme::GamePalette;
use rune::{Pixels, TextEdit};
use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;

/// Discover installed Proton / GE-Proton compatibility runtimes from local Steam folders,
/// falling back gracefully if none are found.
pub fn discover_proton_runtimes() -> Vec<String> {
    let mut found = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        let compat_dir = PathBuf::from(&home).join(".local/share/Steam/compatibilitytools.d");
        if let Ok(entries) = fs::read_dir(compat_dir) {
            for e in entries.flatten() {
                if e.path().is_dir() {
                    if let Some(name) = e.file_name().to_str() {
                        found.push(name.to_string());
                    }
                }
            }
        }
    }
    for default in [
        "Proton Experimental",
        "Proton 9.0-4",
        "GE-Proton9-22",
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

#[derive(Clone, Debug)]
pub struct Achievement {
    pub id: u32,
    pub title: &'static str,
    pub desc: &'static str,
    pub unlocked: bool,
    pub rarity_pct: f32,
}

#[derive(Clone, Debug)]
pub struct WorkshopMod {
    pub id: u64,
    pub title: &'static str,
    pub author: &'static str,
    pub category: &'static str,
    pub rating: &'static str,
    pub summary: &'static str,
    pub size_mb: u32,
    pub installed: bool,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct GameEntry {
    pub appid: u32,
    pub title: &'static str,
    pub developer: &'static str,
    pub release_year: u16,
    pub is_native_linux: bool,
    pub install_state: InstallState,
    pub storage_gb: f32,
    pub last_played: &'static str,
    pub hours_played: f32,
    pub cloud_status: CloudStatus,
    pub runtime: String,
    pub engine_mode: EngineMode,
    pub launch_options: String,
    pub game_path: &'static str,
    pub saves_path: &'static str,
    pub description: &'static str,
    pub live_players: u32,
    pub hltb_hours: Option<f32>,
    pub achievements: Vec<Achievement>,
    pub workshop_supported: bool,
    pub mods: Vec<WorkshopMod>,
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

    pub fn installed_mods_count(&self) -> usize {
        self.mods.iter().filter(|m| m.installed).count()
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

pub struct AppState {
    pub games: Vec<GameEntry>,
    pub available_runtimes: Vec<String>,
    pub selected_idx: usize,
    pub tier: ViewTier,
    pub detail_tab: DetailTab,
    pub workshop_filter: WorkshopFilter,
    pub selected_mod_id: Option<u64>,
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
}

impl AppState {
    pub fn new() -> Self {
        let games = build_mock_library();
        let initial_opts = games[0].launch_options.clone();
        let first_mod = games[0].mods.first().map(|m| m.id);
        Self {
            games,
            available_runtimes: discover_proton_runtimes(),
            selected_idx: 0,
            tier: ViewTier::Tier1,
            detail_tab: DetailTab::Overview,
            workshop_filter: WorkshopFilter::Installed,
            selected_mod_id: first_mod,
            filter: FilterMode::All,
            search: TextEdit::new(""),
            offline_mode: false,
            downloads_paused: false,
            download_queue: VecDeque::new(),
            active_session: None,
            editing_launch_opts: false,
            launch_opts_input: TextEdit::new(&initial_opts),
            proton_picker_open: false,
            status_toast: None,
            last_poll_t: 0.0,
        }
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
            self.proton_picker_open = false;
            self.launch_opts_input = TextEdit::new(&self.games[idx].launch_options);
            self.selected_mod_id = self.games[idx].mods.first().map(|m| m.id);
        }
    }

    pub fn open_tier2(&mut self, idx: usize) {
        self.select_game(idx);
        self.detail_tab = DetailTab::Overview;
        self.tier = ViewTier::Tier2;
    }

    pub fn back_to_tier1(&mut self) {
        self.tier = ViewTier::Tier1;
        self.editing_launch_opts = false;
        self.proton_picker_open = false;
    }

    /// Returns `Some(0)` if actively downloading ("current"),
    /// or `Some(n)` for queue position `n` (`1`, `2`, `3`...).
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
        let title = game.title.to_string();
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
        let title = game.title;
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
        self.active_session = Some(ActiveSession {
            title: game.title.to_string(),
            engine_label,
            pid: 41000 + (game.appid % 9000),
            elapsed_secs: 0.0,
            vram_mb: 3420 + (game.appid % 2100),
        });
        self.toast(format!("Launched {} via {}", game.title, engine_label));
    }

    pub fn terminate_session(&mut self) {
        if let Some(sess) = self.active_session.take() {
            self.toast(format!(
                "Closed {} — Steam daemon reclaimed (0 MB idle)",
                sess.title
            ));
        }
    }

    pub fn toggle_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.enabled = !m.enabled;
            }
        }
    }

    pub fn install_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut installed_title = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.installed = true;
                m.enabled = true;
                installed_title = Some(m.title);
            }
        }
        if let Some(t) = installed_title {
            self.toast(format!("Installed mod: {t}"));
        }
    }

    pub fn uninstall_mod(&mut self, mod_id: u64) {
        let idx = self.selected_idx;
        let mut removed_title = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(m) = game.mods.iter_mut().find(|m| m.id == mod_id) {
                m.installed = false;
                m.enabled = false;
                removed_title = Some(m.title);
            }
        }
        if let Some(t) = removed_title {
            self.toast(format!("Uninstalled mod: {t}"));
        }
    }

    pub fn save_launch_options(&mut self) {
        let idx = self.selected_idx;
        let opts = self.launch_opts_input.text.trim().to_string();
        if let Some(game) = self.games.get_mut(idx) {
            game.launch_options = opts;
        }
        self.editing_launch_opts = false;
        self.toast("Saved launch options".to_string());
    }

    pub fn set_proton_version(&mut self, version: String) {
        let idx = self.selected_idx;
        if let Some(game) = self.games.get_mut(idx) {
            game.runtime = version.clone();
        }
        self.proton_picker_open = false;
        self.toast(format!("Runtime set to {version}"));
    }

    pub fn toast(&mut self, msg: String) {
        self.status_toast = Some((msg, self.last_poll_t + 3.2));
    }

    pub fn total_installed_gb(&self) -> f32 {
        self.games.iter().filter(|g| g.is_installed()).map(|g| g.storage_gb).sum()
    }

    /// Frame tick driven by Rune's `poll` callback.
    pub fn tick(&mut self, t: f64) -> bool {
        let dt = if self.last_poll_t == 0.0 {
            0.0
        } else {
            (t - self.last_poll_t).clamp(0.0, 0.25)
        };
        self.last_poll_t = t;

        let mut changed = false;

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

pub fn format_players(n: u32) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f32 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{},{:03}", n / 1_000, n % 1_000)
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

fn make_game(
    appid: u32,
    title: &'static str,
    developer: &'static str,
    release_year: u16,
    is_native_linux: bool,
    install_state: InstallState,
    storage_gb: f32,
    last_played: &'static str,
    hours_played: f32,
    cloud_status: CloudStatus,
    runtime: &'static str,
    engine_mode: EngineMode,
    launch_options: &'static str,
    game_path: &'static str,
    saves_path: &'static str,
    description: &'static str,
    live_players: u32,
    hltb_hours: Option<f32>,
    achievements: Vec<Achievement>,
    workshop_supported: bool,
    mods: Vec<WorkshopMod>,
    fallback_colors: [[u8; 3]; 3],
    seed: u32,
) -> GameEntry {
    let art = load_game_art(appid, fallback_colors, seed);
    GameEntry {
        appid,
        title,
        developer,
        release_year,
        is_native_linux,
        install_state,
        storage_gb,
        last_played,
        hours_played,
        cloud_status,
        runtime: runtime.into(),
        engine_mode,
        launch_options: launch_options.into(),
        game_path,
        saves_path,
        description,
        live_players,
        hltb_hours,
        achievements,
        workshop_supported,
        mods,
        banner: art.banner,
        logo: art.logo,
        palette: art.palette,
    }
}

fn build_mock_library() -> Vec<GameEntry> {
    vec![
        make_game(
            814380,
            "Sekiro: Shadows Die Twice",
            "FromSoftware",
            2019,
            false,
            InstallState::Playable,
            14.2,
            "Today",
            84.6,
            CloudStatus::Synced,
            "GE-Proton11-7-x86_64",
            EngineMode::ShimZeroMb,
            "gamemoderun mangohud %command%",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Sekiro",
            "~/.local/share/Steam/steamapps/compatdata/814380/pfx/drive_c/users/steamuser/AppData/Roaming/Sekiro",
            "Carve your own clever path to vengeance in Sengoku-era Japan. Precision deflections, prosthetic tools, and pure single-player posture combat.",
            7842,
            Some(30.0),
            vec![
                Achievement { id: 1, title: "Sword Saint, Isshin Ashina", desc: "Defeated Sword Saint Isshin Ashina at the silver-grass field.", unlocked: true, rarity_pct: 28.4 },
                Achievement { id: 2, title: "Gyoubu Masataka Oniwa", desc: "Defeated Gyoubu the Demon at the Ashina Castle gate.", unlocked: true, rarity_pct: 61.2 },
                Achievement { id: 3, title: "Master of the Prosthetic", desc: "Upgraded all Prosthetic Tools to their pinnacle forms.", unlocked: true, rarity_pct: 19.7 },
                Achievement { id: 4, title: "Height of Technique", desc: "Acquired all skills across Ashina, Shinobi, and Senpou arts.", unlocked: false, rarity_pct: 12.1 },
                Achievement { id: 5, title: "Man Without Equal", desc: "Defeated all bosses across every memory remnant.", unlocked: false, rarity_pct: 10.4 },
                Achievement { id: 6, title: "Sekiro", desc: "All achievements unlocked.", unlocked: false, rarity_pct: 9.8 },
            ],
            false,
            vec![
                WorkshopMod { id: 101, title: "Sekiro FPS Unlock & Ultrawide", author: "uberhalit", category: "Engine & Display", rating: "4.9", summary: "Removes the 60 FPS cap, adds 21:9/32:9 aspect ratio support, and borderless fullscreen.", size_mb: 4, installed: true, enabled: true },
                WorkshopMod { id: 102, title: "Resurrection Combat Overhaul", author: "Vash", category: "Gameplay", rating: "4.8", summary: "Expands enemy AI movesets, mini-boss encounters, and deflection chains without breaking balance.", size_mb: 148, installed: true, enabled: false },
                WorkshopMod { id: 103, title: "Boss Rush Reflection Arena", author: "Zullie", category: "Modes", rating: "4.7", summary: "Direct boss rematch menu with instant loadout switching and zero loading screens.", size_mb: 32, installed: false, enabled: false },
                WorkshopMod { id: 104, title: "Minimalist Ashina HUD", author: "Kuro", category: "Interface", rating: "4.8", summary: "Auto-hides vitality bars outside active combat and sharpens posture indicators.", size_mb: 6, installed: false, enabled: false },
            ],
            [[22, 13, 15], [88, 30, 34], [244, 143, 86]],
            1,
        ),
        make_game(
            1245620,
            "ELDEN RING",
            "FromSoftware",
            2022,
            false,
            InstallState::UpdateRequired { update_mb: 1420 },
            66.8,
            "3 days ago",
            162.4,
            CloudStatus::Synced,
            "Proton Experimental",
            EngineMode::OfficialHeadless { reason: "Easy Anti-Cheat (EAC)" },
            "gamescope -W 2560 -H 1440 -r 144 -- %command%",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/ELDEN RING",
            "~/.local/share/Steam/steamapps/compatdata/1245620/pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing",
            "Rise, Tarnished, and be guided by grace to brandish the power of the Elden Ring and become an Elden Lord in the Lands Between.",
            46910,
            Some(60.0),
            vec![
                Achievement { id: 1, title: "Shardbearer Malenia", desc: "Defeated Malenia, Blade of Miquella at the Haligtree roots.", unlocked: true, rarity_pct: 34.9 },
                Achievement { id: 2, title: "Starscourge Radahn", desc: "Defeated Starscourge Radahn in the Caelid wilds.", unlocked: true, rarity_pct: 58.3 },
                Achievement { id: 3, title: "Age of the Stars", desc: "Achieved the Age of the Stars ending with Ranni.", unlocked: true, rarity_pct: 27.6 },
                Achievement { id: 4, title: "Lord of Frenzied Flame", desc: "Embraced the Three Fingers beneath Leyndell.", unlocked: false, rarity_pct: 16.2 },
                Achievement { id: 5, title: "Legendary Armaments", desc: "Acquired all nine legendary armaments.", unlocked: false, rarity_pct: 14.0 },
                Achievement { id: 6, title: "Elden Ring", desc: "Obtained all achievements across the Lands Between.", unlocked: false, rarity_pct: 10.7 },
            ],
            false,
            vec![
                WorkshopMod { id: 201, title: "Seamless Co-op", author: "LukeYui", category: "Multiplayer", rating: "5.0", summary: "Play from tutorial to final boss in continuous co-op sessions without fog barriers.", size_mb: 18, installed: true, enabled: true },
                WorkshopMod { id: 202, title: "The Convergence", author: "ConvergenceTeam", category: "Overhaul", rating: "4.9", summary: "Adds 27 custom starting classes, reworked dungeons, and hundreds of spells.", size_mb: 2400, installed: false, enabled: false },
                WorkshopMod { id: 203, title: "Ultrawide & Frame Pacing Fix", author: "Flawless", category: "Engine", rating: "4.8", summary: "Removes black pillarboxes on 21:9 displays and unlocks refresh rate.", size_mb: 5, installed: false, enabled: false },
            ],
            [[16, 20, 16], [56, 66, 46], [238, 198, 92]],
            2,
        ),
        make_game(
            105600,
            "Terraria",
            "Re-Logic",
            2011,
            true,
            InstallState::UpdateRequired { update_mb: 310 },
            0.7,
            "2 weeks ago",
            118.0,
            CloudStatus::Synced,
            "Native Linux",
            EngineMode::ShimZeroMb,
            "",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Terraria",
            "~/.local/share/Terraria",
            "Dig, fight, explore, build! The very world is at your fingertips as you fight for survival, fortune, and glory in a procedural 2D world.",
            31240,
            Some(51.5),
            vec![
                Achievement { id: 1, title: "Champion of Terraria", desc: "Defeated the Moon Lord.", unlocked: true, rarity_pct: 26.8 },
                Achievement { id: 2, title: "Slayer of Worlds", desc: "Defeated every boss in Terraria.", unlocked: true, rarity_pct: 22.1 },
                Achievement { id: 3, title: "Mecha Mayhem", desc: "Defeated all three Mechanical Bosses simultaneously.", unlocked: true, rarity_pct: 18.4 },
                Achievement { id: 4, title: "Supreme Helper Minion!", desc: "Completed 200 Angler quests.", unlocked: false, rarity_pct: 3.9 },
            ],
            true,
            vec![
                WorkshopMod { id: 301, title: "Calamity Texture Pack", author: "CalamityTeam", category: "Visuals", rating: "4.9", summary: "High-contrast pixel art resprites for vanilla bosses, armor sets, and biomes.", size_mb: 46, installed: true, enabled: true },
                WorkshopMod { id: 302, title: "Foundry Dark Minimal UI", author: "Lumen", category: "Interface", rating: "4.8", summary: "Replaces inventory slots and hotbars with a sleek obsidian frame.", size_mb: 9, installed: true, enabled: true },
                WorkshopMod { id: 303, title: "Stormdark Atmospheric Audio", author: "Nyx", category: "Audio", rating: "4.7", summary: "Ambient rain, cavern reverb, and orchestral boss transitions.", size_mb: 28, installed: false, enabled: false },
            ],
            [[11, 24, 28], [25, 86, 76], [88, 224, 152]],
            3,
        ),
        make_game(
            367520,
            "Hollow Knight",
            "Team Cherry",
            2017,
            true,
            InstallState::Playable,
            7.5,
            "Yesterday",
            54.2,
            CloudStatus::Synced,
            "Native Linux",
            EngineMode::ShimZeroMb,
            "",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Hollow Knight",
            "~/.config/unity3d/Team Cherry/Hollow Knight",
            "Descend into Hallownest — a vast ruined subterranean kingdom of insects and heroes rendered in hand-drawn 2D frame animation.",
            11650,
            Some(27.0),
            vec![
                Achievement { id: 1, title: "Dream No More", desc: "Defeat the Radiance and consume the infection.", unlocked: true, rarity_pct: 21.4 },
                Achievement { id: 2, title: "Pure Completion", desc: "Achieve 112% game completion and finish the game.", unlocked: true, rarity_pct: 13.8 },
                Achievement { id: 3, title: "Embrace the Void", desc: "Ascend the Pantheon of Hallownest.", unlocked: false, rarity_pct: 4.3 },
                Achievement { id: 4, title: "Steel Heart", desc: "100% completion in Steel Soul mode.", unlocked: false, rarity_pct: 5.1 },
            ],
            false,
            vec![
                WorkshopMod { id: 401, title: "Benchwarp & Fast Travel", author: "Homothety", category: "Utility", rating: "4.9", summary: "Instant warp between discovered benches across Hallownest.", size_mb: 2, installed: true, enabled: true },
                WorkshopMod { id: 402, title: "CustomKnight Sprite Loader", author: "Prashant", category: "Skins", rating: "4.8", summary: "Hot-reload custom Knight cloak and nail sprite sheets.", size_mb: 14, installed: false, enabled: false },
            ],
            [[10, 14, 28], [32, 48, 86], [136, 188, 255]],
            4,
        ),
        make_game(
            1091500,
            "Cyberpunk 2077",
            "CD PROJEKT RED",
            2020,
            false,
            InstallState::Playable,
            72.8,
            "3 days ago",
            91.5,
            CloudStatus::Synced,
            "GE-Proton11-7-x86_64",
            EngineMode::ShimZeroMb,
            "--launcher-skip -skipStartScreen",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Cyberpunk 2077",
            "~/.local/share/Steam/steamapps/compatdata/1091500/pfx/drive_c/users/steamuser/Saved Games/CD Projekt Red/Cyberpunk 2077",
            "An open-world action-adventure story set in Night City, a megalopolis obsessed with power, glamour, and body modification.",
            34210,
            Some(25.5),
            vec![
                Achievement { id: 1, title: "The Star", desc: "Left Night City with the Aldecaldos.", unlocked: true, rarity_pct: 22.3 },
                Achievement { id: 2, title: "City of Dreams", desc: "Completed all gigs and NCPD scanner hustles in Watson.", unlocked: true, rarity_pct: 48.0 },
                Achievement { id: 3, title: "Never Fade Away", desc: "Reunited Samurai for one final performance.", unlocked: false, rarity_pct: 6.1 },
            ],
            false,
            vec![
                WorkshopMod { id: 801, title: "Cyber Engine Tweaks", author: "yamashi", category: "Framework", rating: "5.0", summary: "Scripting framework, Lua console, and engine performance patches.", size_mb: 18, installed: true, enabled: true },
                WorkshopMod { id: 802, title: "Limited HUD Auto-Fade", author: "djkovrik", category: "Interface", rating: "4.9", summary: "Hides minimap and quest markers while exploring on foot.", size_mb: 4, installed: true, enabled: true },
            ],
            [[14, 14, 28], [62, 20, 74], [252, 238, 10]],
            8,
        ),
        make_game(
            524220,
            "NieR:Automata",
            "PlatinumGames",
            2017,
            false,
            InstallState::Playable,
            48.1,
            "Last week",
            43.5,
            CloudStatus::Synced,
            "GE-Proton11-7-x86_64",
            EngineMode::ShimZeroMb,
            "MANGOHUD=1 %command%",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/NieRAutomata",
            "~/.local/share/Steam/steamapps/compatdata/524220/pfx/drive_c/users/steamuser/Documents/My Games/NieR_Automata",
            "Humanity has been driven from Earth by mechanical beings from another world. YoRHa android units 2B, 9S, and A2 descend to reclaim the planet.",
            2890,
            Some(21.0),
            vec![
                Achievement { id: 1, title: "Final Words (Ending E)", desc: "Thank you for playing.", unlocked: true, rarity_pct: 31.2 },
                Achievement { id: 2, title: "Meaningless Code", desc: "Achieved Ending C or D.", unlocked: true, rarity_pct: 42.5 },
                Achievement { id: 3, title: "Transcendent Being", desc: "All endings A through Z discovered.", unlocked: false, rarity_pct: 15.1 },
            ],
            false,
            vec![
                WorkshopMod { id: 501, title: "GPUnity 4K Texture Overhaul", author: "GPUnity", category: "Visuals", rating: "4.9", summary: "High-resolution environment and character textures across City Ruins.", size_mb: 1620, installed: true, enabled: true },
            ],
            [[20, 19, 17], [78, 73, 62], [220, 212, 188]],
            5,
        ),
        make_game(
            1113560,
            "NieR Replicant ver.1.2247",
            "Toylogic / Square Enix",
            2021,
            false,
            InstallState::Playable,
            25.4,
            "2 weeks ago",
            36.8,
            CloudStatus::Synced,
            "GE-Proton11-7-x86_64",
            EngineMode::ShimZeroMb,
            "%command%",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/NieR Replicant",
            "~/.local/share/Steam/steamapps/compatdata/1113560/pfx/drive_c/users/steamuser/Documents/My Games/NieR Replicant",
            "Discover the one-of-a-kind prequel to NieR:Automata. A kind young man sets out with Grimoire Weiss to save his sister Yonah from the Black Scrawl.",
            1420,
            Some(28.5),
            vec![
                Achievement { id: 1, title: "The Book of Legend", desc: "Grimoire Weiss joined your party.", unlocked: true, rarity_pct: 84.0 },
                Achievement { id: 2, title: "e8a898e686b6e382b5", desc: "Completed Ending E.", unlocked: false, rarity_pct: 21.4 },
            ],
            false,
            vec![],
            [[18, 22, 26], [62, 74, 82], [186, 212, 224]],
            11,
        ),
        make_game(
            1533420,
            "Neon White",
            "Angel Matrix",
            2022,
            false,
            InstallState::Playable,
            5.8,
            "Last month",
            19.4,
            CloudStatus::Synced,
            "Proton 9.0-4",
            EngineMode::ShimZeroMb,
            "",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Neon White",
            "~/.local/share/Steam/steamapps/compatdata/1533420/pfx/drive_c/users/steamuser/AppData/LocalLow/Angel Matrix/Neon White",
            "A lightning-fast first-person speedrunning action game about exterminating demons in Heaven by sacrificing Soul Cards for movement bursts.",
            610,
            Some(11.5),
            vec![
                Achievement { id: 1, title: "Ace Hunter", desc: "Earned Ace medals on every mission.", unlocked: true, rarity_pct: 18.2 },
            ],
            false,
            vec![],
            [[14, 24, 38], [38, 88, 146], [96, 224, 255]],
            12,
        ),
        make_game(
            1144200,
            "Ready or Not",
            "VOID Interactive",
            2023,
            false,
            InstallState::UpdateRequired { update_mb: 2180 },
            51.2,
            "3 weeks ago",
            41.0,
            CloudStatus::Failed { reason: "Sync Conflict" },
            "Proton Experimental",
            EngineMode::ShimZeroMb,
            "-dx12",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Ready Or Not",
            "~/.local/share/Steam/steamapps/compatdata/1144200/pfx/drive_c/users/steamuser/AppData/Local/ReadyOrNot",
            "An intense, tactical first-person shooter that depicts a modern-day world in which SWAT police units are called to defuse hostile situations.",
            12490,
            Some(16.0),
            vec![
                Achievement { id: 1, title: "The Hermit", desc: "Completed Ironman mode without losing a single officer.", unlocked: false, rarity_pct: 2.4 },
            ],
            false,
            vec![
                WorkshopMod { id: 901, title: "No Crack for AI — Realistic Reflexes", author: "Sniper", category: "AI Balance", rating: "4.9", summary: "Tones down suspect wall-tracking reaction time to realistic human thresholds.", size_mb: 2, installed: true, enabled: true },
            ],
            [[16, 15, 18], [58, 36, 36], [234, 92, 74]],
            13,
        ),
        make_game(
            108600,
            "Project Zomboid",
            "The Indie Stone",
            2013,
            true,
            InstallState::Playable,
            6.4,
            "1 month ago",
            63.0,
            CloudStatus::LocalOnly,
            "Native Linux",
            EngineMode::ShimZeroMb,
            "-Xmx8g",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/ProjectZomboid",
            "~/Zomboid/Saves",
            "The ultimate zombie survival RPG. Loot, build, craft, fight, farm, and fish in a struggle to survive across Knox Country.",
            24810,
            Some(85.0),
            vec![],
            true,
            vec![
                WorkshopMod { id: 951, title: "Common Sense QoL", author: "BitBraven", category: "Gameplay", rating: "5.0", summary: "Pry open doors with crowbars, clean bandages, and intuitive crafting tweaks.", size_mb: 8, installed: true, enabled: true },
                WorkshopMod { id: 952, title: "Minimal Display Bars", author: "ATPHHe", category: "Interface", rating: "4.9", summary: "Compact status bars for hunger, endurance, and fatigue.", size_mb: 3, installed: true, enabled: true },
            ],
            [[15, 22, 18], [46, 68, 52], [142, 204, 112]],
            14,
        ),
        make_game(
            1145360,
            "Hades",
            "Supergiant Games",
            2020,
            false,
            InstallState::UpdateRequired { update_mb: 680 },
            11.4,
            "5 days ago",
            71.8,
            CloudStatus::Synced,
            "Proton 9.0-4",
            EngineMode::ShimZeroMb,
            "",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Hades",
            "~/.local/share/Steam/steamapps/compatdata/1145360/pfx/drive_c/users/steamuser/Documents/Saved Games/Hades",
            "Defy the god of the dead as you hack and slash out of the Underworld in this rogue-like dungeon crawler from Supergiant Games.",
            9410,
            Some(23.0),
            vec![
                Achievement { id: 1, title: "Is There No Escape?", desc: "Cleared Tartarus, Asphodel, Elysium, and defeated Hades.", unlocked: true, rarity_pct: 54.0 },
                Achievement { id: 2, title: "Family Reunion", desc: "Completed the epilogue feast with the Olympians.", unlocked: true, rarity_pct: 18.2 },
                Achievement { id: 3, title: "Skelly's Last Lamentations", desc: "Cleared the surface at 32 Heat Pact of Punishment.", unlocked: false, rarity_pct: 9.4 },
            ],
            true,
            vec![
                WorkshopMod { id: 601, title: "Pony's Quality of Life", author: "PonyWarrior", category: "QoL", rating: "4.9", summary: "Chamber reward previews, fishing indicator, and keepsake presets.", size_mb: 7, installed: true, enabled: true },
            ],
            [[26, 10, 14], [116, 26, 38], [255, 118, 66]],
            6,
        ),
        make_game(
            730,
            "Counter-Strike 2",
            "Valve",
            2023,
            true,
            InstallState::Playable,
            38.4,
            "4 days ago",
            312.0,
            CloudStatus::Synced,
            "Native Linux",
            EngineMode::OfficialHeadless { reason: "Valve Anti-Cheat (VAC)" },
            "-novid -high",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Counter-Strike Global Offensive",
            "~/.local/share/Steam/userdata/730/local/cfg",
            "Built on Source 2, Counter-Strike 2 delivers tactical 5v5 competitive matches with volumetric reactive smoke and sub-tick precision.",
            942180,
            None,
            vec![
                Achievement { id: 1, title: "A New Beginning", desc: "Completed a match in Counter-Strike 2.", unlocked: true, rarity_pct: 79.4 },
            ],
            true,
            vec![
                WorkshopMod { id: 701, title: "Aim Botz — Reflex Arena", author: "uLLeticaL", category: "Training", rating: "5.0", summary: "360-degree warmup arena with moving targets, peek walls, and spray metrics.", size_mb: 94, installed: true, enabled: true },
            ],
            [[16, 22, 34], [48, 68, 104], [248, 174, 52]],
            7,
        ),
        make_game(
            1227690,
            "Severed Steel",
            "Greylock Studio",
            2021,
            false,
            InstallState::Playable,
            4.1,
            "2 months ago",
            14.0,
            CloudStatus::Synced,
            "Proton 9.0-4",
            EngineMode::ShimZeroMb,
            "",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/Severed Steel",
            "~/.local/share/Steam/steamapps/compatdata/1227690/pfx",
            "A stylish single-player FPS featuring a fluid stunt system, destructible voxel environments, loads of bullet time, and a dark electronic soundtrack.",
            190,
            Some(4.5),
            vec![],
            true,
            vec![],
            [[18, 12, 28], [64, 24, 92], [244, 72, 164]],
            15,
        ),
        make_game(
            413150,
            "Stardew Valley",
            "ConcernedApe",
            2016,
            true,
            InstallState::Uninstalled { install_mb: 640 },
            0.0,
            "5 months ago",
            38.2,
            CloudStatus::LocalOnly,
            "Native Linux",
            EngineMode::ShimZeroMb,
            "",
            "~/.local/share/Steam/steamapps/common/Stardew Valley",
            "~/.config/StardewValley/Saves",
            "You've inherited your grandfather's old farm plot in Stardew Valley. Armed with hand-me-down tools and a few coins, you set out to begin your new life.",
            61540,
            Some(53.0),
            vec![],
            true,
            vec![],
            [[14, 28, 24], [42, 92, 64], [244, 196, 84]],
            9,
        ),
        make_game(
            292030,
            "The Witcher 3: Wild Hunt",
            "CD PROJEKT RED",
            2015,
            false,
            InstallState::Uninstalled { install_mb: 58400 },
            0.0,
            "Last year",
            127.0,
            CloudStatus::Synced,
            "Proton Experimental",
            EngineMode::ShimZeroMb,
            "--launcher-skip",
            "/mnt/nvme_crucial/SteamLibrary/steamapps/common/The Witcher 3",
            "~/.local/share/Steam/steamapps/compatdata/292030/pfx/drive_c/users/steamuser/Documents/The Witcher 3/gamesaves",
            "You are Geralt of Rivia, mercenary monster slayer. Before you stands a war-torn, monster-infested continent you can explore at will.",
            18420,
            Some(51.5),
            vec![],
            true,
            vec![],
            [[18, 16, 22], [68, 42, 48], [218, 86, 74]],
            10,
        ),
    ]
}
