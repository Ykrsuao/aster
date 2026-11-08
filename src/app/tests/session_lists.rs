//! 面板工作区:标题折叠与搜索、排序的独立命中,以及长列表的滚动视口、滚动条与分界线。

use super::*;

const WORKSPACE_LABEL: &str = "workspace-section-label";

/// 工作区里有真实目录,标题折叠不能打开目录选择器。
fn open_workspace(cx: &mut TestAppContext) -> VisualTestContext {
    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            panic!("工作区标题折叠不能打开目录选择器")
        }))
    });
    project.update(cx, |project, cx| project.restore(std::env::temp_dir(), cx));
    app_with_project(cx, project).1
}

/// 标题行上该能点中折叠的每一处,文字后的空白不能留点击死区。
const HEADER_PARTS: [&str; 4] = ["文字", "文字后", "右侧空白", "右侧边缘"];

/// 标题折叠区的点击位置。右缘截止于搜索命中区,不把搜索当作折叠空白。
fn header_click(cx: &mut VisualTestContext, part: &str) -> Point<Pixels> {
    let label = bounds(cx, WORKSPACE_LABEL);
    let right = bounds(cx, "workspace-section-search").left();
    match part {
        "文字" => label.center(),
        "文字后" => point(label.right() + px(1.), label.center().y),
        "右侧空白" => point((label.right() + right) / 2., label.center().y),
        _ => point(right - px(1.), label.center().y),
    }
}

/// 从主区瞬移进入标题,不给无关的边缘展开手势累计横向位移。
fn approach_and_click_header(cx: &mut VisualTestContext, click: Point<Pixels>, context: &str) {
    let label = bounds(cx, WORKSPACE_LABEL);
    let approach = point(bounds(cx, "content").center().x, click.y);
    cx.simulate_mouse_move(approach, None, Modifiers::none());
    cx.simulate_mouse_move(click, None, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        bounds(cx, WORKSPACE_LABEL),
        label,
        "{context}: 点击前标题不应因边栏手势移动"
    );
    // 折叠区与右侧操作组拼满标题行;搜索与排序之间留空,不让图标挤在一起。
    let header = bounds(cx, "workspace-section-header");
    let toggle = bounds(cx, "workspace-section-toggle");
    let search = bounds(cx, "workspace-section-search");
    let sort = bounds(cx, "workspace-section-sort");
    assert_eq!(
        toggle.left(),
        header.left(),
        "{context}: 折叠区从标题行左缘起"
    );
    assert_eq!(toggle.right(), search.left(), "{context}: 搜索紧接折叠区");
    assert!(
        search.right() < sort.left(),
        "{context}: 搜索与右侧排序之间保留间距"
    );
    assert_eq!(
        sort.right(),
        header.right(),
        "{context}: 排序命中区贴齐标题行右缘"
    );
    cx.simulate_click(click, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 标题文字与搜索前的空白都能折叠工作区;搜索和排序始终独立命中。
#[gpui::test]
fn every_part_of_the_workspace_header_folds_its_folder_rows(cx: &mut TestAppContext) {
    let mut cx = open_workspace(cx);
    for mode in ["panel-mode-work", "panel-mode-code"] {
        click_control(&mut cx, mode);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let label = bounds(&mut cx, WORKSPACE_LABEL);
        let search = bounds(&mut cx, "workspace-section-search");
        let sort = bounds(&mut cx, "workspace-section-sort");
        let toggle = bounds(&mut cx, "workspace-section-toggle");
        assert_eq!(toggle.right(), search.left(), "搜索位于折叠区右侧");
        assert!(search.right() < sort.left(), "排序位于搜索右侧且保留间距");
        assert_eq!(sort.size, search.size, "搜索和排序沿用相同命中区尺寸");
        assert!(search.left() > label.right());
        assert_eq!(search.center().y, toggle.center().y);
        assert_eq!(sort.center().y, toggle.center().y);
        let actions = [
            ("搜索", "workspace-section-search", search),
            ("排序", "workspace-section-sort", sort),
        ];
        for (label, selector, _) in actions {
            click_control(&mut cx, selector);
            assert!(
                cx.debug_bounds("workspace-folder-0-toggle").is_some(),
                "{mode}: 点击{label}不能收起工作区"
            );
        }
        for part in HEADER_PARTS {
            let context = format!("{mode}/{WORKSPACE_LABEL}/{part}");
            let click = header_click(&mut cx, part);
            let folder = bounds(&mut cx, "workspace-folder-0-toggle");
            approach_and_click_header(&mut cx, click, &context);
            assert!(
                cx.debug_bounds("workspace-folder-0-toggle").is_none(),
                "{context}: 点击 {click:?} 后分组应收起"
            );
            for (label, selector, before) in actions {
                assert_eq!(bounds(&mut cx, selector), before);
                cx.simulate_click(before.center(), Modifiers::none());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds("workspace-folder-0-toggle").is_none(),
                    "{context}: 点击{label}不能展开工作区"
                );
            }

            cx.simulate_click(click, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(
                cx.debug_bounds("workspace-folder-0-toggle").is_some(),
                "{context}: 再次点击应恢复目录行"
            );
            assert_eq!(bounds(&mut cx, "workspace-folder-0-toggle"), folder);
        }
    }
}

/// 收起工作区卸载目录和组内间距,只保留标题本身;空工作区也没有占位行。
#[gpui::test]
fn a_folded_section_leaves_no_placeholder(cx: &mut TestAppContext) {
    let (_, mut empty_cx) = open_app(cx);
    assert_eq!(
        bounds(&mut empty_cx, "workspace-section").bottom(),
        bounds(&mut empty_cx, "workspace-section-toggle").bottom(),
        "未添加目录时只保留工作区标题"
    );
    let mut cx = open_workspace(cx);
    for mode in ["panel-mode-work", "panel-mode-code"] {
        click_control(&mut cx, mode);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let title = bounds(&mut cx, "workspace-section-toggle");
        let click = header_click(&mut cx, "文字");
        approach_and_click_header(&mut cx, click, mode);
        let section = bounds(&mut cx, "workspace-section");
        assert_eq!(
            section.size.height, title.size.height,
            "{mode}: 收起工作区不能保留目录或组内间距的占位"
        );
        assert_eq!(section.top(), title.top());
        cx.simulate_click(click, Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// 隐藏内容不能因切模式或重开面板而复位,重新展开后目录仍在。
#[gpui::test]
fn section_visibility_survives_mode_and_panel_changes(cx: &mut TestAppContext) {
    let mut cx = open_workspace(cx);
    click_control(&mut cx, "workspace-section-toggle");
    click_control(&mut cx, "panel-mode-code");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_none());
    click_control(&mut cx, "panel-mode-work");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_none());
    reopen_left_panel(&mut cx);
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_none());

    click_control(&mut cx, "workspace-section-toggle");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_some());

    reopen_left_panel(&mut cx);
    assert!(cx.debug_bounds("workspace-folder-0-toggle").is_some());
}

/// 本帧真实绘制的滚动条滑块;取色块,不复制组件内部的长度、位置或拖动公式。
fn scrollbar_thumb(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let viewport = bounds(visual, "sidebar-session-scrollbar-viewport");
    visual.update(|window, _| {
        let colors: [gpui::Background; 2] = [
            gpui::rgb(crate::theme::LIGHT.scrollbar_thumb).into(),
            gpui::rgb(crate::theme::LIGHT.scrollbar_thumb_hover).into(),
        ];
        let scale = window.scale_factor();
        let viewport = viewport.scale(scale);
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                colors.contains(&quad.background)
                    && viewport.contains(&quad.bounds.center())
                    && quad.content_mask.bounds.contains(&quad.bounds.center())
                    && quad.bounds.size.height > quad.bounds.size.width
                    && quad.bounds.size.height < viewport.size.height
            })
            .map(|quad| quad.bounds.map(|value| px(value.0 / scale)))
    })
}

/// 本帧真实绘制的列表顶部分割线。
fn scroll_divider(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let viewport = bounds(visual, "sidebar-session-lists");
    visual.update(|window, _| {
        let color: gpui::Background = gpui::rgb(crate::theme::LIGHT.sidebar_scroll_divider).into();
        let scale = window.scale_factor();
        let viewport = viewport.scale(scale);
        window
            .painted_quads()
            .into_iter()
            .find(|quad| {
                quad.background == color
                    && viewport.contains(&quad.bounds.center())
                    && quad.content_mask.bounds.contains(&quad.bounds.center())
                    && quad.bounds.size.width > quad.bounds.size.height
            })
            .map(|quad| quad.bounds.map(|value| px(value.0 / scale)))
    })
}

/// 分割线该在的位置:固定在滚动视口顶部的 1px,两端贴齐面板边缘。
fn divider_band(visual: &mut VisualTestContext) -> Bounds<Pixels> {
    let panel = bounds(visual, "sidepanel");
    let viewport = bounds(visual, "sidebar-session-lists");
    Bounds::new(
        point(panel.left(), viewport.top()),
        size(panel.size.width, px(1.)),
    )
}

fn draw(visual: &mut VisualTestContext) {
    visual.run_until_parked();
    visual.update(|window, cx| window.draw(cx).clear(cx));
}

/// 在 `position` 处把滚轮往下滚 120px,再画出这一帧。
fn scroll_wheel(visual: &mut VisualTestContext, position: Point<Pixels>) {
    visual.simulate_event(gpui::ScrollEvent {
        position,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(-120.))),
        ..Default::default()
    });
    draw(visual);
}

/// 滚动列表、拖动滑块都不能移动的固定内容。
const FIXED: [&str; 8] = [
    "input-card",
    "primary-body",
    "sidepanel",
    "sidepanel-resize-handle",
    "panel-mode-work",
    "panel-mode-code",
    "panel-entry-new-chat",
    "panel-entry-projects",
];

/// 长列表的文件夹数:选中的目录再加 30 个,足够把末行推出视口。
const LONG: usize = 31;

/// 工作区列表夹具。打开时只有选中的那一个目录,固定内容的位置在这时记下;
/// [`Self::show`] 换成前几个文件夹。
struct WorkspaceList {
    project: Entity<Project>,
    selected: PathBuf,
    folders: Vec<PathBuf>,
    fixed: [(&'static str, Bounds<Pixels>); FIXED.len()],
}

impl WorkspaceList {
    fn open(cx: &mut TestAppContext) -> (Self, VisualTestContext) {
        let project = cx.new(|_| Project::new());
        let selected = std::env::temp_dir();
        project.update(cx, |project, cx| project.restore(selected.clone(), cx));
        let (_, mut visual) = app_with_project(cx, project.clone());
        let fixed = FIXED.map(|selector| (selector, bounds(&mut visual, selector)));
        let mut folders = vec![selected.clone()];
        folders.extend(
            (0..LONG - 1).map(|index| selected.join(format!("ruohe-long-sidebar-{index}"))),
        );
        let list = Self {
            project,
            selected,
            folders,
            fixed,
        };
        (list, visual)
    }

    /// 只留前 `count` 个文件夹(第一个是选中的目录),画出这一帧。
    fn show(&self, visual: &mut VisualTestContext, count: usize) {
        let folders = self.folders[..count].to_vec();
        let selected = self.selected.clone();
        self.project.update(visual, |project, cx| {
            project.restore_folders(folders, Some(selected), cx);
        });
        draw(visual);
    }

    fn assert_fixed(&self, visual: &mut VisualTestContext) {
        for (selector, before) in &self.fixed {
            assert_eq!(
                bounds(visual, selector),
                *before,
                "滚动列表或拖动滑块不能移动固定内容、调整面板宽度：{selector}"
            );
        }
    }
}

/// 短列表不需要滚动:不显示滑块,顶部也没有分割线。
#[gpui::test]
fn a_short_workspace_list_shows_no_scrollbar_or_divider(cx: &mut TestAppContext) {
    let (_, mut visual) = WorkspaceList::open(cx);
    assert!(scrollbar_thumb(&mut visual).is_none(), "短列表无需显示滑块");
    assert!(
        scroll_divider(&mut visual).is_none(),
        "短列表顶部不显示分割线"
    );
}

/// 长列表只在自己的视口里排开:视口顶边平分项目入口与工作区之间的间距,
/// 固定内容不动;滚动条与视口等高,滑块与面板右缘留出 `EDGE_GAP`;停在顶部时不画分割线。
#[gpui::test]
fn a_long_workspace_list_lays_out_inside_its_own_viewport(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    list.assert_fixed(&mut visual);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let scrollbar_viewport = bounds(&mut visual, "sidebar-session-scrollbar-viewport");
    let projects = bounds(&mut visual, "panel-entry-projects");
    assert_eq!(viewport.top() - projects.bottom(), px(12.));
    assert_eq!(
        bounds(&mut visual, "workspace-section-toggle").top() - viewport.top(),
        px(12.),
        "滚动边界应平分项目与工作区之间的 24px 间距"
    );
    assert_eq!(scrollbar_viewport.top(), viewport.top());
    assert_eq!(scrollbar_viewport.bottom(), viewport.bottom());
    let thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    assert_eq!(
        thumb.right(),
        bounds(&mut visual, "sidepanel").right() - px(crate::scrollbar::EDGE_GAP),
        "滑块应贴着留白的内侧,与面板右缘保持 EDGE_GAP 的空隙"
    );
    assert!(
        scroll_divider(&mut visual).is_none(),
        "长列表在顶部也不显示分割线"
    );
}

/// 滑块长度跟着内容与视口的比例走:内容减少时变长,恢复后回到原长。
#[gpui::test]
fn the_scrollbar_thumb_length_follows_the_content(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let initial_thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    // 中间样本要减少内容且仍超出视口,才能验证滑块按比例变长。
    list.show(&mut visual, LONG * 3 / 4);
    assert!(
        scrollbar_thumb(&mut visual)
            .expect("减少部分内容后列表仍可滚动")
            .size
            .height
            > initial_thumb.size.height,
        "内容减少时滑块应按比例变长，不能被固定长度或上限钉住"
    );
    list.show(&mut visual, LONG);
    assert_eq!(scrollbar_thumb(&mut visual), Some(initial_thumb));
}

/// 只有列表视口里的滚轮滚动列表;离开顶部后,视口顶边画出固定的分割线。
#[gpui::test]
fn only_the_wheel_inside_the_list_scrolls_it(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let projects = bounds(&mut visual, "panel-entry-projects");
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    let middle_folder = bounds(&mut visual, "workspace-folder-4-toggle");
    let initial_thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    for position in [
        projects.center(),
        point(viewport.center().x, viewport.top() - px(1.)),
    ] {
        scroll_wheel(&mut visual, position);
        assert_eq!(
            bounds(&mut visual, "workspace-folder-0-toggle"),
            first_folder,
            "分割线以上的滚轮不能移动下方列表"
        );
        assert!(scroll_divider(&mut visual).is_none());
    }

    scroll_wheel(&mut visual, viewport.center());
    assert!(
        bounds(&mut visual, "workspace-folder-4-toggle").top() < middle_folder.top(),
        "滚轮必须实际移动文件夹列表"
    );
    let scrolled_thumb = scrollbar_thumb(&mut visual).expect("滚动后滑块应继续显示");
    assert!(
        scrolled_thumb.top() > initial_thumb.top(),
        "滑块须反映滚轮位置"
    );
    assert_eq!(
        scroll_divider(&mut visual).expect("滚轮离开顶部后应画出分割线"),
        divider_band(&mut visual),
        "分割线应固定在滚动视口顶部，两端贴齐面板边缘"
    );
    list.assert_fixed(&mut visual);
}

/// 拖动滑块按真实滚动范围换算:悬停、按下不改滑块尺寸,拖到轨道中点滚到范围中点,
/// 拖到底能看到列表末尾;分割线与固定内容都不动。
#[gpui::test]
fn dragging_the_thumb_scrolls_the_real_range(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let scrollbar_viewport = bounds(&mut visual, "sidebar-session-scrollbar-viewport");
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    // 调试接口要求静态选择器;测试只生成一次,末行仍从夹具目录数派生。
    let last_folder: &'static str = format!("workspace-folder-{}-toggle", LONG - 1).leak();
    let scroll_extent = visual
        .debug_bounds(last_folder)
        .expect("长列表的最后一个目录应存在")
        .bottom()
        - viewport.bottom();
    // 从滚轮滚过的位置接着拖:滚轮与滑块共用同一个滚动位置。
    scroll_wheel(&mut visual, viewport.center());
    let scrolled_thumb = scrollbar_thumb(&mut visual).expect("滚动后滑块应继续显示");

    let grab = scrolled_thumb.center();
    let bottom = point(grab.x, scrollbar_viewport.bottom() - px(1.));
    visual.simulate_mouse_move(grab, None, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("悬停后滑块应继续显示")
            .size,
        scrolled_thumb.size,
        "悬停滚动条不能改变滑块尺寸"
    );
    visual.simulate_mouse_down(grab, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("按下后滑块应继续显示")
            .size,
        scrolled_thumb.size,
        "拖动滚动条不能改变滑块尺寸"
    );
    let middle = point(grab.x, scrollbar_viewport.center().y);
    visual.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    assert!(
        (bounds(&mut visual, "workspace-folder-0-toggle").top() - first_folder.top()
            + scroll_extent / 2.)
            .abs()
            <= px(1.),
        "缩短滑块后拖到轨道中点，列表仍应滚到真实范围的中点"
    );
    visual.simulate_mouse_move(bottom, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    visual.simulate_mouse_up(bottom, MouseButton::Left, Modifiers::none());
    draw(&mut visual);
    let last_folder = visual
        .debug_bounds(last_folder)
        .expect("滑块拖到底后最后一个目录应存在");
    assert!(
        last_folder.top() >= viewport.top() && last_folder.bottom() <= viewport.bottom(),
        "把滑块拖到底必须能看到最后一个目录：视口 {viewport:?}，目录 {last_folder:?}"
    );
    assert_eq!(
        scroll_divider(&mut visual),
        Some(divider_band(&mut visual)),
        "拖动滑块不能移动分割线"
    );
    list.assert_fixed(&mut visual);
}

/// 点击轨道把列表移到点击处:滑块下方离开顶部并画出分割线,滑块上方回到顶部并隐藏它。
#[gpui::test]
fn clicking_the_track_moves_the_list_to_the_click(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let scrollbar_viewport = bounds(&mut visual, "sidebar-session-scrollbar-viewport");
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    let middle_folder = bounds(&mut visual, "workspace-folder-4-toggle");

    let top_thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    let track_below = point(top_thumb.center().x, scrollbar_viewport.bottom() - px(1.));
    visual.simulate_mouse_move(track_below, None, Modifiers::none());
    visual.simulate_click(track_below, Modifiers::none());
    draw(&mut visual);
    assert!(bounds(&mut visual, "workspace-folder-4-toggle").top() < middle_folder.top());
    assert_eq!(
        scroll_divider(&mut visual),
        Some(divider_band(&mut visual)),
        "轨道移离顶部也应显示同一条固定分割线"
    );

    let lower_thumb = scrollbar_thumb(&mut visual).expect("离开顶部后滑块应继续显示");
    let track_above = point(lower_thumb.center().x, scrollbar_viewport.top() + px(1.));
    visual.simulate_mouse_move(track_above, None, Modifiers::none());
    visual.simulate_click(track_above, Modifiers::none());
    draw(&mut visual);
    assert_eq!(
        bounds(&mut visual, "workspace-folder-0-toggle"),
        first_folder,
        "点击滑块上方的轨道必须能回到列表顶部"
    );
    assert!(
        scroll_divider(&mut visual).is_none(),
        "轨道回顶后应隐藏分割线: {:?}",
        scroll_divider(&mut visual)
    );
    assert!(
        scrollbar_thumb(&mut visual).is_some(),
        "回顶后长列表仍有滑块"
    );
    list.assert_fixed(&mut visual);
}

/// 滚动中的列表缩短到不需要滚动时,滑块消失、列表回到顶部、分割线隐藏。
#[gpui::test]
fn shrinking_a_scrolled_list_returns_it_to_the_top(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    scroll_wheel(&mut visual, viewport.center());
    assert!(scroll_divider(&mut visual).is_some());

    list.show(&mut visual, 1);
    assert!(
        scrollbar_thumb(&mut visual).is_none(),
        "列表变短后滑块应消失"
    );
    assert_eq!(
        bounds(&mut visual, "workspace-folder-0-toggle"),
        first_folder
    );
    assert!(
        scroll_divider(&mut visual).is_none(),
        "内容缩短并回顶后应隐藏分割线"
    );
    list.assert_fixed(&mut visual);
}

/// 滚动条显示时面板最外缘仍能横向调宽,调宽后滑块继续与右缘保持 `EDGE_GAP`。
#[gpui::test]
fn the_panel_edge_stays_resizable_beside_the_scrollbar(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let panel = bounds(&mut visual, "sidepanel");
    let edge = point(panel.right() - px(1.), viewport.center().y);
    visual.simulate_mouse_move(edge, None, Modifiers::none());
    visual.simulate_mouse_down(edge, MouseButton::Left, Modifiers::none());
    for offset in [12., 24., 84.] {
        visual.simulate_mouse_move(
            point(edge.x + px(offset), edge.y),
            MouseButton::Left,
            Modifiers::none(),
        );
        draw(&mut visual);
    }
    visual.simulate_mouse_up(
        point(edge.x + px(84.), edge.y),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(&mut visual);
    let wider = bounds(&mut visual, "sidepanel");
    assert!(
        wider.size.width > panel.size.width,
        "滚动条显示时，面板最外缘仍须能横向调宽"
    );
    assert_eq!(
        scrollbar_thumb(&mut visual)
            .expect("调宽后滑块应继续显示")
            .right(),
        wider.right() - px(crate::scrollbar::EDGE_GAP),
        "调宽后滑块应继续与面板右缘保持 EDGE_GAP 的空隙"
    );
}
