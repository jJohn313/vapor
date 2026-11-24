use rune::Color;
use rune::tok::{Family, TextStyle};

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    rgba(r, g, b, 255)
}

/// Dynamic per-game color theme extracted from the game's official hero artwork.
/// Shifts the entire UI mood (background tint, glass glow, accent buttons, hairlines)
/// to match the currently selected game.
#[derive(Clone, Copy, Debug)]
pub struct GamePalette {
    pub bg_deep: Color,
    pub bg_stage: Color,
    pub glass: Color,
    pub glass_strong: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub accent_ink: Color,
}

impl GamePalette {
    pub fn from_rgb(accent_rgb: [u8; 3], deep_rgb: [u8; 3]) -> Self {
        let [ar, ag, ab] = accent_rgb;
        let [dr, dg, db] = deep_rgb;

        // Ensure deep background is rich and dark but noticeably tinted by the game's hue
        let bg_deep = rgb(
            ((dr as u16 * 4 + ar as u16) / 14).clamp(7, 26) as u8,
            ((dg as u16 * 4 + ag as u16) / 14).clamp(9, 28) as u8,
            ((db as u16 * 4 + ab as u16) / 14).clamp(13, 34) as u8,
        );
        let bg_stage = rgb(
            ((dr as u16 * 3 + ar as u16) / 10).clamp(11, 36) as u8,
            ((dg as u16 * 3 + ag as u16) / 10).clamp(13, 38) as u8,
            ((db as u16 * 3 + ab as u16) / 10).clamp(18, 46) as u8,
        );
        let glass = rgba(
            ((bg_stage.r * 255.0) as u8).saturating_add(6),
            ((bg_stage.g * 255.0) as u8).saturating_add(6),
            ((bg_stage.b * 255.0) as u8).saturating_add(8),
            158,
        );
        let glass_strong = rgba(
            ((bg_stage.r * 255.0) as u8).saturating_add(10),
            ((bg_stage.g * 255.0) as u8).saturating_add(10),
            ((bg_stage.b * 255.0) as u8).saturating_add(14),
            205,
        );

        let accent = rgb(ar, ag, ab);
        let lum = 0.299 * (ar as f32) + 0.587 * (ag as f32) + 0.114 * (ab as f32);
        let accent_ink = if lum > 152.0 {
            rgb(10, 12, 16)
        } else {
            rgb(248, 250, 252)
        };

        Self {
            bg_deep,
            bg_stage,
            glass,
            glass_strong,
            accent,
            accent_soft: rgba(ar, ag, ab, 36),
            accent_border: rgba(ar, ag, ab, 96),
            accent_ink,
        }
    }
}

pub mod palette {
    use super::*;

    pub const HAIRLINE: Color = rgba(255, 255, 255, 22);
    pub const HAIRLINE_SOFT: Color = rgba(255, 255, 255, 13);
    pub const HOVER_WHITE: Color = rgba(255, 255, 255, 15);
    pub const PRESS_WHITE: Color = rgba(255, 255, 255, 28);

    // Typography ink
    pub const TEXT: Color = rgb(244, 246, 250);
    pub const TEXT_SECONDARY: Color = rgb(176, 186, 204);
    pub const TEXT_MUTED: Color = rgb(118, 129, 148);
    pub const TEXT_UNINSTALLED: Color = rgb(104, 114, 132);

    // Semantic accents
    pub const PLAYABLE_GREEN: Color = rgb(52, 211, 153);
    pub const PLAYABLE_GREEN_BG: Color = rgba(52, 211, 153, 30);
    pub const UPDATE_AMBER: Color = rgb(251, 191, 36);
    pub const UPDATE_AMBER_BG: Color = rgba(251, 191, 36, 30);
    pub const DANGER_RED: Color = rgb(248, 113, 113);
    pub const DANGER_RED_BG: Color = rgba(248, 113, 113, 32);
}

pub mod typo {
    use super::*;

    const DISPLAY_FAM: Family = Family::Named("Outfit, URW Gothic, Inter, Noto Sans, Sans");
    const SANS_FAM: Family = Family::Named("Inter, Noto Sans, Sans");
    const MONO_FAM: Family = Family::Named("JetBrainsMono Nerd Font, Iosevka, ui-monospace, Monospace");

    pub const HERO_DISPLAY: TextStyle = TextStyle::new(34.0, 750.0).family(DISPLAY_FAM).tracking(-0.4);
    pub const DETAIL_DISPLAY: TextStyle = TextStyle::new(38.0, 780.0).family(DISPLAY_FAM).tracking(-0.5);
    pub const STAT_BIG: TextStyle = TextStyle::new(20.0, 700.0).family(DISPLAY_FAM).tracking(-0.2);
    pub const STAT_MED: TextStyle = TextStyle::new(15.0, 650.0).family(DISPLAY_FAM);
    pub const TAB_TITLE: TextStyle = TextStyle::new(13.5, 650.0).family(SANS_FAM).tracking(0.2);
    pub const ROW_TITLE: TextStyle = TextStyle::new(13.5, 480.0).family(SANS_FAM);
    pub const ROW_TITLE_ACTIVE: TextStyle = TextStyle::new(13.5, 660.0).family(SANS_FAM);
    pub const BODY: TextStyle = TextStyle::new(13.0, 420.0).family(SANS_FAM).lh(20.0);
    pub const LABEL: TextStyle = TextStyle::new(10.5, 650.0).family(SANS_FAM).tracking(0.8);
    pub const BADGE: TextStyle = TextStyle::new(10.5, 700.0).family(MONO_FAM).tracking(0.35);
    pub const MONO: TextStyle = TextStyle::new(11.5, 520.0).family(MONO_FAM);
    pub const MONO_SM: TextStyle = TextStyle::new(10.5, 500.0).family(MONO_FAM);
    pub const CTA_LARGE: TextStyle = TextStyle::new(14.5, 700.0).family(DISPLAY_FAM).tracking(0.2);
    pub const BUTTON: TextStyle = TextStyle::new(12.5, 630.0).family(SANS_FAM);
}
