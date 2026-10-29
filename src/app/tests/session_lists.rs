//! 面板列表区:分组标题的折叠命中区,以及长列表的滚动视口、滚动条与分界线。

use super::*;

/// 分组标题的各个部件,以及另一个分组的空态(用来确认点击只折叠本组)。
struct SectionHeader {
    label: &'static str,
    chevron: &'static str,
    actions: &'static str,
    empty: &'static str,
    other_empty: &'static str,
}

const WORKSPACE_HEADER: SectionHeader = SectionHeader {
    label: "workspace-section-label",
    chevron: "workspace-section-chevron",
    actions: "workspace-section-actions",
    empty: "workspace-section-empty",
    other_empty: "recent-section-empty",
};

const RECENT_HEADER: SectionHeader = SectionHeader {
    label: "recent-section-label",
    chevron: "recent-section-chevron",
    actions: "recent-section-actions",
    empty: "recent-section-empty",
    other_empty: "workspace-section-empty",
};

/// 标题行上该能点中折叠的每一处,操作区前不能留点击死区。
const HEADER_PARTS: [&str; 5] = ["文字", "箭头", "间隙", "右侧空白", "右侧边缘"];

/// 标题行上 `part` 的点击位置。取操作区的实际边界，不拿 toggle 自身的宽度推导应可点击的空白。
fn header_click(cx: &mut VisualTestContext, header: &SectionHeader, part: &str) -> Point<Pixels> {
    let label = bounds(cx, header.label);
    let chevron = bounds(cx, header.chevron);
    let right = bounds(cx, header.actions).left();
    match part {
        "文字" => label.center(),
        "箭头" => chevron.center(),
        "间隙" => point((label.right() + chevron.left()) / 2., label.center().y),
        "右侧空白" => point((chevron.right() + right) / 2., label.center().y),
        _ => point(right - px(1.), label.center().y),
    }
}

/// 从主区横向移到 `click` 再点一下。测试字体的“最近”字宽较窄，文字中心可能落在
/// 左柱手势区；从主区瞬移进入，不给无关的边缘展开手势累计横向位移。
fn approach_and_click_header(
    cx: &mut VisualTestContext,
    header: &SectionHeader,
    click: Point<Pixels>,
    context: &str,
) {
    let label = bounds(cx, header.label);
    let approach = point(bounds(cx, "content").center().x, click.y);
    cx.simulate_mouse_move(approach, None, Modifiers::none());
    cx.simulate_mouse_move(click, None, Modifiers::none());
    assert_eq!(
        bounds(cx, header.label),
        label,
        "{context}: 点击前标题不应因边栏手势移动"
    );
    cx.simulate_click(click, Modifiers::none());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// 标题的文字、箭头及右侧空白都能折叠,每次只折叠本组;再点一次恢复原样。
#[gpui::test]
fn every_part_of_a_section_header_folds_only_its_own_section(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    for mode in ["panel-mode-work", "panel-mode-chat"] {
        click_control(&mut cx, mode);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for header in [&WORKSPACE_HEADER, &RECENT_HEADER] {
            for part in HEADER_PARTS {
                let label = bounds(&mut cx, header.label);
                let chevron = bounds(&mut cx, header.chevron);
                assert_eq!(label.center().y, chevron.center().y);
                assert!(chevron.left() > label.right());
                let context = format!("{mode}/{}/{part}", header.label);
                let click = header_click(&mut cx, header, part);
                let recent_top = bounds(&mut cx, "recent-section-toggle").top();
                approach_and_click_header(&mut cx, header, click, &context);
                assert!(
                    cx.debug_bounds(header.empty).is_none(),
                    "{context}: 点击 {click:?} 后分组应收起"
                );
                assert!(
                    cx.debug_bounds(header.other_empty).is_some(),
                    "另一个分组保持展开"
                );

                cx.simulate_click(click, Modifiers::none());
                cx.update(|window, cx| window.draw(cx).clear(cx));
                assert!(
                    cx.debug_bounds(header.empty).is_some(),
                    "{context}: 再次点击应恢复空态"
                );
                assert_eq!(bounds(&mut cx, "recent-section-toggle").top(), recent_top);
            }
        }
    }
}

/// 收起的分组连同空态与组内间距一起卸载,不留空白占位:收起工作区时最近分组上移
/// 18px 空态加 12px 间距,收起最近不动自己的标题。
#[gpui::test]
fn a_folded_section_leaves_no_placeholder(cx: &mut TestAppContext) {
    let (_, mut cx) = app_with_right_panel(cx);
    for mode in ["panel-mode-work", "panel-mode-chat"] {
        click_control(&mut cx, mode);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for (header, shift) in [(&WORKSPACE_HEADER, 30.), (&RECENT_HEADER, 0.)] {
            let recent_top = bounds(&mut cx, "recent-section-toggle").top();
            let click = header_click(&mut cx, header, "文字");
            approach_and_click_header(&mut cx, header, click, mode);
            assert_eq!(
                recent_top - bounds(&mut cx, "recent-section-toggle").top(),
                px(shift),
                "{mode}/{}: 收起工作区应移除 18px 空态及 12px 间距，不能留下空白占位",
                header.label
            );
            cx.simulate_click(click, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }
}

/// 操作按钮不属于折叠命中区；隐藏内容不能因切模式或重开面板而复位。
#[gpui::test]
fn section_visibility_survives_mode_and_panel_changes_without_actions_toggling_it(
    cx: &mut TestAppContext,
) {
    // 工作区加号已有真实行为；这里只验折叠命中区，不能启动系统选择器。
    let project = cx.new(|_| {
        Project::with_picker(Box::new(|_, _, _| {
            Box::pin(async { PickOutcome::Cancelled })
        }))
    });
    let (_, mut cx) = app_with_project(cx, project);
    click_control(&mut cx, "workspace-section-toggle");
    click_control(&mut cx, "panel-mode-chat");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_some());

    click_control(&mut cx, "recent-section-toggle");
    click_control(&mut cx, "panel-mode-work");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(cx.debug_bounds("workspace-section-empty").is_none());
    assert!(cx.debug_bounds("recent-section-empty").is_none());

    click_control(&mut cx, "workspace-section-toggle");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let half_icon = px(crate::assets::icons::box_px(crate::assets::icons::PLUS)) / 2.;
    for (actions, toggle) in [
        ("workspace-section-actions", "workspace-section-toggle"),
        ("recent-section-actions", "recent-section-toggle"),
    ] {
        let actions = bounds(&mut cx, actions);
        let toggle = bounds(&mut cx, toggle);
        assert_eq!(actions.left(), toggle.right(), "折叠区域应延伸到操作区前");
        for x in [actions.left() + half_icon, actions.right() - half_icon] {
            let click = point(x, actions.center().y);
            // 操作图标先通过标题行 hover 显示，再发送实际点击。
            cx.simulate_mouse_move(click, None, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            cx.simulate_click(click, Modifiers::none());
            cx.update(|window, cx| window.draw(cx).clear(cx));
            assert!(cx.debug_bounds("workspace-section-empty").is_some());
            assert!(cx.debug_bounds("recent-section-empty").is_none());
        }
    }

    reopen_left_panel(&mut cx);
    assert!(cx.debug_bounds("workspace-section-empty").is_some());
    assert!(cx.debug_bounds("recent-section-empty").is_none());
}

/// 本帧真实绘制的滚动条滑块;取色块,不复制组件内部的长度、位置或拖动公式。
fn scrollbar_thumb(visual: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let viewport = bounds(visual, "sidebar-session-scrollbar-viewport");
    visual.update(|window, _| {
        let colors: [gpui::Background; 2] = [
            gpui::rgb(crate::theme::SCROLLBAR_THUMB).into(),
            gpui::rgb(crate::theme::SCROLLBAR_THUMB_HOVER).into(),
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
        let color: gpui::Background = gpui::rgb(crate::theme::SIDEBAR_SCROLL_DIVIDER).into();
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
const FIXED: [&str; 9] = [
    "input-card",
    "primary-body",
    "sidepanel",
    "sidepanel-resize-handle",
    "panel-mode-work",
    "panel-mode-chat",
    "panel-entry-new-chat",
    "panel-entry-archive",
    "panel-entry-extensions",
];

/// 长列表的文件夹数:选中的目录再加 30 个,足够把最近分组推出视口。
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
            (0..LONG - 1).map(|index| selected.join(format!("rivus-long-sidebar-{index}"))),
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

/// 长列表只在自己的视口里排开:视口顶边平分扩展入口与工作区之间原有的间距,
/// 固定内容不动;滚动条与视口等高,滑块与面板右缘留出 `EDGE_GAP`;停在顶部时不画分割线。
#[gpui::test]
fn a_long_workspace_list_lays_out_inside_its_own_viewport(cx: &mut TestAppContext) {
    let (list, mut visual) = WorkspaceList::open(cx);
    list.show(&mut visual, LONG);
    list.assert_fixed(&mut visual);
    let viewport = bounds(&mut visual, "sidebar-session-lists");
    let scrollbar_viewport = bounds(&mut visual, "sidebar-session-scrollbar-viewport");
    let extensions = bounds(&mut visual, "panel-entry-extensions");
    assert_eq!(viewport.top() - extensions.bottom(), px(12.));
    assert_eq!(
        bounds(&mut visual, "workspace-section-toggle").top() - viewport.top(),
        px(12.),
        "滚动边界应平分扩展与工作区之间原有的 24px 间距"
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
    list.show(&mut visual, 16);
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
    let extensions = bounds(&mut visual, "panel-entry-extensions");
    let first_folder = bounds(&mut visual, "workspace-folder-0-toggle");
    let middle_folder = bounds(&mut visual, "workspace-folder-4-toggle");
    let initial_thumb = scrollbar_thumb(&mut visual).expect("长列表应显示可拖动的滑块");
    for position in [
        extensions.center(),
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
    let scroll_extent = bounds(&mut visual, "recent-section-empty").bottom() - viewport.bottom();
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
    let recent = bounds(&mut visual, "recent-section-toggle");
    let recent_empty = bounds(&mut visual, "recent-section-empty");
    assert!(
        recent.top() >= viewport.top() && recent_empty.bottom() <= viewport.bottom(),
        "把滑块拖到底必须能看到列表末尾的最近分组：视口 {viewport:?}，分组 {recent:?}，空态 {recent_empty:?}"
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
