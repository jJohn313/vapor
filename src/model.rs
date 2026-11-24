use crate::art::load_or_generate_banner;
use rune::{Pixels, TextEdit};
use std::collections::VecDeque;

pub const PROTON_VERSIONS: &[&str] = &[
    "Proton-GE 9-22",
    "Proton Experimental",
    "Proton 9.0-4",
    "Proton 8.0-5",
    "Native Linux",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewTier {
    Tier1,
    Tier2,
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
}

impl CloudStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Synced => "Synced",
            Self::LocalOnly => "Local Only",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Achievement {
    pub id: u32,
    pub title: &'static str,
    pub unlocked: bool,
    pub rarity_pct: f32,
}

#[derive(Clone, Debug)]
pub struct WorkshopMod {
    pub id: u64,
    pub title: &'static str,
    pub author: &'static str,
    pub size_mb: u32,
    pub enabled: bool,
}

#[derive(Clone)]
pub struct GameEntry {
    pub appid: u32,
    pub title: &'static str,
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
    pub catalog_mods: Vec<(&'static str, &'static str, u32)>,
    pub banner: Pixels,
}

impl GameEntry {
    pub fn is_installed(&self) -> bool {
        !matches!(self.install_state, InstallState::Uninstalled { .. })
    }

    pub fn unlocked_count(&self) -> usize {
        self.achievements.iter().filter(|a| a.unlocked).count()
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
    pub selected_idx: usize,
    pub tier: ViewTier,
    pub filter: FilterMode,
    pub search: TextEdit,
    pub offline_mode: bool,
    pub download_queue: VecDeque<DownloadJob>,
    pub active_session: Option<ActiveSession>,
    pub editing_launch_opts: bool,
    pub launch_opts_input: TextEdit,
    pub proton_picker_open: bool,
    pub workshop_drawer_open: bool,
    pub status_toast: Option<(String, f64)>,
    pub last_poll_t: f64,
}

impl AppState {
    pub fn new() -> Self {
        let games = build_mock_library();
        let initial_opts = games[0].launch_options.clone();
        Self {
            games,
            selected_idx: 0,
            tier: ViewTier::Tier1,
            filter: FilterMode::All,
            search: TextEdit::new(""),
            offline_mode: false,
            download_queue: VecDeque::new(),
            active_session: None,
            editing_launch_opts: false,
            launch_opts_input: TextEdit::new(&initial_opts),
            proton_picker_open: false,
            workshop_drawer_open: false,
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
            self.workshop_drawer_open = false;
            self.launch_opts_input = TextEdit::new(&self.games[idx].launch_options);
        }
    }

    pub fn open_tier2(&mut self, idx: usize) {
        self.select_game(idx);
        self.tier = ViewTier::Tier2;
    }

    pub fn back_to_tier1(&mut self) {
        self.tier = ViewTier::Tier1;
        self.editing_launch_opts = false;
        self.proton_picker_open = false;
        self.workshop_drawer_open = false;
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
        let speed = 58.0 + ((game.appid % 27) as f32);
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
            self.toast(format!("Started downloading {title}"));
        } else {
            self.toast(format!("Queued {title} (#{pos} in queue)"));
        }
    }

    pub fn cancel_current_download(&mut self) {
        if let Some(job) = self.download_queue.pop_front() {
            self.toast(format!("Cancelled download: {}", job.title));
        }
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

    pub fn subscribe_catalog_mod(&mut self, catalog_idx: usize) {
        let idx = self.selected_idx;
        let mut added_title = None;
        if let Some(game) = self.games.get_mut(idx) {
            if let Some(&(title, author, size_mb)) = game.catalog_mods.get(catalog_idx) {
                let already = game.mods.iter().any(|m| m.title == title);
                if !already {
                    let next_id = 900_000 + (game.mods.len() as u64) + 1;
                    game.mods.push(WorkshopMod {
                        id: next_id,
                        title,
                        author,
                        size_mb,
                        enabled: true,
                    });
                    added_title = Some(title.to_string());
                }
            }
        }
        if let Some(t) = added_title {
            self.toast(format!("Subscribed to mod: {t}"));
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

    pub fn set_proton_version(&mut self, version: &str) {
        let idx = self.selected_idx;
        if let Some(game) = self.games.get_mut(idx) {
            game.runtime = version.to_string();
        }
        self.proton_picker_open = false;
        self.toast(format!("Runtime set to {version}"));
    }

    pub fn toast(&mut self, msg: String) {
        self.status_toast = Some((msg, self.last_poll_t + 3.2));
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

        if let Some(front) = self.download_queue.front_mut() {
            if dt > 0.0 {
                // Smooth mock transfer rate so the top progress strip visibly advances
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
                self.status_toast = Some((
                    format!("{} ready to play", done.title),
                    t + 3.2,
                ));
                changed = true;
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

fn build_mock_library() -> Vec<GameEntry> {
    vec![
        GameEntry {
            appid: 814380,
            title: "Sekiro: Shadows Die Twice",
            install_state: InstallState::Playable,
            storage_gb: 14.2,
            last_played: "Today",
            hours_played: 84.6,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton-GE 9-22".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: "gamemoderun mangohud %command%".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/Sekiro",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/814380/pfx/drive_c/users/steamuser/AppData/Roaming/Sekiro",
            description: "Carve your own clever path to vengeance in Sengoku-era Japan. Precision deflections, prosthetic tools, and zero-clutter single-player combat.",
            live_players: 7842,
            hltb_hours: Some(30.0),
            achievements: vec![
                Achievement { id: 1, title: "Sword Saint, Isshin Ashina", unlocked: true, rarity_pct: 28.4 },
                Achievement { id: 2, title: "Gyoubu Masataka Oniwa", unlocked: true, rarity_pct: 61.2 },
                Achievement { id: 3, title: "Master of the Prosthetic", unlocked: true, rarity_pct: 19.7 },
                Achievement { id: 4, title: "Height of Technique", unlocked: false, rarity_pct: 12.1 },
                Achievement { id: 5, title: "Man Without Equal", unlocked: false, rarity_pct: 10.4 },
                Achievement { id: 6, title: "Sekiro (All Achievements)", unlocked: false, rarity_pct: 9.8 },
            ],
            workshop_supported: false,
            mods: vec![
                WorkshopMod { id: 101, title: "Sekiro FPS Unlock & More", author: "uberhalit", size_mb: 4, enabled: true },
                WorkshopMod { id: 102, title: "Resurrection Overhaul", author: "Vash", size_mb: 148, enabled: false },
            ],
            catalog_mods: vec![
                ("Boss Rush Arena", "Zullie", 32),
                ("Minimalist HUD", "Kuro", 6),
            ],
            banner: load_or_generate_banner(814380, [[22, 14, 18], [88, 30, 34], [244, 143, 86]], 1),
        },
        GameEntry {
            appid: 1245620,
            title: "ELDEN RING",
            install_state: InstallState::UpdateRequired { update_mb: 1420 },
            storage_gb: 66.8,
            last_played: "3 days ago",
            hours_played: 162.4,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton Experimental".into(),
            engine_mode: EngineMode::OfficialHeadless { reason: "Easy Anti-Cheat (EAC)" },
            launch_options: "gamescope -W 2560 -H 1440 -r 144 -- %command%".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/ELDEN RING",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/1245620/pfx/drive_c/users/steamuser/AppData/Roaming/EldenRing",
            description: "Rise, Tarnished, and be guided by grace to brandish the power of the Elden Ring and become an Elden Lord in the Lands Between.",
            live_players: 46910,
            hltb_hours: Some(60.0),
            achievements: vec![
                Achievement { id: 1, title: "Shardbearer Malenia", unlocked: true, rarity_pct: 34.9 },
                Achievement { id: 2, title: "Starscourge Radahn", unlocked: true, rarity_pct: 58.3 },
                Achievement { id: 3, title: "Age of the Stars", unlocked: true, rarity_pct: 27.6 },
                Achievement { id: 4, title: "Lord of Frenzied Flame", unlocked: false, rarity_pct: 16.2 },
                Achievement { id: 5, title: "Legendary Armaments", unlocked: false, rarity_pct: 14.0 },
                Achievement { id: 6, title: "Elden Ring", unlocked: false, rarity_pct: 10.7 },
            ],
            workshop_supported: false,
            mods: vec![
                WorkshopMod { id: 201, title: "Seamless Co-op", author: "LukeYui", size_mb: 18, enabled: true },
            ],
            catalog_mods: vec![
                ("Ultrawide HUD Fix", "Flawless", 5),
                ("Convergence Mod", "ConvergenceTeam", 2400),
            ],
            banner: load_or_generate_banner(1245620, [[16, 20, 18], [56, 66, 46], [238, 198, 92]], 2),
        },
        GameEntry {
            appid: 105600,
            title: "Terraria",
            install_state: InstallState::UpdateRequired { update_mb: 310 },
            storage_gb: 0.7,
            last_played: "2 weeks ago",
            hours_played: 118.0,
            cloud_status: CloudStatus::Synced,
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: String::new(),
            game_path: "~/.local/share/Steam/steamapps/common/Terraria",
            saves_path: "~/.local/share/Terraria",
            description: "Dig, fight, explore, build! The very world is at your fingertips as you fight for survival, fortune, and glory in a procedural 2D sandbox.",
            live_players: 31240,
            hltb_hours: Some(51.5),
            achievements: vec![
                Achievement { id: 1, title: "Champion of Terraria", unlocked: true, rarity_pct: 26.8 },
                Achievement { id: 2, title: "Slayer of Worlds", unlocked: true, rarity_pct: 22.1 },
                Achievement { id: 3, title: "Mecha Mayhem", unlocked: true, rarity_pct: 18.4 },
                Achievement { id: 4, title: "Supreme Helper Minion!", unlocked: false, rarity_pct: 3.9 },
                Achievement { id: 5, title: "And Good Riddance!", unlocked: false, rarity_pct: 4.7 },
                Achievement { id: 6, title: "Dead Men Tell No Tales", unlocked: false, rarity_pct: 14.5 },
            ],
            workshop_supported: true,
            mods: vec![
                WorkshopMod { id: 301, title: "Calamity Texture Pack", author: "CalamityTeam", size_mb: 46, enabled: true },
                WorkshopMod { id: 302, title: "Foundry UI Clean Theme", author: "Lumen", size_mb: 9, enabled: true },
                WorkshopMod { id: 303, title: "Better Boss Health Bars", author: "Koi", size_mb: 3, enabled: false },
            ],
            catalog_mods: vec![
                ("Stormdark Atmospheric Pack", "Nyx", 28),
                ("High-Contrast Cursor", "Minimalist", 2),
                ("Retro Chiptune OST", "BitForge", 64),
            ],
            banner: load_or_generate_banner(105600, [[11, 24, 34], [25, 86, 76], [88, 224, 152]], 3),
        },
        GameEntry {
            appid: 367520,
            title: "Hollow Knight",
            install_state: InstallState::Playable,
            storage_gb: 7.5,
            last_played: "Yesterday",
            hours_played: 54.2,
            cloud_status: CloudStatus::Synced,
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: String::new(),
            game_path: "~/.local/share/Steam/steamapps/common/Hollow Knight",
            saves_path: "~/.config/unity3d/Team Cherry/Hollow Knight",
            description: "Forge your own path in Hollow Knight! An epic action adventure through a vast ruined kingdom of insects and heroes beneath Dirtmouth.",
            live_players: 11650,
            hltb_hours: Some(27.0),
            achievements: vec![
                Achievement { id: 1, title: "Dream No More", unlocked: true, rarity_pct: 21.4 },
                Achievement { id: 2, title: "Pure Completion", unlocked: true, rarity_pct: 13.8 },
                Achievement { id: 3, title: "Soul & Shade", unlocked: true, rarity_pct: 29.0 },
                Achievement { id: 4, title: "Embrace the Void", unlocked: false, rarity_pct: 4.3 },
                Achievement { id: 5, title: "Steel Heart", unlocked: false, rarity_pct: 5.1 },
                Achievement { id: 6, title: "Speedrun 2", unlocked: false, rarity_pct: 6.4 },
            ],
            workshop_supported: false,
            mods: vec![
                WorkshopMod { id: 401, title: "Benchwarp", author: "Homothety", size_mb: 2, enabled: true },
            ],
            catalog_mods: vec![
                ("DebugMod", "Kerr", 3),
                ("CustomKnight Skins", "Prashant", 14),
            ],
            banner: load_or_generate_banner(367520, [[10, 14, 28], [32, 48, 86], [136, 188, 255]], 4),
        },
        GameEntry {
            appid: 524220,
            title: "NieR:Automata",
            install_state: InstallState::Playable,
            storage_gb: 48.1,
            last_played: "Last week",
            hours_played: 43.5,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton-GE 9-22".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: "MANGOHUD=1 %command%".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/NieRAutomata",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/524220/pfx/drive_c/users/steamuser/Documents/My Games/NieR_Automata",
            description: "Invaders from another world attack without warning, unleashing machine lifeforms. Humanity sends YoRHa android units 2B, 9S, and A2 to reclaim Earth.",
            live_players: 2890,
            hltb_hours: Some(21.0),
            achievements: vec![
                Achievement { id: 1, title: "Final Words (Ending E)", unlocked: true, rarity_pct: 31.2 },
                Achievement { id: 2, title: "Meaningless Code", unlocked: true, rarity_pct: 42.5 },
                Achievement { id: 3, title: "Maverick Hunter", unlocked: true, rarity_pct: 38.0 },
                Achievement { id: 4, title: "Pod Hunter", unlocked: false, rarity_pct: 19.3 },
                Achievement { id: 5, title: "Transcendent Being", unlocked: false, rarity_pct: 15.1 },
            ],
            workshop_supported: false,
            mods: vec![
                WorkshopMod { id: 501, title: "HD Texture Pack", author: "GPUnity", size_mb: 1620, enabled: true },
            ],
            catalog_mods: vec![
                ("YoRHa Clean Font", "2BDev", 12),
            ],
            banner: load_or_generate_banner(524220, [[20, 19, 17], [78, 73, 62], [220, 212, 188]], 5),
        },
        GameEntry {
            appid: 1145360,
            title: "Hades",
            install_state: InstallState::UpdateRequired { update_mb: 680 },
            storage_gb: 11.4,
            last_played: "5 days ago",
            hours_played: 71.8,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton 9.0-4".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: String::new(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/Hades",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/1145360/pfx/drive_c/users/steamuser/Documents/Saved Games/Hades",
            description: "Defy the god of the dead as you hack and slash out of the Underworld in this rogue-like dungeon crawler from Supergiant Games.",
            live_players: 9410,
            hltb_hours: Some(23.0),
            achievements: vec![
                Achievement { id: 1, title: "Is There No Escape?", unlocked: true, rarity_pct: 54.0 },
                Achievement { id: 2, title: "Family Reunion", unlocked: true, rarity_pct: 18.2 },
                Achievement { id: 3, title: "Skelly's Last Lamentations", unlocked: false, rarity_pct: 9.4 },
                Achievement { id: 4, title: "Thorn of Thanatos", unlocked: false, rarity_pct: 11.8 },
            ],
            workshop_supported: true,
            mods: vec![
                WorkshopMod { id: 601, title: "Pony's Quality of Life", author: "PonyWarrior", size_mb: 7, enabled: true },
                WorkshopMod { id: 602, title: "Speedrun Modpack", author: "Ello", size_mb: 11, enabled: false },
            ],
            catalog_mods: vec![
                ("OlympusExtra Gods", "AlexK", 42),
                ("Boon Info Overlay", "HadesMod", 5),
            ],
            banner: load_or_generate_banner(1145360, [[26, 10, 14], [116, 26, 38], [255, 118, 66]], 6),
        },
        GameEntry {
            appid: 730,
            title: "Counter-Strike 2",
            install_state: InstallState::Playable,
            storage_gb: 38.4,
            last_played: "4 days ago",
            hours_played: 312.0,
            cloud_status: CloudStatus::Synced,
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::OfficialHeadless { reason: "Valve Anti-Cheat (VAC)" },
            launch_options: "-novid -high".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/Counter-Strike Global Offensive",
            saves_path: "~/.local/share/Steam/userdata/730/local/cfg",
            description: "Built on Source 2, Counter-Strike 2 delivers tactical 5v5 competitive matches with volumetric smoke and sub-tick precision.",
            live_players: 942180,
            hltb_hours: None,
            achievements: vec![
                Achievement { id: 1, title: "A New Beginning", unlocked: true, rarity_pct: 79.4 },
            ],
            workshop_supported: true,
            mods: vec![
                WorkshopMod { id: 701, title: "Aim Botz - Training", author: "uLLeticaL", size_mb: 94, enabled: true },
                WorkshopMod { id: 702, title: "crashz' Crosshair Generator", author: "crashz", size_mb: 38, enabled: true },
            ],
            catalog_mods: vec![
                ("Recoil Master - Spray Training", "uLLeticaL", 52),
                ("Refrag Prefire Mirage", "Refrag", 110),
            ],
            banner: load_or_generate_banner(730, [[16, 22, 34], [48, 68, 104], [248, 174, 52]], 7),
        },
        GameEntry {
            appid: 1091500,
            title: "Cyberpunk 2077",
            install_state: InstallState::Uninstalled { install_mb: 72800 },
            storage_gb: 0.0,
            last_played: "3 months ago",
            hours_played: 91.5,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton-GE 9-22".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: "--launcher-skip".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/Cyberpunk 2077",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/1091500/pfx/drive_c/users/steamuser/Saved Games/CD Projekt Red/Cyberpunk 2077",
            description: "An open-world action-adventure RPG set in the dark future of Night City — a megalopolis obsessed with power, glamour, and body modification.",
            live_players: 34210,
            hltb_hours: Some(25.5),
            achievements: vec![
                Achievement { id: 1, title: "The Star", unlocked: true, rarity_pct: 22.3 },
                Achievement { id: 2, title: "City of Dreams", unlocked: true, rarity_pct: 48.0 },
                Achievement { id: 3, title: "Autojock", unlocked: false, rarity_pct: 8.6 },
                Achievement { id: 4, title: "Never Fade Away", unlocked: false, rarity_pct: 6.1 },
            ],
            workshop_supported: false,
            mods: vec![],
            catalog_mods: vec![
                ("Cyber Engine Tweaks", "yamashi", 18),
                ("Minimal HUD Toggle", "djkovrik", 4),
            ],
            banner: load_or_generate_banner(1091500, [[14, 14, 28], [62, 20, 74], [252, 238, 10]], 8),
        },
        GameEntry {
            appid: 413150,
            title: "Stardew Valley",
            install_state: InstallState::Uninstalled { install_mb: 640 },
            storage_gb: 0.0,
            last_played: "5 months ago",
            hours_played: 38.2,
            cloud_status: CloudStatus::LocalOnly,
            runtime: "Native Linux".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: String::new(),
            game_path: "~/.local/share/Steam/steamapps/common/Stardew Valley",
            saves_path: "~/.config/StardewValley/Saves",
            description: "You've inherited your grandfather's old farm plot in Stardew Valley. Armed with hand-me-down tools and a few coins, you set out to begin your new life.",
            live_players: 61540,
            hltb_hours: Some(53.0),
            achievements: vec![
                Achievement { id: 1, title: "Greenhorn", unlocked: true, rarity_pct: 64.1 },
                Achievement { id: 2, title: "Local Legend", unlocked: false, rarity_pct: 20.4 },
                Achievement { id: 3, title: "Perfection", unlocked: false, rarity_pct: 2.1 },
            ],
            workshop_supported: true,
            mods: vec![],
            catalog_mods: vec![
                ("Stardew Valley Expanded", "FlashShifter", 210),
                ("UI Info Suite 2", "Annosz", 8),
            ],
            banner: load_or_generate_banner(413150, [[14, 28, 24], [42, 92, 64], [244, 196, 84]], 9),
        },
        GameEntry {
            appid: 292030,
            title: "The Witcher 3: Wild Hunt",
            install_state: InstallState::Uninstalled { install_mb: 58400 },
            storage_gb: 0.0,
            last_played: "Last year",
            hours_played: 127.0,
            cloud_status: CloudStatus::Synced,
            runtime: "Proton Experimental".into(),
            engine_mode: EngineMode::ShimZeroMb,
            launch_options: "--launcher-skip".into(),
            game_path: "/mnt/games/SteamLibrary/steamapps/common/The Witcher 3",
            saves_path: "~/.local/share/Steam/steamapps/compatdata/292030/pfx/drive_c/users/steamuser/Documents/The Witcher 3/gamesaves",
            description: "You are Geralt of Rivia, mercenary monster slayer. Before you stands a war-torn, monster-infested continent you can explore at will.",
            live_players: 18420,
            hltb_hours: Some(51.5),
            achievements: vec![
                Achievement { id: 1, title: "Lilac and Gooseberries", unlocked: true, rarity_pct: 68.2 },
                Achievement { id: 2, title: "Passed the Trial", unlocked: true, rarity_pct: 24.9 },
                Achievement { id: 3, title: "Walked the Path", unlocked: false, rarity_pct: 4.8 },
            ],
            workshop_supported: true,
            mods: vec![],
            catalog_mods: vec![
                ("HD Reworked Project", "HalkHogan", 3200),
                ("Fast Travel from Anywhere", "JupiterTheGod", 2),
            ],
            banner: load_or_generate_banner(292030, [[18, 16, 22], [68, 42, 48], [218, 86, 74]], 10),
        },
    ]
}
