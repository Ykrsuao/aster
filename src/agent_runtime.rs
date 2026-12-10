//! ACP 进程的所有权留在后台线程；窗口只发送完整请求并接收完整事件。
//! 丢弃句柄会关闭输入并回收所属进程树，取消窗口任务不会留下 Python 或工具子进程。

use std::{ffi::OsString, path::PathBuf};

use anyhow::{bail, Context as _, Result};
use futures::channel::mpsc;
use serde_json::{json, Value};
use tokio::sync::{mpsc as commands, oneshot};

mod process_tree;
mod transport;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LaunchConfig {
    pub program: PathBuf,
    pub arguments: Vec<OsString>,
    pub workspace: PathBuf,
    pub environment: Vec<(String, String)>,
}

impl LaunchConfig {
    pub fn discover(workspace: PathBuf, environment: Vec<(String, String)>) -> Result<Self> {
        if !workspace.is_absolute() || !workspace.is_dir() {
            bail!("请选择一个存在的工作文件夹。");
        }
        for (name, value) in &environment {
            if name.is_empty() || name.contains(['=', '\0']) || value.contains('\0') {
                bail!("环境变量名称或内容无效。");
            }
        }
        let root = std::env::var_os("ASTER_AGENT_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../aster-agent"));
        let program = std::env::var_os("ASTER_AGENT_PYTHON")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                root.join(if cfg!(windows) {
                    ".venv/Scripts/python.exe"
                } else {
                    ".venv/bin/python"
                })
            });
        // 子进程会切换到任务目录，先固定解释器路径；不解析虚拟环境的符号链接。
        let program = std::path::absolute(program).context("无法确定 Agent 解释器路径")?;
        if !program.is_file() {
            bail!("找不到 Agent 的 Python 环境。请在 aster-agent 中安装 ACP 依赖，或通过 ASTER_AGENT_PYTHON 指定解释器。");
        }
        Ok(Self {
            program,
            // 工作区尚未经过信任检查，不能参与 Python 的启动导入。
            arguments: [
                "-I",
                "-X",
                "utf8",
                "-u",
                "-m",
                "aster_acp",
                "--select-model",
                "--no-save-model",
                "--no-sandbox",
            ]
            .into_iter()
            .map(Into::into)
            .collect(),
            workspace,
            environment,
        })
    }
}

#[derive(Debug)]
pub(crate) enum Event {
    Message(Value),
    Closed(String),
}

pub(crate) struct AgentRuntime {
    outgoing: commands::Sender<Vec<u8>>,
    stop: Option<oneshot::Sender<()>>,
    next_id: u64,
}

impl AgentRuntime {
    pub fn start(config: LaunchConfig) -> Result<(Self, mpsc::Receiver<Event>)> {
        let (outgoing, commands) = commands::channel(8);
        let (events, receiver) = mpsc::channel(16);
        let (stop, stopping) = oneshot::channel();
        std::thread::Builder::new()
            .name("aster-acp".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                match runtime {
                    Ok(runtime) => {
                        runtime.block_on(transport::run(config, commands, stopping, events))
                    }
                    Err(error) => {
                        use futures::SinkExt as _;
                        let mut events = events;
                        let _ = futures::executor::block_on(
                            events.send(Event::Closed(format!("无法启动 Agent 运行时：{error}"))),
                        );
                    }
                }
            })
            .context("无法启动 Agent 后台线程")?;
        Ok((
            Self {
                outgoing,
                stop: Some(stop),
                next_id: 1,
            },
            receiver,
        ))
    }

    pub fn request(&mut self, method: &str, params: Value) -> Result<u64> {
        let id = self.next_id;
        self.next_id = id.checked_add(1).context("Agent 请求编号已耗尽")?;
        self.send(request_value(id, method, params))?;
        Ok(id)
    }

    pub fn validate_request(&self, method: &str, params: Value) -> Result<()> {
        transport::encode_frame(&request_value(self.next_id, method, params))?;
        Ok(())
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0", "method":method, "params":params}))
    }

    pub fn reply(&self, id: Value, result: Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0", "id":id, "result":result}))
    }

    pub fn reject(&self, id: Value) -> Result<()> {
        self.send(json!({"jsonrpc":"2.0", "id":id, "error":{"code":-32601,"message":"Unsupported client method"}}))
    }

    fn send(&self, value: Value) -> Result<()> {
        self.outgoing
            .try_send(transport::encode_frame(&value)?)
            .context("Agent 连接已关闭或请求队列已满")
    }

    #[cfg(test)]
    pub(crate) fn recorded() -> (Self, RecordedCommands) {
        let (outgoing, receiver) = commands::channel(8);
        (
            Self {
                outgoing,
                stop: None,
                next_id: 1,
            },
            RecordedCommands(receiver),
        )
    }
}

fn request_value(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc":"2.0", "id":id, "method":method, "params":params})
}

pub(crate) use transport::FrameTooLarge;

#[cfg(test)]
pub(crate) struct RecordedCommands(commands::Receiver<Vec<u8>>);

#[cfg(test)]
impl RecordedCommands {
    pub fn try_recv(&mut self) -> Result<Value, commands::error::TryRecvError> {
        self.0
            .try_recv()
            .map(|frame| serde_json::from_slice(&frame).expect("请求必须是有效 JSON"))
    }

    pub fn close(&mut self) {
        self.0.close();
    }

    pub fn is_closed(&self) -> bool {
        self.0.is_closed()
    }
}

impl Drop for AgentRuntime {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

#[cfg(test)]
mod tests;
