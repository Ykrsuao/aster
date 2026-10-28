use std::path::{Path, PathBuf};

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

/// 已添加的工作文件夹与当前选择:点工作区加号或输入卡下方的项目托盘直接弹系统目录选择框,
/// 新目录加入工作区列表并在托盘选中;托盘图标此时变 ×,点它只清掉当前选择。
/// 没有「项目」这层概念,也没有弹窗——一次点击 = 一次文件夹选择。
pub struct Project {
    folders: Vec<PathBuf>,
    folder: Option<PathBuf>,
    picking: bool,
    /// 内部依赖:生产走系统选择器,测试替换结局来源,仍执行同一条 pick 流程。
    picker: FolderPicker,
}

impl Project {
    /// 按首次添加的顺序返回完整目录;同名但路径不同的文件夹分别保留。
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// 当前选中的完整目录。生产侧尚无读者(托盘只要 [`Self::label`]),测试据此核对选择。
    #[cfg(test)]
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// 注册并选择一个有效目录;已登记的目录沿用首次添加时的路径写法。
    pub fn restore(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if !self.picking && folder.is_dir() && self.register_and_select(folder) {
            cx.notify();
        }
    }

    /// 恢复列表与托盘选择。旧配置只有 selected,也会登记到列表里。
    /// 已登记的绝对目录即使暂时离线也保留,避免下一次保存把它误删;离线目录不自动选中。
    ///
    /// **文件夹列表的跨重启持久化尚未接入**(原先随 Agent 配置一起存,Agent 暂时拆掉,
    /// 见 `backup/agent-integration` 分支),目前只有测试借它批量登记目录。
    #[cfg(test)]
    pub fn restore_folders(
        &mut self,
        folders: Vec<PathBuf>,
        selected: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.picking {
            return;
        }
        let mut restored = Vec::new();
        for path in folders.into_iter().chain(selected.iter().cloned()) {
            if path.is_absolute() {
                register_folder(&mut restored, path);
            }
        }
        let selected = selected
            .filter(|path| path.is_dir())
            .and_then(|path| restored.iter().find(|folder| same_folder(folder, &path)))
            .cloned();
        if self.folders != restored || self.folder != selected {
            self.folders = restored;
            self.folder = selected;
            cx.notify();
        }
    }

    /// 从文件夹行新建前选中对应目录。已选中也算成功,选择器进行中不能抢改托盘。
    pub fn select_folder(&mut self, folder: &Path, cx: &mut Context<Self>) -> bool {
        if self.picking {
            return false;
        }
        let Some(folder) = self
            .folders
            .iter()
            .find(|existing| same_folder(existing, folder))
            .filter(|folder| folder.is_dir())
            .cloned()
        else {
            return false;
        };
        self.restore(folder, cx);
        true
    }

    pub fn new() -> Self {
        Self::with_picker(Box::new(pick_folder))
    }

    /// 换一个结局来源。生产只有 [`Self::new`] 那一条(系统选择器);这是 seam 上的注入口,
    /// 测试替身从这里进来,重入保护、异步等待、结局落状态与通知都走同一条实现。
    pub(crate) fn with_picker(picker: FolderPicker) -> Self {
        Self {
            folders: Vec::new(),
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

    /// 弹系统目录选择框(单选);选定后登记并切换当前选择,取消/出错保持原状。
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
    /// - 选定:登记并选中文件夹,有变化才重绘。
    /// - 取消:保持原文件夹,**不重绘**——什么都没变,重绘是白费。
    /// - 出错:同取消,外加一行 stderr。界面上不报错:一次点击 = 一次选择,
    ///   失败就当没点过,不弹二次提示。
    fn apply_outcome(&mut self, outcome: PickOutcome) -> bool {
        self.finish_pick();
        match outcome {
            PickOutcome::Chosen(path) => self.register_and_select(path),
            PickOutcome::Cancelled => false,
            PickOutcome::Failed(error) => {
                eprintln!("folder picker failed: {error}");
                false
            }
        }
    }

    fn register_and_select(&mut self, folder: PathBuf) -> bool {
        let previous_len = self.folders.len();
        let folder = register_folder(&mut self.folders, folder);
        let changed = self.folder.as_ref() != Some(&folder) || self.folders.len() != previous_len;
        self.folder = Some(folder);
        changed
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

    /// 只清掉当前选择,托盘回到默认引导语;已添加文件夹继续留在工作区列表。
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

fn register_folder(folders: &mut Vec<PathBuf>, folder: PathBuf) -> PathBuf {
    if let Some(existing) = folders
        .iter()
        .find(|existing| same_folder(existing, &folder))
    {
        return existing.clone();
    }
    folders.push(folder.clone());
    folder
}

fn same_folder(left: &Path, right: &Path) -> bool {
    // 规范路径只用于身份比较,显示与持久化保留用户首次选择的路径。
    // 已有路径可消掉 ..、符号链接与 Windows 长路径前缀;离线目录退回完整路径比较。
    fn identity(path: &Path) -> PathBuf {
        let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
        #[cfg(windows)]
        if let Some(path) = path.to_str() {
            return PathBuf::from(path.to_lowercase());
        }
        path
    }
    identity(left) == identity(right)
}

#[cfg(test)]
mod workflow_tests;
