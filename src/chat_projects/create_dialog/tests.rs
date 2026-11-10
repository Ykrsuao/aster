//! 经真实输入、按钮及异步目录结果验证两种来源，不打开系统目录窗口。

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use futures::channel::oneshot;
use gpui::{px, size, AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::{Root, ThemeMode, WindowExt as _};

use super::ChatProjects;
use crate::{folder_picker::PickOutcome, theme};

struct PickRequest {
    initial_folder: Option<std::path::PathBuf>,
    complete: oneshot::Sender<PickOutcome>,
}

type Requests = Rc<RefCell<VecDeque<PickRequest>>>;

fn setup(cx: &mut TestAppContext) -> (Entity<ChatProjects>, VisualTestContext, Requests) {
    cx.update(|cx| {
        gpui_component::init(cx);
        theme::apply(ThemeMode::Light, cx);
        cx.set_reduce_motion(true);
    });
    let requests = Requests::default();
    let pending = requests.clone();
    let projects = cx.new(|_| {
        ChatProjects::with_picker(Box::new(move |_, initial_folder, _| {
            let (complete, result) = oneshot::channel();
            pending.borrow_mut().push_back(PickRequest {
                initial_folder,
                complete,
            });
            Box::pin(async move { result.await.unwrap_or(PickOutcome::Cancelled) })
        }))
    });
    let window = cx.open_window(size(px(800.), px(600.)), |window, cx| {
        Root::new(projects.clone(), window, cx)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    redraw(&mut visual);
    (projects, visual, requests)
}

fn redraw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    cx.update(|window, _| window.activate_window());
    let bounds = cx.debug_bounds(selector).expect(selector);
    cx.simulate_click(bounds.center(), Modifiers::none());
    redraw(cx);
}

fn open_choices(cx: &mut VisualTestContext) {
    click(cx, "chat-projects-create");
    assert!(cx.debug_bounds("create-chat-project-choices").is_some());
}

fn next_request(requests: &Requests) -> PickRequest {
    requests
        .borrow_mut()
        .pop_front()
        .expect("应打开一次目录选择器")
}

fn choose_folder(cx: &mut VisualTestContext, requests: &Requests, folder: std::path::PathBuf) {
    click(cx, "choose-chat-project-location");
    next_request(requests)
        .complete
        .send(PickOutcome::Chosen(folder))
        .unwrap();
    redraw(cx);
}

fn replace_name(cx: &mut VisualTestContext, name: &str) {
    click(cx, "chat-project-name-field");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input(name);
    redraw(cx);
}

#[gpui::test]
fn source_choices_open_distinct_steps_without_starting_a_picker(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    open_choices(&mut cx);
    cx.simulate_keystrokes("enter");
    redraw(&mut cx);
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    assert!(cx.debug_bounds("chat-project-name-field").is_some());
    assert!(cx.debug_bounds("chat-project-instructions-field").is_some());
    assert!(cx.debug_bounds("choose-chat-project-location").is_some());
    assert!(requests.borrow().is_empty());
    cx.simulate_keystrokes("escape");
    redraw(&mut cx);
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));

    open_choices(&mut cx);
    cx.simulate_keystrokes("tab enter");
    redraw(&mut cx);
    assert!(cx.debug_bounds("create-chat-project-existing").is_some());
    assert!(cx.debug_bounds("chat-project-name-field").is_none());
    assert!(
        requests.borrow().is_empty(),
        "先进入说明页，不能直接弹系统选择器"
    );
    cx.simulate_keystrokes("enter");
    redraw(&mut cx);
    let request = next_request(&requests);
    assert!(request.initial_folder.is_none());
    request.complete.send(PickOutcome::Cancelled).unwrap();
    redraw(&mut cx);
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
}

#[gpui::test]
fn new_projects_require_a_location_and_keep_multiline_instructions(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    open_choices(&mut cx);
    click(&mut cx, "start-chat-project");
    cx.simulate_input("  学习计划\u{3000}");
    cx.simulate_keystrokes("enter");
    redraw(&mut cx);
    click(&mut cx, "confirm-chat-project");
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));

    click(&mut cx, "chat-project-instructions-field");
    cx.simulate_input("逐步说明");
    cx.simulate_keystrokes("enter");
    cx.simulate_input("使用中文");
    redraw(&mut cx);
    assert!(cx.debug_bounds("create-chat-project-form").is_some());
    let folder = std::env::temp_dir().join("项目位置");
    choose_folder(&mut cx, &requests, folder.clone());
    click(&mut cx, "chat-project-name-field");
    cx.simulate_keystrokes("enter enter");
    redraw(&mut cx);
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    assert!(cx.debug_bounds("chat-project-instructions").is_some());
    projects.read_with(&cx, |projects, _| {
        assert_eq!(projects.projects.len(), 1);
        assert_eq!(projects.projects[0].name.as_ref(), "学习计划");
        assert_eq!(
            projects.projects[0].instructions.as_ref(),
            "逐步说明\n使用中文"
        );
        assert_eq!(projects.projects[0].folder, folder);
    });
}

#[gpui::test]
fn existing_folders_fill_the_name_and_preserve_edits_when_reselected(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    let first_folder = std::env::temp_dir().join("项目资料").join("学习计划");
    let final_folder = std::env::temp_dir().join("最终目录");
    open_choices(&mut cx);
    click(&mut cx, "choose-chat-project-folder");
    click(&mut cx, "confirm-chat-project");
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
    choose_folder(&mut cx, &requests, first_folder.clone());
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
    assert!(cx.debug_bounds("chat-project-selected-folder").is_some());
    click(&mut cx, "chat-project-name-field");
    cx.simulate_keystrokes("ctrl-a ctrl-c");
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("学习计划")
    );
    cx.simulate_input("自定义项目名称");
    click(&mut cx, "chat-project-instructions-field");
    cx.simulate_input("保留已有的工作方式");
    click(&mut cx, "choose-chat-project-location");
    let request = next_request(&requests);
    assert_eq!(request.initial_folder, Some(first_folder));
    request
        .complete
        .send(PickOutcome::Chosen(final_folder.clone()))
        .unwrap();
    redraw(&mut cx);
    click(&mut cx, "confirm-chat-project");
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    projects.read_with(&cx, |projects, _| {
        assert_eq!(projects.projects.len(), 1);
        assert_eq!(projects.projects[0].name.as_ref(), "自定义项目名称");
        assert_eq!(
            projects.projects[0].instructions.as_ref(),
            "保留已有的工作方式"
        );
        assert_eq!(projects.projects[0].folder, final_folder);
    });
    click(&mut cx, "chat-projects-back");
    click(&mut cx, "chat-project-0");
    assert!(cx.debug_bounds("chat-project-folder").is_some());
    assert!(cx.debug_bounds("chat-project-instructions").is_some());
}

#[gpui::test]
fn cancelled_or_failed_pickers_unlock_both_forms_without_creating(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    for (source, form) in [
        ("start-chat-project", "create-chat-project-form"),
        ("choose-chat-project-folder", "create-chat-project-existing"),
    ] {
        open_choices(&mut cx);
        click(&mut cx, source);
        for outcome in [
            PickOutcome::Cancelled,
            PickOutcome::Failed("选择器不可用".into()),
        ] {
            click(&mut cx, "choose-chat-project-location");
            click(&mut cx, "choose-chat-project-location");
            click(&mut cx, "back-to-project-sources");
            click(&mut cx, "confirm-chat-project");
            assert_eq!(requests.borrow().len(), 1, "等待结果时不能重复请求或返回");
            assert!(cx.debug_bounds(form).is_some());
            next_request(&requests).complete.send(outcome).unwrap();
            redraw(&mut cx);
            assert!(cx.debug_bounds(form).is_some());
            assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
        }
        cx.simulate_keystrokes("escape");
        redraw(&mut cx);
        assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));
    }
}

#[gpui::test]
fn changing_sources_clears_the_previous_name_instructions_and_folder(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    open_choices(&mut cx);
    click(&mut cx, "choose-chat-project-folder");
    choose_folder(&mut cx, &requests, std::env::temp_dir().join("旧目录"));
    replace_name(&mut cx, "旧名称");
    click(&mut cx, "chat-project-instructions-field");
    cx.simulate_input("旧项目的指令");
    click(&mut cx, "back-to-project-sources");
    click(&mut cx, "start-chat-project");
    assert!(cx.debug_bounds("chat-project-selected-folder").is_none());
    cx.simulate_input("新的项目");
    cx.simulate_keystrokes("enter");
    redraw(&mut cx);
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
    let folder = std::env::temp_dir().join("新目录");
    choose_folder(&mut cx, &requests, folder.clone());
    click(&mut cx, "confirm-chat-project");
    projects.read_with(&cx, |projects, _| {
        assert_eq!(projects.projects.len(), 1);
        assert_eq!(projects.projects[0].name.as_ref(), "新的项目");
        assert!(projects.projects[0].instructions.is_empty());
        assert_eq!(projects.projects[0].folder, folder);
    });
}

#[gpui::test]
fn keyboard_back_does_not_submit_a_complete_form(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    open_choices(&mut cx);
    click(&mut cx, "start-chat-project");
    cx.simulate_input("不应创建的项目");
    choose_folder(&mut cx, &requests, std::env::temp_dir().join("项目位置"));
    // 目录按钮之后是返回；其 Enter 必须执行返回，不能冒泡为表单确认。
    cx.simulate_keystrokes("tab enter");
    redraw(&mut cx);
    assert!(cx.debug_bounds("create-chat-project-choices").is_some());
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
}

#[gpui::test]
fn closed_dialogs_ignore_late_folder_results(cx: &mut TestAppContext) {
    let (projects, mut cx, requests) = setup(cx);
    open_choices(&mut cx);
    click(&mut cx, "choose-chat-project-folder");
    click(&mut cx, "choose-chat-project-location");
    let pending = next_request(&requests);
    click(&mut cx, "close-create-chat-project");
    assert!(!cx.update(|window, cx| window.has_active_dialog(cx)));

    open_choices(&mut cx);
    click(&mut cx, "start-chat-project");
    cx.simulate_input("新一轮项目");
    click(&mut cx, "chat-project-instructions-field");
    cx.simulate_input("保留新草稿");
    pending
        .complete
        .send(PickOutcome::Chosen(std::env::temp_dir().join("迟到的目录")))
        .unwrap();
    redraw(&mut cx);
    cx.simulate_input("并继续输入");
    redraw(&mut cx);
    assert!(cx.debug_bounds("chat-project-selected-folder").is_none());
    click(&mut cx, "confirm-chat-project");
    assert!(projects.read_with(&cx, |projects, _| projects.projects.is_empty()));
    let folder = std::env::temp_dir().join("本轮目录");
    choose_folder(&mut cx, &requests, folder.clone());
    click(&mut cx, "confirm-chat-project");
    projects.read_with(&cx, |projects, _| {
        assert_eq!(projects.projects.len(), 1);
        assert_eq!(projects.projects[0].name.as_ref(), "新一轮项目");
        assert_eq!(
            projects.projects[0].instructions.as_ref(),
            "保留新草稿并继续输入"
        );
        assert_eq!(projects.projects[0].folder, folder);
    });
}
