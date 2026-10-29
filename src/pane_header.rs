//! 主区标题栏与右面板标签栏共用栏高,与窗口最上方的系统窗控栏分开。

use gpui::*;
use gpui_component::v_flex;

use crate::chrome::{TEXT_LINE_H, TEXT_SIZE};
use crate::theme;

// 内部栏位单独加高,不连带改变系统窗控栏与全屏按钮的尺寸。
const HEADER_HEIGHT: f32 = 40.;
const DIVIDER_HEIGHT: f32 = 1.;

/// Agent 页随栏位一起显示纯文字「聊天」标题,不另占正文高度。
pub fn title_bar(show_chat_title: bool) -> impl IntoElement {
    header(
        "content-title-bar",
        div().children(show_chat_title.then(|| {
            div()
                .debug_selector(|| "empty-chat-title".into())
                .px(px(24.))
                .text_size(px(TEXT_SIZE))
                .line_height(px(TEXT_LINE_H))
                .text_color(rgb(theme::ICON_STRONG))
                .child("聊天")
        })),
    )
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
