//! 主区内容统一持有输入卡与聊天项目，只构造一次；换入口或离开 Agent 页不会丢失其中的内容。

use gpui::*;

use crate::ai_input::AiInput;
use crate::chat_projects::ChatProjects;
use crate::page::{Page, Router};
use crate::project::Project;
use crate::sidebar_panel::{ModeSwitch, PanelEntry};

pub(super) struct MainContent {
    router: Entity<Router>,
    mode_switch: Entity<ModeSwitch>,
    ai_input: Entity<AiInput>,
    chat_projects: Entity<ChatProjects>,
}

enum ActiveContent<'a> {
    Input(&'a Entity<AiInput>),
    Projects(&'a Entity<ChatProjects>),
    Blank,
}

impl MainContent {
    pub(super) fn new(
        router: Entity<Router>,
        mode_switch: Entity<ModeSwitch>,
        project: Entity<Project>,
        chat_projects: Entity<ChatProjects>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let ai_input = cx.new(|cx| AiInput::new(project, mode_switch.clone(), window, cx));
        Self {
            router,
            mode_switch,
            ai_input,
            chat_projects,
        }
    }

    /// 主区与会话面板的页面内容是两个独立决定，分别保留穷尽匹配。
    /// 这里不缓存当前内容，选择发生后即使尚未重画也不能读取隐藏视图的范围。
    fn active(&self, cx: &App) -> ActiveContent<'_> {
        match self.router.read(cx).current() {
            Page::Agent => match self.mode_switch.read(cx).selected() {
                Some(PanelEntry::NewChat) | None => ActiveContent::Input(&self.ai_input),
                Some(PanelEntry::Projects) => ActiveContent::Projects(&self.chat_projects),
            },
            // 这三页尚未设计内容，保持空白纸面。
            Page::Workbench | Page::Library | Page::Schedule => ActiveContent::Blank,
        }
    }

    /// 离开新建对话或切出 Agent 页时通知模式状态停止动画并记录已隐藏，
    /// 返回时由输入区渲染落定滑块，避免重播旧转场。
    pub(super) fn sync_mode_visibility(&self, window: &mut Window, cx: &mut App) {
        if !matches!(self.active(cx), ActiveContent::Input(_)) {
            self.mode_switch
                .update(cx, |state, cx| state.present(false, window, cx));
        }
    }

    pub(super) fn element(&self, cx: &App) -> Option<AnyElement> {
        match self.active(cx) {
            ActiveContent::Input(input) => Some(input.clone().into_any_element()),
            ActiveContent::Projects(projects) => Some(projects.clone().into_any_element()),
            ActiveContent::Blank => None,
        }
    }
}
