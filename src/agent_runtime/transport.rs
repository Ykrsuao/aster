//! 分别排空 stdout 和 stderr，完整帧按序写入；进程回收不依赖界面继续读取事件。

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{bail, Context as _, Result};
use futures::{channel::mpsc, SinkExt as _};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, AsyncWriteExt as _, BufReader},
    sync::{mpsc as commands, oneshot},
    time::timeout,
};

use super::{process_tree::ProcessTree, Event, LaunchConfig};

const FRAME_LIMIT: usize = 8 * 1024 * 1024;
const DIAGNOSTIC_LIMIT: usize = 16 * 1024;
const SHUTDOWN_GRACE: Duration = Duration::from_secs(3);

#[derive(Debug)]
pub(crate) struct FrameTooLarge;

impl std::fmt::Display for FrameTooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("发送内容超过单条消息上限。")
    }
}

impl std::error::Error for FrameTooLarge {}

pub(super) fn encode_frame(value: &Value) -> Result<Vec<u8>> {
    let mut frame = serde_json::to_vec(value)?;
    if frame.len() > FRAME_LIMIT {
        return Err(FrameTooLarge.into());
    }
    frame.push(b'\n');
    Ok(frame)
}

pub(super) async fn run(
    config: LaunchConfig,
    commands: commands::Receiver<Vec<u8>>,
    stop: oneshot::Receiver<()>,
    mut events: mpsc::Sender<Event>,
) {
    if let Err(error) = supervise(config, commands, stop, events.clone()).await {
        let _ = events.send(Event::Closed(format!("{error:#}"))).await;
    }
}

async fn supervise(
    config: LaunchConfig,
    mut commands: commands::Receiver<Vec<u8>>,
    mut stop: oneshot::Receiver<()>,
    events: mpsc::Sender<Event>,
) -> Result<()> {
    let (mut child, mut tree) = ProcessTree::spawn(config)?;
    let mut input = child.stdin.take().context("Agent 输入管道不可用")?;
    let output = child.stdout.take().context("Agent 输出管道不可用")?;
    let diagnostics = child.stderr.take().context("Agent 诊断管道不可用")?;
    let tail = Arc::new(Mutex::new(String::new()));
    let (failures, mut failure_rx) = commands::channel(2);
    let read_failure = failures.clone();
    let mut reader = tokio::spawn(async move {
        let result = read_frames(output, events).await;
        let reason = match result {
            Ok(()) => "Agent 已关闭连接。".to_owned(),
            Err(error) => format!("{error:#}"),
        };
        let _ = read_failure.send(reason).await;
    });
    let writer = tokio::spawn(async move {
        while let Some(frame) = commands.recv().await {
            let result = async {
                timeout(Duration::from_secs(10), input.write_all(&frame))
                    .await
                    .context("Agent 长时间未接收请求")?
                    .context("无法写入 Agent 连接")?;
                Ok::<_, anyhow::Error>(())
            }
            .await;
            if let Err(error) = result {
                let _ = failures.send(format!("{error:#}")).await;
                return;
            }
        }
        // 关闭管道让服务端先释放会话，再由监督任务处理未退出的子进程。
    });
    let mut diagnostic_reader = tokio::spawn(read_diagnostics(diagnostics, tail.clone()));
    let (expected, reason, mut status) = tokio::select! {
        _ = &mut stop => (true, String::new(), None),
        result = child.wait() => (false, "Agent 进程已退出。".to_owned(), Some(result)),
        reason = failure_rx.recv() => (false, reason.unwrap_or_else(|| "Agent 连接已关闭。".into()), None),
    };
    writer.abort();
    let _ = writer.await;
    if status.is_none() {
        status = Some(match timeout(SHUTDOWN_GRACE, child.wait()).await {
            Ok(result) => result,
            Err(_) => {
                if tree.terminate().is_err() {
                    let _ = child.start_kill();
                }
                match timeout(Duration::from_secs(5), child.wait()).await {
                    Ok(result) => result,
                    Err(_) => {
                        reader.abort();
                        diagnostic_reader.abort();
                        bail!("Agent 进程未能退出。");
                    }
                }
            }
        });
    }
    let cleanup = tree.terminate_and_wait().await;
    // 进程退出不代表 stdout 已经读完；先交付管道中的最后几帧，再发送关闭事件。
    // 接收方停读时仍需有界退出，避免窗口销毁后后台线程滞留。
    if timeout(SHUTDOWN_GRACE, &mut reader).await.is_err() {
        reader.abort();
        let _ = reader.await;
    }
    if timeout(Duration::from_secs(1), &mut diagnostic_reader)
        .await
        .is_err()
    {
        diagnostic_reader.abort();
    }
    cleanup?;
    if expected {
        return Ok(());
    }
    let tail = tail
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
        .clone();
    let exit = status
        .and_then(Result::ok)
        .map(|s| s.to_string())
        .unwrap_or_default();
    bail!("{reason} {exit}\n{tail}");
}

async fn read_frames(
    reader: impl AsyncRead + Unpin,
    mut events: mpsc::Sender<Event>,
) -> Result<()> {
    let mut reader = BufReader::new(reader);
    let mut frame = Vec::new();
    loop {
        let available = reader.fill_buf().await.context("无法读取 Agent 回复")?;
        if available.is_empty() {
            if frame.iter().any(|byte: &u8| !byte.is_ascii_whitespace()) {
                bail!("Agent 在消息完成前关闭了连接。");
            }
            return Ok(());
        }
        let newline = available.iter().position(|byte| *byte == b'\n');
        let length = newline.map_or(available.len(), |index| index + 1);
        if frame.len() + length > FRAME_LIMIT + 1 {
            bail!("Agent 回复超过单条消息上限。");
        }
        frame.extend_from_slice(&available[..length]);
        reader.consume(length);
        if newline.is_none() {
            continue;
        }
        if frame.iter().all(u8::is_ascii_whitespace) {
            frame.clear();
            continue;
        }
        let value: Value = serde_json::from_slice(&frame).context("Agent 返回了无效 JSON 消息")?;
        if value.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
            || (value.get("method").is_none() && value.get("id").is_none())
        {
            bail!("Agent 返回了无效的协议消息。");
        }
        frame.clear();
        if events.send(Event::Message(value)).await.is_err() {
            return Ok(());
        }
    }
}

async fn read_diagnostics(mut reader: impl AsyncRead + Unpin, tail: Arc<Mutex<String>>) {
    let mut buffer = [0_u8; 4096];
    loop {
        let count = reader.read(&mut buffer).await.unwrap_or_default();
        if count == 0 {
            break;
        }
        let text: String = String::from_utf8_lossy(&buffer[..count])
            .chars()
            .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
            .collect();
        let mut tail = tail.lock().unwrap_or_else(|poison| poison.into_inner());
        tail.push_str(&text);
        if tail.len() > DIAGNOSTIC_LIMIT {
            let mut start = tail.len() - DIAGNOSTIC_LIMIT;
            while !tail.is_char_boundary(start) {
                start += 1;
            }
            tail.drain(..start);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::StreamExt as _;

    #[tokio::test]
    async fn frames_keep_unicode_and_final_message_before_eof() {
        let (events, mut receive) = mpsc::channel(16);
        let bytes = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":\"\xe4\xbd\xa0\xe5\xa5\xbd\"}\n";
        read_frames(&bytes[..], events).await.unwrap();
        let Some(Event::Message(value)) = receive.next().await else {
            panic!("缺少回复");
        };
        assert_eq!(value["result"], "你好");
        assert!(receive.next().await.is_none());
    }

    #[tokio::test]
    async fn truncated_or_non_protocol_output_fails_explicitly() {
        for bytes in [
            b"{\"jsonrpc\":\"2.0\"}".as_slice(),
            b"provider log\n",
            b"{}\n",
        ] {
            let (events, _) = mpsc::channel(16);
            assert!(read_frames(bytes, events).await.is_err());
        }
    }

    #[tokio::test]
    async fn exiting_process_delivers_buffered_replies_before_closed() {
        let frame = r#"{"jsonrpc":"2.0","id":1,"result":"buffered"}"#;
        let (program, arguments): (&str, Vec<std::ffi::OsString>) = if cfg!(windows) {
            (
                "powershell.exe",
                [
                    "-NoLogo".into(),
                    "-NoProfile".into(),
                    "-NonInteractive".into(),
                    "-Command".into(),
                    format!("for ($index = 0; $index -lt 64; $index++) {{ '{frame}' }}").into(),
                ]
                .into(),
            )
        } else if cfg!(target_os = "linux") {
            (
                "python3",
                [
                    "-I".into(),
                    "-u".into(),
                    "-c".into(),
                    format!("for _ in range(64): print({frame:?})").into(),
                ]
                .into(),
            )
        } else {
            (
                "/bin/sh",
                [
                    "-c".into(),
                    format!(
                        "i=0; while [ $i -lt 64 ]; do printf '%s\\n' '{frame}'; i=$((i+1)); done"
                    )
                    .into(),
                ]
                .into(),
            )
        };
        let config = LaunchConfig {
            program: program.into(),
            arguments,
            workspace: std::env::temp_dir(),
            environment: Vec::new(),
        };
        let (_commands, receiver) = commands::channel(1);
        let (_stop, stopping) = oneshot::channel();
        let (events, mut receive) = mpsc::channel(1);
        let task = tokio::spawn(run(config, receiver, stopping, events));
        timeout(Duration::from_secs(20), async {
            assert!(matches!(receive.next().await, Some(Event::Message(_))));
            // 模拟界面短暂停顿，让子进程退出而消息仍积压在 stdout 和事件队列中。
            tokio::time::sleep(Duration::from_millis(250)).await;
            let mut messages = 1;
            let mut closed = false;
            while let Some(event) = receive.next().await {
                match event {
                    Event::Message(_) => {
                        assert!(!closed, "关闭事件必须排在最后一条回复之后");
                        messages += 1;
                    }
                    Event::Closed(_) => closed = true,
                }
            }
            assert_eq!(messages, 64);
            assert!(closed);
            task.await.unwrap();
        })
        .await
        .expect("退出进程的消息未能排空");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn forced_shutdown_reaps_tools_in_separate_process_groups() {
        let config = LaunchConfig {
            program: "python3".into(),
            arguments: [
                "-I".into(),
                "-u".into(),
                "-c".into(),
                "import json, subprocess, sys, time\n\
                 tool = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(20)'], start_new_session=True)\n\
                 print(json.dumps({'jsonrpc':'2.0','id':1,'result':tool.pid}), flush=True)\n\
                 time.sleep(20)"
                    .into(),
            ]
            .into(),
            workspace: std::env::temp_dir(),
            environment: Vec::new(),
        };
        let (_commands, receiver) = commands::channel(1);
        let (stop, stopping) = oneshot::channel();
        let (events, mut receive) = mpsc::channel(1);
        let task = tokio::spawn(run(config, receiver, stopping, events));
        let pid = timeout(Duration::from_secs(5), receive.next())
            .await
            .unwrap()
            .and_then(|event| match event {
                Event::Message(message) => message["result"].as_u64(),
                Event::Closed(error) => panic!("Agent 启动失败：{error}"),
            })
            .expect("缺少工具进程编号");
        stop.send(()).unwrap();
        timeout(Duration::from_secs(10), task)
            .await
            .unwrap()
            .unwrap();
        assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    }
}
