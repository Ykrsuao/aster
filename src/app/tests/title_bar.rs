//! 验证顶栏布局与设置快捷键。

use super::*;
use crate::chrome::{
    NAV_ITEM_INSET, NAV_ITEM_SIZE, PANEL_GUTTER, WINDOW_CONTROL_WIDTH, WINDOW_HEADER_H,
};
use crate::sidebar_panel::PANEL_CONTENT_INSET;
use gpui_component::GlobalState;

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.update(|window, _| window.activate_window());
    let position = bounds(cx, selector).center();
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
    wait(cx, 32);
}

#[gpui::test]
fn the_middle_paper_header_centers_the_menu_toggle_and_window_controls(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    let header = bounds(&mut cx, "title-bar");
    let middle = bounds(&mut cx, "middle-paper");
    let menu = bounds(&mut cx, "header-menu");
    let toggle = bounds(&mut cx, "header-panel-toggle");
    let menu_left = PANEL_CONTENT_INSET - NAV_ITEM_INSET;
    assert_eq!(header.origin, middle.origin);
    assert_eq!(header.size.height, px(WINDOW_HEADER_H));
    assert_eq!(menu.origin, point(px(menu_left), px(9.)));
    assert_eq!(
        menu.center().x,
        bounds(&mut cx, "panel-entry-new-chat-icon").center().x,
        "顶带菜单图标水平中轴应与下方新建对话的加号图标对齐"
    );
    assert_eq!(menu.size, size(px(NAV_ITEM_SIZE), px(NAV_ITEM_SIZE)));
    assert_eq!(menu.center().y, header.center().y);
    assert_eq!(
        toggle.size,
        size(px(NAV_ITEM_SIZE), px(NAV_ITEM_SIZE)),
        "面板开关保持 21×21 命中区"
    );
    assert_eq!(
        toggle.left() - menu.right(),
        px(PANEL_GUTTER - NAV_ITEM_INSET * 2.),
        "面板开关应紧邻菜单右侧并保持对称目视间距"
    );
    assert_eq!(
        toggle.center().y,
        menu.center().y,
        "面板开关应与菜单图标垂直居中同线"
    );
    for selector in ["title-bar-logo", "sign-in", "sign-in-label", "sign-in-menu"] {
        assert!(
            cx.debug_bounds(selector).is_none(),
            "顶带不应再绘制 {selector}"
        );
    }
    let viewport_width = cx.update(|window, _| window.viewport_size().width);
    let mut right = viewport_width;
    for selector in ["win-close", "win-max", "win-min"] {
        let control = bounds(&mut cx, selector);
        assert_eq!(control.right(), right);
        assert_eq!(control.top(), header.top());
        assert_eq!(
            control.size,
            size(px(WINDOW_CONTROL_WIDTH), px(WINDOW_HEADER_H))
        );
        assert_eq!(control.center().y, header.center().y);
        right = control.left();
    }

    // 悬停普通窗控时按中间纸底色使用面板悬停灰。
    let min_bounds = bounds(&mut cx, "win-min");
    cx.simulate_mouse_move(min_bounds.center(), None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, _| {
        let background = gpui::rgb(crate::theme::LIGHT.row_bg_hover).into();
        let scale = window.scale_factor();
        assert!(
            window.painted_quads().into_iter().any(|quad| {
                quad.background == background
                    && quad.bounds.map(|value| px(value.0 / scale)) == min_bounds
            }),
            "主窗口普通窗控悬停应匹配中间纸的悬停底色"
        );
    });

    // 唤出左栏时，菜单与面板开关随中间纸整体右移，并与左栏顶部标志共用水平中线。
    push_left(&mut cx);
    let shifted_menu = bounds(&mut cx, "header-menu");
    let shifted_toggle = bounds(&mut cx, "header-panel-toggle");
    let rail_logo = bounds(&mut cx, "rail-logo");
    assert_eq!(shifted_menu.origin, point(px(BAR_SIZE + menu_left), px(9.)));
    assert_eq!(shifted_toggle.left(), toggle.left() + px(BAR_SIZE));
    assert_eq!(shifted_menu.center().y, rail_logo.center().y);
    assert_eq!(shifted_toggle.center().y, shifted_menu.center().y);
    assert_eq!(bounds(&mut cx, "win-close").right(), viewport_width);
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
