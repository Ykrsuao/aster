//! 左栏入口经真实鼠标事件验证命中区域与选中底框。

use super::*;
use crate::assets::icons;
use crate::chrome::NAV_ITEM_SIZE;
use crate::theme;

fn reveal_rail(cx: &mut VisualTestContext) {
    for x in [30., 15.] {
        cx.simulate_mouse_move(point(px(x), px(300.)), None, Modifiers::none());
    }
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn selected_cells(cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    cx.update(|window, _| {
        let background = gpui::rgb(theme::LIGHT.nav_current_bg).into();
        let scale = window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == background)
            .map(|quad| {
                quad.bounds
                    .intersect(&quad.content_mask.bounds)
                    .map(|value| px(value.0 / scale))
            })
            .collect()
    })
}

#[gpui::test]
fn more_uses_the_whole_navigation_cell_for_hover_and_click(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    reveal_rail(&mut cx);
    let more = bounds(&mut cx, icons::ELLIPSIS_RAIL);
    assert_eq!(
        more.size,
        size(px(NAV_ITEM_SIZE), px(NAV_ITEM_SIZE)),
        "更多的交互外壳应覆盖整格，外圈留白也须触发悬停与点击"
    );
    let padding = point(more.left() + px(1.), more.center().y);
    cx.simulate_mouse_move(padding, None, Modifiers::none());
    cx.simulate_click(padding, Modifiers::none());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(selected_cells(&mut cx), vec![more]);
}

#[gpui::test]
fn clicking_more_selects_its_cell_until_a_page_is_selected(cx: &mut TestAppContext) {
    let (app, mut cx) = open_app(cx);
    reveal_rail(&mut cx);
    let agent = bounds(&mut cx, Page::Agent.icon());
    let more = bounds(&mut cx, icons::ELLIPSIS_RAIL);
    assert_eq!(selected_cells(&mut cx), vec![agent]);

    for _ in 0..2 {
        click_control(&mut cx, icons::ELLIPSIS_RAIL);
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(
            selected_cells(&mut cx),
            vec![more],
            "更多点击后应保留唯一选中框"
        );
        cx.read(|cx| assert_eq!(app.read(cx).router.read(cx).current(), Page::Agent));
    }

    // 当前内容仍在 Agent 页，再点同一页也必须移回底框并重绘。
    click_control(&mut cx, Page::Agent.icon());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(selected_cells(&mut cx), vec![agent]);

    click_control(&mut cx, icons::ELLIPSIS_RAIL);
    click_control(&mut cx, Page::Workbench.icon());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let workbench = bounds(&mut cx, Page::Workbench.icon());
    assert_eq!(selected_cells(&mut cx), vec![workbench]);
    cx.read(|cx| assert_eq!(app.read(cx).router.read(cx).current(), Page::Workbench));
}
