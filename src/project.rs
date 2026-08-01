use std::path::PathBuf;

use gpui::*;

/// 当前工作文件夹:点输入卡下的项目托盘直接弹系统目录选择框,选定后路径
/// 回显在托盘上;托盘图标此时变 ×,点它清空回默认引导语。
/// 没有「项目」这层概念,也没有弹窗——一次点击 = 一次文件夹选择。
pub struct Project {
    folder: Option<PathBuf>,
}

impl Project {
    pub fn new() -> Self {
        Self { folder: None }
    }

    /// 托盘显示文本:选定后为完整路径(托盘文本做了中段省略,长路径两头都保得住),
    /// 未选定返回 None(托盘显示默认引导语)。
    pub fn label(&self) -> Option<SharedString> {
        self.folder
            .as_ref()
            .map(|p| SharedString::from(p.display().to_string()))
    }

    /// 弹系统目录选择框(单选);选定即替换当前文件夹,取消/出错保持原状。
    pub fn pick(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("选择文件夹".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                if let Some(path) = paths.into_iter().next() {
                    this.update(cx, |project, cx| {
                        project.folder = Some(path);
                        cx.notify();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// 清掉当前文件夹,托盘回到默认引导语。
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        if self.folder.is_some() {
            self.folder = None;
            cx.notify();
        }
    }
}
