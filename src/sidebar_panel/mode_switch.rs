//! 模式、选中项与滑块展示共用一个持久状态。元素卸载不会重建播放时钟。
//!
//! 2026-10-15 复现过：Work 切 Chat 已完成，离开 Agent 再回来时，旧 ModeView 的
//! 起点仍在 Work，而 AnimationElement 的时钟从零开始。只在面板 open 时复位
//! 够不到切页路径；这里统一采样，重新展示直接落到当前模式。

use std::time::{Duration, Instant};

use gpui::{ease_out_quint, App, Window};

use super::PanelEntry;

/// 继续沿用原来的 200ms 快起慢停；计时与缓动随模式状态保留，不随元素重建。
const SLIDE_DURATION: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mode {
    Work,
    // 界面名称为 Chat;沿用原模式身份与状态转移。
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

pub(super) struct ModeSwitch {
    current: Mode,
    selected: Option<PanelEntry>,
    slide: Option<Slide>,
    was_shown: bool,
}

impl ModeSwitch {
    pub(super) fn new() -> Self {
        Self {
            current: Mode::Work,
            selected: Some(PanelEntry::NewTask),
            slide: None,
            was_shown: false,
        }
    }

    pub(super) fn set_mode(&mut self, mode: Mode, cx: &App) -> bool {
        if self.current == mode {
            return false;
        }

        // 连续切换仍从旧模式的端点起步，不改成从屏上瞬时位置续走。
        self.slide = (!cx.reduce_motion()).then(|| Slide {
            from: self.current.slider_pos(),
            started: cx.background_executor().now(),
        });
        self.current = mode;
        if self.selected.is_some_and(|entry| !entry.visible_in(mode)) {
            self.selected = Some(PanelEntry::NewTask);
        }
        true
    }

    pub(super) fn select_entry(&mut self, selected: Option<PanelEntry>) -> bool {
        if self.selected == selected {
            return false;
        }

        self.selected = selected;
        true
    }

    /// 每次宿主渲染都经过这里，包括切页或面板关闭而没有切换器元素的那一帧。
    /// shown 表示会话页且面板目标开启；从未展示到展示的同一条规则同时覆盖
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

#[cfg(test)]
mod lifecycle_tests;
