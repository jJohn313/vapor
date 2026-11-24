pub mod tier1;
pub mod tier2;
pub mod top_bar;

use crate::model::{AppState, ViewTier};
use crate::theme::{palette, typo};
use rune::{Cx, El, el, row, text};

pub fn root_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let stage = match s.tier {
        ViewTier::Tier1 => tier1::view(s),
        ViewTier::Tier2 => tier2::view(s),
    };

    let mut root = el()
        .key("steam-rust-root")
        .w_full()
        .h_full()
        .fill(palette::BG)
        .child(stage);

    if let Some((msg, _)) = &s.status_toast {
        let toast = row()
            .key("status-toast")
            .pin(None, None, Some(22.0), Some(18.0))
            .px(14.0)
            .py(9.0)
            .gap(8.0)
            .center_y()
            .radius(10.0)
            .fill(palette::SURFACE)
            .border(1.0, palette::HERO_BLUE.alpha(0.45))
            .backdrop_blur(12.0)
            .child(
                el().size(7.0, 7.0)
                    .radius(4.0)
                    .fill(palette::HERO_BLUE),
            )
            .child(text(msg.clone()).font(typo::MONO_SM).color(palette::TEXT));
        root = root.child(toast);
    }

    root
}
