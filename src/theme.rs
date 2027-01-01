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

/// Matugen-style multi-color Material You token set extracted per game:
/// probes 3 distinct dominant hues (`primary`, `secondary`, `tertiary`) from the game's
/// hero artwork and drives the 3-ribbon Aurora background + UI surface tokens.
#[derive(Clone, Copy, Debug)]
pub struct GamePalette {
    pub bg_deep: Color,
    pub glass: Color,
    pub glass_strong: Color,
    pub primary: Color,
    pub secondary: Color,
    pub tertiary: Color,
    pub accent: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub accent_ink: Color,
    pub aurora_rgb: [[f32; 3]; 3],
}

impl GamePalette {
    pub fn from_matugen_triad(
        primary_rgb: [u8; 3],
        secondary_rgb: [u8; 3],
        tertiary_rgb: [u8; 3],
        deep_rgb: [u8; 3],
    ) -> Self {
        let [pr, pg, pb] = primary_rgb;
        let [sr, sg, sb] = secondary_rgb;
        let [tr, tg, tb] = tertiary_rgb;
        let [dr, dg, db] = deep_rgb;

        let bg_deep = rgb(
            ((dr as u16 * 5 + pr as u16) / 16).clamp(7, 24) as u8,
            ((dg as u16 * 5 + pg as u16) / 16).clamp(9, 26) as u8,
            ((db as u16 * 5 + pb as u16) / 16).clamp(13, 32) as u8,
        );
        let bg_stage = rgb(
            ((dr as u16 * 3 + pr as u16 + sr as u16 / 2) / 11).clamp(11, 36) as u8,
            ((dg as u16 * 3 + pg as u16 + sg as u16 / 2) / 11).clamp(13, 38) as u8,
            ((db as u16 * 3 + pb as u16 + sb as u16 / 2) / 11).clamp(18, 46) as u8,
        );
        let glass = rgba(
            ((bg_stage.r * 255.0) as u8).saturating_add(8),
            ((bg_stage.g * 255.0) as u8).saturating_add(8),
            ((bg_stage.b * 255.0) as u8).saturating_add(10),
            154,
        );
        let glass_strong = rgba(
            ((bg_stage.r * 255.0) as u8).saturating_add(12),
            ((bg_stage.g * 255.0) as u8).saturating_add(12),
            ((bg_stage.b * 255.0) as u8).saturating_add(16),
            204,
        );

        let primary = rgb(pr, pg, pb);
        let secondary = rgb(sr, sg, sb);
        let tertiary = rgb(tr, tg, tb);
        let rel_lum = |r: u8, g: u8, b: u8| -> f32 {
            let lin = |c: u8| {
                let s = c as f32 / 255.0;
                if s <= 0.03928 {
                    s / 12.92
                } else {
                    ((s + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
        };
        let bg_lum = rel_lum(pr, pg, pb);
        let dark_lum = rel_lum(10, 12, 16);
        let light_lum = rel_lum(248, 250, 252);
        let dark_cr = (bg_lum.max(dark_lum) + 0.05) / (bg_lum.min(dark_lum) + 0.05);
        let light_cr = (bg_lum.max(light_lum) + 0.05) / (bg_lum.min(light_lum) + 0.05);
        let accent_ink = if dark_cr >= light_cr {
            rgb(10, 12, 16)
        } else {
            rgb(248, 250, 252)
        };

        Self {
            bg_deep,
            glass,
            glass_strong,
            primary,
            secondary,
            tertiary,
            accent: primary,
            accent_soft: rgba(pr, pg, pb, 38),
            accent_border: rgba(pr, pg, pb, 102),
            accent_ink,
            aurora_rgb: [
                [pr as f32, pg as f32, pb as f32],
                [sr as f32, sg as f32, sb as f32],
                [tr as f32, tg as f32, tb as f32],
            ],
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
    pub const TEXT_MUTED: Color = rgb(140, 152, 172);
    pub const TEXT_UNINSTALLED: Color = rgb(132, 143, 162);

    // Semantic accents
    pub const PLAYABLE_GREEN: Color = rgb(52, 211, 153);
    pub const PLAYABLE_GREEN_BG: Color = rgba(52, 211, 153, 30);
    pub const UPDATE_AMBER: Color = rgb(251, 191, 36);
    pub const UPDATE_AMBER_BG: Color = rgba(251, 191, 36, 30);
    pub const DANGER_RED: Color = rgb(248, 113, 113);
    pub const DANGER_RED_BG: Color = rgba(248, 113, 113, 32);

    // 4-Tier Achievement Rarity Accents
    pub const RARITY_MYTHIC_GOLD: Color = rgb(255, 204, 56);
    pub const RARITY_EPIC_VIOLET: Color = rgb(196, 118, 255);
    pub const RARITY_EPIC_BG: Color = rgba(196, 118, 255, 30);
    pub const RARITY_RARE_CYAN: Color = rgb(56, 198, 248);
    pub const RARITY_RARE_BG: Color = rgba(56, 198, 248, 28);
}

pub mod typo {
    use super::*;

    const DISPLAY_FAM: Family = Family::Named("Outfit, URW Gothic, Inter, Noto Sans, Sans");
    const SANS_FAM: Family = Family::Named("Inter, Noto Sans, Sans");
    const SERIF_FAM: Family =
        Family::Named("Spectral, Cormorant Garamond, Liberation Serif, DejaVu Serif, Serif");
    const NUM_FAM: Family =
        Family::Named("Iosevka, Nimbus Sans Narrow, DejaVu Sans Condensed, Inter, Sans");
    const MONO_FAM: Family =
        Family::Named("JetBrainsMono Nerd Font, Iosevka, ui-monospace, Monospace");

    pub const HERO_DISPLAY: TextStyle = TextStyle::new(38.0, 750.0).family(DISPLAY_FAM).tracking(-0.4);
    pub const DETAIL_DISPLAY: TextStyle = TextStyle::new(42.0, 780.0).family(DISPLAY_FAM).tracking(-0.5);
    pub const STAT_BIG: TextStyle = TextStyle::new(23.0, 700.0).family(DISPLAY_FAM).tracking(-0.2);
    pub const STAT_MED: TextStyle = TextStyle::new(17.0, 650.0).family(DISPLAY_FAM);
    pub const TAB_TITLE: TextStyle = TextStyle::new(15.0, 650.0).family(SANS_FAM).tracking(0.2);
    pub const ROW_TITLE: TextStyle = TextStyle::new(15.0, 480.0).family(SANS_FAM);
    pub const ROW_TITLE_ACTIVE: TextStyle = TextStyle::new(15.0, 660.0).family(SANS_FAM);
    pub const BODY: TextStyle = TextStyle::new(14.5, 420.0).family(SANS_FAM).lh(22.0);
    pub const LABEL: TextStyle = TextStyle::new(11.5, 650.0).family(SANS_FAM).tracking(0.8);
    pub const BADGE: TextStyle = TextStyle::new(11.5, 700.0).family(MONO_FAM).tracking(0.35);
    pub const MONO: TextStyle = TextStyle::new(13.0, 520.0).family(MONO_FAM);
    pub const MONO_SM: TextStyle = TextStyle::new(12.0, 500.0).family(MONO_FAM);
    pub const CTA_LARGE: TextStyle = TextStyle::new(16.0, 700.0).family(DISPLAY_FAM).tracking(0.2);
    pub const BUTTON: TextStyle = TextStyle::new(14.0, 630.0).family(SANS_FAM);

    // 4-Voice Store Monograph Typography
    pub const STORE_HERO: TextStyle = TextStyle::new(36.0, 760.0).family(DISPLAY_FAM).tracking(-0.45);
    pub const STORE_QUOTE: TextStyle = TextStyle::new(16.0, 430.0).family(SERIF_FAM).lh(24.0);
    pub const STORE_QUOTE_LG: TextStyle = TextStyle::new(17.5, 430.0).family(SERIF_FAM).lh(26.0);
    pub const STORE_PRICE: TextStyle = TextStyle::new(22.0, 700.0).family(NUM_FAM).tracking(0.35);
    pub const STORE_PRICE_SM: TextStyle = TextStyle::new(15.5, 660.0).family(NUM_FAM).tracking(0.25);
    pub const STORE_COUNTER: TextStyle = TextStyle::new(42.0, 720.0).family(NUM_FAM).tracking(-0.5);
    pub const STORE_STAGE_NUM: TextStyle = TextStyle::new(11.5, 700.0).family(MONO_FAM).tracking(1.3);
    pub const STORE_PILLAR: TextStyle = TextStyle::new(13.5, 740.0).family(DISPLAY_FAM).tracking(1.6);
}
