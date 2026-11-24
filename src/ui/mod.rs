pub mod tier1;
pub mod tier2;
pub mod top_bar;

use crate::model::{AppState, ViewTier};
use crate::theme::{palette, typo};
use rune::{Cx, El, el, row, text};

pub fn root_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let gp = s.selected_game().palette;
    let stage = match s.tier {
        ViewTier::Tier1 => tier1::view(s),
        ViewTier::Tier2 => tier2::view(s),
    };

    let mut root = el()
        .key("steam-rust-root")
        .w_full()
        .h_full()
        .fill(gp.bg_deep)
        .child(stage);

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
            .child(el().size(7.0, 7.0).radius(4.0).fill(gp.accent))
            .child(text(msg.clone()).font(typo::MONO_SM).color(palette::TEXT));
        root = root.child(toast);
    }

    root
}
