use gpui::*;
use gpui_component::{v_flex, Placement};

use crate::assets::icons;
use crate::chrome::{chrome_nav, BAR_SIZE, ICON_GAP};

/// 左柱(图层1 的一段):31px 宽、全窗高,钉在图层1 的左缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放导航图标(会话 /
/// 工作台 / 知识库);会话用单气泡 message-square——双气泡曲线在 13px 下发虚。
/// 顶部不放 Logo 角格——Logo 是唯一一枚,由 app.rs 单独钉在图层1 左上角。
pub fn sidebar_rail() -> impl IntoElement {
    v_flex()
        .id("sidebar-rail")
        .w(px(BAR_SIZE))
        .h_full()
        .flex_none()
        .items_center()
        // 顶部一格留白:避开图层1 左上角的 Logo 格(同为 BAR_SIZE 见方),
        // 导航图标从 y=42 开始
        .child(div().h(px(BAR_SIZE)))
        .child(
            v_flex()
                .items_center()
                // 17px 对齐底栏相邻图标目视距(gap8+线槽1+gap8)
                .gap(px(ICON_GAP))
                .pt(px(10.))
                // 当前所在页常亮(`chrome_nav` 的 current),读得出人在哪一页。
                // 暂时钉死在会话:主区那一页就是会话(输入卡),还没有路由。接上
                // 路由后这三行的判据换成与当前页比较,亮法本身不必动。
                .child(chrome_nav(
                    icons::MESSAGE_SQUARE,
                    "会话",
                    Placement::Right,
                    true,
                ))
                .child(chrome_nav(
                    icons::LAYOUT_DASHBOARD,
                    "工作台",
                    Placement::Right,
                    false,
                ))
                .child(chrome_nav(icons::LIBRARY, "知识库", Placement::Right, false)),
        )
}
