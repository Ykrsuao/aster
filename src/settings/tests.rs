//! 通过真实窗口和控件验证生命周期、跨窗口偏好与小窗口滚动。

use super::{initial_bounds, open, SettingsPage, SettingsWindow, MIN_WINDOW_H, MIN_WINDOW_W};
use crate::app::AsterApp;
use crate::preferences::{editor_key, Preferences, SendShortcut};
use crate::theme::{self, ThemeChoice};
use gpui::{
    point, px, rgb, size, AppContext, Bounds, Entity, Modifiers, MouseButton, Pixels, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, WindowAppearance, WindowHandle,
};
use gpui_component::{GlobalState, Root, Theme, ThemeMode, WindowExt as _};
use std::time::Duration;

struct Fixture {
    main: WindowHandle<Root>,
    main_cx: VisualTestContext,
    window: WindowHandle<Root>,
    view: Entity<SettingsWindow>,
    cx: VisualTestContext,
}

fn frame(cx: &mut VisualTestContext) {
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(32));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

fn settings_handle(cx: &TestAppContext, main: WindowHandle<Root>) -> WindowHandle<Root> {
    cx.windows()
        .into_iter()
        .find(|window| *window != main.into())
        .and_then(|window| window.downcast::<Root>())
        .expect("设置窗口应已打开")
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("缺少控件：{selector}"))
}

fn scrollbar_thumb(
    cx: &mut VisualTestContext,
    selector: &'static str,
) -> Option<(Bounds<Pixels>, f32)> {
    let viewport = bounds(cx, selector);
    cx.update(|window, cx| {
        let colors = theme::colors(cx);
        let thumb_colors: [gpui::Hsla; 2] = [
            rgb(colors.scrollbar_thumb).into(),
            rgb(colors.scrollbar_thumb_hover).into(),
        ];
        let scale = window.scale_factor();
        let viewport = viewport.scale(scale);
        window.painted_quads().into_iter().find_map(|quad| {
            let color = quad.background.as_solid()?;
            // 保留实际透明度，避免把淡出中的滑块误判为已隐藏。
            (color.a > 0.
                && thumb_colors.contains(&color.alpha(1.))
                && viewport.contains(&quad.bounds.center())
                && quad.content_mask.bounds.contains(&quad.bounds.center())
                && quad.bounds.size.height > quad.bounds.size.width
                && quad.bounds.size.height < viewport.size.height)
                .then(|| (quad.bounds.map(|value| px(value.0 / scale)), color.a))
        })
    })
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let position = bounds(cx, selector).center();
    cx.simulate_mouse_move(position, None, Modifiers::none());
    cx.simulate_click(position, Modifiers::none());
    frame(cx);
}

fn reveal(cx: &mut VisualTestContext, selector: &'static str, viewport: &'static str) {
    let viewport = bounds(cx, viewport);
    for _ in 0..3 {
        let item = bounds(cx, selector);
        if item.top() >= viewport.top() && item.bottom() <= viewport.bottom() {
            return;
        }
        cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), viewport.center().y - item.center().y)),
            ..Default::default()
        });
        frame(cx);
    }
    let item = bounds(cx, selector);
    assert!(
        viewport.contains(&item.center()),
        "控件滚动后仍不可见：{selector}"
    );
}

fn select_page(cx: &mut VisualTestContext, page: SettingsPage) {
    reveal(cx, page.id(), "settings-navigation");
    click(cx, page.id());
}

fn fixture(cx: &mut TestAppContext) -> Fixture {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::init(cx);
        theme::apply(ThemeMode::Light, cx);
        cx.set_reduce_motion(true);
    });
    let main = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let app = cx.new(|cx| AsterApp::new(window, cx));
        Root::new(app, window, cx)
    });
    let mut main_cx = VisualTestContext::from_window(main.into(), cx);
    main_cx.update(|window, cx| window.draw(cx).clear(cx));
    main_cx.update(|window, cx| open(window, cx));
    main_cx.run_until_parked();
    let window = settings_handle(cx, main);
    let view = cx.read(|cx| {
        window
            .read(cx)
            .unwrap()
            .view()
            .clone()
            .downcast::<SettingsWindow>()
            .unwrap()
    });
    let mut settings_cx = VisualTestContext::from_window(window.into(), cx);
    settings_cx.update(|window, cx| window.draw(cx).clear(cx));
    settings_cx.run_until_parked();
    Fixture {
        main,
        main_cx,
        window,
        view,
        cx: settings_cx,
    }
}

#[gpui::test]
fn reopening_reuses_the_window_and_closing_only_removes_settings(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    let main_root = f.main.root(cx).unwrap();
    let parent_bounds = f.main_cx.update(|window, _| window.bounds());
    let initial = f.cx.update(|window, _| window.bounds());
    assert_eq!(initial.center().x, parent_bounds.center().x);
    assert!(initial.top() > parent_bounds.top());
    assert!(initial.center().y < parent_bounds.center().y);
    click(&mut f.cx, SettingsPage::Appearance.id());
    f.main_cx.simulate_resize(size(px(1200.), px(800.)));
    f.main_cx.update(|window, cx| open(window, cx));
    f.main_cx.run_until_parked();
    let repeated = settings_handle(cx, f.main);
    assert_eq!(repeated, f.window);
    assert_eq!(f.cx.update(|window, _| window.bounds()), initial);
    cx.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        assert_eq!(f.view.read(cx).page, SettingsPage::Appearance);
    });

    f.cx.update(|window, _| window.remove_window());
    f.main_cx.run_until_parked();
    cx.read(|cx| {
        assert_eq!(cx.windows().len(), 1);
        assert!(f.window.read(cx).is_err());
    });
    assert_eq!(f.main.root(cx).unwrap(), main_root);

    f.main_cx.update(|window, cx| {
        open(window, cx);
        open(window, cx);
    });
    f.main_cx.run_until_parked();
    let reopened = settings_handle(cx, f.main);
    assert_ne!(reopened, f.window);
    let parent_bounds = f.main_cx.update(|window, _| window.bounds());
    let reopened_bounds = reopened.update(cx, |_, window, _| window.bounds()).unwrap();
    assert_eq!(reopened_bounds.center().x, parent_bounds.center().x);
    assert!(reopened_bounds.center().y < parent_bounds.center().y);
    cx.read(|cx| {
        assert_eq!(cx.windows().len(), 2);
        let view = reopened
            .read(cx)
            .unwrap()
            .view()
            .clone()
            .downcast::<SettingsWindow>()
            .unwrap();
        assert_eq!(view.read(cx).page, SettingsPage::General);
    });
}

#[test]
fn initial_position_follows_the_parent_instead_of_the_display_center() {
    let parent = Bounds::new(point(px(120.), px(80.)), size(px(1520.), px(855.)));
    let first = initial_bounds(parent, None);
    assert_eq!(first.center().x, parent.center().x);
    assert!(first.top() > parent.top());
    assert!(first.top() - parent.top() < parent.bottom() - first.bottom());

    let offset = point(px(-1920.), px(240.));
    let moved = initial_bounds(Bounds::new(parent.origin + offset, parent.size), None);
    assert_eq!(moved.origin, first.origin + offset);
    assert_eq!(moved.size, first.size);
}

#[test]
fn initial_position_keeps_the_window_inside_the_available_work_area() {
    for (parent, visible) in [
        (
            Bounds::new(point(px(-2100.), px(-90.)), size(px(1520.), px(855.))),
            Bounds::new(point(px(-1920.), px(0.)), size(px(1920.), px(1040.))),
        ),
        (
            Bounds::new(point(px(1250.), px(650.)), size(px(900.), px(600.))),
            Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1040.))),
        ),
        (
            Bounds::new(point(px(120.), px(80.)), size(px(900.), px(600.))),
            Bounds::new(point(px(0.), px(0.)), size(px(1280.), px(680.))),
        ),
    ] {
        let window = initial_bounds(parent, Some(visible));
        assert!(window.left() >= visible.left());
        assert!(window.top() >= visible.top());
        assert!(window.right() <= visible.right());
        assert!(window.bottom() <= visible.bottom());
        assert!(window.size.width >= px(MIN_WINDOW_W));
        assert!(window.size.height >= px(MIN_WINDOW_H));
    }
}

#[gpui::test]
fn categories_and_scroll_remain_usable_at_the_minimum_window_size(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    f.cx.simulate_resize(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    frame(&mut f.cx);
    let window = bounds(&mut f.cx, "settings-window");
    for page in SettingsPage::all() {
        reveal(&mut f.cx, page.id(), "settings-navigation");
        let item = bounds(&mut f.cx, page.id());
        assert!(window.contains(&item.origin) && window.contains(&item.bottom_right()));
        click(&mut f.cx, page.id());
        cx.read(|cx| assert_eq!(f.view.read(cx).page, page));
    }

    select_page(&mut f.cx, SettingsPage::Shortcuts);
    let viewport = bounds(&mut f.cx, "settings-scroll-content");
    assert!(bounds(&mut f.cx, "settings-shortcut-6").bottom() > viewport.bottom());
    f.cx.simulate_event(ScrollEvent {
        position: viewport.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-500.))),
        ..Default::default()
    });
    frame(&mut f.cx);
    assert!(bounds(&mut f.cx, "settings-shortcut-6").bottom() <= viewport.bottom());
    cx.read(|cx| assert!(f.view.read(cx).scroll.offset().y < px(0.)));

    select_page(&mut f.cx, SettingsPage::General);
    cx.read(|cx| assert_eq!(f.view.read(cx).scroll.offset().y, px(0.)));
    reveal(
        &mut f.cx,
        "settings-send-shortcut",
        "settings-scroll-content",
    );
    let picker = bounds(&mut f.cx, "settings-send-shortcut");
    assert!(viewport.contains(&picker.center()));
}

#[gpui::test]
fn settings_scrollbars_snap_visibility_and_keep_the_full_drag_range(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    // 正常动效模式也必须即时显隐，不能依赖系统的减弱动态设置。
    cx.update(|cx| cx.set_reduce_motion(false));
    f.cx.simulate_resize(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    frame(&mut f.cx);
    let window_bounds = bounds(&mut f.cx, "settings-window");
    let scrolls = cx.read(|cx| {
        let settings = f.view.read(cx);
        [
            (
                "settings-scroll-content",
                "settings-scrollbar-viewport",
                settings.scroll.clone(),
            ),
            (
                "settings-navigation",
                "settings-navigation-scrollbar-viewport",
                settings.navigation_scroll.clone(),
            ),
        ]
    });

    for (content_selector, scrollbar_selector, scroll) in &scrolls {
        let viewport = bounds(&mut f.cx, content_selector);
        let track = bounds(&mut f.cx, scrollbar_selector);
        assert!(viewport.top() > window_bounds.top() + px(crate::chrome::BAR_SIZE));
        assert!(viewport.bottom() < window_bounds.bottom());
        assert_eq!(track.top(), viewport.top());
        assert_eq!(track.bottom(), viewport.bottom());
        assert!(scroll.max_offset().y > px(0.));
        assert!(scrollbar_thumb(&mut f.cx, scrollbar_selector).is_none());

        f.cx.simulate_event(ScrollEvent {
            position: viewport.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-50.))),
            ..Default::default()
        });
        frame(&mut f.cx);
        let (thumb, opacity) =
            scrollbar_thumb(&mut f.cx, scrollbar_selector).expect("滚动后应显示可拖动的滑块");
        assert_eq!(opacity, 1., "滚动后的首帧应完全显示，不播放淡入");
        assert!(scroll.offset().y < px(0.));

        let grab = thumb.center();
        f.cx.simulate_mouse_move(grab, None, Modifiers::none());
        f.cx.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
        frame(&mut f.cx);
        let middle = point(grab.x, track.center().y);
        f.cx.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
        frame(&mut f.cx);
        assert!(
            (scroll.offset().y + scroll.max_offset().y / 2.).abs() <= px(1.),
            "留白后轨道中点仍对应真实滚动范围的中点"
        );
        let bottom = point(grab.x, track.bottom() - px(1.));
        f.cx.simulate_mouse_move(bottom, MouseButton::Left, Modifiers::none());
        frame(&mut f.cx);
        f.cx.simulate_mouse_up(bottom, MouseButton::Left, Modifiers::none());
        frame(&mut f.cx);
        assert_eq!(scroll.offset().y, -scroll.max_offset().y);
        f.cx.simulate_mouse_move(viewport.center(), None, Modifiers::none());
        frame(&mut f.cx);
    }

    // 组件显隐读取真实时钟；越过闲置期限后，再驱动测试执行器兑现隐藏通知。
    std::thread::sleep(Duration::from_millis(2100));
    f.cx.executor().advance_clock(Duration::from_secs(3));
    frame(&mut f.cx);
    for (_, scrollbar_selector, _) in &scrolls {
        assert!(
            scrollbar_thumb(&mut f.cx, scrollbar_selector).is_none(),
            "闲置期限结束后应直接隐藏，不保留淡出中的滑块"
        );
    }
}

#[gpui::test]
fn navigation_arrows_toggle_sections_without_switching_pages(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    assert!(f
        .cx
        .debug_bounds("settings-nav-general-section-0")
        .is_none());
    assert!(f.cx.debug_bounds("settings-nav-plugins-toggle").is_none());

    click(&mut f.cx, SettingsPage::Appearance.id());
    click(&mut f.cx, "settings-nav-general-toggle");
    assert!(f
        .cx
        .debug_bounds("settings-nav-general-section-0")
        .is_some());
    assert!(f
        .cx
        .debug_bounds("settings-nav-general-section-4")
        .is_some());
    cx.read(|cx| assert_eq!(f.view.read(cx).page, SettingsPage::Appearance));

    click(&mut f.cx, "settings-nav-appearance-toggle");
    assert!(f
        .cx
        .debug_bounds("settings-nav-appearance-section-1")
        .is_some());
    assert!(f
        .cx
        .debug_bounds("settings-nav-general-section-0")
        .is_some());
    click(&mut f.cx, "settings-nav-general-toggle");
    assert!(f
        .cx
        .debug_bounds("settings-nav-general-section-0")
        .is_none());
    assert!(f
        .cx
        .debug_bounds("settings-nav-appearance-section-1")
        .is_some());
    cx.read(|cx| assert_eq!(f.view.read(cx).page, SettingsPage::Appearance));
}

#[gpui::test]
fn section_links_open_and_scroll_to_their_groups(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    f.cx.simulate_resize(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    frame(&mut f.cx);

    for page in SettingsPage::all() {
        select_page(&mut f.cx, page);
        // 从实际正文枚举分组，再反查目录；不能只遍历目录而漏掉没有导航入口的正文。
        let mut body_sections = Vec::new();
        for index in 0.. {
            let selector: &'static str = format!("settings-body-section-{index}").leak();
            if f.cx.debug_bounds(selector).is_none() {
                break;
            }
            body_sections.push(selector);
        }
        let toggle: &'static str = format!("{}-toggle", page.id()).leak();
        if body_sections.is_empty() {
            assert!(f.cx.debug_bounds(toggle).is_none(), "空态页不显示分组目录");
            continue;
        }
        select_page(
            &mut f.cx,
            if page == SettingsPage::General {
                SettingsPage::Appearance
            } else {
                SettingsPage::General
            },
        );
        // 调试接口要求静态选择器，每个导航目标只生成一次。
        reveal(&mut f.cx, toggle, "settings-navigation");
        click(&mut f.cx, toggle);
        for (index, &body_selector) in body_sections.iter().enumerate() {
            let selector: &'static str = format!("{}-section-{index}", page.id()).leak();
            reveal(&mut f.cx, selector, "settings-navigation");
            click(&mut f.cx, selector);
            frame(&mut f.cx);
            frame(&mut f.cx);
            let viewport = bounds(&mut f.cx, "settings-scroll-content");
            let section = bounds(&mut f.cx, body_selector);
            assert!(
                viewport.contains(&section.origin),
                "分组标题没有滚入视口：{} / {index}",
                page.title()
            );
            cx.read(|cx| {
                assert_eq!(f.view.read(cx).page, page);
                assert_eq!(f.view.read(cx).selected_section, Some(index));
            });
        }
        let extra_navigation: &'static str =
            format!("{}-section-{}", page.id(), body_sections.len()).leak();
        assert!(
            f.cx.debug_bounds(extra_navigation).is_none(),
            "目录不能登记没有正文的分组"
        );
    }

    // 搜索结果显示期间，导航子项仍能清空搜索并定位到对应分组。
    click(&mut f.cx, "settings-search");
    f.cx.simulate_input("主题");
    frame(&mut f.cx);
    reveal(
        &mut f.cx,
        "settings-nav-general-section-3",
        "settings-navigation",
    );
    click(&mut f.cx, "settings-nav-general-section-3");
    frame(&mut f.cx);
    frame(&mut f.cx);
    let viewport = bounds(&mut f.cx, "settings-scroll-content");
    let heading = bounds(&mut f.cx, "settings-section-通知");
    assert!(viewport.contains(&heading.center()));
    cx.read(|cx| assert!(f.view.read(cx).search.read(cx).value().is_empty()));

    click(&mut f.cx, "settings-nav-general-section-2");
    select_page(&mut f.cx, SettingsPage::Appearance);
    frame(&mut f.cx);
    frame(&mut f.cx);
    cx.read(|cx| {
        assert_eq!(f.view.read(cx).scroll.offset().y, px(0.));
        assert_eq!(f.view.read(cx).selected_section, None);
    });
}

#[gpui::test]
fn selecting_a_theme_updates_both_windows_without_rebuilding_the_main_view(
    cx: &mut TestAppContext,
) {
    let mut f = fixture(cx);
    f.cx.simulate_resize(size(px(MIN_WINDOW_W), px(MIN_WINDOW_H)));
    frame(&mut f.cx);
    let main_root = f.main.root(cx).unwrap();
    click(&mut f.cx, SettingsPage::Appearance.id());
    let viewport = bounds(&mut f.cx, "settings-scroll-content");
    let mut previous: Option<Bounds<Pixels>> = None;
    for selector in [
        "settings-theme-light",
        "settings-theme-system",
        "settings-theme-dark",
    ] {
        let card = bounds(&mut f.cx, selector);
        assert!(viewport.contains(&card.origin) && viewport.contains(&card.bottom_right()));
        if let Some(previous) = previous {
            assert_eq!(card.top(), previous.top(), "三个主题预览应保持同一行");
            assert!(card.left() > previous.right(), "预览卡之间应保留间距");
        }
        previous = Some(card);
    }
    let column = bounds(&mut f.cx, "settings-page-column");
    assert_eq!(previous.unwrap().right(), column.right());

    for (selector, mode, colors, selected, unselected) in [
        (
            "settings-theme-dark",
            ThemeMode::Dark,
            &theme::DARK,
            "settings-theme-dark-selected",
            "settings-theme-light-selected",
        ),
        (
            "settings-theme-light",
            ThemeMode::Light,
            &theme::LIGHT,
            "settings-theme-light-selected",
            "settings-theme-dark-selected",
        ),
    ] {
        click(&mut f.cx, selector);
        frame(&mut f.main_cx);
        cx.read(|cx| assert_eq!(Theme::global(cx).mode, mode));
        assert!(f.cx.debug_bounds(selected).is_some());
        assert!(f.cx.debug_bounds(unselected).is_none());

        // 预览同时含两套颜色，检查窗口整底，避免把缩略图误当成换肤结果。
        let surface = bounds(&mut f.cx, "settings-window");
        f.cx.update(|window, _| {
            let surface = surface.scale(window.scale_factor());
            assert!(window.painted_quads().iter().any(|quad| {
                quad.bounds == surface && quad.background == rgb(colors.content_bg).into()
            }));
        });
        f.main_cx.update(|window, _| {
            for color in [colors.content_bg, colors.panel_side_bg, colors.chrome_bg] {
                assert!(window
                    .painted_quads()
                    .iter()
                    .any(|quad| quad.background == rgb(color).into()));
            }
        });
    }
    assert_eq!(f.main.root(cx).unwrap(), main_root);

    // 选择标记从全局主题派生，其他窗口更新模式时也应同步。
    f.main_cx.update(|_, cx| theme::apply(ThemeMode::Dark, cx));
    frame(&mut f.cx);
    cx.read(|cx| assert_eq!(Theme::global(cx).mode, ThemeMode::Dark));
    assert!(f.cx.debug_bounds("settings-theme-dark-selected").is_some());
    assert!(f.cx.debug_bounds("settings-theme-light-selected").is_none());
}

#[gpui::test]
fn system_theme_updates_both_windows_and_remains_selected_after_settings_close(
    cx: &mut TestAppContext,
) {
    let mut f = fixture(cx);
    click(&mut f.cx, SettingsPage::Appearance.id());

    click(&mut f.cx, "settings-theme-dark");
    cx.read(|cx| assert_eq!(Theme::global(cx).mode, ThemeMode::Dark));
    // 测试窗口默认是浅色，选择系统后应立即从手动深色切回当前系统外观。
    click(&mut f.cx, "settings-theme-system");
    cx.read(|cx| {
        assert_eq!(theme::choice(cx), ThemeChoice::System);
        assert_eq!(Theme::global(cx).mode, ThemeMode::Light);
    });

    for (appearance, mode, colors) in [
        (WindowAppearance::Dark, ThemeMode::Dark, &theme::DARK),
        (
            WindowAppearance::VibrantLight,
            ThemeMode::Light,
            &theme::LIGHT,
        ),
        (WindowAppearance::VibrantDark, ThemeMode::Dark, &theme::DARK),
    ] {
        // GPUI 测试平台未公开系统事件注入，通过真实监听共用的外观处理入口验证。
        cx.update(|cx| theme::apply_system_appearance(appearance, cx));
        frame(&mut f.cx);
        frame(&mut f.main_cx);
        cx.read(|cx| {
            assert_eq!(theme::choice(cx), ThemeChoice::System);
            assert_eq!(Theme::global(cx).mode, mode);
            assert_eq!(Theme::global(cx).caret, rgb(colors.caret).into());
        });
        assert!(f
            .cx
            .debug_bounds("settings-theme-system-selected")
            .is_some());
        assert!(f.cx.debug_bounds("settings-theme-light-selected").is_none());
        assert!(f.cx.debug_bounds("settings-theme-dark-selected").is_none());
        let surface = bounds(&mut f.cx, "settings-window");
        f.cx.update(|window, _| {
            let surface = surface.scale(window.scale_factor());
            assert!(window.painted_quads().iter().any(|quad| {
                quad.bounds == surface && quad.background == rgb(colors.content_bg).into()
            }));
        });
        f.main_cx.update(|window, _| {
            assert!(window
                .painted_quads()
                .iter()
                .any(|quad| { quad.background == rgb(colors.content_bg).into() }));
        });
    }

    f.cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    cx.update(|cx| theme::apply_system_appearance(WindowAppearance::VibrantLight, cx));
    frame(&mut f.main_cx);
    cx.read(|cx| {
        assert_eq!(theme::choice(cx), ThemeChoice::System);
        assert_eq!(Theme::global(cx).mode, ThemeMode::Light);
    });

    f.main_cx.update(|window, cx| open(window, cx));
    f.main_cx.run_until_parked();
    let reopened = settings_handle(cx, f.main);
    let mut reopened = VisualTestContext::from_window(reopened.into(), cx);
    reopened.update(|window, cx| window.draw(cx).clear(cx));
    frame(&mut reopened);
    click(&mut reopened, SettingsPage::Appearance.id());
    assert!(reopened
        .debug_bounds("settings-theme-system-selected")
        .is_some());
}

#[gpui::test]
fn explicit_theme_choices_stop_system_following_even_when_the_color_matches(
    cx: &mut TestAppContext,
) {
    let mut f = fixture(cx);
    click(&mut f.cx, SettingsPage::Appearance.id());

    for (appearance, selector, choice, mode, next_appearance) in [
        (
            WindowAppearance::Light,
            "settings-theme-light",
            ThemeChoice::Light,
            ThemeMode::Light,
            WindowAppearance::Dark,
        ),
        (
            WindowAppearance::Dark,
            "settings-theme-dark",
            ThemeChoice::Dark,
            ThemeMode::Dark,
            WindowAppearance::Light,
        ),
    ] {
        click(&mut f.cx, "settings-theme-system");
        cx.update(|cx| theme::apply_system_appearance(appearance, cx));
        frame(&mut f.cx);
        cx.read(|cx| assert_eq!(Theme::global(cx).mode, mode));
        assert!(f
            .cx
            .debug_bounds("settings-theme-system-selected")
            .is_some());

        click(&mut f.cx, selector);
        cx.update(|cx| theme::apply_system_appearance(next_appearance, cx));
        frame(&mut f.cx);
        cx.read(|cx| {
            assert_eq!(theme::choice(cx), choice);
            assert_eq!(Theme::global(cx).mode, mode);
        });
        assert!(f
            .cx
            .debug_bounds("settings-theme-system-selected")
            .is_none());
    }
}

#[gpui::test]
fn switching_back_to_the_main_window_releases_settings_menu_gestures(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    f.cx.update(|window, _| window.activate_window());
    reveal(
        &mut f.cx,
        "settings-send-shortcut",
        "settings-scroll-content",
    );
    click(&mut f.cx, "settings-send-shortcut");
    assert!(f.cx.read(GlobalState::is_in_deferred_context));

    f.main_cx.update(|window, _| window.activate_window());
    frame(&mut f.cx);
    frame(&mut f.main_cx);
    for x in [40., 22., 8.] {
        f.main_cx
            .simulate_mouse_move(point(px(x), px(400.)), None, Modifiers::none());
    }
    frame(&mut f.main_cx);
    assert_eq!(
        bounds(&mut f.main_cx, "sidepanel").left(),
        px(crate::chrome::BAR_SIZE)
    );
    assert!(f.main_cx.debug_bounds("sidepanel-resize-handle").is_some());
    assert!(!f.cx.read(GlobalState::is_in_deferred_context));
}

#[gpui::test]
fn changing_send_shortcut_applies_to_the_existing_draft_and_survives_window_close(
    cx: &mut TestAppContext,
) {
    let mut f = fixture(cx);
    click(&mut f.main_cx, "input-card-editor");
    f.main_cx.simulate_input("保留草稿");
    let input = f.main_cx.update(|window, cx| {
        window
            .focused_input(cx)
            .unwrap()
            .as_textarea()
            .unwrap()
            .clone()
    });

    reveal(
        &mut f.cx,
        "settings-send-shortcut",
        "settings-scroll-content",
    );
    click(&mut f.cx, "settings-send-shortcut");
    f.cx.simulate_keystrokes("down down enter");
    frame(&mut f.cx);
    cx.read(|cx| {
        assert_eq!(Preferences::send_shortcut(cx), SendShortcut::ModifiedEnter);
        assert_eq!(input.read(cx).value(), "保留草稿");
    });

    f.cx.update(|window, _| window.remove_window());
    f.main_cx.run_until_parked();
    f.main_cx
        .update(|window, cx| input.update(cx, |state, cx| state.focus(window, cx)));
    f.main_cx.simulate_keystrokes("end enter");
    cx.read(|cx| assert_eq!(input.read(cx).value(), "保留草稿\n"));
    let send = editor_key("ctrl-enter", "cmd-enter");
    f.main_cx.simulate_keystrokes(send);
    cx.read(|cx| assert_eq!(input.read(cx).value(), ""));
    f.main_cx.simulate_keystrokes(send);
    cx.read(|cx| assert_eq!(input.read(cx).value(), ""));
}

#[gpui::test]
fn searching_settings_opens_the_matching_category_and_handles_no_results(cx: &mut TestAppContext) {
    let mut f = fixture(cx);
    let main_root = f.main.root(cx).unwrap();
    reveal(
        &mut f.cx,
        "settings-send-shortcut",
        "settings-scroll-content",
    );
    cx.read(|cx| assert!(f.view.read(cx).scroll.offset().y < px(0.)));

    click(&mut f.cx, "settings-search");
    f.cx.simulate_input("  主题  ");
    frame(&mut f.cx);
    cx.read(|cx| assert_eq!(f.view.read(cx).scroll.offset().y, px(0.)));
    click(&mut f.cx, "settings-search-result-settings-nav-appearance");
    cx.read(|cx| {
        let settings = f.view.read(cx);
        assert_eq!(settings.page, SettingsPage::Appearance);
        assert!(settings.search.read(cx).value().is_empty());
    });
    assert!(f.cx.debug_bounds("settings-theme-light").is_some());
    assert!(f.cx.debug_bounds("settings-theme-dark").is_some());

    click(&mut f.cx, "settings-search");
    f.cx.simulate_input("  gIt  ");
    frame(&mut f.cx);
    assert!(f
        .cx
        .debug_bounds("settings-search-result-settings-nav-git")
        .is_some());
    f.cx.simulate_keystrokes(editor_key("ctrl-a", "cmd-a"));
    f.cx.simulate_input("不存在的设置项");
    frame(&mut f.cx);
    assert!(f.cx.debug_bounds("settings-search-empty").is_some());
    cx.read(|cx| assert_eq!(f.view.read(cx).page, SettingsPage::Appearance));

    select_page(&mut f.cx, SettingsPage::General);
    cx.read(|cx| {
        let settings = f.view.read(cx);
        assert_eq!(settings.page, SettingsPage::General);
        assert!(settings.search.read(cx).value().is_empty());
    });
    assert_eq!(f.main.root(cx).unwrap(), main_root);
}
