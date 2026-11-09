//! 通过真实顶栏点击与已绘制的菜单表面验证弹层接线。

use super::*;
use gpui_component::{GlobalState, Theme, ThemeMode};

fn reveal_top(cx: &mut VisualTestContext) {
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    settle(cx);
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let position = bounds(cx, selector).center();
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
    wait(cx, 32);
}

fn menu_bounds(cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let trigger = bounds(cx, "sign-in-menu");
    cx.update(|window, cx| {
        let background = Theme::global(cx).popover.into();
        let scale = window.scale_factor();
        let panels: Vec<_> = window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == background)
            .map(|quad| {
                quad.bounds
                    .intersect(&quad.content_mask.bounds)
                    .map(|value| px(value.0 / scale))
            })
            // 菜单与箭头右对齐,主内容和输入卡的同色表面不在这个位置。
            .filter(|panel| {
                panel.right() == trigger.right()
                    && panel.top() >= trigger.bottom()
                    && panel.size.width > trigger.size.width
            })
            .collect();
        assert!(panels.len() <= 1, "箭头下方只能绘制一个菜单表面");
        panels.first().copied()
    })
}

fn assert_closed(cx: &mut VisualTestContext) {
    assert!(menu_bounds(cx).is_none(), "菜单应从画面移除");
    cx.read(|cx| {
        assert!(
            !GlobalState::is_in_deferred_context(cx),
            "关闭菜单后须释放弹层交互状态"
        );
    });
}

#[gpui::test]
fn settings_keeps_the_top_bar_open_and_preserves_the_current_page(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    reveal_top(&mut cx);
    let content = bounds(&mut cx, "content");
    let input = cx.read(|cx| app.read(cx).ai_input.clone());
    let window_count = cx.read(|cx| cx.windows().len());

    click(&mut cx, "sign-in-label");
    assert_closed(&mut cx);
    click(&mut cx, "sign-in-menu");
    let menu = menu_bounds(&mut cx).expect("点击箭头应展开菜单");
    let trigger = bounds(&mut cx, "sign-in-menu");
    assert!(menu.top() >= trigger.bottom(), "菜单应放在箭头下方");
    assert_eq!(menu.right(), trigger.right(), "菜单与箭头右对齐");

    let settings = menu;
    cx.simulate_mouse_move(settings.center(), None, Modifiers::none());
    settle(&mut cx);
    cx.read(|cx| {
        assert!(
            app.read(cx).spacers[Edge::Top.index()]
                .read(cx)
                .is_target_open(),
            "移入设置菜单时顶栏不能自动收回"
        );
    });
    assert_eq!(bounds(&mut cx, "content"), content);
    assert_eq!(menu_bounds(&mut cx), Some(menu));
    cx.simulate_click(settings.center(), Modifiers::none());
    wait(&mut cx, 32);
    assert_closed(&mut cx);
    cx.read(|cx| {
        assert_eq!(app.read(cx).router.read(cx).current(), Page::Agent);
        assert_eq!(app.read(cx).ai_input, input);
        assert_eq!(cx.windows().len(), window_count + 1, "设置应打开独立窗口");
    });

    // 弹层退出后,下一次越过收回线的真实移动恢复正常手势。
    cx.simulate_mouse_move(content.center(), None, Modifiers::none());
    settle(&mut cx);
    cx.read(|cx| {
        assert!(!app.read(cx).spacers[Edge::Top.index()]
            .read(cx)
            .is_target_open());
    });
}

#[gpui::test]
fn title_menu_closes_and_reopens_with_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (_, mut cx) = open_app(cx);
    for mode in [ThemeMode::Light, ThemeMode::Dark] {
        cx.update(|_, cx| crate::theme::apply(mode, cx));
        reveal_top(&mut cx);

        click(&mut cx, "sign-in-menu");
        assert!(menu_bounds(&mut cx).is_some());
        click(&mut cx, "sign-in-menu");
        assert_closed(&mut cx);

        click(&mut cx, "sign-in-menu");
        assert!(menu_bounds(&mut cx).is_some());
        cx.simulate_keystrokes("escape");
        wait(&mut cx, 32);
        assert_closed(&mut cx);

        click(&mut cx, "sign-in-menu");
        assert!(menu_bounds(&mut cx).is_some());
        cx.simulate_keystrokes("down enter");
        wait(&mut cx, 32);
        assert_closed(&mut cx);

        click(&mut cx, "sign-in-menu");
        assert!(menu_bounds(&mut cx).is_some());
        let outside = bounds(&mut cx, "content").center();
        cx.simulate_mouse_move(outside, None, Modifiers::none());
        cx.simulate_click(outside, Modifiers::none());
        wait(&mut cx, 32);
        assert_closed(&mut cx);
    }
}
