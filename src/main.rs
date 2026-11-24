mod art;
mod model;
mod theme;
mod ui;

use model::{AppState, DetailTab, ViewTier};
use rune::{AppSpec, Key, KeyEvent, Tx};

fn on_poll(s: &mut AppState, t: f64, _tx: &mut Tx) -> bool {
    s.tick(t)
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if tx.focused().is_some() && !matches!(ev.key, Key::Escape) {
        return false;
    }

    match ev.key {
        Key::Escape => {
            if s.editing_launch_opts {
                s.editing_launch_opts = false;
            } else if s.proton_picker_open {
                s.proton_picker_open = false;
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

fn main() {
    let scenes: &[(&str, fn(&mut AppState))] = &[
        ("tier1", |_| {}),
        ("tier1-cyberpunk", |s| s.select_game(4)),
        ("downloading", |s| {
            s.enqueue_download(1); // ELDEN RING -> current
            s.enqueue_download(2); // Terraria   -> #1
            s.enqueue_download(8); // Ready or Not -> #2
            if let Some(front) = s.download_queue.front_mut() {
                front.downloaded_mb = front.total_mb * 0.44;
            }
            s.select_game(1);
        }),
        ("tier2", |s| s.open_tier2(0)),
        ("tier2-workshop", |s| {
            s.open_tier2(0);
            s.detail_tab = DetailTab::Workshop;
        }),
    ];

    rune::run(AppSpec::<AppState> {
        min_size: Some((920.0, 600.0)),
        scenes,
        poll: Some(on_poll),
        on_key: Some(on_key),
        ..AppSpec::new("Steam Rust", (1240.0, 760.0), AppState::new, ui::root_view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn download_queue_pause_and_completion_flow() {
        let mut s = AppState::new();
        s.enqueue_download(1);
        s.enqueue_download(2);

        assert_eq!(s.queue_position(s.games[1].appid), Some(0));
        assert_eq!(s.queue_position(s.games[2].appid), Some(1));

        // While paused, tick does not advance bytes
        s.toggle_pause_downloads();
        assert!(s.downloads_paused);
        s.tick(0.5);
        s.tick(1.0);
        assert_eq!(s.download_queue.front().unwrap().downloaded_mb, 0.0);

        // Resume and complete first job
        s.toggle_pause_downloads();
        s.download_queue.front_mut().unwrap().downloaded_mb = 5000.0;
        s.tick(1.2);
        assert_eq!(s.queue_position(s.games[1].appid), None);
        assert_eq!(s.queue_position(s.games[2].appid), Some(0));
    }

    #[test]
    fn tier1_to_tier2_shared_hero_expands_and_returns() {
        let mut rt = Runtime::new(
            AppState::new(),
            ui::root_view,
            (1240.0, 760.0),
            Env::new(true, 1.0),
        );
        rt.frame(0.0);
        let hero_t1 = rt.presented("hero-814380").expect("tier1 hero exists").0;
        assert!(
            hero_t1[2] < 1000.0 && hero_t1[3] < 420.0,
            "tier1 banner stage: {hero_t1:?}"
        );

        rt.update(|s, _| s.open_tier2(0));
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let hero_t2 = rt.presented("hero-814380").expect("tier2 hero exists").0;
        assert!(
            hero_t2[2] > 1180.0 && hero_t2[3] > 700.0,
            "tier2 hero fills window: {hero_t2:?}"
        );

        rt.update(|s, _| s.back_to_tier1());
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let hero_back = rt.presented("hero-814380").expect("returned to tier1").0;
        assert!(
            hero_back[3] < 420.0,
            "returned to banner height: {hero_back:?}"
        );
    }
}
