use std::time::{Duration, Instant};

use gpui::*;
use gpui_component::{
    h_flex,
    tooltip::{ManagedTooltipExt as _, TooltipPlacement},
    Icon,
};

use crate::sidebar::refined_tooltip;
use crate::sidebar_panel::SidebarPanel;
use crate::theme;

/// 栏内工具图标:静置灰、悬停加深 + 手型 + 悬停文字提示(颜色设在包装层,Icon 继承)。
fn bar_icon(path: &'static str, tooltip: &'static str) -> impl IntoElement {
    div()
        .id(path)
        .cursor_pointer()
        .text_color(rgb(theme::ICON))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .managed_tooltip_at(TooltipPlacement::Above, refined_tooltip(tooltip))
        .child(Icon::empty().path(path).size(px(13.)))
}

/// 可切换的开关图标:同 bar_icon,但带点击回调 + active 常亮(展开态点亮为 ICON_STRONG)。
fn toggle_icon(
    path: &'static str,
    tooltip: &'static str,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let base = if active {
        rgb(theme::ICON_STRONG)
    } else {
        rgb(theme::ICON)
    };
    div()
        .id(path)
        .cursor_pointer()
        .text_color(base)
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .managed_tooltip_at(TooltipPlacement::Above, refined_tooltip(tooltip))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::empty().path(path).size(px(13.)))
}

fn divider() -> impl IntoElement {
    div().w(px(1.)).h(px(14.)).bg(rgb(theme::BORDER))
}

/// 无分割线处的等宽透明「线槽」:让无线的相邻图标与有线的共用同一目视距
/// (gap8 + 槽1 + gap8 = 17px),分割线只是给槽上色,距离不变。
fn slot() -> impl IntoElement {
    div().w(px(1.)).h(px(14.))
}

/// 底条(图层1 的一段):高度 31、左右内边距 9,钉在图层1 的下缘,纸伸缩时不动。
/// 无背景无边框——背景/边线都在图层1 整底上,这里只放图标:左右两组 + 竖分隔线。
/// 图标统一 Lucide;相邻图标目视距一律 17px(gap8+槽1+gap8),无分割线的图标对
/// 经透明线槽对齐到与有线的相同距离。
pub fn status_bar(panel: &Entity<SidebarPanel>, panel_open: bool) -> impl IntoElement {
    let panel_toggle = panel.clone();
    h_flex()
        .w_full()
        .h(px(31.))
        .flex_none()
        .items_center()
        .justify_between()
        .px(px(9.))
        // 左组:侧栏开关 | Agent | 搜索
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(toggle_icon(
                    // 打开态换左格填实的变体,呼应"面板已在左侧展开"
                    if panel_open {
                        "icons/panel-left-filled.svg"
                    } else {
                        "icons/panel-left.svg"
                    },
                    "切换面板",
                    panel_open,
                    move |_, cx| panel_toggle.update(cx, |p, cx| p.toggle(cx)),
                ))
                .child(divider())
                .child(bar_icon("icons/origami.svg", "Agent"))
                .child(divider())
                .child(bar_icon("icons/search.svg", "搜索")),
        )
        // 右组:终端 bug | git 文件树 | 树视图
        .child(
            h_flex()
                .items_center()
                .gap(px(8.))
                .child(bar_icon("icons/square-terminal.svg", "终端"))
                .child(slot())
                .child(bar_icon("icons/bug.svg", "调试"))
                .child(divider())
                .child(bar_icon("icons/git-branch.svg", "Git 分支"))
                .child(slot())
                .child(bar_icon("icons/list-tree.svg", "文件树"))
                .child(divider())
                .child(bar_icon("icons/folder-tree.svg", "树视图")),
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

/// 下缘垫片:流内的透明让位块,高 0→31 的动画把白纸下缘推开/放回,
/// 垫片区露出钉在图层1 的底条。展开/收回统一由 app.rs 根视图的 mouse-move
/// 策略驱动(朝下缘的纵向移动才展开,越过收回线才收)。
pub struct StatusBarReveal {
    state: Reveal,
    /// 每次状态切换自增:动画按新段参数重放 + 收回定时器防串台。
    epoch: usize,
    /// 本段动画的起点高度:中途反向时从当前高度续走,不从端点重放闪跳。
    anim_from: f32,
    /// 本段动画的开始时刻,配合缓动式推算当前高度。
    anim_started: Instant,
}

impl StatusBarReveal {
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

impl Render for StatusBarReveal {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if self.state == Reveal::Hidden {
            // 隐藏态:完全不渲染(触发由 app.rs 根视图统一处理)
            return div().into_any_element();
        }
        // 透明垫片:无内容,只做高度动画把纸的下缘推开/放回,露出图层1
        // 钉死的底条——图标不参与动画("纸伸缩、栏不动")。
        // 起点取 anim_from:中途反向时从当前高度续走,不闪跳。
        let from = self.anim_from;
        let spacer = || div().w_full().flex_none();
        match self.state {
            Reveal::Open => spacer()
                .with_animation(
                    ("statusbar-uncover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |bar, delta| bar.h(px(from + (BAR_H - from) * delta)),
                )
                .into_any_element(),
            Reveal::Closing => spacer()
                .with_animation(
                    ("statusbar-cover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |bar, delta| bar.h(px(from * (1. - delta))),
                )
                .into_any_element(),
            Reveal::Hidden => unreachable!(),
        }
    }
}
