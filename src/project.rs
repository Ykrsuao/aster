use std::path::PathBuf;

use gpui::*;

use crate::folder_picker::{pick_folder, PickOutcome};

/// 当前工作文件夹:点输入卡下的项目托盘直接弹系统目录选择框,选定后路径
/// 回显在托盘上;托盘图标此时变 ×,点它清空回默认引导语。
/// 没有「项目」这层概念,也没有弹窗——一次点击 = 一次文件夹选择。
pub struct Project {
    folder: Option<PathBuf>,
    picking: bool,
}

impl Project {
    pub fn new() -> Self {
        Self {
            folder: None,
            picking: false,
        }
    }

    /// 托盘显示文本:选定后为完整路径(托盘文本做了中段省略,长路径两头都保得住),
    /// 未选定返回 None(托盘显示默认引导语)。
    pub fn label(&self) -> Option<SharedString> {
        self.folder
            .as_ref()
            .map(|p| SharedString::from(p.display().to_string()))
    }

    /// 弹系统目录选择框(单选);选定即替换当前文件夹,取消/出错保持原状。
    /// 进行中重复点击被忽略。平台差异全在 [`crate::folder_picker`] 里,这里看不到。
    pub fn pick(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.begin_pick() {
            return;
        }

        let picking = pick_folder(window, self.folder.clone(), cx);
        cx.spawn(async move |this, cx| {
            let outcome = picking.await;
            this.update(cx, |project, cx| {
                if project.apply_outcome(outcome) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 把选择结局落到状态上,返回**是否需要重绘**。
    ///
    /// 四条规则,以前全埋在 `pick` 那个 async 闭包里、一条也测不了:
    /// - **先解锁重入标志,再看结局**:放在 match 之前,以后往分支里加 early return
    ///   也漏不掉。漏一次托盘就永久点不动(标志再没人清)。
    /// - 选定:替换文件夹并重绘。
    /// - 取消:保持原文件夹,**不重绘**——什么都没变,重绘是白费。
    /// - 出错:同取消,外加一行 stderr。界面上不报错:一次点击 = 一次选择,
    ///   失败就当没点过,不弹二次提示。
    fn apply_outcome(&mut self, outcome: PickOutcome) -> bool {
        self.finish_pick();
        match outcome {
            PickOutcome::Chosen(path) => {
                self.folder = Some(path);
                true
            }
            PickOutcome::Cancelled => false,
            PickOutcome::Failed(error) => {
                eprintln!("folder picker failed: {error}");
                false
            }
        }
    }

    fn begin_pick(&mut self) -> bool {
        if self.picking {
            false
        } else {
            self.picking = true;
            true
        }
    }

    fn finish_pick(&mut self) {
        self.picking = false;
    }

    /// 清掉当前文件夹,托盘回到默认引导语。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.picking {
            return;
        }
        if self.folder.is_some() {
            self.folder = None;
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:本文件顶部是 `use gpui::*`,测试里再 `use super::*` 会把 gpui
    // 的巨型泛型类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制(同 sidebar_panel.rs)。
    use super::{PickOutcome, Project};
    use std::path::PathBuf;

    fn work_dir() -> PathBuf {
        PathBuf::from("/tmp/work")
    }

    fn picking_project() -> Project {
        let mut project = Project::new();
        assert!(project.begin_pick());
        project
    }

    #[test]
    fn only_one_folder_picker_can_be_in_flight() {
        let mut project = Project::new();

        assert!(project.begin_pick());
        assert!(!project.begin_pick());

        project.finish_pick();
        assert!(project.begin_pick());
    }

    #[test]
    fn choosing_a_folder_replaces_it_and_asks_for_a_redraw() {
        let mut project = picking_project();
        assert!(project.apply_outcome(PickOutcome::Chosen(work_dir())));
        assert_eq!(project.folder, Some(work_dir()));
    }

    /// 取消保持原文件夹,且**不重绘**——什么都没变。
    #[test]
    fn cancelling_keeps_the_previous_folder_without_redrawing() {
        let mut project = picking_project();
        project.apply_outcome(PickOutcome::Chosen(work_dir()));

        assert!(project.begin_pick());
        assert!(
            !project.apply_outcome(PickOutcome::Cancelled),
            "取消不该重绘"
        );
        assert_eq!(project.folder, Some(work_dir()), "取消不该动文件夹");
    }

    /// 出错与取消对状态的影响相同:保持原样、不重绘。区别只在多一行 stderr。
    #[test]
    fn a_failure_keeps_the_previous_folder_without_redrawing() {
        let mut project = picking_project();
        project.apply_outcome(PickOutcome::Chosen(work_dir()));

        assert!(project.begin_pick());
        assert!(!project.apply_outcome(PickOutcome::Failed("炸了".into())));
        assert_eq!(project.folder, Some(work_dir()));
    }

    /// **每一种结局都必须解锁重入标志。** 漏一种,那之后托盘就永久点不动——
    /// 而且不会有任何报错,只是点了没反应。以前这条只靠「finish_pick 写在 match
    /// 之前」这个位置约定守着,没有测试。
    #[test]
    fn every_outcome_releases_the_in_flight_flag() {
        for outcome in [
            PickOutcome::Chosen(work_dir()),
            PickOutcome::Cancelled,
            PickOutcome::Failed("炸了".into()),
        ] {
            let mut project = picking_project();
            assert!(!project.begin_pick(), "进行中应挡住重复点击");

            project.apply_outcome(outcome);

            assert!(
                project.begin_pick(),
                "结局处理完之后必须能再次选择,否则托盘永久失灵"
            );
        }
    }

    /// 选择进行中不响应清空:对话框还开着时清掉文件夹,选完回来又被写回去,
    /// 用户看到的是「清空没生效」。
    #[test]
    fn clearing_is_ignored_while_a_pick_is_in_flight() {
        let mut project = Project::new();
        project.apply_outcome(PickOutcome::Chosen(work_dir()));
        assert!(project.begin_pick());

        // clear 要 Context,测不了;这里钉住它读的那个判据
        assert!(project.picking, "进行中标志应为真,clear 据此早退");
        project.finish_pick();
        assert!(!project.picking);
    }
}
