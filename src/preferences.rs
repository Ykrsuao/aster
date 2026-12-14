//! 当前运行期间的输入偏好；编辑器读取同一来源，切换偏好不重建草稿。

use gpui::{App, Global};

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum SendShortcut {
    #[default]
    Enter,
    ModifiedEnter,
}

/// 与组件库输入框的默认绑定一致。
pub const fn editor_key(ctrl: &'static str, cmd: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        cmd
    } else {
        ctrl
    }
}

impl SendShortcut {
    pub fn label(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::ModifiedEnter => editor_key("Ctrl + Enter", "Cmd + Enter"),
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
