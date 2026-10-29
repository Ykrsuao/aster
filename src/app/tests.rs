//! 根视图的整窗测试,按区域分文件;这里只放各区域共用的夹具与操作。

use super::{Edge, RivusApp};
use crate::ai_input::CARD_MIN_W;
use crate::chrome::{BAR_SIZE, WINDOW_CONTROL_WIDTH};
use crate::edge_gesture::{PointerRegion, NARROW_TRIGGER};
use crate::folder_picker::PickOutcome;
use crate::page::Page;
use crate::project::Project;
use crate::reveal::{RevealHost as _, Timing};
use crate::space_budget::{allocate, RightPanelState};
use futures::channel::oneshot;
use gpui::{
    point, px, size, AppContext, Bounds, Entity, InteractiveElement as _, IntoElement as _,
    Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
};
use gpui_component::Root;
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc, time::Duration};

mod edge_bars;
mod fullscreen_button;
mod input_card;
mod left_panel;
mod panel_drag;
mod right_panel_layout;
mod session_lists;
mod workspace;

/// 「面板已经收回完、可以重新拖/重新展开了」要等的时长。
///
/// 从 `reveal::Timing::Panel` 那一档**派生**(400ms 动画 + 10ms 释放余量),再留 10ms 富余。
/// 以前这里手抄 420:档位在 `reveal.rs` 改了这边不响——更早还抄过 200(让位块那档的数),
/// 面板那档变长之后按 200 等会在面板还没播完时就断言「已完全隐藏」。
fn panel_close_ms() -> u64 {
    Timing::Panel.hide_delay().as_millis() as u64 + 10
}

fn app_with_right_panel(cx: &mut TestAppContext) -> (Entity<RivusApp>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_reduce_motion(true);
    });
    let mut app = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let view = cx.new(|cx| RivusApp::new(window, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    let app = app.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    toggle_right_panel(&app, &mut cx);
    (app, cx)
}

fn app_with_project(
    cx: &mut TestAppContext,
    project: Entity<Project>,
) -> (Entity<RivusApp>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_reduce_motion(true);
    });
    let mut app = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let view = cx.new(|cx| RivusApp::with_project(window, project, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (app.unwrap(), cx)
}

fn toggle_right_panel(app: &Entity<RivusApp>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.right_panel
                .update(cx, |panel, cx| panel.toggle(window, cx));
        });
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing layout bounds for {selector}"))
}

fn click_control(cx: &mut VisualTestContext, selector: &'static str) {
    let control = bounds(cx, selector);
    let center = point(
        control.origin.x + control.size.width / 2.,
        control.origin.y + control.size.height / 2.,
    );
    cx.simulate_mouse_move(point(center.x, center.y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.simulate_click(center, Modifiers::none());
}

fn begin_right_panel_drag(cx: &mut VisualTestContext) -> Point<Pixels> {
    begin_panel_drag(cx, "right-panel-resize-handle", -1.)
}

fn begin_panel_drag(
    cx: &mut VisualTestContext,
    selector: &'static str,
    growth_direction: f32,
) -> Point<Pixels> {
    let handle = bounds(cx, selector);
    let start = point(
        handle.origin.x + handle.size.width / 2.,
        handle.origin.y + handle.size.height / 2.,
    );
    cx.simulate_mouse_move(start, None, Modifiers::none());
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::none());
    for offset in [12., 24.] {
        cx.simulate_mouse_move(
            point(start.x + px(growth_direction * offset), start.y),
            MouseButton::Left,
            Modifiers::none(),
        );
    }
    start
}

/// Agent 页、右面板普通展开时的右面板上限。规则在 `space_budget.rs` 测,这里只取结论,
/// 量「拖到多宽就钉死」——测试与生产穿过同一个 module,不在这里再抄一遍算式。
fn agent_right_limit(content_width: f32) -> f32 {
    let open = RightPanelState {
        open: true,
        fullscreen: false,
    };
    allocate(content_width, Page::Agent, open).right_normal_max
}

fn drag_right_panel(cx: &mut VisualTestContext, distance: f32) {
    let start = begin_right_panel_drag(cx);
    let end = point(start.x - px(distance), start.y);
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
}

fn push_bottom(cx: &mut VisualTestContext, x: f32) {
    for y in [870., 880.] {
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    }
}

/// 用底栏开关收起左面板,等收回动画走完、确认已卸载,再重新打开。
fn reopen_left_panel(cx: &mut VisualTestContext) {
    push_bottom(cx, 800.);
    click_control(cx, "status-panel-toggle");
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("sidepanel").is_none());

    push_bottom(cx, 800.);
    click_control(cx, "status-panel-toggle");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 等一档动画走完,再把这一帧画出来。
fn settle(cx: &mut VisualTestContext) {
    wait(cx, 500);
}

/// 推进 `milliseconds` 毫秒,再把这一帧画出来。
///
/// 显隐采样与绘制共用 executor 时钟；只推进虚拟时间并送下一帧，
/// 让生产注册的帧回调和释放任务通知重绘，不用真实 sleep 或手动 draw 补接线。
fn wait(cx: &mut VisualTestContext, milliseconds: u64) {
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(milliseconds));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}
