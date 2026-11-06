//! 会话面板右缘拖拽调宽的决策规则。
//!
//! 与 `edge_gesture.rs` 同一个抽法:规则本身不碰 `Context`/`Entity`/`Window`,
//! 输入鼠标的窗口绝对 x,输出新宽度。抽出来是为了能单测——原先 35 行闭包直接
//! 内联在 `SidebarPanel::render` 里,三条想清楚了但没记下来的决定一条都验不了:
//! 首个事件只记锚、clamp 作用在绝对宽度上(不棘轮)、锚点在拖拽**开始**时清。
//!
//! **接线不在本文件**:一轮拖拽的柄、三条鼠标监听与松手兜底在
//! [`crate::drag_session`]。本文件只回答「鼠标移到 x 处该做哪件事」——所以它才能
//! 保持一行 gpui 都不碰。

/// 会话面板的拖拽范围。
/// 2026-10-28 用户要下限「再小一点」、上限「也小一些」:240–480 → 200–440,各收 40;
/// 同日上限「再小」,440 → 400;下限「再大一点点就一点点」,200 → 210;随后用户直接
/// 报上限 420。
/// 下限取 202(用户直接报的数):210 偏宽、200 又太窄。它是偶数,默认窗下主内容也是
/// 偶数宽,输入卡居中不落半像素(见 `ai_input::CARD_MAX_W`)。
pub const MIN_W: f32 = 202.;
pub const MAX_W: f32 = 420.;
/// 保留原来的收起触发位置,不随显示下限一起变化。
const COLLAPSE_W: f32 = 100.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub enum ResizeAction {
    None,
    Resize,
    Collapse,
    Expand,
}

/// 锚点阶段。
///
/// 刻意不用 `Option<(f32, f32)>`:那个 `None` 读起来像「没有锚点」,实际含义是
/// 「下一个 move 事件拿来记锚」——两回事。按字面理解容易写成「没锚点就现在算
/// 宽度」,那样首个事件会拿一个还没定义的起点去算位移。
enum Anchor {
    /// 本轮拖拽已开始(柄上按下了左键),还没收到第一个 move 事件:下一个 move 记锚,不改宽度。
    Arming,
    /// 已记锚:鼠标当时的窗口绝对 x,与那一刻的宽度。
    Set { x: f32, width: f32 },
    /// 拖到收起后仍保留原锚点,未松手时可反向拉开。
    Collapsed { x: f32, width: f32 },
    /// 不在任何一轮里(构造时,或本轮已结束):移动事件一概忽略,下一轮 begin 才重新记锚。
    Stopped,
}

/// 面板宽度 + 本轮拖拽的锚点。宽度归它管,调用方通过 [`ResizeDrag::width`] 读。
pub struct ResizeDrag {
    width: f32,
    anchor: Anchor,
}

impl ResizeDrag {
    /// 初始宽度会被夹进 `[MIN_W, MAX_W]`——省得初值与上下限各改一处后静默越界。
    pub fn new(width: f32) -> Self {
        Self {
            width: width.clamp(MIN_W, MAX_W),
            anchor: Anchor::Stopped,
        }
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    /// 本轮拖拽是否进行中:从 [`Self::begin`](柄上按下左键)到 [`Self::stop`](松手),
    /// 含按下未动、拖到收起后未松手的那两段。
    ///
    /// 按下未动也算(2026-10-28 用户:「按住左键就该是深色」)。gpui 要移动超过 2px
    /// (`DRAG_THRESHOLD`)才开始拖拽,按住不动可以一直停在那一步,所以一轮从按下算起
    /// (`drag_session::resize_handle` 在按下时调 `begin`),`Arming` 也算进行中;构造时
    /// 因此是 `Stopped`,否则面板一启动就显示成按住。
    pub fn is_dragging(&self) -> bool {
        !matches!(self.anchor, Anchor::Stopped)
    }

    pub fn stop(&mut self) {
        self.anchor = Anchor::Stopped;
    }

    /// 未裁切的投影宽度:锚点宽度加本轮净位移。
    fn projected_width(&self, x: f32) -> Option<f32> {
        let (ox, width) = match self.anchor {
            Anchor::Set { x, width } | Anchor::Collapsed { x, width } => (x, width),
            Anchor::Arming | Anchor::Stopped => return None,
        };
        Some(width + x - ox)
    }

    /// 新一轮拖拽开始(柄上按下左键时):丢掉上一轮的锚点。
    ///
    /// **每轮拖拽开始时必须调用。** 不调的后果是本轮沿用上一轮的锚点,宽度会跳一下。
    /// 不能只依赖结束事件:视图卸载或丢失鼠标捕获时可能收不到松手。
    /// 调用方也可在松手时 `stop`,这里仍保证新一轮不会继承旧锚点。
    pub fn begin(&mut self) {
        self.anchor = Anchor::Arming;
    }

    /// 鼠标移到窗口绝对 x 处。返回无动作、宽度更新或收起/拉开请求;
    /// 调用方把开合请求交给原有显隐生命周期,不把保存的宽度设成零。
    ///
    /// 本轮首个事件只记锚、不改宽度:`on_drag` 给的 offset 是相对拖拽柄原点的坐标,
    /// 与这里的窗口绝对坐标不同源、不能相减,所以锚点只能由第一个 move 事件用绝对
    /// 坐标自己记。代价是这个事件被消耗掉——按下到首个 move 之间累积的光标到边缘的
    /// 偏移会被烙进本轮且不再校正。手上感觉不出来,但别指望它精确到像素。
    pub fn move_to(&mut self, x: f32) -> ResizeAction {
        match self.anchor {
            Anchor::Stopped => ResizeAction::None,
            Anchor::Arming => {
                self.anchor = Anchor::Set {
                    x,
                    width: self.width,
                };
                ResizeAction::None
            }
            // clamp 作用在**绝对**宽度上(锚点宽度在本轮固定),所以拖过上限再
            // 拖回来不会棘轮。朴素的增量写法(每帧 width += dx 后 clamp)会在越界处
            // 把多出来的位移丢掉,往回拖时立刻就跟手——手感是边界附近粘一下。
            Anchor::Set { x: ox, width } | Anchor::Collapsed { x: ox, width } => {
                let collapsed = matches!(self.anchor, Anchor::Collapsed { .. });
                let projected = self.projected_width(x).expect("本轮已记锚");
                if projected <= COLLAPSE_W {
                    if collapsed {
                        return ResizeAction::None;
                    }
                    self.anchor = Anchor::Collapsed { x: ox, width };
                    // 保留当前可见宽度:动画从这里收起,重开也仍有正常宽度。
                    return ResizeAction::Collapse;
                }
                let next = projected.clamp(MIN_W, MAX_W);
                if collapsed {
                    self.anchor = Anchor::Set { x: ox, width };
                    self.width = next;
                    return ResizeAction::Expand;
                }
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
        let mut d = ResizeDrag::new(width);
        d.begin();
        assert_eq!(d.move_to(x), ResizeAction::None, "首个事件只记锚");
        assert_eq!(d.width(), width, "首个事件不该改宽度");
        d
    }

    /// 一轮从按下(`begin`)算到松手(`stop`),按下未动也算进行中;构造时不在任何一轮里,
    /// 移动一概不记锚。`move_to` 只推进锚点阶段、从不改变拖动态——`drag_session` 因此
    /// 只在按下与结束两处为拖动态重绘。
    #[test]
    fn a_round_runs_from_press_to_release() {
        let mut d = ResizeDrag::new(280.);
        assert!(!d.is_dragging(), "启动时不在任何一轮里");
        assert_eq!(d.move_to(1000.), ResizeAction::None);
        assert_eq!(d.projected_width(1100.), None, "没按下过,移动不该记锚");
        d.begin();
        assert!(d.is_dragging(), "按下即进入本轮,尚未移动也算");
        assert_eq!(d.move_to(1000.), ResizeAction::None);
        assert!(d.is_dragging());
        assert_eq!(d.move_to(600.), ResizeAction::Collapse);
        assert!(d.is_dragging(), "拖到收起后未松手仍在本轮");
        assert_eq!(d.move_to(1000.), ResizeAction::Expand);
        assert!(d.is_dragging());
        d.stop();
        assert!(!d.is_dragging());
        assert_eq!(d.move_to(1100.), ResizeAction::None);
        assert!(!d.is_dragging(), "松手后的移动不会重开一轮");
    }

    #[test]
    fn the_first_event_only_anchors() {
        let mut d = ResizeDrag::new(280.);
        d.begin();
        // 锚点未定时不能拿任何起点去算位移——哪怕鼠标在很远的地方
        assert_eq!(d.move_to(1000.), ResizeAction::None);
        assert_eq!(d.width(), 280.);
    }

    #[test]
    fn width_follows_the_net_horizontal_travel() {
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(1100.), ResizeAction::Resize);
        assert_eq!(d.width(), 380.);
        // 继续往右:仍以锚点为基准,不是以上一帧为基准
        assert_eq!(d.move_to(1110.), ResizeAction::Resize);
        assert_eq!(d.width(), 390.);
        // 往回:同样以锚点为基准
        assert_eq!(d.move_to(1020.), ResizeAction::Resize);
        assert_eq!(d.width(), 300.);
    }

    #[test]
    fn dragging_past_the_max_and_back_does_not_ratchet() {
        let mut d = armed_at(280., 1000.);
        // 冲到上限之外:夹住
        assert_eq!(d.move_to(1300.), ResizeAction::Resize); // 280+300=580 → MAX_W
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
        assert_eq!(d.move_to(970.), ResizeAction::Resize);
        assert_eq!(d.width(), 250., "越界的位移不该被丢掉(棘轮)");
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
    fn collapses_at_the_threshold_but_not_before_it() {
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(821.), ResizeAction::Resize);
        assert_eq!(d.width(), MIN_W);
        assert_eq!(d.move_to(820.), ResizeAction::Collapse);
        assert_eq!(d.width(), MIN_W, "收起保留最后一个正常宽度");
    }

    #[test]
    fn a_panel_already_at_minimum_width_can_still_collapse() {
        // 阈值从 MIN_W 推:投影宽度恰为 COLLAPSE_W 时收起,多 1px 不收。
        let at = 1000. - (MIN_W - COLLAPSE_W);
        let mut d = armed_at(MIN_W, 1000.);
        assert_eq!(d.move_to(at + 1.), ResizeAction::None);
        assert_eq!(d.move_to(at), ResizeAction::Collapse);
        assert_eq!(d.width(), MIN_W);
    }

    #[test]
    fn a_collapsed_drag_can_reverse_repeatedly_without_reanchoring() {
        let (collapse_x, threshold_x, reopen_x, wider_x) = (600., 820., 821., 1120.);
        let mut d = armed_at(280., 1000.);
        for _ in 0..2 {
            let visible_width = d.width();
            assert_eq!(d.move_to(collapse_x), ResizeAction::Collapse);
            for x in [collapse_x, threshold_x] {
                assert_eq!(d.move_to(x), ResizeAction::None);
                assert_eq!(d.width(), visible_width, "收起动画保留最后的可见宽度");
            }
            assert_eq!(d.move_to(reopen_x), ResizeAction::Expand);
            assert_eq!(d.width(), MIN_W);
            assert_eq!(d.move_to(wider_x), ResizeAction::Resize);
            assert_eq!(d.width(), 400., "反向拉开后仍沿用这一轮最初的锚点");
        }
    }

    #[test]
    fn ending_a_collapsed_drag_ignores_remaining_moves() {
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(600.), ResizeAction::Collapse);
        d.stop();
        for x in [600., 0., 1000., 2000.] {
            assert_eq!(d.move_to(x), ResizeAction::None);
            assert_eq!(d.width(), 280., "收起后的残余事件不能覆盖展开宽度");
        }
    }

    #[test]
    fn a_new_drag_after_collapsing_uses_the_saved_width() {
        let mut d = armed_at(280., 1000.);
        assert_eq!(d.move_to(980.), ResizeAction::Resize);
        assert_eq!(d.width(), 260.);
        assert_eq!(d.move_to(600.), ResizeAction::Collapse);
        assert_eq!(d.width(), 260.);
        d.begin();
        assert_eq!(d.move_to(500.), ResizeAction::None);
        assert_eq!(d.width(), 260.);
        assert_eq!(d.move_to(540.), ResizeAction::Resize);
        assert_eq!(d.width(), 300.);
    }

    #[test]
    fn the_initial_width_is_clamped() {
        assert_eq!(ResizeDrag::new(1000.).width(), MAX_W);
        assert_eq!(ResizeDrag::new(10.).width(), MIN_W);
        assert_eq!(ResizeDrag::new(280.).width(), 280.);
    }

    #[test]
    fn projections_use_the_same_unclamped_travel_as_resizing() {
        let (grow, shrink) = (1500., 500.);
        let mut drag = ResizeDrag::new(280.);
        drag.begin();
        assert_eq!(drag.projected_width(grow), None);
        assert_eq!(drag.move_to(1000.), ResizeAction::None);
        assert_eq!(drag.projected_width(grow), Some(780.));
        assert_eq!(drag.projected_width(shrink), Some(-220.));
        assert_eq!(drag.width(), 280., "读取投影不改变宽度");
        assert_eq!(drag.move_to(grow), ResizeAction::Resize);
        assert_eq!(drag.width(), MAX_W);
        drag.stop();
        assert_eq!(drag.projected_width(grow), None);
        assert_eq!(drag.move_to(shrink), ResizeAction::None);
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
