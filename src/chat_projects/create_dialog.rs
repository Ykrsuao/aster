//! 两种来源各有独立表单；名称、指令与目录确认后一起保存，不影响工作区托盘。

use std::{cell::Cell, rc::Rc};

use gpui_component::{
    dialog::{Confirm, DialogEntrance},
    input::{Enter, Textarea, TextareaState},
    FocusableExt as _, WindowExt as _,
};

use super::*;
use crate::folder_picker::PickOutcome;

pub(super) fn open(projects: WeakEntity<ChatProjects>, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let form = cx.new(|cx| CreateProjectForm::new(projects, window, cx));
    // 初次聚焦属于一次打开，弹层重绘不能抢回用户已经切换的焦点。
    let initial_focus = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        if initial_focus.replace(false) {
            form.read(cx).start_focus.clone().focus(window, cx);
        }
        let colors = theme::colors(cx);
        let title = form.read(cx).step.title();
        let confirm = form.clone();
        let close = form.clone();
        let dismiss = form.clone();
        dialog
            .title(
                h_flex()
                    .w_full()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(TEXT_SIZE + 2.))
                            .line_height(px(TEXT_LINE_H + 3.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        icon_button(
                            "close-create-chat-project",
                            "关闭",
                            h_flex()
                                .id("project-icon-tooltip")
                                .relative()
                                .size_full()
                                .justify_center()
                                .managed_tooltip(refined_tooltip("关闭"))
                                .child(
                                    Icon::empty()
                                        .path(icons::X_PROJECT)
                                        .size(px(icons::box_px(icons::X_PROJECT))),
                                ),
                            colors,
                            cx,
                        )
                        .size(px(TEXT_LINE_H + 3.))
                        .on_dialog_click(move |_, window, cx| {
                            dismiss.update(cx, |form, cx| form.dismiss(window, cx));
                        }),
                    ),
            )
            .close_button(false)
            .w(px(520.))
            .centered()
            .entrance(DialogEntrance::None)
            .p(px(PAGE_INSET / 2.))
            .rounded(px(NAV_ITEM_INSET * 3.))
            .bg(rgb(colors.content_bg))
            .border_color(rgba(colors.card_border))
            .on_ok(move |_, _, cx| confirm.update(cx, |form, cx| form.submit(cx)))
            .on_close(move |_, _, cx| close.update(cx, |form, _| form.closed = true))
            .child(form.clone())
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CreateStep {
    Choose,
    New,
    Existing,
}

impl CreateStep {
    fn title(self) -> &'static str {
        match self {
            Self::Choose => "新建项目",
            Self::New => "开始新项目",
            Self::Existing => "使用已有文件夹",
        }
    }
}

struct CreateProjectForm {
    name: Entity<InputState>,
    instructions: Entity<TextareaState>,
    projects: WeakEntity<ChatProjects>,
    step: CreateStep,
    folder: Option<PathBuf>,
    start_focus: FocusHandle,
    location_focus: FocusHandle,
    picking: bool,
    submitted: bool,
    closed: bool,
}

impl CreateProjectForm {
    fn new(
        projects: WeakEntity<ChatProjects>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("项目名称"));
        let instructions = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .submit_on_enter(false)
                .placeholder("告诉 Aster 如何在这个项目中工作（可选）")
        });
        cx.subscribe_in(
            &name,
            window,
            |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => {
                    if form.submit(cx) {
                        window.close_dialog(cx);
                    }
                }
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        )
        .detach();
        Self {
            name,
            instructions,
            projects,
            step: CreateStep::Choose,
            folder: None,
            start_focus: cx.focus_handle(),
            location_focus: cx.focus_handle(),
            picking: false,
            submitted: false,
            closed: false,
        }
    }

    fn enter_source(&mut self, step: CreateStep, window: &mut Window, cx: &mut Context<Self>) {
        if self.picking || self.closed {
            return;
        }
        self.step = step;
        self.folder = None;
        self.name
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.instructions
            .update(cx, |input, cx| input.set_value("", window, cx));
        match step {
            CreateStep::Choose => self.start_focus.focus(window, cx),
            CreateStep::New => self.name.focus_handle(cx).focus(window, cx),
            CreateStep::Existing => self.location_focus.focus(window, cx),
        }
        cx.notify();
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closed = true;
        window.close_dialog(cx);
    }

    fn pick_location(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.step == CreateStep::Choose || self.picking || self.closed {
            return;
        }
        let initial_folder = self.folder.clone();
        let Ok(picking) = self.projects.update(cx, |projects, cx| {
            (projects.picker)(window, initial_folder, cx)
        }) else {
            return;
        };
        self.picking = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = picking.await;
            let _ = this.update_in(cx, |form, window, cx| {
                form.picking = false;
                // 选择器可能晚于弹层关闭返回；旧请求不能更新另一轮新建或抢走焦点。
                if form.closed {
                    return;
                }
                match outcome {
                    PickOutcome::Chosen(folder) => {
                        if form.step == CreateStep::Existing {
                            let name = form.name.read(cx).value();
                            let previous_name = form.folder.as_deref().map(folder_name);
                            // 更换目录只更新自动带入的名称，保留用户已经改写的名称与指令。
                            if name.trim().is_empty()
                                || previous_name.as_deref() == Some(name.as_ref())
                            {
                                form.name.update(cx, |input, cx| {
                                    input.set_value(folder_name(&folder), window, cx)
                                });
                            }
                        }
                        form.folder = Some(folder);
                        form.location_focus.focus(window, cx);
                        cx.notify();
                    }
                    PickOutcome::Cancelled => cx.notify(),
                    PickOutcome::Failed(error) => {
                        eprintln!("folder picker failed: {error}");
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn can_submit(&self, cx: &App) -> bool {
        self.step != CreateStep::Choose
            && self.folder.is_some()
            && !self.name.read(cx).value().trim().is_empty()
            && !self.submitted
            && !self.picking
            && !self.closed
    }

    /// 键盘与按钮共用提交判据；两种来源都必须确认目录，单次表单至多提交一次。
    fn submit(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.can_submit(cx) {
            return false;
        }
        let Some(folder) = self.folder.clone() else {
            return false;
        };
        let name = self.name.read(cx).value();
        let instructions = self.instructions.read(cx).value();
        self.submitted = self
            .projects
            .update(cx, |projects, cx| {
                projects.create(&name, &instructions, folder, cx)
            })
            .unwrap_or(false);
        self.submitted
    }

    fn choices(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> impl IntoElement {
        v_flex()
            .debug_selector(|| "create-chat-project-choices".into())
            .w_full()
            .gap(px(NAV_ITEM_INSET * 4.))
            .child(
                v_flex()
                    .text_size(px(TEXT_SIZE + 2.))
                    .line_height(px(TEXT_LINE_H + 3.))
                    .text_color(rgb(colors.panel_label))
                    .child("为持续的工作创建一个专属空间。")
                    .child("从空白项目开始，或选择电脑上的现有文件夹。"),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET * 2.))
                    .child(
                        source_card(
                            "start-chat-project",
                            "从零开始",
                            "设置项目名称、指令和保存位置。",
                            icons::PLUS_ATTACHMENT,
                            colors,
                            cx,
                        )
                        .track_focus(&self.start_focus)
                        .disabled(self.picking)
                        .on_dialog_click(cx.listener(
                            |form, _, window, cx| form.enter_source(CreateStep::New, window, cx),
                        )),
                    )
                    .child(
                        source_card(
                            "choose-chat-project-folder",
                            "使用已有文件夹",
                            "选择电脑上的文件夹作为项目目录。",
                            icons::FOLDER_TRAY,
                            colors,
                            cx,
                        )
                        .disabled(self.picking)
                        .on_dialog_click(cx.listener(
                            |form, _, window, cx| {
                                form.enter_source(CreateStep::Existing, window, cx)
                            },
                        )),
                    ),
            )
    }

    fn fields(&self, colors: &'static theme::Palette) -> Div {
        v_flex()
            .w_full()
            .gap(px(NAV_ITEM_INSET * 4.))
            .child(
                v_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET))
                    .child(field_label("名称"))
                    .child(
                        div()
                            .debug_selector(|| "chat-project-name-field".into())
                            .w_full()
                            .child(
                                Input::new(&self.name)
                                    .aria_label("项目名称")
                                    .disabled(self.picking)
                                    .focus_bordered(false)
                                    .border_color(rgba(colors.input_card_border))
                                    .text_size(px(TEXT_SIZE + 2.))
                                    .h(px(CONTROL_H + NAV_ITEM_INSET))
                                    .rounded(px(NAV_ITEM_INSET * 2.)),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET))
                    .child(field_label("项目指令"))
                    .child(
                        div()
                            .debug_selector(|| "chat-project-instructions-field".into())
                            .w_full()
                            .border_1()
                            .border_color(rgba(colors.input_card_border))
                            .rounded(px(NAV_ITEM_INSET * 2.))
                            .child(
                                Textarea::new(&self.instructions)
                                    .aria_label("项目指令")
                                    .disabled(self.picking)
                                    .bordered(false)
                                    .text_size(px(TEXT_SIZE + 2.))
                                    .line_height(px(TEXT_LINE_H + 3.))
                                    .h(px(NAV_ITEM_INSET * 18.)),
                            ),
                    ),
            )
    }

    fn new_form(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        v_flex()
            .debug_selector(|| "create-chat-project-form".into())
            .w_full()
            .gap(px(NAV_ITEM_INSET * 4.))
            .child(self.fields(colors))
            .child(
                v_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET))
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .child(field_label("选择项目位置"))
                            .child(
                                h_flex()
                                    .id("chat-project-location-help")
                                    .size(px(TEXT_LINE_H + 3.))
                                    .justify_center()
                                    .text_color(rgb(colors.panel_label))
                                    .managed_tooltip(refined_tooltip(
                                        "选择这个项目在电脑上使用的文件夹。",
                                    ))
                                    .child(
                                        Icon::empty()
                                            .path(icons::INFO)
                                            .size(px(icons::box_px(icons::INFO))),
                                    ),
                            ),
                    )
                    .child(self.location_button(colors, cx)),
            )
            .child(self.footer(colors, cx))
    }

    fn existing_form(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        v_flex()
            .debug_selector(|| "create-chat-project-existing".into())
            .w_full()
            .gap(px(NAV_ITEM_INSET * 4.))
            .child(
                div()
                    .text_size(px(TEXT_SIZE + 2.))
                    .line_height(px(TEXT_LINE_H + 3.))
                    .text_color(rgb(colors.panel_label))
                    .child("选择一个已有文件夹作为项目目录。你可以添加项目指令，说明这个项目的目标和工作方式。名称会根据文件夹自动填入，创建前可以修改。"),
            )
            .child(self.location_button(colors, cx))
            .when(self.folder.is_some(), |form| form.child(self.fields(colors)))
            .child(self.footer(colors, cx))
    }

    fn location_button(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Button {
        let button = Button::new("choose-chat-project-location")
            .debug_selector(|| "choose-chat-project-location".into())
            .accessibility_label("选择项目文件夹")
            .track_focus(&self.location_focus)
            .focus_ring(false)
            .w_full()
            .disabled(self.picking)
            .text_size(px(TEXT_SIZE + 2.))
            .rounded(px(NAV_ITEM_INSET * 2.))
            .on_dialog_click(cx.listener(|form, _, window, cx| form.pick_location(window, cx)));
        if self.step == CreateStep::Existing && self.folder.is_none() {
            return button
                .custom(
                    ButtonCustomVariant::new(cx)
                        .color(rgb(colors.project_control_bg).into())
                        .foreground(rgb(colors.card_ink).into())
                        .hover(rgb(colors.tray_bg_hover).into())
                        .active(rgb(colors.row_bg_selected).into()),
                )
                .bg(rgb(colors.project_control_bg))
                .text_color(rgb(if self.picking {
                    colors.send_disabled_fg
                } else {
                    colors.card_ink
                }))
                .h(px(CONTROL_H))
                .border_0()
                .child(
                    h_flex()
                        .gap(px(NAV_ITEM_INSET * 2.))
                        .child(
                            Icon::empty()
                                .path(icons::FOLDER_TRAY)
                                .size(px(icons::box_px(icons::FOLDER_TRAY))),
                        )
                        .child(button_label(if self.picking {
                            "正在选择文件夹…"
                        } else {
                            "选择文件夹"
                        })),
                );
        }
        let label = if self.picking {
            "正在选择文件夹…".to_owned()
        } else {
            self.folder
                .as_ref()
                .map(|folder| folder.display().to_string())
                .unwrap_or_else(|| "选择文件夹…".to_owned())
        };
        button
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(rgb(colors.content_bg).into())
                    .foreground(rgb(colors.panel_label).into())
                    .hover(rgb(colors.project_control_bg).into())
                    .active(rgb(colors.row_bg_selected).into()),
            )
            .bg(rgb(colors.content_bg))
            .h(px(NAV_ITEM_INSET * 10.))
            .px(px(NAV_ITEM_INSET * 3.))
            .border_1()
            .border_color(rgba(colors.card_border))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(NAV_ITEM_INSET * 2.))
                    .child(
                        Icon::empty()
                            .path(icons::FOLDER_TRAY)
                            .size(px(icons::box_px(icons::FOLDER_TRAY))),
                    )
                    .child(
                        div()
                            .when(self.folder.is_some(), |label| {
                                label.debug_selector(|| "chat-project-selected-folder".into())
                            })
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_left()
                            .child(label),
                    )
                    .when(self.folder.is_some(), |row| {
                        row.child(div().flex_none().text_size(px(TEXT_SIZE)).child("更改"))
                    }),
            )
    }

    fn footer(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        h_flex()
            .w_full()
            .gap(px(NAV_ITEM_INSET * 2.))
            .when(self.step == CreateStep::New, |footer| {
                footer.mt(px(NAV_ITEM_INSET * 4.)).child(
                    h_flex()
                        .gap(px(NAV_ITEM_INSET))
                        .text_size(px(TEXT_SIZE + 1.))
                        .line_height(px(TEXT_LINE_H + 1.))
                        .text_color(rgb(colors.panel_label))
                        .child(
                            Icon::empty()
                                .path(icons::BRAIN)
                                .size(px(icons::box_px(icons::BRAIN))),
                        )
                        .child("记忆暂未启用"),
                )
            })
            .child(div().flex_1())
            .child(
                secondary_button("back-to-project-sources", "返回", self.picking, colors, cx)
                    .debug_selector(|| "back-to-project-sources".into())
                    .on_dialog_click(cx.listener(|form, _, window, cx| {
                        form.enter_source(CreateStep::Choose, window, cx)
                    })),
            )
            .child(
                primary_button(
                    "confirm-chat-project",
                    if self.step == CreateStep::New {
                        "创建"
                    } else {
                        "创建项目"
                    },
                    !self.can_submit(cx),
                    colors,
                    cx,
                )
                .debug_selector(|| "confirm-chat-project".into())
                .on_dialog_click(cx.listener(|form, _, window, cx| {
                    if form.submit(cx) {
                        window.close_dialog(cx);
                    }
                })),
            )
    }
}

impl Render for CreateProjectForm {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let content = match self.step {
            CreateStep::Choose => self.choices(colors, cx).into_any_element(),
            CreateStep::New => self.new_form(colors, cx).into_any_element(),
            CreateStep::Existing => self.existing_form(colors, cx).into_any_element(),
        };
        v_flex()
            .id("create-chat-project-dialog")
            .w_full()
            .text_color(rgb(colors.card_ink))
            // 名称的 Enter 已处理，指令的 Enter 用于换行，均不能冒泡成弹层确认。
            .on_action(|_: &Enter, _, cx| cx.stop_propagation())
            .child(content)
    }
}

fn folder_name(folder: &std::path::Path) -> String {
    folder
        .file_name()
        .unwrap_or(folder.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn field_label(label: &'static str) -> Div {
    div()
        .text_size(px(TEXT_SIZE + 2.))
        .line_height(px(TEXT_LINE_H + 3.))
        .child(label)
}

fn source_card(
    id: &'static str,
    label: &'static str,
    description: &'static str,
    icon: &'static str,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.content_bg).into())
                .foreground(rgb(colors.card_ink).into())
                .hover(rgb(colors.project_control_bg).into())
                .active(rgb(colors.row_bg_selected).into()),
        )
        .bg(rgb(colors.content_bg))
        .w_full()
        .h(px(NAV_ITEM_INSET * 18.))
        .px(px(NAV_ITEM_INSET * 4.))
        .rounded(px(NAV_ITEM_INSET * 3.))
        // 两种来源共用细边框，自动聚焦时不额外强调默认入口。
        .focus_ring(false)
        .border_1()
        .border_color(rgba(colors.card_border))
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(px(NAV_ITEM_INSET * 3.))
                .child(
                    h_flex()
                        .size(px(NAV_ITEM_INSET * 10.))
                        .flex_none()
                        .justify_center()
                        .rounded(px(NAV_ITEM_INSET * 2.))
                        .bg(rgb(colors.panel_side_bg))
                        .border_1()
                        .border_color(rgba(colors.card_border))
                        .child(Icon::empty().path(icon).size(px(icons::box_px(icon)))),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .text_left()
                        .child(
                            div()
                                .text_size(px(TEXT_SIZE + 2.))
                                .line_height(px(TEXT_LINE_H + 3.))
                                .font_weight(FontWeight::NORMAL)
                                .child(label),
                        )
                        .child(muted_text(description, colors)),
                )
                .child(
                    Icon::empty()
                        .path(icons::CHEVRON_RIGHT)
                        .size(px(icons::box_px(icons::CHEVRON_RIGHT))),
                ),
        )
}

/// Dialog 将 Enter 映射成 Confirm；在按钮处接住，键盘与点击才会执行同一操作。
trait DialogButtonExt {
    fn on_dialog_click(
        self,
        activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self;
}

impl DialogButtonExt for Button {
    fn on_dialog_click(
        self,
        activate: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let activate = Rc::new(activate);
        let click = activate.clone();
        self.on_click(move |event, window, cx| click(event, window, cx))
            .on_action(move |_: &Confirm, window, cx| {
                cx.stop_propagation();
                activate(&ClickEvent::default(), window, cx);
            })
    }
}

#[cfg(test)]
mod tests;
