use crate::model::{
    AppState, CloudStatus, EngineMode, FilterMode, GameEntry, InstallState, format_players,
};
use crate::theme::{GamePalette, palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{Color, El, ScrollSpec, Spring, SurfaceFit, Transition, col, el, row, spacer, text, text_input};

pub fn view(s: &AppState) -> El {
    let gp = s.selected_game().palette;

    let mut outer = col()
        .key("tier1-root")
        .w_full()
        .h_full()
        .fill(gp.bg_deep);

    if let Some(strip) = top_strip(s) {
        outer = outer.child(
            el().w_full()
                .px(18.0)
                .pt(14.0)
                .pb(4.0)
                .child(strip),
        );
    }

    let body = row()
        .key("tier1-split")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(left_library_pane(s, gp))
        .child(
            el().key("tier1-divider")
                .w(1.0)
                .h_full()
                .fill(palette::HAIRLINE),
        )
        .child(right_hero_stage(s, gp));

    outer.child(body)
}

fn left_library_pane(s: &AppState, gp: GamePalette) -> El {
    let filtered = s.filtered_indices();

    let header = row()
        .key("library-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    el().size(8.0, 8.0)
                        .radius(4.0)
                        .fill(gp.accent)
                        .motion(Spring::new(0.4, 0.2)),
                )
                .child(text("STEAM").font(typo::LABEL).color(palette::TEXT)),
        )
        .child(
            row()
                .key("offline-pill")
                .px(8.0)
                .py(3.0)
                .radius(999.0)
                .fill(if s.offline_mode {
                    palette::UPDATE_AMBER_BG
                } else {
                    palette::PLAYABLE_GREEN_BG
                })
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| {
                    s.offline_mode = !s.offline_mode;
                    let m = if s.offline_mode {
                        "Offline mode enabled"
                    } else {
                        "Online mode active"
                    };
                    s.toast(m.into());
                })
                .child(
                    text(if s.offline_mode { "OFFLINE" } else { "ONLINE" })
                        .font(typo::BADGE)
                        .color(if s.offline_mode {
                            palette::UPDATE_AMBER
                        } else {
                            palette::PLAYABLE_GREEN
                        }),
                ),
        );

    let search_bar = row()
        .key("search-box")
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(gp.glass)
        .border(1.0, palette::HAIRLINE_SOFT)
        .child(text("⌕").font(typo::BODY).color(palette::TEXT_MUTED))
        .child(
            text_input(&s.search, typo::BODY)
                .key("library-search")
                .single_line()
                .grow(1.0)
                .color(palette::TEXT)
                .placeholder("Search titles…", palette::TEXT_MUTED)
                .on_edit(|s: &mut AppState| &mut s.search),
        );

    let filter_tab = |label: &'static str, mode: FilterMode| {
        let active = s.filter == mode;
        row()
            .key(format!("filter-{label}"))
            .px(9.0)
            .py(3.0)
            .radius(6.0)
            .fill(if active { gp.accent_soft } else { Color::TRANSPARENT })
            .hover(palette::HOVER_WHITE)
            .on_press(move |s: &mut AppState| s.filter = mode)
            .child(
                text(label)
                    .font(typo::BADGE)
                    .color(if active { gp.accent } else { palette::TEXT_MUTED }),
            )
    };

    let controls = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(4.0)
                .child(filter_tab("ALL", FilterMode::All))
                .child(filter_tab("INSTALLED", FilterMode::Installed)),
        )
        .child(
            text(format!("{:.0} GB", s.total_installed_gb()))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );

    let mut list = col().key("game-list").w_full().gap(2.0);
    for idx in filtered {
        let game = &s.games[idx];
        let is_selected = idx == s.selected_idx;
        let is_uninstalled = !game.is_installed();
        let queue_pos = s.queue_position(game.appid);

        let title_color = if is_selected {
            palette::TEXT
        } else if is_uninstalled {
            palette::TEXT_UNINSTALLED
        } else {
            palette::TEXT_SECONDARY
        };

        let mut item = row()
            .key(format!("game-row-{}", game.appid))
            .w_full()
            .h(34.0)
            .px(10.0)
            .gap(8.0)
            .center_y()
            .radius(7.0)
            .fill(if is_selected {
                gp.accent_soft
            } else {
                Color::TRANSPARENT
            })
            .hover(if is_selected {
                gp.accent_soft
            } else {
                palette::HOVER_WHITE
            })
            .press(palette::PRESS_WHITE)
            .on_press(move |s: &mut AppState| s.select_game(idx))
            .on_double_press(move |s: &mut AppState| s.open_tier2(idx));

        // Slim active vertical indicator bar instead of a full 4-sided box border
        item = item.child(
            el().w(2.5)
                .h(if is_selected { 16.0 } else { 0.0 })
                .radius(2.0)
                .fill(gp.accent)
                .motion(Spring::new(0.35, 0.2)),
        );

        item = item.child(
            text(game.title)
                .font(if is_selected {
                    typo::ROW_TITLE_ACTIVE
                } else {
                    typo::ROW_TITLE
                })
                .color(title_color)
                .grow(1.0)
                .truncate(),
        );

        if let Some(glyph) = row_status_indicator(game, queue_pos, gp) {
            item = item.child(glyph);
        }

        list = list.child(item);
    }

    let footer = row()
        .w_full()
        .pt(8.0)
        .gap(10.0)
        .center_y()
        .child(text("●").font(typo::MONO_SM).color(palette::PLAYABLE_GREEN))
        .child(text("Ready").font(typo::MONO_SM).color(palette::TEXT_MUTED))
        .child(text("▲").font(typo::MONO_SM).color(palette::UPDATE_AMBER))
        .child(text("Update").font(typo::MONO_SM).color(palette::TEXT_MUTED))
        .child(spacer())
        .child(
            text("2× click / ↩ Expand")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );

    col()
        .key("left-pane")
        .w(292.0)
        .h_full()
        .px(16.0)
        .py(16.0)
        .gap(10.0)
        .fill(gp.bg_stage.alpha(0.55))
        .child(header)
        .child(search_bar)
        .child(controls)
        .child(
            list.scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .min_h(0.0),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(footer)
}

fn row_status_indicator(
    game: &GameEntry,
    queue_pos: Option<usize>,
    gp: GamePalette,
) -> Option<El> {
    if let Some(pos) = queue_pos {
        if pos == 0 {
            return Some(
                row()
                    .key(format!("q-cur-{}", game.appid))
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(gp.accent_soft)
                    .border(1.0, gp.accent_border)
                    .child(text("current").font(typo::BADGE).color(gp.accent)),
            );
        }
        return Some(
            row()
                .key(format!("q-num-{}", game.appid))
                .px(7.0)
                .py(2.0)
                .radius(5.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.55))
                .child(text(format!("{pos}")).font(typo::BADGE).color(palette::UPDATE_AMBER)),
        );
    }

    match game.install_state {
        InstallState::Playable => Some(
            text("●")
                .font(typo::MONO_SM)
                .color(palette::PLAYABLE_GREEN),
        ),
        InstallState::UpdateRequired { .. } => Some(
            text("▲")
                .font(typo::MONO_SM)
                .color(palette::UPDATE_AMBER),
        ),
        InstallState::Uninstalled { .. } => None,
    }
}

/// Borderless atmospheric right showcase:
/// - Upper 54%: Full-bleed hero artwork (`El::matched`) with transparent logo overlay,
///   in-game player counter pill, and bold Horizon Action Bar.
/// - Lower 46%: Open editorial 2-column layout sitting directly on the game-tinted ambient surface
///   (zero "box-in-a-box" cards).
fn right_hero_stage(s: &AppState, gp: GamePalette) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let hero_id = format!("hero-{}", game.appid);
    let queue_pos = s.queue_position(game.appid);

    let (cta_label, cta_bg, cta_fg) = match (game.install_state, queue_pos) {
        (_, Some(0)) => (
            if s.downloads_paused {
                "▶  Resume Download"
            } else {
                "Downloading (current)"
            },
            gp.glass_strong,
            gp.accent,
        ),
        (_, Some(n)) => (
            match n {
                1 => "Queued #1",
                2 => "Queued #2",
                3 => "Queued #3",
                _ => "Queued",
            },
            palette::UPDATE_AMBER_BG,
            palette::UPDATE_AMBER,
        ),
        (InstallState::Playable, None) => ("▶   Play", gp.accent, gp.accent_ink),
        (InstallState::UpdateRequired { .. }, None) => ("▲   Update", palette::UPDATE_AMBER, rgb_dark()),
        (InstallState::Uninstalled { .. }, None) => ("↓   Install", gp.accent, gp.accent_ink),
    };

    let title_block = if let Some(logo) = &game.logo {
        col()
            .gap(8.0)
            .child(
                el().w(310.0)
                    .h(112.0)
                    .pixels_fit(logo, SurfaceFit::Fit),
            )
    } else {
        col()
            .gap(6.0)
            .child(
                text(game.title)
                    .font(typo::HERO_DISPLAY)
                    .color(palette::TEXT)
                    .truncate(),
            )
    };

    let engine_tag = match game.engine_mode {
        EngineMode::ShimZeroMb => "0 MB Shim",
        EngineMode::OfficialHeadless { reason } => reason,
    };

    let hero_stage = el()
        .key(hero_id.as_str())
        .matched(hero_id.as_str())
        .w_full()
        .h(370.0)
        .on_double_press(move |s: &mut AppState| s.open_tier2(idx))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&game.banner, SurfaceFit::Fill),
        )
        // Smooth atmospheric gradient melting into `gp.bg_deep` at the bottom edge
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .linear_gradient(
                    180.0,
                    [
                        (0.0, rgba(0, 0, 0, 18)),
                        (0.45, gp.bg_deep.alpha(0.32)),
                        (0.82, gp.bg_deep.alpha(0.86)),
                        (1.0, gp.bg_deep),
                    ],
                ),
        )
        // Floating top-right metadata tags on the artwork
        .child(
            row()
                .pin(None, Some(18.0), Some(24.0), None)
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .px(10.0)
                        .py(4.0)
                        .radius(999.0)
                        .fill(gp.glass_strong)
                        .backdrop_blur(12.0)
                        .gap(6.0)
                        .center_y()
                        .child(el().size(6.0, 6.0).radius(3.0).fill(palette::PLAYABLE_GREEN))
                        .child(
                            text(format!("{} In-Game", format_players(game.live_players)))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT),
                        ),
                )
                .child(
                    row()
                        .px(10.0)
                        .py(4.0)
                        .radius(999.0)
                        .fill(gp.glass_strong)
                        .backdrop_blur(12.0)
                        .child(
                            text(format!("AppID {}", game.appid))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                ),
        )
        // Bottom horizon: Official Logo / Title + Metadata + Action Ribbon
        .child(
            col()
                .pin(Some(28.0), None, Some(28.0), Some(14.0))
                .gap(14.0)
                .child(
                    title_block.child(
                        row()
                            .gap(10.0)
                            .center_y()
                            .child(
                                text(format!("{}  ·  {}", game.developer, game.release_year))
                                    .font(typo::ROW_TITLE_ACTIVE)
                                    .color(palette::TEXT_SECONDARY),
                            )
                            .child(text("·").font(typo::ROW_TITLE).color(palette::TEXT_MUTED))
                            .child(
                                text(engine_tag)
                                    .font(typo::MONO_SM)
                                    .color(gp.accent),
                            )
                            .child(text("·").font(typo::ROW_TITLE).color(palette::TEXT_MUTED))
                            .child(
                                text(game.runtime.clone())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    ),
                )
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            row()
                                .gap(10.0)
                                .center_y()
                                .child(
                                    row()
                                        .key("tier1-primary-cta")
                                        .h(42.0)
                                        .px(24.0)
                                        .center()
                                        .radius(9.0)
                                        .fill(cta_bg)
                                        .hover(cta_bg.alpha(0.88))
                                        .press(palette::PRESS_WHITE)
                                        .on_press(move |s: &mut AppState| {
                                            if s.queue_position(s.games[idx].appid) == Some(0) {
                                                s.toggle_pause_downloads();
                                            } else if matches!(
                                                s.games[idx].install_state,
                                                InstallState::Playable
                                            ) {
                                                s.launch_game(idx, false);
                                            } else {
                                                s.enqueue_download(idx);
                                            }
                                        })
                                        .child(text(cta_label).font(typo::CTA_LARGE).color(cta_fg)),
                                )
                                .child(
                                    row()
                                        .key("tier1-expand-btn")
                                        .h(42.0)
                                        .px(16.0)
                                        .gap(8.0)
                                        .center_y()
                                        .radius(9.0)
                                        .fill(gp.glass_strong)
                                        .border(1.0, palette::HAIRLINE)
                                        .hover(gp.accent_soft)
                                        .on_press(move |s: &mut AppState| s.open_tier2(idx))
                                        .child(text("⚙  Configure").font(typo::BUTTON).color(palette::TEXT))
                                        .child(text("↗").font(typo::MONO_SM).color(gp.accent)),
                                ),
                        )
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(
                                    text(if game.installed_mods_count() > 0 {
                                        format!("{} Mods Active", game.installed_mods_count())
                                    } else {
                                        "Vanilla".to_string()
                                    })
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                ),
        );

    // Lower Open Editorial Deck (NO boxes inside boxes!)
    let has_opts = !game.launch_options.trim().is_empty();
    let cmd_block = col()
        .w_full()
        .gap(6.0)
        .child(
            text("ACTIVE START COMMANDS")
                .font(typo::LABEL)
                .color(gp.accent),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    el().w(2.5)
                        .h(22.0)
                        .radius(2.0)
                        .fill(if has_opts { gp.accent } else { palette::HAIRLINE }),
                )
                .child(
                    text(if has_opts {
                        format!("$ {}", game.launch_options)
                    } else {
                        "Standard launch — no custom arguments set".to_string()
                    })
                    .font(typo::MONO)
                    .color(if has_opts {
                        palette::TEXT
                    } else {
                        palette::TEXT_MUTED
                    })
                    .wrap(),
                ),
        );

    let recent_ach = if game.achievements.is_empty() {
        "No Steam achievements registered for this title".to_string()
    } else {
        let names: Vec<&str> = game
            .achievements
            .iter()
            .filter(|a| a.unlocked)
            .take(2)
            .map(|a| a.title)
            .collect();
        if names.is_empty() {
            format!("0 / {} unlocked — next: {}", game.achievements.len(), game.achievements[0].title)
        } else {
            format!("Unlocked: {}", names.join("  ·  "))
        }
    };

    let narrative_col = col()
        .grow(1.1)
        .min_w(0.0)
        .gap(16.0)
        .child(
            col()
                .gap(6.0)
                .child(text("SYNOPSIS").font(typo::LABEL).color(palette::TEXT_MUTED))
                .child(
                    text(game.description)
                        .font(typo::BODY)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(cmd_block)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .gap(4.0)
                .child(text("RECENT MILESTONES").font(typo::LABEL).color(palette::TEXT_MUTED))
                .child(
                    text(recent_ach)
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY)
                        .truncate(),
                ),
        );

    // Open Telemetry Grid (Right side of lower deck)
    let status_val = match (game.install_state, queue_pos) {
        (_, Some(0)) => "Downloading".to_string(),
        (_, Some(n)) => format!("Queued #{n}"),
        (InstallState::Playable, None) => "Ready to Play".to_string(),
        (InstallState::UpdateRequired { update_mb }, None) => {
            format!("Update ({:.1} GB)", update_mb as f32 / 1024.0)
        }
        (InstallState::Uninstalled { install_mb }, None) => {
            format!("Uninstalled ({:.0} GB)", install_mb as f32 / 1024.0)
        }
    };
    let status_col = match (game.install_state, queue_pos) {
        (_, Some(_)) => gp.accent,
        (InstallState::Playable, None) => palette::PLAYABLE_GREEN,
        (InstallState::UpdateRequired { .. }, None) => palette::UPDATE_AMBER,
        (InstallState::Uninstalled { .. }, None) => palette::TEXT_MUTED,
    };

    let (cloud_str, cloud_col) = if s.offline_mode {
        ("Offline", palette::UPDATE_AMBER)
    } else {
        match game.cloud_status {
            CloudStatus::Synced => ("Synced", palette::PLAYABLE_GREEN),
            CloudStatus::LocalOnly => ("Local Only", palette::TEXT_SECONDARY),
            CloudStatus::Failed { reason } => (reason, palette::DANGER_RED),
        }
    };

    let hltb_str = game
        .hltb_hours
        .map(|h| format!("~{h:.0} hrs"))
        .unwrap_or_else(|| "Multiplayer".to_string());
    let ach_str = if game.achievements.is_empty() {
        "—".to_string()
    } else {
        format!("{} / {}", game.unlocked_count(), game.achievements.len())
    };
    let size_str = if game.is_installed() {
        format!("{:.1} GB", game.storage_gb)
    } else {
        "—".to_string()
    };

    let telemetry_col = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(16.0)
        .child(
            row()
                .w_full()
                .gap(18.0)
                .child(open_stat("TIME PLAYED", format!("{:.1} hrs", game.hours_played), palette::TEXT))
                .child(open_stat("LAST PLAYED", game.last_played.to_string(), palette::TEXT))
                .child(open_stat("STORAGE", size_str, palette::TEXT)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(18.0)
                .child(open_stat("STATUS", status_val, status_col))
                .child(open_stat("STEAM CLOUD", cloud_str.to_string(), cloud_col))
                .child(open_stat("MAIN STORY", hltb_str, gp.accent)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(18.0)
                .child(open_stat("ACHIEVEMENTS", ach_str, palette::TEXT))
                .child(open_stat(
                    "PLATFORM",
                    if game.is_native_linux {
                        "Linux ELF".to_string()
                    } else {
                        "Proton".to_string()
                    },
                    palette::TEXT_SECONDARY,
                ))
                .child(open_stat("APP ID", game.appid.to_string(), palette::TEXT_SECONDARY)),
        );

    let lower_deck = row()
        .key("tier1-lower-deck")
        .w_full()
        .grow(1.0)
        .px(28.0)
        .py(20.0)
        .gap(28.0)
        .child(narrative_col)
        .child(el().w(1.0).h_full().fill(palette::HAIRLINE_SOFT))
        .child(telemetry_col);

    col()
        .key("right-pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .transition(Transition::scale(0.99))
        .child(hero_stage)
        .child(el().w_full().h(1.0).fill(gp.accent.alpha(0.28)))
        .child(lower_deck)
}

fn open_stat(label: &'static str, value: String, value_color: Color) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(text(label).font(typo::LABEL).color(palette::TEXT_MUTED))
        .child(text(value).font(typo::STAT_MED).color(value_color).truncate())
}

const fn rgb_dark() -> Color {
    rgba(10, 12, 16, 255)
}
