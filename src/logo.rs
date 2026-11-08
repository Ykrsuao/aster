//! 枝叶与小丘标志:静态双色展示与分层生长动效。

use gpui::*;
use std::time::Duration;

use crate::{assets, theme};

/// 固定画布为 5:3,从高度派生宽度,避免两处品牌展示各自拉伸图形。
pub(crate) const fn width(height: f32) -> f32 {
    height / 3. * 5.
}

/// GPUI 的 SVG 只取覆盖率,双色必须分层上色;两层填满同一个盒子才能精确重合。
pub(crate) fn mark(height: f32, colors: &theme::Palette) -> Div {
    mark_box(height)
        .child(
            svg()
                .path(assets::LOGO)
                .size_full()
                .text_color(rgb(colors.logo_ink)),
        )
        .child(
            div().absolute().inset_0().child(
                svg()
                    .path(assets::LOGO_ACCENT)
                    .size_full()
                    .text_color(rgb(colors.logo_accent_ink)),
            ),
        )
}

/// 小丘常驻,枝干先抽长、叶片分批展开、小果最后出现;完整形态停留后淡出重长。
/// 所有变换只参与绘制,字标的尺寸和间距不跟着植物的生长变化。
pub(crate) fn growing_mark(height: f32, colors: &theme::Palette) -> Div {
    let (ink, accent) = (colors.logo_ink, colors.logo_accent_ink);
    mark_box(height).child(div().relative().size_full().with_animation(
        "wordmark-logo-grow",
        // 跟随窗口刷新,避免后台定时器与显示帧叠加出不均匀间隔。
        // 减少动态效果时绘制完整原图,不续订帧。
        Animation::new(GROWTH_CYCLE).repeat(),
        move |frame, delta| {
            frame.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        paint_growth(bounds, delta, ink, accent, window, cx);
                    },
                )
                .size_full(),
            )
        },
    ))
}

const GROWTH_CYCLE: Duration = Duration::from_secs(8);
const MATURE_AT: f32 = 3.25;
const FADE_AT: f32 = 6.8;

/// 每一阶段的首尾速度都为零,展开与停留之间没有突然停顿。
fn stage(seconds: f32, start: f32, end: f32) -> f32 {
    let t = ((seconds - start) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 支点采用原 SVG 的 450×270 坐标,缩放窗口时仍落在同一片叶子的根部。
fn around_anchor(
    bounds: Bounds<Pixels>,
    anchor: (f32, f32),
    scale: Size<f32>,
    angle: f32,
    window: &Window,
) -> TransformationMatrix {
    let anchor = bounds.origin
        + point(
            bounds.size.width * (anchor.0 / 450.),
            bounds.size.height * (anchor.1 / 270.),
        );
    TransformationMatrix::unit()
        .translate(anchor.scale(window.scale_factor()))
        .rotate(radians(angle))
        .scale(scale)
        .translate(anchor.scale(-window.scale_factor()))
}

fn paint_growth(
    bounds: Bounds<Pixels>,
    delta: f32,
    ink: u32,
    accent: u32,
    window: &mut Window,
    cx: &mut App,
) {
    let ink: Hsla = rgb(ink).into();
    let accent: Hsla = rgb(accent).into();
    let identity = TransformationMatrix::unit();
    let seconds = delta * GROWTH_CYCLE.as_secs_f32();
    // 成熟停留时直接画原图,避免独立栅格化的裁切边缘留下细缝。
    if cx.reduce_motion() || (MATURE_AT..=FADE_AT).contains(&seconds) {
        paint_layer(bounds, assets::LOGO, ink, identity, window, cx);
        paint_layer(bounds, assets::LOGO_ACCENT, accent, identity, window, cx);
        return;
    }

    let visibility = 1. - stage(seconds, FADE_AT, 7.6);
    paint_layer(bounds, assets::LOGO_GROUND, ink, identity, window, cx);
    let stem = stage(seconds, 0.2, 1.8);
    if stem == 0. || visibility == 0. {
        return;
    }
    // 叶片和小果继承枝干的变换,在枝条抽长的同时展开。
    let plant = around_anchor(
        bounds,
        (378., 211.),
        size(0.55 + 0.45 * stem, stem),
        0.,
        window,
    );
    let ink = ink.opacity(visibility);
    paint_layer(bounds, assets::LOGO_STEM, ink, plant, window, cx);
    for (path, anchor, start, end, lean) in [
        (assets::LOGO_LEAVES_NEAR, (325., 112.), 0.8, 2., -0.35),
        (assets::LOGO_LEAVES_FAR, (200., 118.), 1.5, 2.7, 0.3),
        (assets::LOGO_ACCENT, (179., 165.), 2.6, MATURE_AT, 0.),
    ] {
        let progress = stage(seconds, start, end);
        if progress == 0. {
            continue;
        }
        let unfolding = around_anchor(
            bounds,
            anchor,
            size(progress, progress),
            lean * (1. - progress),
            window,
        );
        let color = if path == assets::LOGO_ACCENT {
            accent.opacity(visibility)
        } else {
            ink
        };
        paint_layer(bounds, path, color, plant.compose(unfolding), window, cx);
    }
}

fn paint_layer(
    bounds: Bounds<Pixels>,
    path: &'static str,
    color: Hsla,
    transform: TransformationMatrix,
    window: &mut Window,
    cx: &mut App,
) {
    if let Err(error) = window.paint_svg(bounds, path.into(), None, transform, color, cx) {
        eprintln!("Logo 图层绘制失败({path}):{error}");
    }
}

fn mark_box(height: f32) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .w(px(width(height)))
        .h(px(height))
}
