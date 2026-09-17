use crate::resize_drag::{ResizeAction, ResizeDrag, ResizeEdge};

const MIN_WIDTH: f32 = 360.;
const MAX_WIDTH: f32 = 900.;
const MAX_CONTENT_FRACTION: f32 = 0.6;

pub(super) struct PanelLayout {
    resize: ResizeDrag,
    content_width: f32,
    fullscreen: bool,
    reopen_at_minimum: bool,
}

impl PanelLayout {
    pub(super) fn new() -> Self {
        Self {
            resize: ResizeDrag::with_bounds(MIN_WIDTH, ResizeEdge::Left, MIN_WIDTH..=MAX_WIDTH),
            content_width: 0.,
            fullscreen: false,
            reopen_at_minimum: false,
        }
    }

    pub(super) fn set_content_width(&mut self, width: f32) -> bool {
        if width <= 0. || width == self.content_width {
            return false;
        }
        self.content_width = width;
        let max_width = normal_max_width(width);
        if self.fullscreen || self.reopen_at_minimum {
            self.resize.set_max_width_preserving_drag(max_width);
        } else {
            self.resize.set_max_width(max_width);
        }
        true
    }

    pub(super) fn width(&self) -> f32 {
        if self.fullscreen {
            self.content_width
        } else {
            self.resize.width().min(self.content_width)
        }
    }

    pub(super) fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub(super) fn enter_fullscreen(&mut self) -> bool {
        if self.fullscreen {
            return false;
        }
        // 只保留按钮/Escape 这一条入口,进入时保存的普通宽度原样留在 resize 里。
        self.fullscreen = true;
        self.resize.stop();
        true
    }

    pub(super) fn close(&mut self) {
        self.resize.stop();
    }

    pub(super) fn reopen(&mut self) {
        let width = if self.reopen_at_minimum {
            self.fullscreen = false;
            MIN_WIDTH
        } else {
            self.resize.width()
        };
        self.resize.reset_for_reopen(width);
        self.reopen_at_minimum = false;
    }

    pub(super) fn exit_fullscreen(&mut self) -> bool {
        if !self.fullscreen {
            return false;
        }
        self.fullscreen = false;
        self.resize.stop();
        true
    }

    pub(super) fn begin_resize(&mut self) {
        if !self.fullscreen {
            self.resize.begin();
        }
    }

    pub(super) fn end_resize(&mut self) {
        self.resize.stop();
    }

    pub(super) fn drag_to(&mut self, x: f32) -> ResizeAction {
        let action = self.resize.move_to(x);
        if action == ResizeAction::Collapse {
            // 留住当前宽度供收起动画采样,并登记下次按钮重开的最小宽度策略。
            self.reopen_at_minimum = true;
        } else if action == ResizeAction::Expand {
            self.reopen_at_minimum = false;
        }
        action
    }
}

fn normal_max_width(content_width: f32) -> f32 {
    (content_width * MAX_CONTENT_FRACTION)
        .floor()
        .clamp(MIN_WIDTH, MAX_WIDTH)
}

#[cfg(test)]
mod tests {
    use super::{normal_max_width, PanelLayout, MIN_WIDTH};
    use crate::resize_drag::ResizeAction;

    fn panel_at_width(width: f32, content_width: f32) -> PanelLayout {
        let mut panel = PanelLayout::new();
        panel.set_content_width(content_width);
        panel.reopen();
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        let _ = panel.drag_to(1000. + MIN_WIDTH - width);
        assert_eq!(panel.width(), width);
        assert!(!panel.is_fullscreen());
        panel
    }

    #[test]
    fn the_first_open_starts_at_minimum_width() {
        let mut panel = PanelLayout::new();
        panel.set_content_width(1600.);
        panel.reopen();
        assert_eq!(panel.width(), 360.);
        assert!(!panel.is_fullscreen());
    }

    #[test]
    fn button_fullscreen_preserves_the_current_width() {
        for saved in [MIN_WIDTH, 365., 720., 900.] {
            let mut panel = panel_at_width(saved, 1600.);
            assert!(panel.enter_fullscreen());
            assert_eq!(panel.width(), 1600.);
            assert!(!panel.enter_fullscreen());
            assert!(panel.exit_fullscreen());
            assert_eq!(panel.width(), saved);
        }
    }

    #[test]
    fn button_fullscreen_stops_the_active_resize() {
        let mut panel = panel_at_width(420., 1600.);
        panel.enter_fullscreen();
        for x in [0., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 1600.);
        }
        panel.exit_fullscreen();
        for x in [0., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 420.);
        }
    }

    #[test]
    fn button_fullscreen_is_remembered_when_the_panel_reopens() {
        let mut panel = panel_at_width(365., 1600.);
        panel.enter_fullscreen();
        panel.close();
        panel.reopen();
        assert!(panel.is_fullscreen());
        assert_eq!(panel.width(), 1600.);
        panel.exit_fullscreen();
        assert_eq!(panel.width(), 365.);
    }

    #[test]
    fn icon_reopen_keeps_the_last_width() {
        for saved in [MIN_WIDTH, 365., 720., 900.] {
            let mut panel = panel_at_width(saved, 1600.);
            for _ in 0..3 {
                panel.close();
                panel.reopen();
                assert_eq!(panel.width(), saved);
            }
        }
    }

    #[test]
    fn drag_collapse_reopens_at_minimum_even_after_a_fast_drag() {
        let mut panel = panel_at_width(720., 1600.);
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        assert_eq!(panel.drag_to(1700.), ResizeAction::Collapse);
        assert_eq!(panel.width(), 720., "收起动画要从最后可见宽度开始");

        panel.reopen();
        assert_eq!(panel.width(), MIN_WIDTH);
        assert!(!panel.is_fullscreen());
    }

    #[test]
    fn a_drag_cannot_enter_fullscreen_even_past_the_old_buffer() {
        for (content_width, max) in [(800., 480.), (1200., 720.), (1600., 900.)] {
            let mut panel = panel_at_width(max, content_width);
            panel.begin_resize();
            assert_eq!(panel.drag_to(1000.), ResizeAction::None);
            // 曾经的全屏触发点(普通上限 + 缓冲)现在也只是钉在上限。
            assert_eq!(panel.drag_to(0.), ResizeAction::None);
            assert_eq!(panel.width(), max);
            assert!(!panel.is_fullscreen(), "拖拽不再是全屏的入口");
            // 越界位移仍保留:回拖立即跟手,不棘轮。
            assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
            assert_eq!(panel.width(), max - 10.);
        }
    }

    #[test]
    fn a_drag_from_below_the_maximum_pins_at_it_without_a_buffer() {
        let mut panel = panel_at_width(720., 1600.);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        assert_eq!(panel.drag_to(821.), ResizeAction::Resize);
        assert_eq!(panel.width(), 899.);
        assert_eq!(panel.drag_to(820.), ResizeAction::Resize);
        assert_eq!(panel.width(), 900.);
        // 越过旧缓冲全程没有全屏,继续外拖也只报告无动作。
        for x in [800., 561., 560., 0.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 900.);
            assert!(!panel.is_fullscreen());
        }
        // 回拖按本轮锚点(720)的净位移计算,不棘轮。
        assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
        assert_eq!(panel.width(), 710.);
    }

    #[test]
    fn reversing_inside_the_former_upper_buffer_preserves_net_travel() {
        let mut panel = panel_at_width(900., 1600.);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        for x in [880., 740., 0.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 900.);
            assert!(!panel.is_fullscreen());
        }
        assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
        assert_eq!(panel.width(), 890.);
        assert!(!panel.is_fullscreen());
    }

    #[test]
    fn a_new_drag_does_not_keep_previous_overshoot_travel() {
        let mut panel = panel_at_width(900., 1600.);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        // 第一轮大幅过冲:钉在上限,不进全屏。
        assert_eq!(panel.drag_to(0.), ResizeAction::None);
        // 新一轮重新记锚,过冲位移不继承:1010 处投影 890。
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
        assert_eq!(panel.width(), 890.);
        assert!(!panel.is_fullscreen());
    }

    #[test]
    fn a_fast_overshoot_pins_at_the_limit_and_stays_normal() {
        let mut panel = panel_at_width(365., 1200.);
        assert_eq!(panel.drag_to(0.), ResizeAction::Resize);
        assert!(!panel.is_fullscreen());
        assert_eq!(panel.width(), 720.);
        assert!(!panel.exit_fullscreen());
    }

    #[test]
    fn a_held_collapse_reopens_at_net_width_and_clears_the_minimum_reopen_policy() {
        let mut panel = panel_at_width(720., 1600.);
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        for _ in 0..2 {
            assert_eq!(panel.drag_to(2000.), ResizeAction::Collapse);
            assert_eq!(panel.drag_to(1100.), ResizeAction::Expand);
            assert_eq!(panel.width(), 620.);
            assert!(!panel.is_fullscreen());
        }
        panel.end_resize();
        panel.close();
        panel.reopen();
        assert_eq!(
            panel.width(),
            620.,
            "本轮已拉开,之后按钮重开不能回退到最小宽度"
        );
    }

    #[test]
    fn a_collapsed_drag_survives_content_width_changes_without_reanchoring() {
        let mut panel = panel_at_width(900., 1600.);
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        assert_eq!(panel.drag_to(2000.), ResizeAction::Collapse);
        assert!(panel.set_content_width(1000.));
        assert_eq!(panel.drag_to(1500.), ResizeAction::Expand);
        assert_eq!(panel.width(), 400.);
        assert!(!panel.is_fullscreen());
    }

    #[test]
    fn a_slow_drag_only_collapses_at_the_existing_threshold() {
        let mut panel = panel_at_width(400., 1600.);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        assert_eq!(panel.drag_to(1040.), ResizeAction::Resize);
        assert_eq!(panel.width(), MIN_WIDTH);
        assert_eq!(panel.drag_to(1100.), ResizeAction::None);
        assert_eq!(panel.drag_to(1299.), ResizeAction::None);
        assert_eq!(panel.drag_to(1300.), ResizeAction::Collapse);
        panel.reopen();
        assert_eq!(panel.width(), MIN_WIDTH);
    }

    #[test]
    fn a_previous_drag_collapse_does_not_reset_later_icon_reopens() {
        let mut panel = panel_at_width(400., 1600.);
        assert_eq!(panel.drag_to(1300.), ResizeAction::Collapse);
        panel.reopen();
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        let _ = panel.drag_to(1000. + MIN_WIDTH - 420.);
        assert_eq!(panel.width(), 420.);
        panel.close();
        panel.reopen();
        assert_eq!(panel.width(), 420.);
    }

    #[test]
    fn icon_close_and_reopen_both_ignore_late_drag_events() {
        let mut panel = panel_at_width(420., 1600.);
        panel.close();
        for x in [0., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 420.);
        }
        panel.reopen();
        for x in [0., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 420.);
        }
    }

    #[test]
    fn a_collapsed_panel_ignores_late_events_even_after_reopening() {
        let mut panel = panel_at_width(600., 1600.);
        assert_eq!(panel.drag_to(1400.), ResizeAction::Collapse);
        panel.reopen();
        for x in [0., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), MIN_WIDTH);
        }
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        assert_eq!(panel.drag_to(900.), ResizeAction::Resize);
        assert_eq!(panel.width(), MIN_WIDTH + 100.);
    }

    #[test]
    fn the_normal_limit_tracks_main_content_and_caps_at_900() {
        for (content_width, expected) in [
            (400., 360.),
            (500., 360.),
            (800., 480.),
            (1000., 600.),
            (1200., 720.),
            (1500., 900.),
            (1600., 900.),
            (3840., 900.),
        ] {
            assert_eq!(normal_max_width(content_width), expected);
        }
    }


    #[test]
    fn fullscreen_is_not_reachable_by_drag_at_any_point_of_it() {
        let mut panel = panel_at_width(720., 1600.);
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        // 一次按住不松的拖拽里,无论拖多远、往返多少次,都不进全屏。
        for _ in 0..2 {
            assert_eq!(panel.drag_to(0.), ResizeAction::Resize);
            assert_eq!(panel.width(), 900.);
            assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
            assert_eq!(panel.width(), 710.);
            assert!(!panel.is_fullscreen());
        }
        // 按钮进入后,同一轮未松手的拖拽事件全部无效。
        assert!(panel.enter_fullscreen());
        for x in [0., 500., 1000., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 1600.);
            assert!(panel.is_fullscreen());
        }
    }

    #[test]
    fn ending_a_drag_preserves_its_width_for_the_next_one() {
        let mut panel = panel_at_width(900., 1600.);
        panel.begin_resize();
        assert_eq!(panel.drag_to(1000.), ResizeAction::None);
        assert_eq!(panel.drag_to(1100.), ResizeAction::Resize);
        assert_eq!(panel.width(), 800.);

        panel.end_resize();
        panel.end_resize();
        for x in [0., 740., 1100., 2000.] {
            assert_eq!(panel.drag_to(x), ResizeAction::None);
            assert_eq!(panel.width(), 800.);
            assert!(!panel.is_fullscreen());
        }

        panel.begin_resize();
        assert_eq!(panel.drag_to(500.), ResizeAction::None);
        assert_eq!(panel.drag_to(510.), ResizeAction::Resize);
        assert_eq!(panel.width(), 790.);
    }

    #[test]
    fn button_fullscreen_between_two_drags_keeps_the_saved_width() {
        let mut panel = panel_at_width(900., 1600.);
        assert!(panel.enter_fullscreen());
        panel.exit_fullscreen();
        assert_eq!(panel.width(), 900.);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        assert_eq!(panel.drag_to(1010.), ResizeAction::Resize);
        assert_eq!(panel.width(), 890.);
    }


    #[test]
    fn icon_reopen_remembers_fullscreen_without_losing_normal_width() {
        let mut panel = panel_at_width(900., 1600.);
        assert!(panel.enter_fullscreen());
        panel.close();
        panel.reopen();
        assert!(panel.is_fullscreen());
        assert_eq!(panel.width(), 1600.);
        panel.exit_fullscreen();
        assert_eq!(panel.width(), 900.);
    }
    #[test]
    fn shrinking_main_content_clamps_but_never_enters_fullscreen() {
        let mut panel = panel_at_width(900., 1600.);
        assert!(panel.set_content_width(800.));
        assert_eq!(panel.width(), 480.);
        assert!(!panel.is_fullscreen());
        assert_eq!(panel.drag_to(0.), ResizeAction::None);
        panel.close();
        panel.reopen();
        assert_eq!(panel.width(), 480.);
        assert!(!panel.set_content_width(800.));
        assert!(!panel.set_content_width(0.));
        assert_eq!(panel.width(), 480.);
    }

    #[test]
    fn fullscreen_tracks_content_resizes_and_restores_to_a_fitting_width() {
        let mut panel = panel_at_width(900., 1600.);
        assert!(panel.enter_fullscreen());
        panel.set_content_width(1000.);
        assert_eq!(panel.width(), 1000.);
        assert!(panel.is_fullscreen());
        panel.exit_fullscreen();
        assert_eq!(panel.width(), 600.);
    }

    #[test]
    fn a_width_below_minimum_never_overflows_the_available_space() {
        let mut panel = panel_at_width(MIN_WIDTH, 800.);
        for content_width in [359., 320., 250.] {
            panel.set_content_width(content_width);
            assert_eq!(panel.width(), content_width);
        }
        panel.set_content_width(800.);
        assert_eq!(panel.width(), MIN_WIDTH);
    }
}
