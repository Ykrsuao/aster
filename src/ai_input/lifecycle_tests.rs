//! 通过真实窗口、输入事件与协议事件验证草稿交接；测试连接仅替换进程传输。

use super::AiInput;
use crate::{
    agent_runtime::{AgentRuntime, Event, LaunchConfig},
    conversation::Conversation,
    page::Router,
    project::Project,
    sidebar_panel::{ModeSwitch, SidebarPanel},
};
use futures::channel::mpsc;
use gpui::{
    div, px, size, AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement,
    Modifiers, ParentElement as _, Pixels, Render, Styled as _, TestAppContext, VisualTestContext,
    Window,
};
use gpui_component::{h_flex, Root, ThemeMode};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc};

type TestConnection = (crate::agent_runtime::RecordedCommands, mpsc::Sender<Event>);

struct TestPage {
    input: Entity<AiInput>,
    sidebar: Entity<SidebarPanel>,
}

impl Render for TestPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        h_flex().size_full().child(self.sidebar.clone()).child(
            div()
                .h_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .flex()
                .items_center()
                .justify_center()
                .child(self.input.clone()),
        )
    }
}

struct Fixture {
    input: Entity<AiInput>,
    project: Entity<Project>,
    visual: VisualTestContext,
    commands: crate::agent_runtime::RecordedCommands,
    events: mpsc::Sender<Event>,
    reconnections: Rc<RefCell<VecDeque<TestConnection>>>,
    launches: Rc<RefCell<Vec<LaunchConfig>>>,
}

fn open(cx: &mut TestAppContext) -> Fixture {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::theme::apply(ThemeMode::Light, cx);
        cx.set_reduce_motion(true);
    });
    let (runtime, commands) = AgentRuntime::recorded();
    let (events, receiver) = mpsc::channel(16);
    let connection = Rc::new(RefCell::new(Some((runtime, receiver))));
    let reconnections = Rc::new(RefCell::new(VecDeque::new()));
    let launches = Rc::new(RefCell::new(Vec::new()));
    let next_connections = reconnections.clone();
    let launched = launches.clone();
    let mut input = None;
    let mut project_entity = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let project = cx.new(|_| Project::new());
        project_entity = Some(project.clone());
        let router = cx.new(|_| Router::new());
        let mode = cx.new(|_| ModeSwitch::new());
        let sidebar = cx.new(|cx| SidebarPanel::new(router, project.clone(), mode.clone(), cx));
        let conversation = Conversation::with_connector(Box::new(move |config| {
            launched.borrow_mut().push(config);
            if let Some(connection) = connection.borrow_mut().take() {
                return Ok(connection);
            }
            let (runtime, commands) = AgentRuntime::recorded();
            let (events, receiver) = mpsc::channel(16);
            next_connections.borrow_mut().push_back((commands, events));
            Ok((runtime, receiver))
        }));
        let view = cx.new(|cx| AiInput::new(project, mode, conversation, window, cx));
        view.update(cx, |input, _| {
            input.config_resolver = |workspace, environment| {
                Ok(LaunchConfig {
                    program: "fixture".into(),
                    arguments: Vec::new(),
                    workspace,
                    environment,
                })
            };
        });
        input = Some(view.clone());
        let page = cx.new(|_| TestPage {
            input: view,
            sidebar,
        });
        Root::new(page, window, cx)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.run_until_parked();
    let mut fixture = Fixture {
        input: input.unwrap(),
        project: project_entity.unwrap(),
        visual,
        commands,
        events,
        reconnections,
        launches,
    };
    fixture.click("panel-mode-code");
    fixture
}

impl Fixture {
    fn draw(&mut self) {
        self.visual.run_until_parked();
        self.visual.update(|window, cx| window.draw(cx).clear(cx));
        self.visual.run_until_parked();
    }

    fn click(&mut self, selector: &'static str) {
        let bounds = self
            .visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("缺少控件：{selector}"));
        self.visual
            .simulate_click(bounds.center(), Modifiers::none());
        self.draw();
    }

    fn draft(&mut self, text: &str) {
        self.visual.update(|window, cx| {
            let state = self.input.read(cx).state.clone();
            state.update(cx, |state, cx| {
                state.set_value(text, window, cx);
                state.focus_handle(cx).focus(window, cx);
            });
        });
        self.draw();
    }

    fn text(&self) -> String {
        self.visual
            .read(|cx| self.input.read(cx).state.read(cx).value().to_string())
    }

    fn composer_layout(&mut self) -> [Bounds<Pixels>; 5] {
        [
            "input-card",
            "input-card-surface",
            "input-card-editor",
            "code-model-row",
            "send-button",
        ]
        .map(|selector| {
            self.visual
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("缺少输入区控件：{selector}"))
        })
    }

    fn assert_silent_preparation(&mut self, layout: &[Bounds<Pixels>; 5]) {
        assert!(self.visual.debug_bounds("agent-status").is_none());
        assert!(self.visual.debug_bounds("agent-conversation").is_none());
        assert!(self.visual.debug_bounds("code-setup").is_some());
        assert_eq!(&self.composer_layout(), layout);
        self.visual.read(|cx| {
            let conversation = self.input.read(cx).conversation.read(cx);
            assert!(!conversation.can_stop());
            assert_eq!(conversation.status(), None);
        });
    }

    fn assert_unsent_copy(&mut self, text: &str) {
        assert!(self.visual.debug_bounds("agent-conversation").is_some());
        assert!(self.visual.debug_bounds("code-setup").is_none());
        self.click("agent-copy-unsent:user:1");
        assert_eq!(
            self.visual
                .read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref(),
            Some(text),
            "未发送的原消息应保留在对话中，并能完整复制"
        );
    }

    fn send_event(&mut self, value: Value) {
        self.events.try_send(Event::Message(value)).unwrap();
        self.draw();
    }

    fn respond(&mut self, request: &Value, result: Value) {
        self.send_event(json!({"jsonrpc":"2.0","id":request["id"],"result":result}));
    }

    fn workspace(&mut self, folder: PathBuf) {
        self.visual.update(|_, cx| {
            self.project
                .update(cx, |project, cx| project.restore(folder, cx))
        });
        self.draw();
    }

    fn connect(&mut self) -> Value {
        self.workspace(std::env::temp_dir());
        self.opening()
    }

    fn reconnect(&mut self) -> Value {
        (self.commands, self.events) = self.reconnections.borrow_mut().pop_front().unwrap();
        self.opening()
    }

    fn opening(&mut self) -> Value {
        let initialize = self.commands.try_recv().unwrap();
        assert_eq!(initialize["method"], "initialize");
        self.respond(
            &initialize,
            json!({"protocolVersion":1,"_meta":{"aster":{"runtimeControls":true}}}),
        );
        let models = self.commands.try_recv().unwrap();
        self.respond(
            &models,
            json!({"models":[{"id":"fixture","name":"Fixture"}]}),
        );
        let select = self.commands.try_recv().unwrap();
        self.respond(&select, json!({"model":"fixture"}));
        let opening = self.commands.try_recv().unwrap();
        assert_eq!(opening["method"], "session/new");
        assert_eq!(opening["params"]["_meta"]["aster"]["prepare"], true);
        assert!(self.commands.try_recv().is_err());
        opening
    }

    fn enter(&mut self) {
        self.visual.simulate_keystrokes("enter");
        self.draw();
    }
}

#[gpui::test]
fn code_submission_without_a_workspace_preserves_the_draft(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.draft("不要丢掉这条输入");
    fixture.enter();
    assert_eq!(fixture.text(), "不要丢掉这条输入");
    fixture.click("send-button");
    assert_eq!(fixture.text(), "不要丢掉这条输入");
    assert!(fixture.commands.try_recv().is_err());
    assert!(fixture.visual.debug_bounds("agent-status").is_some());
}

#[gpui::test]
fn every_background_preparation_stage_is_silent_and_keeps_the_composer_stable(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    fixture.draft("后台准备时继续输入");
    let layout = fixture.composer_layout();
    let model_label = fixture.visual.read(|cx| {
        fixture
            .input
            .read(cx)
            .conversation
            .read(cx)
            .model_label()
            .to_owned()
    });
    fixture.workspace(std::env::temp_dir());
    fixture.assert_silent_preparation(&layout);
    fixture.visual.read(|cx| {
        assert_eq!(
            fixture.input.read(cx).conversation.read(cx).model_label(),
            model_label,
            "后台连接不应把模型栏替换成连接状态"
        );
    });
    let initialize = fixture.commands.try_recv().unwrap();
    assert_eq!(initialize["method"], "initialize");
    fixture.respond(
        &initialize,
        json!({"protocolVersion":1,"_meta":{"aster":{"runtimeControls":true}}}),
    );
    fixture.assert_silent_preparation(&layout);
    let models = fixture.commands.try_recv().unwrap();
    assert_eq!(models["method"], "_aster/models/list");
    fixture.respond(&models, json!({"models":[{"id":"fixture"}]}));
    fixture.assert_silent_preparation(&layout);
    fixture.visual.read(|cx| {
        assert_eq!(
            fixture.input.read(cx).conversation.read(cx).model_label(),
            "fixture"
        );
    });
    let select = fixture.commands.try_recv().unwrap();
    assert_eq!(select["method"], "_aster/models/select");
    fixture.respond(&select, json!({"model":"fixture"}));
    fixture.assert_silent_preparation(&layout);
    let opening = fixture.commands.try_recv().unwrap();
    assert_eq!(opening["method"], "session/new");
    fixture.respond(&opening, json!({"sessionId":"silently-prepared"}));
    fixture.assert_silent_preparation(&layout);
    assert_eq!(fixture.text(), "后台准备时继续输入");
    assert!(fixture.commands.try_recv().is_err());
}

#[gpui::test]
fn startup_diagnostics_are_visible_without_creating_messages_and_follow_the_session(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    let warning = |session, text| {
        json!({"jsonrpc":"2.0","method":"session/update","params":{
            "sessionId":session,
            "update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":text},
                "_meta":{"aster":{"startupDiagnostic":true}}}
        }})
    };
    fixture.send_event(warning("other", "不属于当前会话"));
    fixture.send_event(warning("prepared", "工作区尚未受信任"));
    assert!(fixture
        .visual
        .debug_bounds("agent-startup-diagnostics")
        .is_none());
    fixture.respond(&opening, json!({"sessionId":"prepared"}));
    assert!(fixture
        .visual
        .debug_bounds("agent-startup-diagnostics")
        .is_some());
    assert!(fixture.visual.debug_bounds("code-setup").is_some());
    assert!(fixture.visual.debug_bounds("agent-conversation").is_none());
    fixture.send_event(warning("prepared", "部分 MCP 工具不可用"));
    fixture.draft("继续当前会话");
    fixture.enter();
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    fixture.respond(&prompt, json!({"stopReason":"end_turn"}));
    assert!(fixture
        .visual
        .debug_bounds("agent-startup-diagnostics")
        .is_some());
    fixture.click("new-agent-conversation");
    assert!(fixture
        .visual
        .debug_bounds("agent-startup-diagnostics")
        .is_none());
}

#[gpui::test]
fn opening_the_model_picker_shows_loading_inside_the_dialog_only(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.workspace(std::env::temp_dir());
    fixture.draft("查看模型时继续保留");
    let layout = fixture.composer_layout();
    fixture.click("model-selector");
    assert!(fixture.visual.debug_bounds("agent-model-status").is_some());
    assert!(fixture.visual.debug_bounds("agent-status").is_none());
    assert_eq!(fixture.composer_layout(), layout);
    let opening = fixture.opening();
    fixture.respond(&opening, json!({"sessionId":"picker-prepared"}));
    assert!(fixture.visual.debug_bounds("agent-model-status").is_none());
    assert!(fixture.visual.debug_bounds("agent-model:fixture").is_some());
    assert!(fixture.visual.debug_bounds("agent-status").is_none());
    assert_eq!(fixture.composer_layout(), layout);
    assert_eq!(fixture.text(), "查看模型时继续保留");
    assert_eq!(fixture.launches.borrow().len(), 1);
}

#[gpui::test]
fn accepted_input_clears_once_and_approval_uses_the_displayed_request(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("请完成任务");
    fixture.enter();
    assert!(fixture.commands.try_recv().is_err());
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture.visual.debug_bounds("code-setup").is_none());
    assert_eq!(
        fixture.visual.read(|cx| fixture
            .input
            .read(cx)
            .conversation
            .read(cx)
            .status()
            .map(str::to_owned)),
        Some("正在处理…".into())
    );
    fixture.respond(&opening, json!({"sessionId":"fixture-session"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    fixture.send_event(json!({"jsonrpc":"2.0","id":"approval","method":"session/request_permission","params":{
        "sessionId":"fixture-session","toolCall":{"title":"执行测试","rawInput":{"code":"print(42)"}},
        "options":[{"optionId":"allow_once","name":"Allow once"},{"optionId":"reject","name":"Reject"}]
    }}));
    fixture.click("agent-permission-allow_once");
    let approved = fixture.commands.try_recv().unwrap();
    assert_eq!(approved["id"], "approval");
    assert_eq!(approved["result"]["outcome"]["optionId"], "allow_once");
    assert!(fixture.visual.debug_bounds("agent-approval").is_none());
    fixture.click("panel-entry-new-chat");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture.commands.try_recv().is_err());
    fixture.click("send-button");
    assert_eq!(
        fixture.commands.try_recv().unwrap()["method"],
        "session/cancel"
    );
    fixture.respond(&prompt, json!({"stopReason":"cancelled"}));
    let current_workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    fixture.workspace(current_workspace.clone());
    assert_eq!(fixture.launches.borrow().len(), 1);
    fixture.draft("留给下一次会话");
    fixture.click("panel-entry-new-chat");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_none());
    assert!(fixture.visual.debug_bounds("code-setup").is_some());
    assert_eq!(fixture.text(), "留给下一次会话");
    let opening = fixture.reconnect();
    assert_eq!(opening["params"]["cwd"], json!(current_workspace));
    assert_eq!(fixture.launches.borrow().len(), 2);
}

#[gpui::test]
fn newer_drafts_survive_delayed_transmission_and_failed_requests(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("第一条");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture.commands.try_recv().is_err());
    fixture.draft("后来输入的草稿");
    fixture.respond(&opening, json!({"sessionId":"fixture-session"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(fixture.text(), "后来输入的草稿");
    fixture.send_event(
        json!({"jsonrpc":"2.0","id":prompt["id"],"error":{"code":-32603,"message":"测试失败"}}),
    );
    assert_eq!(fixture.text(), "后来输入的草稿");
    assert!(fixture.commands.try_recv().is_err());
}

#[gpui::test]
fn repeating_the_accepted_text_as_a_new_draft_survives_preparation_completion(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("下一条也要发送这句话");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    fixture.draft("下一条也要发送这句话");
    fixture.respond(&opening, json!({"sessionId":"fixture-session"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(
        prompt["params"]["prompt"][0]["text"],
        "下一条也要发送这句话"
    );
    assert_eq!(fixture.text(), "下一条也要发送这句话");
    assert!(fixture.commands.try_recv().is_err());
    fixture.respond(&prompt, json!({"stopReason":"end_turn"}));
    assert_eq!(fixture.text(), "下一条也要发送这句话");
}

#[gpui::test]
fn submission_during_connection_enters_the_conversation_before_protocol_responses(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    fixture.workspace(std::env::temp_dir());
    fixture.draft("连接完成后发送");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture.visual.debug_bounds("code-setup").is_none());
    fixture.visual.read(|cx| {
        let conversation = fixture.input.read(cx).conversation.read(cx);
        assert!(conversation.can_stop());
        assert_eq!(conversation.title(), "连接完成后发送");
        assert_eq!(conversation.status(), Some("正在处理…"));
    });
    let opening = fixture.opening();
    fixture.respond(&opening, json!({"sessionId":"connected"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "连接完成后发送");
    assert_eq!(fixture.text(), "");
    assert!(fixture.commands.try_recv().is_err());
}

#[gpui::test]
fn workspace_selection_prepares_before_typing_and_first_send_reuses_the_session(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_none());
    assert!(fixture.visual.debug_bounds("agent-status").is_none());
    fixture.respond(&opening, json!({"sessionId":"already-prepared"}));
    assert!(fixture.visual.debug_bounds("agent-status").is_none());
    fixture.click("panel-mode-work");
    fixture.click("panel-mode-code");
    fixture.visual.update(|_, cx| {
        fixture.project.update(cx, |_, cx| cx.notify());
        fixture
            .input
            .read(cx)
            .environments
            .clone()
            .update(cx, |_, cx| cx.notify());
    });
    fixture.draw();
    assert_eq!(fixture.launches.borrow().len(), 1);
    assert!(fixture.commands.try_recv().is_err());
    fixture.draft("直接发送");
    fixture.click("send-button");
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "already-prepared");
    assert_eq!(fixture.text(), "");
    assert!(fixture.commands.try_recv().is_err());
}

#[gpui::test]
fn entering_code_prepares_an_existing_workspace(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.click("panel-mode-work");
    fixture.workspace(std::env::temp_dir());
    assert!(fixture.launches.borrow().is_empty());
    fixture.click("panel-mode-code");
    let opening = fixture.opening();
    fixture.respond(&opening, json!({"sessionId":"prepared-on-entry"}));
    assert_eq!(fixture.launches.borrow().len(), 1);
    assert!(fixture.commands.try_recv().is_err());
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_none());
}

#[gpui::test]
fn cancelling_input_during_preparation_preserves_the_draft_and_prepared_session(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("稍后再发");
    fixture.click("send-button");
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture
        .visual
        .read(|cx| fixture.input.read(cx).conversation.read(cx).can_stop()));
    assert!(fixture.commands.try_recv().is_err());
    fixture.click("send-button");
    assert!(!fixture
        .visual
        .read(|cx| fixture.input.read(cx).conversation.read(cx).can_stop()));
    assert_eq!(fixture.text(), "稍后再发");
    fixture.assert_unsent_copy("稍后再发");
    fixture.respond(&opening, json!({"sessionId":"still-prepared"}));
    assert_eq!(fixture.text(), "稍后再发");
    assert!(fixture.commands.try_recv().is_err());
    fixture.click("send-button");
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "still-prepared");
    assert_eq!(fixture.text(), "");
    assert_eq!(fixture.launches.borrow().len(), 1);
}

#[gpui::test]
fn cancelled_queued_input_stays_copyable_without_overwriting_a_newer_draft(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("取消后仍应保留的原消息\n第二行也不能丢");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    fixture.draft("后来写下的草稿");
    fixture.click("send-button");
    assert_eq!(fixture.text(), "后来写下的草稿");
    fixture.assert_unsent_copy("取消后仍应保留的原消息\n第二行也不能丢");
    fixture.respond(&opening, json!({"sessionId":"cancelled-before-ready"}));
    assert_eq!(fixture.text(), "后来写下的草稿");
    assert!(fixture.commands.try_recv().is_err());
    fixture.assert_unsent_copy("取消后仍应保留的原消息\n第二行也不能丢");
}

#[gpui::test]
fn failed_queued_input_returns_to_an_empty_editor_and_can_retry_in_the_same_workspace(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("准备失败也要留下");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    fixture.send_event(json!({"jsonrpc":"2.0","id":opening["id"],"error":{
        "code":-32603,"message":"准备失败"
    }}));
    assert_eq!(fixture.text(), "准备失败也要留下");
    fixture.assert_unsent_copy("准备失败也要留下");
    assert!(!fixture
        .visual
        .read(|cx| fixture.input.read(cx).conversation.read(cx).can_stop()));
    fixture.click("send-button");
    assert_eq!(fixture.text(), "");
    let retry = fixture.commands.try_recv().unwrap();
    assert_eq!(retry["method"], "session/new");
    fixture.respond(&retry, json!({"sessionId":"retry-queued-input"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "准备失败也要留下");
    assert_eq!(fixture.text(), "");
    assert_eq!(fixture.launches.borrow().len(), 1);
    assert!(fixture.commands.try_recv().is_err());
}

#[gpui::test]
fn disconnected_queued_input_stays_copyable_and_newer_drafts_can_reconnect(
    cx: &mut TestAppContext,
) {
    let mut fixture = open(cx);
    fixture.connect();
    fixture.draft("连接断开前接管的消息\n保留完整内容");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    fixture.draft("连接断开前写下的新草稿");
    fixture
        .events
        .try_send(Event::Closed("测试连接中断".into()))
        .unwrap();
    fixture.draw();
    assert_eq!(fixture.text(), "连接断开前写下的新草稿");
    fixture.assert_unsent_copy("连接断开前接管的消息\n保留完整内容");
    assert!(fixture.commands.is_closed());
    fixture.click("send-button");
    assert_eq!(fixture.text(), "");
    let opening = fixture.reconnect();
    fixture.respond(&opening, json!({"sessionId":"reconnected-unsent"}));
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(
        prompt["params"]["prompt"][0]["text"],
        "连接断开前写下的新草稿"
    );
    assert_eq!(fixture.launches.borrow().len(), 2);
    assert!(fixture.commands.try_recv().is_err());
    fixture.assert_unsent_copy("连接断开前接管的消息\n保留完整内容");
}

#[gpui::test]
fn directory_and_environment_changes_replace_empty_preparation_together(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.connect();
    fixture.draft("目录切换也要保留");
    let current_workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let check = fixture.project.update(cx, |project, cx| {
        project.check_folder(Some(current_workspace.clone()), cx)
    });
    let check = cx.foreground_executor().block_test(check);
    fixture.visual.update(|_, cx| {
        fixture
            .input
            .read(cx)
            .environments
            .clone()
            .update(cx, |environments, cx| {
                environments
                    .create_profile(
                        super::environments::EnvironmentProfile {
                            name: "预热测试".into(),
                            target: super::environments::ExecutionTarget::Computer,
                            folder: Some(current_workspace.clone()),
                            variables: vec![("ASTER_TEST_PROFILE".into(), "changed".into())],
                        },
                        check,
                        cx,
                    )
                    .unwrap();
            });
    });
    fixture.draw();
    let opening = fixture.reconnect();
    assert_eq!(opening["params"]["cwd"], json!(current_workspace));
    assert_eq!(fixture.launches.borrow().len(), 2);
    assert_eq!(
        fixture.launches.borrow()[1].environment,
        vec![("ASTER_TEST_PROFILE".into(), "changed".into())]
    );
    fixture.respond(&opening, json!({"sessionId":"changed-profile"}));
    fixture
        .visual
        .update(|_, cx| fixture.project.update(cx, |project, cx| project.clear(cx)));
    fixture.draw();
    assert!(fixture.commands.is_closed());
    fixture.workspace(current_workspace);
    let opening = fixture.reconnect();
    fixture.respond(&opening, json!({"sessionId":"restored-profile"}));
    assert_eq!(fixture.launches.borrow().len(), 3);
    assert_eq!(fixture.text(), "目录切换也要保留");
    assert!(fixture.commands.try_recv().is_err());
    assert!(fixture.visual.debug_bounds("agent-conversation").is_none());
}

#[gpui::test]
fn header_new_chat_starts_preparing_without_sending_the_draft(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.connect();
    fixture.draft("留在新会话");
    fixture.click("new-agent-conversation");
    let opening = fixture.reconnect();
    fixture.respond(&opening, json!({"sessionId":"new-prepared"}));
    assert_eq!(fixture.launches.borrow().len(), 2);
    assert_eq!(fixture.text(), "留在新会话");
    assert!(fixture.commands.try_recv().is_err());
    fixture.click("send-button");
    let prompt = fixture.commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "new-prepared");
}

#[gpui::test]
fn preparation_failures_keep_drafts_and_retry_only_on_submit(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    let opening = fixture.connect();
    fixture.draft("失败后保留");
    fixture.send_event(json!({"jsonrpc":"2.0","id":opening["id"],"error":{
        "code":-32603,"message":"准备失败"
    }}));
    fixture.click("panel-mode-work");
    fixture.click("panel-mode-code");
    assert_eq!(fixture.text(), "失败后保留");
    assert!(fixture.commands.try_recv().is_err());
    fixture.click("send-button");
    let retry = fixture.commands.try_recv().unwrap();
    assert_eq!(retry["method"], "session/new");
    fixture.respond(&retry, json!({"sessionId":"retry-prepared"}));
    assert_eq!(
        fixture.commands.try_recv().unwrap()["method"],
        "session/prompt"
    );
    assert_eq!(fixture.text(), "");
}

#[gpui::test]
fn model_picker_accepts_a_change_while_the_session_is_preparing(cx: &mut TestAppContext) {
    let mut fixture = open(cx);
    fixture.workspace(std::env::temp_dir());
    let initialize = fixture.commands.try_recv().unwrap();
    fixture.respond(
        &initialize,
        json!({"protocolVersion":1,"_meta":{"aster":{"runtimeControls":true}}}),
    );
    let models = fixture.commands.try_recv().unwrap();
    fixture.respond(&models, json!({"models":[{"id":"fixture"},{"id":"other"}]}));
    fixture.click("model-selector");
    fixture.click("agent-model:fixture");
    let select = fixture.commands.try_recv().unwrap();
    fixture.respond(&select, json!({"model":"fixture"}));
    let opening = fixture.commands.try_recv().unwrap();
    assert_eq!(opening["method"], "session/new");
    fixture.click("model-selector");
    fixture.click("agent-model:other");
    fixture.draft("用新模型");
    fixture.enter();
    assert_eq!(fixture.text(), "");
    assert!(fixture.visual.debug_bounds("agent-conversation").is_some());
    assert!(fixture.commands.try_recv().is_err());
    fixture.respond(&opening, json!({"sessionId":"prepared"}));
    let configure = fixture.commands.try_recv().unwrap();
    assert_eq!(configure["method"], "_aster/session/configure");
    assert_eq!(configure["params"]["model"], "other");
    fixture.draft("配置期间的新草稿");
    fixture.respond(&configure, json!({"model":"other"}));
    assert_eq!(
        fixture.commands.try_recv().unwrap()["method"],
        "session/prompt"
    );
    assert_eq!(fixture.text(), "配置期间的新草稿");
}
