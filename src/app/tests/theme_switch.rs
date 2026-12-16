//! 通过设置中的主题预览卡验证主窗口重绘、布局和交互状态。

use super::*;
use crate::theme::{self, DARK, LIGHT};
use gpui::{rgb, rgba};
use gpui_component::{Theme, ThemeMode};

fn appearance_window(cx: &mut VisualTestContext) -> VisualTestContext {
    let main = cx.update(|window, _| window.window_handle());
    cx.update(|window, cx| crate::settings::open(window, cx));
    cx.run_until_parked();
    let window = cx.read(|cx| {
        cx.windows()
            .into_iter()
            .find(|handle| *handle != main)
            .expect("设置窗口应已打开")
    });
    let mut settings = VisualTestContext::from_window(window, cx);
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
    let tray = bounds(cx, "project-tray");
    let card = bounds(cx, "input-card-surface");
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        for color in [
            colors.chrome_bg,
            colors.panel_side_bg,
            colors.content_bg,
            colors.input_bg,
        ] {
            assert!(
                quads
                    .iter()
                    .any(|quad| quad.background == rgb(color).into()),
                "主题切换后仍有表面未重绘: #{color:06X}"
            );
        }
        assert!(
            quads.iter().any(|quad| {
                quad.bounds == tray.scale(scale) && quad.background == rgb(colors.tray_bg).into()
            }),
            "输入卡托盘须按当前主题绘制托盘底色"
        );
        for (surface, color) in [(card, colors.input_card_border), (tray, colors.card_border)] {
            assert!(
                quads.iter().any(|quad| {
                    quad.bounds == surface.scale(scale)
                        && quad.border_color == rgba(color).opacity(0.75).into()
                }),
                "输入卡与托盘须按当前主题绘制减轻后的描边"
            );
        }
    });
}

#[gpui::test]
fn settings_theme_choices_update_the_whole_window_and_preserve_the_draft(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    click_control(&mut cx, "input-card-editor");
    let draft = "切换主题后继续编辑这段草稿";
    cx.simulate_input(draft);
    let focus = cx.update(|window, cx| window.focused(cx));
    let mut settings = appearance_window(&mut cx);
    let card = bounds(&mut cx, "input-card");
    let sidebar = bounds(&mut cx, "sidepanel");
    assert_palette_is_painted(&mut cx, &LIGHT);

    for (selector, mode, colors) in [
        ("settings-theme-dark", ThemeMode::Dark, &DARK),
        ("settings-theme-light", ThemeMode::Light, &LIGHT),
        ("settings-theme-dark", ThemeMode::Dark, &DARK),
    ] {
        settings.update(|window, _| window.activate_window());
        select_theme(&mut settings, selector);
        wait(&mut cx, 32);
        cx.read(|cx| {
            assert_eq!(Theme::global(cx).mode, mode);
            assert_eq!(
                crate::logo::header_asset(cx),
                if mode == ThemeMode::Dark {
                    crate::assets::HEADER_LOGO_DARK
                } else {
                    crate::assets::HEADER_LOGO
                },
                "主题切换后顶带标志须同步切换深浅资源"
            );
            assert_eq!(app.read(cx).router.read(cx).current(), Page::Agent);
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
        cx.update(|window, _| window.activate_window());
        assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
        cx.simulate_keystrokes("ctrl-a ctrl-c");
        assert_eq!(
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(draft),
            "主题切换应保留输入框的草稿和焦点"
        );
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
