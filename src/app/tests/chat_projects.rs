//! 从左面板进入项目页，验证创建弹层、页面保留及滚动和边缘手势的接线。

use super::*;
use crate::chat_projects::ChatProjects;
use gpui_component::WindowExt as _;

fn open_project_app(cx: &mut TestAppContext) -> (Entity<AsterApp>, VisualTestContext) {
    let project = cx.new(|_| Project::new());
    let projects = cx.new(|_| {
        ChatProjects::with_picker(Box::new(|_, _, _| {
            Box::pin(async { PickOutcome::Chosen(std::env::temp_dir().join("Aster 测试项目")) })
        }))
    });
    let (app, mut cx) = app_with_projects(cx, project, projects);
    wait(&mut cx, 32);
    (app, cx)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.update(|window, _| window.activate_window());
    click_control(cx, selector);
    wait(cx, 32);
}

fn open_create(cx: &mut VisualTestContext) {
    click(cx, "chat-projects-create");
    assert!(cx.debug_bounds("create-chat-project-choices").is_some());
    click(cx, "start-chat-project");
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    choose_location(cx);
}

fn choose_location(cx: &mut VisualTestContext) {
    click(cx, "choose-chat-project-location");
    assert!(cx.debug_bounds("chat-project-selected-folder").is_some());
    click(cx, "chat-project-name-field");
}

fn assert_dialog_closed(cx: &mut VisualTestContext) {
    assert!(cx.debug_bounds("create-chat-project-form").is_none());
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
}

fn assert_settings_preserves_form(cx: &mut VisualTestContext, shortcut: &str) {
    cx.simulate_input("未完成的名称");
    cx.simulate_keystrokes(shortcut);
    wait(cx, 64);
    cx.read(|cx| assert_eq!(cx.windows().len(), 2));
    cx.update(|window, cx| {
        assert!(window.has_active_dialog(cx));
        window.activate_window();
    });
    wait(cx, 32);
    cx.simulate_input("后缀");
    cx.update(|window, cx| {
        let input = window.focused_input(cx).expect("返回后应能继续编辑表单");
        assert_eq!(
            input.as_input().unwrap().read(cx).value(),
            "未完成的名称后缀"
        );
    });
}

#[gpui::test]
fn settings_preserves_the_new_project_form(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    click(&mut cx, "panel-entry-projects");
    open_create(&mut cx);
    assert_settings_preserves_form(&mut cx, "ctrl-,");
    assert!(cx.debug_bounds("chat-project-selected-folder").is_some());
}

#[gpui::test]
fn settings_preserves_the_new_environment_form(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    for id in [
        "panel-mode-code",
        "code-setup-environment",
        "code-environment-new",
        "code-environment-name",
    ] {
        click(&mut cx, id);
    }
    assert_settings_preserves_form(&mut cx, "ctrl-alt-s");
}

#[gpui::test]
fn projects_and_drafts_survive_entry_mode_and_page_changes(cx: &mut TestAppContext) {
    let (app, mut cx) = open_project_app(cx);
    click(&mut cx, "input-card-editor");
    cx.simulate_input("保留正在写的草稿");
    click(&mut cx, "panel-entry-projects");
    assert!(cx.debug_bounds("chat-projects-empty").is_some());
    assert!(cx.debug_bounds("input-card").is_none());

    open_create(&mut cx);
    cx.simulate_input("学习计划");
    cx.simulate_keystrokes("enter");
    wait(&mut cx, 32);
    assert_dialog_closed(&mut cx);
    let title = bounds(&mut cx, "chat-projects-title");
    assert!(cx.debug_bounds("chat-project-empty").is_some());

    click(&mut cx, "panel-mode-code");
    settle(&mut cx);
    assert_eq!(bounds(&mut cx, "chat-projects-title"), title);
    let router = cx.read(|cx| app.read(cx).router.clone());
    router.update(&mut cx, |router, cx| router.go_to(Page::Library, cx));
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("chat-projects-page").is_none());
    router.update(&mut cx, |router, cx| router.go_to(Page::Agent, cx));
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("chat-project-empty").is_some());

    click(&mut cx, "panel-entry-new-chat");
    assert!(cx.debug_bounds("chat-projects-page").is_none());
    assert!(cx.debug_bounds("code-model-row").is_some());
    click(&mut cx, "input-card-editor");
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("保留正在写的草稿")
    );

    click(&mut cx, "panel-entry-projects");
    assert!(cx.debug_bounds("chat-project-empty").is_some());
    click(&mut cx, "chat-projects-back");
    assert!(cx.debug_bounds("chat-project-0").is_some());
    assert!(cx.debug_bounds("chat-project-1").is_none());
    click(&mut cx, "chat-project-0");
    click(&mut cx, "panel-mode-work");
    assert!(cx.debug_bounds("chat-project-empty").is_some());
}

#[gpui::test]
fn blank_names_and_cancelled_forms_do_not_create_projects(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    click(&mut cx, "panel-entry-projects");
    open_create(&mut cx);
    cx.simulate_keystrokes("enter");
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    cx.simulate_input("   \u{3000}");
    cx.simulate_keystrokes("enter");
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    click(&mut cx, "confirm-chat-project");
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    click(&mut cx, "close-create-chat-project");
    assert_dialog_closed(&mut cx);
    assert!(cx.debug_bounds("chat-projects-empty").is_some());

    open_create(&mut cx);
    cx.simulate_input("不保存的项目");
    cx.simulate_keystrokes("escape");
    wait(&mut cx, 32);
    assert_dialog_closed(&mut cx);
    assert!(cx.debug_bounds("chat-projects-empty").is_some());

    open_create(&mut cx);
    cx.simulate_keystrokes("enter");
    wait(&mut cx, 32);
    assert!(
        cx.debug_bounds("create-chat-project-form").is_some(),
        "重新打开应使用空表单"
    );
}

#[gpui::test]
fn enter_and_button_each_create_one_project_even_with_the_same_name(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    click(&mut cx, "panel-entry-projects");
    for confirm_by_keyboard in [true, false] {
        open_create(&mut cx);
        cx.simulate_input("同名项目");
        if confirm_by_keyboard {
            cx.simulate_keystrokes("enter enter");
            wait(&mut cx, 32);
        } else {
            click(&mut cx, "confirm-chat-project");
        }
        assert_dialog_closed(&mut cx);
        assert!(cx.debug_bounds("chat-project-empty").is_some());
        click(&mut cx, "chat-projects-back");
    }
    assert!(cx.debug_bounds("chat-project-0").is_some());
    assert!(cx.debug_bounds("chat-project-1").is_some());
    assert!(
        cx.debug_bounds("chat-project-2").is_none(),
        "一次提交不能重复创建"
    );
    click(&mut cx, "chat-project-1");
    assert!(cx.debug_bounds("chat-project-empty").is_some());
}

#[gpui::test]
fn project_list_scrolls_in_a_small_window_without_moving_the_header(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    cx.simulate_resize(size(px(800.), px(600.)));
    settle(&mut cx);
    click(&mut cx, "panel-entry-projects");
    for _ in 0..8 {
        open_create(&mut cx);
        cx.simulate_input("一个很长的项目名称，用来检查窄窗口中的截断和项目列表的真实滚动范围");
        cx.simulate_keystrokes("enter");
        wait(&mut cx, 32);
        assert!(
            bounds(&mut cx, "chat-projects-title").right() <= bounds(&mut cx, "content").right()
        );
        click(&mut cx, "chat-projects-back");
    }
    let header = bounds(&mut cx, "chat-projects-title");
    let create = bounds(&mut cx, "chat-projects-create");
    let viewport = bounds(&mut cx, "chat-projects-scroll");
    let first = bounds(&mut cx, "chat-project-7");
    assert!(first.right() <= viewport.right(), "长名称不能撑宽项目行");
    assert!(bounds(&mut cx, "chat-project-0").bottom() > viewport.bottom());
    cx.simulate_event(gpui::ScrollEvent {
        position: viewport.center(),
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-2000.))),
        ..Default::default()
    });
    wait(&mut cx, 32);
    let last = bounds(&mut cx, "chat-project-0");
    assert!(last.top() >= viewport.top() && last.bottom() <= viewport.bottom());
    assert!(bounds(&mut cx, "chat-project-7").top() < first.top());
    assert_eq!(bounds(&mut cx, "chat-projects-title"), header);
    assert_eq!(bounds(&mut cx, "chat-projects-create"), create);
    click(&mut cx, "chat-project-0");
    assert!(cx.debug_bounds("chat-project-empty").is_some());
    click(&mut cx, "chat-projects-back");
    assert_eq!(
        bounds(&mut cx, "chat-project-7"),
        first,
        "返回列表后回到顶部"
    );
}

#[gpui::test]
fn search_and_sort_preserve_project_identity(cx: &mut TestAppContext) {
    let (_, mut cx) = open_project_app(cx);
    click(&mut cx, "panel-entry-projects");
    click(&mut cx, "chat-projects-empty-create");
    assert!(cx.debug_bounds("create-chat-project-choices").is_some());
    click(&mut cx, "start-chat-project");
    choose_location(&mut cx);
    cx.simulate_input("Zulu");
    cx.simulate_keystrokes("enter");
    wait(&mut cx, 32);
    assert_dialog_closed(&mut cx);
    click(&mut cx, "chat-projects-back");
    for name in ["alpha", "Beta"] {
        open_create(&mut cx);
        cx.simulate_input(name);
        cx.simulate_keystrokes("enter");
        wait(&mut cx, 32);
        click(&mut cx, "chat-projects-back");
    }
    assert!(bounds(&mut cx, "chat-project-2").top() < bounds(&mut cx, "chat-project-1").top());
    assert!(bounds(&mut cx, "chat-project-1").top() < bounds(&mut cx, "chat-project-0").top());

    click(&mut cx, "chat-projects-sort");
    cx.simulate_keystrokes("down down enter");
    wait(&mut cx, 32);
    assert!(bounds(&mut cx, "chat-project-1").top() < bounds(&mut cx, "chat-project-2").top());
    assert!(bounds(&mut cx, "chat-project-2").top() < bounds(&mut cx, "chat-project-0").top());
    click(&mut cx, "chat-project-1");
    assert!(cx.debug_bounds("chat-project-detail-1").is_some());
    click(&mut cx, "chat-projects-back");

    click(&mut cx, "chat-projects-search");
    cx.simulate_input("  ALP  ");
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("chat-project-1").is_some());
    assert!(cx.debug_bounds("chat-project-0").is_none());
    assert!(cx.debug_bounds("chat-project-2").is_none());
    click(&mut cx, "panel-mode-code");
    assert!(cx.debug_bounds("chat-project-1").is_some());
    assert!(cx.debug_bounds("chat-project-0").is_none());
    click(&mut cx, "chat-project-1");
    assert!(cx.debug_bounds("chat-project-detail-1").is_some());
    click(&mut cx, "chat-projects-back");
    click(&mut cx, "chat-projects-search-field");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("没有匹配的项目");
    wait(&mut cx, 32);
    assert!(cx.debug_bounds("chat-projects-no-results").is_some());
    assert!(cx.debug_bounds("chat-projects-empty").is_none());
    click(&mut cx, "chat-projects-search");
    assert!(cx.debug_bounds("chat-projects-search-field").is_none());
    assert!(cx.debug_bounds("chat-project-0").is_some());
    assert!(cx.debug_bounds("chat-project-1").is_some());
    assert!(cx.debug_bounds("chat-project-2").is_some());
    assert!(bounds(&mut cx, "chat-project-1").top() < bounds(&mut cx, "chat-project-2").top());
}

#[gpui::test]
fn project_dialog_blocks_edge_reveals_and_hidden_code_bounds_are_ignored(cx: &mut TestAppContext) {
    let (app, mut cx) = open_project_app(cx);
    click(&mut cx, "panel-mode-code");
    let input_x = bounds(&mut cx, "input-card").center().x;
    let input_y = bounds(&mut cx, "content").bottom() - px(7.);
    cx.read(|cx| {
        assert_eq!(
            app.read(cx)
                .main_content
                .pointer_region(point(input_x, input_y), cx),
            PointerRegion::InputColumn
        );
    });
    click(&mut cx, "panel-entry-projects");
    assert!(cx.debug_bounds("input-card").is_none());
    assert!(cx.debug_bounds("chat-projects-page").is_some());
    cx.read(|cx| {
        assert_eq!(
            app.read(cx)
                .main_content
                .pointer_region(point(input_x, input_y), cx),
            PointerRegion::Normal,
            "项目页挂载后，输入卡的旧范围立即失效"
        );
    });
    push_bottom(&mut cx, input_x.into());
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open())
    });
    let center = bounds(&mut cx, "content").center();
    cx.simulate_mouse_move(center, None, Modifiers::none());
    settle(&mut cx);
    open_create(&mut cx);
    let form = bounds(&mut cx, "create-chat-project-form");
    for (x, y) in [
        (800., 30.),
        (800., 20.),
        (800., 870.),
        (800., 880.),
        (30., 450.),
        (20., 450.),
    ] {
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    }
    settle(&mut cx);
    cx.read(|cx| {
        for edge in Edge::ALL {
            assert!(
                !app.read(cx).spacers[edge.index()].read(cx).is_target_open(),
                "新建弹层内不能触发展开：{edge:?}"
            );
        }
    });
    assert_eq!(bounds(&mut cx, "create-chat-project-form"), form);
    cx.simulate_keystrokes("escape");
    wait(&mut cx, 32);
    assert_dialog_closed(&mut cx);
    cx.simulate_mouse_move(center, None, Modifiers::none());
    push_bottom(&mut cx, input_x.into());
    cx.read(|cx| {
        assert!(app.read(cx).spacers[Edge::Bottom.index()]
            .read(cx)
            .is_target_open())
    });
}
