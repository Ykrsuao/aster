use gpui::*;
use gpui_component::{h_flex, tooltip::ManagedTooltipExt as _, Icon, Placement, Theme};

use crate::assets::icons;
use crate::chrome::{refined_tooltip, IconSurface, BAR_SIZE, ICON_INSET, WINDOW_CONTROL_WIDTH};
use crate::{logo, theme};

/// Logo 绘制盒:两边都是奇数,在 31 格里居中才落整像素;比例与资源画布的 viewBox
/// 相同。两条都由本文件的测试守。
const LOGO_H: f32 = 15.;

/// 品牌 Logo(枝叶与小丘):钉在图层1左上角的唯一一枚,纯展示。
///
/// 用 `svg()` 不用 `img()`:`img` 按 SVG 画布自身尺寸的两倍栅格化,
/// 再由 GPU 缩进十几像素的盒子;图集纹理没有 mipmap,线性采样每个像素只取 4 个纹素,
/// 细角会缩成锯齿。`svg` 按绘制盒的两倍栅格化再降采样,与栏上图标同一条管线;它只取
/// 覆盖率、按 `text_color` 上色,主体与小圆果的颜色由 `logo::mark` 分层设置。
pub fn logo_img(colors: &theme::Palette) -> impl IntoElement {
    logo::mark(LOGO_H, colors)
}

/// 窗口控制按钮(— □ ×):自绘以统一尺寸、清晰度和独立的实墨色。
/// 图标自绘在 Lucide 的 24 网格上
/// (icons/window-*.svg,描边 2,与栏上其它图标同规格),装载时按 11px 盒做像素吸附
/// (见 icon_hint.rs),组件库自带的三枚网格各异、缩小后发虚。点击/悬停命中交给系统窗口
/// 控制区(WindowControlArea),与组件同机制,无需自己处理事件。
///
/// 常态与非关闭按钮的悬停色从 [`IconSurface::WindowControl`] 的具名入口取,
/// 两档的深浅关系由 `chrome.rs` 的测试守。
fn control_button(
    id: &'static str,
    icon_path: &'static str,
    area: WindowControlArea,
    danger: bool,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    // 关闭钮沿用 Windows 惯例:悬停红底白叉;其余悬停浅灰底 + 图标加深。
    // 这份悬停底色是「chrome 上禁止带底色/描边的浮起小控件」那条硬规矩**登记在案的唯一例外**
    // (CLAUDE.md 与 docs/architecture/layers.md 规矩旁边都写了):静置仍裸、与底同平面,
    // 只在悬停时按系统窗控惯例给反馈。别拿它当先例给别的 chrome 控件加底色。
    let (hover_bg, hover_fg) = if danger {
        (
            rgb(colors.window_close_hover_bg),
            rgb(colors.window_close_hover_fg),
        )
    } else {
        (
            rgb(colors.window_ctrl_hover_bg),
            rgb(IconSurface::WindowControl.hovered(colors)),
        )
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
        .text_color(rgb(IconSurface::WindowControl.idle(colors)))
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
pub fn title_bar(window: &Window, cx: &App) -> impl IntoElement {
    let colors = theme::colors(cx);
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
        // 主题按钮与系统拖拽区分开命中,点击只改变配色。
        .child(
            h_flex()
                .h_full()
                .flex_shrink_0()
                .child(theme_button(cx))
                .child(control_button(
                    "win-min",
                    icons::WINDOW_MINIMIZE,
                    WindowControlArea::Min,
                    false,
                    colors,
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
                    colors,
                ))
                .child(control_button(
                    "win-close",
                    icons::WINDOW_CLOSE,
                    WindowControlArea::Close,
                    true,
                    colors,
                )),
        )
}

fn theme_button(cx: &App) -> impl IntoElement {
    let colors = theme::colors(cx);
    let dark = Theme::global(cx).is_dark();
    let (icon, label) = if dark {
        (icons::SUN, "切换到浅色主题")
    } else {
        (icons::MOON, "切换到深色主题")
    };
    div()
        .id("theme-toggle")
        .debug_selector(|| "theme-toggle".into())
        .w(px(BAR_SIZE))
        .h_full()
        .mr(px(ICON_INSET))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(rgb(colors.window_ctrl_ink))
        .hover(move |style| style.text_color(rgb(colors.window_ctrl_ink_hover)))
        .managed_tooltip_at(Placement::Bottom, refined_tooltip(label))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(|_, _, cx| theme::toggle(cx))
        .child(Icon::empty().path(icon).size(px(icons::box_px(icon))))
}

#[cfg(test)]
mod tests {
    use super::LOGO_H;
    use crate::assets::{Embedded, LOGO, LOGO_ACCENT};
    use crate::chrome::BAR_SIZE;
    use crate::logo;

    const LOGO_W: f32 = logo::width(LOGO_H);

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
        for path in [LOGO, LOGO_ACCENT] {
            let file = Embedded::get(path).expect("Logo 资源必须存在");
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
                "{path} 画布 {width}×{height} 与绘制盒 {LOGO_W}×{LOGO_H} 比例不同"
            );
        }
    }
}
