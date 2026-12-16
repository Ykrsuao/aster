//! 左栏的自动展开与控件接线:真实指针事件经根视图送进 `EdgeGesture`,
//! 顶缘与底缘不再唤出边栏。手势判定规则本身在 `edge_gesture.rs` 测。

use super::*;

#[gpui::test]
fn left_rail_expands_from_left_edge_and_collapses_past_release_line(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    let middle_closed = bounds(&mut cx, "middle-paper");
    assert_eq!(middle_closed.left(), px(0.));

    push_left(&mut cx);
    cx.read(|cx| assert!(app.read(cx).left_spacer.read(cx).is_target_open()));
    assert_eq!(bounds(&mut cx, "middle-paper").left(), px(BAR_SIZE));

    cx.simulate_mouse_move(point(px(80.), px(300.)), None, Modifiers::none());
    cx.read(|cx| assert!(!app.read(cx).left_spacer.read(cx).is_target_open()));
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "middle-paper").left(), px(0.));
}

#[gpui::test]
fn top_and_bottom_edge_moves_do_not_open_any_bars(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    let middle_before = bounds(&mut cx, "middle-paper");
    let content_before = bounds(&mut cx, "content");
    for path in [
        [(800., 30.), (800., 10.)],
        [(800., 870.), (800., 895.)],
        [(1500., 870.), (1500., 895.)],
    ] {
        for (x, y) in path {
            cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        }
    }
    settle(&mut cx);
    cx.read(|cx| assert!(!app.read(cx).left_spacer.read(cx).is_target_open()));
    assert_eq!(bounds(&mut cx, "middle-paper"), middle_before);
    assert_eq!(bounds(&mut cx, "content"), content_before);
}

#[gpui::test]
fn mouse_moves_outside_window_do_not_expand_left_rail(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for x in [20., -10.] {
        cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::none());
    }
    cx.read(|cx| assert!(!app.read(cx).left_spacer.read(cx).is_target_open()));
}

#[gpui::test]
fn header_panel_toggle_uses_whole_cell_and_toggles_sidebar_panel(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    let toggle = bounds(&mut cx, "header-panel-toggle");
    assert_eq!(
        toggle.size,
        size(
            px(crate::chrome::NAV_ITEM_SIZE),
            px(crate::chrome::NAV_ITEM_SIZE)
        ),
        "顶带面板开关沿用 21×21 整格悬停、点击区域"
    );
    let padding = point(toggle.left() + px(1.), toggle.center().y);
    cx.simulate_mouse_move(padding, None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let background = gpui::rgb(crate::theme::LIGHT.row_bg_hover).into();
        let scale = window.scale_factor();
        assert!(
            window.painted_quads().into_iter().any(|quad| {
                quad.background == background
                    && quad.bounds.map(|value| px(value.0 / scale)) == toggle
            }),
            "指针位于开关外圈留白时也应按中间纸底色绘制完整悬停底框"
        );
    });
    for expected_open in [false, true] {
        cx.simulate_click(padding, Modifiers::none());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.read(|cx| {
            assert_eq!(
                app.read(cx).sidebar_panel.read(cx).is_target_open(),
                expected_open,
                "整格开关在关闭与打开状态都能通过外圈留白点击"
            );
        });
        assert_eq!(bounds(&mut cx, "header-panel-toggle"), toggle);
    }
}

/// 左柱带动效的导航格:动效触发盒与外壳同大。外壳的加深、提示与点击按整格算,
/// 触发盒只有图标大的话,指针落在外圈时图标加深了却不起播。
#[gpui::test]
fn a_nav_motion_trigger_fills_its_whole_cell(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    let path = Page::Schedule.icon();
    let trigger_selector: &'static str = Box::leak(format!("{path}-motion").into_boxed_str());
    for selected in [false, true] {
        if selected {
            cx.update(|_, cx| {
                app.read(cx)
                    .router
                    .clone()
                    .update(cx, |router, cx| router.go_to(Page::Schedule, cx));
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        let cell = bounds(&mut cx, path);
        let trigger = bounds(&mut cx, trigger_selector);
        assert_eq!(trigger, cell, "selected={selected}: 触发盒须覆盖整格");
        assert_eq!(cell.size.width, px(crate::chrome::NAV_ITEM_SIZE));
    }
}
