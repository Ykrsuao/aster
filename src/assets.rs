use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "assets"]
pub(crate) struct Embedded;

/// 资源加载:先查本 crate 打包的 `assets/`,未命中回退组件库内置资源
/// (`gpui-kit-assets`,2026-09-21 随上游改名前叫 `gpui-component-assets`)。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(f) = Embedded::get(path) {
            return Ok(Some(f.data));
        }
        gpui_kit_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut items: Vec<SharedString> = Embedded::iter()
            .filter(|p| p.starts_with(path))
            .map(|p| SharedString::from(p.to_string()))
            .collect();
        items.extend(gpui_kit_assets::Assets.list(path)?);
        Ok(items)
    }
}

/// 顶栏 Logo 位图:图层1 左上角唯一一枚(见 `title_bar::logo_img`)。
pub const LOGO: &str = "titlebar-logo.png";

/// 内嵌的思源黑体可变字体:`main.rs` 启动时注册,缺文件启动即 panic。
pub const FONT_NOTO_SANS_SC: &str = "fonts/NotoSansSC-VF.ttf";

/// 字体族名,填进 gpui-component 的全局主题(`main.rs`)。
///
/// **必须等于 [`FONT_NOTO_SANS_SC`] 那个文件内部声明的 family**:写错的话字体注册成功、
/// 而文本渲染静默回退到系统字体——正是内嵌字体要消灭的「Segoe UI + 雅黑混排」。这对关系
/// 由 [`tests::the_font_family_is_the_one_inside_the_embedded_file`] 直接查字体文件守住,
/// 换字体时不改这里就会红。
pub const FONT_FAMILY: &str = "Noto Sans SC";

/// 图标路径目录:一枚图标一个常量,渲染侧只引名字、不写字符串。
///
/// 路径原先是散在六个文件里的内联字面量,两个后果:
/// - **拼错就是运行时空白**。`Icon::empty().path("icons/serach.svg")` 编译照过、
///   测试照绿,屏上那个位置一片空白,只能靠肉眼发现。引名字之后拼错的是标识符,
///   编译不过;而路径本身只写一遍,还有 [`tests`](super::tests) 查它真在包里。
/// - **「打包了但没人画」编译器看不见**。本模块的清单只能查文件在不在,查不出
///   有没有人画。改成常量后没人引用 = `dead_code`,与 `theme.rs` 里「令牌没人
///   引用就该删,靠编译器提醒」是同一条纪律、同一个提醒人。
///
/// 名字一律是文件名的 SCREAMING_SNAKE(由 [`tests::each_constant_names_the_file_it_points_at`]
/// 守),所以看到 `icons::FOLDER_OPEN` 就知道找哪个 svg。
pub mod icons {
    /// 声明一族图标路径:`NAME = "stem";` 展开成
    /// `pub const NAME: &str = "icons/stem.svg";`,并同时(仅测试)登记进 [`ALL`]。
    ///
    /// 用宏而不是手写两份,是因为这两份必须同时存在、又**不能互相引用**:
    /// 常量给渲染侧引名字,`ALL` 给完整性校验查文件。手写就是同一批路径两处编码——
    /// 正是本次要消掉的那类东西。`concat!` 补 `icons/` 前缀与 `.svg` 后缀,
    /// 目录写错、后缀漏写这两类笔误一并没有了机会。
    macro_rules! declare_icons {
        ($($name:ident = $stem:literal;)*) => {
            $(pub const $name: &str = concat!("icons/", $stem, ".svg");)*

            /// 已声明的全部图标路径。
            ///
            /// **刻意用 `concat!` 重算一遍字面量,不引用上面的常量**——引用了的话每个
            /// 常量都算「有人用」,`dead_code` 就永远不响,本模块存在的第二个理由当场作废。
            #[cfg(test)]
            pub(crate) const ALL: &[&str] = &[$(concat!("icons/", $stem, ".svg")),*];

            /// 常量名与文件名的对照,守「名字与它指的那枚是同一个」。
            #[cfg(test)]
            const DECLARED: &[(&str, &str)] = &[$((stringify!($name), $stem)),*];
        };
    }

    declare_icons! {
        // ── 左柱导航(sidebar.rs) ──
        MESSAGE_SQUARE = "message-square";
        LAYOUT_DASHBOARD = "layout-dashboard";
        LIBRARY = "library";

        // ── 底栏(status_bar.rs);左右面板图标随各自开合翻转 ──
        PANEL_LEFT = "panel-left";
        PANEL_LEFT_FILLED = "panel-left-filled";
        ORIGAMI = "origami";
        SEARCH = "search";
        SQUARE_TERMINAL = "square-terminal";
        BUG = "bug";
        GIT_BRANCH = "git-branch";
        LIST_TREE = "list-tree";
        FOLDER_TREE = "folder-tree";
        PANEL_RIGHT = "panel-right";
        PANEL_RIGHT_FILLED = "panel-right-filled";

        // ── 顶栏窗控钮(title_bar.rs;11px 网格自绘钉像素,见 CLAUDE.md 视觉准则) ──
        WINDOW_MINIMIZE = "window-minimize";
        WINDOW_MAXIMIZE = "window-maximize";
        WINDOW_RESTORE = "window-restore";
        WINDOW_CLOSE = "window-close";

        // ── 右面板:全屏按钮按状态换枚(maximize 进 / minimize 还原) ──
        MAXIMIZE = "maximize";
        MINIMIZE = "minimize";

        // ── 右面板快捷入口(right_panel.rs) ──
        // 「文件」那行用的是共用的 `FOLDER`(见「多处共用」一节),没有专属图枚。
        GLOBE = "globe";

        // ── 输入卡(ai_input.rs) ──
        ARROW_UP = "arrow-up";
        PAPERCLIP = "paperclip";

        // ── 会话面板模式切换器(sidebar_panel.rs) ──
        LIST_TODO = "list-todo";
        CODE_XML = "code-xml";

        // ── 会话面板入口行的分层/换枚动效(规格见 row_icon.rs) ──
        SQUARE_PEN_BOX = "square-pen-box";
        SQUARE_PEN_NIB = "square-pen-nib";
        CLOCK_DIAL = "clock-dial";
        CLOCK_HANDS = "clock-hands";
        SHAPES = "shapes";
        SHAPES_TRI = "shapes-tri";

        // ── 多处共用 ──
        // 下拉箭头:输入卡的模型选择器
        CHEVRON_DOWN = "chevron-down";
        // folder 两枚:项目托盘悬停换脸 + 面板「项目」行的换枚动效
        FOLDER = "folder";
        FOLDER_OPEN = "folder-open";
        // 清除:项目托盘已选文件夹时图标变 ×
        X = "x";
    }

    #[cfg(test)]
    mod tests {
        use super::DECLARED;

        /// 常量名必须是它指向的文件名的 SCREAMING_SNAKE。
        ///
        /// 不守这条的话 `PANEL_LEFT = "panel-right";` 这种错位完全合法:编译过、
        /// 文件也在,只是屏上画错一枚——而读代码的人会照名字理解,永远看不出来。
        #[test]
        fn each_constant_names_the_file_it_points_at() {
            for (name, stem) in DECLARED {
                assert_eq!(
                    name.to_lowercase().replace('_', "-"),
                    *stem,
                    "常量 {name} 指向 {stem}:名字与文件名不是同一枚,读代码时会认错图标"
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{icons, Embedded, FONT_FAMILY, FONT_NOTO_SANS_SC, LOGO};

    /// **字体族名必须与内嵌字体文件里的 family 一致。**
    ///
    /// 写错的话字体照样注册成功,而渲染静默回退到系统字体——屏上还是能看,只是换回了
    /// 内嵌字体要消灭的那套混排,没有任何测试与警告会响。所以直接读文件里的 name 表:
    /// Windows 平台的字体名按约定存 UTF-16BE,这里就按 UTF-16BE 去找。
    #[test]
    fn the_font_family_is_the_one_inside_the_embedded_file() {
        let font = Embedded::get(FONT_NOTO_SANS_SC).expect("内嵌字体读不到");
        let needle: Vec<u8> = FONT_FAMILY
            .encode_utf16()
            .flat_map(|unit| unit.to_be_bytes())
            .collect();
        assert!(
            font.data
                .windows(needle.len())
                .any(|window| window == needle),
            "字体族名 `{FONT_FAMILY}` 在 {FONT_NOTO_SANS_SC} 的 name 表里找不到:\
             换字体或改名时忘了同步这个常量,文本会静默回退到系统字体"
        );
    }

    /// 打包了但当前没人渲染的图标。
    ///
    /// 它们**刻意不进 [`icons`]**:进了就是常驻的 `dead_code` 警告,而本仓库的
    /// 验收线是「`cargo check` 通过、警告全看」——永久警告等于把这条纪律作废,
    /// 之后真正该看的那条也会被一起忽略。停在这份清单里,反向校验照过,
    /// 「打包了却没人画」这件事也仍然写在明面上,而不是只活在某处注释里。
    ///
    /// **要用其中一枚:把它从这里搬进 `declare_icons!`,渲染侧引名字。** 反过来,
    /// 某枚图标以后不再渲染了,`dead_code` 会先响一声,那时再搬回来。
    const RESERVED: &[&str] = &["icons/archive.svg", "icons/user-round.svg"];

    /// 代码里没人读、但必须随包发布的文件:内嵌字体的 SIL OFL 许可要求随二进制分发。
    const SHIPPED_ONLY: &[&str] = &["fonts/OFL.txt"];

    /// `assets/` 里应当有的全部文件 = 代码引用的 + 备而未渲的 + 只随包发的。
    ///
    /// 图标那一段来自 [`icons::ALL`](宏展开出来的),不再是手抄的第二份清单——
    /// 以前这里 34 行路径与六个渲染点各写一遍,两边漂了没人知道。
    fn registered() -> Vec<&'static str> {
        let mut all = vec![LOGO, FONT_NOTO_SANS_SC];
        all.extend_from_slice(icons::ALL);
        all.extend_from_slice(RESERVED);
        all.extend_from_slice(SHIPPED_ONLY);
        all
    }

    /// 正向:登记过的每个路径都真的打包进去了。
    ///
    /// 常量把「路径写错」从六个渲染点收成一处,这条测试再把那一处也守住——
    /// 常量的**值**打错依旧是运行时空白,编译器管不着,只有查文件在不在能拦。
    #[test]
    fn all_required_icons_present() {
        for p in registered() {
            assert!(Embedded::get(p).is_some(), "missing asset: {p}");
        }
    }

    /// 反向:打包进去的每个文件都必须登记。
    ///
    /// 只查正向时,往 `assets/` 丢个文件而忘了登记是**静默**的——「清单与目录
    /// 一一对应」这条性质其实没人守。反向这条一加,漏登记立刻红。
    #[test]
    fn no_embedded_asset_is_missing_from_the_list() {
        let registered = registered();
        for path in Embedded::iter() {
            assert!(
                registered.contains(&path.as_ref()),
                "assets/ 里有 {path} 但没人登记:要么在 icons 里声明并渲染,\
                 要么进 RESERVED / SHIPPED_ONLY 并写明理由"
            );
        }
    }

    /// 登记表不该有重复项——重复不会让上面两条红,只是白查一遍,
    /// 且会让「条数 == 目录文件数」这个人工核对失准。
    #[test]
    fn the_list_has_no_duplicates() {
        let mut sorted = registered();
        sorted.sort_unstable();
        let mut deduped = sorted.clone();
        deduped.dedup();
        assert_eq!(sorted, deduped, "资源登记表有重复项");
    }
}
