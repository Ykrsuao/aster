mod layout;

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::h_flex;
use layout::PanelLayout;

use crate::assets::icons;
use crate::chrome::{panel_toggle, BAR_SIZE, WINDOW_CONTROL_WIDTH};
use crate::resize_drag::ResizeAction;
use crate::reveal::{self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState};
use crate::theme;

const HANDLE_W: f32 = 8.;
const DIVIDER_W: f32 = 1.;
const CONTROL_GESTURE_MARGIN: f32 = 4.;
// 与输入卡同为 1,在主内容内后注册、后绘制;低于 tooltip 的 2。
// 嵌套 deferred 晚注册,若也用 2 就会反过来盖住 Root 的提示。
pub const DRAW_PRIORITY: usize = 1;

// 独立载荷避免 GPUI 的全局 drag-move 广播同时改变左右面板。
struct RightPanelResizeDrag;

impl Render for RightPanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// 主内容区内的独立纸面;尺寸偏好跨页保留,全屏也不越出主内容区。
pub struct RightPanel {
    reveal: RevealController,
    layout: PanelLayout,
    focus_handle: FocusHandle,
    /// 实际绘制的按钮范围,只供边缘手势协调,不参与布局计算。
    fullscreen_button_bounds: Option<Bounds<Pixels>>,
}

impl RightPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealController::new(TargetState::Closed, cx),
            layout: PanelLayout::new(),
            focus_handle: cx.focus_handle(),
            fullscreen_button_bounds: None,
        }
    }

    pub fn is_target_open(&self) -> bool {
        reveal::target(self) == TargetState::Open
    }

    pub fn holds_top_edge_at(&self, position: Point<Pixels>) -> bool {
        self.is_target_open()
            && self.fullscreen_button_bounds.is_some_and(|bounds| {
                bounds
                    .dilate(px(CONTROL_GESTURE_MARGIN))
                    .contains(&position)
            })
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fullscreen_button_bounds = None;
        let target = match reveal::target(self) {
            TargetState::Open => {
                self.layout.close();
                if self.focus_handle.contains_focused(window, cx) {
                    window.blur();
                }
                TargetState::Closed
            }
            TargetState::Closed => {
                self.layout.reopen();
                if self.layout.is_fullscreen() {
                    self.focus_handle.focus(window, cx);
                }
                TargetState::Open
            }
        };
        reveal::set_target(self, target, cx);
    }

    pub fn set_content_width(&mut self, width: f32, cx: &mut Context<Self>) {
        if self.layout.set_content_width(width) {
            cx.notify();
        }
    }

    /// 由持久宿主承接事件,面板完全收起后同一次拖拽仍可反向拉开。
    pub fn track_resize(entity: &Entity<Self>, surface: Div) -> Div {
        let resize = entity.clone();
        let release = entity.clone();
        let release_out = entity.clone();
        surface
            .on_drag_move::<RightPanelResizeDrag>(move |event, _, cx| {
                resize.update(cx, |panel, cx| {
                    if event.event.pressed_button != Some(MouseButton::Left) {
                        panel.layout.end_resize();
                        return;
                    }
                    // 拖拽只改宽度不切全屏,这里没有需要抢焦点的时刻。
                    match panel.layout.drag_to(f32::from(event.event.position.x)) {
                        ResizeAction::None => {}
                        ResizeAction::Expand => {
                            reveal::set_target(panel, TargetState::Open, cx);
                            cx.notify();
                        }
                        ResizeAction::Resize => cx.notify(),
                        ResizeAction::Collapse => {
                            reveal::set_target(panel, TargetState::Closed, cx);
                        }
                    }
                });
            })
            .capture_any_mouse_up(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    release.update(cx, |panel, _| panel.layout.end_resize());
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                release_out.update(cx, |panel, _| panel.layout.end_resize());
            })
    }

    fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_target_open() {
            return;
        }
        if self.layout.is_fullscreen() {
            self.exit_fullscreen(cx);
        } else if self.layout.enter_fullscreen() {
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    fn exit_fullscreen(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_target_open() && self.layout.exit_fullscreen() {
            cx.notify();
            return true;
        }
        false
    }
}

impl RevealHost for RightPanel {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_spec(&self) -> RevealSpec {
        RevealSpec::new(
            "right-panel-reveal",
            self.layout.width(),
            RevealDimension::Width,
        )
    }
}

fn panel_surface(fullscreen: bool) -> Div {
    // 同一主内容内用细线分区,不再用独立纸面的模糊阴影冒充分隔线。
    div()
        .debug_selector(|| "right-panel".into())
        .relative()
        .when(fullscreen, |surface| surface.absolute().top_0().right_0())
        .when(!fullscreen, |surface| {
            surface
                .border_l(px(DIVIDER_W))
                .border_color(rgb(theme::PANEL_DIVIDER))
        })
        .h_full()
        .max_w_full()
        .flex_none()
        .bg(rgb(theme::CONTENT_BG))
        .occlude()
}

impl Render for RightPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let now = cx.background_executor().now();
        reveal::render(self, now, |panel| {
            let begin = entity.clone();
            let escape = entity.clone();
            let fullscreen = panel.layout.is_fullscreen();
            panel_surface(fullscreen)
                .child(
                    div()
                        .id("right-panel-body")
                        .track_focus(&panel.focus_handle)
                        .size_full()
                        .overflow_hidden()
                        .on_key_down(move |event, _, cx| {
                            if event.keystroke.key == "escape"
                                && escape.update(cx, |panel, cx| panel.exit_fullscreen(cx))
                            {
                                cx.stop_propagation();
                            }
                        })
                        .child(panel_controls(&entity, fullscreen)),
                )
                .when(!fullscreen, |surface| {
                    surface.child(
                        div()
                            .id("right-panel-resize-handle")
                            .debug_selector(|| "right-panel-resize-handle".into())
                            .absolute()
                            // 绝对定位从内边缘起算,向左补回描边,让细线本身也可拖。
                            .left(px(-DIVIDER_W))
                            .top_0()
                            .h_full()
                            .w(px(HANDLE_W))
                            .cursor_col_resize()
                            .occlude()
                            .on_drag(RightPanelResizeDrag, move |_, _, _, cx| {
                                begin.update(cx, |panel, _| panel.layout.begin_resize());
                                cx.new(|_| RightPanelResizeDrag)
                            }),
                    )
                })
        })
    }
}

fn panel_controls(entity: &Entity<RightPanel>, fullscreen: bool) -> impl IntoElement {
    let toggle_fullscreen = entity.clone();
    let measure = entity.clone();
    h_flex()
        .w_full()
        .h(px(BAR_SIZE))
        .items_center()
        .justify_end()
        .child(
            div()
                .relative()
                .w(px(WINDOW_CONTROL_WIDTH))
                .h(px(BAR_SIZE))
                .flex_none()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, _, cx| {
                            // 仅在绘制时替换范围;准备或复用元素不能清掉屏上的保护区。
                            measure.update(cx, |panel, _| {
                                panel.fullscreen_button_bounds = Some(bounds);
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(panel_toggle(
                    "right-panel-fullscreen",
                    icons::MAXIMIZE,
                    "全屏",
                    fullscreen,
                    move |window, cx| {
                        toggle_fullscreen.update(cx, |panel, cx| {
                            panel.toggle_fullscreen(window, cx);
                        });
                    },
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::panel_surface;
    use gpui::{px, Styled};

    #[test]
    fn an_internal_panel_does_not_cast_a_shadow() {
        for fullscreen in [false, true] {
            let mut surface = panel_surface(fullscreen);
            assert!(
                surface
                    .style()
                    .box_shadow
                    .as_ref()
                    .is_none_or(|shadows| shadows.is_empty()),
                "an internal panel must not turn its divider into a blurred shadow band"
            );
        }
    }

    #[test]
    fn only_normal_mode_has_a_one_pixel_left_divider() {
        let mut normal = panel_surface(false);
        let style = normal.style();
        assert_eq!(style.border_widths.left, Some(px(1.).into()));
        assert!(style.border_widths.top.is_none());
        assert!(style.border_widths.right.is_none());
        assert!(style.border_widths.bottom.is_none());

        let mut fullscreen = panel_surface(true);
        assert!(fullscreen.style().border_widths.left.is_none());
    }
}
