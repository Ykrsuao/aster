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

fn show_actions(cx: &mut VisualTestContext, selector: &'static str) {
    let actions = bounds(cx, selector);
    let approach = point(bounds(cx, "content").center().x, actions.center().y);
    cx.simulate_mouse_move(approach, None, Modifiers::none());
    cx.simulate_mouse_move(actions.center(), None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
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

/// 会话页、右面板普通展开时的右面板上限。规则在 `space_budget.rs` 测,这里只取结论,
/// 量「拖到多宽就钉死」——测试与生产穿过同一个 module,不在这里再抄一遍算式。
fn chat_right_limit(content_width: f32) -> f32 {
    let open = RightPanelState {
        open: true,
        fullscreen: false,
    };
    allocate(content_width, Page::Chat, open).right_normal_max
}

fn drag_right_panel(cx: &mut VisualTestContext, distance: f32) {
    let start = begin_right_panel_drag(cx);
    let end = point(start.x - px(distance), start.y);
    cx.simulate_mouse_move(end, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(end, MouseButton::Left, Modifiers::none());
}

fn assert_input_fits_beside_right_panel(cx: &mut VisualTestContext) {
    let card = bounds(cx, "input-card");
    let content = bounds(cx, "content");
    let right = bounds(cx, "right-panel");
    assert!(card.size.width >= px(CARD_MIN_W), "输入卡太窄: {card:?}");
    assert!(card.origin.x >= content.origin.x, "输入卡越过左边界");
    assert!(
        card.origin.x + card.size.width <= right.origin.x,
        "输入卡被右面板遮挡: card={card:?}, right={right:?}"
    );
}

#[gpui::test]
fn automatically_closing_the_left_panel_remembers_width_and_stops_its_drag(
    cx: &mut TestAppContext,
) {
    let (app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let start = begin_panel_drag(&mut cx, "sidepanel-resize-handle", 1.);
    let wider = point(start.x + px(124.), start.y);
    cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
    let saved = bounds(&mut cx, "sidepanel").size.width;
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.run_until_parked();
    cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
    cx.read(|cx| assert!(!app.read(cx).sidebar_panel.read(cx).is_target_open()));
    cx.simulate_mouse_up(wider, MouseButton::Left, Modifiers::none());
    cx.simulate_resize(size(px(1600.), px(900.)));
    cx.run_until_parked();
    cx.read(|cx| assert!(!app.read(cx).sidebar_panel.read(cx).is_target_open()));
    cx.update(|_, cx| {
        app.read(cx)
            .sidebar_panel
            .clone()
            .update(cx, |panel, cx| panel.toggle(cx));
    });
    cx.run_until_parked();
    assert_eq!(bounds(&mut cx, "sidepanel").size.width, saved);
}

/// 空间预算接线的整窗冒烟:页面、实测宽度、右面板状态真的送进了 `space_budget::allocate`,
/// 它的两条结论也真的落到了左面板与右面板上。规则本身(临界宽度、全屏豁免、空白页、上限)
/// 在 `space_budget.rs` 用表格测,这里不重复。
#[gpui::test]
fn returning_to_chat_applies_the_small_window_policy(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    for page in [Page::Workbench, Page::Library, Page::Chat] {
        cx.update(|_, cx| {
            app.read(cx)
                .router
                .clone()
                .update(cx, |router, cx| router.go_to(page, cx));
        });
        cx.simulate_resize(size(px(800.), px(600.)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.read(|cx| {
            assert_eq!(
                app.read(cx).sidebar_panel.read(cx).is_target_open(),
                page != Page::Chat
            )
        });
    }
    assert_input_fits_beside_right_panel(&mut cx);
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
    // 就在按钮列 4px 容差之外，仍应采用普通的 31px 入口与累计推动。
    let x = bounds(&mut cx, "right-panel-fullscreen").left() - px(5.);
    assert!(x > bounds(&mut cx, "right-panel").left());
    cx.read(|cx| {
        assert_eq!(
            app.read(cx)
                .right_panel
                .read(cx)
                .pointer_region(point(x, px(20.))),
            PointerRegion::Normal
        );
    });
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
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
    let content = bounds(&mut cx, "content");
    for (index, panel_open) in [true, false, true].into_iter().enumerate() {
        if index > 0 {
            toggle_right_panel(&app, &mut cx);
        }
        assert_eq!(bounds(&mut cx, "content"), content);
        let body = bounds(&mut cx, "primary-body");
        assert_eq!(
            (body.top(), body.bottom()),
            (content.top(), content.bottom()),
            "标题栏应放在主区内部，不能从正文的完整高度中另扣一行"
        );
        if panel_open {
            let title = bounds(&mut cx, "content-title-bar");
            let tabs = bounds(&mut cx, "right-panel-tab-bar");
            assert_eq!(title.top(), body.top());
            assert_eq!(title.left(), body.left());
            assert_eq!(title.right(), body.right());
            assert!(title.bottom() <= body.bottom());
            assert_eq!(
                (title.top(), title.bottom()),
                (tabs.top(), tabs.bottom()),
                "主区内部标题栏应与右面板标签栏齐高"
            );
        } else {
            assert!(cx.debug_bounds("content-title-bar").is_none());
        }
    }
}

/// 逐帧观察两个真实布局区域的接缝，能抓到面板与让位各自计时或误用目标宽度。
#[gpui::test]
fn right_panel_and_primary_content_share_the_same_edge_throughout_motion(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));

    for opening in [false, true] {
        let mut previous_width = if opening {
            0.
        } else {
            f32::from(bounds(&mut cx, "right-panel").size.width)
        };
        toggle_right_panel(&app, &mut cx);
        for _ in 0..3 {
            wait(&mut cx, 100);
            let primary = bounds(&mut cx, "primary-body");
            let panel = bounds(&mut cx, "right-panel");
            assert!(
                f32::from(primary.right() - panel.left()).abs() < 0.01,
                "主内容与面板必须在同一位置交接: primary={primary:?}, panel={panel:?}"
            );
            let width = f32::from(panel.size.width);
            assert!(
                if opening {
                    width > previous_width
                } else {
                    width < previous_width
                },
                "普通动画必须逐帧前进: opening={opening}, before={previous_width}, now={width}"
            );
            previous_width = width;
        }
        wait(&mut cx, 120);
    }
}

#[gpui::test]
fn right_panel_toggle_keeps_chat_content_at_the_same_vertical_position(cx: &mut TestAppContext) {
    let (app, mut visual) = app_with_right_panel(cx);
    // 直接使用面板开关，避免为点击底栏而先展开底边垫片，混入另一种高度变化。
    toggle_right_panel(&app, &mut visual);
    for _ in 0..3 {
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
    }
    let content = bounds(&mut visual, "content");
    let card = bounds(&mut visual, "input-card");
    assert!(visual.debug_bounds("empty-chat-title").is_none());
    let bottom_open = visual.read(|cx| {
        app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open()
    });

    for panel_open in [true, false] {
        toggle_right_panel(&app, &mut visual);
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(bounds(&mut visual, "content"), content);
        visual.read(|cx| {
            assert_eq!(
                app.read(cx).right_panel.read(cx).is_target_open(),
                panel_open
            );
            assert_eq!(
                app.read(cx).spacers[Edge::Bottom.index()]
                    .read(cx)
                    .is_target_open(),
                bottom_open,
                "只比较右面板开合，底边垫片必须保持原状态"
            );
        });
        let current_card = bounds(&mut visual, "input-card");
        assert_eq!(
            (current_card.top(), current_card.bottom()),
            (card.top(), card.bottom()),
            "输入卡不能被标题栏挤动：panel_open={panel_open}"
        );
        assert_eq!(
            visual.debug_bounds("empty-chat-title").is_some(),
            panel_open,
            "「聊天」标题只随展开的右面板出现"
        );
    }
}

/// **拖到最宽之后再进全屏,面板不许先缩回去**(2026-09-18 用户报的:进全屏时面板看着
/// 「先向右走了然后再向左」)。
///
/// 根因:端点重定采样「现在画面多宽」时用的是**动画自己的端点**(`animation_target`),
/// 而**拖拽是绕过动画直接改 `resize.width()` 的**——那个端点还停在开合时的 360,于是重定
/// 从 360 起跳:面板宽度先跳回 360(左缘猛向右缩),再铺满。
///
/// 卡片是这条的探针:让位块取的就是 `current_size`,起点错了它会先被推右。**只看结束态是
/// 看不出来的**——`fullscreen_never_moves_the_input_card` 从默认宽度 360 起步,那个端点恰好
/// 是对的,所以放过去了。
#[gpui::test]
fn entering_fullscreen_after_a_drag_does_not_shrink_the_panel_first(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    settle(&mut cx);

    // 拖到普通上限——这一步之后「动画端点」与真实宽度就脱钩了。
    let content = bounds(&mut cx, "content");
    let limit = chat_right_limit(f32::from(content.size.width));
    let initial = f32::from(bounds(&mut cx, "right-panel").size.width);
    drag_right_panel(&mut cx, limit - initial + 500.);
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "right-panel").size.width, px(limit));
    let resting = bounds(&mut cx, "input-card");

    click_control(&mut cx, "right-panel-fullscreen");
    let card = bounds(&mut cx, "input-card");
    assert!(
        card.origin.x <= resting.origin.x + px(1.),
        "进全屏那一帧卡片被推右了(面板先缩回去了):{} → {}",
        resting.origin.x,
        card.origin.x
    );
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "right-panel"), bounds(&mut cx, "content"));
}

/// **从最宽的面板进全屏**:面板必须正好等于主内容,卡片不许把它挤开。
///
/// 与 `fullscreen_never_moves_the_input_card` 的区别是**起点**:那条从默认宽度 360 进全屏,
/// 这条先把面板拖到普通上限(主内容的 60%)——那时「普通宽度」离「满屏宽度」最近,让位块与
/// 端点重定最容易算错(2026-09-18 用户报的正是这条路径:「拉大最大宽度然后点全屏,输入卡
/// 把面板往右挤」)。两种主内容宽度都跑:会话面板开着(1320)与收起(整窗),后者的上限被
/// 顶到 `MAX_WIDTH` 900。
#[gpui::test]
fn entering_fullscreen_from_the_widest_panel_fills_the_whole_content(cx: &mut TestAppContext) {
    for close_sidebar in [false, true] {
        let (app, mut cx) = app_with_right_panel(cx);
        if close_sidebar {
            app.update(&mut cx, |app, cx| {
                app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
            });
            settle(&mut cx);
        }

        // 拖到普通上限;拖过头也只钉在那里。
        let content = bounds(&mut cx, "content");
        let limit = chat_right_limit(f32::from(content.size.width));
        let initial = f32::from(bounds(&mut cx, "right-panel").size.width);
        drag_right_panel(&mut cx, limit - initial + 500.);
        settle(&mut cx);
        assert_eq!(
            bounds(&mut cx, "right-panel").size.width,
            px(limit),
            "收起会话面板={close_sidebar}:先要钉在普通上限上"
        );

        // 进全屏。
        click_control(&mut cx, "right-panel-fullscreen");
        let content = bounds(&mut cx, "content");
        let panel = bounds(&mut cx, "right-panel");
        assert_eq!(
            panel, content,
            "收起会话面板={close_sidebar}:全屏面板必须正好等于主内容——\
             左缘留缝就是「卡片把面板往右挤」"
        );
        let card = bounds(&mut cx, "input-card");
        assert!(
            card.origin.x >= content.origin.x
                && card.origin.x + card.size.width <= content.origin.x + content.size.width,
            "收起会话面板={close_sidebar}:卡片跑到主内容外了:card={card:?} content={content:?}"
        );
        settle(&mut cx);
    }
}

/// **进出全屏不许动输入卡**(2026-09-18 用户报的两次:退出时卡片被挤出主内容区、
/// 进全屏时卡片向右跳)。
///
/// 这条测试必须让动画**真的按时间走**,所以有三个不显然的讲究:
/// - **关闭 `reduce_motion`**:减少动态效果会立即兑现终态，观察不到过渡中途。
/// - **通过 `wait` / `settle` 送帧**:只推进虚拟时钟不会触发平台帧回调，
///   必须用与生产相同的帧通知驱动布局。
/// - **用 Escape 退出,并在退出后立刻量**:Escape 是退出全屏的另一条正式入口,也绕开了
///   「再点一次按钮」——面板按钮的提示向下弹、优先级更高,鼠标已经停在按钮上时那一下
///   点击会落在提示上。退出后立即量起点，随后送帧检查收回途中。
///
/// 守的是**卡片的位置与是否落在主内容区内**,不是「让位块多宽」——面板怎么让位是实现细节。
#[gpui::test]
fn fullscreen_never_moves_the_input_card(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));

    let inside = |card: Bounds<Pixels>, content: Bounds<Pixels>| {
        card.origin.x >= content.origin.x
            && card.origin.x + card.size.width <= content.origin.x + content.size.width
    };
    let card_inside_content = |cx: &mut VisualTestContext, when: &str| {
        let content = bounds(cx, "content");
        let card = bounds(cx, "input-card");
        assert!(card.size.width > px(0.), "{when}:卡片被挤成 0 宽了");
        assert!(
            inside(card, content),
            "{when}:卡片跑出主内容区了:card={card:?} content={content:?}"
        );
        card.origin.x
    };

    // 让此刻在飞的动画(开合、左垫片)全部落地,面板才是稳定的普通态宽度。
    settle(&mut cx);
    let resting = card_inside_content(&mut cx, "普通态");

    // **进全屏**:面板从右往左盖上来。卡片下面要被盖住,但它自己**不该挪窝**——
    // 全屏多出来的那部分盖在内容上、不占行。只让 `settle` 在最后跑,所以下面这条
    // 量的就是过渡途中那一帧(用户看到「向右移动」的正是它)。
    click_control(&mut cx, "right-panel-fullscreen");
    let entering = card_inside_content(&mut cx, "进全屏的途中");
    assert!(
        entering <= resting + px(1.),
        "进全屏不许把卡片往右推:普通态在 {resting:?},进全屏途中跑到 {entering:?}"
    );

    settle(&mut cx);
    assert_eq!(
        bounds(&mut cx, "right-panel"),
        bounds(&mut cx, "content"),
        "面板应当已经停在满屏宽度上,否则退出这一段没被测到"
    );
    assert_eq!(
        card_inside_content(&mut cx, "全屏态"),
        resting,
        "全屏态卡片要停在原处(被面板盖住),不跟着面板挪"
    );

    // **退出全屏**:面板从满屏宽度往回收,收回途中它仍远大于普通宽度。
    cx.simulate_keystrokes("escape");
    let content = bounds(&mut cx, "content");
    let panel = bounds(&mut cx, "right-panel");
    assert!(
        panel.size.width > content.size.width * 0.9,
        "Escape 退出也必须从满屏宽度开始收(实测面板 {:?},主内容 {:?})——\
         一帧跳回普通宽度就是「退出没有动画」",
        panel.size.width,
        content.size.width
    );
    assert_eq!(
        card_inside_content(&mut cx, "退出全屏的途中"),
        resting,
        "退出全屏也不许动卡片:它就地被揭开,既不外戳也不右移"
    );
    settle(&mut cx);
    assert_eq!(card_inside_content(&mut cx, "退出并停稳后"), resting);
}

/// 输入卡在**够宽的主内容**里必须停在 `CARD_MAX_W` 上,且不早不晚正好是这个数。
///
/// 上限是输入卡宽度的唯一来源(`flex_1` + `max_w`,纸更窄才收窄),所以「卡看起来多宽」
/// 这件事只能在这里量。2026-09-19 用户四次要求调整时改的都是这个常量
/// (760 → 700 → 600 → 650 → 680,最后一步是用户直接报的数),之前它没有测试守着——
/// `fullscreen_never_moves_the_input_card` 一类只断言卡片**位置**不越界,把上限调到 1000
/// 它们照样全绿。
///
/// 断言写成「等于常量」而不是「等于 680」:测试不该复述字面量,常量再动一次时
/// 这条测试要继续有意义。
///
/// 变异验证(把常量改成 900 看它红不红)顺带暴露了上限**不是**卡片宽度的唯一约束:
/// 900 时实测卡片 864,那时接管的是「主内容宽 − 两侧 `CARD_MARGIN`」。所以上限一旦
/// 抬到那附近,这条测试报出的 left 会小于常量——那是上游约束踩住了,不是夹具坏了;
/// 看到 `left: 864px / right: 900px` 就往那个方向读,别去改夹具。
#[gpui::test]
fn the_input_card_stops_at_its_width_cap(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    assert_eq!(
        card.size.width,
        px(crate::ai_input::CARD_MAX_W),
        "卡片没有停在宽度上限上——纸够宽时它就该是这个宽度"
    );
}

/// 输入卡的总高必须等于它自己那套竖向节奏的加法,一项不多一项不少。
///
/// 2026-09-19 用户要求「高度矮一点点」时才补的这条:在此之前竖向节奏只写在
/// `ai_input.rs` 的注释里,既不是常量也没测试——改高度得先对注释反推总高是哪几段
/// 加起来,改完也没人告诉你总高变了多少。横向的上限早有常量 + 测试,竖向一直裸着。
///
/// 加法逐项:顶留白 + 文本行 + **文本下方余量**(唯一的弹性段)+ 图标行 + 卡底留白,
/// 再各加一条上下 1px 描边,加上卡底托盘(`BAR_SIZE`,与底栏同规格)。
/// 每一段都从 `ai_input` 的常量取,"2" 是上下两条描边。
///
/// 这里**不再**重复断言「加法 == `CARD_TOTAL_H`」:那条已由 `ai_input.rs` 的
/// `const _: () = assert!(...)` 在编译期守住,重复一遍只是第二个真相来源。
/// 这里只守「渲染出来的卡高 == 加法」。
///
/// **变异验证要断的是接线,不是常量值**:把 `CARD_TEXT_SLACK` 从 26 改成 40,这条
/// 测试照样绿——常量同时出现在「渲染」和「加法」两侧,调它等于把尺子一起挪了,
/// 它守不住「用户报的高度」是否等于设计的高度(那件事归编译期自检 +
/// `the_input_card_stays_the_height_the_user_asked_for`)。真正会红的是**接线断掉**:
/// 把 `.pb(px(CARD_TEXT_SLACK))` 写成 `.pb(px(CARD_TEXT_SLACK + 10.))`,实测比加法多 10,
/// 立刻红。所以这条测试守的是「加法与渲染用的是同一组数」,不是「这个数是几」——
/// 想改卡高就改常量,想抓「改了没接上」就靠这条。
#[gpui::test]
fn the_input_card_height_follows_its_rhythm(cx: &mut TestAppContext) {
    use crate::ai_input::{
        CARD_BOTTOM_PAD, CARD_ICON_ROW_H, CARD_LINE_H, CARD_TEXT_SLACK, CARD_TOP_PAD,
    };
    use crate::chrome::BAR_SIZE;
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let expected = CARD_TOP_PAD
        + CARD_LINE_H
        + CARD_TEXT_SLACK
        + CARD_ICON_ROW_H
        + CARD_BOTTOM_PAD
        + 2.
        + BAR_SIZE;
    assert_eq!(
        card.size.height,
        px(expected),
        "卡高与竖向节奏对不上——某一段改了但没同步进这条加法(实测 {} ,加法 {})",
        f32::from(card.size.height),
        expected
    );
}

/// 卡高必须等于**用户点名的那个总高**(`CARD_TOTAL_H`),而不是「各段加起来是它自己」。
///
/// 与 `the_input_card_height_follows_its_rhythm` 的分工:那条守「渲染与加法用的是同一组数」,
/// 这条守「渲染出来的就是用户要的那个数」。前者不能替代这条——把行高从 23 改成 30,
/// 渲染和加法会一起漂,前者照样绿,而用户要的 151 已经没了。反过来这条也替代不了前者:
/// 常量对得上而接线掉了(`pb` 用了别的值)时,只有前者会红。
///
/// (成分之间「加法 == 总高」那一层不在这里也不在前者,已提到 `ai_input.rs` 的
/// `const _: () = assert!(...)`,**编译期**就拦。)
///
/// 用户 2026-09-19 直接报的数是 135(上一档 132、再上一档 140),2026-10-28 按「高一些」
/// 升到 143、「再高一些」升到 151,所以这里断言的是需求,不是巧合。要改它,先有用户的新要求。
#[gpui::test]
fn the_input_card_stays_the_height_the_user_asked_for(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let card = bounds(&mut cx, "input-card");
    assert_eq!(
        card.size.height,
        px(crate::ai_input::CARD_TOTAL_H),
        "卡高不是用户点名的那个数了(实测 {},要求 {})——某一段被单独调过,\
         或者新加了一段没并进总高",
        f32::from(card.size.height),
        crate::ai_input::CARD_TOTAL_H
    );
}

/// OD 的外扩画布只服务于归位路径，不能挤占字标与输入卡之间的净距。
#[gpui::test]
fn pixel_wordmark_keeps_its_size_and_clearance_above_the_input_card(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let wordmark = bounds(&mut cx, "rivus-wordmark");
    let card = bounds(&mut cx, "input-card");
    assert_eq!(wordmark.size, size(px(223.), px(55.)));
    assert_eq!(card.top() - wordmark.bottom(), px(100.));
    assert_eq!(wordmark.center().x, card.center().x);
}

/// 等一档动画走完,再把这一帧画出来。
fn settle(cx: &mut VisualTestContext) {
    wait(cx, 500);
}

/// 本帧画出来的把手条色块(与裁切求交后的可见部分);不复述组件里的尺寸。
fn sidebar_grip(cx: &mut VisualTestContext, color: u32) -> Option<Bounds<Pixels>> {
    cx.update(|window, _| {
        let background: gpui::Background = gpui::rgb(color).into();
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .find(|quad| quad.background == background)
            .map(|quad| {
                let visible = quad.bounds.intersect(&quad.content_mask.bounds);
                visible.map(|value| px(value.0 / scale))
            })
    })
}

/// 「骑线」= 分界线严格落在条内、两边都有墨,且中线偏差不超过半像素(奇数条宽取整的余量)。
fn assert_grip_rides(grip: Bounds<Pixels>, edge: Pixels) {
    assert!(
        grip.left() < edge && edge < grip.right(),
        "把手条应骑在分界线上: {grip:?} vs {edge:?}"
    );
    assert!(
        (grip.center().x - edge).abs() <= px(0.5),
        "把手条中线偏离分界线"
    );
}

/// 本帧可见部分与 `area` 相交的 `color` 色块,各自的绘制次序。gpui 的 `Scene` 给每块
/// 分配的 `order` 比与它相交、先画的每一块都大,所以相交的两块里 `order` 大的压在上面。
fn quad_orders_over(cx: &mut VisualTestContext, color: u32, area: Bounds<Pixels>) -> Vec<u32> {
    cx.update(|window, _| {
        let background: gpui::Background = gpui::rgb(color).into();
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == background)
            .filter(|quad| {
                let visible = quad.bounds.intersect(&quad.content_mask.bounds);
                visible.map(|value| px(value.0 / scale)).intersects(&area)
            })
            .map(|quad| quad.order)
            .collect()
    })
}

/// 左面板把手条:悬停才出现(浅)、按住就加深,骑在面板右缘上、上下居中。
/// 取真实绘制的色块;骑线要靠 `deferred` 逃出面板裁切,
/// 裁切还在的话色块整个落在面板内、碰不到分界线。
/// 「按住」从按下算起、不等拖拽开始:gpui 要移动超过 2px 才开始拖拽,用户按住不动时
/// 就要看到深色(2026-10-28)。
#[gpui::test]
fn the_sidebar_grip_rides_the_panel_edge(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    let panel = bounds(&mut cx, "sidepanel");
    let handle = bounds(&mut cx, "sidepanel-resize-handle");
    assert_eq!(handle.center().x, panel.right(), "柄的中线应落在面板右缘");
    assert!(sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP).is_none());
    assert!(
        sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).is_none(),
        "启动时不该显示成按住"
    );

    let content = bounds(&mut cx, "content");
    cx.simulate_mouse_move(
        point(content.center().x, handle.center().y),
        None,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(handle.center(), None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let idle = sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP).expect("悬停柄时应显示浅色把手条");
    assert_grip_rides(idle, panel.right());
    assert_eq!(idle.center().y, panel.center().y, "把手条应上下居中");
    assert!(sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).is_none());

    // 按下不动:拖拽还没开始,把手条也要立即加深。
    cx.simulate_mouse_down(handle.center(), MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let pressed =
        sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).expect("按住柄时应显示深色把手条");
    assert_grip_rides(pressed, panel.right());
    assert!(sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP).is_none());
    // 原地松手:回到悬停的浅色。
    cx.simulate_mouse_up(handle.center(), MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).is_none(),
        "原地松手后不该还是深色"
    );
    assert!(sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP).is_some());

    let start = begin_panel_drag(&mut cx, "sidepanel-resize-handle", 1.);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let dragging =
        sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).expect("拖动时应显示深色把手条");
    assert_grip_rides(dragging, bounds(&mut cx, "sidepanel").right());
    assert!(sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP).is_none());
    cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE).is_none(),
        "拖完松手后不该还是深色"
    );
}

/// 右面板全屏时左缘正好压在分界线上:把手条仍要**画在**它上面、柄伸进主内容的那半边
/// 也仍要**接得住**悬停与按下。只提高 deferred 优先级管得住绘制、管不住命中(理由见
/// `drag_session::STRADDLE_PRIORITY`),所以两半分开断言:悬停与按下走的都是主内容一侧。
#[gpui::test]
fn the_sidebar_grip_stays_on_the_line_over_the_fullscreen_right_panel(cx: &mut TestAppContext) {
    let (_app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    click_control(&mut cx, "right-panel-fullscreen");
    settle(&mut cx);
    let panel = bounds(&mut cx, "sidepanel");
    let right = bounds(&mut cx, "right-panel");
    assert_eq!(
        right.left(),
        panel.right(),
        "前提:全屏右面板的左缘落在分界线上"
    );
    let handle = bounds(&mut cx, "sidepanel-resize-handle");
    assert_eq!(handle.center().x, panel.right(), "柄的中线应落在面板右缘");

    // 从右面板内部移进柄的主内容半边(分界线右侧 2px,仍在右面板范围内)。
    let content_side = point(panel.right() + px(2.), handle.center().y);
    assert!(right.contains(&content_side), "前提:取样点应落在右面板内");
    cx.simulate_mouse_move(right.center(), None, Modifiers::none());
    cx.simulate_mouse_move(content_side, None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let idle = sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP)
        .expect("悬停柄伸进右面板的那半边时应显示把手条");
    assert_grip_rides(idle, panel.right());
    // 可见区域照样骑线还不够:右面板的底若后画,条的主内容半边会被整块盖掉。
    let grip = quad_orders_over(&mut cx, crate::theme::RESIZE_GRIP, idle);
    let under = quad_orders_over(&mut cx, crate::theme::RIGHT_PANEL_BG, idle);
    assert_eq!(grip.len(), 1, "把手条应恰好一块");
    assert!(!under.is_empty(), "前提:全屏右面板应铺到把手条底下");
    assert!(
        under.iter().all(|&order| order < grip[0]),
        "全屏右面板画在把手条之上"
    );

    cx.simulate_mouse_down(content_side, MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let pressed = sidebar_grip(&mut cx, crate::theme::RESIZE_GRIP_ACTIVE)
        .expect("在柄伸进右面板的那半边按下时应加深");
    assert_grip_rides(pressed, panel.right());
}

/// 真实点击切模式,离页卸载后再回来,滑块必须仍覆盖当前选项。
/// 只测 ModeSwitch 的快照抓不到元素自己的动画时钟被重新创建。
#[gpui::test]
fn mode_slider_does_not_replay_after_returning_to_the_agent_page(cx: &mut TestAppContext) {
    for page in [Page::Workbench, Page::Library] {
        for elapsed in [50, 200] {
            let (app, mut cx) = app_with_right_panel(cx);
            cx.update(|_, cx| cx.set_reduce_motion(false));
            let router = cx.read(|cx| app.read(cx).router.clone());
            click_control(&mut cx, "panel-mode-code");
            wait(&mut cx, elapsed);
            let chat = bounds(&mut cx, "panel-mode-code");
            let slider = bounds(&mut cx, "panel-mode-slider");
            if elapsed == 200 {
                assert_eq!(slider.origin.x, chat.origin.x);
            } else {
                let work = bounds(&mut cx, "panel-mode-work");
                assert!(slider.origin.x > work.origin.x && slider.origin.x < chat.origin.x);
            }

            router.update(&mut cx, |router, cx| router.go_to(page, cx));
            assert!(cx.debug_bounds("panel-mode-slider").is_none());
            wait(&mut cx, 25);
            router.update(&mut cx, |router, cx| router.go_to(Page::Chat, cx));
            let chat = bounds(&mut cx, "panel-mode-code");
            assert_eq!(
                bounds(&mut cx, "panel-mode-slider").origin.x,
                chat.origin.x,
                "从 {page:?} 返回 Agent 时旧转场不能重新起播，离开前已过 {elapsed}ms",
            );
            assert!(
                cx.debug_bounds("panel-entry-schedule").is_none(),
                "模式仍应是 Chat"
            );
            wait(&mut cx, 50);
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, chat.origin.x);

            click_control(&mut cx, "panel-mode-work");
            wait(&mut cx, 200);
            let work = bounds(&mut cx, "panel-mode-work");
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, work.origin.x);
        }
    }
}

/// 收回途中和完全卸载后，两种正式重开入口都应直接显示当前模式。
#[gpui::test]
fn mode_slider_is_settled_after_reopening_with_buttons_or_a_held_drag(cx: &mut TestAppContext) {
    for dragging in [false, true] {
        for hidden_ms in [25, panel_close_ms()] {
            let (app, mut cx) = app_with_right_panel(cx);
            cx.update(|_, cx| cx.set_reduce_motion(false));
            let panel = cx.read(|cx| app.read(cx).sidebar_panel.clone());
            click_control(&mut cx, "panel-mode-code");
            wait(&mut cx, 50);
            let start = if dragging {
                let width = bounds(&mut cx, "sidepanel").size.width;
                let start = begin_panel_drag(&mut cx, "sidepanel-resize-handle", 1.);
                let closed = point(start.x + px(104. - f32::from(width)), start.y);
                cx.simulate_mouse_move(closed, MouseButton::Left, Modifiers::none());
                Some(start)
            } else {
                panel.update(&mut cx, |panel, cx| panel.toggle(cx));
                None
            };
            assert!(!panel.read_with(&cx, |panel, _| panel.is_target_open()));
            wait(&mut cx, hidden_ms);
            if hidden_ms == panel_close_ms() {
                assert!(cx.debug_bounds("panel-mode-slider").is_none());
            }

            if let Some(start) = start {
                let reopened = point(start.x + px(124.), start.y);
                cx.simulate_mouse_move(reopened, MouseButton::Left, Modifiers::none());
                cx.simulate_mouse_up(reopened, MouseButton::Left, Modifiers::none());
            } else {
                panel.update(&mut cx, |panel, cx| panel.toggle(cx));
            }
            assert!(panel.read_with(&cx, |panel, _| panel.is_target_open()));
            wait(&mut cx, 16);
            let chat = bounds(&mut cx, "panel-mode-code");
            assert_eq!(
                bounds(&mut cx, "panel-mode-slider").origin.x,
                chat.origin.x,
                "重开后滑块应落在 Chat: dragging={dragging}, hidden_ms={hidden_ms}",
            );
            wait(&mut cx, 200);
            let chat = bounds(&mut cx, "panel-mode-code");
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, chat.origin.x);
        }
    }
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

/// **左侧面板的开合也要看得见**(2026-09-18 用户要求「左面板也需要动画」)。
///
/// 它此前与让位块共用 150ms `ease_out_quint`:按 25fps 只有三四帧、七成距离压在前两帧,
/// 真机读成「没有动画」。现在与右侧面板同一档(400ms 缓入缓出)。
///
/// **关掉 `reduce_motion`** 才能量时长:减少动态效果会立即落定。
/// 量法是在收回途中送一帧——那时它必须还在屏上,而且比两端都窄。
#[gpui::test]
fn the_left_panel_takes_its_time_to_close(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    settle(&mut cx);
    let open = bounds(&mut cx, "sidepanel").size.width;
    assert!(open > px(0.), "左面板默认是开的");

    app.update(&mut cx, |app, cx| {
        app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
    });
    // 收回途中(200ms,还不到面板那一档的 400ms):必须还在屏上、还在动。
    wait(&mut cx, 200);
    let midway = cx.debug_bounds("sidepanel").map(|bounds| bounds.size.width);
    assert!(
        midway.is_some_and(|width| width > px(0.) && width < open),
        "左面板收回途中应当还看得见、且比两端都窄(实测 {midway:?},展开态 {open:?})——\
         200ms 就没影了说明它还在用让位块那一档(150ms)"
    );

    // 面板那一档的收回完整结束后(410ms + 余量)才该消失。
    wait(&mut cx, 250);
    assert!(
        cx.debug_bounds("sidepanel").is_none(),
        "左面板收回结束后应当已经退出布局"
    );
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
    let normal_limit = px(chat_right_limit(f32::from(content.size.width)));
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
    let normal_limit = chat_right_limit(f32::from(bounds(&mut cx, "content").size.width));
    let current = f32::from(bounds(&mut cx, "right-panel").size.width);
    assert!(current <= normal_limit, "边栏让位不能结束仍按住的拖拽");
    cx.simulate_mouse_up(returned, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn drag_events_after_button_fullscreen_are_ignored_until_release(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let normal_limit = px(chat_right_limit(f32::from(content.size.width)));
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
    let normal_limit = chat_right_limit(f32::from(content.size.width));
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
fn fullscreen_button_column_uses_narrow_entry_and_normal_top_release(cx: &mut TestAppContext) {
    fn settle(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.executor().advance_clock(Timing::Spacer.hide_delay());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    let (_, mut cx) = app_with_right_panel(cx);
    let closed_content = bounds(&mut cx, "content");
    let normal_panel = bounds(&mut cx, "right-panel");
    let button = bounds(&mut cx, "right-panel-fullscreen");
    assert_eq!(closed_content.top(), px(0.));

    // 正常靠近按钮中心和透明点击范围的下沿，不应误展开顶栏。
    for position in [
        button.center(),
        point(button.left() + px(2.), button.bottom() - px(2.)),
    ] {
        cx.simulate_mouse_move(
            point(position.x, position.y + px(60.)),
            None,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(position, None, Modifiers::none());
        settle(&mut cx);
        assert_eq!(bounds(&mut cx, "content"), closed_content);
        assert_eq!(bounds(&mut cx, "right-panel-fullscreen"), button);
    }

    let x = button.center().x;
    for y in [NARROW_TRIGGER + 2., NARROW_TRIGGER + 1.] {
        cx.simulate_mouse_move(point(x, px(y)), None, Modifiers::none());
        settle(&mut cx);
        assert_eq!(
            bounds(&mut cx, "content"),
            closed_content,
            "完整视图按钮列在进入最顶端 6px 前不能唤出顶栏"
        );
    }
    cx.simulate_mouse_move(point(x, px(NARROW_TRIGGER)), None, Modifiers::none());
    settle(&mut cx);
    let opened_content = bounds(&mut cx, "content");
    assert_eq!(
        opened_content.top(),
        closed_content.top() + px(BAR_SIZE),
        "按钮列从 7px 向上移动到 6px 就应展开顶栏，不能被按钮保护永久挡住"
    );
    assert_eq!(
        bounds(&mut cx, "right-panel-fullscreen").top(),
        button.top() + px(BAR_SIZE),
        "按钮随顶栏展开后的正常布局移动"
    );

    cx.simulate_mouse_move(point(x, px(40.)), None, Modifiers::none());
    settle(&mut cx);
    assert_eq!(
        bounds(&mut cx, "content"),
        opened_content,
        "鼠标下移到 40px 收回线上时顶栏仍应保持展开"
    );
    cx.simulate_mouse_move(point(x, px(41.)), None, Modifiers::none());
    settle(&mut cx);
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

    // 收回以后重新瞄准屏上的实际按钮，中心与下沿都应正常切换完整视图。
    for (use_lower_padding, fullscreen) in [(false, true), (true, false)] {
        let current_button = bounds(&mut cx, "right-panel-fullscreen");
        let position = if use_lower_padding {
            point(
                current_button.left() + px(2.),
                current_button.bottom() - px(2.),
            )
        } else {
            current_button.center()
        };
        cx.simulate_mouse_move(
            point(position.x, position.y + px(60.)),
            None,
            Modifiers::none(),
        );
        cx.simulate_mouse_move(position, None, Modifiers::none());
        settle(&mut cx);
        assert_eq!(bounds(&mut cx, "content"), closed_content);
        cx.simulate_click(position, Modifiers::none());
        settle(&mut cx);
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

/// 列表的空白和滚动条共用窄边入口与原收回线；卸载后的旧范围不能改变手势。
#[gpui::test]
fn sidebar_bottom_gesture_covers_the_whole_active_scroll_viewport(cx: &mut TestAppContext) {
    use crate::edge_gesture::PointerRegion;
    use crate::page::Page;

    fn assert_list_bottom_flow(app: &Entity<RivusApp>, cx: &mut VisualTestContext, x: Pixels) {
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
        cx.read(|cx| {
            assert_eq!(
                app.read(cx)
                    .sidebar_panel
                    .read(cx)
                    .pointer_region(on_track, cx),
                PointerRegion::SessionList,
                "滚动条轨道位于列表视口内"
            );
        });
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
        cx.read(|cx| {
            assert_eq!(
                app.read(cx)
                    .sidebar_panel
                    .read(cx)
                    .pointer_region(outside, cx),
                PointerRegion::Normal
            );
        });
        cx.simulate_mouse_move(outside, None, Modifiers::none());
        cx.read(|cx| {
            assert!(!app.read(cx).spacers[Edge::Bottom.index()]
                .read(cx)
                .is_target_open());
        });
    }

    let project = cx.new(|_| Project::new());
    let (app, mut cx) = app_with_project(cx, project.clone());
    let viewport = bounds(&mut cx, "sidebar-session-lists");
    let below_content = point(viewport.center().x, viewport.bottom() - px(1.));
    assert!(bounds(&mut cx, "recent-section-empty").bottom() < below_content.y);
    cx.read(|cx| {
        assert_eq!(
            app.read(cx)
                .sidebar_panel
                .read(cx)
                .pointer_region(below_content, cx),
            PointerRegion::SessionList,
            "短列表下方的空白仍属于列表视口"
        );
    });
    assert_list_bottom_flow(&app, &mut cx, below_content.x);

    // 长列表把内容延伸到窗口底部，两侧留白沿用相同的窄边入口。
    project.update(&mut cx, |project, cx| {
        let folders = (0..30)
            .map(|index| std::env::temp_dir().join(format!("rivus-edge-sidebar-{index}")))
            .collect();
        project.restore_folders(folders, None, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let viewport = bounds(&mut cx, "sidebar-session-lists");
    let near_bottom = point(viewport.center().x, viewport.bottom() - px(1.));
    assert!(bounds(&mut cx, "recent-section-empty").bottom() > viewport.bottom());
    cx.read(|cx| {
        assert_eq!(
            app.read(cx)
                .sidebar_panel
                .read(cx)
                .pointer_region(near_bottom, cx),
            PointerRegion::SessionList
        );
    });
    for x in [viewport.left() + px(1.), viewport.right() - px(1.)] {
        cx.read(|cx| {
            assert_eq!(
                app.read(cx)
                    .sidebar_panel
                    .read(cx)
                    .pointer_region(point(x, near_bottom.y), cx),
                PointerRegion::SessionList,
                "会话行两侧留白仍属于列表视口"
            );
        });
        assert_list_bottom_flow(&app, &mut cx, x);
    }

    let (router, panel) = cx.read(|cx| {
        let app = app.read(cx);
        (app.router.clone(), app.sidebar_panel.clone())
    });
    for page in [Page::Workbench, Page::Library] {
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

    router.update(&mut cx, |router, cx| router.go_to(Page::Chat, cx));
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
    use crate::edge_gesture::PointerRegion;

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

/// 启动时按最小宽度直接展开，不应重播一次从零展开的动画。
#[gpui::test]
fn the_left_panel_is_fully_open_on_the_first_frame(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_reduce_motion(false);
    });
    let mut app = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let view = cx.new(|cx| RivusApp::new(window, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    let app = app.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let expected = px(crate::resize_drag::MIN_W);
    assert_eq!(
        bounds(&mut cx, "sidepanel").size.width,
        expected,
        "正常动画模式下，启动首帧就应按最小宽度完全展开"
    );
    wait(&mut cx, 200);
    assert_eq!(
        bounds(&mut cx, "sidepanel").size.width,
        expected,
        "启动后左面板不应自行改变宽度"
    );

    // 首帧直接到位不能靠关闭全局动画实现，用户随后开合仍须经过中间宽度。
    app.update(&mut cx, |app, cx| {
        app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    wait(&mut cx, 200);
    let closing = bounds(&mut cx, "sidepanel").size.width;
    assert!(closing > px(0.) && closing < expected, "手动关闭仍应有动画");
    wait(&mut cx, 250);
    assert!(cx.debug_bounds("sidepanel").is_none());

    app.update(&mut cx, |app, cx| {
        app.sidebar_panel.update(cx, |panel, cx| panel.toggle(cx));
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    wait(&mut cx, 200);
    let opening = bounds(&mut cx, "sidepanel").size.width;
    assert!(opening > px(0.) && opening < expected, "手动展开仍应有动画");
    wait(&mut cx, 250);
    assert_eq!(bounds(&mut cx, "sidepanel").size.width, expected);
}

/// 标题的文字、箭头及右侧空白都能折叠，操作区前不能留点击死区。
#[gpui::test]
fn section_labels_chevrons_and_their_gap_toggle_only_their_own_content(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    for mode in ["panel-mode-work", "panel-mode-code"] {
        click_control(&mut cx, mode);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for (label, chevron, actions, empty, other_empty) in [
            (
                "workspace-section-label",
                "workspace-section-chevron",
                "workspace-section-actions",
                "workspace-section-empty",
                "recent-section-empty",
            ),
            (
                "recent-section-label",
                "recent-section-chevron",
                "recent-section-actions",
                "recent-section-empty",
                "workspace-section-empty",
            ),
        ] {
            for part in ["文字", "箭头", "间隙", "右侧空白", "右侧边缘"] {
                let label_bounds = bounds(&mut cx, label);
                let chevron_bounds = bounds(&mut cx, chevron);
                assert_eq!(label_bounds.center().y, chevron_bounds.center().y);
                assert!(chevron_bounds.left() > label_bounds.right());
                // 取操作区的实际边界，不拿 toggle 自身的宽度推导应可点击的空白。
                let right = bounds(&mut cx, actions).left();
                let click = match part {
                    "文字" => label_bounds.center(),
                    "箭头" => chevron_bounds.center(),
                    "间隙" => point(
                        (label_bounds.right() + chevron_bounds.left()) / 2.,
                        label_bounds.center().y,
                    ),
                    "右侧空白" => point(
                        (chevron_bounds.right() + right) / 2.,
                        label_bounds.center().y,
                    ),
                    _ => point(right - px(1.), label_bounds.center().y),
                };
                let recent_top = bounds(&mut cx, "recent-section-toggle").top();
                // 测试字体的“最近”字宽较窄，文字中心可能落在左柱手势区。
                // 从主区瞬移进入，不给无关的边缘展开手势累计横向位移。
                let approach = point(bounds(&mut cx, "content").center().x, click.y);
                cx.simulate_mouse_move(approach, None, Modifiers::none());
                cx.simulate_mouse_move(click, None, Modifiers::none());
                assert_eq!(
                    bounds(&mut cx, label),
                    label_bounds,
                    "{mode}/{label}/{part}: 点击前标题不应因边栏手势移动"
                );
                cx.simulate_click(click, Modifiers::none());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds(empty).is_none(),
                    "{mode}/{label}/{part}: 点击 {click:?} 后分组应收起"
                );
                assert!(cx.debug_bounds(other_empty).is_some(), "另一个分组保持展开");
                let recent_after = bounds(&mut cx, "recent-section-toggle").top();
                assert_eq!(
                    recent_top - recent_after,
                    px(if empty == "workspace-section-empty" {
                        30.
                    } else {
                        0.
                    }),
                    "收起工作区应移除 18px 空态及 12px 间距，不能留下空白占位"
                );

                cx.simulate_click(click, Modifiers::none());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds(empty).is_some(),
                    "{mode}/{label}/{part}: 再次点击应恢复空态"
                );
                assert_eq!(bounds(&mut cx, "recent-section-toggle").top(), recent_top);
            }
        }
    }
}

/// 操作按钮不属于折叠命中区；隐藏内容不能因切模式或重开面板而复位。
#[gpui::test]
fn section_visibility_survives_mode_and_panel_changes_without_actions_toggling_it(
    cx: &mut TestAppContext,
) {
    // 工作区加号已有真实行为；这里只验折叠命中区，不能启动系统选择器。
    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            Box::pin(async { PickOutcome::Cancelled })
        }))
    });
    let (_, mut cx) = app_with_project(cx, project);
    click_control(&mut cx, "workspace-section-toggle");
    click_control(&mut cx, "panel-mode-code");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_some());

    click_control(&mut cx, "recent-section-toggle");
    click_control(&mut cx, "panel-mode-work");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_none());

    click_control(&mut cx, "workspace-section-toggle");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let half_icon = px(crate::assets::icons::box_px(crate::assets::icons::PLUS)) / 2.;
    for (actions, toggle) in [
        ("workspace-section-actions", "workspace-section-toggle"),
        ("recent-section-actions", "recent-section-toggle"),
    ] {
        let actions = bounds(&mut cx, actions);
        let toggle = bounds(&mut cx, toggle);
        assert_eq!(actions.left(), toggle.right(), "折叠区域应延伸到操作区前");
        for x in [actions.left() + half_icon, actions.right() - half_icon] {
            let click = point(x, actions.center().y);
            // 操作图标先通过标题行 hover 显示，再发送实际点击。
            cx.simulate_mouse_move(click, None, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.simulate_click(click, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(cx.debug_bounds("workspace-section-empty").is_some());
            assert!(cx.debug_bounds("recent-section-empty").is_none());
        }
    }

    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("sidepanel").is_none());

    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-section-empty").is_some());
    assert!(cx.debug_bounds("recent-section-empty").is_none());
}

/// 恢复目录的首帧就展开，折叠状态不随分组、模式、面板开合或右侧操作复位。
#[gpui::test]
fn workspace_shows_restored_folder_on_first_render(cx: &mut TestAppContext) {
    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            panic!("文件夹行及其右侧操作不能启动目录选择器")
        }))
    });
    let selected = std::env::temp_dir();
    project.update(cx, |project, cx| project.restore(selected.clone(), cx));
    let (_, mut cx) = app_with_project(cx, project.clone());

    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(bounds(&mut cx, "workspace-folder-0-name").size.width > px(0.));
    assert!(cx.debug_bounds("workspace-folder-0-chevron").is_none());
    assert!(cx.debug_bounds("workspace-folder-0-more").is_none());
    assert!(cx.debug_bounds("workspace-folder-0-create").is_none());
    let folder = bounds(&mut cx, "workspace-folder-0-toggle");
    let empty = bounds(&mut cx, "workspace-folder-0-empty");
    assert!(empty.top() >= folder.bottom(), "子空态应在文件夹行下方");
    assert!(empty.left() > folder.left(), "子空态应向文件夹内缩进");
    let expanded_recent_top = bounds(&mut cx, "recent-section-toggle").top();

    let folder_actions = bounds(&mut cx, "workspace-folder-0-actions");
    let recent_actions = bounds(&mut cx, "recent-section-actions");
    assert_eq!(
        folder.right(),
        folder_actions.left(),
        "操作区不属于折叠命中区"
    );
    assert_eq!(folder_actions.size, recent_actions.size);
    assert_eq!(folder_actions.left(), recent_actions.left());
    show_actions(&mut cx, "recent-section-actions");
    let recent_buttons = [
        (
            "workspace-folder-0-more",
            bounds(&mut cx, "recent-section-more"),
        ),
        (
            "workspace-folder-0-create",
            bounds(&mut cx, "recent-section-create"),
        ),
    ];
    show_actions(&mut cx, "workspace-folder-0-actions");
    for (selector, recent_button) in recent_buttons {
        let button = bounds(&mut cx, selector);
        assert_eq!(button.size, recent_button.size);
        assert_eq!(button.left(), recent_button.left());
    }

    click_control(&mut cx, "workspace-folder-0-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_some());
    assert!(
        bounds(&mut cx, "recent-section-toggle").top() < expanded_recent_top,
        "折叠文件夹应移除子空态占位"
    );

    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_none());
    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());

    for mode in ["panel-mode-code", "panel-mode-work"] {
        click_control(&mut cx, mode);
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
    }

    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("sidepanel").is_none());

    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());

    click_control(&mut cx, "workspace-folder-0-name");
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_some());
    for expanded in [true, false] {
        if !expanded {
            click_control(&mut cx, "workspace-folder-0-name");
            assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        }
        show_actions(&mut cx, "workspace-folder-0-actions");
        for selector in ["workspace-folder-0-more", "workspace-folder-0-create"] {
            let center = bounds(&mut cx, selector).center();
            cx.simulate_mouse_move(center, None, Modifiers::none());
            cx.simulate_click(center, Modifiers::none());
            assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
            assert_eq!(
                cx.debug_bounds("workspace-folder-0-empty").is_some(),
                expanded,
                "{selector} 的点击不能折叠或展开文件夹"
            );
        }
    }
    assert!(cx.debug_bounds("workspace-folder-0-chevron").is_none());
    click_control(&mut cx, "workspace-folder-0-name");
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_some());
    assert_eq!(
        bounds(&mut cx, "recent-section-toggle").top(),
        expanded_recent_top
    );
    cx.read(|cx| assert_eq!(project.read(cx).folder(), Some(selected.as_path())));
}

/// 滚轮、滑块和轨道共用列表滚动，顶部入口固定，分割线只在离开列表顶部后显示。
#[gpui::test]
fn long_workspace_lists_do_not_move_the_input_card_or_grow_the_main_content(
    cx: &mut TestAppContext,
) {
    fn scrollbar_thumb(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        let viewport = bounds(visual, "sidebar-session-scrollbar-viewport");
        visual.update(|window, _| {
            let colors: [gpui::Background; 2] = [
                gpui::rgb(crate::theme::SCROLLBAR_THUMB).into(),
                gpui::rgb(crate::theme::SCROLLBAR_THUMB_HOVER).into(),
            ];
            let scale = window.scale_factor();
            let viewport = viewport.scale(scale);
            // 取真实绘制的滑块，不复制组件内部的长度、位置或拖动公式。
            window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    colors.contains(&quad.background)
                        && viewport.contains(&quad.bounds.center())
                        && quad.content_mask.bounds.contains(&quad.bounds.center())
                        && quad.bounds.size.height > quad.bounds.size.width
                        && quad.bounds.size.height < viewport.size.height
                })
                .map(|quad| quad.bounds.map(|value| px(value.0 / scale)))
        })
    }

    fn scroll_divider(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
        let viewport = bounds(visual, "sidebar-session-lists");
        visual.update(|window, _| {
            let color: gpui::Background = gpui::rgb(crate::theme::SIDEBAR_SCROLL_DIVIDER).into();
            let scale = window.scale_factor();
            let viewport = viewport.scale(scale);
            window
                .painted_quads()
                .into_iter()
                .find(|quad| {
                    quad.background == color
                        && viewport.contains(&quad.bounds.center())
                        && quad.content_mask.bounds.contains(&quad.bounds.center())
                        && quad.bounds.size.width > quad.bounds.size.height
                })
                .map(|quad| quad.bounds.map(|value| px(value.0 / scale)))
        })
    }

    fn draw(visual: &mut VisualTestContext) {
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn assert_fixed(visual: &mut VisualTestContext, expected: &[(&'static str, Bounds<Pixels>)]) {
        for (selector, before) in expected {
            assert_eq!(
                bounds(visual, selector),
                *before,
                "滚动列表或拖动滑块不能移动固定内容、调整面板宽度：{selector}"
            );
        }
    }

    let project = cx.new(|_| Project::new());
    let selected = std::env::temp_dir();
    project.update(cx, |project, cx| project.restore(selected.clone(), cx));
    let (_, mut visual) = app_with_project(cx, project.clone());
    let fixed = [
        "input-card",
        "primary-body",
        "sidepanel",
        "sidepanel-resize-handle",
        "panel-mode-work",
        "panel-mode-code",
        "panel-entry-new-task",
        "panel-entry-project",
        "panel-entry-extensions",
    ]
    .map(|selector| (selector, bounds(&mut visual, selector)));
    assert!(scrollbar_thumb(&mut visual).is_none(), "短列表无需显示滑块");
    assert!(
        scroll_divider(&mut visual).is_none(),
        "短列表顶部不显示分割线"
    );

    let mut folders = vec![selected.clone()];
    folders.extend((0..30).map(|index| selected.join(format!("rivus-long-sidebar-{index}"))));
    project.update(&mut visual, |project, cx| {
        project.restore_folders(folders.clone(), Some(selected.clone()), cx);
    });
    draw(&mut visual);
    assert_fixed(&mut visual, &fixed);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let scrollbar_viewport = bounds(&mut visual, "sidebar-session-scrollbar-viewport");
    let extensions = bounds(&mut visual, "panel-entry-extensions");
    assert_eq!(viewport.top() - extensions.bottom(), px(12.));
    assert_eq!(
        bounds(&mut visual, "workspace-section-toggle").top() - viewport.top(),
        px(12.),
        "滚动边界应平分扩展与工作区之间原有的 24px 间距"
    );
    assert_eq!(scrollbar_viewport.top(), viewport.top());
    assert_eq!(scrollbar_viewport.bottom(), viewport.bottom());
    let initial_thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    project.update(&mut visual, |project, cx| {
        project.restore_folders(folders[..16].to_vec(), Some(selected.clone()), cx);
    });
    draw(&mut visual);
    assert!(
        scrollbar_thumb(&mut visual)
            .expect("减少部分内容后列表仍可滚动")
            .size
            .height
            > initial_thumb.size.height,
        "内容减少时滑块应按比例变长，不能被固定长度或上限钉住"
    );
    project.update(&mut visual, |project, cx| {
        project.restore_folders(folders.clone(), Some(selected.clone()), cx);
    });
    draw(&mut visual);
    assert_eq!(scrollbar_thumb(&mut visual), Some(initial_thumb));
    assert_eq!(
        initial_thumb.right(),
        bounds(&mut visual, "sidepanel").right() - px(crate::scrollbar::EDGE_GAP),
        "滑块应贴着留白的内侧,与面板右缘保持 EDGE_GAP 的空隙"
    );
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    let middle_folder = bounds(&mut visual, "workspace-folder-4-toggle");
    let scroll_extent = bounds(&mut visual, "recent-section-empty").bottom() - viewport.bottom();
    assert!(
        scroll_divider(&mut visual).is_none(),
        "长列表在顶部也不显示分割线"
    );
    for position in [
        extensions.center(),
        point(viewport.center().x, viewport.top() - px(1.)),
    ] {
        visual.simulate_event(gpui::ScrollEvent {
            position,
            delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
            ..Default::default()
        });
        draw(&mut visual);
        assert_eq!(
            bounds(&mut visual, "workspace-folder-0-toggle"),
            first_folder,
            "分割线以上的滚轮不能移动下方列表"
        );
        assert!(scroll_divider(&mut visual).is_none());
    }

    visual.simulate_event(gpui::ScrollEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
        ..Default::default()
    });
    draw(&mut visual);
    assert!(
        bounds(&mut visual, "workspace-folder-4-toggle").top() < middle_folder.top(),
        "滚轮必须实际移动文件夹列表"
    );
    let scrolled_thumb = scrollbar_thumb(&mut visual).expect("滚动后滑块应继续显示");
    assert!(
        scrolled_thumb.top() > initial_thumb.top(),
        "滑块须反映滚轮位置"
    );
    let divider = scroll_divider(&mut visual).expect("滚轮离开顶部后应画出分割线");
    let panel = bounds(&mut visual, "sidepanel");
    assert_eq!(
        divider,
        Bounds::new(
            point(panel.left(), viewport.top()),
            size(panel.size.width, px(1.)),
        ),
        "分割线应固定在滚动视口顶部，两端贴齐面板边缘"
    );
    assert_fixed(&mut visual, &fixed);

    let grab = scrolled_thumb.center();
    let bottom = point(grab.x, scrollbar_viewport.bottom() - px(1.));
    visual.simulate_mouse_move(grab, None, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("悬停后滑块应继续显示")
            .size,
        scrolled_thumb.size,
        "悬停滚动条不能改变滑块尺寸"
    );
    visual.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("按下后滑块应继续显示")
            .size,
        scrolled_thumb.size,
        "拖动滚动条不能改变滑块尺寸"
    );
    let middle = point(grab.x, scrollbar_viewport.center().y);
    visual.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    assert!(
        (bounds(&mut visual, "workspace-folder-0-toggle").top() - first_folder.top()
            + scroll_extent / 2.)
            .abs()
            <= px(1.),
        "缩短滑块后拖到轨道中点，列表仍应滚到真实范围的中点"
    );
    visual.simulate_mouse_move(bottom, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    visual.simulate_mouse_up(bottom, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    let recent = bounds(&mut visual, "recent-section-toggle");
    let recent_empty = bounds(&mut visual, "recent-section-empty");
    assert!(
        recent.top() >= viewport.top() && recent_empty.bottom() <= viewport.bottom(),
        "把滑块拖到底必须能看到列表末尾的最近分组：视口 {viewport:?}，分组 {recent:?}，空态 {recent_empty:?}"
    );
    assert_eq!(
        scroll_divider(&mut visual),
        Some(divider),
        "拖动滑块不能移动分割线"
    );
    assert_fixed(&mut visual, &fixed);

    let bottom_thumb = scrollbar_thumb(&mut visual).expect("拖到底后滑块应继续显示");
    let track_above = point(bottom_thumb.center().x, scrollbar_viewport.top() + px(1.));
    visual.simulate_mouse_move(track_above, None, Modifiers::none());
    visual.simulate_click(track_above, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        bounds(&mut visual, "workspace-folder-0-toggle"),
        first_folder,
        "点击滑块上方的轨道必须能回到列表顶部"
    );
    assert!(
        scroll_divider(&mut visual).is_none(),
        "轨道回顶后应隐藏分割线: {:?}",
        scroll_divider(&mut visual)
    );
    assert_fixed(&mut visual, &fixed);

    let top_thumb = scrollbar_thumb(&mut visual).expect("回顶后长列表仍有滑块");
    let track_below = point(top_thumb.center().x, scrollbar_viewport.bottom() - px(1.));
    visual.simulate_mouse_move(track_below, None, Modifiers::none());
    visual.simulate_click(track_below, Modifiers::none());
    draw(&mut visual);
    assert!(bounds(&mut visual, "workspace-folder-4-toggle").top() < middle_folder.top());
    assert_eq!(
        scroll_divider(&mut visual),
        Some(divider),
        "轨道移离顶部也应显示同一条固定分割线"
    );

    project.update(&mut visual, |project, cx| {
        project.restore_folders(vec![selected.clone()], Some(selected.clone()), cx);
    });
    draw(&mut visual);
    assert!(
        scrollbar_thumb(&mut visual).is_none(),
        "列表变短后滑块应消失"
    );
    assert_eq!(
        bounds(&mut visual, "workspace-folder-0-toggle"),
        first_folder
    );
    assert!(
        scroll_divider(&mut visual).is_none(),
        "内容缩短并回顶后应隐藏分割线"
    );
    assert_fixed(&mut visual, &fixed);

    project.update(&mut visual, |project, cx| {
        project.restore_folders(folders, Some(selected), cx);
    });
    draw(&mut visual);
    let panel = bounds(&mut visual, "sidepanel");
    let edge = point(panel.right() - px(1.), viewport.center().y);
    visual.simulate_mouse_move(edge, None, Modifiers::none());
    visual.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
    for offset in [12., 24., 84.] {
        visual.simulate_mouse_move(
            point(edge.x + px(offset), edge.y),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(&mut visual);
    }
    visual.simulate_mouse_up(
        point(edge.x + px(84.), edge.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut visual);
    let wider = bounds(&mut visual, "sidepanel");
    assert!(
        wider.size.width > panel.size.width,
        "滚动条显示时，面板最外缘仍须能横向调宽"
    );
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("调宽后滑块应继续显示")
            .right(),
        wider.right() - px(crate::scrollbar::EDGE_GAP),
        "调宽后滑块应继续与面板右缘保持 EDGE_GAP 的空隙"
    );
}

/// 两个入口共用当前选择，新增目录保留旧行；清托盘、重选已添加目录均保留折叠态。
#[gpui::test]
fn workspace_create_and_input_tray_share_folder_selection(cx: &mut TestAppContext) {
    fn click_entry(cx: &mut VisualTestContext, selector: &'static str) {
        if selector == "workspace-section-create" {
            // 隐藏图标尚未登记调试边界，先悬停始终占位的操作区，等图标画出再取命中盒。
            show_actions(cx, "workspace-section-actions");
        }
        let center = bounds(cx, selector).center();
        cx.simulate_mouse_move(center, None, Modifiers::none());
        cx.simulate_click(center, Modifiers::none());
    }

    for mode in ["panel-mode-work", "panel-mode-code"] {
        let requests = Rc::new(RefCell::new(VecDeque::new()));
        let project = cx.new({
            let requests = requests.clone();
            move |_| {
                Project::with_picker(Box::new(move |_, initial_folder, _| {
                    let (complete, result) = oneshot::channel();
                    requests.borrow_mut().push_back((initial_folder, complete));
                    Box::pin(async move { result.await.expect("测试必须完成每次选择") })
                }))
            }
        });
        let (_, mut cx) = app_with_project(cx, project.clone());
        click_control(&mut cx, mode);
        let initial_text_width = bounds(&mut cx, "project-tray-text").size.width;

        click_entry(&mut cx, "workspace-section-create");
        let (initial, complete) = requests
            .borrow_mut()
            .pop_front()
            .expect("工作区加号应调用共享选择器");
        assert_eq!(initial, None);
        assert!(cx.debug_bounds("workspace-section-empty").is_some());
        for entry in ["project-tray-text", "workspace-section-create"] {
            click_entry(&mut cx, entry);
            assert!(requests.borrow().is_empty(), "两个入口须共享重入保护");
        }

        let chosen = std::env::temp_dir().join("a");
        complete.send(PickOutcome::Chosen(chosen.clone())).unwrap();
        cx.run_until_parked();
        cx.read(|cx| assert_eq!(project.read(cx).label().as_deref(), Some("a")));
        // 状态变了还不够：原来的引导语必须从实际绘制的托盘中消失。
        let chosen_text_width = bounds(&mut cx, "project-tray-text").size.width;
        assert!(
            chosen_text_width < initial_text_width,
            "托盘应重绘为文件夹名称"
        );
        assert!(
            cx.debug_bounds("workspace-section-empty").is_none(),
            "选定文件夹后，工作区必须移除暂无工作区空态"
        );
        let workspace_name_width = bounds(&mut cx, "workspace-folder-0-name").size.width;
        assert!(workspace_name_width > px(0.), "工作区必须显示文件夹名称");
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_some(),
            "新选文件夹应默认展开并显示子空态"
        );

        click_control(&mut cx, "workspace-section-toggle");
        assert!(cx.debug_bounds("workspace-folder-0-name").is_none());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        click_control(&mut cx, "workspace-section-toggle");
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "折叠再展开应保留已选文件夹"
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_some());

        click_control(&mut cx, "workspace-folder-0-toggle");
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(requests.borrow().is_empty(), "折叠文件夹不能再次选择目录");

        click_entry(&mut cx, "project-tray-text");
        let (initial, complete) = requests
            .borrow_mut()
            .pop_front()
            .expect("托盘应调用同一个选择器");
        assert_eq!(initial, Some(chosen.clone()));
        click_entry(&mut cx, "workspace-section-create");
        assert!(
            requests.borrow().is_empty(),
            "托盘选择期间加号不能再开选择器"
        );
        complete.send(PickOutcome::Cancelled).unwrap();
        cx.run_until_parked();
        cx.read(|cx| assert_eq!(project.read(cx).label().as_deref(), Some("a")));
        assert_eq!(
            bounds(&mut cx, "project-tray-text").size.width,
            chosen_text_width
        );
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "取消选择必须保留工作区中的文件夹"
        );
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_none(),
            "取消选择必须保留文件夹的折叠状态"
        );

        click_entry(&mut cx, "project-tray-text");
        let (initial, complete) = requests.borrow_mut().pop_front().unwrap();
        assert_eq!(initial, Some(chosen.clone()));
        let second = PathBuf::from("workspace-two");
        complete.send(PickOutcome::Chosen(second.clone())).unwrap();
        cx.run_until_parked();
        cx.read(|cx| {
            assert_eq!(project.read(cx).label().as_deref(), Some("workspace-two"));
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert!(bounds(&mut cx, "project-tray-text").size.width > chosen_text_width);
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "选择另一目录后，第一个目录的名称与位置身份必须保留"
        );
        assert!(
            bounds(&mut cx, "workspace-folder-1-name").size.width > workspace_name_width,
            "第二个目录必须有自己的文件夹行"
        );
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_none(),
            "添加目录不能重置第一个目录的折叠状态"
        );
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_some());
        assert!(
            bounds(&mut cx, "workspace-folder-0-toggle").top()
                < bounds(&mut cx, "workspace-folder-1-toggle").top(),
            "文件夹按添加顺序显示"
        );
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());

        // 清除只释放托盘选择，已添加目录和各自的折叠状态仍留在工作区。
        click_control(&mut cx, "workspace-folder-1-toggle");
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
        click_entry(&mut cx, "project-tray-icon");
        assert!(requests.borrow().is_empty());
        cx.read(|cx| {
            assert_eq!(project.read(cx).label(), None);
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert_eq!(
            bounds(&mut cx, "project-tray-text").size.width,
            initial_text_width
        );
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-1-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        click_entry(&mut cx, "workspace-section-create");
        let (initial, complete) = requests.borrow_mut().pop_front().unwrap();
        assert_eq!(initial, None);
        complete.send(PickOutcome::Cancelled).unwrap();
        cx.run_until_parked();
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-1-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());

        click_entry(&mut cx, "workspace-section-create");
        let (initial, complete) = requests.borrow_mut().pop_front().unwrap();
        assert_eq!(initial, None);
        complete.send(PickOutcome::Chosen(second.clone())).unwrap();
        cx.run_until_parked();
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        assert!(
            cx.debug_bounds("workspace-folder-1-empty").is_none(),
            "清托盘后重选已添加目录不能重置折叠"
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());

        click_entry(&mut cx, "project-tray-text");
        let (initial, complete) = requests.borrow_mut().pop_front().unwrap();
        assert_eq!(initial, Some(second.clone()));
        complete.send(PickOutcome::Chosen(chosen.clone())).unwrap();
        cx.run_until_parked();
        cx.read(|cx| {
            assert_eq!(project.read(cx).folder(), Some(chosen.as_path()));
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());
        assert!(requests.borrow().is_empty());
    }
}

/// 同名目录按完整路径持有折叠和新建目标，操作按钮不能改动任一目录的展开状态。
#[gpui::test]
fn workspace_folders_with_the_same_name_keep_independent_state_and_creation_targets(
    cx: &mut TestAppContext,
) {
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDirectories(PathBuf);

    impl Drop for TestDirectories {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn assert_folders(cx: &mut VisualTestContext, expanded: [bool; 2]) {
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());
        for ((name, empty), expanded) in [
            ("workspace-folder-0-name", "workspace-folder-0-empty"),
            ("workspace-folder-1-name", "workspace-folder-1-empty"),
        ]
        .into_iter()
        .zip(expanded)
        {
            assert!(cx.debug_bounds(name).is_some(), "缺少目录行 {name}");
            assert_eq!(cx.debug_bounds(empty).is_some(), expanded, "{empty}");
        }
    }

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let temporary = std::env::temp_dir().join(format!(
        "rivus-app-workspaces-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&temporary).unwrap();
    let temporary = TestDirectories(temporary);
    let first = temporary.0.join("first").join("shared");
    let second = temporary.0.join("second").join("shared");
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).unwrap();
    }

    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            panic!("文件夹折叠与新建操作不能打开目录选择器")
        }))
    });
    project.update(cx, |project, cx| {
        project.restore(first.clone(), cx);
        project.restore(second.clone(), cx);
    });
    let (_app, mut cx) = app_with_project(cx, project.clone());
    cx.run_until_parked();
    assert_folders(&mut cx, [true, true]);
    assert_eq!(
        bounds(&mut cx, "workspace-folder-0-name").size.width,
        bounds(&mut cx, "workspace-folder-1-name").size.width,
        "两个目录的末级名称相同，仍必须绘制为两行"
    );
    let second_expanded_top = bounds(&mut cx, "workspace-folder-1-toggle").top();

    click_control(&mut cx, "workspace-folder-0-name");
    assert_folders(&mut cx, [false, true]);
    assert!(bounds(&mut cx, "workspace-folder-1-toggle").top() < second_expanded_top);
    click_control(&mut cx, "workspace-folder-1-toggle");
    assert_folders(&mut cx, [false, false]);
    click_control(&mut cx, "workspace-folder-0-toggle");
    assert_folders(&mut cx, [true, false]);
    cx.read(|cx| {
        assert_eq!(project.read(cx).folder(), Some(second.as_path()));
        assert_eq!(project.read(cx).folders(), &[first.clone(), second.clone()]);
    });

    for mode in ["panel-mode-code", "panel-mode-work"] {
        click_control(&mut cx, mode);
        assert_folders(&mut cx, [true, false]);
    }
    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_none());
    assert!(cx.debug_bounds("workspace-folder-1-name").is_none());
    click_control(&mut cx, "workspace-section-toggle");
    assert_folders(&mut cx, [true, false]);

    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.executor()
        .advance_clock(Duration::from_millis(panel_close_ms()));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("sidepanel").is_none());
    push_bottom(&mut cx, 800.);
    click_control(&mut cx, "status-panel-toggle");
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_folders(&mut cx, [true, false]);

    for (actions, create, target) in [
        (
            "workspace-folder-0-actions",
            "workspace-folder-0-create",
            &first,
        ),
        (
            "workspace-folder-1-actions",
            "workspace-folder-1-create",
            &second,
        ),
    ] {
        show_actions(&mut cx, actions);
        let center = bounds(&mut cx, create).center();
        cx.simulate_mouse_move(center, None, Modifiers::none());
        cx.simulate_click(center, Modifiers::none());
        cx.run_until_parked();
        assert_folders(&mut cx, [true, false]);
        cx.read(|cx| {
            assert_eq!(
                project.read(cx).folder(),
                Some(target.as_path()),
                "{create} 必须把对应目录选为工作文件夹"
            );
            assert_eq!(project.read(cx).folders(), &[first.clone(), second.clone()]);
        });
    }

    click_control(&mut cx, "project-tray-icon");
    cx.run_until_parked();
    assert_folders(&mut cx, [true, false]);
    cx.read(|cx| {
        assert!(project.read(cx).folder().is_none());
        assert_eq!(project.read(cx).folders(), &[first, second]);
    });
}
