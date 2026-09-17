use super::{Edge, RivusApp};
use gpui::{
    point, px, size, AppContext, Bounds, Entity, Modifiers, MouseButton, Pixels, Point, Render,
    TestAppContext, VisualTestContext,
};
use gpui_component::Root;
use std::time::Duration;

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

#[gpui::test]
fn either_panel_can_reverse_a_held_collapse_before_or_after_unmount(cx: &mut TestAppContext) {
    for (panel, handle, other_panel, growth) in [
        ("sidepanel", "sidepanel-resize-handle", "right-panel", 1.),
        ("right-panel", "right-panel-resize-handle", "sidepanel", -1.),
    ] {
        for delay_ms in [0, 200] {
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
        for (delay_ms, sends_mouse_up) in [(0, true), (200, true), (200, false)] {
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
            cx.executor().advance_clock(Duration::from_millis(200));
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
        cx.executor().advance_clock(Duration::from_millis(200));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds(handle).is_none(),
            "{panel} 按钮关闭后不能被旧拖拽重新展开"
        );
        cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
    }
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

fn click_right_panel_toggle(cx: &mut VisualTestContext) {
    push_bottom(cx, 800.);
    click_control(cx, "status-right-panel-toggle");
}

#[gpui::test]
fn bottom_bar_expands_below_main_content(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    push_bottom(&mut cx, 800.);
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn bottom_bar_expands_below_right_panel(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    push_bottom(&mut cx, 1500.);
    cx.read(|cx| {
        assert!(app.read(cx).right_panel.read(cx).is_target_open());
        assert!(
            app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open(),
            "pushing toward the bottom edge inside the right panel must reveal the bottom bar"
        );
    });
}

#[gpui::test]
fn bottom_bar_collapses_when_pointer_enters_right_panel(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    push_bottom(&mut cx, 800.);
    cx.simulate_mouse_move(point(px(1500.), px(820.)), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn top_bar_expands_above_right_panel(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(1500.), px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn mouse_moves_outside_window_do_not_expand_bars(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    for y in [870., 920.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn right_panel_is_inside_main_content(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let panel = bounds(&mut cx, "right-panel");
    assert!(panel.origin.x >= content.origin.x);
    assert_eq!(
        panel.origin.x + panel.size.width,
        content.origin.x + content.size.width,
        "the right panel must end at the main content's right edge"
    );
    assert_eq!(panel.origin.y, content.origin.y);
    assert_eq!(panel.size.height, content.size.height);
}

#[gpui::test]
fn right_panel_resize_handle_covers_the_divider(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let handle = bounds(&mut cx, "right-panel-resize-handle");
    assert_eq!(handle.origin, panel.origin);
    assert_eq!(handle.size.width, px(8.));
    assert_eq!(handle.size.height, panel.size.height);
}

#[gpui::test]
fn right_panel_toggle_preserves_main_content_bounds(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let open = bounds(&mut cx, "content");
    toggle_right_panel(&app, &mut cx);
    assert_eq!(bounds(&mut cx, "content"), open);
    toggle_right_panel(&app, &mut cx);
    assert_eq!(bounds(&mut cx, "content"), open);
}

#[gpui::test]
fn right_panel_fullscreen_only_fills_main_content(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    click_control(&mut cx, "right-panel-fullscreen");
    let content = bounds(&mut cx, "content");
    assert!(content.origin.x > px(0.), "the left panel remains outside");
    assert_eq!(bounds(&mut cx, "right-panel"), content);

    cx.update(|window, cx| {
        app.update(cx, |app, cx| {
            app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
        });
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    // 父区域在 prepaint 中测量,右面板接到新尺寸后在下一帧重新布局。
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let wider_content = bounds(&mut cx, "content");
    assert!(wider_content.size.width > content.size.width);
    assert_eq!(bounds(&mut cx, "right-panel"), wider_content);
}

#[gpui::test]
fn the_same_held_drag_pins_at_the_limit_and_keeps_net_travel(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let initial_width = bounds(&mut cx, "right-panel").size.width;
    let content = bounds(&mut cx, "content");
    let normal_limit = px((f32::from(content.size.width) * 0.6)
        .floor()
        .clamp(360., 900.));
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
    let normal_limit = (f32::from(bounds(&mut cx, "content").size.width) * 0.6)
        .floor()
        .clamp(360., 900.);
    let current = f32::from(bounds(&mut cx, "right-panel").size.width);
    assert!(current <= normal_limit, "边栏让位不能结束仍按住的拖拽");
    cx.simulate_mouse_up(returned, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn drag_events_after_button_fullscreen_are_ignored_until_release(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let normal_limit = px((f32::from(content.size.width) * 0.6)
        .floor()
        .clamp(360., 900.));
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
    let normal_limit = (f32::from(content.size.width) * 0.6)
        .floor()
        .clamp(360., 900.);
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

#[gpui::test]
fn the_same_panel_button_enters_and_exits_fullscreen(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let button = bounds(&mut cx, "right-panel-fullscreen");

    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);

    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), panel);
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
}

#[gpui::test]
fn approaching_the_panel_button_does_not_expand_the_top_bar(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let center = point(
        button.origin.x + button.size.width / 2.,
        button.origin.y + button.size.height / 2.,
    );
    cx.simulate_mouse_move(point(center.x, center.y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.read(|cx| {
        assert!(
            !app.read(cx).spacers[Edge::Top.index()]
                .read(cx)
                .is_target_open(),
            "approaching the panel button must not move it by revealing the top bar"
        );
    });
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
}

#[gpui::test]
fn the_panel_only_has_a_large_fullscreen_button_at_its_top_edge(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let button = bounds(&mut cx, "right-panel-fullscreen");
    assert_eq!(button.size, size(px(34.), px(31.)));
    assert_eq!(button.origin.y, panel.origin.y);
    assert_eq!(
        button.origin.x + button.size.width,
        panel.origin.x + panel.size.width
    );
    assert!(cx.debug_bounds("right-panel-close").is_none());
    click_control(&mut cx, "right-panel-fullscreen");
    assert!(cx.debug_bounds("right-panel-close").is_none());
}

#[gpui::test]
fn the_fullscreen_button_stays_in_the_window_close_column(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    for viewport in [size(px(1600.), px(900.)), size(px(1000.), px(600.))] {
        cx.simulate_resize(viewport);
        for top_open in [false, true] {
            cx.update(|_, cx| {
                app.update(cx, |app, cx| {
                    app.spacers[Edge::Top.index()].update(cx, |spacer, cx| {
                        if top_open {
                            spacer.expand(cx);
                        } else {
                            spacer.collapse(cx);
                        }
                    });
                });
            });
            cx.run_until_parked();
            for fullscreen in [false, true] {
                let panel = bounds(&mut cx, "right-panel");
                let content = bounds(&mut cx, "content");
                assert_eq!(panel == content, fullscreen);
                let button = bounds(&mut cx, "right-panel-fullscreen");
                let close = bounds(&mut cx, "win-close");
                assert_eq!(
                    button.origin.x + button.size.width / 2.,
                    close.origin.x + close.size.width / 2.,
                    "the two icons must share the same horizontal center"
                );
                let center = point(
                    button.origin.x + button.size.width / 2.,
                    button.origin.y + button.size.height / 2.,
                );
                cx.simulate_click(center, Modifiers::none());
            }
        }
    }
}

#[gpui::test]
fn the_status_bar_closes_fullscreen_without_resetting_it(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let normal_panel = bounds(&mut cx, "right-panel");
    click_control(&mut cx, "right-panel-fullscreen");
    click_right_panel_toggle(&mut cx);
    cx.read(|cx| assert!(!app.read(cx).right_panel.read(cx).is_target_open()));

    click_right_panel_toggle(&mut cx);
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), normal_panel);
}

#[gpui::test]
fn the_fullscreen_buttons_padding_is_clickable_without_revealing_the_top_bar(
    cx: &mut TestAppContext,
) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let padding = point(
        button.origin.x + px(2.),
        button.origin.y + button.size.height - px(2.),
    );
    cx.simulate_mouse_move(
        point(padding.x, padding.y + px(40.)),
        None,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(padding, None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    cx.simulate_click(padding, Modifiers::none());
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
}

#[gpui::test]
fn the_open_top_bar_stays_still_while_using_the_panel_button(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let center = point(
        button.origin.x + button.size.width / 2.,
        button.origin.y + button.size.height / 2.,
    );
    cx.simulate_mouse_move(
        point(center.x, button.origin.y + px(1.)),
        None,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
    cx.simulate_click(center, Modifiers::none());
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);

    cx.simulate_mouse_move(point(px(1000.), px(80.)), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn leaving_the_panel_button_sideways_does_not_release_a_queued_top_gesture(
    cx: &mut TestAppContext,
) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let x = button.origin.x + button.size.width / 2.;
    let y = button.origin.y + button.size.height - px(2.);
    cx.simulate_mouse_move(point(x, y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(point(x, y), None, Modifiers::none());
    cx.simulate_mouse_move(point(button.origin.x - px(20.), y), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn closing_the_panel_removes_its_top_edge_protection(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let x = button.origin.x + button.size.width / 2.;
    click_right_panel_toggle(&mut cx);
    cx.simulate_mouse_move(point(x, px(80.)), None, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(200));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    for y in [30., 20.] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(!app.read(cx).right_panel.read(cx).is_target_open());
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn the_panel_button_protection_tracks_window_resizing(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    cx.simulate_resize(size(px(1000.), px(600.)));
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let center = point(
        button.origin.x + button.size.width / 2.,
        button.origin.y + button.size.height / 2.,
    );
    cx.simulate_mouse_move(point(center.x, center.y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
}

#[gpui::test]
fn preparing_a_panel_render_keeps_the_last_painted_button_protected(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let center = point(
        button.origin.x + button.size.width / 2.,
        button.origin.y + button.size.height / 2.,
    );
    let panel = cx.read(|cx| app.read(cx).right_panel.clone());
    cx.draw(
        point(px(0.), px(0.)),
        size(px(1600.), px(900.)),
        |window, cx| {
            panel.update(cx, |panel, cx| {
                assert!(panel.holds_top_edge_at(center));
                // 准备元素不代表新一帧已经绘制,此时仍应使用屏上的按钮范围。
                let _ = panel.render(window, cx);
                assert!(panel.holds_top_edge_at(center));
            });
            gpui::div()
        },
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}
