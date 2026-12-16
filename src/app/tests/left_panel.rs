//! 左面板的壳:首帧与开合时序、空间不足时的自动让位、骑线的把手条、模式切换器的滑块。

use super::*;

#[gpui::test]
fn the_new_chat_plus_uses_12_pixels_and_stays_in_the_icon_column(cx: &mut TestAppContext) {
    use crate::assets::icons;

    let (_, mut cx) = open_app(cx);
    settle(&mut cx);
    let plus = bounds(&mut cx, "panel-entry-new-chat-icon");
    let projects = bounds(&mut cx, "panel-entry-projects-icon");
    let side = px(12.);
    assert_eq!(plus.size, size(side, side));
    assert_eq!(icons::box_px(icons::PLUS_ATTACHMENT), 18.);
    assert!(plus.size.width < px(icons::box_px(icons::PLUS_ATTACHMENT)));
    assert_eq!(plus.center().x, projects.center().x);
}

fn assert_input_fits_inside_content(cx: &mut VisualTestContext) {
    let card = bounds(cx, "input-card");
    let content = bounds(cx, "content");
    assert!(card.size.width >= px(CARD_MIN_W), "输入卡太窄: {card:?}");
    assert!(card.origin.x >= content.origin.x, "输入卡越过左边界");
    assert!(
        card.right() <= content.right(),
        "输入卡越过右边界: card={card:?}, content={content:?}"
    );
}

#[gpui::test]
fn automatically_closing_the_left_panel_remembers_width_and_stops_its_drag(
    cx: &mut TestAppContext,
) {
    let (app, mut cx) = open_app(cx);
    settle(&mut cx);
    let start = begin_sidebar_drag(&mut cx);
    let wider = point(start.x + px(124.), start.y);
    cx.simulate_mouse_move(wider, MouseButton::Left, Modifiers::none());
    let saved = bounds(&mut cx, "sidepanel").size.width;
    cx.simulate_resize(size(px(600.), px(600.)));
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

/// 空间预算接线的整窗冒烟:页面与实测宽度真的送进了 `space_budget::release_sidebar`,
/// 结论也真的落到了左面板上。规则本身(临界宽度、空白页)在 `space_budget.rs` 测,
/// 这里不重复。
#[gpui::test]
fn returning_to_the_agent_page_applies_the_small_window_policy(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    settle(&mut cx);
    for page in [Page::Workbench, Page::Library, Page::Schedule, Page::Agent] {
        cx.update(|_, cx| {
            app.read(cx)
                .router
                .clone()
                .update(cx, |router, cx| router.go_to(page, cx));
        });
        cx.simulate_resize(size(px(500.), px(600.)));
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.read(|cx| {
            assert_eq!(
                app.read(cx).sidebar_panel.read(cx).is_target_open(),
                page != Page::Agent
            )
        });
    }
    assert_input_fits_inside_content(&mut cx);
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

/// 左面板把手条:悬停才出现(浅)、按住就加深,骑在面板右缘上、上下居中。
/// 取真实绘制的色块;骑线要靠 `deferred` 逃出面板裁切,
/// 裁切还在的话色块整个落在面板内、碰不到分界线。
/// 「按住」从按下算起、不等拖拽开始:gpui 要移动超过 2px 才开始拖拽,用户按住不动时
/// 就要看到深色(2026-10-28)。
#[gpui::test]
fn the_sidebar_grip_rides_the_panel_edge(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    settle(&mut cx);
    let panel = bounds(&mut cx, "sidepanel");
    let handle = bounds(&mut cx, "sidepanel-resize-handle");
    assert_eq!(handle.center().x, panel.right(), "柄的中线应落在面板右缘");
    assert!(sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip).is_none());
    assert!(
        sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active).is_none(),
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
    let idle =
        sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip).expect("悬停柄时应显示浅色把手条");
    assert_grip_rides(idle, panel.right());
    assert_eq!(idle.center().y, panel.center().y, "把手条应上下居中");
    assert!(sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active).is_none());

    // 按下不动:拖拽还没开始,把手条也要立即加深。
    cx.simulate_mouse_down(handle.center(), MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let pressed = sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active)
        .expect("按住柄时应显示深色把手条");
    assert_grip_rides(pressed, panel.right());
    assert!(sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip).is_none());
    // 原地松手:回到悬停的浅色。
    cx.simulate_mouse_up(handle.center(), MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active).is_none(),
        "原地松手后不该还是深色"
    );
    assert!(sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip).is_some());

    let start = begin_sidebar_drag(&mut cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let dragging = sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active)
        .expect("拖动时应显示深色把手条");
    assert_grip_rides(dragging, bounds(&mut cx, "sidepanel").right());
    assert!(sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip).is_none());
    cx.simulate_mouse_up(start, MouseButton::Left, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        sidebar_grip(&mut cx, crate::theme::LIGHT.resize_grip_active).is_none(),
        "拖完松手后不该还是深色"
    );
}

/// 真实点击切模式,离页卸载后再回来,滑块必须仍覆盖当前选项。
/// 只测 ModeSwitch 的快照抓不到元素自己的动画时钟被重新创建。
#[gpui::test]
fn mode_slider_does_not_replay_after_returning_to_the_agent_page(cx: &mut TestAppContext) {
    for page in [Page::Workbench, Page::Library, Page::Schedule] {
        for elapsed in [50, 200] {
            let (app, mut cx) = open_app(cx);
            cx.update(|_, cx| cx.set_reduce_motion(false));
            let router = cx.read(|cx| app.read(cx).router.clone());
            click_control(&mut cx, "panel-mode-code");
            wait(&mut cx, elapsed);
            let code = bounds(&mut cx, "panel-mode-code");
            let slider = bounds(&mut cx, "panel-mode-slider");
            if elapsed == 200 {
                assert_eq!(slider.origin.x, code.origin.x);
            } else {
                let work = bounds(&mut cx, "panel-mode-work");
                assert!(slider.origin.x > work.origin.x && slider.origin.x < code.origin.x);
            }

            router.update(&mut cx, |router, cx| router.go_to(page, cx));
            assert!(cx.debug_bounds("panel-mode-slider").is_none());
            wait(&mut cx, 25);
            router.update(&mut cx, |router, cx| router.go_to(Page::Agent, cx));
            let code = bounds(&mut cx, "panel-mode-code");
            assert_eq!(
                bounds(&mut cx, "panel-mode-slider").origin.x,
                code.origin.x,
                "从 {page:?} 返回 Agent 时旧转场不能重新起播，离开前已过 {elapsed}ms",
            );
            wait(&mut cx, 50);
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, code.origin.x);

            click_control(&mut cx, "panel-mode-work");
            wait(&mut cx, 200);
            let work = bounds(&mut cx, "panel-mode-work");
            assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, work.origin.x);
        }
    }
}

/// 收起左面板后，主白纸顶部的模式切换器仍居中可见且可直接切换 Work / Code。
#[gpui::test]
fn mode_switcher_stays_centered_and_usable_when_the_left_panel_is_closed(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    settle(&mut cx);
    let body = bounds(&mut cx, "primary-body");
    let switcher = bounds(&mut cx, "mode-switcher");
    assert!(
        (switcher.center().x - body.center().x).abs() <= px(0.5),
        "展开侧栏时模式切换器应在主白纸水平居中: switcher={switcher:?}, body={body:?}"
    );
    assert_eq!(
        bounds(&mut cx, "panel-entry-new-chat").top(),
        bounds(&mut cx, "content").top(),
        "解放侧栏后首条入口应与主白纸上缘齐平"
    );

    let panel = cx.read(|cx| app.read(cx).sidebar_panel.clone());
    panel.update(&mut cx, |panel, cx| panel.toggle(cx));
    settle(&mut cx);
    assert!(cx.debug_bounds("sidepanel").is_none());
    let body = bounds(&mut cx, "primary-body");
    let switcher = bounds(&mut cx, "mode-switcher");
    assert!(
        (switcher.center().x - body.center().x).abs() <= px(0.5),
        "收起侧栏后模式切换器仍应在主白纸水平居中"
    );

    click_control(&mut cx, "panel-mode-code");
    settle(&mut cx);
    assert!(cx.debug_bounds("code-model-row").is_some());
    assert_eq!(
        bounds(&mut cx, "panel-mode-slider").origin.x,
        bounds(&mut cx, "panel-mode-code").origin.x
    );
    assert_eq!(
        bounds(&mut cx, "mode-switcher"),
        switcher,
        "Work 与 Code 切换时顶缘轻标签不应跳动"
    );

    click_control(&mut cx, "panel-mode-work");
    settle(&mut cx);
    assert!(cx.debug_bounds("code-model-row").is_none());
    assert_eq!(
        bounds(&mut cx, "panel-mode-slider").origin.x,
        bounds(&mut cx, "panel-mode-work").origin.x
    );
}

/// 切换中途离开到项目页再回到新建对话，滑块直接落到当前模式，不重播旧转场。
#[gpui::test]
fn mode_slider_is_settled_after_returning_from_projects(cx: &mut TestAppContext) {
    for elapsed in [50, 200] {
        let (_, mut cx) = open_app(cx);
        cx.update(|_, cx| cx.set_reduce_motion(false));
        click_control(&mut cx, "panel-mode-code");
        wait(&mut cx, elapsed);

        click_control(&mut cx, "panel-entry-projects");
        assert!(cx.debug_bounds("panel-mode-slider").is_none());
        wait(&mut cx, 25);

        click_control(&mut cx, "panel-entry-new-chat");
        let code = bounds(&mut cx, "panel-mode-code");
        assert_eq!(
            bounds(&mut cx, "panel-mode-slider").origin.x,
            code.origin.x,
            "从项目页返回新建对话时旧转场不能重新起播，离开前已过 {elapsed}ms",
        );
        wait(&mut cx, 50);
        assert_eq!(bounds(&mut cx, "panel-mode-slider").origin.x, code.origin.x);
    }
}

/// **左侧面板的开合也要看得见**(2026-09-18 用户要求「左面板也需要动画」)。
///
/// 它此前与让位块共用 150ms `ease_out_quint`:按 25fps 只有三四帧、七成距离压在前两帧,
/// 真机读成「没有动画」。现在走面板那一档(400ms 缓入缓出)。
///
/// **关掉 `reduce_motion`** 才能量时长:减少动态效果会立即落定。
/// 量法是在收回途中送一帧——那时它必须还在屏上,而且比两端都窄。
#[gpui::test]
fn the_left_panel_takes_its_time_to_close(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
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

/// 启动时按默认宽度直接展开，不应重播一次从零展开的动画。
#[gpui::test]
fn the_left_panel_is_fully_open_on_the_first_frame(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        cx.set_reduce_motion(false);
    });
    let mut app = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let view = cx.new(|cx| AsterApp::new(window, cx));
        app = Some(view.clone());
        Root::new(view, window, cx)
    });
    let app = app.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let expected = px(240.);
    assert_eq!(
        bounds(&mut cx, "sidepanel").size.width,
        expected,
        "正常动画模式下，启动首帧就应按默认宽度完全展开"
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
