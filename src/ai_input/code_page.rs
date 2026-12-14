//! Code 新会话页的环境、目录入口与卡外工具栏。
//! 目录直接读取共享 Project；页面切换和两个选择入口不另存一份当前目录。

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants as _},
    h_flex,
    menu::DropdownMenu,
    v_flex, Icon, Selectable,
};

use super::environments::{environment_menu, Environments};
use super::{
    card_surface, environment_icon, model_label, CARD_BORDER_W, CARD_HORIZONTAL_PAD,
    CARD_ICON_ROW_H, CARD_RADIUS,
};
use crate::assets::icons;
use crate::chrome::{BAR_SIZE, NAV_ITEM_INSET, PANEL_GUTTER, TEXT_LINE_H, TEXT_SIZE};
use crate::project::Project;
use crate::theme;

pub(super) const SETUP_MAX_W: f32 = 320.;
const SETUP_ROW_H: f32 = TEXT_LINE_H + NAV_ITEM_INSET * 6.;
// 按钮外缘贴合卡面；卡面色边框让悬停底色再内缩一档，形成同心圆角。
const SETUP_CONTROL_RADIUS: f32 = CARD_RADIUS - CARD_BORDER_W;
const CONTROL_LABEL_GAP: f32 = NAV_ITEM_INSET * 2.;
// 13px 奇数显示器与 14px 文件夹在 26px 偶数行居中时会差半像素并向下取整，
// Code 工具栏单独上移 1px 让可见轮廓落到同一行像素，同时保持布局占位。
const MONITOR_OPTICAL_RISE: f32 = 1.;

pub(super) fn header(colors: &'static theme::Palette) -> impl IntoElement {
    h_flex()
        .debug_selector(|| "code-page-header".into())
        .w_full()
        .h(px(BAR_SIZE))
        .flex_none()
        // 页内顶部留白复用面板的间距尺度。
        .mt(px(PANEL_GUTTER))
        .px(px(NAV_ITEM_INSET * 5.))
        // 页标题与模式切换共用字号和行高，奇数行盒在栏高内保持整像素居中。
        .text_size(px(TEXT_SIZE + 1.))
        .line_height(px(TEXT_LINE_H + 2.))
        .text_color(rgb(colors.panel_label))
        .child("新会话")
}

/// 中央入口只占输入卡上方的剩余空间，多行草稿增高时随 flex 收缩。
pub(super) fn setup(
    project: &Entity<Project>,
    environments: &Entity<Environments>,
    colors: &'static theme::Palette,
    cx: &App,
) -> impl IntoElement {
    let folder = project.read(cx).label();
    let folder_hint = folder.is_none().then_some("开始前必选");
    let environment = setup_control(
        control("code-setup-environment", "选择环境", colors, cx),
        colors,
        cx,
    )
    .child(
        h_flex()
            .w_full()
            .gap(px(CONTROL_LABEL_GAP))
            .text_size(px(TEXT_SIZE))
            .line_height(px(TEXT_LINE_H))
            .child("选择环境")
            .child(icon(icons::CHEVRON_DOWN)),
    );
    let environment_card = setup_card(colors)
        .id("code-setup-environment-card")
        .when_some(folder, |card, label| {
            card.child(
                h_flex()
                    .debug_selector(|| "code-selected-folder".into())
                    .w_full()
                    .min_w_0()
                    .h(px(SETUP_ROW_H))
                    .px(px(CARD_HORIZONTAL_PAD))
                    .gap(px(CONTROL_LABEL_GAP))
                    .border_b(px(CARD_BORDER_W))
                    .border_color(rgba(colors.card_border))
                    // 目录摘要只展示信息，环境菜单仍由下面的按钮打开。
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(icon(icons::FOLDER_TRAY))
                    .child(folder_label("code-selected-folder", label)),
            )
        });
    v_flex()
        .debug_selector(|| "code-setup-area".into())
        .w_full()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .child(
            v_flex()
                .debug_selector(|| "code-setup".into())
                .w_full()
                .max_w(px(SETUP_MAX_W))
                .flex_none()
                .gap(px(NAV_ITEM_INSET * 2.))
                .child(environment_menu(
                    SetupEnvironmentTrigger {
                        card: environment_card,
                        button: environment,
                    },
                    Anchor::TopLeft,
                    environments,
                ))
                .child(setup_card(colors).child(setup_control(
                    folder_button(
                        "code-setup-folder",
                        "选择文件夹".into(),
                        None,
                        folder_hint,
                        project,
                        colors,
                        cx,
                    ),
                    colors,
                    cx,
                ))),
        )
}

/// 弹层以卡片外框为锚点；内层按钮被描边内缩，不能用于遮住下方卡片。
#[derive(IntoElement)]
struct SetupEnvironmentTrigger {
    card: Stateful<Div>,
    button: Button,
}

impl Styled for SetupEnvironmentTrigger {
    fn style(&mut self) -> &mut StyleRefinement {
        self.card.style()
    }
}

impl InteractiveElement for SetupEnvironmentTrigger {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.card.interactivity()
    }
}

impl Selectable for SetupEnvironmentTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.button = self.button.selected(selected);
        self
    }

    fn is_selected(&self) -> bool {
        self.button.is_selected()
    }

    fn open(mut self, open: bool) -> Self {
        self.button = self.button.open(open);
        self
    }

    fn is_open(&self) -> bool {
        self.button.is_open()
    }
}

impl DropdownMenu for SetupEnvironmentTrigger {}

impl RenderOnce for SetupEnvironmentTrigger {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.card.child(self.button)
    }
}

pub(super) fn context_bar(
    project: &Entity<Project>,
    environments: &Entity<Environments>,
    colors: &'static theme::Palette,
    cx: &App,
) -> impl IntoElement {
    let environment_label = environments.read(cx).label();
    let environment_path = environments.read(cx).target().icon();
    let environment = control("code-environment-picker", "选择环境", colors, cx)
        .accessibility_label(environment_label.clone())
        .min_w_0()
        .flex_shrink_1()
        .child(
            h_flex()
                .min_w_0()
                .gap(px(CONTROL_LABEL_GAP))
                .text_size(px(TEXT_SIZE))
                .line_height(px(TEXT_LINE_H))
                .child(
                    environment_icon("code-monitor-icon", environment_path).when(
                        environment_path == icons::MONITOR,
                        |icon| {
                            icon.mt(px(-MONITOR_OPTICAL_RISE))
                                .mb(px(MONITOR_OPTICAL_RISE))
                        },
                    ),
                )
                .child(
                    div()
                        .debug_selector(|| "code-current-environment".into())
                        .min_w_0()
                        .max_w(px(SETUP_MAX_W / 2.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(environment_label),
                ),
        );
    let label = project
        .read(cx)
        .label()
        .unwrap_or_else(|| "选择文件夹".into());
    h_flex()
        .debug_selector(|| "code-model-row".into())
        .w_full()
        .flex_none()
        .h(px(CARD_ICON_ROW_H))
        .mt(px(NAV_ITEM_INSET * 2.))
        .px(px(CARD_HORIZONTAL_PAD + CARD_BORDER_W))
        .gap(px(NAV_ITEM_INSET * 3.))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(NAV_ITEM_INSET))
                .child(
                    // 纵向容器让菜单锚点横向贴合剩余空间，长名称只在按钮内截断。
                    v_flex()
                        .min_w(px(icons::box_px(icons::PLUS_ATTACHMENT)
                            + CONTROL_LABEL_GAP
                            + NAV_ITEM_INSET * 2.
                            + TEXT_SIZE * 2.))
                        .flex_shrink_1()
                        // 菜单与触发控件一起抵消命中内衬，保持图标中轴及弹层左缘对齐。
                        .ml(px(-NAV_ITEM_INSET))
                        .child(environment_menu(
                            environment,
                            Anchor::BottomLeft,
                            environments,
                        )),
                )
                .child(
                    folder_button(
                        "code-folder-picker",
                        label,
                        Some(icons::FOLDER_TRAY),
                        None,
                        project,
                        colors,
                        cx,
                    )
                    // 窄窗口也要给目录图标和两个字留出空间。
                    .min_w(px(icons::box_px(icons::FOLDER_TRAY)
                        + CONTROL_LABEL_GAP
                        + NAV_ITEM_INSET * 2.
                        + TEXT_SIZE * 2.))
                    .flex_shrink_1(),
                ),
        )
        .child(div().flex_none().child(model_label(colors)))
}

fn setup_card(colors: &'static theme::Palette) -> Div {
    card_surface(colors)
        .shadow(vec![BoxShadow {
            color: rgba(colors.card_shadow_near).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: false,
        }])
        .min_w_0()
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .text_color(rgb(colors.card_ink))
}

fn setup_control(button: Button, colors: &'static theme::Palette, cx: &App) -> Button {
    // 卡面色边框只收窄高亮，保留整行命中范围；内衬等量扣除以保持图文位置。
    button
        .custom(control_variant(colors, cx).color(rgb(colors.input_bg).into()))
        .w_full()
        .h(px(SETUP_ROW_H))
        .border(px(NAV_ITEM_INSET))
        .px(px(CARD_HORIZONTAL_PAD - NAV_ITEM_INSET))
        .rounded(px(SETUP_CONTROL_RADIUS))
}

fn folder_button(
    id: &'static str,
    label: SharedString,
    leading_icon: Option<&'static str>,
    hint: Option<&'static str>,
    project: &Entity<Project>,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    let project = project.clone();
    control(id, "选择文件夹", colors, cx)
        .child(
            h_flex()
                .w_full()
                .min_w_0()
                .gap(px(CONTROL_LABEL_GAP))
                .text_size(px(TEXT_SIZE))
                .line_height(px(TEXT_LINE_H))
                .when_some(leading_icon, |row, path| {
                    row.child(
                        h_flex()
                            .debug_selector(move || format!("{id}-icon"))
                            .flex_none()
                            .child(icon(path)),
                    )
                })
                .child(folder_label(id, label))
                .when_some(hint, |row, hint| {
                    row.child(
                        div()
                            .debug_selector(move || format!("{id}-hint"))
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(rgb(colors.text_placeholder))
                            .child(hint),
                    )
                }),
        )
        .on_click(move |_, window, cx| {
            project.update(cx, |project, cx| project.pick(window, cx));
        })
}

fn folder_label(id: &'static str, label: SharedString) -> Div {
    div()
        .debug_selector(move || format!("{id}-label"))
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_middle()
        .child(label)
}

fn control(
    id: &'static str,
    label: &'static str,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .custom(control_variant(colors, cx))
        .h(px(CARD_ICON_ROW_H))
        .px(px(NAV_ITEM_INSET))
        .border_0()
        .rounded(px(NAV_ITEM_INSET))
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .font_weight(FontWeight::NORMAL)
}

fn control_variant(colors: &'static theme::Palette, cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgba(0).into())
        .foreground(rgb(colors.card_ink).into())
        .hover(rgb(colors.card_bg_hover).into())
        .active(rgb(colors.card_bg_hover).into())
}

fn icon(path: &'static str) -> impl IntoElement {
    Icon::empty()
        .path(path)
        .size(px(icons::box_px(path)))
        .flex_none()
}
