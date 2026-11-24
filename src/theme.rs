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

pub mod palette {
    use super::*;

    // Base surfaces
    pub const BG: Color = rgb(10, 13, 19);
    pub const SURFACE: Color = rgba(16, 21, 31, 232);
    pub const SURFACE_GLASS: Color = rgba(12, 16, 25, 194);
    pub const SURFACE_HOVER: Color = rgba(255, 255, 255, 16);
    pub const SURFACE_ACTIVE: Color = rgba(96, 165, 250, 36);
    pub const SURFACE_PRESS: Color = rgba(255, 255, 255, 28);
    pub const BORDER: Color = rgba(255, 255, 255, 24);
    pub const BORDER_STRONG: Color = rgba(255, 255, 255, 48);
    pub const DIVIDER: Color = rgba(255, 255, 255, 26);

    // Typography ink
    pub const TEXT: Color = rgb(238, 242, 248);
    pub const TEXT_SECONDARY: Color = rgb(156, 168, 189);
    pub const TEXT_MUTED: Color = rgb(102, 114, 134);
    pub const TEXT_UNINSTALLED: Color = rgb(118, 127, 143);

    // Semantic band accents (mapped to Tier 1 wireframe colors)
    pub const HERO_BLUE: Color = rgb(56, 189, 248);
    pub const STATUS_GREEN: Color = rgb(52, 211, 153);
    pub const STATUS_GREEN_BG: Color = rgba(52, 211, 153, 24);
    pub const TECH_YELLOW: Color = rgb(250, 204, 21);
    pub const TECH_YELLOW_BG: Color = rgba(250, 204, 21, 20);
    pub const CMD_ORANGE: Color = rgb(251, 146, 60);
    pub const TELEM_ROSE: Color = rgb(244, 114, 130);

    // Queue & state accents
    pub const UPDATE_AMBER: Color = rgb(245, 158, 11);
    pub const UPDATE_AMBER_BG: Color = rgba(245, 158, 11, 30);
    pub const DOWNLOAD_CYAN: Color = rgb(56, 189, 248);
    pub const DOWNLOAD_CYAN_BG: Color = rgba(56, 189, 248, 34);
    pub const DANGER_RED: Color = rgb(239, 68, 68);
    pub const DANGER_RED_BG: Color = rgba(239, 68, 68, 34);
    pub const OFFLINE_AMBER: Color = rgb(251, 191, 36);
}

pub mod typo {
    use super::*;

    const MONO_FAM: Family = Family::Named("JetBrainsMono Nerd Font, ui-monospace, Monospace");

    pub const HERO_TITLE: TextStyle = TextStyle::new(26.0, 700.0).tracking(-0.3);
    pub const ROW_TITLE: TextStyle = TextStyle::new(13.5, 500.0);
    pub const ROW_TITLE_ACTIVE: TextStyle = TextStyle::new(13.5, 650.0);
    pub const BODY: TextStyle = TextStyle::new(12.5, 420.0).lh(18.5);
    pub const LABEL: TextStyle = TextStyle::new(11.0, 600.0).tracking(0.45);
    pub const VALUE: TextStyle = TextStyle::new(13.0, 600.0);
    pub const BADGE: TextStyle = TextStyle::new(10.5, 700.0).family(MONO_FAM).tracking(0.3);
    pub const MONO: TextStyle = TextStyle::new(11.5, 500.0).family(MONO_FAM);
    pub const MONO_SM: TextStyle = TextStyle::new(10.5, 500.0).family(MONO_FAM);
    pub const BUTTON: TextStyle = TextStyle::new(12.5, 650.0);
}
