# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## 项目概述

Rivus 是用 Rust + GPUI(zed-industries)+ gpui-component(longbridge)从零构建的桌面应用(AI 工作台 / Agent IDE 形态)。**当前只有外壳,没有任何后端**:三栏边缘自动隐藏、左柱三页切换(会话 / 工作台 / 知识库,后两页尚无内容)、AI 输入卡真实文本输入(Enter 发送 = 清空)、会话面板开合/拖宽/模式切换、主内容内的右面板(开合/拖宽/全屏)、项目托盘选工作文件夹、自绘窗控钮。全 crate 约 8500 行、24 个源文件(21 个实现 + 3 个测试子模块)。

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
- **`gpui::test` 的种子来自环境变量,不是属性**:文中多处说的「经 50 个调度种子复跑」就是 `ITERATIONS=50`;不设时只跑种子 0。某个种子红了,`SEED=<n>` 单独复现;`SEED` 与 `ITERATIONS` 同设则跑 `SEED..SEED+ITERATIONS`。每轮的 `seed = N` 打在 stderr 上,要加 `-- --nocapture` 才看得见。这套 `gpui::test` 用例分布在 `app/tests.rs`、`reveal/lifecycle_tests.rs`、`project/workflow_tests.rs` 三处。
- 当前 223 个测试(221 项 crate 内测试 + 2 项 vendor 护栏)。按「有决策就有测试」布置:纯逻辑一律抽到够得着的层再测——边缘手势、同事件仲裁与边序(`edge_gesture.rs`)、垫片的轴与动画 key 派生(`edge_spacer.rs`)、显隐目标态/占用态与端点重定(全屏进出的续走起点、拒绝条件)、真实调度与动画身份(`reveal.rs`、`reveal/lifecycle_tests.rs`)、拖拽调宽规则(`resize_drag.rs`)、右面板尺寸/模式与两侧真实拖拽事件(`right_panel/layout.rs`、`app/tests.rs`)、目录选择器的结局归一(`folder_picker.rs`)、工作文件夹选择/清空与异步结局(`project.rs`、`project/workflow_tests.rs`)、页面登记表与换页判据(`page.rs`)、派生尺寸关系与图标强调档方向(`chrome.rs`)、图标动效包络/动画 id/播放转移(`row_icon.rs`)、发送判据(`ai_input.rs`)、模式/选中项/滑块的整体转移(`sidebar_panel/mode_switch.rs`)、入口行登记表(`sidebar_panel.rs`)、配色令牌关系(`theme.rs`)、资源完整性与路径常量命名(`assets.rs`)、vendor 补丁护栏(`tests/vendor_patches.rs`)。UI 渲染代码不强套单测。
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

### 布局与悬浮层级(核心,不是普通三段布局)

根视图 `app.rs::RivusApp` 保留 chrome 整底 + 前景 flex 的几何布局,右面板属于主内容区:

- **图层1 chrome 整底**:`absolute().inset_0()` 的浅灰底(`CHROME_BG` #ECECEC)。左上角唯一一枚 Logo、顶条(`title_bar.rs`)、左柱导航(`sidebar.rs::sidebar_rail`)、底条左右两组图标(`status_bar.rs::status_bar`)全部用绝对定位钉死在这张底上,**永远渲染、从不移动、不卸载**。
- **图层2 中间纸**:`middle-paper` 统一绘制 `PANEL_SIDE_BG` 底色与 `SurfaceLevel::MiddlePaper` 的阴影;左侧视图只提供内容、裁切和展开宽度,自身不画背景或阴影。
- **图层3 主内容白纸**:使用 `SurfaceLevel::ContentPaper`,覆盖在中间纸上方,展开左侧区域时缩小自身占位,露出其下的中间纸。通过 `deferred` 的默认优先级 0 延后绘制,阴影投在中间纸上。
- **主内容内的右面板**:与输入卡所在区域同属 `content` 的子项,不再与中间纸并列。普通模式在主内容内占右侧宽度,以 1px 的 `PANEL_DIVIDER` 细线分隔;全屏模式只填满主内容区,不覆盖左侧会话面板,也不画内部分隔线。右面板不再叠加独立纸面阴影,避免同一主内容内部出现模糊灰带。使用 `deferred` 优先级 1,在同档输入卡之后注册和绘制。tooltip 保持优先级 2,避免嵌套面板因晚注册反过来盖住提示。
  - **面板是绝对定位的覆盖层,行内空间由一块「让位块」预留**(2026-09-18 连修两次真机反馈)。面板本身**永远** `absolute` 贴右缘,不参与主内容那一行的宽度分配;`app.rs` 在它原来的位置放一块透明让位块,宽度取 `RightPanel::reserved_width(now)`,规则在 `right_panel/layout.rs`(可单测):
    - **取「现在画面多宽」**(`reveal::current_size`,与渲染同一帧的采样),**用普通宽度封顶**。于是卡片是被面板**推着**走的:开合与拖拽跟手(0→360 平滑推开),进出全屏时卡片**原地不动**、由面板盖上去/揭开。
    - 两次踩过的坑各是一种「取错值」:① 让面板回到 flex 流 → 退出全屏的第一帧它的宽度还是满屏的,输入卡那一列被挤成 0 宽,**卡片按 min-content 撑破容器、往左戳出主内容区**;② 让位取**目标**宽度(全屏 = 0)→ 进全屏的那一帧卡片就跳到全屏位置,**肉眼看到「输入卡向右移动」**,而那一帧面板还没盖到它。
    - 全屏多出来的那部分(从普通宽度涨到整块主内容)**盖在内容上、不占行**,所以要用普通宽度封顶;退出全屏时让位因此全程是普通宽度,卡片就地被揭开。
    - 回归测试 `app/tests.rs::fullscreen_never_moves_the_input_card`(两处退化都变异验证过:面板回到 flex 流红在「卡片跑出主内容区」,让位取目标宽度红在「进全屏把卡片往右推:普通态在 380px,途中跑到 560px」)。

前景 `v_flex` 保留顶垫片 + 中段 `h_flex`(左垫片 + 工作区)+ 底垫片;工作区内的中间纸排左侧会话面板与主内容白纸,主内容内部再排页面内容和右面板。右面板开合只改变主内容内部的分宽,不改变主内容外边界。**纸面不添加外边留白或圆角**,只在展开、露出下层时用阴影表现悬浮。`chrome::elevated_surface` 仅设置阴影,颜色集中在 `theme.rs` 的 `SURFACE_SHADOW_*` 与 `INPUT_SHADOW_*`。中间纸、主内容白纸与输入卡(`SurfaceLevel::InputCard`)共用两层阴影的几何:近层偏移 1px/模糊 3px,远层偏移 2px/模糊 8px;输入卡的透明度单独减半,纸面不变。输入卡只保留上方与两侧阴影,外层裁切盒在卡底截止;上方与左右各留 16px 绘制空间,以负边距抵消,不改变尺寸与居中位置。项目托盘本身不加阴影,也不承接卡底投影,保持平面样式。输入卡保留原有圆角与常态发丝边,聚焦时边框不加深,只显示光标。卡面以 `deferred` 优先级 1 绘制,tooltip 优先级 2 仍在其上且不受裁切影响。**页面内容按当前页取**:会话页是输入卡,另两页当前为空;右面板的实例跨页保留。

三个垫片是**透明让位块**,只做宽/高 0→31 的动画把中间纸及其内容整体推开/放回,露出图层1 的对应边缘——「纸伸缩、栏不动」。图标全程不参与动画。垫片自己不画任何东西:没有 child、没有背景色。**会话面板是中间纸上的内容区域**,只是同样复用 `reveal` 显隐生命周期。

三个垫片在 `RivusApp` 里存成 `spacers: [Entity<EdgeSpacer>; Edge::COUNT]`,由 **`Edge::ALL.map(...)` 生成**——数组位置按构造即是 `Edge::index()`,顺序不再是人工对齐的约定。`EdgeSpacer::new(edge)` **只收一个 `Edge`**,轴(`SpacerAxis::of`)与动画 key(`anim_key`)都由它派生,两者的正确性由 `edge_spacer.rs` 的测试守。原先是三行手写的 `new(axis, key)`,其中两行类型完全相同、**调换编译照过**,结果是顶边手势去驱动底边垫片,而那处构造要 `Window`、测不了。**刻意不叫 `title_bar` / `sidebar` / `status_bar`**——那三个名字属于图层1 的三条栏(同名纯函数),字段与函数同名是两层平面模型里最容易读串的一处。

两条硬规矩:**chrome 上禁止带底色/描边的浮起小控件**(裸形态与底同平面);**布局一律 flex,不做像素坐标绝对定位**,唯一例外是吸满窗口的 `inset_0` 覆盖层(缩放安全)。

### 图层1 公共构件 `chrome.rs`

横跨三条栏与输入卡的规格与构件收在这里,不要在各文件里再抄一份:

- **`BAR_SIZE = 31.`**:栏体尺寸。图层1 三条栏、图层2 三块垫片、边缘手势触发区宽度**全部同源于此**,不是「某几处高度恰好都是 31」。奇数是刻意的(31 里居中的 13 图标盒偏移 9 才落整像素)。
- **`ICON_SIZE = 13.`**:图标**盒**边长。与同为 13 的正文字号数值相同但各调各的,别拿它去设 `text_size`。
- **派生值一律从源头算,不抄字面量**:`ICON_INSET = (BAR_SIZE - ICON_SIZE)/2 = 9`(图标在栏里居中的内缩,以前在 `app.rs` / `status_bar.rs` / `title_bar.rs` 各抄一份 `px(9.)`);`ICON_GAP = ICON_GAP_HALF*2 + DIVIDER_W = 17`(相邻图标目视距,以前左柱写 `gap(px(17.))`、底栏写 `gap8+槽1+gap8`,同一个数两种编码只靠注释相连)。「居中落整像素」与「两条栏节奏同源」由 `chrome.rs` 末尾的测试守。`ICON_GAP` 的 17 与视觉准则里「11px 字钉 17px 行高」那个 17 数值相同但各调各的,别一起替。
- **`WINDOW_CONTROL_WIDTH = 34.` / `DEFAULT_PANEL_WIDTH = 280.`**:前者是窗控钮与面板全屏钮共用的列宽(让上下两枚图标的中心落在同一条竖线上);后者是左侧会话面板的初始展开宽度。右侧面板的尺寸策略**不在这里**,在 `right_panel/layout.rs`。
- **`chrome_icon(path, tooltip, placement)`**:底栏那些不可切换的可点图标(左柱三枚走 `chrome_nav`),静置灰、悬停加深、手型、同族浮层提示,用图标路径当元素 id——**前提是路径稳定**。返回**不透明元素**:曾经返回 `Stateful<Div>` 好让底栏开关在其上再挂 `on_click` 与 active 基色,代价是 12 个调用点全都能 `.bg()`/`.border_1()` 破掉「chrome 上禁止浮起小控件」这条硬规矩而毫无编译期阻力,真用到那份自由的只有 1 处。
- **`card_icon(path, tooltip, placement)`**:图层2 输入卡上那一枚(当前只有附件图标),除**静置色浅一档**外与 `chrome_icon` 逐项相同。同一个 `theme::ICON` #666666 与底的亮度差在栏上是 137、在纯白卡上是 153,卡上的静置图标因此被读成常亮/选中态(2026-08-30 用户反馈「看起来就好像我选中他了」)。卡上那档取 `theme::TEXT_MUTED`,**与会话面板未选中行共用同一个令牌**——那条关系要编译期保证,两个等值常量会各自漂移。
- **`IconSurface`(`Bar`/`Card`)**:「哪个表面取哪一档静置色」的唯一编码处。**是枚举而不是给 `icon_shell` 传裸 `u32`**——静置色只有两个合法值,裸 u32 能传进 `theme::BORDER` 之类而编译照过、测试照绿(同 `EdgeSpacer::new(axis, key)` 那个坑的形状)。卡底那一行有三个着色点(附件图标、模型选择器、卡底托盘)全部引它,各写一份 `TEXT_MUTED` 就是同一个决定三处编码。**悬停与 active 的加深终点不随表面变**,`icon_shell` 不把那两档交给调用方。
- **`chrome_nav(path, tooltip, placement, current, on_click)`**:左柱导航那三枚(点击换页 + 当前页常亮)。当前页取 `theme::ICON_CURRENT`,**比开关的 active 终点 `ICON_STRONG` 更深一档**——两者都是「这一枚现在生效中」,但开关还有第二条通道(填实/空心换枚),颜色只是帮腔;导航图标没有填实变体,颜色是唯一的通道,得自己走满一档。**与 `chrome_toggle` 刻意保持两个入口**,虽然形状已经一样:两个 bool 语义不同(面板开着 / 人在这一页)、取的深色也是两档,合成一个入口就得靠调用方传对 `IconEmphasis`,而两个变体调换编译照过。
- **`IconEmphasis`(`Idle`/`Active`/`Current`)**:「哪一档强调取哪两个前景色」的唯一编码处,同 `IconSurface` 那条理由——不给 `icon_shell` 再叠两个 bool(类型相同、调换编译照过)。它同时编码了「**悬停只加深、不回浅**」:`ICON_CURRENT` 比加深终点还深,一律 hover 到 `ICON_STRONG` 会让当前页那枚变浅、读成「离开了这一页」。方向由 `chrome.rs` 的测试守,令牌本身谁深谁浅由 `theme.rs` 守。
- **`chrome_toggle(id, path, tooltip, placement, active, on_click)`**:可切换的那一档(底栏左右面板开关)。**`id` 与 `path` 分开传**——开关的渲染路径随状态翻转(`panel-left` ↔ `panel-left-filled`,右侧同理),拿路径当 id 会让按 id 存的交互态(悬停跟踪、托管 tooltip)每次开合被整个丢弃重来。左右开关各有独立的稳定 id。各入口的前景色由私有的 `icon_shell` 一处给出;原先开关住在 `status_bar.rs`,靠「后设 `text_color` 覆盖先设」这条 GPUI 层叠假设成立,还把 `theme::ICON` 又抄了一遍。
- **`panel_toggle(id, path, tooltip, active, on_click)`**:面板顶部工具按钮,沿用同一套图标配色和提示,透明点击范围为 `WINDOW_CONTROL_WIDTH` × `BAR_SIZE`(34x31px),13px 图标居中。列宽与顶栏窗控钮同源,让右上角全屏图标与上方关闭图标的中心落在同一条竖线上。固定向下显示提示,不增加可见底色或描边,返回不透明元素。
- **`refined_tooltip` / 私有 `card_shadow()`**:悬停提示保留原有两层宽幅软阴影;输入卡走 `elevated_surface` 的强度减半的贴边阴影并裁掉底边投影,项目托盘不加阴影,不改变提示样式。

### 边缘展开策略(`edge_gesture.rs`)

三条垫片由根视图统一的全窗 mouse-move 驱动,四个常量:`TRIGGER 31` / `RELEASE 40` / `EXPAND_TRAVEL 8` / `TELEPORT 300`。

规则本身是**纯决策**,关在 `edge_gesture.rs::EdgeGesture::on_move` 里,不碰 `Context`/`Entity`/`Window`:输入鼠标位置、视口高、`EdgeLifecycle { target_open, occupied }` 与本次 `held` 保持边集合,输出该展开/收回哪几条边。两个同型生命周期 `EdgeSet` 收进具名结构,构造点没有传反语义的机会。`app.rs::handle_mouse_move` 读取生命周期和局部控件优先区域,再把决策落到对应垫片上。**改这里的规则务必先看本模块的测试**——规则均有对应用例,且经过变异验证(故意破坏规则时测试确实会红)。

三条边的判据全部由「鼠标到该边的距离」导出(`Edge::distance`),不按边各写一套坐标比较;方向差异收在 `Edge::toward`(朝该边为正)。触发区宽度取 `chrome::BAR_SIZE`。

- **展开**:在某边 31px 触发区内,**朝该边累计净移动超过 8px** 才展开(150ms ease-out)。纵向路过左缘柱、沿栏走到端头拐弯,净分量都够不到阈值,不会误唤。
- **同事件仲裁**(2026-09-05):同一 mouse-move 最多展开一边；角落里两边同时越过阈值时,比较各自**累计净位移**而非最后一步位移,较大者胜出,相等时明确左边优先、不借遍历顺序决定。先收齐候选再给出唯一展开决定,并清空本轮累计,不把另一条边排队等着弹出。
- **反向即清零,且不留负债**:累计 clamp 到 0。不 clamp 的话反向走得越远越难唤出栏,手感是「刚从栏上挪开一点就唤不动了」。
- **收回**:越过距边 40px 的收回线才收,轻微移出不抖。
- **同屏最多一条栏**:其它边只要仍 Occupied,就全局屏蔽本边累计,包括**本事件才开始收回**的情况与恰好踩在收回线上的情况；不能用「已离开领地」代替「占用已释放」。占用持续到本档收回完成(让位块 160ms、面板 410ms),而**同一条边不屏蔽自己**,可以立即反向展开。
- **等待期间的推动不排队**(2026-09-05 用户确认):旧栏收完后,鼠标停住不动不会自动显示新栏；需要新的朝边推动重新越过阈值。如果已经推到边缘并停住,就先移开一点再推回来。这保留主动推动的触发方式,不引入延迟自动展开。
- **瞬移过滤**:单事件位移 >300px 判为虚构增量(鼠标离窗再入、弹窗遮罩冻结后的首个事件),一次就能凑满 8px 阈值造成「路过就弹栏」;瞬移事件跳过累计,但仍按位置做收回检查。
- **控件优先**:鼠标位于右面板全屏按钮实际点击范围及外扩 4px 内时,仅把顶边加入 `held`。顶栏保持当前目标态,该边累计立即清零;仍更新鼠标基线并正常处理左边、底边,不能提前跳过整个 mouse-move。离开按钮区域后恢复常规判断,不兑现保护期间的旧位移。按钮范围在实际绘制时更新,随顶栏让位和窗口缩放变化;准备或复用元素时保留上一帧的有效范围,不能在 `render` 开头清空。面板开合会清掉旧范围,关闭或首次尚未绘制按钮时不启用保护。

### Reveal 状态模块

`reveal.rs::RevealController` 是显隐生命周期的深模块,由 **3 个 adapter / 5 个实例**共用(`EdgeSpacer` ×3 + `SidebarPanel` + `RightPanel`)。外部 seam 只有 `set_target(host, target, cx)` / `target(host)` / `is_occupied(host, now)` / `retarget_extent(host, cx)` / `render(host, now, element)` **五项**；`RevealHost` adapter 只提供控制器存放处和 `RevealSpec { key, extent, dimension, timing }`。调用方不再接触阶段、`epoch`、动画参数、票据或 `&mut RevealState`。

- **端点重定与目标态转移是两件事**(2026-09-18):`set_target` 改的是显隐意图,`retarget_extent` **只换宽度端点**、目标态与占用态都不动,用于「面板进出全屏」——那时面板一直在屏上,变的只是宽度。少了它动画的 `delta` 早已是 1,新宽度一帧到位,真机上就是「全屏是硬跳」。**拖拽调宽不许调它**:跟手的宽度必须逐像素贴着鼠标,不能有缓动。
- **转场时长按「位移量级」分两档**(`Timing`,挂在 `RevealSpec::timing` 上,2026-09-18):让位块是 31px 级(`Timing::Spacer` = 150ms `ease_out_quint`),**两个面板**是几百像素级(`Timing::Panel` = **400ms `ease_in_out`**,缓入缓出)。**开合与端点重定读同一个值**,所以同一块区域不会有两种手感。分档的由来:面板此前与让位块共用 150ms + quint,按 25fps 只有三四帧、而 quint 把七成距离压在前两帧,**动画其实一直在跑,只是快到人眼读不出来**——先在全屏进出上被反馈(「都是一下就全屏一下就退出」),后在左侧面板开合上被反馈(「左面板也需要动画」);中间还试过 300ms + 三次减速,仍被反馈「还是有点快」。两条真机证据:150ms 时第一次采样就已到位;改档后能量到 7 个中间宽度。两档缓动都直接用 gpui 自己的函数(都是普通 `fn`,渲染管线与采样共用),所以只有 quint 那份**手抄**式需要逐点比对(`hand_copy_matches_gpui_ease_out_quint`),`ease_in_out` 不存在漂移的可能。**释放余量也按档算**(`Timing::hide_delay()` = 本档时长 + 10ms):面板那档若沿用让位块的 160ms,收回动画播到一半面板就被移出布局,画面直接断掉;顺带,面板收回期间别的边继续被同屏排他挡住——它还在屏幕上。
- **`size_now` 采样「现在画面多宽」必须用当前动画那一档**(`animation_timing`),否则大位移那次续走会拿小位移的进度去算;面板的让位块也从同一个读口取数(`reveal::current_size`)。
- 端点重定的起点必须用**当前动画自己的端点**采样,不能用实时 `spec.extent`:调用它时布局标志已经翻过、`spec.extent` 已是新值,拿它采样会把新宽度当成当前画面,起点等于终点——动画静默失效。控制器为此保留 `animation_target: Option<f32>`(渲染仍读实时端点,所以这一份只服务于那次采样)。`None` = **从未跑过动画**(构造时就是展开态的 host),那种 host 的画面一直等于实时端点、「原宽度」不可知,重定因此被拒;收起途中与已释放同样拒绝——否则会把正在收窄的画面重新撑开。

- **目标态与占用态是两个领域概念**(2026-08-30):目标态是用户最近一次意图,指令接受后立即变化；占用态是界面空间排他权,展开开始立即取得,收回完整结束并退出布局后才释放。收回动画播完前因此是 `Closed + Occupied`(让位块那一档是 160ms,面板那一档是 410ms),不是一个含混的「不再 open」。**说这两件事时就用这两个词**,不要漂到「打开状态」/「当前状态」/「已展开」——那几个说法恰好把两个概念混成一个,而它们分开正是本模块存在的理由。
- `SidebarPanel` 的底栏按钮读**目标态**,所以点击收回后立即熄灭；`RivusApp::handle_mouse_move` 同时读取目标态与占用态:同边按目标态决定能否反向,其它边按占用态做排他。**两个读口按名字分开**(`target` / `is_occupied`),不再是一个 `status()` 返回的两字段快照——占用要时钟、目标不要,而没有一个调用方同时读两半;合成一个壳就得让读目标态的地方也捧一个 `now` 进来。
- `set_target` 把转移、通知与 GPUI 定时器接线收在同一处,票据与 timer 统一使用 `background_executor` 的时钟(测试虚拟时钟不会提前触发后永久卡在 Occupied)。重复目标是 no-op、不推进 `epoch`;收回签发带到期时刻的票据,只有「当前 epoch + 目标仍 Closed + 已到本档的释放时刻」的票据能释放占用。**定时器只补等到原票据的到期时刻**,已到期则在任务获调度后立即处理。2026-09-16 的真实调度测试抓到:原先在异步体里再等完整 160ms,任务晚 80ms 启动就把通知推迟到 240ms,占用查询却已在 160ms 到期,两条路径不同步。收回途中反向展开会推进 `epoch`,旧票据到点自动作废。
- **占用释放有两条路,缺一不可**(2026-09-07,真机 bug):① 释放定时器的 `Task` **存在控制器上,不 `.detach()`**——新一轮收回覆盖旧句柄(旧 task 随之取消),「一轮收回对应一个在飞的释放」由所有权保证,`epoch` 守卫从唯一防线降级成冗余保险;② `is_occupied` 把**到期时刻**也算进去(`release_due`),已过本档释放时刻的一律算已释放。原先释放只押在 detach 出去的 task 上,那条路没跑完时 `occupied` 永久挂 `true`,而 `edge_gesture::blocked_by_other_edge` 的同屏排他会因此把**三条边全部**锁死,只能重启——真机日志复现路径是底边快速开→关往复。**反向展开时必须一并清掉 `release_due`**,否则上一轮的到期时刻会在本轮展开途中把占用判成已释放,别的边就能挤进来(这条与 ① ② 各有变异验证过的测试)。
- `render` 是唯一渲染交接:未占用时不构造元素树；占用时由模块统一应用实时 `extent`、宽/高方向、动画 id、**该 host 那一档的时长与缓动**。`EdgeSpacer` 给固定 `BAR_SIZE`,`SidebarPanel` 每次从 `ResizeDrag::width()` 给实时宽度,没有第二份面板宽度状态。**它也收 `now`**——「还占着吗」这个判据在渲染与手势两侧必须同源,渲染侧另算一套就会出现「元素还在但手势认为已释放」。
- `RevealController` 用与 GPUI 渲染相同的缓动式(`1-(1-t)^5`)采样当前画面,中途反向从当前尺寸续走；插值只有 `lerp_size` 一处。`anim_id(key, epoch)` 同时隔离实例与转场,避免三条边串台或 oneshot 不重放。
- **真实调度测试在 `reveal/lifecycle_tests.rs`**:8 项 `gpui::test` 经 `RevealHost` 测试 adapter 调用与生产相同的 `set_target` / `target` / `is_occupied` / `retarget_extent` / `render`,覆盖立即展开、159/160ms 边界、晚调度、重复目标、反向展开、`close → open → close`、实例隔离与**端点重定后仍在布局里且要求重绘**。订阅真实通知并观察自动重绘和元素退出布局,不手动调用 `draw` / `refresh`,也不人工兑现票据。时钟经 `dispatcher.scheduler().clock().advance` 独立推进,再用 `TestAppContext::run_until_parked` 调度;**不要换成 `executor.advance_clock`**,后者会先运行排队任务,制造不出晚启动。8 项测试经 50 个调度种子复跑;移除释放通知、丢弃任务句柄、不清理旧到期标记的三项变异均会红。**动画的「中途宽度」在这里量不到**:动画进度由真实渲染帧驱动,测试窗口不产帧,`delta` 恒为 0(量出来每一刻都是起点宽度),所以尺寸数字归 `reveal.rs` 的单元测试守,中途画面归真机验收。
- `reveal.rs` 保留 16 项内部契约测试:早到/重复/过期票据、反向续走采样、150/160ms 字面契约、GPUI 缓动一致性、动画身份、**端点重定的四条**(从当前画面续走、目标态/占用态不动、收起中与已释放拒绝、从未跑过动画也拒绝)、**两档时长与缓动必须不同档**(面板那档更长且前段不抢跑)、**每档的释放余量都压过自己的动画**(150/160 与 400/410),以及**定时器一次都不跑时占用仍须到期**、快速开关往复后占用绑最后一轮、到期兜底不许把展开中判成已释放。初始目标、展开和实例隔离的三项旧手动转移测试已由真实入口覆盖取代。
- **仓库里还有两处独立的动画身份**,它们不走 reveal 的交接:模式切换器滑块(`sidebar_panel/mode_switch.rs`,200ms,`ModeView::animation_id`)与入口行图标动效(`row_icon.rs`,`layer_anim_id`)。改那两处时同一条 epoch 规矩照样成立。

### 会话面板 `sidebar_panel.rs`(最大的一个文件)

底栏 panel-left 点击开合(默认开),右缘 8px 透明拖拽柄可调宽 240–480 并记住用户拖出的值。**开合走「面板」那一档**(400ms `ease_in_out`,与右侧面板同档,见「Reveal 状态模块」)——它此前与让位块共用 150ms `ease_out_quint`,真机读成「没有动画」(2026-09-18 用户反馈「左面板也需要动画」)。**壳三页共用、内容随页变**——`panel_body` 按 `Page` 穷尽 match,当前只有会话页有内容;共用的理由与代价见「页面路由」一节。下面所有规则说的都是会话页那套内容。

- **渲染状态一律走 `PanelView` 快照**:`Render` 里拿不到 `&self` 往下传(元素闭包要 move 进 `Entity`,与 `&self` 借用冲突),字段曾被逐个拆出来沿三层元素工厂透传(`panel_body` 一度 7 个参数、6 个只是转发)。加状态字段时改 `PanelView` 一处即可。
- **拖拽调宽的规则在 `resize_drag.rs`**(纯决策,不碰 `Context`/`Entity`/`Window`,同 `edge_gesture.rs` 的抽法):输入鼠标窗口绝对 x,返回 `ResizeAction`(无动作 / 更新宽度 / 请求收起 / 请求拉开)。`ResizeEdge` 指定被拖的边:左侧面板用 `Right`,右侧面板用 `Left`,反向位移在规则内处理,调用方不自行取负。`ResizeDrag::new` 使用左侧默认区间 240–480px,`with_bounds` 为指定实例配置独立区间,初始化、拖拽及重开始终共用该区间。面板侧只做 GPUI 接线——**聚拢的是规则,不是接线**。三条决定连测试:① `on_drag` 的 offset 是相对拖拽柄原点的坐标,与 `on_drag_move` 的窗口绝对坐标**不同源、不能相减**,所以锚点只能由首个 `drag_move` 用绝对坐标自己记(代价:该事件被消耗,按下到首个 move 之间的偏移会烙进本轮);② clamp 作用在**绝对**宽度上,拖过边界再拖回**不棘轮**(朴素增量写法会在边界粘一下);③ 每次拖拽**开始**仍重新记锚,不能只依赖松手事件。锚点用 `Arming` / `Set` / `Collapsed` / `Stopped` 四态,`Collapsed` 保留原坐标与宽度,`Stopped` 才忽略余下移动,直到下一次 `begin`。
- **拖拽收起可反向拉开**(2026-09-16 用户澄清):右面板向右拖到收起后,只要左键未松开,向左反拖还能拉开;左面板反之。未 clamp 的投影宽度到固定的 `COLLAPSE_W = 100px` 时发出一次 `Collapse`,仍保留原锚点;投影重新大于 100px 时发出一次 `Expand`,恢复按同一轮净位移计算的宽度,可以反复往返。最小宽度与收起阈值之间的缓冲不变。收回动画仍从最后可见宽度开始,不归零或先跳宽;反向拉开既适用于动画期间,也适用于面板完全卸载后。松手才结束这轮拖拽,之后单纯移动不会重新展开。左侧按钮重开保留上次宽度;右侧由 `PanelLayout` 区分关闭原因,拖拽收起后按钮重开为 360px,但同一轮反向拉开按净位移恢复,并撤销这次最小宽度重开策略。`ResizeDrag::reset_for_reopen` 只用于按钮重开,应用调用方选定的宽度并终止旧拖拽。
- **模式切换器**:Work / Code,保留 200ms `ease_out_quint`。滑块从**旧模式的端点**滑向新位,连续切换也沿用这条规则,本次不改为追踪屏上瞬时位置。两项(`mode_item`)与模式位置(`Mode::slider_pos`)都只有一份实现;滑块渲染直接用 `ModeView::animation_id` 与 `slider_position`,不再自己拼动画身份和插值。
- **面板内部适配三层中性底色**:切换器与入口行共用 12px 外侧留白,图标与分组仍对齐到左侧 20px。切换器高 33px、内衬 3px,白滑块只留发丝描边、不叠阴影;入口仍是 27px 行高与 13px 图标,选中项用深字与 MEDIUM 字重强调。分组与空态为 12px/18px,组内间距 8px、组间 24px。标题走 `PANEL_LABEL`,灰底空态走 `PANEL_EMPTY_TEXT`,不再与白色输入卡占位符共色;文字对比度由测试守住 4.5:1。
- **模式状态在私有模块 `sidebar_panel/mode_switch.rs::ModeSwitch` 内统一转移**(2026-09-06):`set_mode` 一次更新模式、选中态回落、滑块起点与 epoch;重复点当前模式返回 false,既不重播也不要求重绘。`select_entry` 只改选中态,不碰滑块;重复选择也返回 false。`on_panel_expand` 只把滑块起点收束到当前模式,不改模式/选中态/epoch,所以重开不闪滑、下次切换仍正常播放。`SidebarPanel` 只持有这份状态并接线,`PanelView` 嵌入 `ModeView` 值快照;字段不能从界面一侧拆开写。原来只测回落函数的四项测试已换成实际转移接口测试,连默认态、连续切换、重复点击、选中与动画互不干扰、重开复位一并覆盖。页状态归属与图标动效不在这次改动范围内。
- **入口行**:`PanelEntry` 同组单选,默认选中 NewTask,**它自己管着全部五样东西**——`idx`(row_motion 下标)、`key`(元素/动画 id)、`visible_in`(哪个模式出现)、`icon`(图标规格)、`label(mode)`(文案)。渲染侧 `entry_rows` 只是「遍历 `PanelEntry::ALL`、按 `visible_in` 过滤、首个可见行留 mt12 其余 3」。**2026-08-26 收口的坑**:以前 `entry_rows` 里另写了一份 `match v.mode` 决定实际排布,与有 6 个测试守着的 `visible_in` 各说一套——**测试守的谓词不是决定屏上内容的那个谓词**。现在只有一处编码。
- **四个入口**:NewTask / Project / Schedule / Extensions(扩展)。Project 与 Schedule 只在 Work 出现;**NewTask 与 Extensions 两种模式都在**(`visible_in` 里写作 `Self::NewTask | Self::Extensions => true`)。NewTask 在 Code 模式改叫「新建会话」——**改 label 而不新增变体**,它是同一个入口。切模式时若选中行在新模式不可见,选中态回落到 NewTask,否则整个面板一处高亮都没有,读不出当前所在页;这条规则由 `ModeSwitch::set_mode` 与其他模式状态一起执行、一起测试。共有行(两种模式都在的那两行)与空选中保持不变,切回 Work 不恢复已经回落掉的旧选中项。
- `PanelEntry::ALL` 是数组字面量,**加变体时编译器不点它**(其余几个 `match` 会点),由 `idx_is_a_bijection_over_all_entries` 兜底;漏登记的另一个后果是那个变体没人构造,`dead_code` 也会响。
- **反馈规格(三档信号各司其职,不重叠)**:图标动效 = 可点提示(**只在 hover 时发生**),底色 = 当前所在页,**选中态不改图标**。三档底色的取值与 Δ 关系见 `theme.rs`。
- **动效熄灯必须交给定时器,不能用 hover 的 false 边沿**:① 鼠标半程撤走会让动层从当前位置瞬跳回原位,让它自然播完才无跳变(三种 `Motion` 都以原位收尾);② 面板收回时整行卸载,false 边沿根本发不出来,状态会永久卡在播放中。**规则本身在 `row_icon.rs::RowMotion::start` / `finish`**(纯转移、连测试):已在播放中不重放、起播必须递增 epoch、熄灯余量、票据防串台。`play_row_motion` 只剩「起个定时器、到点回来问一句」——`cx.spawn` 是接线不是规则。

### 入口行图标动效 `row_icon.rs`

与「会话面板」这个概念零耦合:输入图标**规格** + 动效**状态**,输出一个元素。

- **规格与状态分开**:`RowIcon` 只描述「图标是什么」(编译期常量),`RowMotion` 是每帧在变的状态。两者曾塞在同一个 enum 变体里,后果是四行入口的每个构造点都要把状态元组拆开写进图标定义中间。
- **`RowMotion` 的两个字段是私有的**,只能经 `start(icon)` / `finish(ticket)` 转移。原先是 `pub`,调用方得记住「置 `playing` 的同时必须递增 `epoch`」——只置前者的话 `layer_anim_id` 算出的 id 不变,oneshot 播完即停就永不重放,而类型拦不住那种写法。熄灯余量 `EXTINGUISH_MARGIN_MS` 也搬进本模块:它以前在 `sidebar_panel` 里实现(`hold_ms + 20`)、在这里注释,一个决定两个文件。
- **`RowIcon` 两形态**:`Swap`(folder → folder-open 换枚,全程不带 transform)、`Layered`(静止层 + 动层,**只让斜线那层动**——13px 下直边一动就落半像素发虚,斜线本就靠抗锯齿成形)。扩展行同样拆层:方块和圆静止,只让三角形上浮。
- **位移类动效共用 `half_wave` 半波正弦包络**,「终点回原位」这条不变量因此只需守一次;它单独成函数也是为了能测——`Transformation` 的字段与 `into_matrix` 都是私有的,拿到变换值之后反而验不了。
- **换枚两层的动画 id 把层号折进整数位**(`layer_anim_id`),走 `(&'static str, usize)` 这一路的 `ElementId` 不分配;`format!` 拼名字与 `(ElementId, &str)` 的 `NamedChild` 都要在动画的每一帧上堆分配一次。

### 页面路由 `page.rs`

左柱三枚导航图标切换三页:会话(输入卡那一页)/ 工作台 / 知识库。**后两页当前是纯空白纸 + 空面板**——内容还没设计,刻意不摆占位文案,免得留下之后要拆的脚手架。

- **`Page` 变体自带它在左柱上的全部外观**(`icon` / `label` / 在 `ALL` 里的位置),渲染侧 `sidebar_rail` 只是「遍历 `Page::ALL`」。同 `PanelEntry` 的抽法:加一页不必回渲染侧补一行,也不会出现「测试守的谓词不是决定屏上内容的那个」。图标路径兼作元素 id,所以图标与文案各自唯一由测试守(撞了会串 hover 与托管 tooltip)。
- **`Router` 是纯状态 Entity(不渲染),路由状态只存一份**。三个读者各自 `read`:左柱的常亮判据与点击回调、图层2 白纸的内容(`app.rs`)、会话面板的内容(`sidebar_panel.rs`)。**面板不由根视图下传当前页**——它是独立 `Entity`,`Render` 里拿不到外部参数,根视图另存一份再 set 同步就是漂移的形状(同「没有第二份面板宽度状态」那条)。没有 `cx.observe`,重绘靠 gpui 的按窗口失效(同 `project.rs`)。
- **两处按页分支都用穷尽 `match` 而非 `if page == Chat`**:加页时编译器会各点一次「这一页纸上/面板里放什么」,`if` 的 else 会静默把新页给成空白。**这是两个决定,当前答案相同只是巧合**——一页的纸与它的面板会各自演化,所以刻意不抽成 `has_content()` 之类的共用谓词。
- **面板壳三页共用、内容随页变**:开合态、宽度、用户拖出的值、模式、选中行、动效状态全在同一个 `SidebarPanel` 实例上,切页不重建。理由是「面板开着吗、多宽」是**布局偏好而非页的属性**(同 VS Code 侧栏切 Explorer/Search 不各记一份)。**已知代价,刻意接受**:在还没内容的两页按底栏 panel-left 会开合出一条纯色空面板——那是那两页没内容造成的,不是共用造成的。
- **`ai_input` 构造一次、只在会话页渲染**,所以草稿与已选工作文件夹跨页保持——离开一页不该丢掉正在写的东西。
- **一处待决,现在不动**:Work/Code 模式与选中行(`ModeSwitch`)、图标动效(`row_motion`)语义上是**会话页**的状态,却仍由共用的 `SidebarPanel` 持有。目前无害(另两页不渲染它们,也改不动),等工作台真有了面板内容再决定是搬进页状态还是每页一套。提前拆就是猜。

### 右侧面板

- `right_panel.rs::RightPanel` 是独立的持久 `Entity`,默认收起,跨页保留开合状态、宽度和全屏模式。布局上属于主内容区,与输入卡所在区域并列;**它自己永远是贴右缘的绝对定位覆盖层,主内容那一行的宽度由一块透明让位块替它占**(理由与踩过的坑见「布局与悬浮层级」一节)。两种模式都是主内容内部的纯白分区,不额外投影;普通模式仅保留左侧 1px 浅色分隔线,全屏时去掉。面板内容当前只有控制条以下居中陈列的三条快捷入口(文件 Ctrl+P / 浏览器 Ctrl+T / 终端 Ctrl+`,登记表 `QUICK_ENTRIES`):**静态陈列,不接动作与快捷键**——交互等用户点名再做;行规格与左侧入口行同节奏(27px 行高、13px 图标下压 1px),主文字用 `theme::PANEL_ACTION_TEXT`(gray-900,与 ICON_CURRENT 同值不同角色),图标与快捷键胶囊取 `TEXT_MUTED`,胶囊只用 `BORDER_STRONG` 发丝描边定形。「文件」那行用共用的 `FOLDER`——试过 `file`、`folders` 两枚专属图标后用户最终回到这一枚,所以没有专属资源。入口列**十字居中,宽度上限按模式分两档**(`entry_column_cap(fullscreen)`,两个常量各有注释,有测试守):**普通模式**取 `NORMAL_ENTRY_COLUMN_W` = 面板最大宽的内宽(`layout::MAX_WIDTH` − 两侧 `ENTRY_INSET`),于是上限在普通模式里永不生效——`w_full` 让列随面板拉伸一起变宽;**全屏**取 `FULLSCREEN_ENTRY_COLUMN_W`(480),因为那时面板占满主内容(上千像素),入口列是「一块居中陈列」而非「一栏列表」。合成一个上限必然牺牲一头:按普通档算 => 全屏铺成一大片;按全屏档算 => 拉宽面板时列不肯变宽。`ENTRY_INSET`(24)是两侧最小留白——这一档**刻意不再跟随左侧面板的 20px**,右侧是整块居中的陈列,20px 真机上太贴边(2026-09-18 用户要求)。
- `right_panel/layout.rs::PanelLayout` 集中尺寸与模式规则,只依赖纯逻辑 `ResizeDrag`,可直接单测。首次打开为最小宽度 360px;点击图标关闭再打开保留最后宽度,拖拽收起后的按钮重开才恢复 360px。拖拽收起只登记下次按钮重开策略,当前宽度留给 `reveal` 采样,因此快速拖拽也不会先跳宽度再关闭;未松手继续拉开仍按原锚点计算宽度,不会套用按钮重开的 360px。左侧仍为初始 280px、范围 240–480px,不受右侧宽度策略影响。
- 普通上限为主内容区实际布局宽度的 60%(向下取整),封顶 900px。`app.rs` 通过主内容内部无绘制内容的 `canvas` 测量完整主内容宽度,传给 `RightPanel::set_content_width`;自动扣除左侧会话面板与边栏让位,但不扣除右面板自身,避免限宽反馈循环。布局变化只调整上限,不会触发全屏。全屏或拖拽收起期间使用 `ResizeDrag::set_max_width_preserving_drag` 收窄保存的普通宽度但保留锚点,避免边栏让位或主内容尺寸变化中断拖拽;已结束的拖拽也不会因此重新开始。普通展开模式仍沿用原有限宽规则。窗口过小时优先保证面板不溢出主内容区。
- 左缘保留 8px 透明拖拽柄:向左增宽,到普通上限后**钉死宽度,拖拽不再能进全屏**(2026-09-17 用户决定,原先是拖过缓冲距离填满主内容区):无论拖过多远、同轮往返多少次,面板始终停在普通上限内。越界位移照常保留——回拖立即按本轮锚点的净位移跟手、不棘轮;新一轮拖拽重新记锚,不继承上一轮的过冲位移。全屏只有右上角按钮与 Escape 两个入口;按钮进入全屏会终止进行中的拖拽(`begin_resize` 在全屏下是 no-op,同轮未松手的事件一概无效),松手后的单纯移动也不改宽度。**进与出都有动画**(2026-09-18 用户要求):两个方向都调 `reveal::retarget_extent`,由 reveal 模块从当前画面走**它自己那一档**(400ms `ease_in_out`,缓入缓出,见「Reveal 状态模块」)到新宽度;拖拽调宽**不**走那条路,跟手宽度必须逐像素贴着鼠标。**两条退出入口共用 `exit_fullscreen`**,重定就写在它里面——曾经只有按钮那条路接了重定,Escape 退出是硬跳(被 `fullscreen_never_moves_the_input_card` 里那句「退出要从满屏宽度开始收」抓出来)。**按钮按状态换枚**(`fullscreen_button_icon` / `fullscreen_button_tooltip`,有测试守):普通态 `MAXIMIZE` + 「全屏」,全屏态 `MINIMIZE` + 「退出全屏」——两枚相同就等于按钮点下去毫无反馈(2026-09-18 用户报的正是这个),而元素 id 仍是稳定的 `right-panel-fullscreen`,换枚不会丢掉悬停态与托管 tooltip。
- 两侧各自的 `track_resize` 把类型限定的 `on_drag_move` 和松手监听挂到持续存在的窗口根表面;拖拽柄只负责开始,面板/拖拽柄卸载后仍能收到本轮事件。根视图只提供宿主,看不到拖拽载荷类型与尺寸规则。根表面捕获左键松手和外部松手,移动事件发现左键已松开时也终止本轮,保留最后宽度。按钮开合、右面板全屏按钮/Escape 切换同样终止旧拖拽,**拖拽收起本身不终止**。纯规则与 GPUI 事件测试覆盖两侧收起/拉开的反复往返、动画期间与完全卸载后反向、边栏让位、松手确认关闭、丢失松手事件、按钮关闭隔断旧拖拽、拖拽过冲钉死在上限、按钮全屏后旧拖拽事件无效。监听随收起移除、丢失松手后仍保留锚点两项变异均已确认会红。
- 左右面板使用不同的拖拽载荷类型(`PanelResizeDrag` / `RightPanelResizeDrag`),避免 GPUI 的全局 drag-move 广播同时改动两侧。拖拽热区维持 8px 透明,右侧热区向左补回描边宽度,覆盖分隔线本身,不把整条热区画成色带。
- 底栏文件树右侧的开关只控制 `RightPanel`,与左侧独立。图标随目标态切换 `PANEL_RIGHT` / `PANEL_RIGHT_FILLED`,提示同步切换“展开面板”/“关闭面板”,采用与左侧相同的 1.5 描边和 active/hover 配色。

### 状态组件 vs 纯函数

有状态的是七个 `Entity<T>`(三个 `EdgeSpacer` + `SidebarPanel` + `RightPanel` + `AiInput` + `Router`)+ `cx.notify()`(新加状态组件照此办理);其余区域(`sidebar_rail` / `title_bar` / `status_bar`)是返回 `impl IntoElement` 的纯函数,状态由 `RivusApp` 持有并下传。`sidebar.rs` / `title_bar.rs` / `status_bar.rs` 三个文件现在**只装图层1 各自那一条栏的纯函数**,共用构件在 `chrome.rs`、垫片视图在 `edge_spacer.rs`。

- **输入卡 `ai_input.rs::AiInput` 自己管着编辑状态**(2026-08-26)。此前 `TextareaState` 的创建与三项配置、内容变化重绘的 `observe`、Enter 与 Focus/Blur 的 `subscribe_in` 共约 20 行全在 `RivusApp::new` 里,根视图因此得知道「什么是文本编辑」;三个渲染输入(聚焦态、有无内容、项目路径)还要在 `RivusApp::render` 里算好、穿过 `content.rs` 下传。**这是刻意打破「除 Entity 外一律纯函数」那条约定**,理由记在 `AiInput` 的头注释里。副效果:每敲一个字不再整棵树重绘。
- **`content.rs` 已删**(2026-08-26)。它收 5 个参数、把其中 4 个原样转发给输入卡,自己只有纸底 + 居中那几行——接口整个消失,内容只是搬家:纸底与居中进 `app.rs` 的图层2 布局(排图层2 本来就是那里的活),卡自己的响应式几何(上限 760 + 左右 48 边距)进 `AiInput::render`。原先卡外还套着两层包装 div(外层管 `flex_1`/`max_w`/`mx`,内层只管 `w_full`),两层只因分居两个文件而存在,已并成一层——**并层后真机截图逐像素比对为零差异**。
- 输入卡规格:auto_grow 1→8 行、**点击才聚焦**(不默认聚焦)、聚焦不加深卡片描边(只显示光标)、Enter 提交 = 清空、Shift+Enter 换行,行高钉 23px。
- **聚焦契约的两半现在同在 `ai_input.rs`**:点卡外失焦(`AiInput::render` 的 `on_mouse_down_out`)与卡内按下不失焦(`input_card` 里的 `cx.stop_propagation()`,少了它点进卡会先触发前者、光标闪一下就断)。这两半以前分居 `content.rs` 与 `ai_input.rs`,没有任何东西把它们绑在一起。**已知行为,刻意未动**:「卡外」对图层1 那些栏图标同样成立——点一下底栏搜索钮输入卡也会失焦,按「点纸面才失焦」的语义那些不算纸面;改它是行为变更,不在那次搬家的范围内。
- **「能不能发」与「发送」各只有一个实现**(`is_sendable` / `submit_draft`,均已收成模块私有):发送钮的点亮态、Enter 的动作判据、点钮的动作全走这两个。以前是同一条规则两处写——Enter 分支内联 `.trim().is_empty()`,发送钮吃 `app.rs` 上游算好的 `has_text` 布尔,漂了的后果是钮亮着按下去没反应或者反过来。判据按 Unicode 空白算,全角空格(U+3000)也不算内容(中文输入法下容易误打)。
- `project.rs::Project` 是纯状态 Entity(不渲染),**由 `AiInput` 持有**——当前唯一的读者与写者都是卡底那条项目托盘;后端要读工作文件夹时再往上提,让编译器逼一次明确的搬迁,好过先放在根视图上当没人读的字段。点托盘直接弹系统目录选择框,完整路径回显在托盘上,托盘图标变 × 可清空。选择器进行中会忽略重复点击。**刻意不做「创建项目」弹窗那一套**(名称/多文件夹/主文件夹),一次点击 = 一次文件夹选择。
- Project 没有任何 `cx.observe`,重绘靠 gpui 的**按窗口**失效:窗口渲染时 `read` 过的 entity 会被登记(`App::record_entities_accessed`),`Project::notify` 据此让整个窗口失效。所以「谁去 `read` 那个 label」换了视图也不影响重绘——`AiInput::render` 读它与从前 `RivusApp::render` 读它等价(真机验过:选定文件夹后路径确实回显)。
- **平台差异关在 `folder_picker.rs` 里,`Project` 看不到**(2026-08-26 收口)。缝的接口:单选、只选目录、不阻塞前台执行器,一定回来**恰好一个** `PickOutcome`(`Chosen` / `Cancelled` / `Failed`,**启动失败也走 `Failed`**),标题与按钮文案由该模块钉死。以前 `Project::pick` 里直接摊着两条 `#[cfg]`,后果:两个实现从不在同一次编译里出现(一致纯属巧合);切换点是目标三元组而非值,测试选不了分支;Windows 那条多出「启动就失败」一条只在该平台存在的错误路径,而它**必须记得解锁重入标志**,忘了托盘永久点不动;两条路的对话框标题还不一样。
- **两条路里唯一会腐烂的逻辑刻意不带 `cfg`**——`outcome_from`(通道结果 → 结局)两条 adapter 共用;`first_path` / `prompt_options` 用 `cfg(any(not(windows), test))`,于是在 Windows 上也编译、也被测试。这**没能**做到「非 Windows 那条路整体在 Windows 上编译」(Win32 COM 代码与它互斥),但把会烂的那部分捞出来了。原生 adapter 走独立 STA 的 `IFileOpenDialog`;取消判据是硬编码的 `HRESULT`,由测试拿 windows crate 真正的 `ERROR_CANCELLED` 反算钉住(写错的话「用户取消」会被当成错误、文件夹静默不变)。
- **结局处理集中在 `Project::apply_outcome`**(返回是否需要重绘),四条规则经真实 `pick` 流程一起测试:先解锁重入标志再看结局(放在 match 之前,以后加 early return 也漏不掉)、选定则替换并重绘、取消/出错保持原文件夹且**不重绘**、出错只进 stderr 不上界面。以前这四条全埋在 `pick` 的 async 闭包里,一条也测不了。
- **选择器是 `Project` 的私有函数依赖 `FolderPicker`**(2026-09-16):默认仍指向 `folder_picker::pick_folder`,应用侧 `new` / `pick` / `clear` / `label` 接口不变,没有新增平台分支或公开配置。测试构造实例时只替换 `picker`,通过 oneshot 控制归一后的 `PickOutcome`;生产与测试共用重入保护、异步等待、结局落状态和通知的同一条实现。
- **流程测试在 `project/workflow_tests.rs`**:5 项 `gpui::test` 取代原先 6 项直接操作内部状态的测试,不读写 `folder` / `picking`,不调用 `begin_pick` / `finish_pick` / `apply_outcome`。覆盖选择中实际调用 `clear`、重复选择、初始目录传递、选定与清空的自动重绘、空清空不通知、取消/失败后的重试、实例释放后的迟到结果。取消/失败按有无原目录与立即/延迟返回组成 8 组用例。测试经 50 个调度种子复跑;移除清空保护、允许重复选择、结局不解锁、漏发成功通知的四项变异均会红。测试不打开系统对话框,不替代原生选择器真机验收;`folder_picker.rs` 的结局归一与 Windows 取消码护栏仍保留。

### 主题 / 字体 / 资源

- **`theme.rs`** 是扁平 u32 hex 令牌,用 `rgb(theme::X)` 引用;8 位含 alpha 的(描边、阴影)用 `rgba()`。采用**三层中性灰明度阶梯**:最上方主内容白纸 `FFFFFF` > 中间整张纸 `F6F6F6` > 底层 Chrome `ECECEC`,RGB 明度 255 > 246 > 236,**台阶 9 / 10**。顶层必须纯白,输入卡同样纯白,靠统一的纸面阴影与原有边框区分;不再把输入卡单列为第四档底色。
- **配色一律进 `theme.rs`,代码里不留裸色值**。模块没有 `allow(dead_code)`——令牌没人引用就该删,靠编译器提醒。侧栏行三档反馈底色以中间纸 `PANEL_SIDE_BG` 的**绿通道**为基准记差(悬停 Δ6 / 选中 Δ11 / 按下 Δ17),模式切换器槽底同法记 Δ8;改中间纸颜色时这几档一起重算。悬停与切换槽保持中性灰,选中/按下只留轻微冷调(B-R 为 2–6),不再沿用暖色悬停。`theme.rs` 的测试守住顶层纯白、三层顺序、反馈色差、低色度和面板文字对比度。
- **图标前景四档**:栏上静置 `ICON`(#666666 中性灰)/ 卡上静置 `TEXT_MUTED`(#667085 蓝灰,与会话面板未选中行**共用令牌**)/ 加深终点 `ICON_STRONG`(两档静置色共用一个终点,也是开关 active 那一档)/ 左柱当前页 `ICON_CURRENT`(gray-900,**比加深终点还深**)。取哪一档由 `chrome::IconSurface`(表面)与 `chrome::IconEmphasis`(强调)两处决定。**2026-08-30 起三条关系由测试守**:卡上那档必须比栏上浅(否则 `IconSurface` 两个变体白分)、两档都必须比加深终点浅(否则「悬停加深」变成悬停变浅)、`TEXT_MUTED` 必须留在蓝灰族而 `ICON` 必须是中性灰(R=B,色温分工的前提)。**2026-09-01 加第四条**:`ICON_CURRENT` 必须比 `ICON_STRONG` 深且留在蓝灰族——悬停当前页那枚不能把它拉浅。
- `main.rs` 覆盖 gpui-component 全局主题三槽(一次性拿 `global_mut`):`muted_foreground` = `theme::TEXT_PLACEHOLDER`(占位符,刻意比常规浅——真实输入框惯例,也让光标凸显)、`caret` = `theme::CARET`、`font_family` = `"Noto Sans SC"`(替代 Windows 下 Segoe UI + 雅黑混排的「出厂感」)。
- **字体**:思源黑体可变字体内嵌在 `assets/fonts/NotoSansSC-VF.ttf`(SIL OFL,license 同目录),启动时 `add_fonts` 注册——换机没装该字体也不会回退混排;文件缺失启动即 panic。
- **资源**:`assets.rs` 用 rust-embed 打包 `assets/`,未命中回退 `gpui_component_assets::Assets`。图标一律显式路径(**不用 `IconName` 变体**),统一 Lucide 图标库保证视觉一致。
- **路径不写字面量,一律引 `assets::icons` 的常量**(2026-08-26):`Icon::empty().path(icons::SEARCH)`。以前六个文件里散着 30 处内联字符串,拼错(`icons/serach.svg`)编译照过、测试照绿,屏上一片空白只能靠肉眼发现;现在拼错的是标识符,`error[E0425]`。常量由 `declare_icons!` 宏声明(`NAME = "stem";` → `"icons/stem.svg"`),名字必须是文件名的 SCREAMING_SNAKE(有测试守),看到 `icons::FOLDER_OPEN` 就知道找哪个 svg。非图标的两枚同法:`assets::LOGO`、`assets::FONT_NOTO_SANS_SC`。
- **「打包了但没人画」现在由 `dead_code` 报**,与 `theme.rs` 里「令牌没人引用就该删」是同一条纪律、同一个提醒人。关键实现细节:宏展开出的测试用清单 `icons::ALL` **刻意用 `concat!` 重算字面量、不引用上面的常量**——引用了每个常量就都算「有人用」,`dead_code` 永不响,这条性质当场作废(变异验证过:去掉一处渲染,`cargo check` / `--all-targets` / `cargo test` 三档都报 `constant LIBRARY is never used`)。
- 三份登记表加起来 = `assets/` 应有的全部文件,**双向校验**(正向查登记的都打包进去了、反向查打包进去的都登记了;只有正向时,往 `assets/` 丢个文件而忘了登记是静默的):`icons::ALL`(35 枚已渲染)+ `RESERVED`(2 枚备而未渲:archive、user-round)+ `SHIPPED_ONLY`(OFL.txt,许可要求随包发)+ Logo 与字体两枚常量,共 40 项。**`RESERVED` 那 2 枚刻意不声明成常量**——声明了就是两条常驻 `dead_code` 警告,而本仓库验收线是「`cargo check` 零警告、警告全看」,两条永久警告等于把这条纪律作废、之后真该看的那条也会被一起忽略。要用其中一枚就搬进 `declare_icons!`。
- 常量化仍**不**保证「这个位置放的是对的那一枚」——名字↔文件由测试守,但把 `icons::SEARCH` 写到本该放 `icons::BUG` 的地方编译照过。那一层只有真机截图能验。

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
- 提交信息:conventional 前缀(feat/fix/docs/test/polish)+ **中文**描述。代码注释、文档一律中文。
- 注释写「为什么」不写「是什么」:现有代码里大量注释记录的是被否掉的方案和踩过的坑(为什么不缩小 Icon 盒子、为什么不用 hover 熄灯),改动这些地方前先读注释,别把结论重新踩一遍。
- 截图产物 `.shot*.png` / `_shot*.png` / `.crop*.png`(置顶截图 → 裁切 → 放大的中间产物)都在 gitignore,不要提交。`scripts/` 下两个脚本要分开看:`shot.ps1`(真机截图)是入库工具,`right-panel-qa.ps1`(SendInput 自动化)是一次性验收工具、已忽略。`docs/agents/*` 与 `.github/workflows/ci.yml` 都是入库文件。

## Agent skills

### Issue tracker

issue 与 PRD 存为 GitHub issue(`Ykrsuao/Rivus`),走 `gh` CLI;外部 PR **不**作为
triage 入口。见 `docs/agents/issue-tracker.md`。

### Triage labels

五个状态标签沿用标准名(`needs-triage` / `needs-info` / `ready-for-agent` /
`ready-for-human` / `wontfix`),与仓库原有的分类标签正交。见 `docs/agents/triage-labels.md`。

### Domain docs

单上下文布局(单 binary crate,刻意不做 workspace)。见 `docs/agents/domain.md`。
