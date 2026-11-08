//! 枝叶与小丘标志:两个透明图层共用画布,小圆果单独着色。

use gpui::*;

use crate::{assets, theme};

/// 固定画布为 5:3,从高度派生宽度,避免两处品牌展示各自拉伸图形。
pub(crate) const fn width(height: f32) -> f32 {
    height / 3. * 5.
}

/// GPUI 的 SVG 只取覆盖率,双色必须分层上色;两层填满同一个盒子才能精确重合。
pub(crate) fn mark(height: f32, colors: &theme::Palette) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .w(px(width(height)))
        .h(px(height))
        .child(
            svg()
                .path(assets::LOGO)
                .size_full()
                .text_color(rgb(colors.logo_ink)),
        )
        .child(
            div().absolute().inset_0().child(
                svg()
                    .path(assets::LOGO_ACCENT)
                    .size_full()
                    .text_color(rgb(colors.logo_accent_ink)),
            ),
        )
}
