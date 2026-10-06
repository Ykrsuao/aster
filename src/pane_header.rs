//! 主区标题栏与右面板标签栏共用栏高,与窗口最上方的系统窗控栏分开。

use gpui::*;
use gpui_component::v_flex;

use crate::theme;

// 内部栏位单独加高,不连带改变系统窗控栏与全屏按钮的尺寸。
const HEADER_HEIGHT: f32 = 40.;
const DIVIDER_HEIGHT: f32 = 1.;

/// 当前先留空栏位,后续标题内容放在这个入口内。
pub fn title_bar() -> impl IntoElement {
    header("content-title-bar", div())
}

/// 标签尚未加入,现有面板控件保留在栏内右侧。
pub fn tab_bar(controls: impl IntoElement) -> impl IntoElement {
    header("right-panel-tab-bar", controls)
}

fn header(id: &'static str, content: impl IntoElement) -> impl IntoElement {
    v_flex()
        .id(id)
        .debug_selector(move || id.into())
        .w_full()
        .min_w_0()
        .h(px(HEADER_HEIGHT))
        .flex_none()
        .bg(rgb(theme::CONTENT_BG))
        .child(
            div()
                .w_full()
                .h(px(HEADER_HEIGHT - DIVIDER_HEIGHT))
                .flex_none()
                .flex()
                .items_center()
                .child(content),
        )
        // 分隔线不参与内容居中,全屏按钮与其手势保护区随内容行一起对齐。
        .child(
            div()
                .w_full()
                .h(px(DIVIDER_HEIGHT))
                .flex_none()
                .bg(rgb(theme::PANEL_DIVIDER)),
        )
}
