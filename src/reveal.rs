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
    fn hide_delay(self) -> Duration {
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

/// 一个显隐区域的稳定身份与实时几何。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RevealSpec {
    key: &'static str,
    extent: f32,
    dimension: RevealDimension,
    /// 这一块区域用哪一档时长与缓动。**按位移量级挑,不按转场种类挑**:
    /// 让位块是 31px 级(`Timing::Spacer`),面板是几百像素级(`Timing::Panel`)。
    /// 开合与端点重定都读这一个值,所以同一块区域不会有两种手感。
    timing: Timing,
}

impl RevealSpec {
    pub(crate) fn new(
        key: &'static str,
        extent: f32,
        dimension: RevealDimension,
        timing: Timing,
    ) -> Self {
        Self {
            key,
            extent,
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
    fn animate(self, element: Div, spec: RevealSpec) -> AnimationElement<Div> {
        element.with_animation(
            anim_id(spec.key, self.epoch),
            self.timing.gpui_animation(),
            move |element, delta| {
                let size = px(self.size_at(delta, spec.extent));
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
    target: TargetState,
    occupancy: OccupancyState,
    direction: RevealDirection,
    epoch: usize,
    animation_from: f32,
    animation_started: Instant,
    /// 当前动画**自己**的数值端点(展开态 = 起始时的 extent,收回态 = 0)。
    ///
    /// 渲染仍读实时 `spec.extent`(拖拽期间宽度必须跟着鼠标走),所以这一份**只服务于
    /// 端点重定时「现在画面多宽」那次采样**:那时布局标志已经翻过、`spec.extent` 已是新值,
    /// 拿它去采样会把新宽度当成当前画面,动画起点等于新宽度——等于没动画。
    ///
    /// `None` = **从未跑过动画**(构造时就是展开态的 host):那种 host 的画面一直等于实时
    /// 端点,「原宽度」不可知,重定因此被拒(见 [`RevealController::retarget_at`])。
    animation_target: Option<f32>,
    /// 当前动画用哪一档时长与缓动,取自 host 的 [`RevealSpec::timing`]。**采样「现在画面
    /// 多宽」必须用它**,不然大位移那次续走会拿小位移的进度去算,起点算错。
    animation_timing: Timing,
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
    pub(crate) fn new<T>(target: TargetState, cx: &Context<T>) -> Self {
        Self::new_at(target, cx.background_executor().now())
    }

    fn new_at(target: TargetState, now: Instant) -> Self {
        let (occupancy, direction) = match target {
            TargetState::Closed => (OccupancyState::Released, RevealDirection::Closing),
            TargetState::Open => (OccupancyState::Occupied, RevealDirection::Opening),
        };
        Self {
            target,
            occupancy,
            direction,
            epoch: 0,
            animation_from: 0.,
            animation_started: now,
            animation_target: None,
            animation_timing: Timing::Spacer,
            release_due: None,
            release_task: None,
        }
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
        (self.occupancy_at(now) == OccupancyState::Occupied).then_some(RevealAnimation {
            direction: self.direction,
            epoch: self.epoch,
            from: self.animation_from,
            timing: self.animation_timing,
        })
    }

    fn set_target_at(
        &mut self,
        target: TargetState,
        extent: f32,
        timing: Timing,
        now: Instant,
    ) -> TargetChange {
        if self.target == target {
            return TargetChange::UNCHANGED;
        }

        self.animation_from = self.size_now(extent, now);
        self.animation_started = now;
        self.target = target;
        self.epoch += 1;
        // 时长与缓动按 host 那一档(见 [`Timing`])。
        self.animation_timing = timing;
        // 这一轮的数值端点:展开态朝 extent,收回态朝 0。
        self.animation_target = Some(match target {
            TargetState::Open => extent,
            TargetState::Closed => 0.,
        });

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
                let due_at = now + timing.hide_delay();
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
    /// 画面不在屏上(已释放)或意图已经是收回时不重定——那会把正在收窄的画面重新撑开。
    fn retarget_at(&mut self, extent: f32, timing: Timing, now: Instant) -> bool {
        if self.target != TargetState::Open || self.occupancy_at(now) == OccupancyState::Released {
            return false;
        }
        // 从未跑过动画的 host 画面一直等于实时端点,「原宽度」已不可知:不假装能续走。
        let Some(running_target) = self.animation_target else {
            return false;
        };

        // 用**当前动画自己的端点**采样现在画面多宽:此刻 `extent` 已是新值,拿它采样会
        // 把新宽度当成当前画面,起点就等于终点——动画静默失效。
        self.animation_from = self.size_now(running_target, now);
        self.animation_started = now;
        self.direction = RevealDirection::Opening;
        self.animation_target = Some(extent);
        // 与开合同一档:都是同一块区域的位移,换端点不该换手感。
        self.animation_timing = timing;
        // 递增 epoch 换一条动画身份,oneshot 才会重放(同 set_target_at)。
        self.epoch += 1;
        true
    }

    fn size_now(&self, extent: f32, now: Instant) -> f32 {
        if self.occupancy_at(now) == OccupancyState::Released {
            return 0.;
        }
        let elapsed = now.saturating_duration_since(self.animation_started);
        let t = (elapsed.as_secs_f32() / self.animation_timing.duration().as_secs_f32()).min(1.);
        lerp_size(
            self.direction,
            self.animation_from,
            self.animation_timing.sample(t),
            extent,
        )
    }
}

/// 显隐区域共用的接口：只提供控制器存放处与本实例的几何规格。
pub(crate) trait RevealHost: 'static {
    fn reveal_controller(&self) -> &RevealController;
    fn reveal_controller_mut(&mut self) -> &mut RevealController;
    fn reveal_spec(&self) -> RevealSpec;
}

/// 接受新的目标态。重复目标是 no-op；收回会在模块内部安排延迟释放。
pub(crate) fn set_target<T: RevealHost>(
    host: &mut T,
    target: TargetState,
    cx: &mut Context<T>,
) -> bool {
    let change = transition_at(host, target, cx.background_executor().now());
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
                if release_at(host, ticket, cx.background_executor().now()) {
                    cx.notify();
                }
            })
            .ok();
        });
        host.reveal_controller_mut().release_task = Some(task);
    }
    true
}

/// 宽度端点变了(进出全屏这类),让动画从当前画面重新走到 `extent`。
///
/// **端点由调用方交进来,不由本模块回读 host 的 `RevealSpec`。** 回读的话「什么时候读」
/// 就成了 interface 的一部分:调用方必须先翻自己的布局标志,写反了就读到旧宽度、起点等于
/// 终点——**动画静默不动,而 `epoch` 照旧递增、还发了 notify**(见
/// [`RevealController::retarget_at`])。写成参数之后,只要这个值本身与「当前是什么模式」
/// 无关(右侧面板的 `PanelLayout::width_in` 就是),先算后翻还是先翻后算都不影响结果;
/// 传错的症状也从「什么都不动」变成「动画走到错的宽度」——**看得见的失败好过静默的**。
///
/// 传进来的值必须等于你接下来 `reveal_spec()` 会报的宽度:渲染那一侧读的是实时
/// `RevealSpec::extent`,本模块只拿这个参数当**采样起点**的端点。两者在右侧面板里同源于
/// `PanelLayout::width_in` 一处,不会漂。
///
/// 只在**仍占着布局**且目标态仍是展开时生效;返回是否真的开了新一轮动画。
/// 调用方:面板的全屏切换。**拖拽调宽不许调这里**——跟手的宽度不能有缓动。
pub(crate) fn retarget_extent<T: RevealHost>(
    host: &mut T,
    extent: f32,
    cx: &mut Context<T>,
) -> bool {
    let changed = retarget_at(host, extent, cx.background_executor().now());
    if changed {
        cx.notify();
    }
    changed
}

/// 目标态。**不受释放到期影响,所以读它不需要时钟**——底栏按钮那类「反映用户意图」
/// 的调用方走这里,不必为了一个 bool 去取一次 now。
pub(crate) fn target<T: RevealHost>(host: &T) -> TargetState {
    host.reveal_controller().target
}
/// 是否仍占着界面空间(收回动画播完前算占着;时长按该 host 那一档)。
///
/// **要 `now`**:占用的释放同时由定时器与到期时刻两条路兑现(见
/// [`RevealController::release_due`]),少了时钟就只剩定时器那一条。
pub(crate) fn is_occupied<T: RevealHost>(host: &T, now: Instant) -> bool {
    host.reveal_controller().occupancy_at(now) == OccupancyState::Occupied
}

/// 现在画面多宽/多高,与 [`render`] 这一帧应用的是同一条采样。
///
/// 给「行里要给这块区域让出多少位置」这类读口用:调用方拿它去布局,取的就是**渲染中**
/// 的那个尺寸,两边不会各算一套。已释放时是 0。
///
/// 采样式子与渲染管线共用(见 [`RevealController::size_now`]),所以这里读到的值就是
/// 这一帧真正画出来的尺寸。
pub(crate) fn current_size<T: RevealHost>(host: &T, now: Instant) -> f32 {
    let spec = host.reveal_spec();
    host.reveal_controller().size_now(spec.extent, now)
}

/// 渲染仍占用空间的区域。尺寸、动画 id、缓动与开合方向全部由本模块应用。
/// `element` 延迟构造，已释放时不会徒然搭建整棵面板元素树。
pub(crate) fn render<T: RevealHost>(
    host: &T,
    now: Instant,
    element: impl FnOnce(&T) -> Div,
) -> AnyElement {
    let Some(animation) = host.reveal_controller().animation_at(now) else {
        return div().into_any_element();
    };
    let spec = host.reveal_spec();
    animation.animate(element(host), spec).into_any_element()
}

fn transition_at<T: RevealHost>(host: &mut T, target: TargetState, now: Instant) -> TargetChange {
    let spec = host.reveal_spec();
    host.reveal_controller_mut()
        .set_target_at(target, spec.extent, spec.timing, now)
}

fn retarget_at<T: RevealHost>(host: &mut T, extent: f32, now: Instant) -> bool {
    // 时长与缓动仍按 host 那一档取(那是 host 的属性);端点由调用方给。
    let timing = host.reveal_spec().timing;
    host.reveal_controller_mut()
        .retarget_at(extent, timing, now)
}

fn release_at<T: RevealHost>(host: &mut T, ticket: ReleaseTicket, now: Instant) -> bool {
    host.reveal_controller_mut().release_if_current(ticket, now)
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
            Self {
                reveal: RevealController::new_at(target, now),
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

        fn reveal_spec(&self) -> RevealSpec {
            // 测试宿主按**让位块**那一档跑:159/160ms 边界、150ms 字面契约那些测试量的
            // 就是这一档。面板那一档的时长由 `each_tempo_outlasts_its_own_animation` 守。
            RevealSpec::new(
                "test-reveal",
                self.extent,
                RevealDimension::Width,
                Timing::Spacer,
            )
        }
    }

    /// 测试宿主(让位块那一档)的一轮收回时长:150ms 动画 + 10ms 余量。
    const HIDE_DELAY: Duration = Duration::from_millis(160);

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
        assert!(is_occupied(&host, almost));
        assert!(release_at(&mut host, ticket, now + HIDE_DELAY));
        assert!(!is_occupied(&host, now + HIDE_DELAY));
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
        assert_eq!(target(&host), TargetState::Closed);
        assert!(is_occupied(&host, between));
        assert!(!release_at(&mut host, old_ticket, between));
        assert!(is_occupied(&host, between));
        assert!(release_at(&mut host, current_ticket, both_due));
        assert!(!is_occupied(&host, both_due));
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

        // 换端点(生产里是全屏标志翻转),再重定。**端点由参数给**;`host.extent` 是渲染
        // 那一侧读的 spec,一起改才与生产同形。
        host.extent = 200.;
        assert!(
            retarget_at(&mut host, 200., settled),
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
        assert!(retarget_at(&mut host, 31., settled + ANIMATION_DURATION));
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

    /// **端点以参数为准,不以 host 的 `RevealSpec` 为准。**
    ///
    /// 这是「接口不再要求调用方按顺序写」的落点:传进来的值记进 `animation_target`,
    /// 下一轮重定的采样起点由它算。若本模块回头去读 host 的 spec(旧写法),下面这条会
    /// 记成 31(host 仍是旧宽度)——**那正是「先算后翻」变成静默空动画的机制**。
    #[test]
    fn retargeting_takes_its_endpoint_from_the_argument() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);
        transition_at(&mut host, TargetState::Open, now);
        let settled = now + ANIMATION_DURATION;

        // 故意**不改** `host.extent`:端点只从参数来。
        assert!(retarget_at(&mut host, 200., settled));
        assert_eq!(
            host.reveal_controller().animation_target,
            Some(200.),
            "端点必须取自参数,而不是 host 报出来的 spec.extent"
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
        assert!(retarget_at(&mut host, 500., now + ANIMATION_DURATION));

        assert_eq!(target(&host), TargetState::Open, "重定不该改目标态");
        assert!(
            is_occupied(&host, now + ANIMATION_DURATION),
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

    /// 构造时就是展开态、从没跑过动画的 host:画面一直等于实时端点,「原宽度」不可知,
    /// 重定必须被拒——而不是从 0 放一段假动画。
    #[test]
    fn retargeting_is_refused_when_no_animation_has_ever_run() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        host.extent = 400.;
        assert!(!retarget_at(&mut host, 400., now + ANIMATION_DURATION));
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
            is_occupied(&host, now + HIDE_DELAY - Duration::from_millis(1)),
            "160ms 内仍须占布局,否则收回的最后一帧会被挤掉"
        );
        assert!(
            !is_occupied(&host, now + HIDE_DELAY),
            "到期即算释放:占用不能押在定时器 task 上"
        );
        assert!(
            !is_occupied(&host, now + Duration::from_secs(60)),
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
            is_occupied(&host, close_at + HIDE_DELAY),
            "已经反向展开了,旧的到期时刻不能把占用判掉"
        );

        let close_again_at = reopen_at + Duration::from_millis(30);
        transition_at(&mut host, TargetState::Closed, close_again_at);
        assert!(is_occupied(
            &host,
            close_again_at + HIDE_DELAY - Duration::from_millis(1)
        ));
        assert!(
            !is_occupied(&host, close_again_at + HIDE_DELAY),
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
            assert!(is_occupied(&host, t), "展开态在 +{after}ms 被判成已释放");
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
