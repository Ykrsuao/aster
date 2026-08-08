use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "assets"]
pub(crate) struct Embedded;

/// 资源加载:先查本 crate 打包的 `assets/`,未命中回退 gpui-component 内置资源。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(f) = Embedded::get(path) {
            return Ok(Some(f.data));
        }
        gpui_component_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = Embedded::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(p.to_string()))
            .collect();
        items.extend(gpui_component_assets::Assets.list(path)?);
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::Embedded;

    // Lucide 为主;message-square 与 window-* 为按像素网格自绘(见 CLAUDE.md 图标准则)。
    // titlebar-logo.png 是顶栏 Logo 位图(title_bar.rs 引用),一并纳入存在性校验。
    // fonts/ 是内嵌的思源黑体可变字体 + OFL 许可(main.rs 启动注册,缺文件启动即 panic)。
    const REQUIRED: &[&str] = &[
        "titlebar-logo.png",
        "fonts/NotoSansSC-VF.ttf",
        "fonts/OFL.txt",
        "icons/message-square.svg",
        "icons/layout-dashboard.svg",
        "icons/library.svg",
        "icons/user-round.svg",
        "icons/panel-left.svg",
        "icons/origami.svg",
        "icons/git-branch.svg",
        "icons/list-tree.svg",
        "icons/folder-tree.svg",
        "icons/bug.svg",
        "icons/square-terminal.svg",
        "icons/search.svg",
        "icons/chevron-down.svg",
        "icons/arrow-up.svg",
        "icons/paperclip.svg",
        "icons/window-minimize.svg",
        "icons/window-maximize.svg",
        "icons/window-restore.svg",
        "icons/window-close.svg",
        "icons/list-todo.svg",
        "icons/code-xml.svg",
        "icons/panel-left-filled.svg",
        "icons/panel-right.svg",
        "icons/panel-right-filled.svg",
        "icons/folder.svg",
        "icons/archive.svg",
        "icons/x.svg",
        "icons/square-pen-box.svg",
        "icons/square-pen-nib.svg",
        "icons/folder-open.svg",
        "icons/clock-dial.svg",
        "icons/clock-hands.svg",
        "icons/shapes.svg",
        "icons/shapes-tri.svg",
    ];

    #[test]
    fn all_required_icons_present() {
        for p in REQUIRED {
            assert!(Embedded::get(p).is_some(), "missing asset: {p}");
        }
    }
}
