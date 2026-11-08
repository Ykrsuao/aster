use gpui::*;
use gpui_component::{h_flex, Placement};

use crate::assets::icons;
use crate::chrome::{chrome_toggle, BAR_SIZE, ICON_INSET, NAV_ITEM_INSET};
// `as _`:只为把 `RevealHost` 的默认方法(目标态那几个读口)带进作用域。
use crate::reveal::RevealHost as _;
use crate::sidebar_panel::SidebarPanel;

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
    colors: &'static crate::theme::Palette,
) -> impl IntoElement {
    chrome_toggle(
        id,
        if open { filled } else { plain },
        if open { "关闭面板" } else { "展开面板" },
        Placement::Top,
        open,
        on_click,
        colors,
    )
}

/// 底条(图层1 的一段):高度 31,图标距边 9px,钉在图层1 的下缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,左侧只放面板开关。
pub fn status_bar(panel: &Entity<SidebarPanel>, cx: &App) -> impl IntoElement {
    // 开关反映目标态:点击后立即更新,不等待收回动画释放占用。
    let panel_open = panel.read(cx).is_target_open();
    let panel_toggle = panel.clone();
    h_flex()
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .items_center()
        // 悬停框向图标四周扩展,扣掉内衬后图标仍与左栏居中对齐。
        .px(px(ICON_INSET - NAV_ITEM_INSET))
        .child(panel_switch(
            "status-panel-toggle",
            panel_open,
            icons::PANEL_LEFT_FILLED,
            icons::PANEL_LEFT,
            move |_, cx| panel_toggle.update(cx, |p, cx| p.toggle(cx)),
            crate::theme::colors(cx),
        ))
}
