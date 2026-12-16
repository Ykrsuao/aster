use gpui::*;

use crate::chrome::BAR_SIZE;
use crate::reveal::{self, RevealController, RevealHost, RevealSpec, TargetState, Timing};

const SURFACE_KEY: &str = "sidebar-spacer";

/// 左侧边缘垫片:图层2 布局流里的透明让位块,宽度 0→31 的动画把中间纸整体右推/放回,
/// 露出钉在图层1 左缘的导航栏。
///
/// 它自己什么都不画——没有 child、没有背景色。露出来的图标全程钉在图层1 上
/// 一动不动(「纸伸缩、栏不动」);换成让栏体自己从 -31 滑进来的话,13px 图标
/// 会在亚像素位移里发虚,展开/收回还要做图标交接。
///
/// 展开与收回由 `app.rs` 根视图的 mouse-move 策略驱动。会话面板(`SidebarPanel`)不是垫片——
/// 它住在中间纸内、有内容,只是同样复用 `reveal` 模块的显隐生命周期。
pub struct EdgeSpacer {
    reveal: RevealController,
}

impl RevealHost for EdgeSpacer {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_extent(&self) -> f32 {
        BAR_SIZE
    }
}

impl EdgeSpacer {
    /// 左栏初始隐藏,由左缘推动手势唤出。
    pub fn new(cx: &mut Context<Self>) -> Self {
        // 让位块只有 31px,走快那一档。
        let spec = RevealSpec::new(SURFACE_KEY, Timing::Spacer);
        Self {
            reveal: RevealController::new(spec, TargetState::Closed, cx),
        }
    }
}

impl Render for EdgeSpacer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        reveal::render(self, window, cx, |_| div().h_full().flex_none())
    }
}
