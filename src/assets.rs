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

    /// 反向:打包进去的每个文件都必须在清单里。
    ///
    /// 只查正向(`REQUIRED ⊆ Embedded`)时,往 `assets/` 丢个文件而忘了登记是**静默**的——
    /// 清单与目录「一一对应」这条性质其实没人守。反向这条一加,漏登记立刻红,
    /// 顺带也逼着「加了但没人渲染的图标」在清单里留个案(当前 4 枚备而未渲:
    /// archive / panel-right / panel-right-filled / user-round)。
    ///
    /// 注意这仍**不**保证清单里的东西真被渲染过——图标路径是内联字符串字面量,
    /// 编译器看不见。要让编译器像报未用颜色那样报未渲染图标,得先把路径变成常量。
    #[test]
    fn no_embedded_asset_is_missing_from_the_list() {
        for path in Embedded::iter() {
            assert!(
                REQUIRED.contains(&path.as_ref()),
                "assets/ 里有 {path} 但 REQUIRED 没登记:清单与目录要一一对应"
            );
        }
    }

    /// 清单里不该有重复项——重复不会让正向那条红,只是白查一遍,
    /// 且会让「清单条数 == 目录文件数」这个人工核对失准。
    #[test]
    fn the_list_has_no_duplicates() {
        let mut sorted = REQUIRED.to_vec();
        sorted.sort_unstable();
        let mut deduped = sorted.clone();
        deduped.dedup();
        assert_eq!(sorted, deduped, "REQUIRED 有重复项");
    }
}
