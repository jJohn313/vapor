use crate::theme::GamePalette;
use image::{DynamicImage, GenericImageView};
use rune::Pixels;
use std::fs;
use std::path::{Path, PathBuf};

pub struct GameArt {
    pub banner: Pixels,
    pub logo: Option<Pixels>,
    pub palette: GamePalette,
}

/// Load official high-resolution Steam hero artwork (`library_hero_2x.jpg` / `library_hero.jpg`)
/// and official transparent `logo.png` from local Steam `librarycache` (including nested SHA-1 folders),
/// dynamically extracting the game's dominant color palette from the image pixels.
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
    let palette = GamePalette::from_rgb(fallback_colors[2], fallback_colors[0]);
    GameArt {
        banner,
        logo,
        palette,
    }
}

fn find_in_librarycache(appid: u32, filenames: &[&str]) -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    let base = PathBuf::from(home).join(".local/share/Steam/appcache/librarycache");
    let app_dir = base.join(appid.to_string());

    for name in filenames {
        // 1. Direct file inside <appid>/<name>
        let direct = app_dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        // 2. Flat legacy file <appid>_<name>
        let flat = base.join(format!("{appid}_{name}"));
        if flat.is_file() {
            return Some(flat);
        }
        // 3. Nested SHA-1 subdirectory <appid>/<sha1>/<name>
        if let Ok(entries) = fs::read_dir(&app_dir) {
            for entry in entries.flatten() {
                let candidate = entry.path().join(name);
                if candidate.is_file() {
                    return Some(candidate);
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
            "library_hero_2x.jpg",
            "library_hero.jpg",
            "library_header.jpg",
            "header.jpg",
        ],
    )?;
    let img = image::open(&path).ok()?;
    let palette = extract_palette_from_image(&img, fallback_colors);

    // Keep full high resolution (up to 1920x620) so both Tier 1 and full-screen Tier 2 stay razor-sharp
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
    let path = find_in_librarycache(appid, &["logo_2x.png", "logo.png"])?;
    load_transparent_logo(&path)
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

/// Sample pixels across the hero image to extract a vibrant accent color and a rich dark base tint.
fn extract_palette_from_image(img: &DynamicImage, fallback: [[u8; 3]; 3]) -> GamePalette {
    let rgba = img.to_rgba8();
    let (w, h) = (rgba.width().max(1), rgba.height().max(1));
    let step_x = (w / 36).max(1);
    let step_y = (h / 20).max(1);

    // 12 hue buckets: accumulate (weight, sum_r, sum_g, sum_b)
    let mut buckets = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 12];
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

            if l > 0.06 && l < 0.35 && s > 0.12 {
                dark_sum.0 += 1.0;
                dark_sum.1 += px[0] as f32;
                dark_sum.2 += px[1] as f32;
                dark_sum.3 += px[2] as f32;
            }

            // Favor saturated mid-bright colors for the primary accent
            if s > 0.22 && l > 0.24 && l < 0.82 {
                let hue = if d < 0.001 {
                    0.0
                } else if (max_c - r).abs() < 0.001 {
                    60.0 * (((g - b) / d).rem_euclid(6.0))
                } else if (max_c - g).abs() < 0.001 {
                    60.0 * (((b - r) / d) + 2.0)
                } else {
                    60.0 * (((r - g) / d) + 4.0)
                };
                let idx = ((hue / 30.0) as usize).min(11);
                let weight = s * s * (1.0 - (l - 0.55).abs());
                buckets[idx].0 += weight;
                buckets[idx].1 += px[0] as f32 * weight;
                buckets[idx].2 += px[1] as f32 * weight;
                buckets[idx].3 += px[2] as f32 * weight;
            }
        }
    }

    let best = buckets
        .iter()
        .copied()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap_or((0.0, 0.0, 0.0, 0.0));

    let accent_rgb = if best.0 > 0.5 {
        let r = (best.1 / best.0).clamp(0.0, 255.0);
        let g = (best.2 / best.0).clamp(0.0, 255.0);
        let b = (best.3 / best.0).clamp(0.0, 255.0);
        boost_vibrance([r as u8, g as u8, b as u8])
    } else {
        fallback[2]
    };

    let deep_rgb = if dark_sum.0 > 4.0 {
        [
            (dark_sum.1 / dark_sum.0) as u8,
            (dark_sum.2 / dark_sum.0) as u8,
            (dark_sum.3 / dark_sum.0) as u8,
        ]
    } else {
        fallback[0]
    };

    GamePalette::from_rgb(accent_rgb, deep_rgb)
}

fn boost_vibrance(rgb: [u8; 3]) -> [u8; 3] {
    let [r, g, b] = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
    let max_c = r.max(g).max(b).max(1.0);
    let target_max = max_c.max(195.0);
    let scale = target_max / max_c;
    [
        (r * scale).clamp(45.0, 250.0) as u8,
        (g * scale).clamp(45.0, 250.0) as u8,
        (b * scale).clamp(45.0, 250.0) as u8,
    ]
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
