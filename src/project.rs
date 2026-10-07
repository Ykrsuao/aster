use std::path::PathBuf;

use futures::future::LocalBoxFuture;
use gpui::*;

use crate::folder_picker::{pick_folder, PickOutcome};

/// 目录选择器这条缝的形状:给它窗口与起始目录,回来恰好一个结局。
///
/// **是 `Box<dyn Fn>` 而不是裸 `fn` 指针**(2026-09-20 改):fn 指针不能捕获,测试替身要
/// 把「待兑现的请求队列」交给流程,只能塞进 `cx.set_global` 再从 `cx.global()` 取回——为一个
/// 测试替身引入全局单例,而且构造实例还得靠子模块可见性写私有字段。现在替身直接捕获队列,
/// 注入口是 [`Project::with_picker`] 这个正经构造入口。
type FolderPicker =
    Box<dyn Fn(&Window, Option<PathBuf>, &App) -> LocalBoxFuture<'static, PickOutcome>>;

/// 当前工作文件夹:点工作区加号或输入卡上方的项目托盘直接弹系统目录选择框,选定后文件夹名称
/// 显示在托盘上;托盘图标此时变 ×,点它清空回默认引导语。
/// 没有「项目」这层概念,也没有弹窗——一次点击 = 一次文件夹选择。
pub struct Project {
    folder: Option<PathBuf>,
    picking: bool,
    /// 内部依赖:生产走系统选择器,测试替换结局来源,仍执行同一条 pick 流程。
    picker: FolderPicker,
}

impl Project {
    pub fn new() -> Self {
        Self::with_picker(Box::new(pick_folder))
    }

    /// 换一个结局来源。生产只有 [`Self::new`] 那一条(系统选择器);这是 seam 上的注入口,
    /// 测试替身从这里进来,重入保护、异步等待、结局落状态与通知都走同一条实现。
    pub(crate) fn with_picker(picker: FolderPicker) -> Self {
        Self {
            folder: None,
            picking: false,
            picker,
        }
    }

    /// 托盘只显示末级文件夹名称;完整路径保留在状态中,供下次打开选择器使用。
    /// 根目录没有末级名称时保留根标识;未选定返回 None(托盘显示默认引导语)。
    pub fn label(&self) -> Option<SharedString> {
        self.folder.as_ref().map(|path| {
            let name = path.file_name().unwrap_or_else(|| path.as_os_str());
            SharedString::from(name.to_string_lossy().into_owned())
        })
    }

    /// 弹系统目录选择框(单选);选定即替换当前文件夹,取消/出错保持原状。
    /// 进行中重复点击被忽略。平台差异全在 [`crate::folder_picker`] 里,这里看不到。
    pub fn pick(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.begin_pick() {
            return;
        }

        let picking = (self.picker)(window, self.folder.clone(), cx);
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
mod workflow_tests;
