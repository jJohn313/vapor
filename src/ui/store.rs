use crate::icons::{self, svg};
use crate::model::{AppState, format_players};
use crate::store::{
    DealsSort, DossierTab, PulseFeed, SpecTier, StoreItem, StoreView, WishlistSort,
};
use crate::theme::{GamePalette, palette, rgba, typo};
use rune::{
    El, ScrollPos, ScrollSpec, Spring, SurfaceFit, Tx, col, el, row, text, text_input,
};
use std::sync::atomic::Ordering;

pub fn view(s: &AppState) -> El {
    let gp = s.active_palette();

    let content = match s.store.view {
        StoreView::Landing => landing_view(s, gp),
        StoreView::Search => search_view(s, gp),
        StoreView::Wishlist => wishlist_view(s, gp),
        StoreView::Dossier => dossier_view(s, gp),
    };

    let mut root = col()
        .key("store-root")
        .w_full()
        .h_full()
        .fill(rgba(7, 9, 13, 64))
        .child(store_top_frame(s, gp));
    if let Some(strip) = crate::ui::top_bar::top_strip(s) {
        root = root.child(strip);
    }
    root.child(el().w_full().grow(1.0).min_h(0.0).child(content))
}

/// Persistent ghosted top navigation rail shared across all Store stages & sub-views.
fn store_top_frame(s: &AppState, gp: GamePalette) -> El {
    let wl_count = s.store.wishlist_badge_count();
    let wl_active = s.store.view == StoreView::Wishlist;
    let pulse_total = s.store.frontpage.total_concurrent_pulse;

    // Left: LIBRARY // STORE switch
    let left_nav = row()
        .gap(9.0)
        .center_y()
        .child(
            row()
                .key("nav-to-library")
                .px(8.0)
                .py(4.0)
                .radius(5.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.open_library())
                .child(
                    text("LIBRARY")
                        .font(typo::STORE_STAGE_NUM)
                        .color(palette::TEXT_MUTED),
                ),
        )
        .child(svg(&icons::SLASH, 12.0, palette::HAIRLINE))
        .child(
            row()
                .key("nav-store-home")
                .px(8.0)
                .py(4.0)
                .radius(5.0)
                .fill(gp.accent_soft)
                .border(1.0, gp.accent_border)
                .on_press(|s: &mut AppState| s.store_go_home())
                .child(
                    text("STORE")
                        .font(typo::STORE_STAGE_NUM)
                        .color(gp.primary),
                ),
        );

    // Center: Quiet `/` search whisper that expands on click or `/` keypress
    let center_search = if s.store.search_open || s.store.view == StoreView::Search {
        row()
            .key("store-search-expanded")
            .w(360.0)
            .h(32.0)
            .px(11.0)
            .gap(8.0)
            .center_y()
            .radius(7.0)
            .fill(rgba(0, 0, 0, 118))
            .border(1.0, gp.accent_border)
            .child(svg(&icons::SEARCH, 13.0, gp.primary))
            .child(
                text_input(&s.store.search_input, typo::MONO)
                    .key("store-search-input")
                    .single_line()
                    .w_full()
                    .placeholder("Search Steam catalog…", palette::TEXT_MUTED)
                    .color(palette::TEXT)
                    .on_edit(|s: &mut AppState| &mut s.store.search_input)
                    .on_submit(|s: &mut AppState, _| s.store_submit_search()),
            )
            .child(
                row()
                    .key("store-search-close")
                    .padding(3.0)
                    .radius(4.0)
                    .hover(palette::HOVER_WHITE)
                    .on_press(|s: &mut AppState| {
                        s.store.search_open = false;
                        if s.store.view == StoreView::Search {
                            s.store_go_home();
                        }
                    })
                    .child(svg(&icons::CLOSE, 11.0, palette::TEXT_MUTED)),
            )
    } else {
        col()
            .key("store-search-whisper")
            .w(244.0)
            .hover(palette::HOVER_WHITE)
            .on_press(|s: &mut AppState| {
                s.store.search_open = true;
                s.store.search_input.focused = true;
            })
            .child(
                row()
                    .w_full()
                    .h(29.0)
                    .px(8.0)
                    .gap(8.0)
                    .center_y()
                    .justify_between()
                    .child(
                        row()
                            .gap(7.0)
                            .center_y()
                            .child(svg(&icons::SEARCH, 12.0, palette::TEXT_MUTED))
                            .child(
                                text("SEARCH CATALOG")
                                    .font(typo::BADGE)
                                    .color(palette::TEXT_MUTED),
                            ),
                    )
                    .child(
                        row()
                            .px(5.0)
                            .py(1.5)
                            .radius(3.0)
                            .fill(rgba(255, 255, 255, 14))
                            .child(text("/").font(typo::BADGE).color(palette::TEXT_SECONDARY)),
                    ),
            )
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE))
    };

    // Right: Ambient network pulse + HIDE OWNED + WISHLIST [ N ]
    let mut right_bar = row().gap(9.0).center_y();
    if pulse_total > 0 {
        right_bar = right_bar.child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(5.0, 5.0).radius(3.0).fill(palette::PLAYABLE_GREEN))
                .child(
                    text(format!("{} ACTIVE", format_players(pulse_total)))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        );
    }
    let hide_on = s.store.hide_owned;
    right_bar = right_bar.child(
        row()
            .key("store-hide-owned-btn")
            .px(9.0)
            .py(5.0)
            .gap(5.0)
            .center_y()
            .radius(6.0)
            .fill(if hide_on {
                gp.accent_soft
            } else {
                rgba(255, 255, 255, 10)
            })
            .border(
                1.0,
                if hide_on {
                    gp.accent_border
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(palette::HOVER_WHITE)
            .on_press(|s: &mut AppState| s.store_toggle_hide_owned())
            .child(svg(
                if hide_on { &icons::CHECK } else { &icons::DOT },
                10.0,
                if hide_on {
                    gp.primary
                } else {
                    palette::TEXT_MUTED
                },
            ))
            .child(
                text("HIDE OWNED")
                    .font(typo::BADGE)
                    .color(if hide_on {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            ),
    );
    right_bar = right_bar.child(
        row()
            .key("store-wishlist-btn")
            .px(10.0)
            .py(5.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .fill(if wl_active {
                gp.accent_soft
            } else {
                rgba(255, 255, 255, 10)
            })
            .border(
                1.0,
                if wl_active {
                    gp.accent_border
                } else {
                    palette::HAIRLINE_SOFT
                },
            )
            .hover(palette::HOVER_WHITE)
            .on_press(|s: &mut AppState| {
                if s.store.view == StoreView::Wishlist {
                    s.store_go_home();
                } else {
                    s.store_open_wishlist();
                }
            })
            .child(svg(
                if wl_active {
                    &icons::BOOKMARK_FILL
                } else {
                    &icons::BOOKMARK
                },
                12.0,
                if wl_active {
                    gp.primary
                } else {
                    palette::TEXT_SECONDARY
                },
            ))
            .child(
                text(format!("WISHLIST [ {wl_count} ]"))
                    .font(typo::BADGE)
                    .color(if wl_active {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            ),
    );

    col()
        .key("store-top-frame")
        .w_full()
        .fill(rgba(7, 9, 13, 128))
        .child(
            row()
                .w_full()
                .h(52.0)
                .px(26.0)
                .center_y()
                .justify_between()
                .child(left_nav)
                .child(center_search)
                .child(right_bar),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
}

/// Smooth continuous editorial Landing canvas:
/// 01 // SPOTLIGHT -> 02 // WEEKLY DEALS -> 03 // LIVE PULSE
fn landing_view(s: &AppState, gp: GamePalette) -> El {
    if s.store.frontpage_loading && !s.store.frontpage_loaded {
        return col()
            .w_full()
            .h_full()
            .center()
            .gap(10.0)
            .child(svg(&icons::SPARKLE, 22.0, gp.primary))
            .child(
                text("Synchronizing Steam Store catalog & live player pulse…")
                    .font(typo::STAT_MED)
                    .color(palette::TEXT),
            )
            .child(
                text("Spotlight · Weekly Deals · Live Concurrent Charts · Deck & Review Telemetry")
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
            );
    }

    col()
        .key("store-landing-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .child(stage01_spotlight(s, gp))
        .child(el().w_full().h(92.0))
        .child(stage02_weekly_deals(s, gp))
        .child(el().w_full().h(96.0))
        .child(stage03_live_pulse(s, gp))
        .child(el().w_full().h(84.0))
}

/// Stage 01: Centered Uncropped Spotlight Showcase with edge-centered carousel arrows.
fn stage01_spotlight(s: &AppState, gp: GamePalette) -> El {
    let spots = s.store_visible_spotlights_refs();
    let Some(item) = spots.get(s.store.spotlight_idx).or_else(|| spots.first()).copied() else {
        return el().w_full().h(120.0);
    };

    let spot_count = spots.len().max(1);
    let owned = s.is_owned_appid(item.appid);
    let in_wl = s.store_in_watchlist(item.appid);

    // Centered sharp uncropped 3.09:1 Spotlight art (only once this Store item's banner is loaded;
    // prevents Library art or a prior Store title from bleeding through on transition)
    let hero_center = if s.store.loaded_backdrop_appid == item.appid {
        el().key("store-spot-hero-bg")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .pixels_fit(&s.active_banner, SurfaceFit::Fit)
    } else {
        el().key("store-spot-hero-bg")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(gp.bg_deep)
    };

    let diagonal_scrim = el()
        .key("store-spot-diag-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            90.0,
            [
                (0.0, rgba(8, 10, 14, 232)),
                (0.24, rgba(8, 10, 14, 212)),
                (0.40, rgba(8, 10, 14, 156)),
                (0.56, rgba(8, 10, 14, 44)),
                (0.76, rgba(8, 10, 14, 14)),
                (1.0, gp.bg_deep.alpha(0.54)),
            ],
        );

    // Meta subtitle: DEV · YEAR · REVIEWS · DECK
    let mut meta_parts: Vec<String> = Vec::new();
    if !item.developer.is_empty() {
        meta_parts.push(item.developer.to_uppercase());
    }
    if let Some(y) = item.release_year {
        meta_parts.push(y.to_string());
    }
    if !item.review_label.is_empty() {
        meta_parts.push(format!(
            "{} ({}%)",
            item.review_label.to_uppercase(),
            item.review_pct
        ));
    }
    if let Some(db) = item.deck_badge() {
        meta_parts.push(db.to_uppercase());
    }
    let meta_line = meta_parts.join("  ·  ");

    let title_block = if s.active_logo_visible && s.store.active_backdrop_appid == item.appid {
        el().key("store-spot-logo")
            .w(235.0)
            .h(92.0)
            .pixels_fit(&s.active_logo, SurfaceFit::Fit)
    } else {
        text(item.name.clone())
            .font(typo::STORE_HERO)
            .color(palette::TEXT)
            .wrap()
    };

    // Pricing ledger (clean unboxed tabular baseline without neon sticker)
    let mut price_row = row().gap(10.0).center_y();
    if let Some(orig) = item.display_original_price() {
        price_row = price_row
            .child(
                text(orig)
                    .font(typo::STORE_PRICE_SM)
                    .color(palette::TEXT_MUTED),
            )
            .child(text("→").font(typo::MONO).color(palette::TEXT_MUTED));
    }
    price_row = price_row.child(
        text(item.display_price())
            .font(typo::STORE_PRICE)
            .color(palette::TEXT),
    );
    if item.discount_pct > 0 {
        price_row = price_row.child(
            text(format!("-{}%", item.discount_pct))
                .font(typo::STORE_PRICE_SM)
                .color(palette::PLAYABLE_GREEN),
        );
    }

    let item_for_dossier = item.clone();
    let item_for_buy = item.clone();
    let item_for_wl = item.clone();
    let appid = item.appid;

    let primary_cta = if owned {
        row()
            .key("spot-open-library")
            .h(38.0)
            .px(18.0)
            .gap(7.0)
            .center_y()
            .radius(999.0)
            .fill(palette::PLAYABLE_GREEN)
            .hover(palette::PLAYABLE_GREEN.alpha(0.86))
            .on_press(move |s: &mut AppState| s.open_owned_game_from_store(appid))
            .child(svg(&icons::CHECK, 13.0, rgba(9, 12, 16, 255)))
            .child(
                text("IN LIBRARY — OPEN")
                    .font(typo::BUTTON)
                    .color(rgba(9, 12, 16, 255)),
            )
    } else {
        row()
            .key("spot-buy-browser")
            .h(38.0)
            .px(18.0)
            .gap(7.0)
            .center_y()
            .radius(999.0)
            .fill(gp.primary)
            .hover(gp.primary.alpha(0.86))
            .on_press(move |s: &mut AppState| {
                s.open_target(
                    &item_for_buy.store_url(),
                    &format!("{} on Steam Store", item_for_buy.name),
                );
            })
            .child(
                text("OPEN IN STEAM STORE")
                    .font(typo::BUTTON)
                    .color(gp.accent_ink),
            )
            .child(svg(&icons::EXTERNAL, 13.0, gp.accent_ink))
    };

    let actions = row()
        .gap(9.0)
        .center_y()
        .child(primary_cta)
        .child(
            row()
                .key("spot-view-dossier")
                .h(38.0)
                .px(15.0)
                .center_y()
                .radius(999.0)
                .fill(rgba(9, 11, 15, 172))
                .border(1.0, palette::HAIRLINE)
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.store_open_dossier(item_for_dossier.clone()))
                .child(
                    text("VIEW DOSSIER →")
                        .font(typo::BUTTON)
                        .color(palette::TEXT),
                ),
        )
        .child(
            row()
                .key("spot-watchlist-toggle")
                .h(38.0)
                .px(13.0)
                .gap(6.0)
                .center_y()
                .radius(999.0)
                .fill(if in_wl {
                    gp.accent_soft
                } else {
                    rgba(9, 11, 15, 160)
                })
                .border(
                    1.0,
                    if in_wl {
                        gp.accent_border
                    } else {
                        palette::HAIRLINE_SOFT
                    },
                )
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| {
                    s.store_toggle_watchlist(item_for_wl.appid, &item_for_wl.name)
                })
                .child(svg(
                    if in_wl {
                        &icons::BOOKMARK_FILL
                    } else {
                        &icons::BOOKMARK
                    },
                    12.0,
                    if in_wl {
                        gp.primary
                    } else {
                        palette::TEXT_SECONDARY
                    },
                ))
                .child(
                    text(if in_wl { "WATCHLISTED" } else { "+ WATCHLIST" })
                        .font(typo::BADGE)
                        .color(if in_wl {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ),
        );

    let left_identity = col()
        .key(format!("spot-copy-{}", item.appid))
        .w(580.0)
        .gap(14.0)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(text("01").font(typo::STORE_STAGE_NUM).color(gp.primary))
                .child(svg(&icons::SLASH, 12.0, gp.primary.alpha(0.65)))
                .child(
                    text("SPOTLIGHT RELEASE")
                        .font(typo::STORE_STAGE_NUM)
                        .color(palette::TEXT_SECONDARY),
                )
                .child(
                    text(format!("·  {} / {}", s.store.spotlight_idx + 1, spot_count))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_SECONDARY),
                ),
        )
        .child(title_block)
        .child(
            text(meta_line)
                .font(typo::MONO_SM)
                .color(gp.primary)
                .truncate(),
        )
        .child(
            text(truncate_editorial(&item.short_desc, 190))
                .font(typo::STORE_QUOTE)
                .color(rgba(230, 235, 244, 224))
                .wrap(),
        )
        .child(price_row)
        .child(actions);

    let left_arrow = el()
        .key("spot-prev")
        .pin(Some(18.0), Some(260.0), None, None)
        .size(40.0, 40.0)
        .radius(999.0)
        .fill(rgba(9, 11, 15, 156))
        .border(1.0, palette::HAIRLINE)
        .hover(gp.accent_soft)
        .center()
        .on_press(|s: &mut AppState| s.store_cycle_spotlight(-1))
        .child(svg(&icons::CHEVRON_LEFT, 16.0, palette::TEXT));

    let right_arrow = el()
        .key("spot-next")
        .pin(None, Some(260.0), Some(18.0), None)
        .size(40.0, 40.0)
        .radius(999.0)
        .fill(rgba(9, 11, 15, 156))
        .border(1.0, palette::HAIRLINE)
        .hover(gp.accent_soft)
        .center()
        .on_press(|s: &mut AppState| s.store_cycle_spotlight(1))
        .child(svg(&icons::CHEVRON_RIGHT, 16.0, palette::TEXT));

    el().key("store-stage-01")
        .w_full()
        .h(560.0)
        .child(hero_center)
        .child(diagonal_scrim)
        .child(
            col()
                .w_full()
                .h_full()
                .pl(78.0)
                .pr(78.0)
                .justify_center()
                .child(left_identity),
        )
        .child(left_arrow)
        .child(right_arrow)
}

/// Stage 02: Weekly Deals Panorama (up to 12 pages of 5 uncropped 2:3 plates centered on the exhibition floor).
/// Whisper ±0.6° micro-tilt springs smoothly to 0° on hover with constant row height (no layout jumps).
fn stage02_weekly_deals(s: &AppState, gp: GamePalette) -> El {
    let all_deals = s.store_visible_deals_refs();
    let slice = s.store_visible_deals_page_refs();
    let total_deals = all_deals.len();
    let per_page = crate::model::DEALS_PER_PAGE;
    let page = if total_deals == 0 {
        0
    } else {
        s.store.deals_page.min(total_deals.saturating_sub(1) / per_page)
    };
    let start_num = if total_deals == 0 {
        0
    } else {
        page * per_page + 1
    };
    let end_num = (page * per_page + slice.len()).min(total_deals);

    let mut sort_tabs = row().gap(12.0).center_y();
    for (sort, lbl) in [
        (DealsSort::TopSpecials, "TOP SPECIALS"),
        (DealsSort::Deepest, "DEEPEST %"),
    ] {
        let on = s.store.deals_sort == sort;
        sort_tabs = sort_tabs.child(
            col()
                .key(format!("deals-sort-{lbl}"))
                .px(4.0)
                .py(2.0)
                .gap(2.0)
                .radius(4.0)
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.store_set_deals_sort(sort))
                .child(
                    text(lbl)
                        .font(typo::BADGE)
                        .color(if on { gp.primary } else { palette::TEXT_MUTED }),
                )
                .child(el().w_full().h(1.5).fill(if on {
                    gp.primary
                } else {
                    rgba(0, 0, 0, 0)
                })),
        );
    }

    let header = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(text("02").font(typo::STORE_STAGE_NUM).color(gp.primary))
                .child(svg(&icons::SLASH, 12.0, gp.primary.alpha(0.65)))
                .child(
                    text("WEEKLY CURATIONS & SPECIALS")
                        .font(typo::STORE_STAGE_NUM)
                        .color(palette::TEXT_SECONDARY),
                ),
        )
        .child(
            row()
                .gap(14.0)
                .center_y()
                .child(sort_tabs)
                .child(el().w(1.0).h(12.0).fill(palette::HAIRLINE_SOFT))
                .child(
                    row()
                        .gap(8.0)
                        .center_y()
                        .child(
                            text(format!("{start_num}–{end_num} OF {total_deals}"))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        )
                        .child(
                            row()
                                .key("deals-prev")
                                .px(8.0)
                                .py(4.0)
                                .radius(5.0)
                                .fill(rgba(255, 255, 255, 10))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.store_cycle_deals_page(-1))
                                .child(svg(&icons::CHEVRON_LEFT, 12.0, palette::TEXT_SECONDARY)),
                        )
                        .child(
                            row()
                                .key("deals-next")
                                .px(8.0)
                                .py(4.0)
                                .radius(5.0)
                                .fill(rgba(255, 255, 255, 10))
                                .border(1.0, palette::HAIRLINE_SOFT)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.store_cycle_deals_page(1))
                                .child(svg(&icons::CHEVRON_RIGHT, 12.0, palette::TEXT_SECONDARY)),
                        ),
                ),
        );

    let any_hovered = s.store.hovered_deal_slot.is_some();
    let mut plates_row = row().w_full().justify_center().gap(28.0);

    for (slot, item) in slice.iter().enumerate() {
        let is_hovered = s.store.hovered_deal_slot == Some(slot);
        let owned = s.is_owned_appid(item.appid);
        let plate_opacity = if any_hovered && !is_hovered { 0.44 } else { 1.0 };
        let y_stagger = if slot % 2 == 0 { -5.0 } else { 7.0 };
        let tilt_rad = if is_hovered {
            0.0
        } else if slot % 2 == 0 {
            -0.010
        } else {
            0.010
        };

        let item_click = (*item).clone();

        let mut art_plate = el()
            .key(format!("deal-plate-art-{slot}"))
            .w(224.0)
            .h(336.0)
            .radius(6.0)
            .clip_rounded(6.0)
            .rotate(tilt_rad)
            .rotate_motion(Spring::new(0.24, 0.10))
            .fill(rgba(16, 19, 26, 190))
            .border(
                1.0,
                if is_hovered {
                    gp.primary.alpha(0.78)
                } else {
                    rgba(255, 255, 255, 20)
                },
            );
        if let Some(ref slots) = s.store.plate_slots {
            art_plate = art_plate.pixels_fit(&slots[slot], SurfaceFit::Fit);
        }

        if owned {
            art_plate = art_plate.child(
                el().pin(Some(10.0), None, None, Some(10.0)).child(
                    row()
                        .px(7.0)
                        .py(2.5)
                        .radius(4.0)
                        .fill(rgba(9, 12, 16, 210))
                        .border(1.0, palette::PLAYABLE_GREEN)
                        .child(
                            text("IN LIBRARY")
                                .font(typo::BADGE)
                                .color(palette::PLAYABLE_GREEN),
                        ),
                ),
            );
        }

        let dev_or_rev = if !item.developer.is_empty() {
            item.developer.clone()
        } else if !item.review_label.is_empty() {
            item.review_label.clone()
        } else {
            "Steam Catalog".to_string()
        };

        let mut subtitle_row = row().w_full().center_y().gap(6.0).child(
            text(dev_or_rev)
                .font(typo::MONO_SM)
                .color(palette::TEXT_SECONDARY)
                .truncate(),
        );
        if let Some(db) = item.deck_badge() {
            subtitle_row = subtitle_row
                .child(text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED))
                .child(
                    text(db.trim_start_matches("Deck: "))
                        .font(typo::BADGE)
                        .color(if item.deck_category == 3 {
                            palette::PLAYABLE_GREEN
                        } else {
                            palette::UPDATE_AMBER
                        }),
                );
        }

        let mut price_footer = row().w_full().center_y().gap(7.0).pt(2.0);
        if item.discount_pct > 0 {
            price_footer = price_footer.child(
                text(format!("-{}%", item.discount_pct))
                    .font(typo::BADGE)
                    .color(palette::PLAYABLE_GREEN),
            );
        }
        price_footer = price_footer.child(
            text(item.display_price())
                .font(typo::STORE_PRICE_SM)
                .color(palette::TEXT),
        );
        if let Some(orig) = item.display_original_price() {
            price_footer = price_footer.child(
                text(format!("({orig})"))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .truncate(),
            );
        }

        let meta = col()
            .w_full()
            .pt(10.0)
            .gap(4.0)
            .child(
                text(item.name.clone())
                    .font(typo::ROW_TITLE_ACTIVE)
                    .color(palette::TEXT)
                    .truncate(),
            )
            .child(subtitle_row)
            .child(price_footer);

        let plate_col = col()
            .key(format!("deal-plate-col-{slot}"))
            .w(224.0)
            .offset(0.0, y_stagger)
            .opacity(plate_opacity)
            .opacity_motion(Spring::new(0.24, 0.0))
            .on_hover_change(move |s: &mut AppState, hovered: bool, _tx: &mut Tx| {
                if hovered {
                    s.store_hover_deal_slot(Some(slot));
                } else if s.store.hovered_deal_slot == Some(slot) {
                    s.store_hover_deal_slot(None);
                }
            })
            .on_press(move |s: &mut AppState| s.store_open_dossier(item_click.clone()))
            .child(art_plate)
            .child(meta);

        plates_row = plates_row.child(plate_col);
    }

    col()
        .key("store-stage-02")
        .w_full()
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .w_full()
                .px(42.0)
                .py(38.0)
                .gap(26.0)
                .child(header)
                .child(plates_row)
                .child(el().w_full().h(10.0)),
        )
}

/// Stage 03: Live Activity Pulse — Asymmetric Giant Concurrent Counter + Hairline Leaderboard.
/// Text-only rows consume 0 extra GPU atlas slots; hovering swaps the ambient Aurora + hero backdrop.
fn stage03_live_pulse(s: &AppState, gp: GamePalette) -> El {
    let list = s.store_visible_pulse_refs();

    let header = row()
        .w_full()
        .center_y()
        .gap(8.0)
        .child(text("03").font(typo::STORE_STAGE_NUM).color(gp.primary))
        .child(svg(&icons::SLASH, 12.0, gp.primary.alpha(0.65)))
        .child(
            text("THE ACTIVITY PULSE")
                .font(typo::STORE_STAGE_NUM)
                .color(palette::TEXT_SECONDARY),
        );

    let mut feed_tabs = col().w_full().gap(5.0);
    for feed in [
        PulseFeed::LivePlayers,
        PulseFeed::TopSellers,
        PulseFeed::NewTrending,
    ] {
        let active = s.store.pulse_feed == feed;
        feed_tabs = feed_tabs.child(
            row()
                .key(format!("pulse-tab-{:?}", feed))
                .w_full()
                .px(10.0)
                .py(7.0)
                .radius(6.0)
                .justify_between()
                .center_y()
                .fill(if active {
                    gp.accent_soft
                } else {
                    rgba(0, 0, 0, 0)
                })
                .border(
                    1.0,
                    if active {
                        gp.accent_border
                    } else {
                        rgba(0, 0, 0, 0)
                    },
                )
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.store_select_pulse_feed(feed))
                .child(
                    text(feed.label())
                        .font(typo::BADGE)
                        .color(if active {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                )
                .child(if active {
                    svg(&icons::SLASH, 11.0, gp.primary)
                } else {
                    el()
                }),
        );
    }

    let left_telemetry = col()
        .w(280.0)
        .gap(16.0)
        .child(
            col()
                .gap(4.0)
                .child(
                    text("CONCURRENT PEAK · TOP 100")
                        .font(typo::BADGE)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    text(format_commas(s.store.frontpage.total_concurrent_pulse))
                        .font(typo::STORE_COUNTER)
                        .color(palette::TEXT),
                )
                .child(
                    text("Live Steam network activity across active engines.")
                        .font(typo::STORE_QUOTE)
                        .color(palette::TEXT_SECONDARY)
                        .wrap(),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(feed_tabs)
        .child(
            text("Glide over any title on the right to shift the ambient atmosphere; click to inspect its archival dossier.")
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );

    let show_pulse_thumbs = matches!(
        s.store.pulse_feed,
        PulseFeed::TopSellers | PulseFeed::NewTrending
    );

    let mut rows_col = col().grow(1.0).min_w(0.0);
    for (idx, item) in list.iter().take(10).enumerate() {
        let hovered = s.store.hovered_pulse_idx == Some(idx);
        let owned = s.is_owned_appid(item.appid);
        let item_click = (*item).clone();

        let metric = if item.peak_players > 0 {
            format!("{} IN GAME", format_commas(item.peak_players))
        } else if !item.review_label.is_empty() {
            format!("{}% POS", item.review_pct)
        } else {
            "—".to_string()
        };

        let dev_short = if item.developer.is_empty() {
            "—".to_string()
        } else {
            item.developer.to_uppercase()
        };

        let mut pulse_inner = row()
            .w_full()
            .h(if show_pulse_thumbs { 60.0 } else { 48.0 })
            .px(12.0)
            .gap(14.0)
            .center_y()
            .child(
                text(format!("{:02}", idx + 1))
                    .w(26.0)
                    .font(typo::STORE_STAGE_NUM)
                    .color(if hovered {
                        gp.primary
                    } else {
                        palette::TEXT_MUTED
                    }),
            );
        if show_pulse_thumbs {
            pulse_inner = pulse_inner.child(store_thumb_el(s, item.appid));
        }
        pulse_inner = pulse_inner
            .child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(8.0)
                    .center_y()
                    .child(
                        text(item.name.to_uppercase())
                            .font(typo::ROW_TITLE_ACTIVE)
                            .color(palette::TEXT)
                            .truncate(),
                    )
                    .child(if owned {
                        row()
                            .px(6.0)
                            .py(1.5)
                            .radius(4.0)
                            .fill(palette::PLAYABLE_GREEN_BG)
                            .child(
                                text("OWNED")
                                    .font(typo::BADGE)
                                    .color(palette::PLAYABLE_GREEN),
                            )
                    } else {
                        el()
                    }),
            )
            .child(
                text(metric)
                    .w(150.0)
                    .font(typo::MONO_SM)
                    .color(if item.peak_players > 0 {
                        palette::PLAYABLE_GREEN
                    } else {
                        palette::TEXT_SECONDARY
                    }),
            )
            .child(
                text(dev_short)
                    .w(135.0)
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .truncate(),
            )
            .child(
                row()
                    .w(146.0)
                    .justify_end()
                    .gap(7.0)
                    .center_y()
                    .child(if item.discount_pct > 0 {
                        text(format!("-{}%", item.discount_pct))
                            .font(typo::BADGE)
                            .color(palette::PLAYABLE_GREEN)
                    } else {
                        el()
                    })
                    .child(
                        text(item.display_price())
                            .font(typo::STORE_PRICE_SM)
                            .color(palette::TEXT),
                    ),
            );

        let r = col()
            .key(format!("pulse-row-{idx}"))
            .w_full()
            .fill(if hovered {
                gp.accent_soft
            } else {
                rgba(0, 0, 0, 0)
            })
            .hover(palette::HOVER_WHITE)
            .on_hover_change(move |s: &mut AppState, h: bool, _tx: &mut Tx| {
                if h {
                    s.store_hover_pulse_row(Some(idx));
                } else if s.store.hovered_pulse_idx == Some(idx) {
                    s.store_hover_pulse_row(None);
                }
            })
            .on_press(move |s: &mut AppState| s.store_open_dossier(item_click.clone()))
            .child(pulse_inner)
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));
        rows_col = rows_col.child(r);
    }

    col()
        .key("store-stage-03")
        .w_full()
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(
            col()
                .w_full()
                .px(42.0)
                .py(38.0)
                .gap(22.0)
                .child(header)
                .child(
                    row()
                        .w_full()
                        .gap(36.0)
                        .child(left_telemetry)
                        .child(rows_col),
                ),
        )
}

/// Dedicated Store Search Results stage (activated via `/` or Search submit).
fn search_view(s: &AppState, gp: GamePalette) -> El {
    let visible: Vec<&StoreItem> = s
        .store
        .search_results
        .iter()
        .filter(|i| !s.store.hide_owned || !s.is_owned_appid(i.appid))
        .collect();
    let visible_count = visible.len();
    let mut list = col().w_full();
    if s.store.searching {
        list = list.child(
            el().w_full().py(40.0).center().child(
                text(format!(
                    "Searching Steam catalog for \"{}\"…",
                    s.store.last_search_query
                ))
                .font(typo::MONO)
                .color(palette::TEXT_SECONDARY),
            ),
        );
    } else if visible.is_empty() {
        list = list.child(
            el().w_full().py(40.0).center().child(
                text(if s.store.hide_owned && !s.store.search_results.is_empty() {
                    "All matching titles are already in your library (toggle HIDE OWNED off to show)."
                        .to_string()
                } else {
                    format!("No matches found for \"{}\".", s.store.last_search_query)
                })
                .font(typo::BODY)
                .color(palette::TEXT_MUTED),
            ),
        );
    } else {
        for (i, item) in visible.iter().enumerate() {
            list = list.child(store_ledger_row(s, item, i, gp, false));
        }
    }

    col()
        .key("store-search-view")
        .w_full()
        .h_full()
        .px(42.0)
        .py(24.0)
        .gap(16.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .child(
            row()
                .w_full()
                .center_y()
                .gap(10.0)
                .child(
                    row()
                        .key("search-back")
                        .px(10.0)
                        .py(5.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .fill(rgba(255, 255, 255, 12))
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.store_back())
                        .child(svg(&icons::ARROW_LEFT, 12.0, palette::TEXT_SECONDARY))
                        .child(
                            text("Store")
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    text(format!(
                        "SEARCH RESULTS  //  \"{}\"  ({} FOUND)",
                        s.store.last_search_query.to_uppercase(),
                        visible_count
                    ))
                    .font(typo::STORE_STAGE_NUM)
                    .color(gp.primary),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE))
        .child(list)
}

/// Dedicated Wishlist & Watchlist stage (merges public Steam Wishlist + local Watchlist).
fn wishlist_view(s: &AppState, gp: GamePalette) -> El {
    let items = s.store_visible_wishlist_sorted();

    let mut sort_bar = row().gap(6.0).center_y();
    for (srt, lbl) in [
        (WishlistSort::Discount, "DISCOUNT %"),
        (WishlistSort::Price, "PRICE"),
        (WishlistSort::Title, "TITLE"),
    ] {
        let active = s.store.wishlist_sort == srt;
        sort_bar = sort_bar.child(
            row()
                .key(format!("wl-sort-{lbl}"))
                .px(9.0)
                .py(4.0)
                .radius(5.0)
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
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| s.store_set_wishlist_sort(srt))
                .child(
                    text(lbl)
                        .font(typo::BADGE)
                        .color(if active {
                            gp.primary
                        } else {
                            palette::TEXT_SECONDARY
                        }),
                ),
        );
    }

    let mut list = col().w_full();
    if s.store.wishlist_loading && items.is_empty() {
        list = list.child(
            el().w_full().py(36.0).center().child(
                text("Fetching public Steam Wishlist & local Watchlist…")
                    .font(typo::MONO)
                    .color(palette::TEXT_SECONDARY),
            ),
        );
    } else if items.is_empty() {
        list = list.child(
            col()
                .w_full()
                .py(40.0)
                .gap(8.0)
                .center()
                .child(
                    text("No watchlisted or public Steam Wishlist titles yet.")
                        .font(typo::STAT_MED)
                        .color(palette::TEXT),
                )
                .child(
                    text("Use `+ WATCHLIST` on any Spotlight or Dossier, or set Steam Game Details to Public to sync your Steam Wishlist.")
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                ),
        );
    } else {
        for (i, item) in items.iter().enumerate() {
            list = list.child(store_ledger_row(s, item, i, gp, true));
        }
    }

    let wl_scroll_y = s.store.wishlist_scroll_y.clone();
    let mut body = col()
        .key("store-wishlist-view")
        .w_full()
        .h_full()
        .px(42.0)
        .py(24.0)
        .gap(14.0)
        .scroll(ScrollSpec { stick_bottom: false })
        .on_scroll_offset(move |pos: ScrollPos| {
            wl_scroll_y.store(pos.offset[1].to_bits(), Ordering::Relaxed);
        })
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
                                .key("wl-back")
                                .px(10.0)
                                .py(5.0)
                                .gap(6.0)
                                .center_y()
                                .radius(6.0)
                                .fill(rgba(255, 255, 255, 12))
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.store_back())
                                .child(svg(&icons::ARROW_LEFT, 12.0, palette::TEXT_SECONDARY))
                                .child(
                                    text("Store")
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        )
                        .child(
                            text(format!("WISHLIST & WATCHLIST  //  {} TITLES", items.len()))
                                .font(typo::STORE_STAGE_NUM)
                                .color(gp.primary),
                        ),
                )
                .child(sort_bar),
        );

    if s.store.wishlist_private {
        body = body.child(
            row()
                .w_full()
                .px(12.0)
                .py(8.0)
                .radius(7.0)
                .justify_between()
                .center_y()
                .gap(12.0)
                .fill(palette::UPDATE_AMBER_BG)
                .border(1.0, palette::UPDATE_AMBER.alpha(0.4))
                .child(
                    text("Steam Wishlist API returned empty (Steam 'Game Details' privacy may be Private). Local Watchlist still works offline.")
                        .grow(1.0)
                        .min_w(0.0)
                        .font(typo::MONO_SM)
                        .color(palette::UPDATE_AMBER)
                        .wrap(),
                )
                .child(
                    row()
                        .key("wl-open-steam")
                        .px(10.0)
                        .py(4.0)
                        .gap(5.0)
                        .center_y()
                        .radius(5.0)
                        .fill(rgba(0, 0, 0, 70))
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| {
                            s.open_target(
                                "https://store.steampowered.com/wishlist/",
                                "Steam Wishlist in browser",
                            );
                        })
                        .child(text("STEAM WISHLIST").font(typo::BADGE).color(palette::TEXT))
                        .child(svg(&icons::EXTERNAL, 11.0, palette::TEXT)),
                ),
        );
    }

    body.child(el().w_full().h(1.0).fill(palette::HAIRLINE))
        .child(list)
}

fn store_thumb_el(s: &AppState, appid: u32) -> El {
    if let (Some(slots), Some(&slot)) = (
        s.store.thumb_slots.as_ref(),
        s.store.thumb_appids.get(&appid),
    ) {
        if slot < slots.len() {
            return el()
                .w(108.0)
                .h(50.0)
                .radius(5.0)
                .clip_rounded(5.0)
                .fill(rgba(16, 20, 28, 190))
                .border(1.0, palette::HAIRLINE_SOFT)
                .pixels_fit(&slots[slot], SurfaceFit::Fit);
        }
    }
    el().w(108.0)
        .h(50.0)
        .radius(5.0)
        .fill(rgba(16, 20, 28, 150))
        .border(1.0, palette::HAIRLINE_SOFT)
}

fn store_ledger_row(
    s: &AppState,
    item: &StoreItem,
    idx: usize,
    gp: GamePalette,
    allow_remove_wl: bool,
) -> El {
    let owned = s.is_owned_appid(item.appid);
    let in_local = s.store.local_watchlist.contains(&item.appid);
    let item_click = item.clone();
    let appid = item.appid;
    let name_rm = item.name.clone();

    let thumb_el = store_thumb_el(s, item.appid);

    let mut inner = row()
        .w_full()
        .h(60.0)
        .px(12.0)
        .gap(14.0)
        .center_y()
        .child(
            text(format!("{:02}", idx + 1))
                .w(26.0)
                .font(typo::STORE_STAGE_NUM)
                .color(palette::TEXT_MUTED),
        )
        .child(thumb_el)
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
                            text(item.name.clone())
                                .font(typo::ROW_TITLE_ACTIVE)
                                .color(palette::TEXT)
                                .truncate(),
                        )
                        .child(if owned {
                            row()
                                .px(6.0)
                                .py(1.5)
                                .radius(4.0)
                                .fill(palette::PLAYABLE_GREEN_BG)
                                .child(
                                    text("IN LIBRARY")
                                        .font(typo::BADGE)
                                        .color(palette::PLAYABLE_GREEN),
                                )
                        } else {
                            el()
                        }),
                )
                .child(
                    text(format!(
                        "{}{}{}",
                        if item.developer.is_empty() {
                            "Steam"
                        } else {
                            &item.developer
                        },
                        if !item.review_label.is_empty() {
                            format!("  ·  {} ({}%)", item.review_label, item.review_pct)
                        } else {
                            String::new()
                        },
                        item.deck_badge()
                            .map(|d| format!("  ·  {d}"))
                            .unwrap_or_default()
                    ))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED)
                    .truncate(),
                ),
        )
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(if item.discount_pct > 0 {
                    angled_discount_badge(item.discount_pct)
                } else {
                    el()
                })
                .child(
                    text(item.display_price())
                        .w(96.0)
                        .font(typo::STORE_PRICE_SM)
                        .color(palette::TEXT),
                ),
        );

    if allow_remove_wl && in_local {
        inner = inner.child(
            row()
                .key(format!("wl-rm-{appid}"))
                .padding(6.0)
                .radius(5.0)
                .hover(palette::DANGER_RED_BG)
                .on_press(move |s: &mut AppState| s.store_toggle_watchlist(appid, &name_rm))
                .child(svg(&icons::CLOSE, 12.0, palette::TEXT_MUTED)),
        );
    } else {
        inner = inner.child(svg(&icons::CHEVRON_RIGHT, 13.0, gp.primary));
    }

    col()
        .key(format!("store-row-{idx}-{}", item.appid))
        .w_full()
        .hover(palette::HOVER_WHITE)
        .on_press(move |s: &mut AppState| s.store_open_dossier(item_click.clone()))
        .child(inner)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
}

/// Shared Matugen-tinted left-aligned pillar heading with an accent hairline rule.
fn dossier_pillar_header(title: &str, right: Option<El>, gp: GamePalette) -> El {
    let mut top = row()
        .w_full()
        .center_y()
        .justify_between()
        .pb(7.0)
        .child(text(title).font(typo::STORE_PILLAR).color(gp.primary));
    if let Some(r) = right {
        top = top.child(r);
    }
    col()
        .w_full()
        .child(top)
        .child(el().w_full().h(1.0).fill(gp.primary.alpha(0.32)))
}

/// The Archival Monograph (Game Dossier View) — 3 aligned, zero-box pillars:
/// OVERVIEW | MEDIA | PERFORMANCE + SPECS, with blurred hero backdrop and full-view lightbox.
fn dossier_view(s: &AppState, gp: GamePalette) -> El {
    let Some(item) = s.store.dossier_item.clone() else {
        return el();
    };
    let extra = s.store.dossier_extra.as_ref();
    let owned = s.is_owned_appid(item.appid);
    let in_wl = s.store_in_watchlist(item.appid);

    let bg_hero = el()
        .key("dossier-hero-bg")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .child(if s.store.loaded_backdrop_appid == item.appid {
            el().w_full()
                .h_full()
                .pixels_fit(&s.active_banner, SurfaceFit::Fill)
                .blur(4.5)
                .opacity(0.72)
        } else {
            el().w_full().h_full().fill(gp.bg_deep)
        });
    let bg_scrim = el()
        .key("dossier-hero-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            108.0,
            [
                (0.0, gp.bg_deep.alpha(0.88)),
                (0.38, rgba(8, 10, 14, 186)),
                (0.72, rgba(8, 10, 14, 172)),
                (1.0, rgba(7, 9, 13, 212)),
            ],
        );

    let live_p = extra
        .and_then(|e| e.live_players)
        .filter(|&n| n > 0)
        .unwrap_or(item.peak_players);

    // Borderless inline status bar (zero pills)
    let mut status_parts: Vec<(String, rune::Color)> = Vec::new();
    if live_p > 0 {
        status_parts.push((
            format!("● {} In-Game", format_players(live_p)),
            palette::PLAYABLE_GREEN,
        ));
    }
    status_parts.push((format!("AppID {}", item.appid), palette::TEXT_MUTED));
    if let Some(ref pdb) = extra.and_then(|e| e.protondb_tier.clone()) {
        status_parts.push((format!("ProtonDB {pdb}"), palette::PLAYABLE_GREEN));
    }
    if let Some(db) = extra
        .and_then(|e| e.deck_compat.as_ref().and_then(|d| d.badge()))
        .or_else(|| item.deck_badge())
    {
        status_parts.push((db.to_string(), gp.primary));
    }
    if let Some(ref rdx) = extra.and_then(|e| e.renodx_hdr.clone()) {
        status_parts.push((rdx.clone(), palette::RARITY_EPIC_VIOLET));
    }

    let mut telemetry_line = row().gap(9.0).center_y();
    for (i, (lbl, colr)) in status_parts.into_iter().enumerate() {
        if i > 0 {
            telemetry_line = telemetry_line.child(
                text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED),
            );
        }
        telemetry_line = telemetry_line.child(text(lbl).font(typo::MONO_SM).color(colr));
    }

    let top_row = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .key("dossier-back-btn")
                .px(8.0)
                .py(5.0)
                .gap(7.0)
                .center_y()
                .radius(6.0)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.store_back())
                .child(svg(&icons::ARROW_LEFT, 12.0, palette::TEXT))
                .child(text("Store  Esc").font(typo::MONO_SM).color(palette::TEXT)),
        )
        .child(telemetry_line);

    let title_el = if s.active_logo_visible && s.store.active_backdrop_appid == item.appid {
        el().w(235.0)
            .h(82.0)
            .pixels_fit(&s.active_logo, SurfaceFit::Fit)
    } else {
        text(item.name.clone())
            .font(typo::DETAIL_DISPLAY)
            .color(palette::TEXT)
            .wrap()
    };

    let item_buy = item.clone();
    let item_wl = item.clone();
    let appid = item.appid;

    let buy_btn = if owned {
        row()
            .key("dossier-open-owned")
            .h(38.0)
            .px(18.0)
            .gap(8.0)
            .center_y()
            .radius(999.0)
            .fill(palette::PLAYABLE_GREEN)
            .hover(palette::PLAYABLE_GREEN.alpha(0.86))
            .on_press(move |s: &mut AppState| s.open_owned_game_from_store(appid))
            .child(svg(&icons::CHECK, 13.0, rgba(9, 12, 16, 255)))
            .child(
                text("IN LIBRARY — OPEN")
                    .font(typo::CTA_LARGE)
                    .color(rgba(9, 12, 16, 255)),
            )
    } else {
        let price_label = if item.discount_pct > 0 {
            format!(
                "PURCHASE IN BROWSER · {} (-{}%)",
                item.display_price(),
                item.discount_pct
            )
        } else {
            format!("PURCHASE IN BROWSER · {}", item.display_price())
        };
        row()
            .key("dossier-purchase-browser")
            .h(38.0)
            .px(18.0)
            .gap(8.0)
            .center_y()
            .radius(999.0)
            .fill(gp.primary)
            .hover(gp.primary.alpha(0.86))
            .on_press(move |s: &mut AppState| {
                s.open_target(
                    &item_buy.store_url(),
                    &format!("{} checkout in browser", item_buy.name),
                );
            })
            .child(text(price_label).font(typo::BUTTON).color(gp.accent_ink))
            .child(svg(&icons::EXTERNAL, 13.0, gp.accent_ink))
    };

    let action_row = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(buy_btn)
                .child(if !owned && item.discount_pct > 0 {
                    if let Some(orig) = item.display_original_price() {
                        text(format!("was {orig}"))
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED)
                    } else {
                        el()
                    }
                } else {
                    el()
                })
                .child(
                    row()
                        .key("dossier-watchlist")
                        .px(10.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| {
                            s.store_toggle_watchlist(item_wl.appid, &item_wl.name)
                        })
                        .child(svg(
                            if in_wl {
                                &icons::BOOKMARK_FILL
                            } else {
                                &icons::BOOKMARK
                            },
                            12.0,
                            if in_wl { gp.primary } else { palette::TEXT_SECONDARY },
                        ))
                        .child(
                            text(if in_wl { "WATCHLISTED" } else { "+ WATCHLIST" })
                                .font(typo::BUTTON)
                                .color(if in_wl { gp.primary } else { palette::TEXT_SECONDARY }),
                        ),
                )
                .child(if !owned {
                    row()
                        .key("dossier-sync-owned")
                        .px(9.0)
                        .py(6.0)
                        .gap(6.0)
                        .center_y()
                        .radius(6.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.refresh_library())
                        .child(svg(&icons::REFRESH, 12.0, palette::TEXT_MUTED))
                        .child(
                            text("SYNC OWNED")
                                .font(typo::BADGE)
                                .color(palette::TEXT_MUTED),
                        )
                } else {
                    el()
                }),
        )
        .child(
            text(format!(
                "{}{}",
                if item.developer.is_empty() {
                    ""
                } else {
                    &item.developer
                },
                item.release_year
                    .map(|y| format!("  ·  {y}"))
                    .unwrap_or_default()
            ))
            .font(typo::MONO_SM)
            .color(palette::TEXT_SECONDARY),
        );

    let synopsis = extra
        .map(|e| e.detailed_desc.as_str())
        .filter(|d| !d.is_empty())
        .unwrap_or(&item.short_desc);

    let pillar_1 = dossier_overview_pillar(s, &item, extra, gp);
    let pillar_2 = dossier_media_pillar(s, &item, extra, gp);
    let pillar_3 = dossier_perf_and_specs_pillar(s, &item, extra, gp);

    let mut root = el()
        .key("store-dossier-root")
        .w_full()
        .h_full()
        .child(bg_hero)
        .child(bg_scrim)
        .child(
            col()
                .key("dossier-scroll")
                .w_full()
                .h_full()
                .px(28.0)
                .py(18.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(
                    col()
                        .w_full()
                        .max_w(1680.0)
                        .gap(13.0)
                        .child(top_row)
                        .child(title_el)
                        .child(action_row)
                        .child(if !synopsis.is_empty() {
                            text(truncate_editorial(synopsis, 240))
                                .font(typo::STORE_QUOTE_LG)
                                .color(rgba(232, 236, 244, 232))
                                .wrap()
                        } else {
                            el()
                        })
                        .child(el().w_full().h(1.0).fill(palette::HAIRLINE))
                        .child(
                            row()
                                .w_full()
                                .gap(28.0)
                                .child(pillar_1)
                                .child(pillar_2)
                                .child(pillar_3),
                        )
                        .child(el().w_full().h(24.0)),
                ),
        );

    if let Some(overlay) = dossier_video_fullscreen_overlay(s, &item, gp) {
        root = root.child(overlay);
    } else if let Some(overlay) = dossier_full_lightbox_overlay(s, &item, extra, gp) {
        root = root.child(overlay);
    }
    root
}

fn dossier_overview_pillar(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let reviews_val = if !item.review_label.is_empty() {
        format!(
            "{}% {} ({})",
            item.review_pct,
            item.review_label,
            format_commas(item.review_count)
        )
    } else {
        "Pending".into()
    };
    let linux_val = if item.linux_native {
        "Native Linux".into()
    } else if let Some(ref t) = extra.and_then(|e| e.protondb_tier.clone()) {
        format!("ProtonDB {t}")
    } else if let Some(d) = extra
        .and_then(|e| e.deck_compat.as_ref().and_then(|dc| dc.badge()))
        .or_else(|| item.deck_badge())
    {
        d.to_string()
    } else if s.store.dossier_loading {
        "Scanning…".into()
    } else {
        "Unrated".into()
    };
    let hltb_val = match (
        extra.and_then(|e| e.hltb_hours),
        item.final_cents > 0,
    ) {
        (Some(h), true) if h >= 1.0 => {
            let per_hr = (item.final_cents as f32 / 100.0) / h;
            let cur = if item.currency.is_empty() {
                "$"
            } else {
                item.currency.as_str()
            };
            format!("{h:.1}h  ·  {cur} {per_hr:.2}/h")
        }
        (Some(h), _) => format!("{h:.1}h"),
        _ => "—".into(),
    };
    let ac_val = extra
        .and_then(|e| e.anticheat_note.clone())
        .unwrap_or_else(|| "None".into());
    let ac_color = if extra.is_some_and(|e| e.anticheat_broken) {
        palette::DANGER_RED
    } else if extra.is_some_and(|e| e.anticheat_supported) {
        palette::PLAYABLE_GREEN
    } else if extra.and_then(|e| e.anticheat_note.as_ref()).is_some() {
        palette::UPDATE_AMBER
    } else {
        palette::PLAYABLE_GREEN
    };

    let kv_row = |label: &str, val: String, accent: rune::Color| -> El {
        col()
            .w_full()
            .child(
                row()
                    .w_full()
                    .py(7.0)
                    .gap(10.0)
                    .center_y()
                    .child(
                        text(label)
                            .w(98.0)
                            .font(typo::BADGE)
                            .color(palette::TEXT_MUTED),
                    )
                    .child(
                        text(val)
                            .grow(1.0)
                            .min_w(0.0)
                            .font(typo::MONO_SM)
                            .color(accent)
                            .wrap(),
                    ),
            )
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
    };

    let rev_url = format!("{}#app_reviews_hash", item.store_url());
    let reviews_row = col()
        .w_full()
        .child(
            row()
                .w_full()
                .py(7.0)
                .gap(8.0)
                .center_y()
                .child(
                    text("REVIEWS")
                        .w(98.0)
                        .font(typo::BADGE)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    text(reviews_val)
                        .grow(1.0)
                        .min_w(0.0)
                        .font(typo::MONO_SM)
                        .color(if item.review_pct >= 80 {
                            palette::PLAYABLE_GREEN
                        } else {
                            palette::TEXT
                        })
                        .wrap(),
                )
                .child(
                    row()
                        .key("dossier-open-reviews-web")
                        .px(5.0)
                        .py(2.0)
                        .gap(4.0)
                        .center_y()
                        .radius(4.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(move |s: &mut AppState| {
                            s.open_target(&rev_url, "Steam user reviews");
                        })
                        .child(text("READ").font(typo::BADGE).color(gp.primary))
                        .child(svg(&icons::EXTERNAL, 10.0, gp.primary)),
                ),
        )
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT));

    let mut ledger = col()
        .w_full()
        .child(dossier_pillar_header("OVERVIEW", None, gp))
        .child(reviews_row);

    if let Some(mc) = extra.and_then(|e| e.metacritic) {
        ledger = ledger.child(kv_row("METACRITIC", format!("{mc} / 100"), gp.primary));
    }
    ledger = ledger
        .child(kv_row("LINUX", linux_val, gp.primary))
        .child(kv_row("ANTI-CHEAT", ac_val, ac_color))
        .child(kv_row("HLTB", hltb_val, palette::TEXT));

    if let Some(low_usd) = extra.and_then(|e| e.historical_low_usd) {
        let is_atl = item.final_cents > 0 && (item.final_cents as f32 / 100.0) <= low_usd * 1.12;
        ledger = ledger.child(kv_row(
            "FLOOR",
            if is_atl {
                format!("All-Time Low · ${low_usd:.2}")
            } else {
                format!("Low · ${low_usd:.2}")
            },
            if is_atl {
                palette::PLAYABLE_GREEN
            } else {
                palette::TEXT_SECONDARY
            },
        ));
    }
    if let Some(drm) = extra.and_then(|e| e.drm_notice.as_deref()) {
        let base = drm.split('(').next().unwrap_or(drm).trim();
        ledger = ledger.child(kv_row("DRM", base.to_string(), palette::DANGER_RED));
    }
    if let Some(acc) = extra.and_then(|e| e.third_party_account.as_deref()) {
        let base = acc.split('(').next().unwrap_or(acc).trim();
        ledger = ledger.child(kv_row("ACCOUNT", base.to_string(), palette::UPDATE_AMBER));
    }
    if let Some(e) = extra {
        if e.dlc_count > 0 {
            ledger = ledger.child(kv_row(
                "ADD-ONS",
                format!("{} DLC", e.dlc_count),
                palette::TEXT_MUTED,
            ));
        }
    }

    let mut meta_footer_parts: Vec<String> = Vec::new();
    if let Some(e) = extra {
        if !e.genres.is_empty() {
            let gs: Vec<String> = e.genres.iter().take(3).map(|g| g.to_uppercase()).collect();
            meta_footer_parts.push(gs.join(" / "));
        }
        let mut cap_labels: Vec<&'static str> = Vec::new();
        for c in &e.categories {
            let low = c.to_lowercase();
            let short = if low.contains("single-player") {
                Some("Single-player")
            } else if low.contains("online co-op") {
                Some("Online Co-op")
            } else if low.contains("co-op") {
                Some("Co-op")
            } else if low.contains("split") {
                Some("Split-screen")
            } else if low.contains("controller") {
                Some("Controller")
            } else if low.contains("cloud") {
                Some("Steam Cloud")
            } else if low.contains("workshop") {
                Some("Workshop")
            } else if low.contains("family") {
                Some("Family Share")
            } else if low.contains("online pvp") {
                Some("Online PvP")
            } else if low.contains("pvp") {
                Some("PvP")
            } else {
                None
            };
            if let Some(lbl) = short {
                if !cap_labels.contains(&lbl) {
                    cap_labels.push(lbl);
                    if cap_labels.len() >= 3 {
                        break;
                    }
                }
            }
        }
        if !cap_labels.is_empty() {
            meta_footer_parts.push(cap_labels.join(" · "));
        }
    }

    let mut out = col()
        .key("dossier-pillar-1")
        .grow(0.29)
        .min_w(0.0)
        .gap(10.0)
        .child(ledger);
    if !meta_footer_parts.is_empty() {
        out = out.child(
            text(meta_footer_parts.join("  ·  "))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );
    }
    out
}

fn dossier_media_pillar(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let trailers = extra.map(|e| e.trailers.as_slice()).unwrap_or(&[]);
    let trailer_count = trailers.len();
    let cur_trailer_idx = if trailer_count > 0 {
        s.store.trailer_idx.min(trailer_count - 1)
    } else {
        0
    };
    let cur_trailer = trailers.get(cur_trailer_idx);
    let tr_url = cur_trailer
        .map(|t| t.stream_url.clone())
        .or_else(|| extra.and_then(|e| e.trailer_url.clone()))
        .unwrap_or_else(|| item.store_url());
    let t_name = item.name.clone();

    let total_shots = extra.map(|e| e.screenshots.len()).unwrap_or(0);
    let page_start = s.store.media_page.saturating_mul(4);
    let page_end = (page_start + 4).min(total_shots);
    let visible_slots = page_end.saturating_sub(page_start);

    // Matching sub-bar directly above the Trailer player (with `< >` arrows across multiple trailers)
    let trailer_title = cur_trailer
        .map(|t| t.name.trim())
        .filter(|n| !n.is_empty())
        .map(|n| format!("TRAILER  ·  {}", truncate_editorial(n, 34)))
        .unwrap_or_else(|| "TRAILER".to_string());
    let mut trailer_header = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(
            text(trailer_title)
                .grow(1.0)
                .min_w(0.0)
                .font(typo::BADGE)
                .color(palette::TEXT_SECONDARY)
                .truncate(),
        );
    if trailer_count > 1 {
        trailer_header = trailer_header.child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("{} / {}", cur_trailer_idx + 1, trailer_count))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    row()
                        .key("trailer-prev")
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.store_cycle_trailer(-1))
                        .child(svg(&icons::CHEVRON_LEFT, 12.0, palette::TEXT_SECONDARY)),
                )
                .child(
                    row()
                        .key("trailer-next")
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.store_cycle_trailer(1))
                        .child(svg(&icons::CHEVRON_RIGHT, 12.0, palette::TEXT_SECONDARY)),
                ),
        );
    }

    // Matching sub-bar directly above the 2x2 Captures grid
    let mut captures_header = row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(
            text("CAPTURES")
                .font(typo::BADGE)
                .color(palette::TEXT_SECONDARY),
        );
    if total_shots > 4 {
        captures_header = captures_header.child(
            row()
                .gap(8.0)
                .center_y()
                .child(
                    text(format!("{}-{} / {}", page_start + 1, page_end, total_shots))
                        .font(typo::MONO_SM)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    row()
                        .key("media-page-prev")
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.store_cycle_media_page(-1))
                        .child(svg(&icons::CHEVRON_LEFT, 12.0, palette::TEXT_SECONDARY)),
                )
                .child(
                    row()
                        .key("media-page-next")
                        .px(6.0)
                        .py(3.0)
                        .radius(4.0)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.store_cycle_media_page(1))
                        .child(svg(&icons::CHEVRON_RIGHT, 12.0, palette::TEXT_SECONDARY)),
                ),
        );
    } else if total_shots > 0 {
        captures_header = captures_header.child(
            text(format!("{total_shots} / {total_shots}"))
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED),
        );
    }

    let video_active = s
        .store
        .video_player
        .as_ref()
        .is_some_and(|p| p.appid == item.appid);
    let dossier_loading = s.store.dossier_loading && extra.is_none();
    let has_stream = cur_trailer.is_some() || extra.and_then(|e| e.trailer_url.as_ref()).is_some();
    let libmpv_ok = crate::video::is_libmpv_available_on_disk();
    let can_embed = (has_stream || dossier_loading) && libmpv_ok;

    let trailer_card = if video_active {
        let st = &s.store.video_status;
        let pct = if st.duration > 0.5 {
            (st.time_pos / st.duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mut video_box = el()
            .key("dossier-trailer-embedded")
            .w_full()
            .h(208.0)
            .radius(8.0)
            .clip_rounded(8.0)
            .fill(rgba(6, 8, 12, 235))
            .on_press(|s: &mut AppState| s.store_toggle_trailer_fullscreen());

        if let Some(ref vslot) = s.store.video_slot {
            video_box = video_box.child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .pixels_fit(vslot, SurfaceFit::Fit),
            );
        }
        if !st.has_frame {
            video_box = video_box.child(
                col()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .gap(6.0)
                    .child(
                        text("BUFFERING TRAILER…")
                            .font(typo::BADGE)
                            .color(gp.primary),
                    ),
            );
        }

        let bar = col()
            .pin(Some(0.0), None, Some(0.0), Some(0.0))
            .fill(rgba(6, 8, 12, 198))
            .child(
                row()
                    .w_full()
                    .h(2.5)
                    .fill(rgba(255, 255, 255, 26))
                    .child(el().grow(pct as f32).h_full().fill(gp.primary))
                    .child(el().grow((1.0 - pct) as f32).h_full()),
            )
            .child(
                row()
                    .w_full()
                    .px(10.0)
                    .py(6.0)
                    .justify_between()
                    .center_y()
                    .child(
                        row()
                            .gap(10.0)
                            .center_y()
                            .child(
                                row()
                                    .key("vid-inline-pause")
                                    .px(6.0)
                                    .py(2.0)
                                    .gap(5.0)
                                    .center_y()
                                    .radius(4.0)
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(|s: &mut AppState| s.store_toggle_trailer_pause())
                                    .child(svg(
                                        if st.paused { &icons::PLAY } else { &icons::PAUSE },
                                        11.0,
                                        palette::TEXT,
                                    ))
                                    .child(
                                        text(if st.paused { "PLAY" } else { "PAUSE" })
                                            .font(typo::BADGE)
                                            .color(palette::TEXT),
                                    ),
                            )
                            .child(
                                row()
                                    .key("vid-inline-mute")
                                    .px(6.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(|s: &mut AppState| s.store_toggle_trailer_mute())
                                    .child(
                                        text(if st.muted { "MUTED" } else { "AUDIO ON" })
                                            .font(typo::BADGE)
                                            .color(if st.muted {
                                                palette::TEXT_MUTED
                                            } else {
                                                gp.primary
                                            }),
                                    ),
                            )
                            .child(
                                text(format!(
                                    "{} / {}",
                                    format_mmss(st.time_pos),
                                    format_mmss(st.duration)
                                ))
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
                                    .key("vid-inline-fs")
                                    .px(6.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(|s: &mut AppState| {
                                        s.store_toggle_trailer_fullscreen()
                                    })
                                    .child(text("FULLSCREEN").font(typo::BADGE).color(gp.primary)),
                            )
                            .child(
                                row()
                                    .key("vid-inline-stop")
                                    .px(5.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .hover(palette::HOVER_WHITE)
                                    .on_press(|s: &mut AppState| s.store_stop_trailer())
                                    .child(svg(&icons::CLOSE, 11.0, palette::TEXT_SECONDARY)),
                            ),
                    ),
            );
        video_box.child(bar)
    } else {
        let headline = if s.store.pending_trailer_play {
            "STARTING TRAILER…"
        } else if dossier_loading {
            "LOADING TRAILER…"
        } else if can_embed {
            "PLAY TRAILER"
        } else {
            "WATCH TRAILER ↗"
        };
        let sub = if s.store.pending_trailer_play {
            "Queued · starts automatically once metadata finishes"
        } else if dossier_loading {
            "Click to auto-play as soon as stream info loads"
        } else if can_embed {
            "Inline stream · click video for fullscreen · 0 MB idle"
        } else {
            "Opens externally · 0 MB video RAM"
        };
        el().key("dossier-trailer-handoff")
            .w_full()
            .h(184.0)
            .radius(8.0)
            .clip_rounded(8.0)
            .hover(gp.accent_soft)
            .on_press(move |s: &mut AppState| {
                if can_embed {
                    s.store_start_trailer();
                } else {
                    s.open_target(&tr_url, &format!("{t_name} trailer"));
                }
            })
            .child(if s.store.loaded_backdrop_appid == item.appid {
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .pixels_fit(&s.active_banner, SurfaceFit::Fill)
            } else {
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(gp.bg_deep)
            })
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .fill(rgba(7, 9, 13, 152)),
            )
            .child(
                col()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .center()
                    .gap(7.0)
                    .child(
                        el().size(44.0, 44.0)
                            .radius(999.0)
                            .fill(gp.accent_soft)
                            .center()
                            .child(svg(&icons::PLAY, 18.0, gp.primary)),
                    )
                    .child(text(headline).font(typo::BUTTON).color(palette::TEXT))
                    .child(
                        text(sub)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY),
                    ),
            )
    };

    let make_shot = |slot: usize| -> El {
        let global_idx = page_start + slot;
        let loaded = s.store.media_loaded[slot];
        let is_selected = s.store.active_media_idx == Some(global_idx);
        let mut shot_el = el()
            .key(format!("dossier-shot-{global_idx}"))
            .grow(1.0)
            .min_w(0.0)
            .h(132.0)
            .radius(7.0)
            .clip_rounded(7.0)
            .fill(rgba(16, 20, 28, 190))
            .opacity(if loaded { 1.0 } else { 0.65 })
            .hover(palette::HOVER_WHITE)
            .on_press(move |s: &mut AppState| s.store_open_full_media(global_idx));
        if is_selected {
            shot_el = shot_el.border(1.5, gp.primary);
        }
        if let Some(ref slots) = s.store.media_slots {
            shot_el = shot_el.pixels_fit(&slots[slot], SurfaceFit::Fit);
        }
        shot_el
    };

    let mut pillar = col()
        .key("dossier-media-pillar")
        .grow(0.37)
        .min_w(0.0)
        .gap(10.0)
        .child(dossier_pillar_header("MEDIA", None, gp))
        .child(trailer_header)
        .child(trailer_card)
        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
        .child(captures_header);

    for pair in (0..visible_slots).collect::<Vec<_>>().chunks(2) {
        let mut r = row().w_full().gap(10.0);
        for &slot in pair {
            r = r.child(make_shot(slot));
        }
        if pair.len() == 1 {
            r = r.child(el().grow(1.0).min_w(0.0));
        }
        pillar = pillar.child(r);
    }
    pillar
}

fn dossier_video_fullscreen_overlay(
    s: &AppState,
    item: &StoreItem,
    gp: GamePalette,
) -> Option<El> {
    if !s.store.video_fullscreen || s.store.video_player.is_none() {
        return None;
    }
    let st = &s.store.video_status;
    let pct = if st.duration > 0.5 {
        (st.time_pos / st.duration).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let mut frame = el()
        .key("dossier-video-fs-canvas")
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .on_press(|s: &mut AppState| s.store_toggle_trailer_pause());
    if let Some(ref vslot) = s.store.video_slot {
        frame = frame.pixels_fit(vslot, SurfaceFit::Fit);
    }

    Some(
        el().key("dossier-video-fs-overlay")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .backdrop_blur(18.0)
            .fill(rgba(5, 7, 11, 236))
            .on_press(|s: &mut AppState| {
                s.store.video_fullscreen = false;
            })
            .child(
                col()
                    .w_full()
                    .h_full()
                    .px(44.0)
                    .py(28.0)
                    .gap(12.0)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .center_y()
                            .child(
                                text(format!("TRAILER  ·  {}", item.name.to_uppercase()))
                                    .font(typo::STORE_PILLAR)
                                    .color(gp.primary),
                            )
                            .child(
                                row()
                                    .gap(12.0)
                                    .center_y()
                                    .child(
                                        row()
                                            .key("vid-fs-exit")
                                            .px(10.0)
                                            .py(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| {
                                                s.store.video_fullscreen = false;
                                            })
                                            .child(
                                                text("ESC · MINIMIZE")
                                                    .font(typo::BADGE)
                                                    .color(palette::TEXT_SECONDARY),
                                            ),
                                    )
                                    .child(
                                        row()
                                            .key("vid-fs-stop")
                                            .px(10.0)
                                            .py(5.0)
                                            .gap(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| s.store_stop_trailer())
                                            .child(text("STOP").font(typo::BADGE).color(palette::TEXT))
                                            .child(svg(&icons::CLOSE, 13.0, palette::TEXT)),
                                    ),
                            ),
                    )
                    .child(frame)
                    .child(
                        col()
                            .w_full()
                            .gap(8.0)
                            .on_press(|_s: &mut AppState| {})
                            .child(
                                row()
                                    .w_full()
                                    .h(3.0)
                                    .radius(2.0)
                                    .fill(rgba(255, 255, 255, 28))
                                    .child(el().grow(pct as f32).h_full().fill(gp.primary))
                                    .child(el().grow((1.0 - pct) as f32).h_full()),
                            )
                            .child(
                                row()
                                    .w_full()
                                    .justify_between()
                                    .center_y()
                                    .child(
                                        row()
                                            .gap(12.0)
                                            .center_y()
                                            .child(
                                                row()
                                                    .key("vid-fs-back5")
                                                    .px(8.0)
                                                    .py(4.0)
                                                    .radius(5.0)
                                                    .hover(palette::HOVER_WHITE)
                                                    .on_press(|s: &mut AppState| {
                                                        s.store_seek_trailer(-5.0)
                                                    })
                                                    .child(
                                                        text("−5s")
                                                            .font(typo::BADGE)
                                                            .color(palette::TEXT_SECONDARY),
                                                    ),
                                            )
                                            .child(
                                                row()
                                                    .key("vid-fs-pause")
                                                    .px(10.0)
                                                    .py(4.0)
                                                    .gap(6.0)
                                                    .center_y()
                                                    .radius(5.0)
                                                    .hover(palette::HOVER_WHITE)
                                                    .on_press(|s: &mut AppState| {
                                                        s.store_toggle_trailer_pause()
                                                    })
                                                    .child(svg(
                                                        if st.paused {
                                                            &icons::PLAY
                                                        } else {
                                                            &icons::PAUSE
                                                        },
                                                        12.0,
                                                        palette::TEXT,
                                                    ))
                                                    .child(
                                                        text(if st.paused {
                                                            "PLAY"
                                                        } else {
                                                            "PAUSE"
                                                        })
                                                        .font(typo::BADGE)
                                                        .color(palette::TEXT),
                                                    ),
                                            )
                                            .child(
                                                row()
                                                    .key("vid-fs-fwd5")
                                                    .px(8.0)
                                                    .py(4.0)
                                                    .radius(5.0)
                                                    .hover(palette::HOVER_WHITE)
                                                    .on_press(|s: &mut AppState| {
                                                        s.store_seek_trailer(5.0)
                                                    })
                                                    .child(
                                                        text("+5s")
                                                            .font(typo::BADGE)
                                                            .color(palette::TEXT_SECONDARY),
                                                    ),
                                            )
                                            .child(
                                                row()
                                                    .key("vid-fs-mute")
                                                    .px(8.0)
                                                    .py(4.0)
                                                    .radius(5.0)
                                                    .hover(palette::HOVER_WHITE)
                                                    .on_press(|s: &mut AppState| {
                                                        s.store_toggle_trailer_mute()
                                                    })
                                                    .child(
                                                        text(if st.muted {
                                                            "MUTED (M)"
                                                        } else {
                                                            "AUDIO ON (M)"
                                                        })
                                                        .font(typo::BADGE)
                                                        .color(if st.muted {
                                                            palette::TEXT_MUTED
                                                        } else {
                                                            gp.primary
                                                        }),
                                                    ),
                                            ),
                                    )
                                    .child(
                                        text(format!(
                                            "{} / {}  ·  Space Play/Pause  ·  ←/→ Seek",
                                            format_mmss(st.time_pos),
                                            format_mmss(st.duration)
                                        ))
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_MUTED),
                                    ),
                            ),
                    ),
            ),
    )
}

fn dossier_full_lightbox_overlay(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> Option<El> {
    let idx = s.store.active_media_idx?;
    let extra = extra?;
    let total = extra.screenshots.len();
    if idx >= total {
        return None;
    }

    let pix = if s.store.full_media_loaded_idx == Some(idx) {
        s.store.full_media_slot.as_ref()
    } else if let Some(ref slots) = s.store.media_slots {
        let local = idx % 4;
        if idx / 4 == s.store.media_page {
            Some(&slots[local])
        } else {
            s.store.full_media_slot.as_ref()
        }
    } else {
        s.store.full_media_slot.as_ref()
    };

    let ext_url = extra
        .screenshots_full
        .get(idx)
        .or_else(|| extra.screenshots.get(idx))
        .cloned()
        .unwrap_or_else(|| item.store_url());

    let mut img_frame = el()
        .key(format!("dossier-full-img-{idx}"))
        .grow(1.0)
        .w_full()
        .min_h(0.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .on_press(|_s: &mut AppState| {});
    if let Some(p) = pix {
        img_frame = img_frame.pixels_fit(p, SurfaceFit::Fit);
    }

    Some(
        el().key("dossier-full-lightbox")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .backdrop_blur(18.0)
            .fill(rgba(6, 8, 12, 224))
            .on_press(|s: &mut AppState| s.store_close_full_media())
            .child(
                col()
                    .w_full()
                    .h_full()
                    .px(44.0)
                    .py(32.0)
                    .gap(14.0)
                    .child(
                        row()
                            .w_full()
                            .justify_between()
                            .center_y()
                            .child(
                                text(format!("CAPTURE  {} / {}", idx + 1, total))
                                    .font(typo::STORE_PILLAR)
                                    .color(gp.primary),
                            )
                            .child(
                                row()
                                    .gap(12.0)
                                    .center_y()
                                    .child(
                                        row()
                                            .key("full-lb-prev")
                                            .px(10.0)
                                            .py(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| s.store_step_full_media(-1))
                                            .child(svg(&icons::CHEVRON_LEFT, 14.0, palette::TEXT))
                                            .child(text(" PREV").font(typo::BADGE).color(palette::TEXT_SECONDARY)),
                                    )
                                    .child(
                                        row()
                                            .key("full-lb-next")
                                            .px(10.0)
                                            .py(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| s.store_step_full_media(1))
                                            .child(text("NEXT ").font(typo::BADGE).color(palette::TEXT_SECONDARY))
                                            .child(svg(&icons::CHEVRON_RIGHT, 14.0, palette::TEXT)),
                                    )
                                    .child(
                                        row()
                                            .key("full-lb-ext")
                                            .px(10.0)
                                            .py(5.0)
                                            .gap(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(move |s: &mut AppState| {
                                                s.open_target(&ext_url, "Full-res Steam screenshot");
                                            })
                                            .child(text("SOURCE").font(typo::BADGE).color(gp.primary))
                                            .child(svg(&icons::EXTERNAL, 12.0, gp.primary)),
                                    )
                                    .child(
                                        row()
                                            .key("full-lb-close")
                                            .px(10.0)
                                            .py(5.0)
                                            .gap(5.0)
                                            .radius(6.0)
                                            .hover(palette::HOVER_WHITE)
                                            .on_press(|s: &mut AppState| s.store_close_full_media())
                                            .child(text("ESC").font(typo::BADGE).color(palette::TEXT_MUTED))
                                            .child(svg(&icons::CLOSE, 13.0, palette::TEXT)),
                                    ),
                            ),
                    )
                    .child(img_frame),
            ),
    )
}

fn dossier_perf_and_specs_pillar(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let rig_tag = extra
        .and_then(|e| e.rig_estimate.as_ref())
        .map(|est| {
            let short_rig = est.rig_summary.split('@').next().unwrap_or(&est.rig_summary).trim();
            text(short_rig.to_string())
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
        });

    let mut out = col()
        .key("dossier-pillar-2")
        .grow(0.34)
        .min_w(0.0)
        .gap(12.0)
        .child(dossier_pillar_header("PERFORMANCE", rig_tag, gp));

    if let Some(est) = extra.and_then(|e| e.rig_estimate.as_ref()) {
        use crate::perf_est::FitStatus;
        let fit_color = |st: FitStatus| match st {
            FitStatus::Ok => palette::PLAYABLE_GREEN,
            FitStatus::Tight => palette::UPDATE_AMBER,
            FitStatus::Short => palette::DANGER_RED,
            FitStatus::Unknown => palette::TEXT_MUTED,
        };

        let mut mod_parts: Vec<(&str, &str, rune::Color)> = Vec::new();
        if let Some(ref up) = est.upscaled_label {
            mod_parts.push(("UP", up.as_str(), palette::TEXT));
        }
        if let Some(ref fg) = est.fg_label {
            mod_parts.push(("FG", fg.as_str(), gp.primary));
        }

        let mut mod_row = row().gap(10.0).center_y();
        for (i, (_, lbl, colr)) in mod_parts.iter().enumerate() {
            if i > 0 {
                mod_row = mod_row.child(text("·").font(typo::MONO_SM).color(palette::TEXT_MUTED));
            }
            mod_row = mod_row.child(text(*lbl).font(typo::MONO_SM).color(*colr));
        }

        let fit_col = |lbl: &str, st: FitStatus| -> El {
            el().grow(1.0).min_w(0.0).child(
                text(lbl)
                    .font(typo::MONO_SM)
                    .color(fit_color(st))
                    .wrap(),
            )
        };
        let fit_row = row()
            .w_full()
            .gap(10.0)
            .child(fit_col(&est.vram_note, est.vram_status))
            .child(fit_col(&est.ram_note, est.ram_status))
            .child(fit_col(&est.disk_note, est.disk_status));

        let mut hist_strip = row().w_full().justify_center().gap(4.0).items_end().h(36.0);
        if let Some(deck) = extra
            .and_then(|e| e.valve_fps.as_ref())
            .and_then(|v| v.preferred_deck())
        {
            let max_pct = deck
                .histogram
                .iter()
                .take(20)
                .copied()
                .fold(1.0f32, f32::max);
            for (b, &pct) in deck.histogram.iter().take(20).enumerate() {
                let h_px = ((pct / max_pct) * 32.0).clamp(2.0, 32.0);
                let is_dom = (b as u32) * 5 == deck.dominant_fps;
                hist_strip = hist_strip.child(
                    el().w(7.0)
                        .h(h_px)
                        .radius(2.0)
                        .fill(if is_dom {
                            gp.primary
                        } else if pct >= 5.0 {
                            gp.primary.alpha(0.48)
                        } else {
                            rgba(255, 255, 255, 24)
                        }),
                );
            }
        }

        let mut perf_block = col()
            .key("dossier-perf-panel")
            .w_full()
            .gap(8.0)
            .child(
                text(est.headline.clone())
                    .font(typo::STORE_PRICE)
                    .color(palette::TEXT)
                    .wrap(),
            )
            .child(
                text(est.note.clone())
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_SECONDARY)
                    .wrap(),
            );
        if !mod_parts.is_empty() {
            perf_block = perf_block.child(mod_row);
        }
        perf_block = perf_block
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(
                col()
                    .w_full()
                    .items_center()
                    .gap(5.0)
                    .child(
                        text("VALVE DECK BENCHMARK · 0–95 FPS")
                            .font(typo::BADGE)
                            .color(palette::TEXT_MUTED),
                    )
                    .child(hist_strip)
                    .child(
                        text(est.deck_anchor_summary.clone())
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY),
                    ),
            )
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(fit_row);

        out = out.child(perf_block);
    }

    if let Some(dc) = extra.and_then(|e| e.deck_compat.as_ref()) {
        let shim_note = if let Some(reason) = dc.shim_block_reason() {
            format!("Requires Official Steam ({reason})")
        } else if dc.has_anticheat_issue {
            "0 MB Shim offline SP · Official Steam for online MP".into()
        } else if item.linux_native {
            "Native Linux ELF + 0 MB Shim compatible".into()
        } else {
            "Proton + 0 MB Goldberg Shim compatible".into()
        };
        out = out
            .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
            .child(
                row()
                    .w_full()
                    .py(3.0)
                    .gap(12.0)
                    .center_y()
                    .child(text("SHIM").w(70.0).font(typo::BADGE).color(gp.primary))
                    .child(
                        text(shim_note)
                            .grow(1.0)
                            .min_w(0.0)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY)
                            .wrap(),
                    ),
            );
    }

    let min_specs = extra.map(|e| e.pc_min_specs.as_slice()).unwrap_or(&[]);
    let rec_specs = extra.map(|e| e.pc_rec_specs.as_slice()).unwrap_or(&[]);
    let lx_specs = extra.map(|e| e.linux_min_specs.as_slice()).unwrap_or(&[]);

    let active_tier = if s.store.dossier_tab == DossierTab::System {
        if !lx_specs.is_empty() {
            SpecTier::Linux
        } else {
            SpecTier::Rec
        }
    } else {
        s.store.spec_tier
    };

    let active_rows = match active_tier {
        SpecTier::Min => min_specs,
        SpecTier::Rec => rec_specs,
        SpecTier::Linux => lx_specs,
    };

    let mut tier_tabs = row().gap(10.0).center_y();
    for (tier, lbl) in [
        (SpecTier::Min, "MIN"),
        (SpecTier::Rec, "REC"),
        (SpecTier::Linux, "LINUX"),
    ] {
        let on = active_tier == tier;
        tier_tabs = tier_tabs.child(
            col()
                .key(format!("spec-tier-{lbl}"))
                .px(4.0)
                .py(2.0)
                .gap(2.0)
                .radius(4.0)
                .hover(palette::HOVER_WHITE)
                .on_press(move |s: &mut AppState| {
                    s.store.dossier_tab = DossierTab::Overview;
                    s.store.spec_tier = tier;
                })
                .child(
                    text(lbl)
                        .font(typo::BADGE)
                        .color(if on { gp.primary } else { palette::TEXT_MUTED }),
                )
                .child(el().w_full().h(1.5).fill(if on {
                    gp.primary
                } else {
                    rgba(0, 0, 0, 0)
                })),
        );
    }

    let mut specs_sec = col()
        .w_full()
        .pt(2.0)
        .child(dossier_pillar_header("SPECS", Some(tier_tabs), gp));

    if active_rows.is_empty() {
        specs_sec = specs_sec.child(
            text("No structured requirements published for this tier.")
                .pt(6.0)
                .font(typo::MONO_SM)
                .color(palette::TEXT_MUTED)
                .wrap(),
        );
    } else {
        for (k, v) in active_rows {
            specs_sec = specs_sec.child(
                col()
                    .w_full()
                    .child(
                        row()
                            .w_full()
                            .py(4.5)
                            .gap(10.0)
                            .child(
                                text(k.to_uppercase())
                                    .w(118.0)
                                    .font(typo::BADGE)
                                    .color(palette::TEXT_MUTED),
                            )
                            .child(
                                text(v.clone())
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .font(typo::MONO_SM)
                                    .color(palette::TEXT)
                                    .wrap(),
                            ),
                    )
                    .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT)),
            );
        }
    }

    out.child(specs_sec)
}

/// Subtly angled discount tag (-50%) combining slanted SVG parallelogram backdrop with level numerals.
fn angled_discount_badge(pct: u8) -> El {
    el().w(62.0)
        .h(24.0)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(svg(&icons::DISCOUNT_TAG, 58.0, palette::PLAYABLE_GREEN)),
        )
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .center()
                .child(
                    text(format!("-{pct}%"))
                        .font(typo::BADGE)
                        .color(rgba(8, 14, 12, 255)),
                ),
        )
}

fn format_mmss(secs: f64) -> String {
    let total = secs.max(0.0).floor() as u64;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

fn format_commas(n: u32) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (bytes.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

fn truncate_editorial(s: &str, max_chars: usize) -> String {
    let clean = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= max_chars {
        clean
    } else {
        let cut: String = clean.chars().take(max_chars).collect();
        format!("{}…", cut.trim_end())
    }
}
