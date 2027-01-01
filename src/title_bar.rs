use gpui::*;
use gpui_component::{h_flex, Icon, Placement};

use crate::assets::icons;
use crate::chrome::{
    chrome_toggle, header_icon, IconSurface, BAR_SIZE, NAV_ITEM_INSET, PANEL_GUTTER,
    WINDOW_CONTROL_WIDTH, WINDOW_HEADER_H,
};
// `as _`:只为把 `RevealHost` 的默认方法(目标态读口)带进作用域。
use crate::reveal::RevealHost as _;
use crate::sidebar_panel::{SidebarPanel, PANEL_CONTENT_INSET};
use crate::theme;

/// 顶带左侧菜单按钮外框左缘：使 21px 命中盒内居中的 13px 图标与下方入口行图标列（+ 与项目）对齐。
const HEADER_LEFT_INSET: f32 = PANEL_CONTENT_INSET - NAV_ITEM_INSET;
/// 顶带左侧相邻按钮外框间距：扣掉两侧内衬后，两枚 13px 图标的目视间距与 `PANEL_GUTTER` 一致。
const HEADER_CONTROL_GAP: f32 = PANEL_GUTTER - NAV_ITEM_INSET * 2.;

/// 窗口控制按钮(— □ ×):自绘以统一尺寸、清晰度和独立的实墨色。
/// 图标自绘在 Lucide 的 24 网格上
/// (icons/window-*.svg,描边 2,与栏上其它图标同规格),装载时按 11px 盒做像素吸附
/// (见 icon_hint.rs),组件库自带的三枚网格各异、缩小后发虚。点击/悬停命中交给系统窗口
/// 控制区(WindowControlArea),与组件同机制,无需自己处理事件。
///
/// 常态与非关闭按钮的悬停色从 [`IconSurface::WindowControl`] 的具名入口取,
/// 两档的深浅关系由 `chrome.rs` 的测试守。普通悬停底色按所在表面传入:
/// 主窗口顶带落在中间纸(`row_bg_hover`),设置标题栏落在 chrome 底(`bar_bg_hover`)。
fn control_button(
    id: &'static str,
    icon_path: &'static str,
    area: WindowControlArea,
    danger: bool,
    normal_hover_bg: u32,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    // 关闭钮沿用 Windows 惯例:悬停红底白叉;其余按所在表面使用中性灰底 + 图标加深。
    let (hover_bg, hover_fg) = if danger {
        (
            rgb(colors.window_close_hover_bg),
            rgb(colors.window_close_hover_fg),
        )
    } else {
        (
            rgb(normal_hover_bg),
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
        // 11px 图标图形略偏上,mt 1px 把墨迹压到顶带垂直中心。
        .child(
            Icon::empty()
                .path(icon_path)
                .size(px(icons::box_px(icon_path)))
                .mt(px(1.)),
        )
}

/// 面板开关:放在菜单图标右侧、顶带内垂直居中;图标、提示与 active 基色同源于目标态 `open`。
///
/// - 元素 `id` 取稳定串,避免图标路径随状态翻转时重置悬停态与托管 tooltip;
/// - 提示向下弹出,避免顶缘截断。
fn panel_switch(
    panel: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
    cx: &App,
) -> impl IntoElement {
    let open = panel.read(cx).is_target_open();
    let toggle = panel.clone();
    chrome_toggle(
        "header-panel-toggle",
        if open {
            icons::PANEL_LEFT_FILLED
        } else {
            icons::PANEL_LEFT
        },
        if open { "关闭面板" } else { "展开面板" },
        Placement::Bottom,
        open,
        move |_, cx| toggle.update(cx, |panel, cx| panel.toggle(cx)),
        colors,
    )
}

/// 主窗口顶带:融在图层 2 中间纸最上方,共用中间纸底色,随中间纸一起受左垫片推移。
/// 左侧菜单图标水平中轴与下方会话面板入口图标列（+ / 项目）对齐,紧邻其右侧放置会话面板开关;
/// 按钮区域不设系统拖拽区(避免 Windows `HTCAPTION` 吃掉交互),其余空白段为系统拖拽区,
/// 右侧为自绘窗控,全部在顶带内垂直居中。
pub fn title_bar(panel: &Entity<SidebarPanel>, window: &Window, cx: &App) -> impl IntoElement {
    let colors = theme::colors(cx);
    h_flex()
        .id("title-bar")
        .debug_selector(|| "title-bar".into())
        .w_full()
        .h(px(WINDOW_HEADER_H))
        .flex_none()
        .items_center()
        .child(
            div()
                .h_full()
                .w(px(HEADER_LEFT_INSET))
                .flex_none()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            h_flex()
                .h_full()
                .flex_none()
                .items_center()
                .child(header_icon("header-menu", icons::MENU, "菜单", colors)),
        )
        .child(
            div()
                .h_full()
                .w(px(HEADER_CONTROL_GAP))
                .flex_none()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(
            h_flex()
                .h_full()
                .flex_none()
                .items_center()
                .child(panel_switch(panel, colors, cx)),
        )
        .child(
            div()
                .h_full()
                .flex_1()
                .min_w_0()
                .window_control_area(WindowControlArea::Drag),
        )
        .child(window_controls(window, colors.row_bg_hover, colors))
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
        .child(window_controls(window, colors.bar_bg_hover, colors))
}

fn window_controls(
    window: &Window,
    normal_hover_bg: u32,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    h_flex()
        .h_full()
        .flex_none()
        .child(control_button(
            "win-min",
            icons::WINDOW_MINIMIZE,
            WindowControlArea::Min,
            false,
            normal_hover_bg,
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
            normal_hover_bg,
            colors,
        ))
        .child(control_button(
            "win-close",
            icons::WINDOW_CLOSE,
            WindowControlArea::Close,
            true,
            normal_hover_bg,
            colors,
        ))
}
