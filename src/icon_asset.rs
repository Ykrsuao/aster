//! 图标资源准备:按资源路径决定尺寸、描边、吸附策略与派生图层。
//!
//! 应用的 Embedded 与 svgsim 的文件读取共用此入口。读取者只负责路径到原始字节,
//! 搜索必须先吸完整图再拆层、归档必须吸附后裁切这些顺序都留在这里。
//! 本模块不依赖 GPUI;单 binary crate 的验收工具通过 #[path] 复用同一份代码。

use anyhow::{Context as _, Result};

use crate::icon_hint::{
    hint, hint_close_cross, hint_dots, hint_ring_edges, pixel_art, with_stroke_width, HintSpec,
};

/// chrome 小图标的边长。指**图标盒**,与同为 13 的正文字号各调各的——
/// 数值相同是巧合,不要拿这个常量去设 `text_size`。
///
/// 24 网格的 Lucide 缩到 13px,每格 0.54px,没有一条直边能落到像素边界上——这就是
/// 「图标不干净」的根因(2026-09-22 查明),而不是盒子或描边的问题。解法不在这里改
/// 尺寸(12px 盒能让原版坐标对齐,但会强迫矩形取偶数格、图标变样,用户否掉),而是
/// 装载时按这个盒子做像素吸附(`icon_hint.rs`),文件里的 Lucide 原版一个坐标不动。
/// 13 是奇数,24 网格的正中正好落在第 7 列的中心,对称图形的中线天然干净。
///
/// 每枚图标实际画多大以 `assets::icons::box_px` 为准(登记表上可按枚覆盖,如窗控钮 11),
/// 这个常量只是它的默认值。
pub const ICON_SIZE: f32 = 13.;

/// 图标线宽(**物理像素**),吸附时写进 svg 的描边。
///
/// 吸附把每条直线的轴放到像素中心上,所以线宽只要不超过 1px 就整条落在同一列里,想要
/// 多轻就多轻、不会洇到隔壁列——线的分量在这里调,不再靠 svg 里的描边数字。
/// 1.0 = 一列实像素,与文字的笔画同一分量。此前取 0.85:那是原先 13px 盒里 1.5 描边落成
/// 的实际宽度(0.81px),吸附落地当天用户觉得 1px 实线比原来的灰线重了三成;同日晚些
/// 又反过来要「1px 绝对笔画」——图标比旁边 ClearType 文字轻一档更刺眼,拍板 1.0。
///
/// **落到屏上的覆盖率不等于线宽**:tiny-skia 竖向只有 4 条子扫描线,在 gpui 的 2× 栅格里
/// 0.7–0.875 的线一律落成 0.75 的覆盖率、0.9 以上一律约 0.95,横竖两向一致(用
/// `examples/svgsim.rs` 量过)。所以这个数实际只有「轻」(≤0.875)与「重」(≥0.9)两档,
/// 1.0 是「重」档。整线落在一列里由 `the_icon_stroke_fits_in_one_pixel_column` 守。
pub const ICON_STROKE_PX: f32 = 1.;

// 同一份登记表生成准备规则与界面路径常量。准备规则按字面路径匹配,
// 不引用界面常量,因此停止渲染某枚图标仍会触发 dead_code。
// @ 后可覆盖盒子尺寸和描边,=> 后可覆盖普通吸附;默认沿用公共规格。
macro_rules! catalog {
    ($declare:ident) => {
        $declare! {
            // ── 左柱导航与底部图标(sidebar.rs) ──
            SPARKLE = "sparkle";
            LAYOUT_DASHBOARD = "layout-dashboard";
            LIBRARY = "library";
            BOLT = "bolt";

            // ── 底栏(status_bar.rs);左右面板图标随各自开合翻转 ──
            PANEL_LEFT = "panel-left";
            PANEL_LEFT_FILLED = "panel-left-filled";
            SEARCH = "search";
            SEARCH_HANDLE = "search-handle" => SearchHandle;
            SEARCH_LENS = "search-lens" => SearchLens;
            PANEL_RIGHT = "panel-right";
            PANEL_RIGHT_FILLED = "panel-right-filled";

            // ── 顶栏窗控钮(title_bar.rs;自绘,24 网格、描边 2 与 Lucide 同规格,画 11px) ──
            WINDOW_MINIMIZE = "window-minimize" @ 11.;
            WINDOW_MAXIMIZE = "window-maximize" @ 11.;
            WINDOW_RESTORE = "window-restore" @ 11.;
            WINDOW_CLOSE = "window-close" @ 11. => CloseCross;

            // ── 右面板:完整视图恢复原来的四角展开/收回图标 ──
            MAXIMIZE = "maximize";
            MINIMIZE = "minimize";

            // ── 右面板快捷入口(right_panel.rs) ──
            // 2026-10-06 用户要求照截图自绘:双闭合文件夹与加减方框。
            // 文件夹按参考图取扁宽轮廓,前后错位 3px,整体外框 13×12px;其余两枚仍为 11px。
            // 自绘几何与圆角端点按像素中心对齐。
            // 装载仍走普通吸附并统一 1px 描边;加减号与方框共中轴。
            REFERENCE_FILES = "reference-files" @ 15.;
            REFERENCE_CHANGES = "reference-changes";
            // 2026-09-23 前底栏右组也画它;那组删掉后只剩这一处。
            SQUARE_TERMINAL = "square-terminal";

            // ── 输入卡(ai_input.rs) ──
            // 发送圆钮里的箭头比 chrome 图标大一号
            ARROW_UP = "arrow-up" @ 14. => PreserveGeometry;
            PAPERCLIP = "paperclip";

            // ── 会话面板模式切换器(sidebar_panel/mode_switch.rs) ──
            LIST_TODO = "list-todo";
            MESSAGES_SQUARE = "messages-square";

            // 17px 盒内的加号墨迹为 11px,与工作区 12px 中文的实际字形高度一致。
            PLUS = "plus" @ 17., 1.2;
            // 同组的三点与加号共用盒高,保持垂直中心一致。
            ELLIPSIS = "ellipsis" @ 17. => Dots;
            // 最近分组的新建按钮使用完整原图,保持静态。
            SQUARE_PEN = "square-pen";

            // ── 会话面板入口行的分层动效(规格见 row_icon.rs) ──
            SQUARE_PEN_BOX = "square-pen-box";
            SQUARE_PEN_NIB = "square-pen-nib";
            ARCHIVE_BOX = "archive-box" => ArchiveBox;
            ARCHIVE_LID = "archive-lid";
            CLOCK_DIAL = "clock-dial" => RingEdges;
            CLOCK_HANDS = "clock-hands";
            // 扩展入口两层按图标盒手绘像素画,逐轮取舍记在两个 svg 的头注释里。
            SHAPES = "shapes" => PixelArt;
            SHAPES_TRI = "shapes-tri" => PixelArt;

            // ── 多处共用 ──
            // 下拉箭头:输入卡的模型选择器,比 chrome 图标小一号
            CHEVRON_DOWN = "chevron-down" @ 12.;
            // folder 两枚:输入卡项目托盘悬停换脸。
            FOLDER = "folder";
            FOLDER_OPEN = "folder-open";
            // 清除:项目托盘已选文件夹时图标变 ×
            X = "x";
        }
    };
}
pub(crate) use catalog;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Recipe {
    Hint,
    Dots,
    CloseCross,
    RingEdges,
    PixelArt,
    PreserveGeometry,
    ArchiveBox,
    SearchHandle,
    SearchLens,
}

struct Definition {
    spec: HintSpec,
    recipe: Recipe,
}

macro_rules! define_specs {
    ($($name:ident = $stem:literal $(@ $size:literal $(, $stroke:literal)?)? $(=> $recipe:ident)?;)*) => {
        fn definition(path: &str) -> Definition {
            match path {
                $(concat!("icons/", $stem, ".svg") => Definition {
                    spec: HintSpec {
                        box_px: [$($size,)? ICON_SIZE][0],
                        stroke_px: [$($($stroke,)?)? ICON_STROKE_PX][0],
                    },
                    recipe: [$(Recipe::$recipe,)? Recipe::Hint][0],
                },)*
                // 备而未渲与新图标仍按普通吸附预览,完整性登记由应用的资源测试守。
                _ => Definition {
                    spec: HintSpec { box_px: ICON_SIZE, stroke_px: ICON_STROKE_PX },
                    recipe: Recipe::Hint,
                },
            }
        }
    };
}
self::catalog!(define_specs);

/// 同一份尺寸供界面布局与原图对照使用;正式准备直接使用完整登记规则。
pub fn spec(path: &str) -> HintSpec {
    definition(path).spec
}

/// 手绘像素画不是 Lucide 原版,源文件按图标盒作画;资源测试据此分开校验两类源格式。
#[cfg(test)]
pub(crate) fn is_pixel_art(path: &str) -> bool {
    definition(path).recipe == Recipe::PixelArt
}

/// Logo 等非 SVG 资源不走图标准备,组件库回退也由应用读取者负责。
pub fn is_icon(path: &str) -> bool {
    path.starts_with("icons/") && path.ends_with(".svg")
}

/// 准备后的 SVG 与其物理像素规格一起交付,验收时不再手填尺寸或描边。
#[derive(Debug)]
pub struct PreparedIcon {
    pub svg: String,
    pub spec: HintSpec,
}

/// 缺少请求资源返回 None,由读取者决定回退;已存在资源的格式错误或依赖缺失
/// 则直接报错。静默回退会让屏上灰线与验收产物分叉。
pub fn load<B: AsRef<[u8]>>(
    path: &str,
    read: &impl Fn(&str) -> Result<Option<B>>,
) -> Result<Option<PreparedIcon>> {
    let Some(bytes) = read(path).with_context(|| format!("读取图标 {path}"))? else {
        return Ok(None);
    };
    let definition = definition(path);
    let mut prepared = PreparedIcon {
        svg: String::new(),
        spec: definition.spec,
    };
    prepared.svg = if matches!(definition.recipe, Recipe::SearchHandle | Recipe::SearchLens) {
        // 柄的内端落在镜圈上,必须跟着圆心与半径一起吸附。单独处理柄会断开接点。
        let source = load("icons/search.svg", read)
            .with_context(|| format!("{path} 需要完整搜索原图"))?
            .context("缺少搜索原图 icons/search.svg")?;
        let mut result = source.svg;
        let omitted = if definition.recipe == Recipe::SearchHandle {
            "<circle "
        } else {
            "<path "
        };
        let start = result.find(omitted).context("搜索原图缺少拆层元素")?;
        let end = start + result[start..].find('>').context("搜索元素未闭合")? + 1;
        result.replace_range(start..end, "");
        result
    } else {
        let svg =
            std::str::from_utf8(bytes.as_ref()).with_context(|| format!("{path} 不是 UTF-8"))?;
        // 14px 发送箭头的中轴在像素缝上;只统一描边,保住原版几何的左右对称。
        // 截图自绘图标仍按普通吸附处理,避免轴向直线摊成相邻两列灰像素。
        let result = match definition.recipe {
            Recipe::Dots => hint_dots(svg, prepared.spec),
            Recipe::CloseCross => hint_close_cross(svg, prepared.spec),
            Recipe::RingEdges => hint_ring_edges(svg, prepared.spec),
            Recipe::PixelArt => pixel_art(svg, prepared.spec),
            Recipe::PreserveGeometry => with_stroke_width(svg, prepared.spec),
            _ => hint(svg, prepared.spec),
        };
        let mut result = result.with_context(|| format!("{path} 吸附失败"))?;
        if definition.recipe == Recipe::ArchiveBox {
            // 箱体吸附后顶部一行与闭合盖底重合。只保留其下的箱体,开盖轻抬
            // 1px 即能分开;闭合时盖底补齐原轮廓。裁切边界不能再吸到半像素。
            let top = ((8. * prepared.spec.box_px / 24.).floor() + 1.) * 24. / prepared.spec.box_px;
            let root = result.find("<svg ").context("归档箱体缺少 svg 根元素")?;
            let body = root + result[root..].find('>').context("归档箱体根元素未闭合")? + 1;
            let clip = format!(
                r#"<defs><clipPath id="archive-body-clip"><rect x="0" y="{top}" width="24" height="24"/></clipPath></defs><g clip-path="url(#archive-body-clip)">"#,
            );
            result.insert_str(body, &clip);
            result = result.replace("</svg>", "</g></svg>");
        }
        result
    };
    Ok(Some(prepared))
}
