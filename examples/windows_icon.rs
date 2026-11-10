//! 从矢量源重建 Windows 图标: cargo run --example windows_icon。
//! 系统图标采用几何色块组成的「禾」字；每个尺寸直接栅格化矢量源，保留笔画间的空隙。

use std::{fs, path::Path};

use anyhow::{Context as _, Result};
use resvg::{tiny_skia, usvg};

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let resources = root.join("resources/windows");
    let options = usvg::Options::default();
    let background =
        usvg::Tree::from_data(&fs::read(resources.join("icon-background.svg"))?, &options)?;
    let mark = usvg::Tree::from_data(&fs::read(resources.join("icon-mark.svg"))?, &options)?;
    let images: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&size| {
            let mut pixmap = tiny_skia::Pixmap::new(size, size).context("无法创建图标画布")?;
            // 两层共用正方形画布，留白与轮廓由矢量源定义，换尺寸不重新裁切。
            for layer in [&background, &mark] {
                let scale = size as f32 / layer.size().width();
                resvg::render(
                    layer,
                    tiny_skia::Transform::from_scale(scale, scale),
                    &mut pixmap.as_mut(),
                );
            }
            Ok(pixmap.encode_png()?)
        })
        .collect::<Result<_>>()?;

    // ICO 目录按尺寸记录 PNG 帧,由 Windows 直接选取对应缩放档位。
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * SIZES.len();
    for (&size, png) in SIZES.iter().zip(&images) {
        // ICO 用零表示 256px。
        let side = if size == 256 { 0 } else { size as u8 };
        ico.extend_from_slice(&[side, side, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(png.len())?.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(offset)?.to_le_bytes());
        offset += png.len();
    }
    for png in images {
        ico.extend_from_slice(&png);
    }
    let output = resources.join("aster.ico");
    fs::write(&output, ico)?;
    println!("已生成 {} ({} 个尺寸)", output.display(), SIZES.len());
    Ok(())
}
