use std::time::{Duration, Instant};

use gpui::{
    div, ease_out_quint, px, Animation, AnimationElement, AnimationExt, AnyElement, Context, Div,
    IntoElement, Styled,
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

/// 调用方能观察到的显隐状态。目标态与占用态刻意分开，避免 `Closing` 被误读。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct RevealStatus {
    target: TargetState,
    occupancy: OccupancyState,
}

impl RevealStatus {
    pub(crate) fn target(self) -> TargetState {
        self.target
    }

    pub(crate) fn is_occupied(self) -> bool {
        self.occupancy == OccupancyState::Occupied
    }
}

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
        }
    }

    fn status(&self) -> RevealStatus {
        RevealStatus {
            target: self.target,
            occupancy: self.occupancy,
        }
    }

    fn animation(&self) -> Option<RevealAnimation> {
        (self.occupancy == OccupancyState::Occupied).then_some(RevealAnimation {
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
                TargetChange::changed(None)
            }
            TargetState::Closed => {
                // 收回开始只改变目标；占用一直保留到当前票据在 160ms 后兑现。
                self.direction = RevealDirection::Closing;
                TargetChange::changed(Some(ReleaseTicket {
                    epoch: self.epoch,
                    due_at: now + HIDE_DELAY,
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
        true
    }

    fn size_now(&self, extent: f32, now: Instant) -> f32 {
        if self.occupancy == OccupancyState::Released {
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

/// 两个 adapter 共用的真实 seam：只提供控制器存放处与本实例的几何规格。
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
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HIDE_DELAY).await;
            this.update(cx, |host, cx| {
                if release_at(host, ticket, cx.background_executor().now()) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
    true
}

/// 读取目标态与占用态；调用方不接触内部转场阶段或票据。
pub(crate) fn status<T: RevealHost>(host: &T) -> RevealStatus {
    host.reveal_controller().status()
}

/// 渲染仍占用空间的区域。尺寸、动画 id、缓动与开合方向全部由本模块应用。
/// `element` 延迟构造，已释放时不会徒然搭建整棵面板元素树。
pub(crate) fn render<T: RevealHost>(host: &T, element: impl FnOnce(&T) -> Div) -> AnyElement {
    let Some(animation) = host.reveal_controller().animation() else {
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

        assert_eq!(status(&closed).target(), TargetState::Closed);
        assert!(!status(&closed).is_occupied());
        assert_eq!(status(&open).target(), TargetState::Open);
        assert!(status(&open).is_occupied());
    }

    #[test]
    fn opening_acquires_occupancy_as_soon_as_the_target_changes() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Closed, now);

        let change = transition_at(&mut host, TargetState::Open, now);

        assert!(change.changed);
        assert!(change.release_ticket.is_none());
        assert_eq!(status(&host).target(), TargetState::Open);
        assert!(status(&host).is_occupied());
    }

    #[test]
    fn closing_changes_target_now_but_releases_only_when_the_ticket_is_due() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let ticket = transition_at(&mut host, TargetState::Closed, now)
            .release_ticket
            .unwrap();

        assert_eq!(ticket.due_at, now + Duration::from_millis(160));
        assert_eq!(status(&host).target(), TargetState::Closed);
        assert!(status(&host).is_occupied());
        assert!(!release_at(
            &mut host,
            ticket,
            now + HIDE_DELAY - Duration::from_millis(1)
        ));
        assert!(status(&host).is_occupied());
        assert!(release_at(&mut host, ticket, now + HIDE_DELAY));
        assert!(!status(&host).is_occupied());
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

        let both_due = now + Duration::from_millis(180);
        assert_eq!(status(&host).target(), TargetState::Closed);
        assert!(status(&host).is_occupied());
        assert!(!release_at(&mut host, old_ticket, both_due));
        assert!(status(&host).is_occupied());
        assert!(release_at(&mut host, current_ticket, both_due));
        assert!(!status(&host).is_occupied());
    }

    #[test]
    fn reversing_direction_continues_from_the_current_extent() {
        let now = Instant::now();
        let mut host = TestHost::new(TargetState::Open, now);
        let close_at = now + ANIMATION_DURATION;
        transition_at(&mut host, TargetState::Closed, close_at);

        let reopen_at = close_at + ANIMATION_DURATION / 2;
        let closing = host.reveal_controller().animation().unwrap();
        let current = closing.size_at(ease_out_quint_copy(0.5), TEST_EXTENT);
        transition_at(&mut host, TargetState::Open, reopen_at);
        let reopening = host.reveal_controller().animation().unwrap();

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
        let opening = host.reveal_controller().animation().unwrap();

        assert!(
            !transition_at(
                &mut host,
                TargetState::Open,
                now + Duration::from_millis(10)
            )
            .changed
        );
        assert_eq!(host.reveal_controller().animation().unwrap(), opening);

        assert!(
            transition_at(
                &mut host,
                TargetState::Closed,
                now + Duration::from_millis(20)
            )
            .changed
        );
        let closing = host.reveal_controller().animation().unwrap();
        assert!(closing.epoch > opening.epoch);
        assert!(
            !transition_at(
                &mut host,
                TargetState::Closed,
                now + Duration::from_millis(30)
            )
            .changed
        );
        assert_eq!(host.reveal_controller().animation().unwrap(), closing);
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

    #[test]
    fn the_hide_delay_outlasts_the_animation() {
        assert_eq!(ANIMATION_DURATION, Duration::from_millis(150));
        assert_eq!(HIDE_DELAY, Duration::from_millis(160));
        assert!(HIDE_DELAY > ANIMATION_DURATION);
    }
}
