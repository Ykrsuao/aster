//! 图标的像素吸附(hinting):把 Lucide 原版 svg 里**横平竖直的线**按目标像素盒吸附到
//! 像素中心、描边改成指定的像素数,再交给 gpui 栅格化。`icon_asset.rs` 按登记规则选择算法。
//!
//! **为什么要有这一层**(2026-09-22):13px 的图标盒装 24 网格的 Lucide,每格 0.54px、
//! 描边 2 落成 1.08px,没有一条直边能落到像素边界上——每条线按各自的落点变成一列
//! 70% 灰或两列灰,这就是用户报的「图标不干净」。gpui 的管线本身没问题(2× 栅格 +
//! 2×2 盒式降采样,`Window::snap_bounds` 先把盒子对齐物理像素),发虚只来自盒子里面
//! 的网格。此前一个月里调描边(1.5 / 1.4 / 1.67)、viewBox 内缩、按 13 网格手绘钉像素,
//! 都只是在挪那个随机相位。
//!
//! 同日试过的另一条路是 12px 盒 + 把 svg 里的直线逐枚挪到奇数坐标(24→12 正好 0.5 倍,
//! 奇数坐标的线盖满整列):干净了,但它强迫所有矩形取偶数格尺寸、对称图形整枚挪半格,
//! 工作台变稀、文件夹变方、列表变高,用户否掉了(「没有原来好看,一些图标变样了」)。
//!
//! 现在这条路与字体 hinting 同源:**文件里的 Lucide 原版一个坐标不动**,装载时——
//! - **只有轴向直线段(水平/垂直的 L/H/V 与 Z 闭合段)的两个端点会动**:坐标 `c`(网格
//!   单位)换成像素 `p = c·k`(`k = 盒子像素 / 24`),吸到最近的像素中心 `round(p − 0.5) + 0.5`,
//!   再换回单位。误差最多半像素,这是 13px 下任何渲染都逃不掉的量;直线由此盖满整列,
//!   比例误差却不会超过半像素。矩形的四条边同理。
//! - **斜线、曲线的端点一律不动。** 它们本就靠抗锯齿成形,吸了不会更清晰,只会改形状:
//!   第一版把每个端点都吸,square-pen 笔尖那几个相距不到一像素的点被吸成一团、笔尖变钝,
//!   用户当场看出来(「笔就用 square-pen 的」)。曲线只在端点恰好也是某条轴向直线的端点时
//!   才跟着动(圆角矩形的四个角),控制点随端点平移、弧半径不动(resvg 会按端点距离自动
//!   把过小的弧半径放大)。
//! - **`<circle>` 的圆心吸到像素中心、半径取整像素**(2026-09-23,用户报「定时任务」表盘
//!   边缘虚):圆的上下左右四个极点是它唯一的轴向部位,半径 5.42px 时极点骑在两列之间,
//!   四处各是「3 7」两列灰;取到 5px 后各落成一列实线,其余圆周仍靠抗锯齿。**变化超过
//!   1/8 的圆不动**——git-branch 那两个 r=3 的圆点只有 1.6px,取整要涨 23%,圆点的身份
//!   是「圆」不是「边」,大小一变整枚就变样(第一版正因此对圆一律不吸)。路径里恰好落在
//!   圆周上的端点跟着圆走(search 的柄、globe 的经线),否则柄会从镜片上脱开。
//! - 描边宽度直接指定成像素数([`HintSpec::stroke_px`]),不再由 2 单位缩出来:一条以
//!   像素中心为轴、不到 1px 宽的线**只落在这一列里**,想要多轻就多轻,不会再洇到隔壁列。
//!
//! 13 比 12 更适合吸附:24 网格的正中 12 落在第 7 列的**中心**,箭头的杆、虫子的身、
//! 时钟的针这些对称图形的中线天然干净;偶数盒的正中是像素缝,得整枚挪半格。
//!
//! 只认本仓库图标用到的写法:`<svg>` 根(必须有 `viewBox` 与 `stroke-width`)、`<path>`、
//! `<rect>`、`<circle>`、注释与闭合标签;别的元素一律报错,由 `assets.rs` 的
//! 测试对每枚图标跑一遍,不让不认识的写法静默漏过吸附。路径命令支持 M/L/H/V/Z/A/C/S/Q/T
//! 的绝对与相对形式,输出一律化成绝对命令。
//!
//! **本文件刻意不依赖 crate 里任何东西**:`examples/svgsim.rs` 用 `#[path]` 复用本模块
//! 与 `icon_asset.rs`,工具的默认验收因此包含与运行时相同的策略、尺寸和派生处理。

use std::fmt;

/// 一枚图标的吸附目标:画在多大的盒子里、线画多粗(都是**物理像素**)。
///
/// 目前按 100% 缩放取值(逻辑像素 = 物理像素);将来支持 150% 之类的缩放时,盒子要按
/// 物理像素给(13 × 1.5 = 19.5 → 取整),否则吸附到的是错的网格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HintSpec {
    pub box_px: f32,
    pub stroke_px: f32,
}

/// 吸附失败的原因。每一种都对应一条「本仓库图标不该出现的写法」,由测试兜底。
#[derive(Debug, PartialEq)]
pub enum HintError {
    /// 根元素没有 `viewBox`,算不出格子有多大。
    NoViewBox,
    /// `viewBox` 不是「0 0 n n」:吸附按正方形网格算,原点不在 0 的话坐标要先平移。
    ViewBoxNotSquareAtOrigin(String),
    /// 根元素没有 `stroke-width`,没处改线宽。
    NoStrokeWidth,
    /// 不认识的元素(`<line>`、`<polyline>`、`<ellipse>`……),放过去就是漏吸附。
    UnsupportedElement(String),
    /// 标签没闭合。
    MalformedTag,
    /// 元素缺必要属性,或属性不是数字。
    BadAttribute(String),
    /// 路径数据有不认识的命令或坏数字。
    BadPath(String),
}

impl fmt::Display for HintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoViewBox => write!(f, "根元素没有 viewBox"),
            Self::ViewBoxNotSquareAtOrigin(v) => write!(f, "viewBox 不是「0 0 n n」:{v}"),
            Self::NoStrokeWidth => write!(f, "根元素没有 stroke-width"),
            Self::UnsupportedElement(e) => write!(f, "不认识的元素 <{e}>"),
            Self::MalformedTag => write!(f, "标签没闭合"),
            Self::BadAttribute(a) => write!(f, "属性有问题:{a}"),
            Self::BadPath(p) => write!(f, "路径数据有问题:{p}"),
        }
    }
}

impl std::error::Error for HintError {}

/// 仅统一物理描边宽度,保留原始几何。偶数像素盒的对称中轴落在像素缝上,
/// 强行吸到单列会偏半像素;这类图标由调用方明确选择以抗锯齿保住对称。
pub fn with_stroke_width(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let grid = viewbox_size(svg)?;
    let root = tags(svg)?
        .into_iter()
        .find(|tag| is_element(tag, "svg"))
        .ok_or(HintError::NoViewBox)?;
    let rewritten = set_attr(root, "stroke-width", spec.stroke_px * grid / spec.box_px)
        .ok_or(HintError::NoStrokeWidth)?;
    Ok(svg.replacen(root, &rewritten, 1))
}

/// 手绘像素画:源文件直接画在目标像素网格上,装载时只校验、原样交付。
///
/// 扩展入口的小圆与三角形只有五六像素宽,吸附只管横平竖直的线,弧与斜边的灰像素
/// 先后试过覆盖率整形与对比度校正都去不干净,2026-10-26 用户要求重画。所以这一族
/// 不经吸附:viewBox 必须等于图标盒,只允许整数坐标、不带描边与变换的 `<rect>`,
/// 每格至多画一次——落在半格上会被插值成两列灰,重叠的半透明格会叠深。
pub fn pixel_art(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let size = viewbox_size(svg)?;
    if size != spec.box_px || size.fract() != 0. {
        return Err(HintError::BadAttribute(format!(
            "像素画的 viewBox 有 {size} 格,图标盒是 {}px",
            spec.box_px
        )));
    }
    let n = size as usize;
    let mut painted = vec![false; n * n];
    for tag in tags(svg)? {
        // 注释与闭合标签的元素名为空。
        match element_name(tag).as_str() {
            "" => continue,
            "svg" | "rect" => {}
            other => return Err(HintError::UnsupportedElement(other.to_owned())),
        }
        for name in ["stroke", "transform", "rx", "ry"] {
            if let Some((start, end)) = attr_span(tag, name) {
                if name != "stroke" || &tag[start..end] != "none" {
                    return Err(HintError::BadAttribute(format!(
                        "像素画不能带 {name}:{tag}"
                    )));
                }
            }
        }
        if is_element(tag, "svg") {
            continue;
        }
        let (x, y) = (attr(tag, "x")?, attr(tag, "y")?);
        let (w, h) = (attr(tag, "width")?, attr(tag, "height")?);
        let on_grid = [x, y, w, h].iter().all(|v| v.fract() == 0.)
            && x >= 0.
            && y >= 0.
            && w >= 1.
            && h >= 1.
            && x + w <= size
            && y + h <= size;
        if !on_grid {
            return Err(HintError::BadAttribute(format!(
                "像素画的方块不在整像素网格内:{tag}"
            )));
        }
        for row in y as usize..(y + h) as usize {
            for col in x as usize..(x + w) as usize {
                if std::mem::replace(&mut painted[row * n + col], true) {
                    return Err(HintError::BadAttribute(format!(
                        "像素 ({col}, {row}) 画了两次"
                    )));
                }
            }
        }
    }
    Ok(svg.to_owned())
}

/// 三点本是实心点,缩细描边却会在 r=1 的小圆里留下内孔。仅为这类图标把圆
/// 转成实心圆盘:外径取整像素、外沿落在像素边界,避免 2px 点散到 3×3 灰边。
/// 各圆心相对图标中心取整,保留等距与同一像素相位;普通小圆环仍由 `hint` 保形。
pub fn hint_dots(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let grid = viewbox_size(svg)?;
    let k = spec.box_px / grid;
    let center = spec.box_px / 2.;
    let mut result = with_stroke_width(svg, spec)?;
    for tag in tags(svg)?
        .into_iter()
        .filter(|tag| is_element(tag, "circle"))
    {
        let diameter = (2. * attr(tag, "r")? * k + spec.stroke_px).round().max(1.);
        let radius = diameter / 2.;
        // 奇数盒容纳偶数直径时,整组向左上让半像素,不把三个圆心各自舍入成不等距。
        let anchor = (center - radius).floor() + radius;
        let coordinate = |value: f32| (anchor + ((value - grid / 2.) * k).round()) / k;
        let circle = format!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="currentColor" stroke="none" />"#,
            fmt_num(coordinate(attr(tag, "cx")?)),
            fmt_num(coordinate(attr(tag, "cy")?)),
            fmt_num(radius / k),
        );
        result = result.replacen(tag, &circle, 1);
    }
    Ok(result)
}

/// 关闭叉保留像素对齐的实心中线,两侧按 45° 的长度补偿覆盖率。纯单像素阶梯
/// 的等效线宽只有 1/√2,会比最小化横线与最大化直边细;邻格各补 (√2−1)/2,
/// 保持端头利落、四臂同重。交点取并集,不重复叠画,避免中心变成灰团。
/// 只供窗口关闭图标调用,不改变普通斜线和曲线的保形规则。
pub fn hint_close_cross(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let grid = viewbox_size(svg)?;
    let k = spec.box_px / grid;
    let mut result = with_stroke_width(svg, spec)?;
    let tag = tags(svg)?
        .into_iter()
        .find(|tag| is_element(tag, "path"))
        .ok_or_else(|| HintError::BadPath("关闭叉缺少路径".into()))?;
    let (start, end) =
        attr_span(tag, "d").ok_or_else(|| HintError::BadAttribute("关闭叉路径缺 d".into()))?;
    let commands = parse_path(&tag[start..end])?;
    let [Cmd::Move { to: a }, Cmd::Line { to: b }, Cmd::Move { to: c }, Cmd::Line { to: d }] =
        commands.as_slice()
    else {
        return Err(HintError::BadPath("关闭叉必须由两条直线组成".into()));
    };
    if a.0 != a.1
        || b.0 != b.1
        || *c != (b.0, a.1)
        || *d != (a.0, b.1)
        || b.0 <= a.0
        || (a.0 + b.0 - grid).abs() > 1e-3
    {
        return Err(HintError::BadPath("关闭叉必须是居中的对称斜叉".into()));
    }
    let first = (a.0 * k).floor() as i32;
    let last = (b.0 * k).floor() as i32;
    let size = fmt_num(1. / k);
    let edge_coverage = ((spec.stroke_px * std::f32::consts::SQRT_2 - 1.) / 2.).clamp(0., 1.);
    let mut pixels = String::new();
    for x in first..=last {
        for y in first..=last {
            let distance = (x - y).abs().min((x + y - first - last).abs());
            let coverage = match distance {
                0 => 1.,
                1 => edge_coverage,
                _ => continue,
            };
            pixels.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{size}" height="{size}" fill="currentColor" fill-opacity="{}" stroke="none" />"#,
                fmt_num(x as f32 / k),
                fmt_num(y as f32 / k),
                fmt_num(coverage),
            ));
        }
    }
    result = result.replacen(tag, &pixels, 1);
    Ok(result)
}

/// 圆环保留主线的覆盖率,只收窄边缘的灰像素。直接把整圈改为不足 1px 的
/// 描边会连最深处一起变浅;这里对圆环面积覆盖率做连续整形,接近满覆盖的主线
/// 仍继承整行的颜色,外围低覆盖像素减弱。其余路径与矩形仍走普通吸附。
/// 用于时钟外圈;与关闭叉相同,按当前 100% 缩放的物理像素生成实心矩形,
/// 不改变常规曲线的保形规则,也不改变图标盒子与圆心、半径。
pub fn hint_ring_edges(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let result = hint(svg, spec)?;
    let grid = viewbox_size(&result)?;
    let k = spec.box_px / grid;
    let circle = tags(&result)?
        .into_iter()
        .find(|tag| is_element(tag, "circle"))
        .ok_or_else(|| HintError::BadAttribute("圆环图层缺少 circle".into()))?;
    let cx = attr(circle, "cx")? * k;
    let cy = attr(circle, "cy")? * k;
    let radius = attr(circle, "r")? * k;
    let inner_squared = (radius - spec.stroke_px / 2.).max(0.).powi(2);
    let outer_squared = (radius + spec.stroke_px / 2.).powi(2);

    // 对每个像素均匀取 32×32 个面积样本。只比较距离平方,无三角函数或开方;
    // 两轴共用同一组子像素位置,圆的镜像与转置因此使用完全相同的覆盖率。
    const SAMPLES: u32 = 32;
    let pixel_size = fmt_num(1. / k);
    let mut pixels = String::new();
    for y in 0..spec.box_px as u32 {
        for x in 0..spec.box_px as u32 {
            let mut covered = 0;
            for sy in 0..SAMPLES {
                let dy = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32 - cy;
                for sx in 0..SAMPLES {
                    let dx = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32 - cx;
                    let distance_squared = dx * dx + dy * dy;
                    if (inner_squared..=outer_squared).contains(&distance_squared) {
                        covered += 1;
                    }
                }
            }
            let coverage = covered as f32 / (SAMPLES * SAMPLES) as f32;
            // 0.9 的收边阈值让整圈偏细;降到 0.65,补回中等覆盖的连接部位,
            // 满覆盖主线仍原样保留,整体分量处于旧细圈与标准圆之间。
            let t = (coverage / 0.65).min(1.);
            let coverage = coverage * t * t * (3. - 2. * t);
            if coverage == 0. {
                continue;
            }
            pixels.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{pixel_size}" height="{pixel_size}" fill="currentColor" fill-opacity="{}" stroke="none" />"#,
                fmt_num(x as f32 / k),
                fmt_num(y as f32 / k),
                fmt_num(coverage),
            ));
        }
    }
    Ok(result.replacen(circle, &pixels, 1))
}

/// 把一份 svg 文本按 `spec` 吸附,返回新的 svg 文本。
pub fn hint(svg: &str, spec: HintSpec) -> Result<String, HintError> {
    let grid = viewbox_size(svg)?;
    let snapper = Snapper {
        k: spec.box_px / grid,
    };
    // 圆先过一遍:路径端点要不要跟着圆走,得先知道有哪些圆吸了、吸到了哪。
    let circles = tags(svg)?
        .into_iter()
        .filter(|tag| is_element(tag, "circle"))
        .map(|tag| circle_snap(tag, &snapper))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    let mut out = String::with_capacity(svg.len() + 32);
    let mut rest = svg;
    for tag in tags(svg)? {
        // 标签之间只有文本、没有 `<`,所以下一处 `<` 就是这个标签的起点
        let start = rest.find('<').expect("tags() 给出的标签必然还在原文里");
        out.push_str(&rest[..start]);
        rest = &rest[start + tag.len()..];
        let rewritten = if tag.starts_with("<!--") || tag.starts_with("</") || tag.starts_with("<?")
        {
            tag.to_owned()
        } else if is_element(tag, "svg") {
            set_attr(tag, "stroke-width", spec.stroke_px / snapper.k)
                .ok_or(HintError::NoStrokeWidth)?
        } else if is_element(tag, "path") {
            rewrite_path(tag, &snapper, &circles)?
        } else if is_element(tag, "rect") {
            rewrite_rect(tag, &snapper)?
        } else if is_element(tag, "circle") {
            rewrite_circle(tag, &snapper)?
        } else {
            return Err(HintError::UnsupportedElement(element_name(tag)));
        };
        out.push_str(&rewritten);
    }
    out.push_str(rest);
    Ok(out)
}

/// 文本里的全部标签(含注释与闭合标签),按出现顺序。标签之间的文本不在其列。
fn tags(svg: &str) -> Result<Vec<&str>, HintError> {
    let mut found = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find('<') {
        let tail = &rest[start..];
        let end = if tail.starts_with("<!--") {
            tail.find("-->").ok_or(HintError::MalformedTag)? + 3
        } else {
            tail.find('>').ok_or(HintError::MalformedTag)? + 1
        };
        found.push(&tail[..end]);
        rest = &tail[end..];
    }
    Ok(found)
}

/// 网格坐标(x, y)。
type P = (f32, f32);

/// 半径取整像素允许的最大相对变化。超过这个数的圆是「圆点」而不是「圆环」,
/// 大小一变整枚就变样,不吸(git-branch 的 r=3 在 13px 下要涨 23%)。
const MAX_RADIUS_CHANGE: f32 = 1. / 8.;

/// 路径端点离圆周多近算「在圆上」(网格单位)。Lucide 的坐标保留两三位小数,
/// search 的柄端到镜片圆心的距离是 8.0045,而半径是 8。
const ON_CIRCLE_EPS: f32 = 0.05;

/// 一个吸过的圆:原来的圆心与半径,以及吸到的圆心与半径。
#[derive(Clone, Copy, Debug, PartialEq)]
struct CircleSnap {
    from: (P, f32),
    to: (P, f32),
}

impl CircleSnap {
    /// 点 `p` 若落在原圆周上,按「圆心平移 + 半径缩放」跟着圆走;否则返回 `None`。
    fn follow(&self, p: P) -> Option<P> {
        let ((cx, cy), r) = self.from;
        let (dx, dy) = (p.0 - cx, p.1 - cy);
        if ((dx * dx + dy * dy).sqrt() - r).abs() > ON_CIRCLE_EPS {
            return None;
        }
        let ((nx, ny), nr) = self.to;
        let scale = nr / r;
        Some((nx + dx * scale, ny + dy * scale))
    }
}

/// 网格 → 像素 → 像素中心 → 网格,吸附的全部数学都在这里。
struct Snapper {
    /// 每格多少像素。
    k: f32,
}

impl Snapper {
    /// 坐标吸附到最近的像素中心。
    fn point(&self, c: f32) -> f32 {
        ((c * self.k - 0.5).round() + 0.5) / self.k
    }

    fn xy(&self, (x, y): P) -> P {
        (self.point(x), self.point(y))
    }

    /// 圆:圆心到像素中心、半径到整像素;半径变化超过 [`MAX_RADIUS_CHANGE`] 就不吸。
    fn circle(&self, c: P, r: f32) -> Option<(P, f32)> {
        let snapped = (r * self.k).round().max(1.) / self.k;
        if ((snapped - r) / r).abs() > MAX_RADIUS_CHANGE {
            return None;
        }
        Some((self.xy(c), snapped))
    }
}

fn element_name(tag: &str) -> String {
    tag.trim_start_matches('<')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect()
}

fn is_element(tag: &str, name: &str) -> bool {
    element_name(tag) == name
}

/// 标签里 `name="…"` 的值所在的字节区间。`name` 前必须是空白,免得 `x` 匹配到 `rx`。
fn attr_span(tag: &str, name: &str) -> Option<(usize, usize)> {
    let key = format!("{name}=\"");
    let mut from = 0;
    while let Some(found) = tag[from..].find(&key) {
        let at = from + found;
        let preceded_by_space = tag[..at]
            .chars()
            .next_back()
            .is_some_and(char::is_whitespace);
        if preceded_by_space {
            let start = at + key.len();
            let end = tag[start..].find('"')? + start;
            return Some((start, end));
        }
        from = at + key.len();
    }
    None
}

fn attr(tag: &str, name: &str) -> Result<f32, HintError> {
    let (start, end) = attr_span(tag, name)
        .ok_or_else(|| HintError::BadAttribute(format!("{} 缺 {name}", element_name(tag))))?;
    tag[start..end]
        .trim()
        .parse()
        .map_err(|_| HintError::BadAttribute(format!("{name}=\"{}\" 不是数字", &tag[start..end])))
}

/// 把 `name` 的值换成数字;属性不存在返回 `None`。
fn set_attr(tag: &str, name: &str, value: f32) -> Option<String> {
    let (start, end) = attr_span(tag, name)?;
    let mut out = String::with_capacity(tag.len() + 8);
    out.push_str(&tag[..start]);
    out.push_str(&fmt_num(value));
    out.push_str(&tag[end..]);
    Some(out)
}

fn viewbox_size(svg: &str) -> Result<f32, HintError> {
    // 根标签可能排在文件头的注释之后,所以先找 `<svg`、再找它自己的 `>`——
    // 注释末尾的 `-->` 也有 `>`,不能从文件头数。
    let start = svg.find("<svg").ok_or(HintError::NoViewBox)?;
    let end = svg[start..].find('>').ok_or(HintError::MalformedTag)? + start;
    let root = &svg[start..end];
    let (vb_start, vb_end) = attr_span(root, "viewBox").ok_or(HintError::NoViewBox)?;
    let raw = &root[vb_start..vb_end];
    let nums: Vec<f32> = raw
        .split_whitespace()
        .filter_map(|n| n.parse().ok())
        .collect();
    match nums.as_slice() {
        [0., 0., w, h] if w == h && *w > 0. => Ok(*w),
        _ => Err(HintError::ViewBoxNotSquareAtOrigin(raw.to_owned())),
    }
}

/// 三位小数、去掉尾零:`2.769`、`12`、`6.5`。
fn fmt_num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_owned()
    } else {
        s.to_owned()
    }
}

/// 矩形的四条边都是轴向直线,四条各自吸附,宽高随之重算;圆角 `rx` 不动。
fn rewrite_rect(tag: &str, snapper: &Snapper) -> Result<String, HintError> {
    let x = attr(tag, "x")?;
    let y = attr(tag, "y")?;
    let width = attr(tag, "width")?;
    let height = attr(tag, "height")?;
    let (x1, y1) = (snapper.point(x), snapper.point(y));
    let (x2, y2) = (snapper.point(x + width), snapper.point(y + height));
    let missing = |name: &str| HintError::BadAttribute(format!("rect 缺 {name}"));
    let tag = set_attr(tag, "x", x1).ok_or_else(|| missing("x"))?;
    let tag = set_attr(&tag, "y", y1).ok_or_else(|| missing("y"))?;
    let tag = set_attr(&tag, "width", x2 - x1).ok_or_else(|| missing("width"))?;
    set_attr(&tag, "height", y2 - y1).ok_or_else(|| missing("height"))
}

/// 圆的吸附结果;半径变化太大的圆(见 [`MAX_RADIUS_CHANGE`])返回 `None`。
fn circle_snap(tag: &str, snapper: &Snapper) -> Result<Option<CircleSnap>, HintError> {
    let c = (attr(tag, "cx")?, attr(tag, "cy")?);
    let r = attr(tag, "r")?;
    Ok(snapper
        .circle(c, r)
        .map(|to| CircleSnap { from: (c, r), to }))
}

/// 圆心到像素中心、半径到整像素;吸不了的原样通过。
fn rewrite_circle(tag: &str, snapper: &Snapper) -> Result<String, HintError> {
    let Some(CircleSnap {
        to: ((cx, cy), r), ..
    }) = circle_snap(tag, snapper)?
    else {
        return Ok(tag.to_owned());
    };
    let missing = |name: &str| HintError::BadAttribute(format!("circle 缺 {name}"));
    let tag = set_attr(tag, "cx", cx).ok_or_else(|| missing("cx"))?;
    let tag = set_attr(&tag, "cy", cy).ok_or_else(|| missing("cy"))?;
    set_attr(&tag, "r", r).ok_or_else(|| missing("r"))
}

fn rewrite_path(tag: &str, snapper: &Snapper, circles: &[CircleSnap]) -> Result<String, HintError> {
    let (start, end) =
        attr_span(tag, "d").ok_or_else(|| HintError::BadAttribute("path 缺 d".to_owned()))?;
    let hinted = hint_path_data(&tag[start..end], snapper, circles)?;
    let mut out = String::with_capacity(tag.len() + 32);
    out.push_str(&tag[..start]);
    out.push_str(&hinted);
    out.push_str(&tag[end..]);
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Cmd(char),
    Num(f32),
}

/// 路径数据的分词。数字之间可以没有分隔:`-.626-1.079` 是两个数,`.7.7` 也是两个数
/// (第二个小数点起新数),正负号只能开头。
fn tokenize(d: &str) -> Result<Vec<Tok>, HintError> {
    let bytes = d.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_alphabetic() {
            out.push(Tok::Cmd(c));
            i += 1;
        } else if c == '-' || c == '+' || c == '.' || c.is_ascii_digit() {
            let start = i;
            let mut seen_dot = false;
            if c == '-' || c == '+' {
                i += 1;
            }
            while i < bytes.len() {
                let c = bytes[i] as char;
                if c.is_ascii_digit() {
                    i += 1;
                } else if c == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let text = &d[start..i];
            let value = text
                .parse()
                .map_err(|_| HintError::BadPath(format!("坏数字 {text:?}")))?;
            out.push(Tok::Num(value));
        } else {
            // 空白与逗号
            i += 1;
        }
    }
    Ok(out)
}

/// 解析后的一条路径命令,坐标**全部是绝对的**;`to` 是命令结束后的当前点。
///
/// 相对命令在解析时化成绝对,H/V 化成 [`Self::Line`],M 之后的隐式坐标对按 SVG 规范
/// 当 L(相对形式对应 l)。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Cmd {
    Move {
        to: P,
    },
    Line {
        to: P,
    },
    Arc {
        rx: f32,
        ry: f32,
        rotation: f32,
        large_arc: f32,
        sweep: f32,
        to: P,
    },
    Cubic {
        c1: P,
        c2: P,
        to: P,
    },
    /// S 与 Q:一个控制点 + 终点,输出时命令字母照旧。
    OneControl {
        letter: char,
        c: P,
        to: P,
    },
    SmoothQuad {
        to: P,
    },
    Close,
}

impl Cmd {
    /// 命令结束后的当前点;`Close` 不产生点(当前点回到子路径起点,由调用方跟踪)。
    fn to(self) -> Option<P> {
        match self {
            Self::Close => None,
            Self::Move { to }
            | Self::Line { to }
            | Self::Arc { to, .. }
            | Self::Cubic { to, .. }
            | Self::OneControl { to, .. }
            | Self::SmoothQuad { to } => Some(to),
        }
    }
}

fn parse_path(d: &str) -> Result<Vec<Cmd>, HintError> {
    let toks = tokenize(d)?;
    let mut cmds = Vec::new();
    let (mut x, mut y) = (0f32, 0f32);
    let (mut sx, mut sy) = (0f32, 0f32);
    let mut cmd = 'M';
    let mut i = 0;
    let next_num = |i: &mut usize| -> Result<f32, HintError> {
        let tok = toks.get(*i).copied();
        *i += 1;
        match tok {
            Some(Tok::Num(v)) => Ok(v),
            other => Err(HintError::BadPath(format!("这里该是数字,却是 {other:?}"))),
        }
    };
    while let Some(&tok) = toks.get(i) {
        if let Tok::Cmd(c) = tok {
            i += 1;
            cmd = c;
            if cmd == 'Z' || cmd == 'z' {
                cmds.push(Cmd::Close);
                (x, y) = (sx, sy);
                continue;
            }
        }
        let relative = cmd.is_ascii_lowercase();
        let (ox, oy) = if relative { (x, y) } else { (0., 0.) };
        // 读一对坐标,相对形式加上当前点
        let pair =
            |i: &mut usize| -> Result<P, HintError> { Ok((ox + next_num(i)?, oy + next_num(i)?)) };
        match cmd.to_ascii_uppercase() {
            'M' => {
                (x, y) = pair(&mut i)?;
                (sx, sy) = (x, y);
                cmds.push(Cmd::Move { to: (x, y) });
                cmd = if relative { 'l' } else { 'L' };
            }
            'L' => {
                (x, y) = pair(&mut i)?;
                cmds.push(Cmd::Line { to: (x, y) });
            }
            'H' => {
                x = ox + next_num(&mut i)?;
                cmds.push(Cmd::Line { to: (x, y) });
            }
            'V' => {
                y = oy + next_num(&mut i)?;
                cmds.push(Cmd::Line { to: (x, y) });
            }
            'A' => {
                let rx = next_num(&mut i)?;
                let ry = next_num(&mut i)?;
                let rotation = next_num(&mut i)?;
                let large_arc = next_num(&mut i)?;
                let sweep = next_num(&mut i)?;
                (x, y) = pair(&mut i)?;
                cmds.push(Cmd::Arc {
                    rx,
                    ry,
                    rotation,
                    large_arc,
                    sweep,
                    to: (x, y),
                });
            }
            'C' => {
                let c1 = pair(&mut i)?;
                let c2 = pair(&mut i)?;
                (x, y) = pair(&mut i)?;
                cmds.push(Cmd::Cubic { c1, c2, to: (x, y) });
            }
            'S' | 'Q' => {
                let c = pair(&mut i)?;
                (x, y) = pair(&mut i)?;
                cmds.push(Cmd::OneControl {
                    letter: cmd.to_ascii_uppercase(),
                    c,
                    to: (x, y),
                });
            }
            'T' => {
                (x, y) = pair(&mut i)?;
                cmds.push(Cmd::SmoothQuad { to: (x, y) });
            }
            other => return Err(HintError::BadPath(format!("不认识的命令 {other}"))),
        }
    }
    Ok(cmds)
}

/// 两点之间是不是一段横平竖直的线(零长度不算)。
fn is_axis_aligned(a: P, b: P) -> bool {
    let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
    (dx < 1e-3 && dy >= 1e-3) || (dy < 1e-3 && dx >= 1e-3)
}

/// 哪些命令的终点触及轴向直线段——**只有这些点会被吸附**。与 `cmds` 等长,
/// `Close` 那一位永远是 false(它不产生点,闭合段的两端记在当前点与子路径起点上)。
///
/// 一个点只要是某条轴向直线的端点就整点吸(x、y 都吸):沿线方向那个坐标吸了,
/// 圆端才正好收在一个像素里;它同时是斜线或曲线的端点时,那一头跟着挪半像素,
/// 斜线本就靠抗锯齿成形,看不出来。
fn points_on_axis_lines(cmds: &[Cmd]) -> Vec<bool> {
    let mut flagged = vec![false; cmds.len()];
    let (mut cur, mut sub) = (0usize, 0usize);
    for (i, cmd) in cmds.iter().enumerate() {
        match cmd {
            Cmd::Move { .. } => {
                cur = i;
                sub = i;
            }
            Cmd::Line { to } => {
                if let Some(start) = cmds[cur].to() {
                    if is_axis_aligned(start, *to) {
                        flagged[cur] = true;
                        flagged[i] = true;
                    }
                }
                cur = i;
            }
            Cmd::Close => {
                if let (Some(start), Some(origin)) = (cmds[cur].to(), cmds[sub].to()) {
                    if is_axis_aligned(start, origin) {
                        flagged[cur] = true;
                        flagged[sub] = true;
                    }
                }
                cur = sub;
            }
            _ => cur = i,
        }
    }
    flagged
}

/// 先找出触及轴向直线段的点,再走一遍命令,只吸那些点,**一律以绝对命令输出**。
/// 没被直线碰到、却落在某个吸过的圆的圆周上的点,跟着那个圆走(见 [`CircleSnap::follow`])。
fn hint_path_data(d: &str, snapper: &Snapper, circles: &[CircleSnap]) -> Result<String, HintError> {
    let cmds = parse_path(d)?;
    let flagged = points_on_axis_lines(&cmds);
    let fixed = |i: usize, p: P| {
        if flagged[i] {
            snapper.xy(p)
        } else {
            circles.iter().find_map(|c| c.follow(p)).unwrap_or(p)
        }
    };
    // 命令 i 的终点吸附前后的位移,给曲线的控制点跟着挪用
    let delta = |i: usize| -> P {
        match cmds[i].to() {
            Some(p) => {
                let q = fixed(i, p);
                (q.0 - p.0, q.1 - p.1)
            }
            None => (0., 0.),
        }
    };
    let pt = |p: P| format!("{} {}", fmt_num(p.0), fmt_num(p.1));
    let mut out = String::with_capacity(d.len() + 16);
    let mut push = |s: String| {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&s);
    };
    let (mut cur, mut sub) = (0usize, 0usize);
    for (i, cmd) in cmds.iter().enumerate() {
        match *cmd {
            Cmd::Move { to } => {
                push(format!("M{}", pt(fixed(i, to))));
                cur = i;
                sub = i;
            }
            Cmd::Line { to } => {
                push(format!("L{}", pt(fixed(i, to))));
                cur = i;
            }
            Cmd::Arc {
                rx,
                ry,
                rotation,
                large_arc,
                sweep,
                to,
            } => {
                push(format!(
                    "A{} {} {} {} {} {}",
                    fmt_num(rx),
                    fmt_num(ry),
                    fmt_num(rotation),
                    fmt_num(large_arc),
                    fmt_num(sweep),
                    pt(fixed(i, to))
                ));
                cur = i;
            }
            Cmd::Cubic { c1, c2, to } => {
                // 控制点各跟着自己那头的端点平移,曲线形状随端点一起挪、不扭
                let d0 = delta(cur);
                let d1 = delta(i);
                push(format!(
                    "C{} {} {}",
                    pt((c1.0 + d0.0, c1.1 + d0.1)),
                    pt((c2.0 + d1.0, c2.1 + d1.1)),
                    pt(fixed(i, to))
                ));
                cur = i;
            }
            Cmd::OneControl { letter, c, to } => {
                let d1 = delta(i);
                push(format!(
                    "{letter}{} {}",
                    pt((c.0 + d1.0, c.1 + d1.1)),
                    pt(fixed(i, to))
                ));
                cur = i;
            }
            Cmd::SmoothQuad { to } => {
                push(format!("T{}", pt(fixed(i, to))));
                cur = i;
            }
            Cmd::Close => {
                push("Z".to_owned());
                cur = sub;
            }
        }
    }
    Ok(out)
}

/// 路径里所有轴向直线段:(不变的那个坐标, 长度)。测试用来核「吸附后直线都在像素中心」。
/// 曲线只取终点,`Z` 算一段回到起点的直线。
#[cfg(test)]
pub fn axis_aligned_segments(d: &str) -> Vec<(f32, f32)> {
    let cmds = parse_path(d).expect("路径解析失败");
    let mut segments = Vec::new();
    let mut record = |a: P, b: P| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if dx.abs() < 1e-3 && dy.abs() >= 1e-3 {
            segments.push((a.0, dy.abs()));
        } else if dy.abs() < 1e-3 && dx.abs() >= 1e-3 {
            segments.push((a.1, dx.abs()));
        }
    };
    let (mut cur, mut sub) = (0usize, 0usize);
    for (i, cmd) in cmds.iter().enumerate() {
        match cmd {
            Cmd::Move { .. } => {
                cur = i;
                sub = i;
            }
            Cmd::Line { to } => {
                if let Some(start) = cmds[cur].to() {
                    record(start, *to);
                }
                cur = i;
            }
            Cmd::Close => {
                if let (Some(start), Some(origin)) = (cmds[cur].to(), cmds[sub].to()) {
                    record(start, origin);
                }
                cur = sub;
            }
            _ => cur = i,
        }
    }
    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC_13: HintSpec = HintSpec {
        box_px: 13.,
        stroke_px: 0.85,
    };
    const K13: f32 = 13. / 24.;

    fn svg(body: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">{body}</svg>"#
        )
    }

    fn path_d(hinted: &str) -> String {
        let (start, end) = attr_span(hinted, "d").expect("输出里没有 d");
        hinted[start..end].to_owned()
    }

    /// 吸附一条路径,返回输出里的 `d`。
    fn hint_d(d: &str) -> String {
        path_d(&hint(&svg(&format!(r#"<path d="{d}"/>"#)), SPEC_13).unwrap())
    }

    /// 路径里每条命令的终点(绝对坐标)。
    fn points(d: &str) -> Vec<P> {
        parse_path(d)
            .unwrap()
            .iter()
            .filter_map(|c| c.to())
            .collect()
    }

    fn close(a: P, b: P) -> bool {
        (a.0 - b.0).abs() < 2e-3 && (a.1 - b.1).abs() < 2e-3
    }

    /// 像素中心判据:`c·k − 0.5` 是整数。
    fn on_pixel_centre(c: f32, k: f32) -> bool {
        let p = c * k - 0.5;
        (p - p.round()).abs() < 1e-3
    }

    /// 核心性质:吸附后每一段轴向直线都以像素中心为轴,不管长短。
    #[test]
    fn every_axis_line_lands_on_a_pixel_centre() {
        let d = hint_d("M3 3h18v18H3zM7 17l-4 4V5a2 2 0 0 1 2-2h14");
        let segments = axis_aligned_segments(&d);
        assert!(!segments.is_empty());
        for (coordinate, _) in segments {
            assert!(
                on_pixel_centre(coordinate, K13),
                "{coordinate} 不在像素中心上"
            );
        }
    }

    /// 只有触及轴向直线的点会动:`M3 3h4l4 4` 里前两个点是横线的两端,吸;
    /// 第三个点只被斜线碰到,原样。
    #[test]
    fn only_points_touching_axis_lines_move() {
        let snapper = Snapper { k: K13 };
        let got = points(&hint_d("M3 3h4l4 4"));
        let want = [snapper.xy((3., 3.)), snapper.xy((7., 3.)), (11., 7.)];
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!(close(*g, *w), "{got:?} 应为 {want:?}");
        }
        // 变异验证:第三个点若也被吸了,就不再是 (11, 7)
        assert!(!close(snapper.xy((11., 7.)), (11., 7.)));
    }

    /// 闭合段也算直线:`M3 3l4-4v8z` 里 Z 从 (7,7) 斜着回到 (3,3),不算;
    /// 竖线 (7,−1)→(7,7) 算。于是起点 (3,3) 一动不动,竖线两端吸到像素中心。
    #[test]
    fn a_close_segment_counts_only_when_it_is_axis_aligned() {
        let got = points(&hint_d("M3 3l4-4v8z"));
        assert!(close(got[0], (3., 3.)), "只被斜线碰到的起点不该动:{got:?}");
        for p in &got[1..] {
            assert!(
                on_pixel_centre(p.0, K13) && on_pixel_centre(p.1, K13),
                "{got:?}"
            );
        }
        // 反过来,闭合段本身横平竖直时,起点要跟着吸
        let got = points(&hint_d("M3 3l4 4v-4z"));
        assert!(
            on_pixel_centre(got[0].0, K13),
            "横向闭合段的起点也该吸:{got:?}"
        );
    }

    /// 全是斜线与弧的形状(square-pen 的笔)一个坐标都不动——这是 2026-09-22 用户
    /// 点名的那支笔:第一版把每个端点都吸,笔尖那几个相距不到一像素的点被吸成一团。
    #[test]
    fn diagonals_and_curves_keep_their_lucide_coordinates() {
        let pen = "M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z";
        let want = points(pen);
        let got = points(&hint_d(pen));
        assert_eq!(got.len(), want.len());
        for (g, w) in got.iter().zip(&want) {
            assert!(close(*g, *w), "笔被改了形:{g:?} 应为 {w:?}");
        }
    }

    /// 24 网格的正中在 13px 盒里落在第 7 列的中心,不必挪——这是 13 比 12 更适合吸附的理由。
    #[test]
    fn the_grid_centre_stays_put_at_13() {
        let snapper = Snapper { k: K13 };
        assert_eq!(snapper.point(12.), 12.);
        // 而 12px 盒的正中是像素缝,12 会被吸到 11 或 13 那一侧
        let even = Snapper { k: 12. / 24. };
        assert_ne!(even.point(12.), 12.);
    }

    /// 相对命令先化成绝对再吸附,两种写法输出相同。
    #[test]
    fn relative_commands_resolve_to_the_same_output_as_absolute() {
        assert_eq!(hint_d("m3 3h18v18h-18z"), hint_d("M3 3H21V21H3Z"));
    }

    /// 弧只在端点碰到直线时挪端点,半径与标志位不动(圆角矩形的角)。
    #[test]
    fn arcs_keep_their_radii_and_flags() {
        let d = hint_d("M3 9V5a2 2 0 0 1 2-2H9");
        let arc = d
            .find("A2 2 0 0 1 ")
            .unwrap_or_else(|| panic!("弧的半径或标志位变了:{d}"));
        let mut end = d[arc + 11..].split(' ');
        let ex: f32 = end.next().unwrap().parse().unwrap();
        let ey: f32 = end.next().unwrap().parse().unwrap();
        assert!(on_pixel_centre(ex, K13) && on_pixel_centre(ey, K13), "{d}");
    }

    /// 大圆:圆心吸到像素中心、半径取整像素。clock 的表盘 r=10 在 13px 下是 5.42px,
    /// 取到 5px(9.231 格);圆心 12 本就在第 7 列中心,不动。
    #[test]
    fn large_circles_snap_to_a_whole_pixel_radius_about_a_pixel_centre() {
        let hinted = hint(&svg(r#"<circle cx="12" cy="12" r="10"/>"#), SPEC_13).unwrap();
        let get = |name| attr(&hinted, name).unwrap();
        assert_eq!((get("cx"), get("cy")), (12., 12.), "{hinted}");
        assert!((get("r") * K13 - 5.).abs() < 1e-3, "{hinted}");
        // search 的镜片圆心 (11,11) 不在像素中心上,要挪到最近的一个
        let hinted = hint(&svg(r#"<circle cx="11" cy="11" r="8"/>"#), SPEC_13).unwrap();
        let get = |name| attr(&hinted, name).unwrap();
        assert!(
            on_pixel_centre(get("cx"), K13) && on_pixel_centre(get("cy"), K13),
            "{hinted}"
        );
        assert!((get("r") * K13 - 4.).abs() < 1e-3, "{hinted}");
    }

    /// 小圆不动:git-branch 的 r=3 只有 1.6px,取整要涨 23%,超过 1/8 就原样通过——
    /// 圆点的身份是「圆」不是「边」,大小一变整枚就变样。
    #[test]
    fn small_circles_keep_their_size_and_place() {
        let hinted = hint(&svg(r#"<circle cx="18" cy="6" r="3"/>"#), SPEC_13).unwrap();
        assert!(
            hinted.contains(r#"<circle cx="18" cy="6" r="3"/>"#),
            "{hinted}"
        );
        // 变异验证:门槛若放宽到 1/4,这个圆就会被吸
        let snapper = Snapper { k: K13 };
        let would_be = (3. * K13).round() / K13;
        assert!(((would_be - 3.) / 3.).abs() > MAX_RADIUS_CHANGE);
        assert!(snapper.circle((18., 6.), 3.).is_none());
    }

    /// 落在圆周上的路径端点跟着圆走,不在圆周上的不动:search 的柄从 (21,21) 画到
    /// 镜片边缘 (16.66,16.66),镜片缩了柄端要跟着缩进来,否则柄从镜片上脱开。
    #[test]
    fn path_points_on_a_snapped_circle_follow_it() {
        let hinted = hint(
            &svg(r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.34-4.34"/>"#),
            SPEC_13,
        )
        .unwrap();
        let got = points(&path_d(&hinted));
        assert!(close(got[0], (21., 21.)), "柄的外端不在圆上,不该动:{got:?}");
        let (cx, cy, r) = (
            attr(&hinted, "cx").unwrap(),
            attr(&hinted, "cy").unwrap(),
            attr(&hinted, "r").unwrap(),
        );
        let dist = ((got[1].0 - cx).powi(2) + (got[1].1 - cy).powi(2)).sqrt();
        // 容差 0.01:Lucide 的柄端本就离圆周 0.0045,输出又只留三位小数;不跟圆走时差 0.62
        assert!((dist - r).abs() < 1e-2, "柄端离新圆周 {dist} ≠ {r}:{got:?}");
        assert!(!close(got[1], (16.66, 16.66)), "柄端该跟着圆缩进来:{got:?}");
    }

    /// 圆的极点同时是轴向直线的端点时(globe 的赤道 `M2 12h20`),直线吸附与跟圆走
    /// 给出同一个点——圆心在像素中心、半径整像素,极点必然也在像素中心上。
    #[test]
    fn axis_line_ends_on_a_circle_agree_with_the_snapped_circle() {
        let hinted = hint(
            &svg(r#"<circle cx="12" cy="12" r="10"/><path d="M2 12h20"/>"#),
            SPEC_13,
        )
        .unwrap();
        let got = points(&path_d(&hinted));
        let (cx, r) = (attr(&hinted, "cx").unwrap(), attr(&hinted, "r").unwrap());
        assert!(
            close(got[0], (cx - r, 12.)) && close(got[1], (cx + r, 12.)),
            "{got:?}"
        );
    }

    /// 矩形四条边各自吸附,宽高随之重算。
    #[test]
    fn rect_edges_snap_independently() {
        let hinted = hint(
            &svg(r#"<rect width="7" height="9" x="3" y="3" rx="1"/>"#),
            SPEC_13,
        )
        .unwrap();
        let get = |name| attr(&hinted, name).unwrap();
        for edge in [
            get("x"),
            get("y"),
            get("x") + get("width"),
            get("y") + get("height"),
        ] {
            assert!(on_pixel_centre(edge, K13), "{edge}");
        }
        // rx 不动
        assert_eq!(get("rx"), 1.);
    }

    /// 描边直接是像素数:0.85px 在 13px 盒里等于 1.569 个网格单位。
    #[test]
    fn stroke_width_becomes_the_requested_pixels() {
        let hinted = hint(&svg(""), SPEC_13).unwrap();
        let width = attr(&hinted, "stroke-width").unwrap();
        assert!((width * K13 - 0.85).abs() < 1e-3, "{width}");
    }

    /// 不认识的元素要报错,不能静默放过去(放过去就是漏吸附,屏上又是灰线)。
    #[test]
    fn unknown_elements_are_rejected() {
        let err = hint(&svg(r#"<line x1="1" y1="1" x2="5" y2="5"/>"#), SPEC_13).unwrap_err();
        assert_eq!(err, HintError::UnsupportedElement("line".to_owned()));
    }

    /// 手绘像素画只校验、原样交付。落在半格、出界、重叠、带描边或变换、不是 rect、
    /// viewBox 与图标盒不符都要报错:放过去就是屏上多出两列灰,或半透明格叠深。
    #[test]
    fn pixel_art_passes_through_only_whole_pixel_rects() {
        let art = |body: &str| {
            format!(
                r#"<!-- 注释 --><svg xmlns="http://www.w3.org/2000/svg" width="13" height="13" viewBox="0 0 13 13" fill="currentColor">{body}</svg>"#
            )
        };
        let good = art(concat!(
            r#"<rect x="6" y="1" width="1" height="1"/>"#,
            r#"<rect x="4" y="3" width="2" height="1" fill-opacity="0.5"/>"#,
            r#"<rect x="8" y="4" width="1" height="1" stroke="none"/>"#,
        ));
        assert_eq!(pixel_art(&good, SPEC_13).unwrap(), good);
        for (why, body) in [
            ("落在半格", r#"<rect x="6.5" y="1" width="1" height="1"/>"#),
            ("出界", r#"<rect x="12" y="1" width="2" height="1"/>"#),
            ("负坐标", r#"<rect x="-1" y="1" width="1" height="1"/>"#),
            ("零宽", r#"<rect x="6" y="1" width="0" height="1"/>"#),
            (
                "重叠",
                r#"<rect x="4" y="3" width="2" height="1"/><rect x="5" y="3" width="1" height="1"/>"#,
            ),
            (
                "带描边",
                r#"<rect x="6" y="1" width="1" height="1" stroke="currentColor"/>"#,
            ),
            (
                "带变换",
                r#"<rect x="6" y="1" width="1" height="1" transform="translate(0.5 0)"/>"#,
            ),
            (
                "带圆角",
                r#"<rect x="6" y="1" width="1" height="1" rx="0.5"/>"#,
            ),
            ("不是 rect", r#"<circle cx="6.5" cy="1.5" r="0.5"/>"#),
        ] {
            assert!(pixel_art(&art(body), SPEC_13).is_err(), "{why}应被拒绝");
        }
        let wrong_box = good.replace(r#"viewBox="0 0 13 13""#, r#"viewBox="0 0 24 24""#);
        assert!(
            pixel_art(&wrong_box, SPEC_13).is_err(),
            "viewBox 与图标盒不符应被拒绝"
        );
    }

    /// 没有 viewBox 或 stroke-width 的文件不是本仓库认的 Lucide 规格。
    #[test]
    fn root_must_declare_viewbox_and_stroke_width() {
        assert_eq!(
            hint("<svg></svg>", SPEC_13).unwrap_err(),
            HintError::NoViewBox
        );
        assert_eq!(
            hint(r#"<svg viewBox="0 0 24 24"></svg>"#, SPEC_13).unwrap_err(),
            HintError::NoStrokeWidth
        );
        assert!(matches!(
            hint(
                r#"<svg viewBox="0 0 24 16" stroke-width="2"></svg>"#,
                SPEC_13
            )
            .unwrap_err(),
            HintError::ViewBoxNotSquareAtOrigin(_)
        ));
    }

    /// 注释、闭合标签原样通过,注释里的内容不参与解析。
    #[test]
    fn comments_pass_through_untouched() {
        let hinted = hint(
            &svg("<!-- 说明:x=\"3\" 这种写法不算属性 --><path d=\"M3 3h1\"/>"),
            SPEC_13,
        )
        .unwrap();
        assert!(hinted.contains("<!-- 说明:x=\"3\" 这种写法不算属性 -->"));
    }

    /// Lucide 的紧凑数字写法。
    #[test]
    fn tokenizer_splits_glued_numbers() {
        let toks = tokenize("a.7.7 0 0 1-.626-1.079").unwrap();
        let nums: Vec<f32> = toks
            .into_iter()
            .filter_map(|t| match t {
                Tok::Num(v) => Some(v),
                Tok::Cmd(_) => None,
            })
            .collect();
        assert_eq!(nums, vec![0.7, 0.7, 0., 0., 1., -0.626, -1.079]);
    }

    /// `x` 不能匹配到 `rx`,属性名前必须是空白。
    #[test]
    fn attribute_lookup_does_not_match_suffixes() {
        let tag = r#"<rect rx="2" x="3"/>"#;
        assert_eq!(attr(tag, "x").unwrap(), 3.);
        assert_eq!(attr(tag, "rx").unwrap(), 2.);
    }
}
