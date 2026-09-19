# 状态组件、主题与资源

> `CLAUDE.md` 的「模块地图」指向本文件。**代码注释是这个仓库唯一的决策记录**,文档只是它的目录。
> 文中用「…」引小节名,对照:布局与悬浮层级 → `layers.md`;图层1 公共构件、边缘展开策略 → `chrome-and-gesture.md`;Reveal 状态模块 → `reveal.md`;会话面板、一轮拖拽的接线、右侧面板 → `panels.md`;入口行图标动效、页面路由 → `entry-and-pages.md`;状态组件 vs 纯函数、主题 / 字体 / 资源 → `state-and-assets.md`;视觉准则、常用命令、依赖铁律 仍在 `CLAUDE.md`。

## 状态组件 vs 纯函数

有状态的是七个 `Entity<T>`(三个 `EdgeSpacer` + `SidebarPanel` + `RightPanel` + `AiInput` + `Router`)+ `cx.notify()`(新加状态组件照此办理);其余区域(`sidebar_rail` / `title_bar` / `status_bar`)是返回 `impl IntoElement` 的纯函数,状态由 `RivusApp` 持有并下传。`sidebar.rs` / `title_bar.rs` / `status_bar.rs` 三个文件现在**只装图层1 各自那一条栏的纯函数**,共用构件在 `chrome.rs`、垫片视图在 `edge_spacer.rs`。

- **输入卡 `ai_input.rs::AiInput` 自己管着编辑状态**(2026-08-26)。此前 `TextareaState` 的创建与三项配置、内容变化重绘的 `observe`、Enter 与 Focus/Blur 的 `subscribe_in` 共约 20 行全在 `RivusApp::new` 里,根视图因此得知道「什么是文本编辑」;三个渲染输入(聚焦态、有无内容、项目路径)还要在 `RivusApp::render` 里算好、穿过 `content.rs` 下传。**这是刻意打破「除 Entity 外一律纯函数」那条约定**,理由记在 `AiInput` 的头注释里。副效果:每敲一个字不再整棵树重绘。
- **`content.rs` 已删**(2026-08-26)。它收 5 个参数、把其中 4 个原样转发给输入卡,自己只有纸底 + 居中那几行——接口整个消失,内容只是搬家:纸底与居中进 `app.rs` 的图层2 布局(排图层2 本来就是那里的活),卡自己的响应式几何(上限 `CARD_MAX_W`,2026-09-19 由 760 收到 680 + 左右 48 边距)进 `AiInput::render`。原先卡外还套着两层包装 div(外层管 `flex_1`/`max_w`/`mx`,内层只管 `w_full`),两层只因分居两个文件而存在,已并成一层——**并层后真机截图逐像素比对为零差异**。
- 输入卡规格:auto_grow 1→8 行、**点击才聚焦**(不默认聚焦)、聚焦不加深卡片描边(只显示光标)、Enter 提交 = 清空、Shift+Enter 换行,行高钉 23px。**竖向节奏已提成常量**(2026-09-19,`CARD_TOP_PAD` / `CARD_LINE_H` / `CARD_TEXT_SLACK` / `CARD_ICON_ROW_H` / `CARD_BOTTOM_PAD`,每个都带注释):在那之前这一串只写在 `input_card` 的注释里,既不是常量也没测试——横向上限早有 `CARD_MAX_W` + 测试守着,竖向一直裸着。要改卡高**只动 `CARD_TEXT_SLACK`**(文本行下方那段纯余量):顶留白与图标行贴着视觉重心、动哪个都会让文字在卡里偏上或偏下,托盘高度是共用的 `BAR_SIZE`、改它会连累左柱与底栏的图标网格。`app/tests.rs::the_input_card_height_follows_its_rhythm` 按同一套加法量总高,守的是「渲染与加法用的是同一组数」(变异验证要断接线而不是常量值,理由记在那条测试的注释里)。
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

