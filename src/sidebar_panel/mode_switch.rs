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

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::h_flex;

use super::PanelEntry;
use crate::chrome::BAR_SIZE;
use crate::theme;

/// 继续沿用原来的 200ms 快起慢停；计时与缓动随模式状态保留，不随元素重建。
const SLIDE_DURATION: Duration = Duration::from_millis(200);
/// 主白纸顶缘轻标签尺寸：外框 31px 与顶栏/页头同高，3px 四周留白使内层胶囊与外框完全同心。
const SWITCHER_H: f32 = BAR_SIZE;
const SWITCHER_INSET: f32 = 3.;
const ITEM_W: f32 = 64.;
const SWITCHER_W: f32 = ITEM_W * 2. + SWITCHER_INSET * 2.;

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
pub(crate) struct ModeView {
    pub(crate) current: Mode,
    pub(crate) slider_position: f32,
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
    pub(crate) fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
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

    /// 每次宿主渲染都经过这里，包括切页或切到项目页而没有切换器元素的那一帧。
    /// shown 表示主白纸上的切换器可见；从未展示到展示的同一条规则同时覆盖
    /// 页面返回与从项目页回到新建对话，无需各入口再记得复位。
    pub(crate) fn present(&mut self, shown: bool, window: &mut Window, cx: &App) -> ModeView {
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

        // 离页或切到项目页后不再空转；到点直接清除播放，不留下可被重挂载复活的旧起点。
        if shown && self.slide.is_some() {
            window.request_animation_frame();
        }
        ModeView {
            current: self.current,
            slider_position,
        }
    }
}

/// 切换器的一项：纯文字轻标签，当前项靠浮起胶囊、深墨与字重强调；未选项悬停轻度加深。
///
/// 两项除模式与文案外完全同构，保持左右对称与一致命中区。
fn mode_item(
    mode: Mode,
    current: Mode,
    label: &'static str,
    state: &Entity<ModeSwitch>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let state = state.clone();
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
        .rounded_full()
        .relative()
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
        .when(!active, |item| {
            item.hover(|style| style.text_color(rgb(colors.panel_text)))
        })
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            state.update(cx, |mode_switch, cx| mode_switch.set_mode(mode, cx))
        })
        .child(label)
}

/// 主白纸顶部居中轻标签：无外框柔雾底槽 + 同心浮起胶囊，收起侧栏后仍可直接切换。
pub(crate) fn mode_switcher(
    mode: ModeView,
    state: &Entity<ModeSwitch>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let current = mode.current;

    h_flex()
        .debug_selector(|| "mode-switcher".into())
        .w(px(SWITCHER_W))
        .h(px(SWITCHER_H))
        .flex_none()
        .bg(rgb(colors.switch_track_bg))
        .rounded_full()
        .p(px(SWITCHER_INSET))
        .relative()
        .child({
            // 唯一按算出的坐标绝对定位的元素:滑块要停在两项之间的任意插值位置
            // (`slider_position` 由 0 到 1),flex 排不出这些中间态。
            div()
                .debug_selector(|| "panel-mode-slider".into())
                .absolute()
                .left(px(SWITCHER_INSET + mode.slider_position * ITEM_W))
                .top(px(SWITCHER_INSET))
                .w(px(ITEM_W))
                .h(px(SWITCHER_H - 2. * SWITCHER_INSET))
                .bg(rgb(colors.switch_slider_bg))
                .rounded_full()
                .border_1()
                .border_color(rgba(colors.card_border))
                .shadow(vec![BoxShadow {
                    color: rgba(colors.card_shadow_near).into(),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                    inset: false,
                }])
        })
        .child(mode_item(Mode::Work, current, "Work", state, colors))
        .child(mode_item(Mode::Code, current, "Code", state, colors))
}

#[cfg(test)]
mod lifecycle_tests;
