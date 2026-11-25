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
}

#[derive(Clone, Debug)]
pub struct RawAchievement {
    pub internal_name: String,
    pub title: String,
    pub desc: String,
    pub unlocked: bool,
    pub rarity_pct: f32,
}

#[derive(Clone, Debug)]
pub struct LocalModEntry {
    pub id: u64,
    pub name: String,
    pub size_mb: u32,
    pub enabled: bool,
    pub is_dir: bool,
    pub path: PathBuf,
}

#[derive(Clone, Debug, Default)]
pub struct WorkshopItemMeta {
    pub id: u64,
    pub title: String,
    pub description: String,
    pub file_size_bytes: u64,
    pub subscriptions: u32,
    pub favorited: u32,
    pub views: u32,
    pub time_updated: u64,
    pub category: String,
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
    pub has_workshop: Option<bool>,
    pub global_rarities: Vec<(String, f32)>,
    pub workshop_items: Vec<WorkshopItemMeta>,
}

#[derive(Clone, Debug, Default)]
pub struct UserGameOverride {
    pub mods_dir: Option<String>,
    pub launch_options: Option<String>,
    pub runtime: Option<String>,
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

pub fn app_config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".config"))
        .join("steam-rust")
}

pub fn app_cache_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home_dir().join(".cache"))
        .join("steam-rust")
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
                    });
                    most_recent = false;
                    wants_offline = false;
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
                _ => {}
            }
        }
    }

    accounts.sort_by_key(|a| !a.most_recent);
    accounts
}

/// Discover all mounted Steam library roots from `libraryfolders.vdf`.
pub fn discover_library_folders() -> Vec<PathBuf> {
    let root = steam_root();
    let mut paths = Vec::new();
    if root.is_dir() {
        paths.push(root.clone());
    }
    let vdf = root.join("steamapps/libraryfolders.vdf");
    if let Ok(raw) = fs::read_to_string(vdf) {
        for line in raw.lines() {
            let tokens = parse_vdf_quoted_tokens(line.trim());
            if tokens.len() >= 2 && tokens[0] == "path" {
                let p = PathBuf::from(tokens[1].replace("\\\\", "/"));
                if p.is_dir() && !paths.contains(&p) {
                    paths.push(p);
                }
            }
        }
    }
    paths
}

pub fn is_filtered_tool(name: &str) -> bool {
    let low = name.to_lowercase();
    low.contains("steamworks common")
        || low.contains("steam linux runtime")
        || low.starts_with("proton ")
        || low.contains("proton experimental")
        || low.contains("proton hotfix")
        || low.contains("steam controller configs")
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
                        _ => {}
                    }
                }
            }

            if appid == 0 || name.is_empty() || is_filtered_tool(&name) || !seen.insert(appid) {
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
pub fn inspect_install_binary_and_ac(appid: u32, install_path: &Path) -> (bool, Option<&'static str>) {
    const VAC_APPS: &[u32] = &[730, 240, 440, 570, 252490, 10, 20, 30, 40, 50, 60, 70, 80, 100];
    if VAC_APPS.contains(&appid) {
        return (true, Some("Valve Anti-Cheat (VAC)"));
    }
    if !install_path.is_dir() {
        return (false, None);
    }

    let mut found_elf = false;
    let mut found_exe = false;
    let mut ac_reason: Option<&'static str> = None;

    let mut dirs_to_scan = vec![(install_path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = dirs_to_scan.pop() {
        if depth > 2 {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            let name_low = entry
                .file_name()
                .to_str()
                .unwrap_or("")
                .to_lowercase();

            if p.is_dir() {
                if name_low == "easyanticheat" || name_low == "eac" {
                    ac_reason = Some("Easy Anti-Cheat (EAC)");
                } else if name_low == "battleye" {
                    ac_reason = Some("BattlEye Anti-Cheat");
                } else if depth < 2
                    && !name_low.starts_with('.')
                    && name_low != "mono"
                    && name_low != "data"
                {
                    dirs_to_scan.push((p, depth + 1));
                }
                continue;
            }

            if name_low.ends_with(".exe")
                && !name_low.contains("crash")
                && !name_low.contains("redist")
                && !name_low.contains("setup")
                && !name_low.contains("unins")
            {
                found_exe = true;
                if ac_reason.is_none() && pe_has_steamstub(&p) {
                    ac_reason = Some("Valve SteamStub DRM");
                }
            } else if name_low.ends_with(".x86_64") || name_low.ends_with(".x86") || !name_low.contains('.') {
                if is_elf_binary(&p) {
                    found_elf = true;
                }
            }
        }
    }

    let is_native = found_elf && !found_exe;
    (is_native, ac_reason)
}

fn is_elf_binary(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic).is_ok() && &magic == b"\x7fELF"
}

fn pe_has_steamstub(path: &Path) -> bool {
    use std::io::Read;
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 4096];
    let Ok(n) = f.read(&mut header) else {
        return false;
    };
    if n < 128 || &header[0..2] != b"MZ" {
        return false;
    }
    let pe_off = u32::from_le_bytes([header[0x3c], header[0x3d], header[0x3e], header[0x3f]]) as usize;
    if pe_off + 24 > n || &header[pe_off..pe_off + 4] != b"PE\0\0" {
        return false;
    }
    let num_sec = u16::from_le_bytes([header[pe_off + 6], header[pe_off + 7]]) as usize;
    let opt_sz = u16::from_le_bytes([header[pe_off + 20], header[pe_off + 21]]) as usize;
    let mut sec_off = pe_off + 24 + opt_sz;
    for _ in 0..num_sec.min(32) {
        if sec_off + 40 > n {
            break;
        }
        let sec_name = std::str::from_utf8(&header[sec_off..sec_off + 8])
            .unwrap_or("")
            .trim_end_matches('\0');
        if sec_name == ".bind" || sec_name == ".steam" {
            return true;
        }
        sec_off += 40;
    }
    false
}

/// Parse Valve's local binary `UserGameStatsSchema_<appid>.bin` + `UserGameStats_<uid>_<appid>.bin`
/// to extract real achievement names, English titles/descriptions, and unlock status offline!
pub fn load_local_achievements(appid: u32, account_id32: Option<u32>) -> Vec<RawAchievement> {
    let stats_dir = steam_root().join("appcache/stats");
    let schema_path = stats_dir.join(format!("UserGameStatsSchema_{appid}.bin"));
    let Ok(bytes) = fs::read(&schema_path) else {
        return Vec::new();
    };

    let unlocked_bits = account_id32
        .map(|uid| stats_dir.join(format!("UserGameStats_{uid}_{appid}.bin")))
        .and_then(|p| fs::read(p).ok())
        .map(|b| extract_unlocked_stat_ids(&b))
        .unwrap_or_default();

    parse_schema_achievements(&bytes, &unlocked_bits)
}

fn extract_unlocked_stat_ids(bytes: &[u8]) -> HashMap<u32, u32> {
    let mut pos = 0usize;
    let mut map = HashMap::new();
    parse_bkv_stats_values(bytes, &mut pos, None, &mut map);
    map
}

fn parse_bkv_stats_values(
    b: &[u8],
    pos: &mut usize,
    parent_key: Option<&str>,
    out: &mut HashMap<u32, u32>,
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
            0x00 => parse_bkv_stats_values(b, pos, Some(&key), out),
            0x01 => {
                let _ = read_cstr(b, pos);
            }
            0x02 => {
                if *pos + 4 <= b.len() {
                    let val = u32::from_le_bytes([b[*pos], b[*pos + 1], b[*pos + 2], b[*pos + 3]]);
                    *pos += 4;
                    if key == "data" {
                        if let Some(pk) = parent_key.and_then(|k| k.parse::<u32>().ok()) {
                            out.insert(pk, val);
                        }
                    }
                } else {
                    break;
                }
            }
            0x07 => {
                *pos = (*pos + 8).min(b.len());
            }
            _ => break,
        }
    }
}

fn parse_schema_achievements(bytes: &[u8], stat_values: &HashMap<u32, u32>) -> Vec<RawAchievement> {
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
        stat_values: &HashMap<u32, u32>,
        out: &mut Vec<RawAchievement>,
    ) {
        for (k, child) in &node.kids {
            if k.eq_ignore_ascii_case("bits") {
                for (_, bit_node) in &child.kids {
                    let internal = bit_node
                        .strs
                        .get("name")
                        .cloned()
                        .unwrap_or_default();
                    let bit_num = bit_node.u32s.get("bit").copied().unwrap_or(0);
                    let mut title = String::new();
                    let mut desc = String::new();
                    if let Some((_, disp)) = bit_node
                        .kids
                        .iter()
                        .find(|(dk, _)| dk.eq_ignore_ascii_case("display"))
                    {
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
                        }
                    }
                    if !title.is_empty() {
                        let mask = stat_id
                            .and_then(|sid| stat_values.get(&sid))
                            .copied()
                            .unwrap_or(0);
                        let unlocked = (mask & (1u32 << (bit_num.min(31)))) != 0;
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
                        });
                    }
                }
            } else {
                let next_sid = k.parse::<u32>().ok().or(stat_id);
                collect_bits(child, next_sid, stat_values, out);
            }
        }
    }

    collect_bits(&root, None, stat_values, &mut out);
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
pub fn scan_local_mods(mods_dir: &Path) -> Vec<LocalModEntry> {
    let mut entries = Vec::new();
    let mut next_id = 10_000u64;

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
            entries.push(LocalModEntry {
                id: next_id,
                name: name.to_string(),
                size_mb,
                enabled: true,
                is_dir,
                path: p,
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
            entries.push(LocalModEntry {
                id: next_id,
                name: name.to_string(),
                size_mb,
                enabled: false,
                is_dir,
                path: p,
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

/// Persist user overrides (`mods_dir`, `launch_options`, `runtime`) to `~/.config/steam-rust/overrides.tsv`.
pub fn load_user_overrides() -> HashMap<u32, UserGameOverride> {
    let path = app_config_dir().join("overrides.tsv");
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.splitn(4, '\t').collect();
        if parts.len() == 4 {
            if let Ok(appid) = parts[0].parse::<u32>() {
                map.insert(
                    appid,
                    UserGameOverride {
                        mods_dir: (!parts[1].is_empty()).then(|| parts[1].to_string()),
                        launch_options: (!parts[2].is_empty()).then(|| parts[2].to_string()),
                        runtime: (!parts[3].is_empty()).then(|| parts[3].to_string()),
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
            "{}\t{}\t{}\t{}",
            appid,
            ov.mods_dir.as_deref().unwrap_or("").replace('\t', " "),
            ov.launch_options.as_deref().unwrap_or("").replace('\t', " "),
            ov.runtime.as_deref().unwrap_or("").replace('\t', " ")
        ));
    }
    let _ = fs::write(dir.join("overrides.tsv"), lines.join("\n"));
}

/// Open a local directory or external URL (`https://...`) via `xdg-open`.
pub fn open_path_or_url(target: &str) {
    let expanded = if let Some(rest) = target.strip_prefix("~/") {
        home_dir().join(rest).to_string_lossy().into_owned()
    } else {
        target.to_string()
    };
    if !expanded.starts_with("http://") && !expanded.starts_with("https://") {
        let _ = fs::create_dir_all(&expanded);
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
                if p.is_dir() && (p.join("compatibilitytool.vdf").is_file() || p.join("proton").is_file()) {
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

/// Load ALL owned Steam games (including uninstalled titles) from local Steam/launcher caches
/// and optionally from Valve's `IPlayerService/GetOwnedGames/v1/` API if `STEAM_API_KEY` is configured.
pub fn load_owned_games_catalog(steamid64: Option<u64>) -> Vec<OwnedGameStub> {
    let mut by_id: HashMap<u32, OwnedGameStub> = HashMap::new();

    // 1. Check local JSON owned-game caches (steam-rust own cache or steam_tui shared cache)
    let cache_paths = [
        app_cache_dir().join("owned_games.json"),
        home_dir().join(".cache/steam_tui/owned_cache.json"),
    ];
    for path in &cache_paths {
        if let Ok(raw) = fs::read_to_string(path) {
            for stub in parse_owned_cache_json(&raw) {
                if !is_filtered_tool(&stub.name) {
                    by_id.entry(stub.appid).or_insert(stub);
                }
            }
        }
    }

    // 2. If a user-configured STEAM_API_KEY is available (env or config.env) and our cache is empty,
    //    query Valve's official GetOwnedGames Web API and persist to ~/.cache/steam-rust/owned_games.json
    if by_id.is_empty() {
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
                            by_id.entry(stub.appid).or_insert(stub);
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

fn read_optional_steam_api_key() -> Option<String> {
    if let Ok(k) = std::env::var("STEAM_API_KEY") {
        let t = k.trim();
        if !t.is_empty() {
            return Some(t.to_string());
        }
    }
    let env_files = [
        app_config_dir().join("config.env"),
        home_dir().join(".config/steam_tui/config.env"),
    ];
    for p in env_files {
        if let Ok(raw) = fs::read_to_string(p) {
            for line in raw.lines() {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("STEAM_API_KEY=") {
                    let val = rest.trim().trim_matches('"').trim_matches('\'');
                    if !val.is_empty() {
                        return Some(val.to_string());
                    }
                }
            }
        }
    }
    None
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

/// Open official Steam Client login/main GUI so Valve handles credentials/2FA directly.
/// Handles the case where headless `steam -silent -cef-disable-gpu` is already running in the background.
pub fn launch_official_steam_login() {
    let backend = home_dir().join(".local/bin/steam-tui-backend");
    if backend.is_file() {
        let _ = Command::new(&backend)
            .arg("--open-gui")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return;
    }

    // Standalone fallback when steam-tui-backend is not installed:
    // If Steam is already running headless (`-silent`), shut it down cleanly before launching GUI.
    std::thread::spawn(|| {
        let headless_running = Command::new("pgrep")
            .args(["-f", "steam.*-silent"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);

        if headless_running {
            let _ = Command::new("/usr/bin/steam")
                .arg("-shutdown")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            for _ in 0..16 {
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

        let _ = Command::new("/usr/bin/steam")
            .arg("steam://open/main")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    });
}

/// Launch a real game via the lightweight 0 MB shim (using `~/.local/bin/steam-tui-backend` if
/// installed, or native `/usr/bin/steam -silent -applaunch <appid>` fallback).
pub fn dispatch_real_game_launch(appid: u32, use_shim: bool, offline: bool) -> Result<u32, String> {
    let backend = home_dir().join(".local/bin/steam-tui-backend");
    if backend.is_file() {
        let mut cmd = Command::new(&backend);
        cmd.arg("--launch-and-monitor")
            .arg(appid.to_string())
            .arg("");
        if use_shim {
            cmd.arg("--shim");
        } else {
            cmd.arg("--official");
        }
        if offline {
            cmd.arg("--offline");
        }
        let child = cmd
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        return Ok(child.id());
    }

    let mut cmd = Command::new("/usr/bin/steam");
    cmd.arg("-silent");
    if offline {
        cmd.arg("-offline");
    }
    cmd.arg("-applaunch").arg(appid.to_string());
    let child = cmd
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(child.id())
}

/// Fetch live player count, Store description/Workshop flag, global achievement rarity,
/// official high-res CDN artwork (`library_hero.jpg` + `logo.png`), and subscribed Workshop
/// item titles/telemetry (`ISteamRemoteStorage/GetPublishedFileDetails/v1/`) on a background thread.
pub fn fetch_live_steam_telemetry(
    appid: u32,
    need_art: bool,
    workshop_ids: &[u64],
) -> CachedStoreMeta {
    let mut meta = CachedStoreMeta::default();

    // 1. Live Player Count (No API key required)
    if let Some(json) = curl_get(&format!(
        "https://api.steampowered.com/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={appid}"
    )) {
        if let Some(n) = extract_json_u32(&json, "\"player_count\":") {
            meta.live_players = Some(n);
        }
    }

    // 2. Store AppDetails (Description, Developer, Release Year, Workshop Category id:30)
    let cache_file = app_cache_dir().join("meta").join(format!("{appid}.txt"));
    if let Ok(cached) = fs::read_to_string(&cache_file) {
        let mut lines = cached.lines();
        meta.developer = lines.next().filter(|s| !s.is_empty()).map(String::from);
        meta.release_year = lines.next().and_then(|s| s.parse().ok());
        meta.has_workshop = lines.next().map(|s| s == "1");
        let desc: String = lines.collect::<Vec<_>>().join(" ");
        if !desc.is_empty() {
            meta.short_desc = Some(desc);
        }
    } else if let Some(json) = curl_get(&format!(
        "https://store.steampowered.com/api/appdetails?appids={appid}&l=english"
    )) {
        meta.short_desc = extract_json_str(&json, "\"short_description\":\"")
            .map(|s| strip_html_entities(&s));
        meta.developer = extract_first_array_str(&json, "\"developers\":[");
        meta.has_workshop = Some(json.contains("\"id\":30,") || json.contains("\"Steam Workshop\""));
        if let Some(date_str) = extract_json_str(&json, "\"date\":\"") {
            meta.release_year = date_str
                .split(|c: char| !c.is_ascii_digit())
                .find(|tok| tok.len() == 4)
                .and_then(|y| y.parse::<u16>().ok());
        }
        if meta.short_desc.is_some() || meta.developer.is_some() {
            let _ = fs::create_dir_all(cache_file.parent().unwrap());
            let payload = format!(
                "{}\n{}\n{}\n{}",
                meta.developer.as_deref().unwrap_or(""),
                meta.release_year.map(|y| y.to_string()).unwrap_or_default(),
                if meta.has_workshop.unwrap_or(false) { "1" } else { "0" },
                meta.short_desc.as_deref().unwrap_or("")
            );
            let _ = fs::write(&cache_file, payload);
        }
    }

    // 3. Global Achievement Rarity Percentages (No API key required)
    if let Some(json) = curl_get(&format!(
        "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={appid}"
    )) {
        meta.global_rarities = extract_achievement_rarities(&json);
    }

    // 4. Real Steam Workshop Item Titles & Telemetry (No API key required)
    if !workshop_ids.is_empty() {
        meta.workshop_items = fetch_workshop_item_details(appid, workshop_ids);
    }

    // 5. Official Steam CDN High-Res Hero & Logo if missing locally
    if need_art {
        let art_dir = app_cache_dir().join("art").join(appid.to_string());
        let _ = fs::create_dir_all(&art_dir);
        let hero_dest = art_dir.join("library_hero.jpg");
        if !hero_dest.is_file() {
            let _ = curl_download(
                &format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/library_hero.jpg"),
                &hero_dest,
            );
        }
        let logo_dest = art_dir.join("logo.png");
        if !logo_dest.is_file() {
            let _ = curl_download(
                &format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{appid}/logo.png"),
                &logo_dest,
            );
        }
    }

    meta
}

/// Load previously fetched Steam Workshop item metadata for `appid` from `~/.cache/steam-rust/workshop/<appid>.tsv`.
pub fn load_cached_workshop_details(appid: u32) -> HashMap<u64, WorkshopItemMeta> {
    let path = app_cache_dir().join("workshop").join(format!("{appid}.tsv"));
    let Ok(raw) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    let mut map = HashMap::new();
    for line in raw.lines() {
        let p: Vec<&str> = line.splitn(9, '\t').collect();
        if p.len() == 9 {
            if let Ok(id) = p[0].parse::<u64>() {
                map.insert(
                    id,
                    WorkshopItemMeta {
                        id,
                        title: p[1].to_string(),
                        category: p[2].to_string(),
                        file_size_bytes: p[3].parse().unwrap_or(0),
                        subscriptions: p[4].parse().unwrap_or(0),
                        favorited: p[5].parse().unwrap_or(0),
                        views: p[6].parse().unwrap_or(0),
                        time_updated: p[7].parse().unwrap_or(0),
                        description: p[8].to_string(),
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

        // Split on each `"publishedfileid":"` object
        let mut rest = json.as_str();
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
            let raw_desc = extract_json_str(obj, "\"description\":\"").unwrap_or_default();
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
                description,
                file_size_bytes,
                subscriptions,
                favorited,
                views,
                time_updated,
                category,
            });
        }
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
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                m.id,
                m.title.replace(['\t', '\n', '\r'], " "),
                m.category.replace(['\t', '\n', '\r'], " "),
                m.file_size_bytes,
                m.subscriptions,
                m.favorited,
                m.views,
                m.time_updated,
                m.description.replace(['\t', '\n', '\r'], " "),
            ));
        }
        let _ = fs::write(dir.join(format!("{appid}.tsv")), lines.join("\n"));
    }

    results
}

fn curl_post(url: &str, body: &str) -> Option<String> {
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "6", "-X", "POST", "-d", body, url])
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
    let out = Command::new("curl")
        .args(["-fsSL", "--max-time", "4", url])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

fn curl_download(url: &str, dest: &Path) -> bool {
    Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "6",
            "-o",
            &dest.to_string_lossy(),
            url,
        ])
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
