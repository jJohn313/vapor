use crate::model::expand_tilde;
use crate::steam::{LocalModEntry, app_cache_dir, app_config_dir, app_data_dir};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModRootSource {
    Profile,
    Thunderstore,
    Engine,
    UserCustom,
    Fallback,
}

#[derive(Clone, Debug)]
pub struct ModRoot {
    pub key: String,
    pub label: String,
    pub rel_path: String,
    pub abs_path: PathBuf,
    pub source: ModRootSource,
}

#[derive(Clone, Debug, Default)]
pub struct GameModLayout {
    pub engine_hint: Option<String>,
    pub roots: Vec<ModRoot>,
}

#[derive(Clone, Debug)]
pub struct ArchiveInstallOutcome {
    pub mod_name: String,
    pub file_count: usize,
    pub location_summary: String,
}

static THUNDERSTORE_BG_STARTED: OnceLock<()> = OnceLock::new();

pub fn mod_staging_root(appid: u32) -> PathBuf {
    app_data_dir().join("mod_staging").join(appid.to_string())
}

fn thunderstore_cache_path() -> PathBuf {
    app_cache_dir().join("thunderstore_ecosystem.json")
}

fn custom_roots_path() -> PathBuf {
    app_config_dir().join("mod_roots.tsv")
}

fn user_profiles_path() -> PathBuf {
    app_config_dir().join("mod_profiles.tsv")
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn mtime_secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn stable_local_mod_id(tag: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in tag.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    // Keep local mod IDs in a dedicated high namespace so they never collide with Steam Workshop IDs.
    0x4000_0000_0000_0000 | (h & 0x3fff_ffff_ffff_ffff)
}

fn compute_entry_size_mb(p: &Path) -> u32 {
    fn walk_dir_bytes(dir: &Path, depth: u8, budget: &mut usize) -> u64 {
        if *budget == 0 || depth == 0 {
            return 0;
        }
        let mut total = 0u64;
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                if *budget == 0 {
                    break;
                }
                *budget -= 1;
                let Ok(ft) = e.file_type() else {
                    continue;
                };
                if ft.is_file() {
                    total = total.saturating_add(e.metadata().map(|m| m.len()).unwrap_or(0));
                } else if ft.is_dir() && depth > 1 {
                    total = total.saturating_add(walk_dir_bytes(&e.path(), depth - 1, budget));
                }
            }
        }
        total
    }
    let Ok(meta) = fs::metadata(p) else {
        return 1;
    };
    if meta.is_file() {
        return ((meta.len() / (1024 * 1024)) as u32).max(1);
    }
    let mut budget = 256usize;
    let bytes = walk_dir_bytes(p, 4, &mut budget);
    ((bytes / (1024 * 1024)) as u32).max(1)
}

/// Spawn a non-blocking background refresh of Thunderstore's official `ecosystem-schema` JSON
/// (7-day cache TTL) so hundreds of Unity/Unreal/Godot games resolve their mod loader paths automatically.
pub fn ensure_thunderstore_cache_async() {
    if cfg!(test) {
        return;
    }
    if THUNDERSTORE_BG_STARTED.set(()).is_err() {
        return;
    }
    let path = thunderstore_cache_path();
    let fresh = fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map(|age| age < Duration::from_secs(7 * 86_400))
        .unwrap_or(false);
    if fresh {
        return;
    }
    std::thread::spawn(move || {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        let ok = Command::new("curl")
            .args([
                "-fsSL",
                "--max-time",
                "12",
                "https://thunderstore.io/api/experimental/schema/dev/latest/",
                "-o",
            ])
            .arg(&tmp)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok && fs::metadata(&tmp).map(|m| m.len() > 256).unwrap_or(false) {
            let _ = fs::rename(&tmp, &path);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    });
}

/// Zero-dependency parser for Thunderstore `ecosystem-schema` JSON:
/// extracts `(steam_appid -> package_loader)` pairs (e.g., `1966720 -> "bepinex"`).
pub fn parse_thunderstore_steam_loaders(json: &str) -> HashMap<u32, String> {
    let mut map = HashMap::new();
    let bytes = json.as_bytes();
    let mut pos = 0usize;
    while let Some(rel) = json[pos..].find("\"packageLoader\"") {
        let anchor = pos + rel;
        let win_end = (anchor + 2400).min(bytes.len());
        let win_start = anchor.saturating_sub(1400);
        // Align UTF-8 char boundaries safely
        let mut s = win_start;
        while s < bytes.len() && !json.is_char_boundary(s) {
            s += 1;
        }
        let mut e = win_end;
        while e > s && !json.is_char_boundary(e) {
            e -= 1;
        }
        let chunk = &json[s..e];
        if let Some(loader) = extract_json_str_after(&json[anchor..e], "\"packageLoader\"") {
            // Find `"steam"` block near this game entry and extract `"identifier": "<appid>"`
            if let Some(steam_off) = chunk.find("\"steam\"") {
                let sub = &chunk[steam_off..(steam_off + 260).min(chunk.len())];
                if let Some(id_str) = extract_json_str_after(sub, "\"identifier\"") {
                    if let Ok(appid) = id_str.trim().parse::<u32>() {
                        map.entry(appid).or_insert_with(|| loader.to_lowercase());
                    }
                }
            }
        }
        pos = anchor + 15;
    }
    map
}

fn extract_json_str_after(s: &str, key: &str) -> Option<String> {
    let idx = s.find(key)? + key.len();
    let rest = s[idx..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn lookup_thunderstore_loader(appid: u32) -> Option<String> {
    let raw = fs::read_to_string(thunderstore_cache_path()).ok()?;
    parse_thunderstore_steam_loaders(&raw).remove(&appid)
}

/// Layer 1: Built-in curated multi-root AAA manifest + user-extensible `~/.config/steam-rust/mod_profiles.tsv`.
fn curated_profile(appid: u32) -> Option<(&'static str, &'static [(&'static str, &'static str, &'static str)])> {
    // (engine_hint, &[(key, label, rel_path)])
    match appid {
        // Cyberpunk 2077
        1091500 => Some((
            "REDengine 4",
            &[
                ("archives", "Archives", "archive/pc/mod"),
                ("scripts", "Scripts", "r6/scripts"),
                ("tweaks", "Tweaks", "r6/tweaks"),
                ("red4ext", "RED4ext", "red4ext/plugins"),
                ("cet", "CET", "bin/x64/plugins/cyber_engine_tweaks/mods"),
                ("redmod", "REDmod", "mods"),
            ],
        )),
        // Baldur's Gate 3
        1086940 => Some((
            "Divinity / Larian",
            &[
                ("data", "Data", "Data"),
                ("native", "NativeMods", "bin/NativeMods"),
                ("mods", "Mods", "Mods"),
            ],
        )),
        // The Witcher 3
        292030 => Some((
            "REDengine 3",
            &[("mods", "Mods", "mods"), ("dlc", "DLC", "dlc")],
        )),
        // Skyrim SE / LE
        489830 | 72850 => Some((
            "Creation Engine",
            &[
                ("data", "Data", "Data"),
                ("skse", "SKSE Plugins", "Data/SKSE/Plugins"),
            ],
        )),
        // Fallout 4
        377160 => Some((
            "Creation Engine",
            &[
                ("data", "Data", "Data"),
                ("f4se", "F4SE Plugins", "Data/F4SE/Plugins"),
            ],
        )),
        // Fallout: New Vegas / Oblivion
        22380 | 22330 => Some((
            "Gamebryo",
            &[
                ("data", "Data", "Data"),
                ("nvse", "Script Extender", "Data/NVSE/Plugins"),
            ],
        )),
        // Starfield
        1716740 => Some((
            "Creation Engine 2",
            &[
                ("data", "Data", "Data"),
                ("sfse", "SFSE Plugins", "Data/SFSE/Plugins"),
            ],
        )),
        // Elden Ring
        1245620 => Some((
            "FromSoftware",
            &[
                ("modengine", "ModEngine2", "ModEngine2/mod"),
                ("dll", "Game Mods", "Game/mods"),
            ],
        )),
        // Sekiro / Dark Souls III / Armored Core VI
        814380 | 374320 | 1888160 => Some((
            "FromSoftware",
            &[("mods", "Mods", "mods"), ("modengine", "ModEngine", "ModEngine2/mod")],
        )),
        // Stardew Valley
        413150 => Some(("SMAPI", &[("mods", "SMAPI Mods", "Mods")])),
        // Monster Hunter: World
        582010 => Some((
            "MT Framework",
            &[
                ("nativepc", "nativePC", "nativePC"),
                ("plugins", "Stracker Plugins", "nativePC/plugins"),
            ],
        )),
        // Monster Hunter Rise / Wilds & RE Engine titles
        1446780 | 2246340 | 883710 | 952060 | 2050650 | 418370 | 1196590 | 2054970 => Some((
            "RE Engine",
            &[
                ("natives", "Natives", "natives"),
                ("reframework", "REFramework", "reframework/autorun"),
                ("plugins", "REF Plugins", "reframework/plugins"),
            ],
        )),
        // Mount & Blade II: Bannerlord
        261550 => Some(("TaleWorlds", &[("modules", "Modules", "Modules")])),
        // Grand Theft Auto V
        271590 => Some((
            "RAGE",
            &[
                ("scripts", "Scripts", "scripts"),
                ("mods", "Mods", "mods"),
            ],
        )),
        // Red Dead Redemption 2
        1174180 => Some((
            "RAGE / LML",
            &[
                ("lml", "LML Mods", "lml"),
                ("scripts", "Scripts", "scripts"),
            ],
        )),
        // Subnautica / Below Zero
        264710 | 848450 => Some((
            "Unity / BepInEx",
            &[
                ("plugins", "BepInEx", "BepInEx/plugins"),
                ("qmods", "QMods", "QMods"),
            ],
        )),
        // Popular BepInEx games
        892970 | 1966720 | 632360 | 2881650 | 739630 | 367520 => Some((
            "Unity / BepInEx",
            &[
                ("plugins", "Plugins", "BepInEx/plugins"),
                ("patchers", "Patchers", "BepInEx/patchers"),
            ],
        )),
        // No Man's Sky
        275850 => Some(("NMS", &[("mods", "PCBANKS Mods", "GAMEDATA/PCBANKS/MODS")])),
        // Kingdom Come: Deliverance I / II
        379430 | 1771300 => Some(("CryEngine", &[("mods", "Mods", "Mods")])),
        // Factorio / RimWorld
        427520 | 294100 => Some(("Native Mods", &[("mods", "Mods", "Mods")])),
        // Helldivers 2
        553850 => Some(("Stingray", &[("data", "Data", "data")])),
        _ => None,
    }
}

fn load_user_profile_entries(appid: u32) -> Vec<(String, String, String, String)> {
    // Format: appid\tengine_hint\tkey\tlabel\trel_path
    let Ok(raw) = fs::read_to_string(user_profiles_path()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = trimmed.split('\t').collect();
        if parts.len() >= 5 && parts[0].parse::<u32>().ok() == Some(appid) {
            out.push((
                parts[1].to_string(),
                parts[2].to_string(),
                parts[3].to_string(),
                parts[4].to_string(),
            ));
        }
    }
    out
}

pub fn load_custom_mod_roots() -> HashMap<u32, Vec<(String, String)>> {
    let Ok(raw) = fs::read_to_string(custom_roots_path()) else {
        return HashMap::new();
    };
    let mut map: HashMap<u32, Vec<(String, String)>> = HashMap::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() >= 3 {
            if let Ok(appid) = parts[0].parse::<u32>() {
                let label = parts[1].trim().to_string();
                let path = parts[2].trim().to_string();
                if !path.is_empty() {
                    map.entry(appid).or_default().push((
                        if label.is_empty() {
                            default_label_for_path(Path::new(&path))
                        } else {
                            label
                        },
                        path,
                    ));
                }
            }
        }
    }
    map
}

pub fn save_custom_mod_roots(map: &HashMap<u32, Vec<(String, String)>>) {
    let dir = app_config_dir();
    let _ = fs::create_dir_all(&dir);
    let mut lines = Vec::new();
    let mut appids: Vec<u32> = map.keys().copied().collect();
    appids.sort_unstable();
    for appid in appids {
        if let Some(entries) = map.get(&appid) {
            for (label, path) in entries {
                lines.push(format!(
                    "{}\t{}\t{}",
                    appid,
                    label.replace('\t', " "),
                    path.replace('\t', " ")
                ));
            }
        }
    }
    let _ = fs::write(custom_roots_path(), lines.join("\n"));
}

pub fn default_label_for_path(path: &Path) -> String {
    let raw = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("Custom")
        .trim_start_matches('~');
    if raw.is_empty() {
        return "Custom".into();
    }
    let mut chars = raw.chars();
    match chars.next() {
        Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
        None => "Custom".into(),
    }
}

fn push_unique_root(
    roots: &mut Vec<ModRoot>,
    seen_paths: &mut HashSet<PathBuf>,
    seen_keys: &mut HashSet<String>,
    key: String,
    label: String,
    rel_path: String,
    abs_path: PathBuf,
    source: ModRootSource,
) {
    let norm = normalize_path(&abs_path);
    if !seen_paths.insert(norm) {
        return;
    }
    let mut final_key = key.to_lowercase();
    if seen_keys.contains(&final_key) {
        let mut n = 2usize;
        while seen_keys.contains(&format!("{final_key}_{n}")) {
            n += 1;
        }
        final_key = format!("{final_key}_{n}");
    }
    seen_keys.insert(final_key.clone());
    roots.push(ModRoot {
        key: final_key,
        label,
        rel_path,
        abs_path,
        source,
    });
}

fn normalize_path(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// 4-Layer Mod Root Resolver:
/// 1. Curated Multi-Root AAA Manifest (+ optional `~/.config/steam-rust/mod_profiles.tsv`)
/// 2. Thunderstore `ecosystem-schema` cached JSON feed
/// 3. Engine & Loader Auto-Detection (Unreal, Unity/BepInEx/MelonLoader, Creation Engine, RE Engine)
/// 4. User Custom Folders (persisted in `~/.config/steam-rust/mod_roots.tsv` + legacy `mods_dir`)
pub fn resolve_game_mod_layout(
    appid: u32,
    install_path: &Path,
    legacy_override_dir: Option<&str>,
    custom_dirs: &[(String, String)],
) -> GameModLayout {
    let mut roots: Vec<ModRoot> = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();
    let mut seen_keys: HashSet<String> = HashSet::new();
    let mut engine_hint: Option<String> = None;

    // Layer 1a: User-editable mod_profiles.tsv overrides
    let user_prof = load_user_profile_entries(appid);
    for (hint, key, label, rel) in user_prof {
        if engine_hint.is_none() && !hint.is_empty() {
            engine_hint = Some(hint);
        }
        let abs = install_path.join(&rel);
        push_unique_root(
            &mut roots,
            &mut seen_paths,
            &mut seen_keys,
            key,
            label,
            rel,
            abs,
            ModRootSource::Profile,
        );
    }

    // Layer 1b: Built-in curated multi-root AAA manifest
    if let Some((hint, entries)) = curated_profile(appid) {
        if engine_hint.is_none() {
            engine_hint = Some(hint.to_string());
        }
        for (key, label, rel) in entries {
            let abs = install_path.join(rel);
            push_unique_root(
                &mut roots,
                &mut seen_paths,
                &mut seen_keys,
                (*key).into(),
                (*label).into(),
                (*rel).into(),
                abs,
                ModRootSource::Profile,
            );
        }
    }

    // Layer 2: Thunderstore ecosystem-schema JSON cache (covers 100+ Unity/Unreal/Godot games)
    if roots.is_empty() {
        if let Some(loader) = lookup_thunderstore_loader(appid) {
            engine_hint.get_or_insert_with(|| format!("Thunderstore ({loader})"));
            match loader.as_str() {
                "bepinex" => {
                    for (k, l, r) in [
                        ("plugins", "Plugins", "BepInEx/plugins"),
                        ("patchers", "Patchers", "BepInEx/patchers"),
                    ] {
                        push_unique_root(
                            &mut roots,
                            &mut seen_paths,
                            &mut seen_keys,
                            k.into(),
                            l.into(),
                            r.into(),
                            install_path.join(r),
                            ModRootSource::Thunderstore,
                        );
                    }
                }
                "melonloader" | "recursive-melonloader" => {
                    for (k, l, r) in [("mods", "Mods", "Mods"), ("plugins", "Plugins", "Plugins")] {
                        push_unique_root(
                            &mut roots,
                            &mut seen_paths,
                            &mut seen_keys,
                            k.into(),
                            l.into(),
                            r.into(),
                            install_path.join(r),
                            ModRootSource::Thunderstore,
                        );
                    }
                }
                "northstar" => {
                    push_unique_root(
                        &mut roots,
                        &mut seen_paths,
                        &mut seen_keys,
                        "northstar".into(),
                        "Northstar".into(),
                        "R2Northstar/mods".into(),
                        install_path.join("R2Northstar/mods"),
                        ModRootSource::Thunderstore,
                    );
                }
                "shimloader" => {
                    push_unique_root(
                        &mut roots,
                        &mut seen_paths,
                        &mut seen_keys,
                        "shimloader".into(),
                        "Shimloader".into(),
                        "shimloader/mod".into(),
                        install_path.join("shimloader/mod"),
                        ModRootSource::Thunderstore,
                    );
                }
                _ => {
                    push_unique_root(
                        &mut roots,
                        &mut seen_paths,
                        &mut seen_keys,
                        "mods".into(),
                        "Mods".into(),
                        "mods".into(),
                        install_path.join("mods"),
                        ModRootSource::Thunderstore,
                    );
                }
            }
        }
    }

    // Layer 3: Engine & Loader Auto-Detection (zero DB — shallow inspection of install_path)
    if install_path.is_dir() {
        detect_engine_roots(install_path, &mut engine_hint, &mut roots, &mut seen_paths, &mut seen_keys);
    }

    // Layer 4: User Custom Folders (legacy single override + multi-root custom list)
    if let Some(ov_dir) = legacy_override_dir {
        let trimmed = ov_dir.trim();
        if !trimmed.is_empty() {
            let abs = expand_tilde(trimmed);
            let rel = abs
                .strip_prefix(install_path)
                .map(|r| r.to_string_lossy().into_owned())
                .unwrap_or_else(|_| trimmed.to_string());
            let label = default_label_for_path(&abs);
            push_unique_root(
                &mut roots,
                &mut seen_paths,
                &mut seen_keys,
                "custom".into(),
                label,
                rel,
                abs,
                ModRootSource::UserCustom,
            );
        }
    }
    for (idx, (label, raw_path)) in custom_dirs.iter().enumerate() {
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let abs = if trimmed.starts_with('/') || trimmed.starts_with("~/") {
            expand_tilde(trimmed)
        } else {
            install_path.join(trimmed)
        };
        let rel = abs
            .strip_prefix(install_path)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_else(|_| trimmed.to_string());
        push_unique_root(
            &mut roots,
            &mut seen_paths,
            &mut seen_keys,
            format!("custom_{idx}"),
            label.clone(),
            rel,
            abs,
            ModRootSource::UserCustom,
        );
    }

    // Fallback: always guarantee at least one root
    if roots.is_empty() {
        let fallback_rel = if install_path.join("Mods").is_dir() {
            "Mods"
        } else {
            "mods"
        };
        push_unique_root(
            &mut roots,
            &mut seen_paths,
            &mut seen_keys,
            "mods".into(),
            "Mods".into(),
            fallback_rel.into(),
            install_path.join(fallback_rel),
            ModRootSource::Fallback,
        );
    }

    GameModLayout { engine_hint, roots }
}

fn detect_engine_roots(
    install_path: &Path,
    engine_hint: &mut Option<String>,
    roots: &mut Vec<ModRoot>,
    seen_paths: &mut HashSet<PathBuf>,
    seen_keys: &mut HashSet<String>,
) {
    // 1. Unreal Engine 4/5: `<GameSub>/Content/Paks` + optional UE4SS (`Binaries/Win64/Mods`)
    if let Ok(rd) = fs::read_dir(install_path) {
        let mut unity_data_found = false;
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let Some(name) = e.file_name().to_str().map(|s| s.to_string()) else {
                continue;
            };
            if name.ends_with("_Data") {
                unity_data_found = true;
            }
            if name == "Engine" || name.starts_with('.') {
                continue;
            }
            let paks = p.join("Content/Paks");
            if paks.is_dir() {
                engine_hint.get_or_insert_with(|| "Unreal Engine".into());
                let rel_paks = format!("{name}/Content/Paks/~mods");
                push_unique_root(
                    roots,
                    seen_paths,
                    seen_keys,
                    "paks".into(),
                    "Paks".into(),
                    rel_paks.clone(),
                    install_path.join(&rel_paks),
                    ModRootSource::Engine,
                );
                let win64 = p.join("Binaries/Win64");
                if win64.join("Mods").is_dir() || win64.join("ue4ss").is_dir() {
                    let rel_ue4ss = format!("{name}/Binaries/Win64/Mods");
                    push_unique_root(
                        roots,
                        seen_paths,
                        seen_keys,
                        "ue4ss".into(),
                        "UE4SS".into(),
                        rel_ue4ss.clone(),
                        install_path.join(&rel_ue4ss),
                        ModRootSource::Engine,
                    );
                }
            }
        }

        // 2. Unity: BepInEx / MelonLoader
        if install_path.join("BepInEx").is_dir() {
            engine_hint.get_or_insert_with(|| "Unity / BepInEx".into());
            for (k, l, r) in [
                ("plugins", "Plugins", "BepInEx/plugins"),
                ("patchers", "Patchers", "BepInEx/patchers"),
            ] {
                push_unique_root(
                    roots,
                    seen_paths,
                    seen_keys,
                    k.into(),
                    l.into(),
                    r.into(),
                    install_path.join(r),
                    ModRootSource::Engine,
                );
            }
        } else if install_path.join("MelonLoader").is_dir() {
            engine_hint.get_or_insert_with(|| "Unity / MelonLoader".into());
            for (k, l, r) in [("mods", "Mods", "Mods"), ("plugins", "Plugins", "Plugins")] {
                push_unique_root(
                    roots,
                    seen_paths,
                    seen_keys,
                    k.into(),
                    l.into(),
                    r.into(),
                    install_path.join(r),
                    ModRootSource::Engine,
                );
            }
        } else if unity_data_found && roots.is_empty() {
            engine_hint.get_or_insert_with(|| "Unity".into());
            let rel = if install_path.join("Mods").is_dir() {
                "Mods"
            } else {
                "BepInEx/plugins"
            };
            push_unique_root(
                roots,
                seen_paths,
                seen_keys,
                "plugins".into(),
                if rel == "Mods" { "Mods" } else { "BepInEx" }.into(),
                rel.into(),
                install_path.join(rel),
                ModRootSource::Engine,
            );
        }
    }

    // 3. Capcom RE Engine
    if install_path.join("re_chunk_000.pak").is_file() || install_path.join("natives").is_dir() {
        engine_hint.get_or_insert_with(|| "RE Engine".into());
        push_unique_root(
            roots,
            seen_paths,
            seen_keys,
            "natives".into(),
            "Natives".into(),
            "natives".into(),
            install_path.join("natives"),
            ModRootSource::Engine,
        );
        if install_path.join("reframework").is_dir() {
            push_unique_root(
                roots,
                seen_paths,
                seen_keys,
                "reframework".into(),
                "REFramework".into(),
                "reframework/autorun".into(),
                install_path.join("reframework/autorun"),
                ModRootSource::Engine,
            );
        }
    }

    // 4. Bethesda Creation Engine (Data/*.esm|*.ba2|*.bsa)
    let data_dir = install_path.join("Data");
    if data_dir.is_dir() {
        let is_bethesda = fs::read_dir(&data_dir)
            .ok()
            .into_iter()
            .flatten()
            .flatten()
            .take(64)
            .any(|e| {
                e.path()
                    .extension()
                    .and_then(|x| x.to_str())
                    .map(|x| matches!(x.to_ascii_lowercase().as_str(), "esm" | "esp" | "ba2" | "bsa"))
                    .unwrap_or(false)
            });
        if is_bethesda {
            engine_hint.get_or_insert_with(|| "Creation Engine".into());
            push_unique_root(
                roots,
                seen_paths,
                seen_keys,
                "data".into(),
                "Data".into(),
                "Data".into(),
                data_dir.clone(),
                ModRootSource::Engine,
            );
            for (se_dir, lbl) in [
                ("Data/SKSE/Plugins", "SKSE"),
                ("Data/F4SE/Plugins", "F4SE"),
                ("Data/SFSE/Plugins", "SFSE"),
            ] {
                if install_path.join(se_dir).is_dir() {
                    push_unique_root(
                        roots,
                        seen_paths,
                        seen_keys,
                        lbl.to_lowercase(),
                        format!("{lbl} Plugins"),
                        se_dir.into(),
                        install_path.join(se_dir),
                        ModRootSource::Engine,
                    );
                }
            }
        }
    }

    // 5. Generic existing `Mods` / `mods` if nothing matched yet
    if roots.is_empty() {
        for rel in ["Mods", "mods"] {
            if install_path.join(rel).is_dir() {
                push_unique_root(
                    roots,
                    seen_paths,
                    seen_keys,
                    "mods".into(),
                    "Mods".into(),
                    rel.into(),
                    install_path.join(rel),
                    ModRootSource::Engine,
                );
                break;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Staged Multi-Root Package Metadata + Hardlink Deployment
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct StagedMeta {
    slug: String,
    name: String,
    enabled: bool,
    installed_ts: u64,
    root_key: String,
    root_label: String,
    rel_location: String,
    /// Optional explicit deployment base directory (used when a user installs into a custom folder
    /// outside `install_path`). Defaults to `install_path` when `None`.
    deploy_base: Option<PathBuf>,
    files: Vec<String>,
}

fn sanitize_tsv_field(s: &str) -> String {
    s.replace(['\t', '\r', '\n'], " ")
}

fn is_safe_rel_path(s: &str) -> bool {
    if s.is_empty() || s.contains(['\r', '\n', '\0']) {
        return false;
    }
    let p = Path::new(s);
    if p.is_absolute() {
        return false;
    }
    let mut has_normal = false;
    for c in p.components() {
        match c {
            Component::Normal(_) => has_normal = true,
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return false,
        }
    }
    has_normal
}

fn make_unique_temp_dir(prefix: &str) -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for _ in 0..64 {
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = base.join(format!("{prefix}-{pid}-{seq}"));
        let mut builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        match builder.create(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("Failed to create temp dir: {e}")),
        }
    }
    Err("Could not allocate unique temp directory".into())
}

fn load_staged_meta(pkg_dir: &Path) -> Option<StagedMeta> {
    let raw = fs::read_to_string(pkg_dir.join("meta.tsv")).ok()?;
    let slug = pkg_dir.file_name()?.to_str()?.to_string();
    let mut name = slug.clone();
    let mut enabled = true;
    let mut installed_ts = mtime_secs(pkg_dir);
    let mut root_key = "staged".to_string();
    let mut root_label = "Staged".to_string();
    let mut rel_location = "Staged".to_string();
    let mut deploy_base: Option<PathBuf> = None;
    let mut files = Vec::new();
    for line in raw.lines() {
        let Some((k, v)) = line.split_once('\t') else {
            continue;
        };
        match k {
            "name" => name = v.to_string(),
            "enabled" => enabled = v == "1",
            "installed_ts" => installed_ts = v.parse().unwrap_or(installed_ts),
            "root_key" => root_key = v.to_string(),
            "root_label" => root_label = v.to_string(),
            "rel_location" => rel_location = v.to_string(),
            "deploy_base" if !v.is_empty() => deploy_base = Some(PathBuf::from(v)),
            "file" if is_safe_rel_path(v) => files.push(v.to_string()),
            _ => {}
        }
    }
    Some(StagedMeta {
        slug,
        name,
        enabled,
        installed_ts,
        root_key,
        root_label,
        rel_location,
        deploy_base,
        files,
    })
}

fn save_staged_meta(pkg_dir: &Path, meta: &StagedMeta) -> Result<(), String> {
    let mut lines = vec![
        format!("name\t{}", sanitize_tsv_field(&meta.name)),
        format!("enabled\t{}", if meta.enabled { "1" } else { "0" }),
        format!("installed_ts\t{}", meta.installed_ts),
        format!("root_key\t{}", sanitize_tsv_field(&meta.root_key)),
        format!("root_label\t{}", sanitize_tsv_field(&meta.root_label)),
        format!("rel_location\t{}", sanitize_tsv_field(&meta.rel_location)),
    ];
    if let Some(ref base) = meta.deploy_base {
        lines.push(format!(
            "deploy_base\t{}",
            sanitize_tsv_field(&base.to_string_lossy())
        ));
    }
    for f in &meta.files {
        if is_safe_rel_path(f) {
            lines.push(format!("file\t{f}"));
        }
    }
    fs::write(pkg_dir.join("meta.tsv"), lines.join("\n")).map_err(|e| e.to_string())
}

fn hardlink_or_copy(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if dst.exists() || dst.symlink_metadata().is_ok() {
        let _ = fs::remove_file(dst);
    }
    match fs::hard_link(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => fs::copy(src, dst).map(|_| ()).map_err(|e| e.to_string()),
    }
}

fn deploy_staged_files(pkg_dir: &Path, install_path: &Path, files: &[String]) -> Result<(), String> {
    let files_root = pkg_dir.join("files");
    for rel in files {
        if !is_safe_rel_path(rel) {
            eprintln!("vapor: warning: skipping unsafe staged mod path during deploy: {rel:?}");
            continue;
        }
        let src = files_root.join(rel);
        let dst = install_path.join(rel);
        if fs::symlink_metadata(&src)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            hardlink_or_copy(&src, &dst)?;
        }
    }
    Ok(())
}

fn undeploy_staged_files(install_path: &Path, files: &[String]) {
    let mut prune_dirs: HashSet<PathBuf> = HashSet::new();
    for rel in files {
        if !is_safe_rel_path(rel) {
            eprintln!("vapor: warning: skipping unsafe staged mod path during undeploy: {rel:?}");
            continue;
        }
        let dst = install_path.join(rel);
        if dst.is_file() || dst.symlink_metadata().is_ok() {
            let _ = fs::remove_file(&dst);
        }
        let mut cur = dst.parent();
        while let Some(p) = cur {
            if p == install_path || !p.starts_with(install_path) {
                break;
            }
            prune_dirs.insert(p.to_path_buf());
            cur = p.parent();
        }
    }
    // Prune deepest empty directories first
    let mut sorted: Vec<PathBuf> = prune_dirs.into_iter().collect();
    sorted.sort_by(|a, b| b.components().count().cmp(&a.components().count()));
    for d in sorted {
        let _ = fs::remove_dir(&d);
    }
}

/// Scan ALL mods across:
/// 1. Staged MO2/Limo-style packages (`~/.local/share/steam-rust/mod_staging/<appid>/`)
/// 2. Loose files & folders inside every resolved `ModRoot` (active + `.disabled/`),
///    skipping files already owned by a staged package and skipping nested `ModRoot` folders.
pub fn scan_game_local_mods(
    appid: u32,
    install_path: &Path,
    layout: &GameModLayout,
) -> Vec<LocalModEntry> {
    let mut entries = Vec::new();
    let mut deployed_owned: HashSet<PathBuf> = HashSet::new();

    // 1. Staged packages
    let staging_dir = mod_staging_root(appid);
    if let Ok(rd) = fs::read_dir(&staging_dir) {
        for e in rd.flatten() {
            let pkg_dir = e.path();
            if !pkg_dir.is_dir() {
                continue;
            }
            let Some(meta) = load_staged_meta(&pkg_dir) else {
                continue;
            };
            let deploy_root = meta.deploy_base.as_deref().unwrap_or(install_path);
            if meta.enabled {
                for rel in &meta.files {
                    deployed_owned.insert(normalize_path(&deploy_root.join(rel)));
                }
            }
            let files_dir = pkg_dir.join("files");
            let size_mb = compute_entry_size_mb(&files_dir);
            entries.push(LocalModEntry {
                id: stable_local_mod_id(&format!("staged:{appid}:{}", meta.slug)),
                name: meta.name,
                size_mb,
                enabled: meta.enabled,
                is_dir: true,
                modified_ts: meta.installed_ts,
                path: files_dir,
                root_key: meta.root_key,
                root_label: meta.root_label,
                rel_location: meta.rel_location,
                root_dir: deploy_root.to_path_buf(),
                staged_id: Some(meta.slug),
            });
        }
    }

    // Build set of all normalized root dirs so scanning a parent root (e.g. `Data`)
    // never lists a child root (e.g. `Data/SKSE/Plugins` or `Data/SKSE`) as a loose mod.
    let all_roots_norm: Vec<PathBuf> = layout
        .roots
        .iter()
        .map(|r| normalize_path(&r.abs_path))
        .collect();

    // 2. Loose entries across every ModRoot
    let need_norm = all_roots_norm.len() > 1 || !deployed_owned.is_empty();
    for root in &layout.roots {
        let root_norm = if need_norm {
            normalize_path(&root.abs_path)
        } else {
            PathBuf::new()
        };
        // Active entries
        if let Ok(rd) = fs::read_dir(&root.abs_path) {
            for e in rd.flatten() {
                let fname = e.file_name();
                let Some(name) = fname.to_str() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let p = e.path();
                if need_norm {
                    let p_norm = normalize_path(&p);
                    // Skip if this path is another ModRoot or an ancestor of another ModRoot
                    if all_roots_norm
                        .iter()
                        .any(|other| other != &root_norm && (other == &p_norm || other.starts_with(&p_norm)))
                    {
                        continue;
                    }
                    // Skip if owned by an enabled staged package
                    if is_path_fully_owned_by_staged(&p_norm, &deployed_owned) {
                        continue;
                    }
                }
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
                let modified_ts = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let size_mb = if is_dir {
                    compute_entry_size_mb(&p)
                } else {
                    ((meta.map(|m| m.len()).unwrap_or(0) / (1024 * 1024)) as u32).max(1)
                };
                entries.push(LocalModEntry {
                    id: stable_local_mod_id(&format!("loose:{}:{name}", root.key)),
                    name: name.to_string(),
                    size_mb,
                    enabled: true,
                    is_dir,
                    modified_ts,
                    path: p,
                    root_key: root.key.clone(),
                    root_label: root.label.clone(),
                    rel_location: root.rel_path.clone(),
                    root_dir: root.abs_path.clone(),
                    staged_id: None,
                });
            }
        }
        // Disabled entries (`<root>/.disabled/`)
        let disabled_dir = root.abs_path.join(".disabled");
        if let Ok(rd) = fs::read_dir(&disabled_dir) {
            for e in rd.flatten() {
                let fname = e.file_name();
                let Some(name) = fname.to_str() else { continue };
                if name.starts_with('.') {
                    continue;
                }
                let p = e.path();
                let meta = e.metadata().ok();
                let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
                let modified_ts = meta
                    .as_ref()
                    .and_then(|m| m.modified().ok())
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let size_mb = if is_dir {
                    compute_entry_size_mb(&p)
                } else {
                    ((meta.map(|m| m.len()).unwrap_or(0) / (1024 * 1024)) as u32).max(1)
                };
                entries.push(LocalModEntry {
                    id: stable_local_mod_id(&format!("loose:{}:{name}", root.key)),
                    name: name.to_string(),
                    size_mb,
                    enabled: false,
                    is_dir,
                    modified_ts,
                    path: p,
                    root_key: root.key.clone(),
                    root_label: root.label.clone(),
                    rel_location: root.rel_path.clone(),
                    root_dir: root.abs_path.clone(),
                    staged_id: None,
                });
            }
        }
    }

    entries.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    entries
}

fn is_path_fully_owned_by_staged(p_norm: &Path, deployed: &HashSet<PathBuf>) -> bool {
    if deployed.is_empty() {
        return false;
    }
    if p_norm.is_file() {
        return deployed.contains(p_norm);
    }
    if p_norm.is_dir() {
        // Only treat directory as staged-owned if at least one deployed file is inside it
        // AND every file inside it (bounded check) belongs to `deployed`.
        let has_any = deployed.iter().any(|d| d.starts_with(p_norm));
        if !has_any {
            return false;
        }
        let mut all_owned = true;
        let mut stack = vec![p_norm.to_path_buf()];
        let mut checked = 0usize;
        while let Some(dir) = stack.pop() {
            if let Ok(rd) = fs::read_dir(&dir) {
                for e in rd.flatten() {
                    checked += 1;
                    if checked > 512 {
                        return false;
                    }
                    let ep = normalize_path(&e.path());
                    if ep.is_dir() {
                        stack.push(ep);
                    } else if !deployed.contains(&ep) {
                        all_owned = false;
                        break;
                    }
                }
            }
            if !all_owned {
                break;
            }
        }
        return all_owned;
    }
    false
}

pub fn toggle_managed_local_mod(
    appid: u32,
    install_path: &Path,
    entry: &LocalModEntry,
) -> Result<bool, String> {
    if let Some(slug) = &entry.staged_id {
        let pkg_dir = mod_staging_root(appid).join(slug);
        let mut meta = load_staged_meta(&pkg_dir)
            .ok_or_else(|| format!("Staged metadata missing for {}", entry.name))?;
        let deploy_root = meta.deploy_base.as_deref().unwrap_or(install_path).to_path_buf();
        if meta.enabled {
            undeploy_staged_files(&deploy_root, &meta.files);
            meta.enabled = false;
        } else {
            deploy_staged_files(&pkg_dir, &deploy_root, &meta.files)?;
            meta.enabled = true;
        }
        save_staged_meta(&pkg_dir, &meta)?;
        Ok(meta.enabled)
    } else {
        let root_dir = if entry.root_dir.as_os_str().is_empty() {
            entry
                .path
                .parent()
                .map(|p| {
                    if p.file_name().and_then(|n| n.to_str()) == Some(".disabled") {
                        p.parent().unwrap_or(p).to_path_buf()
                    } else {
                        p.to_path_buf()
                    }
                })
                .unwrap_or_else(|| install_path.join("mods"))
        } else {
            entry.root_dir.clone()
        };
        crate::steam::toggle_local_mod_on_disk(&root_dir, entry)?;
        Ok(!entry.enabled)
    }
}

pub fn delete_managed_local_mod(
    appid: u32,
    install_path: &Path,
    entry: &LocalModEntry,
) -> Result<(), String> {
    if let Some(slug) = &entry.staged_id {
        let pkg_dir = mod_staging_root(appid).join(slug);
        if let Some(meta) = load_staged_meta(&pkg_dir) {
            let deploy_root = meta.deploy_base.as_deref().unwrap_or(install_path);
            undeploy_staged_files(deploy_root, &meta.files);
        }
        fs::remove_dir_all(&pkg_dir).map_err(|e| e.to_string())
    } else {
        crate::steam::delete_local_mod_on_disk(entry)
    }
}

// ---------------------------------------------------------------------------
// Layer 4: Archive Tree Sniffing + Staged Hardlink Installer
// ---------------------------------------------------------------------------

/// Opens a native Linux file picker (`zenity` or `kdialog`) to choose a mod archive.
pub fn pick_mod_archive_dialog() -> Option<PathBuf> {
    let filter = "*.zip *.7z *.rar *.tar *.tar.gz *.tgz *.tar.xz *.tar.zst";
    if let Ok(out) = Command::new("zenity")
        .args([
            "--file-selection",
            "--title=Install Mod Archive (Vapor)",
            &format!("--file-filter=Mod Archives | {filter}"),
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
            &format!("{filter} | Mod Archives"),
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

fn extract_archive_to(archive: &Path, dest: &Path) -> Result<(), String> {
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let canon = fs::canonicalize(archive).unwrap_or_else(|_| archive.to_path_buf());
    let ext = archive
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    // 1. bsdtar (libarchive) handles zip, 7z, rar, tar.* cleanly in one binary
    if let Ok(st) = Command::new("bsdtar")
        .arg("-xf")
        .arg(&canon)
        .arg("-C")
        .arg(dest)
        .status()
    {
        if st.success() {
            return Ok(());
        }
    }
    // 2. Fallback to unzip for .zip
    if ext == "zip" {
        if let Ok(st) = Command::new("unzip")
            .arg("-oq")
            .arg("--")
            .arg(&canon)
            .arg("-d")
            .arg(dest)
            .status()
        {
            if st.success() {
                return Ok(());
            }
        }
    }
    // 3. Fallback to 7z
    if let Ok(st) = Command::new("7z")
        .args(["x", "-y"])
        .arg(format!("-o{}", dest.display()))
        .arg("--")
        .arg(&canon)
        .status()
    {
        if st.success() {
            return Ok(());
        }
    }
    Err(format!(
        "Could not extract {} (install bsdtar, unzip, or p7zip)",
        archive.display()
    ))
}

fn sanitize_slug(raw: &str) -> String {
    let s: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = s.trim_matches('_');
    if trimmed.is_empty() {
        format!("mod_{}", now_unix_secs())
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn collect_relative_files(base: &Path, cur: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = fs::read_dir(cur) {
        for e in rd.flatten() {
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            let ft = meta.file_type();
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                collect_relative_files(base, &p, out);
            } else if ft.is_file() {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push(rel.to_path_buf());
                }
            }
        }
    }
}

/// Known top-level directory names that signal an archive is already rooted at the game's install dir.
fn is_known_game_root_prefix(name: &str, install_path: &Path, layout: &GameModLayout) -> bool {
    let low = name.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "archive"
            | "r6"
            | "red4ext"
            | "bin"
            | "bepinex"
            | "data"
            | "natives"
            | "nativepc"
            | "reframework"
            | "mods"
            | "plugins"
            | "scripts"
            | "dlc"
            | "lml"
            | "modules"
            | "modengine2"
            | "gamedata"
            | "melonloader"
            | "qmods"
    ) {
        return true;
    }
    // Check first path component of any resolved ModRoot
    for r in &layout.roots {
        if let Some(first) = Path::new(&r.rel_path).components().next() {
            if first.as_os_str().to_string_lossy().eq_ignore_ascii_case(name) {
                return true;
            }
        }
    }
    // Check if an identical directory already exists directly in the game's install root
    install_path.join(name).is_dir()
}

fn infer_target_root<'a>(
    files: &[PathBuf],
    layout: &'a GameModLayout,
    preferred_root_key: Option<&str>,
) -> Option<&'a ModRoot> {
    // 1. Extension-based routing for flat Nexus archives (e.g. `.archive`, `.reds`, `.pak`, `.esp`)
    let mut ext_counts: HashMap<String, usize> = HashMap::new();
    for f in files {
        if let Some(ext) = f.extension().and_then(|e| e.to_str()) {
            *ext_counts.entry(ext.to_ascii_lowercase()).or_insert(0) += 1;
        }
    }
    let find_key = |keys: &[&str]| -> Option<&'a ModRoot> {
        for k in keys {
            if let Some(r) = layout.roots.iter().find(|r| r.key == *k) {
                return Some(r);
            }
        }
        None
    };
    if ext_counts.contains_key("archive") {
        if let Some(r) = find_key(&["archives"]) {
            return Some(r);
        }
    }
    if ext_counts.contains_key("reds") {
        if let Some(r) = find_key(&["scripts"]) {
            return Some(r);
        }
    }
    if ext_counts.contains_key("yaml") || ext_counts.contains_key("yml") {
        if let Some(r) = find_key(&["tweaks"]) {
            return Some(r);
        }
    }
    if ext_counts.contains_key("pak")
        || ext_counts.contains_key("ucas")
        || ext_counts.contains_key("utoc")
    {
        if let Some(r) = find_key(&["paks"]) {
            return Some(r);
        }
    }
    if ext_counts.contains_key("esp")
        || ext_counts.contains_key("esm")
        || ext_counts.contains_key("esl")
        || ext_counts.contains_key("ba2")
        || ext_counts.contains_key("bsa")
    {
        if let Some(r) = find_key(&["data"]) {
            return Some(r);
        }
    }

    // 2. Currently selected location tab root
    if let Some(pref) = preferred_root_key {
        if let Some(r) = layout.roots.iter().find(|r| r.key == pref) {
            return Some(r);
        }
    }
    // 3. Primary root
    layout.roots.first()
}

/// Extract a mod archive, sniff its directory tree against the game's install layout,
/// stage it permanently under `~/.local/share/steam-rust/mod_staging/<appid>/<slug>/`,
/// and hardlink-deploy every file into `install_path` (with copy fallback across filesystems).
pub fn install_mod_archive(
    appid: u32,
    install_path: &Path,
    layout: &GameModLayout,
    archive_path: &Path,
    preferred_root_key: Option<&str>,
) -> Result<ArchiveInstallOutcome, String> {
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    let raw_stem = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("LocalMod")
        .trim_end_matches(".tar")
        .to_string();

    let tmp_dir = make_unique_temp_dir("vapor-mod-extract")?;
    let extract_res = extract_archive_to(archive_path, &tmp_dir);
    if let Err(e) = extract_res {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(e);
    }

    // Unwrap single wrapper folder (unless that folder IS a known game root prefix like `archive` or `r6`)
    let mut payload_root = tmp_dir.clone();
    loop {
        let Ok(rd) = fs::read_dir(&payload_root) else {
            break;
        };
        let entries: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| !n.starts_with('.') && n != "__MACOSX")
                    .unwrap_or(false)
            })
            .collect();
        if entries.len() == 1 && entries[0].is_dir() {
            let name = entries[0]
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if is_known_game_root_prefix(name, install_path, layout) {
                break;
            }
            payload_root = entries[0].clone();
        } else {
            break;
        }
    }

    let mut raw_files = Vec::new();
    collect_relative_files(&payload_root, &payload_root, &mut raw_files);
    if raw_files.is_empty() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("Archive contained no installable files".into());
    }

    // Check if top-level dirs match known game root prefixes (multi-root / Nexus game-root layout)
    let top_dirs: Vec<String> = fs::read_dir(&payload_root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(|s| s.to_string()))
        .collect();
    let is_game_rooted = top_dirs
        .iter()
        .any(|d| is_known_game_root_prefix(d, install_path, layout));

    let mut mapped: Vec<(PathBuf, PathBuf)> = Vec::new(); // (src_abs, target_rel_to_deploy_base)
    let mut matched_roots: Vec<(&str, &str, &str)> = Vec::new(); // (key, label, rel_path)
    let mut deploy_base: Option<PathBuf> = None;

    if is_game_rooted {
        for rel in &raw_files {
            // Skip stray root-level README/license docs outside game subdirs
            if rel.components().count() == 1 {
                let low = rel.to_string_lossy().to_ascii_lowercase();
                if low.ends_with(".txt") || low.ends_with(".md") || low.ends_with(".url") {
                    continue;
                }
            }
            mapped.push((payload_root.join(rel), rel.clone()));
            for r in &layout.roots {
                let r_rel = Path::new(&r.rel_path);
                if rel.starts_with(r_rel)
                    && !matched_roots.iter().any(|(k, _, _)| *k == r.key.as_str())
                {
                    matched_roots.push((r.key.as_str(), r.label.as_str(), r.rel_path.as_str()));
                }
            }
        }
    } else if let Some(target_root) = infer_target_root(&raw_files, layout, preferred_root_key) {
        if let Ok(rel_prefix) = target_root.abs_path.strip_prefix(install_path) {
            for rel in &raw_files {
                mapped.push((payload_root.join(rel), rel_prefix.join(rel)));
            }
        } else {
            // Target custom folder lives outside `install_path` (e.g. Proton AppData or external ModEngine dir)
            deploy_base = Some(target_root.abs_path.clone());
            for rel in &raw_files {
                mapped.push((payload_root.join(rel), rel.clone()));
            }
        }
        matched_roots.push((
            target_root.key.as_str(),
            target_root.label.as_str(),
            target_root.rel_path.as_str(),
        ));
    } else {
        for rel in &raw_files {
            mapped.push((payload_root.join(rel), PathBuf::from("mods").join(rel)));
        }
    }

    if mapped.is_empty() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("No deployable mod files found inside archive".into());
    }

    // Determine stable staging slug (avoid clobbering a different mod with same name)
    let base_slug = sanitize_slug(&raw_stem);
    let staging_parent = mod_staging_root(appid);
    let mut slug = base_slug.clone();
    if staging_parent.join(&slug).exists() {
        slug = format!("{}_{}", base_slug, now_unix_secs() % 100_000);
    }
    let pkg_dir = staging_parent.join(&slug);
    let files_dir = pkg_dir.join("files");

    let mut deployed_rel_strings = Vec::with_capacity(mapped.len());
    for (src_abs, target_rel) in &mapped {
        // Security: reject path traversal (`..`, absolute, newlines) and symlinks inside untrusted archives
        let rel_str = target_rel.to_string_lossy();
        if !is_safe_rel_path(&rel_str) {
            continue;
        }
        if !fs::symlink_metadata(src_abs)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let staged_file = files_dir.join(target_rel);
        if let Some(p) = staged_file.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::copy(src_abs, &staged_file).map_err(|e| e.to_string())?;
        deployed_rel_strings.push(target_rel.to_string_lossy().into_owned());
    }

    let _ = fs::remove_dir_all(&tmp_dir);

    if deployed_rel_strings.is_empty() {
        let _ = fs::remove_dir_all(&pkg_dir);
        return Err("Archive paths were rejected as unsafe".into());
    }

    let (root_key, root_label, rel_location) = match matched_roots.len() {
        0 => ("staged".into(), "Game Root".into(), "Game Root".into()),
        1 => (
            matched_roots[0].0.to_string(),
            matched_roots[0].1.to_string(),
            matched_roots[0].2.to_string(),
        ),
        n => (
            matched_roots[0].0.to_string(),
            format!("Multi ({n} dirs)"),
            format!("{} + {} more", matched_roots[0].2, n - 1),
        ),
    };

    let effective_deploy_root = deploy_base.as_deref().unwrap_or(install_path);
    if let Err(e) = deploy_staged_files(&pkg_dir, effective_deploy_root, &deployed_rel_strings) {
        undeploy_staged_files(effective_deploy_root, &deployed_rel_strings);
        let _ = fs::remove_dir_all(&pkg_dir);
        return Err(e);
    }

    let meta = StagedMeta {
        slug,
        name: raw_stem.clone(),
        enabled: true,
        installed_ts: now_unix_secs(),
        root_key,
        root_label: root_label.clone(),
        rel_location: rel_location.clone(),
        deploy_base,
        files: deployed_rel_strings.clone(),
    };
    save_staged_meta(&pkg_dir, &meta)?;

    Ok(ArchiveInstallOutcome {
        mod_name: raw_stem,
        file_count: deployed_rel_strings.len(),
        location_summary: if matched_roots.len() > 1 {
            format!("{} folders ({})", matched_roots.len(), rel_location)
        } else {
            rel_location
        },
    })
}

// ---------------------------------------------------------------------------
// Interactive Mod Archive Installer (Preview, Selective Extraction & Target)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct ArchivePreviewFile {
    pub rel_path: String,
    pub top_folder: String,
    pub size_bytes: u64,
    pub selected: bool,
    pub is_clutter: bool,
}

#[derive(Clone, Debug)]
pub struct ArchivePreview {
    pub appid: u32,
    pub archive_name: String,
    pub default_mod_name: String,
    pub tmp_dir: PathBuf,
    pub payload_root: PathBuf,
    pub files: Vec<ArchivePreviewFile>,
    pub top_folders: Vec<String>,
    pub suggested_target_key: String,
    pub suggested_is_game_rooted: bool,
}

/// Detect typical non-mod archive clutter (screenshots, preview images, READMEs, URL shortcuts, macOS metadata).
/// Files flagged as clutter are auto-unchecked in the Interactive Installer modal but remain toggleable.
pub fn is_likely_mod_clutter(rel_path: &str) -> bool {
    let norm = rel_path.replace('\\', "/");
    let low = norm.to_ascii_lowercase();
    let parts: Vec<&str> = low.split('/').collect();
    if parts
        .iter()
        .any(|p| matches!(*p, "__macosx" | "screenshots" | "screenshot" | "previews" | "preview" | "images" | "docs"))
    {
        return true;
    }
    let fname = parts.last().copied().unwrap_or("");
    if fname.starts_with('.') || fname == "thumbs.db" || fname == "desktop.ini" {
        return true;
    }
    if fname.ends_with(".url")
        || fname.ends_with(".lnk")
        || fname.ends_with(".md")
        || fname.ends_with(".pdf")
        || fname.starts_with("readme")
        || fname.starts_with("changelog")
        || fname.starts_with("license")
        || fname.starts_with("credits")
    {
        return true;
    }
    let is_root_level = parts.len() == 1;
    if is_root_level
        && (fname.ends_with(".txt")
            || fname.ends_with(".png")
            || fname.ends_with(".jpg")
            || fname.ends_with(".jpeg")
            || fname.ends_with(".webp")
            || fname.ends_with(".gif")
            || fname.ends_with(".bmp"))
    {
        return true;
    }
    false
}

/// Native Linux directory picker (`zenity` or `kdialog`) for choosing a custom mod destination folder.
pub fn pick_directory_dialog(title: &str, start_dir: Option<&Path>) -> Option<PathBuf> {
    if let Ok(out) = Command::new("zenity")
        .args(["--file-selection", "--directory", &format!("--title={title}")])
        .current_dir(start_dir.unwrap_or_else(|| Path::new(".")))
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
    let start = start_dir
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| ".".into());
    if let Ok(out) = Command::new("kdialog")
        .args(["--getexistingdirectory", &start, "--title", title])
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

/// Extract a mod archive into a temporary staging directory and build an interactive preview
/// showing all files, auto-unchecked clutter, top-level folders, and Vapor's suggested destination.
pub fn prepare_mod_archive_preview(
    appid: u32,
    install_path: &Path,
    layout: &GameModLayout,
    archive_path: &Path,
    preferred_root_key: Option<&str>,
) -> Result<ArchivePreview, String> {
    if !archive_path.is_file() {
        return Err(format!("Archive not found: {}", archive_path.display()));
    }
    let archive_name = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("mod.zip")
        .to_string();
    let default_mod_name = archive_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("LocalMod")
        .trim_end_matches(".tar")
        .to_string();

    let tmp_dir = make_unique_temp_dir("vapor-mod-preview")?;
    if let Err(e) = extract_archive_to(archive_path, &tmp_dir) {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(e);
    }

    // Unwrap single non-game-root wrapper folder so users see clean contents immediately
    let mut payload_root = tmp_dir.clone();
    loop {
        let Ok(rd) = fs::read_dir(&payload_root) else {
            break;
        };
        let entries: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| !n.starts_with('.') && n != "__MACOSX")
                    .unwrap_or(false)
            })
            .collect();
        if entries.len() == 1 && entries[0].is_dir() {
            let name = entries[0]
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if is_known_game_root_prefix(name, install_path, layout) {
                break;
            }
            payload_root = entries[0].clone();
        } else {
            break;
        }
    }

    let mut raw_files = Vec::new();
    collect_relative_files(&payload_root, &payload_root, &mut raw_files);
    if raw_files.is_empty() {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err("Archive contained no files".into());
    }

    let top_dirs: Vec<String> = fs::read_dir(&payload_root)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .filter(|n| !n.starts_with('.') && n != "__MACOSX")
        .collect();
    let is_game_rooted = top_dirs
        .iter()
        .any(|d| is_known_game_root_prefix(d, install_path, layout));

    let suggested_target_key = if is_game_rooted {
        "__game_root__".to_string()
    } else if let Some(pref) = preferred_root_key {
        if layout.roots.iter().any(|r| r.key == pref) {
            pref.to_string()
        } else {
            infer_target_root(&raw_files, layout, preferred_root_key)
                .map(|r| r.key.clone())
                .unwrap_or_else(|| "__game_root__".into())
        }
    } else {
        infer_target_root(&raw_files, layout, preferred_root_key)
            .map(|r| r.key.clone())
            .unwrap_or_else(|| "__game_root__".into())
    };

    let mut files: Vec<ArchivePreviewFile> = Vec::with_capacity(raw_files.len());
    let mut folder_set: HashSet<String> = HashSet::new();
    for rel in &raw_files {
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if rel_str.starts_with("__MACOSX/") || rel_str.contains("/__MACOSX/") {
            continue;
        }
        let top_folder = match rel_str.split_once('/') {
            Some((first, _)) => {
                folder_set.insert(first.to_string());
                first.to_string()
            }
            None => String::new(),
        };
        let size_bytes = fs::metadata(payload_root.join(rel))
            .map(|m| m.len())
            .unwrap_or(0);
        let clutter = is_likely_mod_clutter(&rel_str);
        files.push(ArchivePreviewFile {
            rel_path: rel_str,
            top_folder,
            size_bytes,
            selected: !clutter,
            is_clutter: clutter,
        });
    }
    // If every single file was classified as clutter (e.g. a pure texture/doc pack), keep all selected
    if files.iter().all(|f| !f.selected) {
        for f in &mut files {
            f.selected = true;
        }
    }
    files.sort_by(|a, b| a.rel_path.to_lowercase().cmp(&b.rel_path.to_lowercase()));
    let mut top_folders: Vec<String> = folder_set.into_iter().collect();
    top_folders.sort_by_key(|a| a.to_lowercase());

    Ok(ArchivePreview {
        appid,
        archive_name,
        default_mod_name,
        tmp_dir,
        payload_root,
        files,
        top_folders,
        suggested_target_key,
        suggested_is_game_rooted: is_game_rooted,
    })
}

/// Commit the user's chosen files and destination folder from `ArchivePreview` into Vapor's
/// managed staging directory (`mod_staging/<appid>/<slug>/`) and deploy them via hardlink/copy.
/// Supports destinations BOTH inside `install_path` and outside `install_path` (via `deploy_base`).
#[allow(clippy::too_many_arguments)]
pub fn install_mod_archive_selection(
    appid: u32,
    install_path: &Path,
    preview: &ArchivePreview,
    mod_name: &str,
    selected_rel_paths: &[String],
    strip_folder: Option<&str>,
    target_abs_dir: &Path,
    target_root_key: &str,
    target_root_label: &str,
    target_rel_location: &str,
) -> Result<ArchiveInstallOutcome, String> {
    if selected_rel_paths.is_empty() {
        return Err("Select at least one file to install".into());
    }
    let clean_name = if mod_name.trim().is_empty() {
        preview.default_mod_name.clone()
    } else {
        mod_name.trim().to_string()
    };

    let (deploy_base, in_install_prefix): (Option<PathBuf>, PathBuf) =
        if let Ok(rel_prefix) = target_abs_dir.strip_prefix(install_path) {
            (None, rel_prefix.to_path_buf())
        } else {
            (Some(target_abs_dir.to_path_buf()), PathBuf::new())
        };

    let base_slug = sanitize_slug(&clean_name);
    let staging_parent = mod_staging_root(appid);
    let mut slug = base_slug.clone();
    if staging_parent.join(&slug).exists() {
        slug = format!("{}_{}", base_slug, now_unix_secs() % 100_000);
    }
    let pkg_dir = staging_parent.join(&slug);
    let files_dir = pkg_dir.join("files");

    let mut deployed_rel_strings = Vec::with_capacity(selected_rel_paths.len());
    for rel_str in selected_rel_paths {
        // Security: reject path traversal (`..`, absolute, newlines) inside archive entries
        if !is_safe_rel_path(rel_str) {
            continue;
        }
        let src_rel = Path::new(rel_str);
        let src_abs = preview.payload_root.join(src_rel);
        if !fs::symlink_metadata(&src_abs)
            .map(|m| m.file_type().is_file())
            .unwrap_or(false)
        {
            continue;
        }
        let stripped = if let Some(prefix) = strip_folder {
            let p_slash = format!("{}/", prefix.trim_end_matches('/'));
            if let Some(rest) = rel_str.strip_prefix(&p_slash) {
                PathBuf::from(rest)
            } else {
                src_rel.to_path_buf()
            }
        } else {
            src_rel.to_path_buf()
        };
        if !is_safe_rel_path(&stripped.to_string_lossy()) {
            continue;
        }
        let target_rel = if in_install_prefix.as_os_str().is_empty() {
            stripped
        } else {
            in_install_prefix.join(stripped)
        };
        let target_rel_str = target_rel.to_string_lossy().into_owned();
        if !is_safe_rel_path(&target_rel_str) {
            continue;
        }
        let staged_file = files_dir.join(&target_rel);
        if let Some(p) = staged_file.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::copy(&src_abs, &staged_file).map_err(|e| e.to_string())?;
        deployed_rel_strings.push(target_rel_str);
    }

    if deployed_rel_strings.is_empty() {
        let _ = fs::remove_dir_all(&pkg_dir);
        return Err("No valid files were staged from the selected archive entries".into());
    }

    let effective_deploy_root = deploy_base.as_deref().unwrap_or(install_path);
    fs::create_dir_all(effective_deploy_root).map_err(|e| e.to_string())?;
    if let Err(e) = deploy_staged_files(&pkg_dir, effective_deploy_root, &deployed_rel_strings) {
        undeploy_staged_files(effective_deploy_root, &deployed_rel_strings);
        let _ = fs::remove_dir_all(&pkg_dir);
        return Err(e);
    }

    let meta = StagedMeta {
        slug,
        name: clean_name.clone(),
        enabled: true,
        installed_ts: now_unix_secs(),
        root_key: target_root_key.to_string(),
        root_label: target_root_label.to_string(),
        rel_location: target_rel_location.to_string(),
        deploy_base,
        files: deployed_rel_strings.clone(),
    };
    save_staged_meta(&pkg_dir, &meta)?;

    let _ = fs::remove_dir_all(&preview.tmp_dir);

    Ok(ArchiveInstallOutcome {
        mod_name: clean_name,
        file_count: deployed_rel_strings.len(),
        location_summary: target_rel_location.to_string(),
    })
}

// ============================================================================
// Mod Crash Bisector (Binary Search / `git bisect` for Mods with Pinned Baseline)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum BisectModKind {
    Local,
    Workshop,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BisectModKey {
    pub kind: BisectModKind,
    pub id: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BisectModRole {
    Pinned,
    ActiveHalf,
    DisabledHalf,
    Eliminated,
    Suspect,
}

#[derive(Clone, Debug)]
pub struct BisectModEntry {
    pub key: BisectModKey,
    pub name: String,
    pub name_lower: String,
    pub root_label: String,
    pub root_lower: String,
    pub initially_enabled: bool,
    pub suggested_pin: bool,
    pub pin_reason: Option<String>,
    pub role: BisectModRole,
}

const EMBEDDED_BASELINE_MODS_JSON: &str = include_str!("../assets/baseline_mods.json");

fn baseline_mods_cache_path() -> PathBuf {
    app_cache_dir().join("baseline_mods.json")
}

/// Sync the compact static `baseline_mods.json` index weekly (7-day TTL) into `~/.cache/vapor/`.
pub fn sync_baseline_mods_db_if_stale() {
    let cache = baseline_mods_cache_path();
    if let Ok(meta) = fs::metadata(&cache) {
        if let Ok(age) = meta.modified().and_then(|t| t.elapsed().map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::Other, "clock")
        })) {
            if age < Duration::from_secs(7 * 86_400) {
                return;
            }
        }
    }
    let _ = std::thread::Builder::new()
        .name("vapor-baseline-mods".into())
        .spawn(move || {
            let Ok(out) = Command::new("curl")
                .args([
                    "-fsSL",
                    "--connect-timeout",
                    "4",
                    "--max-time",
                    "10",
                    "https://raw.githubusercontent.com/jJohn313/vapor/main/assets/baseline_mods.json",
                ])
                .stderr(std::process::Stdio::null())
                .output()
            else {
                return;
            };
            if !out.status.success() {
                return;
            }
            let body = String::from_utf8_lossy(&out.stdout);
            if body.contains("\"_global\"") && body.len() > 32 && body.len() < 256 * 1024 {
                if let Some(parent) = cache.parent() {
                    let _ = fs::create_dir_all(parent);
                }
                let tmp = cache.with_extension("json.tmp");
                if fs::write(&tmp, body.as_bytes()).is_ok() {
                    let _ = fs::rename(&tmp, &cache);
                }
            }
        });
}

fn extract_json_string_array(json: &str, key: &str) -> Vec<String> {
    let needle = format!("\"{key}\"");
    let Some(pos) = json.find(&needle) else {
        return Vec::new();
    };
    let rest = &json[pos + needle.len()..];
    let Some(colon) = rest.find(':') else {
        return Vec::new();
    };
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('[') {
        return Vec::new();
    }
    let Some(end) = after_colon.find(']') else {
        return Vec::new();
    };
    let inner = &after_colon[1..end];
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut s = String::new();
            let mut esc = false;
            for ch in chars.by_ref() {
                if esc {
                    s.push(ch);
                    esc = false;
                } else if ch == '\\' {
                    esc = true;
                } else if ch == '"' {
                    break;
                } else {
                    s.push(ch);
                }
            }
            if !s.trim().is_empty() {
                out.push(s.trim().to_lowercase());
            }
        }
    }
    out
}

fn extract_object_slice<'a>(json: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = json.find(&needle)?;
    let rest = &json[pos + needle.len()..];
    let colon = rest.find(':')?;
    let after = rest[colon + 1..].trim_start();
    if !after.starts_with('{') {
        return None;
    }
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, b) in after.bytes().enumerate() {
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
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&after[..=i]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Parse the 3-tier `baseline_mods.json` (v2 structured `"games"` schema with v1 flat fallback).
pub fn parse_baseline_game_profile(json: &str, appid: u32) -> BaselineGameProfile {
    let mut profile = BaselineGameProfile::default();
    for s in extract_json_string_array(json, "_global") {
        profile.core_plugins.insert(s);
    }
    if appid == 0 {
        return profile;
    }
    let id_key = appid.to_string();
    if let Some(games_obj) = extract_object_slice(json, "games") {
        if let Some(game_obj) = extract_object_slice(games_obj, &id_key) {
            profile.mod_roots = extract_json_string_array(game_obj, "mod_roots");
            profile.protected_loaders = extract_json_string_array(game_obj, "protected_loaders");
            for s in extract_json_string_array(game_obj, "core_plugins") {
                profile.core_plugins.insert(s);
            }
            return profile;
        }
    }
    // Backward-compatible v1 flat schema fallback
    for s in extract_json_string_array(json, &id_key) {
        profile.core_plugins.insert(s);
    }
    profile
}

/// Parse `_global` + `<appid>` baseline framework stems from `baseline_mods.json`.
pub fn parse_baseline_mods_json(json: &str, appid: u32) -> HashSet<String> {
    parse_baseline_game_profile(json, appid).core_plugins
}

/// Load full 3-tier game profile from `~/.cache/vapor/baseline_mods.json`, falling back to embedded JSON.
pub fn load_baseline_game_profile(appid: u32) -> BaselineGameProfile {
    if let Ok(raw) = fs::read_to_string(baseline_mods_cache_path()) {
        if raw.contains("\"_global\"") && raw.contains("\"version\": 2") {
            let p = parse_baseline_game_profile(&raw, appid);
            if !p.core_plugins.is_empty() || !p.mod_roots.is_empty() {
                return p;
            }
        }
    }
    parse_baseline_game_profile(EMBEDDED_BASELINE_MODS_JSON, appid)
}

/// Load baseline mod stems from `~/.cache/vapor/baseline_mods.json`, falling back to the embedded JSON.
pub fn load_baseline_mod_stems(appid: u32) -> HashSet<String> {
    load_baseline_game_profile(appid).core_plugins
}

/// Detect which curated `protected_loaders` actually exist on disk inside `game_path` (never toggled).
pub fn detect_active_protected_loaders(game_path: &Path, profile: &BaselineGameProfile) -> Vec<String> {
    let mut active = Vec::new();
    for rel in &profile.protected_loaders {
        let p = game_path.join(rel);
        if p.exists() {
            let label = Path::new(rel)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(rel)
                .to_string();
            if !active.contains(&label) {
                active.push(label);
            }
        }
    }
    active
}

fn normalize_mod_stem(name: &str) -> String {
    let low = name.trim().to_lowercase();
    let stem = [
        ".archive", ".xl", ".reds", ".dll", ".asi", ".pak", ".esp", ".esm", ".esl", ".zip", ".7z",
    ]
    .iter()
    .find_map(|ext| low.strip_suffix(ext))
    .unwrap_or(&low);
    stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '-' || c == ' ')
        .to_string()
}

/// Extract dependency stems from Stardew (`Dependencies: [{ UniqueID }]`) or Thunderstore (`dependencies: ["Author-Pkg-Ver"]`).
pub fn parse_json_manifest_dependencies(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    // Thunderstore string array `"dependencies": ["Author-Pkg-1.2.3"]`
    for entry in extract_json_string_array(raw, "dependencies") {
        let parts: Vec<&str> = entry.split('-').collect();
        if parts.len() >= 2 {
            out.push(parts[1].trim().to_lowercase());
            out.push(format!("{}-{}", parts[0].trim(), parts[1].trim()));
        } else {
            out.push(entry);
        }
    }
    // Stardew / SMAPI `"Dependencies": [{ "UniqueID": "Pathoschild.ContentPatcher" }]`
    let mut rest = raw;
    while let Some(idx) = rest.find("\"UniqueID\"") {
        let after = &rest[idx + "\"UniqueID\"".len()..];
        let Some(colon) = after.find(':') else { break };
        let val_start = after[colon + 1..].trim_start();
        if let Some(stripped) = val_start.strip_prefix('"') {
            if let Some(end_q) = stripped.find('"') {
                let uid = stripped[..end_q].trim().to_lowercase();
                if !uid.is_empty() {
                    if let Some((_, short)) = uid.rsplit_once('.') {
                        out.push(short.to_string());
                    }
                    out.push(uid);
                }
            }
        }
        rest = after;
    }
    out
}

/// Extract `<packageId>` / `<displayName>` dependencies inside RimWorld `<modDependencies>...</modDependencies>`.
pub fn parse_rimworld_about_dependencies(raw: &str) -> Vec<String> {
    let lower = raw.to_lowercase();
    let Some(start) = lower.find("<moddependencies>") else {
        return Vec::new();
    };
    let Some(end_rel) = lower[start..].find("</moddependencies>") else {
        return Vec::new();
    };
    let block = &raw[start..start + end_rel];
    let mut out = Vec::new();
    for tag in ["packageId", "displayName"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        let mut rest = block;
        while let Some(i) = rest.find(&open) {
            let inner = &rest[i + open.len()..];
            let Some(e) = inner.find(&close) else { break };
            let val = inner[..e].trim().to_lowercase();
            if !val.is_empty() {
                if tag == "packageId" {
                    if let Some((_, short)) = val.rsplit_once('.') {
                        out.push(short.to_string());
                    }
                }
                out.push(val);
            }
            rest = &inner[e + close.len()..];
        }
    }
    out
}

/// Parse Bethesda `TES4` plugin header `MAST` subrecords and return lowercased master stems.
pub fn parse_bethesda_tes4_masters(bytes: &[u8]) -> Vec<String> {
    if bytes.len() < 24 || &bytes[0..4] != b"TES4" {
        return Vec::new();
    }
    let data_size = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]) as usize;
    let end = (24 + data_size).min(bytes.len()).min(65_536);
    let mut pos = 24usize;
    let mut out = Vec::new();
    while pos + 6 <= end {
        let sig = &bytes[pos..pos + 4];
        let sz = u16::from_le_bytes([bytes[pos + 4], bytes[pos + 5]]) as usize;
        pos += 6;
        if pos + sz > end {
            break;
        }
        if sig == b"MAST" {
            let raw = &bytes[pos..pos + sz];
            let nul = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
            if let Ok(s) = std::str::from_utf8(&raw[..nul]) {
                let stem = normalize_mod_stem(s);
                if !stem.is_empty() {
                    out.push(stem);
                }
            }
        }
        pos += sz;
    }
    out
}

/// Scan local proxy DLLs, `manifest.json`, RimWorld `About/About.xml`, and Bethesda `TES4` `MAST`
/// headers across `game_path` and `mod_roots` to auto-pin real structural dependencies offline.
pub fn scan_local_mod_dependencies(game_path: &Path, mod_roots: &[PathBuf]) -> HashSet<String> {
    let mut stems = HashSet::new();
    const PROXY_DLLS: &[&str] = &[
        "dinput8.dll",
        "winhttp.dll",
        "version.dll",
        "dxgi.dll",
        "xinput1_3.dll",
    ];
    for dll in PROXY_DLLS {
        if game_path.join(dll).is_file() {
            stems.insert(normalize_mod_stem(dll));
        }
    }

    let mut files_scanned = 0usize;
    const MAX_FILES: usize = 600;
    let mut stack: Vec<(PathBuf, u8)> = mod_roots.iter().map(|p| (p.clone(), 0)).collect();
    while let Some((dir, depth)) = stack.pop() {
        if files_scanned >= MAX_FILES {
            break;
        }
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            if files_scanned >= MAX_FILES {
                break;
            }
            let p = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                if depth < 2 {
                    stack.push((p, depth + 1));
                }
                continue;
            }
            let Some(fname) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let low = fname.to_lowercase();
            if low == "manifest.json" {
                files_scanned += 1;
                if let Ok(raw) = fs::read_to_string(&p) {
                    for dep in parse_json_manifest_dependencies(&raw) {
                        stems.insert(dep);
                    }
                }
            } else if low == "about.xml" {
                files_scanned += 1;
                if let Ok(raw) = fs::read_to_string(&p) {
                    for dep in parse_rimworld_about_dependencies(&raw) {
                        stems.insert(dep);
                    }
                }
            } else if low.ends_with(".esp") || low.ends_with(".esm") || low.ends_with(".esl") {
                files_scanned += 1;
                if let Ok(mut f) = fs::File::open(&p) {
                    use std::io::Read;
                    let mut buf = vec![0u8; 4096];
                    if let Ok(n) = f.read(&mut buf) {
                        buf.truncate(n);
                        for mast in parse_bethesda_tes4_masters(&buf) {
                            stems.insert(mast);
                        }
                    }
                }
            }
        }
    }
    stems
}

fn stem_matches_set(name_stem: &str, set: &HashSet<String>) -> bool {
    if name_stem.is_empty() || set.is_empty() {
        return false;
    }
    if set.contains(name_stem) {
        return true;
    }
    for tok in set {
        if tok.len() < 4 {
            continue;
        }
        if let Some(rest) = name_stem.strip_prefix(tok.as_str()) {
            if rest.is_empty()
                || rest.starts_with(|c: char| {
                    c == ' ' || c == '_' || c == '-' || c == '.' || c == 'v' || c.is_ascii_digit()
                })
            {
                return true;
            }
        }
    }
    false
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BisectPhase {
    Setup,
    Testing,
    Found,
    Verifying,
    PairwiseConflict,
}

#[derive(Clone, Debug)]
pub struct BisectSession {
    pub appid: u32,
    pub phase: BisectPhase,
    pub step: usize,
    pub verified: bool,
    pub protected_loaders: Vec<String>,
    pub mods: Vec<BisectModEntry>,
}

#[derive(Clone, Debug, Default)]
pub struct BaselineGameProfile {
    pub mod_roots: Vec<String>,
    pub protected_loaders: Vec<String>,
    pub core_plugins: HashSet<String>,
}

/// Heuristic detector for baseline mod loaders / core frameworks that should usually stay
/// pinned (never disabled) while bisecting a crash.
/// Matches ONLY the mod's own `name` (never `root_label`, otherwise every plugin living inside
/// a `RED4ext/`, `Redscript/`, or `Cyber Engine Tweaks/` folder would be falsely flagged!).
pub fn is_likely_baseline_mod(name: &str, _root_label: &str) -> bool {
    let low = name.to_lowercase();
    let trimmed = low.trim();

    // Strip common archive/script extensions and leading load-order digits (e.g. "000_ArchiveXL.archive")
    let stem = trimmed
        .strip_suffix(".archive")
        .or_else(|| trimmed.strip_suffix(".xl"))
        .or_else(|| trimmed.strip_suffix(".reds"))
        .or_else(|| trimmed.strip_suffix(".dll"))
        .or_else(|| trimmed.strip_suffix(".asi"))
        .or_else(|| trimmed.strip_suffix(".pak"))
        .or_else(|| trimmed.strip_suffix(".esp"))
        .or_else(|| trimmed.strip_suffix(".esm"))
        .or_else(|| trimmed.strip_suffix(".esl"))
        .unwrap_or(trimmed);
    let clean_stem = stem
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '_' || c == '-' || c == ' ');

    if clean_stem == "cet" || clean_stem == "mcm" {
        return true;
    }

    // Strict core runtime loaders/extenders only (never feature/content mods like EquipmentEx or
    // anything containing the generic word "framework" — those belong in the bisect pool!).
    const PREFIX_FRAMEWORKS: &[&str] = &[
        "archivexl",
        "tweakxl",
        "codeware",
        "red4ext",
        "redscript",
        "cyber engine tweaks",
        "cyber_engine_tweaks",
        "input loader",
        "input_loader",
        "reddata",
        "redfilesystem",
        "redhttpclient",
    ];
    for tok in PREFIX_FRAMEWORKS {
        if let Some(rest) = clean_stem.strip_prefix(tok) {
            if rest.is_empty()
                || rest.starts_with(|c: char| {
                    c == ' ' || c == '_' || c == '-' || c == '.' || c == 'v' || c.is_ascii_digit()
                })
            {
                return true;
            }
        }
    }

    // Unambiguous engine/loader binaries safe for substring matching (no generic "framework"!)
    const CONTAINS_FRAMEWORKS: &[&str] = &[
        "bepinex",
        "ue4ss",
        "skse",
        "f4se",
        "sfse",
        "nvse",
        "obse",
        "reframework",
        "address library",
        "script extender",
        "melonloader",
        "smapi",
        "harmony",
        "mod engine",
        "modloader",
        "mod loader",
        "dinput8",
        "engine fixes",
        "corelib",
        "core lib",
    ];
    CONTAINS_FRAMEWORKS.iter().any(|n| clean_stem.contains(n))
}

impl BisectSession {
    pub fn new_setup(appid: u32, mods: Vec<BisectModEntry>) -> Self {
        let empty = HashSet::new();
        Self::new_setup_with_deps(appid, mods, &empty, &empty)
    }

    pub fn new_setup_with_deps(
        appid: u32,
        mut mods: Vec<BisectModEntry>,
        baseline_db_stems: &HashSet<String>,
        local_dep_stems: &HashSet<String>,
    ) -> Self {
        for m in &mut mods {
            m.name_lower = m.name.to_lowercase();
            m.root_lower = m.root_label.to_lowercase();
            let stem = normalize_mod_stem(&m.name);
            let reason = if is_likely_baseline_mod(&m.name, &m.root_label) {
                Some("Framework".to_string())
            } else if stem_matches_set(&stem, baseline_db_stems) {
                Some("Baseline DB".to_string())
            } else if stem_matches_set(&stem, local_dep_stems) {
                Some("Dependency".to_string())
            } else {
                None
            };
            m.suggested_pin = reason.is_some();
            m.pin_reason = reason;
            m.role = BisectModRole::ActiveHalf;
        }
        mods.sort_by(|a, b| {
            b.suggested_pin
                .cmp(&a.suggested_pin)
                .then_with(|| a.name_lower.cmp(&b.name_lower))
        });
        Self {
            appid,
            phase: BisectPhase::Setup,
            step: 0,
            verified: false,
            protected_loaders: Vec::new(),
            mods,
        }
    }

    pub fn pinned_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|m| m.role == BisectModRole::Pinned)
            .count()
    }

    pub fn unpinned_pool_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|m| m.role != BisectModRole::Pinned)
            .count()
    }

    pub fn suggested_unpinned_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|m| m.suggested_pin && m.role != BisectModRole::Pinned)
            .count()
    }

    pub fn active_half_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|m| m.role == BisectModRole::ActiveHalf)
            .count()
    }

    pub fn disabled_half_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|m| m.role == BisectModRole::DisabledHalf)
            .count()
    }

    pub fn suspect_count(&self) -> usize {
        match self.phase {
            BisectPhase::Testing => self.active_half_count() + self.disabled_half_count(),
            BisectPhase::Found | BisectPhase::Verifying | BisectPhase::PairwiseConflict => self
                .mods
                .iter()
                .filter(|m| m.role == BisectModRole::Suspect)
                .count(),
            BisectPhase::Setup => self.unpinned_pool_count(),
        }
    }

    pub fn estimated_total_steps(&self) -> usize {
        let n = self.unpinned_pool_count();
        if n <= 1 {
            return 0;
        }
        let mut steps = 0usize;
        let mut cur = n;
        while cur > 3 {
            cur = cur.div_ceil(2);
            steps += 1;
        }
        steps.max(1)
    }

    pub fn toggle_pin(&mut self, key: BisectModKey) {
        if self.phase != BisectPhase::Setup {
            return;
        }
        if let Some(m) = self.mods.iter_mut().find(|m| m.key == key) {
            m.role = if m.role == BisectModRole::Pinned {
                BisectModRole::ActiveHalf
            } else {
                BisectModRole::Pinned
            };
        }
    }

    pub fn pin_all_suggested(&mut self) {
        if self.phase != BisectPhase::Setup {
            return;
        }
        for m in &mut self.mods {
            if m.suggested_pin {
                m.role = BisectModRole::Pinned;
            }
        }
    }

    fn split_indices(&mut self, indices: &[usize]) {
        let mid = (indices.len() / 2).max(1);
        for (pos, &idx) in indices.iter().enumerate() {
            self.mods[idx].role = if pos < mid {
                BisectModRole::DisabledHalf
            } else {
                BisectModRole::ActiveHalf
            };
        }
    }

    pub fn start(&mut self) -> Result<(), String> {
        let pool: Vec<usize> = self
            .mods
            .iter()
            .enumerate()
            .filter(|(_, m)| m.role != BisectModRole::Pinned)
            .map(|(i, _)| i)
            .collect();
        if pool.len() < 2 {
            return Err("Need at least 2 unpinned enabled mods to bisect".into());
        }
        self.verified = false;
        self.step = 1;
        self.phase = BisectPhase::Testing;
        self.split_indices(&pool);
        Ok(())
    }

    /// User reports the crash disappeared while `DisabledHalf` was OFF and `ActiveHalf` was ON.
    /// Therefore the culprit is inside `DisabledHalf` (or is a pairwise conflict).
    pub fn report_crash_gone(&mut self) {
        match self.phase {
            BisectPhase::Testing => {
                let disabled_idxs: Vec<usize> = self
                    .mods
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.role == BisectModRole::DisabledHalf)
                    .map(|(i, _)| i)
                    .collect();
                for m in &mut self.mods {
                    if m.role == BisectModRole::ActiveHalf {
                        m.role = BisectModRole::Eliminated;
                    }
                }
                if disabled_idxs.len() <= 3 {
                    for &idx in &disabled_idxs {
                        self.mods[idx].role = BisectModRole::Suspect;
                    }
                    self.phase = BisectPhase::Found;
                } else {
                    self.step += 1;
                    self.split_indices(&disabled_idxs);
                }
            }
            BisectPhase::Verifying => {
                // Suspect(s) ran cleanly alone with pinned baseline -> pairwise conflict!
                self.verified = false;
                self.phase = BisectPhase::PairwiseConflict;
            }
            _ => {}
        }
    }

    /// User reports the crash STILL occurred while `ActiveHalf` was ON and `DisabledHalf` was OFF.
    /// Therefore the culprit is inside `ActiveHalf`.
    pub fn report_still_crashes(&mut self) {
        match self.phase {
            BisectPhase::Testing => {
                let active_idxs: Vec<usize> = self
                    .mods
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| m.role == BisectModRole::ActiveHalf)
                    .map(|(i, _)| i)
                    .collect();
                for m in &mut self.mods {
                    if m.role == BisectModRole::DisabledHalf {
                        m.role = BisectModRole::Eliminated;
                    }
                }
                if active_idxs.len() <= 3 {
                    for &idx in &active_idxs {
                        self.mods[idx].role = BisectModRole::Suspect;
                    }
                    self.phase = BisectPhase::Found;
                } else {
                    self.step += 1;
                    self.split_indices(&active_idxs);
                }
            }
            BisectPhase::Verifying => {
                self.verified = true;
                self.phase = BisectPhase::Found;
            }
            _ => {}
        }
    }

    /// Continue splitting a `<= 3` handful of suspects down to a single culprit.
    pub fn narrow_further(&mut self) -> Result<(), String> {
        if self.phase != BisectPhase::Found {
            return Err("Not in Found state".into());
        }
        let suspect_idxs: Vec<usize> = self
            .mods
            .iter()
            .enumerate()
            .filter(|(_, m)| m.role == BisectModRole::Suspect)
            .map(|(i, _)| i)
            .collect();
        if suspect_idxs.len() < 2 {
            return Err("Already narrowed to a single culprit".into());
        }
        self.verified = false;
        self.step += 1;
        self.phase = BisectPhase::Testing;
        self.split_indices(&suspect_idxs);
        Ok(())
    }

    /// Test ONLY `Pinned + Suspect` enabled to prove standalone crash vs pairwise conflict.
    pub fn start_verify_alone(&mut self) {
        if self.phase == BisectPhase::Found && self.suspect_count() > 0 {
            self.phase = BisectPhase::Verifying;
        }
    }

    /// Desired on-disk enabled state for every tracked mod during the active bisect phase.
    pub fn desired_enabled_states(&self) -> Vec<(BisectModKey, bool)> {
        self.mods
            .iter()
            .map(|m| {
                let on = match self.phase {
                    BisectPhase::Setup => m.initially_enabled,
                    BisectPhase::Testing => {
                        matches!(m.role, BisectModRole::Pinned | BisectModRole::ActiveHalf)
                    }
                    BisectPhase::Verifying => {
                        matches!(m.role, BisectModRole::Pinned | BisectModRole::Suspect)
                    }
                    BisectPhase::Found | BisectPhase::PairwiseConflict => {
                        matches!(m.role, BisectModRole::Pinned | BisectModRole::ActiveHalf)
                    }
                };
                (m.key, on)
            })
            .collect()
    }

    pub fn restore_original_states(&self) -> Vec<(BisectModKey, bool)> {
        self.mods
            .iter()
            .map(|m| (m.key, m.initially_enabled))
            .collect()
    }

    pub fn disable_culprits_restore_rest_states(&self) -> Vec<(BisectModKey, bool)> {
        self.mods
            .iter()
            .map(|m| {
                let on = if m.role == BisectModRole::Suspect {
                    false
                } else {
                    m.initially_enabled
                };
                (m.key, on)
            })
            .collect()
    }

    pub fn to_tsv(&self) -> String {
        let phase_s = match self.phase {
            BisectPhase::Setup => "setup",
            BisectPhase::Testing => "testing",
            BisectPhase::Found => "found",
            BisectPhase::Verifying => "verifying",
            BisectPhase::PairwiseConflict => "pairwise",
        };
        let mut out = format!(
            "v1\t{}\t{}\t{}\t{}\n",
            self.appid,
            phase_s,
            self.step,
            if self.verified { "1" } else { "0" }
        );
        for m in &self.mods {
            let kind_s = match m.key.kind {
                BisectModKind::Local => "L",
                BisectModKind::Workshop => "W",
            };
            let role_s = match m.role {
                BisectModRole::Pinned => "P",
                BisectModRole::ActiveHalf => "A",
                BisectModRole::DisabledHalf => "D",
                BisectModRole::Eliminated => "E",
                BisectModRole::Suspect => "S",
            };
            let clean_name = m.name.replace(['\t', '\n', '\r'], " ");
            let clean_root = m.root_label.replace(['\t', '\n', '\r'], " ");
            let clean_reason = m
                .pin_reason
                .as_deref()
                .unwrap_or("")
                .replace(['\t', '\n', '\r'], " ");
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                kind_s,
                m.key.id,
                if m.initially_enabled { "1" } else { "0" },
                if m.suggested_pin { "1" } else { "0" },
                role_s,
                clean_root,
                clean_name,
                clean_reason
            ));
        }
        out
    }

    pub fn from_tsv(raw: &str) -> Option<Self> {
        let mut lines = raw.lines();
        let hdr: Vec<&str> = lines.next()?.split('\t').collect();
        if hdr.len() < 5 || hdr[0] != "v1" {
            return None;
        }
        let appid = hdr[1].parse::<u32>().ok()?;
        let phase = match hdr[2] {
            "setup" => BisectPhase::Setup,
            "testing" => BisectPhase::Testing,
            "found" => BisectPhase::Found,
            "verifying" => BisectPhase::Verifying,
            "pairwise" => BisectPhase::PairwiseConflict,
            _ => return None,
        };
        let step = hdr[3].parse::<usize>().ok()?;
        let verified = hdr[4] == "1";

        let mut mods = Vec::new();
        for line in lines {
            if line.trim().is_empty() {
                continue;
            }
            let p: Vec<&str> = line.splitn(8, '\t').collect();
            if p.len() < 7 {
                continue;
            }
            let kind = match p[0] {
                "L" => BisectModKind::Local,
                "W" => BisectModKind::Workshop,
                _ => continue,
            };
            let Ok(id) = p[1].parse::<u64>() else {
                continue;
            };
            let initially_enabled = p[2] == "1";
            let suggested_pin = p[3] == "1";
            let role = match p[4] {
                "P" => BisectModRole::Pinned,
                "A" => BisectModRole::ActiveHalf,
                "D" => BisectModRole::DisabledHalf,
                "E" => BisectModRole::Eliminated,
                "S" => BisectModRole::Suspect,
                _ => BisectModRole::Eliminated,
            };
            let root_label = p[5].to_string();
            let name = p[6].to_string();
            let pin_reason = p
                .get(7)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| suggested_pin.then(|| "Framework".to_string()));
            mods.push(BisectModEntry {
                key: BisectModKey { kind, id },
                name_lower: name.to_lowercase(),
                root_lower: root_label.to_lowercase(),
                root_label,
                name,
                initially_enabled,
                suggested_pin,
                pin_reason,
                role,
            });
        }
        Some(Self {
            appid,
            phase,
            step,
            verified,
            protected_loaders: Vec::new(),
            mods,
        })
    }
}

pub fn bisect_session_path(appid: u32) -> PathBuf {
    crate::steam::app_config_dir().join(format!("bisect_{appid}.tsv"))
}

pub fn save_bisect_session(session: &BisectSession) -> Result<(), String> {
    let path = bisect_session_path(session.appid);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tsv.tmp");
    fs::write(&tmp, session.to_tsv()).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

pub fn load_bisect_session(appid: u32) -> Option<BisectSession> {
    let raw = fs::read_to_string(bisect_session_path(appid)).ok()?;
    BisectSession::from_tsv(&raw)
}

pub fn delete_bisect_session(appid: u32) {
    let _ = fs::remove_file(bisect_session_path(appid));
}

#[cfg(test)]
mod bisect_tests {
    use super::*;

    fn mk_mod(id: u64, name: &str, kind: BisectModKind) -> BisectModEntry {
        let root_label = if kind == BisectModKind::Workshop {
            "Workshop".to_string()
        } else {
            "~mods".to_string()
        };
        BisectModEntry {
            key: BisectModKey { kind, id },
            name_lower: name.to_lowercase(),
            root_lower: root_label.to_lowercase(),
            name: name.to_string(),
            root_label,
            initially_enabled: true,
            suggested_pin: false,
            pin_reason: None,
            role: BisectModRole::ActiveHalf,
        }
    }

    #[test]
    fn baseline_db_and_local_dep_scanners_auto_pin_dependencies() {
        let cp_prof = load_baseline_game_profile(1091500);
        let cp_stems = cp_prof.core_plugins.clone();
        assert!(!cp_prof.mod_roots.is_empty());
        assert!(cp_prof.protected_loaders.iter().any(|p| p.contains("cyber_engine_tweaks")));
        assert!(cp_stems.contains("archivexl"));
        assert!(cp_stems.contains("tweakxl"));
        assert!(cp_stems.contains("codeware"));
        assert!(cp_stems.contains("redscript"));
        assert!(cp_stems.contains("red4ext"));
        assert!(cp_stems.contains("bepinex"));
        assert!(!cp_stems.contains("equipmentex"));
        assert!(!is_likely_baseline_mod("EquipmentEx.archive", "Archives"));
        assert!(!is_likely_baseline_mod("Magazine_Framework.archive", "Archives"));
        assert!(!is_likely_baseline_mod("008_UV_Framework.archive", "Archives"));
        assert!(is_likely_baseline_mod("ArchiveXL", "RED4ext"));
        assert!(is_likely_baseline_mod("TweakXL", "RED4ext"));
        assert!(is_likely_baseline_mod("Codeware", "RED4ext"));
        assert!(is_likely_baseline_mod("cyber_engine_tweaks.asi", "Plugins"));

        let stardew = r#"{"Name":"Test","Dependencies":[{"UniqueID":"Pathoschild.ContentPatcher","IsRequired":true}]}"#;
        let sd_deps = parse_json_manifest_dependencies(stardew);
        assert!(sd_deps.iter().any(|d| d == "contentpatcher"));

        let ts = r#"{"name":"CoolMod","dependencies":["BepInEx-BepInExPack-5.4.2100"]}"#;
        let ts_deps = parse_json_manifest_dependencies(ts);
        assert!(ts_deps.iter().any(|d| d == "bepinexpack"));

        let rim = r#"<ModMetaData><modDependencies><li><packageId>brrainz.harmony</packageId><displayName>Harmony</displayName></li></modDependencies></ModMetaData>"#;
        let rim_deps = parse_rimworld_about_dependencies(rim);
        assert!(rim_deps.iter().any(|d| d == "harmony"));

        let mut tes4 = Vec::new();
        tes4.extend_from_slice(b"TES4");
        let master = b"UnofficialBase.esm\0";
        let sub_len = 6 + master.len();
        tes4.extend_from_slice(&(sub_len as u32).to_le_bytes());
        tes4.extend_from_slice(&[0u8; 16]);
        tes4.extend_from_slice(b"MAST");
        tes4.extend_from_slice(&(master.len() as u16).to_le_bytes());
        tes4.extend_from_slice(master);
        let masters = parse_bethesda_tes4_masters(&tes4);
        assert_eq!(masters, vec!["unofficialbase"]);

        let tmp = std::env::temp_dir().join("vapor-test-local-deps");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("mods/SubMod")).unwrap();
        fs::write(tmp.join("dinput8.dll"), b"mz").unwrap();
        fs::write(tmp.join("mods/SubMod/manifest.json"), ts).unwrap();
        let scanned = scan_local_mod_dependencies(&tmp, &[tmp.join("mods")]);
        assert!(scanned.contains("dinput8"));
        assert!(scanned.contains("bepinexpack"));
        let _ = fs::remove_dir_all(&tmp);

        let mut db_set = HashSet::new();
        db_set.insert("mycustomdbbase".to_string());
        let mut dep_set = HashSet::new();
        dep_set.insert("unofficialbase".to_string());
        let session = BisectSession::new_setup_with_deps(
            999,
            vec![
                mk_mod(1, "MyCustomDbBase_1.2.pak", BisectModKind::Local),
                mk_mod(2, "UnofficialBase.esm", BisectModKind::Local),
                mk_mod(3, "GameplayTweak.esp", BisectModKind::Local),
            ],
            &db_set,
            &dep_set,
        );
        let db_entry = session.mods.iter().find(|m| m.key.id == 1).unwrap();
        let dep_entry = session.mods.iter().find(|m| m.key.id == 2).unwrap();
        let normal = session.mods.iter().find(|m| m.key.id == 3).unwrap();
        assert_eq!(db_entry.pin_reason.as_deref(), Some("Baseline DB"));
        assert_eq!(dep_entry.pin_reason.as_deref(), Some("Dependency"));
        assert!(!normal.suggested_pin);
    }

    #[test]
    fn bisect_pins_baseline_narrows_to_culprit_and_roundtrips_tsv() {
        let mut entries = vec![mk_mod(1, "UE4SS Framework", BisectModKind::Local)];
        for i in 2..=17 {
            entries.push(mk_mod(i, &format!("GameplayMod_{i:02}"), BisectModKind::Local));
        }
        let mut s = BisectSession::new_setup(12345, entries);
        assert_eq!(s.suggested_unpinned_count(), 1);
        s.pin_all_suggested();
        assert_eq!(s.pinned_count(), 1);
        assert_eq!(s.unpinned_pool_count(), 16);

        s.start().expect("start bisect");
        assert_eq!(s.phase, BisectPhase::Testing);
        assert_eq!(s.disabled_half_count(), 8);
        assert_eq!(s.active_half_count(), 8);

        // Pick a hidden culprit in the unpinned pool and simulate binary search
        let culprit = s
            .mods
            .iter()
            .find(|m| m.name == "GameplayMod_05")
            .unwrap()
            .key;
        let pin_key = BisectModKey {
            kind: BisectModKind::Local,
            id: 1,
        };

        let mut guard = 0;
        while s.phase == BisectPhase::Testing {
            guard += 1;
            assert!(guard <= 6, "binary search took too many steps");
            let states: HashMap<BisectModKey, bool> =
                s.desired_enabled_states().into_iter().collect();
            // Pinned baseline must NEVER be disabled
            assert_eq!(states.get(&pin_key), Some(&true));
            if states.get(&culprit) == Some(&true) {
                s.report_still_crashes();
            } else {
                s.report_crash_gone();
            }
        }

        assert_eq!(s.phase, BisectPhase::Found);
        assert!(s.suspect_count() <= 3);
        // Narrow all the way to 1 culprit
        while s.suspect_count() > 1 {
            s.narrow_further().unwrap();
            let states: HashMap<BisectModKey, bool> =
                s.desired_enabled_states().into_iter().collect();
            if states.get(&culprit) == Some(&true) {
                s.report_still_crashes();
            } else {
                s.report_crash_gone();
            }
        }
        assert_eq!(s.suspect_count(), 1);
        assert!(s
            .mods
            .iter()
            .any(|m| m.key == culprit && m.role == BisectModRole::Suspect));

        // Verify crash-proof TSV persistence round-trip
        let parsed = BisectSession::from_tsv(&s.to_tsv()).expect("parse TSV");
        assert_eq!(parsed.appid, 12345);
        assert_eq!(parsed.phase, BisectPhase::Found);
        assert_eq!(parsed.pinned_count(), 1);
        assert_eq!(parsed.suspect_count(), 1);

        // Verify pairwise conflict detection path
        s.start_verify_alone();
        assert_eq!(s.phase, BisectPhase::Verifying);
        s.report_crash_gone();
        assert_eq!(s.phase, BisectPhase::PairwiseConflict);

        // Verify keep-culprit-disabled map keeps culprit OFF and restores pinned + others ON
        let finish_map: HashMap<BisectModKey, bool> =
            s.disable_culprits_restore_rest_states().into_iter().collect();
        assert_eq!(finish_map.get(&culprit), Some(&false));
        assert_eq!(finish_map.get(&pin_key), Some(&true));
        assert_eq!(finish_map.values().filter(|&&on| !on).count(), 1);

        // Plugins inside a loader folder & ArchiveXL clothing addons must NOT be falsely flagged
        assert!(!is_likely_baseline_mod("CoolJacketV2", "RED4ext"));
        assert!(!is_likely_baseline_mod("BetterHeadlights", "Redscript"));
        assert!(!is_likely_baseline_mod("Batgirl_Casual_Outfit_ArchiveXL.archive", "Archives"));
        assert!(!is_likely_baseline_mod("Bodysuit_Spandex_ArchiveXL.xl", "Archives"));
        assert!(is_likely_baseline_mod("ArchiveXL", "RED4ext"));
        assert!(is_likely_baseline_mod("ArchiveXL.archive", "Archives"));
        assert!(is_likely_baseline_mod("Codeware", "RED4ext"));
    }

    #[test]
    fn collect_and_meta_block_symlinks_and_newline_injection() {
        let tmp = make_unique_temp_dir("vapor-test-mod-sec").unwrap();
        let outside_dir = tmp.join("outside");
        let payload = tmp.join("payload");
        let pkg_dir = tmp.join("pkg");
        let game_dir = tmp.join("game");
        fs::create_dir_all(&outside_dir).unwrap();
        fs::create_dir_all(&payload).unwrap();
        fs::create_dir_all(&pkg_dir).unwrap();
        fs::create_dir_all(&game_dir).unwrap();

        let secret = outside_dir.join("secret.txt");
        fs::write(&secret, b"TOPSECRET").unwrap();
        fs::write(payload.join("real.pak"), b"OK").unwrap();

        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&secret, payload.join("leak.txt")).unwrap();
            std::os::unix::fs::symlink(&payload, payload.join("loop")).unwrap();
        }

        let mut collected = Vec::new();
        collect_relative_files(&payload, &payload, &mut collected);
        assert_eq!(collected, vec![PathBuf::from("real.pak")]);

        let victim = outside_dir.join("keep_me.txt");
        fs::write(&victim, b"KEEP").unwrap();
        let meta = StagedMeta {
            slug: "evil".into(),
            name: "Mod\nfile\t/tmp/forged".into(),
            enabled: true,
            installed_ts: 1,
            root_key: "mods".into(),
            root_label: "Mods\r\nBad".into(),
            rel_location: "mods".into(),
            deploy_base: None,
            files: vec![
                "mods/real.pak".into(),
                format!("ok.pak\nfile\t{}", victim.display()),
                victim.to_string_lossy().into_owned(),
                "../escape.txt".into(),
            ],
        };
        save_staged_meta(&pkg_dir, &meta).unwrap();
        let loaded = load_staged_meta(&pkg_dir).expect("load meta");
        assert!(!loaded.name.contains('\n'));
        assert!(!loaded.root_label.contains('\r'));
        assert_eq!(loaded.files, vec!["mods/real.pak".to_string()]);

        undeploy_staged_files(
            &game_dir,
            &[
                victim.to_string_lossy().into_owned(),
                "../outside/keep_me.txt".into(),
            ],
        );
        assert!(victim.exists(), "undeploy must never delete outside install_path");

        let _ = fs::remove_dir_all(&tmp);
    }
}
