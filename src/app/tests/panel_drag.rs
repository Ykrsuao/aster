//! 两侧面板的拖拽调宽:一轮拖拽从按下到松手的全程,含收起途中反向、按钮打断、
//! 边栏重排与按钮全屏。拖拽规则在 `resize_drag.rs` 与 `drag_session.rs` 测,这里守整窗接线。

use super::*;

#[gpui::test]
fn either_panel_can_reverse_a_held_collapse_before_or_after_unmount(cx: &mut TestAppContext) {
    for (panel, handle, other_panel, growth) in [
        ("sidepanel", "sidepanel-resize-handle", "right-panel", 1.),
        ("right-panel", "right-panel-resize-handle", "sidepanel", -1.),
    ] {
        for delay_ms in [0, panel_close_ms()] {
            let (app, mut cx) = app_with_right_panel(cx);
            let initial_width = bounds(&mut cx, panel).size.width;
            let other_width = bounds(&mut cx, other_panel).size.width;
            let start = begin_panel_drag(&mut cx, handle, growth);
            // 首个有效 move 在按下点外 24px 记锚,此处投影到 80px,越过收起阈值。
            let closed = point(
                start.x + px(growth * (104. - f32::from(initial_width))),
                start.y,
            );
            let reopened = point(start.x + px(growth * 124.), start.y);

            for _ in 0..2 {
                cx.simulate_mouse_move(closed, MouseButton::Left, Modifiers::none());
                cx.read(|cx| {
                    let open = if growth > 0. {
                        app.read(cx).sidebar_panel.read(cx).is_target_open()
                    } else {
                        app.read(cx).right_panel.read(cx).is_target_open()
                    };
                    assert!(!open, "{panel} 应先接受收起指令");
                });
                if delay_ms != 0 {
                    cx.executor().advance_clock(Duration::from_millis(delay_ms));
                    cx.run_until_parked();
                    cx.update(|window, cx| window.draw(cx).clear(cx));
                    assert!(cx.debug_bounds(handle).is_none(), "{panel} 应已完全隐藏");
                }

                cx.simulate_mouse_move(reopened, MouseButton::Left, Modifiers::none());
                cx.read(|cx| {
                    let open = if growth > 0. {
                        app.read(cx).sidebar_panel.read(cx).is_target_open()
                    } else {
                        app.read(cx).right_panel.read(cx).is_target_open()
                    };
                    assert!(open, "{panel} 收起后未松手应能反向拉开");
                });
                assert_eq!(
                    bounds(&mut cx, panel).size.width,
                    initial_width + px(100.),
                    "{panel} 反复往返必须沿用原锚点"
                );
                assert_eq!(bounds(&mut cx, other_panel).size.width, other_width);
            }
            cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
        }
    }
}

#[gpui::test]
fn releasing_either_collapsed_panel_commits_the_close(cx: &mut TestAppContext) {
    for (panel, handle, toggle, growth) in [
        (
            "sidepanel",
            "sidepanel-resize-handle",
            "status-panel-toggle",
            1.,
        ),
        (
            "right-panel",
            "right-panel-resize-handle",
            "status-right-panel-toggle",
            -1.,
        ),
    ] {
        for (delay_ms, sends_mouse_up) in [
            (0, true),
            (panel_close_ms(), true),
            (panel_close_ms(), false),
        ] {
            let (_, mut cx) = app_with_right_panel(cx);
            let initial_width = bounds(&mut cx, panel).size.width;
            let start = begin_panel_drag(&mut cx, handle, growth);
            let closed = point(
                start.x + px(growth * (104. - f32::from(initial_width))),
                start.y,
            );
            let reopened = point(start.x + px(growth * 124.), start.y);
            cx.simulate_mouse_move(closed, MouseButton::Left, Modifiers::none());
            if delay_ms != 0 {
                cx.executor().advance_clock(Duration::from_millis(delay_ms));
                cx.run_until_parked();
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(cx.debug_bounds(handle).is_none());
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
                cx.debug_bounds(handle).is_none(),
                "{panel} 松手后不能因迟到的移动重新展开"
            );
            cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());

            push_bottom(&mut cx, 800.);
            click_control(&mut cx, toggle);
            assert_eq!(bounds(&mut cx, panel).size.width, initial_width);
            let fresh_start = begin_panel_drag(&mut cx, handle, growth);
            let wider = point(fresh_start.x + px(growth * 124.), fresh_start.y);
            cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
            assert_eq!(bounds(&mut cx, panel).size.width, initial_width + px(100.));
            cx.simulate_mouse_up(wider, MouseButton::Left, Modifiers::none());
        }
    }
}

#[gpui::test]
fn button_closing_either_panel_ends_its_active_drag(cx: &mut TestAppContext) {
    for (panel, handle, growth) in [
        ("sidepanel", "sidepanel-resize-handle", 1.),
        ("right-panel", "right-panel-resize-handle", -1.),
    ] {
        let (app, mut cx) = app_with_right_panel(cx);
        let initial_width = bounds(&mut cx, panel).size.width;
        let start = begin_panel_drag(&mut cx, handle, growth);
        cx.update(|window, cx| {
            app.update(cx, |app, cx| {
                if growth > 0. {
                    app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
                } else {
                    app.right_panel
                        .update(cx, |panel, cx| panel.toggle(window, cx));
                }
            });
            window.draw(cx).clear(cx);
        });
        let closed = point(
            start.x + px(growth * (104. - f32::from(initial_width))),
            start.y,
        );
        let reopened = point(start.x + px(growth * 124.), start.y);
        for position in [closed, reopened] {
            cx.simulate_mouse_move(position, MouseButton::Left, Modifiers::none());
        }
        cx.executor()
            .advance_clock(Duration::from_millis(panel_close_ms()));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds(handle).is_none(),
            "{panel} 按钮关闭后不能被旧拖拽重新展开"
        );
        cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
    }
}

#[gpui::test]
fn the_same_held_drag_pins_at_the_limit_and_keeps_net_travel(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let initial_width = bounds(&mut cx, "right-panel").size.width;
    let content = bounds(&mut cx, "content");
    let normal_limit = px(agent_right_limit(f32::from(content.size.width)));
    let start = begin_right_panel_drag(&mut cx);
    let overshoot_point = point(start.x - px(800.), start.y);
    let return_point = point(start.x - px(124.), start.y);
    let wider_point = point(start.x - px(224.), start.y);
    let mut previous_return_width = None;

    for _ in 0..2 {
        // 拖过曾经的全屏触发点:面板钉在普通上限,不进全屏。
        cx.simulate_mouse_move(overshoot_point, MouseButton::Left, Modifiers::none());
        assert_eq!(bounds(&mut cx, "right-panel").size.width, normal_limit);
        assert!(cx.debug_bounds("right-panel-resize-handle").is_some());

        cx.simulate_mouse_move(return_point, MouseButton::Left, Modifiers::none());
        let returned_width = bounds(&mut cx, "right-panel").size.width;
        assert!(returned_width > initial_width && returned_width < normal_limit);
        if let Some(previous) = previous_return_width {
            assert_eq!(returned_width, previous, "反复往返不能重新记锚或丢失净位移");
        }
        previous_return_width = Some(returned_width);

        cx.simulate_mouse_move(wider_point, MouseButton::Left, Modifiers::none());
        assert_eq!(
            bounds(&mut cx, "right-panel").size.width,
            returned_width + px(100.)
        );
    }

    cx.simulate_mouse_up(wider_point, MouseButton::Left, Modifiers::none());
    let settled = bounds(&mut cx, "right-panel");
    cx.simulate_mouse_move(overshoot_point, None, Modifiers::none());
    assert_eq!(
        bounds(&mut cx, "right-panel"),
        settled,
        "松手后单纯移动不改宽度"
    );
}

#[gpui::test]
fn a_held_drag_survives_edge_bar_relayout(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let start = begin_right_panel_drag(&mut cx);
    cx.simulate_mouse_move(
        point(start.x - px(800.), start.y),
        MouseButton::Left,
        Modifiers::none(),
    );

    for x in [30., 20.] {
        cx.simulate_mouse_move(point(px(x), start.y), MouseButton::Left, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Left.index()]
            .read(cx)
            .is_target_open());
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let returned = point(start.x - px(124.), start.y);
    cx.simulate_mouse_move(returned, MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        cx.debug_bounds("right-panel-resize-handle").is_some(),
        "拉回后应仍是普通面板的拖拽柄"
    );
    let normal_limit = agent_right_limit(f32::from(bounds(&mut cx, "content").size.width));
    let current = f32::from(bounds(&mut cx, "right-panel").size.width);
    assert!(current <= normal_limit, "边栏让位不能结束仍按住的拖拽");
    cx.simulate_mouse_up(returned, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn drag_events_after_button_fullscreen_are_ignored_until_release(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let normal_limit = px(agent_right_limit(f32::from(content.size.width)));
    let start = begin_right_panel_drag(&mut cx);
    // 拖到普通上限钉住;松手后按钮进全屏,随后的移动事件一概无效。
    cx.simulate_mouse_move(
        point(start.x - px(800.), start.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    assert_eq!(bounds(&mut cx, "right-panel").size.width, normal_limit);
    cx.simulate_mouse_up(
        point(start.x - px(800.), start.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    click_control(&mut cx, "right-panel-fullscreen");
    let fullscreen = bounds(&mut cx, "right-panel");
    assert_eq!(fullscreen, content);
    for x in [start.x - px(124.), start.x + px(310.)] {
        cx.simulate_mouse_move(point(x, start.y), MouseButton::Left, Modifiers::none());
        assert_eq!(bounds(&mut cx, "right-panel"), fullscreen);
        assert!(cx.debug_bounds("right-panel-resize-handle").is_none());
    }

    cx.simulate_keystrokes("escape");
    assert!(cx.debug_bounds("right-panel-resize-handle").is_some());
    assert_eq!(bounds(&mut cx, "content"), content);
}

#[gpui::test]
fn right_panel_resize_limit_uses_main_content_width(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    cx.simulate_resize(size(px(1000.), px(600.)));
    let content = bounds(&mut cx, "content");
    let normal_limit = agent_right_limit(f32::from(content.size.width));
    let initial_width = f32::from(bounds(&mut cx, "right-panel").size.width);
    drag_right_panel(&mut cx, normal_limit - initial_width + 40.);
    assert_eq!(bounds(&mut cx, "right-panel").size.width, px(normal_limit));
    assert_eq!(bounds(&mut cx, "content"), content);

    // 拖拽不能再进全屏:继续外拖只钉在上限。
    drag_right_panel(&mut cx, 300.);
    assert_eq!(bounds(&mut cx, "right-panel").size.width, px(normal_limit));
    assert_eq!(bounds(&mut cx, "content"), content);
    assert!(cx.debug_bounds("right-panel-resize-handle").is_some());

    // 按钮仍可进全屏,Escape 退回普通上限。
    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), content);
    cx.simulate_keystrokes("escape");
    assert_eq!(bounds(&mut cx, "right-panel").size.width, px(normal_limit));
    assert_eq!(bounds(&mut cx, "content"), content);
}
