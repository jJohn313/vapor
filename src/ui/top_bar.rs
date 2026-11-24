use crate::model::{AppState, format_eta};
use crate::theme::{palette, typo};
use rune::{El, Spring, col, el, row, spacer, text};

/// Compact top strip rendered across BOTH Tier 1 and Tier 2 whenever a download
/// queue or an active game session is present. Zero extra download pages.
pub fn top_strip(s: &AppState) -> Option<El> {
    if s.download_queue.is_empty() && s.active_session.is_none() {
        return None;
    }

    let mut bar = col().key("global-top-strip").w_full().gap(6.0);

    if let Some(job) = s.download_queue.front() {
        let pct = job.progress();
        let queued_after = s.download_queue.len().saturating_sub(1);
        let action_word = if job.is_install { "INSTALLING" } else { "UPDATING" };
        let pct_label = format!("{:>4.1}%", pct * 100.0);
        let speed_label = format!(
            "{:.0} / {:.0} MB  ·  {:.1} MB/s  ·  ETA {}",
            job.downloaded_mb.min(job.total_mb),
            job.total_mb,
            job.speed_mb_s,
            format_eta(job.eta_seconds())
        );

        let track_w = 240.0;
        let fill_w = (track_w * pct).clamp(4.0, track_w);

        let mut dl_row = row()
            .key("download-strip")
            .w_full()
            .h(42.0)
            .px(14.0)
            .gap(12.0)
            .center_y()
            .radius(10.0)
            .fill(palette::SURFACE_GLASS)
            .border(1.0, palette::DOWNLOAD_CYAN.alpha(0.42))
            .backdrop_blur(14.0)
            .child(
                row()
                    .px(7.0)
                    .py(3.0)
                    .radius(5.0)
                    .fill(palette::DOWNLOAD_CYAN_BG)
                    .center_y()
                    .gap(6.0)
                    .child(el().size(6.0, 6.0).radius(3.0).fill(palette::DOWNLOAD_CYAN))
                    .child(text(action_word).font(typo::BADGE).color(palette::DOWNLOAD_CYAN)),
            )
            .child(
                text(job.title.clone())
                    .font(typo::ROW_TITLE_ACTIVE)
                    .color(palette::TEXT)
                    .truncate(),
            )
            .child(
                el().key("dl-track")
                    .w(track_w)
                    .h(6.0)
                    .radius(3.0)
                    .fill(palette::BORDER)
                    .clip_rounded(3.0)
                    .child(
                        el().key("dl-fill")
                            .w(fill_w)
                            .h(6.0)
                            .radius(3.0)
                            .fill(palette::DOWNLOAD_CYAN)
                            .motion(Spring::new(0.35, 0.22)),
                    ),
            )
            .child(text(pct_label).font(typo::BADGE).color(palette::DOWNLOAD_CYAN))
            .child(text(speed_label).font(typo::MONO_SM).color(palette::TEXT_SECONDARY))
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

        dl_row = dl_row.child(
            row()
                .key("dl-cancel")
                .px(8.0)
                .py(4.0)
                .radius(6.0)
                .hover(palette::DANGER_RED_BG)
                .press(palette::SURFACE_PRESS)
                .on_press(|s: &mut AppState| s.cancel_current_download())
                .child(text("×").font(typo::BUTTON).color(palette::TEXT_SECONDARY)),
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
            .px(14.0)
            .gap(12.0)
            .center_y()
            .radius(10.0)
            .fill(palette::SURFACE_GLASS)
            .border(1.0, palette::STATUS_GREEN.alpha(0.45))
            .backdrop_blur(14.0)
            .child(el().size(7.0, 7.0).radius(4.0).fill(palette::STATUS_GREEN))
            .child(text("RUNNING").font(typo::BADGE).color(palette::STATUS_GREEN))
            .child(text(sess.title.clone()).font(typo::ROW_TITLE_ACTIVE).color(palette::TEXT))
            .child(
                text(format!(
                    "{}  ·  PID {}  ·  {:.1} GB VRAM  ·  {:02}:{:02}",
                    sess.engine_label,
                    sess.pid,
                    sess.vram_mb as f32 / 1024.0,
                    mins,
                    rem
                ))
                .font(typo::MONO_SM)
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
                    .child(text("Terminate").font(typo::BADGE).color(palette::TEXT)),
            );
        bar = bar.child(session_row);
    }

    Some(bar)
}
