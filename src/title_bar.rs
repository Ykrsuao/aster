use gpui::*;
use gpui_component::{h_flex, Icon};

use crate::assets::{icons, LOGO};
use crate::chrome::{hover_ink, IconSurface, BAR_SIZE, ICON_INSET, WINDOW_CONTROL_WIDTH};
use crate::theme;

/// Logo 绘制盒:两边都是奇数,在 31 格里居中才落整像素;比例与资源画布的 viewBox
/// 相同。两条都由本文件的测试守。
const LOGO_W: f32 = 15.;
const LOGO_H: f32 = 17.;

/// 品牌 Logo(羚羊):钉在图层1左上角的唯一一枚,纯展示。
///
/// 用 `svg()` 不用 `img()`:`img` 按 SVG 画布自身尺寸的两倍栅格化(这枚上千像素宽),
/// 再由 GPU 缩进十几像素的盒子;图集纹理没有 mipmap,线性采样每个像素只取 4 个纹素,
/// 细角会缩成锯齿。`svg` 按绘制盒的两倍栅格化再降采样,与栏上图标同一条管线;它只取
/// 覆盖率、按 `text_color` 上色,所以颜色看 `theme::LOGO_INK`,文件里的 fill 不参与绘制。
pub fn logo_img() -> impl IntoElement {
    svg()
        .path(LOGO)
        .w(px(LOGO_W))
        .h(px(LOGO_H))
        .text_color(rgb(theme::LOGO_INK))
}

/// 窗口控制按钮(— □ ×):自绘以统一进 chrome 的图标灰体系——组件版把颜色
/// 写死为主题前景色(近黑),与侧栏/底栏图标不一致;图标自绘在 Lucide 的 24 网格上
/// (icons/window-*.svg,描边 2,与栏上其它图标同规格),装载时按 11px 盒做像素吸附
/// (见 icon_hint.rs),组件库自带的三枚网格各异、缩小后发虚。点击/悬停命中交给系统窗口
/// 控制区(WindowControlArea),与组件同机制,无需自己处理事件。
///
/// 静置色从 [`IconSurface::Bar`] 取、悬停终点从 [`hover_ink`] 取,与栏上其它图标同一个枚举出
/// ——以前这里自己引 `theme::ICON` / `ICON_STRONG`,绕开了 `chrome::IconEmphasis`。**两个值
/// 分两个具名入口拿**:曾打包成 `bar_icon_ink() -> (u32, u32)`,元组两元素调换编译
/// 照过、测试照绿,而这三枚钮没有任何测试盯颜色(2026-09-21 撤);两个入口的深浅关系由
/// `chrome.rs` 的测试守。
fn control_button(
    id: &'static str,
    icon_path: &'static str,
    area: WindowControlArea,
    danger: bool,
) -> impl IntoElement {
    // 关闭钮沿用 Windows 惯例:悬停红底白叉;其余悬停浅灰底 + 图标加深。
    // 这份悬停底色是「chrome 上禁止带底色/描边的浮起小控件」那条硬规矩**登记在案的唯一例外**
    // (CLAUDE.md 与 docs/architecture/layers.md 规矩旁边都写了):静置仍裸、与底同平面,
    // 只在悬停时按系统窗控惯例给反馈。别拿它当先例给别的 chrome 控件加底色。
    let (hover_bg, hover_fg) = if danger {
        (
            rgb(theme::WINDOW_CLOSE_HOVER_BG),
            rgb(theme::WINDOW_CLOSE_HOVER_FG),
        )
    } else {
        (rgb(theme::WINDOW_CTRL_HOVER_BG), rgb(hover_ink()))
    };
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex()
        .w(px(WINDOW_CONTROL_WIDTH))
        .h_full()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(rgb(IconSurface::Bar.idle()))
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .window_control_area(area)
        // 11px 图标盒(尺寸在 assets::icons 登记表上,装载时按它吸附)在 31px 栏居中落半像素、
        // 图形略偏上,mt 1px 把墨迹压到栏真中心(y=15)
        .child(
            Icon::empty()
                .path(icon_path)
                .size(px(icons::box_px(icon_path)))
                .mt(px(1.)),
        )
}

/// 顶条(图层1 的一段):高度 31、左内边距 9,钉在图层1 的上缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左侧整段为系统
/// 拖拽区(双击最大化由系统处理);右侧为自绘窗口控制按钮。
pub fn title_bar(window: &Window) -> impl IntoElement {
    h_flex()
        .id("title-bar")
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .justify_between()
        // 左侧:纯可拖拽空白
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .pl(px(ICON_INSET))
                .window_control_area(WindowControlArea::Drag),
        )
        // 右侧:最小化 / 最大化(还原) / 关闭
        .child(
            h_flex()
                .h_full()
                .flex_shrink_0()
                .child(control_button(
                    "win-min",
                    icons::WINDOW_MINIMIZE,
                    WindowControlArea::Min,
                    false,
                ))
                .child(control_button(
                    "win-max",
                    if window.is_maximized() {
                        icons::WINDOW_RESTORE
                    } else {
                        icons::WINDOW_MAXIMIZE
                    },
                    WindowControlArea::Max,
                    false,
                ))
                .child(control_button(
                    "win-close",
                    icons::WINDOW_CLOSE,
                    WindowControlArea::Close,
                    true,
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::{LOGO_H, LOGO_W};
    use crate::assets::{Embedded, LOGO};
    use crate::chrome::BAR_SIZE;

    /// Logo 在 31 格里两向居中:偏移不是整像素,整枚就坐在半像素上发虚。
    #[test]
    fn the_logo_is_centred_on_whole_pixels() {
        for size in [LOGO_W, LOGO_H] {
            assert_eq!(
                ((BAR_SIZE - size) / 2.).fract(),
                0.,
                "Logo 边长 {size} 在 {BAR_SIZE} 格里居中会落半像素"
            );
        }
    }

    /// 绘制盒与资源画布同比例。GPUI 按盒宽等比栅格化 SVG,再以盒心为准贴图:比例对不上,
    /// 栅格高就不是盒高的两倍,贴图溢出或缩进盒子,上下边落到半像素上发虚。
    #[test]
    fn the_logo_box_keeps_the_artwork_proportions() {
        let file = Embedded::get(LOGO).expect("Logo 资源必须存在");
        let svg = std::str::from_utf8(&file.data).expect("Logo 不是 UTF-8");
        let key = r#"viewBox=""#;
        let start = svg.find(key).expect("Logo 缺 viewBox") + key.len();
        let end = start + svg[start..].find('"').expect("viewBox 没闭合");
        let view_box: Vec<f32> = svg[start..end]
            .split_whitespace()
            .map(|value| value.parse().expect("viewBox 不是数字"))
            .collect();
        let (width, height) = (view_box[2], view_box[3]);
        assert_eq!(
            width * LOGO_H,
            height * LOGO_W,
            "Logo 画布 {width}×{height} 与绘制盒 {LOGO_W}×{LOGO_H} 比例不同"
        );
    }
}
