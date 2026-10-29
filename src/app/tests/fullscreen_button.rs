//! 右面板的全屏按钮:与窗控钮同列,顶缘手势在按钮列上走窄入口、离开后走正常收回线;
//! 按钮区域随面板开合与窗口尺寸更新。

use super::*;

fn click_right_panel_toggle(cx: &mut VisualTestContext) {
    push_bottom(cx, 800.);
    click_control(cx, "status-right-panel-toggle");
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

/// 画一帧、等让位块那一档走完,再画一帧:顶栏的开合落定之后再量位置。
fn settle_spacers(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.executor().advance_clock(Timing::Spacer.hide_delay());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 从正下方 60px 处移到 `position`:鼠标正常靠近,不是贴着顶缘往上蹭。
fn approach_from_below(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_mouse_move(
        point(position.x, position.y + px(60.)),
        None,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(position, None, Modifiers::none());
}

/// 按钮透明点击范围的左下角,与按钮中心一样要点得中。
fn lower_padding(button: Bounds<Pixels>) -> Point<Pixels> {
    point(button.left() + px(2.), button.bottom() - px(2.))
}

/// 在按钮列上从窄入口外 1px 向上移进窄入口,唤出顶栏并等它落定。
fn reveal_top_from_the_button_column(cx: &mut VisualTestContext, x: Pixels) {
    for y in [NARROW_TRIGGER + 1., NARROW_TRIGGER] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
    }
    settle_spacers(cx);
}

/// 按钮列只收窄顶缘:靠近按钮中心或点击范围下沿都不唤出顶栏,进入最顶端
/// `NARROW_TRIGGER` 才展开,按钮随展开后的布局下移。
#[gpui::test]
fn the_button_column_reveals_the_top_bar_only_from_the_narrow_strip(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let closed_content = bounds(&mut cx, "content");
    let button = bounds(&mut cx, "right-panel-fullscreen");
    assert_eq!(closed_content.top(), px(0.));

    // 正常靠近按钮中心和透明点击范围的下沿，不应误展开顶栏。
    for position in [button.center(), lower_padding(button)] {
        approach_from_below(&mut cx, position);
        settle_spacers(&mut cx);
        assert_eq!(bounds(&mut cx, "content"), closed_content);
        assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
    }

    let x = button.center().x;
    for y in [NARROW_TRIGGER + 2., NARROW_TRIGGER + 1.] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
        settle_spacers(&mut cx);
        assert_eq!(
            bounds(&mut cx, "content"),
            closed_content,
            "完整视图按钮列在进入最顶端 6px 前不能唤出顶栏"
        );
    }
    cx.simulate_mouse_move(point(x, px(NARROW_TRIGGER)), None, Modifiers::none());
    settle_spacers(&mut cx);
    assert_eq!(
        bounds(&mut cx, "content").top(),
        closed_content.top() + px(BAR_SIZE),
        "按钮列从 7px 向上移动到 6px 就应展开顶栏，不能被按钮保护永久挡住"
    );
    assert_eq!(
        bounds(&mut cx, "right-panel-fullscreen").top(),
        button.top() + px(BAR_SIZE),
        "按钮随顶栏展开后的正常布局移动"
    );
}

/// 从按钮列唤出的顶栏仍按正常收回线关闭,收回后按钮回到原位。
#[gpui::test]
fn the_button_column_releases_the_top_bar_at_the_normal_line(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let closed_content = bounds(&mut cx, "content");
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let x = button.center().x;
    reveal_top_from_the_button_column(&mut cx, x);
    let opened_content = bounds(&mut cx, "content");
    assert_eq!(opened_content.top(), closed_content.top() + px(BAR_SIZE));

    cx.simulate_mouse_move(point(x, px(40.)), None, Modifiers::none());
    settle_spacers(&mut cx);
    assert_eq!(
        bounds(&mut cx, "content"),
        opened_content,
        "鼠标下移到 40px 收回线上时顶栏仍应保持展开"
    );
    cx.simulate_mouse_move(point(x, px(41.)), None, Modifiers::none());
    settle_spacers(&mut cx);
    assert_eq!(
        bounds(&mut cx, "content"),
        closed_content,
        "鼠标仍在按钮列内，下移超过 40px 也须收回顶栏"
    );
    assert_eq!(
        bounds(&mut cx, "right-panel-fullscreen"),
        button,
        "收回后按钮回到正常布局位置，不应增加保位留白"
    );
}

/// 顶栏收回以后重新瞄准屏上的实际按钮,中心与下沿都应正常切换完整视图,
/// 靠近与点击都不再唤出顶栏。
#[gpui::test]
fn the_button_toggles_fullscreen_after_the_top_bar_retracts(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let closed_content = bounds(&mut cx, "content");
    let normal_panel = bounds(&mut cx, "right-panel");
    let x = bounds(&mut cx, "right-panel-fullscreen").center().x;
    reveal_top_from_the_button_column(&mut cx, x);
    cx.simulate_mouse_move(point(x, px(41.)), None, Modifiers::none());
    settle_spacers(&mut cx);
    assert_eq!(bounds(&mut cx, "content"), closed_content);

    for (use_lower_padding, fullscreen) in [(false, true), (true, false)] {
        let current_button = bounds(&mut cx, "right-panel-fullscreen");
        let position = if use_lower_padding {
            lower_padding(current_button)
        } else {
            current_button.center()
        };
        approach_from_below(&mut cx, position);
        settle_spacers(&mut cx);
        assert_eq!(bounds(&mut cx, "content"), closed_content);
        cx.simulate_click(position, Modifiers::none());
        settle_spacers(&mut cx);
        assert_eq!(bounds(&mut cx, "content"), closed_content);
        assert_eq!(
            bounds(&mut cx, "right-panel"),
            if fullscreen {
                closed_content
            } else {
                normal_panel
            },
            "在当前显示的按钮位置点击，应正常切换完整视图"
        );
    }
}

#[gpui::test]
fn the_panel_fullscreen_button_is_centered_in_its_tab_bar(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let panel = bounds(&mut cx, "right-panel");
    let tab_bar = bounds(&mut cx, "right-panel-tab-bar");
    let button = bounds(&mut cx, "right-panel-fullscreen");
    // 按钮的命中盒与顶栏窗控钮同源:列宽 `WINDOW_CONTROL_WIDTH`、高 `BAR_SIZE`
    // (见 `chrome::panel_toggle`)。引常量而不抄 34×31,改列宽时这里跟着变。
    assert_eq!(button.size, size(px(WINDOW_CONTROL_WIDTH), px(BAR_SIZE)));
    // 标签栏最底下的 1px 是分隔线,按钮居中于其上的内容行。
    assert_eq!(button.center().y, tab_bar.center().y - px(0.5));
    assert_eq!(
        button.origin.x + button.size.width,
        panel.origin.x + panel.size.width
    );
    assert!(cx.debug_bounds("right-panel-close").is_none());
    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(
        bounds(&mut cx, "right-panel-fullscreen").center().y,
        bounds(&mut cx, "right-panel-tab-bar").center().y - px(0.5)
    );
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
                            spacer.open(cx);
                        } else {
                            spacer.close(cx);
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
fn returning_to_the_panel_button_uses_the_normal_top_release_line(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let closed_content = bounds(&mut cx, "content");
    let closed_button = bounds(&mut cx, "right-panel-fullscreen");
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let button = bounds(&mut cx, "right-panel-fullscreen");
    assert_eq!(button.top(), closed_button.top() + px(BAR_SIZE));
    let on_release = point(button.center().x, px(40.));
    cx.read(|cx| {
        assert_eq!(
            app.read(cx).right_panel.read(cx).pointer_region(on_release),
            PointerRegion::FullscreenButton
        );
    });
    cx.simulate_mouse_move(on_release, None, Modifiers::none());
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);

    cx.simulate_mouse_move(point(on_release.x, px(41.)), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    cx.executor().advance_clock(Timing::Spacer.hide_delay());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(bounds(&mut cx, "content"), closed_content);
    assert_eq!(
        bounds(&mut cx, "right-panel-fullscreen"),
        closed_button,
        "顶栏收回后按钮按正常布局回位，不保留旧坐标或额外留白"
    );

    // 等收回后再从实际显示的按钮取点击坐标。
    click_control(&mut cx, "right-panel-fullscreen");
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn leaving_the_button_column_sideways_does_not_spend_an_old_top_push(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let x = button.origin.x + button.size.width / 2.;
    // 位于普通 31px 入口内、窄 6px 入口外，横向离开时不能兑现之前的向上位移。
    let y = button.center().y;
    cx.simulate_mouse_move(point(x, y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(point(x, y), None, Modifiers::none());
    cx.simulate_mouse_move(point(button.origin.x - px(20.), y), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    cx.simulate_mouse_move(
        point(button.left() - px(20.), y - px(10.)),
        None,
        Modifiers::none(),
    );
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn closing_the_panel_removes_its_fullscreen_button_region(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let x = button.origin.x + button.size.width / 2.;
    let top_entry = point(x, px(NARROW_TRIGGER));
    cx.read(|cx| {
        assert_eq!(
            app.read(cx).right_panel.read(cx).pointer_region(top_entry),
            PointerRegion::FullscreenButton
        );
    });
    click_right_panel_toggle(&mut cx);
    cx.read(|cx| {
        assert_eq!(
            app.read(cx).right_panel.read(cx).pointer_region(top_entry),
            PointerRegion::Normal,
            "目标刚收回时就应停用旧按钮列，不等收回动画卸载"
        );
    });
    cx.simulate_mouse_move(point(x, px(80.)), None, Modifiers::none());
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));

    for y in [30., 20.] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(!app.read(cx).right_panel.read(cx).is_target_open());
        assert_eq!(
            app.read(cx).right_panel.read(cx).pointer_region(top_entry),
            PointerRegion::Normal
        );
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn the_fullscreen_button_region_tracks_window_resizing(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    let old_button = bounds(&mut cx, "right-panel-fullscreen");
    cx.simulate_resize(size(px(1000.), px(600.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let button = bounds(&mut cx, "right-panel-fullscreen");
    let center = point(
        button.origin.x + button.size.width / 2.,
        button.origin.y + button.size.height / 2.,
    );
    cx.read(|cx| {
        let panel = app.read(cx).right_panel.read(cx);
        assert_eq!(
            panel.pointer_region(center),
            PointerRegion::FullscreenButton
        );
        assert_eq!(
            panel.pointer_region(point(center.x, px(NARROW_TRIGGER))),
            PointerRegion::FullscreenButton
        );
        assert_eq!(
            panel.pointer_region(point(old_button.center().x, px(NARROW_TRIGGER))),
            PointerRegion::Normal,
            "缩放后旧按钮列不能继续使用窄顶缘规则"
        );
    });
    cx.simulate_mouse_move(point(center.x, center.y + px(60.)), None, Modifiers::none());
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
    assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
    for y in [NARROW_TRIGGER + 1., NARROW_TRIGGER] {
        cx.simulate_mouse_move(point(center.x, px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn preparing_a_panel_render_keeps_the_last_painted_button_region(cx: &mut TestAppContext) {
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
            assert_eq!(
                panel.read(cx).pointer_region(center),
                PointerRegion::FullscreenButton
            );
            // 经过实际组合视图的 render/layout 准备，但尚未 prepaint/paint；
            // 不能仅构造 ViewElement，否则测不到准备阶段清空范围的回归。
            let mut prepared =
                crate::right_panel::compose(&panel, gpui::div().id("prepared-content"))
                    .into_any_element();
            prepared.request_layout(window, cx);
            assert_eq!(
                panel.read(cx).pointer_region(center),
                PointerRegion::FullscreenButton
            );
            gpui::div()
        },
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// 窄顶缘只属于实际按钮列及原有 4px 容差，向上延伸后也不能覆盖整个面板顶部。
#[gpui::test]
fn the_fullscreen_button_region_covers_only_its_button_column(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    for top_open in [false, true] {
        if top_open {
            let x = bounds(&mut cx, "right-panel-fullscreen").center().x;
            for y in [NARROW_TRIGGER + 1., NARROW_TRIGGER] {
                cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
            }
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert_eq!(bounds(&mut cx, "content").top(), px(BAR_SIZE));
        }
        let button = bounds(&mut cx, "right-panel-fullscreen");
        let center = button.center();
        cx.read(|cx| {
            let panel = app.read(cx).right_panel.read(cx);
            for position in [
                center,
                point(center.x, px(0.)),
                point(center.x, px(1.)),
                point(center.x, px(NARROW_TRIGGER)),
                point(button.left() - px(3.), center.y),
                point(button.left() - px(3.), px(1.)),
                point(center.x, button.bottom() + px(3.)),
            ] {
                assert_eq!(
                    panel.pointer_region(position),
                    PointerRegion::FullscreenButton,
                    "按钮列含原有容差，按钮下移后也须连接客户区顶缘：{position:?}"
                );
            }
            for position in [
                point(button.left() - px(5.), center.y),
                point(button.left() - px(5.), px(1.)),
                point(button.right() + px(5.), center.y),
                point(center.x, button.bottom() + px(5.)),
                point(center.x, px(-1.)),
            ] {
                assert_eq!(
                    panel.pointer_region(position),
                    PointerRegion::Normal,
                    "按钮列外或客户区顶缘以外仍应使用普通规则：{position:?}"
                );
            }
        });
    }
}
