use crate::theme::GamePalette;
use image::{DynamicImage, GenericImageView};
use rune::Pixels;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub struct GameArt {
    pub banner: Pixels,
    pub logo: Option<Pixels>,
    pub palette: GamePalette,
}

static AURORA_PIXELS: OnceLock<Pixels> = OnceLock::new();

pub fn get_aurora_surface() -> &'static Pixels {
    AURORA_PIXELS.get_or_init(Pixels::new)
}

/// Render the 3-color liquid-crystal Aurora backdrop (ported from `agy-notch-rune` / `rust-blade`),
/// blending the game's 3 Matugen hues (`primary`, `secondary`, `tertiary`) with organic sine-wave ribbons.
pub fn update_aurora_surface(colors: &[[f32; 3]; 3], base_deep: [f32; 3], phase: f32) {
    let surf = get_aurora_surface();
    let (w, h) = (256u32, 160u32);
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

/// Fast zero-disk placeholder art used at startup for uninstalled owned games so loading
/// 200+ titles stays instant (<150 ms). Real artwork decodes on selection.
pub fn make_placeholder_art(fallback_colors: [[u8; 3]; 3], seed: u32) -> GameArt {
    let banner = generate_banner(fallback_colors, seed);
    let palette = GamePalette::from_matugen_triad(
        fallback_colors[2],
        fallback_colors[1],
        [
            fallback_colors[2][0].saturating_add(30),
            fallback_colors[1][1].saturating_add(45),
            fallback_colors[2][2].saturating_add(35),
        ],
        fallback_colors[0],
    );
    GameArt {
        banner,
        logo: None,
        palette,
    }
}

/// Load official high-resolution Steam hero artwork and transparent `logo.png`
/// from local Steam `librarycache` or `~/.cache/steam-rust/art/<appid>/`,
/// extracting a 3-color Matugen triad palette (`primary`, `secondary`, `tertiary`).
pub fn load_game_art(appid: u32, fallback_colors: [[u8; 3]; 3], seed: u32) -> GameArt {
    let logo = try_load_steam_logo(appid);

    if let Some((banner, extracted_palette)) = try_load_steam_hero(appid, fallback_colors) {
        return GameArt {
            banner,
            logo,
            palette: extracted_palette,
        };
    }

    let banner = generate_banner(fallback_colors, seed);
    let palette = GamePalette::from_matugen_triad(
        fallback_colors[2],
        fallback_colors[1],
        [
            fallback_colors[2][0].saturating_add(30),
            fallback_colors[1][1].saturating_add(45),
            fallback_colors[2][2].saturating_add(35),
        ],
        fallback_colors[0],
    );
    GameArt {
        banner,
        logo,
        palette,
    }
}

pub fn find_in_librarycache(appid: u32, filenames: &[&str]) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let home_path = PathBuf::from(&home);

    // Prefer SteamGridDB / downloaded high-res cache first, then Steam's local librarycache
    let bases = [
        home_path.join(".cache/steam-rust/art"),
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
    None
}

fn try_load_steam_hero(appid: u32, fallback_colors: [[u8; 3]; 3]) -> Option<(Pixels, GamePalette)> {
    let path = find_in_librarycache(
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
    )?;
    let img = image::open(&path).ok()?;
    let palette = extract_matugen_palette(&img, fallback_colors);

    let (w, _h) = img.dimensions();
    let rgba = if w > 1920 {
        img.resize(1920, 620, image::imageops::FilterType::Lanczos3)
            .to_rgba8()
    } else {
        img.to_rgba8()
    };

    let p = Pixels::new();
    p.set(rgba.width(), rgba.height(), rgba.into_raw());
    Some((p, palette))
}

fn try_load_steam_logo(appid: u32) -> Option<Pixels> {
    let path = find_in_librarycache(
        appid,
        &[
            "sgdb_logo.png",
            "sgdb_logo.webp",
            "logo_2x.png",
            "logo.png",
        ],
    )?;
    load_transparent_logo(&path)
}

/// Load a real Steam achievement icon from `~/.cache/steam-rust/ach_icons/<appid>/<name>.img`
/// if downloaded via `ISteamUserStats/GetSchemaForGame/v2/`.
pub fn load_cached_achievement_icon(appid: u32, internal_name: &str, unlocked: bool) -> Option<Pixels> {
    let home = std::env::var_os("HOME")?;
    let safe: String = internal_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect();
    let suffix = if unlocked { "on" } else { "off" };
    let dir = PathBuf::from(home)
        .join(".cache/steam-rust/ach_icons")
        .join(appid.to_string());
    let path = dir.join(format!("{safe}_{suffix}.img"));
    let fallback_path = dir.join(format!("{safe}_on.img"));
    let chosen = if path.is_file() {
        path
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
    let p = Pixels::new();
    p.set(rgba.width(), rgba.height(), rgba.into_raw());
    Some(p)
}

fn load_transparent_logo(path: &Path) -> Option<Pixels> {
    let img = image::open(path).ok()?;
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }
    let resized = if w > 640 {
        img.resize(640, 260, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = resized.to_rgba8();
    let p = Pixels::new();
    p.set(rgba.width(), rgba.height(), rgba.into_raw());
    Some(p)
}

/// Matugen-inspired multi-hue extractor:
/// Quantizes the hero image into 18 hue bins and picks 3 distinct chroma peaks
/// (`primary`, `secondary`, `tertiary`) separated in hue angle so the Aurora and UI
/// reflect multiple real colors from the game's artwork instead of a single flat tint.
fn extract_matugen_palette(img: &DynamicImage, fallback: [[u8; 3]; 3]) -> GamePalette {
    let rgba = img.to_rgba8();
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

    let p = Pixels::new();
    p.set(w, h, rgba);
    p
}

pub fn generate_banner(palette: [[u8; 3]; 3], seed: u32) -> Pixels {
    let (w, h) = (960u32, 360u32);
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

    let p = Pixels::new();
    p.set(w, h, rgba);
    p
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
