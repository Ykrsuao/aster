use gpui::*;
use gpui_component::{h_flex, Icon};

use crate::chrome::{BAR_SIZE, ICON_INSET, ICON_SIZE};
use crate::theme;

/// 品牌 Logo 图(12×16):钉在图层1左上角的唯一一枚,纯展示。
pub fn logo_img() -> impl IntoElement {
    img("titlebar-logo.png")
        .w(px(12.))
        .h(px(16.))
        // PNG 画布内容偏上(上留白 2px/下留白 4px):mt(2) 让墨水实际下移 1px 居中
        .mt(px(2.))
        .object_fit(ObjectFit::Contain)
}

/// 窗口控制按钮(— □ ×):自绘以统一进 #666666 图标灰体系——组件版把颜色
/// 写死为主题前景色(近黑),与侧栏/底栏图标不一致;图标用自绘 11px 网格
/// 钉像素一族(icons/window-*.svg),线重一致且直边满实度,组件库自带的
/// 三枚网格各异、缩小后发虚。点击/悬停命中交给系统窗口控制区
/// (WindowControlArea),与组件同机制,无需自己处理事件。
fn control_button(
    id: &'static str,
    icon_path: &'static str,
    area: WindowControlArea,
    danger: bool,
) -> impl IntoElement {
    // 关闭钮沿用 Windows 惯例:悬停红底白叉;其余悬停浅灰底 + 图标加深
    let (hover_bg, hover_fg) = if danger {
        (
            rgb(theme::WINDOW_CLOSE_HOVER_BG),
            rgb(theme::WINDOW_CLOSE_HOVER_FG),
        )
    } else {
        (rgb(theme::WINDOW_CTRL_HOVER_BG), rgb(theme::ICON_STRONG))
    };
    div()
        .id(id)
        .flex()
        .w(px(34.))
        .h_full()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(rgb(theme::ICON))
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .window_control_area(area)
        // 11px 图标盒在 31px 栏居中落半像素、图形略偏上,mt 1px 把墨迹压到栏真中心(y=15)
        .child(Icon::empty().path(icon_path).size(px(11.)).mt(px(1.)))
}

/// 登录入口:「Sign in」文字 + 下拉小箭头,两者是独立控件——各自悬停各自加深,
/// 互不联动;整块手型。文案用英文:12px 小字下中文字形笔画糊、比拉丁字母显脏
/// (2026-07-28 用户定)。纯视觉占位(裸形态落在图层1上),暂无点击逻辑。
fn login_area() -> impl IntoElement {
    h_flex()
        .id("titlebar-login")
        .h_full()
        .flex_shrink_0()
        .items_center()
        .gap(px(14.))
        .px(px(8.))
        .cursor_pointer()
        .child(
            div()
                .id("titlebar-login-text")
                .text_size(px(11.))
                // 钉 17px 整数行高:默认 φ×11≈17.8 的行盒在 31px 栏里居中会落半像素;
                // 17px 得偏移 7 整数。拉丁字母行盒本就居中,不像中文要补 1px 光学下压
                .line_height(px(17.))
                .text_color(rgb(theme::ICON))
                .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
                .child("Sign in"),
        )
        .child(
            div()
                .id("titlebar-login-caret")
                .text_color(rgb(theme::ICON))
                .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
                // 13px 盒在 31px 栏居中即整数偏移 9,不加补偿
                .child(
                    Icon::empty()
                        .path("icons/chevron-down.svg")
                        .size(px(ICON_SIZE)),
                ),
        )
}

/// 顶条(图层1 的一段):高度 31、左内边距 9,钉在图层1 的上缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左侧整段为系统
/// 拖拽区(双击最大化由系统处理);右侧为头像 + 自绘窗口控制按钮。
pub fn title_bar(window: &Window) -> impl IntoElement {
    h_flex()
        .id("title-bar")
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        .justify_between()
        // 左侧:纯可拖拽空白
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .pl(px(ICON_INSET))
                .window_control_area(WindowControlArea::Drag),
        )
        // 右侧:头像 + 最小化 / 最大化(还原) / 关闭
        .child(
            h_flex()
                .h_full()
                .flex_shrink_0()
                .child(login_area())
                .child(control_button(
                    "win-min",
                    "icons/window-minimize.svg",
                    WindowControlArea::Min,
                    false,
                ))
                .child(control_button(
                    "win-max",
                    if window.is_maximized() {
                        "icons/window-restore.svg"
                    } else {
                        "icons/window-maximize.svg"
                    },
                    WindowControlArea::Max,
                    false,
                ))
                .child(control_button(
                    "win-close",
                    "icons/window-close.svg",
                    WindowControlArea::Close,
                    true,
                )),
        )
}
