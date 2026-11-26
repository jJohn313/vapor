use crate::icons::{self, svg};
use crate::model::{AppState, format_players};
use crate::store::{DossierTab, PulseFeed, StoreItem, StoreView, WishlistSort};
use crate::theme::{GamePalette, palette, rgba, typo};
use rune::{
    El, ScrollSpec, Spring, SurfaceFit, Tx, col, el, row, text, text_input,
};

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
                .on_press(|s: &mut AppState| {
                    s.store.view = StoreView::Landing;
                    s.store.search_open = false;
                })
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
                            s.store.view = StoreView::Landing;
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
                    s.store.view = StoreView::Landing;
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
/// + clickable right-edge vertical index sentinel (01 / 02 / 03).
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

    let scroll_body = col()
        .key("store-landing-scroll")
        .w_full()
        .h_full()
        .scroll(ScrollSpec { stick_bottom: false })
        .child(stage01_spotlight(s, gp))
        .child(stage02_weekly_deals(s, gp))
        .child(stage03_live_pulse(s, gp))
        .child(el().w_full().h(36.0));

    // Right-edge minimal vertical index sentinel: 01 / 02 / 03 (pin args: left, top, right, bottom)
    let sentinel = col()
        .key("store-scroll-sentinel")
        .pin(None, Some(150.0), Some(12.0), None)
        .px(5.0)
        .py(8.0)
        .gap(8.0)
        .radius(999.0)
        .fill(rgba(9, 11, 15, 145))
        .border(1.0, palette::HAIRLINE_SOFT)
        .center()
        .child(sentinel_tick(0, "01", s.store.active_section == 0, gp))
        .child(el().w(1.0).h(14.0).fill(palette::HAIRLINE))
        .child(sentinel_tick(1, "02", s.store.active_section == 1, gp))
        .child(el().w(1.0).h(14.0).fill(palette::HAIRLINE))
        .child(sentinel_tick(2, "03", s.store.active_section == 2, gp));

    el().w_full()
        .h_full()
        .child(scroll_body)
        .child(sentinel)
}

fn sentinel_tick(sec: u8, label: &'static str, active: bool, gp: GamePalette) -> El {
    row()
        .key(format!("sentinel-{label}"))
        .px(6.0)
        .py(3.0)
        .radius(4.0)
        .fill(if active {
            gp.accent_soft
        } else {
            rgba(0, 0, 0, 0)
        })
        .hover(palette::HOVER_WHITE)
        .on_press(move |s: &mut AppState| s.store_jump_section(sec))
        .child(
            text(label)
                .font(typo::STORE_STAGE_NUM)
                .color(if active {
                    palette::TEXT
                } else {
                    rgba(244, 246, 250, 72)
                }),
        )
}

/// Stage 01: Asymmetric Spotlight Feature (~476px tall so Stage 02 peeks cleanly at bottom of 780px viewport)
/// Right ~66% hero art with soft horizontal `.clip_fade(230.0)` + diagonal 108° scrim.
fn stage01_spotlight(s: &AppState, gp: GamePalette) -> El {
    let spots = s.store_visible_spotlights_refs();
    let Some(item) = spots.get(s.store.spotlight_idx).or_else(|| spots.first()).copied() else {
        return el().w_full().h(120.0);
    };

    let spot_count = spots.len().max(1);
    let owned = s.is_owned_appid(item.appid);
    let in_wl = s.store_in_watchlist(item.appid);

    // Full-bleed Spotlight hero visual + smooth diagonal Aurora-tinted gradient scrim (no vertical seam)
    let hero_right = el()
        .key("store-spot-hero-bg")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .pixels_fit(&s.active_banner, SurfaceFit::Fill);

    let diagonal_scrim = el()
        .key("store-spot-diag-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            108.0,
            [
                (0.0, gp.bg_deep.alpha(0.76)),
                (0.28, gp.bg_deep.alpha(0.54)),
                (0.54, rgba(8, 10, 14, 48)),
                (0.82, rgba(8, 10, 14, 18)),
                (1.0, rgba(8, 10, 14, 88)),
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

    // Pricing ledger (unboxed tabular baseline + angled SVG discount badge)
    let mut price_row = row().gap(12.0).center_y();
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
        price_row = price_row.child(angled_discount_badge(item.discount_pct));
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
                .fill(rgba(255, 255, 255, 16))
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
                    rgba(255, 255, 255, 10)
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
        .w(660.0)
        .gap(12.0)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(text("01").font(typo::STORE_STAGE_NUM).color(gp.primary))
                        .child(svg(&icons::SLASH, 12.0, gp.primary.alpha(0.65)))
                        .child(
                            text("SPOTLIGHT RELEASE")
                                .font(typo::STORE_STAGE_NUM)
                                .color(palette::TEXT_SECONDARY),
                        ),
                )
                .child(
                    row()
                        .gap(4.0)
                        .center_y()
                        .child(
                            row()
                                .key("spot-prev")
                                .padding(4.0)
                                .radius(4.0)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.store_cycle_spotlight(-1))
                                .child(svg(&icons::CHEVRON_LEFT, 12.0, palette::TEXT_SECONDARY)),
                        )
                        .child(
                            text(format!("{} / {}", s.store.spotlight_idx + 1, spot_count))
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        )
                        .child(
                            row()
                                .key("spot-next")
                                .padding(4.0)
                                .radius(4.0)
                                .hover(palette::HOVER_WHITE)
                                .on_press(|s: &mut AppState| s.store_cycle_spotlight(1))
                                .child(svg(&icons::CHEVRON_RIGHT, 12.0, palette::TEXT_SECONDARY)),
                        ),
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

    let scroll_cue = row()
        .w_full()
        .justify_center()
        .child(
            row()
                .key("spot-scroll-cue")
                .px(14.0)
                .py(5.0)
                .gap(10.0)
                .center_y()
                .radius(999.0)
                .fill(rgba(9, 11, 15, 155))
                .border(1.0, palette::HAIRLINE_SOFT)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.store_jump_section(1))
                .child(el().w(18.0).h(1.0).fill(palette::HAIRLINE))
                .child(
                    text("01 / 03  ·  WEEKLY DEALS ↓")
                        .font(typo::BADGE)
                        .color(rgba(244, 246, 250, 178)),
                )
                .child(el().w(18.0).h(1.0).fill(palette::HAIRLINE)),
        );

    el().key("store-stage-01")
        .w_full()
        .h(476.0)
        .child(hero_right)
        .child(diagonal_scrim)
        .child(
            col()
                .w_full()
                .h_full()
                .px(42.0)
                .pt(30.0)
                .pb(12.0)
                .justify_between()
                .child(left_identity)
                .child(scroll_cue),
        )
}

/// Stage 02: Weekly Deals Panorama (2 pages of 5 uncropped 2:3 plates centered on the exhibition floor).
/// Whisper ±0.6° micro-tilt springs smoothly to 0° on hover with constant row height (no layout jumps).
fn stage02_weekly_deals(s: &AppState, gp: GamePalette) -> El {
    let all_deals = s.store_visible_deals_refs();
    let slice = s.store_visible_deals_page_refs();
    let total_deals = all_deals.len();
    let per_page = crate::model::DEALS_PER_PAGE;
    let start_num = if total_deals == 0 {
        0
    } else {
        s.store.deals_page * per_page + 1
    };
    let end_num = (s.store.deals_page * per_page + slice.len()).min(total_deals);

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
        );

    let any_hovered = s.store.hovered_deal_slot.is_some();
    let mut plates_row = row().w_full().justify_center().gap(26.0);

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
            .w(216.0)
            .h(324.0)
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

        if item.discount_pct > 0 {
            art_plate = art_plate.child(
                el().pin(Some(10.0), Some(10.0), None, None)
                    .child(angled_discount_badge(item.discount_pct)),
            );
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
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .gap(6.0)
                    .child(
                        text(dev_or_rev)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_MUTED)
                            .truncate(),
                    )
                    .child(if let Some(db) = item.deck_badge() {
                        text(db.trim_start_matches("Deck: "))
                            .font(typo::BADGE)
                            .color(if item.deck_category == 3 {
                                palette::PLAYABLE_GREEN
                            } else {
                                palette::UPDATE_AMBER
                            })
                    } else {
                        el()
                    }),
            )
            .child(
                row()
                    .w_full()
                    .center_y()
                    .justify_between()
                    .pt(2.0)
                    .child(
                        row()
                            .gap(7.0)
                            .center_y()
                            .child(if let Some(orig) = item.display_original_price() {
                                text(orig).font(typo::MONO_SM).color(palette::TEXT_MUTED)
                            } else {
                                el()
                            })
                            .child(
                                text(item.display_price())
                                    .font(typo::STORE_PRICE_SM)
                                    .color(palette::TEXT),
                            ),
                    )
                    .child(
                        text("DOSSIER →")
                            .font(typo::BADGE)
                            .color(if is_hovered {
                                gp.primary
                            } else {
                                palette::TEXT_MUTED.alpha(0.55)
                            }),
                    ),
            );

        let plate_col = col()
            .key(format!("deal-plate-col-{slot}"))
            .w(216.0)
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
                .py(28.0)
                .gap(22.0)
                .child(header)
                .child(plates_row),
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
                .on_press(move |s: &mut AppState| {
                    s.store.pulse_feed = feed;
                    s.store.hovered_pulse_idx = None;
                })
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
            .child(
                row()
                    .w_full()
                    .h(45.0)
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
                    )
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
                    ),
            )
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
                .py(30.0)
                .gap(20.0)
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
    let mut items: Vec<StoreItem> = s
        .store
        .wishlist_items
        .iter()
        .filter(|i| !s.store.hide_owned || !s.is_owned_appid(i.appid))
        .cloned()
        .collect();
    match s.store.wishlist_sort {
        WishlistSort::Discount => {
            items.sort_by(|a, b| {
                b.discount_pct
                    .cmp(&a.discount_pct)
                    .then_with(|| a.final_cents.cmp(&b.final_cents))
            });
        }
        WishlistSort::Price => {
            items.sort_by(|a, b| a.final_cents.cmp(&b.final_cents));
        }
        WishlistSort::Title => {
            items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        }
    }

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
                .on_press(move |s: &mut AppState| s.store.wishlist_sort = srt)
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

    let mut body = col()
        .key("store-wishlist-view")
        .w_full()
        .h_full()
        .px(42.0)
        .py(24.0)
        .gap(14.0)
        .scroll(ScrollSpec { stick_bottom: false })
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

    let thumb_el = if let (Some(slots), Some(&slot)) = (
        s.store.thumb_slots.as_ref(),
        s.store.thumb_appids.get(&item.appid),
    ) {
        if slot < slots.len() {
            el().w(108.0)
                .h(50.0)
                .radius(5.0)
                .clip_rounded(5.0)
                .fill(rgba(16, 20, 28, 190))
                .border(1.0, palette::HAIRLINE_SOFT)
                .pixels_fit(&slots[slot], SurfaceFit::Fit)
        } else {
            el().w(108.0)
                .h(50.0)
                .radius(5.0)
                .fill(rgba(16, 20, 28, 150))
                .border(1.0, palette::HAIRLINE_SOFT)
        }
    } else {
        el().w(108.0)
            .h(50.0)
            .radius(5.0)
            .fill(rgba(16, 20, 28, 150))
            .border(1.0, palette::HAIRLINE_SOFT)
    };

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

/// The Archival Monograph (Game Dossier View) — mirrors Library Tier 2 layout for seamless OS continuity.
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
        .pixels_fit(&s.active_banner, SurfaceFit::Fill);
    let bg_scrim = el()
        .key("dossier-hero-scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .linear_gradient(
            104.0,
            [
                (0.0, gp.bg_deep.alpha(0.84)),
                (0.38, gp.bg_deep.alpha(0.68)),
                (0.68, rgba(9, 11, 15, 108)),
                (1.0, rgba(9, 11, 15, 168)),
            ],
        );

    let live_p = extra
        .and_then(|e| e.live_players)
        .filter(|&n| n > 0)
        .unwrap_or(item.peak_players);

    let mut telemetry_pills = row().gap(8.0).center_y();
    if live_p > 0 {
        telemetry_pills = telemetry_pills.child(
            row()
                .px(9.0)
                .py(4.0)
                .gap(5.0)
                .center_y()
                .radius(999.0)
                .fill(palette::PLAYABLE_GREEN_BG)
                .child(el().size(5.0, 5.0).radius(3.0).fill(palette::PLAYABLE_GREEN))
                .child(
                    text(format!("{} In-Game", format_players(live_p)))
                        .font(typo::MONO_SM)
                        .color(palette::PLAYABLE_GREEN),
                ),
        );
    }
    telemetry_pills = telemetry_pills.child(
        row()
            .px(8.0)
            .py(4.0)
            .radius(999.0)
            .fill(rgba(255, 255, 255, 14))
            .child(
                text(format!("AppID {}", item.appid))
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_SECONDARY),
            ),
    );
    if let Some(ref pdb) = extra.and_then(|e| e.protondb_tier.clone()) {
        telemetry_pills = telemetry_pills.child(
            row()
                .px(8.0)
                .py(4.0)
                .radius(999.0)
                .fill(palette::PLAYABLE_GREEN_BG)
                .child(
                    text(format!("ProtonDB: {pdb}"))
                        .font(typo::BADGE)
                        .color(palette::PLAYABLE_GREEN),
                ),
        );
    }
    let deck_badge = extra
        .and_then(|e| e.deck_compat.as_ref().and_then(|d| d.badge()))
        .or_else(|| item.deck_badge());
    if let Some(db) = deck_badge {
        telemetry_pills = telemetry_pills.child(
            row()
                .px(8.0)
                .py(4.0)
                .radius(999.0)
                .fill(gp.accent_soft)
                .child(text(db).font(typo::BADGE).color(gp.primary)),
        );
    }
    if let Some(ref rdx) = extra.and_then(|e| e.renodx_hdr.clone()) {
        telemetry_pills = telemetry_pills.child(
            row()
                .px(8.0)
                .py(4.0)
                .radius(999.0)
                .fill(palette::RARITY_EPIC_BG)
                .child(
                    text(rdx.clone())
                        .font(typo::BADGE)
                        .color(palette::RARITY_EPIC_VIOLET),
                ),
        );
    }

    let top_row = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .key("dossier-back-btn")
                .px(11.0)
                .py(6.0)
                .gap(7.0)
                .center_y()
                .radius(999.0)
                .fill(rgba(0, 0, 0, 96))
                .border(1.0, palette::HAIRLINE)
                .hover(palette::HOVER_WHITE)
                .on_press(|s: &mut AppState| s.store_back())
                .child(svg(&icons::ARROW_LEFT, 12.0, palette::TEXT))
                .child(text("Store  Esc").font(typo::MONO_SM).color(palette::TEXT)),
        )
        .child(telemetry_pills);

    let title_el = if s.active_logo_visible && s.store.active_backdrop_appid == item.appid {
        el().w(235.0)
            .h(86.0)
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
            .h(40.0)
            .px(20.0)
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
        row()
            .key("dossier-purchase-browser")
            .h(40.0)
            .px(20.0)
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
            .child(
                text(format!("PURCHASE IN BROWSER — {}", item.display_price()))
                    .font(typo::BUTTON)
                    .color(gp.accent_ink),
            )
            .child(svg(&icons::EXTERNAL, 13.0, gp.accent_ink))
    };

    let action_row = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(
            row()
                .gap(10.0)
                .center_y()
                .child(buy_btn)
                .child(if item.discount_pct > 0 {
                    angled_discount_badge(item.discount_pct)
                } else {
                    el()
                })
                .child(
                    row()
                        .key("dossier-watchlist")
                        .h(40.0)
                        .px(15.0)
                        .gap(6.0)
                        .center_y()
                        .radius(999.0)
                        .fill(if in_wl {
                            gp.accent_soft
                        } else {
                            rgba(255, 255, 255, 14)
                        })
                        .border(
                            1.0,
                            if in_wl {
                                gp.accent_border
                            } else {
                                palette::HAIRLINE
                            },
                        )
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
                            if in_wl { gp.primary } else { palette::TEXT },
                        ))
                        .child(
                            text(if in_wl { "WATCHLISTED" } else { "+ WATCHLIST" })
                                .font(typo::BUTTON)
                                .color(if in_wl { gp.primary } else { palette::TEXT }),
                        ),
                )
                .child(if !owned {
                    row()
                        .key("dossier-sync-owned")
                        .h(40.0)
                        .px(13.0)
                        .gap(6.0)
                        .center_y()
                        .radius(999.0)
                        .fill(rgba(255, 255, 255, 10))
                        .border(1.0, palette::HAIRLINE_SOFT)
                        .hover(palette::HOVER_WHITE)
                        .on_press(|s: &mut AppState| s.refresh_library())
                        .child(svg(&icons::REFRESH, 12.0, palette::TEXT_SECONDARY))
                        .child(
                            text("SYNC OWNED")
                                .font(typo::BADGE)
                                .color(palette::TEXT_SECONDARY),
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

    let mut focus_row = row().gap(8.0).center_y();
    for (tab, lbl) in [
        (DossierTab::Overview, "Full Dossier"),
        (DossierTab::System, "Specs & FPS First"),
        (DossierTab::Reviews, "Reviews First"),
    ] {
        let active = s.store.dossier_tab == tab;
        focus_row = focus_row.child(
            row()
                .key(format!("dossier-tab-{lbl}"))
                .px(10.0)
                .py(5.0)
                .radius(6.0)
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
                .on_press(move |s: &mut AppState| s.store.dossier_tab = tab)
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

    let overview_sec = dossier_overview_section(s, &item, extra, gp);
    let media_sec = dossier_media_section(s, &item, extra, gp);
    let perf_sec = dossier_perf_section(&item, extra, gp);
    let reviews_sec = dossier_reviews_section(&item, extra, gp);
    let specs_sec = dossier_specs_section(extra, gp);

    let mut stack = col().w(900.0).gap(22.0);
    stack = match s.store.dossier_tab {
        DossierTab::Overview => stack
            .child(overview_sec)
            .child(media_sec)
            .child(perf_sec)
            .child(reviews_sec)
            .child(specs_sec),
        DossierTab::System => stack
            .child(perf_sec)
            .child(specs_sec)
            .child(overview_sec)
            .child(media_sec)
            .child(reviews_sec),
        DossierTab::Reviews => stack
            .child(reviews_sec)
            .child(overview_sec)
            .child(media_sec)
            .child(perf_sec)
            .child(specs_sec),
    };

    el().key("store-dossier-root")
        .w_full()
        .h_full()
        .child(bg_hero)
        .child(bg_scrim)
        .child(
            col()
                .key("dossier-scroll")
                .w_full()
                .h_full()
                .px(32.0)
                .py(22.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .child(
                    col()
                        .w(900.0)
                        .gap(16.0)
                        .child(top_row)
                        .child(title_el)
                        .child(action_row)
                        .child(focus_row)
                        .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
                        .child(stack)
                        .child(el().w_full().h(28.0)),
                ),
        )
}

fn dossier_overview_section(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let desc = extra
        .map(|e| e.detailed_desc.as_str())
        .filter(|d| !d.is_empty())
        .unwrap_or(&item.short_desc);

    let pill = |label: &str, val: String, accent: rune::Color| -> El {
        row()
            .px(10.0)
            .py(6.0)
            .gap(7.0)
            .center_y()
            .radius(6.0)
            .fill(rgba(0, 0, 0, 86))
            .border(1.0, palette::HAIRLINE_SOFT)
            .child(text(label).font(typo::BADGE).color(palette::TEXT_MUTED))
            .child(text(val).font(typo::MONO_SM).color(accent))
    };

    let decision_row = row()
        .w_full()
        .gap(8.0)
        .scroll_x()
        .child(pill(
            "REVIEWS",
            if !item.review_label.is_empty() {
                format!("{} ({}%)", item.review_label, item.review_pct)
            } else {
                "Pending".into()
            },
            if item.review_pct >= 80 {
                palette::PLAYABLE_GREEN
            } else {
                palette::TEXT
            },
        ))
        .child(pill(
            "LINUX / PROTON",
            if item.linux_native {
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
                "Proton (Unrated)".into()
            },
            gp.primary,
        ))
        .child(pill(
            "HLTB",
            extra
                .and_then(|e| e.hltb_hours)
                .map(|h| format!("{h:.1} hrs"))
                .unwrap_or_else(|| "—".into()),
            palette::TEXT,
        ))
        .child(pill(
            "ANTI-CHEAT",
            extra
                .and_then(|e| e.anticheat_note.clone())
                .unwrap_or_else(|| "None / Unlisted".into()),
            if extra.is_some_and(|e| e.anticheat_broken) {
                palette::DANGER_RED
            } else if extra.is_some_and(|e| e.anticheat_supported) {
                palette::PLAYABLE_GREEN
            } else if extra.and_then(|e| e.anticheat_note.as_ref()).is_some() {
                palette::UPDATE_AMBER
            } else {
                palette::PLAYABLE_GREEN
            },
        ));

    let mut intel_chips = row().gap(8.0).center_y();
    let mut has_intel = false;
    let chip = |lbl: String, fg: rune::Color, bg: rune::Color, brd: rune::Color| -> El {
        row()
            .px(10.0)
            .py(5.0)
            .radius(6.0)
            .fill(bg)
            .border(1.0, brd)
            .child(text(lbl).font(typo::BADGE).color(fg))
    };

    if let Some(est) = extra.and_then(|e| e.rig_estimate.as_ref()) {
        if est.native_low.is_some() {
            has_intel = true;
            intel_chips = intel_chips.child(chip(
                est.headline.clone(),
                gp.primary,
                gp.accent_soft,
                gp.accent_border,
            ));
        }
    }
    if let Some(h) = extra.and_then(|e| e.hltb_hours).filter(|&h| h >= 1.0) {
        if item.final_cents > 0 {
            has_intel = true;
            let per_hr = (item.final_cents as f32 / 100.0) / h;
            let cur = if item.currency.is_empty() {
                "$"
            } else {
                item.currency.as_str()
            };
            intel_chips = intel_chips.child(chip(
                format!("{cur} {per_hr:.2} / HR"),
                palette::TEXT,
                rgba(255, 255, 255, 10),
                palette::HAIRLINE_SOFT,
            ));
        }
    }
    if let Some(low_usd) = extra.and_then(|e| e.historical_low_usd) {
        has_intel = true;
        let is_atl = item.final_cents > 0 && (item.final_cents as f32 / 100.0) <= low_usd * 1.12;
        intel_chips = intel_chips.child(chip(
            if is_atl {
                format!("ALL-TIME LOW (~${low_usd:.2})")
            } else {
                format!("HIST. LOW: ${low_usd:.2}")
            },
            if is_atl {
                palette::PLAYABLE_GREEN
            } else {
                palette::TEXT_SECONDARY
            },
            if is_atl {
                palette::PLAYABLE_GREEN_BG
            } else {
                rgba(255, 255, 255, 10)
            },
            if is_atl {
                palette::PLAYABLE_GREEN.alpha(0.45)
            } else {
                palette::HAIRLINE_SOFT
            },
        ));
    }
    if let Some(drm) = extra.and_then(|e| e.drm_notice.as_deref()) {
        has_intel = true;
        let base = drm.split('(').next().unwrap_or(drm).trim();
        let short: String = if base.chars().count() > 30 {
            format!("{}…", base.chars().take(29).collect::<String>().trim_end())
        } else {
            base.to_string()
        };
        intel_chips = intel_chips.child(chip(
            format!("DRM: {short}"),
            palette::DANGER_RED,
            rgba(235, 75, 90, 28),
            palette::DANGER_RED.alpha(0.55),
        ));
    }
    if let Some(acc) = extra.and_then(|e| e.third_party_account.as_deref()) {
        has_intel = true;
        let base = acc.split('(').next().unwrap_or(acc).trim();
        let short: String = if base.chars().count() > 30 {
            format!("{}…", base.chars().take(29).collect::<String>().trim_end())
        } else {
            base.to_string()
        };
        intel_chips = intel_chips.child(chip(
            format!("3RD-PARTY: {short}"),
            palette::UPDATE_AMBER,
            rgba(245, 185, 65, 24),
            palette::UPDATE_AMBER.alpha(0.50),
        ));
    }
    if let Some(e) = extra {
        if e.dlc_count > 0 {
            has_intel = true;
            intel_chips = intel_chips.child(chip(
                format!("{} DLC", e.dlc_count),
                palette::TEXT_MUTED,
                rgba(255, 255, 255, 8),
                palette::HAIRLINE_SOFT,
            ));
        }
    }

    let mut feat_chips = row().gap(6.0).center_y();
    let mut has_feats = false;
    if let Some(e) = extra {
        for g in e.genres.iter().take(3) {
            has_feats = true;
            feat_chips = feat_chips.child(chip(
                g.to_uppercase(),
                gp.primary,
                rgba(255, 255, 255, 8),
                palette::HAIRLINE_SOFT,
            ));
        }
        for c in &e.categories {
            let low = c.to_lowercase();
            let keep = low.contains("co-op")
                || low.contains("split")
                || low.contains("controller")
                || low.contains("cloud")
                || low.contains("workshop")
                || low.contains("family")
                || low.contains("single-player")
                || low.contains("pvp");
            if keep {
                has_feats = true;
                feat_chips = feat_chips.child(chip(
                    c.clone(),
                    palette::TEXT_SECONDARY,
                    rgba(0, 0, 0, 58),
                    palette::HAIRLINE_SOFT,
                ));
            }
        }
    }

    let mut ov_col = col()
        .w_full()
        .gap(12.0)
        .child(
            text(desc.to_string())
                .font(typo::STORE_QUOTE_LG)
                .color(rgba(232, 236, 244, 236))
                .wrap(),
        )
        .child(decision_row);
    if has_intel {
        ov_col = ov_col.child(el().w_full().scroll_x().scroll_edge_fade(18.0).child(intel_chips));
    }
    if has_feats {
        ov_col = ov_col.child(el().w_full().scroll_x().scroll_edge_fade(18.0).child(feat_chips));
    }
    ov_col
}

fn dossier_media_section(
    s: &AppState,
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let lightbox = s.store.active_media_idx.and_then(|idx| {
        let slots = s.store.media_slots.as_ref()?;
        let shot_count = extra.map(|e| e.screenshots.len().min(4)).unwrap_or(0);
        if idx >= shot_count {
            return None;
        }
        Some(
            col()
                .key("dossier-shot-lightbox")
                .w_full()
                .gap(8.0)
                .padding(12.0)
                .radius(10.0)
                .fill(rgba(0, 0, 0, 145))
                .border(1.0, gp.accent_border)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            text(format!("CAPTURE  {} / {}", idx + 1, shot_count))
                                .font(typo::BADGE)
                                .color(gp.primary),
                        )
                        .child(
                            row()
                                .gap(6.0)
                                .center_y()
                                .child(
                                    row()
                                        .key("lb-prev")
                                        .px(8.0)
                                        .py(4.0)
                                        .radius(5.0)
                                        .fill(rgba(255, 255, 255, 12))
                                        .hover(palette::HOVER_WHITE)
                                        .on_press(move |s: &mut AppState| {
                                            let prev = if idx == 0 {
                                                shot_count.saturating_sub(1)
                                            } else {
                                                idx - 1
                                            };
                                            s.store.active_media_idx = Some(prev);
                                        })
                                        .child(svg(&icons::CHEVRON_LEFT, 12.0, palette::TEXT)),
                                )
                                .child(
                                    row()
                                        .key("lb-next")
                                        .px(8.0)
                                        .py(4.0)
                                        .radius(5.0)
                                        .fill(rgba(255, 255, 255, 12))
                                        .hover(palette::HOVER_WHITE)
                                        .on_press(move |s: &mut AppState| {
                                            s.store.active_media_idx =
                                                Some((idx + 1) % shot_count.max(1));
                                        })
                                        .child(svg(&icons::CHEVRON_RIGHT, 12.0, palette::TEXT)),
                                )
                                .child(
                                    row()
                                        .key("lb-close")
                                        .px(8.0)
                                        .py(4.0)
                                        .radius(5.0)
                                        .fill(rgba(255, 255, 255, 12))
                                        .hover(palette::HOVER_WHITE)
                                        .on_press(|s: &mut AppState| {
                                            s.store.active_media_idx = None;
                                        })
                                        .child(svg(&icons::CLOSE, 12.0, palette::TEXT_SECONDARY)),
                                ),
                        ),
                )
                .child(
                    el().w_full()
                        .h(420.0)
                        .radius(8.0)
                        .clip_rounded(8.0)
                        .pixels_fit(&slots[idx], SurfaceFit::Fit),
                ),
        )
    });

    let mut media_slit = row().gap(12.0).center_y();
    let shot_count = extra.map(|e| e.screenshots.len().min(4)).unwrap_or(0);
    for slot in 0..shot_count {
        let loaded = s.store.media_loaded[slot];
        let is_selected = s.store.active_media_idx == Some(slot);
        let mut shot_el = el()
            .key(format!("dossier-shot-{slot}"))
            .w(214.0)
            .h(120.0)
            .radius(6.0)
            .clip_rounded(6.0)
            .fill(rgba(16, 20, 28, 210))
            .border(
                if is_selected { 2.0 } else { 1.0 },
                if is_selected {
                    gp.primary
                } else {
                    palette::HAIRLINE
                },
            )
            .opacity(if loaded { 1.0 } else { 0.65 })
            .hover(palette::HOVER_WHITE)
            .on_press(move |s: &mut AppState| {
                s.store.active_media_idx = if s.store.active_media_idx == Some(slot) {
                    None
                } else {
                    Some(slot)
                };
            });
        if let Some(ref slots) = s.store.media_slots {
            shot_el = shot_el.pixels_fit(&slots[slot], SurfaceFit::Fit);
        }
        media_slit = media_slit.child(shot_el);
    }

    let tr_url = extra
        .and_then(|e| e.trailer_url.clone())
        .unwrap_or_else(|| item.store_url());
    let t_name = item.name.clone();

    let mut out = col().w_full().gap(10.0);
    out = out.child(
        row()
            .w_full()
            .justify_between()
            .center_y()
            .child(
                row()
                    .gap(6.0)
                    .center_y()
                    .child(svg(&icons::SLASH, 11.0, gp.primary))
                    .child(
                        text("MEDIA CAPTURES · CLICK TO EXPAND")
                            .font(typo::STORE_STAGE_NUM)
                            .color(palette::TEXT_MUTED),
                    ),
            )
            .child(
                row()
                    .key("dossier-trailer-handoff")
                    .px(10.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(rgba(0, 0, 0, 96))
                    .border(1.0, gp.accent_border)
                    .hover(gp.accent_soft)
                    .on_press(move |s: &mut AppState| {
                        s.open_target(&tr_url, &format!("{t_name} trailer"));
                    })
                    .child(svg(&icons::PLAY, 11.0, gp.primary))
                    .child(
                        text("WATCH TRAILER ↗")
                            .font(typo::BADGE)
                            .color(gp.primary),
                    ),
            ),
    );
    if let Some(lb) = lightbox {
        out = out.child(lb);
    }
    out.child(
        el().key("dossier-media-slit-scroll")
            .w_full()
            .scroll_x()
            .scroll_edge_fade(20.0)
            .child(media_slit),
    )
}

fn dossier_perf_section(
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let mut out = col().w_full().gap(10.0);

    if let Some(est) = extra.and_then(|e| e.rig_estimate.as_ref()) {
        use crate::perf_est::FitStatus;
        let fit_color = |st: FitStatus| match st {
            FitStatus::Ok => palette::PLAYABLE_GREEN,
            FitStatus::Tight => palette::UPDATE_AMBER,
            FitStatus::Short => palette::DANGER_RED,
            FitStatus::Unknown => palette::TEXT_MUTED,
        };

        let mut mod_row = row().gap(8.0).center_y();
        if let Some(ref up) = est.upscaled_label {
            mod_row = mod_row.child(
                row()
                    .px(9.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(rgba(255, 255, 255, 10))
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .child(text(up.clone()).font(typo::MONO_SM).color(palette::TEXT)),
            );
        }
        if let Some(ref fg) = est.fg_label {
            mod_row = mod_row.child(
                row()
                    .px(9.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(gp.accent_soft)
                    .border(1.0, gp.accent_border)
                    .child(text(fg.clone()).font(typo::MONO_SM).color(gp.primary)),
            );
        }

        let fit_row = row()
            .gap(8.0)
            .center_y()
            .child(
                row()
                    .px(9.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(rgba(0, 0, 0, 72))
                    .border(1.0, fit_color(est.vram_status).alpha(0.45))
                    .child(
                        text(est.vram_note.clone())
                            .font(typo::BADGE)
                            .color(fit_color(est.vram_status)),
                    ),
            )
            .child(
                row()
                    .px(9.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(rgba(0, 0, 0, 72))
                    .border(1.0, fit_color(est.ram_status).alpha(0.45))
                    .child(
                        text(est.ram_note.clone())
                            .font(typo::BADGE)
                            .color(fit_color(est.ram_status)),
                    ),
            )
            .child(
                row()
                    .px(9.0)
                    .py(4.0)
                    .radius(5.0)
                    .fill(rgba(0, 0, 0, 72))
                    .border(1.0, fit_color(est.disk_status).alpha(0.45))
                    .child(
                        text(est.disk_note.clone())
                            .font(typo::BADGE)
                            .color(fit_color(est.disk_status)),
                    ),
            );

        let mut hist_strip = row().gap(3.0).items_end().h(38.0);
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
                let h_px = ((pct / max_pct) * 34.0).clamp(2.0, 34.0);
                let is_dom = (b as u32) * 5 == deck.dominant_fps;
                hist_strip = hist_strip.child(
                    el().w(8.0)
                        .h(h_px)
                        .radius(2.0)
                        .fill(if is_dom {
                            gp.primary
                        } else if pct >= 5.0 {
                            gp.primary.alpha(0.48)
                        } else {
                            rgba(255, 255, 255, 22)
                        }),
                );
            }
        }

        out = out.child(
            col()
                .key("dossier-perf-panel")
                .w_full()
                .padding(16.0)
                .gap(10.0)
                .radius(10.0)
                .fill(rgba(0, 0, 0, 90))
                .border(1.0, gp.accent_border)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .center_y()
                        .child(
                            row()
                                .gap(8.0)
                                .center_y()
                                .child(svg(&icons::SLASH, 12.0, gp.primary))
                                .child(
                                    text("PERFORMANCE ESTIMATE  ·  VALVE TELEMETRY → YOUR RIG")
                                        .font(typo::STORE_STAGE_NUM)
                                        .color(gp.primary),
                                ),
                        )
                        .child(
                            text(est.rig_summary.clone())
                                .font(typo::MONO_SM)
                                .color(palette::TEXT_MUTED),
                        ),
                )
                .child(
                    row()
                        .w_full()
                        .gap(18.0)
                        .center_y()
                        .justify_between()
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(5.0)
                                .child(
                                    text(est.headline.clone())
                                        .font(typo::STORE_PRICE)
                                        .color(palette::TEXT),
                                )
                                .child(
                                    text(est.note.clone())
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_SECONDARY)
                                        .wrap(),
                                )
                                .child(mod_row),
                        )
                        .child(
                            col()
                                .gap(5.0)
                                .items_end()
                                .child(
                                    text("VALVE LIVE DECK HISTOGRAM (0–95 FPS)")
                                        .font(typo::BADGE)
                                        .color(palette::TEXT_MUTED),
                                )
                                .child(hist_strip)
                                .child(
                                    text(est.deck_anchor_summary.clone())
                                        .font(typo::MONO_SM)
                                        .color(palette::TEXT_SECONDARY),
                                ),
                        ),
                )
                .child(el().w_full().h(1.0).fill(palette::HAIRLINE_SOFT))
                .child(fit_row),
        );
    }

    if let Some(dc) = extra.and_then(|e| e.deck_compat.as_ref()) {
        let shim_note = if let Some(reason) = dc.shim_block_reason() {
            format!("Requires Official Steam ({reason})")
        } else if dc.has_anticheat_issue {
            "0 MB Shim supported offline SP · Official Steam for online multiplayer".into()
        } else if item.linux_native {
            "Native Linux ELF + 0 MB Shim compatible".into()
        } else {
            "Proton + 0 MB Goldberg Shim compatible".into()
        };
        out = out.child(
            row()
                .w_full()
                .px(14.0)
                .py(10.0)
                .radius(8.0)
                .justify_between()
                .center_y()
                .fill(gp.accent_soft)
                .border(1.0, gp.accent_border)
                .child(
                    text("ESTIMATED LAUNCH COMPATIBILITY")
                        .font(typo::BADGE)
                        .color(gp.primary),
                )
                .child(text(shim_note).font(typo::MONO_SM).color(palette::TEXT)),
        );
    }
    out
}

fn dossier_reviews_section(
    item: &StoreItem,
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let url = format!("{}#app_reviews_hash", item.store_url());
    let mut header_row = row().w_full().gap(12.0).center_y().justify_between().child(
        row()
            .gap(16.0)
            .center_y()
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text("COMMUNITY CONSENSUS")
                            .font(typo::BADGE)
                            .color(palette::TEXT_MUTED),
                    )
                    .child(
                        text(if item.review_pct > 0 {
                            format!(
                                "{}% POSITIVE  ·  {} ({})",
                                item.review_pct,
                                if item.review_label.is_empty() {
                                    "Rated"
                                } else {
                                    &item.review_label
                                },
                                format_commas(item.review_count)
                            )
                        } else {
                            "NO STEAM SCORE YET".into()
                        })
                        .font(typo::MONO)
                        .color(if item.review_pct >= 80 {
                            palette::PLAYABLE_GREEN
                        } else {
                            gp.primary
                        }),
                    ),
            ),
    );
    if let Some(mc) = extra.and_then(|e| e.metacritic) {
        header_row = header_row.child(
            col()
                .gap(2.0)
                .child(
                    text("METACRITIC")
                        .font(typo::BADGE)
                        .color(palette::TEXT_MUTED),
                )
                .child(
                    text(format!("{mc} / 100"))
                        .font(typo::MONO)
                        .color(gp.primary),
                ),
        );
    }
    header_row = header_row.child(
        row()
            .key("dossier-open-reviews-web")
            .px(12.0)
            .py(7.0)
            .gap(7.0)
            .center_y()
            .radius(7.0)
            .fill(rgba(255, 255, 255, 12))
            .border(1.0, palette::HAIRLINE_SOFT)
            .hover(palette::HOVER_WHITE)
            .on_press(move |s: &mut AppState| s.open_target(&url, "Steam user reviews"))
            .child(
                text("READ REVIEWS ON STEAM")
                    .font(typo::BADGE)
                    .color(palette::TEXT),
            )
            .child(svg(&icons::EXTERNAL, 11.0, palette::TEXT)),
    );

    col()
        .w_full()
        .padding(14.0)
        .radius(9.0)
        .fill(rgba(0, 0, 0, 78))
        .border(1.0, palette::HAIRLINE_SOFT)
        .child(header_row)
}

/// Vertical Monospaced Technical Ledger (Linux, Minimum, Recommended stacked one above another).
fn dossier_specs_section(
    extra: Option<&crate::store::StoreDossierExtra>,
    gp: GamePalette,
) -> El {
    let min_specs = extra.map(|e| e.pc_min_specs.as_slice()).unwrap_or(&[]);
    let rec_specs = extra.map(|e| e.pc_rec_specs.as_slice()).unwrap_or(&[]);
    let lx_specs = extra.map(|e| e.linux_min_specs.as_slice()).unwrap_or(&[]);

    let render_ledger = |title: &str, rows: &[(String, String)]| -> El {
        let mut c = col()
            .w_full()
            .padding(14.0)
            .gap(4.0)
            .radius(9.0)
            .fill(rgba(0, 0, 0, 76))
            .border(1.0, palette::HAIRLINE_SOFT)
            .child(
                text(title)
                    .font(typo::STORE_STAGE_NUM)
                    .color(gp.primary),
            );
        if rows.is_empty() {
            c = c.child(
                text("No structured requirements published by developer.")
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_MUTED),
            );
        } else {
            for (k, v) in rows {
                c = c.child(
                    col()
                        .w_full()
                        .child(
                            row()
                                .w_full()
                                .py(4.0)
                                .gap(12.0)
                                .child(
                                    text(k.to_uppercase())
                                        .w(120.0)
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
        c
    };

    let mut out = col().w_full().gap(12.0);
    if !lx_specs.is_empty() {
        out = out.child(render_ledger("NATIVE LINUX SPECIFICATION", lx_specs));
    }
    out = out
        .child(render_ledger("MINIMUM SPECIFICATION", min_specs))
        .child(render_ledger("RECOMMENDED SPECIFICATION", rec_specs));
    out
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
