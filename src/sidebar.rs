use gpui::*;
use gpui_component::{v_flex, Placement};

use crate::assets::icons;
use crate::chrome::{chrome_nav, BAR_SIZE, ICON_GAP, NAV_ITEM_INSET};
use crate::page::{Page, Router};

/// 左柱(图层1 的一段):31px 宽、全窗高,钉在图层1 的左缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,顶部导航图标(Agent /
/// 工作台 / 知识库 / 定时任务)点击换页、当前页常亮并显示圆角底块;
/// 导航列末尾的更多入口点击后显示同样的选中底块，保留当前页面内容；底部不放图标。
/// 顶部不放 Logo 角格——Logo 是唯一一枚,由 app.rs 单独钉在图层1 左上角。
///
/// **导航只遍历 [`Page::ALL`]**:图标、提示文案、排列顺序都向 `Page` 自己要,这里不再
/// 复述一遍。原先三行是逐字写死的 `chrome_nav(icons::…, "…", …)`,加一页得在这里
/// 补一行、且漏改不会被编译器点出来(同 `sidebar_panel::entry::entry_rows` 收口前的形状)。
///
/// **当前页自己 read,不由根视图下传**:那是 `Router` 的唯一事实,下传一份就是第二份
/// 路由状态的形状(同 `status_bar` 自己读面板开关的目标态)。以前的 `current` 参数只有
/// 一个来源——同一行的 `router`——纯转发。
pub fn sidebar_rail(router: &Entity<Router>, cx: &App) -> impl IntoElement {
    let current = router.read(cx).current();
    let more_selected = router.read(cx).more_selected();
    let mut nav = v_flex()
        .w_full()
        .items_center()
        // 扣掉底块内留白,保持图标原有的目视间距与顶部位置。
        .gap(px(ICON_GAP - NAV_ITEM_INSET * 2.))
        .pt(px(10. - NAV_ITEM_INSET));
    for page in Page::ALL {
        let router = router.clone();
        let item = chrome_nav(
            page.icon(),
            page.label(),
            Placement::Right,
            // 更多与页面入口共用唯一选中框，内容页仍由 current 决定。
            !more_selected && page == current,
            move |_, cx| router.update(cx, |r, cx| r.go_to(page, cx)),
        );
        nav = nav.child(match page.motion() {
            Some(motion) => item.with_motion(motion),
            None => item,
        });
    }
    let router = router.clone();
    // 整格参与悬停与点击，留白区域不能只占位而没有反馈。
    nav = nav.child(chrome_nav(
        icons::ELLIPSIS_RAIL,
        "更多",
        Placement::Right,
        more_selected,
        move |_, cx| router.update(cx, |router, cx| router.select_more(cx)),
    ));
    v_flex()
        .id("sidebar-rail")
        .w(px(BAR_SIZE))
        .h_full()
        .flex_none()
        .items_center()
        // 顶部一格留白:避开图层1 左上角的 Logo 格(同为 BAR_SIZE 见方),
        // 导航图标从 y=42 开始
        .child(div().h(px(BAR_SIZE)))
        .child(nav)
}
