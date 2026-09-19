use gpui::*;
use gpui_component::{h_flex, Placement};

use crate::assets::icons;
use crate::chrome::{chrome_icon, chrome_toggle, BAR_SIZE, DIVIDER_W, ICON_GAP_HALF, ICON_INSET};
// `as _`:只为把 `RevealHost` 的默认方法(目标态那几个读口)带进作用域。
use crate::reveal::RevealHost as _;
use crate::right_panel::RightPanel;
use crate::sidebar_panel::SidebarPanel;
use crate::theme;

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
pub fn status_bar(
    panel: &Entity<SidebarPanel>,
    right_panel: &Entity<RightPanel>,
    cx: &App,
) -> impl IntoElement {
    // 开关反映目标态:点击后立即更新,不等待收回动画释放占用。
    let panel_open = panel.read(cx).is_target_open();
    let right_panel_open = right_panel.read(cx).is_target_open();
    let panel_toggle = panel.clone();
    let right_panel_toggle = right_panel.clone();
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
                .child(chrome_toggle(
                    // 元素 id 取稳定串,不用随状态翻转的图标路径——否则每次开合
                    // 都换掉元素身份,悬停态与托管 tooltip 被连带重置(见 chrome_toggle)
                    "status-panel-toggle",
                    // 打开态换左格填实的变体,呼应"面板已在左侧展开"
                    if panel_open {
                        icons::PANEL_LEFT_FILLED
                    } else {
                        icons::PANEL_LEFT
                    },
                    // 提示说的是「这一下点下去会发生什么」,不是控件叫什么名字——
                    // 图标已经用填实/空心表达了当前状态,提示再复述一遍状态是浪费。
                    // 跟着**目标态**翻转(与图标、active 基色同源),点完立刻改口;
                    // 悬停中点击时 vendor 的托管浮层会在 mouse-down 先收起,
                    // 不会留下一句已经过期的旧文案。
                    if panel_open {
                        "关闭面板"
                    } else {
                        "展开面板"
                    },
                    Placement::Top,
                    panel_open,
                    move |_, cx| panel_toggle.update(cx, |p, cx| p.toggle(cx)),
                ))
                .child(slot())
                .child(chrome_icon(icons::ORIGAMI, "Agent", Placement::Top))
                .child(divider())
                .child(chrome_icon(icons::SEARCH, "搜索", Placement::Top)),
        )
        // 右组:终端 调试 | Git 会话树 | 文件树 右侧面板
        .child(
            h_flex()
                .items_center()
                .gap(px(ICON_GAP_HALF))
                .child(chrome_icon(icons::SQUARE_TERMINAL, "终端", Placement::Top))
                .child(slot())
                .child(chrome_icon(icons::BUG, "调试", Placement::Top))
                .child(divider())
                .child(chrome_icon(icons::GIT_BRANCH, "Git", Placement::Top))
                .child(slot())
                .child(chrome_icon(icons::LIST_TREE, "会话树", Placement::Top))
                .child(divider())
                .child(chrome_icon(icons::FOLDER_TREE, "文件树", Placement::Top))
                .child(slot())
                .child(chrome_toggle(
                    "status-right-panel-toggle",
                    if right_panel_open {
                        icons::PANEL_RIGHT_FILLED
                    } else {
                        icons::PANEL_RIGHT
                    },
                    if right_panel_open {
                        "关闭面板"
                    } else {
                        "展开面板"
                    },
                    Placement::Top,
                    right_panel_open,
                    move |window, cx| right_panel_toggle.update(cx, |p, cx| p.toggle(window, cx)),
                )),
        )
}
