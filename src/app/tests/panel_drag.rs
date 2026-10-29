//! 左面板的拖拽调宽:一轮拖拽从按下到松手的全程,含收起途中反向、按钮打断与上限。
//! 拖拽规则在 `resize_drag.rs` 与 `drag_session.rs` 测,这里守整窗接线。

use super::*;

#[gpui::test]
fn the_panel_can_reverse_a_held_collapse_before_or_after_unmount(cx: &mut TestAppContext) {
    for delay_ms in [0, panel_close_ms()] {
        let (app, mut cx) = open_app(cx);
        let initial_width = bounds(&mut cx, "sidepanel").size.width;
        let start = begin_sidebar_drag(&mut cx);
        // 首个有效 move 在按下点外 24px 记锚,此处投影到 80px,越过收起阈值。
        let closed = point(start.x + px(104. - f32::from(initial_width)), start.y);
        let reopened = point(start.x + px(124.), start.y);

        for _ in 0..2 {
            cx.simulate_mouse_move(closed, MouseButton::Left, Modifiers::none());
            cx.read(|cx| {
                assert!(
                    !app.read(cx).sidebar_panel.read(cx).is_target_open(),
                    "面板应先接受收起指令"
                );
            });
            if delay_ms != 0 {
                cx.executor().advance_clock(Duration::from_millis(delay_ms));
                cx.run_until_parked();
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds("sidepanel-resize-handle").is_none(),
                    "面板应已完全隐藏"
                );
            }

            cx.simulate_mouse_move(reopened, MouseButton::Left, Modifiers::none());
            cx.read(|cx| {
                assert!(
                    app.read(cx).sidebar_panel.read(cx).is_target_open(),
                    "收起后未松手应能反向拉开"
                );
            });
            assert_eq!(
                bounds(&mut cx, "sidepanel").size.width,
                initial_width + px(100.),
                "反复往返必须沿用原锚点"
            );
        }
        cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
    }
}

#[gpui::test]
fn releasing_the_collapsed_panel_commits_the_close(cx: &mut TestAppContext) {
    for (delay_ms, sends_mouse_up) in [
        (0, true),
        (panel_close_ms(), true),
        (panel_close_ms(), false),
    ] {
        let (_, mut cx) = open_app(cx);
        let initial_width = bounds(&mut cx, "sidepanel").size.width;
        let start = begin_sidebar_drag(&mut cx);
        let closed = point(start.x + px(104. - f32::from(initial_width)), start.y);
        let reopened = point(start.x + px(124.), start.y);
        cx.simulate_mouse_move(closed, MouseButton::Left, Modifiers::none());
        if delay_ms != 0 {
            cx.executor().advance_clock(Duration::from_millis(delay_ms));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(cx.debug_bounds("sidepanel-resize-handle").is_none());
        }
        if sends_mouse_up {
            cx.simulate_mouse_up(closed, MouseButton::Left, Modifiers::none());
        }
        cx.simulate_mouse_move(reopened, None, Modifiers::none());
        cx.simulate_mouse_move(reopened, MouseButton::Left, Modifiers::none());
        cx.executor()
            .advance_clock(Duration::from_millis(panel_close_ms()));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("sidepanel-resize-handle").is_none(),
            "松手后不能因迟到的移动重新展开"
        );
        cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());

        push_bottom(&mut cx, 800.);
        click_control(&mut cx, "status-panel-toggle");
        assert_eq!(bounds(&mut cx, "sidepanel").size.width, initial_width);
        let fresh_start = begin_sidebar_drag(&mut cx);
        let wider = point(fresh_start.x + px(124.), fresh_start.y);
        cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
        assert_eq!(
            bounds(&mut cx, "sidepanel").size.width,
            initial_width + px(100.)
        );
        cx.simulate_mouse_up(wider, MouseButton::Left, Modifiers::none());
    }
}

#[gpui::test]
fn button_closing_the_panel_ends_its_active_drag(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    let initial_width = bounds(&mut cx, "sidepanel").size.width;
    let start = begin_sidebar_drag(&mut cx);
    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
        });
        window.draw(cx).clear(cx);
    });
    let closed = point(start.x + px(104. - f32::from(initial_width)), start.y);
    let reopened = point(start.x + px(124.), start.y);
    for position in [closed, reopened] {
        cx.simulate_mouse_move(position, MouseButton::Left, Modifiers::none());
    }
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.debug_bounds("sidepanel-resize-handle").is_none(),
        "按钮关闭后不能被旧拖拽重新展开"
    );
    cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn the_same_held_drag_pins_at_the_limit_and_keeps_net_travel(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    let initial_width = bounds(&mut cx, "sidepanel").size.width;
    let limit = px(crate::resize_drag::MAX_W);
    let start = begin_sidebar_drag(&mut cx);
    let overshoot_point = point(start.x + px(800.), start.y);
    let return_point = point(start.x + px(124.), start.y);
    let wider_point = point(start.x + px(224.), start.y);
    let mut previous_return_width = None;

    for _ in 0..2 {
        // 拖过上限:面板钉在上限,柄仍在。
        cx.simulate_mouse_move(overshoot_point, MouseButton::Left, Modifiers::none());
        assert_eq!(bounds(&mut cx, "sidepanel").size.width, limit);
        assert!(cx.debug_bounds("sidepanel-resize-handle").is_some());

        cx.simulate_mouse_move(return_point, MouseButton::Left, Modifiers::none());
        let returned_width = bounds(&mut cx, "sidepanel").size.width;
        assert!(returned_width > initial_width && returned_width < limit);
        if let Some(previous) = previous_return_width {
            assert_eq!(returned_width, previous, "反复往返不能重新记锚或丢失净位移");
        }
        previous_return_width = Some(returned_width);

        cx.simulate_mouse_move(wider_point, MouseButton::Left, Modifiers::none());
        assert_eq!(
            bounds(&mut cx, "sidepanel").size.width,
            returned_width + px(100.)
        );
    }

    cx.simulate_mouse_up(wider_point, MouseButton::Left, Modifiers::none());
    let settled = bounds(&mut cx, "sidepanel");
    cx.simulate_mouse_move(overshoot_point, None, Modifiers::none());
    assert_eq!(
        bounds(&mut cx, "sidepanel"),
        settled,
        "松手后单纯移动不改宽度"
    );
}
