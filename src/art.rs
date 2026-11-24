use rune::Pixels;
use std::path::PathBuf;

/// Load real Steam library hero/header artwork from local cache if available,
/// otherwise synthesize a crisp procedural atmospheric hero banner so the UI
/// always looks sharp offline and on fresh machines.
pub fn load_or_generate_banner(appid: u32, palette: [[u8; 3]; 3], seed: u32) -> Pixels {
    if let Some(p) = try_load_steam_cache_art(appid) {
        return p;
    }
    generate_banner(palette, seed)
}

fn try_load_steam_cache_art(appid: u32) -> Option<Pixels> {
    let home = std::env::var_os("HOME")?;
    let base = PathBuf::from(home).join(".local/share/Steam/appcache/librarycache");
    let candidates = [
        base.join(format!("{appid}_library_hero.jpg")),
        base.join(format!("{appid}/library_hero.jpg")),
        base.join(format!("{appid}_header.jpg")),
        base.join(format!("{appid}/header.jpg")),
    ];

    for path in candidates {
        if let Ok(img) = image::open(&path) {
            let resized = img.resize_to_fill(760, 300, image::imageops::FilterType::Triangle);
            let rgba = resized.to_rgba8();
            let p = Pixels::new();
            p.set(rgba.width(), rgba.height(), rgba.into_raw());
            return Some(p);
        }
    }
    None
}

pub fn generate_banner(palette: [[u8; 3]; 3], seed: u32) -> Pixels {
    let (w, h) = (560u32, 220u32);
    let [deep, mid, accent] = palette;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);

    let s = seed as f32;
    let cx = 0.68 + 0.14 * (s * 1.37).sin();
    let cy = 0.34 + 0.12 * (s * 2.13).cos();

    for y in 0..h {
        let v = y as f32 / h as f32;
        for x in 0..w {
            let u = x as f32 / w as f32;

            // Diagonal atmospheric base gradient
            let diag = (u * 0.55 + v * 0.65).clamp(0.0, 1.0);
            let mut r = lerp(deep[0] as f32, mid[0] as f32, diag);
            let mut g = lerp(deep[1] as f32, mid[1] as f32, diag);
            let mut b = lerp(deep[2] as f32, mid[2] as f32, diag);

            // Soft horizon ridge silhouette
            let ridge = 0.66
                + 0.06 * (u * 5.0 + s).sin()
                + 0.03 * (u * 13.0 + s * 2.3).cos();
            let land = ((v - ridge) * h as f32 * 0.18 + 0.5).clamp(0.0, 1.0);

            // Radial light bloom
            let dx = (u - cx) * 1.45;
            let dy = v - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            let glow = (1.0 - (dist / 0.72)).clamp(0.0, 1.0).powf(2.1);

            r = lerp(r, accent[0] as f32, glow * 0.72);
            g = lerp(g, accent[1] as f32, glow * 0.72);
            b = lerp(b, accent[2] as f32, glow * 0.72);

            // Subtle architectural diagonal sheen band
            let band = (((u * 1.2 - v * 0.75 + 0.15 * s.sin()).abs()) * 9.0).clamp(0.0, 1.0);
            let sheen = (1.0 - band).powf(4.0) * 0.14;
            r += accent[0] as f32 * sheen;
            g += accent[1] as f32 * sheen;
            b += accent[2] as f32 * sheen;

            // Darken foreground ridge + bottom edge for crisp title contrast
            let fore = land * 0.45 + v.powf(2.6) * 0.42;
            r *= 1.0 - fore * 0.68;
            g *= 1.0 - fore * 0.68;
            b *= 1.0 - fore * 0.68;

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
