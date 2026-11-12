//! 模式、选中项、变更通知与滑块展示共用一个持久状态。元素卸载不会重建播放时钟。
//! 面板、输入区与主区内容共享这个状态，模式决定输入卡布局，入口选择决定主区内容。
//! 选择实际变化时只通知这个状态实体，调用方无需再为读者补发通知。
//!
//! 2026-10-15 复现过：Work 切 Chat 已完成，离开 Agent 再回来时，旧 ModeView 的
//! 起点仍在 Work，而 AnimationElement 的时钟从零开始。只在面板 open 时复位
//! 够不到切页路径；这里统一采样，重新展示直接落到当前模式。
//!
//! 切换器的渲染([`mode_switcher`])也在这里,滑块位置直接取本状态采样出的
//! [`ModeView::slider_position`]。

use std::time::{Duration, Instant};

use gpui::*;
use gpui_component::{h_flex, Icon};

use super::{PanelEntry, PanelView, SidebarPanel, PANEL_GUTTER};
use crate::assets::icons;
use crate::theme;

/// 继续沿用原来的 200ms 快起慢停；计时与缓动随模式状态保留，不随元素重建。
const SLIDE_DURATION: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mode {
    Work,
    Code,
}

impl Mode {
    fn slider_pos(self) -> f32 {
        match self {
            Self::Work => 0.,
            Self::Code => 1.,
        }
    }
}

/// 同一次展示的不可变快照；调用方不再接触动画身份、起点或进度。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ModeView {
    pub(super) current: Mode,
    pub(super) selected: Option<PanelEntry>,
    pub(super) slider_position: f32,
}

struct Slide {
    from: f32,
    started: Instant,
}

pub(crate) struct ModeSwitch {
    current: Mode,
    selected: Option<PanelEntry>,
    slide: Option<Slide>,
    was_shown: bool,
}

impl ModeSwitch {
    pub(crate) fn new() -> Self {
        Self {
            current: Mode::Work,
            selected: Some(PanelEntry::NewChat),
            slide: None,
            was_shown: false,
        }
    }

    pub(crate) fn current(&self) -> Mode {
        self.current
    }

    /// 主区与入口行读取同一选中项，避免项目页和左面板的选中效果不同步。
    pub(crate) fn selected(&self) -> Option<PanelEntry> {
        self.selected
    }

    /// 切模式只换模式与滑块;两种模式排同样的入口行,选中项原样保留。
    pub(super) fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.current == mode {
            return;
        }

        // 连续切换仍从旧模式的端点起步，不改成从屏上瞬时位置续走。
        self.slide = (!cx.reduce_motion()).then(|| Slide {
            from: self.current.slider_pos(),
            started: cx.background_executor().now(),
        });
        self.current = mode;
        cx.notify();
    }

    pub(super) fn select_entry(&mut self, selected: Option<PanelEntry>, cx: &mut Context<Self>) {
        if self.selected == selected {
            return;
        }

        self.selected = selected;
        cx.notify();
    }

    /// 每次宿主渲染都经过这里，包括切页或面板关闭而没有切换器元素的那一帧。
    /// shown 表示 Agent 页且面板目标开启；从未展示到展示的同一条规则同时覆盖
    /// 页面返回、按钮重开与拖拽反向展开，无需各入口再记得复位。
    pub(super) fn present(&mut self, shown: bool, window: &mut Window, cx: &App) -> ModeView {
        if cx.reduce_motion() || (shown && !self.was_shown) {
            self.slide = None;
        }
        self.was_shown = shown;

        let target = self.current.slider_pos();
        let slider_position = if let Some(slide) = &self.slide {
            let elapsed = cx
                .background_executor()
                .now()
                .saturating_duration_since(slide.started);
            if elapsed >= SLIDE_DURATION {
                self.slide = None;
                target
            } else {
                let progress =
                    ease_out_quint()(elapsed.as_secs_f32() / SLIDE_DURATION.as_secs_f32());
                slide.from + (target - slide.from) * progress
            }
        } else {
            target
        };

        // 收回中的面板仍可按同一时钟画完滑块，帧由面板收回动画驱动；离页后不空转。
        // 到点直接清除播放，不排异步收尾任务，也不留下可被重挂载复活的旧起点。
        if shown && self.slide.is_some() {
            window.request_animation_frame();
        }
        ModeView {
            current: self.current,
            selected: self.selected,
            slider_position,
        }
    }
}

/// 切换器的一项:图标 + 文字,当前模式通过滑块、深色与字重强调。
///
/// 两项除模式/图标/文案外完全同构。抽出来不是为了省行数,是为了改样式时不会
/// 只改一侧——原先两块 36 行逐字复制,漏改一处切换器就左右不对称。
fn mode_item(
    mode: Mode,
    current: Mode,
    icon: &'static str,
    label: &'static str,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let e = entity.clone();
    let active = mode == current;
    h_flex()
        .id(match mode {
            Mode::Work => "panel-mode-work",
            Mode::Code => "panel-mode-code",
        })
        .debug_selector(move || match mode {
            Mode::Work => "panel-mode-work".into(),
            Mode::Code => "panel-mode-code".into(),
        })
        .flex_1()
        .min_w_0()
        .h_full()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .relative()
        .text_color(rgb(if active {
            colors.panel_icon
        } else {
            colors.switch_inactive_ink
        }))
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            e.update(cx, |panel, cx| panel.set_mode(mode, cx))
        })
        .child(Icon::empty().path(icon).size(px(icons::box_px(icon))))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(rgb(if active {
                    colors.panel_text
                } else {
                    colors.switch_inactive_ink
                }))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .child(label),
        )
}

/// 模式切换器:中性浅槽与白色滑块,滑块跟随选中项。
/// 顶部与左右外边距共用 PANEL_GUTTER,两侧与入口行对齐,不额外叠阴影。
pub(super) fn mode_switcher(
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let mode = v.mode;
    let current = mode.current;
    let switcher_w = v.width - 2. * PANEL_GUTTER;
    let switcher_h = 31.;
    // 四边共用内衬,让滑块在两端停靠时的侧边留白与上下相等。
    let inset = 2.;
    // 滑块圆角与槽同心:槽半径减去内衬,两端停靠时转角留白与直边一样宽。
    let radius = 7.;
    let item_w = (switcher_w - 2. * inset) / 2.;

    h_flex()
        .w(px(switcher_w))
        .h(px(switcher_h))
        .flex_none()
        .mx(px(PANEL_GUTTER))
        .mt(px(PANEL_GUTTER))
        .bg(rgb(colors.switch_track_bg))
        .rounded(px(radius))
        .p(px(inset))
        .relative()
        .child({
            // 唯一按算出的坐标绝对定位的元素:滑块要停在两项之间的任意插值位置
            // (`slider_position` 由 0 到 1),flex 排不出这些中间态。
            div()
                .debug_selector(|| "panel-mode-slider".into())
                .absolute()
                .left(px(inset + mode.slider_position * item_w))
                .top(px(inset))
                .w(px(item_w))
                .h(px(switcher_h - 2. * inset))
                .bg(rgb(colors.switch_slider_bg))
                .rounded(px(radius - inset))
                .border_1()
                .border_color(rgba(colors.card_border))
        })
        .child(mode_item(
            Mode::Work,
            current,
            icons::LIST_TODO,
            "Work",
            entity,
            colors,
        ))
        .child(mode_item(
            Mode::Code,
            current,
            icons::CODE_XML,
            "Code",
            entity,
            colors,
        ))
}

#[cfg(test)]
mod lifecycle_tests;
