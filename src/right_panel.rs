use gpui::*;

use crate::chrome::DEFAULT_PANEL_WIDTH;
use crate::resize_drag::{ResizeAction, ResizeDrag, ResizeEdge};
use crate::reveal::{self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState};

const HANDLE_W: f32 = 8.;

// A distinct payload keeps GPUI's drag-move broadcasts separate from the left panel.
struct RightPanelResizeDrag;

impl Render for RightPanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// Reveals the right side of the shared middle sheet without painting another surface.
pub struct RightPanel {
    reveal: RevealController,
    resize: ResizeDrag,
}

impl RightPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealController::new(TargetState::Closed, cx),
            resize: ResizeDrag::new(DEFAULT_PANEL_WIDTH, ResizeEdge::Left),
        }
    }

    pub fn is_target_open(&self) -> bool {
        reveal::target(self) == TargetState::Open
    }

    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        let target = match reveal::target(self) {
            TargetState::Open => TargetState::Closed,
            TargetState::Closed => TargetState::Open,
        };
        reveal::set_target(self, target, cx);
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
            self.resize.width(),
            RevealDimension::Width,
        )
    }
}

impl Render for RightPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let now = cx.background_executor().now();
        reveal::render(self, now, |_| {
            let begin = entity.clone();
            let resize = entity.clone();
            div()
                .relative()
                .h_full()
                .flex_none()
                .overflow_hidden()
                .child(
                    div()
                        .id("right-panel-resize-handle")
                        .absolute()
                        .left_0()
                        .top_0()
                        .h_full()
                        .w(px(HANDLE_W))
                        .cursor_col_resize()
                        .occlude()
                        .on_drag(RightPanelResizeDrag, move |_, _, _, cx| {
                            begin.update(cx, |panel, _| panel.resize.begin());
                            cx.new(|_| RightPanelResizeDrag)
                        })
                        .on_drag_move::<RightPanelResizeDrag>(move |event, _, cx| {
                            resize.update(cx, |panel, cx| {
                                match panel.resize.move_to(f32::from(event.event.position.x)) {
                                    ResizeAction::None => {}
                                    ResizeAction::Resize => cx.notify(),
                                    ResizeAction::Collapse => {
                                        reveal::set_target(panel, TargetState::Closed, cx);
                                    }
                                }
                            });
                        }),
                )
        })
    }
}
