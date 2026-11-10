//! 输入卡上方的品牌组合:枝叶与小丘 Logo 在左、标语「让想法，自然生长」在右。

use gpui::*;

use crate::{logo, theme};

/// 标语用系统字体渲染,不转成路径画进 SVG:汉字回退到系统的中文字体(微软雅黑等),
/// 它的字形不能随应用分发;系统渲染小字也比栅格化的路径清楚。
const MOTTO: &str = "让想法，自然生长";
const MOTTO_SIZE: f32 = 26.;

/// 标志包含留白,30px 画布中的枝叶墨迹与 26px 标语相近;宽度由共同画布比例派生。
pub(crate) const LOGO_H: f32 = 30.;
const GAP: f32 = 10.;

pub fn wordmark(colors: &theme::Palette) -> impl IntoElement {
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
                logo::growing_mark(LOGO_H, colors).debug_selector(|| "aster-wordmark-logo".into()),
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

#[cfg(test)]
mod tests {
    use super::LOGO_H;
    use crate::assets::{
        Embedded, LOGO, LOGO_ACCENT, LOGO_GROUND, LOGO_LEAVES_FAR, LOGO_LEAVES_NEAR, LOGO_STEM,
    };
    use crate::logo;

    /// 静态与生长图层共用画布,在字标处缩小后保持比例,不裁切也不互相错位。
    #[test]
    fn the_logo_layers_share_a_proportional_canvas() {
        let sizes = [
            LOGO,
            LOGO_ACCENT,
            LOGO_GROUND,
            LOGO_STEM,
            LOGO_LEAVES_NEAR,
            LOGO_LEAVES_FAR,
        ]
        .map(|path| {
            let file = Embedded::get(path).expect("Logo 资源必须存在");
            resvg::usvg::Tree::from_data(&file.data, &resvg::usvg::Options::default())
                .expect("Logo SVG 应可栅格化")
                .size()
        });
        assert!(sizes.iter().all(|size| *size == sizes[0]));
        let width = logo::width(LOGO_H);
        assert_eq!(sizes[0].width() * LOGO_H, sizes[0].height() * width);
        assert!(width.fract() == 0. && LOGO_H.fract() == 0.);
    }
}
