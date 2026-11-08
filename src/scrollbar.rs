//! 左面板与消息区共用滚动条外观，避免内嵌组件继续使用默认样式。

use gpui::*;
use gpui_component::{
    h_flex,
    scroll::{Scrollbar, ScrollbarMode},
};

use crate::theme;

/// 滑块离视口右缘的留白。3 → 4(2026-10-28):左面板调宽柄骑线后占面板右缘内侧
/// 半个柄宽(4px)且画在滚动条之上,留白不足 4 时滑块最右一列会被柄抢走按下。
pub const EDGE_GAP: f32 = crate::drag_session::HANDLE_W / 2.;
const THUMB_WIDTH: f32 = 6.;
// 缩短的是比例长度，滚动范围仍由各自的真实内容决定。
const LENGTH_SCALE: f32 = 0.6;

pub fn vertical(
    scrollbar: Scrollbar,
    viewport_selector: &'static str,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    h_flex()
        .absolute()
        .inset_0()
        .child(
            div()
                .debug_selector(move || viewport_selector.into())
                .relative()
                .flex_1()
                .h_full()
                .child(
                    scrollbar
                        .mode(ScrollbarMode::Always)
                        .viewport_from_layout()
                        .styles(|styles| {
                            styles
                                .thumb(|thumb| {
                                    thumb
                                        .width(px(THUMB_WIDTH))
                                        .inset(px(0.))
                                        .radius(px(THUMB_WIDTH / 2.))
                                        .length_scale(LENGTH_SCALE)
                                        .bg(rgb(colors.scrollbar_thumb))
                                })
                                .thumb_hover(|thumb| thumb.bg(rgb(colors.scrollbar_thumb_hover)))
                                .thumb_active(|thumb| thumb.bg(rgb(colors.scrollbar_thumb_hover)))
                        }),
                ),
        )
        // 留白由覆盖层承担，滑块在所有交互状态保持相同的宽度和位置。
        .child(div().w(px(EDGE_GAP)).h_full().flex_none())
}
