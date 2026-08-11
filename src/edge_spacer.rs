use gpui::*;

use crate::reveal::{collapse_and_unmount, HasReveal, RevealState, ANIMATION_DURATION};

/// 栏体尺寸:三条边一律 31px。触发区宽度同源(见 `app.rs::TRIGGER`)。
pub const BAR_SIZE: f32 = 31.;

/// 垫片让位的方向:决定动画改的是宽还是高。
#[derive(Clone, Copy)]
pub enum SpacerAxis {
    /// 左缘垫片:改宽,把纸的左缘往右推。
    Width,
    /// 上/下缘垫片:改高,把纸的上/下缘推开。
    Height,
}

/// 边缘垫片:图层2 布局流里的透明让位块,尺寸 0→31 的动画把纸的一条边推开/
/// 放回,露出钉在图层1 的对应栏。
///
/// 它自己什么都不画——没有 child、没有背景色。露出来的图标全程钉在图层1 上
/// 一动不动(「纸伸缩、栏不动」);换成让栏体自己从 -31 滑进来的话,13px 图标
/// 会在亚像素位移里发虚,展开/收回还要做图标交接。
///
/// 左/上/下三条边共用本类型,只有轴与元素 id 不同;展开与收回统一由 app.rs
/// 根视图的 mouse-move 策略驱动。会话面板(`SidebarPanel`)不是垫片——它有底色
/// 有内容,只是同样复用 [`RevealState`] 这套开合状态机。
pub struct EdgeSpacer {
    reveal: RevealState,
    axis: SpacerAxis,
    /// 动画 id 前缀。三个实例必须各不相同,否则 gpui 按 id 存的动画进度会串台。
    key: &'static str,
}

impl HasReveal for EdgeSpacer {
    fn reveal(&mut self) -> &mut RevealState {
        &mut self.reveal
    }
}

impl EdgeSpacer {
    /// 初始一律隐藏(纸铺满,三条边都收着)。
    pub fn new(axis: SpacerAxis, key: &'static str) -> Self {
        Self {
            reveal: RevealState::hidden(),
            axis,
            key,
        }
    }

    pub fn is_expanded(&self) -> bool {
        self.reveal.is_open()
    }

    pub fn expand(&mut self, cx: &mut Context<Self>) {
        if self.reveal.expand(BAR_SIZE) {
            cx.notify();
        }
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        collapse_and_unmount(self, BAR_SIZE, cx);
    }
}

impl Render for EdgeSpacer {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let Some(animation) = self.reveal.animation() else {
            // 隐藏态:完全不渲染(触发由 app.rs 根视图统一处理)
            return div().into_any_element();
        };
        let axis = self.axis;
        // 让位那一维之外的另一维撑满,交给 flex 容器定位
        let spacer = match axis {
            SpacerAxis::Width => div().h_full(),
            SpacerAxis::Height => div().w_full(),
        }
        .flex_none();
        // 开合共用一条插值(见 RevealAnimation::size_at):中途反向时从当前屏上
        // 尺寸续走,不从端点重放闪跳。epoch 必须进**动画 id**——gpui 按动画元素
        // 自身的 id 存进度,oneshot 播完即停,id 不变就永不重放。
        spacer
            .with_animation(
                (self.key, animation.epoch),
                Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
                move |spacer, delta| {
                    let size = px(animation.size_at(delta, BAR_SIZE));
                    match axis {
                        SpacerAxis::Width => spacer.w(size),
                        SpacerAxis::Height => spacer.h(size),
                    }
                },
            )
            .into_any_element()
    }
}
