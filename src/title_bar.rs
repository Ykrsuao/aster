use std::time::{Duration, Instant};

use gpui::*;
use gpui_component::{h_flex, Icon};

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
        (rgb(0xC42B1C), rgb(0xFFFFFF))
    } else {
        (rgb(0xE9E9E9), rgb(theme::ICON_STRONG))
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
                .child(Icon::empty().path("icons/chevron-down.svg").size(px(13.))),
        )
}

/// 顶条(图层1 的一段):高度 31、左内边距 9,钉在图层1 的上缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左侧整段为系统
/// 拖拽区(双击最大化由系统处理);右侧为头像 + 自绘窗口控制按钮。
pub fn title_bar(window: &Window) -> impl IntoElement {
    h_flex()
        .id("title-bar")
        .w_full()
        .h(px(31.))
        .flex_none()
        .justify_between()
        // 左侧:纯可拖拽空白
        .child(
            h_flex()
                .h_full()
                .flex_1()
                .pl(px(9.))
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

/// 露出/盖回动画时长(秒):渲染动画与 size_now 推算共用,保证反向续走的
/// 起点对准屏上实际尺寸。
const ANIM_SECS: f32 = 0.15;
/// 栏体高度。
const BAR_H: f32 = 31.;

/// 展开状态:隐藏 / 展开 / 收回动画中(盖回动画播完后转 Hidden 卸载)。
#[derive(PartialEq)]
enum Reveal {
    Hidden,
    Open,
    Closing,
}

/// 上缘垫片:流内的透明让位块,高 0→31 的动画把白纸上缘推开/放回,
/// 垫片区露出钉在图层1 的顶条。展开/收回统一由 app.rs 根视图的 mouse-move
/// 策略驱动(朝上缘的纵向移动才展开,越过收回线才收)。
pub struct TitleBarReveal {
    state: Reveal,
    /// 每次状态切换自增:动画按新段参数重放 + 收回定时器防串台。
    epoch: usize,
    /// 本段动画的起点高度:中途反向时从当前高度续走,不从端点重放闪跳。
    anim_from: f32,
    /// 本段动画的开始时刻,配合缓动式推算当前高度。
    anim_started: Instant,
}

impl TitleBarReveal {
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

    /// 当前屏上高度:按本段动画的起点、目标与已播时长推算(与渲染动画同式)。
    fn size_now(&self) -> f32 {
        let target = if self.state == Reveal::Open {
            BAR_H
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

impl Render for TitleBarReveal {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if self.state == Reveal::Hidden {
            // 隐藏态:完全不渲染(触发由 app.rs 根视图统一处理)
            return div().into_any_element();
        }
        // 透明垫片:无内容,只做高度动画把纸的上缘推开/放回,露出图层1
        // 钉死的顶条——图标不参与动画("纸伸缩、栏不动")。
        // 起点取 anim_from:中途反向时从当前高度续走,不闪跳。
        let from = self.anim_from;
        let spacer = || div().w_full().flex_none();
        match self.state {
            Reveal::Open => spacer()
                .with_animation(
                    ("titlebar-uncover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |bar, delta| bar.h(px(from + (BAR_H - from) * delta)),
                )
                .into_any_element(),
            Reveal::Closing => spacer()
                .with_animation(
                    ("titlebar-cover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |bar, delta| bar.h(px(from * (1. - delta))),
                )
                .into_any_element(),
            Reveal::Hidden => unreachable!(),
        }
    }
}
