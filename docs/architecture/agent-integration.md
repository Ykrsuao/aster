# Agent 接入

> 当前版本暂不接入 aster-agent。本文记录工作区内保留的 ACP 实现，代码没有接入启动链，不属于当前应用运行时；恢复接入前需重新审查并验证。

Code 模式的已保留实现支持单个活动会话、已有模型选择、流式回复、工具活动、执行审批与停止。Work 仍是界面；WSL 执行、历史列表与加载、聊天项目指令、模型配置编辑留待后续实现。

## 所有权与接线

```mermaid
flowchart LR
    Input[AiInput 编辑器] --> Conversation[Conversation 会话状态]
    Conversation --> Runtime[AgentRuntime 后台线程]
    Runtime <-->|stdio JSON-RPC| ACP[Python aster_acp]
    ACP --> Agent[CodingAgent]
    Conversation --> View[ConversationView 消息与审批]
    ACP --> History[工作目录内的 .aster/sessions]
```

| 模块 | 边界 |
| --- | --- |
| `agent_runtime.rs::AgentRuntime` | 完整请求入队、后台管道读写、进程树回收；不访问 GPUI |
| `conversation.rs::Conversation` | 握手、请求匹配、连接代次、模型与会话身份、消息和审批状态 |
| `conversation/view.rs::ConversationView` | MessageScroller 跟随尾部与重新测量、Markdown 回复、可展开工具输出 |
| `ai_input.rs::AiInput` | 持有编辑器与会话实体，将当前工作目录及环境转换为启动配置，接收发送与草稿恢复事件 |

这些实体随主区保留；切换页面、入口或 Work/Code 不重建连接。首条输入被会话接管后立即显示在消息列表中，Code 中央选择区随之切换；后台准备不产生消息。审批与状态提示固定在输入卡上方。页头新建和 Code 侧栏新聊天都通过 AiInput 重置会话并读取当前配置继续准备，运行中要求先停止；重置保留编辑器中的草稿。

## 启动与模型配置

用户须先选择现有的本机工作文件夹。Python 解释器依次使用进程环境中的 `ASTER_AGENT_PYTHON`、`ASTER_AGENT_ROOT` 下的虚拟环境，或桌面源码相邻 aster-agent 的虚拟环境。启动参数在 `agent_runtime.rs::LaunchConfig::discover` 中集中定义，使用隔离模式和 UTF-8，避免未受信任的工作目录参与模块导入。开发时 ACP 依赖须已经安装，打开窗口不自动安装依赖。

子进程工作目录与新会话的 cwd 都来自 Project；环境配置中的变量只传给该子进程。首版沿用 Agent 已有模型配置与密钥。源码安装的 Agent 默认配置根可能仍位于 Agent 仓库，可用 Agent 支持的配置环境变量指定；桌面端不复制或编辑密钥。模型选择窗口读取已有模型，空闲时可为当前会话切换模型。

进入 Code 或选择本机工作目录、环境后立即连接并读取模型；模型确定后自动准备会话，首次发送直接复用准备结果。只有一个模型时自动选中；多个模型时由用户选择，同次运行的新会话沿用仍然存在的最近模型。桌面端以 `--no-save-model` 启动支持此参数的 Agent，模型选择只作用于会话及本次运行的最近选择。模型列表接口尚未返回持久化的默认项，因此不从列表顺序猜测上次选择。

空闲连接、选模和准备均静默进行，模型入口保留模型名称或“选择模型”，不随准备阶段切换提示。用户主动打开模型窗口时仍显示加载反馈；需要处理的错误和模型选择保持可见。带 `_meta.aster.startupDiagnostic` 标记的信任、恢复和工具启动提示单独显示在输入卡上方，可滚动查看，直到当前连接重置。点击发送立即显示用户消息并清空对应草稿，尚未完成的准备统一计入“正在处理…”等待，不重复添加消息或清空后来输入的内容。

同一配置的重复通知不重复建连，后台准备失败后也不循环重试；用户发送或点击重新连接才重试。准备阶段仍可输入和发送，一条等待中的消息在就绪后自动发出。工作目录或变量变化时，空会话废弃旧准备；已有对话或待发送输入要求先停止、新建，避免把旧上下文发送到另一工作目录。清空目录或切到不支持的环境只回收空会话。WSL 配置仍可在环境菜单中保存，但发送会明确提示仅支持本机。

## 协议与状态

1. `initialize` 使用协议版本 1，启用 `_meta.aster` 的 messageStreaming、runtimeControls、structuredProgress。服务端须确认执行审批能力，才继续接入。
2. `_aster/models/list` 读取模型，`_aster/models/select` 选择创建会话时使用的模型。
3. `session/new` 在模型确定后传当前目录和 `_meta.aster.prepare: true`，无需等待输入。后端提前构造运行时、连接 MCP 并刷新模型元数据，不发起模型推理；临时空会话不出现在历史列表，正常关闭时清理。准备完成后才发送等待中的输入。
4. `session/prompt` 运行期间接收 `session/update` 与 `session/request_permission`；同一时间只接纳一条输入。
5. 运行时停止发送 `session/cancel` 通知，等待原 prompt 的结束结果；超时关闭所属进程。已有会话的模型修改使用 `_aster/session/configure`。准备和模型配置串行执行；准备中再次选模型时保留最后一次选择，配置完成后才发送等待中的输入。旧请求失败时取消等待中的输入，但保留后续模型选择供主动重试；再次选择模型时以最新选择为准。

关键约束由 `conversation/tests.rs` 与 `ai_input/lifecycle_tests.rs` 验证：

- 编辑器收到 Accepted 后，仅在内容仍与已接纳文本相同时清空；错误恢复也只写入空编辑器。未选目录时不接纳输入。准备取消、失败或同步传输入队失败时，将原消息标为“未发送”并保留复制入口；即使已有新草稿而跳过恢复，原文也不会丢失。
- 等待输入携带对应消息 id；传输成功只更新该消息的状态。传输入队前完成 JSON 序列化和 8 MiB 帧大小校验，准备期间接纳输入时也提前检查。超限保留草稿并继续使用原连接；取消和失败统一退队，不自动重放；再次发送视为新的提交，不按相同文本合并不同尝试。
- 未发送时也完成准备，重复通知、切回 Code 不重复创建会话；准备中的发送只排入一次。
- 连接代次与 sessionId 一起过滤旧事件。完成后的消息增量不再写入已结束回合。
- 回复按 messageId 归并：delta 追加，最终 replace 替换预览；工具 content 是累计快照，整体替换。回复与工具详情中的 Markdown 链接仅允许 HTTP 和 HTTPS 地址交给系统打开。
- 审批按钮回复它所显示的请求 id 与服务端提供的选项，处理后失效；其他会话、停止中或没有选项的请求回复取消。
- 只有待发送输入或运行任务才显示停止按钮。准备阶段取消未发送输入仍保留后台准备；运行中等待后端确认，不把“通知已发出”当成“任务已停止”。

## 进程与恢复

每个活动会话独占一个受管 Python 进程。Windows 在恢复子进程主线程前加入 Job Object；Linux 通过独立的监督进程收养 ACP 的孤儿后代，包括另建进程组的工具，并在关闭控制管道时回收；其他 Unix 平台使用独立进程组。丢弃连接关闭输入并限时等待，超时请求强制回收。stdout 与 stderr 分开读取，stderr 仅保留有界诊断尾部；进程退出后先排空 stdout，再通知界面断开。

首版不自动重放失败请求。断线时保留已有消息并恢复尚无替代草稿的输入；仅有未发送消息时允许使用原配置重新连接，重连保留这些消息且只做准备。消息进入传输队列后即视为可能已有远端历史，错误或取消不回滚这一事实；断线后须通过新建会话重新开始。Agent 保存工作目录内的历史，桌面暂未提供历史加载，因此切勿把“新建”误作恢复连接。

## 恢复接入后的验证入口

当前二进制未编译 Agent、Conversation 和对应的生命周期测试。`cargo test` 与 `cargo test -- --ignored` 都不会运行这些用例。按名称过滤后若显示 0 项测试，说明没有验证这条流程。

以下命令仅供恢复模块、依赖与测试装配后使用。先用 `cargo test -- --list` 确认对应名称已出现，再运行保留的测试。

- `ITERATIONS=50 cargo test ai_input::lifecycle_tests` 用模拟协议与 GPUI 调度验证草稿交接。PowerShell 按仓库指南设置并清除环境变量。
- 安装相邻 aster-agent 的 ACP 依赖后，`cargo test native_agent_round_trip_and_execution_approval -- --ignored --nocapture` 用真实 Python 进程和确定性假模型核对会话历史与执行审批，产物位于 `.local/agent-smoke/protocol/`。
