//! 面板右缘拖拽调宽的决策规则。
//!
//! 与 `edge_gesture.rs` 同一个抽法:规则本身不碰 `Context`/`Entity`/`Window`,
//! 输入鼠标的窗口绝对 x,输出新宽度。抽出来是为了能单测——原先 35 行闭包直接
//! 内联在 `SidebarPanel::render` 里,三条想清楚了但没记下来的决定一条都验不了:
//! 首个事件只记锚、clamp 作用在绝对宽度上(不棘轮)、锚点在拖拽**开始**时清。

/// 拖拽宽度上下限(会话面板的取值;只此一处调用方,先不做成构造配置)。
pub const MIN_W: f32 = 200.;
pub const MAX_W: f32 = 480.;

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
            anchor: Anchor::Arming,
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

    /// 鼠标移到窗口绝对 x 处。返回宽度**是否变了**,调用方据此决定要不要 notify
    /// (与 `reveal::set_target` 同一个约定)。
    ///
    /// 本轮首个事件只记锚、不改宽度:`on_drag` 给的 offset 是相对拖拽柄原点的坐标,
    /// 与这里的窗口绝对坐标不同源、不能相减,所以锚点只能由第一个 move 事件用绝对
    /// 坐标自己记。代价是这个事件被消耗掉——按下到首个 move 之间累积的光标到边缘的
    /// 偏移会被烙进本轮且不再校正。手上感觉不出来,但别指望它精确到像素。
    pub fn move_to(&mut self, x: f32) -> bool {
        match self.anchor {
            Anchor::Arming => {
                self.anchor = Anchor::Set {
                    x,
                    width: self.width,
                };
                false
            }
            // clamp 作用在**绝对**宽度上(ow 是本轮固定的锚点宽度),所以拖过上限再
            // 拖回来不会棘轮。朴素的增量写法(每帧 width += dx 后 clamp)会在越界处
            // 把多出来的位移丢掉,往回拖时立刻就跟手——手感是边界附近粘一下。
            Anchor::Set { x: ox, width: ow } => {
                let next = (ow + (x - ox)).clamp(MIN_W, MAX_W);
                if next == self.width {
                    return false;
                }
                self.width = next;
                true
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
        assert!(!d.move_to(x), "首个事件只记锚,不该报宽度已变");
        assert_eq!(d.width(), width, "首个事件不该改宽度");
        d
    }

    #[test]
    fn the_first_event_only_anchors() {
        let mut d = ResizeDrag::new(280.);
        d.begin();
        // 锚点未定时不能拿任何起点去算位移——哪怕鼠标在很远的地方
        assert!(!d.move_to(1000.));
        assert_eq!(d.width(), 280.);
    }

    #[test]
    fn width_follows_the_net_horizontal_travel() {
        let mut d = armed_at(280., 1000.);
        assert!(d.move_to(1100.));
        assert_eq!(d.width(), 380.);
        // 继续往右:仍以锚点为基准,不是以上一帧为基准
        assert!(d.move_to(1150.));
        assert_eq!(d.width(), 430.);
        // 往回:同样以锚点为基准
        assert!(d.move_to(1020.));
        assert_eq!(d.width(), 300.);
    }

    #[test]
    fn dragging_past_the_max_and_back_does_not_ratchet() {
        let mut d = armed_at(280., 1000.);
        // 冲到上限之外:夹住
        assert!(d.move_to(1300.)); // 280+300=580 → 480
        assert_eq!(d.width(), MAX_W);
        // 往回 200:若按增量累加会丢掉越界那 100,这里应当立刻回到 280+100
        assert!(d.move_to(1100.));
        assert_eq!(d.width(), 380., "越界的位移不该被丢掉(棘轮)");
    }

    #[test]
    fn dragging_past_the_min_and_back_does_not_ratchet() {
        let mut d = armed_at(280., 1000.);
        assert!(d.move_to(700.)); // 280-300=-20 → 200
        assert_eq!(d.width(), MIN_W);
        assert!(d.move_to(950.));
        assert_eq!(d.width(), 230., "越界的位移不该被丢掉(棘轮)");
    }

    #[test]
    fn staying_pinned_at_a_limit_reports_no_change() {
        // 已经贴住上限后继续往外拖:宽度没变就不该让调用方每帧重绘
        let mut d = armed_at(280., 1000.);
        assert!(d.move_to(1300.));
        assert_eq!(d.width(), MAX_W);
        assert!(!d.move_to(1400.), "贴住上限后继续外拖,宽度未变不该报变");
        assert!(!d.move_to(2000.));
        assert_eq!(d.width(), MAX_W);
    }

    #[test]
    fn a_new_session_re_anchors_instead_of_jumping() {
        // 第一轮拖到 380
        let mut d = armed_at(280., 1000.);
        assert!(d.move_to(1100.));
        assert_eq!(d.width(), 380.);

        // 第二轮从一个完全不同的位置起手:begin 清锚,首个事件重新记锚,宽度不跳。
        // 不调 begin 的话这一下会算成 280+(500-1000) 夹到 200——正是那一跳。
        d.begin();
        assert!(!d.move_to(500.));
        assert_eq!(d.width(), 380., "新一轮开头不该跳宽度");
        assert!(d.move_to(520.));
        assert_eq!(d.width(), 400., "第二轮应以第一轮的结果为起始宽度");
    }

    #[test]
    fn the_initial_width_is_clamped() {
        assert_eq!(ResizeDrag::new(1000.).width(), MAX_W);
        assert_eq!(ResizeDrag::new(10.).width(), MIN_W);
        assert_eq!(ResizeDrag::new(280.).width(), 280.);
    }

    #[test]
    fn the_limits_leave_room_to_drag() {
        // 上下限反了或挨在一起,拖拽就成了摆设;初始宽度也该落在区间内
        // 三条都只依赖常量,用 const 块在编译期验——改了常量、契约被破坏时
        // 编译直接红,比跑测试才发现更早。
        const { assert!(MIN_W < MAX_W, "宽度上下限反了") };
        const { assert!(MAX_W - MIN_W >= 100., "可拖区间太窄,拖拽手柄形同虚设") };
    }
}
