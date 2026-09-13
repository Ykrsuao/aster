//! 面板左右边缘拖拽调宽的决策规则。
//!
//! 与 `edge_gesture.rs` 同一个抽法:规则本身不碰 `Context`/`Entity`/`Window`,
//! 输入鼠标的窗口绝对 x,输出新宽度。抽出来是为了能单测——原先 35 行闭包直接
//! 内联在 `SidebarPanel::render` 里,三条想清楚了但没记下来的决定一条都验不了:
//! 首个事件只记锚、clamp 作用在绝对宽度上(不棘轮)、锚点在拖拽**开始**时清。

/// 左右面板共用的拖拽宽度上下限。
pub const MIN_W: f32 = 200.;
pub const MAX_W: f32 = 480.;
/// 小于正常最小宽度的收起阈值,给调整窄面板留出缓冲区。
const COLLAPSE_W: f32 = MIN_W / 2.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum ResizeAction {
    None,
    Resize,
    Collapse,
}

/// 被拖动的边缘。右侧面板拖左缘,左侧面板拖右缘。
#[derive(Clone, Copy)]
pub enum ResizeEdge {
    Left,
    Right,
}

/// 锚点阶段。
///
/// 刻意不用 `Option<(f32, f32)>`:那个 `None` 读起来像「没有锚点」,实际含义是
/// 「下一个 move 事件拿来记锚」——两回事。按字面理解容易写成「没锚点就现在算
/// 宽度」,那样首个事件会拿一个还没定义的起点去算位移。
enum Anchor {
    /// 本轮拖拽已开始,还没收到第一个 move 事件:下一个 move 记锚,不改宽度。
    Arming,
    /// 已记锚:鼠标当时的窗口绝对 x,与那一刻的宽度。
    Set { x: f32, width: f32 },
    /// 本轮已请求收起,剩余移动事件忽略,下一轮 begin 才重新记锚。
    Collapsed,
}

/// 面板宽度 + 本轮拖拽的锚点。宽度归它管,调用方通过 [`ResizeDrag::width`] 读。
pub struct ResizeDrag {
    width: f32,
    anchor: Anchor,
    edge: ResizeEdge,
}

impl ResizeDrag {
    /// 初始宽度会被夹进 `[MIN_W, MAX_W]`——省得初值与上下限各改一处后静默越界。
    pub fn new(width: f32, edge: ResizeEdge) -> Self {
        Self {
            width: width.clamp(MIN_W, MAX_W),
            anchor: Anchor::Arming,
            edge,
        }
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    /// 新一轮拖拽开始:丢掉上一轮的锚点。
    ///
    /// **每轮拖拽开始时必须调用。** 不调的后果是本轮沿用上一轮的锚点,宽度会跳一下。
    /// 刻意不在拖拽**结束**时清锚:gpui 这边没有可靠的结束事件,清锚只能挂在开始上。
    /// 因此两轮拖拽之间锚点是陈旧的,靠的就是下一轮开头这一下。
    pub fn begin(&mut self) {
        self.anchor = Anchor::Arming;
    }

    /// 鼠标移到窗口绝对 x 处。返回无动作、宽度更新或收起请求;
    /// 调用方把收起请求交给原有显隐生命周期,不把保存的宽度设成零。
    ///
    /// 本轮首个事件只记锚、不改宽度:`on_drag` 给的 offset 是相对拖拽柄原点的坐标,
    /// 与这里的窗口绝对坐标不同源、不能相减,所以锚点只能由第一个 move 事件用绝对
    /// 坐标自己记。代价是这个事件被消耗掉——按下到首个 move 之间累积的光标到边缘的
    /// 偏移会被烙进本轮且不再校正。手上感觉不出来,但别指望它精确到像素。
    pub fn move_to(&mut self, x: f32) -> ResizeAction {
        match self.anchor {
            Anchor::Collapsed => ResizeAction::None,
            Anchor::Arming => {
                self.anchor = Anchor::Set {
                    x,
                    width: self.width,
                };
                ResizeAction::None
            }
            // clamp 作用在**绝对**宽度上(ow 是本轮固定的锚点宽度),所以拖过上限再
            // 拖回来不会棘轮。朴素的增量写法(每帧 width += dx 后 clamp)会在越界处
            // 把多出来的位移丢掉,往回拖时立刻就跟手——手感是边界附近粘一下。
            Anchor::Set { x: ox, width: ow } => {
                let delta = match self.edge {
                    ResizeEdge::Left => ox - x,
                    ResizeEdge::Right => x - ox,
                };
                let projected = ow + delta;
                if projected <= COLLAPSE_W {
                    self.anchor = Anchor::Collapsed;
                    // 保留当前可见宽度:动画从这里收起,重开也仍有正常宽度。
                    return ResizeAction::Collapse;
                }
                let next = projected.clamp(MIN_W, MAX_W);
                if next == self.width {
                    return ResizeAction::None;
                }
                self.width = next;
                ResizeAction::Resize
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 起手:开一轮拖拽并在 x 处记锚,返回已就绪的 drag。
    fn armed_at(width: f32, x: f32) -> ResizeDrag {
        armed_at_edge(width, x, ResizeEdge::Right)
    }

    fn armed_at_edge(width: f32, x: f32, edge: ResizeEdge) -> ResizeDrag {
        let mut d = ResizeDrag::new(width, edge);
        d.begin();
        assert_eq!(d.move_to(x), ResizeAction::None, "首个事件只记锚");
        assert_eq!(d.width(), width, "首个事件不该改宽度");
        d
    }

    #[test]
    fn the_first_event_only_anchors() {
        for edge in [ResizeEdge::Left, ResizeEdge::Right] {
            let mut d = ResizeDrag::new(280., edge);
            d.begin();
            // 锚点未定时不能拿任何起点去算位移——哪怕鼠标在很远的地方
            assert_eq!(d.move_to(1000.), ResizeAction::None);
            assert_eq!(d.width(), 280.);
        }
    }

    #[test]
    fn width_follows_the_net_horizontal_travel() {
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(1100.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);
        // 继续往右:仍以锚点为基准,不是以上一帧为基准
        assert_eq!(d.move_to(1150.), ResizeAction::Resize);
        assert_eq!(d.width(), 430.);
        // 往回:同样以锚点为基准
        assert_eq!(d.move_to(1020.), ResizeAction::Resize);
        assert_eq!(d.width(), 300.);
    }

    #[test]
    fn dragging_past_the_max_and_back_does_not_ratchet() {
        let mut d = armed_at(280., 1000.);
        // 冲到上限之外:夹住
        assert_eq!(d.move_to(1300.), ResizeAction::Resize); // 280+300=580 → 480
        assert_eq!(d.width(), MAX_W);
        // 往回 200:若按增量累加会丢掉越界那 100,这里应当立刻回到 280+100
        assert_eq!(d.move_to(1100.), ResizeAction::Resize);
        assert_eq!(d.width(), 380., "越界的位移不该被丢掉(棘轮)");
    }

    #[test]
    fn dragging_past_the_min_and_back_does_not_ratchet() {
        let mut d = armed_at(280., 1000.);
        // 投影宽度 120:低于最小宽度,但尚未触发收起。
        assert_eq!(d.move_to(840.), ResizeAction::Resize);
        assert_eq!(d.width(), MIN_W);
        assert_eq!(d.move_to(950.), ResizeAction::Resize);
        assert_eq!(d.width(), 230., "越界的位移不该被丢掉(棘轮)");
    }

    #[test]
    fn staying_pinned_at_a_limit_reports_no_change() {
        // 已经贴住上限后继续往外拖:宽度没变就不该让调用方每帧重绘
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(1300.), ResizeAction::Resize);
        assert_eq!(d.width(), MAX_W);
        assert_eq!(d.move_to(1400.), ResizeAction::None);
        assert_eq!(d.move_to(2000.), ResizeAction::None);
        assert_eq!(d.width(), MAX_W);
    }

    #[test]
    fn a_new_session_re_anchors_instead_of_jumping() {
        // 第一轮拖到 380
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(1100.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);

        // 第二轮从一个完全不同的位置起手:begin 清锚,首个事件重新记锚,宽度不跳。
        // 不调 begin 的话这一下会算成 280+(500-1000),误触收起。
        d.begin();
        assert_eq!(d.move_to(500.), ResizeAction::None);
        assert_eq!(d.width(), 380., "新一轮开头不该跳宽度");
        assert_eq!(d.move_to(520.), ResizeAction::Resize);
        assert_eq!(d.width(), 400., "第二轮应以第一轮的结果为起始宽度");
    }

    #[test]
    fn the_left_edge_grows_left_and_shrinks_right() {
        let mut d = armed_at_edge(280., 1320., ResizeEdge::Left);
        assert_eq!(d.move_to(1220.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);
        assert_eq!(d.move_to(1170.), ResizeAction::Resize);
        assert_eq!(d.width(), 430.);
        assert_eq!(d.move_to(1300.), ResizeAction::Resize);
        assert_eq!(d.width(), 300.);
    }

    #[test]
    fn the_left_edge_preserves_travel_past_both_limits() {
        let mut d = armed_at_edge(280., 1320., ResizeEdge::Left);
        assert_eq!(d.move_to(1020.), ResizeAction::Resize);
        assert_eq!(d.width(), MAX_W);
        assert_eq!(d.move_to(920.), ResizeAction::None);
        assert_eq!(d.move_to(1220.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);
        assert_eq!(d.move_to(1480.), ResizeAction::Resize);
        assert_eq!(d.width(), MIN_W);
        assert_eq!(d.move_to(1490.), ResizeAction::None);
        assert_eq!(d.move_to(1370.), ResizeAction::Resize);
        assert_eq!(d.width(), 230.);
    }

    #[test]
    fn the_left_edge_reanchors_each_drag_at_the_saved_width() {
        let mut d = armed_at_edge(280., 1320., ResizeEdge::Left);
        assert_eq!(d.move_to(1220.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);
        d.begin();
        assert_eq!(d.move_to(900.), ResizeAction::None);
        assert_eq!(d.width(), 380.);
        assert_eq!(d.move_to(880.), ResizeAction::Resize);
        assert_eq!(d.width(), 400.);
    }

    #[test]
    fn opposite_edges_keep_independent_widths() {
        let mut left_panel = armed_at_edge(280., 280., ResizeEdge::Right);
        let mut right_panel = armed_at_edge(280., 1320., ResizeEdge::Left);
        assert_eq!(right_panel.move_to(1220.), ResizeAction::Resize);
        assert_eq!(right_panel.width(), 380.);
        assert_eq!(left_panel.width(), 280.);
        assert_eq!(left_panel.move_to(250.), ResizeAction::Resize);
        assert_eq!(left_panel.width(), 250.);
        assert_eq!(right_panel.width(), 380.);
    }

    #[test]
    fn both_edges_collapse_at_the_threshold_but_not_before_it() {
        for (edge, before, at) in [
            (ResizeEdge::Right, 821., 820.),
            (ResizeEdge::Left, 1179., 1180.),
        ] {
            let mut d = armed_at_edge(280., 1000., edge);
            assert_eq!(d.move_to(before), ResizeAction::Resize);
            assert_eq!(d.width(), MIN_W);
            assert_eq!(d.move_to(at), ResizeAction::Collapse);
            assert_eq!(d.width(), MIN_W, "收起保留最后一个正常宽度");
        }
    }

    #[test]
    fn a_panel_already_at_minimum_width_can_still_collapse() {
        for (edge, before, at) in [
            (ResizeEdge::Right, 901., 900.),
            (ResizeEdge::Left, 1099., 1100.),
        ] {
            let mut d = armed_at_edge(MIN_W, 1000., edge);
            assert_eq!(d.move_to(before), ResizeAction::None);
            assert_eq!(d.move_to(at), ResizeAction::Collapse);
            assert_eq!(d.width(), MIN_W);
        }
    }

    #[test]
    fn collapsing_consumes_the_rest_of_the_drag() {
        for (edge, collapse_x) in [(ResizeEdge::Right, 600.), (ResizeEdge::Left, 1400.)] {
            let mut d = armed_at_edge(280., 1000., edge);
            assert_eq!(d.move_to(collapse_x), ResizeAction::Collapse);
            for x in [collapse_x, 0., 1000., 2000.] {
                assert_eq!(d.move_to(x), ResizeAction::None);
                assert_eq!(d.width(), 280., "收起后的残余事件不能覆盖展开宽度");
            }
        }
    }

    #[test]
    fn a_new_drag_after_collapsing_uses_the_saved_width() {
        for (edge, narrow_x, collapse_x, grow_x) in [
            (ResizeEdge::Right, 980., 600., 540.),
            (ResizeEdge::Left, 1020., 1400., 460.),
        ] {
            let mut d = armed_at_edge(280., 1000., edge);
            assert_eq!(d.move_to(narrow_x), ResizeAction::Resize);
            assert_eq!(d.width(), 260.);
            assert_eq!(d.move_to(collapse_x), ResizeAction::Collapse);
            assert_eq!(d.width(), 260.);
            d.begin();
            assert_eq!(d.move_to(500.), ResizeAction::None);
            assert_eq!(d.width(), 260.);
            assert_eq!(d.move_to(grow_x), ResizeAction::Resize);
            assert_eq!(d.width(), 300.);
        }
    }

    #[test]
    fn collapsing_one_panel_does_not_consume_the_other_panels_drag() {
        let mut left = armed_at_edge(280., 280., ResizeEdge::Right);
        let mut right = armed_at_edge(280., 1320., ResizeEdge::Left);
        assert_eq!(left.move_to(80.), ResizeAction::Collapse);
        assert_eq!(right.move_to(1220.), ResizeAction::Resize);
        assert_eq!(right.width(), 380.);
        assert_eq!(left.width(), 280.);
    }

    #[test]
    fn the_initial_width_is_clamped() {
        for edge in [ResizeEdge::Left, ResizeEdge::Right] {
            assert_eq!(ResizeDrag::new(1000., edge).width(), MAX_W);
            assert_eq!(ResizeDrag::new(10., edge).width(), MIN_W);
            assert_eq!(ResizeDrag::new(280., edge).width(), 280.);
        }
    }

    #[test]
    fn the_limits_leave_room_to_drag() {
        // 上下限反了或挨在一起,拖拽就成了摆设;初始宽度也该落在区间内
        // 三条都只依赖常量,用 const 块在编译期验——改了常量、契约被破坏时
        // 编译直接红,比跑测试才发现更早。
        const { assert!(MIN_W < MAX_W, "宽度上下限反了") };
        const { assert!(MAX_W - MIN_W >= 100., "可拖区间太窄,拖拽手柄形同虚设") };
        const {
            assert!(
                COLLAPSE_W > 0. && COLLAPSE_W < MIN_W,
                "收起阈值需留出缓冲区"
            )
        };
    }
}
