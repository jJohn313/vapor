use crate::model::{AppState, EngineMode, InstallState, PROTON_VERSIONS};
use crate::theme::{palette, rgba, typo};
use crate::ui::top_bar::top_strip;
use rune::{Color, El, ScrollSpec, SurfaceFit, Transition, col, el, row, text, text_input};

/// Tier 2 View:
/// - The Tier 1 hero banner expands via `El::matched` into the full-screen blurred background.
/// - Clean asymmetric 3-pane split (rotated ┤):
///     Top-Left: Launch & Per-Game Options
///     Bottom-Left: Unlocked & Locked Achievements
///     Full-Height Right: Steam Workshop, Mods Folder & Subscribed Mods
pub fn view(s: &AppState) -> El {
    let idx = s.selected_idx;
    let game = s.selected_game();
    let hero_id = format!("hero-{}", game.appid);

    // Full-screen hero backdrop using the same matched ID as Tier 1's blue banner
    let hero_bg = el()
        .key(hero_id.as_str())
        .matched(hero_id.as_str())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(
            el().w_full()
                .h_full()
                .pixels_fit(&game.banner, SurfaceFit::Fill)
                .blur(16.0),
        );

    let scrim = el()
        .key("tier2-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .gradient(rgba(7, 10, 16, 198), rgba(7, 10, 16, 240));

    let nav_bar = row()
        .key("tier2-nav")
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .key("tier2-back")
                        .px(12.0)
                        .py(7.0)
                        .radius(8.0)
                        .fill(palette::SURFACE_GLASS)
                        .border(1.0, palette::BORDER_STRONG)
                        .hover(palette::SURFACE_HOVER)
                        .on_press(|s: &mut AppState| s.back_to_tier1())
                        .child(text("← Library  [Esc]").font(typo::BUTTON).color(palette::TEXT)),
                )
                .child(text(game.title).font(typo::HERO_TITLE).color(palette::TEXT))
                .child(
                    row()
                        .px(8.0)
                        .py(3.0)
                        .radius(6.0)
                        .fill(palette::SURFACE_GLASS)
                        .border(1.0, palette::BORDER)
                        .child(
                            text(format!("AppID {}", game.appid))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                ),
        )
        .child(
            row()
                .px(10.0)
                .py(5.0)
                .radius(999.0)
                .fill(palette::SURFACE_GLASS)
                .border(1.0, palette::BORDER)
                .child(
                    text(format!("{}  ·  {:.1} hrs", game.runtime, game.hours_played))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        );

    let left_col = col()
        .key("tier2-left")
        .grow(1.25)
        .h_full()
        .min_w(0.0)
        .gap(16.0)
        .child(top_left_controls(s, idx))
        .child(el().w_full().h(1.0).fill(palette::DIVIDER))
        .child(bottom_left_achievements(s));

    let right_col = right_mods_column(s);

    let split = row()
        .key("tier2-3pane")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(18.0)
        .transition(Transition::scale(0.98))
        .child(left_col)
        .child(
            el().key("tier2-v-divider")
                .w(1.0)
                .h_full()
                .fill(palette::DIVIDER),
        )
        .child(right_col);

    let mut foreground = col()
        .key("tier2-fg")
        .w_full()
        .h_full()
        .padding(22.0)
        .gap(14.0);

    if let Some(strip) = top_strip(s) {
        foreground = foreground.child(strip);
    }

    foreground = foreground.child(nav_bar).child(split);

    el().key("tier2-root")
        .w_full()
        .h_full()
        .child(hero_bg)
        .child(scrim)
        .child(foreground)
}

fn top_left_controls(s: &AppState, idx: usize) -> El {
    let game = s.selected_game();
    let shim_ok = matches!(game.engine_mode, EngineMode::ShimZeroMb);
    let queue_pos = s.queue_position(game.appid);

    // Left action stack: Play (Shim), Play (No Shim), optional Update/Install, Online/Offline toggle
    let mut actions = col().w(188.0).gap(10.0);

    let shim_btn = row()
        .key("btn-play-shim")
        .w_full()
        .h(42.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(if shim_ok && game.is_installed() {
            palette::STATUS_GREEN
        } else {
            palette::SURFACE_GLASS
        })
        .border(
            1.0,
            if shim_ok && game.is_installed() {
                palette::STATUS_GREEN
            } else {
                palette::BORDER
            },
        )
        .hover(if shim_ok && game.is_installed() {
            palette::STATUS_GREEN.alpha(0.86)
        } else {
            palette::SURFACE_HOVER
        })
        .on_press(move |s: &mut AppState| {
            if matches!(s.games[idx].engine_mode, EngineMode::ShimZeroMb) {
                s.launch_game(idx, false);
            } else {
                s.toast("Requires official Steam (Anti-Cheat / DRM)".into());
            }
        })
        .child(
            text("Play (Shim)")
                .font(typo::BUTTON)
                .color(if shim_ok && game.is_installed() {
                    palette::BG
                } else {
                    palette::TEXT_MUTED
                }),
        )
        .child(
            text("0 MB")
                .font(typo::BADGE)
                .color(if shim_ok && game.is_installed() {
                    palette::BG.alpha(0.8)
                } else {
                    palette::TEXT_MUTED
                }),
        );

    let official_btn = row()
        .key("btn-play-official")
        .w_full()
        .h(40.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(palette::SURFACE_GLASS)
        .border(1.0, palette::BORDER_STRONG)
        .hover(palette::SURFACE_HOVER)
        .on_press(move |s: &mut AppState| s.launch_game(idx, true))
        .child(text("Play (No Shim)").font(typo::BUTTON).color(palette::TEXT))
        .child(text("Steam").font(typo::BADGE).color(palette::TEXT_SECONDARY));

    actions = actions.child(shim_btn).child(official_btn);

    if !matches!(game.install_state, InstallState::Playable) {
        let dl_label = match (game.install_state, queue_pos) {
            (_, Some(0)) => "Downloading (current)",
            (_, Some(_)) => "Queued in Top Bar",
            (InstallState::UpdateRequired { .. }, None) => "▲  Queue Update",
            (InstallState::Uninstalled { .. }, None) => "↓  Queue Install",
            (InstallState::Playable, None) => "",
        };
        actions = actions.child(
            row()
                .key("btn-queue-update")
                .w_full()
                .h(38.0)
                .px(14.0)
                .center()
                .radius(9.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.6))
                .hover(palette::UPDATE_AMBER.alpha(0.32))
                .on_press(move |s: &mut AppState| s.enqueue_download(idx))
                .child(text(dl_label).font(typo::BUTTON).color(palette::UPDATE_AMBER)),
        );
    }

    let online_toggle = row()
        .key("btn-online-toggle")
        .w_full()
        .h(38.0)
        .px(12.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(palette::SURFACE_GLASS)
        .border(1.0, palette::BORDER)
        .hover(palette::SURFACE_HOVER)
        .on_press(|s: &mut AppState| {
            s.offline_mode = !s.offline_mode;
            s.toast(if s.offline_mode {
                "Switched to Offline Mode".into()
            } else {
                "Switched to Online Mode".into()
            });
        })
        .child(
            text(if s.offline_mode { "Offline Mode" } else { "Online Mode" })
                .font(typo::ROW_TITLE)
                .color(if s.offline_mode {
                    palette::OFFLINE_AMBER
                } else {
                    palette::TEXT
                }),
        )
        .child(toggle_pill(!s.offline_mode, palette::STATUS_GREEN));

    actions = actions.child(online_toggle);

    // Right config stack: Launch Options, Proton Picker, Game Path, Saves/Prefix, Steam Cloud
    let mut cfg_col = col().grow(1.0).min_w(0.0).gap(8.0);

    // Launch Options row (expands to inline editor when clicked)
    if s.editing_launch_opts {
        cfg_col = cfg_col.child(
            col()
                .key("launch-opts-editor")
                .w_full()
                .padding(10.0)
                .gap(8.0)
                .radius(9.0)
                .fill(palette::SURFACE)
                .border(1.0, palette::CMD_ORANGE.alpha(0.65))
                .child(text("LAUNCH OPTIONS").font(typo::LABEL).color(palette::CMD_ORANGE))
                .child(
                    text_input(&s.launch_opts_input, typo::MONO)
                        .key("launch-opts-field")
                        .single_line()
                        .w_full()
                        .color(palette::TEXT)
                        .placeholder("e.g. gamemoderun mangohud %command%", palette::TEXT_MUTED)
                        .on_edit(|s: &mut AppState| &mut s.launch_opts_input)
                        .on_submit(|s: &mut AppState, _| s.save_launch_options()),
                )
                .child(
                    row()
                        .gap(8.0)
                        .justify_end()
                        .child(
                            row()
                                .px(10.0)
                                .py(4.0)
                                .radius(6.0)
                                .hover(palette::SURFACE_HOVER)
                                .on_press(|s: &mut AppState| s.editing_launch_opts = false)
                                .child(text("Cancel").font(typo::BADGE).color(palette::TEXT_SECONDARY)),
                        )
                        .child(
                            row()
                                .px(10.0)
                                .py(4.0)
                                .radius(6.0)
                                .fill(palette::CMD_ORANGE)
                                .on_press(|s: &mut AppState| s.save_launch_options())
                                .child(text("Save").font(typo::BADGE).color(palette::BG)),
                        ),
                ),
        );
    } else {
        let preview = if game.launch_options.is_empty() {
            "Default".to_string()
        } else {
            game.launch_options.clone()
        };
        cfg_col = cfg_col.child(config_row(
            "cfg-launch-opts",
            "Launch Options",
            preview,
            palette::CMD_ORANGE,
            |s: &mut AppState| {
                let current = s.selected_game().launch_options.clone();
                s.launch_opts_input = rune::TextEdit::new(&current);
                s.launch_opts_input.focused = true;
                s.editing_launch_opts = true;
            },
        ));
    }

    // Proton Picker row (expands inline list when clicked)
    cfg_col = cfg_col.child(config_row(
        "cfg-proton",
        "Proton Picker",
        game.runtime.clone(),
        palette::TECH_YELLOW,
        |s: &mut AppState| s.proton_picker_open = !s.proton_picker_open,
    ));

    if s.proton_picker_open {
        let mut picker = row().key("proton-list").w_full().gap(6.0).flex_wrap();
        for &ver in PROTON_VERSIONS {
            let active = game.runtime == ver;
            picker = picker.child(
                row()
                    .key(format!("proton-{ver}"))
                    .px(9.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(if active {
                        palette::TECH_YELLOW_BG
                    } else {
                        palette::SURFACE
                    })
                    .border(
                        1.0,
                        if active {
                            palette::TECH_YELLOW.alpha(0.6)
                        } else {
                            palette::BORDER
                        },
                    )
                    .hover(palette::SURFACE_HOVER)
                    .on_press(move |s: &mut AppState| s.set_proton_version(ver))
                    .child(
                        text(ver)
                            .font(typo::MONO_SM)
                            .color(if active { palette::TECH_YELLOW } else { palette::TEXT_SECONDARY }),
                    ),
            );
        }
        cfg_col = cfg_col.child(picker);
    }

    let path_str = game.game_path;
    cfg_col = cfg_col.child(config_row(
        "cfg-game-path",
        "Game Path",
        path_str.to_string(),
        palette::TEXT_SECONDARY,
        move |s: &mut AppState| s.toast(format!("Open folder: {path_str}")),
    ));

    let saves_str = game.saves_path;
    cfg_col = cfg_col.child(config_row(
        "cfg-saves-path",
        "Saves & Prefix",
        saves_str.to_string(),
        palette::TEXT_SECONDARY,
        move |s: &mut AppState| s.toast(format!("Open saves: {saves_str}")),
    ));

    let cloud_txt = if s.offline_mode {
        "Paused (Offline)".to_string()
    } else {
        format!("{} · Auto-Sync Active", game.cloud_status.label())
    };
    cfg_col = cfg_col.child(config_row(
        "cfg-cloud",
        "Steam Cloud",
        cloud_txt,
        palette::STATUS_GREEN,
        |s: &mut AppState| s.toast("Verified Steam Cloud save state".into()),
    ));

    row()
        .key("tier2-top-left")
        .w_full()
        .gap(16.0)
        .child(actions)
        .child(cfg_col)
}

fn bottom_left_achievements(s: &AppState) -> El {
    let game = s.selected_game();
    let unlocked: Vec<_> = game.achievements.iter().filter(|a| a.unlocked).collect();
    let locked: Vec<_> = game.achievements.iter().filter(|a| !a.unlocked).collect();

    let unlocked_row = achievement_strip("ACHIEVEMENTS", &unlocked, true);
    let locked_row = achievement_strip("LOCKED ACHIEVEMENTS", &locked, false);

    col()
        .key("tier2-achievements")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(12.0)
        .child(unlocked_row)
        .child(locked_row)
}

fn achievement_strip(heading: &'static str, items: &[&crate::model::Achievement], unlocked: bool) -> El {
    let mut cards = row().w_full().gap(8.0).flex_wrap();
    for a in items.iter().take(4) {
        cards = cards.child(
            col()
                .key(format!("ach-{}-{}", heading, a.id))
                .w(168.0)
                .h(74.0)
                .padding(10.0)
                .justify_between()
                .radius(9.0)
                .fill(if unlocked {
                    palette::SURFACE_GLASS
                } else {
                    rgba(12, 16, 24, 128)
                })
                .border(
                    1.0,
                    if unlocked {
                        palette::TECH_YELLOW.alpha(0.35)
                    } else {
                        palette::BORDER
                    },
                )
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text(format!("#{}", a.id))
                                .font(typo::BADGE)
                                .color(if unlocked {
                                    palette::TECH_YELLOW
                                } else {
                                    palette::TEXT_MUTED
                                }),
                        )
                        .child(
                            text(format!("{:.1}%", a.rarity_pct))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        ),
                )
                .child(
                    text(a.title)
                        .font(typo::MONO_SM)
                        .color(if unlocked {
                            palette::TEXT
                        } else {
                            palette::TEXT_UNINSTALLED
                        })
                        .truncate(),
                ),
        );
    }

    if items.is_empty() {
        cards = cards.child(
            text("None").font(typo::MONO_SM).color(palette::TEXT_MUTED),
        );
    }

    col()
        .w_full()
        .gap(7.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(heading)
                        .font(typo::LABEL)
                        .color(if unlocked {
                            palette::TEXT
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                )
                .child(
                    text(format!("({})", items.len()))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        )
        .child(cards)
}

fn right_mods_column(s: &AppState) -> El {
    let game = s.selected_game();
    let mods_folder = format!("{}/mods", game.game_path);

    let workshop_btn = row()
        .key("btn-workshop")
        .w_full()
        .h(42.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(palette::SURFACE_GLASS)
        .border(1.0, palette::HERO_BLUE.alpha(0.45))
        .hover(palette::SURFACE_ACTIVE)
        .on_press(|s: &mut AppState| s.workshop_drawer_open = !s.workshop_drawer_open)
        .child(
            col()
                .gap(1.0)
                .child(text("Steam Workshop").font(typo::BUTTON).color(palette::TEXT))
                .child(
                    text(if s.workshop_drawer_open {
                        "Hide community mods catalog"
                    } else {
                        "Opens minimal per-game mods browser"
                    })
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_SECONDARY),
                ),
        )
        .child(
            text(if s.workshop_drawer_open { "▾" } else { "▸" })
                .font(typo::BUTTON)
                .color(palette::HERO_BLUE),
        );

    let folder_btn = row()
        .key("btn-mods-folder")
        .w_full()
        .h(36.0)
        .px(14.0)
        .center_y()
        .justify_between()
        .radius(9.0)
        .fill(palette::SURFACE_GLASS)
        .border(1.0, palette::BORDER)
        .hover(palette::SURFACE_HOVER)
        .on_press(move |s: &mut AppState| s.toast(format!("Open mods folder: {mods_folder}")))
        .child(text("Mods Folder").font(typo::ROW_TITLE).color(palette::TEXT))
        .child(text("Open ↗").font(typo::MONO_SM).color(palette::TEXT_SECONDARY));

    let mut panel = col()
        .key("tier2-right-mods")
        .grow(0.85)
        .h_full()
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(text("MODS & WORKSHOP").font(typo::LABEL).color(palette::HERO_BLUE))
                .child(
                    text(if game.workshop_supported {
                        "Workshop API"
                    } else {
                        "Local Mod Dir"
                    })
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
                ),
        )
        .child(workshop_btn)
        .child(folder_btn);

    if s.workshop_drawer_open {
        let mut catalog = col()
            .key("workshop-catalog")
            .w_full()
            .padding(10.0)
            .gap(6.0)
            .radius(9.0)
            .fill(palette::SURFACE)
            .border(1.0, palette::HERO_BLUE.alpha(0.35))
            .child(
                text("DISCOVER MODS (CLICK TO SUBSCRIBE)")
                    .font(typo::LABEL)
                    .color(palette::HERO_BLUE),
            );
        for (ci, &(title, author, size_mb)) in game.catalog_mods.iter().enumerate() {
            let subscribed = game.mods.iter().any(|m| m.title == title);
            catalog = catalog.child(
                row()
                    .key(format!("cat-mod-{ci}"))
                    .w_full()
                    .px(10.0)
                    .py(7.0)
                    .radius(7.0)
                    .center_y()
                    .justify_between()
                    .fill(palette::BG.alpha(0.65))
                    .hover(palette::SURFACE_HOVER)
                    .on_press(move |s: &mut AppState| s.subscribe_catalog_mod(ci))
                    .child(
                        col()
                            .gap(1.0)
                            .child(text(title).font(typo::ROW_TITLE).color(palette::TEXT).truncate())
                            .child(
                                text(format!("by {author}  ·  {size_mb} MB"))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_MUTED),
                            ),
                    )
                    .child(
                        text(if subscribed { "Added" } else { "+ Add" })
                            .font(typo::BADGE)
                            .color(if subscribed {
                                palette::STATUS_GREEN
                            } else {
                                palette::HERO_BLUE
                            }),
                    ),
            );
        }
        panel = panel.child(catalog);
    }

    let mut mods_list = col().key("subscribed-mods-list").w_full().gap(6.0);
    if game.mods.is_empty() {
        mods_list = mods_list.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(4.0)
                .radius(9.0)
                .fill(palette::SURFACE_GLASS)
                .border(1.0, palette::BORDER)
                .child(text("No subscribed mods yet").font(typo::ROW_TITLE).color(palette::TEXT_SECONDARY))
                .child(
                    text("Open Steam Workshop above or drop files into Mods Folder.")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .wrap(),
                ),
        );
    } else {
        for m in &game.mods {
            let mid = m.id;
            mods_list = mods_list.child(
                row()
                    .key(format!("mod-{mid}"))
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .gap(10.0)
                    .center_y()
                    .justify_between()
                    .radius(9.0)
                    .fill(palette::SURFACE_GLASS)
                    .border(
                        1.0,
                        if m.enabled {
                            palette::STATUS_GREEN.alpha(0.35)
                        } else {
                            palette::BORDER
                        },
                    )
                    .hover(palette::SURFACE_HOVER)
                    .on_press(move |s: &mut AppState| s.toggle_mod(mid))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                text(m.title)
                                    .font(typo::ROW_TITLE)
                                    .color(if m.enabled {
                                        palette::TEXT
                                    } else {
                                        palette::TEXT_MUTED
                                    })
                                    .truncate(),
                            )
                            .child(
                                text(format!("by {}  ·  {} MB", m.author, m.size_mb))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_MUTED),
                            ),
                    )
                    .child(toggle_pill(m.enabled, palette::STATUS_GREEN)),
            );
        }
    }

    panel
        .child(
            row()
                .pt(4.0)
                .justify_between()
                .center_y()
                .child(text("SUBSCRIBED MODS").font(typo::LABEL).color(palette::TEXT_SECONDARY))
                .child(
                    text(format!("{} installed", game.mods.len()))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        )
        .child(
            mods_list
                .scroll(ScrollSpec { stick_bottom: false })
                .grow(1.0)
                .min_h(0.0),
        )
}

fn config_row(
    key: &'static str,
    label: &'static str,
    value: String,
    accent: Color,
    on_press: impl Fn(&mut AppState) + 'static,
) -> El {
    row()
        .key(key)
        .w_full()
        .h(38.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .justify_between()
        .radius(8.0)
        .fill(palette::SURFACE_GLASS)
        .border(1.0, palette::BORDER)
        .hover(palette::SURFACE_HOVER)
        .press(palette::SURFACE_PRESS)
        .on_press(on_press)
        .child(text(label).font(typo::ROW_TITLE).color(palette::TEXT))
        .child(text(value).font(typo::MONO_SM).color(accent).truncate())
}

fn toggle_pill(on: bool, accent: Color) -> El {
    let (w, h, k) = (34.0, 18.0, 14.0);
    el().size(w, h)
        .radius(h / 2.0)
        .fill(if on { accent } else { palette::BORDER_STRONG })
        .child(
            el().size(k, k)
                .absolute(if on { w - k - 2.0 } else { 2.0 }, 2.0)
                .radius(k / 2.0)
                .fill(palette::TEXT),
        )
}
