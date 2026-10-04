use crate::resize_drag::{ResizeAction, ResizeDrag, ResizeEdge};

/// 右侧面板的默认宽度,也是它的拖拽下限。快捷入口列在普通模式下的宽度上限
/// (`right_panel.rs::NORMAL_ENTRY_COLUMN_W`)必须不小于它的内宽,默认态列才不会被截。
pub(super) const MIN_WIDTH: f32 = 360.;
/// 普通模式的拖拽上限。入口列的宽度上限**不再**从它派生(2026-09-23 前是它的内宽,
/// 让列在普通模式里永远跟着面板铺开;用户报空档随拉伸一直涨,改成独立封顶)。
pub(super) const MAX_WIDTH: f32 = 900.;
const MAX_CONTENT_FRACTION: f32 = 0.6;

pub(super) struct PanelLayout {
    resize: ResizeDrag,
    content_width: f32,
    primary_min_width: f32,
    fullscreen: bool,
    reopen_at_minimum: bool,
}

impl PanelLayout {
    pub(super) fn new() -> Self {
        Self {
            resize: ResizeDrag::with_bounds(MIN_WIDTH, ResizeEdge::Left, MIN_WIDTH..=MAX_WIDTH),
            content_width: 0.,
            primary_min_width: 0.,
            fullscreen: false,
            reopen_at_minimum: false,
        }
    }

    pub(super) fn set_content_width(&mut self, width: f32, primary_min_width: f32) -> bool {
        if width <= 0.
            || (width == self.content_width && primary_min_width == self.primary_min_width)
        {
            return false;
        }
        self.content_width = width;
        self.primary_min_width = primary_min_width;
        let max_width = normal_max_width(width, primary_min_width);
        if self.fullscreen || self.reopen_at_minimum {
            self.resize.set_max_width_preserving_drag(max_width);
        } else {
            self.resize.set_max_width_stopping_a_clamped_drag(max_width);
        }
        true
    }

    pub(super) fn width(&self) -> f32 {
        self.width_in(self.fullscreen)
    }

    /// **某一模式**下的宽度。与「当前是什么模式」无关,所以进出全屏时可以先把要去的那个
    /// 模式的宽度算出来、再翻标志、再交给 `reveal::retarget_extent`——**顺序怎么写都不影响
    /// 结果**(见该函数的文档:端点回读曾让写反顺序变成静默不动的动画)。目标宽度与
    /// `RevealSpec::extent`(渲染那一侧读的)同源于这里一处,不会漂。
    pub(super) fn width_in(&self, fullscreen: bool) -> f32 {
        if fullscreen {
            self.content_width
        } else {
            self.normal_width()
        }
    }

    /// 普通模式的宽度:用户拖出来的值,受主内容宽度与上限约束。
    ///
    /// 全屏时 [`Self::width`] 返回的是整块主内容的宽度,**不是**这一档——行内让位要的是
    /// 这一档(见 [`Self::reserved_width`])。
    fn normal_width(&self) -> f32 {
        self.resize.width().min(self.content_width)
    }

    pub(super) fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    /// 行内给面板**让位**的宽度:面板此刻真的占着行的那部分。
    ///
    /// 取 `min(现在画面多宽, 普通宽度)`,**不是目标宽度**,也不是实时端点:
    /// - 用**现在画面多宽**,卡片才是被面板**推着**走的,开合与拖拽都不跳;
    /// - 用目标宽度会让卡片在开合、进出全屏的**那一帧**瞬间跳位——2026-09-18 用户报的
    ///   「进全屏让输入卡向右移动」就是这个:全屏的目标宽度是 0,卡片当场跳到全屏位置,
    ///   而那一帧面板还没盖到它;
    /// - 全屏时画面宽度会涨到整块主内容(上千像素),那部分**盖在内容上、不占行**,
    ///   所以用普通宽度封顶;退出全屏时让位因此一直是普通宽度,卡片全程不动、就地被揭开。
    pub(super) fn reserved_width(&self, current_size: f32) -> f32 {
        current_size.min(self.normal_width())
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

/// 普通模式的宽度上限:主内容宽度的 `MAX_CONTENT_FRACTION`,并为本页主要内容留出下限。
/// 右面板自身不小于 MIN_WIDTH;连两者下限也放不下时,根布局负责收起左面板。
///
/// **`pub(crate)` 是刻意的**:集成测试要量「拖到多宽就钉死」,原先够不着这条规则,只好把
/// 算式在 `app/tests.rs` 里抄了四遍(`(w*0.6).floor().clamp(360,900)`)——那条式子漂了的话
/// 报错指向算术而指不出决定。测试穿过的 seam 与生产走的是同一个。
pub(crate) fn normal_max_width(content_width: f32, primary_min_width: f32) -> f32 {
    (content_width * MAX_CONTENT_FRACTION)
        .floor()
        .clamp(MIN_WIDTH, MAX_WIDTH)
        // 普通分栏不能吃掉输入区;不足两个最小宽度时由根布局收起左面板。
        .min((content_width - primary_min_width).max(MIN_WIDTH))
}

#[cfg(test)]
mod tests {
    use super::{normal_max_width, PanelLayout, MIN_WIDTH};
    use crate::resize_drag::ResizeAction;

    fn panel_at_width(width: f32, content_width: f32) -> PanelLayout {
        let mut panel = PanelLayout::new();
        panel.set_content_width(content_width, 0.);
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
        panel.set_content_width(1600., 0.);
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
        assert!(panel.set_content_width(1000., 0.));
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

    /// **让位宽度跟着「现在画面多宽」走,并用普通宽度封顶**——这条同时守住三件事,
    /// 各自都是一次真机反馈换来的:
    /// - 开合与拖拽:让位 = 当前宽度,卡片被推着走(不跳);
    /// - **进全屏**:从 360 一路涨到满屏,但让位封顶在 360,卡片**原地不动**、由面板盖上去
    ///   (取目标宽度会让卡片当场跳到全屏位置——用户报的「进全屏输入卡向右移动」);
    /// - **退出全屏**:画面宽度从满屏往回收,让位从头到尾都是 360,卡片就地被揭开。
    #[test]
    fn the_reserved_row_width_follows_the_current_size_and_caps_at_normal() {
        let mut panel = panel_at_width(720., 1600.);
        assert_eq!(panel.reserved_width(720.), 720., "普通模式:让位 = 画面宽度");
        assert_eq!(panel.reserved_width(360.), 360., "并随拖拽/开合的宽度走");

        assert!(panel.enter_fullscreen());
        // 进全屏途中:画面宽度从普通宽度一路涨到满屏。
        assert_eq!(panel.reserved_width(720.), 720.);
        assert_eq!(
            panel.reserved_width(900.),
            720.,
            "超过普通宽度的那部分盖在内容上,不占行——否则卡片会被推向左边"
        );
        assert_eq!(
            panel.reserved_width(1600.),
            720.,
            "满屏也一样:让位永远不超过普通宽度,卡片原地不动"
        );

        assert!(panel.exit_fullscreen());
        assert_eq!(
            panel.reserved_width(1600.),
            720.,
            "退出全屏的第一帧画面宽度还是满屏,让位仍封顶在普通宽度——\
             卡片就地被揭开,既不外戳也不右移"
        );
        assert_eq!(panel.reserved_width(720.), 720.);
    }

    /// **目标宽度只取决于「要进哪个模式」,与当前模式无关。**
    ///
    /// 这条是端点重定能随便排序的前提:调用方先算后翻还是先翻后算都必须拿到同一个数,
    /// 否则就回到了「读早了拿到旧宽度 → 动画静默不动」那个洞(见 `reveal::retarget_extent`).
    #[test]
    fn the_target_width_does_not_depend_on_the_current_mode() {
        let mut panel = panel_at_width(720., 1600.);
        assert_eq!(panel.width_in(true), 1600., "全屏那一档是整块主内容");
        assert_eq!(panel.width_in(false), 720., "普通那一档是用户拖出的宽度");

        assert!(panel.enter_fullscreen());
        assert_eq!(panel.width_in(true), 1600.);
        assert_eq!(
            panel.width_in(false),
            720.,
            "翻过标志之后同一个查询必须给同一个答案"
        );
        assert_eq!(panel.width(), 1600., "当前宽度照旧按当前模式取");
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
            assert_eq!(normal_max_width(content_width, 0.), expected);
        }
    }

    #[test]
    fn the_input_reservation_limits_drag_and_updates_without_a_content_resize() {
        use crate::ai_input::INPUT_MIN_WIDTH;
        let mut panel = panel_at_width(480., 800.);
        assert!(panel.set_content_width(800., INPUT_MIN_WIDTH));
        assert_eq!(panel.width(), 800. - INPUT_MIN_WIDTH);
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        let _ = panel.drag_to(0.);
        assert_eq!(panel.width(), 800. - INPUT_MIN_WIDTH);
        assert!(panel.set_content_width(800., 0.));
        panel.begin_resize();
        let _ = panel.drag_to(1000.);
        let _ = panel.drag_to(0.);
        assert_eq!(panel.width(), 480.);
        assert_eq!(normal_max_width(1600., INPUT_MIN_WIDTH), 900.);
        assert_eq!(normal_max_width(500., INPUT_MIN_WIDTH), MIN_WIDTH);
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
        assert!(panel.set_content_width(800., 0.));
        assert_eq!(panel.width(), 480.);
        assert!(!panel.is_fullscreen());
        assert_eq!(panel.drag_to(0.), ResizeAction::None);
        panel.close();
        panel.reopen();
        assert_eq!(panel.width(), 480.);
        assert!(!panel.set_content_width(800., 0.));
        assert!(!panel.set_content_width(0., 0.));
        assert_eq!(panel.width(), 480.);
    }

    #[test]
    fn fullscreen_tracks_content_resizes_and_restores_to_a_fitting_width() {
        let mut panel = panel_at_width(900., 1600.);
        assert!(panel.enter_fullscreen());
        panel.set_content_width(1000., 0.);
        assert_eq!(panel.width(), 1000.);
        assert!(panel.is_fullscreen());
        panel.exit_fullscreen();
        assert_eq!(panel.width(), 600.);
    }

    #[test]
    fn a_width_below_minimum_never_overflows_the_available_space() {
        let mut panel = panel_at_width(MIN_WIDTH, 800.);
        for content_width in [359., 320., 250.] {
            panel.set_content_width(content_width, 0.);
            assert_eq!(panel.width(), content_width);
        }
        panel.set_content_width(800., 0.);
        assert_eq!(panel.width(), MIN_WIDTH);
    }
}
