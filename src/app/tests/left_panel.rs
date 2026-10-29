//! 左面板的壳:首帧与开合时序、空间不足时的自动让位、骑线的把手条、模式切换器的滑块。

use super::*;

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
fn returning_to_the_agent_page_applies_the_small_window_policy(cx: &mut TestAppContext) {
    let (app, mut cx) = app_with_right_panel(cx);
    settle(&mut cx);
    for page in [Page::Workbench, Page::Library, Page::Agent] {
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
                page != Page::Agent
            )
        });
    }
    assert_input_fits_beside_right_panel(&mut cx);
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
            click_control(&mut cx, "panel-mode-chat");
            wait(&mut cx, elapsed);
            let chat = bounds(&mut cx, "panel-mode-chat");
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
            router.update(&mut cx, |router, cx| router.go_to(Page::Agent, cx));
            let chat = bounds(&mut cx, "panel-mode-chat");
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
            click_control(&mut cx, "panel-mode-chat");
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
            let chat = bounds(&mut cx, "panel-mode-chat");
            assert_eq!(
                bounds(&mut cx, "panel-mode-slider").origin.x,
                chat.origin.x,
                "重开后滑块应落在 Chat: dragging={dragging}, hidden_ms={hidden_ms}",
            );
            wait(&mut cx, 200);
            let chat = bounds(&mut cx, "panel-mode-chat");
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, chat.origin.x);
        }
    }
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
