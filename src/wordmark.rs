//! 输入卡上方的品牌组合：336 颗精确 3px 正交矩阵细圆点动画居中在上，问候语在下。

mod dots;

use std::time::Instant;

use gpui::*;
use gpui_component::{v_flex, GlobalState, WindowExt as _};

use crate::theme;

/// 问候语沿用应用界面字体直接渲染，不转成路径画进 SVG，以保持小字抗锯齿清晰。
const MOTTO: &str = "欢迎回来，接着忙还是开新活？";
const MOTTO_SIZE: f32 = 22.;
const MOTTO_LINE_H: f32 = 30.;

/// 点阵标志的布局盒与精确 3px 正交矩阵尺寸：圆心落在整像素 `.0` 上，
/// 使约 2px 细圆点对称覆盖 2×2 像素、相邻圆点之间保留 1px 纯白净距而不粘连成网格。
pub(crate) const LOGO_W: f32 = 120.;
pub(crate) const LOGO_H: f32 = 72.;
const MARK_W: f32 = 111.;
const MARK_H: f32 = 66.;
const ORIGIN_X: f32 = 4.;
const ORIGIN_Y: f32 = 3.;
const MAX_RADIUS: f32 = 1.0;
const HOVER_RADIUS: f32 = 24.;
const HOVER_PUSH: f32 = 0.9;
const HOVER_PAD: f32 = 10.;

const GAP: f32 = 40.;
#[cfg(test)]
pub(crate) const WORDMARK_H: f32 = LOGO_H + GAP + MOTTO_LINE_H;

/// 点阵时钟与指针衰减状态，借窗口 keyed state 存活，切离 Work 页或窗口失焦即停帧不空转。
struct DotClock {
    elapsed: f32,
    last_frame: Instant,
    pointer_active: f32,
    last_pointer: Point<f32>,
}

impl DotClock {
    fn new(now: Instant) -> Self {
        Self {
            elapsed: 0.,
            last_frame: now,
            pointer_active: 0.,
            last_pointer: point(LOGO_W / 2., LOGO_H / 2.),
        }
    }

    /// 推进一帧并返回 `(elapsed_secs, pointer_active, last_pointer)`。
    /// 减少动态效果时定格在标准静帧；窗口失焦时暂停在当前相位并清零指针互动，避免后台空转与残留偏移。
    fn step(
        &mut self,
        now: Instant,
        hovered_local: Option<Point<f32>>,
        reduce_motion: bool,
        window_active: bool,
    ) -> (f32, f32, Point<f32>) {
        if reduce_motion {
            self.last_frame = now;
            self.pointer_active = 0.;
            return (0., 0., self.last_pointer);
        }
        if !window_active {
            self.last_frame = now;
            self.pointer_active = 0.;
            return (self.elapsed, 0., self.last_pointer);
        }
        let dt = now
            .saturating_duration_since(self.last_frame)
            .as_secs_f32()
            .clamp(0., 0.05);
        self.last_frame = now;
        self.elapsed += dt;
        let target = if let Some(pos) = hovered_local {
            self.last_pointer = pos;
            1.
        } else {
            0.
        };
        let blend = 1. - (-dt * 6.).exp();
        self.pointer_active += (target - self.pointer_active) * blend;
        if self.pointer_active < 0.001 && target == 0. {
            self.pointer_active = 0.;
        }
        (self.elapsed, self.pointer_active, self.last_pointer)
    }
}

#[derive(Clone, Copy, Debug)]
struct DotSample {
    x: f32,
    y: f32,
    radius: f32,
    alpha: f32,
}

/// 纯数学采样单颗圆点在时刻 `t` 与可选指针影响下的局部位置、半径和透明度。
fn sample_dot(dot: [f32; 4], t: f32, pointer: Option<(Point<f32>, f32)>) -> DotSample {
    let [u, v, cov, lum] = dot;
    let grad_t = ((lum - 0.61) / (0.92 - 0.61)).clamp(0., 1.);
    let base_alpha = 0.94 - grad_t * 0.52;
    let edge_scale = 0.62 + 0.38 * cov.sqrt();

    // 静置保持严格正交格点不上下抖动，由呼吸光波驱动细腻节奏，避免 3px 矩阵出现摩尔纹与杂乱感。
    let mut x = ORIGIN_X + u * MARK_W;
    let mut y = ORIGIN_Y + v * MARK_H;

    let wave = 0.5 + 0.5 * (u * 4.2 - t * 1.75 + v * 0.9).sin();
    let mut hover_boost = 0.;
    if let Some((cursor, active)) = pointer {
        if active > 0.01 {
            let dx = x - cursor.x;
            let dy = y - cursor.y;
            let dist = dx.hypot(dy);
            if dist < HOVER_RADIUS {
                let k = 1. - dist / HOVER_RADIUS;
                let smooth = k * k * (3. - 2. * k) * active;
                hover_boost = smooth;
                if dist > 0.001 {
                    x += (dx / dist) * smooth * HOVER_PUSH;
                    y += (dy / dist) * smooth * HOVER_PUSH;
                }
            }
        }
    }

    let radius = MAX_RADIUS * edge_scale * (0.82 + 0.18 * wave + 0.08 * hover_boost);
    let alpha = (base_alpha * (0.58 + 0.42 * cov) * (0.76 + 0.26 * wave + 0.14 * hover_boost))
        .clamp(0., 0.98);
    DotSample {
        x,
        y,
        radius,
        alpha,
    }
}

const UNIT_CIRCLE: [(f32, f32); 16] = [
    (1.0, 0.0),
    (0.923_879_5, 0.382_683_43),
    (0.707_106_77, 0.707_106_77),
    (0.382_683_43, 0.923_879_5),
    (0.0, 1.0),
    (-0.382_683_43, 0.923_879_5),
    (-0.707_106_77, 0.707_106_77),
    (-0.923_879_5, 0.382_683_43),
    (-1.0, 0.0),
    (-0.923_879_5, -0.382_683_43),
    (-0.707_106_77, -0.707_106_77),
    (-0.382_683_43, -0.923_879_5),
    (0.0, -1.0),
    (0.382_683_43, -0.923_879_5),
    (0.707_106_77, -0.707_106_77),
    (0.923_879_5, -0.382_683_43),
];

/// 用子像素矢量路径绘制单颗圆点，避免 `paint_quad` 在 100% 缩放下向整像素吸附成方格。
fn dot_path(cx: Pixels, cy: Pixels, radius: f32) -> Option<Path> {
    let mut builder = PathBuilder::fill();
    let (ux0, uy0) = UNIT_CIRCLE[0];
    builder.move_to(point(cx + px(ux0 * radius), cy + px(uy0 * radius)));
    for &(ux, uy) in &UNIT_CIRCLE[1..] {
        builder.line_to(point(cx + px(ux * radius), cy + px(uy * radius)));
    }
    builder.close();
    builder.build().ok()
}

pub fn wordmark(colors: &theme::Palette, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let clock = window.use_keyed_state("aster-wordmark-dot-clock", cx, |window, cx| {
        // 失焦暂停后不依赖隐式重绘机制，重新激活时显式刷新以恢复动画。
        cx.observe_window_activation(window, |_, window, _| {
            if window.is_window_active() {
                window.refresh();
            }
        })
        .detach();
        DotClock::new(cx.background_executor().now())
    });
    let dot_ink = rgb(colors.wordmark_dot_ink);

    div().flex().w_full().justify_center().child(
        v_flex()
            // 测试要量它与输入卡的净距和对齐(见 `app/tests/input_card.rs`)。
            .debug_selector(|| "aster-wordmark".into())
            .flex_shrink_0()
            .items_center()
            .gap(px(GAP))
            .text_color(rgb(colors.wordmark_ink))
            .child(
                div()
                    .debug_selector(|| "aster-wordmark-logo".into())
                    .flex_none()
                    .w(px(LOGO_W))
                    .h(px(LOGO_H))
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, cx| {
                                let reduce_motion = cx.reduce_motion();
                                let window_active = window.is_window_active();
                                let popup_active = GlobalState::is_in_deferred_context(cx)
                                    || window.has_active_dialog(cx);
                                let hovered_local = if window_active && !popup_active {
                                    let mouse = window.mouse_position();
                                    let local_x = f32::from(mouse.x - bounds.origin.x);
                                    let local_y = f32::from(mouse.y - bounds.origin.y);
                                    let hovered = (-HOVER_PAD..=LOGO_W + HOVER_PAD)
                                        .contains(&local_x)
                                        && (-HOVER_PAD..=LOGO_H + HOVER_PAD).contains(&local_y);
                                    hovered.then_some(point(local_x, local_y))
                                } else {
                                    None
                                };
                                let now = cx.background_executor().now();
                                let (t, active, cursor) = clock.update(cx, |state, _| {
                                    state.step(now, hovered_local, reduce_motion, window_active)
                                });
                                if !reduce_motion && window_active {
                                    window.request_animation_frame();
                                }
                                let pointer = (active > 0.01).then_some((cursor, active));
                                for &dot in dots::DOTS {
                                    let sample = sample_dot(dot, t, pointer);
                                    if let Some(path) = dot_path(
                                        bounds.origin.x + px(sample.x),
                                        bounds.origin.y + px(sample.y),
                                        sample.radius,
                                    ) {
                                        window.paint_path(path, dot_ink.opacity(sample.alpha));
                                    }
                                }
                            },
                        )
                        .size_full(),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "aster-wordmark-motto".into())
                    .whitespace_nowrap()
                    .text_size(px(MOTTO_SIZE))
                    .line_height(px(MOTTO_LINE_H))
                    // 常规字重,不用粗体:粗体在真机上用户嫌难看。
                    .font_weight(FontWeight::NORMAL)
                    .child(MOTTO),
            ),
    )
}

#[cfg(test)]
mod tests {
    use super::{dot_path, dots, sample_dot, LOGO_H, LOGO_W};
    use gpui::{point, px};

    #[test]
    fn dot_matrix_preserves_bounds_top_to_bottom_gradient_and_wave_motion() {
        assert_eq!(dots::DOTS.len(), 336);
        let top = sample_dot(dots::DOTS[0], 0., None);
        let bottom = sample_dot(*dots::DOTS.last().unwrap(), 0., None);
        assert!(
            top.alpha > bottom.alpha + 0.15,
            "顶部峰点应明显深于底部柔雾端头: top={}, bottom={}",
            top.alpha,
            bottom.alpha
        );
        for &dot in dots::DOTS {
            let s = sample_dot(dot, 0., None);
            assert!(s.x - s.radius >= 0. && s.x + s.radius <= LOGO_W);
            assert!(s.y - s.radius >= 0. && s.y + s.radius <= LOGO_H);
            assert!(s.radius > 0.5 && s.alpha > 0.1 && s.alpha <= 0.98);
            assert!(
                dot_path(px(s.x), px(s.y), s.radius).is_some(),
                "每颗圆点都应生成有效子像素路径"
            );
        }
        let later = sample_dot(dots::DOTS[80], 1.2, None);
        let start = sample_dot(dots::DOTS[80], 0., None);
        assert!(
            (later.y - start.y).abs() > 0.05 || (later.radius - start.radius).abs() > 0.02,
            "时间推进后点阵星波应产生平滑变化"
        );
    }

    #[test]
    fn pointer_proximity_repels_nearby_dots_without_affecting_distant_ones() {
        let near_dot = dots::DOTS[80];
        let rest = sample_dot(near_dot, 0., None);
        let cursor = point(rest.x - 6., rest.y);
        let pushed = sample_dot(near_dot, 0., Some((cursor, 1.)));
        assert!(
            pushed.x > rest.x + 0.2 && pushed.x < rest.x + 1.2,
            "光标靠近时点应克制地沿反方向轻散，不夸张破形: rest={}, pushed={}",
            rest.x,
            pushed.x
        );
        assert!(pushed.radius > rest.radius && pushed.alpha > rest.alpha);

        let far_cursor = point(rest.x + 80., rest.y);
        let untouched = sample_dot(near_dot, 0., Some((far_cursor, 1.)));
        assert_eq!(untouched.x, rest.x);
        assert_eq!(untouched.radius, rest.radius);
    }

    #[test]
    fn dot_clock_pauses_and_clears_pointer_when_inactive_or_reduced_motion() {
        use std::time::{Duration, Instant};

        let t0 = Instant::now();
        let mut clock = super::DotClock::new(t0);
        let t1 = t0 + Duration::from_millis(50);
        let (elapsed, active, _) = clock.step(t1, Some(point(20., 20.)), false, true);
        assert!(elapsed > 0. && active > 0.);

        // 窗口失焦：相位冻结，指针活跃度立即归零。
        let t2 = t1 + Duration::from_secs(10);
        let (paused, active_inactive, _) = clock.step(t2, Some(point(20., 20.)), false, false);
        assert_eq!(paused, elapsed);
        assert_eq!(active_inactive, 0.);

        // 恢复激活且无悬停：从暂停相位续播，不残留之前的悬停强度。
        let t3 = t2 + Duration::from_millis(16);
        let (resumed, active_resumed, _) = clock.step(t3, None, false, true);
        assert!(resumed > paused && resumed - paused <= 0.05);
        assert_eq!(active_resumed, 0.);

        // 减少动态效果：回到静帧并清空悬停强度。
        let t4 = t3 + Duration::from_millis(50);
        let (_, active_hover, _) = clock.step(t4, Some(point(20., 20.)), false, true);
        assert!(active_hover > 0.);
        let (static_t, static_active, _) =
            clock.step(t4 + Duration::from_millis(50), None, true, true);
        assert_eq!((static_t, static_active), (0., 0.));
        let (_, after_reduce, _) = clock.step(t4 + Duration::from_millis(66), None, false, true);
        assert_eq!(after_reduce, 0.);
    }

    #[gpui::test]
    fn wordmark_requests_frames_only_when_window_is_active_and_motion_enabled(
        cx: &mut gpui::TestAppContext,
    ) {
        use gpui::{AppContext as _, Context, IntoElement, Render, Window};
        use gpui_component::Root;

        struct WordmarkHost;
        impl Render for WordmarkHost {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let colors = crate::theme::colors(cx);
                super::wordmark(colors, window, cx)
            }
        }

        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(false);
        });
        let (_, visual) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| WordmarkHost);
            Root::new(view, window, cx)
        });
        visual.update(|window, cx| window.draw(cx).clear(cx));

        // 测试窗口默认未激活：不续排动画帧。
        assert!(
            !visual.update(|window, _| window.is_window_active()),
            "测试夹具初始应为未激活窗口"
        );
        assert_eq!(
            visual.update(|window, cx| window.simulate_next_frame(cx)),
            0,
            "失焦窗口不得继续请求点阵动画帧"
        );

        // 激活窗口后恢复请求动画帧。
        visual.update(|window, _| window.activate_window());
        visual.run_until_parked();
        visual.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            visual.update(|window, cx| window.simulate_next_frame(cx)) > 0,
            "激活窗口且未开减少动效时应推进点阵动画帧"
        );

        // 开启减少动态效果后停止续帧。
        visual.update(|_, cx| cx.set_reduce_motion(true));
        visual.update(|window, cx| window.draw(cx).clear(cx));
        visual.update(|window, cx| window.simulate_next_frame(cx));
        assert_eq!(
            visual.update(|window, cx| window.simulate_next_frame(cx)),
            0,
            "开启减少动态效果后不得继续请求动画帧"
        );
    }
}
