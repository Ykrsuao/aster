use std::borrow::Cow;
use std::sync::LazyLock;

use anyhow::Result;
use gpui::{AssetSource, SharedString};
use rust_embed::RustEmbed;

use crate::icon_asset;
use crate::icon_hint::{with_stroke_width, HintSpec};

#[derive(RustEmbed)]
#[folder = "assets"]
pub(crate) struct Embedded;

/// 资源加载:先查本 crate 打包的 assets/,未命中回退组件库内置资源。
///
/// 图标的尺寸、描边、吸附与派生规则在 icon_asset,与 svgsim 共用;本模块只负责
/// Embedded 读取和 GPUI 的资源回退。GPUI 按路径与尺寸缓存栅格,每枚只准备一次。
/// 按路径装载的图标从 icons::box_px 取绘制尺寸;新建对话与附件共用下方的 12px 内联变体。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((asset, side)) = path.split_once('#') {
            if matches!(asset, HEADER_LOGO | HEADER_LOGO_DARK) {
                let side = side.parse()?;
                return Ok(Embedded::get(asset).and_then(|file| {
                    ico_png_frame(&file.data, side).map(|frame| Cow::Owned(frame.to_vec()))
                }));
            }
        }
        if icons::is_icon(path) {
            if let Some(icon) = icon_asset::load(path, &|source| {
                Ok(Embedded::get(source).map(|file| file.data))
            })? {
                return Ok(Some(Cow::Owned(icon.svg.into_bytes())));
            }
        } else if let Some(file) = Embedded::get(path) {
            return Ok(Some(file.data));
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

#[cfg(test)]
#[path = "../examples/svgsim/input.rs"]
mod svgsim_input;

/// 左栏顶部的单色透明标志，浅色取墨黑、深色取浅墨，按物理像素边长选取 ICO 中的 PNG 帧。
pub const HEADER_LOGO: &str = "logo-mono.ico";
pub const HEADER_LOGO_DARK: &str = "logo-mono-dark.ico";

fn ico_png_frame(ico: &[u8], side: u32) -> Option<&[u8]> {
    if ico.get(..4)? != [0, 0, 1, 0] {
        return None;
    }
    let count = u16::from_le_bytes(ico.get(4..6)?.try_into().ok()?) as usize;
    let entry = ico
        .get(6..6 + 16 * count)?
        .as_chunks::<16>()
        .0
        .iter()
        .filter(|entry| entry[0] == entry[1])
        .min_by_key(|entry| {
            let width = if entry[0] == 0 {
                256
            } else {
                u32::from(entry[0])
            };
            side.abs_diff(width)
        })?;
    let length = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
    let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
    ico.get(offset..offset.checked_add(length)?)
}

/// 固定头像字母与圆底共用画布，避免字体留白、基线和小字号彩边造成偏斜。
pub const AVATAR_A: &str = "avatar-a.svg";

// 偶数盒中轴分摊到相邻像素，补足共用加号的覆盖率以保持深色线条。
pub const NEW_CHAT_PLUS_SPEC: HintSpec = HintSpec {
    box_px: 12.,
    stroke_px: 1.5,
};

pub static NEW_CHAT_PLUS_SVG: LazyLock<String> = LazyLock::new(|| {
    let source = Assets
        .load(icons::PLUS_ATTACHMENT)
        .expect("附件加号应能加载")
        .expect("附件加号应已打包");
    with_stroke_width(
        std::str::from_utf8(&source).expect("附件加号应为 UTF-8"),
        NEW_CHAT_PLUS_SPEC,
    )
    .expect("附件加号应能校正描边")
});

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
///
/// **每枚图标画多大,也在这张表上**:`NAME = "stem" @ 11.;` 声明盒子边长(像素),不写
/// 就是 `chrome::ICON_SIZE`。登记表在 `icon_asset::catalog`,准备与渲染的 `.size()` 共用——
/// 吸附是按盒子尺寸算的,渲染尺寸与它对不上就等于没吸附,所以两边不能各写一份。
pub mod icons {
    pub use crate::icon_asset::is_icon;

    /// 只在应用生成路径常量,验收工具共用登记规则而不引入无人渲染的常量。
    /// 清单重复展开字面量,不引用常量本身,保留 dead_code 对渲染调用的检查。
    macro_rules! declare_icons {
        ($($name:ident = $stem:literal $(@ $size:literal $(, $stroke:literal)?)? $(=> $recipe:ident)?;)*) => {
            $(pub const $name: &str = concat!("icons/", $stem, ".svg");)*

            #[cfg(test)]
            pub(crate) const ALL: &[&str] = &[$(concat!("icons/", $stem, ".svg")),*];

            #[cfg(test)]
            const DECLARED: &[(&str, &str)] = &[$((stringify!($name), $stem)),*];
        };
    }
    crate::icon_asset::catalog!(declare_icons);

    /// 渲染与资源准备从同一张登记表取尺寸;备用图标沿用默认盒子。
    pub fn box_px(path: &str) -> f32 {
        crate::icon_asset::spec(path).box_px
    }

    #[cfg(test)]
    mod tests {
        use super::{box_px, ALL, DECLARED};
        use crate::icon_asset::ICON_SIZE;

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

        /// 盒子边长必须是正整数像素:吸附把线画到像素中心,盒子本身若是 12.5,
        /// 整枚就先坐在半像素上;没登记的默认到 `ICON_SIZE`。
        #[test]
        fn every_box_is_a_whole_number_of_pixels() {
            for path in ALL {
                let size = box_px(path);
                assert!(
                    size > 0. && size.fract() == 0.,
                    "{path} 的盒子 {size} 不是整像素"
                );
            }
            assert_eq!(box_px("icons/not-declared.svg"), ICON_SIZE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ico_png_frame, icons, Embedded, AVATAR_A, HEADER_LOGO, HEADER_LOGO_DARK,
        NEW_CHAT_PLUS_SPEC, NEW_CHAT_PLUS_SVG,
    };

    #[test]
    fn the_shared_small_plus_keeps_dark_stems_and_original_geometry() {
        use gpui::AssetSource as _;

        let original = super::Assets.load(icons::PLUS_ATTACHMENT).unwrap().unwrap();
        let restored = crate::icon_hint::with_stroke_width(
            &NEW_CHAT_PLUS_SVG,
            crate::icon_asset::spec(icons::PLUS_ATTACHMENT),
        )
        .unwrap();
        assert_eq!(restored.as_bytes(), original.as_ref());

        let side = NEW_CHAT_PLUS_SPEC.box_px as u32;
        let coverage = raster_coverage(NEW_CHAT_PLUS_SVG.as_bytes(), side);
        // 与 GPUI 一样做 2× 栅格及降采样,避免只测名义色而漏掉发灰的细线。
        for (x, y) in [(5, 3), (6, 3), (3, 5), (3, 6)] {
            let ink = coverage[(y * side + x) as usize];
            assert!(ink >= 0.7, "共用 12px 加号主线覆盖率过低: {ink}");
        }

        // 18px 偶数盒加号同样需补足描边，避免双列平摊成半透明灰线。
        let big_side = icons::box_px(icons::PLUS_ATTACHMENT) as u32;
        let big = raster_coverage(&original, big_side);
        for (x, y) in [(8, 5), (9, 5), (5, 8), (5, 9)] {
            let ink = big[(y * big_side + x) as usize];
            assert!(ink >= 0.7, "18px 偶数盒加号主线覆盖率过低: {ink}");
        }

        // 奇数盒加号（13px / 15px）单列落满，选中勾主线具备满实像素。
        for path in [icons::PLUS, icons::PLUS_SMALL] {
            let data = super::Assets.load(path).unwrap().unwrap();
            let s = icons::box_px(path) as u32;
            let cov = raster_coverage(&data, s);
            let center = s / 2;
            assert!(
                cov[(center * s + center) as usize] >= 0.95,
                "{path} 奇数盒中心应为实心像素"
            );
        }
        let check_data = super::Assets.load(icons::CHECK).unwrap().unwrap();
        let check_cov = raster_coverage(&check_data, icons::box_px(icons::CHECK) as u32);
        let max_check = check_cov.iter().copied().fold(0_f32, f32::max);
        assert!(
            max_check >= 0.9,
            "选中勾主斜线应包含满实像素，实测最大覆盖率 {max_check}"
        );
    }

    #[test]
    fn the_header_logo_loads_native_transparent_monochrome_frames() {
        use gpui::AssetSource as _;

        for (asset, light_ink) in [(HEADER_LOGO, false), (HEADER_LOGO_DARK, true)] {
            for (side, expected) in [(21, 21), (26, 26), (32, 32), (34, 32), (37, 37), (42, 42)] {
                let data = super::Assets
                    .load(&format!("{asset}#{side}"))
                    .unwrap()
                    .expect("缺少顶带单色标志的图标帧");
                let frame = resvg::tiny_skia::Pixmap::decode_png(&data).expect("图标帧应为 PNG");
                assert_eq!((frame.width(), frame.height()), (expected, expected));
                assert!(frame.pixel(0, 0).unwrap().alpha() <= 1);
                assert!(frame.pixels().iter().any(|pixel| pixel.alpha() >= 240));
                for pixel in frame.pixels().iter().filter(|pixel| pixel.alpha() >= 240) {
                    if light_ink {
                        assert!(
                            pixel.red() >= 200 && pixel.green() >= 200 && pixel.blue() >= 200,
                            "深色顶带标志应为高对比浅墨，实测 ({}, {}, {})",
                            pixel.red(),
                            pixel.green(),
                            pixel.blue(),
                        );
                    } else {
                        assert!(
                            pixel.red() <= 48 && pixel.green() <= 48 && pixel.blue() <= 48,
                            "浅色顶带标志应为单色墨黑，实测 ({}, {}, {})",
                            pixel.red(),
                            pixel.green(),
                            pixel.blue(),
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_system_icon_keeps_transparent_background_across_native_frames() {
        let ico = include_bytes!("../resources/windows/aster.ico");
        for side in [
            16, 20, 24, 30, 32, 36, 40, 42, 48, 54, 60, 64, 72, 84, 96, 128, 256,
        ] {
            let png = ico_png_frame(ico, side).expect("缺少系统图标帧");
            let frame = resvg::tiny_skia::Pixmap::decode_png(png).expect("图标帧应为 PNG");
            assert_eq!((frame.width(), frame.height()), (side, side));
            let center = side / 2;
            let last = side - 1;
            for (x, y) in [
                (0, 0),
                (last, 0),
                (0, last),
                (last, last),
                (0, center),
                (last, center),
                (center, 0),
                (center, last),
            ] {
                assert_eq!(
                    frame.pixel(x, y).unwrap().alpha(),
                    0,
                    "{side}px 图标的边缘 ({x}, {y}) 须保持透明"
                );
            }
            let visible = frame
                .pixels()
                .iter()
                .filter(|pixel| pixel.alpha() >= 128)
                .count();
            let total = (side * side) as usize;
            assert!(
                visible * 10 >= total,
                "{side}px 图标主体像素过少（{visible}/{total}）"
            );
        }
    }

    /// 对全部真实资源走 CLI 的文件读取入口,与应用最终交给 GPUI 的字节比较。
    /// 两侧共用 `icon_asset::load`,所以这里抓的是读取者分叉:CLI 读错目录、搜索拆层
    /// 读不到完整原图、尺寸取错;某枚图标登记了错的处理规则,两侧会一起错,那由
    /// 各图标自己的栅格测试守。
    #[test]
    fn svgsim_prepares_the_same_icons_as_the_application() {
        use gpui::AssetSource as _;

        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for path in Embedded::iter().filter(|path| icons::is_icon(path)) {
            let prepared = super::svgsim_input::load(&root.join(path.as_ref()), false).unwrap();
            let loaded = super::Assets.load(&path).unwrap().unwrap();
            assert_eq!(
                prepared.svg.as_bytes(),
                loaded.as_ref(),
                "{path} 的验收产物与应用不同"
            );
            assert_eq!(
                prepared.spec.box_px,
                icons::box_px(&path),
                "{path} 的验收尺寸与绘制尺寸不同"
            );
        }
    }

    #[test]
    fn images_and_component_assets_keep_their_original_loading_behavior() {
        use gpui::AssetSource as _;

        for path in [AVATAR_A, HEADER_LOGO, HEADER_LOGO_DARK] {
            assert_eq!(
                super::Assets.load(path).unwrap().unwrap(),
                Embedded::get(path).unwrap().data
            );
        }
        let path = gpui_kit_assets::Assets
            .list("icons/")
            .unwrap()
            .into_iter()
            .find(|path| Embedded::get(path.as_ref()).is_none())
            .expect("组件库应有本地未覆盖的图标");
        let expected = gpui_kit_assets::Assets.load(&path).unwrap().unwrap();
        assert_eq!(super::Assets.load(&path).unwrap().unwrap(), expected);
        let missing = "icons/aster-missing-test.svg";
        assert_eq!(
            super::Assets.load(missing).unwrap_err().to_string(),
            gpui_kit_assets::Assets
                .load(missing)
                .unwrap_err()
                .to_string(),
        );
    }

    /// 打包了但当前没人渲染的图标。
    ///
    /// 它们**刻意不进 [`icons`]**:进了就是常驻的 `dead_code` 警告,而本仓库的
    /// 验收线是「`cargo check` 通过、警告全看」——永久警告等于把这条纪律作废,
    /// 之后真正该看的那条也会被一起忽略。停在这份清单里,反向校验照过,
    /// 「打包了却没人画」这件事也仍然写在明面上,而不是只活在某处注释里。
    ///
    /// **要用其中一枚:把它从这里搬进 `icon_asset::catalog`,渲染侧引名字。** 反过来,
    /// 某枚图标以后不再渲染了,`dead_code` 会先响一声,那时再搬回来。
    ///
    /// 归档原图与盒盖拆层保留备查,恢复使用时按当前渲染需求重新登记。
    /// bug / list-tree / folder-tree 留给底栏调试与树形视图，按使用处需要再登记。
    /// origami 是 2026-10-06 按用户要求移除的底栏 Agent 图标。
    /// folders、square-browser 与 file-diff 是同日右面板改为截图自绘图标后停用的资源。
    /// 完整视图按钮试过的箭头、方框、画面和双直角图标保留备查。
    const RESERVED: &[&str] = &[
        // 主题由设置预览卡选择，月亮图标留作备用。
        "icons/moon.svg",
        // 主页改名为 Agent 并改用 sparkle,旧房屋图标保留备查。
        "icons/house.svg",
        "icons/home.svg",
        // 早期主页与 Chat 用过的单气泡保留备查。
        "icons/message-square.svg",
        "icons/message-circle.svg",
        // 模式切换器 Chat 项用过的双气泡保留备查。
        "icons/messages-square.svg",
        // 模式切换器移至主白纸顶部改为纯文字轻标签，原图标保留备查。
        "icons/list-todo.svg",
        "icons/code-xml.svg",
        // 旧新聊天图标的 square-pen 拆层保留备查。
        "icons/square-pen-box.svg",
        "icons/square-pen-nib.svg",
        // 托盘不显示右侧信息图标，原图留作备用。
        "icons/info-tray.svg",
        // 三横线与上下箭头排序图标保留备查。
        "icons/list-sort-descending.svg",
        "icons/arrow-down-up.svg",
        "icons/file-diff.svg",
        "icons/folders.svg",
        "icons/square-browser.svg",
        "icons/origami.svg",
        "icons/bot.svg",
        "icons/download.svg",
        "icons/archive.svg",
        "icons/archive-box.svg",
        "icons/archive-lid.svg",
        "icons/bug.svg",
        "icons/list-tree.svg",
        "icons/folder-tree.svg",
        "icons/maximize-2.svg",
        "icons/minimize-2.svg",
        "icons/square.svg",
        "icons/copy.svg",
        "icons/fullscreen.svg",
        "icons/picture-in-picture-2.svg",
        "icons/corners-expand.svg",
        "icons/corners-collapse.svg",
        // 留给右面板重新设计:底栏开关、完整视图按钮、文件 / 变更 / 终端快捷入口。
        // 文件与变更两枚照用户截图自绘;文件按 15px 绘制盒登记(`@ 15.`),其余用默认
        // 尺寸,重新登记时为这两枚补回直边截面测试(1px 线须落在一列实像素上)。
        "icons/panel-right.svg",
        "icons/panel-right-filled.svg",
        "icons/maximize.svg",
        "icons/minimize.svg",
        "icons/reference-files.svg",
        "icons/reference-changes.svg",
        // 输入卡附件入口换成加号前用的回形针:13px 下四条平行斜线糊成一团实墨。
        "icons/paperclip.svg",
        // 左柱底部那枚 bolt(像设置的螺母):没接动作,用户要求移除。
        "icons/bolt.svg",
    ];

    /// `assets/` 里应当有的全部文件 = 代码引用的 + 备而未渲的。
    ///
    /// 图标那一段来自 [`icons::ALL`](宏展开出来的),不再是手抄的第二份清单——
    /// 以前这里 34 行路径与六个渲染点各写一遍,两边漂了没人知道。
    fn registered() -> Vec<&'static str> {
        let mut all = vec![AVATAR_A, HEADER_LOGO, HEADER_LOGO_DARK];
        all.extend_from_slice(icons::ALL);
        all.extend_from_slice(RESERVED);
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
                 要么进 RESERVED 并写明理由"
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

    /// 拆层只能改变元素归属,不能改 Lucide 的轮廓、坐标与根样式;原版留作独立依据。
    #[test]
    fn archive_layers_reassemble_the_original_lucide_geometry() {
        let parts = |path| {
            let file = Embedded::get(path).expect("archive 资源必须存在");
            let svg = std::str::from_utf8(&file.data).expect("svg 不是 UTF-8");
            let root = svg.find("<svg ").expect("缺少 svg 根元素");
            let body = root + svg[root..].find('>').expect("根元素未闭合") + 1;
            let end = svg.rfind("</svg>").expect("缺少 svg 结束标签");
            let shapes: Vec<String> = svg[body..end]
                .split_inclusive('>')
                .map(str::trim)
                .filter(|shape| !shape.is_empty())
                .map(str::to_owned)
                .collect();
            (svg[root..body].to_owned(), shapes)
        };
        let (root, mut original) = parts("icons/archive.svg");
        let mut assembled = Vec::new();
        for path in ["icons/archive-box.svg", "icons/archive-lid.svg"] {
            let (layer_root, shapes) = parts(path);
            assert_eq!(layer_root, root, "{path} 改变了根样式");
            assembled.extend(shapes);
        }
        original.sort_unstable();
        assembled.sort_unstable();
        assert_eq!(assembled, original, "拆层改变了 Lucide archive 的几何");
    }

    /// 原始分层保留 Lucide 几何;实际资源入口先共同吸附,静置时两层与完整搜索图一致。
    /// 两份分层各自吸附时,柄的内端不会跟圆缩进来,第二轮对比必须能抓住这种断接。
    #[test]
    fn search_layers_reassemble_the_original_before_and_after_hinting() {
        use gpui::AssetSource as _;

        let parts = |svg: &[u8]| {
            let svg = std::str::from_utf8(svg).expect("svg 不是 UTF-8");
            let root = svg.find("<svg").expect("缺少 svg 根元素");
            let body = root + svg[root..].find('>').expect("根元素未闭合") + 1;
            let end = svg.rfind("</svg>").expect("缺少 svg 结束标签");
            let shapes: Vec<String> = svg[body..end]
                .split_inclusive('>')
                .map(str::trim)
                .filter(|shape| !shape.is_empty())
                .map(str::to_owned)
                .collect();
            (
                svg[root..body]
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" "),
                shapes,
            )
        };
        for loaded in [false, true] {
            let read = |path| {
                if loaded {
                    super::Assets.load(path).unwrap().unwrap()
                } else {
                    Embedded::get(path).unwrap().data
                }
            };
            let (root, mut original) = parts(&read(icons::SEARCH));
            let mut assembled = Vec::new();
            for path in [icons::SEARCH_HANDLE, icons::SEARCH_LENS] {
                assert_eq!(icons::box_px(path), icons::box_px(icons::SEARCH));
                let (layer_root, shapes) = parts(&read(path));
                assert_eq!(layer_root, root, "{path} 改变了根样式");
                assert_eq!(shapes.len(), 1, "{path} 必须恰好包含一个图层");
                let tag = if path == icons::SEARCH_HANDLE {
                    "<path "
                } else {
                    "<circle "
                };
                assert!(shapes[0].starts_with(tag), "{path} 装入了错误的图层");
                assembled.extend(shapes);
            }
            original.sort_unstable();
            assembled.sort_unstable();
            assert_eq!(assembled, original, "搜索拆层改变了几何(吸附后:{loaded})");
        }
    }

    /// 两张独立纹理在柄与镜圈接点叠画,覆盖率也必须与原版一致,不能因拆层加深。
    #[test]
    fn search_layers_keep_the_original_raster_coverage() {
        use gpui::AssetSource as _;
        use resvg::{tiny_skia, usvg};

        let hi = icons::box_px(icons::SEARCH) as u32 * 2;
        let raster = |path| {
            let data = super::Assets.load(path).unwrap().unwrap();
            let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).unwrap();
            let mut raster = tiny_skia::Pixmap::new(hi, hi).unwrap();
            resvg::render(
                &tree,
                tiny_skia::Transform::from_scale(
                    hi as f32 / tree.size().width(),
                    hi as f32 / tree.size().height(),
                ),
                &mut raster.as_mut(),
            );
            raster
        };
        let original = raster(icons::SEARCH);
        let handle = raster(icons::SEARCH_HANDLE);
        let lens = raster(icons::SEARCH_LENS);
        let mut assembled = tiny_skia::Pixmap::new(hi, hi).unwrap();
        for layer in [&handle, &lens] {
            assembled.draw_pixmap(
                0,
                0,
                layer.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
        }
        assert!(original.pixels().iter().any(|pixel| pixel.alpha() > 0));
        for (index, (layered, original)) in
            assembled.pixels().iter().zip(original.pixels()).enumerate()
        {
            assert!(
                layered.alpha().abs_diff(original.alpha()) <= 1,
                "搜索拆层改变了覆盖率:2 倍栅格的 ({}, {}) 从 {} 变为 {}",
                index as u32 % hi,
                index as u32 / hi,
                original.alpha(),
                layered.alpha(),
            );
        }

        // GPUI 各自采样两张 2 倍纹理后再叠画;它与先叠画再采样只可能在双方
        // 都有抗锯齿覆盖的接点不同。量化这项采样差异,不能拿它去改 Lucide 几何。
        let coverage = |raster: &tiny_skia::Pixmap, x: u32, y: u32| {
            let mut sum = 0.;
            for dy in 0..2 {
                for dx in 0..2 {
                    sum += f32::from(raster.pixel(x * 2 + dx, y * 2 + dy).unwrap().alpha());
                }
            }
            sum / (4. * 255.)
        };
        let mut max_difference = 0_f32;
        let mut changed_pixels = 0;
        for y in 0..hi / 2 {
            for x in 0..hi / 2 {
                let handle = coverage(&handle, x, y);
                let lens = coverage(&lens, x, y);
                let layered = handle + lens * (1. - handle);
                let difference = (layered - coverage(&original, x, y)).abs();
                max_difference = max_difference.max(difference);
                if difference > 1. / 255. {
                    changed_pixels += 1;
                    assert!(
                        handle > 0. && handle < 1. && lens > 0. && lens < 1.,
                        "搜索拆层在抗锯齿接点之外改变覆盖率:({x}, {y}) 差 {difference}",
                    );
                }
            }
        }
        eprintln!(
            "搜索两层分别降采样后叠画:最大 alpha 差 {max_difference:.6},超过 1/255 的像素 {changed_pixels} 个(仅抗锯齿接点)"
        );
    }

    /// 每枚打包进来的图标都必须是统一源规格、能加载,且吸附后每一段轴向直线
    /// 都以像素中心为轴。截图自绘图标另测直边覆盖率,卡面图标保留对称中轴。
    /// 项目图标对照组件库原图核对全部几何，避免吸附破坏完整轮廓。
    ///
    /// 三件事一起守(2026-09-22,推导见 `icon_hint.rs` 头注释):
    /// - **源规格统一**:`viewBox="0 0 24 24"`、`stroke-width="2"`。此前一个月在
    ///   1.5 / 1.4 / 1.67 之间调描边、加 viewBox 内缩,全是 13px 盒里直接栅格化时代的
    ///   补偿,吸附之后统统没有意义;默认线宽由 `icon_asset::ICON_STROKE_PX` 决定,
    ///   附件加号在资源入口校正线宽,三点转成像素对齐的实心圆盘。
    /// - **吸附得了**:不认识的元素会让 `hint` 报错,运行时装载也报错,别等到屏上
    ///   看见一枚灰的才知道。
    /// - **吸附得对**:按登记表核对直线的像素中心;卡面图标为保持对称采用抗锯齿中轴,
    ///   单独核对中轴居中,并由栅格镜像测试核对墨量。
    #[test]
    fn every_icon_hints_cleanly() {
        use crate::icon_hint::axis_aligned_segments;
        use gpui::AssetSource as _;

        // 保留原版几何的项目/弹窗图标对照上游原图验证源文件与最终装载轮廓；
        // 含轴向直边的文件夹、排序与奇数盒加号走普通像素吸附，由下方直边断言统一守住。
        let project_icons = [
            ("icons/x-project.svg", "icons/x.svg"),
            ("icons/chevron-right.svg", "icons/chevron-right.svg"),
            ("icons/info.svg", "icons/info.svg"),
            ("icons/brain.svg", "icons/brain.svg"),
            ("icons/blocks.svg", "icons/blocks.svg"),
        ];
        // 默认资源包只编入部分图标，用仓库中的上游文件作为独立参照。
        let lucide_assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("vendor/gpui-component/crates/assets/assets");
        fn geometry(svg: &str) -> &str {
            svg.split_once("<svg")
                .unwrap()
                .1
                .split_once('>')
                .unwrap()
                .1
                .rsplit_once("</svg>")
                .unwrap()
                .0
                .trim()
        }

        for path in Embedded::iter().filter(|p| icons::is_icon(p)) {
            let file = Embedded::get(&path).expect("iter 给出的路径必然能 get");
            let svg = std::str::from_utf8(&file.data).expect("svg 不是 UTF-8");
            assert!(
                svg.contains(r#"viewBox="0 0 24 24""#),
                "{path}:不是统一的 24 网格"
            );
            assert!(
                svg.contains(r#"stroke-width="2""#),
                "{path}:源文件描边不是统一的 2"
            );

            let box_px = icons::box_px(&path);
            let hinted =
                String::from_utf8(super::Assets.load(&path).unwrap().unwrap().into_owned())
                    .unwrap();
            if let Some((_, original)) = project_icons.iter().find(|(icon, _)| *icon == path) {
                let original = std::fs::read_to_string(lucide_assets.join(original)).unwrap();
                assert_eq!(
                    geometry(svg),
                    geometry(&original),
                    "{path}:源文件偏离 Lucide 原图"
                );
                assert_eq!(
                    geometry(&hinted),
                    geometry(&original),
                    "{path}:装载改变了原版轮廓"
                );
                continue;
            }
            let k = box_px / 24.;
            for d in path_data(&hinted) {
                for (coordinate, length) in axis_aligned_segments(&d) {
                    if matches!(path.as_ref(), icons::ARROW_UP | icons::PLUS_ATTACHMENT) {
                        assert!((coordinate * k - box_px / 2.).abs() < 1e-3);
                        continue;
                    }
                    let p = coordinate * k - 0.5;
                    assert!(
                        (p - p.round()).abs() < 1e-3,
                        "{path}:{length} 格长的轴向直线吸附后落在 {coordinate}(像素 {}),不在像素中心",
                        coordinate * k
                    );
                }
            }
        }
    }

    /// 从实际资源入口量外圈,拒绝过细、恢复粗圈和整圈变浅三种回退。
    #[test]
    fn the_clock_ring_balances_weight_without_lightening_its_core() {
        use gpui::AssetSource as _;

        let size = icons::box_px(icons::CLOCK_DIAL) as u32;
        let rasterize = |data: &[u8]| raster_coverage(data, size);
        let source = Embedded::get(icons::CLOCK_DIAL).unwrap();
        let source = std::str::from_utf8(&source.data).unwrap();
        let reference = |stroke_px| {
            let svg = crate::icon_hint::hint(
                source,
                crate::icon_hint::HintSpec {
                    box_px: size as f32,
                    stroke_px,
                },
            )
            .unwrap();
            rasterize(svg.as_bytes())
        };
        let standard = reference(crate::icon_asset::ICON_STROKE_PX);
        let actual = rasterize(&super::Assets.load(icons::CLOCK_DIAL).unwrap().unwrap());
        let center = (size / 2) as f32;
        // 13px 图标中半径 4px 的空白带隔开外圈和短针,分别守住两者。
        let inner_radius = center - 2.;
        let in_ring = |x: u32, y: u32| (x as f32 - center).hypot(y as f32 - center) >= inner_radius;
        let outer_ink = |coverage: &[f32]| {
            coverage
                .iter()
                .enumerate()
                .filter_map(|(i, &alpha)| {
                    in_ring(i as u32 % size, i as u32 / size).then_some(alpha)
                })
                .sum::<f32>()
        };
        let ring_ink = outer_ink(&actual);
        let standard_ink = outer_ink(&standard);
        assert!(standard_ink > 1.);
        // 先前约 3/4 的墨量被指出偏细,标准圆又显粗;守住两者之间的一档。
        assert!(
            (0.82..0.9).contains(&(ring_ink / standard_ink)),
            "外圈分量应处于中间档:实际 {ring_ink:.3},标准圆 {standard_ink:.3}",
        );
        for y in 0..size {
            for x in 0..size {
                let i = (y * size + x) as usize;
                if in_ring(x, y) {
                    if standard[i] >= 0.95 {
                        assert!(
                            actual[i] >= standard[i] - 0.02,
                            "外圈核心 ({x},{y}) 变浅:实际 {},标准 {}",
                            actual[i],
                            standard[i],
                        );
                    }
                    for mirror in [y * size + size - 1 - x, (size - 1 - y) * size + x] {
                        assert!(
                            (actual[i] - actual[mirror as usize]).abs() < 0.01,
                            "外圈在 ({x},{y}) 失去对称",
                        );
                    }
                } else {
                    assert!(
                        (actual[i] - standard[i]).abs() < 0.01,
                        "外圈校正改动了内部短针 ({x},{y})",
                    );
                }
            }
        }
    }

    /// 从实际资源入口取图,复现 GPUI 的 2 倍栅格化与降采样,守住圆钮内箭头的左右对称。
    /// 只量布局盒抓不到这个问题:偶数像素盒的箭杆被吸到右半边会破坏墨量对称。
    #[test]
    fn the_send_arrow_has_equal_ink_on_both_sides() {
        use gpui::AssetSource as _;

        let data = super::Assets.load(icons::ARROW_UP).unwrap().unwrap();
        let size = icons::box_px(icons::ARROW_UP) as u32;
        let coverage = raster_coverage(&data, size);
        // 箭杆跨两列像素，避开箭头和圆头，2px 描边应将两列主线填实。
        let stem = coverage[(size * (size * 2 / 3) + size / 2) as usize];
        assert!(stem >= 0.9, "发送箭杆覆盖率过低: {stem}");
        let mut total_ink = 0.;
        let mut weighted_x = 0.;
        for y in 0..size {
            for x in 0..size {
                let ink = coverage[(y * size + x) as usize];
                let mirrored = coverage[(y * size + size - 1 - x) as usize];
                assert!(
                    (ink - mirrored).abs() < 0.02,
                    "箭头左右墨量不对称:({x},{y}) 为 {ink},镜像侧为 {mirrored}"
                );
                total_ink += ink;
                weighted_x += ink * (x as f32 + 0.5);
            }
        }
        assert!(total_ink > 1., "箭头不能通过空白图满足对称");
        assert!((weighted_x / total_ink - size as f32 / 2.).abs() < 0.02);
    }

    /// 显示器带居中竖杆，必须在真实资源入口的 2 倍栅格降采样下保持左右对称与中心对齐。
    #[test]
    fn the_monitor_icon_is_horizontally_symmetric() {
        use gpui::AssetSource as _;

        let data = super::Assets.load(icons::MONITOR).unwrap().unwrap();
        let size = icons::box_px(icons::MONITOR) as u32;
        let coverage = raster_coverage(&data, size);
        let mut total_ink = 0.;
        let mut weighted_x = 0.;
        for y in 0..size {
            // 屏框圆角在 tiny-skia 2 倍栅格下存在轻微拐角采样差，支架与底座必须严格对称。
            let tolerance = if y >= size - 3 { 0.02 } else { 0.12 };
            for x in 0..size {
                let ink = coverage[(y * size + x) as usize];
                let mirrored = coverage[(y * size + size - 1 - x) as usize];
                assert!(
                    (ink - mirrored).abs() < tolerance,
                    "显示器左右墨量不对称:({x},{y}) 为 {ink},镜像侧为 {mirrored}"
                );
                total_ink += ink;
                weighted_x += ink * (x as f32 + 0.5);
            }
        }
        assert!(total_ink > 1., "显示器不能通过空白图满足对称");
        assert!((weighted_x / total_ink - size as f32 / 2.).abs() < 0.02);
    }

    /// 下拉箭头在奇数盒中轴形成单像素实心尖端并左右镜像对称，避免偶数盒把尖端分摊成平底灰块。
    #[test]
    fn the_chevron_down_has_a_crisp_centered_tip() {
        use gpui::AssetSource as _;

        let data = super::Assets.load(icons::CHEVRON_DOWN).unwrap().unwrap();
        let size = icons::box_px(icons::CHEVRON_DOWN) as u32;
        assert_eq!(size % 2, 1, "下拉箭头应使用奇数盒以保单像素中轴尖端");
        let coverage = raster_coverage(&data, size);
        let center = size / 2;
        let tip = coverage[(7 * size + center) as usize];
        assert!(tip >= 0.95, "下拉箭头底部尖端应为单像素实心: {tip}");
        let mut total_ink = 0.;
        let mut weighted_x = 0.;
        for y in 0..size {
            for x in 0..size {
                let ink = coverage[(y * size + x) as usize];
                let mirrored = coverage[(y * size + size - 1 - x) as usize];
                assert!(
                    (ink - mirrored).abs() < 0.01,
                    "下拉箭头左右墨量不对称:({x},{y}) 为 {ink},镜像侧为 {mirrored}"
                );
                total_ink += ink;
                weighted_x += ink * (x as f32 + 0.5);
            }
        }
        assert!(total_ink > 1., "下拉箭头不能为空");
        assert!((weighted_x / total_ink - size as f32 / 2.).abs() < 0.01);
    }

    /// 导航格居中不能保证里面的圆点居中;从真实资源入口量三点墨迹的镜像与重心。
    #[test]
    fn the_rail_more_dots_are_centered_in_their_icon_box() {
        use gpui::AssetSource as _;

        let data = super::Assets.load(icons::ELLIPSIS_RAIL).unwrap().unwrap();
        let size = icons::box_px(icons::ELLIPSIS_RAIL) as u32;
        let coverage = raster_coverage(&data, size);
        let mut total_ink = 0.;
        let mut weighted_x = 0.;
        let mut weighted_y = 0.;
        for y in 0..size {
            for x in 0..size {
                let ink = coverage[(y * size + x) as usize];
                for mirror in [y * size + size - 1 - x, (size - 1 - y) * size + x] {
                    assert!(
                        (ink - coverage[mirror as usize]).abs() < 0.02,
                        "左栏更多的圆点应关于盒子中轴对称:({x},{y}) 的覆盖率为 {ink}"
                    );
                }
                total_ink += ink;
                weighted_x += ink * (x as f32 + 0.5);
                weighted_y += ink * (y as f32 + 0.5);
            }
        }
        assert!(total_ink > 1., "圆点不能通过空白图满足居中");
        for weighted in [weighted_x, weighted_y] {
            assert!((weighted / total_ink - size as f32 / 2.).abs() < 0.02);
        }
    }

    #[test]
    fn the_avatar_initial_is_symmetric_and_centered_at_display_scales() {
        use gpui::AssetSource as _;

        let data = super::Assets.load(AVATAR_A).unwrap().unwrap();
        for size in [17, 21, 26, 34] {
            let coverage = raster_coverage(&data, size);
            let mut top = size;
            let mut bottom = 0;
            let mut total_ink = 0.;
            let mut weighted_x = 0.;
            for y in 0..size {
                for x in 0..size {
                    let ink = coverage[(y * size + x) as usize];
                    let mirrored = coverage[(y * size + size - 1 - x) as usize];
                    assert!(
                        (ink - mirrored).abs() < 0.02,
                        "{size}px 头像字母左右轮廓不对称:({x}, {y}), {ink} 与 {mirrored}"
                    );
                    total_ink += ink;
                    weighted_x += ink * (x as f32 + 0.5);
                    if ink > 0.1 {
                        top = top.min(y);
                        bottom = bottom.max(y);
                    }
                }
            }
            assert!(total_ink > 1., "头像字母不能用空图满足对称");
            assert!((weighted_x / total_ink - size as f32 / 2.).abs() < 0.02);
            assert_eq!(top + bottom + 1, size, "字形上下轮廓应在画布中居中");
        }
    }

    fn raster_coverage(data: &[u8], size: u32) -> Vec<f32> {
        use resvg::{tiny_skia, usvg};
        let tree = usvg::Tree::from_data(data, &usvg::Options::default()).unwrap();
        let hi = size * 2;
        let mut raster = tiny_skia::Pixmap::new(hi, hi).unwrap();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(
                hi as f32 / tree.size().width(),
                hi as f32 / tree.size().height(),
            ),
            &mut raster.as_mut(),
        );
        let mut coverage = Vec::new();
        for y in 0..size {
            for x in 0..size {
                let mut sum = 0.;
                for dy in 0..2 {
                    for dx in 0..2 {
                        sum += f32::from(raster.pixel(x * 2 + dx, y * 2 + dy).unwrap().alpha());
                    }
                }
                coverage.push(sum / (4. * 255.));
            }
        }
        coverage
    }

    /// 取出 svg 里每个 `<path>` 的 `d`。只认本仓库图标的写法(`d="…"` 前有空白)。
    fn path_data(svg: &str) -> Vec<String> {
        svg.match_indices("<path")
            .map(|(start, _)| {
                let tag_end = svg[start..].find('>').expect("path 标签没闭合") + start;
                let tag = &svg[start..tag_end];
                let d_start = tag.find(" d=\"").expect("path 缺 d") + 4;
                let d_end = tag[d_start..].find('"').expect("d 没闭合") + d_start;
                tag[d_start..d_end].to_owned()
            })
            .collect()
    }
}
