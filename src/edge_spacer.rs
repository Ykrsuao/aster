use std::time::Instant;

use gpui::*;

use crate::chrome::BAR_SIZE;
use crate::edge_gesture::Edge;
use crate::reveal::{
    self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};

/// 垫片让位的方向:决定动画改的是宽还是高。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpacerAxis {
    /// 左缘垫片:改宽,把纸的左缘往右推。
    Width,
    /// 上/下缘垫片:改高,把纸的上/下缘推开。
    Height,
}

impl SpacerAxis {
    /// 本边的垫片改哪一维。由 [`Edge`] 派生,构造点没有传错的机会。
    fn of(edge: Edge) -> Self {
        match edge {
            Edge::Left => Self::Width,
            Edge::Top | Edge::Bottom => Self::Height,
        }
    }
}

/// 本边垫片的动画 id 前缀。
///
/// 三条边必须互不相同,否则 gpui 按 id 存的动画进度会串台。以前这三个串是
/// `RivusApp::new` 里手写的参数,写重了没有任何提示;现在由 [`Edge`] 派生,
/// 唯一性由本模块的测试守。
fn anim_key(edge: Edge) -> &'static str {
    match edge {
        Edge::Left => "sidebar-spacer",
        Edge::Top => "titlebar-spacer",
        Edge::Bottom => "statusbar-spacer",
    }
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
/// 有内容,只是同样复用 `reveal` 模块的显隐生命周期。
pub struct EdgeSpacer {
    reveal: RevealController,
    axis: SpacerAxis,
    /// 动画 id 前缀,由 [`anim_key`] 按边给出(三条边互不相同)。
    key: &'static str,
}

impl RevealHost for EdgeSpacer {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_spec(&self) -> RevealSpec {
        let dimension = match self.axis {
            SpacerAxis::Width => RevealDimension::Width,
            SpacerAxis::Height => RevealDimension::Height,
        };
        // 让位块只有 31px,走快那一档。
        RevealSpec::new(self.key, BAR_SIZE, dimension, Timing::Spacer)
    }
}

impl EdgeSpacer {
    /// 初始一律隐藏(纸铺满,三条边都收着)。
    ///
    /// **只收一个 `Edge`**:轴与动画 key 都是它的函数,由本模块派生。以前是
    /// `new(axis, key)` 两个参数加一条写在注释里的「三个 key 必须各不相同」,
    /// 而 `RivusApp::new` 里三行中有两行类型完全相同、调换编译照过。
    pub fn new(edge: Edge, cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealController::new(TargetState::Closed, cx),
            axis: SpacerAxis::of(edge),
            key: anim_key(edge),
        }
    }

    /// 收回动画仍在布局里时继续算占用，供边缘手势执行同屏排他。
    ///
    /// **要 `now`**:占用到期即算释放,不押在定时器上(见 `reveal::status`)。
    pub fn is_occupied(&self, now: Instant) -> bool {
        reveal::is_occupied(self, now)
    }

    /// 手势用目标态判断同一条边是否可在收回途中反向展开。
    pub fn is_target_open(&self) -> bool {
        reveal::target(self) == TargetState::Open
    }

    pub fn expand(&mut self, cx: &mut Context<Self>) {
        reveal::set_target(self, TargetState::Open, cx);
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        reveal::set_target(self, TargetState::Closed, cx);
    }
}

impl Render for EdgeSpacer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        reveal::render(self, now, |host| {
            // 让位那一维之外的另一维撑满,交给 flex 容器定位。
            match host.axis {
                SpacerAxis::Width => div().h_full(),
                SpacerAxis::Height => div().w_full(),
            }
            .flex_none()
        })
    }
}

#[cfg(test)]
mod tests {
    // 只导要测的项:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui 的
    // 巨型泛型元素类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制。
    use super::{anim_key, SpacerAxis};
    use crate::edge_gesture::Edge;

    /// 左缘推宽、上下缘推高。这是「纸伸缩、栏不动」在每条边上的具体落法,
    /// 传错轴的结果是那条边的纸往错误方向缩。以前这是构造点手传的参数。
    #[test]
    fn each_edge_pushes_along_the_right_axis() {
        assert_eq!(SpacerAxis::of(Edge::Left), SpacerAxis::Width);
        assert_eq!(SpacerAxis::of(Edge::Top), SpacerAxis::Height);
        assert_eq!(SpacerAxis::of(Edge::Bottom), SpacerAxis::Height);
    }

    /// 三条边的动画 id 前缀必须互不相同,否则 gpui 按 id 存的动画进度串台
    /// (碰一条边,另一条跟着动或者干脆不动)。以前这三个串是手写参数,
    /// 写重了没有任何提示。
    #[test]
    fn every_edge_gets_a_distinct_animation_key() {
        let keys: Vec<_> = Edge::ALL.into_iter().map(anim_key).collect();
        assert_eq!(keys.len(), Edge::COUNT);
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b, "两条边共用动画 id 前缀 {a},开合进度会串台");
            }
            assert!(!a.is_empty(), "动画 id 前缀不能为空");
        }
    }
}
