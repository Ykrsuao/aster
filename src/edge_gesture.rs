//! 三条边的自动展开手势:**纯决策**,不碰 gpui 的 Context / Entity / Window。
//! 输入鼠标位置、视口高与三条边的目标态/占用态,输出该展开或收回哪几条边。
//!
//! 抽出来是为了能单测——这是全 crate 最微妙的一段交互,四条规则(累计阈值、
//! 收回线迟滞、领地屏蔽、瞬移过滤)每一条都是踩坑换来的,而它们原先与
//! `Window`/`Context` 缠在一起,一行测试也写不了。

use gpui::{point, Pixels, Point};

use crate::chrome::BAR_SIZE;

/// 边缘触发区宽度,与栏体同宽——触发区正好盖住展开后栏体占的那一条。
const TRIGGER: f32 = BAR_SIZE;
/// 收回线:鼠标距对应边缘超过该距离才收回;触发区与收回线之间是保持带,
/// 轻微移出栏体不抖。
const RELEASE: f32 = 40.;
/// 展开所需的净位移:在触发区内朝该边累计移动超过该距离才展开。
/// 过滤纵向路过左缘柱、沿栏拐角转弯时的斜向分量与手抖。
const EXPAND_TRAVEL: f32 = 8.;
/// 单事件瞬移阈值:窗内真实移动(含快甩)经帧合并后单事件不会超过它;
/// 鼠标离窗再入、或被弹窗遮罩挡住一段时间后,首个事件的增量是
/// 「出口点→入口点」的虚构大位移,一次就能凑满 EXPAND_TRAVEL 造成
/// 「路过就弹栏」。超阈值按瞬移处理,不参与累计,但仍按位置做收回检查。
const TELEPORT: f32 = 300.;

/// 三条会自动展开的边。右缘没有栏,故不在此列。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    Left,
    Top,
    Bottom,
}

impl Edge {
    pub const ALL: [Edge; 3] = [Edge::Left, Edge::Top, Edge::Bottom];
    /// 边数 = 垫片数组与累计数组的长度。加边时这里跟着加,下面的 match 漏改
    /// 编译器会点出来。
    pub const COUNT: usize = Self::ALL.len();

    /// 定序下标,用作 `RivusApp::spacers` 与 [`EdgeGesture::travel`] 的索引。
    pub fn index(self) -> usize {
        match self {
            Edge::Left => 0,
            Edge::Top => 1,
            Edge::Bottom => 2,
        }
    }

    /// 鼠标到本边的距离。三条边的全部判据都由它导出——触发区是 `< TRIGGER`、
    /// 领地是 `< RELEASE`、收回是 `> RELEASE`,不必按边各写一套坐标比较。
    fn distance(self, pos: Point<f32>, viewport_h: f32) -> f32 {
        match self {
            Edge::Left => pos.x,
            Edge::Top => pos.y,
            Edge::Bottom => viewport_h - pos.y,
        }
    }

    /// 本次移动里「朝本边」的净分量,正 = 朝该边靠近。
    fn toward(self, dx: f32, dy: f32) -> f32 {
        match self {
            Edge::Left => -dx,
            Edge::Top => -dy,
            Edge::Bottom => dy,
        }
    }
}

/// 一组边的布尔标记。调用方用参数与字段名区分目标态、占用态和手势保持。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct EdgeSet {
    pub left: bool,
    pub top: bool,
    pub bottom: bool,
}

impl EdgeSet {
    pub fn get(self, edge: Edge) -> bool {
        match edge {
            Edge::Left => self.left,
            Edge::Top => self.top,
            Edge::Bottom => self.bottom,
        }
    }
}

/// 手势真正需要的两种显隐事实。分成一个具名参数，避免两个同型 `EdgeSet` 传反。
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct EdgeLifecycle {
    target_open: EdgeSet,
    occupied: EdgeSet,
}

impl EdgeLifecycle {
    pub fn new(target_open: EdgeSet, occupied: EdgeSet) -> Self {
        Self {
            target_open,
            occupied,
        }
    }
}

/// 一条边在本次移动之后该做什么。三态穷尽,**互斥由类型保证**。
///
/// 原先是 `EdgeDecision { expand: EdgeSet, collapse: EdgeSet }` 两个集合:同一条边
/// 同时进两个集合在类型上完全合法,「互不重叠」只靠一句注释,也没有测试。真出现的话
/// `app.rs` 那两个独立的 `if` 会在一帧里连着跑 expand 和 collapse——两次
/// `start_transition`、两次 epoch 自增,画面上是展开动画刚起就被掐掉。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum EdgeAction {
    /// 什么都不做(既没攒够展开阈值,也没越过收回线)。
    #[default]
    Leave,
    Expand,
    Collapse,
}

/// 一次鼠标移动之后三条边各自该做的事,下标 = [`Edge::index`]。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EdgeDecision([EdgeAction; Edge::COUNT]);

impl Default for EdgeDecision {
    fn default() -> Self {
        Self([EdgeAction::Leave; Edge::COUNT])
    }
}

impl EdgeDecision {
    pub fn get(self, edge: Edge) -> EdgeAction {
        self.0[edge.index()]
    }

    fn set(&mut self, edge: Edge, action: EdgeAction) {
        self.0[edge.index()] = action;
    }
}

/// 边缘展开手势的累计状态。由根视图持有,每个 mouse-move 喂一次。
#[derive(Default)]
pub struct EdgeGesture {
    /// 上一次鼠标位置,用于算移动增量。
    last: Option<Point<f32>>,
    /// 各边触发区内朝该边的净位移(≥0,越大越接近展开);离区或反向即清零。
    /// 下标 = [`Edge::index`]。
    travel: [f32; Edge::COUNT],
}

impl EdgeGesture {
    pub fn new() -> Self {
        Self::default()
    }

    /// 处理一次鼠标移动。首个事件只记位置不决策——没有上一点就算不出增量。
    ///
    /// - **展开**:在某边触发区内、朝该边累计净移动超过 [`EXPAND_TRAVEL`] 才展开。
    ///   纵向路过左缘柱、沿栏走到端头拐弯,净分量都够不到阈值,不会误唤。
    /// - **收回**:越过距边 [`RELEASE`] 的收回线才收,轻微移出不抖。
    /// - **同屏最多一条栏**:其它边尚占用时不累计；本事件最多展开累计净位移最大的一边,相同则左边优先。
    /// - **按钮优先**:`held` 中的边保持目标态并清空累计,仍记录位置和处理其它边。
    pub fn on_move(
        &mut self,
        pos: Point<Pixels>,
        viewport_h: Pixels,
        lifecycle: EdgeLifecycle,
        held: EdgeSet,
    ) -> EdgeDecision {
        let pos = point(f32::from(pos.x), f32::from(pos.y));
        let viewport_h = f32::from(viewport_h);
        let mut decision = EdgeDecision::default();

        let Some(last) = self.last.replace(pos) else {
            return decision;
        };
        let dx = pos.x - last.x;
        let dy = pos.y - last.y;
        let teleport = dx.abs() > TELEPORT || dy.abs() > TELEPORT;
        let mut expansion: Option<Edge> = None;

        for edge in Edge::ALL {
            if held.get(edge) {
                self.travel[edge.index()] = 0.;
                continue;
            }
            let distance = edge.distance(pos, viewport_h);

            // 目标仍展开的边只判收回；目标已关闭但尚占用的同一条边可重新攒动量反向。
            if lifecycle.target_open.get(edge) {
                self.travel[edge.index()] = 0.;
                if distance > RELEASE {
                    decision.set(edge, EdgeAction::Collapse);
                }
                continue;
            }

            // 未展开的边:出了触发区、瞬移事件、或别的栏尚未释放占用,都不累计
            if distance >= TRIGGER || teleport || self.blocked_by_other_edge(edge, lifecycle) {
                self.travel[edge.index()] = 0.;
                continue;
            }

            // 反向即清零(max 0):来回蹭凑不满阈值,只有持续朝该边推才展开
            let travel = (self.travel[edge.index()] + edge.toward(dx, dy)).max(0.);
            self.travel[edge.index()] = travel;
            if travel > EXPAND_TRAVEL
                && expansion.is_none_or(|winner| {
                    let winning_travel = self.travel[winner.index()];
                    travel > winning_travel || (travel == winning_travel && edge == Edge::Left)
                })
            {
                expansion = Some(edge);
            }
        }

        if let Some(edge) = expansion {
            self.travel.fill(0.);
            decision.set(edge, EdgeAction::Expand);
        }
        decision
    }

    /// 别的边仍占用时始终排他,包括本事件才开始收回的那一边。
    /// 越过收回线只改变目标态；占用要等显隐生命周期真正释放,不能提前让位。
    fn blocked_by_other_edge(&self, edge: Edge, lifecycle: EdgeLifecycle) -> bool {
        Edge::ALL
            .into_iter()
            .any(|other| other != edge && lifecycle.occupied.get(other))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    const VH: f32 = 900.;

    /// 喂一串路径点,返回最后一次移动的决策。首点只建基线(不决策)。
    fn walk(gesture: &mut EdgeGesture, open: EdgeSet, path: &[(f32, f32)]) -> EdgeDecision {
        walk_lifecycle(gesture, EdgeLifecycle::new(open, open), path)
    }

    fn walk_lifecycle(
        gesture: &mut EdgeGesture,
        lifecycle: EdgeLifecycle,
        path: &[(f32, f32)],
    ) -> EdgeDecision {
        walk_with_held(gesture, lifecycle, EdgeSet::default(), path)
    }

    fn walk_with_held(
        gesture: &mut EdgeGesture,
        lifecycle: EdgeLifecycle,
        held: EdgeSet,
        path: &[(f32, f32)],
    ) -> EdgeDecision {
        let mut decision = EdgeDecision::default();
        for &(x, y) in path {
            decision = gesture.on_move(point(px(x), px(y)), px(VH), lifecycle, held);
        }
        decision
    }

    fn expands(decision: EdgeDecision, edge: Edge) -> bool {
        decision.get(edge) == EdgeAction::Expand
    }

    fn collapses(decision: EdgeDecision, edge: Edge) -> bool {
        decision.get(edge) == EdgeAction::Collapse
    }

    fn assert_only_expands(decision: EdgeDecision, expected: Edge) {
        for edge in Edge::ALL {
            let expected_action = if edge == expected {
                EdgeAction::Expand
            } else {
                EdgeAction::Leave
            };
            assert_eq!(decision.get(edge), expected_action, "只应展开 {expected:?}");
        }
    }

    /// `Edge::ALL` 的顺序必须与 `index()` 一致。`RivusApp::spacers` 由
    /// `Edge::ALL.map(...)` 生成、再按 `index()` 取用,两者不一致的话手势会驱动
    /// 错的垫片(顶边手势推底边垫片),而那处构造要 `Window`、测不了。
    #[test]
    fn all_is_ordered_by_index() {
        for (i, edge) in Edge::ALL.into_iter().enumerate() {
            assert_eq!(edge.index(), i, "{edge:?} 在 ALL 里的位置与 index() 不一致");
        }
        assert_eq!(Edge::ALL.len(), Edge::COUNT);
    }

    /// 朝左缘持续推进,累计过阈值就展开。这是基准行为,先钉住它。
    #[test]
    fn pushing_into_the_left_edge_expands_it() {
        let mut gesture = EdgeGesture::new();
        // 起点 20 已在触发区内(31),朝左推 10px > EXPAND_TRAVEL 8
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(20., 400.), (10., 400.)],
        );
        assert!(expands(decision, Edge::Left));
    }

    /// 攒不够阈值不展开:差 1px 也不行,免得手抖就弹栏。
    #[test]
    fn travel_below_the_threshold_does_not_expand() {
        let mut gesture = EdgeGesture::new();
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(20., 400.), (12., 400.)],
        );
        assert!(!expands(decision, Edge::Left));
    }

    /// 踩坑 1:沿左缘柱纵向路过不该弹侧栏。全程 x 不变,朝左分量恒为 0,
    /// 走多远都攒不出累计。
    #[test]
    fn moving_along_the_left_rail_never_expands_it() {
        let mut gesture = EdgeGesture::new();
        let path: Vec<(f32, f32)> = (0..40).map(|i| (5., 100. + i as f32 * 10.)).collect();
        let decision = walk(&mut gesture, EdgeSet::default(), &path);
        assert!(!expands(decision, Edge::Left));
        assert!(!expands(decision, Edge::Top));
        assert!(!expands(decision, Edge::Bottom));
    }

    /// 踩坑 2a:反向即清零,且**不留负债**——朝反方向走过之后再推回来,重新攒够
    /// 8px 就该展开,不必先把反向那段还清。累计若不 clamp 到 0,反向走得越远越
    /// 难唤出栏,手感上就是「刚从栏上挪开一点,再想唤怎么都唤不动」。
    #[test]
    fn reversing_clears_the_accumulator_without_leaving_debt() {
        let mut gesture = EdgeGesture::new();
        // 左 6(攒 6)→ 右 10(清零,不是 -4)→ 左 10:重新攒够 10 > 8,该展开
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(25., 400.), (19., 400.), (29., 400.), (19., 400.)],
        );
        assert!(expands(decision, Edge::Left));
    }

    /// 踩坑 2b:来回蹭凑不满阈值。朝左的**总**位移够了(6+6=12 > 8),但每一程
    /// 都不够、中途反向已把累计归零——不是把 |dx| 简单累加。
    #[test]
    fn small_jitter_does_not_accumulate_to_the_threshold() {
        let mut gesture = EdgeGesture::new();
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(20., 400.), (14., 400.), (20., 400.), (14., 400.)],
        );
        assert!(!expands(decision, Edge::Left));
    }

    /// 踩坑 3:底栏已展开时,在它的保持带里朝左推不该把侧栏也唤出来
    /// (同屏最多一条栏)。位置在底部保持带内(距下缘 30 < RELEASE 40)且
    /// 同时落在左缘触发区里,推进量足够——只有领地屏蔽能挡住它。
    #[test]
    fn open_bottom_bar_shadows_the_left_edge() {
        let open = EdgeSet {
            bottom: true,
            ..Default::default()
        };
        let mut gesture = EdgeGesture::new();
        let decision = walk(&mut gesture, open, &[(20., VH - 30.), (8., VH - 30.)]);
        assert!(!expands(decision, Edge::Left), "底栏领地内不该唤出侧栏");
        assert!(
            !collapses(decision, Edge::Bottom),
            "还在保持带里,底栏也不该收"
        );
    }

    /// 同一位置若底栏没开,就该正常展开侧栏——证明上一条挡住它的是领地,
    /// 不是位置本身不满足条件。
    #[test]
    fn same_path_expands_the_left_edge_when_nothing_is_open() {
        let mut gesture = EdgeGesture::new();
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(20., VH - 30.), (8., VH - 30.)],
        );
        assert!(expands(decision, Edge::Left));
    }

    /// 收回途中目标态已 Closed,同一条边应能重新累计并反向展开；占用态不能把自己挡住。
    #[test]
    fn a_closing_edge_can_reverse_while_it_is_still_occupied() {
        let lifecycle = EdgeLifecycle::new(
            EdgeSet::default(),
            EdgeSet {
                left: true,
                ..Default::default()
            },
        );
        let mut gesture = EdgeGesture::new();
        let decision = walk_lifecycle(&mut gesture, lifecycle, &[(20., 400.), (10., 400.)]);

        assert!(expands(decision, Edge::Left));
    }

    /// 另一条边正在收回时,即使鼠标已经离开它的领地,占用释放前也不能唤出新边。
    #[test]
    fn a_closing_edge_blocks_other_edges_until_occupancy_is_released() {
        let lifecycle = EdgeLifecycle::new(
            EdgeSet::default(),
            EdgeSet {
                bottom: true,
                ..Default::default()
            },
        );
        let mut gesture = EdgeGesture::new();
        let decision = walk_lifecycle(&mut gesture, lifecycle, &[(20., 400.), (10., 400.)]);

        assert!(!expands(decision, Edge::Left));
    }

    /// 踩坑 4:瞬移(鼠标离窗再入、遮罩冻结后的首个事件)是虚构的大位移,
    /// 一次就能凑满阈值造成「路过就弹栏」。超阈值的单事件不参与累计。
    #[test]
    fn teleport_jumps_do_not_accumulate() {
        let mut gesture = EdgeGesture::new();
        let decision = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(400., 400.), (5., 400.)],
        );
        assert!(
            !expands(decision, Edge::Left),
            "395px 的单事件位移是瞬移,不该展开"
        );
    }

    /// 瞬移事件仍要按位置做收回检查——否则鼠标从栏上直接跳到远处,栏会一直挂着。
    #[test]
    fn teleport_still_collapses_by_position() {
        let open = EdgeSet {
            left: true,
            ..Default::default()
        };
        let mut gesture = EdgeGesture::new();
        let decision = walk(&mut gesture, open, &[(5., 400.), (800., 400.)]);
        assert!(collapses(decision, Edge::Left));
    }

    /// 收回线迟滞:越过 RELEASE 才收,触发区与收回线之间的保持带内不动,
    /// 轻微移出栏体不抖。
    #[test]
    fn collapse_only_past_the_release_line() {
        let open = EdgeSet {
            left: true,
            ..Default::default()
        };

        let mut gesture = EdgeGesture::new();
        let held = walk(&mut gesture, open, &[(5., 400.), (35., 400.)]);
        assert!(!collapses(held, Edge::Left), "距边 35 还在保持带内,不该收");

        let mut gesture = EdgeGesture::new();
        let released = walk(&mut gesture, open, &[(5., 400.), (45., 400.)]);
        assert!(collapses(released, Edge::Left), "距边 45 越过收回线,该收");
    }

    /// 上下两边的几何是镜像的:顶栏靠 y 小、底栏靠 viewport - y。
    #[test]
    fn top_and_bottom_edges_are_mirrored() {
        let mut gesture = EdgeGesture::new();
        let top = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(400., 20.), (400., 10.)],
        );
        assert!(expands(top, Edge::Top));

        let mut gesture = EdgeGesture::new();
        let bottom = walk(
            &mut gesture,
            EdgeSet::default(),
            &[(400., VH - 20.), (400., VH - 10.)],
        );
        assert!(expands(bottom, Edge::Bottom));
    }

    /// 首个事件没有上一点,算不出增量,只建基线不决策。
    #[test]
    fn first_event_only_records_position() {
        let mut gesture = EdgeGesture::new();
        let decision = gesture.on_move(
            point(px(2.), px(400.)),
            px(VH),
            EdgeLifecycle::default(),
            EdgeSet::default(),
        );
        assert_eq!(decision, EdgeDecision::default());
    }

    #[test]
    fn simultaneous_corner_ties_prefer_the_left_edge() {
        for path in [[(20., 20.), (10., 10.)], [(20., VH - 20.), (10., VH - 10.)]] {
            let mut gesture = EdgeGesture::new();
            let decision = walk(&mut gesture, EdgeSet::default(), &path);
            assert_only_expands(decision, Edge::Left);
        }
    }

    #[test]
    fn the_stronger_accumulated_push_wins_each_corner() {
        for (path, expected) in [
            ([(30., 30.), (10., 15.)], Edge::Left),
            ([(30., 30.), (15., 10.)], Edge::Top),
            ([(30., VH - 30.), (10., VH - 15.)], Edge::Left),
            ([(30., VH - 30.), (15., VH - 10.)], Edge::Bottom),
        ] {
            let mut gesture = EdgeGesture::new();
            let decision = walk(&mut gesture, EdgeSet::default(), &path);
            assert_only_expands(decision, expected);
        }
    }

    #[test]
    fn corner_priority_uses_accumulated_travel_not_just_the_last_move() {
        for (path, expected) in [
            ([(30., 30.), (23., 30.), (20., 21.)], Edge::Left),
            ([(30., 30.), (30., 23.), (21., 20.)], Edge::Top),
            (
                [(30., VH - 30.), (23., VH - 30.), (20., VH - 21.)],
                Edge::Left,
            ),
            (
                [(30., VH - 30.), (30., VH - 23.), (21., VH - 20.)],
                Edge::Bottom,
            ),
        ] {
            let mut gesture = EdgeGesture::new();
            let decision = walk(&mut gesture, EdgeSet::default(), &path);
            assert_only_expands(decision, expected);
        }
    }

    #[test]
    fn starting_a_collapse_does_not_expand_another_edge() {
        for (occupied_edge, path) in [
            (Edge::Top, [(30., 10.), (20., 50.)]),
            (Edge::Bottom, [(30., VH - 10.), (20., VH - 50.)]),
            (Edge::Left, [(10., 30.), (50., 20.)]),
            (Edge::Left, [(10., VH - 30.), (50., VH - 20.)]),
        ] {
            let occupied = EdgeSet {
                left: occupied_edge == Edge::Left,
                top: occupied_edge == Edge::Top,
                bottom: occupied_edge == Edge::Bottom,
            };
            let mut gesture = EdgeGesture::new();
            let decision = walk(&mut gesture, occupied, &path);
            for edge in Edge::ALL {
                let expected = if edge == occupied_edge {
                    EdgeAction::Collapse
                } else {
                    EdgeAction::Leave
                };
                assert_eq!(decision.get(edge), expected, "本事件收回后仍保留占用态");
            }
        }
    }

    #[test]
    fn a_held_edge_blocks_other_edges_on_the_release_line() {
        for (occupied_edge, path) in [
            (Edge::Top, [(30., 10.), (20., RELEASE)]),
            (Edge::Bottom, [(30., VH - 10.), (20., VH - RELEASE)]),
            (Edge::Left, [(10., 30.), (RELEASE, 20.)]),
        ] {
            let occupied = EdgeSet {
                left: occupied_edge == Edge::Left,
                top: occupied_edge == Edge::Top,
                bottom: occupied_edge == Edge::Bottom,
            };
            let mut gesture = EdgeGesture::new();
            let decision = walk(&mut gesture, occupied, &path);
            assert_eq!(decision, EdgeDecision::default(), "收回线上仍独占空间");
        }
    }

    #[test]
    fn a_blocked_push_requires_fresh_movement_after_release() {
        let closing = EdgeLifecycle::new(
            EdgeSet::default(),
            EdgeSet {
                top: true,
                ..Default::default()
            },
        );
        let mut gesture = EdgeGesture::new();
        let blocked = walk_lifecycle(&mut gesture, closing, &[(20., 80.), (0., 80.)]);
        assert_eq!(blocked, EdgeDecision::default());

        let released = EdgeLifecycle::default();
        let stopped = gesture.on_move(point(px(0.), px(80.)), px(VH), released, EdgeSet::default());
        assert_eq!(stopped, EdgeDecision::default(), "占用释放不兑现旧的推动");
        let moved_away = gesture.on_move(
            point(px(20.), px(80.)),
            px(VH),
            released,
            EdgeSet::default(),
        );
        assert_eq!(moved_away, EdgeDecision::default());
        let pushed_again = gesture.on_move(
            point(px(10.), px(80.)),
            px(VH),
            released,
            EdgeSet::default(),
        );
        assert_only_expands(pushed_again, Edge::Left);
    }

    #[test]
    fn a_held_top_edge_neither_expands_nor_collapses() {
        let top = EdgeSet {
            top: true,
            ..Default::default()
        };
        for (lifecycle, path) in [
            (EdgeLifecycle::default(), [(400., 30.), (400., 10.)]),
            (EdgeLifecycle::new(top, top), [(400., 10.), (400., 80.)]),
        ] {
            let mut gesture = EdgeGesture::new();
            let decision = walk_with_held(&mut gesture, lifecycle, top, &path);
            assert_eq!(decision, EdgeDecision::default());
        }
    }

    #[test]
    fn a_held_top_edge_still_allows_the_bottom_bar_to_collapse() {
        let bottom = EdgeSet {
            bottom: true,
            ..Default::default()
        };
        let mut gesture = EdgeGesture::new();
        let decision = walk_with_held(
            &mut gesture,
            EdgeLifecycle::new(bottom, bottom),
            EdgeSet {
                top: true,
                ..Default::default()
            },
            &[(400., VH - 15.), (400., 20.)],
        );
        assert_eq!(decision.get(Edge::Top), EdgeAction::Leave);
        assert_eq!(decision.get(Edge::Bottom), EdgeAction::Collapse);
    }

    #[test]
    fn a_held_edge_clears_travel_instead_of_queuing_it() {
        let mut gesture = EdgeGesture::new();
        let closed = EdgeLifecycle::default();
        let free = EdgeSet::default();
        let top = EdgeSet {
            top: true,
            ..Default::default()
        };
        assert_eq!(
            walk_with_held(&mut gesture, closed, free, &[(400., 30.), (400., 24.)]),
            EdgeDecision::default()
        );
        assert_eq!(
            gesture.on_move(point(px(400.), px(20.)), px(VH), closed, top),
            EdgeDecision::default()
        );
        for position in [(380., 20.), (380., 16.)] {
            assert_eq!(
                gesture.on_move(point(px(position.0), px(position.1)), px(VH), closed, free,),
                EdgeDecision::default()
            );
        }
        assert_only_expands(
            gesture.on_move(point(px(380.), px(10.)), px(VH), closed, free),
            Edge::Top,
        );
    }

    #[test]
    fn held_moves_still_update_the_mouse_position() {
        let mut gesture = EdgeGesture::new();
        let closed = EdgeLifecycle::default();
        let free = EdgeSet::default();
        gesture.on_move(point(px(400.), px(200.)), px(VH), closed, free);
        gesture.on_move(
            point(px(400.), px(20.)),
            px(VH),
            closed,
            EdgeSet {
                top: true,
                ..Default::default()
            },
        );
        assert_eq!(
            gesture.on_move(point(px(380.), px(20.)), px(VH), closed, free),
            EdgeDecision::default(),
            "leaving sideways must not count the movement that happened inside the held region"
        );
    }

    #[test]
    fn each_event_preserves_exclusive_occupancy() {
        let mut lifecycles = vec![EdgeLifecycle::default()];
        for occupied_edge in Edge::ALL {
            let occupied = EdgeSet {
                left: occupied_edge == Edge::Left,
                top: occupied_edge == Edge::Top,
                bottom: occupied_edge == Edge::Bottom,
            };
            lifecycles.extend([
                EdgeLifecycle::new(occupied, occupied),
                EdgeLifecycle::new(EdgeSet::default(), occupied),
            ]);
        }
        let positions: Vec<_> = [5., 20., 45.]
            .into_iter()
            .flat_map(|horizontal| {
                [5., 20., 45., VH / 2., VH - 45., VH - 20., VH - 5.]
                    .map(|vertical| (horizontal, vertical))
            })
            .collect();
        for lifecycle in lifecycles {
            for &start in &positions {
                for &end in &positions {
                    let mut gesture = EdgeGesture::new();
                    let decision = walk_lifecycle(&mut gesture, lifecycle, &[start, end]);
                    let expanded_count = Edge::ALL
                        .into_iter()
                        .filter(|&edge| expands(decision, edge))
                        .count();
                    assert!(
                        expanded_count <= 1,
                        "单事件最多展开一边: {lifecycle:?} {start:?} → {end:?}: {decision:?}"
                    );
                    for edge in Edge::ALL {
                        if expands(decision, edge) {
                            assert!(
                                Edge::ALL.into_iter().all(|other| {
                                    other == edge || !lifecycle.occupied.get(other)
                                }),
                                "别的边尚未释放占用: {lifecycle:?} {start:?} → {end:?}: {decision:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}
