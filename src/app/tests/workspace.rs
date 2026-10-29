//! 工作区文件夹:恢复的目录、托盘与加号共用的选择流程、同名目录各自的状态。

use super::*;

use std::sync::atomic::{AtomicU64, Ordering};

const MODES: [&str; 2] = ["panel-mode-work", "panel-mode-chat"];

fn show_actions(cx: &mut VisualTestContext, selector: &'static str) {
    let actions = bounds(cx, selector);
    let approach = point(bounds(cx, "content").center().x, actions.center().y);
    cx.simulate_mouse_move(approach, None, Modifiers::none());
    cx.simulate_mouse_move(actions.center(), None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 恢复了一个选中目录的窗口。文件夹行及其右侧操作都不该打开目录选择器,打开就 panic。
fn app_with_restored_folder(
    cx: &mut TestAppContext,
) -> (Entity<Project>, PathBuf, VisualTestContext) {
    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            panic!("文件夹行及其右侧操作不能启动目录选择器")
        }))
    });
    let selected = std::env::temp_dir();
    project.update(cx, |project, cx| project.restore(selected.clone(), cx));
    let (_, cx) = app_with_project(cx, project.clone());
    (project, selected, cx)
}

/// 恢复目录的首帧就展开:名称在、子空态在它下方且向内缩进,下拉箭头与右侧操作不显示。
#[gpui::test]
fn a_restored_folder_is_expanded_on_the_first_frame(cx: &mut TestAppContext) {
    let (_, _, mut cx) = app_with_restored_folder(cx);
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(bounds(&mut cx, "workspace-folder-0-name").size.width > px(0.));
    assert!(cx.debug_bounds("workspace-folder-0-chevron").is_none());
    assert!(cx.debug_bounds("workspace-folder-0-more").is_none());
    assert!(cx.debug_bounds("workspace-folder-0-create").is_none());
    let folder = bounds(&mut cx, "workspace-folder-0-toggle");
    let empty = bounds(&mut cx, "workspace-folder-0-empty");
    assert!(empty.top() >= folder.bottom(), "子空态应在文件夹行下方");
    assert!(empty.left() > folder.left(), "子空态应向文件夹内缩进");
}

/// 文件夹行的操作区不属于折叠命中区,尺寸与位置和「最近」分组的操作逐枚对齐。
#[gpui::test]
fn folder_actions_line_up_with_the_recent_section_actions(cx: &mut TestAppContext) {
    let (_, _, mut cx) = app_with_restored_folder(cx);
    let folder = bounds(&mut cx, "workspace-folder-0-toggle");
    let folder_actions = bounds(&mut cx, "workspace-folder-0-actions");
    let recent_actions = bounds(&mut cx, "recent-section-actions");
    assert_eq!(
        folder.right(),
        folder_actions.left(),
        "操作区不属于折叠命中区"
    );
    assert_eq!(folder_actions.size, recent_actions.size);
    assert_eq!(folder_actions.left(), recent_actions.left());
    show_actions(&mut cx, "recent-section-actions");
    let recent_buttons = [
        (
            "workspace-folder-0-more",
            bounds(&mut cx, "recent-section-more"),
        ),
        (
            "workspace-folder-0-create",
            bounds(&mut cx, "recent-section-create"),
        ),
    ];
    show_actions(&mut cx, "workspace-folder-0-actions");
    for (selector, recent_button) in recent_buttons {
        let button = bounds(&mut cx, selector);
        assert_eq!(button.size, recent_button.size);
        assert_eq!(button.left(), recent_button.left());
    }
}

/// 折叠的文件夹移除子空态占位,并且不随外层分组、模式或面板开合复位。
#[gpui::test]
fn a_folded_folder_stays_folded_across_section_mode_and_panel_changes(cx: &mut TestAppContext) {
    let (_, _, mut cx) = app_with_restored_folder(cx);
    let expanded_recent_top = bounds(&mut cx, "recent-section-toggle").top();
    click_control(&mut cx, "workspace-folder-0-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_some());
    assert!(
        bounds(&mut cx, "recent-section-toggle").top() < expanded_recent_top,
        "折叠文件夹应移除子空态占位"
    );

    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_none());
    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());

    for mode in ["panel-mode-chat", "panel-mode-work"] {
        click_control(&mut cx, mode);
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
    }

    reopen_left_panel(&mut cx);
    assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
}

/// 点名称开合文件夹;展开或折叠时点三点、新建都不改变开合,也不换掉当前选择。
#[gpui::test]
fn folder_actions_never_fold_the_folder(cx: &mut TestAppContext) {
    let (project, selected, mut cx) = app_with_restored_folder(cx);
    let expanded_recent_top = bounds(&mut cx, "recent-section-toggle").top();
    for expanded in [true, false] {
        if !expanded {
            click_control(&mut cx, "workspace-folder-0-name");
            assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        }
        show_actions(&mut cx, "workspace-folder-0-actions");
        for selector in ["workspace-folder-0-more", "workspace-folder-0-create"] {
            let center = bounds(&mut cx, selector).center();
            cx.simulate_mouse_move(center, None, Modifiers::none());
            cx.simulate_click(center, Modifiers::none());
            assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
            assert_eq!(
                cx.debug_bounds("workspace-folder-0-empty").is_some(),
                expanded,
                "{selector} 的点击不能折叠或展开文件夹"
            );
        }
    }
    assert!(cx.debug_bounds("workspace-folder-0-chevron").is_none());
    click_control(&mut cx, "workspace-folder-0-name");
    assert!(cx.debug_bounds("workspace-folder-0-empty").is_some());
    assert_eq!(
        bounds(&mut cx, "recent-section-toggle").top(),
        expanded_recent_top
    );
    cx.read(|cx| assert_eq!(project.read(cx).folder(), Some(selected.as_path())));
}

/// 选择器收到的请求:初始目录与完成通道。测试决定每次选择何时、以什么结局完成。
type PickRequests = Rc<RefCell<VecDeque<(Option<PathBuf>, oneshot::Sender<PickOutcome>)>>>;

/// 选择器排队的窗口,切到 `mode`。选择在测试完成前一直挂起,才看得到进行中的重入保护。
fn app_with_queued_picker(
    cx: &mut TestAppContext,
    mode: &'static str,
) -> (Entity<Project>, PickRequests, VisualTestContext) {
    let requests: PickRequests = Rc::new(RefCell::new(VecDeque::new()));
    let project = cx.new({
        let requests = requests.clone();
        move |_| {
            Project::with_picker(Box::new(move |_, initial_folder, _| {
                let (complete, result) = oneshot::channel();
                requests.borrow_mut().push_back((initial_folder, complete));
                Box::pin(async move { result.await.expect("测试必须完成每次选择") })
            }))
        }
    });
    let (_, mut cx) = app_with_project(cx, project.clone());
    click_control(&mut cx, mode);
    (project, requests, cx)
}

/// 点击托盘文字、托盘图标或工作区加号。
fn click_entry(cx: &mut VisualTestContext, selector: &'static str) {
    if selector == "workspace-section-create" {
        // 隐藏图标尚未登记调试边界，先悬停始终占位的操作区，等图标画出再取命中盒。
        show_actions(cx, "workspace-section-actions");
    }
    let center = bounds(cx, selector).center();
    cx.simulate_mouse_move(center, None, Modifiers::none());
    cx.simulate_click(center, Modifiers::none());
}

/// 从 `entry` 发起一次选择,取出选择器收到的请求。
fn begin_pick(
    cx: &mut VisualTestContext,
    requests: &PickRequests,
    entry: &'static str,
) -> (Option<PathBuf>, oneshot::Sender<PickOutcome>) {
    click_entry(cx, entry);
    requests
        .borrow_mut()
        .pop_front()
        .unwrap_or_else(|| panic!("{entry} 应调用共享选择器"))
}

fn finish_pick(
    cx: &mut VisualTestContext,
    complete: oneshot::Sender<PickOutcome>,
    outcome: PickOutcome,
) {
    complete.send(outcome).unwrap();
    cx.run_until_parked();
}

/// 用加号选中 `a` 并把它折叠起来,返回 `a` 的完整路径。
fn choose_and_fold_first(cx: &mut VisualTestContext, requests: &PickRequests) -> PathBuf {
    let chosen = std::env::temp_dir().join("a");
    let (_, complete) = begin_pick(cx, requests, "workspace-section-create");
    finish_pick(cx, complete, PickOutcome::Chosen(chosen.clone()));
    click_control(cx, "workspace-folder-0-toggle");
    chosen
}

/// 再用托盘加上 `workspace-two` 并折叠它:两个目录都在、都折叠。
fn add_and_fold_second(cx: &mut VisualTestContext, requests: &PickRequests) -> PathBuf {
    let second = PathBuf::from("workspace-two");
    let (_, complete) = begin_pick(cx, requests, "project-tray-text");
    finish_pick(cx, complete, PickOutcome::Chosen(second.clone()));
    click_control(cx, "workspace-folder-1-toggle");
    second
}

/// 托盘与工作区加号共用一次进行中的选择:任一入口在选,两个入口都不再开选择器。
#[gpui::test]
fn the_tray_and_the_workspace_plus_share_one_pending_pick(cx: &mut TestAppContext) {
    for mode in MODES {
        let (_, requests, mut cx) = app_with_queued_picker(cx, mode);
        let (initial, complete) = begin_pick(&mut cx, &requests, "workspace-section-create");
        assert_eq!(initial, None);
        assert!(cx.debug_bounds("workspace-section-empty").is_some());
        for entry in ["project-tray-text", "workspace-section-create"] {
            click_entry(&mut cx, entry);
            assert!(requests.borrow().is_empty(), "两个入口须共享重入保护");
        }
        finish_pick(&mut cx, complete, PickOutcome::Cancelled);

        let (_, complete) = begin_pick(&mut cx, &requests, "project-tray-text");
        click_entry(&mut cx, "workspace-section-create");
        assert!(
            requests.borrow().is_empty(),
            "托盘选择期间加号不能再开选择器"
        );
        finish_pick(&mut cx, complete, PickOutcome::Cancelled);
    }
}

/// 选定目录后托盘改画文件夹名,工作区出现默认展开的文件夹行;折叠外层分组不丢这一行。
#[gpui::test]
fn choosing_a_folder_updates_the_tray_and_the_workspace(cx: &mut TestAppContext) {
    for mode in MODES {
        let (project, requests, mut cx) = app_with_queued_picker(cx, mode);
        let initial_text_width = bounds(&mut cx, "project-tray-text").size.width;
        let (_, complete) = begin_pick(&mut cx, &requests, "workspace-section-create");
        finish_pick(
            &mut cx,
            complete,
            PickOutcome::Chosen(std::env::temp_dir().join("a")),
        );
        cx.read(|cx| assert_eq!(project.read(cx).label().as_deref(), Some("a")));
        // 状态变了还不够：原来的引导语必须从实际绘制的托盘中消失。
        assert!(
            bounds(&mut cx, "project-tray-text").size.width < initial_text_width,
            "托盘应重绘为文件夹名称"
        );
        assert!(
            cx.debug_bounds("workspace-section-empty").is_none(),
            "选定文件夹后，工作区必须移除暂无工作区空态"
        );
        let workspace_name_width = bounds(&mut cx, "workspace-folder-0-name").size.width;
        assert!(workspace_name_width > px(0.), "工作区必须显示文件夹名称");
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_some(),
            "新选文件夹应默认展开并显示子空态"
        );

        click_control(&mut cx, "workspace-section-toggle");
        assert!(cx.debug_bounds("workspace-folder-0-name").is_none());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        click_control(&mut cx, "workspace-section-toggle");
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "折叠再展开应保留已选文件夹"
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_some());
    }
}

/// 折叠文件夹不开选择器;托盘从当前目录开始选,取消后托盘、文件夹行与折叠都不变。
#[gpui::test]
fn cancelling_a_pick_keeps_the_folder_and_its_fold(cx: &mut TestAppContext) {
    for mode in MODES {
        let (project, requests, mut cx) = app_with_queued_picker(cx, mode);
        let chosen = choose_and_fold_first(&mut cx, &requests);
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(requests.borrow().is_empty(), "折叠文件夹不能再次选择目录");
        let chosen_text_width = bounds(&mut cx, "project-tray-text").size.width;
        let workspace_name_width = bounds(&mut cx, "workspace-folder-0-name").size.width;

        let (initial, complete) = begin_pick(&mut cx, &requests, "project-tray-text");
        assert_eq!(initial, Some(chosen));
        finish_pick(&mut cx, complete, PickOutcome::Cancelled);
        cx.read(|cx| assert_eq!(project.read(cx).label().as_deref(), Some("a")));
        assert_eq!(
            bounds(&mut cx, "project-tray-text").size.width,
            chosen_text_width
        );
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "取消选择必须保留工作区中的文件夹"
        );
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_none(),
            "取消选择必须保留文件夹的折叠状态"
        );
    }
}

/// 选择另一个目录时追加一行:第一行的名称、位置与折叠都保留,新行默认展开,按添加顺序排。
#[gpui::test]
fn choosing_another_folder_appends_a_row(cx: &mut TestAppContext) {
    for mode in MODES {
        let (project, requests, mut cx) = app_with_queued_picker(cx, mode);
        let chosen = choose_and_fold_first(&mut cx, &requests);
        let chosen_text_width = bounds(&mut cx, "project-tray-text").size.width;
        let workspace_name_width = bounds(&mut cx, "workspace-folder-0-name").size.width;

        let (initial, complete) = begin_pick(&mut cx, &requests, "project-tray-text");
        assert_eq!(initial, Some(chosen.clone()));
        let second = PathBuf::from("workspace-two");
        finish_pick(&mut cx, complete, PickOutcome::Chosen(second.clone()));
        cx.read(|cx| {
            assert_eq!(project.read(cx).label().as_deref(), Some("workspace-two"));
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert!(bounds(&mut cx, "project-tray-text").size.width > chosen_text_width);
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width,
            "选择另一目录后，第一个目录的名称与位置身份必须保留"
        );
        assert!(
            bounds(&mut cx, "workspace-folder-1-name").size.width > workspace_name_width,
            "第二个目录必须有自己的文件夹行"
        );
        assert!(
            cx.debug_bounds("workspace-folder-0-empty").is_none(),
            "添加目录不能重置第一个目录的折叠状态"
        );
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_some());
        assert!(
            bounds(&mut cx, "workspace-folder-0-toggle").top()
                < bounds(&mut cx, "workspace-folder-1-toggle").top(),
            "文件夹按添加顺序显示"
        );
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());
    }
}

/// 清除托盘只释放当前选择,已添加的目录与各自的折叠留在工作区;之后加号从空选择开始,
/// 取消也不动它们。
#[gpui::test]
fn clearing_the_tray_keeps_the_folders_and_their_folds(cx: &mut TestAppContext) {
    for mode in MODES {
        let (project, requests, mut cx) = app_with_queued_picker(cx, mode);
        let initial_text_width = bounds(&mut cx, "project-tray-text").size.width;
        let chosen = choose_and_fold_first(&mut cx, &requests);
        let second = add_and_fold_second(&mut cx, &requests);
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());

        click_entry(&mut cx, "project-tray-icon");
        assert!(requests.borrow().is_empty());
        cx.read(|cx| {
            assert_eq!(project.read(cx).label(), None);
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert_eq!(
            bounds(&mut cx, "project-tray-text").size.width,
            initial_text_width
        );
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-1-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
        assert!(cx.debug_bounds("workspace-section-empty").is_none());

        let (initial, complete) = begin_pick(&mut cx, &requests, "workspace-section-create");
        assert_eq!(initial, None);
        finish_pick(&mut cx, complete, PickOutcome::Cancelled);
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-0-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-1-name").is_some());
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
    }
}

/// 重选已添加的目录(清托盘后经加号,或经托盘换回另一个)只换当前选择,
/// 不重置折叠、不追加新行。
#[gpui::test]
fn re_picking_an_added_folder_keeps_its_fold_and_adds_no_row(cx: &mut TestAppContext) {
    for mode in MODES {
        let (project, requests, mut cx) = app_with_queued_picker(cx, mode);
        let chosen = choose_and_fold_first(&mut cx, &requests);
        let workspace_name_width = bounds(&mut cx, "workspace-folder-0-name").size.width;
        let second = add_and_fold_second(&mut cx, &requests);
        click_entry(&mut cx, "project-tray-icon");

        let (initial, complete) = begin_pick(&mut cx, &requests, "workspace-section-create");
        assert_eq!(initial, None);
        finish_pick(&mut cx, complete, PickOutcome::Chosen(second.clone()));
        assert!(cx.debug_bounds("workspace-section-empty").is_none());
        assert!(
            cx.debug_bounds("workspace-folder-1-empty").is_none(),
            "清托盘后重选已添加目录不能重置折叠"
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());

        let (initial, complete) = begin_pick(&mut cx, &requests, "project-tray-text");
        assert_eq!(initial, Some(second.clone()));
        finish_pick(&mut cx, complete, PickOutcome::Chosen(chosen.clone()));
        cx.read(|cx| {
            assert_eq!(project.read(cx).folder(), Some(chosen.as_path()));
            assert_eq!(
                project.read(cx).folders(),
                &[chosen.clone(), second.clone()]
            );
        });
        assert_eq!(
            bounds(&mut cx, "workspace-folder-0-name").size.width,
            workspace_name_width
        );
        assert!(cx.debug_bounds("workspace-folder-0-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-1-empty").is_none());
        assert!(cx.debug_bounds("workspace-folder-2-name").is_none());
        assert!(requests.borrow().is_empty());
    }
}

/// 测试结束时删掉建出来的临时目录。
struct TestDirectories(PathBuf);

impl Drop for TestDirectories {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 末级名称相同的两个真实目录 `first/shared` 与 `second/shared`,后恢复的那个是当前选择。
/// 折叠与新建操作都不该打开目录选择器,打开就 panic。返回的守卫要活到测试结束。
fn app_with_same_named_folders(
    cx: &mut TestAppContext,
) -> (
    TestDirectories,
    Entity<Project>,
    [PathBuf; 2],
    VisualTestContext,
) {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let temporary = std::env::temp_dir().join(format!(
        "rivus-app-workspaces-{}-{}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir(&temporary).unwrap();
    let temporary = TestDirectories(temporary);
    let first = temporary.0.join("first").join("shared");
    let second = temporary.0.join("second").join("shared");
    for folder in [&first, &second] {
        std::fs::create_dir_all(folder).unwrap();
    }

    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            panic!("文件夹折叠与新建操作不能打开目录选择器")
        }))
    });
    project.update(cx, |project, cx| {
        project.restore(first.clone(), cx);
        project.restore(second.clone(), cx);
    });
    let (_, cx) = app_with_project(cx, project.clone());
    cx.run_until_parked();
    (temporary, project, [first, second], cx)
}

/// 两个目录行都在,各自的子空态是否显示与 `expanded` 一致。
fn assert_folders(cx: &mut VisualTestContext, expanded: [bool; 2]) {
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(cx.debug_bounds("workspace-folder-2-name").is_none());
    for ((name, empty), expanded) in [
        ("workspace-folder-0-name", "workspace-folder-0-empty"),
        ("workspace-folder-1-name", "workspace-folder-1-empty"),
    ]
    .into_iter()
    .zip(expanded)
    {
        assert!(cx.debug_bounds(name).is_some(), "缺少目录行 {name}");
        assert_eq!(cx.debug_bounds(empty).is_some(), expanded, "{empty}");
    }
}

/// 同名目录按完整路径各画一行、各自折叠,折叠不改当前选择。
#[gpui::test]
fn same_named_folders_fold_independently(cx: &mut TestAppContext) {
    let (_dirs, project, [first, second], mut cx) = app_with_same_named_folders(cx);
    assert_folders(&mut cx, [true, true]);
    assert_eq!(
        bounds(&mut cx, "workspace-folder-0-name").size.width,
        bounds(&mut cx, "workspace-folder-1-name").size.width,
        "两个目录的末级名称相同，仍必须绘制为两行"
    );
    let second_expanded_top = bounds(&mut cx, "workspace-folder-1-toggle").top();

    click_control(&mut cx, "workspace-folder-0-name");
    assert_folders(&mut cx, [false, true]);
    assert!(bounds(&mut cx, "workspace-folder-1-toggle").top() < second_expanded_top);
    click_control(&mut cx, "workspace-folder-1-toggle");
    assert_folders(&mut cx, [false, false]);
    click_control(&mut cx, "workspace-folder-0-toggle");
    assert_folders(&mut cx, [true, false]);
    cx.read(|cx| {
        assert_eq!(project.read(cx).folder(), Some(second.as_path()));
        assert_eq!(project.read(cx).folders(), &[first.clone(), second.clone()]);
    });
}

/// 同名目录各自的折叠不随模式、外层分组或面板开合复位。
#[gpui::test]
fn same_named_folder_folds_survive_mode_section_and_panel_changes(cx: &mut TestAppContext) {
    let (_dirs, _, _, mut cx) = app_with_same_named_folders(cx);
    click_control(&mut cx, "workspace-folder-1-toggle");
    assert_folders(&mut cx, [true, false]);

    for mode in ["panel-mode-chat", "panel-mode-work"] {
        click_control(&mut cx, mode);
        assert_folders(&mut cx, [true, false]);
    }
    click_control(&mut cx, "workspace-section-toggle");
    assert!(cx.debug_bounds("workspace-folder-0-name").is_none());
    assert!(cx.debug_bounds("workspace-folder-1-name").is_none());
    click_control(&mut cx, "workspace-section-toggle");
    assert_folders(&mut cx, [true, false]);

    reopen_left_panel(&mut cx);
    assert_folders(&mut cx, [true, false]);
}

/// 每一行的新建把这一行的完整路径选为工作文件夹,不改动任一目录的开合。
#[gpui::test]
fn each_same_named_folders_create_selects_its_own_path(cx: &mut TestAppContext) {
    let (_dirs, project, [first, second], mut cx) = app_with_same_named_folders(cx);
    click_control(&mut cx, "workspace-folder-1-toggle");
    assert_folders(&mut cx, [true, false]);

    for (actions, create, target) in [
        (
            "workspace-folder-0-actions",
            "workspace-folder-0-create",
            &first,
        ),
        (
            "workspace-folder-1-actions",
            "workspace-folder-1-create",
            &second,
        ),
    ] {
        show_actions(&mut cx, actions);
        let center = bounds(&mut cx, create).center();
        cx.simulate_mouse_move(center, None, Modifiers::none());
        cx.simulate_click(center, Modifiers::none());
        cx.run_until_parked();
        assert_folders(&mut cx, [true, false]);
        cx.read(|cx| {
            assert_eq!(
                project.read(cx).folder(),
                Some(target.as_path()),
                "{create} 必须把对应目录选为工作文件夹"
            );
            assert_eq!(project.read(cx).folders(), &[first.clone(), second.clone()]);
        });
    }
}

/// 清除托盘后同名目录的行与各自的折叠都还在。
#[gpui::test]
fn clearing_the_tray_keeps_same_named_folders(cx: &mut TestAppContext) {
    let (_dirs, project, [first, second], mut cx) = app_with_same_named_folders(cx);
    click_control(&mut cx, "workspace-folder-1-toggle");
    assert_folders(&mut cx, [true, false]);

    click_control(&mut cx, "project-tray-icon");
    cx.run_until_parked();
    assert_folders(&mut cx, [true, false]);
    cx.read(|cx| {
        assert!(project.read(cx).folder().is_none());
        assert_eq!(project.read(cx).folders(), &[first, second]);
    });
}
