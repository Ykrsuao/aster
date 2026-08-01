use std::time::{Duration, Instant};

use gpui::*;
use gpui_component::{
    tooltip::{ManagedTooltipExt as _, TooltipPlacement},
    v_flex, Icon,
};

use crate::theme;

/// 精致 tooltip:白底浮层、12px 蓝灰字、圆角 6px、发丝边框、两层软阴影
/// (与输入卡同族),比默认 tooltip 更轻、更贴合 Rivus 的视觉体系。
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

/// 露出/盖回动画时长(秒):渲染动画与 size_now 推算共用,保证反向续走的
/// 起点对准屏上实际尺寸。
const ANIM_SECS: f32 = 0.15;
/// 栏体宽度。
const RAIL_W: f32 = 31.;

/// 展开状态:隐藏 / 展开 / 收回动画中(盖回动画播完后转 Hidden 卸载)。
#[derive(PartialEq)]
enum Reveal {
    Hidden,
    Open,
    Closing,
}

/// 左缘垫片:流内的透明让位块,宽 0→31 的动画把白纸左缘推开/放回,
/// 垫片区露出钉在图层1 的左柱。展开/收回统一由 app.rs 根视图的 mouse-move
/// 策略驱动(朝左缘的横向移动才展开,越过收回线才收)。
pub struct Sidebar {
    state: Reveal,
    /// 每次状态切换自增,作为动画元素 id 的一部分保证动画按新段参数重放,
    /// 也是收回定时器的防串台票据。
    epoch: usize,
    /// 本段动画的起点宽度:中途反向时从当前宽度续走,不从端点重放闪跳。
    anim_from: f32,
    /// 本段动画的开始时刻,配合缓动式推算当前宽度。
    anim_started: Instant,
}

impl Sidebar {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            state: Reveal::Hidden,
            epoch: 0,
            anim_from: 0.,
            anim_started: Instant::now(),
        }
    }

    pub fn is_expanded(&self) -> bool {
        self.state == Reveal::Open
    }

    /// 当前屏上宽度:按本段动画的起点、目标与已播时长推算(与渲染动画同式)。
    fn size_now(&self) -> f32 {
        let target = if self.state == Reveal::Open {
            RAIL_W
        } else {
            0.
        };
        let t = (self.anim_started.elapsed().as_secs_f32() / ANIM_SECS).min(1.);
        let eased = 1. - (1. - t).powi(5); // 与 ease_out_quint 同式
        self.anim_from + (target - self.anim_from) * eased
    }

    pub fn expand(&mut self, cx: &mut Context<Self>) {
        if self.state != Reveal::Open {
            self.anim_from = self.size_now();
            self.anim_started = Instant::now();
            self.state = Reveal::Open;
            self.epoch += 1;
            cx.notify();
        }
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.state != Reveal::Open {
            return;
        }
        self.anim_from = self.size_now();
        self.anim_started = Instant::now();
        self.state = Reveal::Closing;
        self.epoch += 1;
        cx.notify();
        // 盖回动画播完后转 Hidden;epoch 不匹配说明期间又展开过,本定时器作废
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            this.update(cx, |bar, cx| {
                if bar.epoch == epoch && bar.state == Reveal::Closing {
                    bar.state = Reveal::Hidden;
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
        if self.state == Reveal::Hidden {
            // 隐藏态:完全不渲染(触发由 app.rs 根视图统一处理)
            return div().into_any_element();
        }
        // 透明垫片:无内容,只做宽度动画把纸的左缘推开/放回,露出图层1
        // 钉死的左柱——图标不参与动画("纸伸缩、栏不动")。
        // 起点取 anim_from:中途反向时从当前宽度续走,不闪跳。
        let from = self.anim_from;
        match self.state {
            Reveal::Open => div()
                .h_full()
                .flex_none()
                .with_animation(
                    ("sidebar-uncover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |wrap, delta| wrap.w(px(from + (RAIL_W - from) * delta)),
                )
                .into_any_element(),
            Reveal::Closing => div()
                .h_full()
                .flex_none()
                .with_animation(
                    ("sidebar-cover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |wrap, delta| wrap.w(px(from * (1. - delta))),
                )
                .into_any_element(),
            Reveal::Hidden => unreachable!(),
        }
    }
}
