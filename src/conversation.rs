//! 会话是输入卡、消息列表与审批共用的状态来源。
//! 连接代次隔离迟到事件；接管输入后立即展示消息，后台准备并入正常响应等待。

use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

use futures::StreamExt as _;
use gpui::*;
use serde_json::{json, Value};

use crate::agent_runtime::{AgentRuntime, Event as RuntimeEvent, FrameTooLarge, LaunchConfig};

mod view;
pub(crate) use view::{approval_panel, model_picker, startup_diagnostics_panel, ConversationView};

#[derive(Clone, Debug)]
pub(crate) enum ConversationEvent {
    Accepted(String),
    RestoreDraft(String),
    ChooseModel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Offline,
    Connecting,
    Selecting,
    Opening,
    Ready,
    Running,
    Cancelling,
    Failed,
}

#[derive(Clone, Debug)]
struct Model {
    id: String,
    label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryKind {
    User,
    Assistant,
    Tool,
}

#[derive(Clone, Debug)]
struct Entry {
    id: String,
    kind: EntryKind,
    title: String,
    text: String,
    state: String,
}

#[derive(Clone, Debug)]
struct QueuedInput {
    entry_id: String,
    text: String,
}

#[derive(Clone, Debug)]
struct Approval {
    id: Value,
    title: String,
    code: String,
    options: Vec<(String, String)>,
}

#[derive(Debug)]
enum Pending {
    Initialize,
    Models,
    Select(String),
    Configure(String),
    Open,
    Prompt(String),
}

type Connector = Box<
    dyn Fn(
        LaunchConfig,
    ) -> anyhow::Result<(AgentRuntime, futures::channel::mpsc::Receiver<RuntimeEvent>)>,
>;

pub(crate) struct Conversation {
    connector: Connector,
    runtime: Option<AgentRuntime>,
    reader: Option<Task<()>>,
    config: Option<LaunchConfig>,
    generation: u64,
    phase: Phase,
    pending: HashMap<u64, Pending>,
    models: Vec<Model>,
    selected_model: Option<String>,
    next_model: Option<String>,
    session_id: Option<String>,
    queued: Option<QueuedInput>,
    entries: Vec<Entry>,
    approvals: VecDeque<Approval>,
    startup_diagnostics: Vec<(String, String)>,
    notice: Option<String>,
    next_entry: u64,
}

impl EventEmitter<ConversationEvent> for Conversation {}

impl Conversation {
    pub fn new() -> Self {
        Self::with_connector(Box::new(AgentRuntime::start))
    }

    pub(crate) fn with_connector(connector: Connector) -> Self {
        Self {
            connector,
            runtime: None,
            reader: None,
            config: None,
            generation: 0,
            phase: Phase::Offline,
            pending: HashMap::new(),
            models: Vec::new(),
            selected_model: None,
            next_model: None,
            session_id: None,
            queued: None,
            entries: Vec::new(),
            approvals: VecDeque::new(),
            startup_diagnostics: Vec::new(),
            notice: None,
            next_entry: 0,
        }
    }

    pub fn has_messages(&self) -> bool {
        !self.entries.is_empty()
    }

    fn has_submitted_messages(&self) -> bool {
        // 用户消息一旦进入传输队列便保留 complete；错误不能回滚远端可能已有的历史。
        self.entries
            .iter()
            .any(|entry| entry.kind == EntryKind::User && entry.state == "complete")
    }

    pub fn title(&self) -> &str {
        self.entries
            .iter()
            .find(|entry| entry.kind == EntryKind::User)
            .and_then(|entry| {
                entry
                    .text
                    .lines()
                    .map(str::trim)
                    .find(|line| !line.is_empty())
            })
            .unwrap_or("新会话")
    }

    pub fn can_stop(&self) -> bool {
        self.queued.is_some() || matches!(self.phase, Phase::Running | Phase::Cancelling)
    }

    fn can_select_model(&self) -> bool {
        matches!(self.phase, Phase::Ready | Phase::Selecting | Phase::Opening)
    }

    pub fn model_label(&self) -> &str {
        self.preferred_model().unwrap_or("选择模型")
    }

    fn preferred_model(&self) -> Option<&str> {
        self.next_model
            .as_deref()
            .or_else(|| {
                self.pending.values().find_map(|pending| match pending {
                    Pending::Select(model) | Pending::Configure(model) => Some(model.as_str()),
                    _ => None,
                })
            })
            .or(self.selected_model.as_deref())
    }

    pub fn status(&self) -> Option<&str> {
        if let Some(notice) = &self.notice {
            return Some(notice);
        }
        if self.queued.is_some() {
            return Some("正在处理…");
        }
        Some(match self.phase {
            Phase::Running if !self.approvals.is_empty() => "等待执行审批",
            Phase::Running => "正在处理…",
            Phase::Cancelling => "正在停止…",
            _ => return None,
        })
    }

    pub fn report(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.notice = Some(text.into());
        cx.notify();
    }

    /// 同一配置只自动尝试一次；失败后的重试由发送或重新连接明确触发。
    pub fn prepare(&mut self, config: LaunchConfig, cx: &mut Context<Self>) {
        if self.config.as_ref() == Some(&config) {
            return;
        }
        if self.connect(config, cx) {
            self.advance(cx);
        }
    }

    /// 清空目录或改用不支持的环境时，只回收尚未承载输入的准备。
    pub fn discard_preparation(&mut self, cx: &mut Context<Self>) {
        if self.config.is_some() && !self.has_messages() && !self.can_stop() {
            self.reset(cx);
        }
    }

    pub fn connect(&mut self, config: LaunchConfig, cx: &mut Context<Self>) -> bool {
        if self
            .config
            .as_ref()
            .is_some_and(|current| current != &config)
        {
            if self.has_messages() || self.can_stop() {
                self.report("工作目录或环境已变化，请先新建会话。", cx);
                return false;
            }
            self.reset(cx);
        }
        if self.runtime.is_some() {
            return true;
        }
        if self.has_submitted_messages() {
            self.report(
                "连接已断开，请新建会话后重试；已完成的历史由 Agent 保存。",
                cx,
            );
            return false;
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.config = Some(config.clone());
        let (runtime, mut events) = match (self.connector)(config) {
            Ok(value) => value,
            Err(error) => {
                self.phase = Phase::Failed;
                self.report(format!("{error:#}"), cx);
                return false;
            }
        };
        self.runtime = Some(runtime);
        self.phase = Phase::Connecting;
        self.notice = None;
        self.reader = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |conversation, cx| {
                        conversation.receive(generation, event, cx)
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
        self.request(Pending::Initialize, "initialize", json!({
            "protocolVersion": 1,
            "clientCapabilities": {},
            "clientInfo": {"name":"aster-desktop","version":env!("CARGO_PKG_VERSION")},
            "_meta":{"aster":{"messageStreaming":true,"runtimeControls":true,"structuredProgress":true}}
        }), cx)
    }

    fn reconnect(&mut self, cx: &mut Context<Self>) {
        if self.can_stop() {
            self.report("请先停止当前任务，再重新连接。", cx);
            return;
        }
        if self.has_submitted_messages() {
            self.report("请先新建会话。", cx);
            return;
        }
        if let Some(config) = self.config.clone() {
            // 尚未传输的输入仍属于当前目录，重连只准备，不清除或自动重发这些消息。
            self.disconnect();
            self.models.clear();
            self.connect(config, cx);
        }
    }

    pub fn submit(&mut self, config: LaunchConfig, text: String, cx: &mut Context<Self>) {
        if text.trim().is_empty() || self.can_stop() {
            return;
        }
        if !self.connect(config, cx) {
            return;
        }
        // 会话可能还在准备；先按已有的编号校验，真正传输时再校验最终请求。
        if let Err(error) = self
            .runtime
            .as_ref()
            .expect("已建立的连接")
            .validate_request("session/prompt", self.prompt_params(&text))
        {
            self.report(format!("{error:#}"), cx);
            return;
        }
        let id = self.local_id("user");
        self.queued = Some(QueuedInput {
            entry_id: id.clone(),
            text: text.clone(),
        });
        self.entries.push(Entry {
            id,
            kind: EntryKind::User,
            title: "你".into(),
            text: text.clone(),
            state: "queued".into(),
        });
        self.notice = None;
        // 接管事件先于推进，确保同步传输失败时先清空旧草稿，再恢复未发送内容。
        cx.emit(ConversationEvent::Accepted(text));
        self.advance(cx);
        cx.notify();
    }

    fn advance(&mut self, cx: &mut Context<Self>) {
        if self.phase != Phase::Ready {
            return;
        }
        // 配置与准备串行完成，最新选中的模型就绪之前不能发送等待中的输入。
        if let Some(model) = self.next_model.take() {
            self.select_model(&model, cx);
            return;
        }
        if self.selected_model.is_none() {
            if self.queued.is_some() {
                self.report("请选择一个已配置的模型。", cx);
                cx.emit(ConversationEvent::ChooseModel);
            }
            return;
        }
        if self.session_id.is_none() {
            self.phase = Phase::Opening;
            self.startup_diagnostics.clear();
            let Some(config) = &self.config else {
                return;
            };
            self.request(
                Pending::Open,
                "session/new",
                json!({
                    "cwd":config.workspace, "mcpServers":[], "_meta":{"aster":{"prepare":true}}
                }),
                cx,
            );
            return;
        }
        let Some(input) = self.queued.clone() else {
            return;
        };
        self.phase = Phase::Running;
        // request 可能在登记 Pending 前同步失败；保留 queued 才能统一恢复这条输入。
        if self.request(
            Pending::Prompt(input.text.clone()),
            "session/prompt",
            self.prompt_params(&input.text),
            cx,
        ) {
            self.queued = None;
            if let Some(entry) = self
                .entries
                .iter_mut()
                .find(|entry| entry.id == input.entry_id)
            {
                entry.state = "complete".into();
            }
        }
    }

    fn prompt_params(&self, text: &str) -> Value {
        json!({
            "sessionId":self.session_id, "prompt":[{"type":"text","text":text}]
        })
    }

    fn select_model(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.can_select_model() || !self.models.iter().any(|model| model.id == id) {
            return;
        }
        self.notice = None;
        if self.phase != Phase::Ready {
            self.next_model = Some(id.to_owned());
            cx.notify();
            return;
        }
        // 显式选择可以替换失败后仍在等待重试的模型意向。
        self.next_model = None;
        if self.selected_model.as_deref() == Some(id) {
            self.advance(cx);
            return;
        }
        self.phase = Phase::Selecting;
        if let Some(session) = &self.session_id {
            self.request(
                Pending::Configure(id.to_owned()),
                "_aster/session/configure",
                json!({"sessionId":session,"model":id}),
                cx,
            );
        } else {
            self.request(
                Pending::Select(id.to_owned()),
                "_aster/models/select",
                json!({"model":id}),
                cx,
            );
        }
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.phase == Phase::Cancelling {
            return;
        }
        if self.phase != Phase::Running {
            // 取消的是未发送输入，后台准备继续，下一次发送仍可复用结果。
            if self.restore_queued(cx) {
                self.notice = Some("已取消发送，内容已保留。".into());
                cx.notify();
            }
            return;
        }
        self.approvals.clear();
        self.phase = Phase::Cancelling;
        self.notice = None;
        let result = self
            .runtime
            .as_ref()
            .expect("运行中的会话具有连接")
            .notify("session/cancel", json!({"sessionId":self.session_id}));
        if let Err(error) = result {
            self.fail(format!("{error:#}"), cx);
            return;
        }
        let generation = self.generation;
        let prompt_id = self
            .pending
            .iter()
            .find_map(|(id, pending)| matches!(pending, Pending::Prompt(_)).then_some(*id))
            .expect("正在取消的回合具有待完成请求");
        let timer = cx.background_executor().timer(Duration::from_secs(15));
        cx.spawn(async move |this, cx| {
            timer.await;
            let _ = this.update(cx, |conversation, cx| {
                // 同一连接可连续执行多个回合，旧停止计时器不能截断下一次停止。
                if conversation.generation == generation
                    && conversation.phase == Phase::Cancelling
                    && conversation.pending.contains_key(&prompt_id)
                {
                    conversation.fail("Agent 停止请求超时，会话已断开。".into(), cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    pub fn new_chat(&mut self, cx: &mut Context<Self>) -> bool {
        if self.can_stop() {
            self.report("请先停止当前任务，再新建会话。", cx);
            return false;
        }
        self.reset(cx);
        true
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.disconnect();
        self.config = None;
        self.queued = None;
        self.entries.clear();
        self.models.clear();
        self.notice = None;
        self.phase = Phase::Offline;
        cx.notify();
    }

    fn disconnect(&mut self) {
        // 重置与断线都可能打断模型选择，清理请求前保留用户最后选择的项。
        self.selected_model = self.preferred_model().map(str::to_owned);
        self.generation = self.generation.wrapping_add(1);
        self.runtime.take();
        self.reader.take();
        self.pending.clear();
        self.next_model = None;
        self.session_id = None;
        self.approvals.clear();
        self.startup_diagnostics.clear();
    }

    fn fail(&mut self, error: String, cx: &mut Context<Self>) {
        // 已发送的输入也留在会话里；编辑器仅在没有新草稿时恢复它。
        self.restore_queued(cx);
        let draft = self.pending.values().find_map(|pending| match pending {
            Pending::Prompt(text) => Some(text.clone()),
            _ => None,
        });
        self.disconnect();
        self.phase = Phase::Failed;
        self.notice = Some(error);
        for entry in &mut self.entries {
            if matches!(entry.state.as_str(), "delta" | "pending" | "in_progress") {
                entry.state = "interrupted".into();
            }
        }
        if let Some(text) = draft {
            cx.emit(ConversationEvent::RestoreDraft(text));
        }
        cx.notify();
    }

    fn restore_queued(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(input) = self.queued.take() else {
            return false;
        };
        // 编辑器可能已有新草稿而跳过恢复，原文必须继续留在可复制的未发送消息里。
        if let Some(entry) = self
            .entries
            .iter_mut()
            .find(|entry| entry.id == input.entry_id)
        {
            entry.state = "unsent".into();
        }
        cx.emit(ConversationEvent::RestoreDraft(input.text));
        true
    }

    fn request(
        &mut self,
        kind: Pending,
        method: &str,
        params: Value,
        cx: &mut Context<Self>,
    ) -> bool {
        let result = self
            .runtime
            .as_mut()
            .expect("协议请求只从已建立的连接发出")
            .request(method, params);
        let id = match result {
            Ok(id) => id,
            Err(error) if error.is::<FrameTooLarge>() && matches!(kind, Pending::Prompt(_)) => {
                self.phase = Phase::Ready;
                self.restore_queued(cx);
                self.report(format!("{error:#}"), cx);
                return false;
            }
            Err(error) => {
                self.fail(format!("{error:#}"), cx);
                return false;
            }
        };
        let bounded = !matches!(kind, Pending::Prompt(_));
        self.pending.insert(id, kind);
        if bounded {
            let generation = self.generation;
            let timer = cx.background_executor().timer(Duration::from_secs(60));
            cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update(cx, |conversation, cx| {
                    if conversation.generation == generation
                        && conversation.pending.contains_key(&id)
                    {
                        conversation.fail("Agent 初始化或配置超时，请重试。".into(), cx);
                    }
                });
            })
            .detach();
        }
        cx.notify();
        true
    }

    fn receive(&mut self, generation: u64, event: RuntimeEvent, cx: &mut Context<Self>) {
        if generation != self.generation {
            return;
        }
        match event {
            RuntimeEvent::Closed(error) => self.fail(error, cx),
            RuntimeEvent::Message(message) => self.message(message, cx),
        }
    }

    fn message(&mut self, message: Value, cx: &mut Context<Self>) {
        if let Some(method) = message["method"].as_str() {
            match method {
                "session/update" => {
                    let params = &message["params"];
                    if let Some(session) = params["sessionId"].as_str() {
                        let current = self.session_id.as_deref() == Some(session);
                        let update = &params["update"];
                        if update["sessionUpdate"] == "agent_message_chunk"
                            && update["_meta"]["aster"]["startupDiagnostic"] == true
                        {
                            // 启动通知可能早于 session/new 的回复；取得编号后再核对归属。
                            if let Some(text) = update["content"]["text"]
                                .as_str()
                                .filter(|_| current || self.phase == Phase::Opening)
                            {
                                self.startup_diagnostics
                                    .push((session.to_owned(), text.to_owned()));
                            }
                        } else if current
                            && matches!(self.phase, Phase::Running | Phase::Cancelling)
                        {
                            self.update(update);
                        }
                    }
                }
                "session/request_permission" => self.permission(&message, cx),
                _ if message.get("id").is_some() => {
                    if let Some(runtime) = &self.runtime {
                        if let Err(error) = runtime.reject(message["id"].clone()) {
                            self.fail(format!("{error:#}"), cx);
                        }
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }
        let Some(id) = message["id"].as_u64() else {
            return;
        };
        let Some(pending) = self.pending.remove(&id) else {
            return;
        };
        if let Some(error) = message.get("error") {
            let reason = error["data"]["reason"]
                .as_str()
                .or_else(|| error["message"].as_str())
                .unwrap_or("Agent 请求失败");
            if let Pending::Prompt(text) = &pending {
                cx.emit(ConversationEvent::RestoreDraft(text.clone()));
                self.approvals.clear();
            }
            for entry in &mut self.entries {
                if matches!(entry.state.as_str(), "delta" | "pending" | "in_progress") {
                    entry.state = "interrupted".into();
                }
            }
            if matches!(pending, Pending::Initialize | Pending::Models) {
                self.fail(format!("连接失败：{reason}"), cx);
                return;
            }
            self.restore_queued(cx);
            // 失败的是旧请求；保留后续模型选择，等用户主动重试时再应用。
            self.phase = Phase::Ready;
            self.report(format!("请求失败：{reason}"), cx);
            return;
        }
        if message.get("result").is_none() {
            self.pending.insert(id, pending);
            self.fail("Agent 没有返回请求结果。".into(), cx);
            return;
        }
        let result = &message["result"];
        match pending {
            Pending::Initialize => {
                if result["protocolVersion"] != 1
                    || result["_meta"]["aster"]["runtimeControls"] != true
                {
                    self.fail(
                        "Agent 版本不支持此客户端所需的协议与执行审批，请更新 aster-acp。".into(),
                        cx,
                    );
                    return;
                }
                self.request(Pending::Models, "_aster/models/list", json!({}), cx);
            }
            Pending::Models => {
                self.models = result["models"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|item| {
                        let id = item["id"].as_str()?.to_owned();
                        if id.is_empty() {
                            return None;
                        }
                        Some(Model {
                            label: item["name"].as_str().unwrap_or(&id).to_owned(),
                            id,
                        })
                    })
                    .collect();
                let preferred = self
                    .selected_model
                    .take()
                    .filter(|selected| self.models.iter().any(|model| &model.id == selected));
                self.phase = Phase::Ready;
                if let Some(model) = preferred
                    .or_else(|| (self.models.len() == 1).then(|| self.models[0].id.clone()))
                {
                    self.select_model(&model, cx);
                } else if self.models.is_empty() {
                    self.restore_queued(cx);
                    self.report(
                        "Agent 尚未配置模型。请先在 aster-agent 中配置模型，再重新连接。",
                        cx,
                    );
                } else {
                    self.advance(cx);
                }
            }
            Pending::Select(model) | Pending::Configure(model) => {
                self.selected_model = Some(model);
                self.phase = Phase::Ready;
                self.advance(cx);
            }
            Pending::Open => {
                let Some(session) = result["sessionId"]
                    .as_str()
                    .filter(|session| !session.is_empty())
                else {
                    self.fail("Agent 没有返回有效会话编号。".into(), cx);
                    return;
                };
                self.session_id = Some(session.to_owned());
                self.startup_diagnostics.retain(|(id, _)| id == session);
                self.phase = Phase::Ready;
                self.advance(cx);
            }
            Pending::Prompt(text) => {
                if result["stopReason"].as_str().is_none() {
                    self.pending.insert(id, Pending::Prompt(text));
                    self.fail("Agent 没有返回任务结束状态。".into(), cx);
                    return;
                }
                self.phase = Phase::Ready;
                self.approvals.clear();
                if result["stopReason"] == "cancelled" {
                    self.notice = Some("已停止。".into());
                    for entry in &mut self.entries {
                        if matches!(entry.state.as_str(), "delta" | "pending" | "in_progress") {
                            entry.state = "interrupted".into();
                        }
                    }
                }
            }
        }
        cx.notify();
    }

    fn local_id(&mut self, prefix: &str) -> String {
        self.next_entry += 1;
        format!("{prefix}:{}", self.next_entry)
    }

    fn update(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str() {
            Some("agent_message_chunk") => {
                let Some(text) = update["content"]["text"].as_str() else {
                    return;
                };
                let meta = &update["_meta"]["aster"];
                let id = meta["messageId"]
                    .as_str()
                    .map(|id| format!("assistant:{id}"))
                    .unwrap_or_else(|| self.local_id("assistant"));
                let state = meta["messageState"].as_str().unwrap_or("complete");
                let replace = meta["replace"] == true;
                if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
                    if matches!(entry.state.as_str(), "complete" | "interrupted") && !replace {
                        return;
                    }
                    if replace {
                        entry.text = text.to_owned();
                    } else {
                        entry.text.push_str(text);
                    }
                    entry.state = state.to_owned();
                } else if !text.is_empty() {
                    self.entries.push(Entry {
                        id,
                        kind: EntryKind::Assistant,
                        title: "Aster".into(),
                        text: text.to_owned(),
                        state: state.to_owned(),
                    });
                }
            }
            Some("tool_call" | "tool_call_update") => {
                let Some(id) = update["toolCallId"].as_str() else {
                    return;
                };
                let id = format!("tool:{id}");
                if !self.entries.iter().any(|entry| entry.id == id) {
                    self.entries.push(Entry {
                        id: id.clone(),
                        kind: EntryKind::Tool,
                        title: "工具操作".into(),
                        text: String::new(),
                        state: "pending".into(),
                    });
                }
                let entry = self
                    .entries
                    .iter_mut()
                    .find(|entry| entry.id == id)
                    .expect("工具已登记");
                if let Some(title) = update["title"].as_str() {
                    entry.title = title.to_owned();
                }
                if let Some(state) = update["status"].as_str() {
                    entry.state = state.to_owned();
                }
                if update.get("content").is_some() {
                    entry.text = content_text(&update["content"]);
                }
            }
            _ => {}
        }
    }

    fn permission(&mut self, message: &Value, cx: &mut Context<Self>) {
        let id = message["id"].clone();
        if id.is_null() {
            return;
        }
        if self.phase != Phase::Running
            || message["params"]["sessionId"].as_str() != self.session_id.as_deref()
        {
            if let Some(runtime) = &self.runtime {
                let _ = runtime.reply(id, json!({"outcome":{"outcome":"cancelled"}}));
            }
            return;
        }
        if self.approvals.iter().any(|approval| approval.id == id) {
            return;
        }
        let params = &message["params"];
        let options: Vec<_> = params["options"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|option| {
                let id = option["optionId"].as_str()?;
                let label = match id {
                    "allow_once" => "允许本次",
                    "allow_session" => "允许本会话",
                    "reject" => "拒绝",
                    _ => option["name"].as_str().unwrap_or(id),
                };
                Some((id.to_owned(), label.to_owned()))
            })
            .collect();
        if options.is_empty() {
            if let Some(runtime) = &self.runtime {
                let _ = runtime.reply(id, json!({"outcome":{"outcome":"cancelled"}}));
            }
            self.report("Agent 的审批请求缺少可选操作。", cx);
            return;
        }
        let tool = &params["toolCall"];
        self.approvals.push_back(Approval {
            id,
            title: tool["title"].as_str().unwrap_or("请求执行操作").to_owned(),
            code: tool["rawInput"]["code"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| content_text(&tool["content"])),
            options,
        });
    }

    fn answer_permission(&mut self, id: &Value, option: &str, cx: &mut Context<Self>) {
        let Some(index) = self.approvals.iter().position(|approval| {
            &approval.id == id
                && approval
                    .options
                    .iter()
                    .any(|(candidate, _)| candidate == option)
        }) else {
            return;
        };
        if self.phase != Phase::Running {
            return;
        }
        let result = self.runtime.as_ref().expect("审批属于当前连接").reply(
            id.clone(),
            json!({"outcome":{"outcome":"selected","optionId":option}}),
        );
        match result {
            Ok(()) => {
                self.approvals.remove(index);
                cx.notify();
            }
            Err(error) => self.fail(format!("{error:#}"), cx),
        }
    }
}

fn content_text(value: &Value) -> String {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|content| match content["type"].as_str() {
            Some("content") => content["content"]["text"].as_str().map(str::to_owned),
            Some("diff") => Some(format!(
                "{}\n{}",
                content["path"].as_str().unwrap_or("文件变更"),
                content["newText"].as_str().unwrap_or("")
            )),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

#[cfg(test)]
mod tests;
