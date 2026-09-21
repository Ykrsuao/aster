# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目概述

Rivus 是用 Rust + GPUI(zed-industries)+ gpui-component(longbridge)从零构建的桌面应用(AI 工作台 / Agent IDE 形态)。**当前只有外壳,没有任何后端**:三栏边缘自动隐藏、左柱三页切换(会话 / 工作台 / 知识库,后两页尚无内容)、AI 输入卡真实文本输入(Enter 发送 = 清空)、会话面板开合/拖宽/模式切换、主内容内的右面板(开合/拖宽/全屏)、项目托盘选工作文件夹、自绘窗控钮。全 crate 约 8500 行、25 个源文件(22 个实现 + 3 个测试子模块)。

**界面不对照任何设计稿。** 早期以 Pencil 稿为 1:1 目标的阶段已结束,现由用户即兴决定;不要提「与设计稿比对」,也不要去读 .pen。UI 验收 = `cargo check` 通过 + 真机截图给用户看。交互只做用户点名要求的,不要顺手加。

## 常用命令

```bash
cargo check                              # UI 改动的最低验收
cargo run                                # 开 1600×900 窗口
cargo test                               # 全部测试
cargo test all_required_icons_present    # 单测按名字过滤
cargo test edge_gesture::                # 按模块前缀过滤(测试都在各模块的 mod tests 里)
ITERATIONS=50 cargo test lifecycle_tests # gpui::test 多调度种子复跑;SEED=<n> 钉住某一个种子复现
cargo fmt --check                        # CI 闸门之一
cargo clippy --all-targets -- -D warnings # CI 闸门之二(本 crate 的警告即错误)
powershell -File scripts/shot.ps1        # 真机截图:要求 cargo run 的窗口已开着,产物 .shot.png 落仓库根
```

- 本 crate 是 binary(无 lib target),跑单测**不要**用 `cargo test --lib`。
- **UI 改动的真机验收流程**:`cargo check` 零警告 → `cargo run`(后台起窗口)→ `scripts/shot.ps1` 截客户区 → 用 Read 看 `.shot.png`(必要时裁切放大到 13px 图标级别)→ 给用户看。脚本只置前 + 截屏,不合成任何点击/键盘;要看某个交互态(悬停、面板展开)得用户自己把界面摆到那个状态再截。产物已 gitignore。
- **两次截图之间不能做逐像素比对**(2026-09-18 实测):窗口在屏幕上的合成落在亚像素相位上,`CopyFromScreen` 每次拍的相位不同——**同一个构建、同一个静止态,连拍两张能差约 7%(10 万像素)**,而且那条 1px 竖线会在不同 x 上出现、「差值」还随鼠标悬停状态变化。拿它验「零差异」只会追出幽灵。要比就**裁切放大用肉眼比**(视觉准则那套);要核结构就**量颜色分段**:例如找 `#E4E7EC` 竖线的 x → 反推右面板宽度(1600−x),再与 `right_panel::layout::normal_max_width` 对一遍。
- **窗口开着时 `cargo test` 会链接失败**(`failed to remove target\debug\rivus.exe`),不是命令写错:先关掉 rivus 进程再跑。
- **`gpui::test` 的种子来自环境变量,不是属性**:文中多处说的「经 50 个调度种子复跑」就是 `ITERATIONS=50`;不设时只跑种子 0。某个种子红了,`SEED=<n>` 单独复现;`SEED` 与 `ITERATIONS` 同设则跑 `SEED..SEED+ITERATIONS`。每轮的 `seed = N` 打在 stderr 上,要加 `-- --nocapture` 才看得见。这套 `gpui::test` 用例分布在 `app/tests.rs`、`reveal/lifecycle_tests.rs`、`project/workflow_tests.rs` 三处。
- 当前 240 个测试(238 项 crate 内测试 + 2 项 vendor 护栏)。按「有决策就有测试」布置:纯逻辑一律抽到够得着的层再测——边缘手势、同事件仲裁与边序(`edge_gesture.rs`)、垫片的尺寸维与动画 key 派生(`edge_spacer.rs`)、显隐目标态/占用态与端点重定(全屏进出的续走起点、拒绝条件)、真实调度与动画身份(`reveal.rs`、`reveal/lifecycle_tests.rs`)、拖拽调宽规则(`resize_drag.rs`)、拖拽载荷的类型配对(`drag_session.rs`)、右面板尺寸/模式与两侧真实拖拽事件(`right_panel/layout.rs`、`app/tests.rs`)、输入卡宽度上限、竖向节奏与主内容越界(`app/tests.rs`)、目录选择器的结局归一(`folder_picker.rs`)、工作文件夹选择/清空与异步结局(`project.rs`、`project/workflow_tests.rs`)、页面登记表与换页判据(`page.rs`)、派生尺寸关系与图标强调档方向(`chrome.rs`)、图标动效包络/动画 id/播放转移(`row_icon.rs`)、发送判据(`ai_input.rs`)、模式/选中项/滑块的整体转移(`sidebar_panel/mode_switch.rs`)、入口行登记表(`sidebar_panel.rs`)、配色令牌关系(`theme.rs`)、资源完整性与字体族↔内嵌字体(`assets.rs`)、vendor 补丁护栏(`tests/vendor_patches.rs`)。UI 渲染代码不强套单测。
- **改上述任一处的规则前先读该模块的测试**,它们记的是踩过的坑;新增测试请照惯例做变异验证(故意破坏规则,确认测试确实会红)。
- 首次构建要完整编译 zed 的 gpui,很慢;之后靠 Cargo.lock 与增量编译(热态 `cargo check` 约 8 秒)。
- **运行行为与代码树矛盾时,先删 `target/debug/rivus.exe` 强制重链**——Windows 上旧 exe 被占用会导致链接静默跳过,你会对着上一版二进制调试。cargo 输出不要 `tail` 截断,警告全看。
- **CI 在 `.github/workflows/ci.yml`**(2026-09-05 加),两个 job:**Windows** 依次跑 `cargo fmt --check` / `clippy --all-targets -- -D warnings` / `test` / `build`(真的链一次 exe——check 与 clippy 都不链接,MSVC 与 embed 资源的问题只有这一步能抓);**Linux** 只跑 clippy,存在理由只有一个:让 `folder_picker.rs` 里 `cfg(not(target_os = "windows"))` 那条分支真正被编译一次(见该文件头注释)。所以「`cargo check` 零警告」这条验收线**已经从习惯变成闸门**,改动落地前至少本地跑一遍 fmt 与 clippy;`rust-toolchain.toml` 显式列了 `clippy` + `rustfmt` 两个 component 就是为它俩。

### Windows 构建环境

- Rust 钉在 1.95.0(`rust-toolchain.toml`;gpui 用到 1.95 才稳的 `cold_path`)。
- 需要 MSVC(VS Build Tools「使用 C++ 的桌面开发」)。报 `link.exe`/`cl.exe` 错误时检查 PATH 是否被 Git 自带的 `link.exe` 抢占。

## 依赖铁律

- `gpui` / `gpui_platform` 必须钉到 gpui-component 期望的**同一个 zed rev**(当前 `cc053a4a`,2026-08-07),否则两份 gpui 源冲突、编译不过。**上游已不在根 Cargo.toml 钉 rev(跟 zed main 走)**,rev 改从上游 Cargo.lock 的解析值抄;同时 `vendor/gpui-component/Cargo.toml` 里五条 zed 系条目也钉同一值(上游刷新后要重钉)。升级需这些依赖成对手动同步。2026-08-16 已从 1d217ee3(06-12) 升到当前组合,vendor 快照为上游 `fd3bc2b`(根 Cargo.toml + crates/ 共 657 文件)。
- Cargo.toml 里包名用连字符(`gpui-component-assets`),代码里 `use` 下划线(`gpui_component_assets`)。
- `[patch]` 把 gpui-component 指向 **`vendor/gpui-component/`**(本地 fork,文件已入库,保证换机可编译)。当前本地补丁**四处**,每处注释都以 `Local fork patch` 开头:① `crates/base/src/input/base/blink_cursor.rs` 把桌面端 `CURSOR_WIDTH` 钉成 `px(1.)`(上游 2026-08 起为 2);② `crates/ui/src/tooltip.rs` 把 `ManagedTooltipExt` 从 `pub(crate)` 改 `pub`——上游迁移到窗口级 TooltipOverlay 引擎时收掉了这个 trait,外部应用就没有给裸 div 挂自绘 tooltip 的入口了(实现本身零改动);③ `crates/ui/src/input/input.rs` 的 `set_editor_paddings` 加 `&& self.appearance` 守卫——多行输入的引擎内边距存在 state 里,元素上的 `.p_0()` 够不着,`appearance(false)` 的生输入框会被塞进上下各 8px 隐藏 padding(输入卡曾因此从 125 涨到 141);④ `crates/base/src/tooltip.rs` 的 `SHOW_DELAY` 500→200ms——上游半秒悬停延迟在手感上偏迟钝(2026-08-16 用户反馈)。**要改 gpui-component 的行为就改 `vendor/`,不要动 `~/.cargo/git/checkouts/` 缓存。刷新 vendor 快照时这四处要重打**——`tests/vendor_patches.rs` 会校验四处都在(标记计数 + 逐条特征值),丢了就是红灯,不必靠肉眼记。改动补丁数量时同步更新那份清单与本节。
- gpui / gpui-component 的 API 以 `~/.cargo/git/checkouts/` 里已检出的源码(以及 `vendor/`)为准。某个 `Styled` 方法名编译不过时去源码查最接近的助手(如 `.rounded_2xl()`),不要臆造。
- 2026-08-16 起 gpui-component 的输入 API 按模式拆分:单行 `InputState`、多行 `TextareaState`(auto_grow/soft_wrap 只在这档)、代码 `EditorState`。输入卡用的是 `TextareaState` + `Textarea` 元素(UI 层样式壳,有 `Styled`/`appearance`,无 `.small()`)。tooltip 定位枚举 `TooltipPlacement::Above/Right` 改为根导出的 `Placement::Top/Right`。

## 架构

单 binary crate(刻意不做 workspace)。启动链在 `main.rs`:`gpui_platform::application().with_assets(Assets)` → `text_system().add_fonts` 注册内嵌思源黑体(**必须先于一切文本渲染**)→ `gpui_component::init(cx)`(必须在用任何组件前)→ 覆盖全局主题三槽 → `open_window`,窗口第一层必须是 `Root::new(view, window, cx)`。

### 模块地图(详述在 `docs/architecture/`)

上面那句「启动链」是全部装配顺序。每个模块的**决策与踩过的坑**按下表拆到了 `docs/architecture/`,本节只留索引与全局硬规矩——原先全写在这里,把 `CLAUDE.md` 顶到了工作区指令预算的天花板上,尾部会被静默截断。**改动某处前先读对应文件**,代码注释是这个仓库唯一的决策记录,文档只是它的目录。

| 区域 | 详述 | 一句话 |
|---|---|---|
| 三层纸面与悬浮层级 | [`docs/architecture/layers.md`](docs/architecture/layers.md) | chrome 整底永远不动、纸伸缩把垫片推开;右面板是绝对定位覆盖层,行内空间由让位块按「现在画面多宽」预留 |
| 图层1 三条栏与边缘手势 | [`docs/architecture/chrome-and-gesture.md`](docs/architecture/chrome-and-gesture.md) | `chrome.rs` 是栏宽/图标/提示/阴影的唯一来源;三条边的展开阈值、同事件仲裁与同屏排他全在 `EdgeGesture::on_move` |
| 显隐生命周期 | [`docs/architecture/reveal.md`](docs/architecture/reveal.md) | 目标态与占用态是两个概念;5 个实例共用一套 seam(八项操作是 `RevealHost` 的默认方法);开合与端点重定是两个转场,时长按位移量级分两档 |
| 两侧面板与拖拽 | [`docs/architecture/panels.md`](docs/architecture/panels.md) | 会话面板与右面板各自的尺寸策略,以及一轮拖拽的三段接线(`drag_session.rs`) |
| 入口行与页面路由 | [`docs/architecture/entry-and-pages.md`](docs/architecture/entry-and-pages.md) | `PanelEntry` / `Page` 自带外观与谓词、渲染侧只遍历;图标动效状态在 `row_icon.rs` |
| 状态组件、主题与资源 | [`docs/architecture/state-and-assets.md`](docs/architecture/state-and-assets.md) | 哪七个 `Entity` 有状态、`Project`/`folder_picker` 的缝在哪、配色令牌与图标常量怎么守 |

**三条硬规矩(全局,每一页都适用):**

- **chrome 上禁止带底色/描边的浮起小控件**(裸形态与底同平面),唯一例外是顶栏窗控钮的**悬停**底色(Windows 窗控惯例,静置仍裸;见 `title_bar.rs`)。
- **布局一律 flex,不做像素坐标绝对定位**,唯一例外是吸满窗口的 `inset_0` 覆盖层(缩放安全)。
- **派生尺寸一律从源头算、不抄字面量**:栏体 31、图标盒 13、居中内缩 9、相邻目视距 17 全由 `chrome.rs` 的常量派生;改一处要跟着重算的地方(令牌阶梯、反馈底色 Δ、对比度)由 `chrome.rs` 与 `theme.rs` 的测试守。

**UI 改动的验收线**:`cargo check` 零警告 + 真机截图(`powershell -File scripts/shot.ps1`);交互只做用户点名要求的,不顺手加。

## 视觉准则(13px 小图标)

真机截图放大验证,肉眼和「看起来对齐」都不可靠。

- **优先选轴对齐、有内部分割的图形**:曲线密集(双气泡)会发虚,空心大轮廓(单气泡)会显大。
- **视觉偏大的图标用 SVG viewBox 加边距内缩补偿**(如 `-1.5 -1.5 27 27`),**不要缩小 Icon 盒子**——非 13px 盒子在 31px 栏里居中会落在半像素上,整枚发虚。
- **长直边仍发虚的图形,终极解法是按 13px 网格手绘钉像素**:viewBox `0 0 13 13`、描边宽 1、直边的描边中心取 .5 坐标(见 `message-square.svg`、`window-*.svg`)。
- **图标网格自带光学补偿,别去「对齐」它**:Lucide 的 24 网格里方形占 18 单位、圆形占 20、横矩形宽 20——等外框下正方形比圆形视觉重约 27%,方形本就该更小。看到方形比同排圆形小一圈那是设计意图,**放大它会显大**。分量不齐时改**描边**:线宽按图形比例补(方形 `1.5 × 20/18 = 1.67`),网格不动。
- **判断粗细别靠肉眼**:选中/未选中行的前景背景色都不同。按覆盖率 `alpha = (bg-px)/(bg-fg)` 沿线求和得等效线宽再比。
- **整数像素**:31px 是奇数,里面居中的盒子边长也取奇数(13、11)才落整数偏移。文字同理——11px 字要钉 17px 整数行高,默认 φ×11≈17.8 的行盒居中就落半像素。中文字形在几何居中后偏上,常配 1px 下压(`top(px(1.))`)才与文字视觉同线;拉丁字母**行盒**本就居中,文字不加补偿。
- **图标与文字并排时对齐 x-height 中心,不是盒子中心**:`items_center` 对齐的是两个盒子的中心,而文字行盒底部要给降部(g/y/p)留空间,一串没有降部字母的文字(如「Selecta Model」)墨迹底就是基线,行盒中心因此高于视觉重心。**对齐目标取 x-height 中心而不是 cap 中心**——大小写混排里小写那条带主导视觉重心;实测两者可差 1.25px,只按 cap 中心补的话屏上仍偏高(2026-08-30 用户报「没变化」)。x-height 中心与墨量加权重心应当吻合,互为验算。这与上一条不冲突:上一条说的是**文字相对图标盒**,这条是**图标相对文字重心**。同类补偿另见 `title_bar.rs` 窗控钮的 `mt(px(1.))`。

## 仓库现状与约定

- **当前树无后端**,只有 UI 外壳。
- **仓库历史被刻意清空过**:只有 `main` 一条分支(原名 `feat/shell-dnfzt`,后随主干改名切成 `main`,CI 的触发分支同步改过),与远端 `origin`(`Ykrsuao/Rivus`)同步。包名曾短暂改叫 aether,现已改回 `rivus`。所以 `git log` / `git blame` 查不出清空点之前任何一行代码的来由——**代码注释是唯一的决策记录**,别指望从提交历史里翻上下文。
- **早期那版后端已彻底删除**(2026-09-02):`src/alveus/*`(Alveus 引擎、agent 循环、read/write/edit 工具、权限确认、会话持久化)与一份未完成的 bash/shell 工具工作,曾留在三条从不推送的本地分支上(`history/pre-clean` / `backup/bash-shell-wip` / `master`)。**用户判定那是失败产物**,三条分支连同不可达对象已 `git gc --prune=now` 抹除,reflog 也已清空,不可恢复。远端从未有过这些提交。看到旧文档或旧对话提起它们时,注意那是已经不存在的东西。
- 提交信息:conventional 前缀(feat/fix/refactor/docs/test/polish/chore/ci)+ **中文**描述。代码注释、文档一律中文。
- 注释写「为什么」不写「是什么」:现有代码里大量注释记录的是被否掉的方案和踩过的坑(为什么不缩小 Icon 盒子、为什么不用 hover 熄灯),改动这些地方前先读注释,别把结论重新踩一遍。
- 截图产物 `.shot*.png` / `_shot*.png` / `.crop*.png`(置顶截图 → 裁切 → 放大的中间产物)都在 gitignore,不要提交。`scripts/` 下两个脚本要分开看:`shot.ps1`(真机截图)是入库工具,`right-panel-qa.ps1`(SendInput 自动化)是一次性验收工具、已忽略。`docs/agents/*`、`docs/architecture/*` 与 `.github/workflows/ci.yml` 都是入库文件。

## Agent skills

### Issue tracker

issue 与 PRD 存为 GitHub issue(`Ykrsuao/Rivus`),走 `gh` CLI;外部 PR **不**作为
triage 入口。见 `docs/agents/issue-tracker.md`。

### Triage labels

五个状态标签沿用标准名(`needs-triage` / `needs-info` / `ready-for-agent` /
`ready-for-human` / `wontfix`),与仓库原有的分类标签正交。见 `docs/agents/triage-labels.md`。

### Domain docs

单上下文布局(单 binary crate,刻意不做 workspace)。见 `docs/agents/domain.md`。
