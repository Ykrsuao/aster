use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::*;

use crate::folder_picker::{pick_folder, FolderPicker, PickOutcome};

/// 已添加的工作文件夹与当前选择:点输入卡下方的项目托盘直接弹系统目录选择框,
/// 新目录加入工作区列表并在托盘选中;托盘图标此时变 ×,点它只清掉当前选择。
/// 没有「项目」这层概念,也没有弹窗——一次点击 = 一次文件夹选择。
pub struct Project {
    folders: Arc<Vec<PathBuf>>,
    folder: Option<PathBuf>,
    picking: bool,
    request: u64,
    /// 内部依赖:生产走系统选择器,测试替换结局来源,仍执行同一条 pick 流程。
    picker: FolderPicker,
}

/// 磁盘检查结束后，由发起操作的界面确认是否仍需切换。
pub(crate) struct FolderCheck {
    request: u64,
    folder: Result<Option<PathBuf>, SharedString>,
}

impl Project {
    /// 按首次添加的顺序返回完整目录;同名但路径不同的文件夹分别保留。
    pub fn folders(&self) -> &[PathBuf] {
        &self.folders
    }

    /// 返回当前完整目录，避免从托盘展示名称反推实际路径。
    #[cfg(test)]
    pub fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    /// 没有绑定目录的环境也要取代上一次请求，但保留当前目录。
    pub fn check_folder(
        &mut self,
        folder: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Task<FolderCheck> {
        self.request += 1;
        let request = self.request;
        let Some(path) = folder else {
            return Task::ready(FolderCheck {
                request,
                folder: Ok(None),
            });
        };
        if self.picking {
            return Task::ready(FolderCheck {
                request,
                folder: Err("正在选择工作文件夹，请稍后重试".into()),
            });
        }
        let folders = self.folders.clone();
        cx.background_spawn(async move {
            let folder = if path.is_dir() {
                Ok(Some(original_path(&folders, path)))
            } else {
                Err("工作文件夹不可用，请检查目录后重试".into())
            };
            FolderCheck { request, folder }
        })
    }

    pub fn apply_checked(
        &mut self,
        check: FolderCheck,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        if check.request != self.request {
            return Err("工作文件夹选择已变更，请重新选择".into());
        }
        if let Some(folder) = check.folder? {
            if self.register_and_select(folder) {
                cx.notify();
            }
        }
        Ok(())
    }

    /// 测试夹具同步设置初始状态，界面的磁盘检查走后台。
    #[cfg(test)]
    pub fn restore(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.request += 1;
        if !self.picking
            && folder.is_dir()
            && self.register_and_select(original_path(&self.folders, folder))
        {
            cx.notify();
        }
    }

    /// 恢复列表与托盘选择。旧配置只有 selected,也会登记到列表里。
    /// 已登记的绝对目录即使暂时离线也保留,避免下一次保存把它误删;离线目录不自动选中。
    ///
    /// 文件夹列表目前不跨重启持久化；批量恢复入口只供测试登记目录。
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
        self.request += 1;
        let mut restored = Vec::new();
        for path in folders.into_iter().chain(selected.iter().cloned()) {
            if path.is_absolute() {
                let path = original_path(&restored, path);
                if !restored.contains(&path) {
                    restored.push(path);
                }
            }
        }
        let selected = selected
            .filter(|path| path.is_absolute() && path.is_dir())
            .map(|path| original_path(&restored, path));
        if *self.folders != restored || self.folder != selected {
            self.folders = Arc::new(restored);
            self.folder = selected;
            cx.notify();
        }
    }

    /// 从文件夹行新建前选中对应目录。已选中也算成功,选择器进行中不能抢改托盘。
    pub fn select_folder(&mut self, check: FolderCheck, cx: &mut Context<Self>) -> bool {
        matches!(&check.folder, Ok(Some(path)) if self.folders.contains(path))
            && self.apply_checked(check, cx).is_ok()
    }

    pub fn new() -> Self {
        Self::with_picker(Box::new(pick_folder))
    }

    /// 换一个结局来源。生产只有 [`Self::new`] 那一条(系统选择器);这是 seam 上的注入口,
    /// 测试替身从这里进来,重入保护、异步等待、结局落状态与通知都走同一条实现。
    pub(crate) fn with_picker(picker: FolderPicker) -> Self {
        Self {
            folders: Arc::default(),
            folder: None,
            picking: false,
            request: 0,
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
        let folders = self.folders.clone();
        cx.spawn(async move |this, cx| {
            let outcome = match picking.await {
                PickOutcome::Chosen(path) => {
                    let path = cx
                        .background_spawn(async move { original_path(&folders, path) })
                        .await;
                    PickOutcome::Chosen(path)
                }
                outcome => outcome,
            };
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
        if self.folder.as_ref() == Some(&folder) {
            return false;
        }
        if !self.folders.contains(&folder) {
            Arc::make_mut(&mut self.folders).push(folder.clone());
        }
        self.folder = Some(folder);
        true
    }

    fn begin_pick(&mut self) -> bool {
        if self.picking {
            false
        } else {
            self.request += 1;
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
        self.request += 1;
        if self.folder.is_some() {
            self.folder = None;
            cx.notify();
        }
    }
}

fn original_path(folders: &[PathBuf], folder: PathBuf) -> PathBuf {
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
    if folders.is_empty() || folders.contains(&folder) {
        return folder;
    }
    let key = identity(&folder);
    folders
        .iter()
        .find(|path| identity(path) == key)
        .cloned()
        .unwrap_or(folder)
}

#[cfg(test)]
mod workflow_tests;
