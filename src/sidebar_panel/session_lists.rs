//! 工作区列表:标题、文件夹行与独立操作区共用一个滚动区。
//! 会话历史尚未接入,只绘制已登记目录,不增加空态与占位行。

use std::{collections::HashSet, path::PathBuf};

use gpui::*;
use gpui_component::{
    h_flex,
    scroll::{Scrollbar, ScrollbarMode},
    v_flex, Placement,
};

use super::{
    PanelView, SidebarPanel, PANEL_CONTENT_INSET, PANEL_GUTTER, PANEL_ROW_H, PANEL_ROW_PADDING,
    WORKSPACE_FOLDER_GAP,
};
use crate::assets::icons;
use crate::chrome::{panel_label_icon, NAV_ITEM_INSET, NAV_ITEM_SIZE, TEXT_LINE_H, TEXT_SIZE};
use crate::row_icon::RowIcon;
use crate::{scrollbar, theme};

const PANEL_SECTION_GAP: f32 = 24.;
/// 工作区标题的文字行高独立于操作命中盒,保持文字原有的排版节奏。
const LIST_LINE_H: f32 = 18.;

/// 工作区文件夹的值快照,用于组装本帧元素与点击闭包。
#[derive(Default)]
pub(super) struct HistoryView {
    workspaces: Vec<WorkspaceView>,
}

struct WorkspaceView {
    path: PathBuf,
    label: SharedString,
    expanded: bool,
    debug_key: String,
}

impl HistoryView {
    pub(super) fn new(folders: &[PathBuf], collapsed: &HashSet<PathBuf>) -> Self {
        let workspaces = folders
            .iter()
            .enumerate()
            .map(|(index, path)| WorkspaceView {
                path: path.clone(),
                label: path
                    .file_name()
                    .unwrap_or_else(|| path.as_os_str())
                    .to_string_lossy()
                    .into_owned()
                    .into(),
                expanded: !collapsed.contains(path),
                debug_key: format!("workspace-folder-{index}"),
            })
            .collect();
        Self { workspaces }
    }
}

/// 工作区标题左缘与模式切换器槽对齐；文件夹名与入口文字同列。
/// 外层留白与入口行一致,目录行的文字缩进放在行内。
/// 标题文字与搜索前的空白共用折叠点击区,搜索与排序在右侧独立命中。
fn workspace_section(
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    history: &HistoryView,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let root = v_flex()
        .debug_selector(|| "workspace-section".into())
        .w_full()
        .flex_none()
        // 工作区前的间距平分在线的两侧，上半留在固定区，列表初始位置不变。
        .mt(px(PANEL_SECTION_GAP / 2.))
        .px(px(PANEL_GUTTER))
        .gap(px(12.))
        .child(
            div()
                .text_size(px(TEXT_SIZE))
                .line_height(px(LIST_LINE_H))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(colors.panel_label))
                .child(workspace_header(entity, colors)),
        );
    if v.workspace_expanded && !history.workspaces.is_empty() {
        root.child(
            v_flex().w_full().min_w_0().gap(px(12.)).children(
                history
                    .workspaces
                    .iter()
                    .map(|workspace| workspace_folder(workspace, entity, colors)),
            ),
        )
    } else {
        root
    }
}

fn workspace_folder(
    workspace: &WorkspaceView,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let toggle_entity = entity.clone();
    let folder_path = workspace.path.clone();
    // 元素身份使用完整路径；调试选择器的序号只用于定位，不参与保留交互状态。
    let key = SharedString::from(format!("workspace-folder:{}", workspace.path.display()));
    let toggle_debug_key = workspace.debug_key.clone();
    let name_debug_key = workspace.debug_key.clone();
    let icon_debug_key = workspace.debug_key.clone();
    let (icon, icon_state) = if workspace.expanded {
        (icons::FOLDER_OPEN, "open")
    } else {
        (icons::FOLDER, "closed")
    };
    // 文件夹图标只跟折叠区加深:挂在整行 group 上的话,悬停右侧操作也会让它变深,
    // 读成「点这里会折叠」。
    let toggle_group = SharedString::from(format!("{key}-toggle"));
    let toggle = h_flex()
        .id(toggle_group.clone())
        .group(toggle_group.clone())
        .debug_selector(move || format!("{toggle_debug_key}-toggle"))
        .flex_1()
        .min_w_0()
        .h(px(PANEL_ROW_H))
        .items_center()
        .gap(px(WORKSPACE_FOLDER_GAP))
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .cursor_pointer()
        .on_click(move |_, _, cx| {
            toggle_entity.update(cx, |panel, cx| {
                panel.toggle_workspace_folder(folder_path.clone(), cx);
            });
        })
        .child(
            svg()
                .debug_selector(move || format!("{icon_debug_key}-icon-{icon_state}"))
                .path(icon)
                .size(px(icons::box_px(icon)))
                .flex_none()
                .text_color(rgb(colors.panel_icon))
                .group_hover(toggle_group, |s| s.text_color(rgb(colors.panel_icon_hover))),
        )
        .child(
            div()
                .debug_selector(move || format!("{name_debug_key}-name"))
                .min_w_0()
                .text_color(rgb(colors.panel_text))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(workspace.label.clone()),
        );
    h_flex()
        .id(key.clone())
        .group(key.clone())
        .w_full()
        .min_w_0()
        .px(px(PANEL_ROW_PADDING))
        .items_center()
        .rounded_md()
        .hover(|row| row.bg(rgb(colors.row_bg_hover)))
        .child(toggle)
        // 操作区与折叠区并列，点击三点或新建不会顺带收起文件夹。
        .child(section_actions(
            key,
            workspace.debug_key.clone(),
            new_chat_action(
                workspace.debug_key.clone(),
                workspace.path.clone(),
                entity,
                colors,
            ),
            colors,
        ))
}

/// 列表右侧操作共用的命中盒边长。
fn action_hit_px() -> f32 {
    icons::box_px(icons::ELLIPSIS)
}

/// 目录行的操作共用图标盒,悬停加深只作用于鼠标下的这一枚。
fn section_action_icon(path: &'static str, colors: &'static theme::Palette) -> Stateful<Div> {
    div()
        .id(path)
        .group(path)
        // 目录操作共用 17px 命中盒,换图标时保持中心和间距一致。
        .size(px(action_hit_px()))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .text_color(rgb(colors.panel_icon))
        .hover(|s| s.text_color(rgb(colors.panel_icon_hover)))
        // 直接在绘制时取悬停色,避免刚从隐藏转显示时 Icon 提前捕获了常态色。
        .child(
            svg()
                .path(path)
                .size(px(icons::box_px(path)))
                .text_color(rgb(colors.panel_icon))
                .group_hover(path, |s| s.text_color(rgb(colors.panel_icon_hover))),
        )
}

/// 文件夹行的新建先把该目录选为工作文件夹,不改变目录折叠。
fn new_chat_action(
    key: String,
    workspace: PathBuf,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> Stateful<Div> {
    let entity = entity.clone();
    section_action_icon(icons::SQUARE_PEN, colors)
        .debug_selector(move || format!("{key}-create"))
        .on_click(move |_, _, cx| {
            entity.update(cx, |panel, cx| {
                panel.new_workspace_chat(&workspace, cx);
            });
        })
}

/// 文件夹操作保持同一套尺寸、间距与悬停显隐,始终右对齐。
fn section_actions(
    group: SharedString,
    key: String,
    create: Stateful<Div>,
    colors: &'static theme::Palette,
) -> Div {
    let actions_key = key.clone();
    div()
        .debug_selector(move || format!("{actions_key}-actions"))
        .flex()
        .items_center()
        .flex_none()
        .gap(px(10.))
        // 操作图标与中文字形的视觉中心保持对齐。
        .relative()
        .top(px(1.))
        .text_color(rgb(colors.panel_icon))
        // 隐藏时仍占位，悬停不挤动名称与下方内容。
        .invisible()
        .group_hover(group, |s| s.visible())
        .child(
            section_action_icon(icons::ELLIPSIS, colors)
                .debug_selector(move || format!("{key}-more")),
        )
        .child(create)
}

fn workspace_header(
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let e = entity.clone();
    let toggle = h_flex()
        .id("workspace-section")
        .debug_selector(|| "workspace-section-toggle".into())
        // 填满右侧操作前的空白,点击搜索与排序不会触发折叠。
        .flex_1()
        .min_w_0()
        .h(px(NAV_ITEM_SIZE))
        .items_center()
        .cursor_pointer()
        .on_click(move |_, _, cx| e.update(cx, |panel, cx| panel.toggle_workspace(cx)))
        .child(
            div()
                .debug_selector(|| "workspace-section-label".into())
                .text_color(rgb(colors.panel_label))
                .child("工作区"),
        );
    h_flex()
        // 折叠区与右侧操作组并列,避免操作点击传到标题折叠。
        .debug_selector(|| "workspace-section-header".into())
        .w_full()
        .h(px(NAV_ITEM_SIZE))
        .items_center()
        .child(toggle)
        .child(
            h_flex()
                .debug_selector(|| "workspace-section-actions".into())
                .flex_none()
                .items_center()
                .gap(px(NAV_ITEM_INSET))
                .child(header_action(
                    "workspace-section-search",
                    panel_label_icon(icons::SEARCH, "搜索", Placement::Top).with_motion(
                        RowIcon::HandleFlip {
                            handle: icons::SEARCH_HANDLE,
                            lens: icons::SEARCH_LENS,
                        },
                    ),
                    colors,
                ))
                .child(header_action(
                    "workspace-section-sort",
                    panel_label_icon(icons::ARROW_DOWN_UP, "排序", Placement::Top),
                    colors,
                )),
        )
}

/// 标题操作与左栏共用命中尺寸,仅下移图形以对齐标题文字。
fn header_action(
    key: &'static str,
    icon: impl IntoElement,
    colors: &'static theme::Palette,
) -> Stateful<Div> {
    div()
        .id(key)
        .debug_selector(move || key.into())
        .size(px(NAV_ITEM_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(colors.row_bg_hover)))
        .child(div().relative().top(px(1.)).child(icon))
}

/// 工作区包在滚动视口里;视口本帧露出的范围同时交给边缘手势(见
/// `SidebarPanel::pointer_region`)。
pub(super) fn session_lists(
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    history: &HistoryView,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let scroll = v.session_scroll.clone();
    let measure = entity.clone();
    let lists = v_flex()
        .id("sidebar-session-lists")
        .debug_selector(|| "sidebar-session-lists".into())
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&v.session_scroll)
        // GPUI 按直接子项边界量滚动范围；包住工作区，把标题的外边距也计入，
        // 否则拖到底仍会差这段间距，最后一行会留在视口外。
        .child(
            v_flex()
                .w_full()
                .flex_none()
                .child(workspace_section(v, entity, history, colors)),
        );
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .mt(px(PANEL_SECTION_GAP / 2.))
        .child(
            canvas(
                move |bounds, window, cx| {
                    let visible = bounds.intersect(&window.content_mask().bounds);
                    // 只记录本帧命中范围，不发 notify，避免测量又触发一次布局。
                    measure.update(cx, |panel, _| panel.session_viewport = Some(visible));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        // 底栏开合只改变视口，允许末行被裁切；不补滚，也不添加尾部空间。
        .child(lists)
        // 覆盖层不挤窄原行；轨道只占行尾按钮外的留白，右缘保留调宽命中区。
        // 用本帧布局作为视口，避免滚动后的内容坐标或上一帧尺寸带偏滚动条。
        .child(scrollbar::vertical(
            Scrollbar::vertical(&v.session_scroll)
                .id("sidebar-session-scrollbar")
                .mode(ScrollbarMode::Always)
                .styles(|styles| {
                    styles.track(|track| track.width(px(PANEL_CONTENT_INSET - scrollbar::EDGE_GAP)))
                }),
            "sidebar-session-scrollbar-viewport",
            colors,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    // 布局会在 prepaint 中把缩短列表的偏移归零；绘制时再读共享位置，
                    // 滚轮、滑块和内容变化都能在同一帧更新分界，不另存显隐状态。
                    // 轨道回顶会产生 -0px；Pixels 的全序把它排在 0px 前，须按数值判断。
                    if f32::from(scroll.offset().y) < 0. {
                        window.paint_quad(fill(
                            Bounds::new(bounds.origin, size(bounds.size.width, px(1.))),
                            rgb(colors.sidebar_scroll_divider),
                        ));
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}
