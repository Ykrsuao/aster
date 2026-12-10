use gpui::*;
use gpui_component::{h_flex, Icon};

use crate::assets::icons;
use crate::chrome::{IconSurface, BAR_SIZE, WINDOW_CONTROL_WIDTH};
use crate::{logo, theme};

const LOGO_SIZE: f32 = 19.;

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
    // 普通窗控底色与导航、面板开关一致,关闭按钮保留危险操作反馈。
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

/// 顶条与标志钉在图层 1 的上缘，纸伸缩时不动。
/// 背景与边线由图层 1 绘制。含标志的左侧整段为系统拖拽区
/// (双击最大化由系统处理);右侧为自绘窗口控制按钮。
pub fn title_bar(window: &Window, cx: &App) -> impl IntoElement {
    let colors = theme::colors(cx);
    let inset = (BAR_SIZE - LOGO_SIZE) / 2.;
    // 分别吸附两条边，保证绘制盒和 ICO 帧使用相同的物理边长。
    let logo_size = window.pixel_snap(px(inset + LOGO_SIZE)) - window.pixel_snap(px(inset));
    h_flex()
        .id("title-bar")
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .justify_between()
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .items_start()
                .pl(px(inset))
                .pt(px(inset))
                .window_control_area(WindowControlArea::Drag)
                .child(logo::image(logo_size, window).debug_selector(|| "title-bar-logo".into())),
        )
        .child(window_controls(window, colors))
}

/// 设置使用常驻标题栏，窗控与主窗口共用尺寸和命中规则。
pub fn settings_title_bar(window: &Window, cx: &App) -> impl IntoElement {
    let colors = theme::colors(cx);
    h_flex()
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .bg(rgb(colors.chrome_bg))
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(window_controls(window, colors))
}

fn window_controls(window: &Window, colors: &'static theme::Palette) -> impl IntoElement {
    h_flex()
        .h_full()
        .flex_none()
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
        ))
}
