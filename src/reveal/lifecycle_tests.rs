use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use futures::{FutureExt as _, StreamExt as _};
use gpui::{
    div, px, size, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window,
};

// 只留 `render` 这个渲染交接是自由函数;其余操作都是 `RevealHost` 的方法,
// **测试与生产穿过同一个 seam**(见 `RevealHost` 的文档)。
use super::{
    render, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};

struct Host {
    reveal: RevealController,
    renders: Rc<Cell<usize>>,
    extent: f32,
}

impl RevealHost for Host {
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

impl Host {
    /// 按给定时刻采样;已释放时为 0。
    fn current_size(&self, now: Instant) -> f32 {
        self.reveal.size_now(self.extent, now)
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div()
            .size_full()
            .flex()
            .items_start()
            .child(render(self, window, cx, |_| {
                div()
                    .debug_selector(|| "revealed".into())
                    .h(px(20.))
                    .flex_none()
            }))
    }
}

/// 挂载后的宿主实体、可视上下文与重绘计数。
type Mounted = (Entity<Host>, VisualTestContext, Rc<Cell<usize>>);

fn mounted(initial: TargetState, cx: &mut TestAppContext) -> Mounted {
    // 默认保留让位块档，既有 159/160ms 调度测试继续沿用这个时长。
    mounted_with_timing(initial, 31., Timing::Spacer, cx)
}

fn mounted_with_timing(
    initial: TargetState,
    extent: f32,
    timing: Timing,
    cx: &mut TestAppContext,
) -> Mounted {
    let renders = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(100.), px(100.)), {
        let renders = renders.clone();
        move |_, cx| Host {
            reveal: RevealController::new(
                RevealSpec::new("lifecycle-test", RevealDimension::Width, timing),
                initial,
                cx,
            ),
            renders,
            extent,
        }
    });
    let host = window.root(cx).unwrap();
    cx.run_until_parked();
    (
        host,
        VisualTestContext::from_window(window.into(), cx),
        renders,
    )
}

fn advance(cx: &TestAppContext, milliseconds: u64) {
    // executor.advance_clock 会先运行排队任务;这里只走时,再显式调度就绪任务。
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

/// 减少动态效果时，尺寸查询、实际绘制与占用释放必须在同一次开合里一致。
#[gpui::test]
fn reduced_motion_aligns_the_rendered_size_and_occupancy(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let (host, mut visual, _) = mounted(TargetState::Closed, cx);

    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    let rendered = visual
        .debug_bounds("revealed")
        .expect("减少动态效果时，展开应立即进入布局")
        .size
        .width;
    assert_eq!(rendered, px(31.), "展开应立即画到完整宽度");
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        31.,
        "尺寸查询必须与立即展开的画面一致"
    );
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));

    host.update(cx, |host, cx| host.close(cx));
    assert!(
        !host.read_with(cx, |host, cx| host
            .is_occupied(cx.background_executor().now())),
        "减少动态效果时，收回应立即释放占用"
    );
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        0.,
        "立即收回后，尺寸查询应归零"
    );
    assert!(
        visual.debug_bounds("revealed").is_none(),
        "立即收回应退出布局"
    );
}

/// 普通动画只推进测试时钟与实际帧；中途尺寸和终点都不能依赖真实等待。
#[gpui::test]
fn virtual_frames_align_normal_motion_size_and_stop_at_the_endpoint(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let (host, mut visual, _) = mounted_with_timing(TargetState::Closed, 80., Timing::Panel, cx);
    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));

    advance(cx, 200);
    assert!(
        visual.update(|window, cx| window.simulate_next_frame(cx)) > 0,
        "进行中的动画应已安排下一帧"
    );
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        40.,
        "400ms 面板动画在 200ms 应恰好展开一半"
    );
    assert_eq!(
        visual.debug_bounds("revealed").unwrap().size.width,
        px(40.),
        "虚拟时间推进到一半时，实际绘制也必须展开一半"
    );

    advance(cx, 200);
    assert!(visual.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        80.
    );
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(80.));
    assert_eq!(
        visual.update(|window, cx| window.simulate_next_frame(cx)),
        0,
        "到达终点后不应继续安排动画帧"
    );
}

/// 普通动画下展开到一半:400ms 面板档走到 200ms,画面 40px。
fn opening_halfway(cx: &mut TestAppContext) -> (Entity<Host>, VisualTestContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let (host, mut visual, _) = mounted_with_timing(TargetState::Closed, 80., Timing::Panel, cx);
    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    advance(cx, 200);
    assert!(visual.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(40.));
    (host, visual)
}

/// 展开途中切到减少动态效果要落定当前意图:立即画到完整宽度。
#[gpui::test]
fn reducing_motion_mid_opening_draws_the_full_extent_at_once(cx: &mut TestAppContext) {
    let (host, mut visual) = opening_halfway(cx);

    // 只改变公开设置，由它触发刷新；不手动 draw 来替生产代码补通知。
    cx.update(|cx| cx.set_reduce_motion(true));
    assert_eq!(
        visual.debug_bounds("revealed").unwrap().size.width,
        px(80.),
        "展开途中减少动态效果应立即显示完整宽度"
    );
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        80.
    );
}

/// 恢复动画不能让被减少动效落定的旧转场重新开始;之后的收回照常按普通动画走。
#[gpui::test]
fn restoring_motion_does_not_revive_the_settled_transition(cx: &mut TestAppContext) {
    let (host, mut visual) = opening_halfway(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(80.));

    cx.update(|cx| cx.set_reduce_motion(false));
    assert_eq!(
        visual.debug_bounds("revealed").unwrap().size.width,
        px(80.),
        "恢复动画的第一帧仍应停在落定的宽度"
    );
    // 已经排队的旧帧可以兑现，但不能重新起播或继续安排动画帧。
    visual.update(|window, cx| window.simulate_next_frame(cx));
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(80.));
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        80.,
        "恢复动画不能复活旧转场"
    );
    assert_eq!(
        visual.update(|window, cx| window.simulate_next_frame(cx)),
        0,
        "恢复动画后静止的面板不应续排动画帧"
    );

    // 收回从落定的 80 起播,走到一半是 40。
    host.update(cx, |host, cx| host.close(cx));
    advance(cx, 200);
    assert!(visual.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(40.));
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        40.
    );
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
}

/// 收回途中切到减少动态效果:立即退出布局,占用同步释放。
#[gpui::test]
fn reducing_motion_mid_closing_leaves_the_layout_at_once(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let (host, mut visual, _) = mounted_with_timing(TargetState::Open, 60., Timing::Panel, cx);
    host.update(cx, |host, cx| host.close(cx));
    advance(cx, 200);
    assert!(visual.update(|window, cx| window.simulate_next_frame(cx)) > 0);
    assert_eq!(visual.debug_bounds("revealed").unwrap().size.width, px(30.));
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));

    cx.update(|cx| cx.set_reduce_motion(true));
    assert!(
        visual.debug_bounds("revealed").is_none(),
        "收回途中减少动态效果应立即退出布局"
    );
    assert!(
        !host.read_with(cx, |host, cx| host
            .is_occupied(cx.background_executor().now())),
        "立即退出布局时必须同步释放占用"
    );
    assert_eq!(
        host.read_with(cx, |host, cx| host
            .current_size(cx.background_executor().now())),
        0.
    );
}

#[gpui::test]
fn opening_acquires_occupancy_and_redraws_immediately(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Closed, cx);
    let mut notifications = cx.notifications(&host);
    assert_eq!(
        host.read_with(cx, |host, _| host.target()),
        TargetState::Closed
    );
    assert!(!host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert!(visual.debug_bounds("revealed").is_none());
    let closed_renders = renders.get();

    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(
        host.read_with(cx, |host, _| host.target()),
        TargetState::Open
    );
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert!(renders.get() > closed_renders);
    assert!(visual.debug_bounds("revealed").is_some());

    advance(cx, 500);
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn closing_releases_occupancy_and_redraws_at_160ms(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Open, cx);
    let mut notifications = cx.notifications(&host);
    assert_eq!(
        host.read_with(cx, |host, _| host.target()),
        TargetState::Open
    );
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert!(visual.debug_bounds("revealed").is_some());

    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(
        host.read_with(cx, |host, _| host.target()),
        TargetState::Closed
    );
    let closing_renders = renders.get();

    advance(cx, 159);
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closing_renders);
    assert!(visual.debug_bounds("revealed").is_some());

    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    // 先观察自动重绘,再查询布局;测试不靠 draw/refresh 或鼠标事件触发最后一帧。
    assert!(renders.get() > closing_renders);
    assert!(visual.debug_bounds("revealed").is_none());
    assert!(!host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn a_delayed_release_task_keeps_the_original_deadline(cx: &mut TestAppContext) {
    for dispatch_delay in [80, 200] {
        let (host, mut visual, renders) = mounted(TargetState::Open, cx);
        let mut notifications = cx.notifications(&host);
        assert!(host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        let closing_renders = renders.get();

        // 收回已接受,但先不轮询刚创建的任务;模拟前台执行器稍后才调度到它。
        advance(cx, dispatch_delay);
        if dispatch_delay < 160 {
            assert_eq!(notifications.next().now_or_never(), None);
            assert!(host.read_with(cx, |host, cx| {
                host.is_occupied(cx.background_executor().now())
            }));
            advance(cx, 160 - dispatch_delay);
        }

        assert_eq!(
            notifications.next().now_or_never(),
            Some(Some(())),
            "晚调度 {dispatch_delay}ms 不该把释放时刻再往后推 160ms"
        );
        assert!(renders.get() > closing_renders);
        assert!(visual.debug_bounds("revealed").is_none());
        assert!(!host.read_with(cx, |host, cx| {
            host.is_occupied(cx.background_executor().now())
        }));
    }
}

#[gpui::test]
fn repeating_a_target_neither_notifies_nor_restarts_release(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Closed, cx);
    let mut notifications = cx.notifications(&host);
    let closed_renders = renders.get();
    assert!(!host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closed_renders);

    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 20);
    let open_renders = renders.get();
    assert!(!host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), open_renders);

    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 80);
    let closing_renders = renders.get();
    assert!(!host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closing_renders);

    advance(cx, 79);
    assert!(host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert_eq!(notifications.next().now_or_never(), None);
    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(visual.debug_bounds("revealed").is_none());
}

#[gpui::test]
fn reopening_cancels_the_previous_scheduled_release(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Open, cx);
    let mut notifications = cx.notifications(&host);
    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 40);
    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    let reopened_renders = renders.get();

    for elapsed in [120, 1000] {
        advance(cx, elapsed);
        assert_eq!(
            host.read_with(cx, |host, _| host.target()),
            TargetState::Open
        );
        assert!(host.read_with(cx, |host, cx| {
            host.is_occupied(cx.background_executor().now())
        }));
        assert_eq!(notifications.next().now_or_never(), None);
        assert_eq!(renders.get(), reopened_renders);
        assert!(visual.debug_bounds("revealed").is_some());
    }
}

#[gpui::test]
fn close_open_close_releases_only_at_the_latest_deadline(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Open, cx);
    let mut notifications = cx.notifications(&host);
    // 0ms 收回、40ms 展开、80ms 再收回:旧到期点 160ms,本轮到期点 240ms。
    for next in [TargetState::Closed, TargetState::Open] {
        assert!(host.update(cx, |host, cx| host.set_target(next, cx)));
        cx.run_until_parked();
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        advance(cx, 40);
    }
    assert!(host.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    let closing_renders = renders.get();

    for elapsed in [80, 79] {
        advance(cx, elapsed);
        assert!(host.read_with(cx, |host, cx| {
            host.is_occupied(cx.background_executor().now())
        }));
        assert_eq!(notifications.next().now_or_never(), None);
        assert_eq!(renders.get(), closing_renders);
        assert!(visual.debug_bounds("revealed").is_some());
    }
    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(renders.get() > closing_renders);
    assert!(visual.debug_bounds("revealed").is_none());
    assert!(!host.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
}

#[gpui::test]
fn independent_hosts_keep_their_own_scheduled_releases(cx: &mut TestAppContext) {
    let (left, mut left_visual, _) = mounted(TargetState::Open, cx);
    let (right, mut right_visual, _) = mounted(TargetState::Closed, cx);
    let mut left_notifications = cx.notifications(&left);
    let mut right_notifications = cx.notifications(&right);

    assert!(right.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));
    assert!(left.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(left_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 20);
    assert!(right.update(cx, |host, cx| host.set_target(TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 20);
    assert!(right.update(cx, |host, cx| host.set_target(TargetState::Open, cx)));
    cx.run_until_parked();
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 120);
    assert_eq!(left_notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(right_notifications.next().now_or_never(), None);
    assert_eq!(
        left.read_with(cx, |host, _| host.target()),
        TargetState::Closed
    );
    assert!(!left.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert_eq!(
        right.read_with(cx, |host, _| host.target()),
        TargetState::Open
    );
    assert!(right.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
    assert!(left_visual.debug_bounds("revealed").is_none());
    assert!(right_visual.debug_bounds("revealed").is_some());

    advance(cx, 20);
    assert_eq!(left_notifications.next().now_or_never(), None);
    assert_eq!(right_notifications.next().now_or_never(), None);
    assert!(right.read_with(cx, |host, cx| host
        .is_occupied(cx.background_executor().now())));
}
