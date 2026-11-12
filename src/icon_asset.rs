//! 图标资源准备:按资源路径决定尺寸、描边、吸附策略与派生图层。
//!
//! 应用的 Embedded 与 svgsim 的文件读取共用此入口。读取者只负责路径到原始字节,
//! 搜索必须先吸完整图再拆层的准备顺序留在这里。
//! 几何吸附复用纯算法,不另加图像依赖。
//! 单 binary crate 的验收工具通过 #[path] 复用同一份代码。

use anyhow::{Context as _, Result};

use crate::icon_hint::{
    center_arrow, hint, hint_centered_dots, hint_close_cross, hint_dots, hint_ring_edges,
    preserve_ring_edges, with_stroke_width, HintSpec,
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
            // ── 左柱导航(sidebar.rs) ──
            SPARKLE = "sparkle";
            LAYOUT_DASHBOARD = "layout-dashboard";
            LIBRARY = "library";
            // 定时任务页:表盘静止,悬停时指针转一圈(拆层理由见 row_icon.rs)。
            CLOCK_DIAL = "clock-dial" => RingEdges;
            CLOCK_HANDS = "clock-hands";
            // 左栏三点保留导航盒的中轴,点距取整;目录行的 17px 版本独立对齐像素边缘。
            ELLIPSIS_RAIL = "ellipsis-rail" => CenteredDots;

            // ── 底栏(status_bar.rs);面板开关图标随开合翻转 ──
            PANEL_LEFT = "panel-left";
            PANEL_LEFT_FILLED = "panel-left-filled";

            // ── 工作区标题与项目页搜索;镜圈翻转,手柄静止 ──
            // 静态图与动效分层共用细描边,避免翻转时镜圈或手柄分量突变。
            SEARCH = "search" @ 13., 0.9;
            SEARCH_HANDLE = "search-handle" @ 13., 0.9 => SearchHandle;
            SEARCH_LENS = "search-lens" @ 13., 0.9 => SearchLens;
            // 三条横线比搜索圆环更铺满绘制盒,缩小一档平衡两枚图标的视觉大小。
            // 描边取栅格的中间档,补足横线分量并与搜索圆环协调。
            LIST_SORT_DESCENDING = "list-sort-descending" @ 12., 1.125;

            // ── 聊天项目页(chat_projects.rs) ──
            // 直接沿用组件库的 Lucide 原图，保留曲线与直线的接点和对称中轴。
            // 排序沿用栏图标的默认 13px；文件夹使用 20px，其余操作图标使用 16px。
            // 两个来源入口复用附件和托盘图标。
            X_PROJECT = "x-project" @ 16. => PreserveGeometry;
            FOLDER_PROJECT = "folder-project" @ 20. => PreserveGeometry;
            ARROW_DOWN_UP = "arrow-down-up" => PreserveGeometry;
            CHEVRON_RIGHT = "chevron-right" @ 16. => PreserveGeometry;
            INFO = "info" @ 16. => PreserveGeometry;
            BRAIN = "brain" @ 16. => PreserveGeometry;
            // 空态同样保留原版积木轮廓，描边仍按显示像素控制。
            BLOCKS = "blocks" @ 80., 1.5 => PreserveGeometry;

            // ── 顶栏窗控钮(title_bar.rs;自绘,24 网格、描边 2 与 Lucide 同规格,画 11px) ──
            WINDOW_MINIMIZE = "window-minimize" @ 11.;
            WINDOW_MAXIMIZE = "window-maximize" @ 11.;
            WINDOW_RESTORE = "window-restore" @ 11.;
            WINDOW_CLOSE = "window-close" @ 11. => CloseCross;
            SUN = "sun";

            // ── 设置窗口(settings.rs) ──
            SETTINGS = "settings";
            MIC = "mic";
            HARD_DRIVE = "hard-drive";
            SQUARE_TERMINAL = "square-terminal";
            KEYBOARD = "keyboard";
            SLIDERS_HORIZONTAL = "sliders-horizontal";
            PLUG = "plug";
            MOUSE_POINTER = "mouse-pointer";
            PANELS_TOP_LEFT = "panels-top-left";
            WEBHOOK = "webhook";
            GLOBE = "globe";
            GIT_BRANCH = "git-branch";
            ARROW_UP_RIGHT = "arrow-up-right";
            USER_ROUND = "user-round";

            // ── 输入卡(ai_input.rs) ──
            // 箭头与附件同用18px盒,可见轮廓约12px;保留1.2px描边并校准轮廓中心。
            ARROW_UP = "arrow-up" @ 18., 1.2 => CenteredArrow;
            // 笔记本轮廓较扁，16px 盒补足与文件夹的可见高度差，屏幕圆角仍收在侧边内。
            LAPTOP = "laptop" @ 16.;
            CHECK = "check" @ 16.;
            // 信息圆环与定时任务共用边缘分量,14px 盒内保留圆心和 i 的原始几何。
            INFO_TRAY = "info-tray" @ 14. => PreserveRingEdges;

            // ── 会话面板模式切换器(sidebar_panel/mode_switch.rs) ──
            LIST_TODO = "list-todo";
            CODE_XML = "code-xml";

            // 偶数盒与 26px 工具行同轴;保留几何避免中轴再被吸偏半像素。
            PLUS_ATTACHMENT = "plus-attachment" @ 18. => PreserveGeometry;
            // 三点的 17px 盒也作为目录行尾操作的共用命中尺寸。
            ELLIPSIS = "ellipsis" @ 17. => Dots;
            // 工作文件夹行的新建按钮使用完整原图,保持静态。
            SQUARE_PEN = "square-pen";

            // ── 会话面板入口行(sidebar_panel/entry.rs) ──
            // 新聊天与项目使用静态 Lucide 原版。
            MESSAGE_SQUARE_PLUS = "message-square-plus";
            COMPUTER = "computer";

            // ── 多处共用 ──
            // 顶栏登录入口的下拉箭头,比 chrome 图标小一号。
            CHEVRON_DOWN = "chevron-down" @ 12.;
            // 工作区文件夹按折叠状态换形;托盘使用独立的静态大一号版本。
            FOLDER = "folder";
            FOLDER_OPEN = "folder-open";
            FOLDER_TRAY = "folder-tray" @ 14.;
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
    CenteredDots,
    CloseCross,
    RingEdges,
    PreserveRingEdges,
    PreserveGeometry,
    CenteredArrow,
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

/// `icons/` 以外的资源(包括 Logo 那枚 SVG)不走图标准备,组件库回退也由应用读取者负责。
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
        // 偶数像素盒的卡面图标中轴在像素缝上;只统一描边,保住原版几何的对称。
        // 截图自绘图标仍按普通吸附处理,避免轴向直线摊成相邻两列灰像素。
        let result = match definition.recipe {
            Recipe::Dots => hint_dots(svg, prepared.spec),
            Recipe::CenteredDots => hint_centered_dots(svg, prepared.spec),
            Recipe::CloseCross => hint_close_cross(svg, prepared.spec),
            Recipe::RingEdges => hint_ring_edges(svg, prepared.spec),
            Recipe::PreserveRingEdges => preserve_ring_edges(svg, prepared.spec),
            Recipe::PreserveGeometry => with_stroke_width(svg, prepared.spec),
            Recipe::CenteredArrow => center_arrow(svg, prepared.spec),
            _ => hint(svg, prepared.spec),
        };
        result.with_context(|| format!("{path} 吸附失败"))?
    };
    Ok(Some(prepared))
}
