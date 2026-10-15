//! 一轮播放的真实调度：只经播放入口、通知和实际重播观察，不手工兑现收尾票据。

use std::time::Duration;

use futures::{FutureExt as _, StreamExt as _};
use gpui::{
    div, point, px, size, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    Modifiers, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window,
};

use super::{play_once, RowIcon, RowMotion};
use crate::assets::icons;

fn search_icon() -> RowIcon {
    RowIcon::HandleFlip {
        handle: icons::SEARCH_HANDLE,
        lens: icons::SEARCH_LENS,
    }
}

#[derive(Default)]
struct Host {
    motions: [RowMotion; 2],
    trigger_visible: bool,
}

impl Host {
    fn request(&mut self, slot: usize, cx: &mut Context<Self>) {
        play_once(self, search_icon(), move |host| &mut host.motions[slot], cx);
    }
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        div()
            .size_full()
            .flex()
            .items_start()
            .children(self.trigger_visible.then(|| {
                div()
                    .id("motion-trigger")
                    .debug_selector(|| "motion-trigger".into())
                    .m(px(20.))
                    .size(px(20.))
                    .on_hover(move |hovered, _, cx| {
                        if *hovered {
                            entity.update(cx, |host, cx| host.request(0, cx));
                        }
                    })
            }))
    }
}

fn request_slot(host: &Entity<Host>, slot: usize, cx: &mut TestAppContext) {
    host.update(cx, |host, cx| host.request(slot, cx));
    // 先让真实异步任务登记定时器，后续才按该次等待推进虚拟时钟。
    cx.run_until_parked();
}

fn request_bare(host: &Entity<RowMotion>, cx: &mut TestAppContext) {
    host.update(cx, |motion, cx| {
        play_once(motion, search_icon(), |motion| motion, cx);
    });
    cx.run_until_parked();
}

fn advance(cx: &TestAppContext, milliseconds: u64) {
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(milliseconds));
    cx.run_until_parked();
}

fn mounted(cx: &mut TestAppContext) -> (Entity<Host>, VisualTestContext) {
    let window = cx.open_window(size(px(100.), px(100.)), |_, _| Host {
        trigger_visible: true,
        ..Host::default()
    });
    let host = window.root(cx).unwrap();
    cx.run_until_parked();
    (host, VisualTestContext::from_window(window.into(), cx))
}

/// 搜索动效为 400ms，既有收尾余量为 20ms；重复请求不能把这轮等待向后推。
#[gpui::test]
fn playback_waits_420ms_and_replays_only_after_finishing(cx: &mut TestAppContext) {
    let host = cx.new(|_| RowMotion::default());
    let mut notifications = cx.notifications(&host);

    cx.update(|cx| cx.set_reduce_motion(true));
    request_bare(&host, cx);
    assert_eq!(
        notifications.next().now_or_never(),
        None,
        "减少动态效果时不应起播或通知"
    );

    cx.update(|cx| cx.set_reduce_motion(false));
    request_bare(&host, cx);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(notifications.next().now_or_never(), None);

    advance(cx, 200);
    request_bare(&host, cx);
    assert_eq!(
        notifications.next().now_or_never(),
        None,
        "播放中重复请求不能重播或白重绘"
    );
    advance(cx, 219);
    request_bare(&host, cx);
    assert_eq!(
        notifications.next().now_or_never(),
        None,
        "419ms 时还不能收尾或接受下一轮"
    );
    advance(cx, 1);
    assert_eq!(
        notifications.next().now_or_never(),
        Some(Some(())),
        "420ms 时必须由真实定时器通知收尾"
    );
    assert_eq!(notifications.next().now_or_never(), None);

    request_bare(&host, cx);
    assert_eq!(
        notifications.next().now_or_never(),
        Some(Some(())),
        "定时收尾后应当能实际重播"
    );
    advance(cx, 420);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(notifications.next().now_or_never(), None);
}

/// 移出只结束悬停，卸载只隐藏触发元素；两者都不能让仍存在的宿主永远卡在播放中。
#[gpui::test]
fn leaving_and_unmounting_the_trigger_still_finish_and_allow_reentry(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let (host, mut visual) = mounted(cx);
    let mut notifications = cx.notifications(&host);
    let inside = point(px(30.), px(30.));
    let outside = point(px(80.), px(80.));
    visual.simulate_mouse_move(outside, None, Modifiers::none());
    visual.simulate_mouse_move(inside, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 100);
    visual.simulate_mouse_move(outside, None, Modifiers::none());
    assert_eq!(
        notifications.next().now_or_never(),
        None,
        "鼠标半途离开不应立即收尾"
    );
    advance(cx, 320);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(notifications.next().now_or_never(), None);

    visual.simulate_mouse_move(inside, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 100);
    host.update(cx, |host, cx| {
        host.trigger_visible = false;
        cx.notify();
    });
    // 先消费夹具隐藏元素的通知，下一次应来自原播放任务的定时收尾。
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(visual.debug_bounds("motion-trigger").is_none());
    advance(cx, 320);
    assert_eq!(
        notifications.next().now_or_never(),
        Some(Some(())),
        "触发元素已卸载，宿主仍应收到定时收尾通知"
    );
    assert_eq!(notifications.next().now_or_never(), None);

    // 在元素重新出现前移开鼠标，让下一次进入确实由鼠标事件触发。
    visual.simulate_mouse_move(outside, None, Modifiers::none());
    host.update(cx, |host, cx| {
        host.trigger_visible = true;
        cx.notify();
    });
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(visual.debug_bounds("motion-trigger").is_some());
    visual.simulate_mouse_move(inside, None, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        notifications.next().now_or_never(),
        Some(Some(())),
        "重新显示后首次进入就应能重播"
    );
    advance(cx, 420);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    advance(cx, 420);
    assert_eq!(
        notifications.next().now_or_never(),
        None,
        "持续悬停不能自动循环播放"
    );
}

/// 裸 RowMotion 宿主和数组宿主分别对应现有两种存储；数组访问必须固定到起播时的槽位。
#[gpui::test]
fn hosts_and_captured_slots_keep_independent_playback_rounds(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let panel = cx.new(|_| Host::default());
    let bare = cx.new(|_| RowMotion::default());
    let mut panel_notifications = cx.notifications(&panel);
    let mut bare_notifications = cx.notifications(&bare);

    request_slot(&panel, 0, cx);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(bare_notifications.next().now_or_never(), None);
    advance(cx, 100);
    request_slot(&panel, 1, cx);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));
    request_bare(&bare, cx);
    assert_eq!(bare_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 320);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(bare_notifications.next().now_or_never(), None);
    request_slot(&panel, 1, cx);
    request_bare(&bare, cx);
    assert_eq!(
        panel_notifications.next().now_or_never(),
        None,
        "第一个槽位收尾不能提前结束另一个槽位"
    );
    assert_eq!(bare_notifications.next().now_or_never(), None);
    request_slot(&panel, 0, cx);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));

    advance(cx, 100);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));
    assert_eq!(bare_notifications.next().now_or_never(), Some(Some(())));
    request_slot(&panel, 0, cx);
    assert_eq!(
        panel_notifications.next().now_or_never(),
        None,
        "后起槽位收尾不能掐掉第一个槽位的新一轮"
    );
    request_slot(&panel, 1, cx);
    assert_eq!(panel_notifications.next().now_or_never(), Some(Some(())));
    request_bare(&bare, cx);
    assert_eq!(bare_notifications.next().now_or_never(), Some(Some(())));
}

#[gpui::test]
fn a_pending_playback_does_not_keep_its_host_alive(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(false));
    let host = cx.new(|_| Host::default());
    let weak = host.downgrade();
    let mut notifications = cx.notifications(&host);
    request_slot(&host, 1, cx);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    drop(host);
    cx.update(|_| {});
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "等待中的播放任务不能保活宿主");
    assert_eq!(notifications.next().now_or_never(), Some(None));

    // 弱宿主已释放，原定时器到点后应正常退出，不报错或重新创建宿主。
    advance(cx, 420);
    assert!(weak.upgrade().is_none());
}
