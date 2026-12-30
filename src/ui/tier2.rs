use crate::art::get_aurora_surface;
use crate::icons::{self, svg};
use crate::model::{
    Achievement, AppState, CloudStatus, DetailTab, EngineMode, InstallState, ModSort, RarityTier,
    WorkshopFilter, format_players,
};
use crate::theme::{GamePalette, palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{
    Color, El, ScrollPos, ScrollSpec, Spring, SpringPair, SurfaceFit, Transition, col, el, row,
    spacer, text, text_input,
};
use std::sync::atomic::Ordering;

pub fn view(s: &AppState) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let gp = game.palette;
    let hero_id = format!("hero-bg-{}", game.appid);

    let bg_springs = SpringPair::with_exit_ratio(Spring::from_motion(0.26, 0.0), 0.85);
    let fg_springs = SpringPair::with_exit_ratio(Spring::from_motion(0.28, 0.0), 0.80);

    // 1. Hero artwork backdrop — blooms gently in background paint order (never lifted over foreground UI)
    let hero_bg = el()
        .key(hero_id.as_str())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::scale(0.95).springs(bg_springs))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&s.active_banner, SurfaceFit::Fill)
                .blur(3.5)
                .opacity(0.68),
        );

    // 2. Flowing 3-color Matugen Aurora atmospheric tint layered over the hero art
    let aurora_tint = el()
        .key("tier2-aurora-tint")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::opacity().springs(bg_springs))
        .pixels_fit(get_aurora_surface(), SurfaceFit::Fill)
        .opacity(0.36);

    // 3. Translucent directional vignette keeping foreground typography crisp
    let scrim = el()
        .key("tier2-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .transition(Transition::opacity().springs(bg_springs))
        .linear_gradient(
            180.0,
            [
                (0.0, gp.bg_deep.alpha(0.16)),
                (0.38, gp.bg_deep.alpha(0.36)),
                (0.68, gp.bg_deep.alpha(0.62)),
                (1.0, gp.bg_deep.alpha(0.76)),
            ],
        );

    let nav_bar = row()
        .key("tier2-nav")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .key("tier2-back")
                .px(14.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(999.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::HAIRLINE)
                .backdrop_blur(14.0)
                .hover(gp.accent_soft)
                .on_press(|s: &mut AppState| s.back_to_tier1())
                .child(svg(&icons::ARROW_LEFT, 12.0, gp.primary))
                .child(text("Library").font(typo::BUTTON).color(palette::TEXT))
                .child(text("Esc").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
        )
        .child({
            let mut right_pills = row().gap(10.0).center_y();
            if game.is_non_steam {
                right_pills
                    .child(
                        row()
                            .key("tier2-non-steam-pill")
                            .px(12.0)
                            .py(6.0)
                            .radius(999.0)
                            .fill(gp.accent_soft)
                            .border(1.0, gp.accent_border)
                            .backdrop_blur(14.0)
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
                            .px(12.0)
                            .py(6.0)
                            .radius(999.0)
                            .fill(gp.glass_strong)
                            .backdrop_blur(14.0)
                            .child(
                                text(game.runtime.clone())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    )
            } else {
                if game.is_alt_owned {
                    if let Some(owner) = &game.owner_persona {
                        right_pills = right_pills.child(
                            row()
                                .key("tier2-owner-pill")
                                .px(12.0)
                                .py(6.0)
                                .radius(999.0)
                                .fill(gp.accent_soft)
                                .border(1.0, gp.accent_border)
                                .backdrop_blur(14.0)
                                .gap(6.0)
                                .center_y()
                                .hover(gp.primary.alpha(0.3))
                                .on_press(|s: &mut AppState| s.account_modal_open = true)
                                .child(svg(&icons::USER, 11.0, gp.primary))
                                .child(
                                    text(format!("Account: {owner}"))
                                        .font(typo::MONO_SM)
                                        .color(gp.primary),
                                ),
                        );
                    }
                }
                right_pills
                    .child(
                        row()
                            .px(12.0)
                            .py(6.0)
                            .radius(999.0)
                            .fill(gp.glass_strong)
                            .backdrop_blur(14.0)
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
                            .px(12.0)
                            .py(6.0)
                            .radius(999.0)
                            .fill(gp.glass_strong)
                            .backdrop_blur(14.0)
                            .child(
                                text(format!("AppID {}  ·  {}", game.appid, game.runtime))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    )
            }
        });

    let hero_header = hero_action_stage(s, idx, gp);
    let tabs_bar = detail_tabs_strip(s, gp);

    let tab_content = match s.detail_tab {
        DetailTab::Overview => overview_tab(s, idx, gp),
        DetailTab::Workshop => mods_and_workshop_tab(s, gp),
        DetailTab::Achievements => achievements_tab(s, gp),
    };

    let mut stage = col()
        .w_full()
        .max_w(1520.0)
        .grow(1.0)
        .min_h(0.0)
        .gap(14.0);

    if let Some(strip) = top_strip(s) {
        stage = stage.child(strip);
    }

    stage = stage
        .child(nav_bar)
        .child(hero_header)
        .child(tabs_bar)
        .child(tab_content);

    let foreground = col()
        .key("tier2-fg")
        .w_full()
        .h_full()
        .px(28.0)
        .py(20.0)
        .items_center()
        .transition(
            Transition::scale(0.975)
                .combined(Transition::offset(0.0, 14.0))
                .springs(fg_springs),
        )
        .child(stage);

    let mut out = el()
        .key("tier2-root")
        .w_full()
        .h_full()
        .child(hero_bg)
        .child(aurora_tint)
        .child(scrim)
        .child(foreground);

    if s.mod_page_open {
        out = out.child(mod_full_page_sheet(s, gp));
    }

    if s.uninstall_prompt.is_some() {
        out = out.child(uninstall_confirm_modal(s, gp));
    }

    out
}

fn hero_action_stage(s: &AppState, idx: usize, gp: GamePalette) -> El {
    let game = s.selected_game();
    let shim_ok = game.engine_mode.supports_shim();
    let is_ac_offline = matches!(game.engine_mode, EngineMode::AntiCheatOptionalOffline { .. });
    let queue_pos = s.queue_position(game.appid);

    let title_el = if s.active_logo_visible {
        el().w(330.0)
            .h(114.0)
            .pixels_fit(&s.active_logo, SurfaceFit::Fit)
    } else {
        text(game.title.clone())
            .font(typo::DETAIL_DISPLAY)
            .color(palette::TEXT)
    };

    let mut ribbon = row().key("detail-action-ribbon").w_full().gap(12.0).center_y();

    if game.is_installed() {
        let shim_fg = if shim_ok {
            gp.accent_ink
        } else {
            palette::TEXT_MUTED
        };
        let shim_btn = row()
            .key("btn-play-shim")
            .h(46.0)
            .px(22.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(if shim_ok { gp.primary } else { gp.glass_strong })
            .border(
                1.0,
                if shim_ok {
                    gp.primary
                } else {
                    palette::HAIRLINE
                },
            )
            .hover(if shim_ok {
                gp.primary.alpha(0.88)
            } else {
                palette::HOVER_WHITE
            })
            .press(palette::PRESS_WHITE)
            .on_press(move |s: &mut AppState| {
                if s.games[idx].engine_mode.supports_shim() {
                    s.launch_game(idx, false);
                } else {
                    s.toast("Packed with Valve SteamStub DRM (.bind) — launching via Headless Steam".into());
                    s.launch_game(idx, true);
                }
            })
            .child(svg(&icons::PLAY, 13.0, shim_fg))
            .child(
                text(if game.is_non_steam {
                    if game.runtime.eq_ignore_ascii_case("Native Linux") {
                        "Play (Native)"
                    } else {
                        "Play (Proton)"
                    }
                } else if is_ac_offline {
                    "Play (Shim · Offline)"
                } else {
                    "Play (Shim)"
                })
                .font(typo::CTA_LARGE)
                .color(shim_fg),
            )
            .child(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(rgba(0, 0, 0, 42))
                    .child(text("0 MB").font(typo::BADGE).color(shim_fg)),
            );

        let official_btn = if game.is_non_steam {
            row()
                .key("btn-run-exe-prefix")
                .h(46.0)
                .px(18.0)
                .gap(8.0)
                .center_y()
                .radius(10.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::HAIRLINE)
                .backdrop_blur(14.0)
                .hover(gp.accent_soft)
                .press(palette::PRESS_WHITE)
                .on_press(|s: &mut AppState| s.run_exe_in_selected_prefix())
                .child(svg(&icons::FOLDER, 13.0, gp.secondary))
                .child(
                    text("Run EXE in Prefix")
                        .font(typo::CTA_LARGE)
                        .color(palette::TEXT),
                )
        } else {
            row()
                .key("btn-play-official")
                .h(46.0)
                .px(20.0)
                .gap(9.0)
                .center_y()
                .radius(10.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::HAIRLINE)
                .backdrop_blur(14.0)
                .hover(gp.accent_soft)
                .press(palette::PRESS_WHITE)
                .on_press(move |s: &mut AppState| s.launch_game(idx, true))
                .child(svg(&icons::PLAY, 13.0, gp.secondary))
                .child(
                    text("Play (Steam)")
                        .font(typo::CTA_LARGE)
                        .color(palette::TEXT),
                )
        };

        ribbon = ribbon.child(shim_btn).child(official_btn);

        if game.is_non_steam {
            ribbon = ribbon.child(
                row()
                    .key("btn-winetricks-prefix")
                    .h(46.0)
                    .px(14.0)
                    .gap(6.0)
                    .center_y()
                    .radius(10.0)
                    .fill(gp.glass_strong)
                    .border(1.0, palette::HAIRLINE)
                    .backdrop_blur(14.0)
                    .hover(gp.accent_soft)
                    .press(palette::PRESS_WHITE)
                    .on_press(|s: &mut AppState| s.run_winetricks_in_selected_prefix())
                    .child(svg(&icons::SETTINGS, 12.0, gp.secondary))
                    .child(text("Winetricks").font(typo::CTA_LARGE).color(palette::TEXT)),
            );
            ribbon = ribbon.child(
                row()
                    .key("btn-patch-chainer")
                    .h(46.0)
                    .px(14.0)
                    .gap(6.0)
                    .center_y()
                    .radius(10.0)
                    .fill(gp.glass_strong)
                    .border(1.0, palette::HAIRLINE)
                    .backdrop_blur(14.0)
                    .hover(gp.accent_soft)
                    .press(palette::PRESS_WHITE)
                    .on_press(|s: &mut AppState| s.open_patch_chainer_modal())
                    .child(svg(&icons::DOWNLOAD, 12.0, gp.secondary))
                    .child(text("Patch Chain").font(typo::CTA_LARGE).color(palette::TEXT)),
            );
            if !game.from_steam_shortcuts {
                ribbon = ribbon.child(
                    row()
                        .key("btn-sync-shortcuts-vdf")
                        .h(46.0)
                        .px(14.0)
                        .gap(6.0)
                        .center_y()
                        .radius(10.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .backdrop_blur(14.0)
                        .hover(palette::HOVER_WHITE)
                        .press(palette::PRESS_WHITE)
                        .on_press(|s: &mut AppState| s.sync_selected_non_steam_to_steam())
                        .child(text("Sync to Steam").font(typo::CTA_LARGE).color(gp.primary)),
                );
            }
        }
    }

    if !matches!(game.install_state, InstallState::Playable) {
        let (dl_icon, dl_label, dl_bg, dl_fg) = match (game.install_state, queue_pos) {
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
                gp.accent_soft,
                gp.primary,
            ),
            (_, Some(_)) => (
                &icons::DOWNLOAD,
                "Queued in Top Bar",
                palette::UPDATE_AMBER_BG,
                palette::UPDATE_AMBER,
            ),
            (InstallState::UpdateRequired { .. }, None) => (
                &icons::UPDATE,
                "Update Game",
                palette::UPDATE_AMBER,
                rgba(10, 12, 16, 255),
            ),
            (InstallState::Uninstalled { .. }, None) => (
                &icons::DOWNLOAD,
                "Install Game",
                gp.primary,
                gp.accent_ink,
            ),
            (InstallState::Playable, None) => (&icons::PLAY, "", Color::TRANSPARENT, palette::TEXT),
        };

        ribbon = ribbon.child(
            row()
                .key("btn-queue-update")
                .h(46.0)
                .px(22.0)
                .gap(9.0)
                .center_y()
                .radius(10.0)
                .fill(dl_bg)
                .border(1.0, dl_fg.alpha(0.45))
                .hover(dl_bg.alpha(0.86))
                .on_press(move |s: &mut AppState| {
                    if s.queue_position(s.games[idx].appid) == Some(0) {
                        s.toggle_pause_downloads();
                    } else {
                        s.enqueue_download(idx);
                    }
                })
                .child(svg(dl_icon, 13.0, dl_fg))
                .child(text(dl_label).font(typo::CTA_LARGE).color(dl_fg)),
        );
    }

    ribbon = ribbon.child(
        row()
            .key("btn-online-toggle")
            .h(46.0)
            .px(16.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(gp.glass_strong)
            .border(1.0, palette::HAIRLINE)
            .backdrop_blur(14.0)
            .hover(palette::HOVER_WHITE)
            .on_press(|s: &mut AppState| {
                s.toggle_offline_mode();
            })
            .child(
                text(if s.offline_mode { "Offline" } else { "Online" })
                    .font(typo::BUTTON)
                    .color(if s.offline_mode {
                        palette::UPDATE_AMBER
                    } else {
                        palette::TEXT
                    }),
            )
            .child(toggle_pill(!s.offline_mode, palette::PLAYABLE_GREEN)),
    );

    ribbon = ribbon.child(spacer());

    if game.is_non_steam {
        ribbon = ribbon.child(
            row()
                .key("btn-remove-non-steam")
                .h(46.0)
                .px(16.0)
                .gap(8.0)
                .center_y()
                .radius(10.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::DANGER_RED.alpha(0.38))
                .hover(palette::DANGER_RED_BG)
                .press(palette::PRESS_WHITE)
                .on_press(move |s: &mut AppState| s.remove_non_steam_game(idx))
                .child(svg(&icons::TRASH, 13.0, palette::DANGER_RED))
                .child(
                    text("Remove from Library")
                        .font(typo::BUTTON)
                        .color(palette::DANGER_RED),
                ),
        );
    } else if game.is_installed() {
        ribbon = ribbon.child(
            row()
                .key("btn-uninstall-game")
                .h(46.0)
                .px(16.0)
                .gap(8.0)
                .center_y()
                .radius(10.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::DANGER_RED.alpha(0.38))
                .hover(palette::DANGER_RED_BG)
                .press(palette::PRESS_WHITE)
                .on_press(move |s: &mut AppState| s.uninstall_game(idx))
                .child(svg(&icons::TRASH, 13.0, palette::DANGER_RED))
                .child(
                    text(format!("Uninstall ({:.1} GB)", game.storage_gb))
                        .font(typo::BUTTON)
                        .color(palette::DANGER_RED),
                ),
        );
    }

    col()
        .key("tier2-hero-stage")
        .w_full()
        .pt(6.0)
        .pb(4.0)
        .gap(14.0)
        .child(title_el)
        .child(ribbon)
}

fn detail_tabs_strip(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let mods_label = if game.workshop_supported {
        format!("Steam Workshop & Mods  ({})", game.mods.len())
    } else {
        format!("Local Mods Folder  ({})", game.installed_mods_count())
    };
    let ach_label = format!(
        "Achievements  ({}/{})",
        game.unlocked_count(),
        game.achievements.len()
    );

    let tab_btn = |key: &'static str, label: String, tab: DetailTab| {
        let active = s.detail_tab == tab;
        col()
            .key(key)
            .gap(7.0)
            .pt(4.0)
            .on_press(move |s: &mut AppState| s.set_detail_tab(tab))
            .child(
                row().px(4.0).child(
                    text(label)
                        .font(typo::TAB_TITLE)
                        .color(if active { palette::TEXT } else { palette::TEXT_MUTED }),
                ),
            )
            .child(
                el().w_full()
                    .h(2.5)
                    .radius(2.0)
                    .fill(if active { gp.primary } else { Color::TRANSPARENT })
                    .motion(Spring::new(0.35, 0.2)),
            )
    };

    col()
        .key("detail-tabs-bar")
        .w_full()
        .child(
            row()
                .gap(28.0)
                .center_y()
                .child(tab_btn(
                    "tab-overview",
                    "Overview & Runtime".into(),
                    DetailTab::Overview,
                ))
                .child(tab_btn("tab-workshop", mods_label, DetailTab::Workshop))
                .child(tab_btn("tab-achievements", ach_label, DetailTab::Achievements)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE))
}

fn overview_tab(s: &AppState, idx: usize, gp: GamePalette) -> El {
    let game = s.selected_game();

    let mut left = col()
        .key("overview-left")
        .grow(1.1)
        .h_full()
        .min_w(0.0)
        .clip_rounded(0.0)
        .gap(12.0)
        .child(
            text("RUNTIME & LAUNCH CONFIGURATION")
                .font(typo::LABEL)
                .color(gp.primary),
        );

    if s.editing_launch_opts {
        left = left.child(
            col()
                .key("launch-opts-editor")
                .w_full()
                .py(8.0)
                .gap(8.0)
                .child(text("EDIT START COMMANDS").font(typo::LABEL).color(gp.primary))
                .child(
                    row()
                        .w_full()
                        .h(38.0)
                        .px(12.0)
                        .center_y()
                        .radius(8.0)
                        .fill(gp.glass_strong)
                        .border(1.0, gp.accent_border)
                        .child(
                            text_input(&s.launch_opts_input, typo::MONO)
                                .key("launch-opts-field")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    "e.g. gamemoderun mangohud %command%",
                                    palette::TEXT_MUTED,
                                )
                                .on_edit(|s: &mut AppState| &mut s.launch_opts_input)
                                .on_submit(|s: &mut AppState, _| s.save_launch_options()),
                        ),
                )
                .child(
                    row()
                        .gap(8.0)
                        .justify_end()
                        .child(
                            row()
                                .px(12.0)
                                .py(5.0)
                                .radius(6.0)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.editing_launch_opts = false)
                                .child(
                                    text("Cancel")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        )
                        .child(
                            row()
                                .px(14.0)
                                .py(5.0)
                                .radius(6.0)
                                .fill(gp.primary)
                                .on_press(|s: &mut AppState| s.save_launch_options())
                                .child(text("Save").font(typo::BADGE).color(gp.accent_ink)),
                        ),
                ),
        );
    } else {
        let preview = if game.launch_options.is_empty() {
            "Standard launch (click to configure)".to_string()
        } else {
            game.launch_options.clone()
        };
        left = left.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    el().grow(1.0).min_w(0.0).child(editorial_row(
                        "cfg-launch-opts",
                        "Launch Options",
                        preview,
                        gp.primary,
                        None,
                        |s: &mut AppState| {
                            let current = s.selected_game().launch_options.clone();
                            s.launch_opts_input = rune::TextEdit::new(&current);
                            s.launch_opts_input.focused = true;
                            s.editing_launch_opts = true;
                        },
                    )),
                )
                .child(
                    row()
                        .key("btn-launch-wizard")
                        .px(11.0)
                        .py(6.0)
                        .gap(5.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .hover(gp.primary.alpha(0.32))
                        .on_press(|s: &mut AppState| s.open_launch_wizard())
                        .child(svg(&icons::SPARKLE, 11.0, gp.primary))
                        .child(text("Guided Setup").font(typo::BADGE).color(gp.primary)),
                )
                .child(
                    row()
                        .key("btn-display-hdr-issue")
                        .px(9.0)
                        .py(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::UPDATE_AMBER_BG)
                        .on_press(|s: &mut AppState| s.report_display_hdr_issue())
                        .child(
                            text("Display / HDR issue?")
                                .font(typo::BADGE)
                                .color(palette::TEXT_SECONDARY),
                        ),
                ),
        );

        // 1-click toggle chips for every active & disabled launch option (including manually typed flags)
        if !game.launch_toggles.is_empty() {
            let mut chips_col = col().key("launch-toggles-strip").w_full().gap(6.0).pb(4.0);
            for chunk in game.launch_toggles.chunks(4).enumerate() {
                let (row_idx, slice) = chunk;
                let mut r = row().key(format!("lt-row-{row_idx}")).w_full().gap(6.0);
                for (offset, chip) in slice.iter().enumerate() {
                    let chip_idx = row_idx * 4 + offset;
                    let active = chip.enabled;
                    r = r.child(
                        row()
                            .key(format!("lt-chip-{chip_idx}"))
                            .px(9.0)
                            .py(4.0)
                            .gap(5.0)
                            .center_y()
                            .radius(999.0)
                            .fill(if active {
                                gp.accent_soft
                            } else {
                                rgba(255, 255, 255, 10)
                            })
                            .border(
                                1.0,
                                if active {
                                    gp.accent_border
                                } else {
                                    palette::HAIRLINE_SOFT
                                },
                            )
                            .hover(gp.primary.alpha(0.28))
                            .on_press(move |s: &mut AppState| s.toggle_launch_chip(chip_idx))
                            .child(svg(
                                if active { &icons::CHECK } else { &icons::DOT },
                                9.0,
                                if active {
                                    gp.primary
                                } else {
                                    palette::TEXT_MUTED
                                },
                            ))
                            .child(
                                text(chip.label.clone())
                                    .font(typo::MONO_SM)
                                    .color(if active {
                                        palette::TEXT
                                    } else {
                                        palette::TEXT_MUTED
                                    }),
                            ),
                    );
                }
                chips_col = chips_col.child(r);
            }
            left = left.child(chips_col);
        }
    }

    let runtime_sub = if game.is_native_linux && game.runtime == "Native Linux" {
        "Native Linux ELF".to_string()
    } else if game.has_forced_proton_on_native() {
        format!("{}  (Proton forced on Native Linux!)", game.runtime)
    } else {
        game.runtime.clone()
    };
    let runtime_color = if game.has_forced_proton_on_native() {
        palette::UPDATE_AMBER
    } else {
        gp.secondary
    };
    left = left.child(editorial_row(
        "cfg-proton",
        "Compatibility Runtime",
        runtime_sub,
        runtime_color,
        Some(&icons::SETTINGS),
        |s: &mut AppState| s.proton_picker_open = !s.proton_picker_open,
    ));

    if game.has_forced_proton_on_native() {
        let warn_msg = if game.blocks_proton_for_anticheat() {
            "Proton is forced on this Native Linux VAC / Anti-Cheat title — Windows stubs fail signature checks and block VAC servers."
        } else {
            "Proton is forced on a Native Linux title — Steam downloads the Windows depot instead of native Linux binaries."
        };
        left = left.child(
            row()
                .key("native-vac-recovery")
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .radius(8.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.45))
                .child(
                    text(warn_msg)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(typo::MONO_SM)
                        .color(palette::UPDATE_AMBER)
                        .wrap(),
                )
                .child(
                    row()
                        .key("btn-restore-native")
                        .px(10.0)
                        .py(5.0)
                        .radius(6.0)
                        .fill(palette::UPDATE_AMBER)
                        .hover(palette::UPDATE_AMBER.alpha(0.85))
                        .on_press(|s: &mut AppState| {
                            s.set_proton_version("Native Linux".to_string())
                        })
                        .child(
                            text("Restore Native Linux")
                                .font(typo::BADGE)
                                .color(rgba(14, 16, 20, 255)),
                        ),
                ),
        );
    }

    if let Some(ref rec) = game.recommended_proton {
        if !game.blocks_proton_for_anticheat() {
            let already_using = game.runtime.eq_ignore_ascii_case(&rec.preferred_runtime)
                || (rec.needs_ge_codecs && game.runtime.to_lowercase().contains("ge-proton"))
                || (rec.preferred_runtime.to_lowercase().contains("ge-proton")
                    && game.runtime.to_lowercase().contains("ge-proton"));
            if already_using {
                left = left.child(
                    row()
                        .key("proton-recommendation-ok")
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .gap(8.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text(format!(
                                "✓ Recommended Proton: {} — {}",
                                rec.preferred_runtime, rec.reason
                            ))
                            .grow(1.0)
                            .min_w(0.0)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY)
                            .wrap(),
                        ),
                );
            } else {
                let cta_label = if rec.preferred_runtime.starts_with("GE-Proton (Latest)") {
                    "Install GE-Proton".to_string()
                } else {
                    format!("Use {}", rec.preferred_runtime)
                };
                left = left.child(
                    row()
                        .key("proton-recommendation-banner")
                        .w_full()
                        .px(12.0)
                        .py(8.0)
                        .gap(12.0)
                        .center_y()
                        .justify_between()
                        .radius(8.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .child(
                            text(format!(
                                "Recommended Proton: {} — {}",
                                rec.preferred_runtime, rec.reason
                            ))
                            .grow(1.0)
                            .min_w(0.0)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT)
                            .wrap(),
                        )
                        .child(
                            row()
                                .key("btn-apply-rec-proton")
                                .px(10.0)
                                .py(5.0)
                                .radius(6.0)
                                .fill(gp.primary)
                                .hover(gp.primary.alpha(0.85))
                                .on_press(|s: &mut AppState| s.apply_recommended_proton())
                                .child(
                                    text(cta_label)
                                        .font(typo::BADGE)
                                        .color(rgba(14, 16, 20, 255)),
                                ),
                        ),
                );
            }
        }
    }

    if s.proton_picker_open {
        let mut picker = row().key("proton-list").w_full().py(4.0).gap(6.0).flex_wrap();
        let mut choices: Vec<String> = Vec::new();
        if game.is_native_linux {
            choices.push("Native Linux".to_string());
        } else {
            choices.push("Steam Default".to_string());
        }
        if !game.blocks_proton_for_anticheat() {
            for ver in &s.available_runtimes {
                if !choices.iter().any(|c| c == ver) {
                    choices.push(ver.clone());
                }
            }
        }
        for ver in &choices {
            let active = &game.runtime == ver;
            let ver_owned = ver.clone();
            let removable = crate::steam::is_user_removable_proton(ver);
            let mut chip = row()
                .key(format!("proton-{ver}"))
                .center_y()
                .radius(6.0)
                .fill(if active { gp.accent_soft } else { gp.glass })
                .border(
                    1.0,
                    if active {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .child(
                    row()
                        .key(format!("proton-sel-{ver}"))
                        .px(10.0)
                        .py(5.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| s.set_proton_version(ver_owned.clone()))
                        .child(
                            text(ver.clone())
                                .font(typo::MONO_SM)
                                .color(if active {
                                    gp.primary
                                } else {
                                    palette::TEXT_SECONDARY
                                }),
                        ),
                );
            if removable {
                let ver_del = ver.clone();
                chip = chip.child(
                    row()
                        .key(format!("proton-rm-{ver}"))
                        .px(6.0)
                        .py(5.0)
                        .radius(6.0)
                        .hover(palette::UPDATE_AMBER_BG)
                        .on_press(move |s: &mut AppState| s.uninstall_proton_version(ver_del.clone()))
                        .child(text("×").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
                );
            }
            picker = picker.child(chip);
        }
        if !game.blocks_proton_for_anticheat() {
            let current_user_ge = crate::steam::user_installed_ge_proton_dirs();
            let update_label = if s.proton_update_busy {
                Some("Updating GE-Proton…".to_string())
            } else if let Some(ref rel) = s.latest_ge_proton {
                if !crate::steam::is_proton_runtime_installed(&rel.tag, &s.available_runtimes) {
                    if let Some(prev) = current_user_ge.first() {
                        Some(format!("Update {prev} → {} (replaces old)", rel.tag))
                    } else {
                        Some(format!("Install {}", rel.tag))
                    }
                } else {
                    None
                }
            } else {
                Some("Check Latest GE-Proton".to_string())
            };
            if let Some(lbl) = update_label {
                picker = picker.child(
                    row()
                        .key("btn-update-ge-proton")
                        .px(10.0)
                        .py(5.0)
                        .radius(6.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.trigger_ge_proton_update())
                        .child(text(lbl).font(typo::MONO_SM).color(gp.primary)),
                );
            }
        }
        left = left.child(picker);
    }

    if let Some((ref status_text, is_err)) = s.proton_status_msg {
        let mut status_row = row()
            .key("proton-update-status")
            .w_full()
            .px(11.0)
            .py(7.0)
            .gap(10.0)
            .center_y()
            .justify_between()
            .radius(7.0)
            .fill(if is_err {
                palette::UPDATE_AMBER_BG
            } else {
                gp.accent_soft
            })
            .border(
                1.0,
                if is_err {
                    palette::UPDATE_AMBER.alpha(0.5)
                } else {
                    gp.accent_border
                },
            )
            .child(
                text(status_text.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .font(typo::MONO_SM)
                    .color(if is_err {
                        palette::UPDATE_AMBER
                    } else {
                        palette::TEXT
                    })
                    .wrap(),
            );
        if !s.proton_update_busy {
            status_row = status_row.child(
                row()
                    .key("btn-dismiss-proton-status")
                    .px(6.0)
                    .py(2.0)
                    .radius(4.0)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.proton_status_msg = None)
                    .child(text("×").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
            );
        }
        left = left.child(status_row);
    }

    if s.proton_picker_open {
        if game.blocks_proton_for_anticheat() {
            left = left.child(
                text("Proton runtimes are locked out on Native Linux VAC / Anti-Cheat titles so Steam keeps signed native Linux binaries.")
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .wrap(),
            );
        } else if game.is_native_linux {
            left = left.child(
                text("Native Linux build detected — selecting Proton makes Steam swap to the Windows depot.")
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .wrap(),
            );
        }
    }

    if game.is_installed() && game.engine_mode.supports_shim() {
        let custom_exe_lbl = s
            .overrides
            .get(&game.appid)
            .and_then(|o| o.custom_exe.clone())
            .unwrap_or_else(|| "Auto-detect (0 MB Shim)".into());
        left = left.child(editorial_row(
            "cfg-custom-exe",
            "0 MB Shim Executable",
            custom_exe_lbl,
            palette::TEXT_SECONDARY,
            Some(&icons::SETTINGS),
            |s: &mut AppState| s.toggle_exe_picker(),
        ));
        if s.exe_picker_open {
            let mut ep = col().key("exe-picker-list").w_full().py(4.0).gap(4.0);
            ep = ep.child(
                row()
                    .key("exe-opt-auto")
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(gp.glass)
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.set_custom_exe(None))
                    .child(
                        text("Auto-detect primary executable")
                            .font(typo::MONO_SM)
                            .color(gp.primary),
                    ),
            );
            for (ei, cand) in s.exe_candidates.iter().enumerate() {
                let c_clone = cand.clone();
                ep = ep.child(
                    row()
                        .key(format!("exe-opt-{ei}"))
                        .px(10.0)
                        .py(5.0)
                        .radius(6.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| s.set_custom_exe(Some(c_clone.clone())))
                        .child(
                            text(cand.clone())
                                .font(typo::MONO_SM)
                                .color(palette::TEXT)
                                .truncate_middle(),
                        ),
                );
            }
            left = left.child(ep);
        }
        left = left.child(
            text("Note: 0 MB Shim uses native HID/XInput controllers (use Official Steam for Steam Input/gyro).")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );
    }

    let path_str = game.game_path.clone();
    let disk_sub = if s.active_prefix_mb >= 1.0 || s.active_shader_mb >= 1.0 {
        format!(
            "{}  ·  Prefix {:.0} MB · Shaders {:.0} MB",
            path_str, s.active_prefix_mb, s.active_shader_mb
        )
    } else {
        path_str.clone()
    };
    left = left.child(editorial_row(
        "cfg-game-path",
        "Game Directory & Linux Overhead",
        disk_sub,
        palette::TEXT_SECONDARY,
        Some(&icons::FOLDER),
        move |s: &mut AppState| s.open_folder(&path_str, "game folder"),
    ));

    let saves_str = game.saves_path.clone();
    left = left.child(editorial_row(
        "cfg-saves-path",
        "Saves & Wine Prefix",
        saves_str.clone(),
        palette::TEXT_SECONDARY,
        Some(&icons::FOLDER),
        move |s: &mut AppState| s.open_folder(&saves_str, "saves folder"),
    ));

    if game.is_installed() {
        let mut save_actions = row().gap(8.0).center_y().child(
            row()
                .key("btn-snapshot-saves")
                .px(10.0)
                .py(5.0)
                .gap(6.0)
                .center_y()
                .radius(6.0)
                .fill(gp.glass)
                .border(1.0, gp.accent_border)
                .hover(gp.accent_soft)
                .on_press(|s: &mut AppState| s.snapshot_selected_saves())
                .child(svg(&icons::DOWNLOAD, 11.0, gp.primary))
                .child(
                    text("SNAPSHOT SAVES (.tar.gz)")
                        .font(typo::BADGE)
                        .color(gp.primary),
                ),
        );
        if !game.is_non_steam {
            let is_moving = s
                .moving_appid
                .as_ref()
                .is_some_and(|(id, _)| *id == game.appid);
            let is_cloud_fail = matches!(game.cloud_status, CloudStatus::Failed { .. });
            save_actions = save_actions
                .child(
                    row()
                        .key("btn-verify-files")
                        .px(10.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(gp.glass)
                        .border(1.0, gp.accent_border)
                        .hover(gp.accent_soft)
                        .on_press(move |s: &mut AppState| s.verify_game_files(idx))
                        .child(svg(&icons::CHECK, 11.0, gp.primary))
                        .child(
                            text("VERIFY FILES")
                                .font(typo::BADGE)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("btn-move-folder")
                        .px(10.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if is_moving {
                            palette::UPDATE_AMBER_BG
                        } else {
                            gp.glass
                        })
                        .border(
                            1.0,
                            if is_moving {
                                palette::UPDATE_AMBER.alpha(0.55)
                            } else {
                                gp.accent_border
                            },
                        )
                        .hover(gp.accent_soft)
                        .on_press(move |s: &mut AppState| s.open_move_folder_picker(idx))
                        .child(svg(
                            &icons::FOLDER,
                            11.0,
                            if is_moving {
                                palette::UPDATE_AMBER
                            } else {
                                gp.primary
                            },
                        ))
                        .child(
                            text(if is_moving { "MOVING…" } else { "MOVE FOLDER" })
                                .font(typo::BADGE)
                                .color(if is_moving {
                                    palette::UPDATE_AMBER
                                } else {
                                    gp.primary
                                }),
                        ),
                )
                .child(
                    row()
                        .key("btn-cloud-diff")
                        .px(10.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if is_cloud_fail {
                            palette::UPDATE_AMBER_BG
                        } else {
                            gp.glass
                        })
                        .border(
                            1.0,
                            if is_cloud_fail {
                                palette::UPDATE_AMBER.alpha(0.55)
                            } else {
                                gp.accent_border
                            },
                        )
                        .hover(gp.accent_soft)
                        .on_press(move |s: &mut AppState| s.open_cloud_diff_resolver(idx))
                        .child(svg(
                            &icons::REFRESH,
                            11.0,
                            if is_cloud_fail {
                                palette::UPDATE_AMBER
                            } else {
                                gp.primary
                            },
                        ))
                        .child(
                            text("CLOUD DIFF")
                                .font(typo::BADGE)
                                .color(if is_cloud_fail {
                                    palette::UPDATE_AMBER
                                } else {
                                    gp.primary
                                }),
                        ),
                );
        }
        if s.shim_cloud_push_appid
            .as_ref()
            .is_some_and(|(id, _)| *id == game.appid)
        {
            save_actions = save_actions.child(
                row()
                    .key("btn-push-shim-cloud")
                    .px(10.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(palette::PLAYABLE_GREEN_BG)
                    .border(1.0, palette::PLAYABLE_GREEN.alpha(0.5))
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.push_shim_cloud_saves())
                    .child(svg(&icons::REFRESH, 11.0, palette::PLAYABLE_GREEN))
                    .child(
                        text("PUSH CLOUD SAVES")
                            .font(typo::BADGE)
                            .color(palette::PLAYABLE_GREEN),
                    ),
            );
        }
        left = left.child(save_actions);
    }

    let (cloud_txt, cloud_col) = if s.offline_mode {
        ("Paused (Offline Mode)".to_string(), palette::UPDATE_AMBER)
    } else {
        match &game.cloud_status {
            CloudStatus::Synced => (game.cloud_detail.clone(), palette::PLAYABLE_GREEN),
            CloudStatus::LocalOnly => (game.cloud_detail.clone(), palette::TEXT_SECONDARY),
            CloudStatus::Failed { reason } => (
                format!("Failed ({reason}) — {}", game.cloud_detail),
                palette::DANGER_RED,
            ),
        }
    };
    left = left.child(editorial_row(
        "cfg-cloud",
        "Steam Cloud Status",
        cloud_txt,
        cloud_col,
        None,
        move |s: &mut AppState| {
            let uid = s.active_account().map(|a| a.account_id32);
            let report = crate::steam::inspect_steam_cloud_and_saves(
                s.games[idx].appid,
                uid,
                &crate::model::expand_tilde(&s.games[idx].game_path),
                &s.games[idx].saves_path,
                s.games[idx].is_native_linux,
            );
            s.games[idx].cloud_status = CloudStatus::from_raw(&report.state);
            s.games[idx].cloud_detail = report.detail_note.clone();
            s.toast(format!("Cloud check: {}", report.detail_note));
        },
    ));

    let hltb_str = game
        .hltb_hours
        .map(|h| format!("~{h:.0} hrs"))
        .unwrap_or_else(|| "—".to_string());
    let engine_str = match game.engine_mode {
        EngineMode::ShimZeroMb => "0 MB Shim",
        EngineMode::AntiCheatOptionalOffline { .. } => "Shim (SP) / Steam",
        EngineMode::SteamStubRequired { .. } => "Headless Steam",
    };

    let mut right = super::attach_smooth_scroll(
        col()
            .grow(1.0)
            .h_full()
            .min_w(0.0)
            .min_h(0.0)
            .gap(14.0),
        "overview-right",
        false,
    )
        .child(
            col()
                .gap(6.0)
                .child(text("ABOUT THIS TITLE").font(typo::LABEL).color(gp.secondary))
                .child(
                    text(game.description.clone())
                        .font(typo::BODY)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(20.0)
                .child(stat_column(
                    "PLAYTIME",
                    format!("{:.1} hrs", game.hours_played),
                    palette::TEXT,
                ))
                .child(stat_column("LAST PLAYED", game.last_played.to_string(), palette::TEXT))
                .child(stat_column("COMPLETION", hltb_str, gp.secondary))
                .child(stat_column("DISPATCH", engine_str.to_string(), gp.tertiary)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));

    // Compact Achievement Spotlight WITH 36x36 emblem boxes & rarity glow
    let mut ach_preview = col()
        .w_full()
        .gap(7.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(svg(&icons::TROPHY, 12.0, gp.tertiary))
                        .child(
                            text("ACHIEVEMENT SHOWCASE")
                                .font(typo::LABEL)
                                .color(palette::TEXT_MUTED),
                        ),
                )
                .child(
                    row()
                        .key("overview-all-ach")
                        .px(8.0)
                        .py(2.0)
                        .gap(5.0)
                        .center_y()
                        .radius(5.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.detail_tab = DetailTab::Achievements)
                        .child(
                            text(format!(
                                "{} / {} Unlocked",
                                game.unlocked_count(),
                                game.achievements.len()
                            ))
                            .font(typo::MONO_SM)
                            .color(gp.primary),
                        )
                        .child(svg(&icons::EXTERNAL, 10.0, gp.primary)),
                ),
        );

    for a in game.achievements.iter().take(3) {
        ach_preview = ach_preview.child(achievement_card_compact(a, gp));
    }

    right = right.child(ach_preview);

    if !game.dlcs.is_empty() {
        let enabled_cnt = game.dlcs.iter().filter(|d| d.enabled).count();
        let mut dlc_col = col()
            .key("overview-dlcs")
            .w_full()
            .gap(6.0)
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(
                row()
                    .w_full()
                    .pt(4.0)
                    .justify_between()
                    .center_y()
                    .child(
                        text(format!("OWNED DLCs  ({enabled_cnt} / {})", game.dlcs.len()))
                            .font(typo::LABEL)
                            .color(gp.primary),
                    )
                    .child(
                        text("Toggle to install / uninstall via Steam")
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED),
                    ),
            );
        for dlc in &game.dlcs {
            let did = dlc.appid;
            let on = dlc.enabled;
            dlc_col = dlc_col.child(
                row()
                    .key(format!("dlc-row-{did}"))
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .gap(10.0)
                    .center_y()
                    .justify_between()
                    .radius(7.0)
                    .fill(if on { gp.glass } else { rgba(255, 255, 255, 4) })
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| s.toggle_game_dlc(did))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(1.0)
                            .child(
                                text(dlc.name.clone())
                                    .font(typo::ROW_TITLE)
                                    .color(if on {
                                        palette::TEXT
                                    } else {
                                        palette::TEXT_MUTED
                                    })
                                    .truncate(),
                            )
                            .child(
                                text(format!(
                                    "AppID {did}  ·  {}",
                                    if on { "Installed / Enabled" } else { "Disabled" }
                                ))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                            ),
                    )
                    .child(
                        row()
                            .w(32.0)
                            .h(18.0)
                            .px(2.0)
                            .center_y()
                            .radius(999.0)
                            .fill(if on {
                                palette::PLAYABLE_GREEN
                            } else {
                                rgba(255, 255, 255, 24)
                            })
                            .child(if on { spacer() } else { el() })
                            .child(el().size(14.0, 14.0).radius(999.0).fill(palette::TEXT))
                            .child(if on { el() } else { spacer() }),
                    ),
            );
        }
        right = right.child(dlc_col);
    }

    row()
        .key("tab-overview-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(6.0)
        .gap(32.0)
        .transition(Transition::scale(0.99))
        .child(left)
        .child(el().w(1.0).h_full().fill(palette::HAIRLINE))
        .child(right)
}

/// Tab 2: Adaptive Mods Tab:
/// - Steam Workshop games: `Installed Mods`, `Steam Workshop`, and (when local/multi-root mods exist) `Local / Nexus`.
/// - Non-Workshop / Local games: 4-Layer Multi-Root Mod Manager (Profile / Thunderstore / Engine / Custom),
///   per-location filter tabs, `.zip`/`.7z` archive tree sniffing + hardlink staging, and `.disabled/` toggling.
fn mods_and_workshop_tab(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let show_local_pill =
        game.workshop_supported && (!game.local_mods.is_empty() || game.mod_roots.len() >= 2);
    let showing_local = !game.workshop_supported || (show_local_pill && s.workshop_filter == WorkshopFilter::Local);

    let active_root = s
        .mod_root_filter
        .as_deref()
        .and_then(|rk| game.mod_roots.iter().find(|r| r.key == rk));
    let mods_folder = active_root
        .map(|r| r.abs_path.to_string_lossy().into_owned())
        .unwrap_or_else(|| game.mods_dir.clone());
    let ws_installed_count = game.mods.iter().filter(|m| m.installed).count();
    let local_count = game.local_mods.len();
    let total_count = game.mods.len();

    let top_bar = if s.editing_mods_dir {
        // Inline custom Mod Folder adder (accepts relative paths like `r6/scripts` or absolute paths)
        row()
            .key("mods-dir-editor")
            .w_full()
            .gap(10.0)
            .center_y()
            .child(svg(&icons::FOLDER, 14.0, gp.primary))
            .child(
                row()
                    .grow(1.0)
                    .h(36.0)
                    .px(12.0)
                    .center_y()
                    .radius(8.0)
                    .fill(gp.glass_strong)
                    .border(1.0, gp.accent_border)
                    .child(
                        text_input(&s.mods_dir_input, typo::MONO_SM)
                            .key("mods-dir-field")
                            .single_line()
                            .w_full()
                            .color(palette::TEXT)
                            .placeholder(
                                "Relative (e.g. r6/scripts) or full path (/path/to/mods)",
                                palette::TEXT_MUTED,
                            )
                            .on_edit(|s: &mut AppState| &mut s.mods_dir_input)
                            .on_submit(|s: &mut AppState, _| s.save_mods_dir()),
                    ),
            )
            .child(
                row()
                    .px(12.0)
                    .py(6.0)
                    .radius(7.0)
                    .fill(gp.primary)
                    .on_press(|s: &mut AppState| s.save_mods_dir())
                    .child(text("Add Folder").font(typo::BADGE).color(gp.accent_ink)),
            )
            .child(
                row()
                    .px(10.0)
                    .py(6.0)
                    .radius(7.0)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.editing_mods_dir = false)
                    .child(
                        text("Cancel")
                            .font(typo::BADGE)
                            .color(palette::TEXT_SECONDARY),
                    ),
            )
    } else if game.workshop_supported {
        let filter_pill = |label: String, mode: WorkshopFilter| {
            let active = s.workshop_filter == mode;
            row()
                .key(format!("ws-filter-{mode:?}"))
                .px(12.0)
                .py(6.0)
                .radius(7.0)
                .fill(if active { gp.accent_soft } else { Color::TRANSPARENT })
                .border(
                    1.0,
                    if active {
                        gp.accent_border
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| {
                    s.workshop_filter = mode;
                    s.reset_mod_list_scroll();
                })
                .child(
                    text(label)
                        .font(typo::BUTTON)
                        .color(if active {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                )
        };

        let mut left_pills = row()
            .gap(6.0)
            .child(filter_pill(
                format!("Installed Mods ({ws_installed_count})"),
                WorkshopFilter::Installed,
            ))
            .child(filter_pill(
                format!("Steam Workshop ({total_count})"),
                WorkshopFilter::Discover,
            ));
        if show_local_pill {
            left_pills = left_pills.child(filter_pill(
                format!("Local / Nexus ({local_count})"),
                WorkshopFilter::Local,
            ));
        }

        let bisect_active = s.active_bisect_for_selected().is_some();
        let right_actions = if showing_local {
            let mf_open = mods_folder.clone();
            row()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .key("btn-install-archive-ws")
                        .px(11.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.primary)
                        .hover(gp.primary.alpha(0.88))
                        .on_press(|s: &mut AppState| s.pick_and_install_mod_archive())
                        .child(svg(&icons::PLUS, 10.0, gp.accent_ink))
                        .child(
                            text(if s.mod_install_busy {
                                "Installing…"
                            } else {
                                "Install Archive"
                            })
                            .font(typo::BADGE)
                            .color(gp.accent_ink),
                        ),
                )
                .child(
                    row()
                        .key("btn-bisect-mods-ws-local")
                        .px(10.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(if bisect_active {
                            palette::UPDATE_AMBER_BG
                        } else {
                            gp.glass
                        })
                        .border(
                            1.0,
                            if bisect_active {
                                palette::UPDATE_AMBER.alpha(0.45)
                            } else {
                                palette::HAIRLINE
                            },
                        )
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.open_mod_bisector())
                        .child(
                            text(if bisect_active {
                                "Resume Bisect"
                            } else {
                                "Bisect Mods"
                            })
                            .font(typo::BADGE)
                            .color(if bisect_active {
                                palette::UPDATE_AMBER
                            } else {
                                palette::TEXT
                            }),
                        ),
                )
                .child(
                    row()
                        .key("btn-add-folder-ws")
                        .px(10.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| {
                            s.mods_dir_input = rune::TextEdit::new("");
                            s.mods_dir_input.focused = true;
                            s.editing_mods_dir = true;
                        })
                        .child(text("+ Folder").font(typo::BADGE).color(palette::TEXT)),
                )
                .child(
                    row()
                        .key("btn-rescan-ws-local")
                        .px(10.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.rescan_local_mods())
                        .child(text("Rescan").font(typo::BADGE).color(gp.secondary)),
                )
                .child(
                    row()
                        .key("btn-mods-folder-local")
                        .px(11.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| {
                            s.open_folder(&mf_open, "mods folder")
                        })
                        .child(svg(&icons::FOLDER, 12.0, gp.primary))
                        .child(text("Open Folder").font(typo::MONO_SM).color(palette::TEXT)),
                )
        } else {
            let mf_open = mods_folder.clone();
            let syncing_this = s.workshop_sync_appid == Some(game.appid);
            let sync_text = if syncing_this && !s.workshop_sync_label.is_empty() {
                s.workshop_sync_label.clone()
            } else if s.workshop_sync_appid.is_some() {
                "Syncing…".into()
            } else {
                "Sync Workshop".into()
            };
            row()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .key("btn-bisect-mods-ws")
                        .px(10.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(if bisect_active {
                            palette::UPDATE_AMBER_BG
                        } else {
                            gp.glass
                        })
                        .border(
                            1.0,
                            if bisect_active {
                                palette::UPDATE_AMBER.alpha(0.45)
                            } else {
                                palette::HAIRLINE
                            },
                        )
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.open_mod_bisector())
                        .child(
                            text(if bisect_active {
                                "Resume Bisect"
                            } else {
                                "Bisect Mods"
                            })
                            .font(typo::BADGE)
                            .color(if bisect_active {
                                palette::UPDATE_AMBER
                            } else {
                                palette::TEXT
                            }),
                        ),
                )
                .child(
                    row()
                        .key("btn-sync-workshop")
                        .px(11.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(if syncing_this { gp.accent_soft } else { gp.glass })
                        .border(
                            1.0,
                            if syncing_this {
                                gp.accent_border
                            } else {
                                palette::HAIRLINE
                            },
                        )
                        .hover(gp.accent_soft)
                        .on_press(|s: &mut AppState| s.sync_selected_workshop())
                        .child(svg(&icons::REFRESH, 12.0, gp.primary))
                        .child(
                            text(sync_text)
                                .font(typo::BADGE)
                                .color(if syncing_this {
                                    gp.primary
                                } else {
                                    palette::TEXT
                                }),
                        ),
                )
                .child(
                    row()
                        .key("btn-browse-workshop-hub")
                        .px(12.0)
                        .py(6.0)
                        .gap(7.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.primary)
                        .hover(gp.primary.alpha(0.88))
                        .on_press(|s: &mut AppState| s.open_steam_workshop_hub())
                        .child(svg(&icons::GLOBE, 12.0, gp.accent_ink))
                        .child(
                            text("Browse Steam Workshop")
                                .font(typo::BADGE)
                                .color(gp.accent_ink),
                        )
                        .child(svg(&icons::EXTERNAL, 10.0, gp.accent_ink)),
                )
                .child(
                    row()
                        .key("btn-mods-folder")
                        .px(12.0)
                        .py(6.0)
                        .gap(7.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| {
                            s.open_folder(&mf_open, "mods folder")
                        })
                        .child(svg(&icons::FOLDER, 12.0, gp.primary))
                        .child(
                            text("Open Mods Folder")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT),
                        ),
                )
        };

        row()
            .w_full()
            .center_y()
            .justify_between()
            .child(left_pills)
            .child(right_actions)
    } else {
        // Universal Local / Nexus Multi-Root Mod Manager Bar
        let mf_open = mods_folder.clone();
        let root_count = game.mod_roots.len();
        let header_title = match (&game.mod_engine_hint, root_count) {
            (Some(hint), n) if n >= 2 => {
                format!("{}  ·  {n} MOD LOCATIONS", hint.to_uppercase())
            }
            (Some(hint), _) => format!("{}  ·  LOCAL / NEXUS MOD MANAGER", hint.to_uppercase()),
            (None, n) if n >= 2 => format!("LOCAL / NEXUS MOD MANAGER  ·  {n} LOCATIONS"),
            _ => "UNIVERSAL LOCAL / NEXUS MOD MANAGER".to_string(),
        };
        let subtitle = if let Some(ar) = active_root {
            format!("{}  ({})", ar.abs_path.display(), ar.rel_path)
        } else if root_count >= 2 {
            format!(
                "{}  ·  Drop .zip/.7z archives or manage loose folders across {root_count} roots",
                game.game_path
            )
        } else {
            format!("{mods_folder}  (Hardlink staging + .disabled/ toggle)")
        };

        let bisect_active = s.active_bisect_for_selected().is_some();
        let mut local_actions = row()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .key("btn-install-archive")
                    .px(11.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(gp.primary)
                    .hover(gp.primary.alpha(0.88))
                    .on_press(|s: &mut AppState| s.pick_and_install_mod_archive())
                    .child(svg(&icons::PLUS, 10.0, gp.accent_ink))
                    .child(
                        text(if s.mod_install_busy {
                            "Installing…"
                        } else {
                            "Install Archive"
                        })
                        .font(typo::BADGE)
                        .color(gp.accent_ink),
                    ),
            )
            .child(
                row()
                    .key("btn-bisect-mods-local")
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(if bisect_active {
                        palette::UPDATE_AMBER_BG
                    } else {
                        gp.glass_strong
                    })
                    .border(
                        1.0,
                        if bisect_active {
                            palette::UPDATE_AMBER.alpha(0.45)
                        } else {
                            palette::HAIRLINE
                        },
                    )
                    .hover(gp.accent_soft)
                    .on_press(|s: &mut AppState| s.open_mod_bisector())
                    .child(
                        text(if bisect_active {
                            "Resume Bisect"
                        } else {
                            "Bisect Mods"
                        })
                        .font(typo::BADGE)
                        .color(if bisect_active {
                            palette::UPDATE_AMBER
                        } else {
                            palette::TEXT
                        }),
                    ),
            )
            .child(
                row()
                    .key("btn-set-mods-dir")
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(gp.glass_strong)
                    .border(1.0, palette::HAIRLINE)
                    .hover(gp.accent_soft)
                    .on_press(|s: &mut AppState| {
                        s.mods_dir_input = rune::TextEdit::new("");
                        s.mods_dir_input.focused = true;
                        s.editing_mods_dir = true;
                    })
                    .child(text("+ Folder").font(typo::BADGE).color(palette::TEXT)),
            );
        if let Some(ar) = active_root {
            if ar.source == crate::mod_manager::ModRootSource::UserCustom {
                let rm_key = ar.key.clone();
                local_actions = local_actions.child(
                    row()
                        .key("btn-remove-active-mod-dir")
                        .px(10.0)
                        .py(5.0)
                        .radius(6.0)
                        .fill(palette::UPDATE_AMBER_BG)
                        .border(1.0, palette::UPDATE_AMBER.alpha(0.4))
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| s.remove_custom_mod_root(&rm_key))
                        .child(
                            text("Remove Folder")
                                .font(typo::BADGE)
                                .color(palette::UPDATE_AMBER),
                        ),
                );
            }
        }
        local_actions = local_actions
            .child(
                row()
                    .key("btn-rescan-mods")
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(gp.glass_strong)
                    .border(1.0, palette::HAIRLINE)
                    .hover(gp.accent_soft)
                    .on_press(|s: &mut AppState| s.rescan_local_mods())
                    .child(text("Rescan").font(typo::BADGE).color(gp.secondary)),
            )
            .child(
                row()
                    .key("btn-open-local-mods")
                    .px(10.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(gp.glass_strong)
                    .border(1.0, palette::HAIRLINE)
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| {
                        s.open_folder(&mf_open, "mods folder")
                    })
                    .child(svg(&icons::EXTERNAL, 11.0, gp.primary))
                    .child(text("Open Folder").font(typo::BADGE).color(palette::TEXT)),
            );

        row()
            .key("local-mods-bar")
            .w_full()
            .px(14.0)
            .py(9.0)
            .gap(12.0)
            .center_y()
            .justify_between()
            .radius(10.0)
            .fill(gp.glass)
            .border(1.0, palette::HAIRLINE)
            .child(
                row()
                    .gap(10.0)
                    .center_y()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(svg(&icons::FOLDER, 14.0, gp.primary))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(text(header_title).font(typo::LABEL).color(gp.primary))
                            .child(
                                text(subtitle)
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY)
                                    .truncate(),
                            ),
                    ),
            )
            .child(local_actions)
    };

    // Borderless per-location filter strip (rendered when >= 2 mod roots OR any user-added custom folder exists)
    let has_custom_root = game
        .mod_roots
        .iter()
        .any(|r| r.source == crate::mod_manager::ModRootSource::UserCustom);
    let multi_root_local = showing_local && (game.mod_roots.len() >= 2 || has_custom_root);
    let location_strip = if multi_root_local {
        let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for lm in &game.local_mods {
            *counts.entry(lm.root_key.as_str()).or_insert(0) += 1;
        }
        let has_any_mods = !game.local_mods.is_empty();
        let mut tabs = row()
            .key("mod-location-strip")
            .w_full()
            .gap(12.0)
            .center_y()
            .flex_wrap();

        let all_on = s.mod_root_filter.is_none();
        tabs = tabs.child(
            col()
                .key("mod-loc-all")
                .px(4.0)
                .py(2.0)
                .gap(2.0)
                .radius(4.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| {
                    s.mod_root_filter = None;
                    s.reset_mod_list_scroll();
                })
                .child(
                    text(format!("ALL ({})", game.local_mods.len()))
                        .font(typo::BADGE)
                        .color(if all_on {
                            gp.primary
                        } else {
                            palette::TEXT_MUTED
                        }),
                )
                .child(el().w_full().h(1.5).fill(if all_on {
                    gp.primary
                } else {
                    Color::TRANSPARENT
                })),
        );

        for r in &game.mod_roots {
            let cnt = counts.get(r.key.as_str()).copied().unwrap_or(0);
            let is_custom = r.source == crate::mod_manager::ModRootSource::UserCustom;
            let is_active = s.mod_root_filter.as_deref() == Some(r.key.as_str());
            // Auto-prune empty roots once mods exist, while keeping custom/active roots visible;
            // if 0 mods exist yet, display all detected roots so user sees every supported location.
            if has_any_mods && cnt == 0 && !is_custom && !is_active {
                continue;
            }
            let rk = r.key.clone();
            let lbl = if cnt > 0 {
                format!("{} ({cnt})", r.label.to_uppercase())
            } else {
                r.label.to_uppercase()
            };
            let mut tab_row = row().key(format!("mod-loc-wrap-{rk}")).gap(2.0).center_y();
            tab_row = tab_row.child(
                col()
                    .key(format!("mod-loc-{rk}"))
                    .px(4.0)
                    .py(2.0)
                    .gap(2.0)
                    .radius(4.0)
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| {
                        s.mod_root_filter = Some(rk.clone());
                        s.reset_mod_list_scroll();
                    })
                    .child(
                        text(lbl)
                            .font(typo::BADGE)
                            .color(if is_active {
                                gp.primary
                            } else {
                                palette::TEXT_MUTED
                            }),
                    )
                    .child(el().w_full().h(1.5).fill(if is_active {
                        gp.primary
                    } else {
                        Color::TRANSPARENT
                    })),
            );
            if is_custom {
                let rk_rm = r.key.clone();
                tab_row = tab_row.child(
                    row()
                        .key(format!("mod-loc-rm-{rk_rm}"))
                        .px(4.0)
                        .py(1.0)
                        .radius(4.0)
                        .hover(palette::UPDATE_AMBER_BG)
                        .on_press(move |s: &mut AppState| {
                            s.remove_custom_mod_root(&rk_rm);
                            s.reset_mod_list_scroll();
                        })
                        .child(text("×").font(typo::BADGE).color(palette::TEXT_MUTED)),
                );
            }
            tabs = tabs.child(tab_row);
        }
        Some(tabs)
    } else {
        None
    };

    let q_low = s.mod_search.text.trim().to_ascii_lowercase();
    let cmp_ascii_icase = |a: &str, b: &str| -> std::cmp::Ordering {
        a.bytes()
            .map(|c| c.to_ascii_lowercase())
            .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
    };
    let contains_icase = |hay: &str, needle_low: &str| -> bool {
        let nb = needle_low.as_bytes();
        if nb.is_empty() {
            return true;
        }
        let hb = hay.as_bytes();
        if hb.len() < nb.len() {
            return false;
        }
        hb.windows(nb.len())
            .any(|w| w.iter().zip(nb).all(|(a, b)| a.to_ascii_lowercase() == *b))
    };

    // Filter & sort lightweight indices ONLY (zero per-frame DisplayMod cloning for off-screen rows).
    let mut visible_indices: Vec<usize> = if showing_local {
        game.local_mods
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                let tab_ok = match s.mod_root_filter.as_deref() {
                    Some(rk) => m.root_key == rk,
                    None => true,
                };
                if !tab_ok {
                    return false;
                }
                if q_low.is_empty() {
                    true
                } else {
                    let author = if m.staged_id.is_some() {
                        "staged archive"
                    } else {
                        "local / nexus"
                    };
                    contains_icase(&m.name, &q_low)
                        || contains_icase(author, &q_low)
                        || contains_icase(&m.root_label, &q_low)
                        || contains_icase(&m.rel_location, &q_low)
                }
            })
            .map(|(i, _)| i)
            .collect()
    } else {
        game.mods
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                let tab_ok = match s.workshop_filter {
                    WorkshopFilter::Installed => m.installed,
                    WorkshopFilter::Discover => true,
                    WorkshopFilter::Local => true,
                };
                if !tab_ok {
                    return false;
                }
                if q_low.is_empty() {
                    true
                } else {
                    contains_icase(&m.title, &q_low)
                        || contains_icase(&m.author, &q_low)
                        || contains_icase(&m.category, &q_low)
                }
            })
            .map(|(i, _)| i)
            .collect()
    };

    if showing_local {
        match s.mod_sort {
            ModSort::Recent => visible_indices.sort_by(|&a, &b| {
                game.local_mods[b]
                    .modified_ts
                    .cmp(&game.local_mods[a].modified_ts)
                    .then_with(|| cmp_ascii_icase(&game.local_mods[a].name, &game.local_mods[b].name))
            }),
            ModSort::NameAsc => visible_indices.sort_by(|&a, &b| {
                cmp_ascii_icase(&game.local_mods[a].name, &game.local_mods[b].name)
            }),
            ModSort::NameDesc => visible_indices.sort_by(|&a, &b| {
                cmp_ascii_icase(&game.local_mods[b].name, &game.local_mods[a].name)
            }),
        }
    } else {
        match s.mod_sort {
            ModSort::Recent => visible_indices.sort_by(|&a, &b| {
                game.mods[b]
                    .updated_ts
                    .cmp(&game.mods[a].updated_ts)
                    .then_with(|| cmp_ascii_icase(&game.mods[a].title, &game.mods[b].title))
            }),
            ModSort::NameAsc => visible_indices.sort_by(|&a, &b| {
                cmp_ascii_icase(&game.mods[a].title, &game.mods[b].title)
            }),
            ModSort::NameDesc => visible_indices.sort_by(|&a, &b| {
                cmp_ascii_icase(&game.mods[b].title, &game.mods[a].title)
            }),
        }
    }
    let materialize = |idx: usize| -> DisplayMod {
        if showing_local {
            local_mod_to_display(&game.local_mods[idx])
        } else {
            workshop_mod_to_display(&game.mods[idx])
        }
    };

    let mut sort_tabs = row().gap(8.0).center_y();
    for (srt, lbl) in [
        (ModSort::Recent, "RECENT"),
        (ModSort::NameAsc, "A–Z"),
        (ModSort::NameDesc, "Z–A"),
    ] {
        let on = s.mod_sort == srt;
        sort_tabs = sort_tabs.child(
            col()
                .key(format!("mod-sort-{lbl}"))
                .px(4.0)
                .py(2.0)
                .gap(2.0)
                .radius(4.0)
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| {
                    s.mod_sort = srt;
                    s.reset_mod_list_scroll();
                })
                .child(
                    text(lbl)
                        .font(typo::BADGE)
                        .color(if on { gp.primary } else { palette::TEXT_MUTED }),
                )
                .child(el().w_full().h(1.5).fill(if on {
                    gp.primary
                } else {
                    Color::TRANSPARENT
                })),
        );
    }

    let filter_bar = row()
        .key("mod-filter-bar")
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .h(32.0)
                .px(10.0)
                .gap(7.0)
                .center_y()
                .radius(7.0)
                .fill(gp.glass_strong)
                .border(1.0, palette::HAIRLINE_SOFT)
                .child(svg(&icons::SEARCH, 12.0, palette::TEXT_MUTED))
                .child(
                    text_input(&s.mod_search, typo::MONO_SM)
                        .key("mod-search-input")
                        .single_line()
                        .w_full()
                        .color(palette::TEXT)
                        .placeholder("Filter mods by name or author…", palette::TEXT_MUTED)
                        .on_edit(|s: &mut AppState| &mut s.mod_search),
                ),
        )
        .child(sort_tabs);

    const MOD_ROW_H: f32 = 62.0;
    const MOD_ROW_GAP: f32 = 5.0;
    const MOD_ROW_STRIDE: f32 = MOD_ROW_H + MOD_ROW_GAP;

    let mut list = col().key("workshop-list").w_full().gap(MOD_ROW_GAP);
    if visible_indices.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(24.0)
                .gap(8.0)
                .child(
                    text("No mod folders detected yet.")
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text("Drop any Nexus mod folder, archive, or plugin into your Mods Folder above and click Rescan — toggle switches move mods in/out of .disabled/ instantly.")
                        .font(typo::BODY)
                        .color(palette::TEXT_MUTED)
                        .wrap(),
                ),
        );
    } else {
        // Sliding-window virtualization: lay out ONLY the visible ~28 mod cards (plus overscan)
        // instead of all 1,600+ cards every frame, keeping Tier 2 & overlays locked at 60 FPS.
        let total_mods = visible_indices.len();
        let scroll_y = f32::from_bits(s.mod_list_scroll_y.load(Ordering::Relaxed)).max(0.0);
        let overscan = 8usize;
        let first = ((scroll_y / MOD_ROW_STRIDE).floor() as usize)
            .saturating_sub(overscan)
            .min(total_mods);
        let window_len = 14usize + overscan * 2;
        let end = (first + window_len).min(total_mods);

        if first > 0 {
            let top_h = (first as f32 * MOD_ROW_STRIDE - MOD_ROW_GAP).max(0.0);
            list = list.child(el().w_full().h(top_h));
        }
        let window_mods: Vec<DisplayMod> = visible_indices[first..end]
            .iter()
            .map(|&idx| materialize(idx))
            .collect();
        for m in &window_mods {
            let mid = m.id;
            let selected = s.selected_mod_id == Some(mid);
            list = list.child(
                row()
                    .key(format!("ws-mod-{mid}"))
                    .w_full()
                    .h(MOD_ROW_H)
                    .px(14.0)
                    .gap(12.0)
                    .center_y()
                    .justify_between()
                    .radius(9.0)
                    .fill(if selected { gp.accent_soft } else { gp.glass })
                    .border(
                        1.0,
                        if selected {
                            gp.accent_border
                        } else {
                            palette::HAIRLINE_SOFT
                        },
                    )
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| s.selected_mod_id = Some(mid))
                    .on_double_press(move |s: &mut AppState| {
                        s.selected_mod_id = Some(mid);
                        s.mod_page_open = true;
                    })
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(
                                        text(m.title.clone())
                                            .font(typo::ROW_TITLE_ACTIVE)
                                            .color(palette::TEXT)
                                            .truncate(),
                                    )
                                    .child(svg(&icons::STAR, 10.0, palette::UPDATE_AMBER))
                                    .child(
                                        text(m.rating.clone())
                                            .font(typo::MONO_SM)
                                            .color(palette::UPDATE_AMBER),
                                    ),
                            )
                            .child(
                                text(if m.subscribers > 0 {
                                    format!(
                                        "{}  ·  by {}  ·  {} MB  ·  Updated {}",
                                        m.category, m.author, m.size_mb, m.updated_label
                                    )
                                } else if !m.location_tag.is_empty() {
                                    format!(
                                        "{}  ·  {}  ·  {} MB  ·  {}",
                                        m.category, m.location_tag, m.size_mb, m.updated_label
                                    )
                                } else {
                                    format!(
                                        "{}  ·  by {}  ·  {} MB",
                                        m.category, m.author, m.size_mb
                                    )
                                })
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED)
                                .truncate(),
                            ),
                    )
                    .child(if m.installed {
                        row()
                            .gap(10.0)
                            .center_y()
                            .child(
                                row()
                                    .key(format!("mod-toggle-{mid}"))
                                    .on_press(move |s: &mut AppState| s.toggle_mod(mid))
                                    .child(toggle_pill(m.enabled, palette::PLAYABLE_GREEN)),
                            )
                            .child(
                                row()
                                    .key(format!("mod-uninst-{mid}"))
                                    .padding(6.0)
                                    .radius(6.0)
                                    .hover(palette::DANGER_RED_BG)
                                    .on_press(move |s: &mut AppState| {
                                        s.uninstall_mod(mid);
                                        s.reset_mod_list_scroll();
                                    })
                                    .child(svg(&icons::TRASH, 12.0, palette::DANGER_RED)),
                            )
                    } else {
                        row()
                            .key(format!("mod-inst-{mid}"))
                            .px(11.0)
                            .py(5.0)
                            .gap(5.0)
                            .center_y()
                            .radius(6.0)
                            .fill(gp.primary)
                            .on_press(move |s: &mut AppState| s.install_mod(mid))
                            .child(svg(&icons::PLUS, 10.0, gp.accent_ink))
                            .child(text("Install").font(typo::BADGE).color(gp.accent_ink))
                    }),
            );
        }
        let rem = total_mods.saturating_sub(end);
        if rem > 0 {
            let bot_h = (rem as f32 * MOD_ROW_STRIDE - MOD_ROW_GAP).max(0.0);
            list = list.child(el().w_full().h(bot_h));
        }
    }

    let active_mod: Option<DisplayMod> = s
        .selected_mod_id
        .and_then(|id| {
            if showing_local {
                game.local_mods
                    .iter()
                    .find(|m| m.id == id)
                    .map(local_mod_to_display)
            } else {
                game.mods
                    .iter()
                    .find(|m| m.id == id)
                    .map(workshop_mod_to_display)
            }
        })
        .or_else(|| visible_indices.first().map(|&idx| materialize(idx)))
        .or_else(|| {
            if showing_local {
                game.local_mods.first().map(local_mod_to_display)
            } else {
                game.mods.first().map(workshop_mod_to_display)
            }
        });

    let inspector = if let Some(ref m) = active_mod {
        let mid = m.id;
        col()
            .key("workshop-inspector")
            .grow(0.85)
            .h_full()
            .min_w(0.0)
            .gap(12.0)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(text(m.category.clone()).font(typo::BADGE).color(gp.primary))
                    .child(text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED))
                    .child(svg(&icons::STAR, 11.0, palette::UPDATE_AMBER))
                    .child(
                        text(m.rating.clone())
                            .font(typo::MONO_SM)
                            .color(palette::UPDATE_AMBER),
                    )
                    .child(text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED))
                    .child(
                        text(format!("{} MB", m.size_mb))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY),
                    ),
            )
            .child(
                text(m.title.clone())
                    .font(typo::STAT_BIG)
                    .color(palette::TEXT)
                    .wrap(),
            )
            .child(
                text(if m.subscribers > 0 || m.views > 0 {
                    format!(
                        "by {}  ·  {} Views  ·  {} Favorites  ·  Updated {}",
                        m.author,
                        format_players(m.views),
                        format_players(m.favorited),
                        m.updated_label
                    )
                } else {
                    format!("Author: {}  ·  ID {}", m.author, m.id)
                })
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .truncate(),
            )
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(
                text(m.summary.clone())
                    .font(typo::BODY)
                    .color(palette::TEXT_SECONDARY)
                    .wrap(),
            )
            .child(
                row()
                    .key("btn-open-mod-page")
                    .w_full()
                    .h(38.0)
                    .px(14.0)
                    .gap(8.0)
                    .center_y()
                    .justify_between()
                    .radius(8.0)
                    .fill(gp.glass_strong)
                    .border(1.0, gp.secondary.alpha(0.45))
                    .hover(gp.accent_soft)
                    .on_press(|s: &mut AppState| s.mod_page_open = true)
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(svg(&icons::GLOBE, 13.0, gp.secondary))
                            .child(
                                text("Open Mod Page & Guide")
                                    .font(typo::BUTTON)
                                    .color(palette::TEXT),
                            ),
                    )
                    .child(svg(&icons::EXTERNAL, 11.0, gp.secondary)),
            )
            .child(spacer())
            .child(if m.installed {
                row()
                    .gap(10.0)
                    .child(
                        row()
                            .key("insp-toggle-mod")
                            .h(40.0)
                            .px(16.0)
                            .gap(8.0)
                            .center_y()
                            .radius(8.0)
                            .fill(gp.accent_soft)
                            .border(1.0, gp.accent_border)
                            .on_press(move |s: &mut AppState| s.toggle_mod(mid))
                            .child(svg(
                                if m.enabled {
                                    &icons::CHECK
                                } else {
                                    &icons::PLAY
                                },
                                12.0,
                                gp.primary,
                            ))
                            .child(
                                text(if m.enabled {
                                    if !showing_local {
                                        "Enabled (Workshop)"
                                    } else if m.is_staged {
                                        "Deployed (Hardlink Staged)"
                                    } else {
                                        "Enabled in Mods Folder"
                                    }
                                } else if !showing_local {
                                    "Disabled — Enable"
                                } else if m.is_staged {
                                    "Undeployed (Staged) — Enable"
                                } else {
                                    "Staged in .disabled/ — Enable"
                                })
                                .font(typo::BUTTON)
                                .color(gp.primary),
                            ),
                    )
                    .child(
                        row()
                            .key("insp-uninstall-mod")
                            .h(40.0)
                            .px(14.0)
                            .gap(7.0)
                            .center_y()
                            .radius(8.0)
                            .fill(palette::DANGER_RED_BG)
                            .border(1.0, palette::DANGER_RED.alpha(0.5))
                            .on_press(move |s: &mut AppState| s.uninstall_mod(mid))
                            .child(svg(&icons::TRASH, 12.0, palette::DANGER_RED))
                            .child(
                                text("Uninstall")
                                    .font(typo::BUTTON)
                                    .color(palette::DANGER_RED),
                            ),
                    )
            } else {
                row()
                    .key("insp-install-mod")
                    .h(42.0)
                    .px(22.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(gp.primary)
                    .on_press(move |s: &mut AppState| s.install_mod(mid))
                    .child(svg(&icons::DOWNLOAD, 13.0, gp.accent_ink))
                    .child(
                        text(format!("Install Mod ({} MB)", m.size_mb))
                            .font(typo::CTA_LARGE)
                            .color(gp.accent_ink),
                    )
            })
    } else {
        col().grow(0.85).child(
            text("Select a mod entry to inspect details.")
                .font(typo::BODY)
                .color(palette::TEXT_MUTED),
        )
    };

    let mut left_col = col()
        .grow(1.15)
        .max_w(680.0)
        .min_h(0.0)
        .gap(10.0);
    if let Some(strip) = location_strip {
        left_col = left_col.child(strip);
    }
    let mod_scroll_y = s.mod_list_scroll_y.clone();
    let mod_scroll_row = s.mod_list_scroll_row.clone();
    let mod_scroll_dirty = s.mod_list_scroll_dirty.clone();
    let mod_waker = std::sync::Arc::clone(&s.worker_waker);
    left_col = left_col.child(filter_bar).child(
        super::attach_smooth_scroll(list, "workshop-list-scroll", false)
            .chain_scroll_offset(move |pos: ScrollPos| {
                let y = pos.offset[1].max(0.0);
                mod_scroll_y.store(y.to_bits(), Ordering::Relaxed);
                let row = (y / MOD_ROW_STRIDE) as u32;
                if mod_scroll_row.swap(row, Ordering::Relaxed) != row {
                    mod_scroll_dirty.store(true, Ordering::Relaxed);
                    if let Ok(g) = mod_waker.lock() {
                        if let Some(ref w) = *g {
                            w();
                        }
                    }
                }
            })
            .grow(1.0)
            .min_h(0.0),
    );

    let mut body = col()
        .key("tab-workshop-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(6.0)
        .gap(14.0)
        .transition(Transition::scale(0.99))
        .child(top_bar);

    if let Some(bisect) = s.active_bisect_for_selected() {
        let status_line = match bisect.phase {
            crate::mod_manager::BisectPhase::Testing => format!(
                "MOD BISECTOR ACTIVE  ·  Step {}  ·  {} off / {} active  ·  {} pinned",
                bisect.step,
                bisect.disabled_half_count(),
                bisect.active_half_count(),
                bisect.pinned_count(),
            ),
            crate::mod_manager::BisectPhase::Verifying => format!(
                "MOD BISECTOR VERIFYING  ·  Testing {} suspect(s) alone with {} pinned baseline",
                bisect.suspect_count(),
                bisect.pinned_count(),
            ),
            crate::mod_manager::BisectPhase::Found => format!(
                "MOD BISECTOR READY  ·  Narrowed to {} suspect mod(s) — open to finish or verify",
                bisect.suspect_count(),
            ),
            crate::mod_manager::BisectPhase::PairwiseConflict => {
                "MOD BISECTOR  ·  Pairwise conflict detected — open to review or restore".to_string()
            }
            crate::mod_manager::BisectPhase::Setup => String::new(),
        };
        body = body.child(
            row()
                .key("active-bisect-banner")
                .w_full()
                .px(14.0)
                .py(9.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .radius(10.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.45))
                .child(
                    text(status_line)
                        .font(typo::MONO_SM)
                        .color(palette::UPDATE_AMBER)
                        .truncate(),
                )
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            row()
                                .key("btn-banner-resume-bisect")
                                .px(11.0)
                                .py(5.0)
                                .radius(6.0)
                                .fill(gp.primary)
                                .hover(gp.primary.alpha(0.88))
                                .on_press(|s: &mut AppState| s.open_mod_bisector())
                                .child(
                                    text("Open Bisector")
                                        .font(typo::BADGE)
                                        .color(gp.accent_ink),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-banner-restore-bisect")
                                .px(10.0)
                                .py(5.0)
                                .radius(6.0)
                                .fill(rgba(255, 255, 255, 10))
                                .border(1.0, palette::HAIRLINE)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.bisect_restore_original())
                                .child(
                                    text("Restore All")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT),
                                ),
                        ),
                ),
        );
    }

    body.child(
        row()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(28.0)
            .child(left_col)
            .child(el().w(1.0).h_full().fill(palette::HAIRLINE))
            .child(inspector),
    )
}

#[derive(Clone, Debug)]
struct DisplayMod {
    id: u64,
    title: String,
    author: String,
    category: String,
    rating: String,
    summary: String,
    size_mb: u32,
    subscribers: u32,
    favorited: u32,
    views: u32,
    updated_ts: u64,
    updated_label: String,
    installed: bool,
    enabled: bool,
    root_key: String,
    location_tag: String,
    is_staged: bool,
}

fn local_mod_to_display(lm: &crate::steam::LocalModEntry) -> DisplayMod {
    let is_staged = lm.staged_id.is_some();
    let category = if is_staged {
        format!("Staged · {}", lm.root_label)
    } else if !lm.root_label.is_empty() {
        lm.root_label.clone()
    } else if lm.is_dir {
        "Mod Folder".to_string()
    } else {
        "Mod File".to_string()
    };
    let summary = if is_staged {
        format!(
            "Hardlink-staged archive deployed to {}.\nToggling undeploys all files cleanly while keeping the pristine staged copy at {}.",
            lm.rel_location,
            lm.path.display()
        )
    } else {
        format!(
            "Managed locally in {} ({}).\nToggle moves this entry cleanly between the active folder and .disabled/ without deleting files.",
            lm.rel_location,
            lm.path.display()
        )
    };
    DisplayMod {
        id: lm.id,
        title: lm.name.clone(),
        author: if is_staged {
            "Staged Archive".to_string()
        } else {
            "Local / Nexus".to_string()
        },
        category,
        rating: if lm.enabled {
            "Active".to_string()
        } else {
            "Disabled".to_string()
        },
        summary,
        size_mb: lm.size_mb.max(1),
        subscribers: 0,
        favorited: 0,
        views: 0,
        updated_ts: lm.modified_ts,
        updated_label: if lm.modified_ts > 0 {
            crate::steam::format_relative_timestamp(lm.modified_ts)
        } else {
            "Local".to_string()
        },
        installed: true,
        enabled: lm.enabled,
        root_key: lm.root_key.clone(),
        location_tag: lm.rel_location.clone(),
        is_staged,
    }
}

fn workshop_mod_to_display(m: &crate::model::WorkshopMod) -> DisplayMod {
    DisplayMod {
        id: m.id,
        title: m.title.clone(),
        author: m.author.clone(),
        category: m.category.clone(),
        rating: m.rating.clone(),
        summary: m.summary.clone(),
        size_mb: m.size_mb,
        subscribers: m.subscribers,
        favorited: m.favorited,
        views: m.views,
        updated_ts: m.updated_ts,
        updated_label: m.updated_label.clone(),
        installed: m.installed,
        enabled: m.enabled,
        root_key: String::new(),
        location_tag: String::new(),
        is_staged: false,
    }
}

fn collect_display_mods(game: &crate::model::GameEntry, showing_local: bool) -> Vec<DisplayMod> {
    if showing_local {
        game.local_mods.iter().map(local_mod_to_display).collect()
    } else {
        game.mods.iter().map(workshop_mod_to_display).collect()
    }
}

/// Full In-App Mod Page Sheet (Screenshots banner, installation & load-order guide,
/// plus direct button to open external Steam Workshop / Nexus guide in browser).
fn mod_full_page_sheet(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let show_local_pill =
        game.workshop_supported && (!game.local_mods.is_empty() || game.mod_roots.len() >= 2);
    let showing_local = !game.workshop_supported || (show_local_pill && s.workshop_filter == WorkshopFilter::Local);
    let unified = collect_display_mods(game, showing_local);
    let Some(m) = s
        .selected_mod_id
        .and_then(|id| unified.iter().find(|m| m.id == id))
        .or_else(|| unified.first())
    else {
        return el();
    };
    let mid = m.id;

    let sheet = col()
        .key("mod-page-sheet")
        .w(780.0)
        .h(520.0)
        .padding(24.0)
        .gap(14.0)
        .radius(16.0)
        .fill(gp.glass_strong)
        .border_gradient(1.5, gp.primary.alpha(0.75), gp.tertiary.alpha(0.45))
        .backdrop_blur(22.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(svg(&icons::GLOBE, 15.0, gp.primary))
                        .child(
                            text(format!("{}  //  MOD PAGE & GUIDE", m.category.to_uppercase()))
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-mod-sheet")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.mod_page_open = false)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        // Preview Banner Showcase inside the Mod Page
        .child(
            el().w_full()
                .h(168.0)
                .radius(11.0)
                .clip_rounded(11.0)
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
                                (0.0, rgba(0, 0, 0, 35)),
                                (1.0, gp.bg_deep.alpha(0.92)),
                            ],
                        ),
                )
                .child(
                    col()
                        .pin(Some(18.0), None, Some(18.0), Some(14.0))
                        .gap(4.0)
                        .child(text(m.title.clone()).font(typo::STAT_BIG).color(palette::TEXT))
                        .child(
                            text(format!(
                                "by {}  ·  {} MB  ·  Rating {}",
                                m.author, m.size_mb, m.rating
                            ))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY),
                        ),
                ),
        )
        .child(
            col()
                .gap(8.0)
                .grow(1.0)
                .child(text("OVERVIEW & INSTALLATION GUIDE").font(typo::LABEL).color(gp.secondary))
                .child(
                    text(m.summary.clone())
                        .font(typo::BODY)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                )
                .child(
                    text(format!(
                        "Managed path: {}/{}\nDisabling moves this mod cleanly into .disabled/ without touching game files or requiring a reinstall.",
                        game.mods_dir, m.title
                    ))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .wrap(),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .key("btn-mod-external-browser")
                        .h(40.0)
                        .px(16.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(gp.accent_soft)
                        .on_press(move |s: &mut AppState| s.open_mod_external_page(mid))
                        .child(svg(&icons::EXTERNAL, 12.0, gp.secondary))
                        .child(
                            text("Open Full Screenshots & Guide in Browser")
                                .font(typo::BUTTON)
                                .color(palette::TEXT),
                        ),
                )
                .child(if m.installed {
                    row()
                        .gap(10.0)
                        .child(
                            row()
                                .h(40.0)
                                .px(16.0)
                                .center()
                                .radius(8.0)
                                .fill(gp.primary)
                                .on_press(move |s: &mut AppState| s.toggle_mod(mid))
                                .child(
                                    text(if m.enabled { "Disable Mod" } else { "Enable Mod" })
                                        .font(typo::BUTTON)
                                        .color(gp.accent_ink),
                                ),
                        )
                        .child(
                            row()
                                .h(40.0)
                                .px(14.0)
                                .gap(6.0)
                                .center_y()
                                .radius(8.0)
                                .fill(palette::DANGER_RED_BG)
                                .on_press(move |s: &mut AppState| s.uninstall_mod(mid))
                                .child(svg(&icons::TRASH, 12.0, palette::DANGER_RED))
                                .child(
                                    text("Uninstall")
                                        .font(typo::BUTTON)
                                        .color(palette::DANGER_RED),
                                ),
                        )
                } else {
                    row()
                        .h(40.0)
                        .px(20.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(gp.primary)
                        .on_press(move |s: &mut AppState| s.install_mod(mid))
                        .child(svg(&icons::DOWNLOAD, 12.0, gp.accent_ink))
                        .child(
                            text("Install Mod")
                                .font(typo::BUTTON)
                                .color(gp.accent_ink),
                        )
                }),
        );

    el().key("mod-sheet-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(5, 7, 11, 182))
        .center()
        .child(sheet)
}

/// Safe Uninstall Pre-Flight Modal:
/// Checks (1) Was the savefile synced to Steam Cloud? and (2) Will uninstallation delete local saves?
/// If unsynced & at risk, points the user directly to the save folder with a one-click Open button
/// so they can back it up before clicking Continue & Uninstall.
fn uninstall_confirm_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(prompt) = &s.uninstall_prompt else {
        return el();
    };
    let r = &prompt.report;
    let needs_backup = !r.is_synced && r.will_uninstall_delete_saves;
    let save_dir = r.primary_save_dir.clone();

    let (sync_label, sync_col) = if r.is_synced {
        ("YES — Steam Cloud Synced", palette::PLAYABLE_GREEN)
    } else {
        ("NO — Not Synced to Steam Cloud", palette::DANGER_RED)
    };
    let (wipe_label, wipe_col) = if r.will_uninstall_delete_saves {
        (
            "YES — Saves live inside Proton prefix / game folder and WILL be deleted",
            if r.is_synced {
                palette::UPDATE_AMBER
            } else {
                palette::DANGER_RED
            },
        )
    } else {
        (
            "NO — Saves live safely in Steam userdata / home directory",
            palette::PLAYABLE_GREEN,
        )
    };

    let mut card = col()
        .key("uninstall-guard-card")
        .w(600.0)
        .padding(24.0)
        .gap(14.0)
        .radius(14.0)
        .fill(gp.glass_strong)
        .border_gradient(
            1.5,
            if needs_backup {
                palette::DANGER_RED
            } else {
                gp.primary.alpha(0.75)
            },
            gp.secondary.alpha(0.45),
        )
        .backdrop_blur(22.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(svg(
                            &icons::TRASH,
                            16.0,
                            if needs_backup {
                                palette::DANGER_RED
                            } else {
                                gp.primary
                            },
                        ))
                        .child(
                            text(format!(
                                "UNINSTALL {} ({:.1} GB)",
                                prompt.title.to_uppercase(),
                                prompt.storage_gb
                            ))
                            .font(typo::LABEL)
                            .color(if needs_backup {
                                palette::DANGER_RED
                            } else {
                                gp.primary
                            }),
                        ),
                )
                .child(
                    row()
                        .key("close-uninstall-modal")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.uninstall_prompt = None)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        // Check 1: Cloud Sync Status
        .child(
            col()
                .gap(4.0)
                .child(
                    text("1. WAS THE SAVE FILE SYNCED TO STEAM CLOUD?")
                        .font(typo::LABEL)
                        .color(palette::TEXT_MUTED),
                )
                .child(text(sync_label).font(typo::ROW_TITLE_ACTIVE).color(sync_col))
                .child(
                    text(r.detail_note.clone())
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        // Check 2: Will uninstall delete it?
        .child(
            col()
                .gap(4.0)
                .child(
                    text("2. WILL UNINSTALLATION DELETE LOCAL SAVE FILES?")
                        .font(typo::LABEL)
                        .color(palette::TEXT_MUTED),
                )
                .child(text(wipe_label).font(typo::ROW_TITLE_ACTIVE).color(wipe_col)),
        );

    if needs_backup || r.will_uninstall_delete_saves {
        let dir_for_btn = save_dir.clone();
        card = card.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(10.0)
                .radius(10.0)
                .fill(if needs_backup {
                    palette::DANGER_RED_BG
                } else {
                    rgba(0, 0, 0, 55)
                })
                .border(
                    1.0,
                    if needs_backup {
                        palette::DANGER_RED.alpha(0.6)
                    } else {
                        palette::HAIRLINE
                    },
                )
                .child(
                    text(if needs_backup {
                        "BACKUP RECOMMENDED BEFORE CONTINUING"
                    } else {
                        "LOCAL SAVE LOCATION (VERIFIED SYNCED)"
                    })
                    .font(typo::LABEL)
                    .color(if needs_backup {
                        palette::DANGER_RED
                    } else {
                        gp.secondary
                    }),
                )
                .child(
                    text(save_dir)
                        .font(typo::MONO_SM)
                        .color(palette::TEXT)
                        .w_full()
                        .min_w(0.0)
                        .truncate_middle(),
                )
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            row()
                                .key("btn-snapshot-uninstall-saves")
                                .px(14.0)
                                .py(7.0)
                                .gap(7.0)
                                .center_y()
                                .radius(7.0)
                                .fill(gp.accent_soft)
                                .border(1.0, gp.primary.alpha(0.75))
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.snapshot_uninstall_prompt_saves())
                                .child(svg(&icons::DOWNLOAD, 13.0, gp.primary))
                                .child(
                                    text("Snapshot Saves (.tar.gz)")
                                        .font(typo::BUTTON)
                                        .color(gp.primary),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-open-backup-saves")
                                .px(14.0)
                                .py(7.0)
                                .gap(8.0)
                                .center_y()
                                .radius(7.0)
                                .fill(gp.glass_strong)
                                .border(1.0, palette::HAIRLINE)
                                .hover(gp.accent_soft)
                                .on_press(move |s: &mut AppState| {
                                    s.open_folder(&dir_for_btn, "save folder for backup")
                                })
                                .child(svg(&icons::FOLDER, 13.0, palette::TEXT_SECONDARY))
                                .child(
                                    text("Open Save Folder")
                                        .font(typo::BUTTON)
                                        .color(palette::TEXT),
                                )
                                .child(svg(&icons::EXTERNAL, 11.0, palette::TEXT_SECONDARY)),
                        ),
                ),
        );
    }

    card = card
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .justify_end()
                .gap(10.0)
                .child(
                    row()
                        .key("btn-cancel-uninstall")
                        .h(40.0)
                        .px(16.0)
                        .center()
                        .radius(8.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.uninstall_prompt = None)
                        .child(text("Cancel").font(typo::BUTTON).color(palette::TEXT)),
                )
                .child(
                    row()
                        .key("btn-confirm-uninstall")
                        .h(40.0)
                        .px(18.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(palette::DANGER_RED)
                        .hover(palette::DANGER_RED.alpha(0.85))
                        .on_press(|s: &mut AppState| s.confirm_uninstall_game())
                        .child(svg(&icons::TRASH, 13.0, rgba(10, 12, 16, 255)))
                        .child(
                            text(if needs_backup {
                                "I Backed Up — Continue & Delete Game"
                            } else {
                                "Continue & Uninstall"
                            })
                            .font(typo::BUTTON)
                            .color(rgba(10, 12, 16, 255)),
                        ),
                ),
        );

    el().key("uninstall-guard-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(5, 7, 11, 190))
        .center()
        .child(card)
}

/// Tab 3: Achievements View — every achievement displays its 48x48 artwork/symbol emblem box
/// and a visual effect scaled by global rarity (<10% Mythic, <25% Epic, <50% Rare, >=50% Normal).
fn achievements_tab(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let total = game.achievements.len();
    let unlocked = game.unlocked_count();
    let pct = if total == 0 {
        0.0
    } else {
        unlocked as f32 / total as f32
    };

    let bar_w = 320.0;
    let fill_w = (bar_w * pct).clamp(4.0, bar_w);

    let summary_bar = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(svg(&icons::TROPHY, 18.0, gp.primary))
                .child(
                    text(format!("{:.0}%", pct * 100.0))
                        .font(typo::STAT_BIG)
                        .color(gp.primary),
                )
                .child(
                    text(format!("{unlocked} of {total} Achievements Unlocked"))
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::TEXT),
                ),
        )
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(
                    text("<10% Mythic   ·   <25% Epic   ·   <50% Rare")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    el().w(bar_w)
                        .h(6.0)
                        .radius(3.0)
                        .fill(palette::HAIRLINE)
                        .clip_rounded(3.0)
                        .child(
                            el().w(fill_w)
                                .h(6.0)
                                .radius(3.0)
                                .linear_gradient(
                                    90.0,
                                    [(0.0, gp.primary), (1.0, gp.secondary)],
                                ),
                        ),
                ),
        );

    let mut list = col().w_full().gap(10.0);
    for pair in game.achievements.chunks(2) {
        let mut r = row().w_full().gap(12.0);
        for a in pair {
            r = r.child(achievement_card_full(a, gp));
        }
        if pair.len() == 1 {
            r = r.child(el().grow(1.0).min_w(0.0));
        }
        list = list.child(r);
    }

    let ach_scroll_y = s.ach_scroll_y.clone();
    col()
        .key("tab-achievements-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(6.0)
        .gap(14.0)
        .transition(Transition::scale(0.99))
        .child(summary_bar)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            super::attach_smooth_scroll(list, "ach-list-scroll", false)
                .chain_scroll_offset(move |pos: ScrollPos| {
                    ach_scroll_y.store(pos.offset[1].to_bits(), Ordering::Relaxed);
                })
                .grow(1.0)
                .min_h(0.0),
        )
}

fn achievement_card_compact(a: &Achievement, gp: GamePalette) -> El {
    let tier = a.rarity_tier();
    let emblem_inner = if let Some(emblem) = &a.emblem {
        el().w_full().h_full().pixels_fit(emblem, SurfaceFit::Fill)
    } else {
        el().w_full()
            .h_full()
            .center()
            .child(svg(&icons::TROPHY, 16.0, rarity_accent_color(tier, gp)))
    };
    let emblem_box = el()
        .size(34.0, 34.0)
        .radius(7.0)
        .clip_rounded(7.0)
        .border(1.0, rarity_accent_color(tier, gp).alpha(0.55))
        .child(emblem_inner);

    row()
        .w_full()
        .py(4.0)
        .px(8.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .radius(8.0)
        .fill(Color::TRANSPARENT)
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(emblem_box)
                .child(
                    text(a.title.clone())
                        .font(typo::ROW_TITLE)
                        .color(if a.unlocked {
                            palette::TEXT
                        } else {
                            palette::TEXT_MUTED
                        }),
                ),
        )
        .child(
            text(format!("{:.1}%", a.rarity_pct))
                .font(typo::MONO_SM)
                .color(rarity_accent_color(tier, gp)),
        )
}

/// Full achievement card with 48x48 artwork/emblem box and 4-tier rarity visual effects:
/// - `<10%`: Golden prismatic gradient fill + top-lit gold border + aura shadow + sparkle crest
/// - `<25%`: Amethyst-violet shimmer gradient + violet border + soft violet glow
/// - `<50%`: Electric-cyan border gradient + subtle cyan glow
/// - `>=50%`: Clean normal card, no special effect
fn achievement_card_full(a: &Achievement, gp: GamePalette) -> El {
    let tier = a.rarity_tier();
    let accent = rarity_accent_color(tier, gp);

    let emblem_inner = if let Some(emblem) = &a.emblem {
        el().w_full()
            .h_full()
            .pixels_fit(emblem, SurfaceFit::Fill)
            .opacity(if a.unlocked { 1.0 } else { 0.48 })
    } else {
        el().w_full()
            .h_full()
            .center()
            .child(svg(&icons::TROPHY, 20.0, accent))
    };
    let emblem_box = el()
        .size(48.0, 48.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .border(
            1.5,
            if a.unlocked {
                accent.alpha(0.80)
            } else {
                palette::HAIRLINE
            },
        )
        .child(emblem_inner);

    let mut right_meta = col().gap(4.0).items_end();
    if let Some(badge) = tier.badge_text() {
        right_meta = right_meta.child(
            row()
                .px(8.0)
                .py(2.5)
                .gap(5.0)
                .center_y()
                .radius(999.0)
                .fill(accent.alpha(0.18))
                .border(1.0, accent.alpha(0.50))
                .child(if matches!(tier, RarityTier::MythicUnder10) {
                    svg(&icons::SPARKLE, 10.0, accent)
                } else {
                    svg(&icons::TROPHY, 10.0, accent)
                })
                .child(text(badge).font(typo::BADGE).color(accent)),
        );
    }
    right_meta = right_meta.child(
        text(format!(
            "{}  ·  {:.1}%",
            if a.unlocked { "UNLOCKED" } else { "LOCKED" },
            a.rarity_pct
        ))
        .font(typo::MONO_SM)
        .color(if a.unlocked {
            palette::TEXT_SECONDARY
        } else {
            palette::TEXT_MUTED
        }),
    );

    // Uniform default glass card background across all tiers (avoids yellow-on-yellow clash);
    // only the compact rarity badge & emblem border carry the Mythic/Epic/Rare accent.
    let card = row()
        .key(format!("ach-full-{}", a.id))
        .grow(1.0)
        .min_w(0.0)
        .px(13.0)
        .py(10.0)
        .gap(12.0)
        .center_y()
        .justify_between()
        .radius(10.0)
        .fill(gp.glass)
        .border(1.0, palette::HAIRLINE_SOFT);

    card.child(
        row()
            .gap(14.0)
            .center_y()
            .grow(1.0)
            .min_w(0.0)
            .child(emblem_box)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        text(a.title.clone())
                            .font(typo::ROW_TITLE_ACTIVE)
                            .color(if a.unlocked {
                                palette::TEXT
                            } else {
                                palette::TEXT_MUTED
                            })
                            .truncate(),
                    )
                    .child(
                        text(a.desc.clone())
                            .font(typo::BODY)
                            .color(palette::TEXT_SECONDARY)
                            .wrap(),
                    ),
            ),
    )
    .child(right_meta)
}

fn rarity_accent_color(tier: RarityTier, gp: GamePalette) -> Color {
    match tier {
        RarityTier::MythicUnder10 => palette::RARITY_MYTHIC_GOLD,
        RarityTier::EpicUnder25 => palette::RARITY_EPIC_VIOLET,
        RarityTier::RareUnder50 => palette::RARITY_RARE_CYAN,
        RarityTier::Common => gp.primary,
    }
}

fn editorial_row(
    key: &'static str,
    label: &'static str,
    value: String,
    accent: Color,
    trailing_icon: Option<&'static rune::Icon>,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    let mut val_row = row()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(7.0)
        .center_y()
        .justify_end()
        .child(
            text(value)
                .font(typo::MONO_SM)
                .color(accent)
                .min_w(0.0)
                .shrink()
                .truncate(),
        );
    if let Some(ic) = trailing_icon {
        val_row = val_row.child(svg(ic, 12.0, accent));
    }

    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(
            row()
                .w_full()
                .min_w(0.0)
                .py(6.0)
                .px(8.0)
                .gap(16.0)
                .center_y()
                .justify_between()
                .radius(7.0)
                .clip_rounded(7.0)
                .hover(palette::HOVER_WHITE)
                .press(palette::PRESS_WHITE)
                .on_press(on_press)
                .child(text(label).font(typo::ROW_TITLE).color(palette::TEXT))
                .child(val_row),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
}

fn stat_column(label: &'static str, value: String, color: Color) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(text(label).font(typo::LABEL).color(palette::TEXT_MUTED))
        .child(text(value).font(typo::STAT_MED).color(color).truncate())
}

fn toggle_pill(on: bool, accent: Color) -> El {
    let (w, h, k) = (34.0, 18.0, 14.0);
    el().size(w, h)
        .radius(h / 2.0)
        .fill(if on { accent } else { palette::HAIRLINE })
        .child(
            el().size(k, k)
                .absolute(if on { w - k - 2.0 } else { 2.0 }, 2.0)
                .radius(k / 2.0)
                .fill(palette::TEXT),
        )
}
