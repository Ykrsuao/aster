//! 边栏的自动展开:真实指针事件经根视图送进 `EdgeGesture`,各组件报告的交互范围
//! 参与判定。判定规则本身在 `edge_gesture.rs` 测。

use super::*;

/// Work 输入卡落到纸面底部后，操作底行按钮与卡底留白不能把底栏推开并顶走输入区。
#[gpui::test]
fn work_card_controls_do_not_open_the_bottom_bar(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let attachment = bounds(&mut cx, crate::assets::icons::PLUS_ATTACHMENT);
    let model = bounds(&mut cx, "model-selector");
    let send = bounds(&mut cx, "send-button");
    let content = bounds(&mut cx, "primary-body");
    let window_bottom = cx.update(|window, _| window.viewport_size().height);
    assert_eq!(
        content.bottom() - card.bottom(),
        px(crate::ai_input::WORK_CARD_BOTTOM_GAP)
    );
    for control in [attachment, model, send] {
        for y in [
            control.center().y,
            card.bottom() - px(1.),
            content.bottom() - px(1.),
        ] {
            cx.simulate_mouse_move(point(control.center().x, y), None, Modifiers::none());
            cx.read(|cx| {
                assert!(
                    !app.read(cx).spacers[Edge::Bottom.index()]
                        .read(cx)
                        .is_target_open(),
                    "移到 Work 底部按钮、托盘底边及其下方留白不应打开底栏"
                );
            });
        }
    }
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "input-card"), card);

    // 从纸内继续向下推动到纸外留白，仍可主动唤出底栏。
    for y in [content.bottom() - px(7.), window_bottom - px(1.)] {
        cx.simulate_mouse_move(point(send.center().x, y), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(
            app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open(),
            "Work 输入列下方的纸外留白仍须保留可达的底缘入口"
        );
    });
    settle(&mut cx);
    let editor = bounds(&mut cx, "input-card-editor");
    cx.simulate_mouse_move(editor.center(), None, Modifiers::none());
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "input-card"), card);
}

/// 左侧图标与模型一起下移后,移到控件下沿及留白不能把底栏推开并顶走输入区。
#[gpui::test]
fn code_model_controls_do_not_open_the_bottom_bar(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    click_control(&mut cx, "panel-mode-code");
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let model_row = bounds(&mut cx, "code-model-row");
    let model = bounds(&mut cx, "model-selector");
    let monitor = bounds(&mut cx, "code-monitor-icon");
    let content = bounds(&mut cx, "primary-body");
    let window_bottom = cx.update(|window, _| window.viewport_size().height);
    assert_eq!(
        content.bottom() - card.bottom(),
        px(crate::ai_input::CODE_CARD_BOTTOM_GAP)
    );
    for control in [monitor, model] {
        for y in [
            model_row.top() + px(1.),
            model_row.bottom() - px(1.),
            content.bottom() - px(1.),
        ] {
            cx.simulate_mouse_move(point(control.center().x, y), None, Modifiers::none());
            cx.read(|cx| {
                assert!(
                    !app.read(cx).spacers[Edge::Bottom.index()]
                        .read(cx)
                        .is_target_open(),
                    "移到 Code 左侧图标、模型栏下沿及其下方留白不应打开底栏"
                );
            });
        }
    }
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "input-card"), card);

    // 从纸内继续向下推动到纸外留白，仍可主动唤出底栏。
    for y in [content.bottom() - px(7.), window_bottom - px(1.)] {
        cx.simulate_mouse_move(point(model.center().x, y), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(
            app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open(),
            "Code 输入列下方的纸外留白仍须保留可达的底缘入口"
        );
    });
    settle(&mut cx);
    let editor = bounds(&mut cx, "input-card-editor");
    cx.simulate_mouse_move(editor.center(), None, Modifiers::none());
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "input-card"), card);
}

/// 保护范围跟随窗口布局;Work 与 Code 输入列共用窄底缘保护，卡片两侧和未挂载输入区的页面仍按普通规则展开。
#[gpui::test]
fn code_input_bottom_rules_follow_layout_and_end_when_hidden(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for mode in ["panel-mode-work", "panel-mode-code"] {
        click_control(&mut cx, mode);
        settle(&mut cx);
        for (width, height) in [(1600., 900.), (1200., 700.), (800., 600.)] {
            cx.simulate_resize(size(px(width), px(height)));
            settle(&mut cx);
            let card = bounds(&mut cx, "input-card");
            let content_bottom = bounds(&mut cx, "content").bottom();
            for x in [card.left() + px(1.), card.right() - px(1.)] {
                cx.read(|cx| {
                    assert_eq!(
                        app.read(cx)
                            .main_content
                            .pointer_region(point(x, content_bottom - px(7.)), cx),
                        PointerRegion::InputColumn,
                        "当前挂载的输入列应提供窄底缘保护: 模式 {mode}"
                    );
                });
                for distance in [30., 20., 7.] {
                    cx.simulate_mouse_move(
                        point(x, content_bottom - px(distance)),
                        None,
                        Modifiers::none(),
                    );
                }
                cx.read(|cx| {
                    assert!(!app.read(cx).spacers[Edge::Bottom.index()]
                        .read(cx)
                        .is_target_open());
                });
            }
        }
    }

    let card = bounds(&mut cx, "input-card");
    let input_x = card.center().x;
    let outside_x = card.right() + px(16.);
    let input_y = bounds(&mut cx, "content").bottom() - px(7.);
    let router = cx.read(|cx| app.read(cx).router.clone());
    for (x, mode, page) in [
        (outside_x, Some("panel-mode-work"), Page::Agent),
        (outside_x, Some("panel-mode-code"), Page::Agent),
        (input_x, Some("panel-mode-code"), Page::Workbench),
        (input_x, None, Page::Library),
        (input_x, None, Page::Schedule),
    ] {
        if let Some(mode) = mode {
            click_control(&mut cx, mode);
        }
        cx.update(|_, cx| {
            router.update(cx, |router, cx| router.go_to(page, cx));
            assert_eq!(
                app.read(cx)
                    .main_content
                    .pointer_region(point(x, input_y), cx),
                PointerRegion::Normal,
                "路由通知还没触发重画时，主区也不能继续使用隐藏输入卡的几何"
            );
        });
        settle(&mut cx);
        assert_eq!(cx.debug_bounds("input-card").is_some(), page == Page::Agent);
        for distance in [30., 20.] {
            cx.simulate_mouse_move(point(x, px(600. - distance)), None, Modifiers::none());
        }
        cx.read(|cx| {
            assert!(
                app.read(cx).spacers[Edge::Bottom.index()]
                    .read(cx)
                    .is_target_open(),
                "输入区之外应恢复普通底缘入口: 页面 {page:?}, 模式入口 {mode:?}"
            );
        });
        let center = bounds(&mut cx, "content").center();
        cx.simulate_mouse_move(center, None, Modifiers::none());
        settle(&mut cx);
    }
}

#[gpui::test]
fn bottom_bar_expands_below_main_content(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    push_bottom(&mut cx, BOTTOM_EDGE_X);
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let toggle = bounds(&mut cx, "status-panel-toggle");
    let window_bottom = cx.update(|window, _| window.viewport_size().height);
    assert_eq!(
        toggle.size,
        size(
            px(crate::chrome::NAV_ITEM_SIZE),
            px(crate::chrome::NAV_ITEM_SIZE)
        ),
        "底栏开关与左栏共用整格悬停、点击区域"
    );
    assert_eq!(
        toggle.center(),
        point(px(BAR_SIZE / 2.), window_bottom - px(BAR_SIZE / 2.)),
        "扩大开关命中区不能移动原有图标中心"
    );
    let padding = point(toggle.left() + px(1.), toggle.center().y);
    // 从窗口外接近,避免横穿底栏时顺带触发左缘展开手势。
    cx.simulate_mouse_move(
        point(padding.x, padding.y + px(60.)),
        None,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(padding, None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let background = gpui::rgb(crate::theme::LIGHT.bar_bg_hover).into();
        let scale = window.scale_factor();
        assert!(
            window.painted_quads().into_iter().any(|quad| {
                quad.background == background
                    && quad.bounds.map(|value| px(value.0 / scale)) == toggle
            }),
            "指针位于开关外圈留白时也应绘制完整悬停底框"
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
        assert_eq!(bounds(&mut cx, "status-panel-toggle"), toggle);
    }
}

#[gpui::test]
fn bottom_bar_collapses_past_the_release_line(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    push_bottom(&mut cx, BOTTOM_EDGE_X);
    cx.simulate_mouse_move(point(px(BOTTOM_EDGE_X), px(820.)), None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn top_bar_expands_above_main_content(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn mouse_moves_outside_window_do_not_expand_bars(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for y in [870., 920.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

/// 左面板对 `position` 报告的交互范围。
fn sidebar_region(
    app: &Entity<AsterApp>,
    cx: &mut VisualTestContext,
    position: Point<Pixels>,
) -> PointerRegion {
    cx.read(|cx| {
        app.read(cx)
            .sidebar_panel
            .read(cx)
            .pointer_region(position, cx)
    })
}

/// 在列表视口的 `x` 列上走一遍底缘手势:窄带唤出底栏,停在滚动条轨道上(仍在列表内)
/// 越过原收回线就关闭,收回后列表视口复原,离开列表回到普通规则。
fn assert_list_bottom_flow(app: &Entity<AsterApp>, cx: &mut VisualTestContext, x: Pixels) {
    let window_bottom = cx.update(|window, _| window.viewport_size().height);
    let closed_viewport = bounds(cx, "sidebar-session-lists");
    // 从窄带外向下移动一像素即进入，不依赖普通边缘手势的累计推动距离。
    for distance in [7., 6.] {
        cx.simulate_mouse_move(
            point(x, window_bottom - px(distance)),
            None,
            Modifiers::none(),
        );
    }
    cx.read(|cx| {
        assert!(
            app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open(),
            "列表空白和两侧留白也应在进入 6px 底缘时立即唤出底栏：x={x}"
        );
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let viewport = bounds(cx, "sidebar-session-lists");
    let on_track = point(
        viewport.right() - px(crate::scrollbar::EDGE_GAP + 1.),
        viewport.bottom() - px(BAR_SIZE * 2.),
    );
    assert!(window_bottom - on_track.y > px(BAR_SIZE * 2.));
    assert_eq!(
        sidebar_region(app, cx, on_track),
        PointerRegion::SessionList,
        "滚动条轨道位于列表视口内"
    );
    cx.simulate_mouse_move(on_track, None, Modifiers::none());
    cx.read(|cx| {
        assert!(
            !app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open(),
            "仍在列表内向上超过原收回线就应关闭底栏，不必移到主区"
        );
    });
    cx.executor()
        .advance_clock(Timing::Spacer.hide_delay() + Duration::from_millis(10));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        bounds(cx, "sidebar-session-lists"),
        closed_viewport,
        "鼠标留在列表内，底栏收回后也须恢复完整列表视口"
    );

    let outside = bounds(cx, "content").center();
    assert_eq!(sidebar_region(app, cx, outside), PointerRegion::Normal);
    cx.simulate_mouse_move(outside, None, Modifiers::none());
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open());
    });
}

/// 短列表下方的空白仍属于列表视口,走列表的窄底缘入口与原收回线。
#[gpui::test]
fn the_blank_below_a_short_list_uses_the_list_bottom_rules(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let (app, mut cx) = app_with_project(cx, project);
    let viewport = bounds(&mut cx, "sidebar-session-lists");
    let below_content = point(viewport.center().x, viewport.bottom() - px(1.));
    assert!(bounds(&mut cx, "workspace-section-toggle").bottom() < below_content.y);
    assert_eq!(
        sidebar_region(&app, &mut cx, below_content),
        PointerRegion::SessionList,
        "短列表下方的空白仍属于列表视口"
    );
    assert_list_bottom_flow(&app, &mut cx, below_content.x);
}

/// 长列表把内容延伸到窗口底部,目录行两侧留白沿用相同的窄底缘入口。
#[gpui::test]
fn the_side_margins_of_a_long_list_use_the_list_bottom_rules(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let (app, mut cx) = app_with_project(cx, project.clone());
    project.update(&mut cx, |project, cx| {
        let folders = (0..30)
            .map(|index| std::env::temp_dir().join(format!("aster-edge-sidebar-{index}")))
            .collect();
        project.restore_folders(folders, None, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let viewport = bounds(&mut cx, "sidebar-session-lists");
    let near_bottom = point(viewport.center().x, viewport.bottom() - px(1.));
    assert!(bounds(&mut cx, "workspace-folder-29-toggle").bottom() > viewport.bottom());
    assert_eq!(
        sidebar_region(&app, &mut cx, near_bottom),
        PointerRegion::SessionList
    );
    for x in [viewport.left() + px(1.), viewport.right() - px(1.)] {
        assert_eq!(
            sidebar_region(&app, &mut cx, point(x, near_bottom.y)),
            PointerRegion::SessionList,
            "目录行两侧留白仍属于列表视口"
        );
        assert_list_bottom_flow(&app, &mut cx, x);
    }
}

/// 列表卸载后旧范围不能再改变手势:换到没有列表的页、或面板目标刚收回时,
/// 原列表位置都回到普通规则。
#[gpui::test]
fn an_unmounted_list_no_longer_claims_the_bottom_edge(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let (app, mut cx) = app_with_project(cx, project);
    let viewport = bounds(&mut cx, "sidebar-session-lists");
    let near_bottom = point(viewport.center().x, viewport.bottom() - px(1.));
    assert_eq!(
        sidebar_region(&app, &mut cx, near_bottom),
        PointerRegion::SessionList
    );

    let (router, panel) = cx.read(|cx| {
        let app = app.read(cx);
        (app.router.clone(), app.sidebar_panel.clone())
    });
    for page in [Page::Workbench, Page::Library, Page::Schedule] {
        router.update(&mut cx, |router, cx| router.go_to(page, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.debug_bounds("sidebar-session-lists").is_none());
        cx.read(|cx| {
            assert_eq!(
                panel.read(cx).pointer_region(near_bottom, cx),
                PointerRegion::Normal,
                "切换页面后不能复用旧列表的范围"
            );
        });
    }

    router.update(&mut cx, |router, cx| router.go_to(Page::Agent, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.read(|cx| {
        assert_eq!(
            panel.read(cx).pointer_region(near_bottom, cx),
            PointerRegion::SessionList
        );
    });
    panel.update(&mut cx, |panel, cx| panel.toggle(cx));
    // 目标刚收回、旧 ScrollHandle 几何还在时就须恢复普通规则，不押在下一次绘制上。
    cx.read(|cx| {
        assert!(!panel.read(cx).is_target_open());
        assert_eq!(
            panel.read(cx).pointer_region(near_bottom, cx),
            PointerRegion::Normal
        );
    });
}

#[gpui::test]
fn sidebar_bottom_gesture_ignores_the_clipped_area_during_reopen(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let (app, mut cx) = app_with_project(cx, project);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let panel = cx.read(|cx| app.read(cx).sidebar_panel.clone());
    panel.update(&mut cx, |panel, cx| panel.close(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    wait(&mut cx, panel_close_ms());
    assert!(cx.debug_bounds("sidepanel").is_none());

    panel.update(&mut cx, |panel, cx| panel.open(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    wait(&mut cx, panel_close_ms() / 4);
    let visible = bounds(&mut cx, "sidepanel");
    let layout = bounds(&mut cx, "sidebar-session-lists");
    assert!(
        visible.size.width > px(0.) && visible.size.width < layout.size.width,
        "重开动画中应只露出一部分固定宽度的列表：面板 {visible:?}，列表 {layout:?}"
    );
    // 只从实际绘制边界取点；内部布局保持原宽度，不能拿它当作已经露出的交互区。
    let inside = point(visible.center().x, layout.center().y);
    let outside = point((visible.right() + layout.right()) / 2., layout.center().y);
    assert!(visible.contains(&inside) && layout.contains(&inside));
    assert!(layout.contains(&outside) && !visible.contains(&outside));
    assert!(bounds(&mut cx, "content").contains(&outside));
    cx.read(|cx| {
        assert_eq!(
            panel.read(cx).pointer_region(inside, cx),
            PointerRegion::SessionList,
            "已经露出的列表部分仍须使用列表底缘规则"
        );
        assert_eq!(
            panel.read(cx).pointer_region(outside, cx),
            PointerRegion::Normal,
            "固定布局内尚未露出的部分实际属于主区，不能套用列表的窄底缘规则"
        );
    });
}

/// 左柱带动效的导航格:动效触发盒与外壳同大。外壳的加深、提示与点击按整格算,
/// 触发盒只有图标大的话,指针落在外圈时图标加深了却不起播。
#[gpui::test]
fn a_nav_motion_trigger_fills_its_whole_cell(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    let path = Page::Schedule.icon();
    let cell = bounds(&mut cx, path);
    let trigger = bounds(
        &mut cx,
        Box::leak(format!("{path}-motion").into_boxed_str()),
    );
    assert_eq!(trigger, cell);
    assert_eq!(cell.size.width, px(crate::chrome::NAV_ITEM_SIZE));
}
