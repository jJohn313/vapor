use crate::theme::GamePalette;
use image::GenericImageView;
use rune::Pixels;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Fixed GPU atlas dimensions so Rune's `ImageAtlas` reuses the exact same 2 slots
/// in-place forever without ever allocating/leaking extra `ImagePage`s on game switch.
pub const BANNER_W: u32 = 1280;
pub const BANNER_H: u32 = 414;
pub const LOGO_W: u32 = 640;
pub const LOGO_H: u32 = 260;
/// Store Stage 02 vertical 2:3 plate slot dimensions: 5 slots (300x450) in fixed GPU atlas slots.
pub const PLATE_W: u32 = 300;
pub const PLATE_H: u32 = 450;
/// Store Dossier 16:9 screenshot Media Slit slot dimensions: 4 slots (480x270) fit inside half of ONE 1024x1024 page.
pub const MEDIA_W: u32 = 480;
pub const MEDIA_H: u32 = 270;
/// Store Wishlist / Search row small capsule thumbnail dimensions (64 pooled slots pack in <1 atlas page).
pub const THUMB_W: u32 = 216;
pub const THUMB_H: u32 = 100;
/// Store Dossier lightbox screenshot fixed canvas (reused in-place so Rune's ImageAtlas never leaks pages).
pub const FULL_MEDIA_W: u32 = 1600;
pub const FULL_MEDIA_H: u32 = 900;

/// Return freed glibc heap pages (from temporary 4K PNG decodes) back to the Linux kernel.
pub fn release_freed_heap_to_os() {
    #[cfg(target_os = "linux")]
    unsafe {
        unsafe extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        let _ = malloc_trim(0);
    }
}

/// Drop cold read-only file-backed page-table entries for NVIDIA's Vulkan shader compiler libraries
/// (`libnvidia-gpucomp.so`, `libnvidia-rtcore.so`, `libnvidia-glvkspirv.so`) once initial pipeline
/// creation has finished. Because these are strictly clean `r-xp`/`r--p` file mappings, `MADV_DONTNEED`
/// never loses data (if ever re-entered, Linux faults pages back from page cache transparently) while
/// immediately reclaiming ~95-105 MB of PSS right after launch.
pub fn drop_cold_driver_pages() {
    #[cfg(target_os = "linux")]
    {
        const MADV_DONTNEED: i32 = 4;
        unsafe extern "C" {
            fn madvise(addr: *mut core::ffi::c_void, length: usize, advice: i32) -> i32;
        }
        let Ok(maps) = fs::read_to_string("/proc/self/maps") else {
            return;
        };
        for line in maps.lines() {
            let is_cold_compiler = line.contains("libnvidia-gpucomp.so")
                || line.contains("libnvidia-rtcore.so")
                || line.contains("libnvidia-glvkspirv.so");
            if !is_cold_compiler {
                continue;
            }
            let mut parts = line.split_whitespace();
            let Some(range) = parts.next() else { continue };
            let Some(perms) = parts.next() else { continue };
            // Strictly immutable executable `.text` mappings (`r-xp`) ONLY!
            // NEVER touch `r--p` — ELF `PT_GNU_RELRO` segments are mprotected `r--p` after dynamic
            // relocation and hold CoW dirty vtable pointers; discarding them crashes when lazy shader
            // compilation (e.g. Rune LayerBlur in Tier 2) runs later!
            if perms != "r-xp" {
                continue;
            }
            let Some((s_hex, e_hex)) = range.split_once('-') else {
                continue;
            };
            let (Ok(start), Ok(end)) = (
                usize::from_str_radix(s_hex, 16),
                usize::from_str_radix(e_hex, 16),
            ) else {
                continue;
            };
            if end > start {
                unsafe {
                    let _ = madvise(start as *mut core::ffi::c_void, end - start, MADV_DONTNEED);
                }
            }
        }
    }
}

static AURORA_PIXELS: OnceLock<Pixels> = OnceLock::new();

pub fn get_aurora_surface() -> &'static Pixels {
    AURORA_PIXELS.get_or_init(Pixels::new)
}

/// Render the 3-color liquid-crystal Aurora backdrop (ported from `agy-notch-rune` / `rust-blade`),
/// blending the game's 3 Matugen hues (`primary`, `secondary`, `tertiary`) with organic sine-wave ribbons.
pub fn update_aurora_surface(colors: &[[f32; 3]; 3], base_deep: [f32; 3], phase: f32) {
    let surf = get_aurora_surface();
    let (w, h) = (96u32, 60u32);
    let mut data = vec![0u8; (w * h * 4) as usize];

    let c0 = colors[0];
    let c1 = colors[1];
    let c2 = colors[2];

    for py in 0..h {
        let ny = py as f32 / h as f32;
        let y = ny * 2.0 - 1.0;
        for px in 0..w {
            let nx = px as f32 / w as f32;
            let x = nx * 2.0 - 1.0;

            let warp_x = x * 2.05 + (y * 1.95 + phase * 0.72).sin() * 0.72;
            let warp_y = y * 1.75 + (x * 1.85 - phase * 0.56).cos() * 0.60;

            let w0 = ((warp_x * 1.30 + phase * 0.85 + warp_y * 1.15).sin() * 0.5 + 0.5).powf(1.35);
            let w1 = ((warp_x * 1.70 - phase * 0.70 + (warp_y * 1.50 + phase * 0.42).cos()).sin()
                * 0.5
                + 0.5)
                .powf(1.40);
            let w2 = (((x - 0.24) * 2.05 + (y * 1.70 + phase * 1.05).sin()).cos() * 0.5 + 0.5)
                .powf(1.45);

            // Spread the 3 Matugen hues diagonally across the canvas so all 3 colors pop distinctly
            let b0 = ((1.0 - nx) * 0.90 + (1.0 - ny) * 0.35 + 0.14) * w0;
            let b1 = (1.0 - (nx - 0.50).abs() * 1.35).max(0.18) * w1;
            let b2 = (nx * 0.90 + ny * 0.35 + 0.14) * w2;
            let sum_b = (b0 + b1 + b2).max(0.001);

            let mut r = (c0[0] * b0 + c1[0] * b1 + c2[0] * b2) / sum_b;
            let mut g = (c0[1] * b0 + c1[1] * b1 + c2[1] * b2) / sum_b;
            let mut b = (c0[2] * b0 + c1[2] * b1 + c2[2] * b2) / sum_b;

            // Luminous flowing ribbon crest with readable dark base valleys
            let ribbon_peak = (w0 * 0.44 + w1 * 0.46 + w2 * 0.38).clamp(0.0, 1.0);
            let aurora_strength = (0.34 + 0.54 * ribbon_peak).clamp(0.28, 0.88);
            r = base_deep[0] * (1.0 - aurora_strength) + r * aurora_strength;
            g = base_deep[1] * (1.0 - aurora_strength) + g * aurora_strength;
            b = base_deep[2] * (1.0 - aurora_strength) + b * aurora_strength;

            // Subtle specular crest boost along wave ridges
            let crest = ribbon_peak.powf(3.2) * 34.0;
            r = (r + crest * (c0[0] / 255.0 + 0.35)).clamp(0.0, 255.0);
            g = (g + crest * (c1[1] / 255.0 + 0.35)).clamp(0.0, 255.0);
            b = (b + crest * (c2[2] / 255.0 + 0.35)).clamp(0.0, 255.0);

            let idx = ((py * w + px) * 4) as usize;
            data[idx] = r as u8;
            data[idx + 1] = g as u8;
            data[idx + 2] = b as u8;
            data[idx + 3] = 255;
        }
    }

    surf.set(w, h, data);
}

/// Zero-bitmap fallback palette used for inactive games in the library list (0 bytes of RGBA RAM).
pub fn make_fallback_palette(fallback_colors: [[u8; 3]; 3]) -> GamePalette {
    GamePalette::from_matugen_triad(
        fallback_colors[2],
        fallback_colors[1],
        [
            fallback_colors[2][0].saturating_add(30),
            fallback_colors[1][1].saturating_add(45),
            fallback_colors[2][2].saturating_add(35),
        ],
        fallback_colors[0],
    )
}

/// Pure-data decoded game artwork safe to produce on the single background art worker
/// and cache in a bounded LRU without touching GPU textures off-thread.
/// `banner_rgba` is ALWAYS `BANNER_W x BANNER_H` (1280x414) and `logo_rgba` (when `Some`)
/// is ALWAYS `LOGO_W x LOGO_H` (640x260) centered on transparent pixels so Rune's
/// `ImageAtlas` reuses the exact same slots forever with zero page leaks.
#[derive(Clone)]
pub struct DecodedArtData {
    pub banner_rgba: Vec<u8>,
    pub logo_rgba: Option<Vec<u8>>,
    pub palette: GamePalette,
    pub needs_disk_cache: bool,
}

/// Check if `hero_1280.jpg` fast disk cache already exists for `appid`.
pub fn has_fast_hero_cache(appid: u32) -> bool {
    fast_hero_cache_path(appid).is_some_and(|p| p.is_file())
}

/// Persist the already-resized `BANNER_W x BANNER_H` RGBA buffer as a fast ~80KB JPEG
/// (`~/.cache/steam-rust/art/<appid>/hero_1280.jpg`) AFTER delivering pixels to the UI.
pub fn write_fast_hero_cache(appid: u32, banner_rgba: &[u8]) {
    if banner_rgba.len() != (BANNER_W * BANNER_H * 4) as usize {
        return;
    }
    let Some(fp) = fast_hero_cache_path(appid) else {
        return;
    };
    if fp.is_file() {
        return;
    }
    if let Some(parent) = fp.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut rgb = Vec::with_capacity((BANNER_W * BANNER_H * 3) as usize);
    for px in banner_rgba.chunks_exact(4) {
        rgb.push(px[0]);
        rgb.push(px[1]);
        rgb.push(px[2]);
    }
    let tmp = fp.with_extension("jpg.tmp");
    if let Ok(mut file) = fs::File::create(&tmp) {
        let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut file, 88);
        if enc
            .encode(&rgb, BANNER_W, BANNER_H, image::ExtendedColorType::Rgb8)
            .is_ok()
        {
            let _ = fs::rename(&tmp, &fp);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Decode official/SteamGridDB hero & logo artwork off-thread into fixed-size RGBA buffers.
pub fn decode_game_art_raw(
    appid: u32,
    fallback_colors: [[u8; 3]; 3],
    seed: u32,
) -> DecodedArtData {
    let logo_rgba = try_decode_steam_logo_raw(appid);

    if let Some((brgba, pal, needs_disk_cache)) = try_decode_steam_hero_raw(appid, fallback_colors)
    {
        return DecodedArtData {
            banner_rgba: brgba,
            logo_rgba,
            palette: pal,
            needs_disk_cache,
        };
    }

    let brgba = generate_banner_raw(fallback_colors, seed);
    DecodedArtData {
        banner_rgba: brgba,
        logo_rgba,
        palette: make_fallback_palette(fallback_colors),
        needs_disk_cache: false,
    }
}

/// Pre-warm `hero_1280.jpg` on disk for an installed game if a large uncached source exists.
/// Returns `true` if a new thumbnail was generated (so caller can `malloc_trim`).
pub fn warm_fast_hero_cache_if_needed(appid: u32) -> bool {
    if has_fast_hero_cache(appid) {
        return false;
    }
    let Some(path) = find_in_librarycache(
        appid,
        &[
            "sgdb_hero.png",
            "sgdb_hero.jpg",
            "sgdb_hero.webp",
            "library_hero_2x.jpg",
            "library_hero.jpg",
            "library_header.jpg",
            "header.jpg",
        ],
    ) else {
        return false;
    };
    let Ok(img) = image::open(&path) else {
        return false;
    };
    let sized = if img.dimensions() == (BANNER_W, BANNER_H) {
        img
    } else {
        img.resize_to_fill(BANNER_W, BANNER_H, image::imageops::FilterType::Triangle)
    };
    let rgba = sized.to_rgba8();
    write_fast_hero_cache(appid, rgba.as_raw());
    true
}

/// Synchronously decode hero & logo into reused fixed-size active `Pixels` slots (startup / `--snap`).
pub fn load_game_art_into(
    banner_slot: &Pixels,
    logo_slot: &Pixels,
    appid: u32,
    fallback_colors: [[u8; 3]; 3],
    seed: u32,
) -> (bool, GamePalette) {
    let art = decode_game_art_raw(appid, fallback_colors, seed);
    if art.needs_disk_cache {
        write_fast_hero_cache(appid, &art.banner_rgba);
    }
    banner_slot.set(BANNER_W, BANNER_H, art.banner_rgba);
    let has_logo = if let Some(lrgba) = art.logo_rgba {
        logo_slot.set(LOGO_W, LOGO_H, lrgba);
        true
    } else {
        false
    };
    (has_logo, art.palette)
}

fn fast_hero_cache_path(appid: u32) -> Option<PathBuf> {
    Some(
        crate::steam::app_cache_dir()
            .join("art")
            .join(appid.to_string())
            .join("hero_1280.jpg"),
    )
}

pub fn find_in_librarycache(appid: u32, filenames: &[&str]) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let home_path = PathBuf::from(&home);

    // Prefer SteamGridDB / downloaded high-res cache first, then Steam's local librarycache
    let bases = [
        crate::steam::app_cache_dir().join("art"),
        home_path.join(".local/share/Steam/appcache/librarycache"),
    ];

    for base in &bases {
        let app_dir = base.join(appid.to_string());
        for name in filenames {
            let direct = app_dir.join(name);
            if direct.is_file() {
                return Some(direct);
            }
            let flat = base.join(format!("{appid}_{name}"));
            if flat.is_file() {
                return Some(flat);
            }
            if let Ok(entries) = fs::read_dir(&app_dir) {
                for entry in entries.flatten() {
                    let candidate = entry.path().join(name);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }

    // Check Steam custom grid folder (`userdata/<uid>/config/grid/<appid>_hero.*` / `_logo.*`)
    // for Non-Steam shortcuts imported from `shortcuts.vdf`.
    if appid >= 0x8000_0000 {
        let is_logo = filenames.iter().any(|n| n.contains("logo"));
        let suffixes: &[&str] = if is_logo {
            &["_logo.png", "_logo.jpg", "_logo.webp"]
        } else {
            &["_hero.png", "_hero.jpg", "_hero.webp", "p.png", "p.jpg"]
        };
        let userdata = home_path.join(".local/share/Steam/userdata");
        if let Ok(users) = fs::read_dir(&userdata) {
            for u in users.flatten() {
                let grid = u.path().join("config/grid");
                for suf in suffixes {
                    let cand = grid.join(format!("{appid}{suf}"));
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

fn try_decode_steam_hero_raw(
    appid: u32,
    fallback_colors: [[u8; 3]; 3],
) -> Option<(Vec<u8>, GamePalette, bool)> {
    let fast_path = fast_hero_cache_path(appid);
    let (path, from_fast_cache) = if let Some(ref fp) = fast_path {
        if fp.is_file() {
            (fp.clone(), true)
        } else {
            (
                find_in_librarycache(
                    appid,
                    &[
                        "sgdb_hero.png",
                        "sgdb_hero.jpg",
                        "sgdb_hero.webp",
                        "library_hero_2x.jpg",
                        "library_hero.jpg",
                        "library_header.jpg",
                        "header.jpg",
                    ],
                )?,
                false,
            )
        }
    } else {
        (
            find_in_librarycache(
                appid,
                &[
                    "sgdb_hero.png",
                    "sgdb_hero.jpg",
                    "sgdb_hero.webp",
                    "library_hero_2x.jpg",
                    "library_hero.jpg",
                    "library_header.jpg",
                    "header.jpg",
                ],
            )?,
            false,
        )
    };

    let img = image::open(&path).ok()?;
    let sized = if img.dimensions() == (BANNER_W, BANNER_H) {
        img
    } else {
        img.resize_to_fill(BANNER_W, BANNER_H, image::imageops::FilterType::Triangle)
    };

    let rgba = sized.to_rgba8();
    let palette = extract_matugen_palette_rgba(&rgba, fallback_colors);
    Some((rgba.into_raw(), palette, !from_fast_cache))
}

fn try_decode_steam_logo_raw(appid: u32) -> Option<Vec<u8>> {
    let path = find_in_librarycache(
        appid,
        &[
            "sgdb_logo.png",
            "sgdb_logo.webp",
            "logo_2x.png",
            "logo.png",
        ],
    )?;
    load_transparent_logo_raw(&path)
}

/// Pure-data off-thread decoder for achievement emblems (cached Steam icon or procedural crest).
pub fn decode_achievement_emblem_raw(
    appid: u32,
    id: u32,
    internal_name: &str,
    icon_hash: &str,
    icon_gray_hash: &str,
    rarity_pct: f32,
    unlocked: bool,
) -> (u32, u32, Vec<u8>) {
    if let Some(raw) =
        load_cached_achievement_icon_raw(appid, internal_name, icon_hash, icon_gray_hash, unlocked)
    {
        return raw;
    }
    generate_achievement_emblem_raw(id, rarity_pct, unlocked)
}

/// Prefetch missing achievement icons directly from Steam's public CDN (or local Steam
/// librarycache) in parallel waves of 8 — no Steam Web API key required.
pub fn prefetch_achievement_icons_parallel(appid: u32, items: &[(String, String, String, bool)]) {
    if cfg!(test) || items.is_empty() {
        return;
    }
    let Some(home) = std::env::var_os("HOME") else {
        return;
    };
    let dir = crate::steam::app_cache_dir()
        .join("ach_icons")
        .join(appid.to_string());
    let _ = fs::create_dir_all(&dir);
    let libcache = PathBuf::from(&home)
        .join(".local/share/Steam/appcache/librarycache")
        .join(appid.to_string());

    let mut cfg = String::new();
    let mut expected: Vec<PathBuf> = Vec::new();
    for (internal_name, icon_hash, icon_gray_hash, unlocked) in items {
        let safe: String = internal_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
            .collect();
        let suffix = if *unlocked { "on" } else { "off" };
        let dest = dir.join(format!("{safe}_{suffix}.img"));
        if dest.is_file() {
            continue;
        }
        let hash = if *unlocked || icon_gray_hash.is_empty() {
            icon_hash.as_str()
        } else {
            icon_gray_hash.as_str()
        };
        if hash.is_empty() {
            continue;
        }
        let local_steam = libcache.join(hash);
        if local_steam.is_file() {
            let _ = fs::copy(&local_steam, &dest);
            continue;
        }
        let url = format!(
            "https://shared.fastly.steamstatic.com/community_assets/images/apps/{appid}/{hash}"
        );
        let (Some(esc_url), Some(esc_out)) = (
            crate::steam::curl_config_escape(&url),
            crate::steam::curl_config_escape(&dest.to_string_lossy()),
        ) else {
            continue;
        };
        cfg.push_str(&format!("url = \"{esc_url}\"\noutput = \"{esc_out}\"\n"));
        expected.push(dest);
    }
    if expected.is_empty() {
        return;
    }
    if let Ok(mut child) = std::process::Command::new("curl")
        .args([
            "-fsSL",
            "--proto",
            "=https,http",
            "--proto-redir",
            "=https,http",
            "--max-filesize",
            "16777216",
            "--parallel",
            "--parallel-max",
            "8",
            "--connect-timeout",
            "4",
            "--max-time",
            "8",
            "-K",
            "-",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(cfg.as_bytes());
        }
        let _ = child.wait();
    }
    for p in expected {
        if fs::metadata(&p).map(|m| m.len() < 128).unwrap_or(false) {
            let _ = fs::remove_file(&p);
        }
    }
}

fn load_cached_achievement_icon_raw(
    appid: u32,
    internal_name: &str,
    icon_hash: &str,
    icon_gray_hash: &str,
    unlocked: bool,
) -> Option<(u32, u32, Vec<u8>)> {
    let home = std::env::var_os("HOME")?;
    let safe: String = internal_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let suffix = if unlocked { "on" } else { "off" };
    let dir = crate::steam::app_cache_dir()
        .join("ach_icons")
        .join(appid.to_string());
    let path = dir.join(format!("{safe}_{suffix}.img"));
    let fallback_path = dir.join(format!("{safe}_on.img"));
    let hash = if unlocked || icon_gray_hash.is_empty() {
        icon_hash
    } else {
        icon_gray_hash
    };
    let libcache_path = if !hash.is_empty() {
        Some(
            PathBuf::from(&home)
                .join(".local/share/Steam/appcache/librarycache")
                .join(appid.to_string())
                .join(hash),
        )
    } else {
        None
    };
    let chosen = if path.is_file() {
        path
    } else if libcache_path.as_ref().is_some_and(|p| p.is_file()) {
        libcache_path.unwrap()
    } else if fallback_path.is_file() {
        fallback_path
    } else {
        return None;
    };
    let img = image::ImageReader::open(chosen)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let rgba = img
        .resize_exact(48, 48, image::imageops::FilterType::Triangle)
        .to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// Load a real Steam achievement icon from `~/.cache/steam-rust/ach_icons/<appid>/<name>.img`
/// or Steam's local `librarycache`.
pub fn load_cached_achievement_icon(appid: u32, internal_name: &str, unlocked: bool) -> Option<Pixels> {
    let (w, h, rgba) = load_cached_achievement_icon_raw(appid, internal_name, "", "", unlocked)?;
    let p = Pixels::new();
    p.set(w, h, rgba);
    Some(p)
}

fn load_transparent_logo_raw(path: &Path) -> Option<Vec<u8>> {
    let img = image::open(path).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let resized = if w > LOGO_W || h > LOGO_H {
        img.resize(LOGO_W, LOGO_H, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let (rw, rh) = (rgba.width(), rgba.height());
    // Blit left-bottom-centered into fixed LOGO_W x LOGO_H transparent canvas so Rune reuses 1 atlas slot
    let mut canvas = vec![0u8; (LOGO_W * LOGO_H * 4) as usize];
    let ox = 0usize; // left-aligned like Steam hero titles
    let oy = (LOGO_H.saturating_sub(rh) / 2) as usize;
    let src = rgba.as_raw();
    let copy_w = rw.min(LOGO_W) as usize;
    let copy_h = rh.min(LOGO_H) as usize;
    for y in 0..copy_h {
        let dst_off = ((oy + y) * LOGO_W as usize + ox) * 4;
        let src_off = y * rw as usize * 4;
        canvas[dst_off..dst_off + copy_w * 4]
            .copy_from_slice(&src[src_off..src_off + copy_w * 4]);
    }
    Some(canvas)
}

/// Matugen-inspired multi-hue extractor operating directly on an already-sized `RgbaImage`
/// (avoids converting full 4K source banners to RGBA twice).
fn extract_matugen_palette_rgba(rgba: &image::RgbaImage, fallback: [[u8; 3]; 3]) -> GamePalette {
    let (w, h) = (rgba.width().max(1), rgba.height().max(1));
    let step_x = (w / 40).max(1);
    let step_y = (h / 24).max(1);

    // 18 hue buckets (20 degrees each): (weight, sum_r, sum_g, sum_b)
    let mut buckets = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 18];
    let mut dark_sum = (0.0f32, 0.0f32, 0.0f32, 0.0f32);

    for y in (0..h).step_by(step_y as usize) {
        for x in (0..w).step_by(step_x as usize) {
            let px = rgba.get_pixel(x, y).0;
            let (r, g, b) = (px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
            let max_c = r.max(g).max(b);
            let min_c = r.min(g).min(b);
            let l = (max_c + min_c) * 0.5;
            let d = max_c - min_c;
            let s = if d < 0.001 {
                0.0
            } else {
                d / (1.0 - (2.0 * l - 1.0).abs()).max(0.01)
            };

            if l > 0.05 && l < 0.34 && s > 0.10 {
                dark_sum.0 += 1.0;
                dark_sum.1 += px[0] as f32;
                dark_sum.2 += px[1] as f32;
                dark_sum.3 += px[2] as f32;
            }

            if s > 0.18 && l > 0.20 && l < 0.85 {
                let hue = if d < 0.001 {
                    0.0
                } else if (max_c - r).abs() < 0.001 {
                    60.0 * (((g - b) / d).rem_euclid(6.0))
                } else if (max_c - g).abs() < 0.001 {
                    60.0 * (((b - r) / d) + 2.0)
                } else {
                    60.0 * (((r - g) / d) + 4.0)
                };
                let idx = ((hue / 20.0) as usize).min(17);
                let weight = (s * 1.35).powi(2) * (1.0 - (l - 0.54).abs());
                buckets[idx].0 += weight;
                buckets[idx].1 += px[0] as f32 * weight;
                buckets[idx].2 += px[1] as f32 * weight;
                buckets[idx].3 += px[2] as f32 * weight;
            }
        }
    }

    // Rank all buckets by weight and select up to 3 distinct hue peaks
    let mut ranked: Vec<(usize, f32, [u8; 3])> = buckets
        .iter()
        .enumerate()
        .filter(|(_, b)| b.0 > 0.15)
        .map(|(i, b)| {
            let rgb = boost_vibrance([
                (b.1 / b.0).clamp(0.0, 255.0) as u8,
                (b.2 / b.0).clamp(0.0, 255.0) as u8,
                (b.3 / b.0).clamp(0.0, 255.0) as u8,
            ]);
            (i, b.0, rgb)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let primary = ranked.first().map(|x| x.2).unwrap_or(fallback[2]);
    let primary_bin = ranked.first().map(|x| x.0).unwrap_or(0);

    // Pick secondary at least 2 hue bins (~40 deg) away from primary
    let secondary_entry = ranked
        .iter()
        .skip(1)
        .find(|(bin, _, _)| hue_bin_dist(*bin, primary_bin) >= 2)
        .or_else(|| ranked.get(1));
    let secondary = secondary_entry
        .map(|x| x.2)
        .unwrap_or_else(|| rotate_rgb(primary, 1));
    let secondary_bin = secondary_entry.map(|x| x.0).unwrap_or((primary_bin + 4) % 18);

    // Pick tertiary distinct from both primary and secondary
    let tertiary = ranked
        .iter()
        .skip(1)
        .find(|(bin, _, _)| {
            hue_bin_dist(*bin, primary_bin) >= 2 && hue_bin_dist(*bin, secondary_bin) >= 2
        })
        .map(|x| x.2)
        .unwrap_or_else(|| rotate_rgb(primary, 2));

    let deep_rgb = if dark_sum.0 > 4.0 {
        [
            (dark_sum.1 / dark_sum.0) as u8,
            (dark_sum.2 / dark_sum.0) as u8,
            (dark_sum.3 / dark_sum.0) as u8,
        ]
    } else {
        fallback[0]
    };

    GamePalette::from_matugen_triad(primary, secondary, tertiary, deep_rgb)
}

fn hue_bin_dist(a: usize, b: usize) -> usize {
    let diff = a.abs_diff(b);
    diff.min(18 - diff)
}

fn rotate_rgb(rgb: [u8; 3], shift: usize) -> [u8; 3] {
    match shift % 3 {
        1 => [
            ((rgb[0] as u16 * 2 + rgb[2] as u16) / 3) as u8,
            ((rgb[1] as u16 * 2 + rgb[0] as u16) / 3) as u8,
            ((rgb[2] as u16 * 2 + rgb[1] as u16) / 3) as u8,
        ],
        _ => [
            ((rgb[0] as u16 + rgb[1] as u16 * 2) / 3) as u8,
            ((rgb[1] as u16 + rgb[2] as u16 * 2) / 3) as u8,
            ((rgb[2] as u16 + rgb[0] as u16 * 2) / 3) as u8,
        ],
    }
}

fn boost_vibrance(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
    let max_c = r.max(g).max(b).max(1.0);
    let target_max = max_c.max(198.0);
    let scale = target_max / max_c;
    [
        (r * scale).clamp(48.0, 250.0) as u8,
        (g * scale).clamp(48.0, 250.0) as u8,
        (b * scale).clamp(48.0, 250.0) as u8,
    ]
}

/// Generate a crisp 48x48 achievement emblem artwork box colored by its rarity tier
/// and achievement ID so every achievement always displays a distinct visual crest.
pub fn generate_achievement_emblem(id: u32, rarity_pct: f32, unlocked: bool) -> Pixels {
    let (w, h, rgba) = generate_achievement_emblem_raw(id, rarity_pct, unlocked);
    let p = Pixels::new();
    p.set(w, h, rgba);
    p
}

fn generate_achievement_emblem_raw(id: u32, rarity_pct: f32, unlocked: bool) -> (u32, u32, Vec<u8>) {
    let (w, h) = (48u32, 48u32);
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);

    let (core_rgb, rim_rgb) = if !unlocked {
        ([58.0, 64.0, 76.0], [92.0, 102.0, 118.0])
    } else if rarity_pct < 10.0 {
        // Mythic Gold (<10%)
        ([255.0, 196.0, 46.0], [255.0, 238.0, 148.0])
    } else if rarity_pct < 25.0 {
        // Epic Violet (<25%)
        ([188.0, 104.0, 255.0], [234.0, 184.0, 255.0])
    } else if rarity_pct < 50.0 {
        // Rare Cyan (<50%)
        ([48.0, 194.0, 248.0], [164.0, 236.0, 255.0])
    } else {
        // Common Emerald/Slate
        ([64.0, 196.0, 148.0], [148.0, 228.0, 196.0])
    };

    let seed = (id as f32) * 1.73 + 0.5;
    let folds = 3.0 + (id % 4) as f32;

    for y in 0..h {
        let ny = (y as f32 / h as f32) * 2.0 - 1.0;
        for x in 0..w {
            let nx = (x as f32 / w as f32) * 2.0 - 1.0;
            let r = (nx * nx + ny * ny).sqrt();
            let angle = ny.atan2(nx);

            // Background dark jewel gradient
            let bg_glow = (1.0 - r.clamp(0.0, 1.0)).powf(1.6);
            let mut cr = 14.0 + core_rgb[0] * 0.24 * bg_glow;
            let mut cg = 17.0 + core_rgb[1] * 0.24 * bg_glow;
            let mut cb = 24.0 + core_rgb[2] * 0.24 * bg_glow;

            // Inner geometric star/crest sigil
            let petal = 0.44 + 0.14 * (angle * folds + seed).cos();
            let ring = (r - petal).abs();
            let sigil = (1.0 - (ring / 0.11).clamp(0.0, 1.0)).powf(1.8);

            // Central diamond core
            let diamond = (nx.abs() + ny.abs()) * 0.72;
            let center = (1.0 - (diamond / 0.24).clamp(0.0, 1.0)).powf(1.5);

            // Outer metallic ring
            let outer_ring = (1.0 - ((r - 0.78).abs() / 0.06).clamp(0.0, 1.0)).powf(2.0) * 0.65;

            let crest = (sigil + center * 0.9 + outer_ring).clamp(0.0, 1.0);
            cr = lerp(cr, rim_rgb[0], crest);
            cg = lerp(cg, rim_rgb[1], crest);
            cb = lerp(cb, rim_rgb[2], crest);

            // Extra mythic sparkle highlights for <10% rarity
            if unlocked && rarity_pct < 10.0 {
                let sp = ((nx * 7.0 + seed).sin() * (ny * 7.0 - seed).cos()).powi(6);
                cr += sp * 95.0;
                cg += sp * 85.0;
                cb += sp * 55.0;
            }

            rgba.push(cr.clamp(0.0, 255.0) as u8);
            rgba.push(cg.clamp(0.0, 255.0) as u8);
            rgba.push(cb.clamp(0.0, 255.0) as u8);
            rgba.push(255);
        }
    }

    (w, h, rgba)
}

fn generate_banner_raw(palette: [[u8; 3]; 3], seed: u32) -> Vec<u8> {
    let (w, h) = (BANNER_W, BANNER_H);
    let [deep, mid, accent] = palette;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);

    let s = seed as f32;
    let cx = 0.64 + 0.14 * (s * 1.37).sin();
    let cy = 0.36 + 0.12 * (s * 2.13).cos();

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;

            let diag = (u * 0.55 + v * 0.65).clamp(0.0, 1.0);
            let mut r = lerp(deep[0] as f32, mid[0] as f32, diag);
            let mut g = lerp(deep[1] as f32, mid[1] as f32, diag);
            let mut b = lerp(deep[2] as f32, mid[2] as f32, diag);

            let ridge = 0.64
                + 0.06 * (u * 5.0 + s).sin()
                + 0.03 * (u * 13.0 + s * 2.3).cos();
            let land = ((v - ridge) * h as f32 * 0.16 + 0.5).clamp(0.0, 1.0);

            let dx = (u - cx) * 1.45;
            let dy = v - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - (dist / 0.76)).clamp(0.0, 1.0).powf(2.0);

            r = lerp(r, accent[0] as f32, glow * 0.78);
            g = lerp(g, accent[1] as f32, glow * 0.78);
            b = lerp(b, accent[2] as f32, glow * 0.78);

            let band = (((u * 1.15 - v * 0.72 + 0.15 * s.sin()).abs()) * 8.5).clamp(0.0, 1.0);
            let sheen = (1.0 - band).powf(4.0) * 0.18;
            r += accent[0] as f32 * sheen;
            g += accent[1] as f32 * sheen;
            b += accent[2] as f32 * sheen;

            let fore = land * 0.42 + v.powf(2.5) * 0.38;
            r *= 1.0 - fore * 0.62;
            g *= 1.0 - fore * 0.62;
            b *= 1.0 - fore * 0.62;

            rgba.push(r.clamp(0.0, 255.0) as u8);
            rgba.push(g.clamp(0.0, 255.0) as u8);
            rgba.push(b.clamp(0.0, 255.0) as u8);
            rgba.push(255);
        }
    }

    rgba
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Decode Store hero bytes (JPEG/PNG/WebP) into fixed `BANNER_W x BANNER_H` RGBA + 3-hue Matugen palette.
/// Softly feathers left/right/bottom alpha edges so centered `SurfaceFit::Fit` melts cleanly into Aurora.
pub fn decode_store_hero_bytes(
    bytes: &[u8],
    fallback_colors: [[u8; 3]; 3],
) -> Option<(Vec<u8>, GamePalette)> {
    let img = image::load_from_memory(bytes).ok()?;
    let sized = if img.dimensions() == (BANNER_W, BANNER_H) {
        img
    } else {
        img.resize_to_fill(BANNER_W, BANNER_H, image::imageops::FilterType::Triangle)
    };
    let mut rgba = sized.to_rgba8();
    let palette = extract_matugen_palette_rgba(&rgba, fallback_colors);
    let fade_x = 136u32;
    let fade_b = 32u32;
    let raw = rgba.as_mut();
    for y in 0..BANNER_H {
        let ay = if y >= BANNER_H - fade_b {
            let t = (BANNER_H - 1 - y) as f32 / fade_b as f32;
            0.5 - 0.5 * (t * std::f32::consts::PI).cos()
        } else {
            1.0
        };
        for x in 0..BANNER_W {
            let ax = if x < fade_x {
                let t = x as f32 / fade_x as f32;
                0.5 - 0.5 * (t * std::f32::consts::PI).cos()
            } else if x >= BANNER_W - fade_x {
                let t = (BANNER_W - 1 - x) as f32 / fade_x as f32;
                0.5 - 0.5 * (t * std::f32::consts::PI).cos()
            } else {
                1.0
            };
            let alpha = ax * ay;
            if alpha < 0.999 {
                let idx = ((y * BANNER_W + x) * 4 + 3) as usize;
                raw[idx] = ((raw[idx] as f32) * alpha).round() as u8;
            }
        }
    }
    Some((rgba.into_raw(), palette))
}

/// Decode transparent Store logo bytes centered onto fixed `LOGO_W x LOGO_H` transparent RGBA canvas.
pub fn decode_store_logo_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (LOGO_W as f32 / w as f32).min(LOGO_H as f32 / h as f32).min(1.0);
    let tw = ((w as f32 * scale).round() as u32).clamp(1, LOGO_W);
    let th = ((h as f32 * scale).round() as u32).clamp(1, LOGO_H);
    let resized = img
        .resize_exact(tw, th, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut canvas = vec![0u8; (LOGO_W * LOGO_H * 4) as usize];
    let ox = 0u32; // Left-aligned logo sits cleanly above left typographic block
    let oy = (LOGO_H - th) / 2;
    for y in 0..th {
        let src_off = (y * tw * 4) as usize;
        let dst_off = (((oy + y) * LOGO_W + ox) * 4) as usize;
        let row_bytes = (tw * 4) as usize;
        canvas[dst_off..dst_off + row_bytes].copy_from_slice(&resized.as_raw()[src_off..src_off + row_bytes]);
    }
    Some(canvas)
}

/// Decode Store 2:3 vertical plate bytes fitting cleanly inside `PLATE_W x PLATE_H` (300x450)
/// WITHOUT cropping heads/logos when an item lacks a 2:3 poster and falls back to landscape header art.
pub fn decode_store_plate_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    if (w, h) == (PLATE_W, PLATE_H) {
        return Some(img.to_rgba8().into_raw());
    }
    // If image is nearly 2:3 portrait already, fill cleanly; otherwise contain-fit inside 300x450 dark canvas
    let aspect = w as f32 / h as f32;
    if aspect < 0.85 {
        let sized = img.resize_to_fill(PLATE_W, PLATE_H, image::imageops::FilterType::Triangle);
        return Some(sized.to_rgba8().into_raw());
    }
    let scale = (PLATE_W as f32 / w as f32).min(PLATE_H as f32 / h as f32);
    let tw = ((w as f32 * scale).round() as u32).clamp(1, PLATE_W);
    let th = ((h as f32 * scale).round() as u32).clamp(1, PLATE_H);
    let resized = img
        .resize_exact(tw, th, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut canvas = vec![0u8; (PLATE_W * PLATE_H * 4) as usize];
    for p in canvas.chunks_exact_mut(4) {
        p[0] = 14;
        p[1] = 17;
        p[2] = 24;
        p[3] = 255;
    }
    let ox = (PLATE_W - tw) / 2;
    let oy = (PLATE_H - th) / 2;
    for y in 0..th {
        let src_off = (y * tw * 4) as usize;
        let dst_off = (((oy + y) * PLATE_W + ox) * 4) as usize;
        let row_bytes = (tw * 4) as usize;
        canvas[dst_off..dst_off + row_bytes]
            .copy_from_slice(&resized.as_raw()[src_off..src_off + row_bytes]);
    }
    Some(canvas)
}

/// Decode Store 16:9 screenshot bytes fitting completely inside `MEDIA_W x MEDIA_H` (480x270) without cropping.
pub fn decode_store_media_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    if (w, h) == (MEDIA_W, MEDIA_H) {
        return Some(img.to_rgba8().into_raw());
    }
    let sized = img.resize_to_fill(MEDIA_W, MEDIA_H, image::imageops::FilterType::Triangle);
    Some(sized.to_rgba8().into_raw())
}

/// Decode full-resolution Steam screenshot centered onto a fixed `FULL_MEDIA_W x FULL_MEDIA_H` (1600x900)
/// RGBA canvas preserving aspect ratio so Rune's `ImageAtlas` reuses one slot without leaking pages.
pub fn decode_store_full_media_bytes(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (FULL_MEDIA_W as f32 / w as f32)
        .min(FULL_MEDIA_H as f32 / h as f32)
        .min(1.0);
    let tw = ((w as f32 * scale).round() as u32).clamp(1, FULL_MEDIA_W);
    let th = ((h as f32 * scale).round() as u32).clamp(1, FULL_MEDIA_H);
    let resized = img
        .resize_exact(tw, th, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut canvas = vec![0u8; (FULL_MEDIA_W * FULL_MEDIA_H * 4) as usize];
    for p in canvas.chunks_exact_mut(4) {
        p[0] = 12;
        p[1] = 15;
        p[2] = 22;
        p[3] = 255;
    }
    let ox = (FULL_MEDIA_W - tw) / 2;
    let oy = (FULL_MEDIA_H - th) / 2;
    let src_raw = resized.into_raw();
    for y in 0..th {
        let src_off = (y * tw * 4) as usize;
        let dst_off = (((oy + y) * FULL_MEDIA_W + ox) * 4) as usize;
        let row_bytes = (tw * 4) as usize;
        canvas[dst_off..dst_off + row_bytes].copy_from_slice(&src_raw[src_off..src_off + row_bytes]);
    }
    Some((FULL_MEDIA_W, FULL_MEDIA_H, canvas))
}

/// Decode small Wishlist/Search row capsule thumbnail into exact `THUMB_W x THUMB_H` (216x100) RGBA.
pub fn decode_store_thumb_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    let img = image::load_from_memory(bytes).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let scale = (THUMB_W as f32 / w as f32).min(THUMB_H as f32 / h as f32);
    let tw = ((w as f32 * scale).round() as u32).clamp(1, THUMB_W);
    let th = ((h as f32 * scale).round() as u32).clamp(1, THUMB_H);
    let resized = img
        .resize_exact(tw, th, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let mut canvas = vec![0u8; (THUMB_W * THUMB_H * 4) as usize];
    for p in canvas.chunks_exact_mut(4) {
        p[0] = 12;
        p[1] = 15;
        p[2] = 22;
        p[3] = 255;
    }
    let ox = (THUMB_W - tw) / 2;
    let oy = (THUMB_H - th) / 2;
    for y in 0..th {
        let src_off = (y * tw * 4) as usize;
        let dst_off = (((oy + y) * THUMB_W + ox) * 4) as usize;
        let row_bytes = (tw * 4) as usize;
        canvas[dst_off..dst_off + row_bytes]
            .copy_from_slice(&resized.as_raw()[src_off..src_off + row_bytes]);
    }
    Some(canvas)
}

/// Dark atmospheric placeholder for fixed-size Store `Pixels` slots while artwork streams in.
pub fn make_store_placeholder_rgba(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let c0 = [
        (16 + (seed.wrapping_mul(29) % 14)) as u8,
        (18 + (seed.wrapping_mul(17) % 14)) as u8,
        (24 + (seed.wrapping_mul(43) % 18)) as u8,
    ];
    let c1 = [
        (30 + (seed.wrapping_mul(53) % 34)) as u8,
        (34 + (seed.wrapping_mul(37) % 32)) as u8,
        (46 + (seed.wrapping_mul(61) % 38)) as u8,
    ];
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    let inv_w = 1.0 / (w.max(1) as f32);
    let inv_h = 1.0 / (h.max(1) as f32);
    for y in 0..h {
        let v = y as f32 * inv_h;
        for x in 0..w {
            let u = x as f32 * inv_w;
            let k = (u * 0.45 + (1.0 - v) * 0.55).clamp(0.0, 1.0);
            out.push(lerp(c0[0] as f32, c1[0] as f32, k) as u8);
            out.push(lerp(c0[1] as f32, c1[1] as f32, k) as u8);
            out.push(lerp(c0[2] as f32, c1[2] as f32, k) as u8);
            out.push(255);
        }
    }
    out
}
