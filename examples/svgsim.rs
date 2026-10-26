//! 复现 GPUI 的 SVG 管线,量每个目标像素的墨量(0–9)。
//!
//! 默认只传路径,自动使用应用的尺寸、描边、吸附与派生处理;读取的原图及依赖
//! 来自所选文件的目录。GPUI 的 2 倍栅格与 2×2 盒式降采样也在此复现。
//!
//! ```text
//! cargo run --example svgsim -- assets/icons/*.svg
//! GRID=1 cargo run --example svgsim -- assets/icons/search-handle.svg
//! RAW=1 GRID=1 cargo run --example svgsim -- assets/icons/window-close.svg
//! cargo run --example svgsim -- 13 0.85 assets/icons/folder.svg
//! DOTS=1 GRID=1 cargo run --example svgsim -- 17 1 assets/icons/ellipsis.svg
//! ```
//!
//! 前两项是正式验收与覆盖率网格;RAW 按登记尺寸查看原文件。显式给出尺寸与描边
//! 则进入实验模式,保留旧参数形式与策略开关:DOTS(三点实心圆盘)、CROSS(关闭叉)、
//! CLOCK_RING(时钟外圈收边)、PRESERVE_GEOMETRY(只统一描边)。实验直接处理所选
//! SVG,不派生图层。扩展入口的 shapes / shapes-tri 是按图标盒手绘的像素画,只看默认模式。
//! GRID/RAW/DOTS 等环境变量按是否存在判断;Windows PowerShell 用 $env:GRID='1' 设置。

#[path = "../src/icon_asset.rs"]
mod icon_asset;
#[path = "../src/icon_hint.rs"]
mod icon_hint;
#[path = "svgsim/input.rs"]
mod input;

use std::{
    env, fs,
    path::{Path, PathBuf},
};

use anyhow::{bail, ensure, Context as _, Result};
use icon_asset::PreparedIcon;
use icon_hint::{hint, hint_close_cross, hint_dots, hint_ring_edges, with_stroke_width, HintSpec};
use resvg::{tiny_skia, usvg};

/// 与 GPUI 的 SMOOTH_SVG_SCALE_FACTOR 同值。
const SUPERSAMPLE: u32 = 2;
const USAGE: &str = "用法:svgsim <svg 文件…>\n实验:svgsim <盒子 px> <线宽 px> <svg 文件…>\nGRID=1 打印网格; RAW=1 查看原文件";

fn main() -> Result<()> {
    let mut args = env::args().skip(1).peekable();
    if args
        .peek()
        .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return Ok(());
    }
    let experiment = if let Some(size) = args.peek().and_then(|arg| arg.parse::<u32>().ok()) {
        args.next();
        let stroke_px: f32 = args.next().context(USAGE)?.parse().context(USAGE)?;
        ensure!(
            size > 0 && size <= u32::MAX / SUPERSAMPLE,
            "图标盒必须为有效的正整数像素"
        );
        ensure!(
            stroke_px.is_finite() && stroke_px >= 0.,
            "描边必须是有限的非负像素数"
        );
        Some(HintSpec {
            box_px: size as f32,
            stroke_px,
        })
    } else {
        None
    };
    let raw = env::var_os("RAW").is_some();
    let preserve_geometry = env::var_os("PRESERVE_GEOMETRY").is_some();
    let solid_dots = env::var_os("DOTS").is_some();
    let close_cross = env::var_os("CROSS").is_some();
    let clock_ring = env::var_os("CLOCK_RING").is_some();
    let print_grid = env::var_os("GRID").is_some();
    if experiment.is_none()
        && !raw
        && [preserve_geometry, solid_dots, close_cross, clock_ring]
            .into_iter()
            .any(|enabled| enabled)
    {
        bail!("策略开关用于实验,请显式提供尺寸与描边;正式验收只传图标路径");
    }
    let paths = svg_paths(args)?;
    ensure!(!paths.is_empty(), "{USAGE}");
    let options = usvg::Options::default();
    for path in paths {
        let PreparedIcon { svg, spec } = if let Some(spec) = experiment {
            let source =
                fs::read_to_string(&path).with_context(|| format!("读不到 {}", path.display()))?;
            let svg = if raw {
                source
            } else {
                let result = if solid_dots {
                    hint_dots(&source, spec)
                } else if close_cross {
                    hint_close_cross(&source, spec)
                } else if clock_ring {
                    hint_ring_edges(&source, spec)
                } else if preserve_geometry {
                    with_stroke_width(&source, spec)
                } else {
                    hint(&source, spec)
                };
                result.with_context(|| format!("{} 吸附失败", path.display()))?
            };
            PreparedIcon { svg, spec }
        } else {
            input::load(&path, raw)?
        };
        let size = spec.box_px as u32;
        let tree = usvg::Tree::from_data(svg.as_bytes(), &options)
            .with_context(|| format!("{} 不是合法 SVG", path.display()))?;
        let coverage = rasterize(&tree, size);
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy())
            .unwrap_or_default();
        // 门槛跟随真实描边,加号的 1.2px 等逐枚校正也由资源登记表提供。超过 1px 的线
        // 中心列本就满格,门槛封顶在 1px 线那一档:否则加号的 1.02 超过覆盖率上限,
        // 每个墨迹像素都会被算成灰。RAW 的线宽为 0 时仍按 1px 实线的门槛看,保持原来的
        // 实验对照习惯。
        let solid_min = if spec.stroke_px > 0. {
            spec.stroke_px.min(1.) * 0.85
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
    Ok(())
}

/// PowerShell 不替原生命令展开 *.svg,因此工具自己支持文档里的整目录验收写法。
/// 文件顺序固定,便于保存与比较覆盖率输出;派生依赖仍由 input 的同目录读取处理。
fn svg_paths(args: impl Iterator<Item = String>) -> Result<Vec<PathBuf>> {
    let mut paths = Vec::new();
    for arg in args {
        let path = PathBuf::from(arg);
        if path.file_name().is_some_and(|name| name == "*.svg") {
            let directory = path
                .parent()
                .filter(|dir| !dir.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."));
            let mut matches = Vec::new();
            for entry in fs::read_dir(directory)
                .with_context(|| format!("读不到目录 {}", directory.display()))?
            {
                let entry = entry?;
                if entry.file_type()?.is_file()
                    && entry
                        .path()
                        .extension()
                        .is_some_and(|extension| extension == "svg")
                {
                    matches.push(entry.path());
                }
            }
            matches.sort();
            ensure!(!matches.is_empty(), "{} 没有匹配的 SVG", path.display());
            paths.extend(matches);
        } else {
            paths.push(path);
        }
    }
    Ok(paths)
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
