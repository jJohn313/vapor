pub mod store;
pub mod tier1;
pub mod tier2;
pub mod top_bar;

use crate::art::get_aurora_surface;
use crate::icons::{self, svg};
use crate::launch_opts::{
    GuideGoal, SuggestionCategory, WizardStep, analyze_draft_diagnostics, compose_launch_string,
};
use crate::model::{AppMode, AppState, ViewTier, WizardPhase};
use crate::theme::{GamePalette, palette, rgba, typo};
use rune::{
    Cx, El, GrowthSpec, ScrollSpec, SurfaceFit, col, el, row, spacer, text, text_input,
};
use std::borrow::Cow;
use std::rc::Rc;

/// Attach airy, spring-decelerated mouse-wheel scrolling to any Rune viewport.
/// Trackpad pixel-delta gestures (`ev.precise`) pass straight through untouched for 1:1 momentum.
pub fn attach_smooth_scroll(el: El, key: &'static str, stick_bottom: bool) -> El {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static STATES: OnceLock<Mutex<HashMap<&'static str, (f32, f32, Option<f32>)>>> =
        OnceLock::new();
    let states = STATES.get_or_init(|| Mutex::new(HashMap::new()));

    el.key(key)
        .scroll(ScrollSpec { stick_bottom })
        .chain_scroll_offset(move |at: rune::ScrollPos| {
            if let Ok(mut map) = states.lock() {
                let entry = map.entry(key).or_insert((0.0, 0.0, None));
                entry.0 = at.offset[1];
                entry.1 = at.max[1];
                if let Some(t) = entry.2 {
                    if (at.offset[1] - t).abs() < 0.8 {
                        entry.2 = None;
                    }
                }
            }
        })
        .on_wheel(move |_s: &mut AppState, ev: rune::WheelEvent, tx: &mut rune::Tx| {
            if ev.precise || ev.dy == 0.0 || ev.mods.ctrl {
                return false;
            }
            let Ok(mut map) = states.lock() else {
                return false;
            };
            let entry = map.entry(key).or_insert((0.0, 0.0, None));
            let (cur, max_y, tgt) = *entry;
            if max_y <= 0.5 {
                return false;
            }
            let base = tgt.unwrap_or(cur);
            let base = if (ev.dy < 0.0 && base < cur) || (ev.dy > 0.0 && base > cur) {
                cur
            } else {
                base
            };
            let next = (base - ev.dy * 1.2).clamp(0.0, max_y);
            entry.2 = Some(next);
            tx.scroll_to_with(key, 0.0, next, rune::Spring::from_motion(0.32, 0.0));
            true
        })
}

pub fn root_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let gp = s.active_palette();
    let stage = match s.app_mode {
        AppMode::Library => match s.tier {
            ViewTier::Tier1 => tier1::view(s),
            ViewTier::Tier2 => tier2::view(s),
        },
        AppMode::Store => store::view(s),
    };

    // 3-Color Matugen Aurora backdrop layer (shared across the entire window)
    let aurora_layer = el()
        .key("aurora-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .pixels_fit(get_aurora_surface(), SurfaceFit::Fill);

    let mut root = el()
        .key("vapor-root")
        .w_full()
        .h_full()
        .fill(gp.bg_deep)
        .child(aurora_layer)
        .child(stage);

    if s.account_modal_open {
        root = root.child(account_auth_modal(s, gp));
    }

    if s.add_game_modal_open {
        root = root.child(add_non_steam_modal(s, gp));
    }

    if s.install_prompt.is_some() {
        root = root.child(install_location_modal(s, gp));
    }

    if s.cloud_diff_prompt.is_some() {
        root = root.child(cloud_diff_modal(s, gp));
    }

    if s.launch_wizard.is_some() {
        root = root.child(launch_wizard_modal(s, gp));
    }

    if s.mod_archive_modal.is_some() {
        root = root.child(mod_archive_installer_modal(s, gp));
    }

    if s.patch_chainer.is_some() {
        root = root.child(patch_chainer_modal(s, gp));
    }

    if s.mod_bisector_open {
        root = root.child(mod_bisector_modal(s, gp));
    }

    if s.storage_hygiene_open {
        root = root.child(storage_hygiene_modal(s, gp));
    }

    if s.crash_autopsy.is_some() {
        root = root.child(crash_autopsy_modal(s, gp));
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

/// Unified Multi-Account Steam Identity, Auto-Switch Manager & API Settings modal
/// (reads `loginusers.vdf` + `~/.steam/registry.vdf`, delegates auth/2FA to official `/usr/bin/steam`).
fn account_auth_modal(s: &AppState, gp: GamePalette) -> El {
    let linked_count = s.accounts.len();
    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .w(34.0)
                        .h(34.0)
                        .center()
                        .radius(9.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .child(svg(&icons::USER, 16.0, gp.primary)),
                )
                .child(
                    col()
                        .gap(2.0)
                        .child(
                            text("STEAM ACCOUNTS & IDENTITY")
                                .font(typo::LABEL)
                                .color(gp.primary),
                        )
                        .child(
                            text(if linked_count > 1 {
                                format!("{linked_count} linked accounts  ·  Unified library & seamless auto-switch")
                            } else {
                                "Primary & linked alt accounts  ·  Seamless auto-switch & 0 MB Shim".into()
                            })
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED),
                        ),
                ),
        )
        .child(
            row()
                .key("close-account-modal")
                .padding(7.0)
                .radius(7.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.account_modal_open = false)
                .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
        );

    let mut accounts_col = col().w_full().gap(8.0);
    if s.accounts.is_empty() {
        accounts_col = accounts_col.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(5.0)
                .radius(10.0)
                .fill(rgba(255, 255, 255, 8))
                .border(1.0, palette::HAIRLINE_SOFT)
                .child(
                    text("No local Steam accounts linked yet")
                        .font(typo::ROW_TITLE_ACTIVE)
                        .color(palette::UPDATE_AMBER),
                )
                .child(
                    text("Click Link Account below to sign in via official Steam with 'Remember me' checked.")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .wrap(),
                ),
        );
    } else {
        // Render Primary account first, followed by all Linked Alt accounts
        let mut ordered_indices: Vec<usize> = Vec::with_capacity(s.accounts.len());
        if s.active_account_idx < s.accounts.len() {
            ordered_indices.push(s.active_account_idx);
        }
        for i in 0..s.accounts.len() {
            if i != s.active_account_idx {
                ordered_indices.push(i);
            }
        }
        for i in ordered_indices {
            let acc = &s.accounts[i];
            let is_primary = i == s.active_account_idx;
            let auto_ready = acc.auto_switch_ready();
            let game_count = s.account_game_count(acc.steamid64);

            let status_pill = row()
                .px(7.0)
                .py(2.0)
                .gap(5.0)
                .center_y()
                .radius(999.0)
                .fill(if auto_ready {
                    palette::PLAYABLE_GREEN_BG
                } else {
                    palette::UPDATE_AMBER_BG
                })
                .child(svg(
                    &icons::DOT,
                    6.0,
                    if auto_ready {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    },
                ))
                .child(
                    text(if auto_ready {
                        "Auto-Switch Ready"
                    } else {
                        "Check 'Remember me'"
                    })
                    .font(typo::MONO_SM)
                    .color(if auto_ready {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    }),
                );

            let role_badge = if is_primary {
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(gp.primary.alpha(0.22))
                    .border(1.0, gp.primary.alpha(0.55))
                    .child(text("PRIMARY").font(typo::BADGE).color(gp.primary))
            } else {
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(5.0)
                    .fill(rgba(255, 255, 255, 10))
                    .child(text("LINKED ALT").font(typo::BADGE).color(palette::TEXT_SECONDARY))
            };

            let right_action = if is_primary {
                row()
                    .px(9.0)
                    .py(4.0)
                    .gap(5.0)
                    .center_y()
                    .radius(6.0)
                    .fill(palette::PLAYABLE_GREEN_BG)
                    .child(svg(&icons::CHECK, 10.0, palette::PLAYABLE_GREEN))
                    .child(
                        text("DEFAULT")
                            .font(typo::BADGE)
                            .color(palette::PLAYABLE_GREEN),
                    )
            } else {
                row()
                    .key(format!("btn-set-primary-{i}"))
                    .px(10.0)
                    .py(5.0)
                    .radius(6.0)
                    .fill(rgba(255, 255, 255, 10))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .hover(gp.accent_soft)
                    .on_press(move |s: &mut AppState| s.switch_account(i))
                    .child(
                        text("Set Primary")
                            .font(typo::BADGE)
                            .color(palette::TEXT),
                    )
            };

            accounts_col = accounts_col.child(
                row()
                    .key(format!("acc-row-{i}"))
                    .w_full()
                    .px(14.0)
                    .py(12.0)
                    .gap(12.0)
                    .center_y()
                    .justify_between()
                    .radius(10.0)
                    .fill(if is_primary {
                        gp.primary.alpha(0.09)
                    } else {
                        rgba(255, 255, 255, 6)
                    })
                    .border(
                        1.0,
                        if is_primary {
                            gp.accent_border
                        } else {
                            palette::HAIRLINE_SOFT
                        },
                    )
                    .child(
                        col()
                            .gap(5.0)
                            .grow(1.0)
                            .min_w(0.0)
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
                                        text(format!("@{}", acc.account_name))
                                            .font(typo::MONO_SM)
                                            .color(palette::TEXT_MUTED),
                                    )
                                    .child(role_badge),
                            )
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(status_pill)
                                    .child(
                                        text(format!(
                                            "{game_count} game{}  ·  {}",
                                            if game_count == 1 { "" } else { "s" },
                                            acc.steamid64
                                        ))
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_MUTED)
                                        .truncate(),
                                    ),
                            ),
                    )
                    .child(right_action),
            );
        }
    }

    let account_actions = col()
        .w_full()
        .gap(8.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(
                    row()
                        .key("btn-link-alt-account")
                        .h(36.0)
                        .px(14.0)
                        .gap(7.0)
                        .center_y()
                        .radius(8.0)
                        .fill(gp.primary)
                        .hover(gp.primary.alpha(0.88))
                        .on_press(|s: &mut AppState| {
                            if s.accounts.is_empty() {
                                s.sign_in_via_official_steam();
                            } else {
                                s.link_alt_account_via_steam();
                            }
                        })
                        .child(svg(&icons::PLUS, 11.0, gp.accent_ink))
                        .child(
                            text(if s.accounts.is_empty() {
                                "Sign In via Official Steam"
                            } else {
                                "Link Alt Account"
                            })
                            .font(typo::BUTTON)
                            .color(gp.accent_ink),
                        ),
                )
                .child(
                    row()
                        .key("btn-refresh-accounts")
                        .h(36.0)
                        .px(14.0)
                        .center()
                        .radius(8.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.refresh_steam_accounts())
                        .child(
                            text("Refresh & Sync")
                                .font(typo::BUTTON)
                                .color(palette::TEXT),
                        ),
                )
                .child(spacer()),
        )
        .child(
            text("Leave 'Remember me' checked when signing in — Play (Steam) auto-switches to the owning alt & restores Primary on exit. 0 MB Shim uses the owning alt's SteamID64 directly.")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );

    // Compact API Integrations section (stored locally in ~/.config/vapor/config.env, chmod 600)
    let key_dot = |configured: bool| {
        row()
            .w(78.0)
            .gap(5.0)
            .center_y()
            .child(svg(
                &icons::DOT,
                6.0,
                if configured {
                    palette::PLAYABLE_GREEN
                } else {
                    palette::UPDATE_AMBER
                },
            ))
            .child(
                text(if configured { "Configured" } else { "Not set" })
                    .font(typo::MONO_SM)
                    .color(if configured {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    }),
            )
    };

    let api_section = col()
        .w_full()
        .gap(9.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("API INTEGRATIONS")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text("~/.config/vapor/config.env  (chmod 600)")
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
                    row()
                        .w(104.0)
                        .child(
                            text("Steam Web API")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(key_dot(s.has_steam_api_key))
                .child(
                    row()
                        .grow(1.0)
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&s.steam_api_key_input, typo::MONO_SM)
                                .key("input-steam-api-key")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    if s.has_steam_api_key {
                                        "••••••••  (paste new key to replace)"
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
                    row()
                        .w(104.0)
                        .child(
                            text("SteamGridDB")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(key_dot(s.has_sgdb_api_key))
                .child(
                    row()
                        .grow(1.0)
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&s.sgdb_api_key_input, typo::MONO_SM)
                                .key("input-sgdb-api-key")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    if s.has_sgdb_api_key {
                                        "••••••••  (paste new key to replace)"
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
                .pt(2.0)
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
                        .hover(gp.primary.alpha(0.32))
                        .on_press(|s: &mut AppState| s.save_api_keys())
                        .child(svg(&icons::CHECK, 12.0, gp.primary))
                        .child(text("Save API Keys").font(typo::BUTTON).color(gp.primary)),
                ),
        );

    // Compact Download Region (CDN) Switcher — applies live via CDP without restarting Steam
    let mut region_row1 = row().w_full().gap(6.0).center_y();
    let mut region_row2 = row().w_full().gap(6.0).center_y();
    for (idx, &(cid, rname)) in AppState::available_download_regions().iter().enumerate() {
        let active = s.download_region_cell_id == cid;
        let pill = row()
            .key(format!("dl-reg-{cid}"))
            .px(9.0)
            .py(4.0)
            .radius(6.0)
            .fill(if active {
                gp.primary.alpha(0.20)
            } else {
                rgba(255, 255, 255, 7)
            })
            .border(
                1.0,
                if active {
                    gp.accent_border
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(gp.accent_soft)
            .on_press(move |s: &mut AppState| s.set_download_region(cid))
            .child(
                text(rname)
                    .font(typo::MONO_SM)
                    .color(if active {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            );
        if idx < 6 {
            region_row1 = region_row1.child(pill);
        } else {
            region_row2 = region_row2.child(pill);
        }
    }

    let region_section = col()
        .w_full()
        .gap(7.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("DOWNLOAD REGION (CDN)")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text(format!(
                        "Active: {} (Cell {}) · Live CDP switch",
                        s.download_region_label(),
                        s.download_region_cell_id
                    ))
                    .font(typo::MONO_SM)
                    .color(gp.primary),
                ),
        )
        .child(region_row1)
        .child(region_row2);

    // Compact System Readiness Strip (helps first-run Linux users spot optional deps immediately)
    let sr = s.system_readiness;
    let ready_chip = |lbl: &'static str, ok: bool| {
        row()
            .px(8.0)
            .py(3.0)
            .gap(5.0)
            .center_y()
            .radius(999.0)
            .fill(if ok {
                palette::PLAYABLE_GREEN_BG
            } else {
                palette::UPDATE_AMBER_BG
            })
            .child(svg(
                &icons::DOT,
                6.0,
                if ok {
                    palette::PLAYABLE_GREEN
                } else {
                    palette::UPDATE_AMBER
                },
            ))
            .child(
                text(lbl)
                    .font(typo::MONO_SM)
                    .color(if ok {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    }),
            )
    };
    let all_ready = sr.steam_ok
        && sr.goldberg_shim_ok
        && sr.libmpv_ok
        && sr.archive_ok
        && sr.picker_ok
        && sr.cgroup_reclaim_ok;
    let mut readiness_section = col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("SYSTEM READINESS")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text(if all_ready {
                        "All Linux features active"
                    } else {
                        "Amber items are optional — features degrade cleanly"
                    })
                    .font(typo::MONO_SM)
                    .color(if all_ready {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::UPDATE_AMBER
                    }),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(ready_chip("Steam", sr.steam_ok))
                .child(ready_chip("0 MB Shim", sr.goldberg_shim_ok))
                .child(ready_chip("libmpv", sr.libmpv_ok))
                .child(ready_chip("Archives", sr.archive_ok))
                .child(ready_chip("Picker", sr.picker_ok))
                .child(ready_chip("cgroup v2", sr.cgroup_reclaim_ok)),
        );
    if !sr.goldberg_shim_ok {
        readiness_section = readiness_section.child(
            text("0 MB Shim missing — place Goldberg (gbe_fork) libs in ~/.local/share/vapor/shim/ (using Headless Steam)")
                .font(typo::MONO_SM)
                .color(palette::UPDATE_AMBER)
                .wrap(),
        );
    }

    let about_disclaimer = col()
        .w_full()
        .gap(3.0)
        .child(
            text(format!(
                "Vapor v{}  ·  Unofficial native Rust client for Steam (not affiliated with or endorsed by Valve Corporation).",
                env!("CARGO_PKG_VERSION")
            ))
            .font(typo::MONO_SM)
            .color(palette::TEXT_MUTED)
            .wrap(),
        )
        .child(
            text("Steam and the Steam logo are trademarks of Valve Corporation. Game artwork belongs to respective owners.")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );

    let modal_body = col()
        .key("account-modal-scroll")
        .w_full()
        .gap(12.0)
        .max_h(530.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(accounts_col)
        .child(account_actions)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(region_section)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(readiness_section)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(api_section)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(about_disclaimer);

    let modal = col()
        .key("account-modal-card")
        .w(640.0)
        .padding(20.0)
        .gap(12.0)
        .radius(16.0)
        .fill(gp.bg_deep.alpha(0.95))
        .border(1.0, gp.accent_border)
        .backdrop_blur(28.0)
        .child(header)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(modal_body);

    el().key("account-modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 198))
        .center()
        .child(modal)
}

/// Add a Non-Steam Game or Windows Installer (runs directly via any installed Proton/GE-Proton
/// or Native Linux with an isolated Wine prefix and 0 MB Steam overhead).
fn add_non_steam_modal(s: &AppState, gp: GamePalette) -> El {
    let mut rt_row = row().w_full().gap(6.0).center_y();
    for (i, rt) in s.available_runtimes.iter().take(6).enumerate() {
        let on = s.add_game_runtime_idx == i;
        let short = if rt.len() > 20 {
            format!("{}…", &rt[..19])
        } else {
            rt.clone()
        };
        rt_row = rt_row.child(
            row()
                .key(format!("add-rt-{i}"))
                .px(9.0)
                .py(5.0)
                .radius(6.0)
                .fill(if on {
                    gp.primary.alpha(0.20)
                } else {
                    rgba(255, 255, 255, 7)
                })
                .border(
                    1.0,
                    if on {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .hover(gp.accent_soft)
                .on_press(move |s: &mut AppState| s.add_game_runtime_idx = i)
                .child(
                    text(short)
                        .font(typo::MONO_SM)
                        .color(if on {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ),
        );
    }

    let modal = col()
        .key("add-game-modal-card")
        .w(600.0)
        .padding(24.0)
        .gap(14.0)
        .radius(16.0)
        .fill(gp.bg_deep.alpha(0.95))
        .border(1.0, gp.accent_border)
        .backdrop_blur(28.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(12.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .center_y()
                        .child(
                            row()
                                .w(34.0)
                                .h(34.0)
                                .center()
                                .radius(9.0)
                                .fill(gp.accent_soft)
                                .border(1.0, gp.accent_border)
                                .child(svg(&icons::PLUS, 14.0, gp.primary)),
                        )
                        .child(
                            col()
                                .gap(2.0)
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text("ADD NON-STEAM GAME / PROTON INSTALLER")
                                        .font(typo::LABEL)
                                        .color(gp.primary),
                                )
                                .child(
                                    text("Direct Proton / Native launch with isolated prefix (0 MB Steam)")
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_MUTED)
                                        .truncate(),
                                ),
                        ),
                )
                .child(
                    row()
                        .key("close-add-game-modal")
                        .padding(7.0)
                        .radius(7.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.add_game_modal_open = false)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("EXECUTABLE (.EXE / INSTALLER / LINUX BINARY)")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .center_y()
                        .child(
                            row()
                                .grow(1.0)
                                .h(36.0)
                                .px(10.0)
                                .center_y()
                                .radius(7.0)
                                .fill(rgba(0, 0, 0, 95))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .child(
                                    text_input(&s.add_game_exe, typo::MONO_SM)
                                        .key("input-add-game-exe")
                                        .single_line()
                                        .w_full()
                                        .color(palette::TEXT)
                                        .placeholder(
                                            "/path/to/game.exe or setup.exe…",
                                            palette::TEXT_MUTED,
                                        )
                                        .on_edit(|s: &mut AppState| &mut s.add_game_exe),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-browse-add-exe")
                                .h(36.0)
                                .px(14.0)
                                .gap(6.0)
                                .center_y()
                                .radius(7.0)
                                .fill(rgba(255, 255, 255, 10))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(gp.accent_soft)
                                .on_press(|s: &mut AppState| s.browse_add_game_exe())
                                .child(svg(&icons::FOLDER, 12.0, gp.primary))
                                .child(text("Browse…").font(typo::BUTTON).color(palette::TEXT)),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("GAME TITLE")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    row()
                        .w_full()
                        .h(36.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&s.add_game_title, typo::MONO_SM)
                                .key("input-add-game-title")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder("e.g. Cyberpunk 2077 or Game Installer", palette::TEXT_MUTED)
                                .on_edit(|s: &mut AppState| &mut s.add_game_title),
                        ),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("PROTON / LINUX RUNNER")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(rt_row),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("LAUNCH OPTIONS (OPTIONAL)")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    row()
                        .w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&s.add_game_launch_opts, typo::MONO_SM)
                                .key("input-add-game-opts")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    "e.g. gamemoderun mangohud %command%",
                                    palette::TEXT_MUTED,
                                )
                                .on_edit(|s: &mut AppState| &mut s.add_game_launch_opts)
                                .on_submit(|s: &mut AppState, _| s.confirm_add_non_steam_game(false)),
                        ),
                ),
        )
        .child(
            text("Tip: To install a Windows game, add setup.exe + click Add & Launch, then use Change Executable (or Run EXE in Prefix) in the game page once installed.")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_end()
                .child(
                    row()
                        .key("btn-add-game-only")
                        .h(36.0)
                        .px(14.0)
                        .center()
                        .radius(8.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.confirm_add_non_steam_game(false))
                        .child(text("Add to Library").font(typo::BUTTON).color(palette::TEXT)),
                )
                .child(
                    row()
                        .key("btn-add-game-launch")
                        .h(36.0)
                        .px(16.0)
                        .gap(7.0)
                        .center_y()
                        .radius(8.0)
                        .fill(gp.primary)
                        .hover(gp.primary.alpha(0.88))
                        .on_press(|s: &mut AppState| s.confirm_add_non_steam_game(true))
                        .child(svg(&icons::PLAY, 11.0, gp.accent_ink))
                        .child(
                            text("Add & Launch Now")
                                .font(typo::BUTTON)
                                .color(gp.accent_ink),
                        ),
                ),
        );

    el().key("add-game-modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 198))
        .center()
        .child(modal)
}

/// Interactive Sequential Patch Chainer modal (strictly for manual / Non-Steam games).
fn patch_chainer_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(pc) = &s.patch_chainer else {
        return el();
    };
    let can_run = !pc.running && !pc.queue.is_empty();
    let mode_badge = if pc.is_windows {
        format!("WINEPREFIX · {}", pc.runtime)
    } else {
        "Native Linux · sh".into()
    };

    let mut queue_col = col().w_full().gap(6.0);
    if pc.queue.is_empty() {
        queue_col = queue_col.child(
            row()
                .w_full()
                .h(58.0)
                .px(14.0)
                .center()
                .radius(8.0)
                .fill(rgba(0, 0, 0, 70))
                .border(1.0, palette::HAIRLINE_SOFT)
                .child(
                    text("Add a folder or select multiple .exe / .sh / .msi patch files (never renamed on disk).")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .wrap(),
                ),
        );
    } else {
        let len = pc.queue.len();
        for (i, item) in pc.queue.iter().enumerate() {
            let (status_label, status_color) = match &item.status {
                crate::patch_chainer::PatchStepStatus::Pending => {
                    ("Queued".to_string(), palette::TEXT_MUTED)
                }
                crate::patch_chainer::PatchStepStatus::Checking => {
                    ("Checking…".to_string(), palette::UPDATE_AMBER)
                }
                crate::patch_chainer::PatchStepStatus::Running => {
                    ("Running…".to_string(), gp.primary)
                }
                crate::patch_chainer::PatchStepStatus::Done { note, .. } => {
                    (format!("OK · {note}"), palette::PLAYABLE_GREEN)
                }
                crate::patch_chainer::PatchStepStatus::WarningNoChanges(_) => {
                    ("WARN · 0 files changed".to_string(), palette::UPDATE_AMBER)
                }
                crate::patch_chainer::PatchStepStatus::Failed(e) => {
                    (format!("FAIL · {e}"), palette::DANGER_RED)
                }
            };
            let integrity_note = match &item.integrity {
                Some(crate::patch_chainer::IntegrityStatus::Passed(m)) => {
                    Some((format!("✓ {m}"), palette::PLAYABLE_GREEN))
                }
                Some(crate::patch_chainer::IntegrityStatus::Skipped(m)) => {
                    Some((m.clone(), palette::TEXT_MUTED))
                }
                Some(crate::patch_chainer::IntegrityStatus::Failed(m)) => {
                    Some((format!("✗ {m}"), palette::DANGER_RED))
                }
                None => None,
            };
            let mut info_col = col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(format!("{}. {}", i + 1, item.name))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT)
                        .truncate(),
                )
                .child(
                    text(status_label)
                        .font(typo::MONO_SM)
                        .color(status_color)
                        .truncate(),
                );
            if let Some((txt, colr)) = integrity_note {
                info_col = info_col.child(text(txt).font(typo::MONO_SM).color(colr).truncate());
            }

            let mut row_el = row()
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(rgba(255, 255, 255, 8))
                .border(1.0, palette::HAIRLINE_SOFT)
                .child(info_col);

            if !pc.running {
                if i > 0 {
                    row_el = row_el.child(
                        row()
                            .key(format!("pc-up-{i}"))
                            .w(26.0)
                            .h(26.0)
                            .center()
                            .radius(6.0)
                            .fill(rgba(255, 255, 255, 10))
                            .hover(palette::HOVER_WHITE)
                            .on_press(move |s: &mut AppState| s.patch_chainer_move_up(i))
                            .child(text("↑").font(typo::MONO_SM).color(palette::TEXT)),
                    );
                }
                if i + 1 < len {
                    row_el = row_el.child(
                        row()
                            .key(format!("pc-dn-{i}"))
                            .w(26.0)
                            .h(26.0)
                            .center()
                            .radius(6.0)
                            .fill(rgba(255, 255, 255, 10))
                            .hover(palette::HOVER_WHITE)
                            .on_press(move |s: &mut AppState| s.patch_chainer_move_down(i))
                            .child(text("↓").font(typo::MONO_SM).color(palette::TEXT)),
                    );
                }
                row_el = row_el.child(
                    row()
                        .key(format!("pc-rm-{i}"))
                        .w(26.0)
                        .h(26.0)
                        .center()
                        .radius(6.0)
                        .fill(rgba(255, 255, 255, 10))
                        .hover(palette::DANGER_RED_BG)
                        .on_press(move |s: &mut AppState| s.patch_chainer_remove(i))
                        .child(svg(&icons::CLOSE, 10.0, palette::DANGER_RED)),
                );
            }
            queue_col = queue_col.child(row_el);
        }
    }

    let mut log_col = col().w_full().gap(2.0);
    for line in pc.logs.iter().rev().take(4).rev() {
        log_col = log_col.child(
            text(line.clone())
                .font(typo::MONO_SM)
                .color(palette::TEXT_SECONDARY)
                .truncate(),
        );
    }

    let mut footer = row().w_full().gap(8.0).center_y();
    if let Some(ref _snap) = pc.active_snapshot {
        footer = footer
            .child(
                row()
                    .key("btn-pc-rollback")
                    .h(34.0)
                    .px(12.0)
                    .center()
                    .radius(8.0)
                    .fill(palette::DANGER_RED_BG)
                    .border(1.0, palette::DANGER_RED.alpha(0.45))
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.patch_chainer_rollback())
                    .child(
                        text("Rollback Snapshot")
                            .font(typo::BUTTON)
                            .color(palette::DANGER_RED),
                    ),
            )
            .child(
                row()
                    .key("btn-pc-drop-snap")
                    .h(34.0)
                    .px(10.0)
                    .center()
                    .radius(8.0)
                    .fill(rgba(255, 255, 255, 8))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| s.patch_chainer_delete_snapshot())
                    .child(text("Drop Backup").font(typo::MONO_SM).color(palette::TEXT_MUTED)),
            );
    }
    if pc.finished || pc.baseline_info.is_some() {
        footer = footer.child(
            row()
                .key("btn-pc-save-baseline")
                .h(34.0)
                .px(12.0)
                .center()
                .radius(8.0)
                .fill(rgba(255, 255, 255, 10))
                .border(1.0, palette::HAIRLINE_SOFT)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.patch_chainer_save_baseline())
                .child(
                    text(if let Some((_, count)) = pc.baseline_info {
                        format!("Update Baseline ({count})")
                    } else {
                        "Save Baseline".into()
                    })
                    .font(typo::MONO_SM)
                    .color(palette::TEXT),
                ),
        );
    }
    footer = footer.child(spacer()).child(
        row()
            .key("btn-pc-run")
            .h(36.0)
            .px(16.0)
            .gap(7.0)
            .center_y()
            .radius(8.0)
            .fill(if can_run {
                gp.primary
            } else {
                rgba(255, 255, 255, 14)
            })
            .hover(if can_run {
                gp.primary.alpha(0.88)
            } else {
                rgba(255, 255, 255, 14)
            })
            .on_press(|s: &mut AppState| s.patch_chainer_start())
            .child(
                text(if pc.running {
                    "Running Chain…"
                } else {
                    "Run Patch Chain"
                })
                .font(typo::BUTTON)
                .color(if can_run {
                    gp.accent_ink
                } else {
                    palette::TEXT_MUTED
                }),
            ),
    );

    let modal = col()
        .key("patch-chainer-modal-card")
        .w(680.0)
        .max_h(640.0)
        .padding(20.0)
        .gap(12.0)
        .radius(16.0)
        .fill(gp.glass_strong)
        .border(1.0, gp.accent_border)
        .backdrop_blur(22.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    col()
                        .gap(2.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(format!("SEQUENTIAL PATCH CHAINER — {}", pc.title))
                                .font(typo::LABEL)
                                .color(gp.primary)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "Non-Steam only · {mode_badge} · Target: {}",
                                pc.game_dir.display()
                            ))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED)
                            .truncate(),
                        ),
                )
                .child(
                    row()
                        .key("close-patch-chainer-modal")
                        .padding(7.0)
                        .radius(7.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.close_patch_chainer_modal())
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .key("btn-pc-add-files")
                        .h(32.0)
                        .px(12.0)
                        .center()
                        .radius(7.0)
                        .fill(gp.accent_soft)
                        .border(1.0, gp.accent_border)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.patch_chainer_pick_files())
                        .child(text("+ Add Patch Files").font(typo::MONO_SM).color(gp.primary)),
                )
                .child(
                    row()
                        .key("btn-pc-add-folder")
                        .h(32.0)
                        .px(12.0)
                        .center()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.patch_chainer_pick_folder())
                        .child(text("+ Add Folder").font(typo::MONO_SM).color(palette::TEXT)),
                )
                .child(
                    row()
                        .key("btn-pc-target-dir")
                        .h(32.0)
                        .px(10.0)
                        .center()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.patch_chainer_pick_target_dir())
                        .child(text("Target Dir").font(typo::MONO_SM).color(palette::TEXT)),
                )
                .child(spacer())
                .child(
                    row()
                        .key("btn-pc-autosort")
                        .h(32.0)
                        .px(10.0)
                        .center()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 8))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.patch_chainer_auto_sort())
                        .child(text("Auto-Sort").font(typo::MONO_SM).color(palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            row()
                .w_full()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .key("btn-pc-toggle-verify")
                        .h(28.0)
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if pc.verify_integrity {
                            gp.accent_soft
                        } else {
                            rgba(255, 255, 255, 8)
                        })
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .on_press(|s: &mut AppState| s.patch_chainer_toggle_verify())
                        .child(
                            text(if pc.verify_integrity {
                                "✓ Pre-run integrity check"
                            } else {
                                "○ Pre-run integrity check"
                            })
                            .font(typo::MONO_SM)
                            .color(palette::TEXT),
                        ),
                )
                .child(
                    row()
                        .key("btn-pc-toggle-snap")
                        .h(28.0)
                        .px(10.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(if pc.create_snapshot {
                            gp.accent_soft
                        } else {
                            rgba(255, 255, 255, 8)
                        })
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .on_press(|s: &mut AppState| s.patch_chainer_toggle_snapshot())
                        .child(
                            text(if pc.create_snapshot {
                                "✓ CoW snapshot rollback"
                            } else {
                                "○ CoW snapshot rollback"
                            })
                            .font(typo::MONO_SM)
                            .color(palette::TEXT),
                        ),
                ),
        )
        .child(queue_col)
        .child(
            col()
                .w_full()
                .px(10.0)
                .py(8.0)
                .radius(8.0)
                .fill(rgba(0, 0, 0, 85))
                .border(1.0, palette::HAIRLINE_SOFT)
                .child(if pc.logs.is_empty() {
                    text("Ready — pre/post manifest diff runs on each step to catch silent wrong-path installs.")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .truncate()
                } else {
                    log_col
                }),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(footer);

    el().key("patch-chainer-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 198))
        .center()
        .child(modal)
}

/// Pre-install drive & Steam library location picker modal.
fn fmt_cloud_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn fmt_cloud_ts(epoch_secs: u64) -> String {
    if epoch_secs == 0 {
        "—".to_string()
    } else {
        crate::steam::format_relative_timestamp(epoch_secs)
    }
}

fn cloud_diff_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(prompt) = &s.cloud_diff_prompt else {
        return el();
    };
    let mut rows_col = col().w_full().gap(6.0);
    if prompt.diffs.is_empty() {
        rows_col = rows_col.child(
            text("No Steam Cloud remotecache.vdf entries found for this game (saves are local only).")
                .font(typo::BODY)
                .color(palette::TEXT_SECONDARY)
                .wrap(),
        );
    } else {
        for d in &prompt.diffs {
            let (badge_txt, badge_col, badge_bg) = match d.status {
                crate::steam::CloudDiffStatus::Conflict => (
                    "CONFLICT",
                    palette::DANGER_RED,
                    palette::DANGER_RED_BG,
                ),
                crate::steam::CloudDiffStatus::LocalNewer => (
                    "LOCAL NEWER",
                    palette::UPDATE_AMBER,
                    palette::UPDATE_AMBER_BG,
                ),
                crate::steam::CloudDiffStatus::RemoteNewer => (
                    "CLOUD NEWER",
                    gp.primary,
                    gp.accent_soft,
                ),
                crate::steam::CloudDiffStatus::MissingLocal => (
                    "MISSING LOCAL",
                    palette::DANGER_RED,
                    palette::DANGER_RED_BG,
                ),
                crate::steam::CloudDiffStatus::Synced => (
                    "SYNCED",
                    palette::PLAYABLE_GREEN,
                    palette::PLAYABLE_GREEN_BG,
                ),
            };
            rows_col = rows_col.child(
                col()
                    .w_full()
                    .px(12.0)
                    .py(8.0)
                    .gap(4.0)
                    .radius(8.0)
                    .fill(rgba(0, 0, 0, 64))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .gap(10.0)
                            .child(
                                text(d.rel_path.clone())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT)
                                    .w_full()
                                    .wrap(),
                            )
                            .child(
                                row()
                                    .px(7.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .fill(badge_bg)
                                    .child(
                                        text(badge_txt)
                                            .font(typo::BADGE)
                                            .color(badge_col),
                                    ),
                            ),
                    )
                    .child(
                        row()
                            .w_full()
                            .gap(16.0)
                            .center_y()
                            .child(
                                text(format!(
                                    "Local: {} · {}",
                                    fmt_cloud_ts(d.local_time),
                                    fmt_cloud_bytes(d.local_size)
                                ))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                            )
                            .child(
                                text(format!(
                                    "Cloud: {} · {}",
                                    fmt_cloud_ts(d.remote_time),
                                    fmt_cloud_bytes(d.remote_size)
                                ))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                            ),
                    ),
            );
        }
    }

    let refresh_idx = prompt.idx;
    let card = col()
        .key("cloud-diff-modal-card")
        .w(720.0)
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
                        .child(svg(&icons::REFRESH, 15.0, gp.primary))
                        .child(
                            text("CLOUD CONFLICT DIFF RESOLVER")
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-cloud-diff")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.cloud_diff_prompt = None)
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
                    text(format!("{} file(s) tracked", prompt.diffs.len()))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            rows_col
                .max_h(380.0)
                .scroll(ScrollSpec { stick_bottom: false }),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            row()
                                .key("btn-cloud-diff-snapshot")
                                .h(36.0)
                                .px(14.0)
                                .center_y()
                                .radius(8.0)
                                .fill(rgba(255, 255, 255, 14))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.snapshot_cloud_diff_saves())
                                .child(
                                    text("Snapshot Saves (.tar.gz)")
                                        .font(typo::BUTTON)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-cloud-diff-refresh")
                                .h(36.0)
                                .px(14.0)
                                .center_y()
                                .radius(8.0)
                                .fill(rgba(255, 255, 255, 14))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(move |s: &mut AppState| {
                                    s.open_cloud_diff_resolver(refresh_idx);
                                })
                                .child(
                                    text("Refresh")
                                        .font(typo::BUTTON)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                )
                .child(
                    row()
                        .key("btn-cloud-diff-upload")
                        .h(36.0)
                        .px(16.0)
                        .gap(8.0)
                        .center_y()
                        .radius(8.0)
                        .fill(if prompt.uploading {
                            palette::UPDATE_AMBER
                        } else {
                            gp.primary
                        })
                        .hover(gp.primary.alpha(0.86))
                        .on_press(|s: &mut AppState| s.upload_cloud_diff_saves())
                        .child(svg(&icons::REFRESH, 13.0, gp.accent_ink))
                        .child(
                            text(if prompt.uploading {
                                "Sync Triggered…"
                            } else {
                                "Upload Local to Steam Cloud"
                            })
                            .font(typo::BUTTON)
                            .color(gp.accent_ink),
                        ),
                ),
        );

    el().key("cloud-diff-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 185))
        .center()
        .modal(false, |s: &mut AppState| s.cloud_diff_prompt = None)
        .child(card)
}

/// Lists every existing Steam library + every mounted data disk without a Steam library yet
/// (automatically creating `<mount>/SteamLibrary` + registering via Steam CDP if selected).
fn install_location_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(prompt) = &s.install_prompt else {
        return el();
    };
    let needed_gb = (prompt.install_mb as f32 / 1024.0).max(0.1);
    let chosen = prompt.drives.get(prompt.selected_drive_idx);
    let chosen_is_current = chosen.is_some_and(|d| {
        prompt.is_move
            && prompt
                .current_library
                .as_ref()
                .is_some_and(|cur| *cur == d.library_path)
    });
    let has_enough_space = chosen.is_some_and(|d| d.free_gb >= needed_gb) && !chosen_is_current;

    let mut list = col().w_full().gap(8.0);
    for (i, d) in prompt.drives.iter().enumerate() {
        let is_current = prompt.is_move
            && prompt
                .current_library
                .as_ref()
                .is_some_and(|cur| *cur == d.library_path);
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
        if is_current {
            badges = badges.child(
                row()
                    .px(7.0)
                    .py(2.0)
                    .radius(4.0)
                    .fill(palette::UPDATE_AMBER_BG)
                    .border(1.0, palette::UPDATE_AMBER.alpha(0.5))
                    .child(
                        text("CURRENT")
                            .font(typo::BADGE)
                            .color(palette::UPDATE_AMBER),
                    ),
            );
        } else if d.library_index.is_some() {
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
                if !is_current {
                    if let Some(p) = &mut s.install_prompt {
                        p.selected_drive_idx = i;
                    }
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

    let cta_label = if prompt.is_move {
        match chosen {
            Some(_d) if chosen_is_current => "Already Here".into(),
            Some(d) if d.library_index.is_none() => format!("Create Library & Move to {}", d.label),
            Some(d) => format!("Move Here ({})", d.label),
            None => "Move Here".into(),
        }
    } else {
        match chosen {
            Some(d) if d.library_index.is_none() => {
                format!("Create Library & Install on {}", d.label)
            }
            Some(d) => format!("Install on {}", d.label),
            None => "Install".into(),
        }
    };
    let header_title = if prompt.is_move {
        "MOVE INSTALL FOLDER"
    } else {
        "CHOOSE INSTALL LOCATION"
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
                            text(header_title)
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

/// Dynamic Step-by-Step Launch Options Walkthrough Modal:
/// Phase 1: Walks through dynamically discovered per-game quirks (`umu-protonfixes` + PCGamingWiki)
///          with plain-English explanations and live editable values.
/// Phase 2: Offers optional system utilities discovered from live hardware/installed wrappers
///          (`gamescope`, `gamemoderun`, `mangohud`, HDR WSI, NVIDIA NVAPI, Wayland) + live preview.
fn category_badge_el(cat: SuggestionCategory, gp: GamePalette) -> El {
    let (bg, fg) = match cat {
        SuggestionCategory::Fix => (palette::UPDATE_AMBER_BG, palette::UPDATE_AMBER),
        SuggestionCategory::Recommended => (gp.accent_soft, gp.primary),
        SuggestionCategory::Tweak => (rgba(255, 255, 255, 14), palette::TEXT_SECONDARY),
        SuggestionCategory::Troubleshoot => (palette::DANGER_RED_BG, palette::DANGER_RED),
    };
    row()
        .px(7.0)
        .py(2.5)
        .radius(5.0)
        .fill(bg)
        .child(text(cat.badge()).font(typo::BADGE).color(fg))
}

fn launch_wizard_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(wiz) = &s.launch_wizard else {
        return el();
    };

    let composed_preview = {
        let p = compose_launch_string(&wiz.draft_toggles);
        if p.is_empty() {
            "(standard default launch — no flags enabled yet)".to_string()
        } else {
            p
        }
    };

    let diagnostics =
        analyze_draft_diagnostics(&wiz.draft_toggles, &s.sys_launch_profile, wiz.is_native_linux);

    // Interactive Guide Focus selector: pivots ordering, choice recommendations & explanations
    // without auto-dumping opaque command packs or hiding orthogonal options like HDR.
    let mut goal_bar = row().w_full().gap(6.0).center_y();
    for &g in GuideGoal::ALL {
        let active = wiz.goal == g;
        goal_bar = goal_bar.child(
            row()
                .key(format!("wiz-goal-{:?}", g))
                .px(10.0)
                .py(5.0)
                .radius(999.0)
                .fill(if active {
                    gp.primary
                } else {
                    rgba(255, 255, 255, 12)
                })
                .border(
                    1.0,
                    if active {
                        gp.primary
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .hover(if active {
                    gp.primary.alpha(0.9)
                } else {
                    palette::HOVER_WHITE
                })
                .on_press(move |s: &mut AppState| s.wizard_set_goal(g))
                .child(
                    text(g.label())
                        .font(typo::BADGE)
                        .color(if active {
                            gp.accent_ink
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ),
        );
    }

    let body = match wiz.phase {
        WizardPhase::Loading => col()
            .w_full()
            .py(34.0)
            .gap(10.0)
            .center()
            .child(
                text("Scanning live community quirks, local mod DLLs, API support & engine metadata…")
                    .font(typo::ROW_TITLE_ACTIVE)
                    .color(palette::TEXT),
            )
            .child(
                text("Local Install Scan · umu-protonfixes · PCGamingWiki API/Video · ProtonDB")
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
            ),
        WizardPhase::Quirks => {
            if let Some(step) = wiz.steps.get(wiz.step_idx) {
                let total_steps = wiz.steps.len();
                match step {
                    WizardStep::Single(q) => {
                        let already_on = wiz
                            .draft_toggles
                            .iter()
                            .any(|t| t.id == q.id && t.enabled);
                        let goal_aligned = q.goal_affinities.contains(&wiz.goal);

                        let mut card = col()
                            .w_full()
                            .padding(15.0)
                            .gap(9.0)
                            .radius(10.0)
                            .fill(rgba(0, 0, 0, 62))
                            .border(1.0, palette::HAIRLINE_SOFT)
                            .child(
                                text(q.label.clone())
                                    .font(typo::STAT_MED)
                                    .color(palette::TEXT),
                            )
                            .child(
                                text(q.description.clone())
                                    .font(typo::BODY)
                                    .color(palette::TEXT_SECONDARY)
                                    .wrap(),
                            );

                        if !q.when_to_use.is_empty() {
                            card = card.child(
                                row()
                                    .w_full()
                                    .px(10.0)
                                    .py(6.0)
                                    .gap(6.0)
                                    .radius(6.0)
                                    .fill(gp.accent_soft)
                                    .child(
                                        text(format!("Why: {}", q.when_to_use))
                                            .w_full()
                                            .font(typo::MONO_SM)
                                            .color(palette::TEXT)
                                            .wrap(),
                                    ),
                            );
                        }
                        if let Some(ref trade) = q.tradeoff {
                            card = card.child(
                                row()
                                    .w_full()
                                    .px(10.0)
                                    .py(5.0)
                                    .radius(6.0)
                                    .fill(palette::UPDATE_AMBER_BG)
                                    .child(
                                        text(format!("Trade-off: {trade}"))
                                            .w_full()
                                            .font(typo::MONO_SM)
                                            .color(palette::UPDATE_AMBER)
                                            .wrap(),
                                    ),
                            );
                        }

                        card = card.child(
                            col()
                                .w_full()
                                .gap(4.0)
                                .child(
                                    text(if q.customizable {
                                        "CUSTOMIZE VALUE (pre-filled from your rig telemetry — edit freely)"
                                    } else {
                                        "COMMAND TOKEN (editable)"
                                    })
                                    .font(typo::BADGE)
                                    .color(gp.primary),
                                )
                                .child(
                                    row()
                                        .w_full()
                                        .h(34.0)
                                        .px(11.0)
                                        .center_y()
                                        .radius(7.0)
                                        .fill(rgba(0, 0, 0, 96))
                                        .border(1.0, gp.accent_border)
                                        .child(
                                            text_input(&wiz.step_input, typo::MONO)
                                                .key("wiz-step-input")
                                                .single_line()
                                                .w_full()
                                                .color(palette::TEXT)
                                                .on_edit(|s: &mut AppState| {
                                                    &mut s
                                                        .launch_wizard
                                                        .as_mut()
                                                        .unwrap()
                                                        .step_input
                                                })
                                                .on_submit(|s: &mut AppState, _| {
                                                    s.wizard_enable_current_and_next()
                                                }),
                                        ),
                                ),
                        );

                        let mut badges = row()
                            .gap(6.0)
                            .center_y()
                            .child(
                                row()
                                    .px(8.0)
                                    .py(2.5)
                                    .radius(5.0)
                                    .fill(gp.accent_soft)
                                    .border(1.0, gp.accent_border)
                                    .child(
                                        text(format!("STEP {} OF {}", wiz.step_idx + 1, total_steps))
                                            .font(typo::BADGE)
                                            .color(gp.primary),
                                    ),
                            )
                            .child(category_badge_el(q.category, gp))
                            .child(
                                row()
                                    .px(7.0)
                                    .py(2.5)
                                    .radius(5.0)
                                    .fill(rgba(255, 255, 255, 14))
                                    .child(
                                        text(q.kind.badge())
                                            .font(typo::BADGE)
                                            .color(palette::TEXT_SECONDARY),
                                    ),
                            )
                            .child(
                                row()
                                    .px(7.0)
                                    .py(2.5)
                                    .radius(5.0)
                                    .fill(palette::PLAYABLE_GREEN_BG)
                                    .child(
                                        text(q.source.clone())
                                            .font(typo::BADGE)
                                            .color(palette::PLAYABLE_GREEN),
                                    ),
                            );
                        if goal_aligned && wiz.goal != GuideGoal::Balanced {
                            badges = badges.child(
                                row()
                                    .px(7.0)
                                    .py(2.5)
                                    .radius(5.0)
                                    .fill(gp.primary.alpha(0.24))
                                    .child(
                                        text(format!("FITS {}", wiz.goal.label().to_uppercase()))
                                            .font(typo::BADGE)
                                            .color(gp.primary),
                                    ),
                            );
                        }

                        col()
                            .w_full()
                            .gap(10.0)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .justify_between()
                                    .child(badges)
                                    .child(
                                        row()
                                            .key("btn-wiz-skip-to-utils")
                                            .px(9.0)
                                            .py(4.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| {
                                                if let Some(w) = &mut s.launch_wizard {
                                                    w.phase = WizardPhase::Utilities;
                                                }
                                            })
                                            .child(
                                                text("Jump to Utilities →")
                                                    .font(typo::MONO_SM)
                                                    .color(palette::TEXT_SECONDARY),
                                            ),
                                    ),
                            )
                            .child(card)
                            .child(wizard_step_nav_row(wiz.step_idx, already_on, false, gp))
                    }
                    WizardStep::Choice {
                        group,
                        title,
                        subtitle,
                        options,
                        recommended_idx,
                        goal_reason,
                    } => {
                        let is_default_sel = wiz.choice_selected.is_none();
                        let mut choice_list = col().w_full().gap(7.0);

                        // First radio choice: Keep Default (no override)
                        choice_list = choice_list.child(
                            col()
                                .key("wiz-choice-default")
                                .w_full()
                                .px(12.0)
                                .py(8.0)
                                .gap(3.0)
                                .radius(8.0)
                                .fill(if is_default_sel {
                                    gp.accent_soft
                                } else {
                                    rgba(0, 0, 0, 48)
                                })
                                .border(
                                    1.0,
                                    if is_default_sel {
                                        gp.primary
                                    } else {
                                        palette::HAIRLINE_SOFT
                                    },
                                )
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.wizard_select_choice(None))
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
                                                    if is_default_sel {
                                                        &icons::CHECK
                                                    } else {
                                                        &icons::DOT
                                                    },
                                                    11.0,
                                                    if is_default_sel {
                                                        gp.primary
                                                    } else {
                                                        palette::TEXT_MUTED
                                                    },
                                                ))
                                                .child(
                                                    text(match group {
                                                        crate::launch_opts::ExclusiveGroup::DisplayBackend => {
                                                            "Keep Default — XWayland (no override)"
                                                        }
                                                        crate::launch_opts::ExclusiveGroup::HdrMode => {
                                                            "Keep Default — SDR Output (no HDR flag)"
                                                        }
                                                        _ => "Keep Default (No override)",
                                                    })
                                                    .font(typo::ROW_TITLE_ACTIVE)
                                                    .color(palette::TEXT),
                                                ),
                                        )
                                        .child(if recommended_idx.is_none() {
                                            row()
                                                .px(7.0)
                                                .py(2.0)
                                                .radius(4.0)
                                                .fill(palette::PLAYABLE_GREEN_BG)
                                                .child(
                                                    text("SAFE DEFAULT")
                                                        .font(typo::BADGE)
                                                        .color(palette::PLAYABLE_GREEN),
                                                )
                                        } else {
                                            el()
                                        }),
                                )
                                .child(
                                    text(match group {
                                        crate::launch_opts::ExclusiveGroup::DisplayBackend => {
                                            "Runs Proton's default X11 compatibility layer (%command%). Best compatibility for multi-launcher games (Ubisoft/EA), anti-cheat, and Steam Overlay. Note: X.Org Server / XWayland 26.1 remain sRGB/SDR only (no native HDR) — choose Native Wayland or Gamescope for HDR."
                                        }
                                        crate::launch_opts::ExclusiveGroup::HdrMode => {
                                            "Leaves HDR disabled (standard sRGB/SDR output). Note: on plain XWayland, DXVK_HDR=1 alone still won't output real HDR to your Wayland compositor without Native Wayland or Gamescope."
                                        }
                                        _ => {
                                            "Let the game choose its default behavior without forcing conflicting flags."
                                        }
                                    })
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_MUTED)
                                    .wrap(),
                                ),
                        );

                        for (oi, opt) in options.iter().enumerate() {
                            let selected = wiz.choice_selected == Some(oi);
                            let is_rec = *recommended_idx == Some(oi);
                            let mut opt_card = col()
                                .key(format!("wiz-choice-{oi}"))
                                .w_full()
                                .px(12.0)
                                .py(8.0)
                                .gap(4.0)
                                .radius(8.0)
                                .fill(if selected {
                                    gp.accent_soft
                                } else {
                                    rgba(0, 0, 0, 54)
                                })
                                .border(
                                    1.0,
                                    if selected {
                                        gp.primary
                                    } else if is_rec {
                                        gp.accent_border
                                    } else {
                                        palette::HAIRLINE_SOFT
                                    },
                                )
                                .hover(palette::HOVER_WHITE)
                                .on_press(move |s: &mut AppState| s.wizard_select_choice(Some(oi)))
                                .child(
                                    row()
                                        .w_full()
                                        .center_y()
                                        .justify_between()
                                        .gap(6.0)
                                        .child(
                                            row()
                                                .gap(8.0)
                                                .center_y()
                                                .child(svg(
                                                    if selected { &icons::CHECK } else { &icons::DOT },
                                                    11.0,
                                                    if selected {
                                                        gp.primary
                                                    } else {
                                                        palette::TEXT_MUTED
                                                    },
                                                ))
                                                .child(
                                                    text(opt.label.clone())
                                                        .font(typo::ROW_TITLE_ACTIVE)
                                                        .color(palette::TEXT),
                                                ),
                                        )
                                        .child({
                                            let mut r = row().gap(5.0).center_y();
                                            if is_rec {
                                                r = r.child(
                                                    row()
                                                        .px(7.0)
                                                        .py(2.0)
                                                        .radius(4.0)
                                                        .fill(gp.primary.alpha(0.26))
                                                        .child(
                                                            text(format!(
                                                                "RECOMMENDED · {}",
                                                                wiz.goal.label().to_uppercase()
                                                            ))
                                                            .font(typo::BADGE)
                                                            .color(gp.primary),
                                                        ),
                                                );
                                            }
                                            r.child(
                                                row()
                                                    .px(6.0)
                                                    .py(2.0)
                                                    .radius(4.0)
                                                    .fill(rgba(255, 255, 255, 12))
                                                    .child(
                                                        text(opt.source.clone())
                                                            .font(typo::BADGE)
                                                            .color(palette::TEXT_MUTED),
                                                    ),
                                            )
                                        }),
                                )
                                .child(
                                    text(opt.description.clone())
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_SECONDARY)
                                        .wrap(),
                                );

                            if !opt.when_to_use.is_empty() {
                                opt_card = opt_card.child(
                                    text(format!("Why: {}", opt.when_to_use))
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT)
                                        .wrap(),
                                );
                            }
                            if let Some(ref trade) = opt.tradeoff {
                                opt_card = opt_card.child(
                                    text(format!("Trade-off: {trade}"))
                                        .font(typo::MONO_SM)
                                        .color(palette::UPDATE_AMBER)
                                        .wrap(),
                                );
                            }
                            choice_list = choice_list.child(opt_card);
                        }

                        let mut card = col()
                            .w_full()
                            .padding(14.0)
                            .gap(8.0)
                            .radius(10.0)
                            .fill(rgba(0, 0, 0, 56))
                            .border(1.0, palette::HAIRLINE_SOFT)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .justify_between()
                                    .child(
                                        text(title.clone())
                                            .font(typo::STAT_MED)
                                            .color(palette::TEXT),
                                    )
                                    .child(
                                        text("Pick 1 (mutually exclusive)")
                                            .font(typo::BADGE)
                                            .color(palette::TEXT_MUTED),
                                    ),
                            )
                            .child(
                                text(subtitle.clone())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY)
                                    .wrap(),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .px(10.0)
                                    .py(5.0)
                                    .radius(6.0)
                                    .fill(gp.accent_soft)
                                    .child(
                                        text(goal_reason.clone())
                                            .w_full()
                                            .font(typo::MONO_SM)
                                            .color(gp.primary)
                                            .wrap(),
                                    ),
                            )
                            .child(
                                choice_list
                                    .max_h(188.0)
                                    .scroll(ScrollSpec { stick_bottom: false }),
                            );

                        // If the selected option is customizable, show editable token bar
                        if let Some(sel_i) = wiz.choice_selected {
                            if options.get(sel_i).is_some_and(|o| o.customizable) {
                                card = card.child(
                                    row()
                                        .w_full()
                                        .h(32.0)
                                        .px(10.0)
                                        .center_y()
                                        .radius(6.0)
                                        .fill(rgba(0, 0, 0, 96))
                                        .border(1.0, gp.accent_border)
                                        .child(
                                            text_input(&wiz.step_input, typo::MONO_SM)
                                                .key("wiz-choice-input")
                                                .single_line()
                                                .w_full()
                                                .color(palette::TEXT)
                                                .on_edit(|s: &mut AppState| {
                                                    &mut s
                                                        .launch_wizard
                                                        .as_mut()
                                                        .unwrap()
                                                        .step_input
                                                })
                                                .on_submit(|s: &mut AppState, _| {
                                                    s.wizard_enable_current_and_next()
                                                }),
                                        ),
                                );
                            }
                        }

                        col()
                            .w_full()
                            .gap(10.0)
                            .child(
                                row()
                                    .w_full()
                                    .center_y()
                                    .justify_between()
                                    .child(
                                        row()
                                            .gap(6.0)
                                            .center_y()
                                            .child(
                                                row()
                                                    .px(8.0)
                                                    .py(2.5)
                                                    .radius(5.0)
                                                    .fill(gp.accent_soft)
                                                    .border(1.0, gp.accent_border)
                                                    .child(
                                                        text(format!(
                                                            "STEP {} OF {}",
                                                            wiz.step_idx + 1,
                                                            total_steps
                                                        ))
                                                        .font(typo::BADGE)
                                                        .color(gp.primary),
                                                    ),
                                            )
                                            .child(
                                                row()
                                                    .px(7.0)
                                                    .py(2.5)
                                                    .radius(5.0)
                                                    .fill(palette::PLAYABLE_GREEN_BG)
                                                    .child(
                                                        text(group.badge())
                                                            .font(typo::BADGE)
                                                            .color(palette::PLAYABLE_GREEN),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        row()
                                            .key("btn-wiz-skip-to-utils")
                                            .px(9.0)
                                            .py(4.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| {
                                                if let Some(w) = &mut s.launch_wizard {
                                                    w.phase = WizardPhase::Utilities;
                                                }
                                            })
                                            .child(
                                                text("Jump to Utilities →")
                                                    .font(typo::MONO_SM)
                                                    .color(palette::TEXT_SECONDARY),
                                            ),
                                    ),
                            )
                            .child(card)
                            .child(wizard_step_nav_row(wiz.step_idx, true, true, gp))
                    }
                }
            } else {
                col()
            }
        }
        WizardPhase::Utilities => {
            let mut ulist = col().w_full().gap(8.0);
            for (ui, u) in wiz.utilities.iter().enumerate() {
                let active = wiz
                    .draft_toggles
                    .iter()
                    .any(|t| t.id == u.id && t.enabled);
                let fits_goal = u.goal_affinities.contains(&wiz.goal)
                    && wiz.goal != GuideGoal::Balanced;

                let mut item = col()
                    .key(format!("wiz-util-{ui}"))
                    .w_full()
                    .px(13.0)
                    .py(9.0)
                    .gap(5.0)
                    .radius(9.0)
                    .fill(if active {
                        gp.accent_soft
                    } else {
                        rgba(0, 0, 0, 52)
                    })
                    .border(
                        1.0,
                        if active {
                            gp.primary
                        } else if fits_goal {
                            gp.accent_border
                        } else {
                            palette::HAIRLINE_SOFT
                        },
                    )
                    .child(
                        row()
                            .w_full()
                            .center_y()
                            .justify_between()
                            .hover(palette::HOVER_WHITE)
                            .on_press(move |s: &mut AppState| s.wizard_toggle_utility(ui))
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(svg(
                                        if active { &icons::CHECK } else { &icons::DOT },
                                        11.0,
                                        if active {
                                            gp.primary
                                        } else {
                                            palette::TEXT_MUTED
                                        },
                                    ))
                                    .child(
                                        text(u.label.clone())
                                            .font(typo::ROW_TITLE_ACTIVE)
                                            .color(palette::TEXT),
                                    ),
                            )
                            .child({
                                let mut badges = row().gap(5.0).center_y();
                                if fits_goal {
                                    badges = badges.child(
                                        row()
                                            .px(6.0)
                                            .py(2.0)
                                            .radius(4.0)
                                            .fill(gp.primary.alpha(0.24))
                                            .child(
                                                text(wiz.goal.label().to_uppercase())
                                                    .font(typo::BADGE)
                                                    .color(gp.primary),
                                            ),
                                    );
                                }
                                badges
                                    .child(
                                        row()
                                            .px(6.0)
                                            .py(2.0)
                                            .radius(4.0)
                                            .fill(rgba(255, 255, 255, 12))
                                            .child(
                                                text(u.source.clone())
                                                    .font(typo::BADGE)
                                                    .color(palette::TEXT_MUTED),
                                            ),
                                    )
                                    .child(
                                        row()
                                            .px(7.0)
                                            .py(2.0)
                                            .radius(4.0)
                                            .fill(if active {
                                                palette::PLAYABLE_GREEN_BG
                                            } else {
                                                rgba(255, 255, 255, 14)
                                            })
                                            .child(
                                                text(if active { "ENABLED" } else { "OFF" })
                                                    .font(typo::BADGE)
                                                    .color(if active {
                                                        palette::PLAYABLE_GREEN
                                                    } else {
                                                        palette::TEXT_MUTED
                                                    }),
                                            ),
                                    )
                            }),
                    )
                    .child(
                        text(u.description.clone())
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY)
                            .wrap(),
                    );

                if !u.when_to_use.is_empty() {
                    item = item.child(
                        text(format!("Why: {}", u.when_to_use))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT)
                            .wrap(),
                    );
                }
                if let Some(ref trade) = u.tradeoff {
                    item = item.child(
                        text(format!("Trade-off: {trade}"))
                            .font(typo::MONO_SM)
                            .color(palette::UPDATE_AMBER)
                            .wrap(),
                    );
                }

                if u.id == "wrap:gamescope" && active {
                    item = item.child(
                        row()
                            .w_full()
                            .h(32.0)
                            .px(10.0)
                            .center_y()
                            .radius(6.0)
                            .fill(rgba(0, 0, 0, 96))
                            .border(1.0, gp.accent_border)
                            .child(
                                text_input(&wiz.gamescope_input, typo::MONO_SM)
                                    .key("wiz-gamescope-edit")
                                    .single_line()
                                    .w_full()
                                    .color(palette::TEXT)
                                    .on_edit(|s: &mut AppState| {
                                        &mut s.launch_wizard.as_mut().unwrap().gamescope_input
                                    })
                                    .on_submit(|s: &mut AppState, _| {
                                        s.wizard_sync_gamescope_input()
                                    }),
                            ),
                    );
                }
                ulist = ulist.child(item);
            }

            col()
                .w_full()
                .gap(9.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .justify_between()
                        .child(
                            text(if wiz.steps.is_empty() {
                                "NO SPECIAL ENGINE QUIRKS FOUND · OPTIONAL SYSTEM UTILITIES"
                            } else {
                                "FINAL STEP · OPTIONAL SYSTEM UTILITIES (ORDERED FOR YOUR GOAL)"
                            })
                            .font(typo::LABEL)
                            .color(gp.primary),
                        )
                        .child(if !wiz.steps.is_empty() {
                            row()
                                .key("btn-wiz-back-quirks")
                                .px(8.0)
                                .py(3.0)
                                .radius(5.0)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.wizard_prev_step())
                                .child(
                                    text("← Review Game Options")
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_SECONDARY),
                                )
                        } else {
                            el()
                        }),
                )
                .child(
                    ulist
                        .max_h(245.0)
                        .scroll(ScrollSpec { stick_bottom: false }),
                )
        }
    };

    let mut preview_block = col().w_full().gap(5.0);
    if !diagnostics.is_empty() {
        let mut dcol = col()
            .w_full()
            .px(11.0)
            .py(6.0)
            .gap(3.0)
            .radius(7.0)
            .fill(palette::UPDATE_AMBER_BG)
            .border(1.0, palette::UPDATE_AMBER.alpha(0.45));
        for note in diagnostics {
            dcol = dcol.child(
                text(note)
                    .w_full()
                    .font(typo::MONO_SM)
                    .color(palette::UPDATE_AMBER)
                    .wrap(),
            );
        }
        preview_block = preview_block.child(dcol);
    }
    preview_block = preview_block
        .child(
            text("LIVE LAUNCH COMMAND PREVIEW")
                .font(typo::BADGE)
                .color(palette::TEXT_MUTED),
        )
        .child(
            el().w_full()
                .px(12.0)
                .py(7.0)
                .radius(7.0)
                .fill(rgba(0, 0, 0, 72))
                .clip_rounded(7.0)
                .child(
                    text(crate::launch_opts::format_launch_display_wrapped(
                        &composed_preview,
                    ))
                        .w_full()
                        .font(typo::MONO_SM)
                        .color(gp.primary)
                        .wrap(),
                ),
        );

    let modal = col()
        .key("launch-wizard-card")
        .w(740.0)
        .padding(16.0)
        .gap(9.0)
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
                        .gap(9.0)
                        .center_y()
                        .child(svg(&icons::SPARKLE, 15.0, gp.primary))
                        .child(
                            text(format!("GUIDED LAUNCH SETUP · {}", wiz.title))
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-launch-wizard")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.launch_wizard = None)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .gap(8.0)
                .child(
                    text(format!("Rig: {}", s.sys_launch_profile.summary_line()))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .truncate(),
                )
                .child({
                    let mut tags = row().gap(5.0).center_y();
                    tags = tags.child(
                        row()
                            .px(6.0)
                            .py(2.0)
                            .radius(4.0)
                            .fill(rgba(255, 255, 255, 14))
                            .child(
                                text(if wiz.is_native_linux { "Native" } else { "Proton" })
                                    .font(typo::BADGE)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    );
                    if let Some(ref tier) = wiz.protondb_tier {
                        tags = tags.child(
                            row()
                                .px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(palette::PLAYABLE_GREEN_BG)
                                .child(
                                    text(format!("ProtonDB: {tier}"))
                                        .font(typo::BADGE)
                                        .color(palette::PLAYABLE_GREEN),
                                ),
                        );
                    }
                    if let Some(badge) = wiz.deck_compat.as_ref().and_then(|d| d.badge()) {
                        let (bg, fg) = match wiz.deck_compat.as_ref().map(|d| d.category).unwrap_or(0) {
                            3 => (palette::PLAYABLE_GREEN_BG, palette::PLAYABLE_GREEN),
                            2 => (palette::UPDATE_AMBER_BG, palette::UPDATE_AMBER),
                            _ => (palette::DANGER_RED_BG, palette::DANGER_RED),
                        };
                        tags = tags.child(
                            row()
                                .px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(bg)
                                .child(text(badge).font(typo::BADGE).color(fg)),
                        );
                    }
                    if let Some(ref rdx) = wiz.renodx_hdr {
                        tags = tags.child(
                            row()
                                .px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(palette::RARITY_EPIC_BG)
                                .child(
                                    text(rdx.clone())
                                        .font(typo::BADGE)
                                        .color(palette::RARITY_EPIC_VIOLET),
                                ),
                        );
                    }
                    if let Some(ref eng) = wiz.detected_engine {
                        tags = tags.child(
                            row()
                                .px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(gp.accent_soft)
                                .child(text(eng.clone()).font(typo::BADGE).color(gp.primary)),
                        );
                    }
                    for mw in wiz.detected_middleware.iter().take(2) {
                        tags = tags.child(
                            row()
                                .px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(palette::RARITY_RARE_BG)
                                .child(
                                    text(mw.clone())
                                        .font(typo::BADGE)
                                        .color(palette::RARITY_RARE_CYAN),
                                ),
                        );
                    }
                    tags
                }),
        )
        .child(if !wiz.advisories.is_empty() && wiz.phase != WizardPhase::Loading {
            let mut acol = col()
                .w_full()
                .px(10.0)
                .py(5.0)
                .gap(2.0)
                .radius(6.0)
                .fill(rgba(255, 255, 255, 10))
                .border(1.0, palette::HAIRLINE_SOFT);
            for adv in wiz.advisories.iter().take(2) {
                acol = acol.child(
                    text(format!("• {adv}"))
                        .w_full()
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                );
            }
            acol
        } else {
            el()
        })
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(8.0)
                        .child(
                            text("GUIDE FOCUS")
                                .font(typo::BADGE)
                                .color(palette::TEXT_MUTED),
                        )
                        .child(goal_bar),
                )
                .child(
                    text(wiz.goal.short_hint())
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED)
                        .wrap(),
                )
                .child(wizard_classifier_rung_strip(wiz, gp)),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(body)
        .child(wizard_upscale_and_lsfg_section(s, wiz, gp))
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(preview_block)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .justify_end()
                .center_y()
                .child(
                    row()
                        .key("btn-wiz-cancel")
                        .h(35.0)
                        .px(14.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 14))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.launch_wizard = None)
                        .child(
                            text("Cancel")
                                .font(typo::BUTTON)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .key("btn-wiz-apply")
                        .h(35.0)
                        .px(18.0)
                        .gap(7.0)
                        .center_y()
                        .radius(7.0)
                        .fill(gp.primary)
                        .hover(gp.primary.alpha(0.86))
                        .on_press(|s: &mut AppState| s.wizard_apply_and_save())
                        .child(svg(&icons::CHECK, 12.0, gp.accent_ink))
                        .child(
                            text("Apply & Save to Steam")
                                .font(typo::BUTTON)
                                .color(gp.accent_ink),
                        ),
                ),
        );

    el().key("launch-wizard-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(5, 7, 11, 182))
        .center()
        .child(modal)
}

fn wizard_step_nav_row(step_idx: usize, already_on: bool, is_choice: bool, gp: GamePalette) -> El {
    let mut right = row().gap(8.0);
    if !is_choice {
        right = right.child(
            row()
                .key("btn-wiz-skip")
                .h(34.0)
                .px(14.0)
                .center_y()
                .radius(7.0)
                .fill(rgba(255, 255, 255, 14))
                .border(1.0, palette::HAIRLINE_SOFT)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.wizard_skip_current())
                .child(
                    text("Skip")
                        .font(typo::BUTTON)
                        .color(palette::TEXT_SECONDARY),
                ),
        );
    }
    right = right.child(
        row()
            .key("btn-wiz-enable")
            .h(34.0)
            .px(16.0)
            .gap(6.0)
            .center_y()
            .radius(7.0)
            .fill(gp.primary)
            .hover(gp.primary.alpha(0.86))
            .on_press(|s: &mut AppState| s.wizard_enable_current_and_next())
            .child(svg(&icons::CHECK, 12.0, gp.accent_ink))
            .child(
                text(if is_choice {
                    "Continue →"
                } else if already_on {
                    "Keep & Next →"
                } else {
                    "Enable & Next →"
                })
                .font(typo::BUTTON)
                .color(gp.accent_ink),
            ),
    );

    row()
        .w_full()
        .justify_between()
        .center_y()
        .child(
            row()
                .key("btn-wiz-back")
                .h(34.0)
                .px(12.0)
                .center_y()
                .radius(7.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.wizard_prev_step())
                .child(
                    text("← Back")
                        .font(typo::BUTTON)
                        .color(if step_idx > 0 {
                            palette::TEXT_SECONDARY
                        } else {
                            palette::TEXT_MUTED
                        }),
                ),
        )
        .child(right)
}

/// Linux Storage Hygiene modal: surfaces orphaned `compatdata` (Wine prefixes) and `shadercache`
/// folders left behind after uninstalling games, with a save-presence guard and 1-click reclaim.
fn storage_hygiene_modal(s: &AppState, gp: GamePalette) -> El {
    let total_mb: f32 = s.orphan_bloat.iter().map(|e| e.size_mb).sum();
    let total_lbl = if total_mb >= 1024.0 {
        format!("{:.2} GB reclaimable", total_mb / 1024.0)
    } else {
        format!("{:.0} MB reclaimable", total_mb)
    };

    let mut list = col()
        .w_full()
        .max_h(340.0)
        .gap(6.0)
        .scroll(ScrollSpec { stick_bottom: false });

    if s.orphan_bloat.is_empty() {
        list = list.child(
            el().w_full().py(24.0).center().child(
                text("No orphaned Proton prefixes or shader caches detected — your libraries are clean.")
                    .font(typo::BODY)
                    .color(palette::PLAYABLE_GREEN),
            ),
        );
    } else {
        for (i, item) in s.orphan_bloat.iter().enumerate() {
            let sz_str = if item.size_mb >= 1024.0 {
                format!("{:.2} GB", item.size_mb / 1024.0)
            } else {
                format!("{:.0} MB", item.size_mb)
            };
            let title_hint = s
                .games
                .iter()
                .find(|g| g.appid == item.appid)
                .map(|g| format!("{} ({})", g.title, item.appid))
                .unwrap_or_else(|| format!("AppID {}", item.appid));
            let path_for_open = item.path.to_string_lossy().into_owned();
            list = list.child(
                row()
                    .key(format!("orphan-row-{i}"))
                    .w_full()
                    .px(12.0)
                    .py(9.0)
                    .gap(10.0)
                    .center_y()
                    .justify_between()
                    .radius(8.0)
                    .fill(rgba(0, 0, 0, 62))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(2.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .center_y()
                                    .child(
                                        text(item.kind.to_uppercase())
                                            .font(typo::BADGE)
                                            .color(gp.primary),
                                    )
                                    .child(
                                        text(title_hint)
                                            .font(typo::MONO_SM)
                                            .color(palette::TEXT)
                                            .truncate(),
                                    )
                                    .child(if item.has_saves {
                                        row()
                                            .px(6.0)
                                            .py(2.0)
                                            .radius(4.0)
                                            .fill(palette::UPDATE_AMBER_BG)
                                            .child(
                                                text("HAS SAVES")
                                                    .font(typo::BADGE)
                                                    .color(palette::UPDATE_AMBER),
                                            )
                                    } else {
                                        el()
                                    }),
                            )
                            .child(
                                text(item.path.to_string_lossy().into_owned())
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_MUTED)
                                    .truncate_middle(),
                            ),
                    )
                    .child(
                        row()
                            .gap(8.0)
                            .center_y()
                            .child(text(sz_str).font(typo::MONO_SM).color(palette::TEXT_SECONDARY))
                            .child(
                                row()
                                    .key(format!("orphan-open-{i}"))
                                    .px(8.0)
                                    .py(5.0)
                                    .radius(6.0)
                                    .fill(rgba(255, 255, 255, 10))
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(move |s: &mut AppState| {
                                        s.open_folder(&path_for_open, "orphan folder")
                                    })
                                    .child(svg(&icons::FOLDER, 12.0, palette::TEXT_SECONDARY)),
                            )
                            .child(
                                row()
                                    .key(format!("orphan-del-{i}"))
                                    .px(10.0)
                                    .py(5.0)
                                    .radius(6.0)
                                    .fill(palette::DANGER_RED_BG)
                                    .border(1.0, palette::DANGER_RED.alpha(0.45))
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(move |s: &mut AppState| s.reclaim_orphan_bloat(i))
                                    .child(
                                        text("RECLAIM")
                                            .font(typo::BADGE)
                                            .color(palette::DANGER_RED),
                                    ),
                            ),
                    ),
            );
        }
    }

    let card = col()
        .key("storage-hygiene-card")
        .w(680.0)
        .padding(22.0)
        .gap(13.0)
        .radius(14.0)
        .fill(gp.glass_strong)
        .border_gradient(1.5, gp.primary.alpha(0.75), gp.secondary.alpha(0.45))
        .backdrop_blur(20.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(svg(&icons::TRASH, 15.0, gp.primary))
                        .child(
                            text(format!("LINUX STORAGE HYGIENE  ·  {total_lbl}"))
                                .font(typo::LABEL)
                                .color(gp.primary),
                        ),
                )
                .child(
                    row()
                        .key("close-hygiene-modal")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.storage_hygiene_open = false)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            text("Orphaned Wine prefixes (compatdata) and Vulkan/DXVK shader caches left behind after uninstalls. Inspect any HAS SAVES folder before reclaiming.")
                .font(typo::BODY)
                .color(palette::TEXT_SECONDARY)
                .wrap(),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(list);

    el().key("storage-hygiene-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 185))
        .center()
        .child(card)
}

fn wizard_classifier_rung_strip(wiz: &crate::model::LaunchWizardState, gp: GamePalette) -> El {
    let mut pills = row().gap(5.0).center_y();
    for r in 0u8..=3u8 {
        let active = wiz.rung == r;
        pills = pills.child(
            row()
                .key(format!("wiz-rung-{r}"))
                .px(8.0)
                .py(3.0)
                .radius(6.0)
                .fill(if active {
                    gp.accent_soft
                } else {
                    rgba(255, 255, 255, 8)
                })
                .border(
                    1.0,
                    if active {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.wizard_set_rung(r))
                .child(
                    text(format!("R{r}"))
                        .font(typo::BADGE)
                        .color(if active {
                            gp.primary
                        } else {
                            palette::TEXT_MUTED
                        }),
                ),
        );
    }

    let reason = wiz
        .signal_reasons
        .first()
        .cloned()
        .unwrap_or_else(|| format!("Predicted: {}", wiz.predicted_tier.label()));

    col()
        .w_full()
        .mt(4.0)
        .px(10.0)
        .py(7.0)
        .gap(4.0)
        .radius(8.0)
        .fill(rgba(0, 0, 0, 55))
        .border(1.0, palette::HAIRLINE_SOFT)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .justify_between()
                .child(
                    text(format!(
                        "ROUTE: {}  ·  {}",
                        wiz.predicted_tier.label(),
                        crate::launch_classifier::rung_label(wiz.rung)
                    ))
                    .font(typo::BADGE)
                    .color(gp.secondary)
                    .truncate(),
                )
                .child(pills),
        )
        .child(
            text(reason)
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .truncate(),
        )
}

fn wizard_upscale_and_lsfg_section(s: &AppState, wiz: &crate::model::LaunchWizardState, gp: GamePalette) -> El {
    use crate::launch_classifier::{UpscaleMode, compute_upscale_presets};
    let sys = &s.sys_launch_profile;
    let lsfg_ready = sys.has_lsfg_vk && sys.lossless_dll_path.is_some();
    let header_arrow = if wiz.upscale_panel_open { "▾" } else { "▸" };
    let active_tag = if wiz.upscale_mode != UpscaleMode::Off || wiz.lsfg.enabled {
        format!(
            "  ·  {}{}",
            wiz.upscale_mode.label(),
            if wiz.lsfg.enabled { " + lsfg-vk" } else { "" }
        )
    } else {
        String::new()
    };

    let mut wrap = col().w_full().gap(6.0).child(
        row()
            .key("btn-wiz-upscale-toggle")
            .w_full()
            .px(10.0)
            .py(7.0)
            .center_y()
            .justify_between()
            .radius(8.0)
            .fill(rgba(255, 255, 255, 7))
            .border(1.0, palette::HAIRLINE_SOFT)
            .hover(palette::HOVER_WHITE)
            .on_press(|s: &mut AppState| s.wizard_toggle_upscale_panel())
            .child(
                text(format!(
                    "{header_arrow} Upscaling & Frame Gen (Gamescope FSR/NIS · lsfg-vk){active_tag}"
                ))
                .font(typo::BADGE)
                .color(if wiz.upscale_panel_open {
                    gp.primary
                } else {
                    palette::TEXT_SECONDARY
                }),
            )
            .child(
                text(if wiz.upscale_panel_open {
                    "Hide"
                } else {
                    "Expand"
                })
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
            ),
    );

    if !wiz.upscale_panel_open {
        return wrap;
    }

    let mut mode_row = row().w_full().gap(6.0).center_y().child(
        text("SPATIAL UPSCALER")
            .font(typo::BADGE)
            .color(palette::TEXT_MUTED),
    );
    for m in [UpscaleMode::Off, UpscaleMode::Fsr, UpscaleMode::Nis] {
        let on = wiz.upscale_mode == m;
        mode_row = mode_row.child(
            row()
                .key(format!("wiz-upscale-mode-{m:?}"))
                .px(9.0)
                .py(4.0)
                .radius(6.0)
                .fill(if on {
                    gp.primary
                } else {
                    rgba(255, 255, 255, 10)
                })
                .border(1.0, palette::HAIRLINE_SOFT)
                .on_press(move |s: &mut AppState| s.wizard_set_upscale_mode(m))
                .child(text(m.label()).font(typo::BADGE).color(if on {
                    gp.accent_ink
                } else {
                    palette::TEXT_SECONDARY
                })),
        );
    }
    if wiz.upscale_mode == UpscaleMode::Fsr {
        mode_row = mode_row.child(
            row()
                .key("wiz-fsr-sharpness")
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(rgba(255, 255, 255, 10))
                .border(1.0, palette::HAIRLINE_SOFT)
                .on_press(|s: &mut AppState| s.wizard_cycle_upscale_sharpness())
                .child(
                    text(format!("Sharpness: {}", wiz.upscale_sharpness))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT),
                ),
        );
    }

    let presets = compute_upscale_presets(sys.monitor_w, sys.monitor_h);
    let mut preset_row = row().w_full().gap(5.0).center_y();
    for (pi, p) in presets.iter().enumerate() {
        let on = wiz.upscale_mode != UpscaleMode::Off && wiz.upscale_preset_idx == pi;
        preset_row = preset_row.child(
            row()
                .key(format!("wiz-upscale-preset-{pi}"))
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .fill(if on {
                    gp.accent_soft
                } else {
                    rgba(255, 255, 255, 8)
                })
                .border(
                    1.0,
                    if on {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .on_press(move |s: &mut AppState| s.wizard_set_upscale_preset(pi))
                .child(
                    text(format!("{}×{}", p.width, p.height))
                        .font(typo::MONO_SM)
                        .color(if on { gp.primary } else { palette::TEXT_MUTED }),
                ),
        );
    }

    let status_text = format!(
        "Layer: {}  ·  Lossless.dll: {}",
        if sys.has_lsfg_vk { "OK" } else { "Missing" },
        if sys.lossless_dll_path.is_some() {
            "OK"
        } else {
            "Missing"
        }
    );
    let mut lsfg_row = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(
            text("LSFG-VK FRAME GEN")
                .font(typo::BADGE)
                .color(palette::TEXT_MUTED),
        )
        .child(
            text(status_text)
                .font(typo::MONO_SM)
                .color(if lsfg_ready {
                    palette::PLAYABLE_GREEN
                } else {
                    palette::UPDATE_AMBER
                }),
        );
    if lsfg_ready {
        lsfg_row = lsfg_row
            .child(
                row()
                    .key("wiz-lsfg-toggle")
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(if wiz.lsfg.enabled {
                        gp.primary
                    } else {
                        rgba(255, 255, 255, 10)
                    })
                    .on_press(|s: &mut AppState| s.wizard_toggle_lsfg())
                    .child(
                        text(if wiz.lsfg.enabled { "Enabled" } else { "Off" })
                            .font(typo::BADGE)
                            .color(if wiz.lsfg.enabled {
                                gp.accent_ink
                            } else {
                                palette::TEXT
                            }),
                    ),
            )
            .child(
                row()
                    .key("wiz-lsfg-mult")
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(rgba(255, 255, 255, 10))
                    .on_press(|s: &mut AppState| s.wizard_cycle_lsfg_mult())
                    .child(
                        text(format!("{}x", wiz.lsfg.multiplier))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT),
                    ),
            )
            .child(
                row()
                    .key("wiz-lsfg-flow")
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(rgba(255, 255, 255, 10))
                    .on_press(|s: &mut AppState| s.wizard_cycle_lsfg_flow())
                    .child(
                        text(format!("Flow {}%", wiz.lsfg.flow_scale))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT),
                    ),
            )
            .child(
                row()
                    .key("wiz-lsfg-perf")
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(if wiz.lsfg.perf_mode {
                        gp.accent_soft
                    } else {
                        rgba(255, 255, 255, 10)
                    })
                    .on_press(|s: &mut AppState| s.wizard_toggle_lsfg_perf())
                    .child(
                        text("Perf Mode")
                            .font(typo::MONO_SM)
                            .color(palette::TEXT),
                    ),
            )
            .child(
                row()
                    .key("wiz-lsfg-cap")
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(rgba(255, 255, 255, 10))
                    .on_press(|s: &mut AppState| s.wizard_cycle_lsfg_cap())
                    .child(
                        text(if wiz.lsfg.fps_cap > 0 {
                            format!("Cap {} FPS", wiz.lsfg.fps_cap)
                        } else {
                            "No Cap".into()
                        })
                        .font(typo::MONO_SM)
                        .color(palette::TEXT),
                    ),
            );
    }

    let mut panel = col()
        .w_full()
        .padding(10.0)
        .gap(7.0)
        .radius(8.0)
        .fill(rgba(0, 0, 0, 62))
        .border(1.0, palette::HAIRLINE_SOFT)
        .child(mode_row)
        .child(preset_row)
        .child(lsfg_row);
    if !lsfg_ready {
        panel = panel.child(
            text("Install the lsfg-vk Vulkan layer (e.g. lsfg-vk-git) + Steam Lossless Scaling to auto-inject ENABLE_LSFG/LSFGVK_ENV vars.")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );
    }
    wrap = wrap.child(panel);
    wrap
}

/// 10-Second Crash Autopsy modal: pops automatically if a launched game dies within 20s with stderr/Proton logs.
fn crash_autopsy_modal(s: &AppState, gp: GamePalette) -> El {
    let Some((appid, title, tail)) = &s.crash_autopsy else {
        return el();
    };
    let aid = *appid;
    let bumped = s.last_auto_bumped_rung.filter(|(id, _, _)| *id == aid);
    let mut card = col()
        .key("crash-autopsy-card")
        .w(700.0)
        .padding(22.0)
        .gap(12.0)
        .radius(14.0)
        .fill(gp.glass_strong)
        .border(1.5, palette::DANGER_RED.alpha(0.75))
        .backdrop_blur(20.0)
        .child(
            row()
                .w_full()
                .justify_between()
                .center_y()
                .child(
                    text(format!("CRASH AUTOPSY  ·  {} (APPID {})", title.to_uppercase(), appid))
                        .font(typo::LABEL)
                        .color(palette::DANGER_RED),
                )
                .child(
                    row()
                        .key("close-crash-modal")
                        .padding(6.0)
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.crash_autopsy = None)
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(
            text("Exited within seconds of launch. Last 25 log lines (stderr / Proton log):")
                .font(typo::BODY)
                .color(palette::TEXT_SECONDARY),
        )
        .child(
            el().w_full()
                .max_h(320.0)
                .padding(12.0)
                .radius(8.0)
                .fill(rgba(0, 0, 0, 128))
                .border(1.0, palette::HAIRLINE_SOFT)
                .scroll(ScrollSpec { stick_bottom: true })
                .child(
                    text(tail.clone())
                        .w_full()
                        .font(typo::MONO_SM)
                        .color(palette::TEXT)
                        .wrap(),
                ),
        );

    if let Some((_, old_r, new_r)) = bumped {
        card = card.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .justify_between()
                .radius(8.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.5))
                .child(
                    text(format!(
                        "Auto-escalated display route: Rung {old_r} → Rung {new_r} for next launch"
                    ))
                    .font(typo::MONO_SM)
                    .color(palette::UPDATE_AMBER),
                )
                .child(
                    row()
                        .gap(6.0)
                        .child(
                            row()
                                .key("btn-crash-undo-rung")
                                .px(9.0)
                                .py(4.0)
                                .radius(6.0)
                                .fill(rgba(255, 255, 255, 12))
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.undo_auto_bumped_rung())
                                .child(
                                    text("Undo")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-crash-reset-rung")
                                .px(9.0)
                                .py(4.0)
                                .radius(6.0)
                                .fill(rgba(255, 255, 255, 12))
                                .hover(palette::HOVER_WHITE)
                                .on_press(move |s: &mut AppState| s.reset_game_display_rung(aid))
                                .child(
                                    text("Reset R0")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT),
                                ),
                        ),
                ),
        );
    }

    el().key("crash-autopsy-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 185))
        .center()
        .child(card)
}

fn format_file_bytes(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.0} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

fn mod_archive_installer_modal(s: &AppState, gp: GamePalette) -> El {
    let Some(m) = s.mod_archive_modal.as_ref() else {
        return el();
    };
    let game = s
        .games
        .iter()
        .find(|g| g.appid == m.preview.appid)
        .unwrap_or_else(|| s.selected_game());

    let total_files = m.preview.files.len();
    let selected_count = m.preview.files.iter().filter(|f| f.selected).count();
    let clutter_count = m.preview.files.iter().filter(|f| f.is_clutter).count();

    // 1. Destination folder chips: every pre-detected & user-added ModRoot + Game Root + Custom Folder
    let mut dest_chips = row().w_full().gap(6.0).flex_wrap().center_y();
    for r in &game.mod_roots {
        let on = m.target_key == r.key;
        let rk = r.key.clone();
        dest_chips = dest_chips.child(
            row()
                .key(format!("mod-inst-dest-{rk}"))
                .px(10.0)
                .py(5.0)
                .radius(6.0)
                .fill(if on {
                    gp.primary.alpha(0.20)
                } else {
                    rgba(255, 255, 255, 7)
                })
                .border(
                    1.0,
                    if on {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .hover(gp.accent_soft)
                .on_press(move |s: &mut AppState| {
                    if let Some(ref mut modal) = s.mod_archive_modal {
                        modal.target_key = rk.clone();
                    }
                })
                .child(
                    text(r.label.clone())
                        .font(typo::MONO_SM)
                        .color(if on {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ),
        );
    }

    let is_game_root = m.target_key == "__game_root__";
    dest_chips = dest_chips.child(
        row()
            .key("mod-inst-dest-root")
            .px(10.0)
            .py(5.0)
            .radius(6.0)
            .fill(if is_game_root {
                gp.primary.alpha(0.20)
            } else {
                rgba(255, 255, 255, 7)
            })
            .border(
                1.0,
                if is_game_root {
                    gp.accent_border
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(gp.accent_soft)
            .on_press(|s: &mut AppState| {
                if let Some(ref mut modal) = s.mod_archive_modal {
                    modal.target_key = "__game_root__".into();
                }
            })
            .child(
                text("Game Root")
                    .font(typo::MONO_SM)
                    .color(if is_game_root {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            ),
    );

    let is_custom = m.target_key == "__custom__";
    dest_chips = dest_chips.child(
        row()
            .key("mod-inst-dest-custom")
            .px(10.0)
            .py(5.0)
            .radius(6.0)
            .fill(if is_custom {
                gp.primary.alpha(0.20)
            } else {
                rgba(255, 255, 255, 7)
            })
            .border(
                1.0,
                if is_custom {
                    gp.accent_border
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(gp.accent_soft)
            .on_press(|s: &mut AppState| {
                if let Some(ref mut modal) = s.mod_archive_modal {
                    modal.target_key = "__custom__".into();
                }
            })
            .child(
                text("Custom Path…")
                    .font(typo::MONO_SM)
                    .color(if is_custom {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            ),
    );

    let resolved_dest_preview = if is_game_root {
        game.game_path.clone()
    } else if is_custom {
        let c = m.custom_dir.text.trim();
        if c.is_empty() {
            "Enter or browse a destination folder below".to_string()
        } else {
            c.to_string()
        }
    } else if let Some(r) = game.mod_roots.iter().find(|r| r.key == m.target_key) {
        r.abs_path.to_string_lossy().into_owned()
    } else {
        game.game_path.clone()
    };

    let mut dest_block = col()
        .w_full()
        .gap(6.0)
        .child(
            text("DESTINATION FOLDER")
                .font(typo::LABEL)
                .color(palette::TEXT_SECONDARY),
        )
        .child(dest_chips)
        .child(
            text(format!("→ {resolved_dest_preview}"))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .truncate(),
        );

    if is_custom {
        dest_block = dest_block.child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&m.custom_dir, typo::MONO_SM)
                                .key("input-mod-archive-custom-dir")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    "/path/to/destination or relative subfolder…",
                                    palette::TEXT_MUTED,
                                )
                                .on_edit(|s: &mut AppState| {
                                    &mut s.mod_archive_modal.as_mut().unwrap().custom_dir
                                }),
                        ),
                )
                .child(
                    row()
                        .key("btn-mod-archive-browse-dir")
                        .h(34.0)
                        .px(12.0)
                        .gap(6.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(gp.accent_soft)
                        .on_press(|s: &mut AppState| s.mod_archive_browse_custom_dir())
                        .child(svg(&icons::FOLDER, 12.0, gp.primary))
                        .child(text("Browse…").font(typo::BUTTON).color(palette::TEXT)),
                ),
        );
    }

    // 2. Top-level folders quick toggles + optional "Strip folder" unwrap for variant folders (Option A / B)
    let folders_block = if !m.preview.top_folders.is_empty() {
        let mut frow = row().w_full().gap(6.0).flex_wrap().center_y();
        for folder in &m.preview.top_folders {
            let total_in = m
                .preview
                .files
                .iter()
                .filter(|f| &f.top_folder == folder)
                .count();
            let sel_in = m
                .preview
                .files
                .iter()
                .filter(|f| &f.top_folder == folder && f.selected)
                .count();
            let all_on = total_in > 0 && sel_in == total_in;
            let some_on = sel_in > 0;
            let stripped = m.strip_folder.as_deref() == Some(folder.as_str());
            let f_toggle = folder.clone();
            let f_strip = folder.clone();

            let mut fchip = row()
                .key(format!("mod-inst-folder-wrap-{folder}"))
                .center_y()
                .radius(6.0)
                .fill(if some_on {
                    gp.accent_soft
                } else {
                    rgba(255, 255, 255, 5)
                })
                .border(
                    1.0,
                    if stripped {
                        gp.primary
                    } else if some_on {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .child(
                    row()
                        .key(format!("mod-inst-folder-{folder}"))
                        .px(8.0)
                        .py(4.0)
                        .gap(5.0)
                        .center_y()
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| s.mod_archive_toggle_folder(&f_toggle))
                        .child(
                            text(if all_on {
                                "☑"
                            } else if some_on {
                                "◩"
                            } else {
                                "☐"
                            })
                            .font(typo::MONO_SM)
                            .color(if some_on {
                                gp.primary
                            } else {
                                palette::TEXT_MUTED
                            }),
                        )
                        .child(
                            text(format!("{folder}/ ({sel_in}/{total_in})"))
                                .font(typo::MONO_SM)
                                .color(if some_on {
                                    palette::TEXT
                                } else {
                                    palette::TEXT_MUTED
                                }),
                        ),
                );
            // Allow unwrapping a variant folder (e.g. "Option A/") directly into destination root
            fchip = fchip.child(
                row()
                    .key(format!("mod-inst-strip-{folder}"))
                    .px(6.0)
                    .py(4.0)
                    .radius(6.0)
                    .hover(gp.accent_soft)
                    .on_press(move |s: &mut AppState| {
                        s.mod_archive_toggle_strip_folder(f_strip.clone())
                    })
                    .child(
                        text(if stripped { "Base ✓" } else { "Use as Base" })
                            .font(typo::BADGE)
                            .color(if stripped {
                                gp.primary
                            } else {
                                palette::TEXT_MUTED
                            }),
                    ),
            );
            frow = frow.child(fchip);
        }
        Some(
            col()
                .w_full()
                .gap(5.0)
                .child(
                    text("ARCHIVE FOLDERS (CLICK TO TOGGLE · 'USE AS BASE' STRIPS TOP FOLDER)")
                        .font(typo::LABEL)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(frow),
        )
    } else {
        None
    };

    // 3. Scrollable per-file checklist
    let q = m.file_filter.text.trim().to_lowercase();
    let mut file_list = col().w_full().gap(4.0);
    let mut shown = 0usize;
    for (idx, f) in m.preview.files.iter().enumerate() {
        if !q.is_empty() && !f.rel_path.to_lowercase().contains(&q) {
            continue;
        }
        if shown >= 250 {
            file_list = file_list.child(
                text(format!(
                    "… {} more files (use filter or folder toggles above)",
                    total_files.saturating_sub(shown)
                ))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
            );
            break;
        }
        shown += 1;
        let display_path = if let Some(ref pref) = m.strip_folder {
            let p_slash = format!("{pref}/");
            f.rel_path
                .strip_prefix(&p_slash)
                .unwrap_or(&f.rel_path)
                .to_string()
        } else {
            f.rel_path.clone()
        };
        let mut r = row()
            .key(format!("mod-inst-file-{idx}"))
            .w_full()
            .px(9.0)
            .py(5.0)
            .gap(8.0)
            .center_y()
            .justify_between()
            .radius(6.0)
            .fill(if f.selected {
                rgba(255, 255, 255, 7)
            } else {
                rgba(0, 0, 0, 35)
            })
            .hover(gp.accent_soft)
            .on_press(move |s: &mut AppState| s.mod_archive_toggle_file(idx))
            .child(
                row()
                    .gap(8.0)
                    .center_y()
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        text(if f.selected { "☑" } else { "☐" })
                            .font(typo::MONO_SM)
                            .color(if f.selected {
                                gp.primary
                            } else {
                                palette::TEXT_MUTED
                            }),
                    )
                    .child(
                        text(display_path)
                            .font(typo::MONO_SM)
                            .color(if f.selected {
                                palette::TEXT
                            } else {
                                palette::TEXT_MUTED
                            })
                            .truncate(),
                    ),
            );
        let mut right_meta = row().gap(8.0).center_y();
        if f.is_clutter {
            right_meta = right_meta.child(
                text("clutter")
                    .font(typo::BADGE)
                    .color(palette::UPDATE_AMBER),
            );
        }
        right_meta = right_meta.child(
            text(format_file_bytes(f.size_bytes))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );
        r = r.child(right_meta);
        file_list = file_list.child(r);
    }

    let mut card = col()
        .key("mod-archive-modal-card")
        .w(740.0)
        .padding(22.0)
        .gap(12.0)
        .radius(16.0)
        .fill(gp.bg_deep.alpha(0.96))
        .border(1.0, gp.accent_border)
        .backdrop_blur(28.0)
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(2.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(format!("INSTALL MOD ARCHIVE · {}", m.preview.archive_name))
                                .font(typo::LABEL)
                                .color(gp.primary)
                                .truncate(),
                        )
                        .child(
                            text(format!(
                                "{selected_count} of {total_files} files selected{}",
                                if clutter_count > 0 {
                                    format!(" · {clutter_count} likely clutter auto-unchecked")
                                } else {
                                    String::new()
                                }
                            ))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .key("btn-close-mod-archive-modal")
                        .w(30.0)
                        .h(30.0)
                        .center()
                        .radius(7.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.cancel_mod_archive_modal())
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .w_full()
                .gap(5.0)
                .child(text("MOD NAME").font(typo::LABEL).color(palette::TEXT_SECONDARY))
                .child(
                    row()
                        .w_full()
                        .h(34.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&m.mod_name, typo::MONO_SM)
                                .key("input-mod-archive-name")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder("Mod display name…", palette::TEXT_MUTED)
                                .on_edit(|s: &mut AppState| {
                                    &mut s.mod_archive_modal.as_mut().unwrap().mod_name
                                }),
                        ),
                ),
        )
        .child(dest_block);

    if let Some(fb) = folders_block {
        card = card.child(fb);
    }

    card = card
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .justify_between()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            row()
                                .key("btn-mod-sel-all")
                                .px(8.0)
                                .py(4.0)
                                .radius(5.0)
                                .fill(rgba(255, 255, 255, 8))
                                .hover(gp.accent_soft)
                                .on_press(|s: &mut AppState| s.mod_archive_select_all(true))
                                .child(text("Select All").font(typo::BADGE).color(palette::TEXT)),
                        )
                        .child(
                            row()
                                .key("btn-mod-sel-clean")
                                .px(8.0)
                                .py(4.0)
                                .radius(5.0)
                                .fill(gp.accent_soft)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.mod_archive_select_mod_files_only())
                                .child(text("Mod Files Only").font(typo::BADGE).color(gp.primary)),
                        )
                        .child(
                            row()
                                .key("btn-mod-sel-none")
                                .px(8.0)
                                .py(4.0)
                                .radius(5.0)
                                .fill(rgba(255, 255, 255, 8))
                                .hover(gp.accent_soft)
                                .on_press(|s: &mut AppState| s.mod_archive_select_all(false))
                                .child(text("None").font(typo::BADGE).color(palette::TEXT_SECONDARY)),
                        ),
                )
                .child(
                    row()
                        .w(230.0)
                        .h(28.0)
                        .px(8.0)
                        .center_y()
                        .radius(6.0)
                        .fill(rgba(0, 0, 0, 90))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&m.file_filter, typo::MONO_SM)
                                .key("input-mod-archive-filter")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder("Filter files…", palette::TEXT_MUTED)
                                .on_edit(|s: &mut AppState| {
                                    &mut s.mod_archive_modal.as_mut().unwrap().file_filter
                                }),
                        ),
                ),
        )
        .child(
            el().w_full()
                .max_h(250.0)
                .padding(8.0)
                .radius(8.0)
                .fill(rgba(0, 0, 0, 95))
                .border(1.0, palette::HAIRLINE_SOFT)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(file_list),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .justify_end()
                .child(
                    row()
                        .key("btn-cancel-mod-archive")
                        .px(14.0)
                        .py(8.0)
                        .radius(8.0)
                        .fill(rgba(255, 255, 255, 8))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.cancel_mod_archive_modal())
                        .child(text("Cancel").font(typo::BUTTON).color(palette::TEXT_SECONDARY)),
                )
                .child(
                    row()
                        .key("btn-confirm-mod-archive")
                        .px(16.0)
                        .py(8.0)
                        .radius(8.0)
                        .fill(if selected_count > 0 {
                            gp.primary
                        } else {
                            rgba(255, 255, 255, 10)
                        })
                        .hover(gp.primary.alpha(0.86))
                        .on_press(|s: &mut AppState| s.confirm_mod_archive_install())
                        .child(
                            text(format!(
                                "Install ({selected_count} file{})",
                                if selected_count == 1 { "" } else { "s" }
                            ))
                            .font(typo::BUTTON)
                            .color(if selected_count > 0 {
                                rgba(14, 16, 20, 255)
                            } else {
                                palette::TEXT_MUTED
                            }),
                        ),
                ),
        );

    el().key("mod-archive-modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 185))
        .center()
        .child(card)
}

fn mod_bisector_modal(s: &AppState, gp: GamePalette) -> El {
    use crate::mod_manager::{BisectModKind, BisectModRole, BisectPhase};

    let Some(b) = s.active_bisect.as_ref() else {
        return el();
    };
    let game = s
        .games
        .iter()
        .find(|g| g.appid == b.appid)
        .unwrap_or_else(|| s.selected_game());

    let pinned_n = b.pinned_count();
    let unpinned_n = b.unpinned_pool_count();
    let est_steps = b.estimated_total_steps();
    let suggested_unpinned = b.suggested_unpinned_count();

    let subtitle = match b.phase {
        BisectPhase::Setup => format!(
            "{} enabled mod(s) · {} pinned baseline · ~{} bisect step(s)",
            b.mods.len(),
            pinned_n,
            est_steps
        ),
        BisectPhase::Testing => format!(
            "Step {} · {} suspect(s) remaining · {} pinned baseline always ON",
            b.step,
            b.suspect_count(),
            pinned_n
        ),
        BisectPhase::Verifying => format!(
            "Verification pass · Testing {} suspect(s) alone with {} pinned baseline",
            b.suspect_count(),
            pinned_n
        ),
        BisectPhase::Found => format!(
            "Narrowed to {} suspect mod(s) in {} step(s){}",
            b.suspect_count(),
            b.step,
            if b.verified { " · Verified standalone" } else { "" }
        ),
        BisectPhase::PairwiseConflict => format!(
            "Pairwise conflict detected after {} step(s) · {} suspect(s) clean alone",
            b.step,
            b.suspect_count()
        ),
    };

    let mut card = col()
        .key("mod-bisector-modal-card")
        .w(680.0)
        .padding(22.0)
        .gap(12.0)
        .radius(16.0)
        .fill(gp.bg_deep.alpha(0.97))
        .border(1.0, gp.accent_border)
        .backdrop_blur(18.0)
        .modal(false, |s: &mut AppState| s.close_mod_bisector())
        .child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    col()
                        .gap(2.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child(
                            text(format!("MOD CRASH BISECTOR · {}", game.title.to_uppercase()))
                                .font(typo::LABEL)
                                .color(gp.primary)
                                .truncate(),
                        )
                        .child(
                            text(subtitle)
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .key("btn-close-mod-bisector")
                        .w(30.0)
                        .h(30.0)
                        .center()
                        .radius(7.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.close_mod_bisector())
                        .child(svg(&icons::CLOSE, 13.0, palette::TEXT_SECONDARY)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));

    if !b.protected_loaders.is_empty() {
        card = card.child(
            row()
                .w_full()
                .px(10.0)
                .py(6.0)
                .gap(8.0)
                .center_y()
                .radius(7.0)
                .fill(palette::PLAYABLE_GREEN_BG)
                .border(1.0, palette::PLAYABLE_GREEN.alpha(0.35))
                .child(svg(&icons::CHECK, 11.0, palette::PLAYABLE_GREEN))
                .child(
                    text(format!(
                        "Protected loaders (never disabled): {}",
                        b.protected_loaders.join(" · ")
                    ))
                    .font(typo::MONO_SM)
                    .color(palette::PLAYABLE_GREEN)
                    .w_full()
                    .wrap(),
                ),
        );
    }

    match b.phase {
        BisectPhase::Setup => {
            const ROW_H: f32 = 34.0;
            const VIEWPORT_H: f32 = 450.0;

            let q = s.mod_bisector_search.text.trim().to_lowercase();
            let pinned_only = s.mod_bisector_pinned_only;

            // Zero-allocation match pass using precomputed lowercase strings
            let matching_idxs: Rc<Vec<usize>> = Rc::new(
                b.mods
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| {
                        if pinned_only && m.role != BisectModRole::Pinned {
                            return false;
                        }
                        if q.is_empty() {
                            return true;
                        }
                        m.name_lower.contains(&q) || m.root_lower.contains(&q)
                    })
                    .map(|(i, _)| i)
                    .collect(),
            );

            let total_matches = matching_idxs.len();
            let list_body = if total_matches == 0 {
                col()
                    .w_full()
                    .child(
                        text(if pinned_only {
                            "No pinned baseline mods yet — click mods in the list to pin them."
                        } else {
                            "No mods match this filter."
                        })
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                    )
            } else {
                let idxs_key = Rc::clone(&matching_idxs);
                let idxs_build = Rc::clone(&matching_idxs);
                col()
                    .key("bisect-virtual-rows")
                    .w_full()
                    .gap(4.0)
                    .growth(GrowthSpec::default())
                    .virtual_rows(
                        total_matches,
                        ROW_H + 4.0,
                        move |_s: &AppState, i| {
                            let idx = idxs_key.get(i).copied().unwrap_or(i);
                            Cow::Owned(format!("bisect-r-{idx}"))
                        },
                        move |s: &AppState, i| {
                            let Some(idx) = idxs_build.get(i).copied() else {
                                return el().h(ROW_H);
                            };
                            let Some(m) = s
                                .active_bisect
                                .as_ref()
                                .and_then(|bs| bs.mods.get(idx))
                            else {
                                return el().h(ROW_H);
                            };
                            let is_pinned = m.role == BisectModRole::Pinned;
                            let key = m.key;
                            let kind_tag = match m.key.kind {
                                BisectModKind::Local => m.root_label.as_str(),
                                BisectModKind::Workshop => "Workshop",
                            };
                            let mut right_meta = row().gap(6.0).center_y();
                            if m.suggested_pin {
                                let badge_lbl = m.pin_reason.as_deref().unwrap_or("Framework");
                                right_meta = right_meta.child(
                                    text(badge_lbl)
                                        .font(typo::BADGE)
                                        .color(if is_pinned {
                                            gp.primary.alpha(0.85)
                                        } else {
                                            palette::UPDATE_AMBER
                                        }),
                                );
                            }
                            right_meta = right_meta
                                .child(
                                    text(kind_tag)
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_MUTED),
                                )
                                .child(
                                    row()
                                        .px(7.0)
                                        .py(2.0)
                                        .radius(4.0)
                                        .fill(if is_pinned {
                                            gp.primary.alpha(0.22)
                                        } else {
                                            rgba(255, 255, 255, 7)
                                        })
                                        .child(
                                            text(if is_pinned { "PINNED" } else { "Bisect Pool" })
                                                .font(typo::BADGE)
                                                .color(if is_pinned {
                                                    gp.primary
                                                } else {
                                                    palette::TEXT_MUTED
                                                }),
                                        ),
                                );

                            row()
                                .w_full()
                                .h(ROW_H)
                                .px(10.0)
                                .gap(8.0)
                                .center_y()
                                .justify_between()
                                .radius(6.0)
                                .fill(if is_pinned {
                                    gp.accent_soft
                                } else {
                                    rgba(255, 255, 255, 6)
                                })
                                .border(
                                    1.0,
                                    if is_pinned {
                                        gp.accent_border
                                    } else {
                                        rune::Color::TRANSPARENT
                                    },
                                )
                                .hover(palette::HOVER_WHITE)
                                .on_press(move |s: &mut AppState| s.bisect_toggle_pin(key))
                                .child(
                                    row()
                                        .gap(8.0)
                                        .center_y()
                                        .grow(1.0)
                                        .min_w(0.0)
                                        .child(
                                            text(if is_pinned { "★" } else { "○" })
                                                .font(typo::MONO_SM)
                                                .color(if is_pinned {
                                                    gp.primary
                                                } else {
                                                    palette::TEXT_MUTED
                                                }),
                                        )
                                        .child(
                                            text(m.name.clone())
                                                .font(typo::MONO_SM)
                                                .color(if is_pinned {
                                                    palette::TEXT
                                                } else {
                                                    palette::TEXT_SECONDARY
                                                })
                                                .truncate(),
                                        ),
                                )
                                .child(right_meta)
                        },
                    )
                    .virtual_rows_version((b.appid, pinned_only, q.clone(), total_matches, pinned_n))
            };

            let mut tools_row = row()
                .w_full()
                .gap(8.0)
                .center_y()
                .justify_between()
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .h(32.0)
                        .px(10.0)
                        .center_y()
                        .radius(7.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text_input(&s.mod_bisector_search, typo::MONO_SM)
                                .key("input-bisector-pin-search")
                                .single_line()
                                .w_full()
                                .color(palette::TEXT)
                                .placeholder(
                                    "Search mods to pin as baseline (never disabled)…",
                                    palette::TEXT_MUTED,
                                )
                                .on_edit(|s: &mut AppState| &mut s.mod_bisector_search),
                        ),
                )
                .child(
                    row()
                        .key("btn-bisect-filter-pinned")
                        .px(9.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(if pinned_only {
                            gp.primary.alpha(0.22)
                        } else {
                            rgba(255, 255, 255, 8)
                        })
                        .border(
                            1.0,
                            if pinned_only {
                                gp.accent_border
                            } else {
                                palette::HAIRLINE_SOFT
                            },
                        )
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| {
                            s.mod_bisector_pinned_only = !s.mod_bisector_pinned_only;
                            s.reset_bisector_scroll();
                        })
                        .child(
                            text(format!("Pinned ({pinned_n})"))
                                .font(typo::BADGE)
                                .color(if pinned_only {
                                    gp.primary
                                } else {
                                    palette::TEXT_SECONDARY
                                }),
                        ),
                );
            if suggested_unpinned > 0 {
                tools_row = tools_row.child(
                    row()
                        .key("btn-bisect-pin-suggested")
                        .px(10.0)
                        .py(6.0)
                        .radius(7.0)
                        .fill(palette::UPDATE_AMBER_BG)
                        .border(1.0, palette::UPDATE_AMBER.alpha(0.45))
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.bisect_pin_all_suggested())
                        .child(
                            text(format!("Pin {suggested_unpinned} Framework(s)"))
                                .font(typo::BADGE)
                                .color(palette::UPDATE_AMBER),
                        ),
                );
            }

            card = card
                .child(
                    text("Step 1 — Click any essential baseline or dependency mod below to pin it so it stays enabled across every split. Your full load order is snapshotted to disk before any mod is toggled.")
                        .font(typo::BODY)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                )
                .child(tools_row)
                .child(
                    col()
                        .key("bisector-mod-scroll")
                        .w_full()
                        .h(VIEWPORT_H)
                        .padding(8.0)
                        .radius(8.0)
                        .fill(rgba(0, 0, 0, 95))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .scroll(ScrollSpec { stick_bottom: false })
                        .child(list_body),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .justify_end()
                        .child(
                            row()
                                .key("btn-bisect-cancel")
                                .px(14.0)
                                .py(8.0)
                                .radius(8.0)
                                .fill(rgba(255, 255, 255, 8))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.close_mod_bisector())
                                .child(
                                    text("Cancel")
                                        .font(typo::BUTTON)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-bisect-start")
                                .px(16.0)
                                .py(8.0)
                                .radius(8.0)
                                .fill(if unpinned_n >= 2 {
                                    gp.primary
                                } else {
                                    rgba(255, 255, 255, 10)
                                })
                                .hover(gp.primary.alpha(0.86))
                                .on_press(|s: &mut AppState| s.bisect_start())
                                .child(
                                    text(format!(
                                        "Start Bisecting ({unpinned_n} mods · ~{est_steps} steps)"
                                    ))
                                    .font(typo::BUTTON)
                                    .color(if unpinned_n >= 2 {
                                        gp.accent_ink
                                    } else {
                                        palette::TEXT_MUTED
                                    }),
                                ),
                        ),
                );
        }
        BisectPhase::Testing => {
            const PREVIEW_CAP: usize = 35;
            let off_n = b.disabled_half_count();
            let on_n = b.active_half_count();

            let mut off_list = col().w_full().gap(3.0);
            let mut on_list = col().w_full().gap(3.0);
            let mut off_shown = 0usize;
            let mut on_shown = 0usize;
            for m in &b.mods {
                match m.role {
                    BisectModRole::DisabledHalf => {
                        if off_shown < PREVIEW_CAP {
                            off_shown += 1;
                            off_list = off_list.child(
                                text(format!("✕  {}", m.name))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_MUTED)
                                    .truncate(),
                            );
                        }
                    }
                    BisectModRole::Pinned => {
                        if on_shown < PREVIEW_CAP {
                            on_shown += 1;
                            on_list = on_list.child(
                                text(format!("★  {} (pinned)", m.name))
                                    .font(typo::MONO_SM)
                                    .color(gp.primary)
                                    .truncate(),
                            );
                        }
                    }
                    BisectModRole::ActiveHalf => {
                        if on_shown < PREVIEW_CAP {
                            on_shown += 1;
                            on_list = on_list.child(
                                text(format!("●  {}", m.name))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT)
                                    .truncate(),
                            );
                        }
                    }
                    _ => {}
                }
            }
            if off_n > off_shown {
                off_list = off_list.child(
                    text(format!("… +{} more disabled mod(s)", off_n - off_shown))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                );
            }
            let total_on_plus_pin = on_n + pinned_n;
            if total_on_plus_pin > on_shown {
                on_list = on_list.child(
                    text(format!(
                        "… +{} more active/pinned mod(s)",
                        total_on_plus_pin - on_shown
                    ))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
                );
            }

            let stat_chip = |lbl: &str, val: String, col_accent: rune::Color| -> El {
                col()
                    .grow(1.0)
                    .px(12.0)
                    .py(8.0)
                    .gap(2.0)
                    .radius(8.0)
                    .fill(rgba(255, 255, 255, 6))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .child(text(lbl).font(typo::BADGE).color(palette::TEXT_MUTED))
                    .child(text(val).font(typo::MONO_SM).color(col_accent))
            };

            card = card
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .child(stat_chip(
                            "DISABLED HALF (OFF)",
                            format!("{off_n} mod(s)"),
                            palette::UPDATE_AMBER,
                        ))
                        .child(stat_chip(
                            "ACTIVE HALF (ON)",
                            format!("{on_n} mod(s)"),
                            palette::PLAYABLE_GREEN,
                        ))
                        .child(stat_chip(
                            "PINNED BASELINE",
                            format!("{pinned_n} locked ON"),
                            gp.primary,
                        )),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(4.0)
                                .child(
                                    text("CURRENTLY DISABLED HALF")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_SECONDARY),
                                )
                                .child(
                                    col()
                                        .w_full()
                                        .h(165.0)
                                        .padding(8.0)
                                        .radius(8.0)
                                        .fill(rgba(0, 0, 0, 95))
                                        .border(1.0, palette::HAIRLINE_SOFT)
                                        .scroll(ScrollSpec { stick_bottom: false })
                                        .child(off_list),
                                ),
                        )
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(4.0)
                                .child(
                                    text("CURRENTLY ACTIVE + PINNED")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_SECONDARY),
                                )
                                .child(
                                    col()
                                        .w_full()
                                        .h(165.0)
                                        .padding(8.0)
                                        .radius(8.0)
                                        .fill(rgba(0, 0, 0, 95))
                                        .border(1.0, palette::HAIRLINE_SOFT)
                                        .scroll(ScrollSpec { stick_bottom: false })
                                        .child(on_list),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(9.0)
                        .gap(10.0)
                        .center_y()
                        .justify_between()
                        .radius(8.0)
                        .fill(gp.glass)
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .child(
                            text("Launch the game now to test this split, then pick what happened below:")
                                .font(typo::BODY)
                                .color(palette::TEXT_SECONDARY)
                                .wrap(),
                        )
                        .child(
                            row()
                                .key("btn-bisect-launch-game")
                                .px(12.0)
                                .py(7.0)
                                .gap(6.0)
                                .center_y()
                                .radius(7.0)
                                .fill(gp.primary)
                                .hover(gp.primary.alpha(0.86))
                                .on_press(|s: &mut AppState| s.bisect_launch_test())
                                .child(svg(&icons::PLAY, 11.0, gp.accent_ink))
                                .child(
                                    text("Launch Game")
                                        .font(typo::BADGE)
                                        .color(gp.accent_ink),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(
                            col()
                                .key("btn-bisect-crash-gone")
                                .grow(1.0)
                                .px(14.0)
                                .py(11.0)
                                .gap(3.0)
                                .radius(9.0)
                                .fill(palette::PLAYABLE_GREEN.alpha(0.16))
                                .border(1.0, palette::PLAYABLE_GREEN.alpha(0.55))
                                .hover(palette::PLAYABLE_GREEN.alpha(0.24))
                                .on_press(|s: &mut AppState| s.bisect_report_crash_gone())
                                .child(
                                    text("Crash Gone — Bisect Disabled Half")
                                        .font(typo::BUTTON)
                                        .color(palette::PLAYABLE_GREEN),
                                )
                                .child(
                                    text(format!(
                                        "Game worked → culprit is inside the {off_n} disabled mod(s)"
                                    ))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY)
                                    .wrap(),
                                ),
                        )
                        .child(
                            col()
                                .key("btn-bisect-still-crashes")
                                .grow(1.0)
                                .px(14.0)
                                .py(11.0)
                                .gap(3.0)
                                .radius(9.0)
                                .fill(palette::DANGER_RED.alpha(0.16))
                                .border(1.0, palette::DANGER_RED.alpha(0.55))
                                .hover(palette::DANGER_RED.alpha(0.24))
                                .on_press(|s: &mut AppState| s.bisect_report_still_crashes())
                                .child(
                                    text("Still Crashes — Bisect Active Half")
                                        .font(typo::BUTTON)
                                        .color(palette::DANGER_RED),
                                )
                                .child(
                                    text(format!(
                                        "Still broken → narrow down the {on_n} active mod(s)"
                                    ))
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT_SECONDARY)
                                    .wrap(),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .justify_between()
                        .child(
                            row()
                                .key("btn-bisect-restore-mid")
                                .px(12.0)
                                .py(7.0)
                                .radius(8.0)
                                .fill(palette::UPDATE_AMBER_BG)
                                .border(1.0, palette::UPDATE_AMBER.alpha(0.45))
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.bisect_restore_original())
                                .child(
                                    text("Abort & Restore Original Load Order")
                                        .font(typo::BADGE)
                                        .color(palette::UPDATE_AMBER),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-bisect-minimize")
                                .px(14.0)
                                .py(7.0)
                                .radius(8.0)
                                .fill(rgba(255, 255, 255, 8))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.close_mod_bisector())
                                .child(
                                    text("Minimize")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                );
        }
        BisectPhase::Verifying => {
            let mut suspect_list = col().w_full().gap(4.0);
            for m in b.mods.iter().filter(|m| m.role == BisectModRole::Suspect) {
                suspect_list = suspect_list.child(
                    row()
                        .w_full()
                        .px(10.0)
                        .py(6.0)
                        .justify_between()
                        .radius(6.0)
                        .fill(palette::DANGER_RED.alpha(0.12))
                        .border(1.0, palette::DANGER_RED.alpha(0.35))
                        .child(text(m.name.clone()).font(typo::MONO_SM).color(palette::TEXT))
                        .child(
                            text(m.root_label.clone())
                                .font(typo::BADGE)
                                .color(palette::TEXT_MUTED),
                        ),
                );
            }

            card = card
                .child(
                    text(format!(
                        "Only your {pinned_n} pinned baseline mod(s) + the suspect(s) below are enabled right now. Launch once to prove this isn't a pairwise conflict with another mod."
                    ))
                    .font(typo::BODY)
                    .color(palette::TEXT_SECONDARY)
                    .wrap(),
                )
                .child(suspect_list)
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .center_y()
                        .child(
                            row()
                                .key("btn-bisect-verify-launch")
                                .px(13.0)
                                .py(8.0)
                                .gap(6.0)
                                .center_y()
                                .radius(8.0)
                                .fill(gp.primary)
                                .hover(gp.primary.alpha(0.86))
                                .on_press(|s: &mut AppState| s.bisect_launch_test())
                                .child(svg(&icons::PLAY, 11.0, gp.accent_ink))
                                .child(
                                    text("Launch Game")
                                        .font(typo::BUTTON)
                                        .color(gp.accent_ink),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-bisect-verify-crashed")
                                .grow(1.0)
                                .px(12.0)
                                .py(8.0)
                                .center()
                                .radius(8.0)
                                .fill(palette::DANGER_RED.alpha(0.18))
                                .border(1.0, palette::DANGER_RED.alpha(0.55))
                                .hover(palette::DANGER_RED.alpha(0.28))
                                .on_press(|s: &mut AppState| s.bisect_report_still_crashes())
                                .child(
                                    text("Still Crashes (Confirmed)")
                                        .font(typo::BUTTON)
                                        .color(palette::DANGER_RED),
                                ),
                        )
                        .child(
                            row()
                                .key("btn-bisect-verify-clean")
                                .grow(1.0)
                                .px(12.0)
                                .py(8.0)
                                .center()
                                .radius(8.0)
                                .fill(palette::UPDATE_AMBER_BG)
                                .border(1.0, palette::UPDATE_AMBER.alpha(0.55))
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.bisect_report_crash_gone())
                                .child(
                                    text("Crash Gone (Pairwise)")
                                        .font(typo::BUTTON)
                                        .color(palette::UPDATE_AMBER),
                                ),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .child(
                            row()
                                .key("btn-bisect-verify-restore")
                                .px(12.0)
                                .py(7.0)
                                .radius(8.0)
                                .fill(rgba(255, 255, 255, 8))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.bisect_restore_original())
                                .child(
                                    text("Restore Original Load Order")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                );
        }
        BisectPhase::Found | BisectPhase::PairwiseConflict => {
            let is_pairwise = b.phase == BisectPhase::PairwiseConflict;
            let suspect_n = b.suspect_count();
            let mut suspect_list = col().w_full().gap(5.0);
            for m in b.mods.iter().filter(|m| m.role == BisectModRole::Suspect) {
                let kind_lbl = match m.key.kind {
                    BisectModKind::Local => m.root_label.as_str(),
                    BisectModKind::Workshop => "Workshop",
                };
                suspect_list = suspect_list.child(
                    row()
                        .w_full()
                        .px(12.0)
                        .py(8.0)
                        .gap(10.0)
                        .center_y()
                        .justify_between()
                        .radius(7.0)
                        .fill(if is_pairwise {
                            palette::UPDATE_AMBER_BG
                        } else {
                            palette::DANGER_RED.alpha(0.14)
                        })
                        .border(
                            1.0,
                            if is_pairwise {
                                palette::UPDATE_AMBER.alpha(0.45)
                            } else {
                                palette::DANGER_RED.alpha(0.45)
                            },
                        )
                        .child(
                            text(m.name.clone())
                                .font(typo::MONO_SM)
                                .color(palette::TEXT)
                                .truncate(),
                        )
                        .child(
                            text(kind_lbl)
                                .font(typo::BADGE)
                                .color(palette::TEXT_SECONDARY),
                        ),
                );
            }

            let summary = if is_pairwise {
                "Pairwise conflict detected: the suspect mod(s) below ran cleanly alone with your pinned baseline. That means the crash only triggers when combined with another mod from the cleared pool."
            } else if b.verified {
                "Confirmed culprit: disabling the mod(s) below fixes the crash, and enabling them alone reproduces it."
            } else {
                "Culprit narrowed to the handful of mod(s) below (currently disabled). You can stop here, narrow further down to 1 mod, or verify them alone against pairwise conflicts."
            };

            card = card
                .child(
                    text(summary)
                        .font(typo::BODY)
                        .color(if is_pairwise {
                            palette::UPDATE_AMBER
                        } else {
                            palette::TEXT_SECONDARY
                        })
                        .wrap(),
                )
                .child(suspect_list);

            if !is_pairwise && (suspect_n > 1 || !b.verified) {
                let mut extra_tools = row().w_full().gap(8.0).center_y();
                if suspect_n > 1 {
                    extra_tools = extra_tools.child(
                        row()
                            .key("btn-bisect-narrow-more")
                            .px(12.0)
                            .py(7.0)
                            .radius(7.0)
                            .fill(gp.accent_soft)
                            .border(1.0, gp.accent_border)
                            .hover(palette::HOVER_WHITE)
                            .on_press(|s: &mut AppState| s.bisect_narrow_further())
                            .child(
                                text(format!("Narrow Further ({suspect_n} → 1)"))
                                    .font(typo::BADGE)
                                    .color(gp.primary),
                            ),
                    );
                }
                if !b.verified {
                    extra_tools = extra_tools.child(
                        row()
                            .key("btn-bisect-verify-alone")
                            .px(12.0)
                            .py(7.0)
                            .radius(7.0)
                            .fill(rgba(255, 255, 255, 8))
                            .border(1.0, palette::HAIRLINE_SOFT)
                            .hover(palette::HOVER_WHITE)
                            .on_press(|s: &mut AppState| s.bisect_verify_alone())
                            .child(
                                text("Verify Suspects Alone (Check Pairwise Conflict)")
                                    .font(typo::BADGE)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    );
                }
                card = card.child(extra_tools);
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(10.0)
                    .center_y()
                    .justify_end()
                    .child(
                        row()
                            .key("btn-bisect-finish-restore")
                            .px(14.0)
                            .py(8.0)
                            .radius(8.0)
                            .fill(rgba(255, 255, 255, 8))
                            .border(1.0, palette::HAIRLINE_SOFT)
                            .hover(palette::HOVER_WHITE)
                            .on_press(|s: &mut AppState| s.bisect_restore_original())
                            .child(
                                text("Restore Original Load Order")
                                    .font(typo::BUTTON)
                                    .color(palette::TEXT_SECONDARY),
                            ),
                    )
                    .child(
                        row()
                            .key("btn-bisect-finish-keep-disabled")
                            .px(16.0)
                            .py(8.0)
                            .radius(8.0)
                            .fill(gp.primary)
                            .hover(gp.primary.alpha(0.86))
                            .on_press(|s: &mut AppState| s.bisect_disable_culprits_and_finish())
                            .child(
                                text(format!(
                                    "Disable {suspect_n} Suspect(s) & Restore Rest"
                                ))
                                .font(typo::BUTTON)
                                .color(gp.accent_ink),
                            ),
                    ),
            );
        }
    }

    el().key("mod-bisector-modal-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(rgba(4, 6, 10, 185))
        .center()
        .child(card)
}
