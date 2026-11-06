//! 输入卡上方的品牌组合:羚羊 Logo 在左、标语「于瞬息见无穷」在右。

use gpui::*;

use crate::assets::WORDMARK_ANTELOPE;
use crate::theme;

/// 标语用系统字体渲染,不转成路径画进 SVG:汉字回退到系统的中文字体(微软雅黑等),
/// 它的字形不能随应用分发;系统渲染小字也比栅格化的路径清楚。
const MOTTO: &str = "于瞬息见无穷";
const MOTTO_SIZE: f32 = 26.;

/// 羚羊绘制盒,与 `assets/wordmark-antelope.svg` 的画布同尺寸、都是整像素(本文件的测试守)。
///
/// 比标语汉字的墨迹(26px 字在真机上量得 26 行)高 2px:与汉字等高时羚羊看着偏小。两者
/// 在同高的行盒里各自居中,墨重心实测只差 0.3px,不另加补偿。羚羊是 15:17,按这个高度
/// 宽度不是整像素,所以另画一张整像素画布,不拿顶栏 Logo 直接套盒子:GPUI 按盒宽等比
/// 栅格化 SVG,盒子与画布比例不同时,栅格高度被截成整数,羚羊的尾巴会被裁掉一截。
pub(crate) const ANTELOPE_W: f32 = 25.;
pub(crate) const ANTELOPE_H: f32 = 28.;
const GAP: f32 = 10.;

pub fn wordmark() -> impl IntoElement {
    div().flex().w_full().justify_center().child(
        div()
            // 测试要量它与输入卡的净距和对齐(见 `app/tests/input_card.rs`)。
            .debug_selector(|| "atlas-wordmark".into())
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(GAP))
            .text_color(rgb(theme::WORDMARK_INK))
            .child(
                svg()
                    .debug_selector(|| "atlas-wordmark-antelope".into())
                    .path(WORDMARK_ANTELOPE)
                    .flex_shrink_0()
                    .w(px(ANTELOPE_W))
                    .h(px(ANTELOPE_H))
                    // `svg()` 只取覆盖率、按自己样式里的颜色上色,不继承外层。
                    .text_color(rgb(theme::WORDMARK_INK)),
            )
            .child(
                div()
                    .whitespace_nowrap()
                    .text_size(px(MOTTO_SIZE))
                    // 行盒与羚羊同高,整组高度就是羚羊高,不随字体的行距变。
                    .line_height(px(ANTELOPE_H))
                    // 常规字重,不用粗体:粗体在真机上用户嫌难看。
                    .font_weight(FontWeight::NORMAL)
                    .child(MOTTO),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::{ANTELOPE_H, ANTELOPE_W};
    use crate::assets::{Embedded, LOGO, WORDMARK_ANTELOPE};

    fn svg(path: &str) -> String {
        let file = Embedded::get(path).expect("资源必须存在");
        String::from_utf8(file.data.into_owned()).expect("svg 不是 UTF-8")
    }

    /// `open` 第一次出现之后、到 `close` 之前的那段。
    fn between<'a>(text: &'a str, open: &str, close: char) -> &'a str {
        let start = text.find(open).unwrap_or_else(|| panic!("缺 {open}")) + open.len();
        let len = text[start..]
            .find(close)
            .unwrap_or_else(|| panic!("{open} 没闭合"));
        &text[start..start + len]
    }

    /// 画布就是绘制盒,两边都是整像素。理由见 [`ANTELOPE_W`]。
    #[test]
    fn the_antelope_box_is_its_canvas() {
        assert_eq!(
            between(&svg(WORDMARK_ANTELOPE), r#"viewBox=""#, '"'),
            format!("0 0 {ANTELOPE_W} {ANTELOPE_H}"),
            "画布与绘制盒 {ANTELOPE_W}×{ANTELOPE_H} 不同"
        );
        assert!(ANTELOPE_W.fract() == 0. && ANTELOPE_H.fract() == 0.);
    }

    /// 羚羊与顶栏 Logo 是同一条路径,改了一边另一边要跟着改;缩放后正好占满画布高,
    /// 宽度不超出画布、右侧留白不到一像素。
    #[test]
    fn the_antelope_is_the_title_bar_logo_filling_its_canvas() {
        let logo = svg(LOGO);
        let antelope = svg(WORDMARK_ANTELOPE);
        let path = between(&logo, r#" d=""#, '"');
        assert!(
            antelope.contains(&format!(r#" d="{path}""#)),
            "品牌组合里的羚羊与 {LOGO} 不是同一条路径"
        );
        let logo_size: Vec<f32> = between(&logo, r#"viewBox=""#, '"')
            .split_whitespace()
            .map(|value| value.parse().expect("Logo 的 viewBox 不是数字"))
            .collect();
        let scale: f32 = between(&antelope, "scale(", ')')
            .parse()
            .expect("缩放不是数字");
        let (width, height) = (logo_size[2] * scale, logo_size[3] * scale);
        assert!(
            (height - ANTELOPE_H).abs() < 1e-3,
            "羚羊缩放后高 {height},应占满画布高 {ANTELOPE_H}"
        );
        assert!(
            width <= ANTELOPE_W && ANTELOPE_W - width < 1.,
            "羚羊缩放后宽 {width},应贴着画布宽 {ANTELOPE_W}"
        );
    }
}
