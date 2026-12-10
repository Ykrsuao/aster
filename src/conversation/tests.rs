use super::{
    AgentRuntime, Conversation, ConversationEvent, LaunchConfig, Model, Pending, Phase,
    RuntimeEvent,
};
use crate::agent_runtime::RecordedCommands;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc};

fn config() -> LaunchConfig {
    LaunchConfig {
        program: PathBuf::from("fixture"),
        arguments: Vec::new(),
        workspace: PathBuf::from(env!("CARGO_MANIFEST_DIR")),
        environment: Vec::new(),
    }
}

fn capture_events(
    conversation: &Entity<Conversation>,
    cx: &mut TestAppContext,
) -> Rc<RefCell<Vec<ConversationEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let received = events.clone();
    cx.update(|cx| {
        cx.subscribe(conversation, move |_, event: &ConversationEvent, _| {
            received.borrow_mut().push(event.clone());
        })
        .detach();
    });
    events
}

fn connected(cx: &mut TestAppContext) -> (Entity<Conversation>, RecordedCommands) {
    let (runtime, commands) = AgentRuntime::recorded();
    let conversation = cx.new(|_| {
        let mut conversation = Conversation::new();
        conversation.runtime = Some(runtime);
        conversation.config = Some(config());
        conversation.generation = 1;
        conversation.phase = Phase::Ready;
        conversation.models = vec![Model {
            id: "fixture".into(),
            label: "Fixture".into(),
        }];
        conversation.selected_model = Some("fixture".into());
        conversation
    });
    (conversation, commands)
}

fn deliver(conversation: &Entity<Conversation>, message: Value, cx: &mut TestAppContext) {
    conversation.update(cx, |conversation, cx| {
        conversation.receive(1, RuntimeEvent::Message(message), cx)
    });
}

fn reply(conversation: &Entity<Conversation>, id: Value, result: Value, cx: &mut TestAppContext) {
    deliver(
        conversation,
        json!({"jsonrpc":"2.0", "id":id, "result":result}),
        cx,
    );
}

fn update(conversation: &Entity<Conversation>, update: Value, cx: &mut TestAppContext) {
    deliver(
        conversation,
        json!({"jsonrpc":"2.0", "method":"session/update", "params":{"sessionId":"s1","update":update}}),
        cx,
    );
}

fn start(
    conversation: &Entity<Conversation>,
    commands: &mut RecordedCommands,
    cx: &mut TestAppContext,
) -> Value {
    conversation.update(cx, |conversation, _| {
        conversation.session_id = Some("s1".into())
    });
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "  你好\n测试  ".into(), cx)
    });
    commands.try_recv().unwrap()
}

#[gpui::test]
fn submitting_during_preparation_immediately_adds_one_queued_message(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "  原始输入\n  ".into(), cx)
    });
    let opening = commands.try_recv().unwrap();
    assert_eq!(opening["method"], "session/new");
    let entry_id = conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "  原始输入\n  ");
        assert_eq!(conversation.entries[0].state, "queued");
        assert_eq!(conversation.status(), Some("正在处理…"));
        conversation.entries[0].id.clone()
    });
    reply(
        &conversation,
        opening["id"].clone(),
        json!({"sessionId":"s1"}),
        cx,
    );
    let prompt = commands.try_recv().unwrap();
    assert_eq!(prompt["method"], "session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "  原始输入\n  ");
    conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].id, entry_id);
        assert_eq!(conversation.entries[0].text, "  原始输入\n  ");
        assert_eq!(conversation.entries[0].state, "complete");
    });
}

#[gpui::test]
fn an_oversized_prompt_does_not_accept_the_draft_or_disconnect_a_ready_session(
    cx: &mut TestAppContext,
) {
    let (conversation, mut commands) = connected(cx);
    let events = capture_events(&conversation, cx);
    conversation.update(cx, |conversation, cx| {
        conversation.session_id = Some("s1".into());
        // JSON 转义后的请求大小才是协议上限。
        conversation.submit(config(), "\n\"".repeat(2 * 1024 * 1024), cx);
    });
    conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.phase, Phase::Ready);
        assert_eq!(conversation.status(), Some("发送内容超过单条消息上限。"));
        assert!(!conversation.has_messages());
        assert!(!conversation.can_stop());
    });
    assert!(events.borrow().is_empty());
    assert!(commands.try_recv().is_err());
    assert!(!commands.is_closed());
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "仍在原会话发送".into(), cx)
    });
    assert_eq!(commands.try_recv().unwrap()["params"]["sessionId"], "s1");
}

#[gpui::test]
fn a_prompt_grown_by_the_session_id_is_restored_without_closing_the_prepared_session(
    cx: &mut TestAppContext,
) {
    let (conversation, mut commands) = connected(cx);
    let events = capture_events(&conversation, cx);
    let text = "a".repeat(8 * 1024 * 1024 - 512);
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), text.clone(), cx)
    });
    let opening = commands.try_recv().unwrap();
    let session = "s".repeat(1024);
    reply(
        &conversation,
        opening["id"].clone(),
        json!({"sessionId":session}),
        cx,
    );
    conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.phase, Phase::Ready);
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert_eq!(conversation.entries[0].text, text);
        assert_eq!(conversation.status(), Some("发送内容超过单条消息上限。"));
        assert!(!conversation.can_stop());
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
            if accepted == &text && restored == &text
    ));
    assert!(commands.try_recv().is_err());
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "短输入".into(), cx)
    });
    assert_eq!(commands.try_recv().unwrap()["params"]["sessionId"], session);
}

#[test]
fn a_final_reply_replaces_its_preview_and_late_deltas_cannot_extend_it() {
    let mut conversation = Conversation::new();
    for (text, state, replace) in [
        ("你", "delta", false),
        ("好", "delta", false),
        ("你好！", "complete", true),
        ("重复", "delta", false),
    ] {
        conversation.update(&json!({"sessionUpdate":"agent_message_chunk", "content":{"type":"text","text":text}, "_meta":{"aster":{"messageId":"m1","messageState":state,"replace":replace}}}));
    }
    assert_eq!(conversation.entries.len(), 1);
    assert_eq!(conversation.entries[0].text, "你好！");
    assert_eq!(conversation.entries[0].state, "complete");
}

#[test]
fn tool_progress_replaces_cumulative_output_without_losing_the_title() {
    let mut conversation = Conversation::new();
    conversation.update(&json!({"sessionUpdate":"tool_call","toolCallId":"t1","title":"读取文件","status":"in_progress","content":[{"type":"content","content":{"type":"text","text":"一"}}]}));
    conversation.update(&json!({"sessionUpdate":"tool_call_update","toolCallId":"t1","status":"completed","content":[{"type":"content","content":{"type":"text","text":"一\n二"}}]}));
    assert_eq!(conversation.entries.len(), 1);
    assert_eq!(conversation.entries[0].text, "一\n二");
    assert_eq!(conversation.entries[0].title, "读取文件");
    assert_eq!(conversation.entries[0].state, "completed");
}

#[gpui::test]
fn busy_sessions_and_changed_workspaces_never_submit_an_extra_prompt(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    let prompt = start(&conversation, &mut commands, cx);
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "第二条".into(), cx)
    });
    assert!(commands.try_recv().is_err());
    reply(
        &conversation,
        prompt["id"].clone(),
        json!({"stopReason":"end_turn"}),
        cx,
    );
    let mut other = config();
    other.workspace.push("different-workspace");
    conversation.update(cx, |conversation, cx| {
        conversation.submit(other, "不同目录".into(), cx)
    });
    assert!(commands.try_recv().is_err());
    assert!(conversation.read_with(cx, |conversation, _| conversation
        .notice
        .as_deref()
        .unwrap()
        .contains("工作目录")));
}

#[gpui::test]
fn approvals_reply_to_the_exact_request_and_cannot_be_reused(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    start(&conversation, &mut commands, cx);
    deliver(
        &conversation,
        json!({"jsonrpc":"2.0","id":"permission-1","method":"session/request_permission","params":{
            "sessionId":"s1","toolCall":{"title":"执行代码","rawInput":{"code":"print(42)"}},
            "options":[{"optionId":"allow_once","name":"Allow once"},{"optionId":"reject","name":"Reject"}]
        }}),
        cx,
    );
    conversation.update(cx, |conversation, cx| {
        conversation.answer_permission(&json!("permission-1"), "unknown", cx)
    });
    assert!(commands.try_recv().is_err());
    conversation.update(cx, |conversation, cx| {
        conversation.answer_permission(&json!("permission-1"), "allow_once", cx)
    });
    let response = commands.try_recv().unwrap();
    assert_eq!(response["id"], "permission-1");
    assert_eq!(
        response["result"]["outcome"],
        json!({"outcome":"selected","optionId":"allow_once"})
    );
    conversation.update(cx, |conversation, cx| {
        conversation.answer_permission(&json!("permission-1"), "allow_once", cx)
    });
    assert!(commands.try_recv().is_err());
}

#[gpui::test]
fn stopping_waits_for_the_turn_to_finish_and_ignores_late_output(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    let prompt = start(&conversation, &mut commands, cx);
    conversation.update(cx, |conversation, cx| conversation.stop(cx));
    let cancel = commands.try_recv().unwrap();
    assert_eq!(cancel["method"], "session/cancel");
    assert!(cancel.get("id").is_none());
    assert!(conversation.read_with(cx, |conversation, _| conversation.can_stop()));
    reply(
        &conversation,
        prompt["id"].clone(),
        json!({"stopReason":"cancelled"}),
        cx,
    );
    assert!(!conversation.read_with(cx, |conversation, _| conversation.can_stop()));
    update(
        &conversation,
        json!({"sessionUpdate":"agent_message_chunk","content":{"text":"迟到的回复"}}),
        cx,
    );
    assert_eq!(
        conversation.read_with(cx, |conversation, _| conversation.entries.len()),
        1
    );
}

#[gpui::test]
fn an_earlier_stop_timeout_cannot_cancel_a_later_turn(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    let first = start(&conversation, &mut commands, cx);
    conversation.update(cx, |conversation, cx| conversation.stop(cx));
    commands.try_recv().unwrap();
    cx.run_until_parked();
    reply(
        &conversation,
        first["id"].clone(),
        json!({"stopReason":"cancelled"}),
        cx,
    );
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(std::time::Duration::from_secs(1));
    let second = start(&conversation, &mut commands, cx);
    assert_ne!(first["id"], second["id"]);
    conversation.update(cx, |conversation, cx| conversation.stop(cx));
    commands.try_recv().unwrap();
    cx.run_until_parked();
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(std::time::Duration::from_secs(14));
    cx.run_until_parked();
    assert!(
        conversation.read_with(cx, |conversation, _| conversation.phase
            == Phase::Cancelling)
    );
    cx.dispatcher
        .scheduler()
        .clock()
        .advance(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(conversation.read_with(cx, |conversation, _| conversation.phase == Phase::Failed));
}

#[gpui::test]
fn old_connections_and_other_sessions_cannot_mutate_the_current_turn(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    start(&conversation, &mut commands, cx);
    conversation.update(cx, |conversation, cx| {
        conversation.receive(0, RuntimeEvent::Closed("旧连接退出".into()), cx)
    });
    deliver(
        &conversation,
        json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"other","update":{"sessionUpdate":"agent_message_chunk","content":{"text":"别的会话"}}}}),
        cx,
    );
    assert!(conversation.read_with(cx, |conversation, _| conversation.phase == Phase::Running));
    assert_eq!(
        conversation.read_with(cx, |conversation, _| conversation.entries.len()),
        1
    );
}

#[gpui::test]
fn only_current_session_startup_diagnostics_are_kept_even_when_they_arrive_before_open(
    cx: &mut TestAppContext,
) {
    let (conversation, mut commands) = connected(cx);
    conversation.update(cx, |conversation, cx| conversation.advance(cx));
    let opening = commands.try_recv().unwrap();
    let diagnostic = |session, text| {
        json!({"jsonrpc":"2.0","method":"session/update","params":{
            "sessionId":session,
            "update":{"sessionUpdate":"agent_message_chunk","content":{"text":text},
                "_meta":{"aster":{"startupDiagnostic":true}}}
        }})
    };
    for (session, text) in [("s1", "信任提示"), ("other", "其他会话")] {
        deliver(&conversation, diagnostic(session, text), cx);
    }
    reply(
        &conversation,
        opening["id"].clone(),
        json!({"sessionId":"s1"}),
        cx,
    );
    update(
        &conversation,
        json!({"sessionUpdate":"agent_message_chunk","content":{"text":"迟到的回复"}}),
        cx,
    );
    deliver(&conversation, diagnostic("s1", "MCP 提示"), cx);
    deliver(&conversation, diagnostic("other", "其他会话"), cx);
    conversation.read_with(cx, |conversation, _| {
        assert!(!conversation.has_messages());
        assert_eq!(
            conversation.startup_diagnostics,
            vec![
                ("s1".into(), "信任提示".into()),
                ("s1".into(), "MCP 提示".into())
            ]
        );
    });
}

#[gpui::test]
fn missing_execution_controls_prevent_session_creation(cx: &mut TestAppContext) {
    let (conversation, mut commands) = connected(cx);
    conversation.update(cx, |conversation, cx| {
        conversation.phase = Phase::Connecting;
        conversation.request(Pending::Initialize, "initialize", json!({}), cx);
    });
    let initialize = commands.try_recv().unwrap();
    reply(
        &conversation,
        initialize["id"].clone(),
        json!({"protocolVersion":1,"_meta":{"aster":{}}}),
        cx,
    );
    assert!(conversation.read_with(cx, |conversation, _| conversation.phase == Phase::Failed));
    assert!(commands.try_recv().is_err());
}

#[gpui::test]
fn failed_initialization_restores_the_accepted_input_without_replaying_it(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    let events = capture_events(&fixture.conversation, cx);
    let text = "  初始化前接管的输入\n  ";
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), text.into(), cx)
    });
    let initialize = connection.next("initialize");
    connection
        .events
        .try_send(RuntimeEvent::Message(json!({
            "jsonrpc":"2.0", "id":initialize["id"],
            "error":{"code":-32603,"message":"初始化失败"}
        })))
        .unwrap();
    cx.run_until_parked();
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.prepare(config(), cx);
        conversation.stop(cx);
    });
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, text);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert!(!conversation.can_stop());
    });
    assert!(connection.commands.is_closed());
    assert!(fixture.connections.borrow().is_empty());
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
            if accepted == text && restored == text
    ));
}

/// 只替换传输；握手、事件读取与每次重连仍经过会话的正常入口。
struct ProtocolFixture {
    conversation: Entity<Conversation>,
    connections: Rc<RefCell<VecDeque<RecordedConnection>>>,
}

struct RecordedConnection {
    config: LaunchConfig,
    commands: RecordedCommands,
    events: futures::channel::mpsc::Sender<RuntimeEvent>,
}

impl ProtocolFixture {
    fn new(cx: &mut TestAppContext) -> Self {
        let connections = Rc::new(RefCell::new(VecDeque::new()));
        let opened = connections.clone();
        let conversation = cx.new(|_| {
            Conversation::with_connector(Box::new(move |config| {
                let (runtime, commands) = AgentRuntime::recorded();
                let (events, receiver) = futures::channel::mpsc::channel(16);
                opened.borrow_mut().push_back(RecordedConnection {
                    config,
                    commands,
                    events,
                });
                Ok((runtime, receiver))
            }))
        });
        Self {
            conversation,
            connections,
        }
    }

    fn prepare(&self, config: LaunchConfig, cx: &mut TestAppContext) -> RecordedConnection {
        self.conversation
            .update(cx, |conversation, cx| conversation.prepare(config, cx));
        self.connections.borrow_mut().pop_front().unwrap()
    }
}

impl RecordedConnection {
    fn next(&mut self, method: &str) -> Value {
        let request = self.commands.try_recv().unwrap();
        assert_eq!(request["method"], method);
        request
    }

    fn respond(&mut self, request: &Value, result: Value, cx: &mut TestAppContext) {
        self.events
            .try_send(RuntimeEvent::Message(json!({
                "jsonrpc":"2.0", "id":request["id"], "result":result
            })))
            .unwrap();
        cx.run_until_parked();
    }

    fn list_models(&mut self, models: Value, cx: &mut TestAppContext) {
        let initialize = self.next("initialize");
        self.respond(
            &initialize,
            json!({"protocolVersion":1,"_meta":{"aster":{"runtimeControls":true}}}),
            cx,
        );
        let list = self.next("_aster/models/list");
        self.respond(&list, json!({"models":models}), cx);
    }

    fn opening(&mut self, cx: &mut TestAppContext) -> Value {
        self.list_models(json!([{"id":"fixture","name":"Fixture"}]), cx);
        let select = self.next("_aster/models/select");
        assert_eq!(select["params"]["model"], "fixture");
        self.respond(&select, json!({"model":"fixture"}), cx);
        self.next("session/new")
    }
}

#[gpui::test]
fn background_preparation_stays_silent_and_keeps_a_stable_model_label(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.status(), None);
        assert_eq!(conversation.model_label(), "选择模型");
        assert!(!conversation.has_messages());
    });
    connection.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("fixture", cx)
    });
    let selection = connection.next("_aster/models/select");
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.status(), None);
        assert_eq!(conversation.model_label(), "fixture");
    });
    connection.respond(&selection, json!({"model":"fixture"}), cx);
    let opening = connection.next("session/new");
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.status(), None);
        assert_eq!(conversation.model_label(), "fixture");
        assert!(!conversation.has_messages());
        assert!(!conversation.can_stop());
    });
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    assert!(connection.commands.try_recv().is_err());
    assert_eq!(
        fixture
            .conversation
            .read_with(cx, |conversation, _| conversation
                .status()
                .map(str::to_owned)),
        None
    );
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.reconnect(cx);
    });
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.status(), None);
        assert_eq!(conversation.model_label(), "fixture");
        assert!(!conversation.has_messages());
    });
    assert!(connection.commands.is_closed());
    assert_eq!(fixture.connections.borrow().len(), 1);
}

#[gpui::test]
fn choosing_a_model_prepares_one_session_before_any_submission(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    connection.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
    assert!(connection.commands.try_recv().is_err());
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("fixture", cx);
        conversation.prepare(config(), cx);
    });
    let select = connection.next("_aster/models/select");
    connection.respond(&select, json!({"model":"fixture"}), cx);
    let opening = connection.next("session/new");
    assert_eq!(opening["params"]["cwd"], json!(config().workspace));
    assert_eq!(opening["params"]["_meta"]["aster"]["prepare"], true);
    fixture.conversation.read_with(cx, |conversation, _| {
        assert!(!conversation.has_messages());
        assert!(!conversation.can_stop());
    });
    fixture
        .conversation
        .update(cx, |conversation, cx| conversation.prepare(config(), cx));
    assert!(connection.commands.try_recv().is_err());
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    fixture
        .conversation
        .update(cx, |conversation, cx| conversation.prepare(config(), cx));
    assert!(connection.commands.try_recv().is_err());
    assert!(fixture.connections.borrow().is_empty());
    assert!(!fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.has_messages()));

    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "直接开始".into(), cx)
    });
    let prompt = connection.next("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "prepared");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "直接开始");
    assert!(connection.commands.try_recv().is_err());
}

#[gpui::test]
fn input_submitted_during_preparation_runs_once_when_ready(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    let opening = connection.opening(cx);
    let events = capture_events(&fixture.conversation, cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "  准备期间输入\n  ".into(), cx);
        conversation.submit(config(), "不能覆盖第一条".into(), cx);
        conversation.prepare(config(), cx);
    });
    assert!(connection.commands.try_recv().is_err());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "  准备期间输入\n  ");
        assert_eq!(conversation.entries[0].state, "queued");
        assert!(conversation.can_stop());
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(text)] if text == "  准备期间输入\n  "
    ));
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    let prompt = connection.next("session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "  准备期间输入\n  ");
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    assert!(connection.commands.try_recv().is_err());
    assert_eq!(
        fixture
            .conversation
            .read_with(cx, |conversation, _| conversation.entries.len()),
        1
    );
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(text)] if text == "  准备期间输入\n  "
    ));
}

#[gpui::test]
fn cancelling_queued_input_keeps_the_prepared_session_for_the_next_send(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    let opening = connection.opening(cx);
    let events = capture_events(&fixture.conversation, cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "取消这条输入".into(), cx);
        conversation.stop(cx);
        conversation.stop(cx);
    });
    assert!(!fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.can_stop()));
    assert!(!connection.commands.is_closed());
    assert!(connection.commands.try_recv().is_err());
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    assert!(connection.commands.try_recv().is_err());
    let original_id = fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "取消这条输入");
        assert_eq!(conversation.entries[0].state, "unsent");
        conversation.entries[0].id.clone()
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
            if accepted == "取消这条输入" && restored == accepted
    ));
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "下一次发送".into(), cx)
    });
    let prompt = connection.next("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "prepared");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "下一次发送");
    assert!(fixture.connections.borrow().is_empty());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 2);
        assert_eq!(conversation.entries[0].id, original_id);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert_eq!(conversation.entries[1].state, "complete");
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [
            ConversationEvent::Accepted(first),
            ConversationEvent::RestoreDraft(restored),
            ConversationEvent::Accepted(second)
        ] if first == "取消这条输入" && restored == first && second == "下一次发送"
    ));
}

#[gpui::test]
fn the_last_model_chosen_during_opening_is_configured_before_the_queued_prompt(
    cx: &mut TestAppContext,
) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    connection.list_models(json!([{"id":"fixture"},{"id":"other"},{"id":"final"}]), cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("fixture", cx)
    });
    let select = connection.next("_aster/models/select");
    connection.respond(&select, json!({"model":"fixture"}), cx);
    let opening = connection.next("session/new");
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("other", cx);
        conversation.submit(config(), "用最后选中的模型".into(), cx);
        conversation.select_model("final", cx);
    });
    assert!(connection.commands.try_recv().is_err());
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    let configure = connection.next("_aster/session/configure");
    assert_eq!(configure["params"]["sessionId"], "prepared");
    assert_eq!(configure["params"]["model"], "final");
    assert!(connection.commands.try_recv().is_err());
    connection.respond(&configure, json!({"model":"final"}), cx);
    let prompt = connection.next("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "prepared");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "用最后选中的模型");
    assert_eq!(
        fixture
            .conversation
            .read_with(cx, |conversation, _| conversation.model_label().to_owned()),
        "final"
    );
    assert!(connection.commands.try_recv().is_err());
}

#[gpui::test]
fn a_model_changed_during_selection_is_selected_before_opening(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    connection.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("fixture", cx)
    });
    let first = connection.next("_aster/models/select");
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("other", cx)
    });
    assert!(connection.commands.try_recv().is_err());
    connection.respond(&first, json!({"model":"fixture"}), cx);
    let second = connection.next("_aster/models/select");
    assert_eq!(second["params"]["model"], "other");
    connection.respond(&second, json!({"model":"other"}), cx);
    let opening = connection.next("session/new");
    connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
    assert!(connection.commands.try_recv().is_err());
    assert_eq!(
        fixture
            .conversation
            .read_with(cx, |conversation, _| conversation.model_label().to_owned()),
        "other"
    );
}

#[gpui::test]
fn replacing_preparation_keeps_the_latest_model_even_before_acknowledgement(
    cx: &mut TestAppContext,
) {
    #[derive(Clone, Copy, Debug)]
    enum InFlight {
        Open,
        Select,
        Configure,
    }

    for stage in [InFlight::Open, InFlight::Select, InFlight::Configure] {
        for new_chat in [false, true] {
            let fixture = ProtocolFixture::new(cx);
            let mut original = fixture.prepare(config(), cx);
            original.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
            fixture.conversation.update(cx, |conversation, cx| {
                conversation.select_model("fixture", cx)
            });
            let initial_selection = original.next("_aster/models/select");
            match stage {
                InFlight::Select => {
                    fixture.conversation.update(cx, |conversation, cx| {
                        conversation.select_model("other", cx)
                    });
                    original.respond(&initial_selection, json!({"model":"fixture"}), cx);
                    let selection = original.next("_aster/models/select");
                    assert_eq!(selection["params"]["model"], "other");
                }
                InFlight::Open | InFlight::Configure => {
                    original.respond(&initial_selection, json!({"model":"fixture"}), cx);
                    let opening = original.next("session/new");
                    if matches!(stage, InFlight::Configure) {
                        original.respond(&opening, json!({"sessionId":"original"}), cx);
                    }
                    fixture.conversation.update(cx, |conversation, cx| {
                        conversation.select_model("other", cx)
                    });
                    if matches!(stage, InFlight::Configure) {
                        let configure = original.next("_aster/session/configure");
                        assert_eq!(configure["params"]["model"], "other");
                    }
                }
            }
            assert!(original.commands.try_recv().is_err());
            let mut replacement_config = config();
            if new_chat {
                fixture.conversation.update(cx, |conversation, cx| {
                    assert!(conversation.new_chat(cx));
                });
            } else {
                replacement_config.workspace.push("different-workspace");
            }
            let mut replacement = fixture.prepare(replacement_config.clone(), cx);
            assert!(original.commands.is_closed());
            replacement.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
            let selection = replacement.next("_aster/models/select");
            assert_eq!(
                selection["params"]["model"], "other",
                "{stage:?} 阶段重置会话（new_chat={new_chat}）必须保留最后选择"
            );
            replacement.respond(&selection, json!({"model":"other"}), cx);
            let opening = replacement.next("session/new");
            assert_eq!(
                opening["params"]["cwd"],
                json!(replacement_config.workspace)
            );
            replacement.respond(&opening, json!({"sessionId":"replacement"}), cx);
            assert!(replacement.commands.try_recv().is_err());
            fixture.conversation.read_with(cx, |conversation, _| {
                assert_eq!(conversation.model_label(), "other");
                assert!(!conversation.has_messages());
            });
        }
    }
}

#[gpui::test]
fn changed_workspaces_and_environments_replace_empty_preparation_and_ignore_old_results(
    cx: &mut TestAppContext,
) {
    let mut other_workspace = config();
    other_workspace.workspace.push("different-workspace");
    let mut other_environment = config();
    other_environment
        .environment
        .push(("ASTER_TEST_PROFILE".into(), "different".into()));
    for changed in [other_workspace, other_environment] {
        let fixture = ProtocolFixture::new(cx);
        let mut original = fixture.prepare(config(), cx);
        let original_opening = original.opening(cx);
        let old_generation = fixture
            .conversation
            .read_with(cx, |conversation, _| conversation.generation);
        let mut replacement = fixture.prepare(changed.clone(), cx);
        assert_eq!(replacement.config, changed);
        assert!(original.commands.is_closed());
        let opening = replacement.opening(cx);
        assert_eq!(opening["params"]["cwd"], json!(changed.workspace));
        fixture.conversation.update(cx, |conversation, cx| {
            conversation.receive(
                old_generation,
                RuntimeEvent::Message(json!({
                    "jsonrpc":"2.0", "id":original_opening["id"],
                    "result":{"sessionId":"obsolete"}
                })),
                cx,
            );
            conversation.receive(
                old_generation,
                RuntimeEvent::Closed("旧连接退出".into()),
                cx,
            );
            conversation.prepare(changed.clone(), cx);
        });
        assert!(replacement.commands.try_recv().is_err());
        assert!(fixture.connections.borrow().is_empty());
        assert!(fixture
            .conversation
            .read_with(cx, |conversation, _| conversation.session_id.is_none()));
        replacement.respond(&opening, json!({"sessionId":"replacement"}), cx);
        fixture.conversation.update(cx, |conversation, cx| {
            conversation.submit(changed, "发送到新配置".into(), cx)
        });
        let prompt = replacement.next("session/prompt");
        assert_eq!(prompt["params"]["sessionId"], "replacement");
        assert!(replacement.commands.try_recv().is_err());
    }
}

#[gpui::test]
fn discarding_preparation_preserves_queued_and_completed_work(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut original = fixture.prepare(config(), cx);
    original.opening(cx);
    fixture
        .conversation
        .update(cx, |conversation, cx| conversation.discard_preparation(cx));
    assert!(original.commands.is_closed());
    assert!(!fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.has_messages()));
    let mut replacement = fixture.prepare(config(), cx);
    let opening = replacement.opening(cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "已经请求发送".into(), cx);
        conversation.discard_preparation(cx);
    });
    assert!(!replacement.commands.is_closed());
    replacement.respond(&opening, json!({"sessionId":"prepared"}), cx);
    let prompt = replacement.next("session/prompt");
    replacement.respond(&prompt, json!({"stopReason":"end_turn"}), cx);
    fixture
        .conversation
        .update(cx, |conversation, cx| conversation.discard_preparation(cx));
    assert!(!replacement.commands.is_closed());
    assert!(fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.has_messages()));
    assert!(replacement.commands.try_recv().is_err());
}

#[gpui::test]
fn a_failed_preparation_waits_for_explicit_retry(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    let opening = connection.opening(cx);
    connection
        .events
        .try_send(RuntimeEvent::Message(json!({
            "jsonrpc":"2.0", "id":opening["id"],
            "error":{"code":-32603,"message":"准备失败"}
        })))
        .unwrap();
    cx.run_until_parked();
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.prepare(config(), cx);
        conversation.prepare(config(), cx);
    });
    assert!(connection.commands.try_recv().is_err());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert!(!conversation.has_messages());
        assert!(!conversation.can_stop());
    });
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "主动重试".into(), cx)
    });
    let retry = connection.next("session/new");
    connection.respond(&retry, json!({"sessionId":"retry"}), cx);
    let prompt = connection.next("session/prompt");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "主动重试");
    assert!(fixture.connections.borrow().is_empty());
}

#[gpui::test]
fn failed_preparation_retries_the_latest_model_and_honors_a_newer_choice(cx: &mut TestAppContext) {
    #[derive(Clone, Copy, Debug)]
    enum InFlight {
        Open,
        Select,
        Configure,
    }

    for stage in [InFlight::Open, InFlight::Select, InFlight::Configure] {
        for choose_again in [false, true] {
            let fixture = ProtocolFixture::new(cx);
            let mut connection = fixture.prepare(config(), cx);
            let events = capture_events(&fixture.conversation, cx);
            connection.list_models(
                json!([{"id":"initial"},{"id":"fixture"},{"id":"other"},{"id":"final"}]),
                cx,
            );
            let initial_model = if matches!(stage, InFlight::Configure) {
                "initial"
            } else {
                "fixture"
            };
            fixture.conversation.update(cx, |conversation, cx| {
                conversation.select_model(initial_model, cx)
            });
            let selection = connection.next("_aster/models/select");
            let failed_request = match stage {
                InFlight::Select => selection,
                InFlight::Open | InFlight::Configure => {
                    connection.respond(&selection, json!({"model":initial_model}), cx);
                    let opening = connection.next("session/new");
                    if matches!(stage, InFlight::Configure) {
                        connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
                        fixture.conversation.update(cx, |conversation, cx| {
                            conversation.select_model("fixture", cx)
                        });
                        connection.next("_aster/session/configure")
                    } else {
                        opening
                    }
                }
            };
            fixture.conversation.update(cx, |conversation, cx| {
                conversation.select_model("other", cx);
                conversation.submit(config(), "失败前等待的输入".into(), cx);
            });
            assert!(connection.commands.try_recv().is_err());
            connection
                .events
                .try_send(RuntimeEvent::Message(json!({
                    "jsonrpc":"2.0", "id":failed_request["id"],
                    "error":{"code":-32603,"message":"旧模型准备失败"}
                })))
                .unwrap();
            cx.run_until_parked();
            fixture
                .conversation
                .update(cx, |conversation, cx| conversation.prepare(config(), cx));
            assert!(connection.commands.try_recv().is_err());
            assert!(fixture.connections.borrow().is_empty());
            fixture.conversation.read_with(cx, |conversation, _| {
                assert_eq!(conversation.entries.len(), 1);
                assert_eq!(conversation.entries[0].text, "失败前等待的输入");
                assert_eq!(conversation.entries[0].state, "unsent");
                assert!(!conversation.can_stop());
            });
            assert!(matches!(
                events.borrow().as_slice(),
                [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
                    if accepted == "失败前等待的输入" && restored == accepted
            ));

            let expected_model = if choose_again { "final" } else { "other" };
            fixture.conversation.update(cx, |conversation, cx| {
                if choose_again {
                    conversation.select_model(expected_model, cx);
                }
                conversation.submit(config(), "主动重试".into(), cx);
            });
            let model_request = connection.next(if matches!(stage, InFlight::Configure) {
                "_aster/session/configure"
            } else {
                "_aster/models/select"
            });
            assert_eq!(
                model_request["params"]["model"], expected_model,
                "{stage:?} 失败后重试必须使用最后选择（choose_again={choose_again}）"
            );
            assert!(connection.commands.try_recv().is_err());
            connection.respond(&model_request, json!({"model":expected_model}), cx);
            if !matches!(stage, InFlight::Configure) {
                let opening = connection.next("session/new");
                connection.respond(&opening, json!({"sessionId":"prepared"}), cx);
            }
            let prompt = connection.next("session/prompt");
            assert_eq!(prompt["params"]["sessionId"], "prepared");
            assert_eq!(prompt["params"]["prompt"][0]["text"], "主动重试");
            assert!(connection.commands.try_recv().is_err());
            fixture.conversation.read_with(cx, |conversation, _| {
                assert_eq!(conversation.model_label(), expected_model);
                assert_eq!(conversation.entries.len(), 2);
                assert_eq!(conversation.entries[0].state, "unsent");
                assert_eq!(conversation.entries[1].state, "complete");
            });
        }
    }
}

#[gpui::test]
fn retrying_after_disconnect_during_preparation_uses_the_last_model_chosen(
    cx: &mut TestAppContext,
) {
    let fixture = ProtocolFixture::new(cx);
    let mut original = fixture.prepare(config(), cx);
    original.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("fixture", cx)
    });
    let selection = original.next("_aster/models/select");
    original.respond(&selection, json!({"model":"fixture"}), cx);
    original.next("session/new");
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.select_model("other", cx);
        conversation.submit(config(), "断线前等待的输入".into(), cx);
    });
    original
        .events
        .try_send(RuntimeEvent::Closed("测试连接中断".into()))
        .unwrap();
    cx.run_until_parked();
    fixture
        .conversation
        .update(cx, |conversation, cx| conversation.prepare(config(), cx));
    assert!(original.commands.is_closed());
    assert!(fixture.connections.borrow().is_empty());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "断线前等待的输入");
        assert_eq!(conversation.entries[0].state, "unsent");
        assert!(!conversation.can_stop());
    });
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "断线后主动重试".into(), cx)
    });
    let mut replacement = fixture.connections.borrow_mut().pop_front().unwrap();
    replacement.list_models(json!([{"id":"fixture"},{"id":"other"}]), cx);
    let selection = replacement.next("_aster/models/select");
    assert_eq!(selection["params"]["model"], "other");
    replacement.respond(&selection, json!({"model":"other"}), cx);
    let opening = replacement.next("session/new");
    replacement.respond(&opening, json!({"sessionId":"reconnected"}), cx);
    let prompt = replacement.next("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "reconnected");
    assert_eq!(prompt["params"]["prompt"][0]["text"], "断线后主动重试");
    assert!(replacement.commands.try_recv().is_err());
    assert!(fixture.connections.borrow().is_empty());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 2);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert_eq!(conversation.entries[1].state, "complete");
    });
}

#[gpui::test]
fn failed_prompt_enqueue_restores_the_accepted_message_without_losing_it(cx: &mut TestAppContext) {
    for during_preparation in [false, true] {
        let (conversation, mut commands) = connected(cx);
        let events = capture_events(&conversation, cx);
        let text = "  传输入队失败仍保留\n  ";
        if !during_preparation {
            conversation.update(cx, |conversation, _| {
                conversation.session_id = Some("prepared".into());
            });
            commands.close();
        }
        conversation.update(cx, |conversation, cx| {
            conversation.submit(config(), text.into(), cx)
        });
        if during_preparation {
            let opening = commands.try_recv().unwrap();
            assert_eq!(opening["method"], "session/new");
            commands.close();
            reply(
                &conversation,
                opening["id"].clone(),
                json!({"sessionId":"prepared"}),
                cx,
            );
        }
        conversation.read_with(cx, |conversation, _| {
            assert_eq!(conversation.entries.len(), 1);
            assert_eq!(conversation.entries[0].text, text);
            assert_eq!(conversation.entries[0].state, "unsent");
            assert!(!conversation.can_stop());
            assert_eq!(conversation.phase, Phase::Failed);
        });
        assert!(commands.try_recv().is_err());
        assert!(matches!(
            events.borrow().as_slice(),
            [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
                if accepted == text && restored == text
        ));
    }
}

#[gpui::test]
fn reconnecting_preserves_unsent_messages_and_waits_for_explicit_resubmission(
    cx: &mut TestAppContext,
) {
    let fixture = ProtocolFixture::new(cx);
    let mut original = fixture.prepare(config(), cx);
    original.opening(cx);
    let events = capture_events(&fixture.conversation, cx);
    let text = "  断线前已接管\n  ";
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), text.into(), cx)
    });
    let entry_id = fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.entries[0].id.clone());
    original
        .events
        .try_send(RuntimeEvent::Closed("准备连接已断开".into()))
        .unwrap();
    cx.run_until_parked();
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.prepare(config(), cx);
        conversation.stop(cx);
    });
    assert!(original.commands.is_closed());
    assert!(fixture.connections.borrow().is_empty());
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
            if accepted == text && restored == text
    ));

    fixture.conversation.update(cx, |conversation, cx| {
        conversation.reconnect(cx);
    });
    let mut replacement = fixture.connections.borrow_mut().pop_front().unwrap();
    let opening = replacement.opening(cx);
    replacement.respond(&opening, json!({"sessionId":"reconnected"}), cx);
    assert!(replacement.commands.try_recv().is_err());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].id, entry_id);
        assert_eq!(conversation.entries[0].text, text);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert!(!conversation.can_stop());
    });
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), text.into(), cx)
    });
    let prompt = replacement.next("session/prompt");
    assert_eq!(prompt["params"]["sessionId"], "reconnected");
    assert_eq!(prompt["params"]["prompt"][0]["text"], text);
    assert!(replacement.commands.try_recv().is_err());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 2);
        assert_eq!(conversation.entries[0].id, entry_id);
        assert_eq!(conversation.entries[0].state, "unsent");
        assert_ne!(conversation.entries[1].id, entry_id);
        assert_eq!(conversation.entries[1].state, "complete");
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [
            ConversationEvent::Accepted(first),
            ConversationEvent::RestoreDraft(restored),
            ConversationEvent::Accepted(second)
        ] if first == text && restored == text && second == text
    ));
}

#[gpui::test]
fn submitted_history_cannot_reconnect_or_replay_after_disconnect(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut connection = fixture.prepare(config(), cx);
    let opening = connection.opening(cx);
    connection.respond(&opening, json!({"sessionId":"submitted"}), cx);
    let events = capture_events(&fixture.conversation, cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "已经交给 Agent 的输入".into(), cx)
    });
    connection.next("session/prompt");
    connection
        .events
        .try_send(RuntimeEvent::Closed("运行连接已断开".into()))
        .unwrap();
    cx.run_until_parked();
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.reconnect(cx);
        conversation.submit(config(), "不能在旧历史上自动重放".into(), cx);
        conversation.prepare(config(), cx);
    });
    assert!(connection.commands.is_closed());
    assert!(fixture.connections.borrow().is_empty());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "已经交给 Agent 的输入");
        assert_eq!(conversation.entries[0].state, "complete");
        assert!(!conversation.can_stop());
    });
    assert!(matches!(
        events.borrow().as_slice(),
        [ConversationEvent::Accepted(accepted), ConversationEvent::RestoreDraft(restored)]
            if accepted == "已经交给 Agent 的输入" && restored == accepted
    ));
}

#[gpui::test]
fn unsent_messages_reject_workspace_changes_until_new_chat(cx: &mut TestAppContext) {
    let fixture = ProtocolFixture::new(cx);
    let mut original = fixture.prepare(config(), cx);
    original.opening(cx);
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "属于原目录的输入".into(), cx);
        conversation.stop(cx);
    });
    let mut changed = config();
    changed.workspace.push("different-workspace");
    fixture.conversation.update(cx, |conversation, cx| {
        conversation.prepare(changed.clone(), cx);
        conversation.submit(changed.clone(), "不能换目录接着发".into(), cx);
    });
    assert!(fixture.connections.borrow().is_empty());
    assert!(!original.commands.is_closed());
    assert!(original.commands.try_recv().is_err());
    fixture.conversation.read_with(cx, |conversation, _| {
        assert_eq!(conversation.entries.len(), 1);
        assert_eq!(conversation.entries[0].text, "属于原目录的输入");
        assert_eq!(conversation.entries[0].state, "unsent");
        assert!(!conversation.can_stop());
    });
    fixture.conversation.update(cx, |conversation, cx| {
        assert!(conversation.new_chat(cx));
    });
    let replacement = fixture.prepare(changed.clone(), cx);
    assert_eq!(replacement.config, changed);
    assert!(original.commands.is_closed());
    assert!(!fixture
        .conversation
        .read_with(cx, |conversation, _| conversation.has_messages()));
}

#[gpui::test]
fn a_failed_start_is_not_retried_by_automatic_preparation(cx: &mut TestAppContext) {
    let starts = Rc::new(std::cell::Cell::new(0));
    let attempts = starts.clone();
    let conversation = cx.new(|_| {
        Conversation::with_connector(Box::new(move |_| {
            attempts.set(attempts.get() + 1);
            anyhow::bail!("测试启动失败")
        }))
    });
    let events = capture_events(&conversation, cx);
    conversation.update(cx, |conversation, cx| {
        conversation.prepare(config(), cx);
        conversation.prepare(config(), cx);
    });
    assert_eq!(starts.get(), 1);
    assert!(!conversation.read_with(cx, |conversation, _| conversation.can_stop()));
    conversation.update(cx, |conversation, cx| {
        conversation.submit(config(), "用户主动重试".into(), cx)
    });
    assert_eq!(starts.get(), 2);
    assert!(!conversation.read_with(cx, |conversation, _| conversation.has_messages()));
    assert!(events.borrow().is_empty());
}
