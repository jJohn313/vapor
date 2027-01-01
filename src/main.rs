// SPDX-License-Identifier: GPL-3.0-or-later
mod art;
mod icons;
mod launch_classifier;
mod launch_opts;
mod mod_manager;
mod model;
mod patch_chainer;
mod perf_est;
mod steam;
mod store;
mod theme;
mod ui;
mod video;

use model::{AppMode, AppState, DetailTab, ViewTier};
use rune::{AppSpec, Key, KeyEvent, Tx, Waker};
use std::time::Duration;

fn setup_background_api(s: &mut AppState, waker: Waker) {
    if let Ok(mut guard) = s.worker_waker.lock() {
        *guard = Some(waker.clone());
    }
    s.waker = Some(waker);
    s.request_live_telemetry_for_selected();
}

fn on_poll(s: &mut AppState, t: f64, tx: &mut Tx) -> bool {
    let mut changed = s.tick(t);

    if let Some(y) = s.store.pending_scroll_y.take() {
        tx.scroll_to_y("store-landing-scroll", y);
        changed = true;
    }
    if s.mod_bisector_search.text != s.last_bisector_search_text {
        s.last_bisector_search_text = s.mod_bisector_search.text.clone();
        s.pending_bisector_scroll_reset = true;
    }
    if s.mod_search.text != s.last_mod_search_text {
        s.last_mod_search_text = s.mod_search.text.clone();
        s.reset_mod_list_scroll();
    }
    if s.pending_bisector_scroll_reset {
        s.pending_bisector_scroll_reset = false;
        tx.scroll_to_y("bisector-mod-scroll", 0.0);
        changed = true;
    }
    if s.pending_mod_list_scroll_reset {
        s.pending_mod_list_scroll_reset = false;
        tx.scroll_to_y("workshop-list-scroll", 0.0);
        changed = true;
    }

    // Compute exact remaining time until the next 60 FPS Aurora frame so mouse/hover events
    // never push or jitter the animation cadence on high-refresh monitors.
    let next_aurora = s.last_aurora_t + 0.0166;
    let wait_ms = ((next_aurora - t) * 1000.0).ceil().clamp(2.0, 16.0) as u64;
    tx.wake_after(Duration::from_millis(wait_ms));
    changed
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.focused().is_some() && !matches!(ev.key, Key::Escape) {
        return false;
    }

    if s.app_mode == AppMode::Store {
        match &ev.key {
            Key::Escape => {
                if s.store.search_open {
                    s.store.search_open = false;
                    if s.store.view == store::StoreView::Search {
                        s.store_go_home();
                    }
                } else if s.store.view == store::StoreView::Dossier && s.store.video_fullscreen {
                    s.store.video_fullscreen = false;
                } else if s.store.view == store::StoreView::Dossier
                    && s.store.active_media_idx.is_some()
                {
                    s.store_close_full_media();
                } else {
                    s.store_back();
                }
                return true;
            }
            Key::Text(ch) if ch == "/" => {
                s.store.search_open = true;
                s.store.search_input.focused = true;
                return true;
            }
            Key::Text(ch)
                if ch == " "
                    && s.store.view == store::StoreView::Dossier
                    && s.store.video_player.is_some() =>
            {
                s.store_toggle_trailer_pause();
                return true;
            }
            Key::Text(ch)
                if (ch == "m" || ch == "M")
                    && s.store.view == store::StoreView::Dossier
                    && s.store.video_player.is_some() =>
            {
                s.store_toggle_trailer_mute();
                return true;
            }
            Key::Left if s.store.view == store::StoreView::Landing => {
                s.store_cycle_spotlight(-1);
                return true;
            }
            Key::Right if s.store.view == store::StoreView::Landing => {
                s.store_cycle_spotlight(1);
                return true;
            }
            Key::Left if s.store.view == store::StoreView::Dossier && s.store.video_fullscreen => {
                s.store_seek_trailer(-5.0);
                return true;
            }
            Key::Right if s.store.view == store::StoreView::Dossier && s.store.video_fullscreen => {
                s.store_seek_trailer(5.0);
                return true;
            }
            Key::Left
                if s.store.view == store::StoreView::Dossier
                    && s.store.active_media_idx.is_some() =>
            {
                s.store_step_full_media(-1);
                return true;
            }
            Key::Right
                if s.store.view == store::StoreView::Dossier
                    && s.store.active_media_idx.is_some() =>
            {
                s.store_step_full_media(1);
                return true;
            }
            _ => return false,
        }
    }

    match ev.key {
        Key::Escape => {
            if s.crash_autopsy.is_some() {
                s.crash_autopsy = None;
            } else if s.storage_hygiene_open {
                s.storage_hygiene_open = false;
            } else if s.launch_wizard.is_some() {
                s.launch_wizard = None;
            } else if s.install_prompt.is_some() {
                s.install_prompt = None;
            } else if s.cloud_diff_prompt.is_some() {
                s.cloud_diff_prompt = None;
            } else if s.uninstall_prompt.is_some() {
                s.uninstall_prompt = None;
            } else if s.mod_bisector_open {
                s.close_mod_bisector();
            } else if s.mod_archive_modal.is_some() {
                s.cancel_mod_archive_modal();
            } else if s.add_game_modal_open {
                s.add_game_modal_open = false;
            } else if s.account_modal_open {
                s.account_modal_open = false;
            } else if s.mod_page_open {
                s.mod_page_open = false;
            } else if s.editing_launch_opts {
                s.editing_launch_opts = false;
            } else if s.editing_mods_dir {
                s.editing_mods_dir = false;
            } else if s.proton_picker_open {
                s.proton_picker_open = false;
            } else if s.exe_picker_open {
                s.exe_picker_open = false;
            } else if s.tier == ViewTier::Tier2 {
                s.back_to_tier1();
            } else {
                return false;
            }
        }
        Key::Enter if s.tier == ViewTier::Tier1 => {
            s.open_tier2(s.selected_idx);
        }
        Key::Down if s.tier == ViewTier::Tier1 => {
            let list = s.filtered_indices();
            if let Some(pos) = list.iter().position(|&i| i == s.selected_idx) {
                let next = list[(pos + 1) % list.len()];
                s.select_game(next);
            } else if let Some(&first) = list.first() {
                s.select_game(first);
            }
        }
        Key::Up if s.tier == ViewTier::Tier1 => {
            let list = s.filtered_indices();
            if let Some(pos) = list.iter().position(|&i| i == s.selected_idx) {
                let prev = list[(pos + list.len() - 1) % list.len()];
                s.select_game(prev);
            } else if let Some(&first) = list.first() {
                s.select_game(first);
            }
        }
        _ => return false,
    }
    true
}

fn configure_lean_allocator() {
    #[cfg(target_os = "linux")]
    unsafe {
        unsafe extern "C" {
            fn mallopt(param: i32, value: i32) -> i32;
        }
        const M_TRIM_THRESHOLD: i32 = -1;
        const M_MMAP_THRESHOLD: i32 = -3;
        const M_ARENA_MAX: i32 = -8;
        // Force allocations >= 128 KB (decoded images, HTTP JSON payloads) onto mmap so they return
        // straight to Linux on drop(), and cap glibc arenas to prevent 64 MB per-thread retention.
        let _ = mallopt(M_MMAP_THRESHOLD, 128 * 1024);
        let _ = mallopt(M_TRIM_THRESHOLD, 128 * 1024);
        let _ = mallopt(M_ARENA_MAX, 2);
    }
}

fn main() {
    configure_lean_allocator();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("-h" | "--help") => {
            println!(
                "Vapor {} — Lightweight native Rust client for Steam\n\n\
                 Usage: vapor [OPTIONS]\n\n\
                 Options:\n  \
                   --scene <NAME>   Render a verification scene\n  \
                   --snap <PATH>    Save headless PNG snapshot (requires --scene)\n  \
                   -V, --version    Print version information\n  \
                   -h, --help       Print this help message",
                env!("CARGO_PKG_VERSION")
            );
            return;
        }
        Some("-V" | "--version") => {
            println!("vapor {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        Some("--video-worker") => {
            let url = args.get(2).cloned().unwrap_or_default();
            let start_muted = args.get(3).map(String::as_str) == Some("1");
            video::run_video_worker_process(&url, start_muted);
            return;
        }
        _ => {}
    }
    let scenes: &[(&str, fn(&mut AppState))] = &[
        ("tier1", |_| {}),
        ("tier1-showcase", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 524220)
                .or_else(|| s.games.iter().position(|g| g.appid == 814380))
                .unwrap_or(0);
            s.select_game(idx);
            let appid = s.games[idx].appid;
            let title = s.games[idx].title.clone();
            let sid = s.active_account().map(|a| a.steamid64);
            let meta = steam::fetch_live_steam_telemetry(appid, &title, sid, true, &[]);
            if let Some(p) = meta.live_players {
                s.games[idx].live_players = p;
            }
            if let Some(h) = meta.hltb_hours {
                s.games[idx].hltb_hours = Some(h);
            }
            s.load_active_art(idx);
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                1.4,
            );
        }),
        ("tier1-ultrawide", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 1643320)
                .or_else(|| s.games.iter().position(|g| g.appid == 1091500))
                .unwrap_or(0);
            s.select_game(idx);
            let appid = s.games[idx].appid;
            let title = s.games[idx].title.clone();
            let sid = s.active_account().map(|a| a.steamid64);
            let meta = steam::fetch_live_steam_telemetry(appid, &title, sid, true, &[]);
            if let Some(p) = meta.live_players {
                s.games[idx].live_players = p;
            }
            if let Some(h) = meta.hltb_hours {
                s.games[idx].hltb_hours = Some(h);
            }
            s.load_active_art(idx);
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                1.4,
            );
        }),
        ("downloading", |s| {
            let upd_indices: Vec<usize> = s
                .games
                .iter()
                .enumerate()
                .filter(|(_, g)| !matches!(g.install_state, model::InstallState::Playable))
                .map(|(i, _)| i)
                .take(3)
                .collect();
            for &idx in &upd_indices {
                let g = &s.games[idx];
                s.download_queue.push_back(model::DownloadJob {
                    appid: g.appid,
                    title: g.title.clone(),
                    downloaded_mb: 822.0,
                    total_mb: 1777.0,
                    speed_mb_s: 82.0,
                    disc_mb_s: 0.0,
                    pct_override: None,
                    eta_override_secs: None,
                    phase: "Downloading".into(),
                    is_install: matches!(g.install_state, model::InstallState::Uninstalled { .. }),
                    is_verify: false,
                    is_move: false,
                    verify_saw_active: false,
                    verify_idle_polls: 0,
                    target_library: None,
                    owner_account: None,
                    is_alt_account: false,
                    dispatched: true,
                    dispatched_gen: 0,
                    prev_bytes: 0,
                    prev_poll_t: 0.0,
                    saw_active_bytes: true,
                    probe_in_flight: false,
                    user_requested: true,
                });
            }
            if let Some(&first) = upd_indices.first() {
                s.select_game(first);
                s.load_active_art(first);
                s.aurora_colors = s.games[first].palette.aurora_rgb;
                let gp = s.games[first].palette;
                art::update_aurora_surface(
                    &s.aurora_colors,
                    [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                    1.2,
                );
            }
        }),
        ("tier2-overview", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 814380)
                .unwrap_or(0);
            s.ensure_game_hydrated_sync(idx);
            s.open_tier2(idx);
            s.detail_tab = DetailTab::Overview;
            // Synchronously hydrate live telemetry (SteamGridDB + HLTB + real achievement icons) for verification
            let appid = s.games[idx].appid;
            let title = s.games[idx].title.clone();
            let sid = s.active_account().map(|a| a.steamid64);
            let meta = steam::fetch_live_steam_telemetry(appid, &title, sid, true, &[]);
            if let Some(p) = meta.live_players {
                s.games[idx].live_players = p;
            }
            if let Some(h) = meta.hltb_hours {
                s.games[idx].hltb_hours = Some(h);
            }
            for a in &mut s.games[idx].achievements {
                if let Some(icon) = art::load_cached_achievement_icon(appid, &a.internal_name, a.unlocked) {
                    a.emblem = Some(icon);
                }
            }
            s.load_active_art(idx);
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                1.4,
            );
        }),
        ("add-game-modal", |s| {
            s.open_add_game_modal();
        }),
        ("accounts-modal", |s| {
            s.account_modal_open = true;
        }),
        ("tier2-workshop", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 221100)
                .unwrap_or(0);
            s.ensure_game_hydrated_sync(idx);
            let idx = if s.games.get(idx).is_some_and(|g| g.appid == 221100) {
                idx
            } else {
                s.games
                    .iter()
                    .position(|g| g.workshop_supported && !g.mods.is_empty())
                    .unwrap_or(0)
            };
            s.ensure_game_hydrated_sync(idx);
            s.open_tier2(idx);
            s.load_active_art(idx);
            s.detail_tab = DetailTab::Workshop;
            // Synchronously hydrate Workshop item titles for snapshot verification
            let appid = s.games[idx].appid;
            let ids: Vec<u64> = s.games[idx].mods.iter().map(|m| m.id).collect();
            if !ids.is_empty() {
                let items = steam::fetch_workshop_item_details(appid, &ids);
                for wm in &items {
                    if let Some(m) = s.games[idx].mods.iter_mut().find(|m| m.id == wm.id) {
                        if !wm.title.is_empty() {
                            m.title = wm.title.clone();
                        }
                        if !wm.author.is_empty() {
                            m.author = wm.author.clone();
                        }
                        if !wm.category.is_empty() {
                            m.category = wm.category.clone();
                        }
                        if !wm.description.is_empty() {
                            m.summary = wm.description.clone();
                        }
                        if wm.file_size_bytes > 0 {
                            m.size_mb = ((wm.file_size_bytes / (1024 * 1024)) as u32).max(1);
                        }
                        m.subscribers = wm.subscriptions;
                        m.favorited = wm.favorited;
                        m.views = wm.views;
                        m.updated_label = steam::format_relative_timestamp(wm.time_updated);
                        if wm.subscriptions > 0 {
                            m.rating = format!("{} subs", model::format_players(wm.subscriptions));
                        }
                    }
                }
                s.games[idx]
                    .mods
                    .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
                s.selected_mod_id = s.games[idx].mods.first().map(|m| m.id);
            }
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                2.1,
            );
        }),
        ("tier2-local-mods", |s| {
            s.ensure_game_hydrated_sync(0);
            s.open_tier2(0); // Sekiro: non-Workshop -> Universal Local / Nexus Mod Folder
            s.detail_tab = DetailTab::Workshop;
        }),
        ("tier2-cyberpunk-mods", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 1091500)
                .unwrap_or(0);
            s.ensure_game_hydrated_sync(idx);
            s.open_tier2(idx);
            s.detail_tab = DetailTab::Workshop;
            s.load_active_art(idx);
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                2.1,
            );
        }),
        ("tier2-mod-bisector", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 1091500)
                .unwrap_or(0);
            s.ensure_game_hydrated_sync(idx);
            s.open_tier2(idx);
            s.detail_tab = DetailTab::Workshop;
            s.load_active_art(idx);
            s.aurora_colors = s.games[idx].palette.aurora_rgb;
            let gp = s.games[idx].palette;
            art::update_aurora_surface(
                &s.aurora_colors,
                [gp.bg_deep.r * 255.0, gp.bg_deep.g * 255.0, gp.bg_deep.b * 255.0],
                2.1,
            );
            s.open_mod_bisector();
            s.bisect_pin_all_suggested();
        }),
        ("tier2-mod-page", |s| {
            s.ensure_game_hydrated_sync(0);
            s.open_tier2(0);
            s.detail_tab = DetailTab::Workshop;
            s.mod_page_open = true;
        }),
        ("tier2-uninstall-guard", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 814380)
                .unwrap_or(0);
            s.ensure_game_hydrated_sync(idx);
            s.open_tier2(idx);
            s.uninstall_game(idx);
        }),
        ("tier2-achievements", |s| {
            s.ensure_game_hydrated_sync(0);
            s.open_tier2(0);
            s.load_active_art(0);
            s.ensure_active_achievement_emblems(0);
            s.detail_tab = DetailTab::Achievements;
        }),
        ("account-login", |s| {
            s.account_modal_open = true;
        }),
        ("install-picker", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| matches!(g.install_state, model::InstallState::Uninstalled { .. }))
                .unwrap_or(0);
            s.select_game(idx);
            s.load_active_art(idx);
            s.open_install_picker(idx);
        }),
        ("launch-wizard", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 814380 || g.appid == 892970)
                .unwrap_or(0);
            s.open_tier2(idx);
            s.load_active_art(idx);
            s.open_launch_wizard();
            let dir = std::path::PathBuf::from(&s.games[idx].game_path);
            let is_native = s.games[idx].is_native_linux && s.games[idx].runtime == "Native Linux";
            let intel = launch_opts::fetch_dynamic_launch_intel(
                s.games[idx].appid,
                &s.games[idx].title,
                if dir.is_dir() { Some(dir.as_path()) } else { None },
                &s.sys_launch_profile,
                is_native,
            );
            s.hydrate_launch_wizard_sync(intel);
        }),
        ("launch-wizard-choice", |s| {
            let idx = s
                .games
                .iter()
                .position(|g| g.appid == 814380)
                .unwrap_or(0);
            s.open_tier2(idx);
            s.load_active_art(idx);
            s.open_launch_wizard();
            let wiki = "|engine = Unreal Engine 5\n|hdr = true\n|direct3d versions = 11, 12\n|vulkan versions = 1.3\n|upscaling = DLSS\n===Skip intro videos===\n* {{code|-novid}} skips startup logos.\n";
            let (mut sugs, caps) =
                launch_opts::parse_pcgw_wikitext_full(wiki, &s.sys_launch_profile, false);
            // Add Unreal engine DX11/DX12/Vulkan choice options via synthetic intel
            let fake_intel = launch_opts::GameLaunchIntel {
                suggestions: {
                    let mut all = launch_opts::parse_umu_protonfixes_py(
                        "# Fix Unreal DX12 VRAM spikes\nutil.set_dxvk_option('dxgi.maxFrameRate', '120')\n",
                    );
                    all.append(&mut sugs);
                    for tok in ["-dx11", "-dx12", "-vulkan"] {
                        let parsed = launch_opts::parse_launch_tokens(tok);
                        if let Some(t) = parsed.into_iter().next() {
                            all.push(launch_opts::LaunchSuggestion {
                                id: t.id,
                                label: format!("Force {} ({})", tok.trim_start_matches('-').to_uppercase(), tok),
                                kind: t.kind,
                                default_token: t.raw_token,
                                description: t.description,
                                when_to_use: t.when_to_use,
                                tradeoff: t.tradeoff,
                                source: "Detected Unreal + PCGW".into(),
                                category: launch_opts::SuggestionCategory::Tweak,
                                exclusive_group: t.exclusive_group,
                                goal_affinities: if tok == "-dx12" {
                                    vec![launch_opts::GuideGoal::VisualQuality]
                                } else {
                                    vec![launch_opts::GuideGoal::FpsLatency, launch_opts::GuideGoal::LowPower]
                                },
                                customizable: false,
                            });
                        }
                    }
                    all
                },
                protondb_tier: Some("Gold".into()),
                deck_compat: Some(launch_opts::DeckCompatReport {
                    category: 3,
                    requires_launcher: false,
                    requires_online: false,
                    has_anticheat_issue: false,
                    needs_manual_gfx: false,
                    small_text: false,
                    recommended_runtime: None,
                }),
                renodx_hdr: Some("RenoDX HDR".into()),
                detected_engine: caps.engine,
                detected_middleware: vec!["DLSS".into()],
                detected_mod_loaders: vec![],
                advisories: vec![
                    "RenoDX HDR: community ReShade add-on upgrades HDR tone-mapping (disable AutoHDR/RTX HDR).".into(),
                ],
                native_hdr_confirmed: true,
                recommended_proton: None,
                classification: None,
            };
            if let Some(wiz) = &mut s.launch_wizard {
                // Prevent async Sekiro fetch from clobbering this synthetic Unreal Choice snapshot
                wiz.appid = 0;
            }
            s.hydrate_launch_wizard_sync(fake_intel);
            s.wizard_set_goal(launch_opts::GuideGoal::VisualQuality);
            if let Some(wiz) = &mut s.launch_wizard {
                if let Some(pos) = wiz
                    .steps
                    .iter()
                    .position(|st| matches!(st, launch_opts::WizardStep::Choice { .. }))
                {
                    wiz.step_idx = pos;
                }
            }
            s.wizard_select_choice(Some(0));
        }),
        ("store-landing", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            s.hydrate_store_frontpage_sync(fp);
            s.hydrate_store_art_sync();
        }),
        ("store-hide-owned", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            s.hydrate_store_frontpage_sync(fp);
            s.store_toggle_hide_owned();
            s.hydrate_store_art_sync();
        }),
        ("store-deals", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            s.hydrate_store_frontpage_sync(fp);
            s.store.hovered_deal_slot = Some(1);
            s.hydrate_store_art_sync();
            s.store_jump_section(1);
        }),
        ("store-pulse", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            s.hydrate_store_frontpage_sync(fp);
            s.store.hovered_pulse_idx = Some(0);
            s.hydrate_store_art_sync();
            s.store_jump_section(2);
        }),
        ("store-dossier", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            let cc = fp.country_code.clone();
            let chosen = fp
                .spotlights
                .first()
                .or_else(|| fp.weekly_deals.first())
                .cloned();
            s.hydrate_store_frontpage_sync(fp);
            if let Some(item) = chosen {
                let extra = store::fetch_store_dossier(item.appid, &item.name, &cc);
                s.store.view = store::StoreView::Dossier;
                s.store.dossier_item = Some(item);
                s.store.dossier_extra = Some(extra);
                s.store.dossier_loading = false;
                s.hydrate_store_art_sync();
            }
        }),
        ("store-dossier-lightbox", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            let cc = fp.country_code.clone();
            let chosen = fp
                .spotlights
                .first()
                .or_else(|| fp.weekly_deals.first())
                .cloned();
            s.hydrate_store_frontpage_sync(fp);
            if let Some(item) = chosen {
                let extra = store::fetch_store_dossier(item.appid, &item.name, &cc);
                s.store.view = store::StoreView::Dossier;
                s.store.dossier_item = Some(item);
                s.store.dossier_extra = Some(extra);
                s.store.dossier_loading = false;
                s.store.active_media_idx = Some(0);
                s.hydrate_store_art_sync();
            }
        }),
        ("store-dossier-system", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            let cc = fp.country_code.clone();
            let chosen = fp
                .spotlights
                .first()
                .or_else(|| fp.weekly_deals.first())
                .cloned();
            s.hydrate_store_frontpage_sync(fp);
            if let Some(item) = chosen {
                let extra = store::fetch_store_dossier(item.appid, &item.name, &cc);
                s.store.view = store::StoreView::Dossier;
                s.store.dossier_tab = store::DossierTab::System;
                s.store.dossier_item = Some(item);
                s.store.dossier_extra = Some(extra);
                s.store.dossier_loading = false;
                s.hydrate_store_art_sync();
            }
        }),
        ("store-dossier-lightbox", |s| {
            s.app_mode = AppMode::Store;
            let fp = store::fetch_store_frontpage();
            let cc = fp.country_code.clone();
            let chosen = fp
                .spotlights
                .first()
                .or_else(|| fp.weekly_deals.first())
                .cloned();
            s.hydrate_store_frontpage_sync(fp);
            if let Some(item) = chosen {
                let extra = store::fetch_store_dossier(item.appid, &item.name, &cc);
                s.store.view = store::StoreView::Dossier;
                s.store.dossier_item = Some(item);
                s.store.dossier_extra = Some(extra);
                s.store.dossier_loading = false;
                s.store.active_media_idx = Some(0);
                s.hydrate_store_art_sync();
            }
        }),
    ];

    rune::set_app_id("vapor");
    rune::run(AppSpec::<AppState> {
        min_size: Some((960.0, 620.0)),
        scenes,
        setup: Some(setup_background_api),
        poll: Some(on_poll),
        on_key: Some(on_key),
        ..AppSpec::new("Vapor", (1260.0, 780.0), AppState::new, ui::root_view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn universal_local_mod_staging_moves_to_and_from_disabled() {
        let tmp = std::env::temp_dir().join(format!("steam_rust_mod_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("NexusFPSUnlock")).unwrap();

        let scanned = steam::scan_local_mods(&tmp);
        assert_eq!(scanned.len(), 1);
        assert!(scanned[0].enabled);

        assert!(steam::toggle_local_mod_on_disk(&tmp, &scanned[0]).is_ok());
        assert!(tmp.join(".disabled/NexusFPSUnlock").is_dir());
        let scanned_off = steam::scan_local_mods(&tmp);
        assert_eq!(scanned_off.len(), 1);
        assert!(!scanned_off[0].enabled);

        assert!(steam::toggle_local_mod_on_disk(&tmp, &scanned_off[0]).is_ok());
        assert!(tmp.join("NexusFPSUnlock").is_dir());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mod_manager_4layer_resolver_and_thunderstore_parser() {
        // 1. Curated multi-root profile: Cyberpunk 2077 (1091500)
        let tmp = std::env::temp_dir().join(format!("steam_rust_mm_resolve_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let cp = mod_manager::resolve_game_mod_layout(1091500, &tmp, None, &[]);
        assert_eq!(cp.engine_hint.as_deref(), Some("REDengine 4"));
        assert!(cp.roots.iter().any(|r| r.key == "archives" && r.rel_path == "archive/pc/mod"));
        assert!(cp.roots.iter().any(|r| r.key == "scripts" && r.rel_path == "r6/scripts"));
        assert!(cp.roots.iter().any(|r| r.key == "cet"));

        // 2. Engine auto-detection: generic unlisted Unreal Engine 5 game
        let ue_dir = tmp.join("UE5Game");
        fs::create_dir_all(ue_dir.join("MyGame/Content/Paks")).unwrap();
        fs::create_dir_all(ue_dir.join("MyGame/Binaries/Win64/Mods")).unwrap();
        let ue = mod_manager::resolve_game_mod_layout(9_999_991, &ue_dir, None, &[]);
        assert_eq!(ue.engine_hint.as_deref(), Some("Unreal Engine"));
        assert!(ue.roots.iter().any(|r| r.key == "paks" && r.rel_path == "MyGame/Content/Paks/~mods"));
        assert!(ue.roots.iter().any(|r| r.key == "ue4ss" && r.rel_path == "MyGame/Binaries/Win64/Mods"));

        // 3. Engine auto-detection: Unity + BepInEx
        let unity_dir = tmp.join("UnityGame");
        fs::create_dir_all(unity_dir.join("BepInEx/plugins")).unwrap();
        let un = mod_manager::resolve_game_mod_layout(9_999_992, &unity_dir, None, &[]);
        assert_eq!(un.engine_hint.as_deref(), Some("Unity / BepInEx"));
        assert!(un.roots.iter().any(|r| r.rel_path == "BepInEx/plugins"));

        // 4. Thunderstore ecosystem-schema JSON parser
        let sample = r#"{"games":{"lethal-company":{"distributions":[{"platform":"steam","identifier":"1966720"}],"r2modman":[{"packageLoader":"bepinex"}]}}}"#;
        let parsed = mod_manager::parse_thunderstore_steam_loaders(sample);
        assert_eq!(parsed.get(&1966720).map(String::as_str), Some("bepinex"));

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn mod_manager_multiroot_archive_sniff_stage_deploy_toggle_and_dedup() {
        let appid = 9_876_543u32;
        let tmp = std::env::temp_dir().join(format!("steam_rust_mm_stage_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let staging_dir = mod_manager::mod_staging_root(appid);
        let _ = fs::remove_dir_all(&staging_dir);

        let game_dir = tmp.join("Cyberpunk2077");
        fs::create_dir_all(game_dir.join("archive/pc/mod")).unwrap();
        fs::create_dir_all(game_dir.join("r6/tweaks")).unwrap();
        // Add one loose mod alongside staged mods to verify deduplication doesn't hide loose mods
        fs::write(game_dir.join("archive/pc/mod/loose_coat.archive"), b"loose").unwrap();

        // Create a Nexus-style multi-folder zip with a wrapper folder
        let src_dir = tmp.join("zip_src/CoolOverhaul-v1");
        fs::create_dir_all(src_dir.join("archive/pc/mod")).unwrap();
        fs::create_dir_all(src_dir.join("r6/tweaks")).unwrap();
        fs::write(src_dir.join("archive/pc/mod/cool.archive"), b"arch-bytes").unwrap();
        fs::write(src_dir.join("r6/tweaks/cool.yaml"), b"tweak: true\n").unwrap();
        let archive = tmp.join("CoolOverhaul.zip");
        let st = std::process::Command::new("bsdtar")
            .args(["-a", "-cf"])
            .arg(&archive)
            .arg("-C")
            .arg(tmp.join("zip_src"))
            .arg("CoolOverhaul-v1")
            .status()
            .expect("bsdtar available");
        assert!(st.success());

        // Resolve Cyberpunk layout & install archive
        let layout = mod_manager::resolve_game_mod_layout(1091500, &game_dir, None, &[]);
        let outcome = mod_manager::install_mod_archive(appid, &game_dir, &layout, &archive, None)
            .expect("install_mod_archive succeeds");
        assert_eq!(outcome.file_count, 2);
        assert!(game_dir.join("archive/pc/mod/cool.archive").is_file());
        assert!(game_dir.join("r6/tweaks/cool.yaml").is_file());

        // Scan must show 1 staged package + 1 loose mod (never double-counting the 2 deployed files!)
        let scanned = mod_manager::scan_game_local_mods(appid, &game_dir, &layout);
        assert_eq!(scanned.len(), 2);
        let staged = scanned.iter().find(|m| m.staged_id.is_some()).expect("staged entry");
        assert!(staged.enabled);
        assert!(staged.root_label.contains("Multi (2 dirs)"));

        // Disable staged mod -> removes BOTH deployed files from game tree, keeps loose mod intact!
        assert_eq!(
            mod_manager::toggle_managed_local_mod(appid, &game_dir, staged).unwrap(),
            false
        );
        assert!(!game_dir.join("archive/pc/mod/cool.archive").exists());
        assert!(!game_dir.join("r6/tweaks/cool.yaml").exists());
        assert!(game_dir.join("archive/pc/mod/loose_coat.archive").is_file());

        // Re-enable staged mod -> redeploys BOTH files cleanly!
        let scanned_off = mod_manager::scan_game_local_mods(appid, &game_dir, &layout);
        let staged_off = scanned_off.iter().find(|m| m.staged_id.is_some()).unwrap();
        assert!(!staged_off.enabled);
        assert_eq!(
            mod_manager::toggle_managed_local_mod(appid, &game_dir, staged_off).unwrap(),
            true
        );
        assert!(game_dir.join("archive/pc/mod/cool.archive").is_file());
        assert!(game_dir.join("r6/tweaks/cool.yaml").is_file());

        // Delete staged mod -> cleans up deployed files + staging dir
        let scanned_on = mod_manager::scan_game_local_mods(appid, &game_dir, &layout);
        let staged_on = scanned_on.iter().find(|m| m.staged_id.is_some()).unwrap();
        mod_manager::delete_managed_local_mod(appid, &game_dir, staged_on).unwrap();
        assert!(!game_dir.join("archive/pc/mod/cool.archive").exists());
        assert!(!game_dir.join("r6/tweaks/cool.yaml").exists());

        let _ = fs::remove_dir_all(&tmp);
        let _ = fs::remove_dir_all(&staging_dir);
    }

    #[test]
    fn steam_autologin_registry_and_loginusers_patchers_switch_and_clear_cleanly() {
        let reg = "\"Registry\"\n{\n\t\"HKCU\"\n\t{\n\t\t\"Software\"\n\t\t{\n\t\t\t\"Valve\"\n\t\t\t{\n\t\t\t\t\"Steam\"\n\t\t\t\t{\n\t\t\t\t\t\"AutoLoginUser\"\t\t\"primary_user\"\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let switched_reg = steam::patch_registry_autologin_user(reg, "alt_buyer");
        assert!(switched_reg.contains("\"AutoLoginUser\"\t\t\"alt_buyer\""));
        assert!(!switched_reg.contains("\"primary_user\""));

        let cleared_reg = steam::patch_registry_autologin_user(reg, "");
        assert!(cleared_reg.contains("\"AutoLoginUser\"\t\t\"\""));

        let loginusers = "\"users\"\n{\n\t\"76561198000000001\"\n\t{\n\t\t\"AccountName\"\t\t\"primary_user\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t\t\"RememberPassword\"\t\t\"1\"\n\t}\n\t\"76561198999999999\"\n\t{\n\t\t\"AccountName\"\t\t\"alt_buyer\"\n\t\t\"MostRecent\"\t\t\"0\"\n\t\t\"RememberPassword\"\t\t\"1\"\n\t}\n}\n";
        let to_alt = steam::patch_loginusers_most_recent(loginusers, Some(76561198999999999));
        assert!(to_alt.contains("\"AccountName\"\t\t\"primary_user\"\n\t\t\"MostRecent\"\t\t\"0\""));
        assert!(to_alt.contains("\"AccountName\"\t\t\"alt_buyer\"\n\t\t\"MostRecent\"\t\t\"1\""));

        let add_mode = steam::patch_loginusers_most_recent(loginusers, None);
        assert!(!add_mode.contains("\"MostRecent\"\t\t\"1\""));

        let offline_on = steam::patch_loginusers_offline_mode(loginusers, true);
        assert!(offline_on.contains("\"WantsOfflineMode\"\t\t\"1\""));
        assert!(offline_on.contains("\"SkipOfflineModeWarning\"\t\t\"1\""));
        let offline_off = steam::patch_loginusers_offline_mode(&offline_on, false);
        assert!(offline_off.contains("\"WantsOfflineMode\"\t\t\"0\""));
        assert!(offline_off.contains("\"SkipOfflineModeWarning\"\t\t\"0\""));
        assert!(!offline_off.contains("\"WantsOfflineMode\"\t\t\"1\""));

        // Verify per-account array JSON format parses S.T.A.L.K.E.R. 2 cleanly (no schema mismatch!)
        let arr_json = "[\n  {\"appid\":1643320,\"name\":\"S.T.A.L.K.E.R. 2: Heart of Chornobyl\",\"playtime_forever\":1356}\n]";
        let parsed = steam::parse_account_apps_json_for_test(arr_json);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].appid, 1643320);
        assert_eq!(parsed[0].playtime_mins, 1356);

        // Verify cross-account download handoff decision matrix (Primary<->Alt, AltA->AltB, Same->NoRestart)
        let primary = ("primary_user".to_string(), 76561198000000001u64);
        let alt_a = ("alt_stalker".to_string(), 76561198000000002u64);
        let alt_b = ("alt_cs2".to_string(), 76561198000000003u64);
        assert!(!steam::account_switch_required(Some(&primary), &primary));
        assert!(!steam::account_switch_required(Some(&alt_a), &alt_a));
        assert!(steam::account_switch_required(Some(&alt_a), &primary));
        assert!(steam::account_switch_required(Some(&primary), &alt_a));
        assert!(steam::account_switch_required(Some(&alt_a), &alt_b));
        assert!(steam::account_switch_required(None, &primary));

        // Verify Valve protobuf + base64 encoder for Download Region (field 8009 = CellID 15 Amsterdam)
        // Tag (8009 << 3) | 0 = 64072 -> varint [0xC8, 0xF4, 0x03], value 15 -> [0x0F] -> base64 "yPQDDw=="
        assert_eq!(steam::encode_download_region_setting_b64(15), "yPQDDw==");
        assert_eq!(steam::encode_download_region_setting_b64(5), "yPQDBQ==");
    }

    #[test]
    fn parse_steam_shortcuts_vdf_extracts_non_steam_apps() {
        let mut buf = Vec::new();
        buf.push(0x00);
        buf.extend_from_slice(b"shortcuts\0");
        buf.push(0x00);
        buf.extend_from_slice(b"0\0");
        buf.push(0x02);
        buf.extend_from_slice(b"appid\0");
        buf.extend_from_slice(&0x9000_1234u32.to_le_bytes());
        buf.push(0x01);
        buf.extend_from_slice(b"AppName\0My Custom Game\0");
        buf.push(0x01);
        buf.extend_from_slice(b"Exe\0\"/mnt/games/Custom/game.exe\"\0");
        buf.push(0x01);
        buf.extend_from_slice(b"StartDir\0\"/mnt/games/Custom\"\0");
        buf.push(0x01);
        buf.extend_from_slice(b"LaunchOptions\0gamemoderun %command%\0");
        buf.push(0x02);
        buf.extend_from_slice(b"LastPlayTime\0");
        buf.extend_from_slice(&1_760_000_000u32.to_le_bytes());
        buf.push(0x00);
        buf.extend_from_slice(b"tags\0");
        buf.push(0x01);
        buf.extend_from_slice(b"0\0Favorite\0");
        buf.push(0x08); // end tags
        buf.push(0x08); // end entry 0
        buf.push(0x08); // end shortcuts
        buf.push(0x08); // end root

        let parsed = steam::parse_steam_shortcuts_vdf(&buf);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].id, 0x9000_1234);
        assert_eq!(parsed[0].title, "My Custom Game");
        assert_eq!(parsed[0].exe_path, std::path::PathBuf::from("/mnt/games/Custom/game.exe"));
        assert_eq!(parsed[0].start_dir, std::path::PathBuf::from("/mnt/games/Custom"));
        assert_eq!(parsed[0].launch_options, "gamemoderun %command%");
        assert_eq!(parsed[0].last_played, 1_760_000_000);
    }

    #[test]
    fn achievement_rarity_tiers_classify_thresholds() {
        assert_eq!(model::RarityTier::from_pct(8.9), model::RarityTier::MythicUnder10);
        assert_eq!(model::RarityTier::from_pct(19.7), model::RarityTier::EpicUnder25);
        assert_eq!(model::RarityTier::from_pct(28.4), model::RarityTier::RareUnder50);
        assert_eq!(model::RarityTier::from_pct(61.2), model::RarityTier::Common);
    }

    #[test]
    fn verify_log_result_parser_distinguishes_clean_and_repaired() {
        let clean = "[2026-12-23 21:51:40] Start validating appID 1422450 on BuildID 27627554\n\
                     [2026-12-23 21:51:40] AppID 1422450 App update changed : Running Update,Verifying Installed,\n\
                     [2026-12-23 21:52:14] AppID 1422450 scheduler finished : removed from schedule (result No Error, state 0xc)\n";
        assert_eq!(steam::parse_verify_result_from_log(1422450, clean), "0 corrupt files (No Error)");

        let repaired = "[2026-12-23 21:51:40] Start validating appID 730 on BuildID 100\n\
                        [2026-12-23 21:51:45] AppID 730 App update changed : Running Update,Downloading,\n\
                        [2026-12-23 21:52:14] AppID 730 scheduler finished : removed from schedule (result No Error, state 0xc)\n";
        assert_eq!(
            steam::parse_verify_result_from_log(730, repaired),
            "repaired & redownloaded missing/corrupt files (No Error)"
        );
    }

    #[test]
    fn verify_and_move_cdp_js_builders() {
        let v_js = steam::build_verify_app_js(730);
        assert!(v_js.contains("SteamClient.Apps.VerifyApp(730)"));
        assert!(v_js.contains("__vaporVerifyAction_730"));
        assert!(!v_js.contains("//"));

        let lf = "\"libraryfolders\"\n{\n\t\"1\"\n\t{\n\t\t\"path\"\t\t\"/mnt/crucial/SteamLibrary\"\n\t\t\"apps\"\n\t\t{\n\t\t\t\"1422450\"\t\t\"40000\"\n\t\t}\n\t}\n\t\"2\"\n\t{\n\t\t\"path\"\t\t\"/mnt/samsung/SteamLibrary\"\n\t\t\"apps\"\n\t\t{\n\t\t}\n\t}\n}\n";
        let patched = steam::patch_libraryfolders_vdf(
            lf,
            1422450,
            std::path::Path::new("/mnt/crucial/SteamLibrary"),
            std::path::Path::new("/mnt/samsung/SteamLibrary"),
            40000,
        )
        .expect("patched libraryfolders");
        assert_eq!(patched.matches("\"1422450\"").count(), 1);
        let s_pos = patched.find("/mnt/samsung/SteamLibrary").unwrap();
        let a_pos = patched.find("\"1422450\"").unwrap();
        assert!(a_pos > s_pos);
    }

    #[test]
    fn cloud_diff_parser_and_status_classification() {
        let raw = r#"
"730"
{
	"ChangeNumber"		"10"
	"save/conflict.dat"
	{
		"root"		"0"
		"size"		"100"
		"localtime"		"1000"
		"remotetime"		"1000"
		"syncstate"		"4"
	}
	"save/local_newer.dat"
	{
		"root"		"0"
		"size"		"100"
		"localtime"		"2000"
		"remotetime"		"1000"
		"syncstate"		"1"
	}
	"save/remote_newer.dat"
	{
		"root"		"0"
		"size"		"100"
		"localtime"		"1000"
		"remotetime"		"5000000000"
		"syncstate"		"1"
	}
	"save/missing.dat"
	{
		"root"		"0"
		"size"		"100"
		"localtime"		"1000"
		"remotetime"		"1000"
		"syncstate"		"1"
	}
	"save/synced.dat"
	{
		"root"		"0"
		"size"		"5"
		"localtime"		"1000"
		"remotetime"		"1000"
		"syncstate"		"1"
	}
}
"#;
        let parsed = steam::parse_remotecache_entries(raw);
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].syncstate, 4);
        assert_eq!(parsed[4].remote_size, 5);
    }

    #[test]
    fn binary_inspect_cache_tsv_roundtrip() {
        let mut cache = std::collections::HashMap::new();
        cache.insert(
            730,
            steam::CachedBinaryInspection {
                build_id: 123456,
                dir_mtime: 1_760_000_000,
                awacy_mtime: 1_759_999_000,
                inspection: steam::BinaryInspection {
                    is_native: true,
                    steamstub_drm: None,
                    anticheat: Some("Valve Anti-Cheat (VAC)".into()),
                },
            },
        );
        cache.insert(
            1091500,
            steam::CachedBinaryInspection {
                build_id: 987654,
                dir_mtime: 1_760_001_000,
                awacy_mtime: 1_759_999_000,
                inspection: steam::BinaryInspection {
                    is_native: false,
                    steamstub_drm: Some("Denuvo Anti-Tamper DRM"),
                    anticheat: None,
                },
            },
        );
        let tsv = steam::format_binary_inspect_cache_tsv(&cache);
        let parsed = steam::parse_binary_inspect_cache_tsv(&tsv);
        assert_eq!(parsed.len(), 2);
        let cs2 = &parsed[&730];
        assert_eq!(cs2.build_id, 123456);
        assert_eq!(cs2.dir_mtime, 1_760_000_000);
        assert!(cs2.inspection.is_native);
        assert_eq!(cs2.inspection.steamstub_drm, None);
        assert_eq!(
            cs2.inspection.anticheat.as_deref(),
            Some("Valve Anti-Cheat (VAC)")
        );
        let cp = &parsed[&1091500];
        assert!(!cp.inspection.is_native);
        assert_eq!(cp.inspection.steamstub_drm, Some("Denuvo Anti-Tamper DRM"));
        assert_eq!(cp.inspection.anticheat, None);
    }

    #[test]
    fn steamcmd_branch_buildid_and_manifest_update_detection() {
        let sample = r#"{"data":{"730":{"depots":{"branches":{"public":{"buildid":"27215354","timeupdated":"1796684159"},"secret_beta":{"buildid":"99999999","pwdrequired":"1"},"legacy":{"buildid":"12426195"}}}}}}"#;
        assert_eq!(steam::parse_steamcmd_branch_buildid(sample, 730, ""), Some(27215354));
        assert_eq!(steam::parse_steamcmd_branch_buildid(sample, 730, "public"), Some(27215354));
        assert_eq!(steam::parse_steamcmd_branch_buildid(sample, 730, "legacy"), Some(12426195));
        assert_eq!(steam::parse_steamcmd_branch_buildid(sample, 730, "secret_beta"), None);
        assert_eq!(steam::parse_steamcmd_branch_buildid(sample, 730, "missing"), None);

        assert!(!steam::manifest_needs_update(4, 100, 100, 1000, 1000));
        assert!(steam::manifest_needs_update(6, 100, 100, 1000, 1000)); // UpdateRequired (2)
        assert!(steam::manifest_needs_update(1028, 100, 100, 1000, 1000)); // UpdateRunning (1024)
        assert!(steam::manifest_needs_update(4, 100, 100, 1000, 1001)); // TargetBuildID mismatch

        let js = steam::build_prioritize_download_js(730);
        assert!(js.contains("PauseAppUpdate"));
        assert!(js.contains("SetQueueIndex"));
        assert!(js.contains("ResumeAppUpdate(730, '0')"));
    }

    #[test]
    fn download_queue_dispatch_and_completion_guards() {
        use model::{classify_front_dispatch, should_complete_download_job, FrontDispatch};

        // Never mis-dispatch Verify or Move jobs, and never dispatch while paused/already dispatched
        assert_eq!(classify_front_dispatch(false, false, false, false), FrontDispatch::Download);
        assert_eq!(classify_front_dispatch(false, false, false, true), FrontDispatch::Verify);
        assert_eq!(classify_front_dispatch(false, false, true, false), FrontDispatch::Skip);
        assert_eq!(classify_front_dispatch(false, false, true, true), FrontDispatch::Skip);
        assert_eq!(classify_front_dispatch(true, false, false, false), FrontDispatch::Skip);
        assert_eq!(classify_front_dispatch(true, false, false, true), FrontDispatch::Skip);
        assert_eq!(classify_front_dispatch(false, true, false, false), FrontDispatch::Skip);

        // Require 3 consecutive idle polls and reject paused/verify/move/active states
        assert!(!should_complete_download_job(false, false, false, false, true, 4, true, false, 0, 0, 0));
        assert!(!should_complete_download_job(false, false, false, false, true, 4, true, false, 0, 0, 2));
        assert!(should_complete_download_job(false, false, false, false, true, 4, true, false, 0, 0, 3));
        assert!(!should_complete_download_job(true, false, false, false, true, 4, true, false, 0, 0, 5));
        assert!(!should_complete_download_job(false, true, false, false, true, 4, true, false, 0, 0, 5));
        assert!(!should_complete_download_job(false, false, true, false, true, 4, true, false, 0, 0, 5));
        assert!(!should_complete_download_job(false, false, false, true, true, 4, true, false, 0, 0, 5));
        assert!(!should_complete_download_job(false, false, false, false, true, 4, false, true, 0, 0, 5));

        // Monotonic command generation increments cleanly
        let g1 = steam::next_download_cmd_gen();
        let g2 = steam::next_download_cmd_gen();
        assert_eq!(g2, g1 + 1);
        assert_eq!(steam::current_download_cmd_gen(), g2);

        // Workshop manifest update count parser
        assert_eq!(
            steam::parse_workshop_update_count(
                "[2026-12-30 19:04:20] [AppID 294100] Item info for 1485 item(s) (unknown only): revision 0, 1475 update(s), 10 private"
            ),
            Some(1475)
        );
        assert_eq!(
            steam::parse_workshop_update_count(
                "[2026-12-30 19:04:20] [AppID 294100] Item info for 180 item(s) (full list): revision 0, 0 update(s), 0 private"
            ),
            None
        );
    }

    #[test]
    fn patch_compat_tool_vdf_handles_missing_name_and_section() {
        let missing_name = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let patched = steam::patch_compat_tool_vdf(missing_name, 730, "proton_experimental").expect("patched");
        assert!(patched.contains("\"name\"\t\t\"proton_experimental\""));
        assert_eq!(patched.matches("\"730\"").count(), 1);

        let missing_section = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"AutoUpdateWindowEnabled\"\t\t\"0\"\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let patched2 = steam::patch_compat_tool_vdf(missing_section, 730, "proton_9").expect("created");
        assert!(patched2.contains("\"CompatToolMapping\""));
        assert!(patched2.contains("\"name\"\t\t\"proton_9\""));
    }

    #[test]
    fn cdp_download_overview_json_parses_live_metrics() {
        let raw_cdp = r#"{"id":1,"result":{"result":{"type":"string","value":"{\"appid\":2290180,\"state\":\"Downloading\",\"net\":52428800,\"disc\":83886080,\"pct\":42.5,\"eta\":18,\"b_in\":67108864,\"b_tot\":158078496}"}}}"#;
        let parsed = steam::parse_cdp_download_overview(2290180, raw_cdp).expect("parsed");
        assert!(parsed.cdp_active_for_app);
        assert_eq!(parsed.active_appid, 2290180);
        assert_eq!(parsed.phase, "Downloading");
        assert_eq!(parsed.net_bytes_per_sec, 52_428_800);
        assert_eq!(parsed.disc_bytes_per_sec, 83_886_080);
        assert_eq!(parsed.bytes_in_progress, 67_108_864);
        assert_eq!(parsed.bytes_total, 158_078_496);
        assert_eq!(parsed.percent_complete, Some(42.5));
        assert_eq!(parsed.eta_secs, Some(18));

        // Different appid is rejected by app-specific filter, but discovered by active parser
        assert!(steam::parse_cdp_download_overview(1422450, raw_cdp).is_none());
        let active = steam::parse_cdp_active_download(raw_cdp).expect("active");
        assert_eq!(active.active_appid, 2290180);
        assert!(!active.active_is_install);
        assert!(!active.active_paused);

        let paused_raw = r#"{"id":1,"result":{"result":{"type":"string","value":"{\"appid\":1913370,\"state\":\"Updating\",\"is_install\":true,\"paused\":true}"}}}"#;
        let paused = steam::parse_cdp_active_download(paused_raw).expect("paused");
        assert_eq!(paused.active_appid, 1913370);
        assert!(paused.active_is_install);
        assert!(paused.active_paused);
    }

    #[test]
    fn install_drive_discovery_finds_libraries_and_capacity() {
        let drives = steam::discover_install_drives();
        assert!(!drives.is_empty(), "expected at least one Steam library/drive");
        assert!(drives.iter().any(|d| d.total_gb > 1.0));
    }

    #[test]
    fn valve_achievement_schema_handles_floats_bit_keys_and_icon_hashes() {
        // Synthetic UserGameStats_<uid>_<appid>.bin with a float stat BEFORE stat 3 (bits 0 and 2 unlocked, bit 1 locked)
        let mut user = Vec::new();
        user.push(0); user.extend_from_slice(b"cache\0");
        user.push(0); user.extend_from_slice(b"1\0");
        user.push(3); user.extend_from_slice(b"data\0"); user.extend_from_slice(&1.5f32.to_le_bytes()); // float!
        user.push(8);
        user.push(0); user.extend_from_slice(b"3\0");
        user.push(2); user.extend_from_slice(b"data\0"); user.extend_from_slice(&0b101u32.to_le_bytes());
        user.push(0); user.extend_from_slice(b"AchievementTimes\0");
        user.push(2); user.extend_from_slice(b"0\0"); user.extend_from_slice(&1750000000u32.to_le_bytes());
        user.push(2); user.extend_from_slice(b"2\0"); user.extend_from_slice(&1750000100u32.to_le_bytes());
        user.push(8);
        user.push(8);
        user.push(8);
        user.push(8);
        let (masks, timed) = steam::extract_user_stat_progress(&user);
        assert_eq!(masks.get(&3), Some(&0b101));
        assert!(timed.contains(&(3, 0)));
        assert!(!timed.contains(&(3, 1)));
        assert!(timed.contains(&(3, 2)));

        // Synthetic UserGameStatsSchema_<appid>.bin where bit index is the child key ("0", "1", "2")
        let mut schema = Vec::new();
        schema.push(0); schema.extend_from_slice(b"814380\0");
        schema.push(0); schema.extend_from_slice(b"stats\0");
        schema.push(0); schema.extend_from_slice(b"3\0");
        schema.push(0); schema.extend_from_slice(b"bits\0");
        for (bk, internal, title, icon) in [
            ("0", "ACH0", "First", "aaa.jpg"),
            ("1", "ACH1", "Second", "bbb.jpg"),
            ("2", "ACH2", "Third", "ccc.jpg"),
        ] {
            schema.push(0); schema.extend_from_slice(bk.as_bytes()); schema.push(0);
            schema.push(1); schema.extend_from_slice(b"name\0"); schema.extend_from_slice(internal.as_bytes()); schema.push(0);
            schema.push(0); schema.extend_from_slice(b"display\0");
            schema.push(1); schema.extend_from_slice(b"icon\0"); schema.extend_from_slice(icon.as_bytes()); schema.push(0);
            schema.push(0); schema.extend_from_slice(b"name\0");
            schema.push(1); schema.extend_from_slice(b"english\0"); schema.extend_from_slice(title.as_bytes()); schema.push(0);
            schema.push(8);
            schema.push(8);
            schema.push(8);
        }
        schema.push(8); schema.push(8); schema.push(8); schema.push(8); schema.push(8);
        let parsed = steam::parse_schema_achievements(&schema, &masks, &timed);
        assert_eq!(parsed.len(), 3);
        assert!(parsed[0].unlocked, "bit 0 should be unlocked");
        assert!(!parsed[1].unlocked, "bit 1 MUST remain locked (not inherit bit 0!)");
        assert!(parsed[2].unlocked, "bit 2 should be unlocked");
        assert_eq!(parsed[1].icon_hash, "bbb.jpg");
    }

    #[test]
    #[ignore = "live Steam cgroup v2 memory.reclaim benchmark (starts & shuts down headless Steam)"]
    fn live_steamwebhelper_cgroup_reclaim_benchmark() {
        steam::shutdown_steam_reclaim_vram();
        steam::spawn_headless_steam_in_cgroup(false);
        // Wait for Steam + steamwebhelper to finish booting SharedJSContext while isolating
        // steamwebhelper PIDs into `webhelper/` as they spawn
        for _ in 0..45 {
            let _ = steam::isolate_steamwebhelper_pids();
            if let Some(j) = std::process::Command::new("curl")
                .args(["-fsSL", "--max-time", "1", "http://127.0.0.1:8080/json"])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            {
                if j.contains("SharedJSContext") {
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
        // Give Steam + Chromium ~8s to settle steady-state allocations while isolating webhelper PIDs
        for _ in 0..16 {
            let _ = steam::isolate_steamwebhelper_pids();
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        let zram_mm = | | -> (f64, f64) {
            let s = fs::read_to_string("/sys/block/zram0/mm_stat").unwrap_or_default();
            let mut it = s.split_whitespace().filter_map(|x| x.parse::<f64>().ok());
            let orig = it.next().unwrap_or(0.0) / (1024.0 * 1024.0);
            let compr = it.next().unwrap_or(0.0) / (1024.0 * 1024.0);
            (orig, compr)
        };
        let (z_orig_0, z_compr_0) = zram_mm();
        let stats = steam::reclaim_steamwebhelper_cgroup(false)
            .expect("expected delegated steamwebhelper cgroup reclaim stats");
        let (z_orig_1, z_compr_1) = zram_mm();
        let pss_drop_mb =
            stats.webhelper_before_kb.saturating_sub(stats.webhelper_after_kb) as f64 / 1024.0;
        let zram_phys_delta_mb = (z_compr_1 - z_compr_0).max(0.0);
        let net_phys_saved_mb = (pss_drop_mb - zram_phys_delta_mb).max(0.0);
        eprintln!(
            "STEAMWEBHELPER RECLAIM BENCHMARK (webhelper-only): pids={} | steam_core={:.1} MB -> {:.1} MB (untouched) | webhelper_pss={:.1} MB -> {:.1} MB (-{:.1} MB) | zram_orig={:.1}->{:.1} MB, zram_compressed_phys={:.1}->{:.1} MB (+{:.1} MB) | NET_PHYSICAL_RAM_SAVED={:.1} MB",
            stats.webhelper_pids,
            stats.core_before_kb as f64 / 1024.0,
            stats.core_after_kb as f64 / 1024.0,
            stats.webhelper_before_kb as f64 / 1024.0,
            stats.webhelper_after_kb as f64 / 1024.0,
            pss_drop_mb,
            z_orig_0,
            z_orig_1,
            z_compr_0,
            z_compr_1,
            zram_phys_delta_mb,
            net_phys_saved_mb,
        );
        steam::shutdown_steam_reclaim_vram();
        assert!(stats.webhelper_pids > 0);
        assert!(
            stats.webhelper_after_kb < stats.webhelper_before_kb,
            "expected steamwebhelper PSS to drop after memory.reclaim"
        );
    }

    #[test]
    fn packageinfo_and_appinfo_bvdf_parsers_extract_owned_dlcs() {
        // Synthetic packageinfo.vdf v28 containing Cyberpunk 2077 (1091500) + Phantom Liberty DLC (2138330)
        let mut pkg = Vec::new();
        pkg.extend_from_slice(&0x0656_5528u32.to_le_bytes()); // magic
        pkg.extend_from_slice(&1u32.to_le_bytes()); // universe
        pkg.extend_from_slice(&999u32.to_le_bytes()); // package id
        pkg.extend_from_slice(&[0u8; 32]); // sha(20) + change(4) + token(8)
        pkg.push(0); pkg.extend_from_slice(b"999\0");
        pkg.push(0); pkg.extend_from_slice(b"appids\0");
        pkg.push(2); pkg.extend_from_slice(b"0\0"); pkg.extend_from_slice(&1091500u32.to_le_bytes());
        pkg.push(2); pkg.extend_from_slice(b"1\0"); pkg.extend_from_slice(&2138330u32.to_le_bytes());
        pkg.push(8); // end appids
        pkg.push(8); // end 999
        pkg.push(8); // end root
        pkg.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        let owned = steam::parse_packageinfo_owned_appids(&pkg);
        assert!(owned.contains(&1091500));
        assert!(owned.contains(&2138330));

        // Synthetic appinfo.vdf v29 with string table mapping 1091500 -> listofdlc "2138330" and 2138330 -> name
        let strings = ["appinfo", "common", "name", "extended", "listofdlc"];
        let mut entries = Vec::new();
        // Entry 1: 1091500
        let mut body1 = Vec::new();
        body1.push(0); body1.extend_from_slice(&0u32.to_le_bytes()); // appinfo
        body1.push(0); body1.extend_from_slice(&3u32.to_le_bytes()); // extended
        body1.push(1); body1.extend_from_slice(&4u32.to_le_bytes()); body1.extend_from_slice(b"2138330\0");
        body1.push(8); body1.push(8); body1.push(8);
        entries.extend_from_slice(&1091500u32.to_le_bytes());
        entries.extend_from_slice(&((60 + body1.len()) as u32).to_le_bytes());
        entries.extend_from_slice(&[0u8; 60]);
        entries.extend_from_slice(&body1);
        // Entry 2: 2138330
        let mut body2 = Vec::new();
        body2.push(0); body2.extend_from_slice(&0u32.to_le_bytes()); // appinfo
        body2.push(0); body2.extend_from_slice(&1u32.to_le_bytes()); // common
        body2.push(1); body2.extend_from_slice(&2u32.to_le_bytes()); body2.extend_from_slice(b"Cyberpunk 2077: Phantom Liberty\0");
        body2.push(8); body2.push(8); body2.push(8);
        entries.extend_from_slice(&2138330u32.to_le_bytes());
        entries.extend_from_slice(&((60 + body2.len()) as u32).to_le_bytes());
        entries.extend_from_slice(&[0u8; 60]);
        entries.extend_from_slice(&body2);
        entries.extend_from_slice(&0u32.to_le_bytes());

        let str_off = (16 + entries.len()) as u64;
        let mut appinfo = Vec::new();
        appinfo.extend_from_slice(&0x0756_4429u32.to_le_bytes());
        appinfo.extend_from_slice(&1u32.to_le_bytes());
        appinfo.extend_from_slice(&str_off.to_le_bytes());
        appinfo.extend_from_slice(&entries);
        appinfo.extend_from_slice(&(strings.len() as u32).to_le_bytes());
        for s in strings {
            appinfo.extend_from_slice(s.as_bytes());
            appinfo.push(0);
        }
        let cat = steam::parse_appinfo_dlc_catalog(&appinfo);
        assert_eq!(cat.game_dlcs.get(&1091500), Some(&vec![2138330]));
        assert_eq!(
            cat.dlc_names.get(&2138330).map(String::as_str),
            Some("Cyberpunk 2077: Phantom Liberty")
        );
    }

    #[test]
    fn compat_tool_vdf_removes_entry_when_restoring_native_linux() {
        let sample = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"221100\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton11-7-x86_64\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t\t\"730\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton11-7-x86_64\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let cleared = steam::patch_compat_tool_vdf(sample, 730, "").expect("removed 730");
        assert!(!cleared.contains("\"730\""), "730 block must be fully deleted:\n{cleared}");
        assert!(cleared.contains("\"221100\""), "sibling 221100 must stay intact");
        assert!(steam::patch_compat_tool_vdf(&cleared, 730, "").is_none());

        let readded = steam::patch_compat_tool_vdf(&cleared, 1245620, "proton_experimental")
            .expect("inserted 1245620");
        assert!(readded.contains("\"1245620\""));
        assert!(readded.contains("\"proton_experimental\""));
    }

    #[test]
    fn native_linux_inspection_detects_depth3_source2_elf_and_vac() {
        let tmp = std::env::temp_dir().join(format!("steam_rust_native_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let bin_dir = tmp.join("game/bin/linuxsteamrt64");
        fs::create_dir_all(&bin_dir).unwrap();
        // Minimal ELF magic header at depth 3 (matches CS2 / Source 2 layout)
        fs::write(bin_dir.join("cs2"), b"\x7fELF\x02\x01\x01\x00").unwrap();
        let insp = steam::inspect_install_binary_and_ac(
            730,
            "Counter-Strike 2",
            &tmp,
            &std::collections::HashMap::new(),
        );
        assert!(insp.is_native, "depth-3 Source 2 ELF must be detected as native Linux");
        assert!(insp.anticheat.as_deref().unwrap_or("").contains("VAC"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn shim_shell_cmd_supports_leading_env_vars() {
        let cmd = steam::build_shim_shell_cmd(
            "PROTON_ENABLE_NVAPI=1 PROTON_ENABLE_NGX_UPDATER=1 %command%",
            r#"sh -c 'printf "%s:%s" "$PROTON_ENABLE_NVAPI" "$PROTON_ENABLE_NGX_UPDATER"'"#,
        );
        let out = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(&cmd)
            .output()
            .expect("spawn /bin/sh");
        assert!(
            out.status.success(),
            "expected /bin/sh to succeed, stderr={}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), "1:1");
    }

    #[test]
    fn goldberg_save_root_formats_linux_and_wine_paths() {
        let p = std::path::Path::new("/home/player/.local/share/Steam/userdata/123456789");
        assert_eq!(
            steam::format_goldberg_save_root(p, true),
            "/home/player/.local/share/Steam/userdata/123456789"
        );
        assert_eq!(
            steam::format_goldberg_save_root(p, false),
            r"Z:\home\player\.local\share\Steam\userdata\123456789"
        );
        let steam_bin = steam::find_steam_binary();
        assert!(!steam_bin.is_empty());
        if std::path::Path::new("/usr/bin/steam").is_file() {
            assert_eq!(steam_bin, "/usr/bin/steam");
        }
        let _ = steam::detect_system_readiness();
    }

    #[test]
    fn launch_options_parse_toggle_and_compose_roundtrip() {
        let raw = "ENABLE_HDR_WSI=1 gamemoderun gamescope -w 1920 -h 1080 -W 3440 -H 1440 -r 175 -f -S stretch -- %command% -novid -nojoy +fps_max 0";
        let mut toggles = launch_opts::parse_launch_tokens(raw);
        assert_eq!(toggles.len(), 6);
        // Disable -nojoy via 1-click toggle and verify composed output drops only -nojoy
        toggles.iter_mut().find(|t| t.id == "arg:-nojoy").unwrap().enabled = false;
        let composed = launch_opts::compose_launch_string(&toggles);
        assert!(composed.contains("ENABLE_HDR_WSI=1"));
        assert!(composed.contains("gamemoderun"));
        assert!(composed.contains("gamescope -w 1920 -h 1080 -W 3440 -H 1440 -r 175 -f -S stretch -- %command%"));
        assert!(composed.contains("-novid"));
        assert!(composed.contains("+fps_max 0"));
        assert!(!composed.contains("-nojoy"));
    }

    #[test]
    fn dynamic_protonfixes_pcgw_and_vulkan_layer_parsers() {
        let py = "\"\"\"Fix videos & mod DLL\"\"\"\nutil.set_environment('PROTON_ENABLE_NVAPI', '1')\nutil.append_argument('-skipintro')\nutil.winedll_override('dinput8', util.OverrideOrder.NATIVE_BUILTIN)\nutil.set_dxvk_option('dxgi.maxFrameRate', '60')\n";
        let pf = launch_opts::parse_umu_protonfixes_py(py);
        assert_eq!(pf.len(), 4);
        assert_eq!(pf[0].id, "env:PROTON_ENABLE_NVAPI");
        assert_eq!(pf[1].default_token, "-skipintro");
        assert!(pf.iter().any(|s| s.id == "env:WINEDLLOVERRIDES"));
        assert!(pf.iter().any(|s| s.id == "env:DXVK_CONFIG"));

        let sys = launch_opts::SystemLaunchProfile {
            monitor_w: 3440,
            monitor_h: 1440,
            refresh_hz: 175,
            hdr_capable: true,
            vrr_capable: true,
            is_wayland: true,
            is_hybrid_gpu: false,
            is_battery_device: false,
            gpu_vendor: "NVIDIA".into(),
            has_gamescope: true,
            has_gamemode: true,
            has_mangohud: true,
            has_obs_vkcapture: false,
            has_prime_run: false,
            has_strangle: false,
            has_taskset: true,
            pcore_mask: Some("0-15".into()),
            vulkan_layers: launch_opts::discover_vulkan_layers(),
            monitor_scale: 1.0,
            has_lsfg_vk: false,
            lossless_dll_path: None,
        };
        let wiki = "|engine = Unreal Engine 5\n|hdr = true\n|direct3d versions = 11, 12\n|vulkan versions = false\n===Launch===\n* {{code|--skip-launcher}} skips launcher.\n* <code>SDL_VIDEODRIVER=wayland %command%</code> uses native Wayland.\n";
        let (pcgw, caps) = launch_opts::parse_pcgw_wikitext_full(wiki, &sys, false);
        assert_eq!(caps.engine.as_deref(), Some("Unreal Engine 5"));
        assert_eq!(caps.supports_d3d11, Some(true));
        assert_eq!(caps.supports_d3d12, Some(true));
        assert_eq!(caps.supports_vulkan, Some(false));
        assert!(pcgw.iter().any(|s| s.default_token == "--skip-launcher"));
        assert!(pcgw.iter().any(|s| s.id == "env:SDL_VIDEODRIVER"));
        assert!(pcgw.iter().any(|s| s.id == "env:DXVK_HDR"));

        let layer_json = r#"{"layer":{"name":"VK_LAYER_VKBASALT_post_processing","description":"a post processing layer","enable_environment":{"ENABLE_VKBASALT":"1"}}}"#;
        let parsed = launch_opts::parse_vulkan_layer_manifest(layer_json).expect("layer");
        assert_eq!(parsed.env_key, "ENABLE_VKBASALT");
        assert_eq!(parsed.env_val, "1");
    }

    #[test]
    fn guided_setup_groups_conflicting_apis_and_pivots_by_goal_without_dropping_hdr() {
        let sys = launch_opts::SystemLaunchProfile {
            monitor_w: 2560,
            monitor_h: 1440,
            refresh_hz: 165,
            hdr_capable: true,
            vrr_capable: true,
            is_wayland: true,
            is_hybrid_gpu: false,
            is_battery_device: true,
            gpu_vendor: "AMD".into(),
            has_gamescope: true,
            has_gamemode: true,
            has_mangohud: true,
            has_obs_vkcapture: false,
            has_prime_run: false,
            has_strangle: false,
            has_taskset: false,
            pcore_mask: None,
            vulkan_layers: Vec::new(),
            monitor_scale: 1.0,
            has_lsfg_vk: false,
            lossless_dll_path: None,
        };
        let wiki = "|engine = Unreal Engine 5\n|hdr = true\n|direct3d versions = 11, 12\n===Launch===\n* {{code|-dx11}} uses DX11.\n* {{code|-dx12}} uses DX12.\n* {{code|-novid}} skips intro.\n";
        let (sugs, _caps) = launch_opts::parse_pcgw_wikitext_full(wiki, &sys, false);

        // 1. Conflicting -dx11 and -dx12 collapse into ONE Choice step (never two sequential yes/no steps!)
        let steps_fps = launch_opts::build_wizard_steps(&sugs, launch_opts::GuideGoal::FpsLatency, &sys, false);
        let api_choices_fps: Vec<_> = steps_fps
            .iter()
            .filter_map(|st| match st {
                launch_opts::WizardStep::Choice { group, options, recommended_idx, .. }
                    if *group == launch_opts::ExclusiveGroup::GraphicsApi =>
                {
                    Some((options, *recommended_idx))
                }
                _ => None,
            })
            .collect();
        assert_eq!(api_choices_fps.len(), 1, "DX11 and DX12 must collapse into a single GraphicsApi Choice step");
        let (opts_fps, rec_fps) = api_choices_fps[0];
        assert_eq!(opts_fps.len(), 2);
        assert_eq!(opts_fps[rec_fps.expect("fps recommendation")].default_token, "-dx11");
        // HDR must STILL remain in the guide even under Max FPS goal!
        assert!(
            steps_fps.iter().any(|st| matches!(st, launch_opts::WizardStep::Single(s) if s.id == "env:DXVK_HDR")),
            "HDR must not be sacrificed when pivoting to Max FPS"
        );

        // 2. Pivoting to Visuals & HDR switches the recommendation to -dx12!
        let steps_vis = launch_opts::build_wizard_steps(&sugs, launch_opts::GuideGoal::VisualQuality, &sys, false);
        let (opts_vis, rec_vis) = steps_vis
            .iter()
            .find_map(|st| match st {
                launch_opts::WizardStep::Choice { group, options, recommended_idx, .. }
                    if *group == launch_opts::ExclusiveGroup::GraphicsApi =>
                {
                    Some((options, *recommended_idx))
                }
                _ => None,
            })
            .expect("GraphicsApi choice");
        assert_eq!(opts_vis[rec_vis.expect("visuals recommendation")].default_token, "-dx12");

        // 3. Pivoting to Low Power adds an opt-in frame rate cap step while still keeping HDR
        let steps_lp = launch_opts::build_wizard_steps(&sugs, launch_opts::GuideGoal::LowPower, &sys, false);
        assert!(steps_lp.iter().any(|st| matches!(st, launch_opts::WizardStep::Single(s) if s.id == "env:DXVK_FRAME_RATE")));
        assert!(steps_lp.iter().any(|st| matches!(st, launch_opts::WizardStep::Single(s) if s.id == "env:DXVK_HDR")));

        // 4. Mutual exclusion in toggles: enabling -dx12 disables -dx11
        let mut toggles = launch_opts::parse_launch_tokens("%command% -dx11 -dx12 -novid");
        launch_opts::apply_exclusive_group_to_toggles(
            &mut toggles,
            "arg:-dx12",
            launch_opts::ExclusiveGroup::GraphicsApi,
        );
        let composed = launch_opts::compose_launch_string(&toggles);
        assert!(composed.contains("-dx12"));
        assert!(composed.contains("-novid"));
        assert!(!composed.contains("-dx11"));

        // 5. Draft diagnostics catch Wayland HDR dependency & Gamescope+Wayland conflict
        let hdr_only = launch_opts::parse_launch_tokens("DXVK_HDR=1 %command%");
        let diag = launch_opts::analyze_draft_diagnostics(&hdr_only, &sys, false);
        assert!(diag.iter().any(|d| d.contains("PROTON_ENABLE_HDR")));

        // 6. Local scan detects BepInEx (winhttp.dll), DLSS, and REDlauncher
        let tmp = std::env::temp_dir().join(format!("steam_rust_local_scan_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(tmp.join("BepInEx")).unwrap();
        fs::write(tmp.join("winhttp.dll"), b"dll").unwrap();
        fs::write(tmp.join("nvngx_dlss.dll"), b"dll").unwrap();
        fs::write(tmp.join("REDprelauncher.exe"), b"exe").unwrap();
        let local = launch_opts::inspect_local_game_quirks(&tmp, &sys, false);
        assert!(local.detected_mod_loaders.iter().any(|m| m == "BepInEx"));
        assert!(local.detected_middleware.iter().any(|m| m == "DLSS"));
        assert_eq!(local.detected_engine.as_deref(), Some("REDengine"));
        assert!(local.suggestions.iter().any(|s| s.id == "env:WINEDLLOVERRIDES" && s.default_token.contains("winhttp=n,b")));
        assert!(local.suggestions.iter().any(|s| s.default_token == "--launcher-skip"));
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn deck_compat_deeper_protonfixes_lutris_and_renodx_parsers() {
        // 1. Valve Deck Compat detects mandatory online / launcher -> blocks 0 MB shim cleanly
        let jedi_json = r##"{"success":1,"results":{"appid":1172380,"resolved_category":2,"resolved_items":[{"display_type":3,"loc_token":"#SteamDeckVerified_TestResult_LauncherInteractionIssues"},{"display_type":1,"loc_token":"#SteamDeckVerified_TestResult_SingleplayerGameplayRequiresActiveInternetConnection"}]}}"##;
        let dc = launch_opts::parse_deck_compat_json(jedi_json).expect("deck report");
        assert_eq!(dc.badge(), Some("Deck: Playable"));
        assert!(dc.requires_launcher);
        assert!(dc.requires_online);
        assert!(dc.shim_block_reason().is_some());

        let ac_json = r##"{"success":1,"results":{"appid":271590,"resolved_category":1,"resolved_items":[{"display_type":2,"loc_token":"#SteamDeckVerified_TestResult_UnsupportedAntiCheatConfiguration"}]}}"##;
        let dc_ac = launch_opts::parse_deck_compat_json(ac_json).expect("deck ac");
        assert_eq!(dc_ac.badge(), Some("Deck: Unsupported"));
        assert!(dc_ac.has_anticheat_issue);
        assert!(dc_ac.shim_block_reason().is_none());

        // 2. Deeper umu-protonfixes: protontricks, replace_command, disable_esync
        let py = "util.protontricks('xact')\nutil.protontricks('vcrun2019')\nutil.replace_command('Launcher.exe', 'Game.exe')\nutil.disable_esync()\n";
        let (pf_sugs, pf_adv) = launch_opts::parse_umu_protonfixes_full(py);
        assert!(pf_sugs.iter().any(|s| s.id == "env:PROTON_NO_ESYNC"));
        assert!(pf_adv.iter().any(|a| a.contains("xact") && a.contains("vcrun2019")));
        assert!(pf_adv.iter().any(|a| a.contains("Launcher.exe")));

        // 3. Lutris installers fallback: env vars + notes + winetricks
        let lutris_json = r#"{"count":1,"results":[{"notes":"In case of crackling audio set PULSE_LATENCY_MSEC=60 and disable ESYNC","script":{"system":{"env":{"DXVK_ASYNC":"1","WINEPREFIX":"$GAMEDIR"}},"installer":[{"task":{"app":"vcrun2019 d3dx9","name":"winetricks"}}]}}]}"#;
        let (l_sugs, l_adv) = launch_opts::parse_lutris_installers_json(lutris_json);
        assert!(l_sugs.iter().any(|s| s.id == "env:DXVK_ASYNC"));
        assert!(l_sugs.iter().any(|s| s.id == "env:PULSE_LATENCY_MSEC"));
        assert!(l_sugs.iter().any(|s| s.id == "env:PROTON_NO_ESYNC"));
        assert!(!l_sugs.iter().any(|s| s.id == "env:WINEPREFIX"));
        assert!(l_adv.iter().any(|a| a.contains("vcrun2019")));

        // 4. RenoDX wiki markdown table parser
        let md = "| Name | Maintainer | Links | Status |\n| :--- | :--- | :--- | :---: |\n| Cyberpunk 2077 | Shortfuse | [dl](x) | :white_check_mark: |\n| Elden Ring | Dev | [dl](y) | :construction: |\n";
        let rdx = launch_opts::parse_renodx_mods_md(md);
        assert!(rdx.iter().any(|(k, s)| k == "cyberpunk 2077" && s == "RenoDX HDR"));
        assert!(rdx.iter().any(|(k, s)| k == "elden ring" && s == "RenoDX HDR (WIP)"));

        // 5. PCGW HDR infobox variants & Gamescope custom-resolution pruning
        let mut sys = launch_opts::SystemLaunchProfile::detect();
        sys.hdr_capable = true;
        let (_, c1) = launch_opts::parse_pcgw_wikitext_full("|hdr=true\n", &sys, false);
        let (_, c2) =
            launch_opts::parse_pcgw_wikitext_full("|High dynamic range (HDR) = yes\n", &sys, false);
        let (_, c3) = launch_opts::parse_pcgw_wikitext_full("|hdr = limited\n", &sys, false);
        let (_, c4) = launch_opts::parse_pcgw_wikitext_full("|hdr = hackable\n", &sys, false);
        let (_, c5) = launch_opts::parse_pcgw_wikitext_full("|hdr = false\n", &sys, false);
        assert!(c1.native_hdr && c2.native_hdr && c3.native_hdr && !c4.native_hdr && !c5.native_hdr);

        let gs_draft = launch_opts::parse_launch_tokens(
            "gamescope -W 3440 -H 1440 -r 175 --fullscreen -- %command% -force-vulkan",
        );
        let res_step = launch_opts::LaunchSuggestion {
            id: "arg:-screen-width".into(),
            label: "Custom Resolution".into(),
            kind: launch_opts::TokenKind::GameArg,
            default_token: "-screen-width 3440 -screen-height 1440".into(),
            description: String::new(),
            when_to_use: String::new(),
            tradeoff: None,
            source: "Detected Unity Engine".into(),
            category: launch_opts::SuggestionCategory::Tweak,
            exclusive_group: None,
            goal_affinities: vec![launch_opts::GuideGoal::Balanced],
            customizable: true,
        };
        let mut steps = vec![launch_opts::WizardStep::Single(res_step)];
        launch_opts::prune_redundant_wizard_steps(&mut steps, &gs_draft);
        assert!(steps.is_empty(), "Unity custom resolution must be pruned when Gamescope sets -W/-H");
    }

    #[test]
    fn store_browse_most_played_and_html_req_parsers() {
        let browse = r#"{"response":{"store_items":[{"appid":814380,"name":"Sekiro","is_free":false,"basic_info":{"short_description":"Carve your own path.","developers":[{"name":"FromSoftware"}]},"reviews":{"summary_filtered":{"review_count":263274,"percent_positive":95,"review_score_label":"Overwhelmingly Positive"}},"platforms":{"windows":true,"linux":false,"steam_deck_compat_category":3},"release":{"steam_release_date":1553187600},"best_purchase_option":{"final_price_in_cents":"2995","original_price_in_cents":"5990","discount_pct":50,"formatted_final_price":"CHF 29.95","formatted_original_price":"CHF 59.90"},"assets":{"asset_url_format":"steam/apps/814380/${FILENAME}","library_hero":"library_hero.jpg","library_capsule":"library_600x900.jpg","header":"header.jpg"}}]}}"#;
        let items = store::parse_store_browse_items_json(browse);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].appid, 814380);
        assert_eq!(items[0].developer, "FromSoftware");
        assert_eq!(items[0].discount_pct, 50);
        assert_eq!(items[0].review_pct, 95);
        assert_eq!(items[0].deck_badge(), Some("Deck: Verified"));
        assert!(items[0].capsule_2x3_url.contains("library_600x900.jpg"));

        let mp = r#"{"response":{"ranks":[{"rank":1,"appid":730,"peak_in_game":1207614},{"rank":2,"appid":570,"peak_in_game":756213}]}}"#;
        let ranks = store::parse_most_played_json(mp);
        assert_eq!(ranks, vec![(730, 1207614), (570, 756213)]);

        let req_html = r#"<strong>Minimum:</strong><br><ul class="bb_ul"><li><strong>OS:</strong> Windows 10 64-bit</li><li><strong>Processor:</strong> Intel Core i5-2500K</li><li><strong>Memory:</strong> 8 GB RAM</li><li><strong>Graphics:</strong> NVIDIA GeForce GTX 970</li><li><strong>Storage:</strong> 25 GB available space</li></ul>"#;
        let ledger = store::parse_steam_req_html(req_html);
        assert_eq!(ledger.len(), 5);
        assert_eq!(ledger[0], ("OS".into(), "Windows 10 64-bit".into()));
        assert_eq!(ledger[4], ("Storage".into(), "25 GB available space".into()));
    }

    #[test]
    fn shim_winedlloverrides_merges_without_clobbering_goldberg() {
        let (env_val, cleaned) = steam::merge_shim_winedlloverrides(
            r#"WINEDLLOVERRIDES="dinput8=n,b;dxgi=n,b" gamemoderun %command% -novid"#,
        );
        assert!(env_val.contains("dinput8=n,b;dxgi=n,b"));
        assert!(env_val.contains("steamclient,steamclient64=n,b;winebrowser.exe=d"));
        assert!(!cleaned.contains("WINEDLLOVERRIDES="));
        assert_eq!(cleaned, "gamemoderun %command% -novid");
    }

    #[test]
    fn valve_fps_parser_and_rig_scaling_estimator_behave_physically() {
        let cp_json = r#"{"response":{"frame_rates":[{"clusterid":"3","report_days":30,"report_count":"3104782","mean_frame_rate":33,"frame_rate_histogram":[0.6,0.3,0.8,2.3,12.4,0.0,63.2,0,0,0,0,0,20.0,0,0,0,0,0,0,0,0,0,0,0,0]},{"clusterid":"4","report_days":30,"report_count":"3238850","mean_frame_rate":36,"frame_rate_histogram":[0.1,0.2,0.4,1.8,4.4,10.5,54.9,0,0,18.6,0,0,0.05,0,0,0,0,0,8.8,0,0,0,0,0,0]}]}}"#;
        let stats = perf_est::parse_valve_framerate_stats_json(1091500, cp_json).unwrap();
        assert_eq!(stats.deck_lcd.as_ref().unwrap().mean_fps as u32, 33);
        assert_eq!(stats.deck_oled.as_ref().unwrap().mean_fps as u32, 36);
        assert_eq!(stats.deck_oled.as_ref().unwrap().dominant_fps, 30);

        let rig = perf_est::LocalRigProfile {
            gpu_name: "NVIDIA GeForce RTX 4070 SUPER".into(),
            gpu_vram_gb: 12.0,
            gpu_rel_vs_deck: perf_est::lookup_gpu_perf_vs_deck("NVIDIA GeForce RTX 4070 SUPER").0,
            gpu_matched: true,
            supports_dlss: true,
            supports_dlss_fg: true,
            supports_fsr_fg: true,
            cpu_name: "AMD Ryzen 7 7800X3D".into(),
            cpu_threads: 16,
            cpu_rel_vs_deck: perf_est::lookup_cpu_perf_vs_deck("AMD Ryzen 7 7800X3D", 16),
            ram_gb: 32.0,
            res_w: 2560,
            res_h: 1440,
            refresh_hz: 165,
            max_drive_free_gb: 450.0,
        };
        let rec = vec![
            ("Memory".into(), "16 GB RAM".into()),
            ("Graphics".into(), "RTX 2060 SUPER (8 GB)".into()),
            ("Storage".into(), "70 GB available space".into()),
        ];
        let est = perf_est::estimate_rig_performance(&rig, Some(&stats), &[], &rec);
        let low = est.native_low.unwrap();
        let high = est.native_high.unwrap();
        assert!(low >= 85 && high <= 185, "unexpected Cyberpunk 1440p band: {low}-{high}");
        assert!(est.upscaled_label.as_deref().unwrap().contains("DLSS Q"));
        assert!(est.fg_label.as_deref().unwrap().contains("DLSS FG"));
        assert_eq!(est.vram_status, perf_est::FitStatus::Ok);
        assert_eq!(est.ram_status, perf_est::FitStatus::Ok);
        assert_eq!(est.disk_status, perf_est::FitStatus::Ok);

        // Saturated light game (Hades: 98% @ 90 FPS on OLED) -> Monitor Cap
        let hades_json = r#"{"response":{"frame_rates":[{"clusterid":"4","report_days":31,"report_count":"605411","mean_frame_rate":89,"frame_rate_histogram":[0,0,0,0,0,0,0,0,0,1.1,0,0,0,0,0,0,0,0,98.3,0,0,0,0,0,0]}]}}"#;
        let hstats = perf_est::parse_valve_framerate_stats_json(1145360, hades_json).unwrap();
        let hest = perf_est::estimate_rig_performance(&rig, Some(&hstats), &[], &[]);
        assert!(hest.deck_saturated);
        assert!(hest.headline.contains("Monitor Cap"));
    }

    #[test]
    fn embedded_libmpv_plays_frame_and_unloads_cleanly() {
        if !video::is_libmpv_available_on_disk() {
            return;
        }
        let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../rune/crates/rune/tests/fixtures/rgbw.mp4");
        if !sample.is_file() {
            return;
        }
        let waker = std::sync::Arc::new(std::sync::Mutex::new(None));
        let player = video::EmbeddedVideoPlayer::start(
            2947440,
            sample.to_string_lossy().into_owned(),
            true,
            waker,
        )
        .expect("libmpv EmbeddedVideoPlayer start");

        let mut got_frame = false;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while std::time::Instant::now() < deadline {
            if let Some(rgba) = player.take_latest_frame() {
                assert_eq!(rgba.len(), (video::VIDEO_W * video::VIDEO_H * 4) as usize);
                assert!(rgba.iter().any(|&b| b != 0), "expected non-empty rendered RGBA frame");
                got_frame = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        assert!(got_frame, "expected libmpv SW render frame within 5s");
        player.toggle_pause();
        player.toggle_mute();
        std::thread::sleep(std::time::Duration::from_millis(250));
        assert!(player.status().failed.is_none());
        drop(player);
    }

    #[test]
    #[ignore]
    fn live_steam_hls_trailer_ram_benchmark() {
        fn read_pid_pss_kb(pid: &str) -> u64 {
            let txt = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup")).unwrap_or_default();
            for line in txt.lines() {
                if let Some(rest) = line.strip_prefix("Pss:") {
                    return rest.split_whitespace().next().and_then(|s| s.parse().ok()).unwrap_or(0);
                }
            }
            0
        }
        let extra = store::fetch_store_dossier(2947440, "SILENT HILL f", "CH");
        let url = extra.trailer_url.expect("expected live Steam HLS/DASH trailer URL for SILENT HILL f");
        println!("TRAILER_URL={url}");
        let pss_before = read_pid_pss_kb("self");
        let waker = std::sync::Arc::new(std::sync::Mutex::new(None));
        let player = video::EmbeddedVideoPlayer::start(2947440, url, true, waker)
            .expect("libmpv live HLS worker start");
        let child_pid = player.worker_pid().to_string();

        let mut frames = 0usize;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let mut peak_parent = pss_before;
        let mut peak_child = 0u64;
        while std::time::Instant::now() < deadline && frames < 45 {
            if let Some(rgba) = player.take_latest_frame() {
                assert_eq!(rgba.len(), (video::VIDEO_W * video::VIDEO_H * 4) as usize);
                frames += 1;
                peak_parent = peak_parent.max(read_pid_pss_kb("self"));
                peak_child = peak_child.max(read_pid_pss_kb(&child_pid));
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let st = player.status();
        drop(player);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let pss_after = read_pid_pss_kb("self");
        let child_after = read_pid_pss_kb(&child_pid);
        println!(
            "RAM_BENCH frames={frames} time={:.1}s dur={:.1}s parent_before={:.1}MB parent_peak={:.1}MB child_peak={:.1}MB parent_after={:.1}MB child_after={:.1}MB",
            st.time_pos,
            st.duration,
            pss_before as f64 / 1024.0,
            peak_parent as f64 / 1024.0,
            peak_child as f64 / 1024.0,
            pss_after as f64 / 1024.0,
            child_after as f64 / 1024.0
        );
        assert!(frames >= 5, "expected live Steam HLS trailer frames, got {frames}");
        assert_eq!(child_after, 0, "video worker process must exit completely on drop");
        assert!(
            pss_after <= pss_before + 6 * 1024,
            "parent PSS must return to baseline after drop (before={:.1}MB, after={:.1}MB)",
            pss_before as f64 / 1024.0,
            pss_after as f64 / 1024.0
        );
        assert!(
            peak_child < 95 * 1024,
            "isolated worker PSS must stay lean (< 95 MB standalone, ~75 MB shared with GUI), got {:.1} MB",
            peak_child as f64 / 1024.0
        );
    }

    #[test]
    #[ignore]
    fn live_cold_start_update_dispatch() {
        let appid = std::env::var("TEST_APPID")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(105600);
        let before = steam::poll_manifest_download_progress(appid);
        println!("BEFORE appid={appid}: {:?}", before);
        steam::dispatch_real_download_sync(appid, false, None, None, None);
        for i in 0..15 {
            let mp = steam::poll_manifest_download_progress(appid);
            println!("POLL {i}: {:?}", mp);
            if mp.state_flags == 4 && mp.bytes_downloaded >= mp.bytes_to_download {
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        let after = steam::poll_manifest_download_progress(appid);
        steam::shutdown_steam_reclaim_vram();
        assert!(
            after.state_flags == 4 || after.bytes_downloaded > before.bytes_downloaded,
            "expected real Steam update progress/completion, got {:?}",
            after
        );
    }

    #[test]
    fn shortcuts_vdf_roundtrip_writer_and_crc32_appid() {
        let exe = std::path::PathBuf::from("/games/MyIndie/game.exe");
        let id = steam::compute_steam_shortcut_appid(&exe, "My Indie");
        assert_ne!(id & 0x8000_0000, 0, "shortcut AppID must have Valve high bit set");

        let entry1 = steam::NonSteamGame {
            id,
            title: "My Indie".into(),
            exe_path: exe.clone(),
            start_dir: std::path::PathBuf::from("/games/MyIndie"),
            compat_data_path: std::path::PathBuf::from("/tmp/pfx1"),
            runtime: "GE-Proton10-4".into(),
            launch_options: "PROTON_ENABLE_NVAPI=1 %command%".into(),
            last_played: 1_700_000_000,
            from_steam_shortcuts: false,
        };
        let bytes1 = steam::upsert_steam_shortcuts_vdf_bytes(&[], &entry1);
        let parsed1 = steam::parse_steam_shortcuts_vdf(&bytes1);
        assert_eq!(parsed1.len(), 1);
        assert_eq!(parsed1[0].id, id);
        assert_eq!(parsed1[0].title, "My Indie");
        assert_eq!(parsed1[0].launch_options, "PROTON_ENABLE_NVAPI=1 %command%");

        // Upsert a second entry and verify first entry is preserved losslessly
        let exe2 = std::path::PathBuf::from("/games/Second/run.exe");
        let id2 = steam::compute_steam_shortcut_appid(&exe2, "Second Game");
        let entry2 = steam::NonSteamGame {
            id: id2,
            title: "Second Game".into(),
            exe_path: exe2,
            start_dir: std::path::PathBuf::from("/games/Second"),
            compat_data_path: std::path::PathBuf::from("/tmp/pfx2"),
            runtime: "GE-Proton10-4".into(),
            launch_options: "-dx12".into(),
            last_played: 0,
            from_steam_shortcuts: false,
        };
        let bytes2 = steam::upsert_steam_shortcuts_vdf_bytes(&bytes1, &entry2);
        let parsed2 = steam::parse_steam_shortcuts_vdf(&bytes2);
        assert_eq!(parsed2.len(), 2);
        assert!(parsed2.iter().any(|g| g.id == id && g.title == "My Indie"));
        assert!(parsed2.iter().any(|g| g.id == id2 && g.title == "Second Game"));
    }

    #[test]
    fn launch_hardener_fixes_wrapper_order_missing_command_and_dlss_caps() {
        // 1. Canonical wrapper ordering: mangohud + gamescope -> --mangoapp; prime-run/gamemoderun outer; obs-gamecapture inner
        let messed_up = "mangohud obs-gamecapture gamescope -W 3440 -H 1440 -- gamemoderun prime-run %command% -dx12";
        let toggles = launch_opts::parse_launch_tokens(messed_up);
        let composed = launch_opts::compose_launch_string(&toggles);
        assert!(
            composed.contains("prime-run gamemoderun gamescope -W 3440 -H 1440 --mangoapp -- obs-gamecapture %command% -dx12"),
            "unexpected canonical order: {composed}"
        );

        // 2. Shell cmd handles env vars WITHOUT %command% and unquoted semicolons cleanly
        let cmd = steam::build_shim_shell_cmd(
            "PROTON_ENABLE_NVAPI=1 WINEDLLOVERRIDES=d3d11=n,b;dxgi=n,b",
            r#"sh -c 'printf "%s|%s" "$PROTON_ENABLE_NVAPI" "$WINEDLLOVERRIDES"'"#,
        );
        let out = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(&cmd)
            .output()
            .expect("spawn /bin/sh");
        assert!(out.status.success(), "stderr={}", String::from_utf8_lossy(&out.stderr));
        assert_eq!(String::from_utf8_lossy(&out.stdout), "1|d3d11=n,b;dxgi=n,b");

        // 3. Proton capability validation drops unsupported DLSS_UPGRADE on old Proton & strips WAYLAND under gamescope
        let tmp = std::env::temp_dir().join("vapor-test-proton-caps");
        let _ = std::fs::create_dir_all(&tmp);
        let old_proton = tmp.join("proton");
        std::fs::write(&old_proton, "#!/usr/bin/env python3\n# PROTON_ENABLE_NVAPI\n").unwrap();
        let h_old = launch_opts::harden_launch_options_for_exec(
            "PROTON_DLSS_UPGRADE=1 PROTON_ENABLE_WAYLAND=1 gamescope -f -- %command%",
            Some(&old_proton),
            false,
            false,
        );
        assert!(!h_old.env_vars.iter().any(|(k, _)| k == "PROTON_DLSS_UPGRADE"));
        assert!(!h_old.env_vars.iter().any(|(k, _)| k == "PROTON_ENABLE_WAYLAND"));

        // Modern GE-Proton supporting DLSS_UPGRADE keeps it and auto-adds PROTON_ENABLE_NVAPI=1
        std::fs::write(
            &old_proton,
            "#!/usr/bin/env python3\n# PROTON_ENABLE_NVAPI PROTON_DLSS_UPGRADE PROTON_ENABLE_WAYLAND\n",
        )
        .unwrap();
        let h_new = launch_opts::harden_launch_options_for_exec(
            "PROTON_DLSS_UPGRADE=1 %command%",
            Some(&old_proton),
            false,
            false,
        );
        assert!(h_new.env_vars.iter().any(|(k, v)| k == "PROTON_DLSS_UPGRADE" && v == "1"));
        assert!(h_new.env_vars.iter().any(|(k, v)| k == "PROTON_ENABLE_NVAPI" && v == "1"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn ge_proton_release_parser_and_cutscene_recommender() {
        // Multi-arch GitHub release (arm64 listed first, x86_64 second): must pick x86_64 + matching sha512sum
        let gh_json = r#"{"tag_name":"GE-Proton11-16","assets":[{"browser_download_url":"https://example.com/GE-Proton11-16-arm64.tar.gz"},{"browser_download_url":"https://example.com/GE-Proton11-16-arm64.sha512sum"},{"browser_download_url":"https://example.com/GE-Proton11-16-x86_64.sha512sum"},{"browser_download_url":"https://example.com/GE-Proton11-16-x86_64.tar.gz"}]}"#;
        let rel = steam::parse_ge_proton_release_json(gh_json).unwrap();
        assert_eq!(rel.tag, "GE-Proton11-16");
        assert!(rel.tarball_url.ends_with("GE-Proton11-16-x86_64.tar.gz"));
        assert!(rel.sha512_url.as_deref().unwrap().ends_with("GE-Proton11-16-x86_64.sha512sum"));

        let runtimes = vec!["GE-Proton11-16-x86_64".into(), "Proton - Experimental".into()];
        assert!(steam::is_proton_runtime_installed("GE-Proton11-16", &runtimes));
        assert!(!steam::is_proton_runtime_installed("GE-Proton11-17", &runtimes));

        // Media Foundation / cutscene advisory recommends GE-Proton
        let rec = launch_opts::recommend_best_proton(
            false,
            None,
            &["Needs mfplat / wmp for intro cutscenes".into()],
            None,
            &runtimes,
        )
        .unwrap();
        assert_eq!(rec.preferred_runtime, "GE-Proton11-16-x86_64");
        assert!(rec.needs_ge_codecs);

        // Valve Deck Compat recommended_runtime parses and maps cleanly
        let dc_json = r#"{"success":1,"results":{"resolved_category":3,"recommended_runtime":"proton-experimental"}}"#;
        let dc = launch_opts::parse_deck_compat_json(dc_json).unwrap();
        assert_eq!(dc.recommended_runtime.as_deref(), Some("proton-experimental"));
        let rec2 = launch_opts::recommend_best_proton(false, Some(&dc), &[], None, &runtimes).unwrap();
        assert_eq!(rec2.preferred_runtime, "Proton - Experimental");

        // Windows game without explicit Deck runtime still produces a visible default recommendation
        let rec3 = launch_opts::recommend_best_proton(false, None, &[], None, &runtimes).unwrap();
        assert_eq!(rec3.preferred_runtime, "GE-Proton11-16-x86_64");
    }

    #[test]
    fn perf_est_dual_anchor_prevents_ue5_overestimate() {
        let rig = perf_est::LocalRigProfile {
            gpu_name: "NVIDIA GeForce RTX 4080".into(),
            gpu_vram_gb: 16.0,
            gpu_rel_vs_deck: perf_est::lookup_gpu_perf_vs_deck("NVIDIA GeForce RTX 4080").0,
            gpu_matched: true,
            supports_dlss: true,
            supports_dlss_fg: true,
            supports_fsr_fg: true,
            cpu_name: "AMD Ryzen 7 7800X3D".into(),
            cpu_threads: 16,
            cpu_rel_vs_deck: perf_est::lookup_cpu_perf_vs_deck("AMD Ryzen 7 7800X3D", 16),
            ram_gb: 32.0,
            res_w: 3440,
            res_h: 1440,
            refresh_hz: 175,
            max_drive_free_gb: 500.0,
        };
        let pbz_deck_json = r#"{"response":{"frame_rates":[{"clusterid":"4","report_days":30,"report_count":"15000","mean_frame_rate":35,"frame_rate_histogram":[0,0,0,0,10,20,50,20,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}]}}"#;
        let stats = perf_est::parse_valve_framerate_stats_json(999999, pbz_deck_json).unwrap();
        let rec = vec![
            ("Memory".into(), "16 GB RAM".into()),
            ("Graphics".into(), "NVIDIA GeForce RTX 4070 / AMD Radeon RX 7800 XT".into()),
        ];
        let est = perf_est::estimate_rig_performance(&rig, Some(&stats), &[], &rec);
        let low = est.native_low.unwrap();
        let high = est.native_high.unwrap();
        assert!(
            high <= 65 && low >= 30,
            "heavy UE5 title at 3440x1440 must not inflate to 120 FPS native; got {low}-{high} ({})",
            est.headline
        );
        assert!(est.fg_label.as_deref().unwrap().contains("DLSS Q + FG"));

        // Spec-only fallback (when Valve Deck telemetry isn't published yet) still produces a grounded estimate
        let est_no_deck = perf_est::estimate_rig_performance(&rig, None, &[], &rec);
        assert!(est_no_deck.native_low.is_some());
        assert!(est_no_deck.native_high.unwrap() <= 55);
    }

    #[test]
    fn shim_drm_detectors_catch_pe_past_4kb_denuvo_launchers_and_crash_logs() {
        let tmp = std::env::temp_dir().join("vapor-test-drm-inspect");
        let _ = std::fs::remove_dir_all(&tmp);
        let nested = tmp.join("Game/Binaries/Win64");
        std::fs::create_dir_all(&nested).unwrap();

        // Build minimal synthetic PE with PE header offset > 4096 bytes and a `.bind` section
        let pe_off: usize = 5120;
        let opt_sz: usize = 240;
        let mut pe = vec![0u8; pe_off + 24 + opt_sz + 40];
        pe[0..2].copy_from_slice(b"MZ");
        pe[0x3c..0x40].copy_from_slice(&(pe_off as u32).to_le_bytes());
        pe[pe_off..pe_off + 4].copy_from_slice(b"PE\0\0");
        pe[pe_off + 6..pe_off + 8].copy_from_slice(&1u16.to_le_bytes()); // 1 section
        pe[pe_off + 20..pe_off + 22].copy_from_slice(&(opt_sz as u16).to_le_bytes());
        let sec_off = pe_off + 24 + opt_sz;
        pe[sec_off..sec_off + 5].copy_from_slice(b".bind");
        let exe_path = nested.join("Game-Win64-Shipping.exe");
        std::fs::write(&exe_path, &pe).unwrap();

        assert_eq!(steam::inspect_pe_drm(&exe_path), Some("Valve SteamStub DRM"));
        let insp = steam::inspect_install_binary_and_ac(12345, "Test", &tmp, &std::collections::HashMap::new());
        assert_eq!(insp.steamstub_drm, Some("Valve SteamStub DRM"));

        // Store metadata DRM / Online-Only checks
        assert!(steam::store_meta_shim_block_reason(Some("Incorporates 3rd-party DRM: Denuvo Anti-tamper"), false).is_some());
        assert!(steam::store_meta_shim_block_reason(None, true).is_some());
        assert!(steam::store_meta_shim_block_reason(None, false).is_none());

        // Crash log failure signature detector
        assert!(steam::log_indicates_shim_drm_failure("Fatal: SteamAPI_Init() failed! Steam must be running."));
        assert!(!steam::log_indicates_shim_drm_failure("info: Clean shutdown exit code 0"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn remove_custom_mod_root_hides_folder_without_deleting_disk_files() {
        let tmp = std::env::temp_dir().join("vapor-test-rm-mod-root");
        let _ = std::fs::remove_dir_all(&tmp);
        let game_dir = tmp.join("Game");
        let custom_dir = game_dir.join("wrong_folder");
        std::fs::create_dir_all(&custom_dir).unwrap();
        let sentinel = custom_dir.join("keep_me.txt");
        std::fs::write(&sentinel, "do not delete").unwrap();

        let mut s = AppState::new();
        s.games[0].game_path = game_dir.to_string_lossy().into_owned();
        let appid = s.games[0].appid;
        s.custom_mod_roots
            .insert(appid, vec![("Wrong Folder".into(), "wrong_folder".into())]);
        let layout = mod_manager::resolve_game_mod_layout(
            appid,
            &game_dir,
            None,
            s.custom_mod_roots.get(&appid).map(Vec::as_slice).unwrap_or(&[]),
        );
        let custom_key = layout
            .roots
            .iter()
            .find(|r| r.source == mod_manager::ModRootSource::UserCustom)
            .expect("custom root resolved")
            .key
            .clone();
        s.games[0].mod_roots = layout.roots;
        s.mod_root_filter = Some(custom_key.clone());

        s.remove_custom_mod_root(&custom_key);

        assert!(
            !s.games[0].mod_roots.iter().any(|r| r.key == custom_key),
            "custom root must be removed from Vapor"
        );
        assert_eq!(s.mod_root_filter, None, "active filter must reset when removed");
        assert!(sentinel.is_file(), "files on disk MUST remain untouched");
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn host_arch_proton_matcher_and_elf_guard() {
        let gh_json = r#"{"tag_name":"GE-Proton11-16","assets":[{"browser_download_url":"https://example.com/GE-Proton11-16-aarch64.tar.gz"},{"browser_download_url":"https://example.com/GE-Proton11-16-aarch64.sha512sum"},{"browser_download_url":"https://example.com/GE-Proton11-16-x86_64.tar.gz"},{"browser_download_url":"https://example.com/GE-Proton11-16-x86_64.sha512sum"}]}"#;
        let x64 = steam::parse_ge_proton_release_json_for_arch(gh_json, "x86_64").unwrap();
        assert!(x64.tarball_url.contains("x86_64"));
        assert!(x64.sha512_url.as_deref().unwrap().contains("x86_64"));

        let arm = steam::parse_ge_proton_release_json_for_arch(gh_json, "aarch64").unwrap();
        assert!(arm.tarball_url.contains("aarch64"));
        assert!(arm.sha512_url.as_deref().unwrap().contains("aarch64"));

        // Verify ELF e_machine check catches wrong-arch wineserver inside a generically named dir
        let tmp = std::env::temp_dir().join("vapor-test-elf-arch");
        let _ = std::fs::remove_dir_all(&tmp);
        let bin_dir = tmp.join("Custom-Proton/files/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let mut fake_elf = [0u8; 20];
        fake_elf[0..4].copy_from_slice(b"\x7fELF");
        // Write the OPPOSITE e_machine to current host
        let wrong_em: u16 = if std::env::consts::ARCH == "x86_64" {
            0x00B7 // EM_AARCH64
        } else {
            0x003E // EM_X86_64
        };
        fake_elf[18..20].copy_from_slice(&wrong_em.to_le_bytes());
        std::fs::write(bin_dir.join("wineserver"), &fake_elf).unwrap();
        assert!(
            !steam::proton_dir_matches_host_arch(&tmp.join("Custom-Proton")),
            "ELF guard must reject wrong-arch wineserver"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn hyprland_monitor_parser_picks_focused_and_real_vrr_and_taskset_roundtrips() {
        let monitors_json = r#"[
            {"name":"HEADLESS-REC","width":1920,"height":1080,"refreshRate":60.0,"focused":false,"vrr":false},
            {"name":"DP-2","width":3440,"height":1440,"refreshRate":165.0,"focused":false,"vrr":false},
            {"name":"DP-3","width":3440,"height":1440,"refreshRate":175.0,"focused":true,"vrr":false,"currentFormat":"XRGB2101010"}
        ]"#;
        let (w, h, hz, hdr, vrr) = launch_opts::parse_hyprland_monitors_json(monitors_json).unwrap();
        assert_eq!((w, h, hz), (3440, 1440, 175));
        assert!(hdr);
        assert!(!vrr, "must NOT fake VRR=true just because refresh rate >= 120 Hz");

        let toggles = launch_opts::parse_launch_tokens("gamemoderun taskset -c 0-15 %command% -dx12");
        assert!(toggles.iter().any(|t| t.id == "wrap:taskset" && t.raw_token == "taskset -c 0-15"));
        let composed = launch_opts::compose_launch_string(&toggles);
        assert_eq!(composed, "gamemoderun taskset -c 0-15 %command% -dx12");
    }

    #[test]
    fn interactive_mod_archive_preview_clutter_strip_and_external_custom_folder() {
        let tmp = std::env::temp_dir().join("vapor-test-interactive-mod");
        let _ = std::fs::remove_dir_all(&tmp);
        let game_dir = tmp.join("GameDir");
        let external_target = tmp.join("ExternalModFolder");
        let src_tree = tmp.join("zip_src");
        std::fs::create_dir_all(&game_dir).unwrap();
        std::fs::create_dir_all(&external_target).unwrap();
        std::fs::create_dir_all(src_tree.join("Option A")).unwrap();
        std::fs::create_dir_all(src_tree.join("Screenshots")).unwrap();
        std::fs::write(src_tree.join("Option A/cool.pak"), b"MODDATA").unwrap();
        std::fs::write(src_tree.join("Screenshots/preview.png"), b"PNG").unwrap();
        std::fs::write(src_tree.join("README.txt"), b"hello").unwrap();

        let archive_path = tmp.join("MyMod.tar.gz");
        let tar_ok = std::process::Command::new("tar")
            .args(["-czf"])
            .arg(&archive_path)
            .arg("-C")
            .arg(&src_tree)
            .arg(".")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        assert!(tar_ok, "failed to create test archive");

        let layout = mod_manager::resolve_game_mod_layout(
            999_888,
            &game_dir,
            None,
            &[("External".into(), external_target.to_string_lossy().into_owned())],
        );
        let preview = mod_manager::prepare_mod_archive_preview(
            999_888,
            &game_dir,
            &layout,
            &archive_path,
            None,
        )
        .expect("preview should succeed");

        let pak = preview.files.iter().find(|f| f.rel_path.ends_with("cool.pak")).unwrap();
        let png = preview.files.iter().find(|f| f.rel_path.ends_with("preview.png")).unwrap();
        let readme = preview.files.iter().find(|f| f.rel_path.ends_with("README.txt")).unwrap();
        assert!(pak.selected && !pak.is_clutter);
        assert!(!png.selected && png.is_clutter);
        assert!(!readme.selected && readme.is_clutter);

        // Install ONLY cool.pak with strip_folder = Some("Option A") into EXTERNAL folder outside game_dir
        let outcome = mod_manager::install_mod_archive_selection(
            999_888,
            &game_dir,
            &preview,
            "Cool Mod",
            &[pak.rel_path.clone()],
            Some("Option A"),
            &external_target,
            "custom",
            "External",
            &external_target.to_string_lossy(),
        )
        .expect("external custom folder install must succeed");

        assert_eq!(outcome.file_count, 1);
        assert!(
            external_target.join("cool.pak").is_file(),
            "stripped file must deploy directly into external target"
        );
        assert!(!external_target.join("README.txt").exists());
        assert!(!external_target.join("Screenshots").exists());

        // Toggle off and back on to verify deploy_base lifecycle
        let mods = mod_manager::scan_game_local_mods(999_888, &game_dir, &layout);
        let entry = mods.iter().find(|m| m.name == "Cool Mod").expect("staged mod listed");
        assert!(entry.enabled);
        let after_off = mod_manager::toggle_managed_local_mod(999_888, &game_dir, entry).unwrap();
        assert!(!after_off);
        assert!(!external_target.join("cool.pak").exists());
        let _ = mod_manager::delete_managed_local_mod(999_888, &game_dir, entry);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn structured_guided_setup_cascades_display_to_hdr_and_wraps_long_tokens() {
        // 1. Long unspaced DRS token gets soft-break points for UI wrapping
        let raw = r#"DXVK_NVAPI_DRS_SETTINGS="NGX_DLSS_SR_OVERRIDE=on,NGX_DLSS_RR_OVERRIDE=on,NGX_DLSS_FG_OVERRIDE=on""#;
        let wrapped = launch_opts::format_launch_display_wrapped(raw);
        assert!(wrapped.contains(",\u{200B}"), "long comma-separated token must get soft wrap breaks");
        assert_eq!(wrapped.replace('\u{200B}', ""), raw, "stripping ZWS must recover exact raw string");

        let sys = launch_opts::SystemLaunchProfile {
            monitor_w: 3440,
            monitor_h: 1440,
            refresh_hz: 175,
            hdr_capable: true,
            vrr_capable: false,
            is_wayland: true,
            is_hybrid_gpu: false,
            is_battery_device: false,
            gpu_vendor: "NVIDIA".into(),
            has_gamescope: true,
            has_gamemode: true,
            has_mangohud: true,
            has_obs_vkcapture: false,
            has_prime_run: false,
            has_strangle: false,
            has_taskset: true,
            pcore_mask: Some("0-15".into()),
            vulkan_layers: vec![launch_opts::DiscoveredVulkanLayer {
                label: "Wayland HDR WSI".into(),
                env_key: "ENABLE_HDR_WSI".into(),
                env_val: "1".into(),
                description: "Legacy layer".into(),
            }],
            monitor_scale: 1.0,
            has_lsfg_vk: false,
            lossless_dll_path: None,
        };

        // 2. Native Wayland choice -> Step 1 is DisplayBackend, Step 2 offers PROTON_ENABLE_HDR (no ENABLE_HDR_WSI)
        let mut draft = launch_opts::parse_launch_tokens(
            "PROTON_ENABLE_WAYLAND=1 ENABLE_HDR_WSI=1 DXVK_HDR=1 %command%",
        );
        launch_opts::reconcile_dependent_toggles(&mut draft, &sys);
        assert!(
            !draft.iter().any(|t| t.enabled && t.id == "env:ENABLE_HDR_WSI"),
            "Native Wayland must disable legacy ENABLE_HDR_WSI"
        );
        assert!(
            draft.iter().any(|t| t.enabled && t.id == "env:PROTON_ENABLE_HDR"),
            "Native Wayland must upgrade active DXVK_HDR to PROTON_ENABLE_HDR"
        );

        let steps_wl = launch_opts::build_structured_wizard_steps(
            &[],
            launch_opts::GuideGoal::VisualQuality,
            &sys,
            false,
            &draft,
        );
        assert!(matches!(
            steps_wl.first(),
            Some(launch_opts::WizardStep::Choice {
                group: launch_opts::ExclusiveGroup::DisplayBackend,
                ..
            })
        ));
        assert!(matches!(
            steps_wl.get(1),
            Some(launch_opts::WizardStep::Choice {
                group: launch_opts::ExclusiveGroup::HdrMode,
                options,
                ..
            }) if options.iter().any(|o| o.id == "env:PROTON_ENABLE_HDR")
        ));
        let utils_wl = launch_opts::filter_utilities_for_draft(
            sys.optional_utilities(false, launch_opts::GuideGoal::VisualQuality),
            &draft,
            true,
            true,
        );
        assert!(!utils_wl.iter().any(|u| u.id == "wrap:gamescope" || u.id == "env:ENABLE_HDR_WSI"));

        // 3. Switching to Gamescope -> disables PROTON_ENABLE_WAYLAND & PROTON_ENABLE_HDR, adds --hdr-enabled
        let mut draft_gs = launch_opts::parse_launch_tokens(
            "PROTON_ENABLE_HDR=1 gamescope -W 3440 -H 1440 -r 175 --fullscreen -- %command%",
        );
        launch_opts::reconcile_dependent_toggles(&mut draft_gs, &sys);
        assert!(!draft_gs.iter().any(|t| t.enabled && t.id == "env:PROTON_ENABLE_HDR"));
        assert!(draft_gs.iter().any(|t| t.enabled && t.id == "env:DXVK_HDR"));
        assert!(draft_gs.iter().any(|t| t.enabled && t.id == "wrap:gamescope" && t.raw_token.contains("--hdr-enabled")));
        let steps_gs = launch_opts::build_structured_wizard_steps(
            &[],
            launch_opts::GuideGoal::VisualQuality,
            &sys,
            false,
            &draft_gs,
        );
        assert!(matches!(
            steps_gs.get(1),
            Some(launch_opts::WizardStep::Choice {
                group: launch_opts::ExclusiveGroup::HdrMode,
                options,
                ..
            }) if options.iter().any(|o| o.id == "env:DXVK_HDR") && !options.iter().any(|o| o.id == "env:PROTON_ENABLE_HDR")
        ));
    }

    #[test]
    fn mod_bisector_modal_scrolls_on_mouse_wheel() {
        let mut s = AppState::new();
        let appid = s.selected_game().appid;
        let entries: Vec<mod_manager::BisectModEntry> = (0..200)
            .map(|i| mod_manager::BisectModEntry {
                key: mod_manager::BisectModKey {
                    kind: mod_manager::BisectModKind::Local,
                    id: i as u64 + 1,
                },
                name: format!("TestMod_{i:04}"),
                name_lower: format!("testmod_{i:04}"),
                root_label: "Archives".into(),
                root_lower: "archives".into(),
                initially_enabled: true,
                suggested_pin: false,
                pin_reason: None,
                role: mod_manager::BisectModRole::ActiveHalf,
            })
            .collect();
        s.tier = ViewTier::Tier2;
        s.detail_tab = DetailTab::Workshop;
        s.active_bisect = Some(mod_manager::BisectSession::new_setup(appid, entries));
        s.mod_bisector_open = true;

        let mut rt = rune::Runtime::new(
            s,
            ui::root_view,
            (1280.0, 800.0),
            rune::Env::new(true, 1.0),
        );
        rt.frame(0.0);
        rt.frame(0.02);

        let sc = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("bisector-mod-scroll"))
            .expect("bisector-mod-scroll mounted");
        let r0_before = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("bisect-r-0"))
            .expect("bisect-r-0 mounted");
        let cx = sc.rect[0] + sc.rect[2] * 0.5;
        let cy = sc.rect[1] + sc.rect[3] * 0.5;

        // Verify on_edit did NOT set pending_bisector_scroll_reset during mount/focus sync!
        assert!(
            !rt.state.pending_bisector_scroll_reset,
            "on_edit side-effect must NEVER trigger scroll reset on commit/focus sync!"
        );

        rt.pointer_move(cx, cy);
        rt.frame(0.04);
        rt.wheel_event(rune::WheelEvent::new(0.0, -120.0).at(cx, cy));
        rt.frame(0.06);
        rt.wheel_event(rune::WheelEvent::new(0.0, -120.0).at(cx, cy));
        rt.frame(0.08);
        assert!(
            !rt.state.pending_bisector_scroll_reset,
            "scrolling must NEVER trigger pending_bisector_scroll_reset!"
        );
        let r0_after = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("bisect-r-0"));
        let moved = match r0_after {
            None => true,
            Some(ref r) => r.rect[1] < r0_before.rect[1] - 50.0,
        };
        assert!(
            moved,
            "bisector-mod-scroll did not scroll on wheel_event! before={:?} after={:?}",
            r0_before.rect,
            r0_after.map(|e| e.rect)
        );
    }

    #[test]
    fn security_lifecycle_and_launch_regressions() {
        // 1. Cold-start updates wait 15 idle polls instead of falsely completing in 3s
        assert!(!model::should_complete_download_job(
            false, false, false, false, true, 4, false, false, 0, 0, 3
        ));
        assert!(model::should_complete_download_job(
            false, false, false, false, true, 4, false, false, 0, 0, 15
        ));

        // 2. build_prioritize_download_js no longer re-enables all downloads after preempting
        let js = steam::build_prioritize_download_js(730);
        assert!(!js.contains("ovPausedForTarget"));
        assert!(js.contains("if (!pausedAny)"));

        // 3. Single normal path component validation
        assert!(steam::is_single_normal_component("GameDir"));
        for bad in ["", ".", "..", "a/b", "a\\b", "/etc", "a\0b"] {
            assert!(!steam::is_single_normal_component(bad), "should reject {bad:?}");
        }

        // 4. Complete-line log tailing holds back partial trailing lines & survives invalid UTF-8
        let log_path = std::env::temp_dir().join(format!(
            "vapor-log-tail-test-{}.log",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&log_path);
        let mut off = 0u64;
        let mut data = b"first line\n".to_vec();
        data.extend_from_slice(&[0xFF, 0xFE]);
        data.extend_from_slice(b" partial");
        std::fs::write(&log_path, &data).unwrap();
        assert_eq!(steam::read_new_complete_lines(&log_path, &mut off), vec!["first line"]);
        assert_eq!(off, 11);
        data.extend_from_slice(b" end\n");
        std::fs::write(&log_path, &data).unwrap();
        let next = steam::read_new_complete_lines(&log_path, &mut off);
        assert_eq!(next.len(), 1);
        assert!(next[0].ends_with("partial end"));
        let _ = std::fs::remove_file(&log_path);

        // 5. Lutris UTF-8 window slicing & comma-containing WINEDLLOVERRIDES
        let pad_long = "é".repeat(90); // 180 bytes -> boundary at abs-140 cuts inside a 2-byte UTF-8 char
        let pad_short = "é".repeat(40);
        let lutris_json = format!(
            r#"{{"results":[{{"name":"Test","script":{{"game":{{"exe":"g.exe"}},"system":{{"env":{{"WINEDLLOVERRIDES":"dinput8=n,b"}}}},"installer":[{{"task":{{"app":"unused","desc":"{pad_long}","name":"winetricks"}}}},{{"task":{{"app":"vcrun2019","desc":"{pad_short}","name":"winetricks"}}}}]}}}}]}}"#
        );
        let (sugs, adv) = launch_opts::parse_lutris_installers_json(&lutris_json);
        assert!(
            sugs.iter()
                .any(|s| s.id == "env:WINEDLLOVERRIDES" && s.default_token.contains("dinput8=n,b")),
            "WINEDLLOVERRIDES with comma must survive: {sugs:?}"
        );
        assert!(adv.iter().any(|a| a.contains("vcrun2019")), "adv={adv:?}");

        // 6. Shell escaping round-trip & boolean flag separation
        let rt_in = r#"MY_VAR="foo \"bar\"" %command% -fullscreen map1"#;
        let toks = launch_opts::parse_launch_tokens(rt_in);
        assert!(toks.iter().any(|t| t.id == "env:MY_VAR" && t.raw_token == r#"MY_VAR="foo \"bar\"""#));
        assert!(toks.iter().any(|t| t.id == "arg:-fullscreen" && t.raw_token == "-fullscreen"));
        assert!(toks.iter().any(|t| t.raw_token == "map1"));
        assert_eq!(
            launch_opts::compose_launch_string(&toks),
            r#"MY_VAR="foo \"bar\"" %command% -fullscreen map1"#
        );

        // 7. PROTON_NO_FSYNC and PROTON_NO_ESYNC coexist; DXVK_HDR=0 does not infer HdrMode
        assert_eq!(
            launch_opts::infer_exclusive_group(
                launch_opts::TokenKind::EnvVar,
                "env:PROTON_NO_FSYNC",
                "PROTON_NO_FSYNC=1"
            ),
            None
        );
        assert_eq!(
            launch_opts::infer_exclusive_group(
                launch_opts::TokenKind::EnvVar,
                "env:PROTON_NO_ESYNC",
                "PROTON_NO_ESYNC=1"
            ),
            None
        );
        assert_eq!(
            launch_opts::infer_exclusive_group(
                launch_opts::TokenKind::EnvVar,
                "env:DXVK_HDR",
                "DXVK_HDR=0"
            ),
            None
        );

        // 8. Hyprland monitor description containing "HDR" must not falsely report HDR=true
        let mon_json = r#"[{"name":"DP-1","description":"LG UltraGear HDR","width":2560,"height":1440,"refreshRate":144.0,"focused":true,"vrr":false,"currentFormat":"XRGB8888"}]"#;
        let (_, _, _, hdr, _, _) =
            launch_opts::parse_hyprland_monitors_with_scale(mon_json).unwrap();
        assert!(!hdr);

        // 9. UTF-8 safe runtime label truncation
        let truncated = ui::truncate_runtime_label("Proton-Experimental-日本語テスト", 20);
        assert!(truncated.ends_with('…'));
        assert_eq!(truncated.chars().count(), 20);
    }
}
