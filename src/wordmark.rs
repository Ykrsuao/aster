//! 用户确认的 OpenDesign 像素构筑字标；原生字形和离散轨迹见 motion。

mod motion;

use std::time::Instant;

use gpui::{prelude::*, *};

use crate::theme;
use motion::{Motion, BLOCK, HEIGHT, PADDING, PITCH, WIDTH};

pub struct Wordmark {
    motion: Motion,
    started: Option<Instant>,
    wake_task: Option<Task<()>>,
}

impl Wordmark {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            motion: Motion::new(),
            started: None,
            wake_task: None,
        }
    }
}

impl Render for Wordmark {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let started = *self.started.get_or_insert(now);
        let frame = self
            .motion
            .frame_at(now.saturating_duration_since(started), cx.reduce_motion());

        // 离散步进只在下个变化点唤醒；五秒停留不空转，实体释放时任务一起取消。
        self.wake_task = frame.next_change.map(|wait| {
            let due = now + wait;
            cx.spawn(async move |this, cx| {
                let remaining = due.saturating_duration_since(cx.background_executor().now());
                cx.background_executor().timer(remaining).await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
        });

        // OD 的 16px 外扩仅供方块归位，布局按完整字形占位，净距由输入区控制。
        let ink_width = WIDTH - PADDING * 2.0;
        let ink_height = HEIGHT - PADDING * 2.0;
        div().flex().w_full().justify_center().child(
            div()
                .id("rivus-wordmark")
                .debug_selector(|| "rivus-wordmark".into())
                .w_full()
                .max_w(px(ink_width))
                .h(px(ink_height))
                .flex_shrink_0()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, _| {
                            let fit = (f32::from(bounds.size.width) / ink_width).clamp(0.0, 1.0);
                            let dpr = window.scale_factor();
                            let origin = bounds.origin
                                + point(
                                    px((f32::from(bounds.size.width) - ink_width * fit) / 2.0
                                        - PADDING * fit),
                                    px((f32::from(bounds.size.height) - ink_height * fit) / 2.0
                                        - PADDING * fit),
                                );
                            let origin = point(
                                px((f32::from(origin.x) * dpr).round() / dpr),
                                px((f32::from(origin.y) * dpr).round() / dpr),
                            );
                            let mask = Bounds::new(
                                origin,
                                size(
                                    px((WIDTH * fit * dpr).ceil() / dpr),
                                    px((HEIGHT * fit * dpr).ceil() / dpr),
                                ),
                            );
                            let block = px((BLOCK * fit * dpr).round().max(1.0) / dpr);
                            window.with_content_mask(
                                Some(ContentMask { bounds: mask }),
                                |window| {
                                    // 本版刻意按整格跳转；分别吸附位置和块宽，与 OD Canvas 一致。
                                    // 使用矩形避免路径抗锯齿给像素边缘添加额外灰边。
                                    for cell in &frame.cells {
                                        let x =
                                            ((PADDING + cell.x as f32 * PITCH) * fit * dpr).round();
                                        let y =
                                            ((PADDING + cell.y as f32 * PITCH) * fit * dpr).round();
                                        let position = origin + point(px(x / dpr), px(y / dpr));
                                        window.paint_quad(fill(
                                            Bounds::new(position, size(block, block)),
                                            rgb(theme::WORDMARK_INK),
                                        ));
                                    }
                                },
                            );
                        },
                    )
                    .size_full(),
                ),
        )
    }
}
