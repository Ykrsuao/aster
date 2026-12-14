//! 新建环境只提交一份完整配置；目录选择和变量编辑在确认前都属于表单草稿。

use std::{cell::Cell, collections::HashSet, path::PathBuf, rc::Rc};

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    dialog::{Confirm, DialogEntrance, DialogTitle},
    h_flex,
    input::{Enter, Input, InputEvent, InputState, Textarea, TextareaState},
    menu::{DropdownMenu, PopupMenuItem},
    v_flex, ActiveTheme as _, Disableable as _, FocusableExt as _, Icon, Side, WindowExt as _,
};

use super::{EnvironmentProfile, Environments, ExecutionTarget};
use crate::ai_input::{CARD_BORDER_W, CARD_RADIUS};
use crate::assets::icons;
use crate::chrome::{NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE};
use crate::folder_picker::{pick_folder, PickOutcome};
use crate::theme;

const FORM_WIDTH: f32 = 520.;
const FORM_INSET: f32 = NAV_ITEM_INSET * 4.;
const FORM_RADIUS: f32 = CARD_RADIUS + NAV_ITEM_INSET;
const FORM_TEXT_SIZE: f32 = TEXT_SIZE + 2.;
const FORM_LINE_H: f32 = TEXT_LINE_H + 3.;
const FIELD_HEIGHT: f32 = NAV_ITEM_INSET * 10.;
const BUTTON_HEIGHT: f32 = NAV_ITEM_INSET * 7.;
const HEADER_HEIGHT: f32 = FORM_LINE_H;
// Dialog 与菜单各有一圈边框；菜单表面与表单里的运行位置控件等宽。
const TARGET_MENU_WIDTH: f32 = FORM_WIDTH - FORM_INSET * 2. - CARD_BORDER_W * 4.;

pub(super) fn open(environments: WeakEntity<Environments>, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let form = cx.new(|cx| EnvironmentForm::new(environments, window, cx));
    let initial_focus = Cell::new(true);
    window.open_dialog(cx, move |dialog, window, cx| {
        // 打开时只聚焦一次，重绘不能抢走运行位置或变量编辑区的焦点。
        if initial_focus.replace(false) {
            form.read(cx).name.focus_handle(cx).focus(window, cx);
        }
        let colors = theme::colors(cx);
        let confirm = form.clone();
        let close = form.clone();
        dialog
            .w(px(FORM_WIDTH))
            .centered()
            .entrance(DialogEntrance::None)
            .p(px(FORM_INSET))
            .pt(px(FORM_INSET - NAV_ITEM_INSET))
            .rounded(px(FORM_RADIUS))
            .close_button(false)
            .bg(rgb(colors.content_bg))
            .border_color(rgba(colors.card_border))
            .on_ok(move |_, window, cx| {
                confirm.update(cx, |form, cx| {
                    if form.editing_variables {
                        form.finish_variables(window, cx);
                    } else {
                        form.submit(window, cx);
                    }
                    false
                })
            })
            .on_close(move |_, _, cx| close.update(cx, |form, _| form.closed = true))
            .child(form.clone())
    });
}

struct EnvironmentForm {
    environments: WeakEntity<Environments>,
    name: Entity<InputState>,
    variables: Entity<TextareaState>,
    target: ExecutionTarget,
    folder: Option<PathBuf>,
    editing_variables: bool,
    variables_focus: FocusHandle,
    error: Option<SharedString>,
    picking: bool,
    submitting: bool,
    closed: bool,
}

impl EnvironmentForm {
    fn new(
        environments: WeakEntity<Environments>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("我的应用"));
        let variables = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(8)
                .submit_on_enter(false)
                .placeholder("NODE_ENV=development\nRUST_LOG=info")
        });
        cx.subscribe_in(
            &name,
            window,
            |form, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { shift: false, .. } => {
                    form.submit(window, cx);
                }
                InputEvent::Change => {
                    form.error = None;
                    cx.notify();
                }
                _ => {}
            },
        )
        .detach();
        cx.subscribe(&variables, |form, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                form.error = None;
                cx.notify();
            }
        })
        .detach();
        let target = environments
            .upgrade()
            .map(|environments| environments.read(cx).target())
            .unwrap_or(ExecutionTarget::Computer);
        Self {
            environments,
            name,
            variables,
            target,
            folder: None,
            editing_variables: false,
            variables_focus: cx.focus_handle(),
            error: None,
            picking: false,
            submitting: false,
            closed: false,
        }
    }

    fn can_submit(&self, cx: &App) -> bool {
        !self.picking
            && !self.editing_variables
            && !self.submitting
            && !self.closed
            && !self.name.read(cx).value().trim().is_empty()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_submit(cx) {
            return;
        }
        let variables = match parse_variables(&self.variables.read(cx).value()) {
            Ok(variables) => variables,
            Err(error) => {
                self.editing_variables = true;
                self.variables.focus_handle(cx).focus(window, cx);
                self.error = Some(error);
                cx.notify();
                return;
            }
        };
        let profile = EnvironmentProfile {
            name: self.name.read(cx).value(),
            target: self.target.clone(),
            folder: self.folder.clone(),
            variables,
        };
        let Some(environments) = self.environments.upgrade() else {
            self.error = Some("环境选择器已关闭，请重新打开表单。".into());
            cx.notify();
            return;
        };
        let check = environments
            .read(cx)
            .project
            .clone()
            .update(cx, |project, cx| {
                project.check_folder(profile.folder.clone(), cx)
            });
        self.submitting = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let check = check.await;
            _ = this.update_in(cx, |form, window, cx| {
                // 校验期间允许取消，关闭的表单不能写入目录或关掉下一轮弹窗。
                if form.closed {
                    return;
                }
                form.submitting = false;
                match form
                    .environments
                    .update(cx, |state, cx| state.create_profile(profile, check, cx))
                {
                    Ok(Ok(())) => {
                        form.closed = true;
                        window.close_dialog(cx);
                    }
                    result => {
                        form.error = Some(match result {
                            Ok(Err(error)) => error,
                            _ => "环境选择器已关闭，请重新打开表单。".into(),
                        });
                        cx.notify();
                    }
                }
            });
        })
        .detach();
    }

    fn edit_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing_variables = true;
        self.error = None;
        self.variables.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn back_to_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 两页共用同一份草稿；返回只换页面，不触发创建或丢弃输入。
        self.editing_variables = false;
        self.error = None;
        self.variables_focus.focus(window, cx);
        cx.notify();
    }

    fn finish_variables(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match parse_variables(&self.variables.read(cx).value()) {
            Ok(_) => self.back_to_form(window, cx),
            Err(error) => {
                self.error = Some(error);
                self.variables.focus_handle(cx).focus(window, cx);
                cx.notify();
            }
        }
    }

    fn pick_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.picking || self.closed || self.submitting {
            return;
        }
        let picking = pick_folder(window, self.folder.clone(), cx);
        self.picking = true;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let outcome = picking.await;
            _ = this.update_in(cx, |form, _, cx| {
                form.picking = false;
                // 选择器可晚于取消返回；不能回写新一轮表单或共享工作文件夹。
                if form.closed || form.submitting {
                    return;
                }
                match outcome {
                    PickOutcome::Chosen(folder) => {
                        form.folder = Some(folder);
                        form.error = None;
                    }
                    PickOutcome::Cancelled => {}
                    PickOutcome::Failed(error) => {
                        eprintln!("选择环境文件夹失败: {error}");
                        form.error = Some("无法打开文件夹选择器，请重试。".into());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn target_picker(
        &self,
        colors: &'static theme::Palette,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let form = cx.entity().downgrade();
        let selected = self.target.clone();
        let distributions = self
            .environments
            .upgrade()
            .map(|environments| environments.read(cx).distributions.clone())
            .unwrap_or_default();
        button("code-environment-target", "运行位置", colors, cx)
            .w_full()
            .h(px(FIELD_HEIGHT))
            .px(px(FORM_INSET))
            .rounded(px(CARD_RADIUS))
            .disabled(self.picking || self.submitting)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(NAV_ITEM_INSET * 2.))
                    .text_size(px(FORM_TEXT_SIZE))
                    .line_height(px(FORM_LINE_H))
                    .justify_between()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.target.label()),
                    )
                    .child(icon(icons::CHEVRON_RIGHT).rotate(radians(std::f32::consts::FRAC_PI_2))),
            )
            .dropdown_menu(move |menu, _, _| {
                std::iter::once(ExecutionTarget::Computer)
                    .chain(distributions.iter().cloned().map(ExecutionTarget::Wsl))
                    .fold(
                        menu.shadow(false)
                            .min_w(px(TARGET_MENU_WIDTH))
                            .max_w(px(TARGET_MENU_WIDTH))
                            .check_side(Side::Right),
                        |menu, target| {
                            let form = form.clone();
                            menu.item(
                                PopupMenuItem::new(target.label())
                                    .checked(target == selected)
                                    .on_click(move |_, _, cx| {
                                        _ = form.update(cx, |form, cx| {
                                            if form.target != target
                                                && !form.closed
                                                && !form.submitting
                                            {
                                                form.target = target.clone();
                                                form.folder = None;
                                                form.error = None;
                                                cx.notify();
                                            }
                                        });
                                    }),
                            )
                        },
                    )
            })
    }
}

impl EnvironmentForm {
    fn header(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        h_flex()
            .w_full()
            .h(px(HEADER_HEIGHT))
            .gap(px(NAV_ITEM_INSET * 2.))
            .when(self.editing_variables, |header| {
                header.child(activate(
                    button(
                        "code-environment-variables-back",
                        "返回新建环境",
                        colors,
                        cx,
                    )
                    .w(px(HEADER_HEIGHT + NAV_ITEM_INSET))
                    .h(px(HEADER_HEIGHT + NAV_ITEM_INSET))
                    .p_0()
                    .border_0()
                    .child(icon(icons::CHEVRON_RIGHT).rotate(radians(std::f32::consts::PI))),
                    cx.listener(|form, _, window, cx| form.back_to_form(window, cx)),
                ))
            })
            .child(
                DialogTitle::new()
                    .flex_1()
                    .text_size(px(TEXT_SIZE + 4.))
                    .line_height(px(HEADER_HEIGHT))
                    .child(if self.editing_variables {
                        "环境变量"
                    } else {
                        "新建环境"
                    }),
            )
            .child(activate(
                button("code-environment-close", "关闭", colors, cx)
                    .w(px(BUTTON_HEIGHT))
                    .h(px(BUTTON_HEIGHT))
                    // 关闭热区向外侧留白延伸，图标与标题保持同一中线。
                    .mr(px(-NAV_ITEM_INSET * 2.))
                    .p_0()
                    .border_0()
                    .child(icon(icons::X_DIALOG)),
                cx.listener(|form, _, window, cx| {
                    form.closed = true;
                    window.close_dialog(cx);
                }),
            ))
    }

    fn overview(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        let variables = parse_variables(&self.variables.read(cx).value());
        let variables_invalid = variables.is_err();
        let variables_summary = match variables {
            Ok(variables) if variables.is_empty() => "此环境尚无变量".to_owned(),
            Ok(variables) => format!("已设置 {} 个变量", variables.len()),
            Err(_) => "变量格式需要检查".to_owned(),
        };
        let folder_label = self
            .folder
            .as_ref()
            .map(|folder| folder.display().to_string())
            .unwrap_or_else(|| "选择会话启动时使用的文件夹。".to_owned());
        v_flex()
            .w_full()
            .gap(px(FORM_INSET))
            .child(
                field("名称").child(
                    div()
                        .debug_selector(|| "code-environment-name".into())
                        .w_full()
                        .child(
                            Input::new(&self.name)
                                .aria_label("环境名称")
                                .disabled(self.picking || self.submitting)
                                .focus_bordered(false)
                                // Input 的 h 只作用于多行输入；单行用布局约束固定高度。
                                .min_h(px(FIELD_HEIGHT))
                                .max_h(px(FIELD_HEIGHT))
                                .px(px(FORM_INSET))
                                .rounded(px(CARD_RADIUS))
                                .text_size(px(FORM_TEXT_SIZE))
                                .line_height(px(FORM_LINE_H))
                                .border_color(rgba(colors.card_border)),
                        ),
                ),
            )
            .child(
                v_flex()
                    .w_full()
                    .gap(px(NAV_ITEM_INSET * 3.))
                    .child(field("运行位置").child(self.target_picker(colors, cx)))
                    .child(
                        v_flex()
                            .w_full()
                            .gap(px(NAV_ITEM_INSET * 2.))
                            .child(
                                h_flex().w_full().justify_between().child("文件夹").child(
                                    activate(
                                        button("code-environment-folder", "添加文件夹", colors, cx)
                                            .disabled(self.picking || self.submitting)
                                            .child(
                                                h_flex()
                                                    .gap(px(NAV_ITEM_INSET * 2.))
                                                    .text_size(px(FORM_TEXT_SIZE))
                                                    .line_height(px(FORM_LINE_H))
                                                    .child(icon(icons::PLUS_SMALL))
                                                    .child(if self.picking {
                                                        "正在选择…"
                                                    } else if self.folder.is_some() {
                                                        "更改"
                                                    } else {
                                                        "添加"
                                                    }),
                                            ),
                                        cx.listener(|form, _, window, cx| {
                                            form.pick_folder(window, cx)
                                        }),
                                    ),
                                ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .min_h(px(FIELD_HEIGHT + NAV_ITEM_INSET * 2.))
                                    .px(px(FORM_INSET))
                                    .gap(px(NAV_ITEM_INSET * 2.))
                                    .rounded(px(CARD_RADIUS))
                                    .border_1()
                                    .border_color(rgba(colors.card_border))
                                    .when(self.folder.is_none(), |row| row.border_dashed())
                                    .when(self.folder.is_some(), |row| {
                                        row.child(icon(icons::FOLDER_TRAY))
                                    })
                                    .child(
                                        div()
                                            .debug_selector(|| {
                                                "code-environment-folder-label".into()
                                            })
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis_middle()
                                            .text_color(rgb(colors.panel_label))
                                            .child(folder_label),
                                    ),
                            ),
                    )
                    .child(activate(
                        button("code-environment-variables", "环境变量", colors, cx)
                            .track_focus(&self.variables_focus)
                            .disabled(self.picking || self.submitting)
                            .w_full()
                            .h(px(FORM_LINE_H * 2.
                                + NAV_ITEM_INSET * 7.
                                + CARD_BORDER_W * 2.))
                            .px(px(FORM_INSET + NAV_ITEM_INSET))
                            .rounded(px(FORM_RADIUS))
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .child(
                                        v_flex()
                                            .text_left()
                                            .text_size(px(FORM_TEXT_SIZE))
                                            .line_height(px(FORM_LINE_H))
                                            .child("环境变量")
                                            .child(
                                                div()
                                                    .text_color(if variables_invalid {
                                                        cx.theme().danger
                                                    } else {
                                                        rgb(colors.panel_label).into()
                                                    })
                                                    .child(variables_summary),
                                            ),
                                    )
                                    .child(
                                        icon(icons::CHEVRON_RIGHT)
                                            .text_color(rgb(colors.panel_label)),
                                    ),
                            ),
                        cx.listener(|form, _, window, cx| form.edit_variables(window, cx)),
                    )),
            )
    }

    fn variable_editor(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        v_flex()
            .w_full()
            .gap(px(FORM_INSET))
            .child(
                div()
                    .text_color(rgb(colors.panel_label))
                    .child("设置此环境中使用的变量。"),
            )
            .child(
                field("环境变量").child(
                    div()
                        .debug_selector(|| "code-environment-variable-editor".into())
                        .w_full()
                        .border_1()
                        .border_color(rgba(colors.card_border))
                        .rounded(px(CARD_RADIUS))
                        .overflow_hidden()
                        .child(
                            Textarea::new(&self.variables)
                                .aria_label("环境变量，每行 NAME=value")
                                .bordered(false)
                                .h(px(FORM_INSET * 11.))
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(FORM_TEXT_SIZE))
                                .line_height(px(FORM_LINE_H)),
                        ),
                ),
            )
            .child(
                div()
                    .text_color(rgb(colors.panel_label))
                    .child("每行填写 NAME=value，值可为空。"),
            )
    }

    fn footer(&self, colors: &'static theme::Palette, cx: &Context<Self>) -> Div {
        h_flex()
            .w_full()
            .pt(px(FORM_INSET))
            .justify_end()
            .gap(px(NAV_ITEM_INSET * 2.))
            .when(self.editing_variables, |footer| {
                footer.child(activate(
                    primary_button("code-environment-variables-done", "完成", true, colors, cx),
                    cx.listener(|form, _, window, cx| form.finish_variables(window, cx)),
                ))
            })
            .when(!self.editing_variables, |footer| {
                footer
                    .child(activate(
                        button("code-environment-cancel", "取消", colors, cx)
                            .border_0()
                            .custom(
                                ButtonCustomVariant::new(cx)
                                    .color(rgb(colors.project_control_bg).into())
                                    .foreground(rgb(colors.card_ink).into())
                                    .hover(rgb(colors.row_bg_hover).into())
                                    .active(rgb(colors.row_bg_selected).into()),
                            )
                            // Custom 会淡化常态底色，次级操作用实色保持层次。
                            .bg(rgb(colors.project_control_bg))
                            .child(label("取消")),
                        cx.listener(|form, _, window, cx| {
                            form.closed = true;
                            window.close_dialog(cx);
                        }),
                    ))
                    .child(activate(
                        primary_button(
                            "code-environment-create",
                            if self.submitting {
                                "正在检查…"
                            } else {
                                "创建环境"
                            },
                            self.can_submit(cx),
                            colors,
                            cx,
                        ),
                        cx.listener(|form, _, window, cx| form.submit(window, cx)),
                    ))
            })
    }
}

impl Render for EnvironmentForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        v_flex()
            .id("code-environment-form")
            .debug_selector(|| "code-environment-form".into())
            .w_full()
            .gap(px(FORM_INSET))
            .font_family(cx.theme().font_family.clone())
            .text_size(px(FORM_TEXT_SIZE))
            .line_height(px(FORM_LINE_H))
            .text_color(rgb(colors.card_ink))
            // 名称的 Enter 已处理，环境变量的 Enter 保留换行语义。
            .on_action(|_: &Enter, _, cx| cx.stop_propagation())
            .child(self.header(colors, cx))
            .child(if self.editing_variables {
                self.variable_editor(colors, cx)
            } else {
                self.overview(colors, cx)
            })
            .when_some(self.error.clone(), |form, error| {
                form.child(
                    div()
                        .debug_selector(|| "code-environment-error".into())
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .child(self.footer(colors, cx))
    }
}

fn field(label: &'static str) -> Div {
    v_flex().w_full().gap(px(NAV_ITEM_INSET * 3.)).child(label)
}

fn icon(path: &'static str) -> Icon {
    Icon::empty()
        .path(path)
        .size(px(icons::box_px(path)))
        .flex_none()
}

fn label(text: &'static str) -> Div {
    // Button 的内部文字容器自带字号；在内容上指定才能与表单标签保持一致。
    div()
        .text_size(px(FORM_TEXT_SIZE))
        .line_height(px(FORM_LINE_H))
        .child(text)
}

fn button(
    id: &'static str,
    label: &'static str,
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
        .h(px(BUTTON_HEIGHT))
        .px(px(NAV_ITEM_INSET * 2.))
        .rounded(px(CARD_RADIUS - NAV_ITEM_INSET / 2.))
        .border_1()
        .border_color(rgba(colors.card_border))
        .focus_ring(false)
        .font_weight(FontWeight::NORMAL)
        .text_size(px(FORM_TEXT_SIZE))
        .line_height(px(FORM_LINE_H))
}

fn primary_button(
    id: &'static str,
    text: &'static str,
    enabled: bool,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    button(id, text, colors, cx)
        .child(label(text))
        .disabled(!enabled)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.send_bg).into())
                .foreground(rgb(colors.send_fg).into())
                .hover(rgb(colors.send_bg_hover).into())
                .active(rgb(colors.send_bg_active).into()),
        )
        .border_0()
        .bg(rgb(if enabled {
            colors.send_bg
        } else {
            colors.send_disabled_bg
        }))
        .text_color(rgb(if enabled {
            colors.send_fg
        } else {
            colors.send_disabled_fg
        }))
}

/// Dialog 将 Enter 映射为 Confirm；按钮仍应执行自己的动作。
fn activate(
    button: Button,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    let handler = Rc::new(handler);
    let click = handler.clone();
    button
        .on_click(move |event, window, cx| click(event, window, cx))
        .on_action(move |_: &Confirm, window, cx| {
            cx.stop_propagation();
            handler(&ClickEvent::default(), window, cx);
        })
}

fn parse_variables(value: &str) -> Result<Vec<(SharedString, SharedString)>, SharedString> {
    let mut names = HashSet::new();
    let mut variables = Vec::new();
    for line in value.lines().filter(|line| !line.trim().is_empty()) {
        let Some((name, value)) = line.split_once('=') else {
            return Err("环境变量需要使用 NAME=value 格式。".into());
        };
        let name = name.trim();
        let mut chars = name.chars();
        if !chars
            .next()
            .is_some_and(|c| c == '_' || c.is_ascii_alphabetic())
            || !chars.all(|c| c == '_' || c.is_ascii_alphanumeric())
        {
            return Err("变量名只能使用字母、数字和下划线，且不能以数字开头。".into());
        }
        if !names.insert(name.to_owned()) {
            return Err(format!("变量名 {name} 重复。请保留一项。").into());
        }
        variables.push((name.to_owned().into(), value.to_owned().into()));
    }
    Ok(variables)
}

#[cfg(test)]
mod tests {
    use super::{parse_variables, EnvironmentForm, Environments};
    use crate::project::Project;
    use gpui::{AppContext as _, TestAppContext};

    #[gpui::test]
    fn cancelled_folder_validation_cannot_commit_a_profile(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let project = cx.new(|_| Project::new());
        let environments = cx.new(|_| Environments::new(project.clone()));
        let visual = cx.add_empty_window();
        let form = visual.update(|window, cx| {
            let form = cx.new(|cx| EnvironmentForm::new(environments.downgrade(), window, cx));
            form.update(cx, |form, cx| {
                form.name
                    .update(cx, |name, cx| name.set_value("构建", window, cx));
                form.folder = Some(std::env::temp_dir());
                form.submit(window, cx);
                assert!(!form.can_submit(cx));
                form.closed = true;
            });
            form
        });
        visual.run_until_parked();
        visual.read(|cx| {
            assert!(form.read(cx).closed);
            assert!(environments.read(cx).profiles.is_empty());
            assert!(project.read(cx).folders().is_empty());
        });
    }

    #[test]
    fn variable_values_keep_spaces_equals_and_empty_values() {
        let variables =
            parse_variables("  NAME =value=with spaces  \r\nEMPTY=\r\n\r\n_KEY=1").unwrap();
        let values: Vec<_> = variables
            .iter()
            .map(|(name, value)| (name.as_ref(), value.as_ref()))
            .collect();
        assert_eq!(
            values,
            [
                ("NAME", "value=with spaces  "),
                ("EMPTY", ""),
                ("_KEY", "1")
            ]
        );
    }

    #[test]
    fn invalid_and_repeated_variable_names_block_creation() {
        for value in [
            "missing_equals",
            "=value",
            "1NAME=value",
            "A-B=value",
            "A=1\nA=2",
        ] {
            assert!(
                parse_variables(value).is_err(),
                "unexpected valid input: {value}"
            );
        }
        assert!(parse_variables(" \n\t").unwrap().is_empty());
    }
}
