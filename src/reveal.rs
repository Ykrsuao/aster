use std::time::{Duration, Instant};

use gpui::{
    div, ease_out_quint, px, Animation, AnimationElement, AnimationExt, AnyElement, Context, Div,
    IntoElement, Styled, Task,
};

/// 开合动画时长。渲染、反向续走与卸载余量都从本模块取同一份值。
const ANIMATION_DURATION: Duration = Duration::from_millis(150);
/// 收回完整结束后才释放占用；比动画多 10ms，确保最后一帧仍在布局里。
const HIDE_DELAY: Duration = Duration::from_millis(160);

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
}

impl RevealSpec {
    pub(crate) fn new(key: &'static str, extent: f32, dimension: RevealDimension) -> Self {
        Self {
            key,
            extent,
            dimension,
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
}

impl RevealAnimation {
    fn animate(self, element: Div, spec: RevealSpec) -> AnimationElement<Div> {
        element.with_animation(
            anim_id(spec.key, self.epoch),
            Animation::new(ANIMATION_DURATION).with_easing(ease_out_quint()),
            move |element, delta| {
                let size = px(self.size_at(delta, spec.extent));
                match spec.dimension {
                    RevealDimension::Width => element.w(size),
                    RevealDimension::Height => element.h(size),
                }
            },
        )
    }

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
        })
    }

    fn set_target_at(&mut self, target: TargetState, extent: f32, now: Instant) -> TargetChange {
        if self.target == target {
            return TargetChange::UNCHANGED;
        }

        self.animation_from = self.size_now(extent, now);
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
                // 收回开始只改变目标；占用保留到 160ms 后,由票据或到期时刻兑现。
                self.direction = RevealDirection::Closing;
                let due_at = now + HIDE_DELAY;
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

    fn size_now(&self, extent: f32, now: Instant) -> f32 {
        if self.occupancy_at(now) == OccupancyState::Released {
            return 0.;
        }
        let elapsed = now.saturating_duration_since(self.animation_started);
        let t = (elapsed.as_secs_f32() / ANIMATION_DURATION.as_secs_f32()).min(1.);
        lerp_size(
            self.direction,
            self.animation_from,
            ease_out_quint_copy(t),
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
            cx.background_executor().timer(HIDE_DELAY).await;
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

/// 目标态。**不受释放到期影响,所以读它不需要时钟**——底栏按钮那类「反映用户意图」
/// 的调用方走这里,不必为了一个 bool 去取一次 now。
pub(crate) fn target<T: RevealHost>(host: &T) -> TargetState {
    host.reveal_controller().target
}

/// 是否仍占着界面空间(收回动画的 160ms 内算占着)。
///
/// **要 `now`**:占用的释放同时由定时器与到期时刻两条路兑现(见
/// [`RevealController::release_due`]),少了时钟就只剩定时器那一条。
pub(crate) fn is_occupied<T: RevealHost>(host: &T, now: Instant) -> bool {
    host.reveal_controller().occupancy_at(now) == OccupancyState::Occupied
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
    let extent = host.reveal_spec().extent;
    host.reveal_controller_mut()
        .set_target_at(target, extent, now)
}

fn release_at<T: RevealHost>(host: &mut T, ticket: ReleaseTicket, now: Instant) -> bool {
    host.reveal_controller_mut().release_if_current(ticket, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_EXTENT: f32 = 31.;

    struct TestHost {
        reveal: RevealController,
    }

    impl TestHost {
        fn new(target: TargetState, now: Instant) -> Self {
            Self {
                reveal: RevealController::new_at(target, now),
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
            RevealSpec::new("test-reveal", TEST_EXTENT, RevealDimension::Width)
        }
    }

    #[test]
    fn initial_target_derives_the_matching_occupancy() {
        let now = Instant::now();
        let closed = TestHost::new(TargetState::Closed, now);
        let open = TestHost::new(TargetState::Open, now);

        assert_eq!(target(&closed), TargetState::Closed);
        assert!(!is_occupied(&closed, now));
        assert_eq!(target(&open), TargetState::Open);
        assert!(is_occupied(&open, now));
    }

    #[test]
    fn opening_acquires_occupancy_as_soon_as_the_target_changes() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);

        let change = transition_at(&mut host, TargetState::Open, now);

        assert!(change.changed);
        assert!(change.release_ticket.is_none());
        assert_eq!(target(&host), TargetState::Open);
        assert!(is_occupied(&host, now));
    }

    #[test]
    fn independent_panels_keep_their_own_targets_and_release_tickets() {
        let now = Instant::now();
        let mut left = TestHost::new(TargetState::Open, now);
        let mut right = TestHost::new(TargetState::Closed, now);

        transition_at(&mut right, TargetState::Open, now);
        let left_ticket = transition_at(
            &mut left,
            TargetState::Closed,
            now + Duration::from_millis(20),
        )
        .release_ticket
        .unwrap();
        let right_ticket = transition_at(
            &mut right,
            TargetState::Closed,
            now + Duration::from_millis(40),
        )
        .release_ticket
        .unwrap();
        transition_at(
            &mut right,
            TargetState::Open,
            now + Duration::from_millis(60),
        );

        let settled = now + Duration::from_millis(200);
        assert!(release_at(&mut left, left_ticket, settled));
        assert!(!release_at(&mut right, right_ticket, settled));
        assert_eq!(target(&left), TargetState::Closed);
        assert!(!is_occupied(&left, settled));
        assert_eq!(target(&right), TargetState::Open);
        assert!(is_occupied(&right, settled));
    }

    #[test]
    fn closing_changes_target_now_but_releases_only_when_the_ticket_is_due() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let ticket = transition_at(&mut host, TargetState::Closed, now)
            .release_ticket
            .unwrap();

        let almost = now + HIDE_DELAY - Duration::from_millis(1);
        assert_eq!(ticket.due_at, now + Duration::from_millis(160));
        assert_eq!(target(&host), TargetState::Closed);
        assert!(is_occupied(&host, now));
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

    #[test]
    fn animation_directions_end_at_their_declared_targets() {
        let opening = RevealAnimation {
            direction: RevealDirection::Opening,
            epoch: 1,
            from: 7.,
        };
        let closing = RevealAnimation {
            direction: RevealDirection::Closing,
            epoch: 2,
            from: 19.,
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

    #[test]
    fn the_hide_delay_outlasts_the_animation() {
        assert_eq!(ANIMATION_DURATION, Duration::from_millis(150));
        assert_eq!(HIDE_DELAY, Duration::from_millis(160));
        assert!(HIDE_DELAY > ANIMATION_DURATION);
    }
}
