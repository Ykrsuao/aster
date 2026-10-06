use std::borrow::Cow;

use anyhow::{Context as _, Result};
use gpui::{AssetSource, SharedString};
use rust_embed::RustEmbed;

use crate::chrome::ICON_STROKE_PX;
use crate::icon_hint::{hint, with_stroke_width, HintSpec};

#[derive(RustEmbed)]
#[folder = "assets"]
pub(crate) struct Embedded;

/// 资源加载:先查本 crate 打包的 `assets/`,未命中回退组件库内置资源
/// (`gpui-kit-assets`,2026-09-21 随上游改名前叫 `gpui-component-assets`)。
///
/// **图标在这里做像素吸附**(2026-09-22):`icons/*.svg` 在磁盘上是 Lucide 原版,
/// 交给 gpui 之前按登记表上的盒子尺寸([`icons::box_px`])与 [`ICON_STROKE_PX`]
/// 吸附一遍(`icon_hint.rs`),渲染侧仍旧 `Icon::empty().path(icons::X)`、一行不改。
/// 放在这一层是因为 gpui 只在这里问「这个路径的字节是什么」,按 (路径, 尺寸) 缓存
/// 栅格结果,每枚只吸附一次;代价是吸附尺寸只能按路径查表,同一枚图标画两种尺寸
/// 就只有一种是准的——登记表上一枚一个尺寸,渲染侧从同一张表取,两边对不上没有机会。
/// 发送箭头例外:偶数像素盒的中轴落在像素缝,只统一描边,保留几何对称。
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(f) = Embedded::get(path) {
            if icons::is_icon(path) {
                return Ok(Some(Cow::Owned(hinted(path, &f.data)?)));
            }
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

/// 一枚图标吸附后的字节。失败即错误而不是静默回退原文件:回退了屏上就是灰线,
/// 而每枚打包进来的图标都由 [`tests::every_icon_hints_cleanly`] 先跑过一遍。
fn hinted(path: &str, bytes: &[u8]) -> Result<Vec<u8>> {
    let svg = std::str::from_utf8(bytes).with_context(|| format!("{path} 不是 UTF-8"))?;
    let spec = HintSpec {
        box_px: icons::box_px(path),
        // 以搜索为视觉基准:小圆减轻墨迹,加号取 1.2px 并保留静置透明度。
        stroke_px: match path {
            icons::ELLIPSIS => 0.9,
            icons::PLUS => 1.2,
            _ => ICON_STROKE_PX,
        },
    };
    // 14px 发送箭头的中轴在像素缝上:单列吸附会把杆右移半像素,头部却仍居中。
    // 只统一 1px 描边,保留原版几何;圆钮与图标尺寸都不变。
    let result = if path == icons::ARROW_UP {
        with_stroke_width(svg, spec)
    } else {
        hint(svg, spec)
    };
    let mut result = result.map_err(|e| anyhow::anyhow!("{path} 吸附失败:{e}"))?;
    if path == icons::ARCHIVE_BOX {
        // 原版箱体从 y=8 起笔,吸附后顶部一行与闭合盖底重合。只保留该行以下的
        // 箱体,盖子仍轻抬 1px 就能分开;闭合时由盖底补齐,原始轮廓不变。
        // 裁切在吸附后追加,不改 Lucide 坐标,也不让裁切边界再吸到半像素。
        let top = ((8. * spec.box_px / 24.).floor() + 1.) * 24. / spec.box_px;
        let root = result.find("<svg ").context("归档箱体缺少 svg 根元素")?;
        let body = root + result[root..].find('>').context("归档箱体根元素未闭合")? + 1;
        let clip = format!(
            r#"<defs><clipPath id="archive-body-clip"><rect x="0" y="{top}" width="24" height="24"/></clipPath></defs><g clip-path="url(#archive-body-clip)">"#,
        );
        result.insert_str(body, &clip);
        result = result.replace("</svg>", "</g></svg>");
    }
    Ok(result.into_bytes())
}

/// 顶栏 Logo 位图:图层1 左上角唯一一枚(见 `title_bar::logo_img`)。
pub const LOGO: &str = "titlebar-logo.png";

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
/// 就是 `chrome::ICON_SIZE`。装载时的像素吸附与渲染侧的 `.size()` 都从 [`box_px`] 取——
/// 吸附是按盒子尺寸算的,渲染尺寸与它对不上就等于没吸附,所以两边不能各写一份。
pub mod icons {
    use crate::chrome::ICON_SIZE;

    /// 声明一族图标路径:`NAME = "stem";` 展开成
    /// `pub const NAME: &str = "icons/stem.svg";`,并同时(仅测试)登记进 [`ALL`];
    /// 可选的 `@ 尺寸` 登记进 [`box_px`] 的查表。
    ///
    /// 用宏而不是手写两份,是因为这两份必须同时存在、又**不能互相引用**:
    /// 常量给渲染侧引名字,`ALL` 给完整性校验查文件。手写就是同一批路径两处编码——
    /// 正是本次要消掉的那类东西。`concat!` 补 `icons/` 前缀与 `.svg` 后缀,
    /// 目录写错、后缀漏写这两类笔误一并没有了机会。
    macro_rules! declare_icons {
        ($($name:ident = $stem:literal $(@ $size:expr)?;)*) => {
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

            /// 一枚图标的盒子边长(像素):登记表上写了 `@ 尺寸` 的取那个,其余取
            /// [`ICON_SIZE`];没登记的路径(备而未渲的那几枚)也按默认。
            ///
            /// 渲染侧 `.size(px(icons::box_px(path)))`、装载时的吸附都从这里取,
            /// 是「这枚画多大」的唯一编码处。
            pub fn box_px(path: &str) -> f32 {
                match path {
                    // 一元或二元数组取首项:写了尺寸就是 [尺寸, 默认][0],没写就是 [默认][0]
                    // 与 ALL 一样不能引用路径常量,否则查表会掩盖未使用图标。
                    $(concat!("icons/", $stem, ".svg") => [$($size,)? ICON_SIZE][0],)*
                    _ => ICON_SIZE,
                }
            }
        };
    }

    /// 路径是不是要吸附的图标(`icons/` 目录下的 svg)。Logo 位图不走吸附。
    pub fn is_icon(path: &str) -> bool {
        path.starts_with("icons/") && path.ends_with(".svg")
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
        PANEL_RIGHT = "panel-right";
        PANEL_RIGHT_FILLED = "panel-right-filled";

        // ── 顶栏窗控钮(title_bar.rs;自绘,24 网格、描边 2 与 Lucide 同规格,画 11px) ──
        WINDOW_MINIMIZE = "window-minimize" @ 11.;
        WINDOW_MAXIMIZE = "window-maximize" @ 11.;
        WINDOW_RESTORE = "window-restore" @ 11.;
        WINDOW_CLOSE = "window-close" @ 11.;

        // ── 右面板:完整视图恢复原来的四角展开/收回图标 ──
        MAXIMIZE = "maximize";
        MINIMIZE = "minimize";

        // ── 右面板快捷入口(right_panel.rs) ──
        // 「文件」行专用的双文件夹;它与共用的 `FOLDER` 之间几次取舍记在 right_panel.rs。
        FOLDERS = "folders";
        // 「浏览器」行的自绘窗口(与 square-terminal 同底盘);换下的 Lucide globe 见 RESERVED。
        SQUARE_BROWSER = "square-browser";
        // 2026-09-23 前底栏右组也画它;那组删掉后只剩这一处。
        SQUARE_TERMINAL = "square-terminal";

        // ── 输入卡(ai_input.rs) ──
        // 发送圆钮里的箭头比 chrome 图标大一号
        ARROW_UP = "arrow-up" @ 14.;
        PAPERCLIP = "paperclip";

        // ── 会话面板模式切换器(sidebar_panel.rs) ──
        LIST_TODO = "list-todo";
        CODE_XML = "code-xml";

        // 17px 盒内的加号墨迹为 11px,与工作区 12px 中文的实际字形高度一致。
        PLUS = "plus" @ 17.;
        // 同组的三点与加号共用盒高,保持垂直中心一致。
        ELLIPSIS = "ellipsis" @ 17.;

        // ── 会话面板入口行的分层动效(规格见 row_icon.rs) ──
        SQUARE_PEN_BOX = "square-pen-box";
        SQUARE_PEN_NIB = "square-pen-nib";
        ARCHIVE_BOX = "archive-box";
        ARCHIVE_LID = "archive-lid";
        CLOCK_DIAL = "clock-dial";
        CLOCK_HANDS = "clock-hands";
        SHAPES = "shapes";
        SHAPES_TRI = "shapes-tri";

        // ── 多处共用 ──
        // 下拉箭头:输入卡的模型选择器,比 chrome 图标小一号
        CHEVRON_DOWN = "chevron-down" @ 12.;
        // folder 两枚:输入卡项目托盘悬停换脸
        FOLDER = "folder";
        FOLDER_OPEN = "folder-open";
        // 清除:项目托盘已选文件夹时图标变 ×
        X = "x";
    }

    #[cfg(test)]
    mod tests {
        use super::{box_px, ALL, DECLARED, ICON_SIZE};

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
    use super::{icons, Embedded, LOGO};

    /// 打包了但当前没人渲染的图标。
    ///
    /// 它们**刻意不进 [`icons`]**:进了就是常驻的 `dead_code` 警告,而本仓库的
    /// 验收线是「`cargo check` 通过、警告全看」——永久警告等于把这条纪律作废,
    /// 之后真正该看的那条也会被一起忽略。停在这份清单里,反向校验照过,
    /// 「打包了却没人画」这件事也仍然写在明面上,而不是只活在某处注释里。
    ///
    /// **要用其中一枚:把它从这里搬进 `declare_icons!`,渲染侧引名字。** 反过来,
    /// 某枚图标以后不再渲染了,`dead_code` 会先响一声,那时再搬回来。
    ///
    /// archive 保留原版作拆层依据;归档入口分别渲染 archive-box 与 archive-lid。
    /// globe 是右面板「浏览器」行 2026-09-23 前用的那枚,13px 下太密被自绘的
    /// square-browser 换下(理由记在那个 svg 的头注释里),留着备查。
    /// bug / git-branch / list-tree / folder-tree 是同日删掉的底栏右组(调试 / Git /
    /// 会话树 / 文件树,都是没接动作的占位),见 `status_bar.rs` 右端那条注释。
    /// 完整视图按钮试过的箭头、方框、画面和双直角图标保留备查,当前恢复 maximize / minimize。
    const RESERVED: &[&str] = &[
        "icons/archive.svg",
        "icons/user-round.svg",
        "icons/globe.svg",
        "icons/bug.svg",
        "icons/git-branch.svg",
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
    ];

    /// `assets/` 里应当有的全部文件 = 代码引用的 + 备而未渲的。
    ///
    /// 图标那一段来自 [`icons::ALL`](宏展开出来的),不再是手抄的第二份清单——
    /// 以前这里 34 行路径与六个渲染点各写一遍,两边漂了没人知道。
    fn registered() -> Vec<&'static str> {
        let mut all = vec![LOGO];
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
        for path in [icons::ARCHIVE_BOX, icons::ARCHIVE_LID] {
            let (layer_root, shapes) = parts(path);
            assert_eq!(layer_root, root, "{path} 改变了根样式");
            assembled.extend(shapes);
        }
        original.sort_unstable();
        assembled.sort_unstable();
        assert_eq!(assembled, original, "拆层改变了 Lucide archive 的几何");
    }

    /// 每枚打包进来的图标都必须是 Lucide 原版规格、能加载,且吸附后每一段轴向直线
    /// 都以像素中心为轴。发送箭头保留居中的几何,由下方栅格对称测试守住。
    ///
    /// 三件事一起守(2026-09-22,推导见 `icon_hint.rs` 头注释):
    /// - **源文件是原版**:`viewBox="0 0 24 24"`、`stroke-width="2"`。此前一个月在
    ///   1.5 / 1.4 / 1.67 之间调描边、加 viewBox 内缩,全是 13px 盒里直接栅格化时代的
    ///   补偿,吸附之后统统没有意义;默认线宽由 `chrome::ICON_STROKE_PX` 决定,
    ///   工作区三点与加号在资源入口分别校正线宽。
    /// - **吸附得了**:不认识的元素会让 `hint` 报错,运行时装载也报错,别等到屏上
    ///   看见一枚灰的才知道。
    /// - **吸附得对**:按登记表核对直线的像素中心;发送箭头为保持对称采用抗锯齿中轴,
    ///   单独核对中轴居中,并由栅格镜像测试核对墨量。
    #[test]
    fn every_icon_hints_cleanly() {
        use crate::icon_hint::axis_aligned_segments;

        for path in Embedded::iter().filter(|p| icons::is_icon(p)) {
            let file = Embedded::get(&path).expect("iter 给出的路径必然能 get");
            let svg = std::str::from_utf8(&file.data).expect("svg 不是 UTF-8");
            assert!(
                svg.contains(r#"viewBox="0 0 24 24""#),
                "{path}:不是 24 网格的 Lucide 原版"
            );
            assert!(
                svg.contains(r#"stroke-width="2""#),
                "{path}:描边不是 2,不是 Lucide 原版"
            );

            let box_px = icons::box_px(&path);
            let hinted = String::from_utf8(super::hinted(&path, &file.data).unwrap()).unwrap();
            let k = box_px / 24.;
            for d in path_data(&hinted) {
                for (coordinate, length) in axis_aligned_segments(&d) {
                    if path == icons::ARROW_UP {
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

    /// 从实际资源入口取图,复现 GPUI 的 2 倍栅格化与降采样,守住圆钮内箭头的左右对称。
    /// 只量布局盒抓不到这个问题:14px 盒中原先只有箭杆被吸到右半边。
    #[test]
    fn the_send_arrow_has_equal_ink_on_both_sides() {
        use gpui::AssetSource as _;
        use resvg::{tiny_skia, usvg};

        let data = super::Assets.load(icons::ARROW_UP).unwrap().unwrap();
        let tree = usvg::Tree::from_data(&data, &usvg::Options::default()).unwrap();
        let size = icons::box_px(icons::ARROW_UP) as u32;
        let hi = size * 2;
        let mut raster = tiny_skia::Pixmap::new(hi, hi).unwrap();
        let scale = hi as f32 / tree.size().width();
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut raster.as_mut(),
        );
        let coverage = |x: u32, y: u32| {
            let mut sum = 0.;
            for dy in 0..2 {
                for dx in 0..2 {
                    sum += f32::from(raster.pixel(x * 2 + dx, y * 2 + dy).unwrap().alpha());
                }
            }
            sum / (4. * 255.)
        };
        let mut total_ink = 0.;
        let mut weighted_x = 0.;
        for y in 0..size {
            for x in 0..size {
                let ink = coverage(x, y);
                let mirrored = coverage(size - 1 - x, y);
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
