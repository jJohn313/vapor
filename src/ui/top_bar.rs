use crate::icons::{self, svg};
use crate::model::{AppState, format_eta};
use crate::theme::{palette, typo};
use rune::{El, Spring, col, el, row, spacer, text};

/// Sleek floating top bar rendered across both Library and Detail views
/// whenever a download queue or an active game session is present.
/// Uses pure vector SVG icons (zero emojis).
pub fn top_strip(s: &AppState) -> Option<El> {
    if s.download_queue.is_empty() && s.active_session.is_none() {
        return None;
    }

    let gp = s.selected_game().palette;
    let mut bar = col().key("global-top-strip").w_full().gap(6.0);

    if let Some(job) = s.download_queue.front() {
        let manifest_prog = (s.workshop_sync_appid == Some(job.appid))
            .then_some(s.workshop_sync_manifests)
            .flatten()
            .filter(|(_, tot)| *tot > 0);
        let pct = match manifest_prog {
            Some((done, tot)) => (done as f32 / tot as f32).clamp(0.0, 1.0),
            None => job.progress(),
        };
        let queued_after = s.download_queue.len().saturating_sub(1);
        let paused = s.downloads_paused;

        let (state_word, state_color, state_bg) = if paused {
            ("PAUSED", palette::UPDATE_AMBER, palette::UPDATE_AMBER_BG)
        } else if manifest_prog.is_some() {
            ("MANIFESTS", gp.primary, gp.accent_soft)
        } else if job.is_move {
            ("MOVING", palette::UPDATE_AMBER, palette::UPDATE_AMBER_BG)
        } else if job.is_verify {
            ("VERIFYING", gp.primary, gp.accent_soft)
        } else if job.is_install {
            ("INSTALLING", gp.primary, gp.accent_soft)
        } else {
            ("UPDATING", gp.primary, gp.accent_soft)
        };

        let pct_label = if manifest_prog.is_some() || job.total_mb > 0.0 || job.pct_override.is_some() {
            format!("{:>4.1}%", pct * 100.0)
        } else {
            "…".to_string()
        };
        let speed_label = if let Some((done, tot)) = manifest_prog {
            if paused {
                format!("{done} / {tot} manifests  ·  Paused")
            } else if job.speed_mb_s > 0.05 {
                format!("{done} / {tot} manifests  ·  {:.1} MB/s", job.speed_mb_s)
            } else {
                format!("{done} / {tot} manifests")
            }
        } else if paused {
            format!(
                "{:.0} / {:.0} MB  ·  Paused",
                job.downloaded_mb.min(job.total_mb),
                job.total_mb
            )
        } else if job.speed_mb_s > 0.05 {
            let eta_s = job.eta_seconds();
            if eta_s > 0 {
                format!(
                    "{:.0} / {:.0} MB  ·  {:.1} MB/s  ·  {}",
                    job.downloaded_mb.min(job.total_mb),
                    job.total_mb,
                    job.speed_mb_s,
                    format_eta(eta_s)
                )
            } else {
                format!(
                    "{:.0} / {:.0} MB  ·  {:.1} MB/s",
                    job.downloaded_mb.min(job.total_mb),
                    job.total_mb,
                    job.speed_mb_s
                )
            }
        } else if job.disc_mb_s > 0.1 {
            format!(
                "{:.0} / {:.0} MB  ·  {} ({:.1} MB/s disk)",
                job.downloaded_mb.min(job.total_mb),
                job.total_mb,
                job.phase,
                job.disc_mb_s
            )
        } else if job.total_mb > 0.0 {
            format!(
                "{:.0} / {:.0} MB  ·  {}",
                job.downloaded_mb.min(job.total_mb),
                job.total_mb,
                job.phase
            )
        } else {
            job.phase.clone()
        };

        let track_w = 220.0;
        let fill_w = (track_w * pct).clamp(4.0, track_w);

        let mut dl_row = row()
            .key("download-strip")
            .w_full()
            .h(42.0)
            .px(16.0)
            .gap(12.0)
            .center_y()
            .radius(11.0)
            .fill(gp.glass_strong)
            .border_gradient(1.0, state_color.alpha(0.55), gp.secondary.alpha(0.35))
            .backdrop_blur(16.0)
            .child(
                row()
                    .px(8.0)
                    .py(3.0)
                    .radius(6.0)
                    .fill(state_bg)
                    .center_y()
                    .gap(6.0)
                    .child(svg(&icons::DOWNLOAD, 11.0, state_color))
                    .child(text(state_word).font(typo::BADGE).color(state_color)),
            )
            .child(
                text(job.title.clone())
                    .font(typo::ROW_TITLE_ACTIVE)
                    .color(palette::TEXT)
                    .truncate()
                    .min_w(80.0),
            )
            .child(
                el().key("dl-track")
                    .w(track_w)
                    .h(5.0)
                    .radius(3.0)
                    .fill(palette::HAIRLINE)
                    .clip_rounded(3.0)
                    .child(
                        el().key("dl-fill")
                            .w(fill_w)
                            .h(5.0)
                            .radius(3.0)
                            .fill(state_color)
                            .motion(Spring::new(0.35, 0.22)),
                    ),
            )
            .child(text(pct_label).font(typo::BADGE).color(state_color))
            .child(
                text(speed_label)
                    .font(typo::MONO_SM)
                    .color(palette::TEXT_SECONDARY)
                    .truncate(),
            )
            .child(spacer());

        if queued_after > 0 {
            dl_row = dl_row.child(
                row()
                    .key("queue-plus-badge")
                    .px(9.0)
                    .py(4.0)
                    .radius(999.0)
                    .fill(palette::UPDATE_AMBER_BG)
                    .border(1.0, palette::UPDATE_AMBER.alpha(0.55))
                    .child(
                        text(format!("+{queued_after}"))
                            .font(typo::BADGE)
                            .color(palette::UPDATE_AMBER),
                    ),
            );
        }

        // Live CDN Download Region pill (1-click opens region switcher without interrupting download)
        let region_lbl = s.download_region_label();
        dl_row = dl_row
            .child(
                row()
                    .key("dl-region-pill")
                    .px(9.0)
                    .py(5.0)
                    .gap(5.0)
                    .center_y()
                    .radius(6.0)
                    .fill(palette::HOVER_WHITE)
                    .border(1.0, palette::HAIRLINE_SOFT)
                    .hover(gp.accent_soft)
                    .on_press(|s: &mut AppState| s.account_modal_open = true)
                    .child(svg(&icons::GLOBE, 10.0, gp.primary))
                    .child(
                        text(region_lbl)
                            .font(typo::MONO_SM)
                            .color(palette::TEXT_SECONDARY)
                            .truncate(),
                    ),
            )
            .child(
                row()
                    .key("dl-pause-resume")
                    .px(10.0)
                    .py(5.0)
                    .gap(6.0)
                    .center_y()
                    .radius(6.0)
                    .fill(palette::HOVER_WHITE)
                    .hover(gp.accent_soft)
                    .press(palette::PRESS_WHITE)
                    .on_press(|s: &mut AppState| s.toggle_pause_downloads())
                    .child(svg(
                        if paused { &icons::PLAY } else { &icons::PAUSE },
                        11.0,
                        palette::TEXT,
                    ))
                    .child(
                        text(if paused { "Resume" } else { "Pause" })
                            .font(typo::BADGE)
                            .color(palette::TEXT),
                    ),
            )
            .child(
                row()
                    .key("dl-cancel")
                    .padding(6.0)
                    .radius(6.0)
                    .hover(palette::DANGER_RED_BG)
                    .press(palette::PRESS_WHITE)
                    .on_press(|s: &mut AppState| s.cancel_current_download())
                    .child(svg(&icons::CLOSE, 12.0, palette::TEXT_SECONDARY)),
            );

        bar = bar.child(dl_row);
    }

    if let Some(sess) = &s.active_session {
        let secs = sess.elapsed_secs as u32;
        let mins = secs / 60;
        let rem = secs % 60;
        let session_row = row()
            .key("active-session-strip")
            .w_full()
            .h(38.0)
            .px(16.0)
            .gap(12.0)
            .center_y()
            .radius(11.0)
            .fill(gp.glass_strong)
            .border(1.0, palette::PLAYABLE_GREEN.alpha(0.45))
            .backdrop_blur(16.0)
            .child(svg(&icons::DOT, 10.0, palette::PLAYABLE_GREEN))
            .child(text("ACTIVE").font(typo::BADGE).color(palette::PLAYABLE_GREEN))
            .child(
                text(sess.title.clone())
                    .font(typo::ROW_TITLE_ACTIVE)
                    .color(palette::TEXT)
                    .truncate()
                    .min_w(80.0),
            )
            .child(
                text(if sess.vram_mb > 0 {
                    format!(
                        "{}  ·  PID {}  ·  {:.1} GB VRAM  ·  {:02}:{:02}",
                        sess.engine_label,
                        sess.pid,
                        sess.vram_mb as f32 / 1024.0,
                        mins,
                        rem
                    )
                } else {
                    format!(
                        "{}  ·  PID {}  ·  {:02}:{:02}",
                        sess.engine_label, sess.pid, mins, rem
                    )
                })
                .font(typo::MONO_SM)
                .truncate()
                .color(palette::TEXT_SECONDARY),
            )
            .child(spacer())
            .child(
                row()
                    .key("terminate-session")
                    .px(10.0)
                    .py(4.0)
                    .radius(6.0)
                    .fill(palette::DANGER_RED_BG)
                    .border(1.0, palette::DANGER_RED.alpha(0.5))
                    .hover(palette::DANGER_RED.alpha(0.45))
                    .on_press(|s: &mut AppState| s.terminate_session())
                    .child(text("Stop").font(typo::BADGE).color(palette::TEXT)),
            );
        bar = bar.child(session_row);
    }

    Some(bar)
}
