use gpui::*;
use gpui_component::{v_flex, Placement};

use crate::chrome::{chrome_icon, BAR_SIZE, ICON_GAP};

/// 左柱(图层1 的一段):31px 宽、全窗高,钉在图层1 的左缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放导航图标(Agent /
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
                .child(chrome_icon(
                    "icons/message-square.svg",
                    "会话",
                    Placement::Right,
                ))
                .child(chrome_icon(
                    "icons/layout-dashboard.svg",
                    "工作台",
                    Placement::Right,
                ))
                .child(chrome_icon("icons/library.svg", "知识库", Placement::Right)),
        )
}
