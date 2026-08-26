use gpui::*;
use gpui_component::{h_flex, Placement};

use crate::chrome::{chrome_icon, BAR_SIZE, DIVIDER_W, ICON_GAP_HALF, ICON_INSET};
use crate::sidebar_panel::SidebarPanel;
use crate::theme;

/// 可切换的开关图标:在 [`chrome_icon`] 之上加点击回调 + active 常亮
/// (展开态把静置基色提到 ICON_STRONG;悬停态仍由 chrome_icon 统一给)。
fn toggle_icon(
    path: &'static str,
    tooltip: &'static str,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    chrome_icon(path, tooltip, Placement::Top)
        .text_color(rgb(if active {
            theme::ICON_STRONG
        } else {
            theme::ICON
        }))
        .on_click(move |_, window, cx| on_click(window, cx))
}

fn divider() -> impl IntoElement {
    div().w(px(DIVIDER_W)).h(px(14.)).bg(rgb(theme::BORDER))
}

/// 无分割线处的等宽透明「线槽」:让无线的相邻图标与有线的共用同一目视距
/// (gap8 + 槽1 + gap8 = 17px),分割线只是给槽上色,距离不变。
fn slot() -> impl IntoElement {
    div().w(px(DIVIDER_W)).h(px(14.))
}

/// 底条(图层1 的一段):高度 31、左右内边距 9,钉在图层1 的下缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左右两组 + 竖分隔线。
/// 图标统一 Lucide;相邻图标目视距一律 17px(gap8+槽1+gap8),无分割线的图标对
/// 经透明线槽对齐到与有线的相同距离。
pub fn status_bar(panel: &Entity<SidebarPanel>, panel_open: bool) -> impl IntoElement {
    let panel_toggle = panel.clone();
    h_flex()
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .items_center()
        .justify_between()
        .px(px(ICON_INSET))
        // 左组:侧栏开关 (空槽) Agent | 搜索——开关与 Agent 间的分割线暂不需要
        // (2026-08-16 用户要求),先用等宽线槽保住 17px 目视距;要恢复把 slot 换回 divider。
        .child(
            h_flex()
                .items_center()
                .gap(px(ICON_GAP_HALF))
                .child(toggle_icon(
                    // 打开态换左格填实的变体,呼应"面板已在左侧展开"
                    if panel_open {
                        "icons/panel-left-filled.svg"
                    } else {
                        "icons/panel-left.svg"
                    },
                    "切换面板",
                    panel_open,
                    move |_, cx| panel_toggle.update(cx, |p, cx| p.toggle(cx)),
                ))
                .child(slot())
                .child(chrome_icon("icons/origami.svg", "Agent", Placement::Top))
                .child(divider())
                .child(chrome_icon("icons/search.svg", "搜索", Placement::Top)),
        )
        // 右组:终端 bug | git 文件树 | 树视图
        .child(
            h_flex()
                .items_center()
                .gap(px(ICON_GAP_HALF))
                .child(chrome_icon(
                    "icons/square-terminal.svg",
                    "终端",
                    Placement::Top,
                ))
                .child(slot())
                .child(chrome_icon("icons/bug.svg", "调试", Placement::Top))
                .child(divider())
                .child(chrome_icon(
                    "icons/git-branch.svg",
                    "Git 分支",
                    Placement::Top,
                ))
                .child(slot())
                .child(chrome_icon("icons/list-tree.svg", "文件树", Placement::Top))
                .child(divider())
                .child(chrome_icon(
                    "icons/folder-tree.svg",
                    "树视图",
                    Placement::Top,
                )),
        )
}
