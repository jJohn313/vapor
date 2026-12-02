use crate::icons::{self, svg};
use crate::model::{
    AppState, CloudStatus, EngineMode, FilterMode, GameEntry, InstallState, format_players,
};
use crate::theme::{GamePalette, palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{
    Color, El, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, col, el, row, spacer, text,
    text_input,
};

pub fn view(s: &AppState) -> El {
    let gp = s.selected_game().palette;

    let mut outer = col()
        .key("tier1-root")
        .w_full()
        .h_full()
        .transition(
            Transition::opacity()
                .springs(SpringPair::with_exit_ratio(Spring::from_motion(0.22, 0.0), 0.85)),
        );

    if let Some(strip) = top_strip(s) {
        outer = outer.child(el().w_full().px(18.0).pt(14.0).pb(4.0).child(strip));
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
    let extra_alts = s.accounts.len().saturating_sub(1);
    let acc_label = s
        .active_account()
        .map(|a| {
            let name = a.persona_name.trim();
            let short = if name.chars().count() > 10 {
                format!("{}…", name.chars().take(9).collect::<String>())
            } else {
                name.to_string()
            };
            if extra_alts > 0 {
                format!("{short} +{extra_alts}")
            } else {
                short
            }
        })
        .unwrap_or_else(|| "Sign In".to_string());

    let header = row()
        .key("library-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(7.0)
                .center_y()
                .child(text("LIBRARY").font(typo::LABEL).color(palette::TEXT))
                .child(svg(&icons::SLASH, 10.0, palette::HAIRLINE))
                .child(
                    row()
                        .key("nav-open-store")
                        .px(6.0)
                        .py(2.0)
                        .radius(4.0)
                        .hover(gp.accent_soft)
                        .on_press(|s: &mut AppState| s.open_store())
                        .child(text("STORE").font(typo::LABEL).color(palette::TEXT_MUTED)),
                ),
        )
        .child(
            row()
                .gap(6.0)
                .center_y()
                .child(
                    row()
                        .key("account-pill")
                        .px(8.0)
                        .py(3.0)
                        .gap(5.0)
                        .center_y()
                        .radius(999.0)
                        .fill(gp.glass_strong)
                        .border(1.0, gp.accent_border)
                        .hover(gp.accent_soft)
                        .on_press(|s: &mut AppState| s.account_modal_open = true)
                        .child(svg(&icons::USER, 11.0, gp.primary))
                        .child(text(acc_label).font(typo::MONO_SM).color(palette::TEXT)),
                )
                .child(
                    row()
                        .key("offline-pill")
                        .px(7.0)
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
                            text(if s.offline_mode { "OFF" } else { "ON" })
                                .font(typo::BADGE)
                                .color(if s.offline_mode {
                                    palette::UPDATE_AMBER
                                } else {
                                    palette::PLAYABLE_GREEN
                                }),
                        ),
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
        .child(svg(&icons::SEARCH, 12.0, palette::TEXT_MUTED))
        .child(
            text_input(&s.search, typo::BODY)
                .key("library-search")
                .single_line()
                .grow(1.0)
                .color(palette::TEXT)
                .placeholder("Search library…", palette::TEXT_MUTED)
                .on_edit(|s: &mut AppState| &mut s.search),
        )
        .child(
            row()
                .key("refresh-library-btn")
                .px(5.0)
                .py(3.0)
                .radius(5.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.refresh_library())
                .child(svg(&icons::REFRESH, 11.0, palette::TEXT_MUTED)),
        );

    let filter_tab = |label: &'static str, mode: FilterMode| {
        let active = s.filter == mode;
        row()
            .key(format!("filter-{label}"))
            .px(7.0)
            .py(3.0)
            .radius(6.0)
            .fill(if active { gp.accent_soft } else { Color::TRANSPARENT })
            .hover(palette::HOVER_WHITE)
            .on_press(move |s: &mut AppState| s.filter = mode)
            .child(
                text(label)
                    .font(typo::BADGE)
                    .color(if active { gp.primary } else { palette::TEXT_MUTED }),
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
                .child(filter_tab("INSTALLED", FilterMode::Installed))
                .child(filter_tab("UNPLAYED", FilterMode::Unplayed)),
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
            .h(38.0)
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
            .on_double_press(move |s: &mut AppState| s.open_tier2(idx))
            .child(
                el().w(2.5)
                    .h(if is_selected { 16.0 } else { 0.0 })
                    .radius(2.0)
                    .fill(gp.primary)
                    .motion(Spring::new(0.35, 0.2)),
            )
            .child(
                text(game.title.clone())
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
        .gap(8.0)
        .center_y()
        .child(svg(&icons::DOT, 9.0, palette::PLAYABLE_GREEN))
        .child(text("Ready").font(typo::MONO_SM).color(palette::TEXT_MUTED))
        .child(svg(&icons::UPDATE, 9.0, palette::UPDATE_AMBER))
        .child(text("Update").font(typo::MONO_SM).color(palette::TEXT_MUTED))
        .child(spacer())
        .child(
            row()
                .key("btn-add-non-steam")
                .px(8.0)
                .py(4.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(gp.accent_soft)
                .border(1.0, gp.accent_border)
                .hover(gp.primary.alpha(0.28))
                .on_press(|s: &mut AppState| s.open_add_game_modal())
                .child(svg(&icons::PLUS, 10.0, gp.primary))
                .child(
                    text("Add")
                        .font(typo::MONO_SM)
                        .color(gp.primary),
                ),
        )
        .child(
            row()
                .key("btn-storage-hygiene")
                .px(8.0)
                .py(4.0)
                .gap(5.0)
                .center_y()
                .radius(6.0)
                .fill(rgba(255, 255, 255, 10))
                .border(1.0, palette::HAIRLINE_SOFT)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.open_storage_hygiene())
                .child(svg(&icons::TRASH, 10.0, palette::TEXT_SECONDARY))
                .child(
                    text("Clean")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        );

    col()
        .key("left-pane")
        .w(348.0)
        .h_full()
        .px(16.0)
        .py(16.0)
        .gap(10.0)
        .fill(gp.bg_deep.alpha(0.28))
        .backdrop_blur(14.0)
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
                    .child(text("current").font(typo::BADGE).color(gp.primary)),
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
        InstallState::Playable => Some(svg(&icons::DOT, 10.0, palette::PLAYABLE_GREEN)),
        InstallState::UpdateRequired { .. } => {
            Some(svg(&icons::UPDATE, 10.0, palette::UPDATE_AMBER))
        }
        InstallState::Uninstalled { .. } => None,
    }
}

fn right_hero_stage(s: &AppState, gp: GamePalette) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let hero_id = format!("hero-{}", game.appid);
    let queue_pos = s.queue_position(game.appid);

    let (cta_icon, cta_label, cta_bg, cta_fg) = match (game.install_state, queue_pos) {
        (_, Some(0)) => (
            if s.downloads_paused {
                &icons::PLAY
            } else {
                &icons::PAUSE
            },
            if s.downloads_paused {
                "Resume Download"
            } else {
                "Downloading (current)"
            },
            gp.glass_strong,
            gp.primary,
        ),
        (_, Some(n)) => (
            &icons::DOWNLOAD,
            match n {
                1 => "Queued #1",
                2 => "Queued #2",
                3 => "Queued #3",
                _ => "Queued",
            },
            palette::UPDATE_AMBER_BG,
            palette::UPDATE_AMBER,
        ),
        (InstallState::Playable, None) => (&icons::PLAY, "Play", gp.primary, gp.accent_ink),
        (InstallState::UpdateRequired { .. }, None) => {
            (&icons::UPDATE, "Update", palette::UPDATE_AMBER, rgb_dark())
        }
        (InstallState::Uninstalled { .. }, None) => {
            (&icons::DOWNLOAD, "Install", gp.primary, gp.accent_ink)
        }
    };

    let title_block = if s.active_logo_visible {
        col()
            .gap(8.0)
            .child(el().w(310.0).h(112.0).pixels_fit(&s.active_logo, SurfaceFit::Fit))
    } else {
        col().gap(6.0).child(
            text(game.title.clone())
                .font(typo::HERO_DISPLAY)
                .color(palette::TEXT)
                .truncate(),
        )
    };

    let engine_tag = match &game.engine_mode {
        EngineMode::ShimZeroMb => "0 MB Shim".to_string(),
        EngineMode::AntiCheatOptionalOffline { reason } => format!("0 MB Shim (SP) · {reason}"),
        EngineMode::SteamStubRequired { reason } => (*reason).to_string(),
    };

    let hero_stage = el()
        .key(hero_id.as_str())
        .w_full()
        .h(370.0)
        .on_double_press(move |s: &mut AppState| s.open_tier2(idx))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&s.active_banner, SurfaceFit::Fill),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .linear_gradient(
                    180.0,
                    [
                        (0.0, rgba(0, 0, 0, 18)),
                        (0.45, gp.bg_deep.alpha(0.32)),
                        (0.82, gp.bg_deep.alpha(0.82)),
                        (1.0, gp.bg_deep.alpha(0.94)),
                    ],
                ),
        )
        .child({
            let mut pills = row()
                .pin(None, Some(18.0), Some(24.0), None)
                .gap(8.0)
                .center_y();
            if game.is_non_steam {
                pills = pills
                    .child(
                        row()
                            .key("hero-non-steam-pill")
                            .px(10.0)
                            .py(4.0)
                            .radius(999.0)
                            .fill(gp.accent_soft)
                            .border(1.0, gp.accent_border)
                            .backdrop_blur(12.0)
                            .gap(6.0)
                            .center_y()
                            .child(svg(&icons::SPARKLE, 10.0, gp.primary))
                            .child(
                                text(if game.from_steam_shortcuts {
                                    "Steam Shortcut"
                                } else {
                                    "Non-Steam"
                                })
                                .font(typo::MONO_SM)
                                .color(gp.primary),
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
                                text(game.runtime.clone())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    );
                pills
            } else {
                if game.is_alt_owned {
                    if let Some(owner) = &game.owner_persona {
                        pills = pills.child(
                            row()
                                .key("hero-alt-owner-pill")
                                .px(10.0)
                                .py(4.0)
                                .radius(999.0)
                                .fill(gp.accent_soft)
                                .border(1.0, gp.accent_border)
                                .backdrop_blur(12.0)
                                .gap(6.0)
                                .center_y()
                                .hover(gp.primary.alpha(0.3))
                                .on_press(|s: &mut AppState| s.account_modal_open = true)
                                .child(svg(&icons::USER, 10.0, gp.primary))
                                .child(
                                    text(format!("Account: {owner}"))
                                        .font(typo::MONO_SM)
                                        .color(gp.primary),
                                ),
                        );
                    }
                }
                pills
                    .child(
                        row()
                            .px(10.0)
                            .py(4.0)
                            .radius(999.0)
                            .fill(gp.glass_strong)
                            .backdrop_blur(12.0)
                            .gap(6.0)
                            .center_y()
                            .child(svg(&icons::DOT, 8.0, palette::PLAYABLE_GREEN))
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
                    )
            }
        })
        .child(
            col()
                .pin(Some(28.0), None, Some(28.0), Some(14.0))
                .gap(14.0)
                .child(
                    title_block.child({
                        let mut meta_row = row().gap(10.0).center_y();
                        let dev_yr = match (&game.developer, game.release_year) {
                            (Some(d), Some(y)) => Some(format!("{d}  ·  {y}")),
                            (Some(d), None) => Some(d.clone()),
                            (None, Some(y)) => Some(y.to_string()),
                            (None, None) => None,
                        };
                        if let Some(dy) = dev_yr {
                            meta_row = meta_row
                                .child(
                                    text(dy)
                                        .font(typo::ROW_TITLE_ACTIVE)
                                        .color(palette::TEXT_SECONDARY),
                                )
                                .child(text("·").font(typo::ROW_TITLE).color(palette::TEXT_MUTED));
                        }
                        meta_row
                            .child(text(engine_tag).font(typo::MONO_SM).color(gp.primary))
                            .child(text("·").font(typo::ROW_TITLE).color(palette::TEXT_MUTED))
                            .child(
                                text(game.runtime.clone())
                                    .font(typo::MONO_SM)
                                    .color(gp.secondary),
                            )
                    }),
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
                                        .gap(9.0)
                                        .center_y()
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
                                        .child(svg(cta_icon, 13.0, cta_fg))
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
                                        .child(svg(&icons::SETTINGS, 13.0, gp.primary))
                                        .child(text("Configure").font(typo::BUTTON).color(palette::TEXT))
                                        .child(svg(&icons::EXTERNAL, 11.0, gp.secondary)),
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

    let has_opts = !game.launch_options.trim().is_empty();
    let cmd_block = col()
        .w_full()
        .gap(6.0)
        .child(
            text("ACTIVE START COMMANDS")
                .font(typo::LABEL)
                .color(gp.primary),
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
                        .fill(if has_opts { gp.secondary } else { palette::HAIRLINE }),
                )
                .clip_rounded(4.0)
                .child(
                    text(if has_opts {
                        format!(
                            "$ {}",
                            crate::launch_opts::format_launch_display_wrapped(&game.launch_options)
                        )
                    } else {
                        "Standard launch — no custom arguments set".to_string()
                    })
                    .font(typo::MONO)
                    .color(if has_opts {
                        palette::TEXT
                    } else {
                        palette::TEXT_MUTED
                    })
                    .grow(1.0)
                    .min_w(0.0)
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
            .map(|a| a.title.as_str())
            .collect();
        if names.is_empty() {
            format!(
                "0 / {} unlocked — next: {}",
                game.achievements.len(),
                game.achievements[0].title
            )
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
                    text(game.description.clone())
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
                .child(
                    text("RECENT MILESTONES")
                        .font(typo::LABEL)
                        .color(gp.tertiary),
                )
                .child(
                    text(recent_ach)
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY)
                        .truncate(),
                ),
        );

    let status_val = match (game.install_state, queue_pos) {
        (_, Some(0)) => "Downloading".to_string(),
        (_, Some(n)) => format!("Queued #{n}"),
        (InstallState::Playable, None) => "Ready to Play".to_string(),
        (InstallState::UpdateRequired { update_mb }, None) => {
            format!("Update ({:.1} GB)", update_mb as f32 / 1024.0)
        }
        (InstallState::Uninstalled { install_mb }, None) => {
            if install_mb > 0 {
                format!("Uninstalled ({:.0} GB)", install_mb as f32 / 1024.0)
            } else {
                "Uninstalled".to_string()
            }
        }
    };
    let status_col = match (game.install_state, queue_pos) {
        (_, Some(_)) => gp.primary,
        (InstallState::Playable, None) => palette::PLAYABLE_GREEN,
        (InstallState::UpdateRequired { .. }, None) => palette::UPDATE_AMBER,
        (InstallState::Uninstalled { .. }, None) => palette::TEXT_MUTED,
    };

    let (cloud_str, cloud_col) = if s.offline_mode {
        ("Offline".to_string(), palette::UPDATE_AMBER)
    } else {
        match &game.cloud_status {
            CloudStatus::Synced => ("Synced".to_string(), palette::PLAYABLE_GREEN),
            CloudStatus::LocalOnly => ("Local Only".to_string(), palette::TEXT_SECONDARY),
            CloudStatus::Failed { reason } => {
                let short = if reason == "Pending Upload" {
                    "Unsynced".to_string()
                } else {
                    reason.clone()
                };
                (short, palette::DANGER_RED)
            }
        }
    };

    let hltb_str = game
        .hltb_hours
        .map(|h| format!("~{h:.0} hrs"))
        .unwrap_or_else(|| "—".to_string());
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
                .child(open_stat(
                    "TIME PLAYED",
                    format!("{:.1} hrs", game.hours_played),
                    palette::TEXT,
                ))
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
                .child(open_stat("MAIN STORY", hltb_str, gp.secondary)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(18.0)
                .child(open_stat("ACHIEVEMENTS", ach_str, gp.tertiary))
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

    let lower_inner = row()
        .w_full()
        .max_w(1480.0)
        .h_full()
        .gap(32.0)
        .child(narrative_col)
        .child(el().w(1.0).h_full().fill(palette::HAIRLINE_SOFT))
        .child(telemetry_col);

    let lower_deck = row()
        .key("tier1-lower-deck")
        .w_full()
        .grow(1.0)
        .px(28.0)
        .py(20.0)
        .justify_center()
        .fill(gp.bg_deep.alpha(0.32))
        .backdrop_blur(16.0)
        .child(lower_inner);

    col()
        .key("right-pane")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .transition(Transition::scale(0.99))
        .child(hero_stage)
        .child(
            el().w_full()
                .h(1.5)
                .linear_gradient(90.0, [(0.0, gp.primary), (0.5, gp.secondary), (1.0, gp.tertiary)]),
        )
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
