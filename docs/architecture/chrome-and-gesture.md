# 图层1 公共构件与边缘手势

> `CLAUDE.md` 的「模块地图」指向本文件。**代码注释是这个仓库唯一的决策记录**,文档只是它的目录。
> 文中用「…」引小节名,对照:布局与悬浮层级 → `layers.md`;图层1 公共构件、边缘展开策略 → `chrome-and-gesture.md`;Reveal 状态模块 → `reveal.md`;会话面板、一轮拖拽的接线 → `panels.md`;图标动效、入口与页面路由 → `entry-and-pages.md`;状态组件 vs 纯函数、主题 / 字体 / 资源 → `state-and-assets.md`;视觉准则、常用命令、依赖铁律 仍在 `CLAUDE.md`。

## 图层1 公共构件 `chrome.rs`

横跨三条栏与输入卡的规格与构件收在这里,不要在各文件里再抄一份:

- **`BAR_SIZE = 31.`**:栏体尺寸。图层1 三条栏、图层2 三块垫片、普通边缘手势触发区宽度**全部同源于此**,不是「某几处高度恰好都是 31」。会话列表的底缘用 `NARROW_TRIGGER = 6.` 窄区，给末行保留点击空间。奇数是刻意的(31 里居中的 13 图标盒偏移 9 才落整像素)。
- **`ICON_SIZE = 13.`**:从 `icon_asset.rs` 重导出的图标**盒**默认边长。与正文字号 `TEXT_SIZE` 各调各的,别拿它去设 `text_size`。每枚实际画多大以 `assets::icons::box_px` 为准(登记表上按枚覆盖:窗控钮 11、发送箭头 18、顶栏登录入口的下拉箭头 12),渲染侧 `.size()` 与装载时的吸附都从那张表取。图标 svg 一律 Lucide 原版(24 网格、描边 2、坐标不动),像素对齐由 `assets.rs` 调用共享的 `icon_asset::load` 完成(`icon_hint.rs`:只把横平竖直线段的端点与矩形边吸到像素中心,斜线与曲线保形,圆按半径变化阈值吸附,描边改成 `icon_asset` 的 **`ICON_STROKE_PX = 1.`** 像素、绝对宽度不随盒子缩放),根因、走过的弯路与验收工具见 CLAUDE.md 视觉准则。
- **`TEXT_SIZE = 12.` / `TEXT_LINE_H = 17.`**:与 13px 图标并排的界面文字字号,以及同行居中的行高(悬停提示另有 `TOOLTIP_TEXT_SIZE` 一档,数值相同但不跟它变);输入卡正文与模式切换器各有自己的一档。取值理由写在两处常量注释里;行高取奇数是为了在奇数高的行里居中落整像素,由本模块与入口行的测试守。**`CONTENT_FLOAT_PRIORITY`**:主内容里 deferred 浮层(输入卡的卡面与托盘)的绘制档,层级关系见 `layers.md`。
- **派生值一律从源头算,不抄字面量**:`ICON_INSET = (BAR_SIZE - ICON_SIZE)/2 = 9`(图标在栏里居中的内缩,以前在 `app.rs` / `status_bar.rs` / `title_bar.rs` 各抄一份 `px(9.)`);`ICON_GAP = ICON_GAP_HALF*2 + DIVIDER_W = 17`(相邻图标目视距,以前左柱写 `gap(px(17.))`、底栏写 `gap8+槽1+gap8`,同一个数两种编码只靠注释相连)。「居中落整像素」与「两条栏节奏同源」由 `chrome.rs` 末尾的测试守。`ICON_GAP` 的 17 与视觉准则里「11px 字钉 17px 行高」那个 17 数值相同但各调各的,别一起替。
- **`WINDOW_CONTROL_WIDTH = 34.` / `DEFAULT_PANEL_WIDTH = resize_drag::MIN_W (202px)`**:前者是顶栏窗控钮的列宽;后者让左侧会话面板启动时直接按拖拽最小宽度展开。
- **窗控图标前景**:顶栏通过 `IconSurface::WindowControl` 的具名入口取色,常态使用 `window_ctrl_ink`(#303030),最小化与最大化悬停使用 `window_ctrl_ink_hover`(#101010)。关闭钮悬停使用红底白叉。`Bar`、`WindowControl` 与 `Card` 的悬停色在浅色下加深、深色下提亮,由 `chrome.rs::the_hover_ink_strengthens_in_both_themes` 守住;工作区搜索的 `PanelLabel` 表面为常态与悬停等色的例外。
- **`chrome_icon(path, tooltip, placement)` / `panel_label_icon(path, tooltip, placement)`**:路径稳定、不可切换的可点图标(左柱导航走 `chrome_nav`),前者使用栏图标常态与悬停加深色,后者使用常态与悬停等色的 `PanelLabel` 表面;两者共用手型与黑底白字浮层提示,用图标路径当元素 id——**前提是路径稳定**。两者返回仅开放 `.with_motion(RowIcon)` 的 `ChromeIcon`,由它记录着色表面:工作区标题行右侧的搜索通过元素局部 `RowMotion` 播放 `RowIcon::HandleFlip`,整根手柄保持静止,镜圈沿手柄轴线在 400ms 内立体翻转半圈 180°,从正面经过侧面到背面,只收窄一次;圆环关于手柄轴对称,背面终态外观与静态相同。悬停进入启动、离开仍自然播完,持续悬停不循环。固定命中盒与 tooltip 身份,不会被镜圈翻转反复触发;系统减少动态效果时不启动。状态由 `RenderOnce` 内的 `window.use_keyed_state` 管理,面板不另存搜索播放状态。搜索通过 `panel_label_icon` 保留 13px 图标盒,常态与悬停均使用 `panel_label`(#707070),与“工作区”文字同色,提示为“搜索”;与左侧折叠点击区并列独立命中,点击搜索不折叠工作区,在工作区展开、收起或未添加文件夹时均持续显示。搜索与排序的外壳与左栏复用 `NAV_ITEM_SIZE` 的 21×21px 命中盒和 5px 圆角悬停底框,标题行同步为 21px 高、文字行高保留 18px,图标规格见 `panels.md` 的工作区分组折叠。底栏仅保留面板开关。曾经返回 `Stateful<Div>` 好让底栏开关在其上再挂 `on_click` 与 active 基色,代价是 12 个调用点全都能 `.bg()`/`.border_1()` 绕过 chrome 反馈范围的限制而毫无编译期阻力,真用到那份自由的只有 1 处。
- **`card_icon(path, tooltip, placement)`**:输入卡附件图标与 `chrome_icon` 共用提示,图标周围增加 `NAV_ITEM_INSET` 的内衬与 5px 圆角悬停底框,内衬也参与命中。横向外边距等量抵消内衬,保留图标在工具行中的位置;附件的 18px 图标盒对应 26px 底框,与 26×26px、5px 圆角的正方形发送按钮同高，发送按钮内的 18px 箭头居中。底色使用按卡面补偿的 `card_bg_hover`,前景常态使用 `card_ink`(#303030),悬停使用 `card_ink_hover`(#101010)。附件和项目托盘的控件文字与图标经 `IconSurface::Card` 取这组前景令牌。Work 与 Code 的 12px 静态「默认模型」文字与输入空态共用 `text_placeholder`（浅色 #B4BCC8、深色 #989898），不显示下拉箭头、手形光标或悬停变色。托盘底框的取色与文字组几何见 `state-and-assets.md` 的「托盘目录图标」。左面板图标独立使用 `panel_icon`(#303030) 与 `panel_icon_hover`(#101010)。
- **`IconSurface`(`Bar`/`WindowControl`/`Card`/`PanelLabel`)**:统一决定表面的常态与悬停前景色,`idle(colors)` 与 `hovered(colors)` 各有一个取值入口。`Bar` 使用 `icon` 与 `icon_strong`,`WindowControl` 使用 `window_ctrl_ink` 与 `window_ctrl_ink_hover`,`Card` 使用 `card_ink` 与 `card_ink_hover`,`PanelLabel` 的常态与悬停都使用 `panel_label`(#707070),供工作区标题搜索与文字保持同色。一般表面悬停加强前景对比度,`PanelLabel` 保持颜色并保留悬停动效。使用枚举明确表面,由 `icon_shell` 与窗控按钮各自取色;附件与项目托盘共用卡面前景令牌，静态模型文字与输入空态共用 `text_placeholder`。
- **`chrome_nav(path, tooltip, placement, current, on_click)`**:左柱四枚页面入口点击换页,末尾更多入口点击只选择入口并保留页面内容；选中项取 `theme::colors(cx).icon_current` 并显示圆角底块。底块为 21×21px、5px 圆角,使用 `theme::colors(cx).nav_current_bg` 的实心底色,与面板入口的 `row_bg_selected` 按各自背景配色,深浅关系见 `state-and-assets.md` 的主题约定,无描边和阴影;未选中项静置透明,悬停使用 `bar_bg_hover`,选中项悬停继续保留 `nav_current_bg` 与强调前景,切换不移动图标。更多的小圆点在悬停和选中时独立使用 `more_icon_emphasis`,浅色为纯黑、深色为纯白,尺寸与间距保持原样。所有入口的悬停、提示与点击都覆盖完整21px格子,包含图标周围的留白。导航列占满 31px 左栏,图标与21px底块共用水平中心,不做单独位移;底块左右各留5px。`sidebar_rail` 从间距和顶部留白中扣掉底块内衬距,保持原有顶部位置及30px步距。`Router` 统一持有当前页面与更多选中态,任意时刻只有一个入口显示选中底框。与 `chrome_toggle` 分开:前者表示选中的导航入口,后者表示面板开关。
- **`IconEmphasis`(`Idle`/`Active`/`Current`/`More`)**:统一决定图标的强调档。`Idle` 按表面读取常态与悬停色;栏开关的 `Active` 保留 `icon_strong`,左柱当前页的 `Current` 保留 `icon_current`;更多入口的 `More` 常态沿用表面灰色,悬停或选中时使用 `more_icon_emphasis`。当前页悬停保持自身颜色,`icon_current` 深于栏图标的悬停终点 `icon_strong`;方向由 `chrome.rs` 的测试守住,令牌明度关系由 `theme.rs` 守住。
- **`chrome_toggle(id, path, tooltip, placement, active, on_click, colors)`**:可切换的那一档(底栏的面板开关)。命中盒与左柱同为 21×21px、5px 圆角,静置透明,悬停使用 `bar_bg_hover`;底栏横向内边距取 `ICON_INSET - NAV_ITEM_INSET`,抵消命中盒新增的内衬,保持 13px 图标的原有中心。**`id` 与 `path` 分开传**——开关的渲染路径随状态翻转(`panel-left` ↔ `panel-left-filled`),拿路径当 id 会让按 id 存的交互态(悬停跟踪、托管 tooltip)每次开合被整个丢弃重来。各入口的前景色由私有的 `icon_shell` 一处给出;原先开关住在 `status_bar.rs`,靠「后设 `text_color` 覆盖先设」这条 GPUI 层叠假设成立,还把 `theme::colors(cx).icon` 又抄了一遍。
- **`refined_tooltip` / 私有 `card_shadow()`**:应用创建的悬停提示统一通过 `refined_tooltip`,背景使用 `tooltip_bg`(#000000),文字使用 `tooltip_text`(#FFFFFF);提示文字使用独立常量 `TOOLTIP_TEXT_SIZE`(12px),上下内边距各为 2px;保留 6px 圆角、两层宽幅软阴影和 200ms 悬停延迟,不加描边(组件库默认的主题边框显式清掉:黑底上深色发丝边看不见、只白占 1px),左右内边距与外侧间距沿用原有规则。输入卡的描边与独立两层柔影由 `ai_input.rs` 绘制:卡面使用更清楚的 1px `input_card_border`(#101828 @ 14%) 和两层 `input_card_shadow`(两层共用 #101828 @ 8%,贴边层向下 1px/模糊 3px、远影层向下 4px/模糊 12px,扩展均为 0),托盘仍用 1px `card_border`(#101828 @ 7%)、自身不投影。共边按卡面区域与托盘底部区域裁切分开绘制,每处只画一次;卡面底部圆弧与分界仅画在外框内侧。透明布局边继续占位,宽度上限由 `ai_input::CARD_MAX_W` 统一控制;底部目录空间独立使用 `TRAY_BOTTOM_H`(39px),单行总高 159px(卡面 120px + 底部空间 39px),与栏体的 `BAR_SIZE`(31px) 分开。

普通悬停底框覆盖左柱、底栏面板开关、面板入口与文件夹行、搜索与排序、最小化与最大化按钮,移开后恢复透明。浅色按表面底色补偿：`bar_bg_hover` 与 `window_ctrl_hover_bg` 使用 #DEDEDE，`row_bg_hover` 使用 #E8E8E8，分别比栏底 #ECECEC 与面板底 #F6F6F6 低 14 级灰阶；深色三者共用 #232323。配色规则统一见 `state-and-assets.md` 的主题约定。选中项悬停时保留常驻底框与强调前景;关闭按钮仍为红底白叉。

顶栏右侧依次排列 `Sign In` 登录入口与最小化/最大化/关闭按钮。主题从设置窗口的外观页选择。登录入口采用常规 12px 文字与 12px `CHEVRON_DOWN`,通过 flex 居中、文字与箭头间距取 `NAV_ITEM_INSET * 2.5`(10px)，由 6px 行间隙与 4px 箭头内衬组成。箭头通过上下相抵的边距下移 2px，与文字的小写字带中线对齐。登录文字只陈列入口，箭头独立触发组件库的 `DropdownMenu`，菜单在箭头下方右对齐，只有中文“设置”一项，右侧通过组件库从实际按键绑定派生 `Ctrl+,` 提示，快捷键与菜单文字统一为 12px，与左面板列表一致，并共用状态配色。菜单点击与快捷键共用 `settings::init` 注册的打开设置动作，收起菜单后通过 `settings::open` 打开独立设置窗口；窗口已开时激活原窗口。菜单项悬停与键盘高亮使用左面板的 `row_bg_hover` 和 `panel_text`，由主题的 `accent` 与 `accent_foreground` 同步到组件库。再次点击箭头、点外部与 Esc 同样关闭；菜单定位、焦点、键盘导航和开合生命周期由组件库持有，不另存一份状态。文字悬停加强前景色；箭头四周用 `NAV_ITEM_INSET` 留出内衬，悬停显示 5px 圆角的 `window_ctrl_hover_bg` 底框，移开恢复透明。入口行右侧留白扣除箭头内衬，保持与窗控的视觉间距；悬停与点击均与系统拖拽区和窗控命中区分开。菜单的实际开闭、快捷键和顶栏保持由 `app/tests/title_menu.rs` 验证。具体深浅配色及切换验收见 `state-and-assets.md` 的「主题 / 字体 / 资源」;本节给出的具体灰度值为浅色主题。

### 边缘展开策略(`edge_gesture.rs`)

三条垫片由根视图统一的全窗 mouse-move 驱动，普通规则用 `TRIGGER 31` / `RELEASE 40` / `EXPAND_TRAVEL 8` / `TELEPORT 300`；会话列表与 Code 输入列底缘在展开时用 `NARROW_TRIGGER 6`，收回仍用 40px。

规则本身是**纯决策**,关在 `edge_gesture.rs::EdgeGesture::on_move` 里,不碰 `Context`/`Entity`/`Window`:输入鼠标位置、视口高、`EdgeLifecycle { target_open, occupied }` 与 `PointerRegion`，输出该展开/收回哪几条边。两个同型生命周期 `EdgeSet` 收进具名结构,构造点没有传反语义的机会。`app.rs::handle_mouse_move` 读取生命周期与左面板、当前页输入区报告的 `pointer_region` 后调用一次纯决策；**实际交互范围由各组件按本帧可见布局维护**。根视图把三条边的决策直接落到对应垫片上。**改这里的规则务必先看本模块的测试**——规则均有对应用例,且经过变异验证(故意破坏规则时测试确实会红)。

三条边的判据全部由「鼠标到该边的距离」导出(`Edge::distance`),不按边各写一套坐标比较;方向差异收在 `Edge::toward`(朝该边为正)。普通触发区宽度取 `chrome::BAR_SIZE`。

弹出菜单占用交互期间，根视图从组件库 `GlobalState` 的有效弹层注册派生 `PointerRegion::Popup`，让三条栏保持当前状态。手势继续记录鼠标位置并清空累计，避免移入设置菜单就收起顶栏，也不把菜单内的移动带到关闭后的下一次手势。注册随弹层关闭或释放自动失效，正常边缘规则随之恢复。

- **展开**:在某边 31px 触发区内,**朝该边累计净移动超过 8px** 才展开(150ms ease-out)。纵向路过左缘柱、沿栏走到端头拐弯,净分量都够不到阈值,不会误唤。
- **会话列表底缘**(2026-10-11):`PointerRegion::SessionList` 覆盖有效的整个滚动视口，包括空白与滚动条。底栏未开时，只有鼠标进入客户区最底部 6px 且本次向下移动才成为展开候选；1px 慢移也成立，不在窄区内累计普通的 8px 阈值。6px 仅负责展开；底栏已开时，鼠标向上离开底缘超过 40px 就收回，在列表内同样生效。底栏开合按正常布局改变列表视口高度，展开时允许末行被裁切，关闭后恢复视口，不人为留白或追到末行，具体布局见 `panels.md`。其它两边、瞬移过滤和占用排他照常处理。
- **Code 输入列底缘**:`PointerRegion::CodeInput` 使用同一条 6px 窄入口。输入卡下方的模型栏靠近底边,若沿用 31px 普通入口,移到模型栏就会打开底栏并顶走当前控件。`AiInput::pointer_region` 读取本帧输入列的可见范围,包含模型栏与到底边的留白;范围随窗口缩放、面板与底栏开合更新。切回 Work 或离开 Agent 页时不使用旧范围。卡片两侧仍走普通入口;输入列内继续向下进入最底部 6px 仍可主动打开底栏,没有屏蔽全窗鼠标事件。验证见 `app/tests/edge_bars.rs::code_model_controls_do_not_open_the_bottom_bar` 与 `app/tests/edge_bars.rs::code_input_bottom_rules_follow_layout_and_end_when_hidden`。
- **同事件仲裁**(2026-09-05):同一 mouse-move 最多展开一边；角落里两边同时满足触发条件时，普通边比较各自**累计净位移**，窄触发区用本次朝该边的位移(列表底缘向下)，较大者胜出，相等时明确左边优先、不借遍历顺序决定。先收齐候选再给出唯一展开决定，并清空本轮累计，不把另一条边排队等着弹出。
- **反向即清零,且不留负债**:累计 clamp 到 0。不 clamp 的话反向走得越远越难唤出栏,手感是「刚从栏上挪开一点就唤不动了」。
- **收回**:越过距边 40px 的收回线才收,轻微移出不抖。
- **同屏最多一条栏**:其它边只要仍 Occupied,就全局屏蔽本边累计,包括**本事件才开始收回**的情况与恰好踩在收回线上的情况；不能用「已离开领地」代替「占用已释放」。占用持续到本档收回完成(让位块 160ms、面板 410ms),而**同一条边不屏蔽自己**,可以立即反向展开。
- **等待期间的推动不排队**(2026-09-05 用户确认):旧栏收完后,鼠标停住不动不会自动显示新栏；需要新的朝边推动重新越过阈值。如果已经推到边缘并停住,就先移开一点再推回来。这保留主动推动的触发方式,不引入延迟自动展开。
- **瞬移过滤**:单事件位移 >300px 判为虚构增量(鼠标离窗再入、弹窗遮罩冻结后的首个事件),一次就能凑满 8px 阈值造成「路过就弹栏」;瞬移事件跳过累计,但仍按位置做收回检查。

