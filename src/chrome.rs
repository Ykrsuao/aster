//! 图层1 chrome 的公共规格与构件:栏宽、13px 图标包装、悬停提示、卡片阴影。
//!
//! 收在一处是因为这几样横跨三条栏与输入卡,原先各处都是副本:
//! - `rail_icon` / `bar_icon` / `hover_icon` 三份逐字相同的实现分居三个文件,
//!   只有 tooltip 方位与 id 来源不同;改一次 hover 手感要动三处。
//! - `refined_tooltip` 借住在 `sidebar.rs`(该文件按约定「只装图层1 的纯函数」),
//!   却被 `status_bar.rs` 与 `ai_input.rs` 反向引用。
//! - 两层软阴影在 tooltip 与输入卡各抄了一遍,逐字段相同。
//! - 栏宽 31 在五个文件里有十份字面量副本。

use gpui::*;
use gpui_component::{tooltip::ManagedTooltipExt as _, Icon, Placement};

use crate::theme;

/// 栏体尺寸:三条边一律 31px。
///
/// 奇数是刻意的——31 栏里居中的 13 图标盒偏移 (31-13)/2=9 才落整像素,
/// 偶数栏会让整枚图标坐在半像素上发虚(见 CLAUDE.md 视觉准则)。
/// 图层1 三条栏、图层2 三块垫片、边缘手势的触发区宽度全部同源于此,
/// 不是「某几处高度恰好都是 31」。
pub const BAR_SIZE: f32 = 31.;

/// chrome 小图标的边长。指**图标盒**,与同为 13 的正文字号各调各的——
/// 数值相同是巧合,不要拿这个常量去设 `text_size`。
pub const ICON_SIZE: f32 = 13.;

/// 卡片两层软阴影:近层贴触(小偏移小模糊)+ 远层环境(大偏移大模糊),
/// 两层才有「浮」的体积感。输入卡与悬停提示共用同一族浮起感,故只此一份。
pub fn card_shadow() -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: rgba(theme::CARD_SHADOW_NEAR).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: rgba(theme::CARD_SHADOW_FAR).into(),
            offset: point(px(0.), px(12.)),
            blur_radius: px(28.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

/// 精致 tooltip:白底浮层、12px 蓝灰字、圆角 6px、发丝边框、两层软阴影
/// (与输入卡同族),比默认 tooltip 更轻、更贴合 Rivus 的视觉体系。
pub fn refined_tooltip(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| {
        gpui_component::tooltip::Tooltip::new(text)
            .bg(rgb(theme::TOOLTIP_BG))
            .text_color(rgb(theme::TOOLTIP_TEXT))
            .text_size(px(12.))
            .m(px(4.))
            .py_1()
            .px_2()
            .rounded(px(6.))
            .border_1()
            .border_color(rgba(theme::CARD_BORDER))
            .shadow(card_shadow())
            .build(window, cx)
    }
}

/// chrome 上的可点图标:静置灰、悬停加深 + 手型 + 同族浮层提示。
/// 左柱、底栏、输入卡三处共用,只有提示方位不同。
///
/// 颜色设在包装层而非 Icon 上——Icon 不设色时继承 window 文字色,hover 才能生效。
///
/// 用图标路径当元素 id:路径本身在同一层里天然唯一,省掉一个只为起名而存在的参数。
///
/// 返回 `Stateful<Div>` 而非 `impl IntoElement`:底栏的开关图标要在它之上再挂
/// `on_click` 与 active 基色(见 `status_bar::toggle_icon`),封成不透明类型就接不上。
pub fn chrome_icon(
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
) -> Stateful<Div> {
    div()
        .id(path)
        .cursor_pointer()
        .text_color(rgb(theme::ICON))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .managed_tooltip_at(placement, refined_tooltip(tooltip))
        .child(Icon::empty().path(path).size(px(ICON_SIZE)))
}
