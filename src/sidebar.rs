use gpui::*;
use gpui_component::{
    tooltip::{ManagedTooltipExt as _, TooltipPlacement},
    v_flex, Icon,
};

use crate::reveal::{RevealPhase, RevealState, ANIMATION_DURATION, HIDE_DELAY};
use crate::theme;

/// 精致 tooltip:白底浮层、12px 蓝灰字、圆角 6px、发丝边框、两层软阴影
/// (与输入卡同族),比默认 tooltip 更轻、更贴合 Aether 的视觉体系。
/// 三栏图标共用。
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
            .shadow(vec![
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
            ])
            .build(window, cx)
    }
}

/// 栏内导航图标:静置灰、悬停加深 + 手型 + 悬停文字提示(颜色设在包装层,Icon 继承)。
fn rail_icon(path: &'static str, tooltip: &'static str) -> impl IntoElement {
    div()
        .id(path)
        .cursor_pointer()
        .text_color(rgb(theme::ICON))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .managed_tooltip_at(TooltipPlacement::Right, refined_tooltip(tooltip))
        .child(Icon::empty().path(path).size(px(13.)))
}

/// 左柱(图层1 的一段):31px 宽、全窗高,钉在图层1 的左缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放导航图标(Agent /
/// 工作台 / 知识库);会话用单气泡 message-square——双气泡曲线在 13px 下发虚。
/// 顶部不放 Logo 角格——Logo 是唯一一枚,由 app.rs 单独钉在图层1 左上角。
pub fn sidebar_rail() -> impl IntoElement {
    v_flex()
        .id("sidebar-rail")
        .w(px(31.))
        .h_full()
        .flex_none()
        .items_center()
        // 顶部 31px 留白:避开图层1 左上角的 Logo 格(同高),导航图标从 y=42 开始
        .child(div().h(px(31.)))
        .child(
            v_flex()
                .items_center()
                // 17px 对齐底栏相邻图标目视距(gap8+线槽1+gap8)
                .gap(px(17.))
                .pt(px(10.))
                .child(rail_icon("icons/message-square.svg", "会话"))
                .child(rail_icon("icons/layout-dashboard.svg", "工作台"))
                .child(rail_icon("icons/library.svg", "知识库")),
        )
}

/// 栏体宽度。
const RAIL_W: f32 = 31.;

/// 左缘垫片:流内的透明让位块,宽 0→31 的动画把白纸左缘推开/放回,
/// 垫片区露出钉在图层1 的左柱。展开/收回统一由 app.rs 根视图的 mouse-move
/// 策略驱动(朝左缘的横向移动才展开,越过收回线才收)。
pub struct Sidebar {
    reveal: RevealState,
}

impl Sidebar {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealState::hidden(),
        }
    }

    pub fn is_expanded(&self) -> bool {
        self.reveal.is_open()
    }

    pub fn expand(&mut self, cx: &mut Context<Self>) {
        if self.reveal.expand(RAIL_W) {
            cx.notify();
        }
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        let Some(epoch) = self.reveal.collapse(RAIL_W) else {
            return;
        };
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HIDE_DELAY).await;
            this.update(cx, |bar, cx| {
                if bar.reveal.finish_collapse(epoch) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let Some(animation) = self.reveal.animation() else {
            // 隐藏态:完全不渲染(触发由 app.rs 根视图统一处理)
            return div().into_any_element();
        };
        // 透明垫片:无内容,只做宽度动画把纸的左缘推开/放回,露出图层1
        // 钉死的左柱——图标不参与动画("纸伸缩、栏不动")。
        // 起点取 anim_from:中途反向时从当前宽度续走,不闪跳。
        let from = animation.from;
        match animation.phase {
            RevealPhase::Open => div()
                .h_full()
                .flex_none()
                .with_animation(
                    ("sidebar-uncover", animation.epoch),
                    Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
                    move |wrap, delta| wrap.w(px(from + (RAIL_W - from) * delta)),
                )
                .into_any_element(),
            RevealPhase::Closing => div()
                .h_full()
                .flex_none()
                .with_animation(
                    ("sidebar-cover", animation.epoch),
                    Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
                    move |wrap, delta| wrap.w(px(from * (1. - delta))),
                )
                .into_any_element(),
            RevealPhase::Hidden => unreachable!(),
        }
    }
}
