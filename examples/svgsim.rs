//! 复现 gpui 的 SVG 管线,量图标在屏上的像素覆盖率——**含装载时的像素吸附**。
//!
//! gpui 的 `Window::paint_svg` 先按 `SMOOTH_SVG_SCALE_FACTOR`(2×)栅格化,再让 GPU 用线性
//! 采样把贴图画到 1× 的四边形上,等价于 2×2 盒式降采样;这里走同一条路,所以打印出来的
//! 网格就是屏上每个像素的墨量(0–9)。真机截图两次之间有亚像素相位差、不能逐像素比
//! (CLAUDE.md「常用命令」),这个工具是确定性的,适合逐枚核「直线有没有盖满整列」。
//!
//! ```text
//! cargo run --example svgsim -- 13 1 assets/icons/*.svg              # 吸附后,每枚一行统计
//! GRID=1 cargo run --example svgsim -- 13 1 assets/icons/folder.svg  # 顺带打印网格
//! DOTS=1 GRID=1 cargo run --example svgsim -- 17 1 assets/icons/ellipsis.svg # 实心点吸附
//! CROSS=1 GRID=1 cargo run --example svgsim -- 11 1 assets/icons/window-close.svg # 斜向分量补偿
//! CLOCK_RING=1 GRID=1 cargo run --example svgsim -- 13 1 assets/icons/clock-dial.svg # 外圈收边
//! RING_EDGES=1 GRID=1 cargo run --example svgsim -- 13 1 assets/icons/shapes.svg # 扩展小圆收边
//! TRIANGLE_EDGES=1 GRID=1 cargo run --example svgsim -- 13 1 assets/icons/shapes-tri.svg # 三角形灰边
//! RAW=1 cargo run --example svgsim -- 13 0 assets/icons/folder.svg      # 不吸附,看原版直接缩的样子
//! ```
//!
//! 第一个参数是盒子边长(像素),第二个是线宽(像素,`RAW=1` 时不用)。窗控钮那族登记的是 11、
//! 发送箭头 14,核它们时把第一个参数换掉。「灰像素」指覆盖率低于线宽 85% 的墨迹像素:
//! 直线类图标里它们只该出现在圆角、圆端与斜线上;一条轴向直线打成两列(两行)4–5,
//! 就是没吸附到像素中心。曲线为主的图标(search / globe / paperclip)灰像素比例天然高,那是
//! 抗锯齿本身。
//!
//! 吸附逻辑与运行时是同一份代码:`#[path]` 直接把 `src/icon_hint.rs` 编进来。
#[path = "../src/icon_hint.rs"]
mod icon_hint;

use std::{env, fs, path::Path};

use icon_hint::{
    hint, hint_close_cross, hint_dots, hint_ring_edges, hint_triangle_edges, with_stroke_width,
    HintSpec,
};
use resvg::{tiny_skia, usvg};

/// 与 gpui 的 `SMOOTH_SVG_SCALE_FACTOR` 同值。
const SUPERSAMPLE: u32 = 2;

fn main() {
    let mut args = env::args().skip(1);
    let usage = "用法:svgsim <盒子 px> <线宽 px> <svg 文件…>";
    let size: u32 = args.next().and_then(|s| s.parse().ok()).expect(usage);
    let stroke_px: f32 = args.next().and_then(|s| s.parse().ok()).expect(usage);
    let raw = env::var_os("RAW").is_some();
    // 与发送箭头的资源入口相同:统一描边但保留原始几何。
    let preserve_geometry = env::var_os("PRESERVE_GEOMETRY").is_some();
    let solid_dots = env::var_os("DOTS").is_some();
    let close_cross = env::var_os("CROSS").is_some();
    let ring_edges = env::var_os("CLOCK_RING").is_some() || env::var_os("RING_EDGES").is_some();
    let triangle_edges = env::var_os("TRIANGLE_EDGES").is_some();
    let print_grid = env::var_os("GRID").is_some();
    let options = usvg::Options::default();
    for path in args {
        let source = fs::read_to_string(&path).unwrap_or_else(|e| panic!("读不到 {path}:{e}"));
        let svg = if raw {
            source
        } else {
            let spec = HintSpec {
                box_px: size as f32,
                stroke_px,
            };
            let result = if solid_dots {
                hint_dots(&source, spec)
            } else if close_cross {
                hint_close_cross(&source, spec)
            } else if ring_edges {
                hint_ring_edges(&source, spec)
            } else if triangle_edges {
                hint_triangle_edges(&source, spec)
            } else if preserve_geometry {
                with_stroke_width(&source, spec)
            } else {
                hint(&source, spec)
            };
            result.unwrap_or_else(|e| panic!("{path} 吸附失败:{e}"))
        };
        let tree = usvg::Tree::from_data(svg.as_bytes(), &options)
            .unwrap_or_else(|e| panic!("{path} 不是合法 svg:{e}"));
        let coverage = rasterize(&tree, size);
        let name = Path::new(&path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        // 「实」的门槛跟着线宽走。tiny-skia 竖向只有 4 条子扫描线,2× 栅格里一条 0.85px
        // 的横线落成 0.75 的覆盖率、0.9 以上落成约 0.95,不是线宽多少覆盖率就多少,
        // 所以门槛取线宽的 85%;RAW 模式线宽是 0,按 1px 实线的门槛看。
        let solid_min = if stroke_px > 0. {
            stroke_px * 0.85
        } else {
            0.85
        };
        let ink = coverage.iter().filter(|&&c| c > 0.02).count();
        let grey = coverage
            .iter()
            .filter(|&&c| c > 0.02 && c < solid_min)
            .count();
        println!(
            "{name:<20} size={size:>2} ink={ink:>3} grey={grey:>3} grey_ratio={:.2}",
            grey as f32 / ink.max(1) as f32
        );
        if print_grid {
            for row in coverage.chunks(size as usize) {
                let line: String = row
                    .iter()
                    .map(|&c| {
                        if c <= 0.02 {
                            ". ".to_owned()
                        } else {
                            format!("{} ", (c * 9.99) as u8)
                        }
                    })
                    .collect();
                println!("{line}");
            }
            println!();
        }
    }
}

/// 每个目标像素的覆盖率(0..=1):2× 栅格化后取每个 2×2 块的平均 alpha。
fn rasterize(tree: &usvg::Tree, size: u32) -> Vec<f32> {
    let hi = size * SUPERSAMPLE;
    let mut pixmap = tiny_skia::Pixmap::new(hi, hi).expect("目标尺寸必须大于 0");
    let svg_size = tree.size();
    let transform = tiny_skia::Transform::from_scale(
        hi as f32 / svg_size.width(),
        hi as f32 / svg_size.height(),
    );
    resvg::render(tree, transform, &mut pixmap.as_mut());
    let pixels = pixmap.pixels();
    let mut coverage = Vec::with_capacity((size * size) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut alpha = 0u32;
            for dy in 0..SUPERSAMPLE {
                for dx in 0..SUPERSAMPLE {
                    let index = ((y * SUPERSAMPLE + dy) * hi + (x * SUPERSAMPLE + dx)) as usize;
                    alpha += u32::from(pixels[index].alpha());
                }
            }
            coverage.push(alpha as f32 / (SUPERSAMPLE * SUPERSAMPLE * 255) as f32);
        }
    }
    coverage
}
