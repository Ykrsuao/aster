//! 列表区:工作区与最近两个分组共用一个滚动区,标题、空态与行尾操作同一套样式。
//! 会话历史尚未接入,分组与文件夹下只有空态。

use std::{collections::HashSet, path::PathBuf};

use gpui::{prelude::FluentBuilder, *};
use gpui_component::{h_flex, scroll::Scrollbar, v_flex, Icon};

use super::{
    PanelEntry, PanelView, SidebarPanel, PANEL_CONTENT_INSET, PANEL_GUTTER, PANEL_ROW_H,
    PANEL_ROW_PADDING, WORKSPACE_FOLDER_GAP,
};
use crate::assets::icons;
use crate::chrome::{hover_ink, TEXT_LINE_H, TEXT_SIZE};
use crate::{scrollbar, theme};

const PANEL_SECTION_GAP: f32 = 24.;
/// 分组标题与空态文字的行高。它们不在定高行里居中,不受 `TEXT_LINE_H` 取奇数的约束;
/// 分组标题的点击条与它同高,正好一行字。
const LIST_LINE_H: f32 = 18.;

/// 文件夹下的空态与文件夹名同列。
fn session_label_inset() -> f32 {
    PANEL_ROW_PADDING + icons::box_px(icons::FOLDER) + WORKSPACE_FOLDER_GAP
}

/// 两个列表分组共用折叠交互,各自保留展开状态。
#[derive(Clone, Copy)]
pub(super) enum ListSection {
    Workspace,
    Recent,
}

impl ListSection {
    /// [`SidebarPanel::sections_expanded`] 的下标。
    pub(super) fn idx(self) -> usize {
        match self {
            Self::Workspace => 0,
            Self::Recent => 1,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Workspace => "workspace-section",
            Self::Recent => "recent-section",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Workspace => "工作区",
            Self::Recent => "最近",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Workspace => "暂无工作区",
            Self::Recent => "暂无聊天",
        }
    }
}

/// 工作区文件夹的值快照,用于组装本帧元素与点击闭包。
/// 会话历史尚未接入,每个文件夹下只显示空态。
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

/// 列表区的一个分组:小号实字标题 + 可读的次级空态。
///
/// 分组标题左缘与入口行图标同列；会话名与文件夹名、入口文字同列。
/// 外层留白与入口行一致，文字缩进放在行内，让整行反馈保持相同宽度。
/// 标题文字与箭头共用连续点击区域,右侧操作按钮独立;不需要底色矩形。
/// 灰纸上的空态与白色输入卡占位符分档,避免状态文字在灰底上过淡。
/// 分组之间不画分隔线(与「面板和纸靠色差分界」同规矩)。
fn list_section(
    section: ListSection,
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    history: &HistoryView,
) -> impl IntoElement {
    let expanded = v.sections_expanded[section.idx()];
    let root = v_flex()
        .w_full()
        .flex_none()
        // 工作区前的间距平分在线的两侧，上半留在固定区，列表初始位置不变。
        .mt(px(match section {
            ListSection::Workspace => PANEL_SECTION_GAP / 2.,
            ListSection::Recent => PANEL_SECTION_GAP,
        }))
        .px(px(PANEL_GUTTER))
        .gap(px(12.))
        .child(
            div()
                .px(px(PANEL_ROW_PADDING))
                .text_size(px(TEXT_SIZE))
                .line_height(px(LIST_LINE_H))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::PANEL_LABEL))
                .child(section_header(section, expanded, entity)),
        );
    // 空态卸载后 gap 也随之消失,后面的分组自然上移。
    if expanded {
        if let ListSection::Workspace = section {
            if !history.workspaces.is_empty() {
                return root.child(
                    v_flex().w_full().min_w_0().gap(px(12.)).children(
                        history
                            .workspaces
                            .iter()
                            .map(|workspace| workspace_folder(workspace, entity)),
                    ),
                );
            }
        }
        root.child(
            div()
                .debug_selector(move || format!("{}-empty", section.key()))
                .px(px(PANEL_ROW_PADDING))
                .text_size(px(TEXT_SIZE))
                .line_height(px(LIST_LINE_H))
                .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                .child(section.empty()),
        )
    } else {
        root
    }
}

fn workspace_folder(workspace: &WorkspaceView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let toggle_entity = entity.clone();
    let folder_path = workspace.path.clone();
    // 元素身份使用完整路径；调试选择器的序号只用于定位，不参与保留交互状态。
    let key = SharedString::from(format!("workspace-folder:{}", workspace.path.display()));
    let toggle_debug_key = workspace.debug_key.clone();
    let name_debug_key = workspace.debug_key.clone();
    let empty_debug_key = workspace.debug_key.clone();
    let icon = if workspace.expanded {
        icons::FOLDER_OPEN
    } else {
        icons::FOLDER
    };
    let toggle = h_flex()
        .id(SharedString::from(format!("{key}-toggle")))
        .debug_selector(move || format!("{toggle_debug_key}-toggle"))
        .flex_1()
        .min_w_0()
        .h(px(PANEL_ROW_H))
        .items_center()
        .gap(px(WORKSPACE_FOLDER_GAP))
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .text_color(rgb(theme::TEXT_MUTED))
        .cursor_pointer()
        .hover(|row| row.text_color(rgb(theme::ICON_STRONG)))
        .on_click(move |_, _, cx| {
            toggle_entity.update(cx, |panel, cx| {
                panel.toggle_workspace_folder(folder_path.clone(), cx);
            });
        })
        .child(
            Icon::empty()
                .path(icon)
                .size(px(icons::box_px(icon)))
                .flex_none(),
        )
        .child(
            div()
                .debug_selector(move || format!("{name_debug_key}-name"))
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .child(workspace.label.clone()),
        );
    let row = h_flex()
        .id(key.clone())
        .group(key.clone())
        .w_full()
        .min_w_0()
        .px(px(PANEL_ROW_PADDING))
        .items_center()
        .rounded_md()
        .hover(|row| row.bg(rgb(theme::ROW_BG_HOVER)))
        .child(toggle)
        // 操作区与折叠区并列，点击三点或新建不会顺带收起文件夹。
        .child(section_actions(
            key,
            workspace.debug_key.clone(),
            new_chat_action(
                workspace.debug_key.clone(),
                Some(workspace.path.clone()),
                entity,
            ),
        ));
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(6.))
        .child(row)
        // 尚未接入会话历史,展开的文件夹下只有空态;文字与文件夹名同列。
        .when(workspace.expanded, |folder| {
            folder.child(
                div()
                    .debug_selector(move || format!("{empty_debug_key}-empty"))
                    .ml(px(session_label_inset()))
                    .mr(px(PANEL_ROW_PADDING))
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LIST_LINE_H))
                    .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                    .child(ListSection::Recent.empty()),
            )
        })
}

/// 列表右侧操作共用的命中盒边长。
fn action_hit_px() -> f32 {
    icons::box_px(icons::PLUS)
}

/// 列表右侧共用裸图标,悬停加深只作用于鼠标下的这一枚。
fn section_action_icon(path: &'static str) -> Stateful<Div> {
    div()
        .id(path)
        .group(path)
        // 分组操作共用 17px 命中盒,换图标时保持中心和间距一致。
        .size(px(action_hit_px()))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        // 常态保留加号的分量校正;悬停恢复不透明,达到左栏相同的加深色。
        .opacity(if path == icons::PLUS { 0.85 } else { 1. })
        .hover(|s| s.text_color(rgb(hover_ink())).opacity(1.))
        // 直接在绘制时取悬停色,避免刚从隐藏转显示时 Icon 提前捕获了常态色。
        .child(
            svg()
                .path(path)
                .size(px(icons::box_px(path)))
                .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                .group_hover(path, |s| s.text_color(rgb(hover_ink()))),
        )
}

/// 文件夹与最近共用新建入口:文件夹行的新建先把该目录选为工作文件夹。
fn new_chat_action(
    key: String,
    workspace: Option<PathBuf>,
    entity: &Entity<SidebarPanel>,
) -> Stateful<Div> {
    let entity = entity.clone();
    section_action_icon(icons::SQUARE_PEN)
        .debug_selector(move || format!("{key}-create"))
        .on_click(move |_, _, cx| {
            entity.update(cx, |panel, cx| {
                if let Some(workspace) = &workspace {
                    panel.new_workspace_chat(workspace, cx);
                } else {
                    panel.select_entry(PanelEntry::NewChat, cx);
                }
            });
        })
}

/// 保留同一套尺寸、间距和悬停显隐，文件夹与分组的操作区始终右对齐。
fn section_actions(group: SharedString, key: String, create: Stateful<Div>) -> Div {
    let actions_key = key.clone();
    div()
        .debug_selector(move || format!("{actions_key}-actions"))
        .flex()
        .items_center()
        .flex_none()
        .gap(px(10.))
        // 沿用分组操作图标的视觉中心补偿。
        .relative()
        .top(px(1.))
        .text_color(rgb(theme::PANEL_EMPTY_TEXT))
        // 隐藏时仍占位，悬停不挤动名称与下方内容。
        .invisible()
        .group_hover(group, |s| s.visible())
        .child(section_action_icon(icons::ELLIPSIS).debug_selector(move || format!("{key}-more")))
        .child(create)
}

fn section_header(
    section: ListSection,
    expanded: bool,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let create = match section {
        ListSection::Workspace => {
            let entity = entity.clone();
            section_action_icon(icons::PLUS)
                .debug_selector(move || format!("{}-create", section.key()))
                .on_click(move |_, window, cx| {
                    let project = entity.read(cx).project.clone();
                    project.update(cx, |project, cx| project.pick(window, cx));
                })
        }
        ListSection::Recent => new_chat_action(section.key().into(), None, entity),
    };
    let e = entity.clone();
    let toggle = h_flex()
        .id(section.key())
        .debug_selector(move || format!("{}-toggle", section.key()))
        // 填满标题右侧空白,操作按钮仍在独立的兄弟元素内。
        .flex_1()
        .h(px(LIST_LINE_H))
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .on_click(move |_, _, cx| e.update(cx, |panel, cx| panel.toggle_section(section, cx)))
        .child(
            div()
                .debug_selector(move || format!("{}-label", section.key()))
                .child(section.label()),
        )
        .child(
            div()
                .debug_selector(move || format!("{}-chevron", section.key()))
                .size(px(icons::box_px(icons::CHEVRON_DOWN)))
                .flex_none()
                // 展开时只在标题行悬停显示;收起时常显,隐藏仍保留占位。
                .when(expanded, |el| {
                    el.invisible().group_hover(section.key(), |s| s.visible())
                })
                .child(
                    Icon::empty()
                        .path(icons::CHEVRON_DOWN)
                        .size(px(icons::box_px(icons::CHEVRON_DOWN)))
                        // 中文字形中心略低于行盒中心,只下移绘制层,保持命中盒居中。
                        .relative()
                        .top(px(1.))
                        // 展开向下,收起向右;仅翻转方向,不增加开合动画。
                        .transform(Transformation::rotate(percentage(if expanded {
                            0.
                        } else {
                            0.75
                        }))),
                ),
        );
    h_flex()
        .id((section.key(), 0_usize))
        .group(section.key())
        .w_full()
        .items_center()
        .justify_between()
        .child(toggle)
        .child(section_actions(
            section.key().into(),
            section.key().into(),
            create,
        ))
}

/// 两组包在同一个滚动视口里;视口本帧露出的范围同时交给边缘手势(见
/// `SidebarPanel::pointer_region`)。
pub(super) fn session_lists(
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    history: &HistoryView,
) -> impl IntoElement {
    let scroll = v.session_scroll.clone();
    let measure = entity.clone();
    let lists = v_flex()
        .id("sidebar-session-lists")
        .debug_selector(|| "sidebar-session-lists".into())
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&v.session_scroll)
        // GPUI 按直接子项边界量滚动范围；包住两组，把首组的外边距也计入，
        // 否则拖到底仍会差这段间距，最后一行会留在视口外。
        .child(
            v_flex()
                .w_full()
                .flex_none()
                .child(list_section(ListSection::Workspace, v, entity, history))
                .child(list_section(ListSection::Recent, v, entity, history)),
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
                .styles(|styles| {
                    styles.track(|track| track.width(px(PANEL_CONTENT_INSET - scrollbar::EDGE_GAP)))
                }),
            "sidebar-session-scrollbar-viewport",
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
                            rgb(theme::SIDEBAR_SCROLL_DIVIDER),
                        ));
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
}
