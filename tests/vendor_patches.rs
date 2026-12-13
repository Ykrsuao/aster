//! `vendor/gpui-component/` 十一处本地补丁的存在性护栏。
//!
//! 整目录刷新会静默覆盖本地补丁；标记数量和行为特征共同守住这些修改。

use std::fs;
use std::path::PathBuf;

const MARKER: &str = "Local fork patch";
const VENDOR: &str = "vendor/gpui-component/crates";

fn read(relative: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(VENDOR)
        .join(relative);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("读不到 vendor 补丁文件 {}: {e}", path.display()))
        .replace("\r\n", "\n")
}

const PATCHES: &[(&str, &str, &[&str])] = &[
    (
        "component/src/tooltip.rs",
        "ManagedTooltipExt 对应用公开",
        &["pub trait ManagedTooltipExt"],
    ),
    (
        "component/src/input/input.rs",
        "原始输入框跳过引擎内边距",
        &["&& self.appearance"],
    ),
    (
        "base/src/tooltip.rs",
        "tooltip 离开时立即隐藏内容",
        // 前三行在上游 `hide()` 里本来就有，必须连同 `had_recent_tooltip = true` 成段匹配。
        &[
            "        self.content = None;\n        self.previous_bounds = None;\n        \
          self.is_switching = false;\n        self.had_recent_tooltip = true;",
        ],
    ),
    (
        "base/src/scrollbar.rs",
        "滑块长度缩放值",
        &["length_scale: Option<f32>,"],
    ),
    (
        "base/src/scrollbar.rs",
        "滚动条实例动效覆盖",
        &["self.motion.unwrap_or(base_theme.scrollbar.motion())"],
    ),
    (
        "component/src/message_scroller.rs",
        "消息区自定义滚动条绘制",
        &["pub fn with_scrollbar_renderer<E: IntoElement>("],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "菜单快捷键字号和状态色",
        &["this.text_xs()\n                .text_color(if disabled {"],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "搜索框文本边界将左右方向键交给子菜单导航",
        &[
            "menu.select_left(&SelectLeft, window, cx);",
            "menu.select_right(&SelectRight, window, cx);",
        ],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "菜单关闭模糊阴影并保留轮廓",
        &[
            "pub fn shadow(mut self, shadow: bool) -> Self {",
            "shadow: true,",
            ".when(!self.shadow, |this| {",
            ".filter(|shadow| shadow.blur_radius == px(0.))",
        ],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "GPUI 0.3.16 菜单测试使用前台执行器",
        &["cx.foreground_executor().block_test(window).unwrap();"],
    ),
    (
        "base/src/input/base/element.rs",
        "光标按字体基线与字形高度居中对齐文字",
        &[
            "fn caret_vertical_span(",
            "let (cursor_top, cursor_height) = {",
        ],
    ),
];

#[test]
fn all_vendor_patches_are_still_applied() {
    for &(file, what, needles) in PATCHES {
        let source = read(file);
        for &needle in needles {
            assert!(
                source.contains(needle),
                "vendor 补丁丢了:{what}\n  文件 {VENDOR}/{file}\n  找不到 `{needle}`\n\
                 刷新 vendor 快照后要重打这处补丁"
            );
        }
        assert!(
            source.contains(MARKER),
            "{VENDOR}/{file} 里的 `{MARKER}` 标记没了,补丁注释被覆盖"
        );
    }
}

#[test]
fn vendor_patch_count_is_pinned() {
    let mut found: Vec<String> = Vec::new();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(VENDOR);
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("vendor 目录读不到") {
            let path = entry.expect("vendor 目录项读不到").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let hits = fs::read_to_string(&path).map_or(0, |s| s.matches(MARKER).count());
                let shown = path.strip_prefix(&root).unwrap_or(&path);
                found.extend((0..hits).map(|_| shown.display().to_string()));
            }
        }
    }
    found.sort();
    assert_eq!(
        found.len(),
        PATCHES.len(),
        "vendor 补丁数变了(实际带 `{MARKER}` 标记的文件:{found:#?})——\
         同步更新本测试与 CLAUDE.md 的依赖铁律"
    );
}

#[test]
fn vendor_tests_use_the_foreground_executor_for_block_test() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(VENDOR);
    let mut stack = vec![root.clone()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).expect("vendor 目录读不到") {
            let path = entry.expect("vendor 组件目录项读不到").path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let source = fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("读不到 vendor Rust 文件 {}: {e}", path.display()));
                assert!(
                    !source.contains(".executor().block_test("),
                    "{} 仍调用 GPUI 0.3.16 已移到 foreground_executor 的 block_test",
                    path.strip_prefix(&root).unwrap_or(&path).display()
                );
            }
        }
    }
}
