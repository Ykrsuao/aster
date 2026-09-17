use std::{cell::Cell, rc::Rc, time::Duration};

use futures::{FutureExt as _, StreamExt as _};
use gpui::{
    div, px, size, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, TestAppContext, VisualTestContext, Window,
};

use super::{
    is_occupied, render, set_target, target, RevealController, RevealDimension, RevealHost,
    RevealSpec, TargetState,
};

struct Host {
    reveal: RevealController,
    renders: Rc<Cell<usize>>,
}

impl RevealHost for Host {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_spec(&self) -> RevealSpec {
        RevealSpec::new("lifecycle-test", 31., RevealDimension::Width)
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.renders.set(self.renders.get() + 1);
        div().size_full().flex().items_start().child(render(
            self,
            cx.background_executor().now(),
            |_| {
                div()
                    .debug_selector(|| "revealed".into())
                    .h(px(20.))
                    .flex_none()
            },
        ))
    }
}

fn mounted(
    initial: TargetState,
    cx: &mut TestAppContext,
) -> (Entity<Host>, VisualTestContext, Rc<Cell<usize>>) {
    let renders = Rc::new(Cell::new(0));
    let window = cx.open_window(size(px(100.), px(100.)), {
        let renders = renders.clone();
        move |_, cx| Host {
            reveal: RevealController::new(initial, cx),
            renders,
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

#[gpui::test]
fn opening_acquires_occupancy_and_redraws_immediately(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Closed, cx);
    let mut notifications = cx.notifications(&host);
    assert_eq!(
        host.read_with(cx, |host, _| target(host)),
        TargetState::Closed
    );
    assert!(!host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert!(visual.debug_bounds("revealed").is_none());
    let closed_renders = renders.get();

    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(
        host.read_with(cx, |host, _| target(host)),
        TargetState::Open
    );
    assert!(host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert!(renders.get() > closed_renders);
    assert!(visual.debug_bounds("revealed").is_some());

    advance(cx, 500);
    assert!(host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn closing_releases_occupancy_and_redraws_at_160ms(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Open, cx);
    let mut notifications = cx.notifications(&host);
    assert_eq!(
        host.read_with(cx, |host, _| target(host)),
        TargetState::Open
    );
    assert!(host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert!(visual.debug_bounds("revealed").is_some());

    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(
        host.read_with(cx, |host, _| target(host)),
        TargetState::Closed
    );
    let closing_renders = renders.get();

    advance(cx, 159);
    assert!(host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closing_renders);
    assert!(visual.debug_bounds("revealed").is_some());

    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    // 先观察自动重绘,再查询布局;测试不靠 draw/refresh 或鼠标事件触发最后一帧。
    assert!(renders.get() > closing_renders);
    assert!(visual.debug_bounds("revealed").is_none());
    assert!(!host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn a_delayed_release_task_keeps_the_original_deadline(cx: &mut TestAppContext) {
    for dispatch_delay in [80, 200] {
        let (host, mut visual, renders) = mounted(TargetState::Open, cx);
        let mut notifications = cx.notifications(&host);
        assert!(host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        let closing_renders = renders.get();

        // 收回已接受,但先不轮询刚创建的任务;模拟前台执行器稍后才调度到它。
        advance(cx, dispatch_delay);
        if dispatch_delay < 160 {
            assert_eq!(notifications.next().now_or_never(), None);
            assert!(host.read_with(cx, |host, cx| {
                is_occupied(host, cx.background_executor().now())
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
            is_occupied(host, cx.background_executor().now())
        }));
    }
}

#[gpui::test]
fn repeating_a_target_neither_notifies_nor_restarts_release(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Closed, cx);
    let mut notifications = cx.notifications(&host);
    let closed_renders = renders.get();
    assert!(!host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closed_renders);

    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 20);
    let open_renders = renders.get();
    assert!(!host.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), open_renders);

    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 80);
    let closing_renders = renders.get();
    assert!(!host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(renders.get(), closing_renders);

    advance(cx, 79);
    assert!(host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert_eq!(notifications.next().now_or_never(), None);
    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(visual.debug_bounds("revealed").is_none());
}

#[gpui::test]
fn reopening_cancels_the_previous_scheduled_release(cx: &mut TestAppContext) {
    let (host, mut visual, renders) = mounted(TargetState::Open, cx);
    let mut notifications = cx.notifications(&host);
    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 40);
    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    let reopened_renders = renders.get();

    for elapsed in [120, 1000] {
        advance(cx, elapsed);
        assert_eq!(
            host.read_with(cx, |host, _| target(host)),
            TargetState::Open
        );
        assert!(host.read_with(cx, |host, cx| {
            is_occupied(host, cx.background_executor().now())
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
        assert!(host.update(cx, |host, cx| set_target(host, next, cx)));
        cx.run_until_parked();
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        advance(cx, 40);
    }
    assert!(host.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    let closing_renders = renders.get();

    for elapsed in [80, 79] {
        advance(cx, elapsed);
        assert!(host.read_with(cx, |host, cx| {
            is_occupied(host, cx.background_executor().now())
        }));
        assert_eq!(notifications.next().now_or_never(), None);
        assert_eq!(renders.get(), closing_renders);
        assert!(visual.debug_bounds("revealed").is_some());
    }
    advance(cx, 1);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(renders.get() > closing_renders);
    assert!(visual.debug_bounds("revealed").is_none());
    assert!(!host.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
}

#[gpui::test]
fn independent_hosts_keep_their_own_scheduled_releases(cx: &mut TestAppContext) {
    let (left, mut left_visual, _) = mounted(TargetState::Open, cx);
    let (right, mut right_visual, _) = mounted(TargetState::Closed, cx);
    let mut left_notifications = cx.notifications(&left);
    let mut right_notifications = cx.notifications(&right);

    assert!(right.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));
    assert!(left.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(left_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 20);
    assert!(right.update(cx, |host, cx| set_target(host, TargetState::Closed, cx)));
    cx.run_until_parked();
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 20);
    assert!(right.update(cx, |host, cx| set_target(host, TargetState::Open, cx)));
    cx.run_until_parked();
    assert_eq!(right_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 120);
    assert_eq!(left_notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(right_notifications.next().now_or_never(), None);
    assert_eq!(
        left.read_with(cx, |host, _| target(host)),
        TargetState::Closed
    );
    assert!(!left.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert_eq!(
        right.read_with(cx, |host, _| target(host)),
        TargetState::Open
    );
    assert!(right.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
    assert!(left_visual.debug_bounds("revealed").is_none());
    assert!(right_visual.debug_bounds("revealed").is_some());

    advance(cx, 20);
    assert_eq!(left_notifications.next().now_or_never(), None);
    assert_eq!(right_notifications.next().now_or_never(), None);
    assert!(right.read_with(cx, |host, cx| is_occupied(
        host,
        cx.background_executor().now()
    )));
}
