use crate::model::{
    AppState, CloudStatus, DetailTab, EngineMode, InstallState, WorkshopFilter, format_players,
};
use crate::theme::{GamePalette, palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{
    Color, El, ScrollSpec, Spring, SurfaceFit, Transition, col, el, row, spacer, text, text_input,
};

/// Expanded Game Detail View (Option A):
/// - Full-screen shared-element hero background (`El::matched`) with light blur (`4.5`)
///   and a translucent directional gradient so the artwork remains clearly visible.
/// - Hero Horizon: Official `logo.png` (or bold display title) + large primary Action Ribbon
///   (`Play (0 MB Shim)`, `Play (Official)`, `Update / Install`, `Online / Offline`, `Uninstall`).
/// - Fluid underline tab strip (`Overview & Runtime` | `Workshop & Mods` | `Achievements`)
///   with open borderless layouts below.
pub fn view(s: &AppState) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let gp = game.palette;
    let hero_id = format!("hero-{}", game.appid);

    // 1. Full-screen shared-element hero backdrop — light blur so artwork is clearly visible
    let hero_bg = el()
        .key(hero_id.as_str())
        .matched(hero_id.as_str())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&game.banner, SurfaceFit::Fill)
                .blur(4.5),
        );

    // 2. See-through directional vignette: transparent at the top so the hero shines through,
    //    deepening smoothly into the game-tinted obsidian base behind the lower tab content.
    let scrim = el()
        .key("tier2-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            180.0,
            [
                (0.0, gp.bg_deep.alpha(0.32)),
                (0.34, gp.bg_deep.alpha(0.54)),
                (0.58, gp.bg_deep.alpha(0.84)),
                (1.0, gp.bg_deep.alpha(0.95)),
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
                .child(text("←  Library").font(typo::BUTTON).color(palette::TEXT))
                .child(text("Esc").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
        )
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    row()
                        .px(12.0)
                        .py(6.0)
                        .radius(999.0)
                        .fill(gp.glass_strong)
                        .backdrop_blur(14.0)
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
                ),
        );

    let hero_header = hero_action_stage(s, idx, gp);
    let tabs_bar = detail_tabs_strip(s, gp);

    let tab_content = match s.detail_tab {
        DetailTab::Overview => overview_tab(s, idx, gp),
        DetailTab::Workshop => workshop_tab(s, gp),
        DetailTab::Achievements => achievements_tab(s, gp),
    };

    let mut foreground = col()
        .key("tier2-fg")
        .w_full()
        .h_full()
        .px(28.0)
        .py(20.0)
        .gap(14.0);

    if let Some(strip) = top_strip(s) {
        foreground = foreground.child(strip);
    }

    foreground = foreground
        .child(nav_bar)
        .child(hero_header)
        .child(tabs_bar)
        .child(tab_content);

    el().key("tier2-root")
        .w_full()
        .h_full()
        .child(hero_bg)
        .child(scrim)
        .child(foreground)
}

fn hero_action_stage(s: &AppState, idx: usize, gp: GamePalette) -> El {
    let game = s.selected_game();
    let shim_ok = matches!(game.engine_mode, EngineMode::ShimZeroMb);
    let queue_pos = s.queue_position(game.appid);

    let title_el = if let Some(logo) = &game.logo {
        el().w(330.0)
            .h(118.0)
            .pixels_fit(logo, SurfaceFit::Fit)
    } else {
        text(game.title)
            .font(typo::DETAIL_DISPLAY)
            .color(palette::TEXT)
    };

    // Large, tactile primary action ribbon
    let mut ribbon = row().key("detail-action-ribbon").w_full().gap(12.0).center_y();

    if game.is_installed() {
        let shim_btn = row()
            .key("btn-play-shim")
            .h(46.0)
            .px(24.0)
            .gap(10.0)
            .center_y()
            .radius(10.0)
            .fill(if shim_ok { gp.accent } else { gp.glass_strong })
            .border(
                1.0,
                if shim_ok {
                    gp.accent
                } else {
                    palette::HAIRLINE
                },
            )
            .hover(if shim_ok {
                gp.accent.alpha(0.88)
            } else {
                palette::HOVER_WHITE
            })
            .press(palette::PRESS_WHITE)
            .on_press(move |s: &mut AppState| {
                if matches!(s.games[idx].engine_mode, EngineMode::ShimZeroMb) {
                    s.launch_game(idx, false);
                } else {
                    s.toast("Protected by Anti-Cheat — launching via Official Steam".into());
                    s.launch_game(idx, true);
                }
            })
            .child(
                text("▶   Play (Shim)")
                    .font(typo::CTA_LARGE)
                    .color(if shim_ok {
                        gp.accent_ink
                    } else {
                        palette::TEXT_MUTED
                    }),
            )
            .child(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(rgba(0, 0, 0, 42))
                    .child(
                        text("0 MB")
                            .font(typo::BADGE)
                            .color(if shim_ok {
                                gp.accent_ink
                            } else {
                                palette::TEXT_MUTED
                            }),
                    ),
            );

        let official_btn = row()
            .key("btn-play-official")
            .h(46.0)
            .px(20.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(gp.glass_strong)
            .border(1.0, palette::HAIRLINE)
            .backdrop_blur(14.0)
            .hover(gp.accent_soft)
            .press(palette::PRESS_WHITE)
            .on_press(move |s: &mut AppState| s.launch_game(idx, true))
            .child(
                text("▶   Play (Steam)")
                    .font(typo::CTA_LARGE)
                    .color(palette::TEXT),
            );

        ribbon = ribbon.child(shim_btn).child(official_btn);
    }

    if !matches!(game.install_state, InstallState::Playable) {
        let (dl_label, dl_bg, dl_fg) = match (game.install_state, queue_pos) {
            (_, Some(0)) => (
                if s.downloads_paused {
                    "▶   Resume Download"
                } else {
                    "⏸   Downloading (current)"
                },
                gp.accent_soft,
                gp.accent,
            ),
            (_, Some(_)) => ("Queued in Top Bar", palette::UPDATE_AMBER_BG, palette::UPDATE_AMBER),
            (InstallState::UpdateRequired { .. }, None) => {
                ("▲   Update Game", palette::UPDATE_AMBER, rgba(10, 12, 16, 255))
            }
            (InstallState::Uninstalled { install_mb }, None) => (
                if install_mb > 1024 {
                    "↓   Install Game"
                } else {
                    "↓   Install"
                },
                gp.accent,
                gp.accent_ink,
            ),
            (InstallState::Playable, None) => ("", Color::TRANSPARENT, palette::TEXT),
        };

        ribbon = ribbon.child(
            row()
                .key("btn-queue-update")
                .h(46.0)
                .px(22.0)
                .center()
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
                .child(text(dl_label).font(typo::CTA_LARGE).color(dl_fg)),
        );
    }

    // Online / Offline pill toggle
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
                s.offline_mode = !s.offline_mode;
                s.toast(if s.offline_mode {
                    "Switched to Offline Mode".into()
                } else {
                    "Switched to Online Mode".into()
                });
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

    // Uninstall button for installed games
    if game.is_installed() {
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
        .pt(8.0)
        .pb(4.0)
        .gap(14.0)
        .child(title_el)
        .child(ribbon)
}

fn detail_tabs_strip(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let mods_label = format!("Workshop & Mods  ({})", game.mods.len());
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
            .on_press(move |s: &mut AppState| s.detail_tab = tab)
            .child(
                row()
                    .px(4.0)
                    .child(
                        text(label)
                            .font(typo::TAB_TITLE)
                            .color(if active { palette::TEXT } else { palette::TEXT_MUTED }),
                    ),
            )
            .child(
                el().w_full()
                    .h(2.5)
                    .radius(2.0)
                    .fill(if active { gp.accent } else { Color::TRANSPARENT })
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
                .child(tab_btn("tab-overview", "Overview & Runtime".into(), DetailTab::Overview))
                .child(tab_btn("tab-workshop", mods_label, DetailTab::Workshop))
                .child(tab_btn("tab-achievements", ach_label, DetailTab::Achievements)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE))
}

/// Tab 1: Overview & Runtime — open 2-column editorial layout (no boxes inside boxes).
fn overview_tab(s: &AppState, idx: usize, gp: GamePalette) -> El {
    let game = s.selected_game();

    // Left Column: Runtime & Launch Configuration
    let mut left = col()
        .key("overview-left")
        .grow(1.1)
        .h_full()
        .min_w(0.0)
        .gap(12.0)
        .child(
            text("RUNTIME & LAUNCH CONFIGURATION")
                .font(typo::LABEL)
                .color(gp.accent),
        );

    // 1. Launch Arguments (inline editor when active)
    if s.editing_launch_opts {
        left = left.child(
            col()
                .key("launch-opts-editor")
                .w_full()
                .py(10.0)
                .gap(8.0)
                .child(
                    text("EDIT START COMMANDS")
                        .font(typo::LABEL)
                        .color(gp.accent),
                )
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
                                .placeholder("e.g. gamemoderun mangohud %command%", palette::TEXT_MUTED)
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
                                .child(text("Cancel").font(typo::BADGE).color(palette::TEXT_SECONDARY)),
                        )
                        .child(
                            row()
                                .px(14.0)
                                .py(5.0)
                                .radius(6.0)
                                .fill(gp.accent)
                                .on_press(|s: &mut AppState| s.save_launch_options())
                                .child(text("Save").font(typo::BADGE).color(gp.accent_ink)),
                        ),
                ),
        );
    } else {
        let preview = if game.launch_options.is_empty() {
            "Standard launch (click to add arguments)".to_string()
        } else {
            game.launch_options.clone()
        };
        left = left.child(editorial_row(
            "cfg-launch-opts",
            "Launch Options",
            preview,
            gp.accent,
            |s: &mut AppState| {
                let current = s.selected_game().launch_options.clone();
                s.launch_opts_input = rune::TextEdit::new(&current);
                s.launch_opts_input.focused = true;
                s.editing_launch_opts = true;
            },
        ));
    }

    // 2. Dynamic Compatibility Runtime selector
    let runtime_sub = if game.is_native_linux && game.runtime == "Native Linux" {
        "Native Linux ELF  (click to override with Proton)".to_string()
    } else {
        format!("{}  ▾", game.runtime)
    };
    left = left.child(editorial_row(
        "cfg-proton",
        "Compatibility Runtime",
        runtime_sub,
        palette::TEXT,
        |s: &mut AppState| s.proton_picker_open = !s.proton_picker_open,
    ));

    if s.proton_picker_open {
        let mut picker = row().key("proton-list").w_full().py(4.0).gap(6.0).flex_wrap();
        for ver in &s.available_runtimes {
            let active = &game.runtime == ver;
            let ver_owned = ver.clone();
            picker = picker.child(
                row()
                    .key(format!("proton-{ver}"))
                    .px(10.0)
                    .py(5.0)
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
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| s.set_proton_version(ver_owned.clone()))
                    .child(
                        text(ver.clone())
                            .font(typo::MONO_SM)
                            .color(if active { gp.accent } else { palette::TEXT_SECONDARY }),
                    ),
            );
        }
        left = left.child(picker);
    }

    // 3. Game Path, Saves & Prefix, Steam Cloud
    let path_str = game.game_path;
    left = left.child(editorial_row(
        "cfg-game-path",
        "Game Directory",
        format!("{path_str}  ↗"),
        palette::TEXT_SECONDARY,
        move |s: &mut AppState| s.toast(format!("Opened folder: {path_str}")),
    ));

    let saves_str = game.saves_path;
    left = left.child(editorial_row(
        "cfg-saves-path",
        "Saves & Wine Prefix",
        format!("{saves_str}  ↗"),
        palette::TEXT_SECONDARY,
        move |s: &mut AppState| s.toast(format!("Opened saves: {saves_str}")),
    ));

    let (cloud_txt, cloud_col) = if s.offline_mode {
        ("Paused (Offline Mode)".to_string(), palette::UPDATE_AMBER)
    } else {
        match game.cloud_status {
            CloudStatus::Synced => (
                "Synced · Pre/Post-Game Cloud Hook Active".to_string(),
                palette::PLAYABLE_GREEN,
            ),
            CloudStatus::LocalOnly => (
                "Local Saves Only (Shared with Shim)".to_string(),
                palette::TEXT_SECONDARY,
            ),
            CloudStatus::Failed { reason } => (
                format!("Failed ({reason}) — Click to retry sync"),
                palette::DANGER_RED,
            ),
        }
    };
    left = left.child(editorial_row(
        "cfg-cloud",
        "Steam Cloud Status",
        cloud_txt,
        cloud_col,
        move |s: &mut AppState| {
            if s.games[idx].cloud_status.is_failed() {
                s.games[idx].cloud_status = CloudStatus::Synced;
                s.toast("Re-synchronized Steam Cloud saves".into());
            } else {
                s.toast("Verified Steam Cloud save state".into());
            }
        },
    ));

    // Right Column: Synopsis, Telemetry & Quick Achievement Progress
    let hltb_str = game
        .hltb_hours
        .map(|h| format!("~{h:.0} hrs"))
        .unwrap_or_else(|| "Multiplayer".to_string());
    let engine_str = match game.engine_mode {
        EngineMode::ShimZeroMb => "0 MB Shim",
        EngineMode::OfficialHeadless { .. } => "Headless Steam",
    };

    let mut right = col()
        .key("overview-right")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .gap(16.0)
        .child(
            col()
                .gap(6.0)
                .child(text("ABOUT THIS TITLE").font(typo::LABEL).color(gp.accent))
                .child(
                    text(game.description)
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
                .child(stat_column("PLAYTIME", format!("{:.1} hrs", game.hours_played), palette::TEXT))
                .child(stat_column("LAST PLAYED", game.last_played.to_string(), palette::TEXT))
                .child(stat_column("COMPLETION", hltb_str, gp.accent))
                .child(stat_column("DISPATCH", engine_str.to_string(), palette::TEXT_SECONDARY)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));

    // Compact Achievement Spotlight on Overview right column so there's zero dead space
    let mut ach_preview = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("ACHIEVEMENT PROGRESS").font(typo::LABEL).color(palette::TEXT_MUTED))
                .child(
                    row()
                        .key("overview-all-ach")
                        .px(8.0)
                        .py(2.0)
                        .radius(5.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.detail_tab = DetailTab::Achievements)
                        .child(
                            text(format!(
                                "{} / {} Unlocked  ▸",
                                game.unlocked_count(),
                                game.achievements.len()
                            ))
                            .font(typo::MONO_SM)
                            .color(gp.accent),
                        ),
                ),
        );

    for a in game.achievements.iter().take(3) {
        ach_preview = ach_preview.child(
            row()
                .w_full()
                .py(5.0)
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            el().size(7.0, 7.0)
                                .radius(4.0)
                                .fill(if a.unlocked {
                                    gp.accent
                                } else {
                                    palette::HAIRLINE
                                }),
                        )
                        .child(
                            text(a.title)
                                .font(typo::ROW_TITLE)
                                .color(if a.unlocked {
                                    palette::TEXT
                                } else {
                                    palette::TEXT_MUTED
                                }),
                        ),
                )
                .child(
                    text(format!("{:.1}% global", a.rarity_pct))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        );
    }

    right = right.child(ach_preview);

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

/// Tab 2: Dedicated Workshop & Mod Manager (Zero Chromium, API-driven Master/Detail view
/// with Installed vs Discover toggle, Enable/Disable, and Uninstall Mod).
fn workshop_tab(s: &AppState, gp: GamePalette) -> El {
    let game = s.selected_game();
    let mods_folder = format!("{}/mods", game.game_path);
    let installed_count = game.installed_mods_count();
    let total_count = game.mods.len();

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
            .on_press(move |s: &mut AppState| s.workshop_filter = mode)
            .child(
                text(label)
                    .font(typo::BUTTON)
                    .color(if active { gp.accent } else { palette::TEXT_SECONDARY }),
            )
    };

    let top_controls = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(6.0)
                .child(filter_pill(
                    format!("Installed Mods ({installed_count})"),
                    WorkshopFilter::Installed,
                ))
                .child(filter_pill(
                    if game.workshop_supported {
                        format!("Discover Workshop ({total_count})")
                    } else {
                        format!("Discover Community Mods ({total_count})")
                    },
                    WorkshopFilter::Discover,
                )),
        )
        .child(
            row()
                .key("btn-mods-folder")
                .px(12.0)
                .py(6.0)
                .radius(7.0)
                .fill(gp.glass)
                .border(1.0, palette::HAIRLINE)
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.toast(format!("Opened mods folder: {mods_folder}")))
                .child(
                    text("Open Mods Folder  ↗")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        );

    let visible_mods: Vec<_> = game
        .mods
        .iter()
        .filter(|m| match s.workshop_filter {
            WorkshopFilter::Installed => m.installed,
            WorkshopFilter::Discover => true,
        })
        .collect();

    let mut list = col().key("workshop-list").w_full().gap(4.0);
    if visible_mods.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(24.0)
                .gap(8.0)
                .child(
                    text("No mods installed for this title yet.")
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text("Switch to 'Discover Workshop' above to browse and install mods directly via API.")
                        .font(typo::BODY)
                        .color(palette::TEXT_MUTED),
                ),
        );
    } else {
        for m in &visible_mods {
            let mid = m.id;
            let selected = s.selected_mod_id == Some(mid);
            list = list.child(
                row()
                    .key(format!("ws-mod-{mid}"))
                    .w_full()
                    .px(14.0)
                    .py(11.0)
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
                                        text(m.title)
                                            .font(typo::ROW_TITLE_ACTIVE)
                                            .color(palette::TEXT)
                                            .truncate(),
                                    )
                                    .child(
                                        text(format!("★ {}", m.rating))
                                            .font(typo::MONO_SM)
                                            .color(palette::UPDATE_AMBER),
                                    ),
                            )
                            .child(
                                text(format!(
                                    "{}  ·  by {}  ·  {} MB",
                                    m.category, m.author, m.size_mb
                                ))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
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
                                    .px(8.0)
                                    .py(4.0)
                                    .radius(6.0)
                                    .hover(palette::DANGER_RED_BG)
                                    .on_press(move |s: &mut AppState| s.uninstall_mod(mid))
                                    .child(
                                        text("Uninstall")
                                            .font(typo::BADGE)
                                            .color(palette::DANGER_RED),
                                    ),
                            )
                    } else {
                        row()
                            .key(format!("mod-inst-{mid}"))
                            .px(12.0)
                            .py(5.0)
                            .radius(6.0)
                            .fill(gp.accent)
                            .on_press(move |s: &mut AppState| s.install_mod(mid))
                            .child(text("+ Install").font(typo::BADGE).color(gp.accent_ink))
                    }),
            );
        }
    }

    // Right Column: Selected Mod Detail Inspector (Zero-Chromium Workshop Page)
    let active_mod = s
        .selected_mod_id
        .and_then(|id| game.mods.iter().find(|m| m.id == id))
        .or_else(|| visible_mods.first().copied())
        .or_else(|| game.mods.first());

    let inspector = if let Some(m) = active_mod {
        let mid = m.id;
        col()
            .key("workshop-inspector")
            .grow(0.85)
            .h_full()
            .min_w(0.0)
            .gap(14.0)
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(m.category)
                            .font(typo::BADGE)
                            .color(gp.accent),
                    )
                    .child(text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED))
                    .child(
                        text(format!("★ {} Rating", m.rating))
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
                text(m.title)
                    .font(typo::STAT_BIG)
                    .color(palette::TEXT)
                    .wrap(),
            )
            .child(
                text(format!("Created by {}", m.author))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
            )
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(
                text(m.summary)
                    .font(typo::BODY)
                    .color(palette::TEXT_SECONDARY)
                    .wrap(),
            )
            .child(spacer())
            .child(if m.installed {
                row()
                    .gap(10.0)
                    .child(
                        row()
                            .key("insp-toggle-mod")
                            .h(40.0)
                            .px(18.0)
                            .center()
                            .radius(8.0)
                            .fill(gp.accent_soft)
                            .border(1.0, gp.accent_border)
                            .on_press(move |s: &mut AppState| s.toggle_mod(mid))
                            .child(
                                text(if m.enabled {
                                    "✓  Enabled in Load Order"
                                } else {
                                    "Disabled — Click to Enable"
                                })
                                .font(typo::BUTTON)
                                .color(gp.accent),
                            ),
                    )
                    .child(
                        row()
                            .key("insp-uninstall-mod")
                            .h(40.0)
                            .px(16.0)
                            .center()
                            .radius(8.0)
                            .fill(palette::DANGER_RED_BG)
                            .border(1.0, palette::DANGER_RED.alpha(0.5))
                            .on_press(move |s: &mut AppState| s.uninstall_mod(mid))
                            .child(
                                text("Uninstall Mod")
                                    .font(typo::BUTTON)
                                    .color(palette::DANGER_RED),
                            ),
                    )
            } else {
                row()
                    .key("insp-install-mod")
                    .h(42.0)
                    .px(22.0)
                    .center()
                    .radius(8.0)
                    .fill(gp.accent)
                    .on_press(move |s: &mut AppState| s.install_mod(mid))
                    .child(
                        text(format!("↓  Install Mod ({} MB)", m.size_mb))
                            .font(typo::CTA_LARGE)
                            .color(gp.accent_ink),
                    )
            })
    } else {
        col()
            .grow(0.85)
            .child(text("No Workshop entries available.").font(typo::BODY).color(palette::TEXT_MUTED))
    };

    col()
        .key("tab-workshop-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .pt(6.0)
        .gap(14.0)
        .transition(Transition::scale(0.99))
        .child(top_controls)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(28.0)
                .child(
                    list.scroll(ScrollSpec { stick_bottom: false })
                        .grow(1.15)
                        .min_h(0.0),
                )
                .child(el().w(1.0).h_full().fill(palette::HAIRLINE))
                .child(inspector),
        )
}

/// Tab 3: Full Achievements Progression View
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
                .gap(14.0)
                .center_y()
                .child(
                    text(format!("{:.0}%", pct * 100.0))
                        .font(typo::STAT_BIG)
                        .color(gp.accent),
                )
                .child(
                    text(format!("{unlocked} of {total} Achievements Unlocked"))
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::TEXT),
                ),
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
                        .fill(gp.accent),
                ),
        );

    let mut list = col().w_full().gap(8.0);
    for a in &game.achievements {
        list = list.child(
            row()
                .key(format!("ach-full-{}", a.id))
                .w_full()
                .py(10.0)
                .gap(14.0)
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(14.0)
                        .center_y()
                        .child(
                            el().w(3.0)
                                .h(32.0)
                                .radius(2.0)
                                .fill(if a.unlocked {
                                    gp.accent
                                } else {
                                    palette::HAIRLINE
                                }),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .child(
                                    text(a.title)
                                        .font(typo::ROW_TITLE_ACTIVE)
                                        .color(if a.unlocked {
                                            palette::TEXT
                                        } else {
                                            palette::TEXT_MUTED
                                        }),
                                )
                                .child(
                                    text(a.desc)
                                        .font(typo::BODY)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text(if a.unlocked { "UNLOCKED" } else { "LOCKED" })
                                .font(typo::BADGE)
                                .color(if a.unlocked {
                                    gp.accent
                                } else {
                                    palette::TEXT_MUTED
                                }),
                        )
                        .child(
                            text(format!("{:.1}% of players", a.rarity_pct))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        ),
                ),
        );
    }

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
            list.scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .min_h(0.0),
        )
}

fn editorial_row(
    key: &'static str,
    label: &'static str,
    value: String,
    accent: Color,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    col()
        .key(key)
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .py(6.0)
                .px(8.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .radius(7.0)
                .hover(palette::HOVER_WHITE)
                .press(palette::PRESS_WHITE)
                .on_press(on_press)
                .child(text(label).font(typo::ROW_TITLE).color(palette::TEXT))
                .child(text(value).font(typo::MONO_SM).color(accent).truncate()),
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
