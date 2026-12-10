//! 输入卡上方的品牌组合：彩色标志在左，标语「让想法，自然生长」在右。

use gpui::*;

use crate::{logo, theme};

/// 标语用系统字体渲染,不转成路径画进 SVG:汉字回退到系统的中文字体(微软雅黑等),
/// 它的字形不能随应用分发;系统渲染小字也比栅格化的路径清楚。
const MOTTO: &str = "让想法，自然生长";
const MOTTO_SIZE: f32 = 26.;

pub(crate) const LOGO_W: f32 = 50.;
pub(crate) const LOGO_H: f32 = 30.;
const GAP: f32 = 10.;

pub fn wordmark(colors: &theme::Palette, window: &Window) -> impl IntoElement {
    div().flex().w_full().justify_center().child(
        div()
            // 测试要量它与输入卡的净距和对齐(见 `app/tests/input_card.rs`)。
            .debug_selector(|| "aster-wordmark".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(GAP))
            .text_color(rgb(colors.wordmark_ink))
            .child(
                div()
                    .debug_selector(|| "aster-wordmark-logo".into())
                    .relative()
                    .flex_none()
                    .w(px(LOGO_W))
                    .h(px(LOGO_H))
                    // 方形图像的透明留白不占用字标行高。
                    .child(
                        logo::image(px(LOGO_W), window)
                            .absolute()
                            .left_0()
                            .top(px((LOGO_H - LOGO_W) / 2.)),
                    ),
            )
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(px(MOTTO_SIZE))
                    // 行盒与 Logo 同高,整组高度不随字体的行距变。
                    .line_height(px(LOGO_H))
                    // 常规字重,不用粗体:粗体在真机上用户嫌难看。
                    .font_weight(FontWeight::NORMAL)
                    .child(MOTTO),
            ),
    )
}
