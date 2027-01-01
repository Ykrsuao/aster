use gpui::*;
use gpui_component::{
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
    v_flex, Placement,
};

use crate::assets::{self, icons};
use crate::chrome::{
    chrome_nav, BAR_SIZE, ICON_GAP, ICON_INSET, NAV_ITEM_INSET, NAV_ITEM_SIZE, WINDOW_HEADER_H,
};
use crate::page::{Page, Router};
use crate::sidebar_panel::PANEL_ROW_H;
use crate::{logo, settings, theme};

const LOGO_SIZE: f32 = 21.;
// 圆底比图标盒略宽，为字母留出空白，并在 31px 左栏中落整像素。
const RAIL_AVATAR_SIZE: f32 = 17.;

/// 左柱(图层1 唯一保留的栏):31px 宽、全窗高,钉在图层1 的左缘,纸伸缩时不动。
/// 无背景无边框——背景在图层1 整底上。顶部标志在 39px 顶带高度内垂直居中,与右侧顶带控件共线,
/// 下方依次排列导航图标(Agent / 工作台 / 知识库 / 定时任务 / 更多);
/// 底部头像居中贴近左柱底缘,点击在右侧打开设置菜单。
///
/// **导航只遍历 [`Page::ALL`]**:图标、提示文案、排列顺序都向 `Page` 自己要,这里不再
/// 复述一遍。**当前页直接 read,不由根视图下传**。
pub fn sidebar_rail(router: &Entity<Router>, window: &Window, cx: &App) -> impl IntoElement {
    let current = router.read(cx).current();
    let more_selected = router.read(cx).more_selected();
    let vertical_inset = (WINDOW_HEADER_H - LOGO_SIZE) / 2.;
    // 分别吸附两条边，保证绘制盒和 ICO 帧使用相同的物理边长。
    let logo_size =
        window.pixel_snap(px(vertical_inset + LOGO_SIZE)) - window.pixel_snap(px(vertical_inset));
    let mut nav = v_flex()
        .w_full()
        .flex_1()
        .items_center()
        // 与右侧面板首行（「新建对话」）共享垂直中心，由两者行高与导航格差值派生。
        .pt(px((PANEL_ROW_H - NAV_ITEM_SIZE) / 2.))
        .gap(px(ICON_GAP - NAV_ITEM_INSET * 2.));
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
        .child(
            div()
                .w_full()
                .h(px(WINDOW_HEADER_H))
                .flex_none()
                .flex()
                .items_start()
                .justify_center()
                .pt(px(vertical_inset))
                .child(
                    logo::header_image(logo_size, window, cx).debug_selector(|| "rail-logo".into()),
                ),
        )
        .child(nav)
        // 底栏已移除,头像居中落在左柱底部 31×31 格内,四周留白与栏宽一致。
        .pb(px(ICON_INSET - NAV_ITEM_INSET))
        .child(avatar_menu())
}

fn avatar_menu() -> impl IntoElement {
    Button::new("rail-avatar-trigger")
        .debug_selector(|| "rail-avatar-trigger".into())
        .accessibility_label("头像菜单")
        .text()
        .size(px(NAV_ITEM_SIZE))
        .child(
            div()
                .debug_selector(|| "rail-avatar".into())
                .size(px(RAIL_AVATAR_SIZE))
                .flex_none()
                .rounded_full()
                .bg(rgb(theme::RAIL_AVATAR_BG))
                .child(
                    svg()
                        .debug_selector(|| "rail-avatar-initial".into())
                        .path(assets::AVATAR_A)
                        .size_full()
                        .text_color(rgb(theme::RAIL_AVATAR_TEXT)),
                ),
        )
        .dropdown_menu_with_anchor(Anchor::LeftCenter, |menu, _, _| {
            menu.menu("设置", Box::new(settings::OpenSettings))
        })
}
