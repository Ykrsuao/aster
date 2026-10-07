use gpui::*;
use gpui_component::{h_flex, Placement};

use crate::assets::icons;
use crate::chrome::{chrome_icon, chrome_toggle, BAR_SIZE, DIVIDER_W, ICON_GAP_HALF, ICON_INSET};
// `as _`:只为把 `RevealHost` 的默认方法(目标态那几个读口)带进作用域。
use crate::reveal::RevealHost as _;
use crate::right_panel::RightPanel;
use crate::row_icon::RowIcon;
use crate::sidebar_panel::SidebarPanel;

/// 透明线槽与两侧间距合为 17px,保持底栏相邻图标的既有节奏。
fn slot() -> impl IntoElement {
    div().w(px(DIVIDER_W)).h(px(14.))
}

/// 面板开关的一枚:图标、提示、active 基色三样都由同一个 `open` 派生。
///
/// 左右两个开关原先各写一遍这三段 `if open {…} else {…}`,同一条规矩两处编码——改提示
/// 文案或换枚规则时漏一侧就左右不一致。
///
/// - 元素 `id` 取稳定串,不用随状态翻转的图标路径——否则每次开合都换掉元素身份,
///   悬停态与托管 tooltip 被连带重置(见 `chrome_toggle`);
/// - 打开态换填实的变体,呼应「面板已在那一侧展开」;
/// - 提示说的是「这一下点下去会发生什么」,不是控件叫什么名字——图标已经用填实/空心
///   表达了当前状态,提示再复述一遍状态是浪费。跟着**目标态**翻转(与图标、active 基色
///   同源),点完立刻改口;悬停中点击时 vendor 的托管浮层会在 mouse-down 先收起,不会
///   留下一句已经过期的旧文案。
fn panel_switch(
    id: &'static str,
    open: bool,
    filled: &'static str,
    plain: &'static str,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    chrome_toggle(
        id,
        if open { filled } else { plain },
        if open { "关闭面板" } else { "展开面板" },
        Placement::Top,
        open,
        on_click,
    )
}

/// 底条(图层1 的一段):高度 31、左右内边距 9,钉在图层1 的下缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左组两枚 + 右端一枚开关。
/// 图标统一 Lucide;相邻图标目视距一律 17px(gap8+槽1+gap8)。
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
        // 左组:侧栏开关 (空槽) 搜索。
        .child(
            h_flex()
                .items_center()
                .gap(px(ICON_GAP_HALF))
                .child(panel_switch(
                    "status-panel-toggle",
                    panel_open,
                    icons::PANEL_LEFT_FILLED,
                    icons::PANEL_LEFT,
                    move |_, cx| panel_toggle.update(cx, |p, cx| p.toggle(cx)),
                ))
                .child(slot())
                .child(
                    chrome_icon(icons::SEARCH, "搜索", Placement::Top).with_motion(
                        RowIcon::HandleFlip {
                            handle: icons::SEARCH_HANDLE,
                            lens: icons::SEARCH_LENS,
                        },
                    ),
                ),
        )
        // 右端只剩右侧面板开关。原先是「终端 调试 | Git 会话树 | 文件树 开关」一组六枚,
        // 2026-09-23 用户要求删除——它们都是没接动作的占位,右面板的快捷入口已覆盖终端;
        // 要恢复的话四枚图标(bug / git-branch / list-tree / folder-tree)还在 assets 的
        // RESERVED 清单里,按左组的写法用 chrome_icon + slot 排回来即可。
        .child(panel_switch(
            "status-right-panel-toggle",
            right_panel_open,
            icons::PANEL_RIGHT_FILLED,
            icons::PANEL_RIGHT,
            move |window, cx| right_panel_toggle.update(cx, |p, cx| p.toggle(window, cx)),
        ))
}
