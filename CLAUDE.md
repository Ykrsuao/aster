# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目概述

Aster（aster）是用 Rust + GPUI(zed-industries,经 crates.io 的 `gpui-pre` 快照)+ gpui-component(longbridge,仓库现名 gpui-kit)构建的桌面 AI 工作台。**当前只有界面,不接后端**:三栏边缘自动隐藏、左柱四页切换(工作台、知识库与定时任务尚无内容)、会话面板(多工作文件夹、折叠、模式切换)、输入卡(Enter 发送 = 清空草稿)、项目托盘选工作文件夹、自绘窗控钮。**右面板已整体移除、等待重新设计**(2026-10-29 用户决定;旧实现在提交 `404def3` 里,它的图标留在 `assets.rs` 的 `RESERVED` 里)。**Agent 接入暂时拆掉**(2026-10-14 用户决定先把界面做好再接):曾经的 NOOA/ACP 接入(会话、消息视图、进程通信、模型配置及其测试、文档与验收脚本)当时存进了本地分支 `backup/agent-integration`(提交 `0380082`,从未推送),**这条分支已经丢失**(2026-10-28 清理时核实:分支与提交都不在仓库里,也没有可找回的悬空对象),接回 Agent 只能重写。

**界面不再对照早期 Pencil 设计稿。** 现由用户即兴决定;用户提供的截图作为当次改动参考,不读取旧 .pen。UI 验收 = `cargo check` 通过 + 真机截图给用户看。交互只做用户点名要求的,不要顺手加。

## 常用命令

```bash
cargo check                              # UI 改动的最低验收
cargo run                                # 启动桌面窗口(默认尺寸见 src/main.rs)
cargo test                               # 全部测试
cargo test all_required_icons_present    # 单测按名字过滤
cargo test edge_gesture::                # 按模块前缀过滤(测试都在各模块的 mod tests 里)
ITERATIONS=50 cargo test lifecycle_tests # gpui::test 多调度种子复跑;SEED=<n> 钉住某一个种子复现
cargo fmt --check                        # CI 闸门之一
cargo clippy --all-targets -- -D warnings # CI 闸门之二(本 crate 的警告即错误)
powershell -File scripts/shot.ps1        # 真机截图:要求 cargo run 的窗口已开着,产物在 .local/visual-checks/
```

- 本 crate 是 binary(无 lib target),跑单测**不要**用 `cargo test --lib`。
- **UI 改动的真机验收流程**:`cargo check` 零警告 → `cargo run`(后台起窗口)→ `scripts/shot.ps1` 截客户区 → 用 Read 看 `.local/visual-checks/shot.png`(必要时裁切放大到 13px 图标级别)→ 给用户看。脚本只置前 + 截屏,不合成任何点击/键盘;要看某个交互态(悬停、面板展开)得用户自己把界面摆到那个状态再截。产物已 gitignore。
- **两次截图之间不能做逐像素比对**(2026-09-18 实测):窗口在屏幕上的合成落在亚像素相位上,`CopyFromScreen` 每次拍的相位不同——**同一个构建、同一个静止态,连拍两张能差约 7%(10 万像素)**,而且那条 1px 竖线会在不同 x 上出现、「差值」还随鼠标悬停状态变化。拿它验「零差异」只会追出幽灵。要比就**裁切放大用肉眼比**(视觉准则那套);要核结构就**量颜色分段**:例如找左面板与主内容分界处的 x → 左垫片收着时它就是左面板宽度,启动时应等于 `resize_drag::MIN_W`。
- **窗口开着时 `cargo test` 会链接失败**(`failed to remove target\debug\aster.exe`),不是命令写错:先关掉 aster 进程再跑。
- **`gpui::test` 的种子来自环境变量,不是属性**:文中多处说的「经 50 个调度种子复跑」就是 `ITERATIONS=50`;不设时只跑种子 0。某个种子红了,`SEED=<n>` 单独复现;`SEED` 与 `ITERATIONS` 同设则跑 `SEED..SEED+ITERATIONS`。每轮的 `seed = N` 打在 stderr 上,要加 `-- --nocapture` 才看得见。这套 `gpui::test` 用例分布在 `app/tests/`、`reveal/lifecycle_tests.rs`、`row_icon/lifecycle_tests.rs`、`sidebar_panel/mode_switch/lifecycle_tests.rs`、`project/workflow_tests.rs`、`ai_input.rs`。
- 测试数量以 `cargo test` 输出为准。按「有决策就有测试」布置:纯逻辑一律抽到够得着的层再测——边缘手势、同事件仲裁与边序(`edge_gesture.rs`)、垫片的尺寸维与稳定表面 key 派生(`edge_spacer.rs`)、显隐目标态/占用态、真实调度与展示采样(`reveal.rs`、`reveal/lifecycle_tests.rs`)、拖拽调宽规则(`resize_drag.rs`)、主内容放不下时左面板让位(`space_budget.rs`)、左面板的真实拖拽事件(`app/tests/panel_drag.rs`)、输入卡宽度上限与竖向节奏(`app/tests/input_card.rs`)、目录选择器的结局归一(`folder_picker.rs`)、工作文件夹选择/清空与异步结局(`project.rs`、`project/workflow_tests.rs`)、页面登记表与换页判据(`page.rs`)、派生尺寸关系、图标强调档方向与线宽落一列(`chrome.rs`)、图标动画 id/播放转移与真实调度(`row_icon.rs`、`row_icon/lifecycle_tests.rs`)、发送判据(`ai_input.rs`)、模式/选中项/滑块的整体转移与真实帧(`sidebar_panel/mode_switch/lifecycle_tests.rs`)、入口行登记表(`sidebar_panel/entry.rs`)、配色令牌关系(`theme.rs`)、资源完整性、尺寸与处理策略、应用/`svgsim` 产物一致性(`assets.rs`、`examples/svgsim/input.rs`)、像素吸附的数学与解析(`icon_hint.rs`)、vendor 补丁护栏(`tests/vendor_patches.rs`)、注释与文档里代码引用的存在性(`tests/doc_references.rs`)。UI 渲染代码不强套单测。
- **改上述任一处的规则前先读该模块的测试**,它们记的是踩过的坑;新增测试请照惯例做变异验证(故意破坏规则,确认测试确实会红)。
- 首次构建要完整编译 gpui(crates.io 上的 `gpui-pre` 源码,零 git 拉取),很慢;之后靠 Cargo.lock 与增量编译(热态 `cargo check` 约 8 秒)。
- **运行行为与代码树矛盾时,先删 `target/debug/aster.exe` 强制重链**——Windows 上旧 exe 被占用会导致链接静默跳过,你会对着上一版二进制调试。cargo 输出不要 `tail` 截断,警告全看。
- **CI 在 `.github/workflows/ci.yml`**(2026-09-05 加),两个 job:**Windows** 依次跑 `cargo fmt --check` / `clippy --all-targets -- -D warnings` / `test` / `build`(真的链一次 exe——check 与 clippy 都不链接,MSVC 与 embed 资源的问题只有这一步能抓);**Linux** 只跑 clippy,存在理由只有一个:让 `folder_picker.rs` 里 `cfg(not(target_os = "windows"))` 那条分支真正被编译一次(见该文件头注释)。所以「`cargo check` 零警告」这条验收线**已经从习惯变成闸门**,改动落地前至少本地跑一遍 fmt 与 clippy;`rust-toolchain.toml` 显式列了 `clippy` + `rustfmt` 两个 component 就是为它俩。

### Windows 构建环境

- Rust 钉在 1.98.1(`rust-toolchain.toml`):跟 zed 在 gpui-pre 0.3.10 对应提交上钉的版本走,升 gpui-pre 时按 zed 那个提交的 `rust-toolchain.toml` 同步。此前是 1.95.0(gpui 用到 1.95 才稳的 `cold_path`),2026-09-21 随两个上游一起升。
- 需要 MSVC(VS Build Tools「使用 C++ 的桌面开发」)。报 `link.exe`/`cl.exe` 错误时检查 PATH 是否被 Git 自带的 `link.exe` 抢占。

## 依赖铁律

- **两个上游,一个版本号绑在一起。** gpui 不再从 zed 的 git 仓库钉 rev,改用上游 gpui-kit 发到 crates.io 的 **`gpui-pre` 系列**(zed 某个提交的快照,lib 名仍是 `gpui` / `gpui_platform`,代码里 `use gpui::*` 不变):根 `Cargo.toml` 钉 `gpui = { package = "gpui-pre", version = "=0.3.10" }`,**必须与 `vendor/gpui-component/Cargo.toml` 的 `[workspace.dependencies]` 钉的同一个版本**,否则两份 gpui 类型不兼容、编译不过。升级 = 刷新 vendor 快照 → 抄它钉的 gpui-pre 版本 → 按 zed 对应提交的 `rust-toolchain.toml` 同步 Rust 版本(crates.io 上 `gpui-pre` 的描述写着对应的 zed 提交)。当前组合:gpui-pre **0.3.10**(zed@08cbb88,2026-10-26)+ vendor 快照 **longbridge/gpui-kit@611b55e**(2026-10-26,v0.8.1 之后)。此前是 gpui-pre 0.3.6 + 快照 `d56539a`(2026-09-21,2026-10-27 升到当前组合,应用侧只改了一处弃用名 `ScrollWheelEvent`→`ScrollEvent`);再往前是 git 钉 zed `cc053a4a`(08-07)+ 快照 `fd3bc2b`(08-16),2026-09-21 一次性升到 0.3.6 组合,期间上游仓库从 gpui-component 改名 gpui-kit、`crates/ui` 改名 `crates/component`、资源 crate 改名 `gpui-kit-assets`,并新增了 umbrella crate `gpui-kit`(本仓库**不用**它,直接依赖 `gpui-component`,少一层间接)。
- Cargo.toml 里包名用连字符(`gpui-component` / `gpui-kit-assets`),代码里 `use` 下划线(`gpui_component` / `gpui_kit_assets`)。
- 组件库是 **path 依赖直指 `vendor/gpui-component/`**(本地 fork,文件已入库,换机可编译、构建零 git 拉取;2026-09-21 前是 `git = …` + `[patch]` 中转,仓库改名后那层中转没有存在理由了)。快照只含我们真正构建的四个 crate(`crates/base`、`crates/component`、`crates/component-macros`、`crates/assets`)+ 工作区根 `Cargo.toml`(vendor crate 靠它继承 edition 与依赖版本)+ 根 `README.md`(base 的一条单测 `include_str!` 它当 markdown 样本)+ `examples/fixtures/test.md` 与 `themes/aurora.json`(component 的两条单测 `include_str!` 它们,2026-10-27 起入库,否则 `scripts/vendor-test.sh` 编不过 component 的测试)+ `LICENSE-APACHE` + `.rustfmt.toml`,共 2414 文件;story/kit/shell/webview/fps 与其余 examples 刻意不入库。**刷新快照 = 用上游同样这几项整目录覆盖 `vendor/gpui-component/`,再重打下面十处补丁**(整目录覆盖会静默冲掉它们;上游文件是 CRLF,用脚本打补丁前先转 LF)。当前本地补丁**十处**,每处注释都以 `Local fork patch` 开头:① `crates/component/src/tooltip.rs` 把 `ManagedTooltipExt` 从 `pub(crate)` 改 `pub`——上游迁移到窗口级 TooltipOverlay 引擎时收掉了这个 trait,外部应用就没有给裸 div 挂自绘 tooltip 的入口了;② `crates/component/src/input/input.rs` 的 `set_editor_paddings` 加 `&& self.appearance` 守卫——多行输入的引擎内边距存在 state 里,元素上的 `.p_0()` 够不着,`appearance(false)` 的生输入框会被塞进上下各 8px 隐藏 padding(输入卡曾因此从 125 涨到 141;`app/tests/input_card.rs::the_input_card_stays_the_height_the_user_asked_for` 量的就是这个);③ `crates/base/src/tooltip.rs` 的 `request_hide` **离开即隐藏**——上游把「隐藏延迟」与「离开后一段时间内再悬停别的图标免等待」揉成同一个 grace period,提示离开后要拖 300ms 才消失(2026-09-21 用户要求「快点消失」);现在内容立即清掉、只让免等待窗口继续跑(Base UI 的 `closeDelay: 0` + provider `timeout`);④ `crates/base/src/scrollbar.rs` 为 `ScrollbarThumbStyle` 增加可选 `length_scale`(默认不缩放),按视口与内容比例计算自然长度后缩放,绘制、命中与拖动共用同一几何;保留最小长度与真实滚动范围,最终不超过轨道,滑块随内容和窗口变化;⑤ `crates/component/src/message_scroller.rs` 为 `MessageScroller` 增加可选 `with_scrollbar_renderer` 回调,传入绑定内部列表且带稳定 ID 的滚动条,由应用返回覆盖层并配置几何与颜色;未提供回调沿用上游绘制,`scrollbar(false)` 仍优先关闭;⑥ `crates/base/src/scrollbar.rs` 为 `Scrollbar` 增加实例级 `motion` 覆盖,未设置时继承主题;设置窗口用默认的零时长动效保留两秒闲置等待并即时显隐,不修改应用的减弱动态设置；⑦ `crates/component/src/menu/popup_menu.rs` 的快捷键提示沿用菜单文字的字号和常态、选中、禁用配色，保持可读性；⑧ 同一菜单文件的首次及回环向下导航只选可交互项，确认时重新校验；输入框在文本边界放出的左右移动由菜单接回子菜单导航，保留文本内移动和 Shift 选区语义；⑨ 子菜单按自身宽度与两侧可用空间选择展开方向，水平及竖向偏移交由 `anchored` 参与窗口边界校准，避免小窗口裁切；⑩ 菜单提供默认开启的实例级 `shadow(bool)`，关闭时只保留零模糊的 1px 轮廓，移除模糊阴影且保持圆角、布局及菜单锚点。**2026-10-27 从八处减到五处**:光标钉 1px、重复聚焦不藏光标两处上游已原样修掉(#3515);跨触发者防串台(邻居的 hover-out 撤掉新提示)上游在组件层用 `WindowState::tooltip_overlay_for_trigger` 认主人,不再需要往请求里塞 `ElementId`;悬停延迟 500→200ms 改由启动时 `chrome::install_tooltip_defaults` 安装 `TooltipDefaults` 配置(上游 #3376),不再改源码常量,由 `chrome.rs` 的测试守 200ms。补丁 ③④⑧⑨ 在 vendor 里各带单测,上游已修掉的「重复聚焦不藏光标」也留了一条 `state.rs::test_textarea_focus_immediately_shows_cursor` 当回归哨兵——这些都只能用 `scripts/vendor-test.sh` 跑。**要改 gpui-component 的行为就改 `vendor/`,不要动 `~/.cargo/registry/` 缓存。** `tests/vendor_patches.rs` 会校验十处都在(标记计数 + 逐条特征值),丢了就是红灯,不必靠肉眼记。改动补丁数量时同步更新那份清单与本节。vendor 自己的 `gpui::test` 不在根 `cargo test` 里,也没法 `cargo test -p gpui-base`(它不是工作区成员)或直接用 vendor 的清单(成员表里的 story/kit/examples 不在快照里),**用 `scripts/vendor-test.sh tooltip` 跑**(component 层加 `VENDOR_CRATE=crates/component VENDOR_PACKAGE=gpui-component`)——脚本临时裁成员表、借根 Cargo.lock 起步解析、开 `test-support` 特性、跑完恢复,不进 CI。
- **Windows 平台圆角补丁**在 `vendor/gpui-windows/`，根 `[patch.crates-io]` 让平台依赖和应用入口共用这份 `gpui-pre-windows`。升级 GPUI 时同步同版本的平台快照并保留圆角补丁，来源与验证见该目录的 `README.md`。窗口整体由 DirectComposition 柔和裁剪；原生区域只裁经典外框，不能再用整数圆角裁切，否则边缘会恢复锯齿。
- gpui 的 API 以 `~/.cargo/registry/src/*/gpui-pre-0.3.10/` 里的源码为准,gpui-component 的以 `vendor/gpui-component/` 为准，Windows 平台实现以 `vendor/gpui-windows/` 为准。某个 `Styled` 方法名编译不过时去源码查最接近的助手(如 `.rounded_2xl()`),不要臆造。2026-09-21 升级时 gpui 侧唯一的破坏性改动是 `Window::blur()` 多了一个 `cx` 参数,组件库侧零改动。
- 2026-08-16 起 gpui-component 的输入 API 按模式拆分:单行 `InputState`、多行 `TextareaState`(auto_grow/soft_wrap 只在这档)、代码 `EditorState`。输入卡用的是 `TextareaState` + `Textarea` 元素(UI 层样式壳,有 `Styled`/`appearance`,无 `.small()`)。tooltip 定位枚举 `TooltipPlacement::Above/Right` 改为根导出的 `Placement::Top/Right`。

## 架构

单 binary crate(刻意不做 workspace)。启动链在 `main.rs`:`gpui_platform::application().with_assets(Assets)`→ 设置系统应用身份 → `gpui_component::init(cx)`(必须在用任何组件前)→ 装 tooltip 时序 → 覆盖占位符与光标颜色(字体沿用系统默认) → `open_window`,窗口第一层必须是 `Root::new(view, window, cx)`。系统标识从 Cargo 包名读取,应用显示名与主窗口标题均为“Aster”。

### 模块地图(详述在 `docs/architecture/`)

上面那句「启动链」是全部装配顺序。每个模块的**决策与踩过的坑**按下表拆到了 `docs/architecture/`,本节只留索引与全局硬规矩——原先全写在这里,把 `CLAUDE.md` 顶到了工作区指令预算的天花板上,尾部会被静默截断。**改动某处前先读对应文件**,代码注释是这个仓库唯一的决策记录,文档只是它的目录。

| 区域 | 详述 | 一句话 |
|---|---|---|
| 三层纸面与悬浮层级 | [`docs/architecture/layers.md`](docs/architecture/layers.md) | chrome 整底永远不动、纸伸缩把垫片推开;左面板的调宽柄骑在分界线上,绘制与命中都压在主内容浮层之上 |
| 图层1 三条栏与边缘手势 | [`docs/architecture/chrome-and-gesture.md`](docs/architecture/chrome-and-gesture.md) | `chrome.rs` 集中栏宽/图标构件/提示/阴影;图标源规格在 `icon_asset.rs`;三条边的展开阈值、同事件仲裁与同屏排他全在 `EdgeGesture::on_move` |
| 显隐生命周期 | [`docs/architecture/reveal.md`](docs/architecture/reveal.md) | 目标态与占用态分开;4 个实例共用转移与展示交接,尺寸和占用同次采样,动效跟随系统设置 |
| 会话面板与拖拽 | [`docs/architecture/panels.md`](docs/architecture/panels.md) | 会话面板的尺寸策略与小窗让位,以及一轮拖拽的三段接线(`drag_session.rs`) |
| 入口行与页面路由 | [`docs/architecture/entry-and-pages.md`](docs/architecture/entry-and-pages.md) | `PanelEntry` / `Page` 自带外观与谓词、渲染侧只遍历;图标动效状态在 `row_icon.rs` |
| 状态组件、主题与资源 | [`docs/architecture/state-and-assets.md`](docs/architecture/state-and-assets.md) | 哪些 `Entity` 有状态、`Project`/`folder_picker` 的缝在哪、配色令牌与图标常量怎么守 |


**三条硬规矩(全局,每一页都适用):**

- **chrome 默认使用与底同平面的裸图标**。允许顶栏窗控钮与登录下拉箭头的悬停底色、左柱导航与底栏面板开关的圆角悬停底框,以及左柱当前页的选中底块;悬停与选中规则见 `docs/architecture/chrome-and-gesture.md`,底框均无描边和阴影。**导航与入口行的选中底框保持比悬停更强的对比：浅色加深，深色提亮为深灰；悬停选中项时保留选中底色。** 调整配色时按 `docs/architecture/state-and-assets.md` 的主题约定检查各自背景上的反差。
- **布局一律 flex,不做像素坐标绝对定位**。`absolute()` 只用在四种形状上:吸满父盒的 `inset_0` 覆盖层(测量 canvas、图标换层、滚动条层,缩放安全);偏移全为 0 的贴边盒(`app.rs` 图层1 的三条栏与 Logo 格);贴面板边缘的拖拽柄(`drag_session::resize_handle`,左面板那根骑线偏出半个柄宽);唯一要算坐标的模式切换器滑块(`sidebar_panel/mode_switch.rs::mode_switcher`,`left` 随 `slider_position` 插值)。新增的绝对定位不属于这四种就改回 flex。
- **派生尺寸一律从源头算、不抄字面量**:栏体 31、居中内缩 9、相邻目视距 17 由 `chrome.rs` 派生,图标盒 13 与描边来自 `icon_asset.rs`;改一处要跟着重算的地方(令牌阶梯、反馈底色 Δ、对比度)由 `chrome.rs` 与 `theme.rs` 的测试守。

**UI 改动的验收线**:`cargo check` 零警告 + 真机截图(`powershell -File scripts/shot.ps1`);交互只做用户点名要求的,不顺手加。

## 视觉准则(13px 小图标)

真机截图放大验证,肉眼和「看起来对齐」都不可靠。

- **定时任务外圈**取中间分量,静置和悬停都做原尺寸视觉核对,详见 `docs/architecture/state-and-assets.md`。

- **图标文件默认使用 Lucide 原版**(`viewBox 0 0 24 24`、描边 2、坐标一个不动),盒子默认 13px(`chrome::ICON_SIZE`;窗控钮 11、发送箭头 18、顶栏下拉箭头 12 按枚登记在 `icon_asset::catalog` 上,渲染尺寸也从那张表取)。**像素对齐由装载时的吸附完成**(`icon_hint.rs`,2026-09-22,与字体 hinting 同源):**只有横平竖直线段的端点与矩形的边**吸到最近的像素中心,斜线、曲线的端点一律不动(第一版把每个端点都吸,square-pen 的笔尖被吸成一团、用户当场看出来——斜线本就靠抗锯齿成形,吸了只改形状不会更清晰);`<circle>` 圆心吸到像素中心、半径取整像素,半径变化超过 1/8 的小圆(git-branch 的圆点)不动(2026-09-23,修「定时任务」表盘四个极点各两列灰),落在圆周上的路径端点跟着圆走(search 的柄);描边改写成 `icon_asset::ICON_STROKE_PX`(1px,绝对像素、不随盒子缩放)。所以**不要再在 svg 里调描边(1.5/1.4/1.67)、加 viewBox 内缩、按 13 网格手绘钉像素**——那些都是直接栅格化时代的补偿,现在全是无效改动;新增常规图标 = 把 Lucide 原版放进 `assets/icons/`、在登记表上登记名字(与尺寸)。`assets.rs::every_icon_hints_cleanly` 守源格式与对应的吸附或保形策略。**右面板的文件、变更图标按用户截图自绘**,是用户明确授权的来源例外;右面板移除后它们留在 `assets.rs` 的 `RESERVED` 里,轮廓尺寸与重新登记时要补的验收见 `docs/architecture/state-and-assets.md`「主题 / 字体 / 资源」。
- **根因与两条走过的弯路**:13px 盒装 24 网格,每格 0.54px,没有一条直边能落到像素边界上,每条线按各自落点变成一列 70% 灰或两列灰——这是「图标不干净」的全部原因,gpui 管线本身没问题(2× 栅格 + 2×2 盒式降采样,`snap_bounds` 先把盒子对齐物理像素,所以盒子坐不坐整像素不影响 SVG 的清晰度)。同日试过 12px 盒 + 把直线逐枚挪到奇数坐标:干净了,但强迫矩形取偶数格、对称图形挪半格,工作台变稀、文件夹变方,用户否掉。13 是奇数,24 网格的正中正好在第 7 列中心,对称图形的中线天然干净,反而比 12 更适合吸附。
- **线的分量在 `ICON_STROKE_PX` 里调,不在颜色里调**:吸附后的线以像素中心为轴,不超过 1px 就整条落在一列里;现取 1.0(2026-09-22 晚用户要「1px 绝对笔画」,图标与文字同一分量)。同日早些曾取 0.85(原先 13px 盒里 1.5 描边落成的实际宽度),那时用户嫌 1px 重三成、后来又嫌图标比文字轻一档——实际只有 ≤0.875「轻」与 ≥0.9「重」两档可选。
- **量覆盖率,别靠肉眼**:`GRID=1 cargo run --example svgsim -- assets/icons/*.svg` 自动按应用登记的尺寸、描边、吸附与派生处理打印覆盖率网格,轴向直线全是同一档(1px 线打成 9)即合格;`RAW=1` 按登记尺寸看原文件。显式传 `13 1` 等尺寸/描边是实验模式,策略开关只用于实验。PowerShell 先用 `$env:GRID='1'` 设置环境变量。量等效线宽时使用当前控件与悬停状态的实际前景背景色,按覆盖率 `alpha = (bg-px)/(bg-fg)` 沿线求和再比。
- **图标网格自带光学补偿,别去「对齐」它**:Lucide 的 24 网格里方形占 18 单位、圆形占 20、横矩形宽 20——等外框下正方形比圆形视觉重约 27%,方形本就该更小。看到方形比同排圆形小一圈那是设计意图,**放大它会显大**。分量不齐时改网格里的尺寸、**不改描边**:描边一律 2,由吸附统一改写。
- **整数像素**:31px 是奇数,里面居中的盒子边长也取奇数(13、11)才落整数偏移;SVG 的盒子 gpui 会先对齐物理像素,真正必须整数的是被拿去当 padding 的 `ICON_INSET`。文字同理——11px 字要钉 17px 整数行高,默认 φ×11≈17.8 的行盒居中就落半像素。中文字形在几何居中后偏上,常配 1px 下压(`top(px(1.))`)才与文字视觉同线;拉丁字母**行盒**本就居中,文字不加补偿。
- **图标与文字并排时对齐 x-height 中心,不是盒子中心**:`items_center` 对齐的是两个盒子的中心,而文字行盒底部要给降部(g/y/p)留空间,一串没有降部字母的文字(如「Selecta Model」)墨迹底就是基线,行盒中心因此高于视觉重心。**对齐目标取 x-height 中心而不是 cap 中心**——大小写混排里小写那条带主导视觉重心;实测两者可差 1.25px,只按 cap 中心补的话屏上仍偏高(2026-08-30 用户报「没变化」)。x-height 中心与墨量加权重心应当吻合,互为验算。这与上一条不冲突:上一条说的是**文字相对图标盒**,这条是**图标相对文字重心**。同类补偿另见 `title_bar.rs` 窗控钮的 `mt(px(1.))`。

## 仓库现状与约定

- **当前树不接后端**(2026-10-14 起,见「项目概述」):备份分支已丢失,接回 Agent 要重写。原先的做法留作参考:在外部 NOOA 进程上通过 ACP 驱动,不在 Rust 界面内实现 Agent 循环(接入文档 `docs/architecture/agent-integration.md` 随分支一起丢了)。补丁 ⑤(`MessageScroller` 滚动条回调)当前无调用方,是给接回后的消息区留的,别当死补丁删掉。
- **仓库历史被刻意清空过**:主干为 `main`,远端以 `git remote -v` 为准。`git log` / `git blame` 查不到清空点之前的代码来由,这部分决策以代码注释为准。
- **早期那版后端已彻底删除**(2026-09-02):`src/alveus/*`(Alveus 引擎、agent 循环、read/write/edit 工具、权限确认、会话持久化)与一份未完成的 bash/shell 工具工作,曾留在三条从不推送的本地分支上(`history/pre-clean` / `backup/bash-shell-wip` / `master`)。**用户判定那是失败产物**,三条分支连同不可达对象已 `git gc --prune=now` 抹除,reflog 也已清空,不可恢复。远端从未有过这些提交。看到旧文档或旧对话提起它们时,注意那是已经不存在的东西。
- 提交信息:conventional 前缀(feat/fix/refactor/docs/test/polish/chore/ci)+ **中文**描述。代码注释、文档一律中文。
- 注释写「为什么」不写「是什么」:现有代码里大量注释记录的是被否掉的方案和踩过的坑(为什么不缩小 Icon 盒子、为什么不用 hover 熄灯),改动这些地方前先读注释,别把结论重新踩一遍。
- **新写的注释不带日期,也不讲演变经过**:不写「2026-xx-xx 用户要求……」「原先是 X,后来改成 Y」,改动的来龙去脉写进提交信息(清空点之后的历史 `git log` 查得到)。被否掉的方案照样值得记,但写成现在时的理由——「不用 X:因为 Y」。现有注释里的日期与历史叙述不追溯改写。
- **注释与文档里指路用 `文件.rs::名字`、`模块::名字` 或完整测试名**:`tests/doc_references.rs` 逐条核对它们仍然存在,改名、拆分、挪文件后它会红。提到已经删掉的项时别写成这种可解析的形式(写裸名,如「曾有 `bar_icon_ink()`」)。
- 调试产物集中在 `.local/visual-checks/`(已 gitignore):`shot.png` 是最新截图,`crop.png` 是默认裁切,旧截图归档在 `archive/`。`scripts/` 下:`shot.ps1`(真机截图)、`vendor-test.sh`(跑 vendor crate 自己的单测,见依赖铁律),以及读 `shot.png` 的三个测量辅助——`crop.ps1`(裁切放大)、`measure.ps1`(量颜色分段)、`rows.ps1`(按行统计墨量);`hover-bottom.ps1` 把鼠标移到窗口底缘看底栏手势。根目录只放项目配置文件,脚本放 `scripts/`,调试产物放 `.local/`。`.nooa/` 会话数据与 `.claude/settings.local.json` 本地配置也已忽略,整理时保留。`docs/agents/*`、`docs/architecture/*` 与 `.github/workflows/ci.yml` 都是入库文件。

## Agent skills

### Issue tracker

issue 与 PRD 存在当前 Git 远端对应仓库的 GitHub issue 中,走 `gh` CLI;外部 PR **不**作为
triage 入口。见 `docs/agents/issue-tracker.md`。

### Triage labels

五个状态标签沿用标准名(`needs-triage` / `needs-info` / `ready-for-agent` /
`ready-for-human` / `wontfix`),与仓库原有的分类标签正交。见 `docs/agents/triage-labels.md`。

### Domain docs

单上下文布局(单 binary crate,刻意不做 workspace)。见 `docs/agents/domain.md`。
