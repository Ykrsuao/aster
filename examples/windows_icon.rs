//! 从矢量源重建 Windows 图标: cargo run --example windows_icon。
//! 每个尺寸直接使用完整 Logo 原图,保留枝叶、墨迹与小果的细节。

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
    let logo = usvg::Tree::from_data(&fs::read(root.join("assets/logo.svg"))?, &options)?;
    // 界面 SVG 是黑色覆盖率蒙版,系统图标只给小果上色,不改任何路径。
    let accent_source = fs::read_to_string(root.join("assets/logo-accent.svg"))?;
    let accent = usvg::Tree::from_str(&accent_source.replace("#000000", "#82916F"), &options)?;
    let images: Vec<Vec<u8>> = SIZES
        .iter()
        .map(|&size| {
            let mut pixmap = tiny_skia::Pixmap::new(size, size).context("无法创建图标画布")?;
            let background_scale = size as f32 / background.size().width();
            resvg::render(
                &background,
                tiny_skia::Transform::from_scale(background_scale, background_scale),
                &mut pixmap.as_mut(),
            );
            // 按实际墨迹居中,原图画布的留白不再缩小系统图标中的主体。
            let ink = logo.root().abs_bounding_box();
            let width = size as f32 * 200. / 256.;
            let scale = width / ink.width();
            let transform = tiny_skia::Transform::from_row(
                scale,
                0.,
                0.,
                scale,
                (size as f32 - width) / 2. - ink.x() * scale,
                (size as f32 - ink.height() * scale) / 2. - ink.y() * scale,
            );
            resvg::render(&logo, transform, &mut pixmap.as_mut());
            resvg::render(&accent, transform, &mut pixmap.as_mut());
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
    let output = resources.join("ruohe.ico");
    fs::write(&output, ico)?;
    println!("已生成 {} ({} 个尺寸)", output.display(), SIZES.len());
    Ok(())
}
