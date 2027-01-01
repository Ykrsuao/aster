# 图层1 公共构件与边缘手势

> `CLAUDE.md` 的「模块地图」指向本文件。**代码注释是这个仓库唯一的决策记录**,文档只是它的目录。
> 文中用「…」引小节名,对照:布局与悬浮层级 → `layers.md`;图层1 公共构件、边缘展开策略 → `chrome-and-gesture.md`;Reveal 状态模块 → `reveal.md`;会话面板、一轮拖拽的接线 → `panels.md`;图标动效、入口与页面路由 → `entry-and-pages.md`;状态组件 vs 纯函数、主题 / 字体 / 资源 → `state-and-assets.md`;视觉准则、常用命令、依赖铁律 仍在 `CLAUDE.md`。

## 图层1 公共构件 `chrome.rs`

横跨三条栏与输入卡的规格与构件收在这里,不要在各文件里再抄一份:

- **`BAR_SIZE = 31.` / `WINDOW_HEADER_H = 39.`**:左栏宽与设置标题栏高同源于 `BAR_SIZE`（31px，奇数），使 13px 图标盒偏移 9px 落整像素；主窗口中间纸顶带高同源于 `WINDOW_HEADER_H = BAR_SIZE + CONTENT_PAPER_GAP`（39px，奇数），让左栏 21px 标志、顶带 11px 窗控与 21px 按钮盒在顶带高度内均按整像素垂直居中。
- **`ICON_SIZE = 13.`**:从 `icon_asset.rs` 重导出的图标**盒**默认边长。与正文字号 `TEXT_SIZE` 各调各的,别拿它去设 `text_size`。每枚实际画多大以 `assets::icons::box_px` 为准(登记表上按枚覆盖:窗控钮 11、发送箭头 18、下拉箭头 12),渲染侧 `.size()` 与装载时的吸附都从那张表取。图标 svg 一律 Lucide 原版(24 网格、描边 2、坐标不动),像素对齐由 `assets.rs` 调用共享的 `icon_asset::load` 完成(`icon_hint.rs`:只把横平竖直线段的端点与矩形边吸到像素中心,斜线与曲线保形,圆按半径变化阈值吸附,描边改成 `icon_asset` 的 **`ICON_STROKE_PX = 1.`** 像素、绝对宽度不随盒子缩放),根因、走过的弯路与验收工具见 CLAUDE.md 视觉准则。
- **`TEXT_SIZE = 12.` / `TEXT_LINE_H = 17.`**:与 13px 图标并排的界面文字字号,以及同行居中的行高(悬停提示另有 `TOOLTIP_TEXT_SIZE` 一档,数值相同但不跟它变);输入卡正文与模式切换器各有自己的一档。取值理由写在两处常量注释里;行高取奇数是为了在奇数高的行里居中落整像素,由本模块与入口行的测试守。**`CONTENT_FLOAT_PRIORITY`**:主内容里 deferred 浮层(输入卡的卡面与托盘)的绘制档,层级关系见 `layers.md`。
- **派生值一律从源头算,不抄字面量**:`ICON_INSET = (BAR_SIZE - ICON_SIZE)/2 = 9`(图标在栏里居中的内缩);`ICON_GAP = ICON_GAP_HALF*2 + DIVIDER_W = 17`(左柱相邻图标目视距)。「居中落整像素」与「图标节奏」由 `chrome.rs` 末尾的测试守。`ICON_GAP` 的 17 与视觉准则里「11px 字钉 17px 行高」那个 17 数值相同但各调各的,别一起替。
- **`WINDOW_CONTROL_WIDTH` / `DEFAULT_PANEL_WIDTH`**:前者是顶栏窗控钮的列宽;后者是左侧会话面板启动时的展开宽度,独立于拖拽下限。
- **窗控图标前景**:顶栏通过 `IconSurface::WindowControl` 的具名入口取色,常态使用 `window_ctrl_ink`(#303030),最小化与最大化悬停使用 `window_ctrl_ink_hover`(#101010)。关闭钮悬停使用红底白叉。`Bar`、`WindowControl` 与 `Card` 的悬停色在浅色下加深、深色下提亮,由 `chrome.rs::the_hover_ink_strengthens_in_both_themes` 守住;工作区搜索的 `PanelLabel` 表面为常态与悬停等色的例外。
- **`chrome_icon(path, tooltip, placement)` / `panel_label_icon(path, tooltip, placement)`**:路径稳定、不可切换的可点图标(左柱导航走 `chrome_nav`),前者使用栏图标常态与悬停加深色,后者使用常态与悬停等色的 `PanelLabel` 表面;两者共用手型与黑底白字浮层提示,用图标路径当元素 id——**前提是路径稳定**。两者返回仅开放 `.with_motion(RowIcon)` 的 `ChromeIcon`,由它记录着色表面:工作区标题行右侧的搜索通过元素局部 `RowMotion` 播放 `RowIcon::HandleFlip`,整根手柄保持静止,镜圈沿手柄轴线在 400ms 内立体翻转半圈 180°,从正面经过侧面到背面,只收窄一次;圆环关于手柄轴对称,背面终态外观与静态相同。悬停进入启动、离开仍自然播完,持续悬停不循环。固定命中盒与 tooltip 身份,不会被镜圈翻转反复触发;系统减少动态效果时不启动。状态由 `RenderOnce` 内的 `window.use_keyed_state` 管理,面板不另存搜索播放状态。搜索通过 `panel_label_icon` 保留 13px 图标盒,常态与悬停均使用 `panel_label`(#707070),与“工作区”文字同色,提示为“搜索”;与左侧折叠点击区并列独立命中,点击搜索不折叠工作区,在工作区展开、收起或未添加文件夹时均持续显示。搜索与排序的外壳与左栏复用 `NAV_ITEM_SIZE` 的 21×21px 命中盒和 5px 圆角悬停底框,标题行同步为 21px 高、文字行高保留 18px,图标规格见 `panels.md` 的工作区分组折叠。底栏仅保留面板开关。曾经返回 `Stateful<Div>` 好让底栏开关在其上再挂 `on_click` 与 active 基色,代价是 12 个调用点全都能 `.bg()`/`.border_1()` 绕过 chrome 反馈范围的限制而毫无编译期阻力,真用到那份自由的只有 1 处。
- **`attachment_icon(colors)`**:输入卡附件图标与 `chrome_icon` 共用提示,图标周围增加 `NAV_ITEM_INSET` 的内衬与圆形悬停底框,内衬也参与命中。横向外边距等量抵消内衬,保留图标在工具行中的位置;附件与新建对话共用 12px 加号和 1.5px 描边，在 18px 布局槽内居中，对应 26px 底框,与 直径 26px 的圆形发送按钮同高，发送按钮内的 16px 箭头居中。底色使用按卡面补偿的 `card_bg_hover`,前景常态使用 `card_ink`(#303030),悬停使用 `card_ink_hover`(#101010)。附件和项目托盘的控件文字与图标经 `IconSurface::Card` 取这组前景令牌。Work 与 Code 的 12px 静态「默认模型」文字与输入空态共用 `text_placeholder`（浅色 #B4BCC8、深色 #989898），不显示下拉箭头、手形光标或悬停变色。托盘底框的取色与文字组几何见 `state-and-assets.md` 的「托盘目录图标」。左面板图标独立使用 `panel_icon`(#303030) 与 `panel_icon_hover`(#101010)。
- **`IconSurface`(`Bar`/`WindowControl`/`Card`/`PanelLabel`)**:统一决定表面的常态与悬停前景色,`idle(colors)` 与 `hovered(colors)` 各有一个取值入口。`Bar` 使用 `icon` 与 `icon_strong`,`WindowControl` 使用 `window_ctrl_ink` 与 `window_ctrl_ink_hover`,`Card` 使用 `card_ink` 与 `card_ink_hover`,`PanelLabel` 的常态与悬停都使用 `panel_label`(#707070),供工作区标题搜索与文字保持同色。一般表面悬停加强前景对比度,`PanelLabel` 保持颜色并保留悬停动效。使用枚举明确表面,由 `icon_shell` 与窗控按钮各自取色;附件与项目托盘共用卡面前景令牌，静态模型文字与输入空态共用 `text_placeholder`。
- **`chrome_nav(path, tooltip, placement, current, on_click)`**:左柱四枚页面入口点击换页,末尾更多入口点击只选择入口并保留页面内容；选中项取 `theme::colors(cx).icon_current` 并显示圆角底块。底块为 21×21px、5px 圆角,使用 `theme::colors(cx).nav_current_bg` 的实心底色,与面板入口的 `row_bg_selected` 按各自背景配色,深浅关系见 `state-and-assets.md` 的主题约定,无描边和阴影;未选中项静置透明,悬停使用 `bar_bg_hover`,选中项悬停继续保留 `nav_current_bg` 与强调前景,切换不移动图标。更多的小圆点在悬停和选中时独立使用 `more_icon_emphasis`,浅色为纯黑、深色为纯白,尺寸与间距保持原样。所有入口的悬停、提示与点击都覆盖完整21px格子,包含图标周围的留白。导航列占满 31px 左栏,图标与21px底块共用水平中心,不做单独位移;底块左右各留5px。`Router` 统一持有当前页面与更多选中态,任意时刻只有一个入口显示选中底框。与 `chrome_toggle` 分开:前者表示选中的导航入口,后者表示面板开关。
- **`IconEmphasis`(`Idle`/`Active`/`Current`/`More`)**:统一决定图标的强调档。`Idle` 按表面读取常态与悬停色;栏开关的 `Active` 保留 `icon_strong`,左柱当前页的 `Current` 保留 `icon_current`;更多入口的 `More` 常态沿用表面灰色,悬停或选中时使用 `more_icon_emphasis`。当前页悬停保持自身颜色,`icon_current` 深于栏图标的悬停终点 `icon_strong`;方向由 `chrome.rs` 的测试守住,令牌明度关系由 `theme.rs` 守住。
- **`chrome_toggle(id, path, tooltip, placement, active, on_click, colors)`**:可切换的那一档(中间纸顶带标志右侧的面板开关)。命中盒与左柱导航同为 21×21px、5px 圆角,静置透明,经 `IconSurface::MiddlePaper` 使用 `row_bg_hover` 匹配中间纸底色;放在 39px 顶带内垂直居中,与标志共线,提示向下弹出。**`id` 与 `path` 分开传**——开关的渲染路径随状态翻转(`panel-left` ↔ `panel-left-filled`),拿路径当 id 会让按 id 存的交互态(悬停跟踪、托管 tooltip)每次开合被整个丢弃重来。各入口的前景色由私有的 `icon_shell` 一处给出。
- **`refined_tooltip` / 私有 `card_shadow()`**:应用创建的悬停提示统一通过 `refined_tooltip`,背景使用 `tooltip_bg`(#000000),文字使用 `tooltip_text`(#FFFFFF);提示文字使用独立常量 `TOOLTIP_TEXT_SIZE`(12px),上下内边距各为 2px;保留 6px 圆角、两层宽幅软阴影和 200ms 悬停延迟,不加描边(组件库默认的主题边框显式清掉:黑底上深色发丝边看不见、只白占 1px),左右内边距与外侧间距沿用原有规则。输入卡的描边与独立两层柔影由 `ai_input.rs` 绘制:卡面使用更清楚的 1px `input_card_border`(#101828 @ 14%) 和两层 `input_card_shadow`(两层共用 #101828 @ 8%,贴边层向下 1px/模糊 3px、远影层向下 4px/模糊 12px,扩展均为 0),托盘仍用 1px `card_border`(#101828 @ 7%)、自身不投影。共边按卡面区域与托盘底部区域裁切分开绘制,每处只画一次;卡面底部圆弧与分界仅画在外框内侧。透明布局边继续占位,宽度上限由 `ai_input::CARD_MAX_W` 统一控制;底部目录空间独立使用 `TRAY_BOTTOM_H`(39px),单行总高 159px(卡面 120px + 底部空间 39px),与栏体的 `BAR_SIZE`(31px) 分开。

普通悬停底框覆盖左柱面板开关与导航、面板入口与文件夹行、搜索与排序、最小化与最大化按钮,移开后恢复透明。浅色按表面底色补偿：左栏与设置标题栏窗控使用 `bar_bg_hover`（#E4E4E4，比栏底 #F2F2F2 低 14 级灰阶），面板行、搜索排序与主窗口中间纸顶带窗控使用 `row_bg_hover`（#ECECEC，比中间纸 #FAFAFA 低 14 级灰阶）；深色共用 #232323。配色规则统一见 `state-and-assets.md` 的主题约定。选中项悬停时保留常驻底框与强调前景;关闭按钮仍为红底白叉。

主窗口顶带(`title_bar.rs::title_bar`)融在中间纸最上方，高 39px。左侧 21×21px 菜单图标（`assets/icons/menu.svg`，11×9px 三横线，与右侧 11×11px 面板开关同宽、上下各内缩 1px 补偿开放线条的视觉高度，通过 `header_icon` 沿用同档强调前景渲染）水平中轴与下方会话面板入口图标列（+ / 项目）对齐（外框左缘 `16px`），紧邻右侧放置 21×21px 面板开关（外框间距 4px、目视间距 12px，不设拖拽区以免拦截交互），其余空白段可拖拽窗口，右侧依次排列最小化、最大化和关闭按钮，全部在顶带内垂直居中；左栏唤出时菜单与开关随中间纸右移。位置、窗控排列与左栏共线由 `app/tests/title_bar.rs` 验证。设置快捷键和主题配色见 `state-and-assets.md`。

左栏顶部放置 21×21px 单色标志并在 39px 顶带高度内垂直居中（与中间纸菜单图标及面板开关共线），下方按 `(PANEL_ROW_H - NAV_ITEM_SIZE) / 2`（4px）留白后依次排开导航项，使首枚导航（Agent）与右侧面板「新建对话」图标垂直中心共线；底部头像使用 17px 圆底并居中贴近底缘（与标志和导航共用中轴）。21px 按钮在头像右侧打开菜单，菜单的「设置」项调用与快捷键相同的动作。移入菜单时左栏保持展开，由 `app/tests/rail.rs` 验证。

### 边缘展开策略(`edge_gesture.rs`)

图层 1 只保留自动隐藏的左栏，由根视图统一的全窗 mouse-move 驱动，规则用 `TRIGGER 31` / `RELEASE 40` / `EXPAND_TRAVEL 8` / `TELEPORT 300`。顶缘与底缘不再唤出任何边栏。

规则本身是**纯决策**,关在 `edge_gesture.rs::EdgeGesture::on_move` 里,不碰 `Context`/`Entity`/`Window`:输入鼠标位置、左栏当前目标态与 `popup_active`，输出 `EdgeAction`（`Leave` / `Expand` / `Collapse`）。`app.rs::handle_mouse_move` 读取左垫片目标态与弹层/对话框状态后调用一次纯决策。**改这里的规则务必先看本模块的测试**——规则均有对应用例。

弹出菜单或对话框占用交互期间，根视图从组件库 `GlobalState` 与窗口对话框状态派生 `popup_active`，让左栏保持当前状态；手势继续记录鼠标位置并清空累计，避免把菜单内的移动带到关闭后的下一次手势。

- **展开**:在左缘 31px 触发区内,**朝左累计净移动超过 8px** 才展开(150ms ease-out)。纵向路过左缘柱净分量够不到阈值,不会误唤。
- **反向抵消且不留负债**:累计 clamp 到 0。不 clamp 的话反向走得越远越难唤出左栏,手感是「刚从栏上挪开一点就唤不动了」。
- **收回**:越过距左缘 40px 的收回线才收,轻微移出不抖。
- **收回途中可立即反向**:目标态转为关闭后再次朝左推过阈值即可立刻重新展开。
- **瞬移过滤**:单事件位移 >300px 判为虚构增量(鼠标离窗再入、弹窗遮罩冻结后的首个事件),跳过展开累计,但仍按位置做收回检查。

