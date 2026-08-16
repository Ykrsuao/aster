use gpui::*;
use gpui_component::input::TextareaState;

use crate::project::Project;
use crate::theme;

/// 白底主区(图层2"纸"):盖在图层1(三栏图标所在的灰页面)上,三栏展开时
/// 随布局伸缩。输入卡是纸上的内容、对纸居中——栏露出纸伸缩时,卡跟着纸走。
/// 点击卡外的纸面任意处失焦(光标消失、聚焦描边还原):blur 挂在卡的容器上,
/// 用 on_mouse_down_out——只响应"没点到卡"的点击,不拦卡本身的鼠标事件。
pub fn content(
    input: &Entity<TextareaState>,
    focused: bool,
    has_text: bool,
    project: &Entity<Project>,
    project_label: Option<SharedString>,
) -> impl IntoElement {
    div()
        .id("content")
        .flex_1()
        .h_full()
        .bg(rgb(theme::CONTENT_BG))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("input-card")
                // 响应式宽度:上限 760(设计稿几何,1600 窗下逐像素不变);
                // 纸更窄时收窄、与纸边恒保 48 边距——小窗不显霸屏,
                // 面板拖宽挤压时卡收窄而非被裁
                .flex_1()
                .max_w(px(760.))
                .mx(px(48.))
                .on_mouse_down_out(|_, window, _| window.blur())
                .child(crate::ai_input::ai_input(
                    input,
                    focused,
                    has_text,
                    project,
                    project_label,
                )),
        )
}
