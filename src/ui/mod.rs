pub mod tier1;
pub mod tier2;
pub mod top_bar;

use crate::art::get_aurora_surface;
use crate::icons::{self, svg};
use crate::model::{AppState, ViewTier};
use crate::theme::{GamePalette, palette, rgba, typo};
use rune::{Cx, El, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input};

pub fn root_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let gp = s.selected_game().palette;
    let stage = match s.tier {
        ViewTier::Tier1 => tier1::view(s),
        ViewTier::Tier2 => tier2::view(s),
    };

    // 3-Color Matugen Aurora backdrop layer (shared across the entire window)
    let aurora_layer = el()
        .key("aurora-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .pixels_fit(get_aurora_surface(), SurfaceFit::Fill);

    let mut root = el()
        .key("steam-rust-root")
        .w_full()
        .h_full()
        .fill(gp.bg_deep)
        .child(aurora_layer)
        .child(stage);

    if s.account_modal_open {
        root = root.child(account_auth_modal(s, gp));
    }

    if s.install_prompt.is_some() {
        root = root.child(install_location_modal(s, gp));
    }

    if let Some((msg, _)) = &s.status_toast {
        let toast = row()
            .key("status-toast")
            .pin(None, None, Some(24.0), Some(20.0))
            .px(16.0)
            .py(10.0)
            .gap(10.0)
            .center_y()
            .radius(999.0)
            .fill(gp.glass_strong)
            .border(1.0, gp.accent_border)
            .backdrop_blur(16.0)
            .child(svg(&icons::SPARKLE, 12.0, gp.accent))
            .child(text(msg.clone()).font(typo::MONO_SM).color(palette::TEXT));
        root = root.child(toast);
    }

    root
}

/// Real Steam Account & 0 MB Shim Identity modal (public-repo safe: reads `loginusers.vdf`
/// and delegates credentials/2FA to official `/usr/bin/steam`).
fn account_auth_modal(s: &AppState, gp: GamePalette) -> El {
    let mut modal = col()
        .key("account-modal-card")
        .w(580.0)
        .padding(22.0)
        .gap(13.0)
        .radius(14.0)
        .fill(gp.glass_strong)
        .border_gradient(1.5, gp.primary.alpha(0.75), gp.secondary.alpha(0.45))
        .backdrop_blur(20.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(svg(&icons::USER, 16.0, gp.primary))
                        .child(
                            text("STEAM ACCOUNT & SHIM IDENTITY")
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-account-modal")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.account_modal_open = false)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            text("The 0 MB Goldberg Shim reads your locally authenticated Steam account from loginusers.vdf so owned games run with your real SteamID64, achievements, and save paths — without running Chromium.")
                .font(typo::BODY)
                .color(palette::TEXT_SECONDARY)
                .wrap(),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));

    if s.accounts.is_empty() {
        modal = modal.child(
            col()
                .w_full()
                .padding(14.0)
                .gap(6.0)
                .radius(10.0)
                .fill(rgba(0, 0, 0, 65))
                .child(
                    text("No local Steam session found")
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::UPDATE_AMBER),
                )
                .child(
                    text("Sign in once with the official Steam client below, then click Refresh.")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        );
    } else {
        for (i, acc) in s.accounts.iter().enumerate() {
            let active = i == s.active_account_idx;
            modal = modal.child(
                row()
                    .key(format!("acc-row-{i}"))
                    .w_full()
                    .px(14.0)
                    .py(11.0)
                    .gap(12.0)
                    .center_y()
                    .justify_between()
                    .radius(10.0)
                    .fill(if active { gp.accent_soft } else { rgba(0, 0, 0, 55) })
                    .border(
                        1.0,
                        if active {
                            gp.accent_border
                        } else {
                            palette::HAIRLINE_SOFT
                        },
                    )
                    .hover(palette::HOVER_WHITE)
                    .on_press(move |s: &mut AppState| {
                        s.active_account_idx = i;
                        let name = s.accounts[i].persona_name.clone();
                        s.toast(format!("Active shim identity set to {name}"));
                    })
                    .child(
                        col()
                            .gap(3.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(
                                        text(acc.persona_name.clone())
                                            .font(typo::ROW_TITLE_ACTIVE)
                                            .color(palette::TEXT),
                                    )
                                    .child(
                                        text(format!("(@{})", acc.account_name))
                                            .font(typo::MONO_SM)
                                            .color(palette::TEXT_MUTED),
                                    ),
                            )
                            .child(
                                text(format!(
                                    "SteamID64: {}  ·  AccountID32: {}",
                                    acc.steamid64, acc.account_id32
                                ))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                            ),
                    )
                    .child(if active {
                        row()
                            .px(9.0)
                            .py(3.0)
                            .gap(5.0)
                            .center_y()
                            .radius(6.0)
                            .fill(palette::PLAYABLE_GREEN_BG)
                            .child(svg(&icons::CHECK, 11.0, palette::PLAYABLE_GREEN))
                            .child(
                                text("ACTIVE")
                                    .font(typo::BADGE)
                                    .color(palette::PLAYABLE_GREEN),
                            )
                    } else {
                        text("Use Account")
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED)
                    }),
            );
        }
    }

    modal = modal.child(
        row()
            .w_full()
            .pt(4.0)
            .gap(10.0)
            .center_y()
            .child(
                row()
                    .key("btn-official-steam-login")
                    .h(38.0)
                    .px(14.0)
                    .gap(8.0)
                    .center_y()
                    .radius(8.0)
                    .fill(gp.primary)
                    .hover(gp.primary.alpha(0.88))
                    .on_press(|s: &mut AppState| s.sign_in_via_official_steam())
                    .child(svg(&icons::EXTERNAL, 13.0, gp.accent_ink))
                    .child(
                        text("Sign In via Official Steam")
                            .font(typo::BUTTON)
                            .color(gp.accent_ink),
                    ),
            )
            .child(
                row()
                    .key("btn-refresh-accounts")
                    .h(38.0)
                    .px(14.0)
                    .center()
                    .radius(8.0)
                    .fill(gp.glass)
                    .border(1.0, palette::HAIRLINE)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.refresh_steam_accounts())
                    .child(
                        text("Refresh loginusers.vdf")
                            .font(typo::BUTTON)
                            .color(palette::TEXT),
                    ),
            )
            .child(spacer()),
    );

    // In-App API Keys Settings Section (writes to ~/.config/steam-rust/config.env with 0600 perms)
    let key_badge = |configured: bool| {
        row()
            .px(8.0)
            .py(2.0)
            .radius(5.0)
            .fill(if configured {
                palette::PLAYABLE_GREEN_BG
            } else {
                palette::UPDATE_AMBER_BG
            })
            .child(
                text(if configured { "CONFIGURED" } else { "NOT SET" })
                    .font(typo::BADGE)
                    .color(if configured {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    }),
            )
    };

    modal = modal
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            text("API INTEGRATIONS  (~/.config/steam-rust/config.env)")
                                .font(typo::LABEL)
                                .color(gp.secondary),
                        )
                        .child(
                            text("Stored locally (chmod 600)")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text("Steam Web API")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        )
                        .child(key_badge(s.has_steam_api_key))
                        .child(
                            row()
                                .grow(1.0)
                                .h(34.0)
                                .px(10.0)
                                .center_y()
                                .radius(7.0)
                                .fill(rgba(0, 0, 0, 65))
                                .border(1.0, palette::HAIRLINE)
                                .child(
                                    text_input(&s.steam_api_key_input, typo::MONO_SM)
                                        .key("input-steam-api-key")
                                        .single_line()
                                        .w_full()
                                        .color(palette::TEXT)
                                        .placeholder(
                                            if s.has_steam_api_key {
                                                "•••••••• (paste new key to replace)"
                                            } else {
                                                "Paste STEAM_API_KEY…"
                                            },
                                            palette::TEXT_MUTED,
                                        )
                                        .on_edit(|s: &mut AppState| &mut s.steam_api_key_input)
                                        .on_submit(|s: &mut AppState, _| s.save_api_keys()),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            text("SteamGridDB  ")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        )
                        .child(key_badge(s.has_sgdb_api_key))
                        .child(
                            row()
                                .grow(1.0)
                                .h(34.0)
                                .px(10.0)
                                .center_y()
                                .radius(7.0)
                                .fill(rgba(0, 0, 0, 65))
                                .border(1.0, palette::HAIRLINE)
                                .child(
                                    text_input(&s.sgdb_api_key_input, typo::MONO_SM)
                                        .key("input-sgdb-api-key")
                                        .single_line()
                                        .w_full()
                                        .color(palette::TEXT)
                                        .placeholder(
                                            if s.has_sgdb_api_key {
                                                "•••••••• (paste new key to replace)"
                                            } else {
                                                "Paste STEAMGRIDDB_API_KEY…"
                                            },
                                            palette::TEXT_MUTED,
                                        )
                                        .on_edit(|s: &mut AppState| &mut s.sgdb_api_key_input)
                                        .on_submit(|s: &mut AppState, _| s.save_api_keys()),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(
                            row()
                                .key("btn-save-api-keys")
                                .h(34.0)
                                .px(14.0)
                                .gap(6.0)
                                .center_y()
                                .radius(7.0)
                                .fill(gp.accent_soft)
                                .border(1.0, gp.accent_border)
                                .hover(gp.primary.alpha(0.35))
                                .on_press(|s: &mut AppState| s.save_api_keys())
                                .child(svg(&icons::CHECK, 12.0, gp.primary))
                                .child(text("Save API Keys").font(typo::BUTTON).color(gp.primary)),
                        ),
                ),
        );

    el().key("account-modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(5, 7, 11, 178))
        .center()
        .child(modal)
}

/// Pre-install drive & Steam library location picker modal.
/// Lists every existing Steam library + every mounted data disk without a Steam library yet
/// (automatically creating `<mount>/SteamLibrary` + registering via Steam CDP if selected).
fn install_location_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(prompt) = &s.install_prompt else {
        return el();
    };
    let needed_gb = (prompt.install_mb as f32 / 1024.0).max(0.1);
    let chosen = prompt.drives.get(prompt.selected_drive_idx);
    let has_enough_space = chosen.is_some_and(|d| d.free_gb >= needed_gb);

    let mut list = col().w_full().gap(8.0);
    for (i, d) in prompt.drives.iter().enumerate() {
        let active = i == prompt.selected_drive_idx;
        let fits = d.free_gb >= needed_gb;
        let used_frac = if d.total_gb > 0.0 {
            ((d.total_gb - d.free_gb) / d.total_gb).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let free_label = if d.free_gb >= 1000.0 {
            format!("{:.2} TB free", d.free_gb / 1024.0)
        } else {
            format!("{:.1} GB free", d.free_gb)
        };
        let total_label = if d.total_gb >= 1000.0 {
            format!("{:.1} TB", d.total_gb / 1024.0)
        } else {
            format!("{:.0} GB", d.total_gb)
        };
        let is_ntfs = d.fs_type.eq_ignore_ascii_case("ntfs")
            || d.fs_type.eq_ignore_ascii_case("ntfs3")
            || d.fs_type.eq_ignore_ascii_case("fuseblk");

        let mut badges = row().gap(6.0).center_y();
        if d.library_index.is_some() {
            badges = badges.child(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(palette::PLAYABLE_GREEN_BG)
                    .child(
                        text("STEAM LIBRARY")
                            .font(typo::BADGE)
                            .color(palette::PLAYABLE_GREEN),
                    ),
            );
        } else {
            badges = badges.child(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(gp.accent_soft)
                    .border(1.0, gp.accent_border)
                    .child(
                        text("+ CREATE LIBRARY")
                            .font(typo::BADGE)
                            .color(gp.primary),
                    ),
            );
        }
        badges = badges.child(
            row()
                .px(6.0)
                .py(2.0)
                .radius(4.0)
                .fill(if is_ntfs {
                    palette::UPDATE_AMBER_BG
                } else {
                    rgba(255, 255, 255, 16)
                })
                .child(
                    text(if is_ntfs {
                        "NTFS · Proton note".to_string()
                    } else {
                        d.fs_type.to_uppercase()
                    })
                    .font(typo::BADGE)
                    .color(if is_ntfs {
                        palette::UPDATE_AMBER
                    } else {
                        palette::TEXT_MUTED
                    }),
                ),
        );

        let bar_w = 528.0 * used_frac;
        let drive_row = col()
            .key(format!("install-drive-{i}"))
            .w_full()
            .px(14.0)
            .py(11.0)
            .gap(7.0)
            .radius(9.0)
            .fill(if active {
                gp.accent_soft
            } else {
                rgba(0, 0, 0, 56)
            })
            .border(
                1.0,
                if active {
                    gp.primary
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(gp.accent_soft)
            .on_press(move |s: &mut AppState| {
                if let Some(p) = &mut s.install_prompt {
                    p.selected_drive_idx = i;
                }
            })
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(svg(
                                if active { &icons::CHECK } else { &icons::FOLDER },
                                13.0,
                                if active {
                                    gp.primary
                                } else {
                                    palette::TEXT_SECONDARY
                                },
                            ))
                            .child(
                                text(d.label.clone())
                                    .font(typo::ROW_TITLE_ACTIVE)
                                    .color(palette::TEXT),
                            ),
                    )
                    .child(badges),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .child(
                        text(d.library_path.to_string_lossy().to_string())
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED)
                            .truncate(),
                    )
                    .child(
                        text(format!("{free_label} / {total_label}"))
                            .font(typo::MONO_SM)
                            .color(if fits {
                                palette::TEXT_SECONDARY
                            } else {
                                palette::UPDATE_AMBER
                            }),
                    ),
            )
            .child(
                el().w_full()
                    .h(4.0)
                    .radius(2.0)
                    .fill(rgba(255, 255, 255, 18))
                    .child(
                        el().w(bar_w)
                            .h_full()
                            .radius(2.0)
                            .fill(if fits { gp.primary } else { palette::UPDATE_AMBER }),
                    ),
            );
        list = list.child(drive_row);
    }

    let cta_label = match chosen {
        Some(d) if d.library_index.is_none() => format!("Create Library & Install on {}", d.label),
        Some(d) => format!("Install on {}", d.label),
        None => "Install".into(),
    };

    let modal = col()
        .key("install-picker-card")
        .w(600.0)
        .padding(22.0)
        .gap(14.0)
        .radius(14.0)
        .fill(gp.glass_strong)
        .border_gradient(1.5, gp.primary.alpha(0.75), gp.secondary.alpha(0.45))
        .backdrop_blur(20.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(svg(&icons::DOWNLOAD, 15.0, gp.primary))
                        .child(
                            text("CHOOSE INSTALL LOCATION")
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-install-picker")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.install_prompt = None)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text(prompt.title.clone())
                        .font(typo::STAT_BIG)
                        .color(palette::TEXT)
                        .truncate(),
                )
                .child(
                    text(format!("Est. {:.1} GB required", needed_gb))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            list.max_h(420.0)
                .scroll(ScrollSpec { stick_bottom: false }),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_end()
                .child(
                    row()
                        .key("btn-cancel-install")
                        .h(38.0)
                        .px(16.0)
                        .center_y()
                        .radius(8.0)
                        .fill(rgba(255, 255, 255, 16))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.install_prompt = None)
                        .child(
                            text("Cancel")
                                .font(typo::BUTTON)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .key("btn-confirm-install")
                        .h(38.0)
                        .px(18.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(if has_enough_space {
                            gp.primary
                        } else {
                            palette::UPDATE_AMBER
                        })
                        .hover(gp.primary.alpha(0.86))
                        .on_press(|s: &mut AppState| s.confirm_install_from_picker())
                        .child(svg(&icons::DOWNLOAD, 13.0, gp.accent_ink))
                        .child(text(cta_label).font(typo::BUTTON).color(gp.accent_ink)),
                ),
        );

    el().key("install-picker-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(5, 7, 11, 178))
        .center()
        .child(modal)
}
