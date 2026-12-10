use super::*;
use futures::StreamExt as _;
use std::time::Duration;

#[test]
fn requests_have_distinct_ids_and_notifications_have_none() {
    let (mut runtime, mut commands) = AgentRuntime::recorded();
    let first = runtime.request("initialize", json!({})).unwrap();
    let second = runtime.request("session/new", json!({})).unwrap();
    runtime
        .notify("session/cancel", json!({"sessionId":"s"}))
        .unwrap();
    assert_ne!(first, second);
    assert_eq!(commands.try_recv().unwrap()["id"], first);
    assert_eq!(commands.try_recv().unwrap()["id"], second);
    assert!(commands.try_recv().unwrap().get("id").is_none());
}

#[test]
fn a_closed_transport_does_not_accept_or_silently_drop_a_prompt() {
    let (mut runtime, commands) = AgentRuntime::recorded();
    drop(commands);
    assert!(runtime.request("session/prompt", json!({})).is_err());
}

#[test]
fn an_oversized_request_is_rejected_before_entering_the_transport() {
    let (mut runtime, mut commands) = AgentRuntime::recorded();
    let result = runtime.request(
        "session/prompt",
        json!({"text":"\n\"".repeat(2 * 1024 * 1024)}),
    );
    assert!(result.unwrap_err().is::<FrameTooLarge>());
    assert!(commands.try_recv().is_err());
    runtime
        .request("session/prompt", json!({"text":"你好"}))
        .unwrap();
    assert_eq!(commands.try_recv().unwrap()["params"]["text"], "你好");
}

/// 使用相邻 Agent 仓库的确定性模型，经真正的 Python 进程验证协议与审批。
/// 单独运行使普通 Cargo 测试无需安装 Python，也不会意外调用用户配置的模型。
#[tokio::test]
#[ignore = "需要安装相邻 aster-agent 的 ACP 依赖；不调用真实模型"]
async fn native_agent_round_trip_and_execution_approval() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let agent = std::env::var_os("ASTER_AGENT_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("../aster-agent"));
    let workspace = root.join(".local/agent-smoke/protocol");
    std::fs::create_dir_all(&workspace).unwrap();
    let mut config = LaunchConfig::discover(
        workspace.clone(),
        vec![
            (
                "ASTER_USER_DIR".into(),
                workspace.join("user").to_string_lossy().into(),
            ),
            (
                "ASTER_PROJECT_DIR".into(),
                workspace.join("project").to_string_lossy().into(),
            ),
            ("ASTER_LLM_CONFIG".into(), String::new()),
            ("ASTER_SETTINGS".into(), String::new()),
            ("LITELLM_LOCAL_MODEL_COST_MAP".into(), "True".into()),
        ],
    )
    .unwrap();
    // 先用生产启动方式检查协议和 CLI 参数，避免只通过替换入口的测试。
    let (mut actual, mut actual_events) = AgentRuntime::start(config.clone()).unwrap();
    let handshake = actual
        .request(
            "initialize",
            json!({"protocolVersion":1,"clientCapabilities":{}}),
        )
        .unwrap();
    let actual_initialize = response(
        &actual,
        &mut actual_events,
        handshake,
        &mut 0,
        &mut String::new(),
    )
    .await;
    assert_eq!(actual_initialize["protocolVersion"], 1);
    drop(actual);
    tokio::time::timeout(Duration::from_secs(15), async {
        while actual_events.next().await.is_some() {}
    })
    .await
    .unwrap();

    let module_index = config.arguments.iter().position(|arg| arg == "-m").unwrap();
    config.arguments.truncate(module_index);
    let probe = std::process::Command::new(&config.program)
        .args(&config.arguments)
        .current_dir(&workspace)
        .args(["-c", "import os, sys; assert sys.flags.isolated and sys.flags.utf8_mode; assert os.getcwd() not in sys.path and '' not in sys.path"])
        .status()
        .unwrap();
    assert!(probe.success(), "工作区不能参与解释器启动导入");
    config.arguments.push(
        agent
            .join("packages/aster-acp/tests/fixtures/fake_agent.py")
            .into_os_string(),
    );
    let (mut runtime, mut events) = AgentRuntime::start(config).unwrap();
    let mut approvals = 0;
    let mut transcript = String::new();
    let initialize = runtime.request("initialize", json!({"protocolVersion":1,"clientCapabilities":{},"_meta":{"aster":{"messageStreaming":true,"runtimeControls":true,"structuredProgress":true}}})).unwrap();
    let initialized = response(
        &runtime,
        &mut events,
        initialize,
        &mut approvals,
        &mut transcript,
    )
    .await;
    assert_eq!(initialized["protocolVersion"], 1);
    let create = runtime
        .request(
            "session/new",
            json!({"cwd":workspace,"mcpServers":[],"_meta":{"aster":{"prepare":true}}}),
        )
        .unwrap();
    let session = response(
        &runtime,
        &mut events,
        create,
        &mut approvals,
        &mut transcript,
    )
    .await;
    let session = session["sessionId"].as_str().unwrap();
    let list = runtime
        .request("session/list", json!({"cwd":workspace}))
        .unwrap();
    let before_prompt =
        response(&runtime, &mut events, list, &mut approvals, &mut transcript).await;
    assert!(before_prompt["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["sessionId"] != session));
    assert_eq!(approvals, 0);
    assert!(transcript.is_empty());
    let prompt = runtime
        .request(
            "session/prompt",
            json!({"sessionId":session,"prompt":[{"type":"text","text":"run smoke test"}]}),
        )
        .unwrap();
    let done = response(
        &runtime,
        &mut events,
        prompt,
        &mut approvals,
        &mut transcript,
    )
    .await;
    assert_eq!(done["stopReason"], "end_turn");
    assert_eq!(approvals, 1);
    assert!(transcript.contains("ASTER ACP smoke test passed."));
    let close = runtime
        .request("session/close", json!({"sessionId":session}))
        .unwrap();
    response(
        &runtime,
        &mut events,
        close,
        &mut approvals,
        &mut transcript,
    )
    .await;
    drop(runtime);
    tokio::time::timeout(Duration::from_secs(15), async {
        while events.next().await.is_some() {}
    })
    .await
    .unwrap();
}

async fn response(
    runtime: &AgentRuntime,
    events: &mut mpsc::Receiver<Event>,
    id: u64,
    approvals: &mut usize,
    transcript: &mut String,
) -> Value {
    tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            match events.next().await.expect("Agent 在响应前关闭") {
                Event::Closed(error) => panic!("Agent 连接失败：{error}"),
                Event::Message(message) => {
                    if message["method"] == "session/request_permission" {
                        assert_eq!(
                            message["params"]["toolCall"]["rawInput"]["code"],
                            "print(sum([20, 22]))"
                        );
                        *approvals += 1;
                        runtime
                            .reply(
                                message["id"].clone(),
                                json!({"outcome":{"outcome":"selected","optionId":"allow_once"}}),
                            )
                            .unwrap();
                    }
                    if message["params"]["update"]["sessionUpdate"] == "agent_message_chunk" {
                        transcript.push_str(
                            message["params"]["update"]["content"]["text"]
                                .as_str()
                                .unwrap_or(""),
                        );
                    }
                    if message["id"].as_u64() == Some(id) {
                        assert!(message.get("error").is_none(), "协议请求失败：{message}");
                        return message["result"].clone();
                    }
                }
            }
        }
    })
    .await
    .expect("等待 Agent 响应超时")
}
