//! 重建界面标志和 Windows 图标：cargo run --example windows_icon。

use std::{fs, path::Path};

use anyhow::{Context as _, Result};
use resvg::{tiny_skia, usvg};

const SYSTEM_SIZES: &[u32] = &[
    16, 20, 24, 30, 32, 36, 40, 42, 48, 54, 60, 64, 72, 84, 96, 128, 256,
];
const HEADER_LOGO_SIZES: &[u32] = &[21, 26, 32, 37, 42];
// 与 `theme::DARK.wordmark_ink`（#E8E6DF）一致，供深色中间纸顶带保持高对比度。
const DARK_HEADER_LOGO_RGB: [u8; 3] = [0xE8, 0xE6, 0xDF];

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let resources = root.join("resources/windows");
    let options = usvg::Options {
        resources_dir: Some(resources.clone()),
        ..Default::default()
    };
    let icon = usvg::Tree::from_data(&fs::read(resources.join("icon.svg"))?, &options)?;
    let header_logo = usvg::Tree::from_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256">
            <image href="icon-mark-mono.png" width="256" height="256"/>
        </svg>"#,
        &options,
    )?;

    write_ico(&resources.join("aster.ico"), SYSTEM_SIZES, &icon, None)?;
    write_ico(
        &root.join("assets/logo-mono.ico"),
        HEADER_LOGO_SIZES,
        &header_logo,
        None,
    )?;
    write_ico(
        &root.join("assets/logo-mono-dark.ico"),
        HEADER_LOGO_SIZES,
        &header_logo,
        Some(DARK_HEADER_LOGO_RGB),
    )
}

fn render_frame(size: u32, icon: &usvg::Tree, tint: Option<[u8; 3]>) -> Result<(u32, Vec<u8>)> {
    // 对预乘透明度的原图逐级减半，让每个小像素汇集足够多的原图采样。
    let mut side = size * 8;
    let mut frame = tiny_skia::Pixmap::new(side, side).context("无法创建图标画布")?;
    let scale = side as f32 / icon.size().width();
    resvg::render(
        icon,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut frame.as_mut(),
    );
    let paint = tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    while side > size {
        side /= 2;
        let mut smaller = tiny_skia::Pixmap::new(side, side).context("无法创建图标画布")?;
        smaller.draw_pixmap(
            0,
            0,
            frame.as_ref(),
            &paint,
            tiny_skia::Transform::from_scale(0.5, 0.5),
            None,
        );
        frame = smaller;
    }
    if let Some([red, green, blue]) = tint {
        for pixel in frame.pixels_mut() {
            let alpha = pixel.alpha();
            let scale_channel =
                |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
            *pixel = tiny_skia::PremultipliedColorU8::from_rgba(
                scale_channel(red),
                scale_channel(green),
                scale_channel(blue),
                alpha,
            )
            .expect("预乘分量不应超过 alpha");
        }
    }
    Ok((size, frame.encode_png()?))
}

fn write_ico(output: &Path, sizes: &[u32], icon: &usvg::Tree, tint: Option<[u8; 3]>) -> Result<()> {
    let frames = sizes
        .iter()
        .map(|&size| render_frame(size, icon, tint))
        .collect::<Result<Vec<_>>>()?;
    // Windows 按尺寸从 ICO 目录读取 PNG 帧。
    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&u16::try_from(frames.len())?.to_le_bytes());
    let mut offset = 6 + 16 * frames.len();
    for (size, png) in &frames {
        // ICO 用零表示 256px。
        let side = if *size == 256 {
            0
        } else {
            u8::try_from(*size)?
        };
        ico.extend_from_slice(&[side, side, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(png.len())?.to_le_bytes());
        ico.extend_from_slice(&u32::try_from(offset)?.to_le_bytes());
        offset += png.len();
    }
    for (_, png) in &frames {
        ico.extend_from_slice(png);
    }
    if fs::read(output).ok().as_deref() == Some(ico.as_slice()) {
        println!("未变化 {}", output.display());
        return Ok(());
    }
    fs::write(output, ico)?;
    println!("已生成 {} ({} 个尺寸)", output.display(), frames.len());
    Ok(())
}
