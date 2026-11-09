//! 通过设置中的主题预览卡验证主窗口重绘、布局和交互状态。

use super::*;
use crate::theme::{self, DARK, LIGHT};
use gpui::{rgb, rgba};
use gpui_component::{Theme, ThemeMode};

fn reveal_top(cx: &mut VisualTestContext) {
    for y in [30., 20.] {
        cx.simulate_mouse_move(point(px(800.), px(y)), None, Modifiers::none());
    }
    settle(cx);
}

fn appearance_window(cx: &mut VisualTestContext) -> VisualTestContext {
    let window = cx.update(|window, cx| crate::settings::open(window, cx).unwrap());
    let mut settings = VisualTestContext::from_window(window.into(), cx);
    settings.update(|window, cx| window.draw(cx).clear(cx));
    click_control(&mut settings, "settings-nav-appearance");
    wait(&mut settings, 32);
    settings
}

fn select_theme(cx: &mut VisualTestContext, selector: &'static str) {
    click_control(cx, selector);
    wait(cx, 32);
}

fn assert_palette_is_painted(cx: &mut VisualTestContext, colors: &theme::Palette) {
    cx.update(|window, _| {
        let quads = window.painted_quads();
        for color in [
            colors.chrome_bg,
            colors.panel_side_bg,
            colors.content_bg,
            colors.input_bg,
            colors.tray_bg,
        ] {
            assert!(
                quads
                    .iter()
                    .any(|quad| quad.background == rgb(color).into()),
                "主题切换后仍有表面未重绘: #{color:06X}"
            );
        }
        assert!(
            quads
                .iter()
                .any(|quad| quad.border_color == rgba(colors.input_card_bottom_border).into()),
            "输入卡底边须跟随主题更新"
        );
    });
}

#[gpui::test]
fn settings_theme_choices_update_the_whole_window_without_rebuilding_views(
    cx: &mut TestAppContext,
) {
    let (app, mut cx) = open_app(cx);
    reveal_top(&mut cx);
    let mut settings = appearance_window(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let sidebar = bounds(&mut cx, "sidepanel");
    let input = cx.read(|cx| app.read(cx).ai_input.clone());
    assert_palette_is_painted(&mut cx, &LIGHT);

    for (selector, mode, colors) in [
        ("settings-theme-dark", ThemeMode::Dark, &DARK),
        ("settings-theme-light", ThemeMode::Light, &LIGHT),
        ("settings-theme-dark", ThemeMode::Dark, &DARK),
    ] {
        select_theme(&mut settings, selector);
        wait(&mut cx, 32);
        cx.read(|cx| {
            assert_eq!(Theme::global(cx).mode, mode);
            assert_eq!(app.read(cx).router.read(cx).current(), Page::Agent);
            assert_eq!(app.read(cx).ai_input, input);
            assert_eq!(Theme::global(cx).caret, rgb(colors.caret).into());
            assert_eq!(
                Theme::global(cx).muted_foreground,
                rgb(colors.text_placeholder).into()
            );
            assert_eq!(Theme::global(cx).selection, rgb(colors.selection).into());
        });
        assert_eq!(bounds(&mut cx, "input-card"), card);
        assert_eq!(bounds(&mut cx, "sidepanel"), sidebar);
        assert_palette_is_painted(&mut cx, colors);
    }
}

#[gpui::test]
fn switching_theme_preserves_the_selected_page_and_panel_visibility(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for x in [30., 15.] {
        cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::none());
    }
    settle(&mut cx);
    click_control(&mut cx, Page::Workbench.icon());
    reveal_top(&mut cx);
    let mut settings = appearance_window(&mut cx);
    let sidebar = bounds(&mut cx, "sidepanel");
    select_theme(&mut settings, "settings-theme-dark");
    wait(&mut cx, 32);
    cx.read(|cx| {
        assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
        assert_eq!(app.read(cx).router.read(cx).current(), Page::Workbench);
        assert!(app.read(cx).sidebar_panel.read(cx).is_target_open());
    });
    assert_eq!(bounds(&mut cx, "sidepanel"), sidebar);
    assert!(cx.debug_bounds("input-card").is_none());
}
