use crate::model::{AppState, EngineMode, FilterMode, GameEntry, InstallState, format_players};
use crate::theme::{palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{Color, El, ScrollSpec, SurfaceFit, Transition, col, el, row, spacer, text, text_input};

pub fn view(s: &AppState) -> El {
    let mut outer = col()
        .key("tier1-root")
        .w_full()
        .h_full()
        .padding(18.0)
        .gap(14.0)
        .fill(palette::BG);

    if let Some(strip) = top_strip(s) {
        outer = outer.child(strip);
    }

    let body = row()
        .key("tier1-split")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(18.0)
        .child(left_library_pane(s))
        .child(
            el().key("tier1-divider")
                .w(1.0)
                .h_full()
                .fill(palette::DIVIDER),
        )
        .child(right_inspector_pane(s));

    outer.child(body)
}

fn left_library_pane(s: &AppState) -> El {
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
                .child(el().size(8.0, 8.0).radius(4.0).fill(palette::HERO_BLUE))
                .child(text("STEAM RUST").font(typo::LABEL).color(palette::TEXT)),
        )
        .child(
            row()
                .key("offline-pill")
                .px(8.0)
                .py(3.0)
                .radius(6.0)
                .fill(if s.offline_mode {
                    palette::UPDATE_AMBER_BG
                } else {
                    palette::STATUS_GREEN_BG
                })
                .hover(palette::SURFACE_HOVER)
                .on_press(|s: &mut AppState| {
                    s.offline_mode = !s.offline_mode;
                    let m = if s.offline_mode { "Offline mode enabled" } else { "Online mode active" };
                    s.toast(m.into());
                })
                .child(
                    text(if s.offline_mode { "OFFLINE" } else { "ONLINE" })
                        .font(typo::BADGE)
                        .color(if s.offline_mode {
                            palette::OFFLINE_AMBER
                        } else {
                            palette::STATUS_GREEN
                        }),
                ),
        );

    let search_bar = row()
        .key("search-box")
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(palette::SURFACE)
        .border(1.0, palette::BORDER)
        .child(text("⌕").font(typo::BODY).color(palette::TEXT_MUTED))
        .child(
            text_input(&s.search, typo::BODY)
                .key("library-search")
                .single_line()
                .grow(1.0)
                .color(palette::TEXT)
                .placeholder("Filter library...", palette::TEXT_MUTED)
                .on_edit(|s: &mut AppState| &mut s.search),
        );

    let filter_pill = |label: &'static str, mode: FilterMode| {
        let active = s.filter == mode;
        row()
            .key(format!("filter-{label}"))
            .px(10.0)
            .py(4.0)
            .radius(6.0)
            .fill(if active { palette::SURFACE_ACTIVE } else { Color::TRANSPARENT })
            .border(
                1.0,
                if active {
                    palette::HERO_BLUE.alpha(0.55)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover(palette::SURFACE_HOVER)
            .on_press(move |s: &mut AppState| s.filter = mode)
            .child(
                text(label)
                    .font(typo::BADGE)
                    .color(if active { palette::HERO_BLUE } else { palette::TEXT_SECONDARY }),
            )
    };

    let controls = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(4.0)
                .child(filter_pill("ALL", FilterMode::All))
                .child(filter_pill("INSTALLED", FilterMode::Installed)),
        )
        .child(
            text(format!("{} titles", filtered.len()))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );

    let mut list = col().key("game-list").w_full().gap(3.0);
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
            .h(38.0)
            .px(12.0)
            .gap(10.0)
            .center_y()
            .radius(8.0)
            .fill(if is_selected {
                palette::SURFACE_ACTIVE
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if is_selected {
                    palette::HERO_BLUE.alpha(0.45)
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover(if is_selected {
                palette::SURFACE_ACTIVE
            } else {
                palette::SURFACE_HOVER
            })
            .press(palette::SURFACE_PRESS)
            .on_press(move |s: &mut AppState| s.select_game(idx))
            .on_double_press(move |s: &mut AppState| s.open_tier2(idx))
            .child(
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

        if let Some(glyph) = row_status_indicator(game, queue_pos) {
            item = item.child(glyph);
        }

        list = list.child(item);
    }

    let legend = row()
        .w_full()
        .pt(6.0)
        .gap(12.0)
        .center_y()
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(text("●").font(typo::MONO_SM).color(palette::STATUS_GREEN))
                .child(text("Playable").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
        )
        .child(
            row()
                .gap(5.0)
                .center_y()
                .child(text("▲").font(typo::MONO_SM).color(palette::UPDATE_AMBER))
                .child(text("Update").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
        )
        .child(spacer())
        .child(
            text("2× click / ↩ Tier 2")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );

    col()
        .key("left-pane")
        .w(340.0)
        .h_full()
        .gap(10.0)
        .child(header)
        .child(search_bar)
        .child(controls)
        .child(
            list.scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .min_h(0.0),
        )
        .child(legend)
}

/// Right-aligned status glyph matching John's spec:
/// - In queue at pos 0  -> "current"
/// - In queue at pos n  -> "1", "2", "3"...
/// - Playable           -> ● circle
/// - Update required    -> ▲ triangle
/// - Uninstalled        -> none (title is dimmed)
fn row_status_indicator(game: &GameEntry, queue_pos: Option<usize>) -> Option<El> {
    if let Some(pos) = queue_pos {
        if pos == 0 {
            return Some(
                row()
                    .key(format!("q-cur-{}", game.appid))
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(palette::DOWNLOAD_CYAN_BG)
                    .border(1.0, palette::DOWNLOAD_CYAN.alpha(0.55))
                    .child(text("current").font(typo::BADGE).color(palette::DOWNLOAD_CYAN)),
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
                .font(typo::MONO)
                .color(palette::STATUS_GREEN),
        ),
        InstallState::UpdateRequired { .. } => Some(
            text("▲")
                .font(typo::MONO)
                .color(palette::UPDATE_AMBER),
        ),
        InstallState::Uninstalled { .. } => None,
    }
}

fn right_inspector_pane(s: &AppState) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let hero_id = format!("hero-{}", game.appid);
    let queue_pos = s.queue_position(game.appid);

    // 1. BLUE REGION: Wide Hero Banner (shared-element `matched` with Tier 2 background!)
    let (cta_label, cta_bg, cta_fg) = match (game.install_state, queue_pos) {
        (_, Some(0)) => ("Downloading…", palette::DOWNLOAD_CYAN_BG, palette::DOWNLOAD_CYAN),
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
        (InstallState::Playable, None) => ("▶  Play", palette::STATUS_GREEN, palette::BG),
        (InstallState::UpdateRequired { .. }, None) => ("▲  Update", palette::UPDATE_AMBER, palette::BG),
        (InstallState::Uninstalled { .. }, None) => ("↓  Install", palette::HERO_BLUE, palette::BG),
    };

    let banner = el()
        .key(hero_id.as_str())
        .matched(hero_id.as_str())
        .w_full()
        .h(215.0)
        .radius(14.0)
        .clip_rounded(14.0)
        .border(1.0, palette::HERO_BLUE.alpha(0.35))
        .on_double_press(move |s: &mut AppState| s.open_tier2(idx))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&game.banner, SurfaceFit::Fill),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .gradient(rgba(8, 12, 18, 28), rgba(8, 12, 18, 224)),
        )
        .child(
            row()
                .pin(Some(20.0), None, Some(20.0), Some(18.0))
                .center_y()
                .justify_between()
                .gap(12.0)
                .child(
                    col()
                        .gap(4.0)
                        .child(
                            text(game.title)
                                .font(typo::HERO_TITLE)
                                .color(palette::TEXT)
                                .truncate(),
                        )
                        .child(
                            text("Double-click or press Enter to open Tier 2 controls")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            row()
                                .key("tier1-primary-cta")
                                .px(16.0)
                                .py(9.0)
                                .radius(8.0)
                                .fill(cta_bg)
                                .hover(cta_bg.alpha(0.88))
                                .press(palette::SURFACE_PRESS)
                                .on_press(move |s: &mut AppState| {
                                    if matches!(s.games[idx].install_state, InstallState::Playable) {
                                        s.launch_game(idx, false);
                                    } else {
                                        s.enqueue_download(idx);
                                    }
                                })
                                .child(text(cta_label).font(typo::BUTTON).color(cta_fg)),
                        )
                        .child(
                            row()
                                .key("tier1-open-tier2")
                                .px(12.0)
                                .py(9.0)
                                .radius(8.0)
                                .fill(palette::SURFACE_GLASS)
                                .border(1.0, palette::BORDER_STRONG)
                                .hover(palette::SURFACE_HOVER)
                                .on_press(move |s: &mut AppState| s.open_tier2(idx))
                                .child(text("Tier 2 ▸").font(typo::BUTTON).color(palette::TEXT)),
                        ),
                ),
        );

    // 2. GREEN BAND: Status, Storage, Last Played, Hours Played, Steam Cloud
    let status_text = match (game.install_state, queue_pos) {
        (_, Some(0)) => "Downloading (current)".to_string(),
        (_, Some(n)) => format!("Queued (#{n})"),
        (InstallState::Playable, None) => "Playable".to_string(),
        (InstallState::UpdateRequired { update_mb }, None) => {
            format!("Update Required ({:.1} GB)", update_mb as f32 / 1024.0)
        }
        (InstallState::Uninstalled { install_mb }, None) => {
            format!("Uninstalled ({:.1} GB)", install_mb as f32 / 1024.0)
        }
    };
    let storage_text = if game.is_installed() {
        format!("{:.1} GB", game.storage_gb)
    } else {
        "—".to_string()
    };

    let green_band = col()
        .key("tier1-green-status")
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(palette::SURFACE)
        .border(1.0, palette::STATUS_GREEN.alpha(0.28))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(metric_cell("STATUS", status_text, palette::STATUS_GREEN))
                .child(metric_cell("STORAGE", storage_text, palette::TEXT))
                .child(metric_cell(
                    "STEAM CLOUD",
                    if s.offline_mode { "Offline" } else { game.cloud_status.label() }.to_string(),
                    palette::STATUS_GREEN,
                )),
        )
        .child(el().w_full().h(1.0).fill(palette::BORDER))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(metric_cell("LAST PLAYED", game.last_played.to_string(), palette::TEXT))
                .child(metric_cell(
                    "PLAYTIME",
                    format!("{:.1} hrs", game.hours_played),
                    palette::TEXT,
                ))
                .child(metric_cell(
                    "SHIM ELIGIBILITY",
                    match game.engine_mode {
                        EngineMode::ShimZeroMb => "0 MB Shim".to_string(),
                        EngineMode::OfficialHeadless { .. } => "Official Headless".to_string(),
                    },
                    palette::TEXT,
                )),
        );

    // 3. YELLOW BAND: 2×2 Technical Grid (AppID, Runtime, Launch Engine, DRM / AC)
    let (engine_detail, ac_detail) = match game.engine_mode {
        EngineMode::ShimZeroMb => ("Goldberg 0 MB Shim", "None — Shim Safe"),
        EngineMode::OfficialHeadless { reason } => ("Minimal Headless Steam", reason),
    };
    let yellow_band = col()
        .key("tier1-yellow-tech")
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(palette::SURFACE)
        .border(1.0, palette::TECH_YELLOW.alpha(0.28))
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(metric_cell("APP ID", game.appid.to_string(), palette::TECH_YELLOW))
                .child(metric_cell("RUNTIME", game.runtime.clone(), palette::TEXT)),
        )
        .child(
            row()
                .w_full()
                .gap(16.0)
                .child(metric_cell("ENGINE", engine_detail.to_string(), palette::TEXT))
                .child(metric_cell("DRM / ANTI-CHEAT", ac_detail.to_string(), palette::TEXT_SECONDARY)),
        );

    // 4. ORANGE BAND: Active Start Commands (collapses neatly when empty)
    let has_opts = !game.launch_options.trim().is_empty();
    let orange_band = col()
        .key("tier1-orange-cmd")
        .w_full()
        .px(16.0)
        .py(11.0)
        .gap(5.0)
        .radius(10.0)
        .fill(palette::SURFACE)
        .border(
            1.0,
            if has_opts {
                palette::CMD_ORANGE.alpha(0.32)
            } else {
                palette::BORDER
            },
        )
        .child(
            text("ACTIVE START COMMANDS")
                .font(typo::LABEL)
                .color(if has_opts {
                    palette::CMD_ORANGE
                } else {
                    palette::TEXT_MUTED
                }),
        )
        .child(
            text(if has_opts {
                game.launch_options.clone()
            } else {
                "Default launch — no custom arguments configured".to_string()
            })
            .font(typo::MONO)
            .color(if has_opts {
                palette::TEXT
            } else {
                palette::TEXT_MUTED
            })
            .wrap(),
        );

    // 5. DARK RED BAND: Description + Telemetry (Live Players, HLTB, Achievements)
    let hltb_str = game
        .hltb_hours
        .map(|h| format!("~{h:.0}h to finish"))
        .unwrap_or_else(|| "Endless / MP".to_string());
    let ach_str = format!("{} / {} achievements", game.unlocked_count(), game.achievements.len());

    let red_band = col()
        .key("tier1-red-telemetry")
        .w_full()
        .px(16.0)
        .py(12.0)
        .gap(10.0)
        .radius(10.0)
        .fill(palette::SURFACE)
        .border(1.0, palette::TELEM_ROSE.alpha(0.28))
        .child(
            text(game.description)
                .font(typo::BODY)
                .color(palette::TEXT_SECONDARY)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .flex_wrap()
                .child(telemetry_pill(
                    format!("● {} playing", format_players(game.live_players)),
                    palette::STATUS_GREEN,
                ))
                .child(telemetry_pill(format!("⏱ {hltb_str}"), palette::TELEM_ROSE))
                .child(telemetry_pill(format!("★ {ach_str}"), palette::TECH_YELLOW)),
        );

    col()
        .key("right-pane")
        .grow(1.0)
        .h_full()
        .gap(12.0)
        .transition(Transition::scale(0.985))
        .child(banner)
        .child(green_band)
        .child(yellow_band)
        .child(orange_band)
        .child(red_band)
        .scroll(ScrollSpec { stick_bottom: false })
        .min_h(0.0)
}

fn metric_cell(label: &'static str, value: String, value_color: Color) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(3.0)
        .child(text(label).font(typo::LABEL).color(palette::TEXT_MUTED))
        .child(text(value).font(typo::VALUE).color(value_color).truncate())
}

fn telemetry_pill(label: String, accent: Color) -> El {
    row()
        .px(10.0)
        .py(4.0)
        .radius(999.0)
        .fill(palette::BG.alpha(0.75))
        .border(1.0, accent.alpha(0.32))
        .child(text(label).font(typo::MONO_SM).color(accent))
}
