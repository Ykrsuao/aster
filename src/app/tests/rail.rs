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

fn colored_cells(cx: &mut VisualTestContext, color: u32) -> Vec<Bounds<Pixels>> {
    let cells: Vec<_> = Page::ALL
        .into_iter()
        .map(Page::icon)
        .chain(std::iter::once(icons::ELLIPSIS_RAIL))
        .map(|path| bounds(cx, path))
        .collect();
    cx.update(|window, _| {
        let background = gpui::rgb(color).into();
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
            // 只统计实际导航格内的色块,不把面板里的同色反馈混进来。
            .filter(|bounds| cells.contains(bounds))
            .collect()
    })
}

fn selected_cells(cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    colored_cells(cx, theme::LIGHT.nav_current_bg)
}

#[gpui::test]
fn more_uses_the_whole_navigation_cell_for_hover_and_click(cx: &mut TestAppContext) {
    let (_app, mut cx) = open_app(cx);
    reveal_rail(&mut cx);
    let agent = bounds(&mut cx, Page::Agent.icon());
    let g = |color: u32| ((color >> 8) & 0xFF) as i32;
    assert!(
        g(theme::LIGHT.chrome_bg) - g(theme::LIGHT.bar_bg_hover) >= 12,
        "实际绘制的悬停色须与栏底拉开至少 12 灰阶,避免只差两阶而看不见"
    );
    assert!(
        g(theme::LIGHT.chrome_bg) - g(theme::LIGHT.nav_current_bg) >= 16,
        "选中底框须与栏底保持明显色差"
    );
    assert!(
        g(theme::LIGHT.nav_current_bg) < g(theme::LIGHT.bar_bg_hover),
        "常驻选中底框应比短暂悬停更明确"
    );
    // 悬停外圈留白也应画满整格,当前项则保留常驻的选中底框。
    for path in Page::ALL
        .into_iter()
        .map(Page::icon)
        .chain(std::iter::once(icons::ELLIPSIS_RAIL))
    {
        let cell = bounds(&mut cx, path);
        let padding = point(cell.left() + px(1.), cell.center().y);
        cx.simulate_mouse_move(padding, None, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(selected_cells(&mut cx), vec![agent]);
        let hovered = colored_cells(&mut cx, theme::LIGHT.bar_bg_hover);
        if path == Page::Agent.icon() {
            assert!(hovered.is_empty(), "当前格悬停不能被普通悬停底框覆盖");
        } else {
            assert_eq!(hovered, vec![cell], "{path}: 外圈留白应触发整格悬停底框");
        }
    }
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
