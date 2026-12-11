//! 最上层纸面的细描边、圆角、三侧留白与页面内容共同跟随可用区域。

use super::*;
use crate::chrome::{CONTENT_PAPER_GAP, CONTENT_PAPER_RADIUS};

fn assert_paper_frame(cx: &mut VisualTestContext) {
    let content = bounds(cx, "content");
    let middle = bounds(cx, "middle-paper");
    let left = cx
        .debug_bounds("sidepanel")
        .map_or(middle.left(), |panel| panel.right());
    let gap = px(CONTENT_PAPER_GAP);
    assert_eq!(content.left(), left, "左侧应贴着侧栏或中间纸边界");
    assert_eq!(content.top() - middle.top(), gap);
    assert_eq!(middle.bottom() - content.bottom(), gap);
    assert_eq!(middle.right() - content.right(), gap);
    assert_eq!(bounds(cx, "primary-body"), content.inset(px(1.)));
    cx.update(|window, cx| {
        let colors = crate::theme::colors(cx);
        let background = gpui::rgb(colors.content_bg).into();
        let border = gpui::rgba(colors.card_border).into();
        let scale = window.scale_factor();
        let quads = window.painted_quads();
        assert!(quads
            .iter()
            .any(|quad| quad.bounds == content.scale(scale) && quad.background == background));
        let quad = quads
            .iter()
            .find(|quad| quad.bounds == content.scale(scale) && quad.border_color == border)
            .expect("主内容纸面应按实际布局绘制淡色描边");
        for width in [
            quad.border_widths.top,
            quad.border_widths.right,
            quad.border_widths.bottom,
            quad.border_widths.left,
        ] {
            assert_eq!(width, px(1.).scale(scale));
        }
        for radius in [
            quad.corner_radii.top_left,
            quad.corner_radii.top_right,
            quad.corner_radii.bottom_left,
            quad.corner_radii.bottom_right,
        ] {
            assert_eq!(radius, px(CONTENT_PAPER_RADIUS).scale(scale));
        }
    });
}

#[gpui::test]
fn the_top_paper_keeps_three_gaps_and_rounded_corners_across_layouts(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    for theme in [
        gpui_component::ThemeMode::Light,
        gpui_component::ThemeMode::Dark,
    ] {
        cx.update(|_, cx| crate::theme::apply(theme, cx));
        for mode in ["panel-mode-work", "panel-mode-code"] {
            click_control(&mut cx, mode);
            for viewport in [size(px(1600.), px(900.)), size(px(800.), px(600.))] {
                cx.simulate_resize(viewport);
                settle(&mut cx);
                assert_paper_frame(&mut cx);
            }
        }
    }
    let router = cx.read(|cx| app.read(cx).router.clone());
    for page in [Page::Workbench, Page::Library, Page::Schedule, Page::Agent] {
        router.update(&mut cx, |router, cx| router.go_to(page, cx));
        settle(&mut cx);
        assert_paper_frame(&mut cx);
    }
    click_control(&mut cx, "panel-entry-projects");
    assert_paper_frame(&mut cx);
    cx.update(|_, cx| {
        let (panel, spacers) = {
            let app = app.read(cx);
            (app.sidebar_panel.clone(), app.spacers.clone())
        };
        panel.update(cx, |panel, cx| panel.close(cx));
        for spacer in spacers {
            spacer.update(cx, |spacer, cx| spacer.open(cx));
        }
    });
    settle(&mut cx);
    assert!(cx.debug_bounds("sidepanel").is_none());
    assert_paper_frame(&mut cx);
}
