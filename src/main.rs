mod art;
mod model;
mod theme;
mod ui;

use model::{AppState, ViewTier};
use rune::{AppSpec, Key, KeyEvent, Tx};

fn on_poll(s: &mut AppState, t: f64, _tx: &mut Tx) -> bool {
    s.tick(t)
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // Let active text inputs keep typing keys except Escape
    if tx.focused().is_some() && !matches!(ev.key, Key::Escape) {
        return false;
    }

    match ev.key {
        Key::Escape => {
            if s.editing_launch_opts {
                s.editing_launch_opts = false;
            } else if s.proton_picker_open {
                s.proton_picker_open = false;
            } else if s.workshop_drawer_open {
                s.workshop_drawer_open = false;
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
        ("tier2", |s| s.open_tier2(0)),
        ("downloading", |s| {
            s.enqueue_download(1); // ELDEN RING -> current
            s.enqueue_download(2); // Terraria   -> #1 (+1)
            s.enqueue_download(5); // Hades      -> #2 (+2)
            if let Some(front) = s.download_queue.front_mut() {
                front.downloaded_mb = front.total_mb * 0.44;
            }
            s.select_game(1);
        }),
        ("tier2-downloading", |s| {
            s.enqueue_download(1);
            s.enqueue_download(2);
            if let Some(front) = s.download_queue.front_mut() {
                front.downloaded_mb = front.total_mb * 0.62;
            }
            s.open_tier2(2);
        }),
    ];

    rune::run(AppSpec::<AppState> {
        min_size: Some((860.0, 560.0)),
        scenes,
        poll: Some(on_poll),
        on_key: Some(on_key),
        ..AppSpec::new("Steam Rust", (1180.0, 740.0), AppState::new, ui::root_view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn download_queue_positions_and_completion_flow() {
        let mut s = AppState::new();
        // Index 1 = ELDEN RING (UpdateRequired), Index 2 = Terraria (UpdateRequired)
        s.enqueue_download(1);
        s.enqueue_download(2);

        assert_eq!(s.queue_position(s.games[1].appid), Some(0)); // "current"
        assert_eq!(s.queue_position(s.games[2].appid), Some(1)); // "#1"
        assert_eq!(s.download_queue.len(), 2);

        // Advance past completion of first job
        s.download_queue.front_mut().unwrap().downloaded_mb = 2000.0;
        s.tick(1.0);
        assert_eq!(s.queue_position(s.games[1].appid), None);
        assert_eq!(s.queue_position(s.games[2].appid), Some(0)); // Terraria promoted to "current"
    }

    #[test]
    fn tier1_to_tier2_shared_hero_expands_and_returns() {
        let mut rt = Runtime::new(AppState::new(), ui::root_view, (1180.0, 740.0), Env::new(true, 1.0));
        rt.frame(0.0);
        let hero_t1 = rt.presented("hero-814380").expect("tier1 hero exists").0;
        assert!(hero_t1[2] < 900.0 && hero_t1[3] < 300.0, "tier1 banner compact: {hero_t1:?}");

        rt.update(|s, _| s.open_tier2(0));
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let hero_t2 = rt.presented("hero-814380").expect("tier2 hero exists").0;
        assert!(hero_t2[2] > 1100.0 && hero_t2[3] > 700.0, "tier2 hero fills window: {hero_t2:?}");

        rt.update(|s, _| s.back_to_tier1());
        for _ in 0..90 {
            rt.frame(1.0 / 60.0);
        }
        let hero_back = rt.presented("hero-814380").expect("returned to tier1").0;
        assert!(hero_back[3] < 300.0, "returned to banner height: {hero_back:?}");
    }
}
