// `pub(crate)`:空间预算要读右面板自身的最小/最大宽度(见 `space_budget.rs`)。
pub(crate) mod layout;

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{h_flex, v_flex, Icon};
use layout::PanelLayout;

use crate::assets::icons;
use crate::chrome::{panel_toggle, BAR_SIZE, WINDOW_CONTROL_WIDTH};
use crate::drag_session::{self, ResizeHost, PANEL_DIVIDER_W};
use crate::edge_gesture::PointerRegion;
use crate::pane_header;
use crate::resize_drag::{ResizeAction, ResizeEdge};
use crate::reveal::{
    self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};
use crate::space_budget::RightPanelState;
use crate::theme;

const CONTROL_GESTURE_MARGIN: f32 = 4.;
/// 快捷入口列与面板左右缘之间的**最小**留白。
///
/// 这一档**刻意不再跟着左侧面板的「图标列离缘 20px」**:右侧面板的入口列是整块居中的
/// 陈列,行又只有图标 + 文案 + 胶囊三段,20px 在真机上看太贴边(2026-09-18 用户要求
/// 「稍微大一点」,20 → 24)。2026-09-19 用户再要求「左右边距再大一些」,24 → 32——
/// 这次是**每侧 8px 的可见台阶**,没再走 1–2px 的微调(那种幅度屏上读不出来,用户会
/// 合理怀疑改动没生效)。面板被压得比列还窄时,它也仍旧是兜底的最小留白。
const ENTRY_INSET: f32 = 32.;
/// **普通模式**下入口列的宽度上限。
///
/// 列在默认宽(`layout::MIN_WIDTH` 360,内宽 296)到这个数之间跟着面板变宽,再往外拉就
/// 停住、在面板里居中。两次反向的用户反馈定出这个区间:2026-09-18 列钉死在默认内宽 320
/// 时「宽度不够」——列必须跟着拉宽;2026-09-19 起改成上限 = 面板最大内宽(836),普通模式
/// 里永不生效,2026-09-23 用户又报「拉伸面板时(图标+文字)与快捷键的距离一直在涨」——
/// 行里文字段 `flex_1`、胶囊贴右缘,列多宽空档就多宽,面板拉到 900 空档能到七百多像素。
/// 所以上限要真的生效:取 360,比默认内宽多 64px 的跟随余量,之后空档不再涨。
/// 全屏那档([`FULLSCREEN_ENTRY_COLUMN_W`])是更宽的 560,两档各自独立,互不派生。
const NORMAL_ENTRY_COLUMN_W: f32 = 360.;
/// **全屏**下入口列的宽度上限。
///
/// 全屏时面板占满整个主内容(上千像素),入口列在那里不是「一栏列表」而是「一块居中
/// 陈列」,按面板宽度去铺会糊成一大片(2026-09-18 用户反馈「全屏时宽度太宽」)。
/// 因此它是一档**独立于面板宽度**的舒适宽度,不参与 `NORMAL_ENTRY_COLUMN_W` 的派生。
///
/// **这个常量就是全屏态下「(图标+文字) ↔ 快捷键胶囊」那一处空档的唯一起源**:行里
/// 文字段是 `flex_1`、胶囊 `flex_none`,所以图标+文字贴列左缘、胶囊贴列右缘,两者之间
/// 的空档 = 列宽 − 图标 − 两个 gap − 文字宽 − 胶囊宽,与 `gap`、`ENTRY_INSET` 都无关
/// (2026-09-19 用户要求「(图标+文字)与快捷键的距离再稍微大一些」,先前误当成行内
/// gap 与两侧留白去调,全屏态下那两处**根本不生效**,用户看不到变化是对的)。
/// 480 → 560 是 80px 的可见台阶,列居中所以图标左移、胶囊右移各 40。
const FULLSCREEN_ENTRY_COLUMN_W: f32 = 560.;

/// 入口列的宽度:**按「全屏进度」在两档之间插值**,不是按模式一步切换。
///
/// 两个端点各有用意(普通模式跟着面板走到 [`NORMAL_ENTRY_COLUMN_W`] 为止,全屏是固定的
/// 一块),但**换档必须是连续的**:列是**居中**的,若在翻标志那一帧直接从一档跳到另一档,
/// 列宽变化的那部分会**从左右两侧等量内收或外扩**——左缘因此一下**往右跳**(被裁掉的正是
/// 图标),随后面板长大再把它滑回左边。屏上读出来就是「图标先向右闪一下、然后再向左」
/// (2026-09-18 用户报的)。
///
/// 按进度插值之后,`p` 与面板宽度同步推进:列的**左缘全程只往左走**,那一跳没有了。
/// 两端相等时(窗口极窄,两档本来就一样)按 0 处理。
fn entry_column_width(inner: f32, fullscreen_progress: f32) -> f32 {
    let normal = inner.min(NORMAL_ENTRY_COLUMN_W);
    normal + (FULLSCREEN_ENTRY_COLUMN_W - normal) * fullscreen_progress.clamp(0., 1.)
}
// 与输入卡同为 1,在主内容内后注册、后绘制;gpui-component 的弹层(100)与提示(200)
// 远在其上。左面板骑线的调宽柄取它 + 1,全屏时压在本面板左缘之上
// (见 `drag_session::STRADDLE_PRIORITY`)。
pub(crate) const DRAW_PRIORITY: usize = 1;

/// 主内容区内的独立纸面;尺寸偏好跨页保留,全屏也不越出主内容区。
pub struct RightPanel {
    reveal: RevealController,
    layout: PanelLayout,
    focus_handle: FocusHandle,
    /// 经过裁切后仍可见的按钮范围,只供边缘手势协调,不参与布局计算。
    fullscreen_button_bounds: Option<Bounds<Pixels>>,
}

impl RightPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        // 面板是几百像素级的位移(开合 0→360、全屏 360↔满屏),走慢那一档。
        let spec = RevealSpec::new("right-panel-reveal", RevealDimension::Width, Timing::Panel);
        Self {
            reveal: RevealController::new(spec, TargetState::Closed, cx),
            layout: PanelLayout::new(),
            focus_handle: cx.focus_handle(),
            fullscreen_button_bounds: None,
        }
    }

    /// 面板此刻处在「普通宽度 ↔ 满屏」的哪一段:0 = 普通宽度,1 = 满屏。
    ///
    /// **用画面上的宽度算,不用布局标志**:端点重定期间标志早就翻过了,只有宽度在动——
    /// 按标志算就会在翻标志那一帧把入口列直接换档(见 [`entry_column_width`])。
    fn fullscreen_progress(&self, visible_width: f32) -> f32 {
        let normal = self.layout.width_in(false);
        let span = self.layout.width_in(true) - normal;
        if span.abs() < 1. {
            return 0.;
        }
        ((visible_width - normal) / span).clamp(0., 1.)
    }

    /// 按钮附近只收窄顶栏的展开入口，展开后的收回规则仍由手势模块统一处理。
    ///
    /// 范围沿按钮实际可见列向上延伸到客户区顶缘，保留原有 4px 点击容差；
    /// 不扩大到整个右面板，也不占布局空间。面板关闭或按钮尚未绘制时恢复普通手势。
    pub fn pointer_region(&self, position: Point<Pixels>) -> PointerRegion {
        let in_button_column = self.is_target_open()
            && self.fullscreen_button_bounds.is_some_and(|bounds| {
                let bounds = bounds.dilate(px(CONTROL_GESTURE_MARGIN));
                Bounds::new(
                    point(bounds.left(), px(0.)),
                    size(bounds.size.width, bounds.bottom()),
                )
                .contains(&position)
            });
        if in_button_column {
            PointerRegion::FullscreenButton
        } else {
            PointerRegion::Normal
        }
    }

    /// 底栏按钮开合。**按钮与拖拽收起的账刻意不同**,这里只放按钮独有的那几笔:
    /// - 终止进行中的拖拽并按策略定重开宽度(`layout.close` / `layout.reopen`)——拖拽收起
    ///   **不能**做这一步,它要保留锚点让同轮反向拉开还能按净位移恢复(见 `resize_drag.rs`);
    /// - 焦点:关时若焦点在面板里就交回窗口,开进全屏时把 Escape 的焦点拿过来(要 `Window`,
    ///   所以留在这里而不是 `RevealHost` 的默认方法里)。
    ///
    /// 显隐本身走 [`RevealHost::open`] / [`RevealHost::close`] 的默认实现,与拖拽收起同一条路。
    /// 这里**不再**清 `fullscreen_button_bounds`(2026-09-19 删):收回动画那 410ms 面板还在
    /// 渲染,每一帧的 paint 都会把范围重新写回去,那一句从没活过一帧;真正挡住「面板关了
    /// 还收窄顶缘入口」的是 [`Self::pointer_region`] 里的 `is_target_open`,由
    /// `app/tests.rs::closing_the_panel_removes_its_fullscreen_button_region` 守。
    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.target() {
            TargetState::Open => {
                self.layout.close();
                if self.focus_handle.contains_focused(window, cx) {
                    window.blur(cx);
                }
                self.close(cx);
            }
            TargetState::Closed => {
                self.layout.reopen();
                if self.layout.is_fullscreen() {
                    self.focus_handle.focus(window, cx);
                }
                self.open(cx);
            }
        }
    }

    /// 空间预算要的那两个事实(规则在 `space_budget.rs`)。
    pub(crate) fn budget_state(&self) -> RightPanelState {
        RightPanelState {
            open: self.is_target_open(),
            fullscreen: self.layout.is_fullscreen(),
        }
    }

    pub fn set_content_width(&mut self, width: f32, normal_max_width: f32, cx: &mut Context<Self>) {
        if self.layout.set_content_width(width, normal_max_width) {
            cx.notify();
        }
    }

    fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.layout.is_fullscreen() {
            self.exit_fullscreen(cx);
        } else if self.retarget_extent(|panel| panel.layout.enter_fullscreen(), cx) {
            // 进与出**都要动画**,理由与 `exit_fullscreen` 里那处相同。翻标志与「现在多宽」的
            // 采样都归 `retarget_extent` 管(顺序写错会让面板先缩回去再铺开);面板没开着或
            // 正在收回时它连标志都不翻——准入也是它的活,这里不必先判一次 `is_target_open`。
            self.focus_handle.focus(window, cx);
        }
    }

    /// 退出全屏。**按钮与 Escape 两条入口共用这里**,所以「某条入口没有动画」这种缺口
    /// 不会各自出现一次。
    ///
    /// 换的是宽度端点而不是显隐目标:少了 `retarget_extent`,动画的 delta 早已是 1,
    /// 面板会在一帧内跳回普通宽度(2026-09-18 用户要求进出都有动画;当时只接了按钮那条
    /// 入口,Escape 退出仍是硬跳——由 `exiting_fullscreen_never_pushes_the_input_card_out_of_the_content`
    /// 里那句「退出要从满屏宽度开始收」抓出来)。拖拽调宽刻意不走这里:跟手不能有缓动。
    ///
    /// 返回是否真的退出了。重定被拒(面板没开着或正在收回)时标志不翻,自然是 false。
    fn exit_fullscreen(&mut self, cx: &mut Context<Self>) -> bool {
        self.retarget_extent(|panel| panel.layout.exit_fullscreen(), cx)
    }
}

impl RevealHost for RightPanel {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_extent(&self) -> f32 {
        self.layout.width()
    }
}

/// 拖拽会话的三段接线(柄、监听、松手兜底)都在 [`crate::drag_session`];这里只回答
/// 「动作怎么落到本面板的状态上」。`open` / `close` 不必写——[`RevealHost`] 的默认实现
/// 就是 `set_target`;终止拖拽与重开策略**刻意不在**这两个动词里,理由见 `toggle`。
impl ResizeHost for RightPanel {
    /// 右面板拖的是左缘。
    type Drag = drag_session::RightPanelResizeDrag;

    fn drag_to(&mut self, x: f32) -> ResizeAction {
        // 走 `PanelLayout` 而不是裸的 `ResizeDrag`:拖拽收起要顺带登记「下次按钮重开
        // 为最小宽度」那条策略(规则在 right_panel/layout.rs),绕过去就会丢掉它。
        self.layout.drag_to(x)
    }

    fn stop_drag(&mut self) {
        self.layout.end_resize();
    }
}

fn panel_surface(fullscreen: bool) -> Div {
    // 同一主内容内用细线分区,不再用独立纸面的模糊阴影冒充分隔线。
    //
    // **永远绝对定位**:面板是贴在主内容右缘的覆盖层,不参与那一行的宽度分配;行内的
    // 空间由 [`compose`] 里的让位块按 [`PanelLayout::reserved_width`] 预留。让它回到 flex
    // 流里曾经出过这个 bug:退出全屏的第一帧它的宽度还是满屏的,输入卡那一列被挤成
    // 0 宽,卡片按 min-content 撑破容器、戳到主内容区外面(2026-09-18 用户报的)。
    div()
        .debug_selector(|| "right-panel".into())
        .absolute()
        .top_0()
        .right_0()
        .when(!fullscreen, |surface| {
            surface
                .border_l(px(PANEL_DIVIDER_W))
                .border_color(rgb(theme::PANEL_DIVIDER))
        })
        .h_full()
        .max_w_full()
        .bg(rgb(theme::RIGHT_PANEL_BG))
        .occlude()
}

/// 将右面板与主内容一起交给布局,让位、覆盖层与入口列共用一次尺寸采样。
///
/// 不能让根视图先算让位、子视图再采面板宽度:两次 render 之间时间仍会推进。
/// 这里直接在主内容容器里追加两个同层子项,也保住覆盖层的包含块;若在让位块里
/// 再套覆盖层,它的 `max_w_full` 就会把全屏宽度截成普通宽度。
pub(crate) fn compose(panel: &Entity<RightPanel>, content: Stateful<Div>) -> impl IntoElement {
    ViewElement::new(PanelContent {
        panel: panel.clone(),
        content,
    })
}

struct PanelContent {
    panel: Entity<RightPanel>,
    content: Stateful<Div>,
}

impl View for PanelContent {
    fn entity_id(&self) -> Option<EntityId> {
        Some(self.panel.entity_id())
    }

    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { panel, content } = self;
        let entity = panel.clone();
        // ViewElement 已把当前 view 设为面板实体;帧请求与事件通知因此落在同一个主人上。
        panel.update(cx, |panel, cx| {
            reveal::compose(panel, window, cx, |panel, shown| {
                let visible_width = shown.size();
                content
                    .child(
                        div()
                            .w(px(panel.layout.reserved_width(visible_width)))
                            .h_full()
                            .flex_none(),
                    )
                    .child(
                        deferred(shown.surface(|| panel_element(panel, &entity, visible_width)))
                            .with_priority(DRAW_PRIORITY),
                    )
            })
        })
    }
}

fn panel_element(panel: &RightPanel, entity: &Entity<RightPanel>, visible_width: f32) -> Div {
    let escape = entity.clone();
    let fullscreen = panel.layout.is_fullscreen();
    panel_surface(fullscreen)
        .child(
            v_flex()
                .id("right-panel-body")
                .track_focus(&panel.focus_handle)
                .size_full()
                .overflow_hidden()
                .on_key_down(move |event, _, cx| {
                    if event.keystroke.key == "escape"
                        && escape.update(cx, |panel, cx| panel.exit_fullscreen(cx))
                    {
                        cx.stop_propagation();
                    }
                })
                .child(pane_header::tab_bar(panel_controls(entity, fullscreen)))
                .child(
                    // 标签栏以下的剩余空间里**十字居中**:纵向 `justify_center`,
                    // 横向 `items_center`。列宽由子元素的 `max_w` 决定,那一档按**全屏进度**
                    // 在两档之间插值(见 `entry_column_width`)——按模式一步切换的话,
                    // 翻标志那一帧列的左缘会往右跳一下(用户报的「图标向右闪一下」)。
                    // `px(ENTRY_INSET - ROW_GUTTER)` 是**最小留白**:主内容被窗口压到比列还窄时,
                    // 兜住两侧不至于贴边。减掉的 ROW_GUTTER 由每一行自己的内衬补回,
                    // 内容位置不变,只是白底能向两侧扩出行内衬(见 `quick_entry_row`)。
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .justify_center()
                        .items_center()
                        .px(px(ENTRY_INSET - ROW_GUTTER))
                        .child(quick_entries(entry_column_width(
                            visible_width - ENTRY_INSET * 2.,
                            panel.fullscreen_progress(visible_width),
                        ))),
                ),
        )
        .when(!fullscreen, |surface| {
            surface.child(drag_session::resize_handle(
                "right-panel-resize-handle",
                ResizeEdge::Left,
                drag_session::Grip::None,
                entity,
                // 全屏下进不来(拖拽柄整块不渲染),`begin_resize` 自己也会拒。
                |panel, _| panel.layout.begin_resize(),
            ))
        })
}

fn panel_controls(entity: &Entity<RightPanel>, fullscreen: bool) -> impl IntoElement {
    let toggle_fullscreen = entity.clone();
    let measure = entity.clone();
    h_flex()
        .w_full()
        .h(px(BAR_SIZE))
        .items_center()
        .justify_end()
        .child(
            div()
                .relative()
                .w(px(WINDOW_CONTROL_WIDTH))
                .h(px(BAR_SIZE))
                .flex_none()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, _, window, cx| {
                            // 只认屏上实际可见部分；准备或复用元素不能清掉上一帧的有效范围。
                            let visible = bounds.intersect(&window.content_mask().bounds);
                            measure.update(cx, |panel, _| {
                                panel.fullscreen_button_bounds = (visible.size.width > px(0.)
                                    && visible.size.height > px(0.))
                                .then_some(visible);
                            });
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(panel_toggle(
                    // id 与路径分开传:换枚时元素身份不变,悬停态与托管 tooltip 不会被丢掉
                    // 重来(同 `chrome_toggle` 那条)。
                    "right-panel-fullscreen",
                    fullscreen_button_icon(fullscreen),
                    fullscreen_button_tooltip(fullscreen),
                    fullscreen,
                    move |window, cx| {
                        toggle_fullscreen.update(cx, |panel, cx| {
                            panel.toggle_fullscreen(window, cx);
                        });
                    },
                )),
        )
}

/// 完整视图按钮恢复原来的四角展开/收回图标,提示保留完整视图的命名。
///
/// **两枚必须是不同的两枚**——相同的话按钮看着没变化,读不出「再点一下就还原」
/// (2026-09-18 用户报的正是这个:全屏后图标没换)。有测试守这条。
fn fullscreen_button_icon(fullscreen: bool) -> &'static str {
    if fullscreen {
        icons::MINIMIZE
    } else {
        icons::MAXIMIZE
    }
}

/// 提示按用户命名为「进入完整视图」与「退出完整视图」,状态仍沿用内部 fullscreen 模式。
fn fullscreen_button_tooltip(fullscreen: bool) -> &'static str {
    if fullscreen {
        "退出完整视图"
    } else {
        "进入完整视图"
    }
}

/// 快捷入口的登记表:面板空置时在居中位置陈列的三条。
/// **当前只是静态陈列**——不接动作、不接快捷键,交互等用户点名再做。
/// 与左侧入口行同规矩:登记表是屏上内容的唯一来源,渲染侧只遍历、不复述。
///
/// 刻意**不带 key**:行上没有任何交互态,也就没有元素 id 要取。左侧
/// `PanelEntry` 有 `key` 是因为它得喂动画身份;等这三条真接上动作时再加,
/// 别提前摆一个没人读的字段(同「没人引用的令牌就该删」)。
struct QuickEntry {
    icon: &'static str,
    label: &'static str,
    shortcut: &'static str,
}

const QUICK_ENTRIES: [QuickEntry; 3] = [
    QuickEntry {
        // 按用户截图自绘前后叠放的闭合文件夹。
        icon: icons::REFERENCE_FILES,
        label: "文件",
        shortcut: "Ctrl+P",
    },
    QuickEntry {
        // 截图里的完整圆角方框内是上加下减,没有文件折角。
        icon: icons::REFERENCE_CHANGES,
        label: "变更",
        shortcut: "Ctrl+Shift+G",
    },
    QuickEntry {
        icon: icons::SQUARE_TERMINAL,
        label: "终端",
        shortcut: "Ctrl+`",
    },
];

/// 居中的快捷入口列表:三块独立白底之间留 5px 浅灰间隙。
/// `w_full` 让列跟着面板变宽,`max_w` 收在调用方算出的宽度里(见 [`entry_column_width`])
/// 再加两侧各 [`ROW_GUTTER`]:`cap` 是**内容**列宽,白底要比内容宽出一圈。
fn quick_entries(cap: f32) -> impl IntoElement {
    let mut list = v_flex().w_full().max_w(px(cap + ROW_GUTTER * 2.));
    for entry in &QUICK_ENTRIES {
        list = list.child(quick_entry_row(entry));
    }
    list.gap(px(5.))
}

/// 白底相对行内容向两侧外扩的量,也是行自己的横向内衬。
/// 外层留白减掉它、行内衬补回它,增厚白底留白时保持内容横向位置。
const ROW_GUTTER: f32 = 12.;

/// 一行 = 图标 + 文字 + 快捷键胶囊,整行是一个悬停组(2026-09-23 用户要求「给图标文字
/// 快捷键做一个悬停效果」):底色铺 [`theme::ACTION_ROW_BG_HOVER`],图标与胶囊的灰经
/// `group_hover` 一起从 TEXT_MUTED 加深到 ICON_STRONG,主文字已是最深档不动。走 group 而
/// 不是各自 `hover`,三段才会同时亮、同时灭——光标在文字上时图标也得亮。
/// 常驻白底、8px 圆角与更厚的上下留白按用户参考图呈现;不接点击。
fn quick_entry_row(entry: &QuickEntry) -> impl IntoElement {
    // 文件图标为多露出后层略放大,槽宽仍为 16px,终端和文字位置不随缩图移动。
    let icon_slot = 16.;
    h_flex()
        .w_full()
        .flex_none()
        // 39 高:17px 文字行盒居中后仍落整数像素。
        .h(px(39.))
        .items_center()
        .px(px(ROW_GUTTER))
        .rounded_lg()
        .bg(rgb(theme::ACTION_ROW_BG))
        .group("quick-entry")
        .cursor_pointer()
        .hover(|s| s.bg(rgb(theme::ACTION_ROW_BG_HOVER)))
        // 三段之间的间距 8px。
        //
        // **别拿这里的 gap 去调「(图标+文字) ↔ 快捷键胶囊」那处空档**:`quick_entry_label`
        // 是 `flex_1`,吃满剩余宽度,胶囊 `flex_none` 被顶到行右端——那处空档由**列宽**决定
        // (全屏态见 `FULLSCREEN_ENTRY_COLUMN_W`),改这里的 gap 只会让文字盒变窄、文字本身
        // 右移,那处反而略微变小。2026-09-19 曾把这里从 gap_2 改成 gap_3 去应那条要求,
        // 是改了不相干的地方,已退回。
        .gap_2()
        // 图标下压 1px:中文行盒几何居中后字形偏上,与左侧入口行/项目托盘同款光学补正。
        // 颜色设在包装层而非 Icon 上:Icon 不设色时继承文字色,group_hover 才能生效。
        .child(
            h_flex()
                .relative()
                .top(px(1.))
                .flex_none()
                .w(px(icon_slot))
                .items_center()
                .justify_center()
                .text_color(rgb(theme::TEXT_MUTED))
                .group_hover("quick-entry", |s| s.text_color(rgb(theme::ICON_STRONG)))
                .child(
                    Icon::empty()
                        .path(entry.icon)
                        .size(px(icons::box_px(entry.icon))),
                ),
        )
        .child(quick_entry_label(entry.label))
        .child(shortcut_pill(entry.shortcut))
}

/// 快捷入口行的文字段。
///
/// **必须自己裁掉溢出**:右侧面板的**内容跟着开合动画的宽度一起缩**(会话面板是「按用户
/// 拖出的固定宽渲染、由外层裁切」,右侧面板不是)。面板一窄,这一行的可用宽度就不够放
/// 「图标 + 文字 + 快捷键胶囊」,`min_w_0` 只让这个盒子的宽度能缩到 0——**文字照旧从盒子
/// 原点往右画**,于是压在右边的胶囊上,读起来是「图标文字和快捷键重叠」
/// (2026-09-18 用户报的)。与卡底托盘的长路径同款处理:裁掉 + 单行 + 中段省略。
fn quick_entry_label(text: &'static str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_middle()
        // 12px 而不是 13:13px 盒里 Lucide 的图形只有约 11px,13px 中文撑满整格,并排看文字
        // 压过图标(2026-09-22 用户反馈,与会话面板入口行、项目托盘同一轮改);行高钉 17,
        // 不取 18:奇数高度的行里偶数行盒居中落半像素,文字发虚、与图标错半格。
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(rgb(theme::PANEL_ACTION_TEXT))
        .child(text)
}

/// 快捷键胶囊:发丝描边的圆签,10px 字钉 15px 行高。
/// 总高 17 = 15 行盒 + 上下各 1px 描边,在 39px 行里几何居中上下各衬 11,再**整体下压 1px**:
/// 入口文字是中文,字形在 17px 行盒里偏上,图标已为此下压 1px 与字形对齐(见
/// [`quick_entry_row`]);胶囊不跟着压就比图标与文字高 1px——2026-09-23 用户报「图标、文字、
/// 快捷键和胶囊没对齐」,实测图标与文字墨迹中心在同一行、胶囊高一行。三者要对的是**字形**
/// 的重心,不是行盒的几何中心。
/// 2026-09-22 从 11px 字 / 19 高 / 内衬 7 收小一档:入口文字降到 12px 后胶囊只比它小 1px,
/// 用户反馈「快捷键和胶囊太大」——字比入口文字小 2px、胶囊矮 2px、内衬收 1px。
/// 白底上不另铺底色,一根控件描边定形,与模式切换器滑块「只用描边」同规矩。
fn shortcut_pill(shortcut: &'static str) -> impl IntoElement {
    h_flex()
        .flex_none()
        .relative()
        .top(px(1.))
        .h(px(17.))
        .items_center()
        .px(px(6.))
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .rounded_full()
        .text_size(px(10.))
        .line_height(px(15.))
        .text_color(rgb(theme::TEXT_MUTED))
        .group_hover("quick-entry", |s| s.text_color(rgb(theme::ICON_STRONG)))
        .child(shortcut)
}

#[cfg(test)]
mod tests {
    use super::{
        entry_column_width, fullscreen_button_icon, fullscreen_button_tooltip, layout,
        panel_surface, quick_entry_label, ENTRY_INSET, NORMAL_ENTRY_COLUMN_W, QUICK_ENTRIES,
    };
    use gpui::{px, Overflow, Styled};

    /// **快捷入口的文字段必须真的裁掉溢出**(2026-09-18 用户报的:收起面板时文字压在快捷键上)。
    ///
    /// 钉的是「裁」这个动作本身:`min_w_0` 只让盒子能缩,文字不会自己收——去掉
    /// `overflow_hidden` 之后,面板一窄文字就画到胶囊上面去,而**这件事没有任何别的东西会拦**
    /// (渲染代码不强套单测,几何断言也看不见溢出绘制)。同 [`panel_surface`] 那两条样式断言。
    #[test]
    fn the_quick_entry_label_clips_its_own_text() {
        let mut label = quick_entry_label("文件");
        let style = label.style();
        assert_eq!(
            (style.overflow.x, style.overflow.y),
            (Some(Overflow::Hidden), Some(Overflow::Hidden)),
            "快捷入口的文字段没有裁掉溢出:面板收起时文字会压在快捷键胶囊上"
        );
    }

    /// 普通模式那一档:默认宽以内跟着面板走,到上限停住。
    ///
    /// 下界钉的是「默认态不被截」:上限若小于默认内宽(360 − 32×2 = 296),面板一打开
    /// 列就比面板窄,两侧留白比 `ENTRY_INSET` 还宽。上界钉的是「拉宽真的会停」:
    /// 上限若又回到面板最大内宽(836),空档就重新随拉伸无限涨(2026-09-23 用户报的)。
    /// 经函数取而不是拿常量比,免得 clippy 把常量比较当成恒真断言。
    #[test]
    fn the_normal_entry_column_follows_the_panel_only_up_to_its_cap() {
        let default_inner = layout::MIN_WIDTH - ENTRY_INSET * 2.;
        let widest_inner = layout::MAX_WIDTH - ENTRY_INSET * 2.;
        assert_eq!(
            entry_column_width(default_inner, 0.),
            default_inner,
            "默认宽下列必须铺满内宽,上限({NORMAL_ENTRY_COLUMN_W})小于默认内宽了"
        );
        assert!(
            entry_column_width(widest_inner, 0.) < widest_inner,
            "面板拉到最宽时列必须停住,否则空档随拉伸无限涨"
        );
        // 停住的点就是上限本身,拉过之后再宽也不动
        assert_eq!(
            entry_column_width(widest_inner, 0.),
            entry_column_width(NORMAL_ENTRY_COLUMN_W + 1., 0.)
        );
    }

    /// 全屏那一档必须**独立于面板宽度**:面板铺到上千像素,列还是那一块。
    ///
    /// 全屏时面板占满主内容,列若跟着铺就是「铺满一大片」(2026-09-18 用户反馈)。
    /// 经函数取而不是拿两个常量比较:常量之间的比较是编译期恒真,clippy 会当成无意义断言直接报错。
    #[test]
    fn the_fullscreen_entry_column_does_not_follow_the_panel() {
        assert_eq!(
            entry_column_width(1000., 1.),
            entry_column_width(2000., 1.),
            "全屏入口列随面板宽度变了"
        );
        assert!(
            entry_column_width(2000., 1.) < 2000.,
            "全屏入口列({})铺满了面板",
            entry_column_width(2000., 1.)
        );
    }

    /// **面板长大时入口列的左缘不许往右跳。**
    ///
    /// 这是用户那条「进全屏时图标先向右闪一下、然后再向左」的回归测试。列是**居中**的,
    /// 所以列宽一旦突缩,少掉的部分会从左右两侧等量内收——左缘一下往右跳(被裁掉的是图标),
    /// 面板再长大时又滑回去。按全屏进度插值之后,左缘全程只往左走。
    ///
    /// 若改回「按模式一步切换」(普通档 → 全屏档),这个循环在换档那一步就会红。
    #[test]
    fn the_entry_column_glides_instead_of_jumping_while_the_panel_grows() {
        const WINDOW: f32 = 1600.;
        // 用户那条路径:会话面板开着 → 右面板在普通上限 792 → 进全屏铺到 1320。
        let (normal_panel, full_panel) = (792., 1320.);
        let mut previous_left = f32::NAN;
        let mut worst_step: f32 = 0.;
        for step in 0..=20 {
            let progress = step as f32 / 20.;
            let panel = normal_panel + (full_panel - normal_panel) * progress;
            let inner = panel - ENTRY_INSET * 2.;
            let column = entry_column_width(inner, progress);
            // 面板贴右缘,所以左缘 = 1600 - 面板宽;列在其中居中。
            let left = (WINDOW - panel) + ENTRY_INSET + (inner - column) / 2.;
            if !previous_left.is_nan() {
                assert!(
                    left <= previous_left,
                    "入口列左缘往右跳了:进度 {progress} 处 {previous_left} → {left}\
                     (列宽从 {} 变到 {column})",
                    entry_column_width(normal_panel - ENTRY_INSET * 2., (step - 1) as f32 / 20.)
                );
                worst_step = worst_step.max(previous_left - left);
            }
            previous_left = left;
        }
        assert!(
            worst_step < 60.,
            "相邻两帧的位移太大({worst_step}px),看着仍像一跳"
        );
    }

    /// 全屏按钮在两种状态下必须是**两枚不同的图枚、两句不同的提示**。
    ///
    /// 相同的话按钮点下去看着毫无变化,读不出「再点一下就还原」——这正是这次要修的问题。
    /// 经函数取而不是拿两个常量比:常量之间的比较是编译期恒真,clippy 会当无意义断言报错。
    #[test]
    fn the_fullscreen_button_swaps_its_icon_and_tooltip() {
        assert_ne!(
            fullscreen_button_icon(true),
            fullscreen_button_icon(false),
            "全屏态与普通态共用同一枚图标,按钮等于没有反馈"
        );
        assert_ne!(
            fullscreen_button_tooltip(true),
            fullscreen_button_tooltip(false),
            "全屏态与普通态共用同一句提示,提示与这一下的效果不符"
        );
    }

    /// 三条入口的图标必须互不相同。
    ///
    /// 抄一行改文案时最容易漏改图标,屏上就会出现两行同一个图形(与文案唯一性是同一类
    /// 复制粘贴事故,那条已有测试)。
    #[test]
    fn quick_entry_icons_are_distinct() {
        let mut icons: Vec<_> = QUICK_ENTRIES.iter().map(|e| e.icon).collect();
        let count = icons.len();
        icons.sort_unstable();
        icons.dedup();
        assert_eq!(
            icons.len(),
            count,
            "快捷入口的图标有重复:屏上会有两行同一个图形"
        );
    }

    /// 三条入口是屏上并列的静态陈列,文案重了就会被读成「同一行写了两遍」。
    /// 没有元素 id、不涉及交互态,这是登记表当前唯一还值得守的东西。
    #[test]
    fn quick_entry_labels_are_unique() {
        let mut labels: Vec<_> = QUICK_ENTRIES.iter().map(|e| e.label).collect();
        let count = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(
            labels.len(),
            count,
            "快捷入口的文案有重复:屏上会读成同一行写了两遍"
        );
    }

    #[test]
    fn an_internal_panel_does_not_cast_a_shadow() {
        for fullscreen in [false, true] {
            let mut surface = panel_surface(fullscreen);
            assert!(
                surface
                    .style()
                    .box_shadow
                    .as_ref()
                    .is_none_or(|shadows| shadows.is_empty()),
                "an internal panel must not turn its divider into a blurred shadow band"
            );
        }
    }

    #[test]
    fn only_normal_mode_has_a_one_pixel_left_divider() {
        let mut normal = panel_surface(false);
        let style = normal.style();
        assert_eq!(style.border_widths.left, Some(px(1.).into()));
        assert!(style.border_widths.top.is_none());
        assert!(style.border_widths.right.is_none());
        assert!(style.border_widths.bottom.is_none());

        let mut fullscreen = panel_surface(true);
        assert!(fullscreen.style().border_widths.left.is_none());
    }
}
