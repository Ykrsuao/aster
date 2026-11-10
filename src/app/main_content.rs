//! 主区内容同时决定挂载哪个持久视图，以及哪份交互范围仍然有效。
//! 输入卡与聊天项目只构造一次；换入口或离开 Agent 页不会丢失其中的内容。
//! 页面与入口的判定只有一处，隐藏视图留下的几何不能继续保护边缘手势。

use gpui::*;

use crate::ai_input::AiInput;
use crate::chat_projects::ChatProjects;
use crate::edge_gesture::PointerRegion;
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

    pub(super) fn element(&self, cx: &App) -> Option<AnyElement> {
        match self.active(cx) {
            ActiveContent::Input(input) => Some(input.clone().into_any_element()),
            ActiveContent::Projects(projects) => Some(projects.clone().into_any_element()),
            ActiveContent::Blank => None,
        }
    }

    pub(super) fn pointer_region(&self, position: Point<Pixels>, cx: &App) -> PointerRegion {
        match self.active(cx) {
            ActiveContent::Input(input) => input.read(cx).pointer_region(position, cx),
            ActiveContent::Projects(_) | ActiveContent::Blank => PointerRegion::Normal,
        }
    }
}
