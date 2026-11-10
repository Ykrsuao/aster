//! `vendor/gpui-component/` 十处本地补丁的存在性护栏。
//!
//! 上游 fork 已入库,刷新快照(整目录覆盖)时补丁会被**静默**冲掉——没有编译错误,
//! 只有跑起来才看得出 tooltip 离开后拖尾、输入卡凭空长高 16px、滚动条滑块变回原长。
//! CLAUDE.md 的「依赖铁律」记着要重打,但那是给人看的;这里让它变成红灯。
//! (2026-09-21 随上游改名重核过一遍:`crates/ui` 现在叫 `crates/component`。
//! 2026-10-27 升到 gpui-kit@611b55e 时由八处减为五处:光标 1px、重复聚焦不藏光标、
//! 跨触发者防串台已被上游修掉,悬停延迟改由 `main.rs` 安装 `TooltipDefaults` 配置。)
//!
//! 两层校验各有分工:
//! - **标记计数**恰为 10 —— 补丁整段丢失时,单看某个值可能碰巧仍与上游相同而漏检;
//!   数标记则一定会红。反过来新增补丁时这里也会红,提醒同步 CLAUDE.md。
//!   数的是标记**出现次数**而不是文件数,一个文件可以住两处补丁。
//! - **逐条值校验** —— 标记还在但值被改回上游默认时(例如手工合并冲突选错边)。
//!
//! 本 crate 是 binary 无 lib target,这里只读文件、不 `use` 主 crate,所以能当
//! 集成测试跑。

use std::fs;
use std::path::PathBuf;

/// 补丁标记:十处补丁的注释统一以此开头,兼作计数锚点。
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

/// 每处补丁:文件、说明、必须出现的特征串。
/// 特征串取「补丁改出来的那个值」或决定行为的语句顺序,不取无关周边代码。
const PATCHES: &[(&str, &str, &[&str])] = &[
    (
        "component/src/tooltip.rs",
        "① ManagedTooltipExt 由 pub(crate) 放开为 pub,\
         否则外部应用没有给裸 div 挂自绘 tooltip 的入口",
        &["pub trait ManagedTooltipExt"],
    ),
    (
        "component/src/input/input.rs",
        "② set_editor_paddings 加 appearance 守卫,\
         否则 appearance(false) 的生输入框被塞进上下各 8px 隐藏 padding",
        &["&& self.appearance"],
    ),
    (
        "base/src/tooltip.rs",
        "③ tooltip 离开即隐藏:request_hide 立即清掉内容,宽限期只留给「下一枚免等待」",
        &[
            "        self.content = None;\n        self.previous_bounds = None;\n        \
          self.is_switching = false;\n        self.had_recent_tooltip = true;",
        ],
    ),
    (
        "base/src/scrollbar.rs",
        "④ 滑块可配置长度缩放比例,绘制、命中与拖动共用缩放后的几何",
        &["length_scale: Option<f32>,"],
    ),
    (
        "component/src/message_scroller.rs",
        "⑤ 消息区可单独绘制绑定内部列表的滚动条,无需修改全局主题",
        &["pub fn with_scrollbar_renderer<E: IntoElement>("],
    ),
    (
        "base/src/scrollbar.rs",
        "⑥ 滚动条可单独覆盖动效,设置窗口保留闲置等待但即时显隐",
        &["self.motion.unwrap_or(base_theme.scrollbar.motion())"],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "⑦ 菜单快捷键沿用菜单文字的字号与状态配色,避免使用占位符的浅色",
        &["this.text_xs()\n                .text_color(if disabled {"],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "⑧ 菜单导航与确认跳过不可交互项,输入框边界的左右移动接回子菜单导航",
        &[
            ".or_else(|| self.clickable_menu_items().next())",
            ".filter(|item| item.is_clickable())",
            ".on_action(cx.listener(|menu, _: &MoveLeft, window, cx| {\n                \
             menu.select_left(&SelectLeft, window, cx);",
            ".on_action(cx.listener(|menu, _: &MoveRight, window, cx| {\n                \
             menu.select_right(&SelectRight, window, cx);",
        ],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "⑨ 子菜单按自身宽度选择可用一侧,偏移参与窗口两轴边界校准",
        &[
            "let submenu_width = if submenu.bounds.size.width > Pixels::ZERO {",
            "submenu_width > right_space && left_space > right_space",
            ".offset(Point::new(left, top))",
        ],
    ),
    (
        "component/src/menu/popup_menu.rs",
        "⑩ 菜单实例可关闭模糊阴影,保留无模糊轮廓以稳定布局及菜单锚点",
        &[
            "pub fn shadow(mut self, shadow: bool) -> Self {",
            "self.shadow = shadow;",
            "shadow: true,",
            ".when(!self.shadow, |this| {",
            ".filter(|shadow| shadow.blur_radius == px(0.))",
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
                 刷新 vendor 快照后要重打这处补丁(见 CLAUDE.md 依赖铁律)"
            );
        }
        assert!(
            source.contains(MARKER),
            "{VENDOR}/{file} 里的 `{MARKER}` 标记没了,补丁注释被覆盖"
        );
    }
}

/// 补丁总数锁死为 10:多一处少一处都要同步 CLAUDE.md 的「依赖铁律」,
/// 那份清单是换机重打补丁时唯一的依据。数的是标记出现次数(一个文件可以住两处补丁)。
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
         同步更新本测试的 PATCHES 与 CLAUDE.md 的依赖铁律"
    );
}
