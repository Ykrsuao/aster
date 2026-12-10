//! 验证顶栏布局与设置快捷键。

use super::*;
use gpui_component::GlobalState;

fn reveal_top(cx: &mut VisualTestContext) {
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    settle(cx);
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.update(|window, _| window.activate_window());
    let position = bounds(cx, selector).center();
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
    wait(cx, 32);
}

#[gpui::test]
fn the_top_bar_keeps_the_logo_at_left_and_window_controls_at_right(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    reveal_top(&mut cx);
    let logo = bounds(&mut cx, "title-bar-logo");
    assert_eq!(logo.origin, point(px(6.), px(6.)));
    assert_eq!(logo.size, size(px(19.), px(19.)));
    for selector in ["sign-in", "sign-in-label", "sign-in-menu"] {
        assert!(
            cx.debug_bounds(selector).is_none(),
            "顶栏不应再绘制 {selector}"
        );
    }
    let mut right = cx.update(|window, _| window.viewport_size().width);
    for selector in ["win-close", "win-max", "win-min"] {
        let control = bounds(&mut cx, selector);
        assert_eq!(control.right(), right);
        assert_eq!(
            control.size,
            size(px(crate::chrome::WINDOW_CONTROL_WIDTH), px(BAR_SIZE))
        );
        right = control.left();
    }
}

#[gpui::test]
fn settings_shortcut_works_without_input_focus_and_reuses_the_window(cx: &mut TestAppContext) {
    let (_, mut main_cx) = open_app(cx);
    let main = main_cx.update(|window, cx| {
        window.activate_window();
        assert!(window.focused(cx).is_none(), "启动时不默认聚焦输入框");
        window.window_handle()
    });
    main_cx.simulate_keystrokes("ctrl-alt-s");
    wait(&mut main_cx, 32);
    let settings = cx.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        cx.windows()
            .into_iter()
            .find(|handle| *handle != main)
            .unwrap()
    });
    let mut settings_cx = VisualTestContext::from_window(settings, cx);
    settings_cx.update(|window, cx| window.draw(cx).clear(cx));
    settings_cx.simulate_keystrokes("ctrl-,");
    wait(&mut settings_cx, 32);
    cx.read(|cx| {
        assert_eq!(cx.windows().len(), 2, "设置窗口内重复按键不能再开一个窗口");
        assert_eq!(cx.active_window(), Some(settings));
    });

    main_cx.update(|window, _| window.activate_window());
    main_cx.simulate_keystrokes("ctrl-,");
    wait(&mut main_cx, 32);
    cx.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(
            cx.active_window(),
            Some(settings),
            "主窗口快捷键应激活已有设置"
        );
    });
}

#[gpui::test]
fn settings_shortcut_preserves_the_draft_and_closes_an_open_menu(cx: &mut TestAppContext) {
    let (app, mut main_cx) = open_app(cx);
    click_control(&mut main_cx, "panel-mode-code");
    settle(&mut main_cx);
    click(&mut main_cx, "input-card-editor");
    main_cx.simulate_input("保留这段草稿");
    let focus = main_cx.update(|window, cx| window.focused(cx));
    main_cx.simulate_keystrokes("ctrl-,");
    wait(&mut main_cx, 32);
    main_cx.read(|cx| assert_eq!(cx.windows().len(), 2));

    main_cx.update(|window, _| window.activate_window());
    assert_eq!(main_cx.update(|window, cx| window.focused(cx)), focus);
    main_cx.simulate_keystrokes("ctrl-a ctrl-c");
    assert_eq!(
        main_cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("保留这段草稿"),
        "快捷键不能插入逗号或清空已有草稿"
    );

    click(&mut main_cx, "code-setup-environment");
    assert!(main_cx.debug_bounds("code-environment-search").is_some());
    main_cx.read(|cx| assert!(GlobalState::is_in_deferred_context(cx)));
    main_cx.simulate_keystrokes("ctrl-alt-s");
    wait(&mut main_cx, 32);
    assert!(main_cx.debug_bounds("code-environment-search").is_none());
    main_cx.read(|cx| {
        assert!(!GlobalState::is_in_deferred_context(cx));
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(app.read(cx).router.read(cx).current(), Page::Agent);
    });
    click(&mut main_cx, "input-card-editor");
    main_cx.simulate_keystrokes("ctrl-a ctrl-c");
    assert_eq!(
        main_cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("保留这段草稿"),
        "从已展开菜单打开设置也应保留草稿"
    );
}
