//! 当前运行期间的输入偏好；编辑器读取同一来源，切换偏好不重建草稿。

use gpui::{App, Global};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum SendShortcut {
    #[default]
    Enter,
    CtrlEnter,
}

impl SendShortcut {
    pub fn label(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::CtrlEnter => "Ctrl + Enter",
        }
    }
}

#[derive(Default)]
pub struct Preferences {
    send_shortcut: SendShortcut,
}

impl Global for Preferences {}

impl Preferences {
    pub fn send_shortcut(cx: &App) -> SendShortcut {
        cx.try_global::<Self>()
            .map(|preferences| preferences.send_shortcut)
            .unwrap_or_default()
    }

    pub fn set_send_shortcut(shortcut: SendShortcut, cx: &mut App) {
        if Self::send_shortcut(cx) != shortcut {
            cx.default_global::<Self>().send_shortcut = shortcut;
        }
    }
}
