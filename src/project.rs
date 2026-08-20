use std::path::PathBuf;

use gpui::*;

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
    pub fn pick(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !self.begin_pick() {
            return;
        }

        #[cfg(target_os = "windows")]
        let rx = match crate::folder_picker::pick_folder(window, self.folder.clone()) {
            Ok(rx) => rx,
            Err(error) => {
                self.finish_pick();
                eprintln!("failed to start folder picker: {error:#}");
                return;
            }
        };

        #[cfg(not(target_os = "windows"))]
        let rx = {
            let _ = window;
            cx.prompt_for_paths(PathPromptOptions {
                files: false,
                directories: true,
                multiple: false,
                prompt: Some("选择文件夹".into()),
            })
        };

        cx.spawn(async move |this, cx| {
            let result = rx.await;
            this.update(cx, |project, cx| {
                project.finish_pick();
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.into_iter().next() {
                            project.folder = Some(path);
                            cx.notify();
                        }
                    }
                    Ok(Ok(None)) => {}
                    Ok(Err(error)) => eprintln!("failed to open folder picker: {error:#}"),
                    Err(error) => eprintln!("folder picker task stopped: {error}"),
                }
            })
            .ok();
        })
        .detach();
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
    use super::Project;

    #[test]
    fn only_one_folder_picker_can_be_in_flight() {
        let mut project = Project::new();

        assert!(project.begin_pick());
        assert!(!project.begin_pick());

        project.finish_pick();
        assert!(project.begin_pick());
    }
}
