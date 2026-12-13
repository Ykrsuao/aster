//! Code 环境配置与选择；两处菜单共用状态，搜索属于每次展开的弹层。
//! 配置与聊天项目一样只保存在本次运行中，不启动 WSL 或执行环境变量。

use std::path::PathBuf;

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{h_flex, Icon};

use crate::assets::icons;
use crate::chrome::{NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE};
use crate::project::Project;
use crate::theme;

mod create_dialog;
mod menu;
mod wsl;

pub(super) use menu::environment_menu;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ExecutionTarget {
    Computer,
    Wsl(SharedString),
}

impl ExecutionTarget {
    pub(super) fn label(&self) -> SharedString {
        match self {
            Self::Computer => "此计算机".into(),
            Self::Wsl(name) => name.clone(),
        }
    }

    pub(super) fn icon(&self) -> &'static str {
        match self {
            Self::Computer => icons::MONITOR,
            Self::Wsl(_) => icons::SQUARE_TERMINAL,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum EnvironmentSelection {
    Computer,
    Wsl(SharedString),
    Profile(usize),
}

#[derive(Clone)]
pub(super) struct EnvironmentProfile {
    pub(super) name: SharedString,
    pub(super) target: ExecutionTarget,
    pub(super) folder: Option<PathBuf>,
    pub(super) variables: Vec<(SharedString, SharedString)>,
}

pub(super) struct Environments {
    selected: EnvironmentSelection,
    profiles: Vec<EnvironmentProfile>,
    pub(super) distributions: Vec<SharedString>,
    discovery_finished: bool,
    discovering: bool,
    discovery_error: Option<SharedString>,
    project: Entity<Project>,
}

impl Environments {
    pub(super) fn new(project: Entity<Project>) -> Self {
        Self {
            selected: EnvironmentSelection::Computer,
            profiles: Vec::new(),
            distributions: Vec::new(),
            discovery_finished: false,
            discovering: false,
            discovery_error: None,
            project,
        }
    }

    pub(super) fn label(&self) -> SharedString {
        match &self.selected {
            EnvironmentSelection::Computer => "此计算机".into(),
            EnvironmentSelection::Wsl(name) => name.clone(),
            EnvironmentSelection::Profile(index) => self.profiles[*index].name.clone(),
        }
    }

    pub(super) fn target(&self) -> ExecutionTarget {
        match &self.selected {
            EnvironmentSelection::Computer => ExecutionTarget::Computer,
            EnvironmentSelection::Wsl(name) => ExecutionTarget::Wsl(name.clone()),
            EnvironmentSelection::Profile(index) => self.profiles[*index].target.clone(),
        }
    }

    fn target_available(&self, target: &ExecutionTarget) -> bool {
        match target {
            ExecutionTarget::Computer => true,
            ExecutionTarget::Wsl(name) => self.distributions.contains(name),
        }
    }

    fn select(&mut self, selection: EnvironmentSelection, cx: &mut Context<Self>) {
        let folder = match &selection {
            EnvironmentSelection::Computer => None,
            EnvironmentSelection::Wsl(name) if self.distributions.contains(name) => None,
            EnvironmentSelection::Profile(index) => {
                let Some(profile) = self.profiles.get(*index) else {
                    return;
                };
                profile.folder.clone()
            }
            EnvironmentSelection::Wsl(_) => return,
        };
        if let Some(folder) = folder {
            self.project
                .update(cx, |project, cx| project.restore(folder, cx));
        }
        if self.selected != selection {
            self.selected = selection;
            cx.notify();
        }
    }

    pub(super) fn create_profile(
        &mut self,
        mut profile: EnvironmentProfile,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        let name = profile.name.trim();
        if name.is_empty() {
            return Err("请输入环境名称".into());
        }
        if !self.target_available(&profile.target) {
            return Err("所选运行位置不可用，请重新选择".into());
        }
        if self
            .profiles
            .iter()
            .any(|existing| existing.name.to_lowercase() == name.to_lowercase())
        {
            return Err("已有同名环境，请换一个名称".into());
        }
        profile.name = name.to_owned().into();
        let index = self.profiles.len();
        self.profiles.push(profile);
        self.select(EnvironmentSelection::Profile(index), cx);
        Ok(())
    }

    /// 注册表枚举只读取发行版名称，不唤醒 WSL；后台返回只通知仍存在的实体。
    fn discover(&mut self, cx: &mut Context<Self>) {
        if self.discovering || self.discovery_finished {
            return;
        }
        self.discovering = true;
        cx.notify();
        let read = cx.background_executor().spawn(async { wsl::installed() });
        cx.spawn(async move |this, cx| {
            let result = read.await;
            _ = this.update(cx, |environments, cx| {
                environments.discovering = false;
                environments.discovery_finished = true;
                match result {
                    Ok(names) => {
                        environments.distributions = names.into_iter().map(Into::into).collect();
                        environments.discovery_error = None;
                    }
                    Err(error) => environments.discovery_error = Some(error.into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;
