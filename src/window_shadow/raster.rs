//! 外投影在独立的 owned 窗口中合成，细边框以内的正文必须保持全透明。

use std::{
    f64::consts::{FRAC_1_SQRT_2, PI},
    ops::Range,
};

const OPACITY: f64 = 0.08;
const SIGMA: f64 = 4.0;
const OFFSET_Y: f64 = 2.0;
pub(super) const CORNER_RADIUS: f32 = 8.0;
const BORDER_WIDTH_PX: f64 = 1.0;
const COVERAGE_SAMPLES: usize = 4;
const CUTOFF_SIGMAS: usize = 4;
const SAMPLES_PER_SIGMA: usize = 64;
const LOOKUP_LEN: usize = 2 * CUTOFF_SIGMAS * SAMPLES_PER_SIGMA + 1;
const MAX_BITMAP_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug)]
pub(super) struct ShadowRaster {
    pub(super) width: i32,
    pub(super) height: i32,
    pub(super) padding: i32,
    /// 自顶向下的预乘 BGRA；黑色的三个颜色通道恒为零。
    pub(super) bgra: Vec<u8>,
}

/// 尺寸使用物理像素；只让模糊、偏移、圆角和留白随 DPI 缩放。
/// 边框颜色为未预乘 RGBA，alpha 为零时不画边框。
pub(super) fn rasterize(
    inner_width: i32,
    inner_height: i32,
    dpi_scale: f32,
    border_rgba: [u8; 4],
) -> Option<ShadowRaster> {
    if inner_width <= 0 || inner_height <= 0 || !dpi_scale.is_finite() || dpi_scale <= 0.0 {
        return None;
    }

    let scale = f64::from(dpi_scale);
    // 四倍 sigma 之外已量化为全透明，再留一个逻辑像素，避免边界裁断。
    let padding = ((SIGMA * CUTOFF_SIGMAS as f64 + OFFSET_Y + 1.0) * scale).ceil();
    if padding > f64::from(i32::MAX / 2) {
        return None;
    }
    let padding = padding as i32;
    let doubled_padding = padding.checked_mul(2)?;
    let width = inner_width.checked_add(doubled_padding)?;
    let height = inner_height.checked_add(doubled_padding)?;
    let row_width = usize::try_from(width).ok()?;
    let row_count = usize::try_from(height).ok()?;
    let byte_count = row_width.checked_mul(row_count)?.checked_mul(4)?;
    // 窗口拖动过程可能短暂报告异常尺寸，拒绝分配超大 DIB。
    if byte_count > MAX_BITMAP_BYTES {
        return None;
    }
    let mut bgra: Vec<u8> = Vec::new();
    bgra.try_reserve_exact(byte_count).ok()?;
    // 容量已经预留，u8 的零位模式有效；先批量初始化，再公开长度。
    // 避免无优化构建把 Vec::resize 展开成数百万次逐字节初始化。
    unsafe {
        bgra.as_mut_ptr().write_bytes(0, byte_count);
        bgra.set_len(byte_count);
    }

    let outline = RoundedRect::new(inner_width, inner_height, padding, scale);
    let shape = ShadowShape::new(outline, scale);
    let inset = padding as usize;
    let inner_right = inset + inner_width as usize;
    let inner_bottom = inset + inner_height as usize;
    let corner_band = outline.radius.ceil() as usize;
    let left_corner_end = (inset + corner_band).min(inner_right);
    let right_corner_start = (inner_right - corner_band).max(left_corner_end);
    let mut side_pixels = Vec::new();
    side_pixels.try_reserve_exact(inset * 2).ok()?;
    for x in 0..inset {
        side_pixels.push([
            0,
            0,
            0,
            shape.alpha_at(x as f64 + 0.5, shape.outline.center_y),
        ]);
    }
    for x in (0..inset).rev() {
        side_pixels.push(side_pixels[x]);
    }
    let (left_side, right_side) = side_pixels.split_at(inset);
    let flat_top = shape.outline.center_y - shape.outline.half_height + shape.outline.radius;
    let flat_bottom = shape.outline.center_y + shape.outline.half_height - shape.outline.radius;
    let pixels = bgra.as_chunks_mut::<4>().0;

    // 长直边的 alpha 只算一行或一列；距离与覆盖率计算只留给四角。
    for y in 0..row_count {
        let row = &mut pixels[y * row_width..(y + 1) * row_width];
        let sample_y = y as f64 + 0.5;
        if y < inset || y >= inner_bottom {
            let dy = (sample_y - shape.outline.center_y).abs() - shape.outline.half_height
                + shape.outline.radius;
            if dy >= 0.0 {
                paint_shadow_span(row, y, 0..left_corner_end, &shape, None);
                let alpha = shape.alpha_at(outline.center_x, sample_y);
                if alpha != 0 {
                    row[left_corner_end..right_corner_start].fill([0, 0, 0, alpha]);
                }
                paint_shadow_span(row, y, right_corner_start..row_width, &shape, None);
            } else {
                paint_shadow_span(row, y, 0..row_width, &shape, None);
            }
        } else {
            if (flat_top..=flat_bottom).contains(&sample_y) {
                row[..inset].copy_from_slice(left_side);
                row[inner_right..].copy_from_slice(right_side);
            } else {
                paint_shadow_span(row, y, 0..inset, &shape, None);
                paint_shadow_span(row, y, inner_right..row_width, &shape, None);
            }
            if y - inset < corner_band || inner_bottom - 1 - y < corner_band {
                paint_shadow_span(row, y, inset..left_corner_end, &shape, Some(&outline));
                paint_shadow_span(
                    row,
                    y,
                    right_corner_start..inner_right,
                    &shape,
                    Some(&outline),
                );
            }
        }
    }

    let mut raster = ShadowRaster {
        width,
        height,
        padding,
        bgra,
    };
    if border_rgba[3] != 0 {
        paint_border(&mut raster, &outline, border_rgba);
    }
    Some(raster)
}

fn paint_shadow_span(
    row: &mut [[u8; 4]],
    y: usize,
    xs: Range<usize>,
    shape: &ShadowShape,
    clip_owner: Option<&RoundedRect>,
) {
    for x in xs {
        let coverage = clip_owner.map_or(1.0, |outline| outline.outside_coverage(x, y));
        if coverage == 0.0 {
            continue;
        }
        let alpha = shape.alpha_at(x as f64 + 0.5, y as f64 + 0.5);
        row[x] = [0, 0, 0, (f64::from(alpha) * coverage).round() as u8];
    }
}

#[derive(Clone, Copy)]
struct RoundedRect {
    center_x: f64,
    center_y: f64,
    half_width: f64,
    half_height: f64,
    radius: f64,
}

impl RoundedRect {
    fn new(inner_width: i32, inner_height: i32, padding: i32, scale: f64) -> Self {
        let half_width = f64::from(inner_width) * 0.5;
        let half_height = f64::from(inner_height) * 0.5;
        Self {
            center_x: f64::from(padding) + half_width,
            center_y: f64::from(padding) + half_height,
            half_width,
            half_height,
            radius: (f64::from(CORNER_RADIUS) * scale)
                .min(half_width)
                .min(half_height),
        }
    }

    fn distance(&self, x: f64, y: f64) -> f64 {
        let dx = (x - self.center_x).abs() - self.half_width + self.radius;
        let dy = (y - self.center_y).abs() - self.half_height + self.radius;
        let outside_x = dx.max(0.0);
        let outside_y = dy.max(0.0);
        (outside_x * outside_x + outside_y * outside_y).sqrt() + dx.max(dy).min(0.0) - self.radius
    }

    fn border_coverage(&self, x: usize, y: usize) -> f64 {
        let distance = self.distance(x as f64 + 0.5, y as f64 + 0.5);
        if !(-BORDER_WIDTH_PX - FRAC_1_SQRT_2..=FRAC_1_SQRT_2).contains(&distance) {
            return 0.0;
        }
        // 只在轮廓内一物理像素带采样；圆角边缘用覆盖率抗锯齿。
        self.sample_coverage(x, y, |distance| {
            (-BORDER_WIDTH_PX..=0.0).contains(&distance)
        })
    }

    fn outside_coverage(&self, x: usize, y: usize) -> f64 {
        let distance = self.distance(x as f64 + 0.5, y as f64 + 0.5);
        if distance >= FRAC_1_SQRT_2 {
            return 1.0;
        }
        if distance <= -FRAC_1_SQRT_2 {
            return 0.0;
        }
        self.sample_coverage(x, y, |distance| distance > 0.0)
    }

    fn sample_coverage(&self, x: usize, y: usize, contains: impl Fn(f64) -> bool) -> f64 {
        let mut covered = 0;
        for sample_y in 0..COVERAGE_SAMPLES {
            for sample_x in 0..COVERAGE_SAMPLES {
                let x = x as f64 + (sample_x as f64 + 0.5) / COVERAGE_SAMPLES as f64;
                let y = y as f64 + (sample_y as f64 + 0.5) / COVERAGE_SAMPLES as f64;
                if contains(self.distance(x, y)) {
                    covered += 1;
                }
            }
        }
        f64::from(covered) / (COVERAGE_SAMPLES * COVERAGE_SAMPLES) as f64
    }
}

fn paint_border(raster: &mut ShadowRaster, outline: &RoundedRect, rgba: [u8; 4]) {
    let width = raster.width as usize;
    let height = raster.height as usize;
    let inset = raster.padding as usize;
    let right = width - inset;
    let bottom = height - inset;
    let corner_band = outline.radius.ceil() as usize;
    let left_corner_end = (inset + corner_band).min(right);
    let right_corner_start = (right - corner_band).max(left_corner_end);
    let solid = premultiplied_bgra(rgba, rgba[3]);
    let pixels = raster.bgra.as_chunks_mut::<4>().0;
    for y in inset..bottom {
        let row = &mut pixels[y * width..(y + 1) * width];
        if y == inset || y == bottom - 1 {
            row[left_corner_end..right_corner_start].fill(solid);
        }
        if y - inset < corner_band || bottom - 1 - y < corner_band {
            paint_border_span(row, y, inset..left_corner_end, outline, rgba);
            paint_border_span(row, y, right_corner_start..right, outline, rgba);
        } else {
            row[inset] = solid;
            row[right - 1] = solid;
        }
    }
}

fn paint_border_span(
    row: &mut [[u8; 4]],
    y: usize,
    xs: Range<usize>,
    outline: &RoundedRect,
    rgba: [u8; 4],
) {
    for x in xs {
        let alpha = (f64::from(rgba[3]) * outline.border_coverage(x, y)).round() as u8;
        if alpha == 0 {
            continue;
        }
        let mut pixel = premultiplied_bgra(rgba, alpha);
        // 角外投影与内侧边框占不同覆盖子区，相加保留同像素的角外影。
        pixel[3] = alpha.saturating_add(row[x][3]);
        row[x] = pixel;
    }
}

fn premultiplied_bgra(rgba: [u8; 4], alpha: u8) -> [u8; 4] {
    let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
    [
        premultiply(rgba[2]),
        premultiply(rgba[1]),
        premultiply(rgba[0]),
        alpha,
    ]
}

struct ShadowShape {
    outline: RoundedRect,
    sigma: f64,
    alpha: [u8; LOOKUP_LEN],
}

impl ShadowShape {
    fn new(outline: RoundedRect, scale: f64) -> Self {
        Self {
            outline: RoundedRect {
                center_y: outline.center_y + OFFSET_Y * scale,
                ..outline
            },
            sigma: SIGMA * scale,
            // 先把高斯尾积分量化到 alpha，逐像素只做距离与查表。
            alpha: std::array::from_fn(|index| {
                let distance = index as f64 / SAMPLES_PER_SIGMA as f64 - CUTOFF_SIGMAS as f64;
                (OPACITY * 255.0 * gaussian_tail(distance)).round() as u8
            }),
        }
    }

    fn alpha_at(&self, x: f64, y: f64) -> u8 {
        let normalized = self.outline.distance(x, y) / self.sigma;
        if normalized >= CUTOFF_SIGMAS as f64 {
            return 0;
        }
        let index = ((normalized.max(-(CUTOFF_SIGMAS as f64)) + CUTOFF_SIGMAS as f64)
            * SAMPLES_PER_SIGMA as f64)
            .round() as usize;
        self.alpha[index.min(LOOKUP_LEN - 1)]
    }
}

fn gaussian_tail(value: f64) -> f64 {
    // 正态分布尾积分近似对应模糊后的实心轮廓，边界覆盖率为一半。
    let magnitude = value.abs();
    let t = 1.0 / (1.0 + 0.231_641_9 * magnitude);
    let polynomial = t
        * (0.319_381_530
            + t * (-0.356_563_782
                + t * (1.781_477_937 + t * (-1.821_255_978 + t * 1.330_274_429))));
    let tail = (-0.5 * magnitude * magnitude).exp() / (2.0 * PI).sqrt() * polynomial;
    if value < 0.0 {
        1.0 - tail
    } else {
        tail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_at(raster: &ShadowRaster, x: i32, y: i32) -> u8 {
        raster.bgra[((y * raster.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn the_rounded_owner_body_stays_transparent() {
        for (width, height, scale) in [(101, 73, 1.5), (320, 200, 1.0), (1, 1, 1.0), (10, 3, 2.0)] {
            let raster = rasterize(width, height, scale, [0; 4]).unwrap();
            let outline = RoundedRect::new(width, height, raster.padding, f64::from(scale));
            for y in raster.padding..raster.padding + height {
                for x in raster.padding..raster.padding + width {
                    if outline.distance(f64::from(x) + 0.5, f64::from(y) + 0.5) <= -FRAC_1_SQRT_2 {
                        let offset = ((y * raster.width + x) * 4) as usize;
                        assert_eq!(&raster.bgra[offset..offset + 4], &[0, 0, 0, 0]);
                    }
                }
            }
        }
    }

    #[test]
    fn shadow_continues_into_all_four_native_corner_cutouts() {
        for scale in [0.75, 1.0, 1.25, 2.0] {
            let raster = rasterize(120, 80, scale, [0; 4]).unwrap();
            let left = raster.padding;
            let right = raster.width - raster.padding - 1;
            let top = raster.padding;
            let bottom = raster.height - raster.padding - 1;
            for (x, y, adjacent_x) in [
                (left, top, left - 1),
                (right, top, right + 1),
                (left, bottom, left - 1),
                (right, bottom, right + 1),
            ] {
                let corner = alpha_at(&raster, x, y);
                assert!(corner > 0, "原生圆角外不应留下矩形透明断口");
                assert!(corner.abs_diff(alpha_at(&raster, adjacent_x, y)) <= 2);
            }
        }
    }

    #[test]
    fn the_shadow_is_horizontally_symmetric_at_fractional_dpi() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let raster = rasterize(79, 53, scale, [0; 4]).unwrap();
            for y in 0..raster.height {
                for x in 0..raster.width / 2 {
                    assert_eq!(
                        alpha_at(&raster, x, y),
                        alpha_at(&raster, raster.width - 1 - x, y),
                        "左右投影不对称: scale={scale}, x={x}, y={y}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_downward_offset_makes_the_bottom_shadow_stronger() {
        let raster = rasterize(160, 96, 1.0, [0; 4]).unwrap();
        let center_x = raster.width / 2;
        let top: u32 = (0..raster.padding)
            .map(|y| u32::from(alpha_at(&raster, center_x, y)))
            .sum();
        let bottom: u32 = (raster.padding + 96..raster.height)
            .map(|y| u32::from(alpha_at(&raster, center_x, y)))
            .sum();
        assert!(top > 0);
        assert!(bottom > top);
        assert!(
            alpha_at(&raster, center_x, raster.padding + 96)
                > alpha_at(&raster, center_x, raster.padding - 1)
        );
    }

    #[test]
    fn one_black_layer_never_exceeds_eight_percent_opacity() {
        let raster = rasterize(120, 80, 1.5, [0; 4]).unwrap();
        let mut visible = false;
        for pixel in raster.bgra.as_chunks::<4>().0 {
            assert_eq!(&pixel[..3], &[0, 0, 0]);
            assert!(f64::from(pixel[3]) / 255.0 <= 0.08);
            visible |= pixel[3] != 0;
        }
        assert!(visible);
    }

    #[test]
    fn dpi_scales_the_blur_offset_radius_and_padding_together() {
        let normal = rasterize(100, 80, 1.0, [0; 4]).unwrap();
        let doubled = rasterize(200, 160, 2.0, [0; 4]).unwrap();
        assert_eq!(doubled.padding, normal.padding * 2);
        assert_eq!(doubled.width, normal.width * 2);
        assert_eq!(doubled.height, normal.height * 2);
        for y in 0..normal.height {
            for x in 0..normal.width {
                let samples = [
                    alpha_at(&doubled, x * 2, y * 2),
                    alpha_at(&doubled, x * 2 + 1, y * 2),
                    alpha_at(&doubled, x * 2, y * 2 + 1),
                    alpha_at(&doubled, x * 2 + 1, y * 2 + 1),
                ];
                let average = samples.into_iter().map(f64::from).sum::<f64>() / 4.0;
                assert!(
                    (f64::from(alpha_at(&normal, x, y)) - average).abs() <= 1.0,
                    "DPI 缩放改变投影轮廓: x={x}, y={y}"
                );
            }
        }
    }

    #[test]
    fn visible_shadow_fades_before_the_canvas_boundary() {
        for scale in [0.75, 1.0, 1.25, 2.0, 4.0] {
            let raster = rasterize(120, 90, scale, [0; 4]).unwrap();
            let mut visible = false;
            for y in 0..raster.height {
                for x in 0..raster.width {
                    if alpha_at(&raster, x, y) != 0 {
                        visible = true;
                        assert!(x >= 2 && x < raster.width - 2);
                        assert!(y >= 2 && y < raster.height - 2);
                    }
                }
            }
            assert!(visible);
        }
    }

    #[test]
    fn malformed_dimensions_and_allocation_overflow_are_rejected() {
        for (width, height) in [
            (0, 100),
            (100, 0),
            (-1, 100),
            (100, -1),
            (i32::MAX, 10),
            (10, i32::MAX),
            (50_000, 50_000),
        ] {
            assert!(rasterize(width, height, 1.0, [0; 4]).is_none());
        }
        for scale in [
            0.0,
            -1.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
        ] {
            assert!(rasterize(100, 80, scale, [0; 4]).is_none());
        }
    }

    #[test]
    fn the_border_uses_premultiplied_bgra_inside_the_rounded_outline() {
        let raster = rasterize(120, 80, 1.0, [200, 100, 50, 40]).unwrap();
        let center_x = raster.width / 2;
        let offset = ((raster.padding * raster.width + center_x) * 4) as usize;
        assert_eq!(&raster.bgra[offset..offset + 4], &[8, 16, 31, 40]);
        let corner_offset = ((raster.padding * raster.width + raster.padding) * 4) as usize;
        assert_eq!(&raster.bgra[corner_offset..corner_offset + 3], &[0, 0, 0]);
        assert!(raster.bgra[corner_offset + 3] > 0);
        for y in raster.padding + 1..raster.padding + 79 {
            assert_eq!(alpha_at(&raster, center_x, y), 0);
        }
        let outline = RoundedRect::new(120, 80, raster.padding, 1.0);
        for y in raster.padding..raster.padding + 80 {
            for x in raster.padding..raster.padding + 120 {
                if outline.distance(f64::from(x) + 0.5, f64::from(y) + 0.5)
                    < -BORDER_WIDTH_PX - FRAC_1_SQRT_2
                {
                    assert_eq!(alpha_at(&raster, x, y), 0);
                }
            }
        }
    }

    #[test]
    fn enabling_the_border_preserves_the_outer_shadow() {
        let plain = rasterize(100, 80, 1.0, [0; 4]).unwrap();
        let bordered = rasterize(100, 80, 1.0, [255, 255, 255, 41]).unwrap();
        let outline = RoundedRect::new(100, 80, plain.padding, 1.0);
        for y in 0..plain.height {
            for x in 0..plain.width {
                if outline.distance(f64::from(x) + 0.5, f64::from(y) + 0.5) >= FRAC_1_SQRT_2 {
                    let offset = ((y * plain.width + x) * 4) as usize;
                    assert_eq!(
                        &plain.bgra[offset..offset + 4],
                        &bordered.bgra[offset..offset + 4]
                    );
                }
            }
        }
    }
}
