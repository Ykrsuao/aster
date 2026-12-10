//! 消息列表复用组件库的跟随尾部行为；审批固定在输入上方，完整代码可滚动查看和复制。

use std::collections::HashSet;

use gpui::*;
use gpui_component::{
    button::{Button, ButtonVariants as _},
    dialog::DialogEntrance,
    h_flex,
    message_scroller::{MessageScroller, MessageScrollerState},
    text::TextView,
    v_flex, Disableable as _, WindowExt as _,
};
use url::Url;

use super::{Conversation, Entry, EntryKind, Phase};
use crate::{
    chrome::{NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE},
    scrollbar, theme,
};

pub(crate) struct ConversationView {
    conversation: Entity<Conversation>,
    scroller: Entity<MessageScrollerState>,
    expanded: HashSet<String>,
}

impl ConversationView {
    pub fn new(conversation: Entity<Conversation>, cx: &mut Context<Self>) -> Self {
        let scroller = cx.new(|cx| MessageScrollerState::new(0, cx));
        cx.observe(&conversation, |view, conversation, cx| {
            let count = conversation.read(cx).entries.len();
            view.scroller.update(cx, |scroller, cx| {
                let before = scroller.item_count();
                if count < before {
                    scroller.reset(count, cx);
                } else if count > before {
                    scroller.append(count - before, cx);
                }
                scroller.remeasure(cx);
            });
            if count == 0 {
                view.expanded.clear();
            }
            cx.notify();
        })
        .detach();
        Self {
            conversation,
            scroller,
            expanded: HashSet::new(),
        }
    }
}

impl Render for ConversationView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let view = cx.entity();
        let conversation = self.conversation.clone();
        let list = MessageScroller::new(
            "agent-messages",
            self.scroller.clone(),
            move |index, _, cx| {
                let Some(entry) = conversation.read(cx).entries.get(index).cloned() else {
                    return div().into_any_element();
                };
                let expanded = view.read(cx).expanded.contains(&entry.id);
                message_row(entry, expanded, view.clone(), colors).into_any_element()
            },
        )
        .with_jump_button_label("回到最新回复")
        .with_jump_button_transition(std::time::Duration::ZERO)
        .with_scrollbar_renderer(move |bar| {
            scrollbar::vertical(bar, "agent-message-scrollbar", colors)
        })
        .with_row_style(StyleRefinement::default().px(px(NAV_ITEM_INSET * 2.)))
        .w_full()
        .h_full();
        v_flex()
            .debug_selector(|| "agent-conversation".into())
            .w_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .py(px(NAV_ITEM_INSET * 3.))
            .child(list)
    }
}

fn message_row(
    entry: Entry,
    expanded: bool,
    view: Entity<ConversationView>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let mut row = v_flex()
        .id(SharedString::from(entry.id.clone()))
        .w_full()
        .min_w_0()
        .gap(px(NAV_ITEM_INSET * 2.))
        .py(px(NAV_ITEM_INSET * 3.))
        .text_size(px(14.))
        .line_height(px(23.))
        .text_color(rgb(colors.card_ink));
    match entry.kind {
        EntryKind::Tool => {
            let id = entry.id.clone();
            row = row
                .p(px(NAV_ITEM_INSET * 3.))
                .rounded(px(NAV_ITEM_INSET * 2.))
                .bg(rgb(colors.tray_bg))
                .border_1()
                .border_color(rgba(colors.card_border))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(NAV_ITEM_INSET * 2.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(TEXT_SIZE))
                                .text_ellipsis()
                                .child(entry.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(TEXT_SIZE))
                                .text_color(rgb(colors.panel_label))
                                .child(tool_status(&entry.state)),
                        )
                        .child(
                            Button::new(SharedString::from(format!("details:{id}")))
                                .ghost()
                                .label(if expanded { "收起" } else { "详情" })
                                .on_click(move |_, _, cx| {
                                    view.update(cx, |view, cx| {
                                        if !view.expanded.remove(&id) {
                                            view.expanded.insert(id.clone());
                                        }
                                        view.scroller.update(cx, |state, cx| state.remeasure(cx));
                                        cx.notify();
                                    })
                                }),
                        ),
                );
            if expanded && !entry.text.is_empty() {
                row = row.child(message_markdown(&entry.id, entry.text));
            }
        }
        EntryKind::User => {
            let unsent_text = (entry.state == "unsent").then(|| entry.text.clone());
            row = row
                .p(px(NAV_ITEM_INSET * 4.))
                .rounded(px(NAV_ITEM_INSET * 3.))
                .bg(rgb(colors.tray_bg))
                .child(
                    div()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(colors.panel_label))
                        .child("你"),
                )
                .child(entry.text);
            if let Some(text) = unsent_text {
                let selector = format!("agent-copy-unsent:{}", entry.id);
                row = row.child(
                    h_flex()
                        .w_full()
                        .justify_between()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(colors.panel_label))
                        .child("未发送")
                        .child(
                            Button::new(SharedString::from(selector.clone()))
                                .debug_selector(move || selector.clone())
                                .ghost()
                                .label("复制")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
                                }),
                        ),
                );
            }
        }
        EntryKind::Assistant => {
            row = row
                .child(
                    div()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(colors.panel_label))
                        .child("Aster"),
                )
                .child(message_markdown(&entry.id, entry.text));
            if entry.state == "interrupted" {
                row = row.child(
                    div()
                        .text_size(px(TEXT_SIZE))
                        .text_color(rgb(colors.panel_label))
                        .child("回复已中断"),
                );
            }
        }
    }
    row
}

fn web_link(text: &str) -> Option<Url> {
    let url = Url::parse(text).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

fn message_markdown(id: &str, text: String) -> TextView {
    TextView::markdown(SharedString::from(format!("body:{id}")), text)
        .selectable(true)
        .on_link_click(|url, event, _, cx| {
            let activate = match event {
                ClickEvent::Mouse(click) => {
                    matches!(click.up.button, MouseButton::Left | MouseButton::Middle)
                }
                ClickEvent::Keyboard(_) => true,
                ClickEvent::Touch(click) => !click.long_press,
            };
            if activate {
                if let Some(url) = web_link(url) {
                    cx.open_url(url.as_str());
                }
            }
        })
}

pub(crate) fn startup_diagnostics_panel(
    conversation: &Entity<Conversation>,
    cx: &App,
) -> Option<AnyElement> {
    let conversation = conversation.read(cx);
    let session = conversation.session_id.as_ref()?;
    let messages = conversation
        .startup_diagnostics
        .iter()
        .filter(|(id, _)| id == session)
        .map(|(_, text)| text.as_str())
        .collect::<Vec<_>>();
    if messages.is_empty() {
        return None;
    }
    let colors = theme::colors(cx);
    Some(
        div()
            .id("agent-startup-diagnostics")
            .debug_selector(|| "agent-startup-diagnostics".into())
            .w_full()
            .flex_none()
            .max_h(px(TEXT_LINE_H * 6.))
            .overflow_y_scroll()
            .mb(px(NAV_ITEM_INSET * 2.))
            .text_size(px(TEXT_SIZE))
            .line_height(px(TEXT_LINE_H))
            .text_color(rgb(colors.panel_label))
            .child(messages.join("\n\n"))
            .into_any_element(),
    )
}

fn tool_status(state: &str) -> &'static str {
    match state {
        "completed" => "已完成",
        "failed" => "失败",
        "interrupted" => "已停止",
        "pending" => "等待中",
        _ => "进行中",
    }
}

pub(crate) fn approval_panel(conversation: &Entity<Conversation>, cx: &App) -> Option<AnyElement> {
    let approval = conversation.read(cx).approvals.front()?.clone();
    let colors = theme::colors(cx);
    let copy = approval.code.clone();
    let mut choices = h_flex()
        .w_full()
        .flex_wrap()
        .justify_end()
        .gap(px(NAV_ITEM_INSET * 2.));
    for (option, label) in approval.options {
        let conversation = conversation.clone();
        let request_id = approval.id.clone();
        choices = choices.child(
            Button::new(SharedString::from(format!("agent-permission-{option}")))
                .debug_selector({
                    let option = option.clone();
                    move || format!("agent-permission-{option}")
                })
                .label(label)
                .on_click(move |_, _, cx| {
                    conversation.update(cx, |conversation, cx| {
                        conversation.answer_permission(&request_id, &option, cx)
                    })
                }),
        );
    }
    Some(
        v_flex()
            .debug_selector(|| "agent-approval".into())
            .w_full()
            .flex_none()
            .p(px(NAV_ITEM_INSET * 3.))
            .mb(px(NAV_ITEM_INSET * 3.))
            .gap(px(NAV_ITEM_INSET * 2.))
            .rounded(px(NAV_ITEM_INSET * 2.))
            .bg(rgb(colors.tray_bg))
            .border_1()
            .border_color(rgba(colors.input_card_border))
            .text_size(px(TEXT_SIZE))
            .text_color(rgb(colors.card_ink))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .child(div().flex_1().min_w_0().child(approval.title))
                    .child(
                        Button::new("copy-agent-approval")
                            .ghost()
                            .label("复制代码")
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                            }),
                    ),
            )
            .child(
                div()
                    .id("agent-approval-code")
                    .w_full()
                    .max_h(px(TEXT_LINE_H * 8.))
                    .overflow_y_scroll()
                    .line_height(px(TEXT_LINE_H))
                    .child(approval.code),
            )
            .child(choices)
            .into_any_element(),
    )
}

pub(crate) fn model_picker(conversation: Entity<Conversation>, window: &mut Window, cx: &mut App) {
    if window.has_active_dialog(cx) {
        return;
    }
    let picker = cx.new(|cx| {
        cx.observe(&conversation, |_, _, cx| cx.notify()).detach();
        ModelPicker { conversation }
    });
    window.open_dialog(cx, move |dialog, _, cx| {
        let colors = theme::colors(cx);
        dialog
            .title("选择模型")
            .w(px(440.))
            .centered()
            .entrance(DialogEntrance::None)
            .bg(rgb(colors.content_bg))
            .child(picker.clone())
    });
}

struct ModelPicker {
    conversation: Entity<Conversation>,
}

impl Render for ModelPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let conversation = self.conversation.read(cx);
        let ready = conversation.phase == Phase::Ready;
        let can_select = conversation.can_select_model();
        let models = conversation.models.clone();
        let status = conversation
            .status()
            .or_else(|| (conversation.phase == Phase::Connecting).then_some("正在加载模型…"))
            .map(str::to_owned);
        let mut list = v_flex()
            .w_full()
            .gap(px(NAV_ITEM_INSET * 2.))
            .text_size(px(TEXT_SIZE + 1.))
            .text_color(rgb(colors.card_ink));
        if let Some(status) = status {
            list = list.child(
                div()
                    .debug_selector(|| "agent-model-status".into())
                    .max_h(px(150.))
                    .overflow_hidden()
                    .child(status),
            );
        }
        if models.is_empty() && ready {
            list = list.child("配置好 Agent 模型后，点击重新连接。");
        }
        for model in models {
            let conversation = self.conversation.clone();
            let id = model.id;
            list = list.child(
                Button::new(SharedString::from(format!("agent-model:{id}")))
                    .debug_selector({
                        let id = id.clone();
                        move || format!("agent-model:{id}")
                    })
                    .label(model.label)
                    .w_full()
                    .disabled(!can_select)
                    .on_click(move |_, window, cx| {
                        conversation
                            .update(cx, |conversation, cx| conversation.select_model(&id, cx));
                        window.close_dialog(cx);
                    }),
            );
        }
        if !self.conversation.read(cx).can_stop() {
            let conversation = self.conversation.clone();
            list = list.child(
                Button::new("agent-reconnect")
                    .ghost()
                    .label("重新连接")
                    .on_click(move |_, _, cx| {
                        conversation.update(cx, |conversation, cx| conversation.reconnect(cx))
                    }),
            );
        }
        div()
            .id("agent-model-list")
            .w_full()
            .max_h(px(360.))
            .overflow_y_scroll()
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::web_link;

    #[test]
    fn document_links_are_limited_to_web_urls() {
        for link in ["https://example.org", "http://example.org/path"] {
            assert!(web_link(link).is_some());
        }
        for link in [
            "file:///tmp/report.txt",
            "mailto:hello@example.org",
            "notes.txt",
            "",
        ] {
            assert!(web_link(link).is_none());
        }
    }
}
