use std::{
    cell::RefCell,
    collections::VecDeque,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use futures::{channel::oneshot, FutureExt as _, StreamExt as _};
use gpui::{
    div, px, size, AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render,
    TestAppContext, VisualTestContext, Window,
};

use super::Project;
use crate::folder_picker::PickOutcome;

struct PendingPick {
    initial_folder: Option<PathBuf>,
    complete: oneshot::Sender<PickOutcome>,
}

impl PendingPick {
    fn finish(self, outcome: PickOutcome) {
        self.complete.send(outcome).expect("选择流程应仍在等待结局");
    }
}

/// 测试替身:把每次选择请求排进队列,由测试决定何时、以什么结局兑现。
///
/// 经 [`Project::with_picker`] 注入,闭包直接捕获队列的一个句柄——不再需要
/// `cx.set_global` 那层中转(以前注入口是裸 fn 指针,捕获不了任何东西)。
#[derive(Clone, Default)]
struct ControlledPicker {
    requests: Rc<RefCell<VecDeque<PendingPick>>>,
}

impl ControlledPicker {
    fn into_project(self) -> Project {
        Project::with_picker(Box::new(move |_, initial_folder, _| {
            let (complete, result) = oneshot::channel();
            self.requests.borrow_mut().push_back(PendingPick {
                initial_folder,
                complete,
            });
            Box::pin(async move {
                result
                    .await
                    .unwrap_or_else(|_| PickOutcome::Failed("测试选择器已中断".into()))
            })
        }))
    }

    fn next_request(&self) -> PendingPick {
        self.requests
            .borrow_mut()
            .pop_front()
            .expect("应调用目录选择器")
    }

    fn has_request(&self) -> bool {
        !self.requests.borrow().is_empty()
    }
}

fn setup(cx: &mut TestAppContext) -> (Entity<Project>, VisualTestContext, ControlledPicker) {
    let picker = ControlledPicker::default();
    let project = cx.new({
        let picker = picker.clone();
        move |_| picker.into_project()
    });
    let visual = cx.add_empty_window().clone();
    (project, visual, picker)
}

fn pick(project: &Entity<Project>, visual: &mut VisualTestContext) {
    visual.update(|window, cx| {
        project.update(cx, |project, cx| project.pick(window, cx));
    });
}

fn label(project: &Entity<Project>, cx: &TestAppContext) -> Option<String> {
    project.read_with(cx, |project, _| {
        project.label().map(|label| label.to_string())
    })
}

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(name)
}

fn folders(project: &Entity<Project>, cx: &TestAppContext) -> Vec<PathBuf> {
    project.read_with(cx, |project, _| project.folders().to_vec())
}

fn selected(project: &Entity<Project>, cx: &TestAppContext) -> Option<PathBuf> {
    project.read_with(cx, |project, _| project.folder().map(ToOwned::to_owned))
}

fn select(project: &Entity<Project>, path: &Path, cx: &mut TestAppContext) -> bool {
    let check = project.update(cx, |project, cx| {
        project.check_folder(Some(path.to_owned()), cx)
    });
    let check = cx.foreground_executor().block_test(check);
    project.update(cx, |project, cx| project.select_folder(check, cx))
}

struct WorkspaceDirectory(PathBuf);

impl WorkspaceDirectory {
    fn new() -> Self {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = folder(&format!(
            "aster-project-registry-{}-{sequence}",
            std::process::id()
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn create(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }
}

impl Drop for WorkspaceDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct FolderView {
    project: Entity<Project>,
    rendered: Rc<RefCell<Vec<Option<String>>>>,
}

impl Render for FolderView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 像输入卡一样只 read Project;重绘必须由选择流程自己的 notify 驱动。
        let label = self.project.read(cx).label();
        self.rendered
            .borrow_mut()
            .push(label.as_ref().map(|label| label.to_string()));
        div().children(label)
    }
}

#[gpui::test]
fn clearing_is_ignored_until_the_pending_pick_finishes(cx: &mut TestAppContext) {
    let (project, mut visual, picker) = setup(cx);
    let mut notifications = cx.notifications(&project);
    let previous = folder("aster-previous-workspace");

    pick(&project, &mut visual);
    let first = picker.next_request();
    assert_eq!(first.initial_folder, None);
    first.finish(PickOutcome::Chosen(previous.clone()));
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    pick(&project, &mut visual);
    let pending = picker.next_request();
    assert_eq!(pending.initial_folder, Some(previous.clone()));
    cx.run_until_parked();
    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(label(&project, cx), Some("aster-previous-workspace".into()));
    assert_eq!(notifications.next().now_or_never(), None);
    assert!(!picker.has_request());

    pending.finish(PickOutcome::Cancelled);
    cx.run_until_parked();
    assert_eq!(label(&project, cx), Some("aster-previous-workspace".into()));
    assert_eq!(notifications.next().now_or_never(), None);

    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(label(&project, cx), None);
    assert_eq!(folders(&project, cx), vec![previous]);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
}

#[gpui::test]
fn a_pending_selection_blocks_repeated_pick_calls(cx: &mut TestAppContext) {
    let (project, mut visual, picker) = setup(cx);
    let mut notifications = cx.notifications(&project);
    pick(&project, &mut visual);
    let pending = picker.next_request();
    assert_eq!(pending.initial_folder, None);

    for _ in 0..3 {
        pick(&project, &mut visual);
        assert!(!picker.has_request(), "选择未结束时不能再弹一个选择器");
    }
    cx.run_until_parked();
    pick(&project, &mut visual);
    assert!(!picker.has_request());
    assert_eq!(label(&project, cx), None);
    assert_eq!(notifications.next().now_or_never(), None);

    pending.finish(PickOutcome::Cancelled);
    cx.run_until_parked();
    assert_eq!(notifications.next().now_or_never(), None);
}

#[gpui::test]
fn choosing_and_clearing_refresh_the_rendered_folder_label(cx: &mut TestAppContext) {
    let (project, mut visual, picker) = setup(cx);
    let rendered = Rc::new(RefCell::new(Vec::new()));
    let _window = cx.open_window(size(px(800.), px(100.)), {
        let project = project.clone();
        let rendered = rendered.clone();
        move |_, _| FolderView { project, rendered }
    });
    cx.run_until_parked();
    let mut notifications = cx.notifications(&project);
    assert_eq!(rendered.borrow().last(), Some(&None));
    let empty_renders = rendered.borrow().len();
    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(rendered.borrow().len(), empty_renders);

    // 名字单独给出,避免断言与标签实现一起退回完整路径。根目录没有末级名,
    // 保留根标识;重新选择仍须收到原来的完整目录,包括末尾分隔符。
    let root_label = if cfg!(windows) { r"C:\" } else { "/" };
    let mut previous = None;
    for (chosen, name) in [
        (folder("aster-workspace-one"), "aster-workspace-one"),
        (folder("aster workspace two"), "aster workspace two"),
        (
            folder("aster-parent").join("项目 资料").join(""),
            "项目 资料",
        ),
        (PathBuf::from(root_label), root_label),
    ] {
        let before = rendered.borrow().len();
        pick(&project, &mut visual);
        let pending = picker.next_request();
        assert_eq!(pending.initial_folder, previous);
        cx.run_until_parked();
        assert_eq!(notifications.next().now_or_never(), None);
        assert_eq!(rendered.borrow().len(), before);

        pending.finish(PickOutcome::Chosen(chosen.clone()));
        cx.run_until_parked();
        let expected = Some(name.to_string());
        assert_eq!(label(&project, cx), expected);
        assert_eq!(notifications.next().now_or_never(), Some(Some(())));
        assert!(rendered.borrow().len() > before);
        assert_eq!(rendered.borrow().last(), Some(&expected));
        previous = Some(chosen);
    }

    let before = rendered.borrow().len();
    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(label(&project, cx), None);
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(rendered.borrow().len() > before);
    assert_eq!(rendered.borrow().last(), Some(&None));

    let cleared_renders = rendered.borrow().len();
    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(notifications.next().now_or_never(), None);
    assert_eq!(rendered.borrow().len(), cleared_renders);

    pick(&project, &mut visual);
    let pending = picker.next_request();
    assert_eq!(pending.initial_folder, None, "清空后不能再复用旧的起始目录");
    pending.finish(PickOutcome::Cancelled);
    cx.run_until_parked();
}

#[gpui::test]
fn cancellation_and_failure_preserve_the_folder_and_allow_retry(cx: &mut TestAppContext) {
    for previous in [None, Some(folder("aster-retained-workspace"))] {
        for ready_immediately in [false, true] {
            for outcome in [
                PickOutcome::Cancelled,
                PickOutcome::Failed("测试选择器失败".into()),
            ] {
                let (project, mut visual, picker) = setup(cx);
                let mut notifications = cx.notifications(&project);
                if let Some(path) = previous.as_ref() {
                    pick(&project, &mut visual);
                    picker
                        .next_request()
                        .finish(PickOutcome::Chosen(path.clone()));
                    cx.run_until_parked();
                    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
                }
                let expected = previous
                    .as_ref()
                    .map(|_| "aster-retained-workspace".to_string());
                let expected_folders = previous.iter().cloned().collect::<Vec<_>>();

                pick(&project, &mut visual);
                let pending = picker.next_request();
                assert_eq!(pending.initial_folder, previous);
                if !ready_immediately {
                    cx.run_until_parked();
                }
                assert_eq!(label(&project, cx), expected);
                assert_eq!(folders(&project, cx), expected_folders);
                assert_eq!(notifications.next().now_or_never(), None);
                pending.finish(outcome);
                cx.run_until_parked();
                assert_eq!(label(&project, cx), expected);
                assert_eq!(folders(&project, cx), expected_folders);
                assert_eq!(notifications.next().now_or_never(), None);

                pick(&project, &mut visual);
                let retry = picker.next_request();
                assert_eq!(retry.initial_folder, previous);
                retry.finish(PickOutcome::Cancelled);
                cx.run_until_parked();
                assert_eq!(label(&project, cx), expected);
                assert_eq!(notifications.next().now_or_never(), None);
                assert!(!picker.has_request());
            }
        }
    }
}

#[gpui::test]
fn choosing_multiple_folders_keeps_their_full_paths_and_first_order(cx: &mut TestAppContext) {
    let (project, mut visual, picker) = setup(cx);
    let first = folder("aster-first-parent").join("same-name");
    let second = folder("aster-second-parent").join("same-name");

    for path in [&first, &second, &first] {
        let previous = selected(&project, cx);
        pick(&project, &mut visual);
        let pending = picker.next_request();
        assert_eq!(pending.initial_folder, previous);
        pending.finish(PickOutcome::Chosen(path.clone()));
        cx.run_until_parked();
        assert_eq!(selected(&project, cx).as_ref(), Some(path));
    }

    assert_eq!(folders(&project, cx), vec![first.clone(), second]);
    let mut notifications = cx.notifications(&project);
    pick(&project, &mut visual);
    picker
        .next_request()
        .finish(PickOutcome::Chosen(first.clone()));
    cx.run_until_parked();
    assert_eq!(folders(&project, cx).len(), 2);
    assert_eq!(notifications.next().now_or_never(), None);

    project.update(cx, |project, cx| project.clear(cx));
    assert_eq!(selected(&project, cx), None);
    assert_eq!(folders(&project, cx).len(), 2);
    pick(&project, &mut visual);
    let pending = picker.next_request();
    assert_eq!(pending.initial_folder, None);
    pending.finish(PickOutcome::Cancelled);
    cx.run_until_parked();
    assert_eq!(folders(&project, cx).first(), Some(&first));
}

#[gpui::test]
fn restored_folders_merge_legacy_selection_without_losing_offline_directories(
    cx: &mut TestAppContext,
) {
    let directory = WorkspaceDirectory::new();
    let first = directory.create("first");
    let second = directory.create("second");
    let selected_path = directory.create("legacy-selected");
    let offline = directory.0.join("offline");
    let alias = first.join("..").join("first");
    let (project, _, _) = setup(cx);
    let mut notifications = cx.notifications(&project);

    project.update(cx, |project, cx| {
        project.restore_folders(
            vec![
                first.clone(),
                second.clone(),
                alias,
                offline.clone(),
                PathBuf::from("relative-workspace"),
            ],
            Some(selected_path.clone()),
            cx,
        );
    });
    assert_eq!(
        folders(&project, cx),
        vec![
            first.clone(),
            second.clone(),
            offline.clone(),
            selected_path.clone(),
        ]
    );
    assert_eq!(selected(&project, cx), Some(selected_path));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));

    // 当前选择丢失时仍保留列表;已取消的选择也不能被列表第一项悄悄代替。
    for selection in [Some(offline.clone()), None] {
        let restored = folders(&project, cx);
        project.update(cx, |project, cx| {
            project.restore_folders(restored.clone(), selection, cx);
        });
        assert_eq!(folders(&project, cx), restored);
        assert_eq!(selected(&project, cx), None);
    }

    let (legacy, _, _) = setup(cx);
    legacy.update(cx, |project, cx| {
        project.restore_folders(Vec::new(), Some(first.clone()), cx);
    });
    assert_eq!(folders(&legacy, cx), vec![first.clone()]);
    assert_eq!(selected(&legacy, cx), Some(first));
}

#[gpui::test]
fn selecting_a_registered_folder_uses_its_original_path_and_respects_the_pending_picker(
    cx: &mut TestAppContext,
) {
    let directory = WorkspaceDirectory::new();
    let first = directory.create("first");
    let second = directory.create("second");
    let unregistered = directory.create("unregistered");
    let offline = directory.0.join("offline");
    let (project, mut visual, picker) = setup(cx);
    project.update(cx, |project, cx| {
        project.restore_folders(
            vec![first.clone(), second.clone(), offline.clone()],
            Some(second.clone()),
            cx,
        );
    });

    let mut notifications = cx.notifications(&project);
    let alias = first.join("..").join("first");
    assert!(select(&project, &alias, cx));
    assert_eq!(selected(&project, cx), Some(first.clone()));
    assert_eq!(notifications.next().now_or_never(), Some(Some(())));
    assert!(select(&project, &first, cx));
    assert_eq!(notifications.next().now_or_never(), None);

    for path in [&unregistered, &offline] {
        assert!(!select(&project, path, cx));
        assert_eq!(selected(&project, cx), Some(first.clone()));
    }
    assert_eq!(notifications.next().now_or_never(), None);

    pick(&project, &mut visual);
    let pending = picker.next_request();
    assert!(!select(&project, &second, cx));
    project.update(cx, |project, cx| {
        project.restore(second.clone(), cx);
        project.restore_folders(vec![unregistered.clone()], Some(second.clone()), cx);
    });
    assert_eq!(selected(&project, cx), Some(first.clone()));
    assert_eq!(
        folders(&project, cx),
        vec![first.clone(), second.clone(), offline]
    );
    pending.finish(PickOutcome::Cancelled);
    cx.run_until_parked();

    project.update(cx, |project, cx| project.clear(cx));
    assert!(select(&project, &second, cx));
    assert_eq!(selected(&project, cx), Some(second));
    project.update(cx, |project, cx| project.restore(alias, cx));
    assert_eq!(selected(&project, cx), Some(first));
    assert_eq!(folders(&project, cx).len(), 3);
    project.update(cx, |project, cx| project.restore(unregistered.clone(), cx));
    assert_eq!(selected(&project, cx), Some(unregistered.clone()));
    assert_eq!(folders(&project, cx).len(), 4);
    assert_eq!(folders(&project, cx).last(), Some(&unregistered));
}

#[gpui::test]
fn a_late_folder_check_cannot_undo_a_newer_choice_or_clear(cx: &mut TestAppContext) {
    let directory = WorkspaceDirectory::new();
    let first = directory.create("first");
    let second = directory.create("second");
    let (project, _, _) = setup(cx);
    project.update(cx, |project, cx| {
        project.restore_folders(vec![first.clone(), second.clone()], None, cx);
    });
    for clear in [false, true] {
        let pending = project.update(cx, |project, cx| {
            project.check_folder(Some(first.clone()), cx)
        });
        if clear {
            project.update(cx, |project, cx| project.clear(cx));
        } else {
            assert!(select(&project, &second, cx));
        }
        let late = cx.foreground_executor().block_test(pending);
        assert!(!project.update(cx, |project, cx| project.select_folder(late, cx)));
        assert_eq!(selected(&project, cx), (!clear).then(|| second.clone()));
    }
}

#[cfg(windows)]
#[gpui::test]
fn windows_folder_identity_ignores_case_without_rewriting_the_saved_path(cx: &mut TestAppContext) {
    let directory = WorkspaceDirectory::new();
    let original = directory.create("Mixed-Case");
    let upper = PathBuf::from(original.to_str().unwrap().to_uppercase());
    let offline = directory.0.join("Offline-Mixed-Case");
    let offline_upper = PathBuf::from(offline.to_str().unwrap().to_uppercase());
    let (project, mut visual, picker) = setup(cx);
    project.update(cx, |project, cx| {
        project.restore_folders(
            vec![
                original.clone(),
                upper.clone(),
                offline.clone(),
                offline_upper,
            ],
            Some(upper.clone()),
            cx,
        );
    });
    assert_eq!(
        folders(&project, cx),
        vec![original.clone(), offline.clone()]
    );
    assert_eq!(selected(&project, cx), Some(original.clone()));

    pick(&project, &mut visual);
    picker.next_request().finish(PickOutcome::Chosen(upper));
    cx.run_until_parked();
    assert_eq!(folders(&project, cx), vec![original.clone(), offline]);
    assert_eq!(selected(&project, cx), Some(original));
}

#[gpui::test]
fn a_late_result_does_not_keep_a_dropped_project_alive(cx: &mut TestAppContext) {
    let (project, mut visual, picker) = setup(cx);
    pick(&project, &mut visual);
    let pending = picker.next_request();
    cx.run_until_parked();

    let weak = project.downgrade();
    drop(project);
    cx.update(|_| {});
    assert!(weak.upgrade().is_none(), "等待选择结局不能强持有 Project");

    pending.finish(PickOutcome::Chosen(folder("aster-late-workspace")));
    cx.run_until_parked();
    assert!(weak.upgrade().is_none());
    assert!(!picker.has_request());
}
