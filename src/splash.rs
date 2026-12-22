//! 应用启动时的纯 Logo 哑光微光开场动画。
//!
//! 在主窗口首次绘制时播放约 0.84 秒的一次性过场：居中呈现 Aster 哑光单色矢量标志，
//! 伴随轻微抬升与缩放浮现；一道宽幅柔灰哑光斜波沿标志表面从左下平顺掠向右上，
//! 保持轮廓实色克制而不发白刺眼，短暂定格后柔和淡出并卸载。
//! 开启系统“减少动态效果”时直接跳过，不挂载遮罩也不续帧。

mod contour;

use std::f32::consts::{FRAC_PI_2, PI};
use std::time::{Duration, Instant};

use gpui::*;

use crate::theme;

/// 启动开场总时长：约 0.84 秒，轻快收尾不拖慢启动体验。
pub(crate) const TOTAL_DURATION: Duration = Duration::from_millis(840);
const ENTER_MS: f32 = 180.;
const SWEEP_START_MS: f32 = 110.;
const SWEEP_DURATION_MS: f32 = 490.;
const EXIT_START_MS: f32 = 640.;
const EXIT_LOGO_MS: f32 = 175.;
const EXIT_BACKDROP_MS: f32 = 200.;

/// 开场标志布局边长；轮廓已归一化到 [0, 1]，可见墨迹约 77×46px。
const LOGO_SIZE: f32 = 88.;
const ENTER_SCALE_FROM: f32 = 0.95;
const EXIT_SCALE_TO: f32 = 1.022;
const ENTER_LIFT_PX: f32 = 2.0;
const EXIT_LIFT_PX: f32 = 1.5;

/// 哑光斜波方向（约 34° 从左下掠向右上），`LOGO_CONTOUR` 在该轴上的投影范围为 `[-0.35, 0.42]`。
const SWEEP_DX: f32 = 0.8290;
const SWEEP_DY: f32 = -0.5592;
const SHEEN_HALF_W: f32 = 0.21;
const SWEEP_START_U: f32 = -0.58;
const SWEEP_END_U: f32 = 0.64;
/// 嵌套余弦钟形层数：相邻层增量透明度极小，呈现无色阶、无硬边的哑光柔光带。
const SHEEN_LAYERS: usize = 16;

/// 嵌套第二轮 deferred 优先级：压过主内容浮层与跨界调宽柄，仍低于系统弹层(100)与提示(200)。
const SPLASH_PRIORITY: usize = 50;

/// 单帧开场采样结果，纯数学派生，与 GPUI 元素树解耦以便单测守住节奏。
#[derive(Clone, Copy, Debug, PartialEq)]
struct SplashSample {
    visible: bool,
    backdrop_opacity: f32,
    logo_opacity: f32,
    scale: f32,
    y_offset: f32,
    /// 哑光斜波中心沿扫描轴的投影坐标 `u`。
    sweep_u: f32,
    /// 哑光斜波整体包络强度 `[0, 1]`。
    sweep_strength: f32,
}

impl SplashSample {
    const HIDDEN: Self = Self {
        visible: false,
        backdrop_opacity: 0.,
        logo_opacity: 0.,
        scale: 1.,
        y_offset: 0.,
        sweep_u: SWEEP_END_U,
        sweep_strength: 0.,
    };
}

fn ease_out_cubic(t: f32) -> f32 {
    let c = t.clamp(0., 1.);
    1. - (1. - c).powi(3)
}

fn ease_in_out_sine(t: f32) -> f32 {
    let c = t.clamp(0., 1.);
    -(PI * c).cos() * 0.5 + 0.5
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// 按已播放时长采样开场各视觉通道；超过总时长返回隐藏态。
fn sample_at(elapsed: Duration) -> SplashSample {
    let total_ms = TOTAL_DURATION.as_secs_f32() * 1000.;
    let ms = elapsed.as_secs_f32() * 1000.;
    if ms >= total_ms {
        return SplashSample::HIDDEN;
    }

    let enter = ease_out_cubic(ms / ENTER_MS);
    let sweep_raw = ((ms - SWEEP_START_MS) / SWEEP_DURATION_MS).clamp(0., 1.);
    let sweep_u = SWEEP_START_U + (SWEEP_END_U - SWEEP_START_U) * ease_in_out_sine(sweep_raw);
    let sweep_strength = if (SWEEP_START_MS..=SWEEP_START_MS + SWEEP_DURATION_MS).contains(&ms) {
        smoothstep(0.0, 0.14, sweep_raw) * smoothstep(1.0, 0.86, sweep_raw)
    } else {
        0.
    };

    let (backdrop_opacity, logo_opacity, scale, y_offset) = if ms < EXIT_START_MS {
        (
            1.,
            enter,
            ENTER_SCALE_FROM + (1. - ENTER_SCALE_FROM) * enter,
            ENTER_LIFT_PX * (1. - enter),
        )
    } else {
        let exit_elapsed = ms - EXIT_START_MS;
        let backdrop_exit = ease_out_cubic(exit_elapsed / EXIT_BACKDROP_MS);
        let logo_exit = ease_out_cubic(exit_elapsed / EXIT_LOGO_MS);
        (
            1. - backdrop_exit,
            (enter * (1. - logo_exit)).clamp(0., 1.),
            1. + (EXIT_SCALE_TO - 1.) * backdrop_exit,
            -EXIT_LIFT_PX * logo_exit,
        )
    };

    SplashSample {
        visible: true,
        backdrop_opacity,
        logo_opacity,
        scale,
        y_offset,
        sweep_u,
        sweep_strength,
    }
}

/// Sutherland-Hodgman 半平面裁切：保留满足 `keep_ge ? dot(p, d) >= bound : dot(p, d) <= bound` 的区域。
fn clip_half_plane(poly: &[(f32, f32)], bound: f32, keep_ge: bool) -> Vec<(f32, f32)> {
    if poly.is_empty() {
        return Vec::new();
    }
    let proj = |(x, y): (f32, f32)| x * SWEEP_DX + y * SWEEP_DY;
    let inside = |u: f32| if keep_ge { u >= bound } else { u <= bound };

    let mut out = Vec::with_capacity(poly.len() + 2);
    let mut prev = *poly.last().unwrap();
    let mut prev_u = proj(prev);
    let mut prev_in = inside(prev_u);

    for &curr in poly {
        let curr_u = proj(curr);
        let curr_in = inside(curr_u);
        if curr_in != prev_in {
            let denom = curr_u - prev_u;
            let t = if denom.abs() <= 1e-6 {
                0.
            } else {
                ((bound - prev_u) / denom).clamp(0., 1.)
            };
            out.push((
                prev.0 + (curr.0 - prev.0) * t,
                prev.1 + (curr.1 - prev.1) * t,
            ));
        }
        if curr_in {
            out.push(curr);
        }
        prev = curr;
        prev_u = curr_u;
        prev_in = curr_in;
    }
    out
}

/// 将标志轮廓裁切到斜向带 `[center_u - half_w, center_u + half_w]` 内。
fn clip_band(center_u: f32, half_w: f32) -> Vec<(f32, f32)> {
    if half_w <= 1e-4 {
        return Vec::new();
    }
    let left_clipped = clip_half_plane(contour::LOGO_CONTOUR, center_u - half_w, true);
    if left_clipped.len() < 3 {
        return Vec::new();
    }
    clip_half_plane(&left_clipped, center_u + half_w, false)
}

/// 将归一化轮廓点集转换为窗口坐标系下的填充矢量路径。
fn build_path(
    points: &[(f32, f32)],
    origin: Point<Pixels>,
    size: f32,
    scale: f32,
    y_offset: f32,
) -> Option<Path> {
    let &(x0, y0) = points.first()?;
    if points.len() < 3 {
        return None;
    }
    let to_window = |(u, v): (f32, f32)| {
        let sx = 0.5 + (u - 0.5) * scale;
        let sy = 0.5 + (v - 0.5) * scale;
        point(
            origin.x + px(sx * size),
            origin.y + px(sy * size + y_offset),
        )
    };
    let mut builder = PathBuilder::fill();
    builder.move_to(to_window((x0, y0)));
    for &p in &points[1..] {
        builder.line_to(to_window(p));
    }
    builder.close();
    builder.build().ok()
}

fn hex_to_rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.,
        ((hex >> 8) & 0xFF) as f32 / 255.,
        (hex & 0xFF) as f32 / 255.,
    ]
}

fn lerp_rgb(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let c = t.clamp(0., 1.);
    [
        a[0] + (b[0] - a[0]) * c,
        a[1] + (b[1] - a[1]) * c,
        a[2] + (b[2] - a[2]) * c,
    ]
}

fn step_alpha(prev_a: f32, next_a: f32) -> f32 {
    let room = (1. - prev_a).max(1e-4);
    ((next_a - prev_a) / room).clamp(0., 1.)
}

/// 用严格嵌套的余弦钟形斜带绘制哑光微光：外宽内窄、无接缝、无硬边。
fn paint_matte_sheen(
    window: &mut Window,
    origin: Point<Pixels>,
    size: f32,
    sample: SplashSample,
    colors: &'static theme::Palette,
) {
    if sample.sweep_strength <= 0.004 || sample.logo_opacity <= 0.004 {
        return;
    }
    let outer_rgb = hex_to_rgb(colors.splash_sheen_outer);
    let core_rgb = hex_to_rgb(colors.splash_sheen_core);
    let max_alpha = colors.splash_sheen_max_alpha;

    let mut prev_a = 0_f32;
    for i in 0..SHEEN_LAYERS {
        let frac = (i as f32 + 0.5) / SHEEN_LAYERS as f32;
        let level = frac.powf(1.25);
        // 由 `cos^2(pi/2 * d / W) = level` 反解对应等亮半宽，过渡呈平滑钟形。
        let half_w = SHEEN_HALF_W * (level.sqrt().clamp(0., 1.).acos() / FRAC_PI_2);
        let band = clip_band(sample.sweep_u, half_w);
        if band.len() < 3 {
            break;
        }
        let target_a = (level * max_alpha * sample.sweep_strength).clamp(0., max_alpha);
        let delta_a = step_alpha(prev_a, target_a);
        if delta_a <= 0.002 {
            continue;
        }
        let c = lerp_rgb(outer_rgb, core_rgb, frac);
        if let Some(path) = build_path(&band, origin, size, sample.scale, sample.y_offset) {
            window.paint_path(
                path,
                Rgba {
                    r: c[0],
                    g: c[1],
                    b: c[2],
                    a: (delta_a * sample.logo_opacity).clamp(0., 1.),
                },
            );
            prev_a = target_a;
        }
    }
}

/// 主窗口持有的启动开场状态。
///
/// 起点锚定在首次绘制而非构造瞬间，避免窗口创建与管线预热吃掉前段动画。
pub struct Splash {
    started_at: Option<Instant>,
    finished: bool,
}

impl Splash {
    pub fn new(cx: &App) -> Self {
        Self {
            started_at: None,
            finished: cx.reduce_motion(),
        }
    }

    /// 开场是否仍覆盖窗口；超过总时长或开启减少动态效果即视为结束，不依赖下一次渲染兜底。
    pub fn is_active(&self, cx: &App) -> bool {
        if self.finished || cx.reduce_motion() {
            return false;
        }
        let Some(started_at) = self.started_at else {
            return true;
        };
        cx.background_executor()
            .now()
            .saturating_duration_since(started_at)
            < TOTAL_DURATION
    }

    /// 推进一帧并在动画未结束时返回覆盖整窗的开场元素。
    pub fn render(
        &mut self,
        colors: &'static theme::Palette,
        window: &mut Window,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.finished || cx.reduce_motion() {
            self.finished = true;
            return None;
        }

        let now = cx.background_executor().now();
        let started_at = *self.started_at.get_or_insert(now);
        let sample = sample_at(now.saturating_duration_since(started_at));
        if !sample.visible {
            self.finished = true;
            return None;
        }

        window.request_animation_frame();
        Some(render_overlay(sample, colors))
    }
}

fn render_overlay(sample: SplashSample, colors: &'static theme::Palette) -> AnyElement {
    let base_ink = rgb(colors.splash_logo_base);

    let logo_canvas = canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let size = f32::from(bounds.size.width).min(f32::from(bounds.size.height));
            if let Some(base_path) = build_path(
                contour::LOGO_CONTOUR,
                bounds.origin,
                size,
                sample.scale,
                sample.y_offset,
            ) {
                window.paint_path(base_path, base_ink.opacity(sample.logo_opacity));
            }
            paint_matte_sheen(window, bounds.origin, size, sample, colors);
        },
    )
    .size(px(LOGO_SIZE))
    .flex_none();

    let overlay = div()
        .id("startup-splash")
        .debug_selector(|| "startup-splash".into())
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(colors.content_bg).opacity(sample.backdrop_opacity))
        .occlude()
        .child(logo_canvas);

    // 双层 deferred 推入第二轮 prepaint，确保绘制与命中均覆盖主内容浮层与跨界调宽柄。
    deferred(deferred(overlay).with_priority(SPLASH_PRIORITY)).into_any_element()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{
        point, px, size, AppContext as _, Context, IntoElement, ParentElement as _, Render,
        Styled as _, Window,
    };
    use gpui_component::Root;

    use super::{
        build_path, clip_band, contour, sample_at, step_alpha, Splash, LOGO_SIZE, SHEEN_HALF_W,
        SWEEP_END_U, SWEEP_START_U, TOTAL_DURATION,
    };
    use crate::theme;

    #[test]
    fn matte_sheen_clips_cleanly_across_logo_and_converges_alpha() {
        assert!(contour::LOGO_CONTOUR.len() >= 60);

        // 扫过标志主体时能裁出有效矢量带，起止边界之外不产生残留多边形。
        let mid_band = clip_band(0.05, SHEEN_HALF_W);
        assert!(mid_band.len() >= 6);
        assert!(build_path(&mid_band, point(px(0.), px(0.)), LOGO_SIZE, 1., 0.).is_some());
        assert!(clip_band(SWEEP_START_U - 0.1, SHEEN_HALF_W * 0.5).is_empty());
        assert!(clip_band(SWEEP_END_U + 0.1, SHEEN_HALF_W * 0.5).is_empty());

        // 嵌套半透明层逐层叠加后精确收敛到目标覆盖率。
        for max_a in [
            theme::LIGHT.splash_sheen_max_alpha,
            theme::DARK.splash_sheen_max_alpha,
        ] {
            let mut acc = 0_f32;
            let mut prev = 0_f32;
            for step in 1..=8 {
                let target = max_a * (step as f32 / 8.);
                let da = step_alpha(prev, target);
                acc = acc + da * (1. - acc);
                assert!((acc - target).abs() < 1e-4);
                prev = target;
            }
        }
    }

    #[test]
    fn splash_timeline_sweeps_monotonically_then_dissolves() {
        let start = sample_at(Duration::ZERO);
        assert!(start.visible);
        assert_eq!(start.backdrop_opacity, 1.);
        assert!(start.scale < 1.);
        assert!(start.y_offset > 0.);
        assert_eq!(start.sweep_strength, 0.);

        let mut prev_u = f32::NEG_INFINITY;
        let mut peak_strength = 0_f32;
        for ms in (120..=590).step_by(20) {
            let s = sample_at(Duration::from_millis(ms));
            assert!(s.visible);
            assert!(
                s.sweep_u >= prev_u,
                "t={ms}ms 扫描位置回退: {} < {prev_u}",
                s.sweep_u
            );
            prev_u = s.sweep_u;
            peak_strength = peak_strength.max(s.sweep_strength);
        }
        assert!(peak_strength > 0.99, "中段哑光微光应达到完整包络强度");

        let hold = sample_at(Duration::from_millis(620));
        assert!(hold.visible);
        assert_eq!(hold.logo_opacity, 1.);
        assert_eq!(hold.backdrop_opacity, 1.);
        assert_eq!(hold.scale, 1.);
        assert_eq!(hold.y_offset, 0.);
        assert_eq!(hold.sweep_strength, 0.);

        let exit = sample_at(Duration::from_millis(740));
        assert!(exit.visible);
        assert!(exit.backdrop_opacity > 0. && exit.backdrop_opacity < 1.);
        assert!(exit.logo_opacity < exit.backdrop_opacity);
        assert!(exit.scale > 1.);
        assert!(exit.y_offset < 0.);

        let done = sample_at(TOTAL_DURATION);
        assert!(!done.visible);
        assert_eq!(done.backdrop_opacity, 0.);
    }

    struct SplashHost {
        splash: Splash,
    }

    impl Render for SplashHost {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let colors = theme::colors(cx);
            let splash = self.splash.render(colors, window, cx);
            gpui::div().size_full().relative().children(splash)
        }
    }

    #[gpui::test]
    fn splash_plays_to_completion_then_unmounts_and_stops_requesting_frames(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            gpui_component::init(cx);
            theme::apply(gpui_component::ThemeMode::Light, cx);
            cx.set_reduce_motion(false);
        });
        let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
            let view = cx.new(|cx| SplashHost {
                splash: Splash::new(cx),
            });
            Root::new(view, window, cx)
        });
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));

        let splash_bounds = visual
            .debug_bounds("startup-splash")
            .expect("开场首帧应挂载覆盖层");
        assert_eq!(splash_bounds.size, size(px(1200.), px(800.)));

        visual
            .dispatcher
            .scheduler()
            .clock()
            .advance(Duration::from_millis(320));
        assert!(
            visual.update(|window, cx| window.simulate_next_frame(cx)) > 0,
            "开场播放期间应持续请求动画帧"
        );
        assert!(visual.debug_bounds("startup-splash").is_some());

        visual
            .dispatcher
            .scheduler()
            .clock()
            .advance(TOTAL_DURATION);
        visual.update(|window, cx| window.simulate_next_frame(cx));
        assert!(
            visual.debug_bounds("startup-splash").is_none(),
            "开场结束后应彻底卸载覆盖层"
        );
        assert_eq!(
            visual.update(|window, cx| window.simulate_next_frame(cx)),
            0,
            "开场结束后不得继续空转动画帧"
        );
    }

    #[gpui::test]
    fn splash_skips_immediately_when_reduce_motion_is_enabled(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            theme::apply(gpui_component::ThemeMode::Light, cx);
            cx.set_reduce_motion(true);
        });
        let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
            let view = cx.new(|cx| SplashHost {
                splash: Splash::new(cx),
            });
            Root::new(view, window, cx)
        });
        let mut visual = gpui::VisualTestContext::from_window(window.into(), cx);
        visual.update(|window, cx| window.draw(cx).clear(cx));

        assert!(
            visual.debug_bounds("startup-splash").is_none(),
            "减少动态效果时应直接跳过启动开场"
        );
        assert_eq!(
            visual.update(|window, cx| window.simulate_next_frame(cx)),
            0,
            "跳过开场时不应请求动画帧"
        );
    }
}
