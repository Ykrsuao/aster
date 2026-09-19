use super::{Edge, RivusApp};
use crate::reveal::RevealHost as _;
use crate::right_panel::layout::normal_max_width;
use gpui::{
    point, px, size, AppContext, Bounds, Entity, Modifiers, MouseButton, Pixels, Point, Render,
    TestAppContext, VisualTestContext,
};
use gpui_component::Root;
use std::time::Duration;

/// 「面板已经收回完、可以重新拖/重新展开了」要等的时长。
///
/// 来自 `reveal::Timing::Panel` 那一档:400ms 动画 + 10ms 释放余量,这里留 10ms 富余。
/// **不能再写 200ms**——那是让位块那一档(150+10)的数;面板那一档变长之后,按 200ms 等
/// 会在面板还没播完时就断言「已完全隐藏」。两边的字面契约由
/// `reveal.rs::tests::each_tempo_outlasts_its_own_animation` 钉着。
const PANEL_CLOSE_MS: u64 = 420;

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
        for delay_ms in [0, PANEL_CLOSE_MS] {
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
        for (delay_ms, sends_mouse_up) in
            [(0, true), (PANEL_CLOSE_MS, true), (PANEL_CLOSE_MS, false)]
        {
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
                .advance_clock(Duration::from_millis(PANEL_CLOSE_MS));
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
            .advance_clock(Duration::from_millis(PANEL_CLOSE_MS));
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
    let limit = normal_max_width(f32::from(content.size.width));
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
        let limit = normal_max_width(f32::from(content.size.width));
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
/// - **一开始就关掉 `reduce_motion`**:开着的时候 oneshot 动画的 `delta` 直接取 1,
///   面板一帧就落在终点宽度,根本没有「过渡途中」这个状态;而在中途关掉也不行——
///   那会让动画从头重放(`from` 还是开合那次的 0),面板宽度一直停在几十像素,
///   同样到不了满屏宽度。
/// - **每步之后 `settle`**:动画进度按真实时钟算,测试的虚拟时钟推不动它。
/// - **用 Escape 退出,并在退出后立刻量**:Escape 是退出全屏的另一条正式入口,也绕开了
///   「再点一次按钮」——面板按钮的提示向下弹、优先级更高,鼠标已经停在按钮上时那一下
///   点击会落在提示上。退出后不 sleep,量的正是收回动画的头几帧。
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

/// 等一档动画走完,再把这一帧画出来。
fn settle(cx: &mut VisualTestContext) {
    wait(cx, 500);
}

/// 推进 `milliseconds` 毫秒,再把这一帧画出来。
///
/// **两个时钟都要推**:gpui 的动画进度按真实时间算(只能 `sleep`),而 `reveal` 的占用
/// 释放与「现在画面多宽」那次采样用的是 `cx.background_executor().now()`——在测试里那是
/// 冻结的虚拟时钟(不推的话它以为动画刚起步,而且释放永远不会到期)。真实机器上这两个
/// 是同一个钟,只有测试里会分叉。
fn wait(cx: &mut VisualTestContext, milliseconds: u64) {
    std::thread::sleep(Duration::from_millis(milliseconds));
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(milliseconds));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// **左侧面板的开合也要看得见**(2026-09-18 用户要求「左面板也需要动画」)。
///
/// 它此前与让位块共用 150ms `ease_out_quint`:按 25fps 只有三四帧、七成距离压在前两帧,
/// 真机读成「没有动画」。现在与右侧面板同一档(400ms 缓入缓出)。
///
/// **关掉 `reduce_motion`** 才能量时长:开着的时候 oneshot 的 `delta` 直接取 1,一帧就到
/// 位。量法是在收回途中取一帧——那时它必须还在屏上,而且比两端都窄。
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
    let normal_limit = px(normal_max_width(f32::from(content.size.width)));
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
    let normal_limit = normal_max_width(f32::from(bounds(&mut cx, "content").size.width));
    let current = f32::from(bounds(&mut cx, "right-panel").size.width);
    assert!(current <= normal_limit, "边栏让位不能结束仍按住的拖拽");
    cx.simulate_mouse_up(returned, MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn drag_events_after_button_fullscreen_are_ignored_until_release(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    let content = bounds(&mut cx, "content");
    let normal_limit = px(normal_max_width(f32::from(content.size.width)));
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
    let normal_limit = normal_max_width(f32::from(content.size.width));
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
    cx.executor()
        .advance_clock(Duration::from_millis(PANEL_CLOSE_MS));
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
