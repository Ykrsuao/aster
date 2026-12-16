//! 主窗口顶带单色标志的图像入口。

use gpui::*;
use gpui_component::Theme;

use crate::assets::{HEADER_LOGO, HEADER_LOGO_DARK};

pub(crate) fn header_asset(cx: &App) -> &'static str {
    if Theme::global(cx).is_dark() {
        HEADER_LOGO_DARK
    } else {
        HEADER_LOGO
    }
}

pub(crate) fn header_image(side: Pixels, window: &Window, cx: &App) -> Img {
    let asset = header_asset(cx);
    let physical_side = (f32::from(side) * window.scale_factor()).round() as u32;
    img(format!("{asset}#{physical_side}"))
        .size(side)
        .flex_shrink_0()
}
