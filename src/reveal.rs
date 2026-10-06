use std::time::{Duration, Instant};

use gpui::{
    div, ease_in_out, ease_out_quint, px, Animation, AnimationElement, AnimationExt, AnyElement,
    Context, Div, IntoElement, Styled, Task,
};

/// 让位块的动画时长:0→31 这种小位移,150ms 足够。
const ANIMATION_DURATION: Duration = Duration::from_millis(150);
/// **面板**的动画时长:0→280、360↔1320 这类几百像素的位移。
///
/// 与让位块共用 150ms 时真机读成「一下就切过去了」(2026-09-18 用户反馈,先在全屏进出上、
/// 后在左侧面板开合上):按 25fps 只有三四帧,而 `ease_out_quint` 把七成距离压在前两帧。
/// 这一档两件事一起改:时长拉到 400ms,缓动换成 `ease_in_out`(起步与收尾都慢的 S 曲线)
/// ——300ms + 三次减速仍被反馈「还是有点快」。
const PANEL_DURATION: Duration = Duration::from_millis(400);
/// 收回完整结束后才释放占用;比动画多 10ms,确保最后一帧仍在布局里。
const RELEASE_MARGIN: Duration = Duration::from_millis(10);

/// 一次转场用哪一档时长与缓动。**按位移量级分档,挂在 host 的规格上**(见
/// [`RevealSpec::timing`]):同一块区域的开合与端点重定走同一档,不再按转场种类各取一套。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Timing {
    /// 让位块:0→31 这类小位移,150ms ease_out_quint。
    Spacer,
    /// 面板:几百像素的位移,400ms ease_in_out(缓入缓出)。
    Panel,
}

impl Timing {
    fn duration(self) -> Duration {
        match self {
            Timing::Spacer => ANIMATION_DURATION,
            Timing::Panel => PANEL_DURATION,
        }
    }

    /// 这一档收回后多久释放占用:比动画多 [`RELEASE_MARGIN`]。
    ///
    /// **必须按档算**:面板那档是 400ms,沿用让位块的 160ms 会让面板在收回动画播到一半时
    /// 就被移出布局(画面直接断掉)。占用时长顺带决定边缘手势的同屏排他窗口,面板收回期间
    /// 别的边本来就该继续被挡住——它还在屏幕上。
    ///
    /// `pub(crate)` 给集成测试读:`app/tests.rs` 要等「面板收完」,以前把 420 手抄在那边,
    /// 改档位时这里先变、那边不响。
    pub(crate) fn hide_delay(self) -> Duration {
        self.duration() + RELEASE_MARGIN
    }

    /// 交给 gpui 渲染管线的动画(时长 + 缓动)。按档现取:缓动是 `impl Fn`,存不进字段。
    fn gpui_animation(self) -> Animation {
        match self {
            Timing::Spacer => Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
            Timing::Panel => Animation::new(PANEL_DURATION).with_easing(ease_in_out),
        }
    }

    /// 与上面逐点一致的那一份缓动,只给「现在画面多宽」那次采样用。
    ///
    /// 两档都用 gpui 自己的函数(它们都是普通 `fn`,既能进渲染管线也能在这里调用),
    /// 所以只有 quint 那份**手抄**式需要逐点比对;`ease_in_out` 不存在漂移的可能。
    fn sample(self, t: f32) -> f32 {
        match self {
            Timing::Spacer => ease_out_quint_copy(t),
            Timing::Panel => ease_in_out(t),
        }
    }
}

/// 用户最近一次显隐意图。指令被接受时立即改变，不等待画面过渡完成。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TargetState {
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OccupancyState {
    Released,
    Occupied,
}

// 目标态与占用态刻意分成 [`target`] / [`is_occupied`] 两个读口,调用方按名字选语义。
//
// 原先是一个 `RevealStatus { target, occupancy }` 快照 + 两个访问器。2026-09-07 起
// 占用的读取需要时钟(见 [`RevealController::release_due`])而目标态不需要,快照因此
// 只剩一个字段有人读——**没有一个调用方同时要两半**:底栏按钮与同边反向只看目标态,
// 跨边排他只看占用态。留着那个壳就得让读目标态的地方也捧一个 `now` 进来。

/// 显隐尺寸落在哪一维。adapter 提供这个事实，动画实现负责真正应用尺寸。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RevealDimension {
    Width,
    Height,
}

/// 一个显隐区域的**稳定身份**:动画 key、推哪一维、哪一档时长。
///
/// **随控制器构造进来,不由 host 每帧交出**(2026-09-19):以前 spec 还带着实时 `extent`,
/// host 每次被问都 new 一个,控制器于是在 `new` 时拿不到它——只好把 `animation_timing`
/// 钉成 `Timing::Spacer` 再等第一次转移来纠正。档位随构造进来后,第一次手动开合就能
/// 使用正确时长;初始目标态直接落定,不播放动画。实时的 `extent` 才是 host 的活
/// ([`RevealHost::reveal_extent`])。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RevealSpec {
    key: &'static str,
    dimension: RevealDimension,
    /// 这一块区域用哪一档时长与缓动。**按位移量级挑,不按转场种类挑**:
    /// 让位块是 31px 级(`Timing::Spacer`),面板是几百像素级(`Timing::Panel`)。
    /// 开合与端点重定都读这一个值,所以同一块区域不会有两种手感。
    timing: Timing,
}

impl RevealSpec {
    pub(crate) fn new(key: &'static str, dimension: RevealDimension, timing: Timing) -> Self {
        Self {
            key,
            dimension,
            timing,
        }
    }
}

/// 只描述当前动画朝哪个端点走；是否仍占布局由 `OccupancyState` 单独决定。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RevealDirection {
    Opening,
    Closing,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct RevealAnimation {
    direction: RevealDirection,
    epoch: usize,
    from: f32,
    timing: Timing,
}

impl RevealAnimation {
    fn animate(self, element: Div, spec: RevealSpec, extent: f32) -> AnimationElement<Div> {
        element.with_animation(
            anim_id(spec.key, self.epoch),
            self.timing.gpui_animation(),
            move |element, delta| {
                let size = px(self.size_at(delta, extent));
                match spec.dimension {
                    RevealDimension::Width => element.w(size),
                    RevealDimension::Height => element.h(size),
                }
            },
        )
    }

    /// `delta` 是**渲染管线已经缓动过**的进度,这里只做插值,不能再缓一次。
    fn size_at(self, delta: f32, extent: f32) -> f32 {
        lerp_size(self.direction, self.from, delta, extent)
    }
}

/// 动画 id 同时包含 adapter 身份与转场身份，避免实例串台或 oneshot 不重放。
fn anim_id(key: &'static str, epoch: usize) -> (&'static str, usize) {
    (key, epoch)
}

fn lerp_size(direction: RevealDirection, from: f32, delta: f32, extent: f32) -> f32 {
    let target = match direction {
        RevealDirection::Opening => extent,
        RevealDirection::Closing => 0.,
    };
    from + (target - from) * delta
}

/// gpui 只把缓动交给渲染管线；反向续走要采样当前画面，只能同步维护同一条式子。
fn ease_out_quint_copy(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ReleaseTicket {
    epoch: usize,
    due_at: Instant,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TargetChange {
    changed: bool,
    release_ticket: Option<ReleaseTicket>,
}

impl TargetChange {
    const UNCHANGED: Self = Self {
        changed: false,
        release_ticket: None,
    };

    fn changed(release_ticket: Option<ReleaseTicket>) -> Self {
        Self {
            changed: true,
            release_ticket,
        }
    }
}

/// 显隐生命周期的实现。字段与转移方法不越过 `RevealHost` seam。
pub(crate) struct RevealController {
    /// 本实例的稳定身份(key / 维度 / 档位),构造时定下,之后只读。
    spec: RevealSpec,
    target: TargetState,
    occupancy: OccupancyState,
    direction: RevealDirection,
    epoch: usize,
    /// 初始目标态已经落定,没有转场起点;只有显式开合或端点重定才建立动画。
    animation_from: Option<f32>,
    animation_started: Instant,
    /// 本轮收回的占用释放时刻。**占用到期即视为已释放,不等票据**——
    /// 释放曾经只由 [`set_target`] 里 `.detach()` 出去的定时器兑现,那个 task 一旦
    /// 没跑完(2026-09-07 真机日志:底边快速开→关往复后 `occupied` 永久挂 true),
    /// 边缘手势的同屏排他就把三条边全锁死,只能重启。现在它是兜底的第二条路:
    /// task 是正常路径,这个到期时刻保证最坏情况只晚 10ms,不会永久锁死。
    release_due: Option<Instant>,
    /// 本轮收回的释放定时器。**存在控制器上而不是 `.detach()`**:新一轮收回覆盖旧
    /// 句柄(旧 task 随之取消),展开时清空,于是「一轮收回对应一个在飞的释放」由
    /// 所有权保证,`epoch` 守卫从唯一防线降级成冗余保险。
    release_task: Option<Task<()>>,
}

impl RevealController {
    pub(crate) fn new<T>(spec: RevealSpec, target: TargetState, cx: &Context<T>) -> Self {
        Self::new_at(spec, target, cx.background_executor().now())
    }

    fn new_at(spec: RevealSpec, target: TargetState, now: Instant) -> Self {
        let (occupancy, direction) = match target {
            TargetState::Closed => (OccupancyState::Released, RevealDirection::Closing),
            TargetState::Open => (OccupancyState::Occupied, RevealDirection::Opening),
        };
        Self {
            spec,
            target,
            occupancy,
            direction,
            epoch: 0,
            animation_from: None,
            animation_started: now,
            release_due: None,
            release_task: None,
        }
    }

    /// 这一档时长与缓动。**采样「现在画面多宽」必须用它**,不然大位移那次续走会拿小位移
    /// 的进度去算,起点算错——它现在只有 spec 这一份,不再有「控制器自己那份」可漂。
    fn timing(&self) -> Timing {
        self.spec.timing
    }

    /// 空间约束已不允许收回动画继续占位时立即释放,同时保留递增的动画身份。
    /// 不能重新构造控制器:epoch 归零会让重开复用旧动画的缓存。
    pub(crate) fn close_immediately(&mut self, now: Instant) {
        self.target = TargetState::Closed;
        self.occupancy = OccupancyState::Released;
        self.direction = RevealDirection::Closing;
        self.epoch += 1;
        self.animation_from = None;
        self.animation_started = now;
        self.release_due = None;
        self.release_task = None;
    }

    /// 本实例推的是哪一维。让位块渲染时要把另一维撑满,从这里读、不另存一份。
    pub(crate) fn dimension(&self) -> RevealDimension {
        self.spec.dimension
    }

    /// 占用态,**已过收回到期时刻的一律算已释放**。
    ///
    /// 只读一个 `occupancy` 字段的话,释放就完全押在定时器 task 上;那个 task 没跑
    /// 就是永久 `Occupied`(见 [`Self::release_due`] 的注释)。这里把「到期」也算进去,
    /// 于是占用最长只会比动画多 10ms,与是否有 task 无关。
    fn occupancy_at(&self, now: Instant) -> OccupancyState {
        if self.occupancy == OccupancyState::Occupied
            && self.release_due.is_some_and(|due| now >= due)
        {
            return OccupancyState::Released;
        }
        self.occupancy
    }

    fn animation_at(&self, now: Instant) -> Option<RevealAnimation> {
        let from = self.animation_from?;
        (self.occupancy_at(now) == OccupancyState::Occupied).then_some(RevealAnimation {
            direction: self.direction,
            epoch: self.epoch,
            from,
            timing: self.timing(),
        })
    }

    fn set_target_at(&mut self, target: TargetState, extent: f32, now: Instant) -> TargetChange {
        if self.target == target {
            return TargetChange::UNCHANGED;
        }

        self.animation_from = Some(self.size_now(extent, now));
        self.animation_started = now;
        self.target = target;
        self.epoch += 1;

        match target {
            TargetState::Open => {
                self.occupancy = OccupancyState::Occupied;
                self.direction = RevealDirection::Opening;
                // 反向展开:上一轮收回的到期时刻与定时器一起作废,否则那个到期时刻会
                // 在本轮展开途中把占用判成已释放,别的边就能挤进来。
                self.release_due = None;
                self.release_task = None;
                TargetChange::changed(None)
            }
            TargetState::Closed => {
                // 收回开始只改变目标;占用保留到本档的释放时刻,由票据或到期时刻兑现。
                self.direction = RevealDirection::Closing;
                let due_at = now + self.timing().hide_delay();
                self.release_due = Some(due_at);
                TargetChange::changed(Some(ReleaseTicket {
                    epoch: self.epoch,
                    due_at,
                }))
            }
        }
    }

    fn release_if_current(&mut self, ticket: ReleaseTicket, now: Instant) -> bool {
        if self.epoch != ticket.epoch
            || self.target != TargetState::Closed
            || self.occupancy != OccupancyState::Occupied
            || self.direction != RevealDirection::Closing
            || now < ticket.due_at
        {
            return false;
        }

        self.occupancy = OccupancyState::Released;
        self.release_due = None;
        self.release_task = None;
        true
    }

    /// **端点重定**:宽度目标变了(进出全屏这类),让动画从当前画面重新走到新宽度。
    ///
    /// 与 [`Self::set_target_at`] 的区别是**目标态与占用态都不动,只换端点**。少了这一步,
    /// 动画的 `delta` 早已是 1,新宽度会在一帧内跳到位——那正是「进出全屏是硬跳」的形状
    /// (2026-09-18 用户要求两个方向都要动画)。起点取当前采样尺寸,所以与
    /// [`Self::set_target_at`] 的反向续走同一条规矩:中途改主意也从不跳。
    ///
    /// **拖拽调宽不走这里**:跟手的宽度必须逐像素贴着鼠标,不能有缓动。
    ///
    /// `from` 是调用点在**改端点之前**采下的「现在画面多宽」。它必须由调用点现采(**实时
    /// 端点**),不能让本模块回头去猜:本模块唯一能拿到的「动画自己的端点」在拖拽之后是
    /// **旧的**(拖拽绕过动画直接改 `resize.width()`),拿它采样会让画面从旧宽度重新铺——
    /// 真机上就是「进全屏时面板先往右走了一下」(2026-09-18 用户报的;回归测试见 `app/tests.rs`)。
    ///
    /// 只在 [`Self::can_retarget`] 放行时生效。
    fn retarget_at(&mut self, from: f32, now: Instant) -> bool {
        if !self.can_retarget(now) {
            return false;
        }

        self.animation_from = Some(from);
        self.animation_started = now;
        self.direction = RevealDirection::Opening;
        // 递增 epoch 换一条动画身份,oneshot 才会重放(同 set_target_at)。
        self.epoch += 1;
        true
    }

    /// 端点重定的准入:画面不在屏上(已释放)或意图已经是收回时不重定——那会把正在收窄
    /// 的画面重新撑开。
    ///
    /// 单独成一个读口是为了让 [`RevealHost::retarget_extent`] 能在**执行 `change` 之前**问
    /// 一遍:以前 `change` 先翻了全屏标志、重定才被拒,标志与画面就此分家,调用方只能自己
    /// 先判一次 `is_target_open` 挡在前面——那条「你得先判 open 再调我」的规矩没写在 seam 上。
    fn can_retarget(&self, now: Instant) -> bool {
        self.target == TargetState::Open && self.occupancy_at(now) == OccupancyState::Occupied
    }

    fn size_now(&self, extent: f32, now: Instant) -> f32 {
        if self.occupancy_at(now) == OccupancyState::Released {
            return 0.;
        }
        let Some(from) = self.animation_from else {
            return extent;
        };
        let elapsed = now.saturating_duration_since(self.animation_started);
        let timing = self.timing();
        let t = (elapsed.as_secs_f32() / timing.duration().as_secs_f32()).min(1.);
        lerp_size(self.direction, from, timing.sample(t), extent)
    }
}

/// 显隐区域共用的接口:控制器存放处、本实例的实时尺寸,外加**八项操作**(都有默认实现)。
///
/// 操作收成默认方法,而不是散在模块里的自由函数 + 每个 host 自己抄一遍,是因为「打开这块
/// 区域」原先在三个 adapter 上各有一个名字:`EdgeSpacer` 有 `expand`/`collapse` 与
/// `is_occupied`,`SidebarPanel` 有一份私有的 `expand`/`collapse`,`RightPanel` 走
/// `drag_session` 的 `open`/`close`;而 `is_target_open` 那句 `target() == Open` 在三处
/// **逐字相同**。现在三个 host 对同一件事用同一个词,只有需要额外记账的 host 才覆盖
/// (`SidebarPanel` 就是:开合要顺带收束模式滑块起点)。新加一块显隐区域时,要实现的
/// 仍然只有「控制器放哪、我现在多宽」——外加可选的覆盖。稳定身份(key / 维度 / 档位)
/// 不在这里:它随 [`RevealController::new`] 进控制器,见 [`RevealSpec`]。
///
/// **默认方法就是实现,没有第二层**(2026-09-19):以前每个默认方法都转发到一个同名自由
/// 函数,自由函数再调控制器——同一操作三个入口,而单元测试穿的是中间那层、不是 seam。
/// 现在测试与生产穿的都是这些方法。
///
/// `Sized` 是明写的:`Context<Self>` 需要它。
pub(crate) trait RevealHost: Sized + 'static {
    fn reveal_controller(&self) -> &RevealController;
    fn reveal_controller_mut(&mut self) -> &mut RevealController;
    /// 现在的端点:展开到多宽/多高。让位块是常量,面板是实时的拖拽宽度。
    fn reveal_extent(&self) -> f32;

    /// 接受新的目标态。重复目标是 no-op;收回会在模块内部安排延迟释放。
    fn set_target(&mut self, target: TargetState, cx: &mut Context<Self>) -> bool {
        let now = cx.background_executor().now();
        let extent = self.reveal_extent();
        let change = self
            .reveal_controller_mut()
            .set_target_at(target, extent, now);
        if !change.changed {
            return false;
        }

        cx.notify();
        if let Some(ticket) = change.release_ticket {
            // **句柄存回控制器,不 `.detach()`。** detach 把「这一轮收回必须释放占用」的
            // 存活性交给了 executor:2026-09-07 真机日志里底边快速开→关往复后,占用永久
            // 挂在 true 上,三条边被同屏排他全锁死。存回去之后新一轮收回覆盖旧句柄
            // (旧 task 随之取消),一轮收回恰好对应一个在飞的释放。
            let task = cx.spawn(async move |this, cx| {
                // 晚调度只补等到原到期时刻,不能从任务启动再等完整一轮。
                let remaining = ticket
                    .due_at
                    .saturating_duration_since(cx.background_executor().now());
                cx.background_executor().timer(remaining).await;
                this.update(cx, |host, cx| {
                    let now = cx.background_executor().now();
                    if host.reveal_controller_mut().release_if_current(ticket, now) {
                        cx.notify();
                    }
                })
                .ok();
            });
            self.reveal_controller_mut().release_task = Some(task);
        }
        true
    }
    /// 目标态。**不受释放到期影响,所以读它不需要时钟**——底栏按钮那类「反映用户意图」
    /// 的调用方走这里,不必为了一个 bool 去取一次 now。
    fn target(&self) -> TargetState {
        self.reveal_controller().target
    }
    /// 目标态是否开着(三个 adapter 原先各抄一遍的那句话)。
    fn is_target_open(&self) -> bool {
        self.target() == TargetState::Open
    }
    /// 是否仍占着界面空间(收回动画播完前算占着;到期即算释放)。
    ///
    /// **要 `now`**:占用的释放同时由定时器与到期时刻两条路兑现(见
    /// [`RevealController::release_due`]),少了时钟就只剩定时器那一条。
    fn is_occupied(&self, now: Instant) -> bool {
        self.reveal_controller().occupancy_at(now) == OccupancyState::Occupied
    }
    /// 现在画面多宽/多高,与 [`render`] 同一帧的采样。让位块那类「行里给它留多少位置」用它。
    ///
    /// 采样式子与渲染管线共用(见 [`RevealController::size_now`]),所以这里读到的值就是
    /// 这一帧真正画出来的尺寸;已释放时是 0。
    fn current_size(&self, now: Instant) -> f32 {
        self.reveal_controller().size_now(self.reveal_extent(), now)
    }
    /// 宽度端点变了(进出全屏这类),让动画从**现在画面**走到新端点。
    ///
    /// `change` 就是**改端点的那一步**(右侧面板:翻全屏标志),顺序与「现在多宽」都由本模块管:
    ///
    /// ```text
    /// ① 先问控制器此刻能不能重定——不能就**连 change 都不执行**
    /// ② 采「现在画面多宽」——必须用**实时端点**,且必须在 change 之前
    /// ③ 再执行 change(此后 reveal_extent 才是新值)
    /// ④ 从 ② 采到的宽度走到新端点
    /// ```
    ///
    /// 后三步只要有一件交给调用方就会错,而且**两种错法都是静默的**:
    /// - **采样放在 change 之后**:端点已是新值,起点等于终点,动画等于没跑;
    /// - **采样拿「动画自己的端点」当替身**(曾经就是这么写的):拖拽调宽是**绕过动画**直接改
    ///   `resize.width()` 的,那时动画端点还停在旧值——重定就从旧宽度起跳,**先缩回去再铺开**。
    ///   真机上就是「进全屏时面板先往右走了一下」(2026-09-18 用户报的),而它只在**拖过之后**
    ///   才出现,只看结束态的测试抓不住。
    ///
    /// 第 ① 步是 2026-09-19 加的:以前拒绝重定发生在 `change` **之后**,标志翻了、画面没动,
    /// 调用方只能自己先判一次 `is_target_open`。现在不必。
    ///
    /// 只在**仍占着布局**、目标态仍是展开、且 `change` 真的改了端点时生效;返回是否真开了新一轮
    /// 动画。调用方:面板的全屏切换。**拖拽调宽不许调这里**——跟手的宽度不能有缓动。
    fn retarget_extent(
        &mut self,
        change: impl FnOnce(&mut Self) -> bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let now = cx.background_executor().now();
        if !self.reveal_controller().can_retarget(now) {
            return false;
        }
        let from = self.current_size(now);
        if !change(self) {
            return false;
        }
        let changed = self.reveal_controller_mut().retarget_at(from, now);
        if changed {
            cx.notify();
        }
        changed
    }
    /// 展开。需要顺带做别的事的 host 覆盖它。
    fn open(&mut self, cx: &mut Context<Self>) {
        self.set_target(TargetState::Open, cx);
    }
    /// 收回。
    fn close(&mut self, cx: &mut Context<Self>) {
        self.set_target(TargetState::Closed, cx);
    }
}

/// 渲染仍占用空间的区域。尺寸、动画 id、缓动与开合方向全部由本模块应用。
/// `element` 延迟构造，已释放时不会徒然搭建整棵面板元素树。
pub(crate) fn render<T: RevealHost>(
    host: &T,
    now: Instant,
    element: impl FnOnce(&T) -> Div,
) -> AnyElement {
    let controller = host.reveal_controller();
    if controller.occupancy_at(now) == OccupancyState::Released {
        return div().into_any_element();
    }
    let extent = host.reveal_extent();
    let Some(animation) = controller.animation_at(now) else {
        let element = element(host);
        return match controller.dimension() {
            RevealDimension::Width => element.w(px(extent)),
            RevealDimension::Height => element.h(px(extent)),
        }
        .into_any_element();
    };
    animation
        .animate(element(host), controller.spec, extent)
        .into_any_element()
}

#[cfg(test)]
mod lifecycle_tests;

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_EXTENT: f32 = 31.;

    struct TestHost {
        reveal: RevealController,
        /// 端点可变:端点重定(全屏进出)测的就是「宽度换了」这件事。
        extent: f32,
    }

    impl TestHost {
        fn new(target: TargetState, now: Instant) -> Self {
            Self::with_timing(target, Timing::Spacer, now)
        }

        fn with_timing(target: TargetState, timing: Timing, now: Instant) -> Self {
            // 默认按**让位块**那一档跑:159/160ms 边界、150ms 字面契约那些测试量的就是
            // 这一档。面板那一档的时长由 `each_tempo_outlasts_its_own_animation` 守。
            let spec = RevealSpec::new("test-reveal", RevealDimension::Width, timing);
            Self {
                reveal: RevealController::new_at(spec, target, now),
                extent: TEST_EXTENT,
            }
        }
    }

    impl RevealHost for TestHost {
        fn reveal_controller(&self) -> &RevealController {
            &self.reveal
        }

        fn reveal_controller_mut(&mut self) -> &mut RevealController {
            &mut self.reveal
        }

        fn reveal_extent(&self) -> f32 {
            self.extent
        }
    }

    // 下面三条是**内部 seam**:这里没有 `Context`,走不了 trait 上那三个带接线的方法,
    // 于是直接按控制器的转移方法测「转移本身」;接线那一半(定时器、notify)由
    // `lifecycle_tests` 穿 trait 方法测。
    fn transition_at(host: &mut TestHost, target: TargetState, now: Instant) -> TargetChange {
        let extent = host.extent;
        host.reveal.set_target_at(target, extent, now)
    }

    fn retarget_at(host: &mut TestHost, from: f32, now: Instant) -> bool {
        host.reveal.retarget_at(from, now)
    }

    fn release_at(host: &mut TestHost, ticket: ReleaseTicket, now: Instant) -> bool {
        host.reveal.release_if_current(ticket, now)
    }

    /// 测试宿主(让位块那一档)的一轮收回时长:150ms 动画 + 10ms 余量。
    const HIDE_DELAY: Duration = Duration::from_millis(160);

    #[test]
    fn an_immediate_close_releases_space_without_reusing_animation_identity() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let ticket = transition_at(&mut host, TargetState::Closed, now)
            .release_ticket
            .unwrap();
        let closing_epoch = host.reveal.epoch;
        host.reveal.close_immediately(now);
        assert!(!host.is_target_open());
        assert!(!host.is_occupied(now));
        assert_eq!(host.current_size(now), 0.);
        assert!(host.reveal.animation_at(now).is_none());
        assert!(host.reveal.epoch > closing_epoch);
        let released_epoch = host.reveal.epoch;
        transition_at(&mut host, TargetState::Open, now);
        assert!(host.reveal.epoch > released_epoch);
        assert!(host.is_occupied(now));
        assert!(!release_at(&mut host, ticket, now + HIDE_DELAY));
        assert_eq!(host.current_size(now + HIDE_DELAY), TEST_EXTENT);
    }

    /// 初始展开直接占满实时宽度,不能把构造当成一次从零开始的展开指令。
    #[test]
    fn a_host_born_open_is_settled_until_its_first_transition() {
        let now = Instant::now();
        let mut host = TestHost::with_timing(TargetState::Open, Timing::Panel, now);
        assert_eq!(host.current_size(now), TEST_EXTENT);
        assert_eq!(host.current_size(now + PANEL_DURATION), TEST_EXTENT);
        assert!(host.reveal_controller().animation_at(now).is_none());
        // 拖拽改宽不创建动画,初始静态尺寸也必须读取实时端点。
        host.extent = 280.;
        assert_eq!(host.current_size(now), 280.);
        transition_at(&mut host, TargetState::Closed, now);
        assert_eq!(host.current_size(now), 280.);
        let halfway = host.current_size(now + PANEL_DURATION / 2);
        assert!(halfway > 0. && halfway < 280.);
        assert_eq!(
            host.reveal_controller().animation_at(now).unwrap().timing,
            Timing::Panel,
            "首次手动开合仍使用面板档"
        );
        assert_eq!(host.current_size(now + PANEL_DURATION), 0.);
    }

    /// 重定的准入在**本模块**:已释放与收起途中都拒。`retarget_extent` 拿它在执行
    /// `change` 之前把关(那一半要 `Context`,由 `lifecycle_tests` 里
    /// `a_refused_retarget_never_runs_the_change` 守)。
    #[test]
    fn retarget_admission_refuses_released_and_closing_hosts() {
        let now = Instant::now();
        let released = TestHost::new(TargetState::Closed, now);
        assert!(!released.reveal_controller().can_retarget(now));

        let mut closing = TestHost::new(TargetState::Closed, now);
        transition_at(&mut closing, TargetState::Open, now);
        assert!(closing.reveal_controller().can_retarget(now));
        transition_at(&mut closing, TargetState::Closed, now);
        assert!(!closing
            .reveal_controller()
            .can_retarget(now + Duration::from_millis(10)));
    }

    // 内部冗余护栏:真实定时器路径不会主动提交早到或重复票据。
    #[test]
    fn release_tickets_cannot_commit_before_due_or_twice() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let ticket = transition_at(&mut host, TargetState::Closed, now)
            .release_ticket
            .unwrap();

        let almost = now + HIDE_DELAY - Duration::from_millis(1);
        assert_eq!(ticket.due_at, now + Duration::from_millis(160));
        assert!(!release_at(&mut host, ticket, almost));
        assert!(host.is_occupied(almost));
        assert!(release_at(&mut host, ticket, now + HIDE_DELAY));
        assert!(!host.is_occupied(now + HIDE_DELAY));
        assert!(!release_at(&mut host, ticket, now + HIDE_DELAY));
    }

    #[test]
    fn an_old_ticket_cannot_release_a_newer_closing_round() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let old_ticket = transition_at(&mut host, TargetState::Closed, now)
            .release_ticket
            .unwrap();

        assert!(
            transition_at(
                &mut host,
                TargetState::Open,
                now + Duration::from_millis(10)
            )
            .changed
        );
        let current_ticket = transition_at(
            &mut host,
            TargetState::Closed,
            now + Duration::from_millis(20),
        )
        .release_ticket
        .unwrap();

        // 旧票据到期在 now+160、当前票据在 now+180。取两者之间的 170 检查占用:
        // 本轮的到期时刻尚未到,占用只能由当前票据兑现,所以这里验的确实是
        // epoch 守卫而不是到期兜底。
        let both_due = now + Duration::from_millis(180);
        let between = now + Duration::from_millis(170);
        assert_eq!(host.target(), TargetState::Closed);
        assert!(host.is_occupied(between));
        assert!(!release_at(&mut host, old_ticket, between));
        assert!(host.is_occupied(between));
        assert!(release_at(&mut host, current_ticket, both_due));
        assert!(!host.is_occupied(both_due));
    }

    #[test]
    fn reversing_direction_continues_from_the_current_extent() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let close_at = now + ANIMATION_DURATION;
        transition_at(&mut host, TargetState::Closed, close_at);

        let reopen_at = close_at + ANIMATION_DURATION / 2;
        let closing = host.reveal_controller().animation_at(close_at).unwrap();
        let current = closing.size_at(ease_out_quint_copy(0.5), TEST_EXTENT);
        transition_at(&mut host, TargetState::Open, reopen_at);
        let reopening = host.reveal_controller().animation_at(reopen_at).unwrap();

        assert!((reopening.size_at(0., TEST_EXTENT) - current).abs() < 1e-6);
    }

    /// **端点重定**(进出全屏)必须从**当前画面**接着走,而不是从旧端点或从 0 重来。
    ///
    /// 少了这条,动画的 delta 早已是 1,新宽度一帧到位——真机上就是「全屏是硬跳」。
    #[test]
    fn retargeting_the_extent_continues_from_the_current_size() {
        let now = Instant::now();
        // 与生产同路:收起态构造,再走一次真实的展开转移。
        let mut host = TestHost::new(TargetState::Closed, now);
        transition_at(&mut host, TargetState::Open, now);

        // 展开动画已走完,画面停在 TEST_EXTENT。
        let settled = now + ANIMATION_DURATION;
        assert_eq!(host.reveal_controller().size_now(host.extent, settled), 31.);

        // 换端点(生产里是全屏标志翻转),再重定。**起点由调用点现采**——这里是翻转之前的
        // 实时宽度 31;`host.extent` 是渲染那一侧读的 spec,翻完才变成 200。
        host.extent = 200.;
        assert!(
            retarget_at(&mut host, 31., settled),
            "展开态下端点重定应当生效"
        );

        let animation = host.reveal_controller().animation_at(settled).unwrap();
        assert!(
            (animation.size_at(0., 200.) - 31.).abs() < 1e-6,
            "重定后的第一帧必须停在原宽度,否则画面会跳"
        );
        assert!((animation.size_at(1., 200.) - 200.).abs() < 1e-6);
        assert!(
            (animation.size_at(0.5, 200.) - 31.).abs() > 1.,
            "中途必须真的在动,否则等于硬跳"
        );

        // **退出全屏那一半**:新端点更小,同一套式子必须是从大往小扫,而不是反向跳。
        host.extent = 31.;
        assert!(retarget_at(&mut host, 200., settled + ANIMATION_DURATION));
        let shrinking = host
            .reveal_controller()
            .animation_at(settled + ANIMATION_DURATION)
            .unwrap();
        assert!(
            (shrinking.size_at(0., 31.) - 200.).abs() < 1e-6,
            "退出方向的第一帧必须停在 200(全屏宽度),否则会先跳回小宽度"
        );
        assert!((shrinking.size_at(1., 31.) - 31.).abs() < 1e-6);
        assert!((shrinking.size_at(0.5, 31.) - 200.).abs() > 1.);
    }

    /// **重定的起点就是传进来的那个值**,不由本模块回读/回推。
    ///
    /// 这条钉的是那个真机 bug 的修法:曾经本模块拿「动画自己的端点」采样,而拖拽绕过动画改了
    /// 宽度,于是起点是旧值 → 面板先缩回去再铺开。现在起点是调用点在翻转之前现采的实时宽度,
    /// 本模块照用不误。
    #[test]
    fn retargeting_starts_from_the_size_it_was_given() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);
        transition_at(&mut host, TargetState::Open, now);
        let settled = now + ANIMATION_DURATION;

        assert!(retarget_at(&mut host, 137., settled));
        assert_eq!(
            host.reveal_controller().animation_from,
            Some(137.),
            "起点必须原样采用传进来的宽度(那正是「现在画面多宽」)"
        );
    }

    /// 端点重定**不动目标态、不动占用态**,只换动画端点。
    #[test]
    fn retargeting_leaves_the_target_and_occupancy_alone() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);
        transition_at(&mut host, TargetState::Open, now);
        let before = host.reveal_controller().animation_at(now).unwrap();
        host.extent = 500.;
        assert!(retarget_at(
            &mut host,
            TEST_EXTENT,
            now + ANIMATION_DURATION
        ));

        assert_eq!(host.target(), TargetState::Open, "重定不该改目标态");
        assert!(
            host.is_occupied(now + ANIMATION_DURATION),
            "重定不该释放占用:面板还在屏上"
        );
        let after = host
            .reveal_controller()
            .animation_at(now + ANIMATION_DURATION);
        assert!(
            after.unwrap().epoch > before.epoch,
            "必须换动画身份才会重放"
        );
    }

    /// 收起中(或已释放)不许重定——那会把正在收窄的画面重新撑开。
    #[test]
    fn retargeting_is_refused_unless_the_panel_is_still_open_and_on_screen() {
        let now = Instant::now();

        // 已释放(初始就是收起态):没有画面可动。
        let mut released = TestHost::new(TargetState::Closed, now);
        assert!(!retarget_at(&mut released, TEST_EXTENT, now));

        // 收起途中:目标态已是 Closed,占用还剩 160ms。
        let mut closing = TestHost::new(TargetState::Closed, now);
        transition_at(&mut closing, TargetState::Open, now);
        transition_at(&mut closing, TargetState::Closed, now);
        let closing_animation = closing.reveal_controller().animation_at(now).unwrap();
        assert!(
            !retarget_at(&mut closing, TEST_EXTENT, now + Duration::from_millis(10)),
            "收起途中不许重定"
        );
        assert_eq!(
            closing.reveal_controller().animation_at(now).unwrap(),
            closing_animation,
            "被拒绝的重定不该留下任何痕迹"
        );
        assert_eq!(
            closing.reveal_controller().direction,
            RevealDirection::Closing
        );
    }

    /// **构造时就是展开态、从没跑过动画的 host 也能重定。**
    ///
    /// 这条原先反向断言「必须被拒」,理由是「原宽度不可知」——那是本模块自己回推起点时的
    /// 限制。现在起点由调用点现采(实时端点**始终可知**),所以这个拒绝条件连同它依赖的
    /// 「动画端点」字段一起没有了:面板开机就是展开态时,进出全屏照样有动画。
    #[test]
    fn retargeting_works_even_when_no_animation_has_ever_run() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        host.extent = 400.;
        assert!(
            retarget_at(&mut host, TEST_EXTENT, now + ANIMATION_DURATION),
            "开机就展开的 host 也该能重定"
        );
    }

    #[test]
    fn animation_directions_end_at_their_declared_targets() {
        let opening = RevealAnimation {
            direction: RevealDirection::Opening,
            epoch: 1,
            from: 7.,
            timing: Timing::Spacer,
        };
        let closing = RevealAnimation {
            direction: RevealDirection::Closing,
            epoch: 2,
            from: 19.,
            timing: Timing::Spacer,
        };

        assert_eq!(opening.size_at(1., TEST_EXTENT), TEST_EXTENT);
        assert_eq!(closing.size_at(1., TEST_EXTENT), 0.);
    }

    #[test]
    fn repeated_targets_are_noops_and_keep_the_animation_identity() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);
        assert!(transition_at(&mut host, TargetState::Open, now).changed);
        let opening = host.reveal_controller().animation_at(now).unwrap();

        let at10 = now + Duration::from_millis(10);
        assert!(!transition_at(&mut host, TargetState::Open, at10).changed);
        assert_eq!(
            host.reveal_controller().animation_at(at10).unwrap(),
            opening
        );

        let at20 = now + Duration::from_millis(20);
        assert!(transition_at(&mut host, TargetState::Closed, at20).changed);
        let closing = host.reveal_controller().animation_at(at20).unwrap();
        assert!(closing.epoch > opening.epoch);
        let at30 = now + Duration::from_millis(30);
        assert!(!transition_at(&mut host, TargetState::Closed, at30).changed);
        assert_eq!(
            host.reveal_controller().animation_at(at30).unwrap(),
            closing
        );
    }

    /// 反向续走的采样式必须与 gpui 实际渲染使用的缓动逐点一致。
    #[test]
    fn hand_copy_matches_gpui_ease_out_quint() {
        let gpui_easing = gpui::ease_out_quint();
        for i in 0..=100 {
            let t = i as f32 / 100.;
            let (ours, theirs) = (ease_out_quint_copy(t), gpui_easing(t));
            assert!(
                (ours - theirs).abs() < 1e-6,
                "缓动式与 gpui 漂移:t={t} 手抄={ours} gpui={theirs}"
            );
        }
    }

    /// **两档时长必须真的不同档,而且按位移量级分**:让位块是 31px 级(150ms),面板是
    /// 几百像素级(400ms)。面板那档若沿用 150ms,真机读成「一下就切过去了」——先在全屏
    /// 进出上被反馈(「都是一下就全屏一下就退出」),后在左侧面板开合上被反馈(「左面板也
    /// 需要动画」)。这条守的就是「面板那档更长、且起步与收尾都慢」这个决定本身。
    #[test]
    fn the_panel_tempo_is_longer_and_gentler_than_the_spacer_one() {
        assert_eq!(Timing::Spacer.duration(), ANIMATION_DURATION);
        assert_eq!(Timing::Panel.duration(), PANEL_DURATION);
        assert!(
            PANEL_DURATION >= ANIMATION_DURATION * 2,
            "面板那一档({PANEL_DURATION:?})得明显长于让位块({ANIMATION_DURATION:?}),\
             否则几百像素的位移又变成三四帧"
        );
        // 前段不抢跑:同样的 t,面板那档走过的比例必须更小(更匀、更像滑动)。
        for t in [0.1, 0.25, 0.5] {
            assert!(
                Timing::Panel.sample(t) < Timing::Spacer.sample(t),
                "t={t} 时面板档已经跑在前面了,滑动感会被 quint 的抢跑吃掉"
            );
        }
        // 缓入缓出:两端钉在 0 / 1,中点恰在半程,且前四分之一走不到两成。
        assert_eq!(ease_in_out(0.), 0.);
        assert_eq!(ease_in_out(1.), 1.);
        assert!((ease_in_out(0.5) - 0.5).abs() < 1e-6, "中点必须正好半程");
        assert!(
            ease_in_out(0.25) < 0.2,
            "起步太急:ease_in_out(0.25)={},缓入缓出应当更慢",
            ease_in_out(0.25)
        );
        let mut previous = 0.;
        for i in 0..=100 {
            let value = ease_in_out(i as f32 / 100.);
            assert!(value >= previous, "缓动回退了:i={i}");
            previous = value;
        }
    }

    /// `AnimationElement` 不暴露 id，只能钉住送进去的身份组合。
    #[test]
    fn the_animation_id_carries_both_the_key_and_the_epoch() {
        assert_ne!(anim_id("spacer", 1), anim_id("spacer", 2));
        assert_ne!(anim_id("left-spacer", 1), anim_id("top-spacer", 1));
    }

    /// **2026-09-07 真机 bug 的回归测试**:释放定时器一次都不跑,占用也必须在
    /// 160ms 后自行到期。
    ///
    /// 原先释放只由 `set_target` 里 `.detach()` 出去的 task 兑现;那条路没跑完时
    /// `occupied` 永久挂 true,`edge_gesture::blocked_by_other_edge` 于是把**三条边
    /// 全部**锁死(真机日志:底边快速开→关往复后左/顶/底都推不开,只能重启)。
    /// 这里刻意**完全不调 `release_at`**——测的就是「没有票据兑现」这个最坏情况。
    #[test]
    fn occupancy_expires_on_its_own_when_the_release_timer_never_runs() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        transition_at(&mut host, TargetState::Closed, now);

        assert!(
            host.is_occupied(now + HIDE_DELAY - Duration::from_millis(1)),
            "160ms 内仍须占布局,否则收回的最后一帧会被挤掉"
        );
        assert!(
            !host.is_occupied(now + HIDE_DELAY),
            "到期即算释放:占用不能押在定时器 task 上"
        );
        assert!(
            !host.is_occupied(now + Duration::from_secs(60)),
            "久等之后更不该还占着"
        );
    }

    /// 快速开→关往复(真机复现路径)之后,占用仍须按**最后一轮**的到期时刻释放,
    /// 且中途反向展开不能被上一轮的到期时刻提前判成已释放。
    #[test]
    fn flipping_open_and_closed_keeps_occupancy_tied_to_the_latest_round() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);

        transition_at(&mut host, TargetState::Open, now);
        let close_at = now + Duration::from_millis(20);
        transition_at(&mut host, TargetState::Closed, close_at);
        // 上一轮的到期时刻是 close_at+160;在它之前反向展开。
        let reopen_at = close_at + Duration::from_millis(40);
        transition_at(&mut host, TargetState::Open, reopen_at);

        assert!(
            host.is_occupied(close_at + HIDE_DELAY),
            "已经反向展开了,旧的到期时刻不能把占用判掉"
        );

        let close_again_at = reopen_at + Duration::from_millis(30);
        transition_at(&mut host, TargetState::Closed, close_again_at);
        assert!(host.is_occupied(close_again_at + HIDE_DELAY - Duration::from_millis(1)));
        assert!(
            !host.is_occupied(close_again_at + HIDE_DELAY),
            "最后一轮到期后必须释放"
        );
    }

    /// 到期兜底不能顺手把「展开中」也判成已释放——那会让展开动画整个不进布局。
    #[test]
    fn an_opening_round_is_never_expired_by_the_fallback() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);
        transition_at(&mut host, TargetState::Open, now);

        for after in [0, 160, 1_000, 60_000] {
            let t = now + Duration::from_millis(after);
            assert!(host.is_occupied(t), "展开态在 +{after}ms 被判成已释放");
            assert!(host.reveal_controller().animation_at(t).is_some());
        }
    }

    /// **每一档的释放余量都必须压过它自己的动画**。
    ///
    /// 让位块那档的 150/160 是字面契约(边缘手势的同屏排他窗口按它算);面板那档**不能
    /// 沿用 160ms**——面板收回要 400ms,160ms 就释放会让它在动画播到一半时被移出布局,
    /// 画面直接断掉。
    #[test]
    fn each_tempo_outlasts_its_own_animation() {
        assert_eq!(Timing::Spacer.duration(), Duration::from_millis(150));
        assert_eq!(Timing::Spacer.hide_delay(), Duration::from_millis(160));
        assert_eq!(Timing::Panel.duration(), Duration::from_millis(400));
        assert_eq!(
            Timing::Panel.hide_delay(),
            Duration::from_millis(410),
            "面板那档的释放要比它自己的动画晚一点"
        );
        for timing in [Timing::Spacer, Timing::Panel] {
            assert!(
                timing.hide_delay() > timing.duration(),
                "{timing:?} 这一档的释放余量不够,最后一帧会掉出布局"
            );
        }
    }
}
