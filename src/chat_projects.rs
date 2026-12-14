//! 项目页与新建流程；名称、指令、关联目录和详情选择跨页面保留，不复用工作文件夹状态。

use std::{cmp::Reverse, path::PathBuf};

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{DropdownMenu, PopupMenuItem},
    scroll::{Scrollbar, ScrollbarMode},
    tooltip::ManagedTooltipExt as _,
    v_flex, Disableable as _, Icon, Placement,
};

use crate::assets::icons;
use crate::chrome::{panel_label_icon, refined_tooltip, NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE};
use crate::folder_picker::{pick_folder, FolderPicker};
use crate::row_icon::RowIcon;
use crate::{scrollbar, theme};

mod create_dialog;

const PAGE_INSET: f32 = NAV_ITEM_INSET * 8.;
const CONTROL_H: f32 = NAV_ITEM_INSET * 7.;

struct ChatProject {
    name: SharedString,
    instructions: SharedString,
    folder: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProjectSort {
    Recent,
    Name,
}

impl ProjectSort {
    fn label(self) -> &'static str {
        match self {
            Self::Recent => "最近创建",
            Self::Name => "名称",
        }
    }
}

pub struct ChatProjects {
    /// 当前只实现界面，项目元数据保存在本次运行中；创建序号区分同名项目。
    projects: Vec<ChatProject>,
    selected: Option<usize>,
    search: Option<Entity<InputState>>,
    sort: ProjectSort,
    scroll: ScrollHandle,
    picker: FolderPicker,
}

impl ChatProjects {
    pub fn new() -> Self {
        Self::with_picker(Box::new(pick_folder))
    }

    pub(crate) fn with_picker(picker: FolderPicker) -> Self {
        Self {
            projects: Vec::new(),
            selected: None,
            search: None,
            sort: ProjectSort::Recent,
            scroll: ScrollHandle::new(),
            picker,
        }
    }

    fn create(
        &mut self,
        name: &str,
        instructions: &str,
        folder: PathBuf,
        cx: &mut Context<Self>,
    ) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        self.selected = Some(self.projects.len());
        self.projects.push(ChatProject {
            name: name.to_owned().into(),
            instructions: instructions.trim().to_owned().into(),
            folder,
        });
        self.scroll.set_offset(Point::default());
        cx.notify();
        true
    }

    fn open_project(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.projects.len() && self.selected != Some(index) {
            self.selected = Some(index);
            self.scroll.set_offset(Point::default());
            cx.notify();
        }
    }

    fn show_all(&mut self, cx: &mut Context<Self>) {
        if self.selected.take().is_some() {
            self.scroll.set_offset(Point::default());
            cx.notify();
        }
    }

    fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.take().is_none() {
            let search = cx.new(|cx| InputState::new(window, cx).placeholder("搜索项目"));
            cx.subscribe(&search, |projects, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    projects.scroll.set_offset(Point::default());
                    cx.notify();
                }
            })
            .detach();
            search.focus_handle(cx).focus(window, cx);
            self.search = Some(search);
        }
        self.scroll.set_offset(Point::default());
        cx.notify();
    }

    fn set_sort(&mut self, sort: ProjectSort, cx: &mut Context<Self>) {
        if self.sort != sort {
            self.sort = sort;
            self.scroll.set_offset(Point::default());
            cx.notify();
        }
    }

    fn visible_projects(&self, cx: &App) -> Vec<(usize, &SharedString)> {
        if self.selected.is_some() || self.projects.is_empty() {
            return Vec::new();
        }
        let query = self
            .search
            .as_ref()
            .map(|search| search.read(cx).value().trim().to_lowercase())
            .unwrap_or_default();
        // 搜索与排序只改变展示顺序；项目的创建序号始终保留，避免同名或重排后打开错项。
        let mut visible: Vec<_> = self
            .projects
            .iter()
            .enumerate()
            .map(|(index, project)| (index, &project.name))
            .filter(|(_, name)| query.is_empty() || name.to_lowercase().contains(&query))
            .collect();
        match self.sort {
            ProjectSort::Recent => visible.reverse(),
            ProjectSort::Name => {
                visible.sort_by_cached_key(|(index, name)| (name.to_lowercase(), Reverse(*index)))
            }
        }
        visible
    }

    fn open_create(&self, window: &mut Window, cx: &mut Context<Self>) {
        create_dialog::open(cx.weak_entity(), window, cx);
    }

    fn project_row(
        &self,
        index: usize,
        name: &SharedString,
        colors: &'static theme::Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        Button::new(("chat-project", index))
            .debug_selector(move || format!("chat-project-{index}"))
            .accessibility_label(format!("打开项目：{name}"))
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(rgb(colors.content_bg).into())
                    .foreground(rgb(colors.card_ink).into())
                    .hover(rgb(colors.panel_side_bg).into())
                    .active(rgb(colors.row_bg_hover).into()),
            )
            .w_full()
            .h(px(NAV_ITEM_INSET * 18.))
            .flex_none()
            .px(px(NAV_ITEM_INSET * 4.))
            .rounded(px(NAV_ITEM_INSET * 3.))
            .border_1()
            .border_color(rgba(colors.card_border))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(NAV_ITEM_INSET * 4.))
                    .child(project_icon(colors))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(NAV_ITEM_INSET))
                            .child(
                                div()
                                    .debug_selector(move || format!("chat-project-{index}-name"))
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(TEXT_SIZE + 2.))
                                    .line_height(px(TEXT_LINE_H + 3.))
                                    .child(name.clone()),
                            )
                            .child(muted_text("暂无聊天", colors)),
                    ),
            )
            .on_click(cx.listener(move |projects, _, _, cx| projects.open_project(index, cx)))
    }

    fn header(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> impl IntoElement {
        let heading = match self.selected {
            Some(index) => v_flex()
                .min_w_0()
                .items_start()
                .gap(px(NAV_ITEM_INSET * 4.))
                .child(
                    Button::new("chat-projects-back")
                        .debug_selector(|| "chat-projects-back".into())
                        .label("全部项目")
                        .ghost()
                        .text_size(px(TEXT_SIZE))
                        .h(px(CONTROL_H))
                        .px(px(NAV_ITEM_INSET * 2.))
                        .on_click(cx.listener(|projects, _, _, cx| projects.show_all(cx))),
                )
                .child(
                    h_flex()
                        .debug_selector(move || format!("chat-project-detail-{index}"))
                        .w_full()
                        .min_w_0()
                        .gap(px(NAV_ITEM_INSET * 3.))
                        .child(project_icon(colors))
                        .child(page_title(self.projects[index].name.clone())),
                )
                .child(
                    div()
                        .debug_selector(|| "chat-project-folder".into())
                        .max_w_full()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_size(px(TEXT_SIZE))
                        .line_height(px(TEXT_LINE_H))
                        .text_color(rgb(colors.panel_label))
                        .child(self.projects[index].folder.display().to_string()),
                )
                .when(!self.projects[index].instructions.is_empty(), |heading| {
                    heading.child(
                        div()
                            .debug_selector(|| "chat-project-instructions".into())
                            .max_w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(TEXT_SIZE))
                            .line_height(px(TEXT_LINE_H))
                            .text_color(rgb(colors.panel_label))
                            .child(format!(
                                "项目指令：{}",
                                self.projects[index].instructions.replace('\n', " ")
                            )),
                    )
                }),
            // 中文大标题的字形略低于行盒中心，仅校正列表页标题。
            None => v_flex()
                .min_w_0()
                .relative()
                .top(px(-1.))
                .child(page_title("项目".into())),
        };
        h_flex()
            .w_full()
            .flex_none()
            .gap(px(NAV_ITEM_INSET * 4.))
            .child(heading.flex_1())
            .when(self.selected.is_none(), |header| {
                let projects = cx.weak_entity();
                let sort = self.sort;
                let search_label = if self.search.is_some() {
                    "关闭搜索"
                } else {
                    "搜索项目"
                };
                let search_icon = if self.search.is_some() {
                    panel_label_icon(icons::X_PROJECT, search_label, Placement::Top)
                } else {
                    panel_label_icon(icons::SEARCH, search_label, Placement::Top).with_motion(
                        RowIcon::HandleFlip {
                            handle: icons::SEARCH_HANDLE,
                            lens: icons::SEARCH_LENS,
                        },
                    )
                };
                // 小图标墨迹略高于按钮文字，仅移动图形，保留整格点击范围。
                let align_icon = |icon| div().relative().top(px(1.)).child(icon);
                header.child(
                    h_flex()
                        .min_w_0()
                        .gap(px(NAV_ITEM_INSET))
                        .when_some(self.search.as_ref(), |actions, search| {
                            actions.child(
                                div()
                                    .debug_selector(|| "chat-projects-search-field".into())
                                    .w(px(PAGE_INSET * 6.))
                                    .min_w_0()
                                    .child(
                                        Input::new(search)
                                            .aria_label("搜索项目")
                                            .focus_bordered(false)
                                            .border_color(rgba(colors.input_card_border))
                                            .text_size(px(TEXT_SIZE))
                                            .h(px(CONTROL_H))
                                            .rounded(px(NAV_ITEM_INSET * 2.)),
                                    ),
                            )
                        })
                        .child(
                            icon_button(
                                "chat-projects-search",
                                search_label,
                                align_icon(search_icon),
                                colors,
                                cx,
                            )
                            .on_click(cx.listener(
                                |projects, _, window, cx| {
                                    projects.toggle_search(window, cx);
                                },
                            )),
                        )
                        .child(
                            icon_button(
                                "chat-projects-sort",
                                "排序",
                                align_icon(panel_label_icon(
                                    icons::ARROW_DOWN_UP,
                                    "排序",
                                    Placement::Top,
                                )),
                                colors,
                                cx,
                            )
                            .dropdown_menu_with_anchor(
                                Anchor::TopRight,
                                move |menu, _, _| {
                                    [ProjectSort::Recent, ProjectSort::Name].into_iter().fold(
                                        menu.min_w(px(PAGE_INSET * 5.)),
                                        |menu, choice| {
                                            let projects = projects.clone();
                                            menu.item(
                                                PopupMenuItem::new(choice.label())
                                                    .checked(choice == sort)
                                                    .on_click(move |_, _, cx| {
                                                        let _ =
                                                            projects.update(cx, |projects, cx| {
                                                                projects.set_sort(choice, cx);
                                                            });
                                                    }),
                                            )
                                        },
                                    )
                                },
                            ),
                        )
                        .child(
                            primary_button("chat-projects-create", "新建项目", false, colors, cx)
                                .debug_selector(|| "chat-projects-create".into())
                                .ml(px(NAV_ITEM_INSET * 2.))
                                .on_click(cx.listener(|projects, _, window, cx| {
                                    projects.open_create(window, cx);
                                })),
                        ),
                )
            })
    }
}

impl Render for ChatProjects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let visible = self.visible_projects(cx);
        let body = if self.selected.is_some() {
            empty_state(
                "chat-project-empty",
                "暂无聊天",
                "这个项目中的聊天会显示在这里",
                colors,
            )
            .into_any_element()
        } else if self.projects.is_empty() {
            empty_state(
                "chat-projects-empty",
                "准备开始一个项目？",
                "把同一主题的聊天整理在一起",
                colors,
            )
            .mt(px(NAV_ITEM_INSET * 6.))
            .child(
                secondary_button("chat-projects-empty-create", "新建项目", false, colors, cx)
                    .debug_selector(|| "chat-projects-empty-create".into())
                    .mt(px(NAV_ITEM_INSET))
                    .on_click(cx.listener(|projects, _, window, cx| {
                        projects.open_create(window, cx);
                    })),
            )
            .into_any_element()
        } else if visible.is_empty() {
            empty_state(
                "chat-projects-no-results",
                "未找到项目",
                "换个关键词试试",
                colors,
            )
            .into_any_element()
        } else {
            v_flex()
                .w_full()
                .flex_none()
                .gap(px(NAV_ITEM_INSET * 3.))
                .children(
                    visible
                        .into_iter()
                        .map(|(index, name)| self.project_row(index, name, colors, cx)),
                )
                .into_any_element()
        };
        v_flex()
            .id("chat-projects-page")
            .debug_selector(|| "chat-projects-page".into())
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(PAGE_INSET))
            .pt(px(PAGE_INSET))
            .pb(px(PAGE_INSET))
            .text_color(rgb(colors.card_ink))
            .child(
                v_flex()
                    .w_full()
                    .h_full()
                    .gap(px(PAGE_INSET))
                    .child(self.header(colors, cx))
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .flex_1()
                            .min_h_0()
                            .child(
                                v_flex()
                                    .id("chat-projects-scroll")
                                    .debug_selector(|| "chat-projects-scroll".into())
                                    .size_full()
                                    .overflow_y_scroll()
                                    .track_scroll(&self.scroll)
                                    .child(body),
                            )
                            .child(scrollbar::vertical(
                                Scrollbar::vertical(&self.scroll)
                                    .id("chat-projects-scrollbar")
                                    .mode(ScrollbarMode::Always),
                                "chat-projects-scrollbar-viewport",
                                colors,
                            )),
                    ),
            )
    }
}

fn page_title(title: SharedString) -> impl IntoElement {
    div()
        .debug_selector(|| "chat-projects-title".into())
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .text_size(px(TEXT_SIZE * 2.))
        .line_height(px(CONTROL_H + NAV_ITEM_INSET))
        .font_weight(FontWeight::MEDIUM)
        .child(title)
}

fn muted_text(text: &'static str, colors: &'static theme::Palette) -> impl IntoElement {
    div()
        .text_size(px(TEXT_SIZE + 1.))
        .line_height(px(TEXT_LINE_H + 1.))
        .text_color(rgb(colors.panel_label))
        .child(text)
}

fn project_icon(colors: &'static theme::Palette) -> impl IntoElement {
    h_flex()
        .size(px(CONTROL_H + NAV_ITEM_INSET * 2.))
        .flex_none()
        .justify_center()
        .rounded(px(NAV_ITEM_INSET * 3.))
        .bg(rgb(colors.panel_side_bg))
        .text_color(rgb(colors.card_ink))
        .child(
            Icon::empty()
                .path(icons::FOLDER_PROJECT)
                .size(px(icons::box_px(icons::FOLDER_PROJECT))),
        )
}

fn empty_state(
    selector: &'static str,
    title: &'static str,
    description: &'static str,
    colors: &'static theme::Palette,
) -> Div {
    v_flex()
        .debug_selector(move || selector.into())
        .w_full()
        .pt(px(PAGE_INSET * 2. + NAV_ITEM_INSET * 2.))
        .pb(px(PAGE_INSET))
        .px(px(PAGE_INSET / 2.))
        .items_center()
        .gap(px(NAV_ITEM_INSET * 3.))
        .text_center()
        .child(
            Icon::empty()
                .path(icons::BLOCKS)
                .size(px(icons::box_px(icons::BLOCKS)))
                .mb(px(NAV_ITEM_INSET * 3.)),
        )
        .child(
            div()
                .text_size(px(TEXT_SIZE + 2.))
                .line_height(px(TEXT_LINE_H + 3.))
                .text_color(rgb(colors.panel_label))
                .child(title),
        )
        .child(muted_text(description, colors))
}

fn icon_button(
    id: &'static str,
    label: &'static str,
    icon: impl IntoElement,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(gpui::transparent_black())
                .foreground(rgb(colors.card_ink).into())
                .hover(rgb(colors.row_bg_hover).into())
                .active(rgb(colors.row_bg_selected).into()),
        )
        .size(px(CONTROL_H))
        .p_0()
        .border_0()
        .rounded(px(NAV_ITEM_INSET * 2.))
        .child(h_flex().size_full().justify_center().child(icon))
}

fn primary_button(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.send_bg).into())
                .foreground(rgb(colors.send_fg).into())
                .hover(rgb(colors.send_bg_hover).into())
                .active(rgb(colors.send_bg_active).into()),
        )
        // Custom 变体默认将底色淡化；主要操作保持应用发送钮的实色与禁用对比。
        .disabled(disabled)
        .bg(rgb(if disabled {
            colors.project_control_bg
        } else {
            colors.send_bg
        }))
        .text_color(rgb(if disabled {
            colors.send_disabled_fg
        } else {
            colors.send_fg
        }))
        .h(px(CONTROL_H))
        .px(px(NAV_ITEM_INSET * 3.))
        .rounded(px(NAV_ITEM_INSET * 2.))
        .border_0()
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .font_weight(FontWeight::NORMAL)
        .child(button_label(label))
}

fn secondary_button(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.project_control_bg).into())
                .foreground(rgb(colors.card_ink).into())
                .hover(rgb(colors.tray_bg_hover).into())
                .active(rgb(colors.row_bg_selected).into()),
        )
        // Custom 会混入透明底；次级操作需要在未悬停时也保留完整按钮表面。
        .bg(rgb(colors.project_control_bg))
        .text_color(rgb(if disabled {
            colors.send_disabled_fg
        } else {
            colors.card_ink
        }))
        .disabled(disabled)
        .h(px(CONTROL_H))
        .px(px(NAV_ITEM_INSET * 2.))
        .rounded(px(NAV_ITEM_INSET * 2.))
        .border_0()
        .font_weight(FontWeight::NORMAL)
        .child(button_label(label))
}

fn button_label(label: &'static str) -> Div {
    div()
        .text_size(px(TEXT_SIZE + 2.))
        .line_height(px(TEXT_LINE_H + 3.))
        .child(label)
}
