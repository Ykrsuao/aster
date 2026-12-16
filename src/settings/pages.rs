//! 内容沿用 ChatGPT 的分类，使用编辑器式平铺设置行；未接入的服务明确展示为不可用。

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{
    button::{Button, ButtonCustomVariant, ButtonVariants},
    h_flex,
    menu::{DropdownMenu, PopupMenuItem},
    switch::Switch,
    v_flex, ActiveTheme as _, Disableable as _, Selectable as _,
};

use super::{icon, SettingsPage, CONTENT_INSET, CONTROL_H, INSET, SETTING_LINE_H};
use crate::assets::icons;
use crate::chrome::{NAV_ITEM_INSET, TEXT_SIZE};
use crate::preferences::{editor_key, Preferences, SendShortcut};
use crate::theme::{self, ThemeChoice};

/// 分组的标题、正文与定位一起登记；导航直接读同一份顺序，不再维护第二份标题名单。
pub(super) struct PageContent {
    scroll: ScrollHandle,
    sections: Vec<Section>,
    tail: Option<fn(&'static theme::Palette) -> Div>,
}

struct Section {
    title: &'static str,
    body: fn(&'static theme::Palette, &App) -> Div,
    anchor: ScrollAnchor,
}

impl PageContent {
    pub(super) fn new(page: SettingsPage, scroll: ScrollHandle) -> Self {
        let content = Self {
            scroll,
            sections: Vec::new(),
            tail: None,
        };
        match page {
            SettingsPage::General => general_page(content),
            SettingsPage::Appearance => appearance_page(content),
            SettingsPage::Shortcuts => content.section("输入与编辑", shortcuts_rows),
            SettingsPage::Voice => content.section("语音", |colors, _| {
                placeholder_rows(
                    &[
                        ("语音输入", "使用麦克风输入消息。", "暂未启用"),
                        ("语音对话", "通过语音与 Aster 交流。", "暂未启用"),
                    ],
                    colors,
                )
            }),
            SettingsPage::Storage => content.section("本地存储", |colors, _| {
                placeholder_rows(
                    &[("聊天记录", "保存的聊天记录与附件将在这里管理。", "暂无记录")],
                    colors,
                )
            }),
            SettingsPage::Configuration => content.section("模型配置", |colors, _| {
                placeholder_rows(
                    &[(
                        "模型服务",
                        "连接模型服务后，在这里管理运行配置。",
                        "尚未连接",
                    )],
                    colors,
                )
            }),
            SettingsPage::Personalization => content
                .section("个性化", |colors, _| {
                    placeholder_rows(
                        &[
                            ("自定义指令", "告诉 Aster 你希望如何获得回复。", "暂未启用"),
                            ("记忆", "在聊天之间保留你的偏好。", "暂未启用"),
                        ],
                        colors,
                    )
                })
                .tail(|colors| {
                    empty_state(
                        icons::USER_ROUND,
                        "个人资料尚未开放",
                        "登录后，可在这里管理称呼和个人偏好。",
                        colors,
                    )
                }),
            SettingsPage::Plugins => content.tail(|colors| {
                empty_state(
                    icons::PLUG,
                    "尚未添加插件",
                    "可在聊天中使用的应用和工具会显示在这里。",
                    colors,
                )
            }),
            SettingsPage::ComputerUse => content.section("电脑操控", |colors, _| {
                rows(colors).child(setting_row(
                    "使用电脑",
                    "连接模型并启用电脑操控后，可与桌面应用交互。",
                    unavailable_switch("settings-computer-use", "使用电脑"),
                    colors,
                ))
            }),
            SettingsPage::Browser => content.section("浏览器", |colors, _| {
                placeholder_rows(
                    &[
                        ("默认浏览器", "打开外部网页时使用的浏览器。", "系统默认"),
                        ("内置浏览器", "在 Aster 窗口中浏览网页。", "暂未启用"),
                    ],
                    colors,
                )
            }),
            SettingsPage::Hooks => content.tail(|colors| {
                empty_state(
                    icons::WEBHOOK,
                    "尚未配置钩子",
                    "钩子可在指定事件发生时运行操作。",
                    colors,
                )
            }),
            SettingsPage::Connections => content.tail(|colors| {
                empty_state(
                    icons::GLOBE,
                    "尚未添加连接",
                    "远程主机与服务连接会显示在这里。",
                    colors,
                )
            }),
            SettingsPage::Git => content.section("版本控制", |colors, _| {
                placeholder_rows(
                    &[
                        ("Git 集成", "在项目中查看变更、提交和分支。", "暂未启用"),
                        ("提交偏好", "设置提交消息与分支习惯。", "暂未开放"),
                    ],
                    colors,
                )
            }),
            SettingsPage::Environments => content.tail(|colors| {
                empty_state(
                    icons::COMPUTER,
                    "尚未配置环境",
                    "项目的运行环境和初始化配置会显示在这里。",
                    colors,
                )
            }),
            SettingsPage::Worktrees => content.tail(|colors| {
                empty_state(
                    icons::ARROW_UP_RIGHT,
                    "暂无工作树",
                    "用于并行工作的独立 Git 目录会显示在这里。",
                    colors,
                )
            }),
        }
    }

    fn section(
        mut self,
        title: &'static str,
        body: fn(&'static theme::Palette, &App) -> Div,
    ) -> Self {
        self.sections.push(Section {
            title,
            body,
            anchor: ScrollAnchor::for_handle(self.scroll.clone()),
        });
        self
    }

    fn tail(mut self, tail: fn(&'static theme::Palette) -> Div) -> Self {
        self.tail = Some(tail);
        self
    }

    pub(super) fn section_titles(&self) -> impl ExactSizeIterator<Item = &'static str> + '_ {
        self.sections.iter().map(|section| section.title)
    }

    pub(super) fn scroll_to(&self, index: usize, window: &mut Window, cx: &mut App) {
        self.sections[index].anchor.scroll_to(window, cx);
    }

    pub(super) fn render(&self, colors: &'static theme::Palette, cx: &App) -> Div {
        match (self.sections.as_slice(), self.tail) {
            ([], Some(tail)) => tail(colors),
            ([section], None) => section.render(0, colors, cx),
            _ => v_flex()
                .gap(px(CONTENT_INSET))
                .children(
                    self.sections
                        .iter()
                        .enumerate()
                        .map(|(index, section)| section.render(index, colors, cx)),
                )
                .when_some(self.tail, |column, tail| column.child(tail(colors))),
        }
    }
}

impl Section {
    fn render(&self, index: usize, colors: &'static theme::Palette, cx: &App) -> Div {
        let title = self.title;
        v_flex()
            .debug_selector(move || format!("settings-body-section-{index}"))
            .w_full()
            .flex_none()
            .child(
                div()
                    .id(SharedString::from(format!("settings-section-{title}")))
                    .debug_selector(move || format!("settings-section-{title}"))
                    .anchor_scroll(Some(self.anchor.clone()))
                    .pb(px(NAV_ITEM_INSET * 2.))
                    .border_b_1()
                    .border_color(rgba(colors.settings_border))
                    .text_color(rgb(colors.panel_label))
                    .text_size(px(TEXT_SIZE))
                    .child(title),
            )
            .child((self.body)(colors, cx))
    }
}

fn note(text: &'static str, colors: &theme::Palette) -> Div {
    div()
        .text_size(px(TEXT_SIZE))
        .line_height(px(SETTING_LINE_H))
        .text_color(rgb(colors.panel_label))
        .child(text)
}

fn rows(colors: &theme::Palette) -> Div {
    v_flex()
        .w_full()
        .flex_none()
        .border_b_1()
        .border_color(rgba(colors.settings_border))
}

fn divider(colors: &theme::Palette) -> Div {
    div().h(px(1.)).flex_none().bg(rgba(colors.settings_border))
}

fn setting_row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    colors: &theme::Palette,
) -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .py(px(if description.is_empty() {
            NAV_ITEM_INSET * 3.
        } else {
            SETTING_LINE_H
        }))
        .min_h(px(CONTROL_H + NAV_ITEM_INSET * 6.))
        .gap(px(CONTENT_INSET))
        .justify_between()
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap(px(NAV_ITEM_INSET))
                .child(div().child(title))
                .when(!description.is_empty(), |column| {
                    column.child(note(description, colors))
                }),
        )
        .child(div().flex_none().child(control))
}

fn value(text: impl Into<SharedString>, colors: &theme::Palette) -> Div {
    h_flex()
        .min_h(px(CONTROL_H))
        .px(px(NAV_ITEM_INSET * 2.))
        .py(px(NAV_ITEM_INSET))
        .rounded(px(NAV_ITEM_INSET))
        .border_1()
        .border_color(rgba(colors.settings_border))
        .bg(rgb(colors.settings_control_bg))
        .text_size(px(TEXT_SIZE))
        .text_color(rgb(colors.panel_label))
        .whitespace_nowrap()
        .child(text.into())
}

fn select_button(
    id: &'static str,
    label: &'static str,
    disabled: bool,
    colors: &'static theme::Palette,
    cx: &App,
) -> Button {
    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(label)
        .disabled(disabled)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.settings_control_bg).into())
                .foreground(rgb(colors.panel_text).into())
                .hover(rgb(colors.row_bg_hover).into())
                .active(rgb(colors.row_bg_selected).into()),
        )
        .h(px(CONTROL_H))
        .px(px(NAV_ITEM_INSET * 2.))
        .border_1()
        .border_color(rgba(colors.settings_border))
        .rounded(px(NAV_ITEM_INSET))
        .child(
            h_flex()
                .gap(px(NAV_ITEM_INSET * 2.))
                .text_size(px(TEXT_SIZE))
                .line_height(px(SETTING_LINE_H))
                // 禁用仍需读清当前值，不继承组件库对占位色的再次淡化。
                .text_color(rgb(if disabled {
                    colors.panel_label
                } else {
                    colors.panel_text
                }))
                .child(label)
                .child(icon(icons::CHEVRON_DOWN)),
        )
}

fn unavailable_switch(id: &'static str, label: &'static str) -> Switch {
    Switch::new(id)
        .accessibility_label(format!("{label}（暂未启用）"))
        .disabled(true)
}

fn placeholder_rows(
    entries: &[(&'static str, &'static str, &'static str)],
    colors: &'static theme::Palette,
) -> Div {
    rows(colors).children(entries.iter().enumerate().map(
        |(index, (title, description, status))| {
            v_flex()
                .w_full()
                .flex_none()
                .when(index > 0, |column| column.child(divider(colors)))
                .child(setting_row(
                    title,
                    description,
                    value(*status, colors),
                    colors,
                ))
        },
    ))
}

fn general_page(content: PageContent) -> PageContent {
    content
        .section("权限", |colors, _| {
            rows(colors)
                .child(setting_row(
                    "默认权限",
                    "连接模型后，允许读取和编辑工作空间中的文件。",
                    unavailable_switch("settings-default-permissions", "默认权限"),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "完整访问权限",
                    "允许访问工作空间之外的文件和应用。模型服务连接后可用。",
                    unavailable_switch("settings-full-access", "完整访问权限"),
                    colors,
                ))
        })
        .section("常规", |colors, cx| {
            rows(colors)
                .child(setting_row(
                    "项目外聊天文件夹",
                    "在项目外发起的聊天，其数据的默认存储位置。",
                    value("暂未设置", colors),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "默认文件打开位置",
                    "默认打开文件和文件夹的位置。",
                    select_button("settings-file-opener", "系统默认", true, colors, cx),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "智能体环境",
                    "模型任务的运行环境，连接模型后可用。",
                    value("尚未连接", colors),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "集成终端",
                    "在应用内打开命令行终端。",
                    value("暂未启用", colors),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "语言",
                    "应用界面语言。",
                    select_button("settings-language", "简体中文", true, colors, cx),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "登录时启动",
                    "登录电脑时自动打开 Aster，暂未启用。",
                    unavailable_switch("settings-launch-at-login", "登录时启动"),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "自动归档不活跃的聊天",
                    "将一段时间未活动的聊天归档，暂未启用。",
                    select_button("settings-auto-archive", "从不", true, colors, cx),
                    colors,
                ))
        })
        .section("编辑器", |colors, cx| {
            let shortcut = Preferences::send_shortcut(cx);
            let picker = select_button(
                "settings-send-shortcut",
                shortcut.label(),
                false,
                colors,
                cx,
            )
            .accessibility_label(format!("发送快捷键：{}", shortcut.label()))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, _| {
                [SendShortcut::Enter, SendShortcut::ModifiedEnter]
                    .into_iter()
                    .fold(menu.min_w(px(INSET * 10.)), |menu, choice| {
                        menu.item(
                            PopupMenuItem::new(choice.label())
                                .checked(choice == shortcut)
                                .on_click(move |_, _, cx| {
                                    Preferences::set_send_shortcut(choice, cx)
                                }),
                        )
                    })
            });
            rows(colors).child(setting_row(
                "发送快捷键",
                match shortcut {
                    SendShortcut::Enter => "按 Enter 发送消息，Shift + Enter 换行。",
                    SendShortcut::ModifiedEnter => editor_key(
                        "按 Ctrl + Enter 发送消息，Enter 换行。",
                        "按 Cmd + Enter 发送消息，Enter 换行。",
                    ),
                },
                picker,
                colors,
            ))
        })
        .section("通知", |colors, _| {
            rows(colors)
                .child(setting_row(
                    "轮次完成通知",
                    "在 Aster 完成任务时提醒你，连接模型后可用。",
                    unavailable_switch("settings-task-notifications", "轮次完成通知"),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "启用问题通知",
                    "当需要你回答问题才能继续时显示通知。",
                    unavailable_switch("settings-question-notifications", "问题通知"),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "通知提示音",
                    "任务完成或需要你处理时播放提示音。",
                    unavailable_switch("settings-notification-sound", "通知提示音"),
                    colors,
                ))
        })
        .section("关于", |colors, _| {
            rows(colors).child(setting_row(
                "Aster 桌面版",
                "版本信息",
                value(env!("CARGO_PKG_VERSION"), colors),
                colors,
            ))
        })
        .tail(|colors| note("主题与发送偏好在本次运行中生效。", colors))
}

fn appearance_page(content: PageContent) -> PageContent {
    content
        .section("视觉风格", |colors, cx| {
            rows(colors)
                .child(
                    setting_row(
                        "主题",
                        "选择你喜欢的界面外观。",
                        h_flex()
                            .gap(px(NAV_ITEM_INSET * 3.))
                            .child(theme_card(ThemeChoice::Light, colors, cx))
                            .child(theme_card(ThemeChoice::System, colors, cx))
                            .child(theme_card(ThemeChoice::Dark, colors, cx)),
                        colors,
                    )
                    .items_start(),
                )
                .child(divider(colors))
                .child(setting_row(
                    "强调色",
                    "界面重点元素使用的颜色。",
                    h_flex()
                        .gap(px(NAV_ITEM_INSET * 2.))
                        .child(color_value(colors.settings_accent, colors))
                        .child(value("默认", colors)),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "背景",
                    "设置内容区域的背景颜色。",
                    color_value(colors.content_bg, colors),
                    colors,
                ))
                .child(divider(colors))
                .child(setting_row(
                    "前景",
                    "界面正文使用的文字颜色。",
                    color_value(colors.panel_text, colors),
                    colors,
                ))
        })
        .section("字体", |colors, _| {
            rows(colors).child(setting_row(
                "界面字体",
                "应用界面默认使用 Inter 与鸿蒙黑体。",
                value("Inter + 鸿蒙黑体", colors),
                colors,
            ))
        })
}

fn theme_card(choice: ThemeChoice, colors: &'static theme::Palette, cx: &App) -> Button {
    let (id, label) = match choice {
        ThemeChoice::Light => ("settings-theme-light", "浅色"),
        ThemeChoice::Dark => ("settings-theme-dark", "深色"),
        ThemeChoice::System => ("settings-theme-system", "系统"),
    };
    let selected = theme::choice(cx) == choice;

    Button::new(id)
        .debug_selector(move || id.into())
        .accessibility_label(format!("{label}主题"))
        .selected(selected)
        .toggled(selected)
        .custom(
            ButtonCustomVariant::new(cx)
                .color(rgb(colors.content_bg).into())
                .foreground(rgb(colors.panel_text).into())
                .hover(rgb(colors.settings_control_bg).into())
                .active(rgb(colors.content_bg).into()),
        )
        .w(px(INSET * 8.))
        .flex_none()
        .min_w_0()
        .h_auto()
        .p(px(NAV_ITEM_INSET))
        .rounded(px(NAV_ITEM_INSET * 2.))
        .border_2()
        .when(cx.theme().is_dark(), |card| {
            // 细边框腾出的空间归还内边距，避免切换主题时缩略图跳动。
            card.border_1().p(px(NAV_ITEM_INSET + 1.))
        })
        .border_color(rgba(if selected {
            colors.settings_theme_border_selected
        } else {
            colors.settings_border
        }))
        .child(
            v_flex()
                .w_full()
                .gap(px(NAV_ITEM_INSET))
                .child(match choice {
                    ThemeChoice::Light => theme_preview(&theme::LIGHT),
                    ThemeChoice::Dark => theme_preview(&theme::DARK),
                    ThemeChoice::System => system_theme_preview(),
                })
                .child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .px(px(NAV_ITEM_INSET))
                        .text_size(px(TEXT_SIZE))
                        .line_height(px(SETTING_LINE_H))
                        .child(label)
                        .child(
                            h_flex()
                                .justify_center()
                                .size(px(TEXT_SIZE + 2.))
                                .rounded_full()
                                .border_1()
                                .border_color(rgb(if selected {
                                    colors.panel_text
                                } else {
                                    colors.panel_label
                                }))
                                .when(selected, |indicator| {
                                    indicator.child(
                                        div()
                                            .debug_selector(move || format!("{id}-selected"))
                                            .size(px(NAV_ITEM_INSET * 1.5))
                                            .rounded_full()
                                            .bg(rgb(colors.panel_text)),
                                    )
                                }),
                        ),
                ),
        )
        .on_click(move |_, window, cx| theme::select(choice, window, cx))
}

// 两侧裁切同一布局的完整缩略图，让浅深配色沿中线衔接。
fn system_theme_preview() -> Div {
    h_flex()
        .w_full()
        .flex_none()
        .overflow_hidden()
        .rounded(px(NAV_ITEM_INSET))
        .child(
            h_flex()
                .w(relative(0.5))
                .flex_none()
                .overflow_hidden()
                .child(theme_preview(&theme::LIGHT).w(relative(2.))),
        )
        .child(
            h_flex()
                .w(relative(0.5))
                .flex_none()
                .justify_end()
                .overflow_hidden()
                .child(theme_preview(&theme::DARK).w(relative(2.))),
        )
}

// 缩略图直接读取实际主题配色，当前模式变化时仍同时展示两套可选外观。
fn theme_preview(colors: &'static theme::Palette) -> Div {
    let unit = NAV_ITEM_INSET / 2.;
    let line = |width: f32| {
        div()
            .w(relative(width))
            .h(px(unit))
            .flex_none()
            .rounded_full()
            .bg(rgb(colors.scrollbar_thumb_hover))
    };
    v_flex()
        .w_full()
        .h(px(INSET * 4.5))
        .flex_none()
        .overflow_hidden()
        .rounded(px(NAV_ITEM_INSET))
        .border_1()
        .border_color(rgba(colors.settings_border))
        .child(div().h(px(unit * 3.)).flex_none().bg(rgb(colors.chrome_bg)))
        .child(
            h_flex()
                .w_full()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .child(
                    v_flex()
                        .w(relative(0.24))
                        .flex_none()
                        .p(px(unit * 1.5))
                        .gap(px(unit * 2.))
                        .bg(rgb(colors.panel_side_bg))
                        .child(
                            div()
                                .w_full()
                                .h(px(unit * 2.))
                                .rounded(px(unit / 2.))
                                .bg(rgb(colors.row_bg_selected)),
                        )
                        .child(line(0.8))
                        .child(line(0.6))
                        .child(line(0.7)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .p(px(unit * 2.))
                        .gap(px(unit * 2.))
                        .justify_end()
                        .bg(rgb(colors.content_bg))
                        .child(
                            h_flex().w_full().justify_end().child(
                                div()
                                    .w(relative(0.55))
                                    .h(px(unit * 3.))
                                    .rounded(px(unit * 1.5))
                                    .bg(rgb(colors.row_bg_hover)),
                            ),
                        )
                        .child(
                            v_flex()
                                .w_full()
                                .gap(px(unit))
                                .child(line(0.8))
                                .child(line(0.55)),
                        )
                        .child(
                            h_flex()
                                .w_full()
                                .h(px(unit * 5.))
                                .flex_none()
                                .px(px(unit))
                                .justify_between()
                                .rounded(px(unit * 2.))
                                .border_1()
                                .border_color(rgba(colors.input_card_border))
                                .bg(rgb(colors.input_bg))
                                .child(line(0.35))
                                .child(
                                    div()
                                        .size(px(unit * 2.5))
                                        .rounded_full()
                                        .bg(rgb(colors.send_bg)),
                                ),
                        ),
                ),
        )
}

fn color_value(color: u32, colors: &theme::Palette) -> Div {
    h_flex()
        .min_h(px(CONTROL_H))
        .gap(px(NAV_ITEM_INSET * 2.))
        .px(px(NAV_ITEM_INSET * 2.))
        .py(px(NAV_ITEM_INSET))
        .rounded(px(NAV_ITEM_INSET))
        .border_1()
        .border_color(rgba(colors.settings_border))
        .bg(rgb(colors.settings_control_bg))
        .text_size(px(TEXT_SIZE))
        .child(
            div()
                .size(px(TEXT_SIZE))
                .rounded(px(NAV_ITEM_INSET / 2.))
                .border_1()
                .border_color(rgba(colors.settings_border))
                .bg(rgb(color)),
        )
        .child(format!("#{color:06X}"))
}

fn shortcuts_rows(colors: &'static theme::Palette, cx: &App) -> Div {
    let send = Preferences::send_shortcut(cx);
    let newline = if send == SendShortcut::ModifiedEnter {
        "Enter / Shift + Enter"
    } else {
        "Shift + Enter"
    };
    rows(colors).children(
        [
            ("发送消息", "提交当前输入的消息。", send.label()),
            ("换行", "在消息中插入新的一行。", newline),
            (
                "全选",
                "选中输入框中的全部文字。",
                editor_key("Ctrl + A", "Cmd + A"),
            ),
            (
                "复制",
                "复制选中的文字。",
                editor_key("Ctrl + C", "Cmd + C"),
            ),
            (
                "粘贴",
                "将剪贴板内容粘贴到输入框。",
                editor_key("Ctrl + V", "Cmd + V"),
            ),
            (
                "撤销",
                "撤销上一次编辑。",
                editor_key("Ctrl + Z", "Cmd + Z"),
            ),
            ("关闭菜单", "关闭当前打开的下拉菜单。", "Esc"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (title, description, shortcut))| {
            v_flex()
                .debug_selector(move || format!("settings-shortcut-{index}"))
                .flex_none()
                .when(index > 0, |row| row.child(divider(colors)))
                .child(setting_row(
                    title,
                    description,
                    value(shortcut, colors),
                    colors,
                ))
        }),
    )
}

fn empty_state(
    path: &'static str,
    title: &'static str,
    description: &'static str,
    colors: &theme::Palette,
) -> Div {
    h_flex()
        .w_full()
        .py(px(CONTENT_INSET))
        .gap(px(INSET))
        .items_start()
        .border_t_1()
        .border_b_1()
        .border_color(rgba(colors.settings_border))
        .child(icon(path).mt(px(NAV_ITEM_INSET / 2.)))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(NAV_ITEM_INSET))
                .child(title)
                .child(note(description, colors)),
        )
}
