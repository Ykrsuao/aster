mod mode_switch;

use std::time::Duration;

use gpui::{prelude::FluentBuilder, *};
use gpui_component::{h_flex, v_flex, Icon};
use mode_switch::{Mode, ModeSwitch, ModeView};

use crate::assets::icons;
use crate::chrome::{hover_ink, DEFAULT_PANEL_WIDTH};
use crate::drag_session::{self, ResizeHost};
use crate::page::{Page, Router};
use crate::project::Project;
use crate::resize_drag::{ResizeAction, ResizeDrag, ResizeEdge};
use crate::reveal::{
    self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};
use crate::row_icon::{row_icon, Motion, RowIcon, RowMotion};
use crate::theme;

const REVEAL_KEY: &str = "sidepanel-reveal";
const PANEL_GUTTER: f32 = 12.;
const PANEL_CONTENT_INSET: f32 = 20.;

/// 两个列表分组共用折叠交互,各自保留展开状态。
#[derive(Clone, Copy)]
enum ListSection {
    Workspace,
    Recent,
}

impl ListSection {
    fn idx(self) -> usize {
        match self {
            Self::Workspace => 0,
            Self::Recent => 1,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Workspace => "workspace-section",
            Self::Recent => "recent-section",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Workspace => "工作区",
            Self::Recent => "最近",
        }
    }

    fn empty(self) -> &'static str {
        match self {
            Self::Workspace => "暂无工作区",
            Self::Recent => "暂无聊天",
        }
    }
}

/// 面板入口行标识:同组单选,同一时间至多一行选中。
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum PanelEntry {
    NewTask,
    Archive,
    Schedule,
    Extensions,
}

impl PanelEntry {
    /// 行数 = 动效状态数组长度;加行时这里跟着加,下面几个 match 漏改编译器会点出来。
    const COUNT: usize = 4;

    /// 全部入口,**按屏上排列顺序**(即 [`Self::idx`] 顺序)。渲染直接遍历它并用
    /// [`Self::visible_in`] 过滤——「哪几行在哪个模式出现」因此只有一处编码。
    ///
    /// 加变体时这个数组**不会**被编译器点出来(数组字面量不做穷尽检查),
    /// 由 [`tests::idx_is_a_bijection_over_all_entries`] 兜底。
    const ALL: [Self; Self::COUNT] = [
        Self::NewTask,
        Self::Archive,
        Self::Schedule,
        Self::Extensions,
    ];

    /// 行序,用作 [`SidebarPanel::row_motion`] 的下标。
    fn idx(self) -> usize {
        match self {
            Self::NewTask => 0,
            Self::Archive => 1,
            Self::Schedule => 2,
            Self::Extensions => 3,
        }
    }

    /// 元素 id 与动画 id 的稳定标识。不拿中文 label 当 id——改文案等于换掉元素
    /// 身份,hover 态与动画进度会被连带重置。
    fn key(self) -> &'static str {
        match self {
            Self::NewTask => "panel-entry-new-task",
            // 沿用原入口身份,改文案不重置 hover 与动效状态。
            Self::Archive => "panel-entry-project",
            Self::Schedule => "panel-entry-schedule",
            Self::Extensions => "panel-entry-extensions",
        }
    }

    /// 本入口在给定模式下是否出现:归档两种模式共用,定时任务仅 Work 可见。
    /// 兼作切模式时选中态是否需要回落的判据(回落规则在 [`ModeSwitch::set_mode`])。
    ///
    /// **这是「哪几行出现」的唯一判据**——渲染侧 [`entry_rows`] 直接拿它过滤。
    /// 曾经渲染那边另写了一遍 `match mode`,于是有测试守着的谓词并不是决定屏上
    /// 内容的那个谓词(2026-08-26 收口)。
    fn visible_in(self, mode: Mode) -> bool {
        match self {
            Self::Schedule => mode == Mode::Work,
            Self::NewTask | Self::Archive | Self::Extensions => true,
        }
    }

    /// 本行的图标规格(编译期常量;每帧在变的播放状态是另一回事,见 [`RowMotion`])。
    /// 13px 下的取舍记在 [`RowIcon`] 各变体的注释里,动之前先读。
    fn icon(self) -> RowIcon {
        match self {
            // hover 时笔沿 45° 落笔再抬回(方框静止,只动笔身)
            Self::NewTask => RowIcon::Layered {
                still: icons::SQUARE_PEN_BOX,
                moving: icons::SQUARE_PEN_NIB,
                motion: Motion::Dip,
            },
            // 盒体静止,盒盖轻抬并停顿后合回;原版路径拆层,不改图形比例。
            Self::Archive => RowIcon::Lid {
                still: icons::ARCHIVE_BOX,
                lid: icons::ARCHIVE_LID,
            },
            // hover 时指针顺时针转一圈(表盘静止、只转指针,保住圆环清晰度)
            Self::Schedule => RowIcon::Layered {
                still: icons::CLOCK_DIAL,
                moving: icons::CLOCK_HANDS,
                motion: Motion::Spin,
            },
            // hover 时上方三角形轻抬再落回,方块与圆环静止以免直边发虚
            Self::Extensions => RowIcon::Layered {
                still: icons::SHAPES,
                moving: icons::SHAPES_TRI,
                motion: Motion::Lift,
            },
        }
    }

    /// 两种模式共用入口文案,新建入口统一叫「新建聊天」。
    fn label(self) -> &'static str {
        match self {
            Self::NewTask => "新建聊天",
            Self::Archive => "归档",
            Self::Schedule => "定时任务",
            Self::Extensions => "扩展",
        }
    }
}

/// 会话列表面板(图层2"纸"上的真实面板,非三栏那种透明垫片):
/// 由底栏 panel-left 点击开合(默认以最小宽度展开),展开时把主区 content 往右挤,
/// 自带底色 + 发丝右边框(结构面板,非 chrome 上的浮起小控件)。
///
/// **壳三页共用、内容随页变**(2026-09-01):宽度、用户拖出的值、开合动画状态都在
/// 本实例上,切页不重建,所以拖宽与开合跨页保持。里面放什么由 [`panel_body`] 按页
/// 取——当前只有会话页有内容(模式切换器 + 入口行 + 列表区),工作台与知识库是纯
/// 空色板,那两页的面板还没设计。
///
/// **已知后果,刻意接受**:在那两页按底栏 panel-left 会开合出一条纯色空面板。壳共用
/// 的代价;备选是那两页把开关变灰不可点,但「面板开着」是壳的状态而非页的状态,
/// 按页禁用会让开关的语义随页漂移。
pub struct SidebarPanel {
    reveal: RevealController,
    /// 展开宽度 + 右缘拖拽的锚点。收回后再展开保持用户拖出的值。
    /// 规则(首个事件只记锚、clamp 不棘轮)在 [`ResizeDrag`] 里,连带测试。
    resize: ResizeDrag,
    /// 当前在哪一页。**自己 read,不由根视图下传**:`Render` 里拿不到外部参数,
    /// 而根视图另存一份再 set 同步就是漂移的形状(理由见 `page.rs` 的 [`Router`])。
    router: Entity<Router>,
    /// 与输入卡托盘共用,工作区加号沿用同一选择流程和重入保护。
    project: Entity<Project>,
    mode_switch: ModeSwitch,
    /// 各入口行的图标动效状态,下标 = [`PanelEntry::idx`]。
    /// 悬停点起、定时器熄灭,不在鼠标离开时熄——见 [`SidebarPanel::play_row_motion`]。
    row_motion: [RowMotion; PanelEntry::COUNT],
    /// 默认展开;切换 Work/Chat 或开合面板不重置列表分组。
    sections_expanded: [bool; 2],
}

impl RevealHost for SidebarPanel {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_extent(&self) -> f32 {
        self.resize.width()
    }

    /// 展开。**按钮开合与拖拽共用这一条**——两条入口都要收束模式滑块的起点,
    /// 分两份写迟早只改一处。`close` 用默认实现(`set_target(Closed)`)。
    fn open(&mut self, cx: &mut Context<Self>) {
        if self.set_target(TargetState::Open, cx) {
            self.mode_switch.on_panel_expand();
        }
    }
}

/// 拖拽会话的三段接线(柄、监听、松手兜底)都在 [`crate::drag_session`];这里只回答
/// 「动作怎么落到本面板的状态上」。
impl ResizeHost for SidebarPanel {
    /// 会话面板拖的是右缘。
    type Drag = drag_session::PanelResizeDrag;

    fn drag_to(&mut self, x: f32) -> ResizeAction {
        self.resize.move_to(x)
    }

    fn stop_drag(&mut self) {
        self.resize.stop();
    }
}

impl SidebarPanel {
    pub fn new(router: Entity<Router>, project: Entity<Project>, cx: &mut Context<Self>) -> Self {
        // 本面板初始即展开,首帧直接使用完整宽度,不播放启动展开动画。
        // 手动开合仍走 400ms 缓入缓出(与右侧面板同一档),档位在构造时就定下。
        let spec = RevealSpec::new(REVEAL_KEY, RevealDimension::Width, Timing::Panel);
        Self {
            reveal: RevealController::new(spec, TargetState::Open, cx),
            resize: ResizeDrag::new(DEFAULT_PANEL_WIDTH, ResizeEdge::Right),
            router,
            project,
            mode_switch: ModeSwitch::new(),
            row_motion: [RowMotion::default(); PanelEntry::COUNT],
            sections_expanded: [true; 2],
        }
    }

    /// 点击开关:开则收、收则开(从当前屏上尺寸续走,不闪跳)。
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.resize.stop();
        match self.target() {
            TargetState::Open => self.close(cx),
            TargetState::Closed => self.open(cx),
        }
    }

    /// 空间不足时立即释放占位:继续播收回动画会在这 400ms 内遮挡输入区。
    /// 只重置显隐与拖拽,保留用户宽度、模式和选中项;手动开关仍走原动画。
    pub(crate) fn close_for_space(&mut self, cx: &mut Context<Self>) {
        if !self.is_occupied(cx.background_executor().now()) {
            return;
        }
        self.resize.stop();
        self.reveal
            .close_immediately(cx.background_executor().now());
        cx.notify();
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode_switch.set_mode(mode) {
            cx.notify();
        }
    }

    fn toggle_section(&mut self, section: ListSection, cx: &mut Context<Self>) {
        let expanded = &mut self.sections_expanded[section.idx()];
        *expanded = !*expanded;
        cx.notify();
    }

    /// 选中一项入口。与 [`Self::set_mode`] 同一个形状:转移在 `ModeSwitch` 里,「要不要
    /// 重绘」的判据在这里。原先渲染侧的点击回调直接改 `p.mode_switch` + 自己 notify,
    /// 于是同一条规矩(改了才重绘)在界面一侧又写了一遍——`ModeSwitch` 的字段不该从
    /// 界面一侧拆开写。
    fn select_entry(&mut self, entry: PanelEntry, cx: &mut Context<Self>) {
        if self.mode_switch.select_entry(Some(entry)) {
            cx.notify();
        }
    }

    /// 入口行图标的一次性动效:悬停进入时点起,定时器到点熄灭。
    ///
    /// 规则本身在 [`RowMotion::start`] / [`RowMotion::finish`] 里(纯转移,连测试):
    /// 已在播放中不重放、起播必须递增 epoch、熄灯余量、票据防串台。这里只剩
    /// 「起个定时器、到点回来问一句」——`cx.spawn` 是接线,不是规则。
    fn play_row_motion(&mut self, entry: PanelEntry, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            return;
        }
        let i = entry.idx();
        let Some(wait) = self.row_motion[i].start(entry.icon()) else {
            return;
        };
        let ticket = self.row_motion[i].epoch();
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            this.update(cx, |panel, cx| {
                if panel.row_motion[i].finish(ticket) {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 取一帧渲染用的状态快照,见 [`PanelView`]。
    ///
    /// 当前页由调用方(`Render`)先 read 出来传进来:`view` 只有 `&self`,而
    /// [`Self::router`] 要 `&App` 才读得到。
    fn view(&self, page: Page) -> PanelView {
        PanelView {
            width: self.resize.width(),
            page,
            mode: self.mode_switch.view(),
            row_motion: self.row_motion,
            sections_expanded: self.sections_expanded,
        }
    }
}

/// 渲染一帧面板所需的全部状态快照。
///
/// `Render` 里没法把 `&self` 往下传——元素闭包要 move 进 `Entity` 句柄,与 `&self`
/// 的借用冲突。于是字段原先被逐个拆出来沿三层元素工厂透传,`panel_body` 一度有
/// 7 个参数,其中 6 个只是原样转发。打成一个 Copy 快照后,加状态字段不必再改三层签名。
#[derive(Clone, Copy)]
struct PanelView {
    /// 面板展开宽度:内容按此固定宽渲染,不随开合动画缩放(外层裁切逐渐露出)。
    width: f32,
    /// 当前页,决定面板里放什么(见 [`panel_body`])。
    page: Page,
    mode: ModeView,
    row_motion: [RowMotion; PanelEntry::COUNT],
    sections_expanded: [bool; 2],
}

/// 切换器的一项:图标 + 文字,选中侧着深色。
///
/// 两项除模式/图标/文案外完全同构。抽出来不是为了省行数,是为了改样式时不会
/// 只改一侧——原先两块 36 行逐字复制,漏改一处切换器就左右不对称。
fn mode_item(
    mode: Mode,
    current: Mode,
    icon: &'static str,
    label: &'static str,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let e = entity.clone();
    // 图标与文字着同一档,一起亮灭:选中侧深字,未选侧灰字
    let fg = rgb(if mode == current {
        theme::ICON_STRONG
    } else {
        theme::PANEL_LABEL
    });
    h_flex()
        .id(match mode {
            Mode::Work => "panel-mode-work",
            Mode::Code => "panel-mode-code",
        })
        .debug_selector(move || match mode {
            Mode::Work => "panel-mode-work".into(),
            Mode::Code => "panel-mode-code".into(),
        })
        .flex_1()
        .min_w_0()
        .h_full()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .relative()
        .text_color(fg)
        .cursor_pointer()
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            e.update(cx, |panel, cx| panel.set_mode(mode, cx))
        })
        .child(Icon::empty().path(icon).size(px(icons::box_px(icon))))
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(19.))
                .font_weight(if mode == current {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .child(label),
        )
}

/// 模式切换器:中性浅槽与白色滑块,滑块跟随选中项。
/// 宽度与入口行共用 PANEL_GUTTER,不额外叠阴影。
fn mode_switcher(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let mode = v.mode;
    let current = mode.current;
    let switcher_w = v.width - 2. * PANEL_GUTTER;
    let switcher_h = 33.;
    let inset = 3.;
    let item_w = (switcher_w - 2. * inset) / 2.;

    h_flex()
        .w(px(switcher_w))
        .h(px(switcher_h))
        .flex_none()
        .mx(px(PANEL_GUTTER))
        .mt(px(16.))
        .bg(rgb(theme::SWITCH_TRACK_BG))
        .rounded(px(7.))
        .p(px(inset))
        .relative()
        .child({
            div()
                .absolute()
                .left(px(inset + mode.slider_position(1.) * item_w))
                .top(px(inset))
                .w(px(item_w))
                .h(px(switcher_h - 2. * inset))
                .bg(rgb(theme::SWITCH_SLIDER_BG))
                .rounded(px(4.))
                .border_1()
                .border_color(rgba(theme::CARD_BORDER))
                .with_animation(
                    mode.animation_id(),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    move |slider, progress| {
                        slider.left(px(inset + mode.slider_position(progress) * item_w))
                    },
                )
        })
        .child(mode_item(
            Mode::Work,
            current,
            icons::LIST_TODO,
            "Work",
            entity,
        ))
        .child(mode_item(
            Mode::Code,
            current,
            icons::MESSAGES_SQUARE,
            "Chat",
            entity,
        ))
}

/// 面板入口行(三行共用,暂无后端):同组单选——点击选中并常亮(槽底色+深字),
/// 再点别行换灯,同一时间至多一行选中。与切换器共用侧边距。
///
/// 图标形态见 [`RowIcon`]。三行的反馈规格统一为「图标动效 = 可点提示,底色 = 当前
/// 所在页」:动效一律只在 hover 时发生,选中态不改图标——两种信号各司其职、不重叠。
fn panel_entry_row(
    v: PanelView,
    mt: f32,
    entry: PanelEntry,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let selected = v.mode.selected == Some(entry);
    let icon = entry.icon();
    let e = entity.clone();
    let e2 = entity.clone();
    let row = h_flex()
        .id(entry.key())
        .w(px(v.width - 2. * PANEL_GUTTER))
        // 27 高:图标上下衬 (27-13)/2=7 为整数,行顶/图标都落整像素;
        // 行高收薄让两行的可见内容靠拢,行距 3 时图标中心距=30,与左柱同节奏
        .h(px(27.))
        .flex_none()
        // 外侧与切换器对齐,图标仍保持离面板左缘 20px。
        .mx(px(PANEL_GUTTER))
        .mt(px(mt))
        .px(px(PANEL_CONTENT_INSET - PANEL_GUTTER))
        .gap_2()
        .items_center()
        .rounded_md()
        .cursor_pointer();
    // 选中:轻冷灰底 + 深字与字重,标示当前项,常驻不随光标走;
    // 未选中:灰字,靠中性悬停底示意可点。
    // 三档底色的取值与 Δ 关系见 theme.rs 的「会话面板行三档反馈底色」。
    let row = if selected {
        row.bg(rgb(theme::ROW_BG_SELECTED))
            .text_color(rgb(theme::ICON_STRONG))
    } else {
        row.text_color(rgb(theme::TEXT_MUTED))
            // 悬停与新纸面同为中性灰,不再掺暖黄色。
            .hover(|s| {
                s.bg(rgb(theme::ROW_BG_HOVER))
                    .text_color(rgb(theme::ICON_STRONG))
            })
            // 按压瞬间再深一档:点击有落点感,松手即转选中态
            .active(|s| s.bg(rgb(theme::ROW_BG_ACTIVE)))
    };
    // 统一用 on_hover 点火(CSS group_hover 既重放不了 Rust Animation,也没法
    // 自己熄灯);只管进入,熄灯由 play_row_motion 里的定时器负责——见该方法注释。
    let row = row.on_hover(move |hovering, _, cx| {
        if *hovering {
            e2.update(cx, |p, cx| p.play_row_motion(entry, cx));
        }
    });
    row.on_click(move |_, _, cx| e.update(cx, |p, cx| p.select_entry(entry, cx)))
        // 13px 图标盒与 17px 文字行盒直接居中。12px 中文下实测四行图标墨迹
        // 原先都比文字低 1px,因此不再给图标额外下移;动画只作用于图标内部图层。
        .child(row_icon(entry.key(), icon, v.row_motion[entry.idx()]))
        // 文字 12px 而不是 13:Lucide 四周留 1 格白,13 盒里图形只有约 12px、扁图标更小,
        // 13px 中文撑满整格,并排看文字压过图标(2026-09-22 用户反馈「文字比图标大」;
        // 放大图标到 15 的方案没选)。行高钉 17,不取 18:27px 行里偶数行盒居中落半像素
        // ((27-18)/2 = 4.5),整行文字发虚、与图标错半格;奇数才落整,与「11px 字钉 17」同理。
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(17.))
                .font_weight(if selected {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .child(entry.label()),
        )
}

/// 列表区的一个分组:小号实字标题 + 可读的次级空态。
///
/// 文字左缘 20px,与入口行**图标**同列——工作区/会话条目是与入口行并列的另一组,
/// 不是它们的子项,不缩进到入口行文字那一列(窄面板也省不起那 21px)。
/// 标题文字与箭头共用连续点击区域,右侧操作按钮独立;不需要底色矩形。
/// 灰纸上的空态与白色输入卡占位符分档,避免状态文字在灰底上过淡。
/// 分组之间不画分隔线(与「面板和纸靠色差分界」同规矩)。
fn list_section(
    section: ListSection,
    expanded: bool,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let root = v_flex()
        .w_full()
        .flex_none()
        .mt(px(24.))
        .px(px(PANEL_CONTENT_INSET))
        .gap(px(12.))
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::PANEL_LABEL))
                .child(section_header(section, expanded, entity)),
        );
    // 空态卸载后 gap 也随之消失,后面的分组自然上移。
    if expanded {
        root.child(
            div()
                .debug_selector(move || format!("{}-empty", section.key()))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                .child(section.empty()),
        )
    } else {
        root
    }
}

/// 显隐由标题行控制,悬停加深只作用于鼠标下的这一枚。
fn section_action_icon(path: &'static str) -> Stateful<Div> {
    div()
        .id(path)
        .group(path)
        // 分组操作共用 17px 命中盒,换图标时保持中心和间距一致。
        .size(px(icons::box_px(icons::PLUS)))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        // 常态保留加号的分量校正;悬停恢复不透明,达到左栏相同的加深色。
        .opacity(if path == icons::PLUS { 0.85 } else { 1. })
        .hover(|s| s.text_color(rgb(hover_ink())).opacity(1.))
        // 直接在绘制时取悬停色,避免刚从隐藏转显示时 Icon 提前捕获了常态色。
        .child(
            svg()
                .path(path)
                .size(px(icons::box_px(path)))
                .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                .group_hover(path, |s| s.text_color(rgb(hover_ink()))),
        )
}

fn section_header(
    section: ListSection,
    expanded: bool,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    // 最近保留静态新建图标;仅工作区加号接入已有的文件夹选择流程。
    let create = section_action_icon(match section {
        ListSection::Workspace => icons::PLUS,
        ListSection::Recent => icons::SQUARE_PEN,
    })
    .debug_selector(move || format!("{}-create", section.key()))
    .when(matches!(section, ListSection::Workspace), |icon| {
        let entity = entity.clone();
        icon.on_click(move |_, window, cx| {
            let project = entity.read(cx).project.clone();
            project.update(cx, |project, cx| project.pick(window, cx));
        })
    });
    let e = entity.clone();
    let toggle = h_flex()
        .id(section.key())
        .debug_selector(move || format!("{}-toggle", section.key()))
        // 填满标题右侧空白,操作按钮仍在独立的兄弟元素内。
        .flex_1()
        .h(px(18.))
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .on_click(move |_, _, cx| e.update(cx, |panel, cx| panel.toggle_section(section, cx)))
        .child(
            div()
                .debug_selector(move || format!("{}-label", section.key()))
                .child(section.label()),
        )
        .child(
            div()
                .debug_selector(move || format!("{}-chevron", section.key()))
                .size(px(icons::box_px(icons::CHEVRON_DOWN)))
                .flex_none()
                // 展开时只在标题行悬停显示;收起时常显,隐藏仍保留占位。
                .when(expanded, |el| {
                    el.invisible().group_hover(section.key(), |s| s.visible())
                })
                .child(
                    Icon::empty()
                        .path(icons::CHEVRON_DOWN)
                        .size(px(icons::box_px(icons::CHEVRON_DOWN)))
                        // 中文字形中心略低于行盒中心,只下移绘制层,保持命中盒居中。
                        .relative()
                        .top(px(1.))
                        // 展开向下,收起向右;仅翻转方向,不增加开合动画。
                        .transform(Transformation::rotate(percentage(if expanded {
                            0.
                        } else {
                            0.75
                        }))),
                ),
        );
    h_flex()
        .id((section.key(), 0_usize))
        .group(section.key())
        .w_full()
        .items_center()
        .justify_between()
        .child(toggle)
        .child(
            // 隐藏时保留位置,悬停只改变可见性,不挤动标题或下方空态。
            div()
                .debug_selector(move || format!("{}-actions", section.key()))
                .flex()
                .items_center()
                .flex_none()
                .gap(px(10.))
                // 18px 行盒内的奇数图标吸附后偏上 1px,补齐中文字形的视觉中心。
                .relative()
                .top(px(1.))
                .text_color(rgb(theme::PANEL_EMPTY_TEXT))
                .invisible()
                .group_hover(section.key(), |s| s.visible())
                .child(section_action_icon(icons::ELLIPSIS))
                .child(create),
        )
}

/// 入口行组:遍历 [`PanelEntry::ALL`],用 [`PanelEntry::visible_in`] 过滤本模式该排哪几行。
///
/// Work 四行(新建聊天 / 归档 / 定时任务 / 扩展);Chat 三行(新建聊天 / 归档 / 扩展)。
/// 图标规格与文案都向 entry 自己要(`icon()` / `label()`),这里不再
/// 复述一遍——**曾经这里另写了一份 `match v.mode`,与有测试守着的 `visible_in` 各说
/// 一套,而决定屏上内容的是这里那份**(2026-08-26 收口)。
/// 切模式时选中态的回落见 [`SidebarPanel::set_mode`]。
fn entry_rows(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let mut rows = v_flex().w_full().flex_none();
    let mut first = true;
    for entry in PanelEntry::ALL {
        if !entry.visible_in(v.mode.current) {
            continue;
        }
        // 首行 mt12,与切换器拉开一档;
        // 其余行距 3 让图标中心距 =30,与左柱的 17px gap 同节奏,各行顺次往下排。
        // 取「首个可见行」而非「首个变体」——Chat 模式跳过定时任务,
        // 隐藏行不占位,间距不该跟着漏。
        let mt = if first { 12. } else { 3. };
        first = false;
        rows = rows.child(panel_entry_row(v, mt, entry, entity));
    }
    rows
}

/// 面板内容(固定 width 宽):壳三页共用,里面放什么按页取。
/// 面板与右侧 content 靠色差分界,不画竖线。
/// 动画期间由外层裁切逐渐露出,内容不随宽度缩放。
///
/// **穷尽 match 而不是 `if page == Chat`**:加页时编译器会在这里点一次「这一页
/// 面板里放什么」,`if` 的 else 会静默把新页给成空板。工作台与知识库当前就是空板
/// (2026-09-01 用户定的起点)——那两页的面板还没设计,先不摆占位内容。
///
/// 这与图层2 白纸那边的 match(`app.rs`)是**两个决定**,当前答案相同只是巧合:
/// 一页的纸与它的面板会各自演化,不该合成一个「这一页有没有内容」的谓词。
fn panel_body(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let body = v_flex().w(px(v.width)).h_full().flex_none();
    match v.page {
        Page::Chat => body
            .child(mode_switcher(v, entity))
            .child(entry_rows(v, entity))
            // 列表区:两组在 Work/Chat 模式下共用标题、空态文案与组内间距。
            // 暂无后端,只出空态文案;有数据时的条目排布等接上数据再定。
            .child(
                v_flex()
                    .flex_1()
                    .w_full()
                    .child(list_section(
                        ListSection::Workspace,
                        v.sections_expanded[ListSection::Workspace.idx()],
                        entity,
                    ))
                    .child(list_section(
                        ListSection::Recent,
                        v.sections_expanded[ListSection::Recent.idx()],
                        entity,
                    )),
            ),
        Page::Workbench | Page::Library => body,
    }
}

impl Render for SidebarPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        // 先把当前页读出来:下面的闭包只拿得到 `&Self`,读 router 要 `&App`。
        // 这次 `read` 也是重绘的接线——窗口渲染时读过的 entity 会被登记,
        // `Router::go_to` 的 notify 据此让整窗失效(机制同 `project::Project`)。
        let page = self.router.read(cx).current();
        let now = cx.background_executor().now();
        reveal::render(self, now, |panel| {
            // 透明裁切容器,底色来自整张中间纸；实时宽度与动画由 RevealSpec 接管。
            div()
                .debug_selector(|| "sidepanel".into())
                .h_full()
                .flex_none()
                .overflow_hidden()
                .child(panel_body(panel.view(page), &entity))
                // 拖拽柄只负责开始一轮;余下的移动与松手交给挂在持久宿主上的
                // `drag_session::track_resize`(柄会随面板收起卸载,挂自己身上就收不到松手)。
                .child(drag_session::resize_handle(
                    "sidepanel-resize-handle",
                    ResizeEdge::Right,
                    &entity,
                    |panel, _| panel.resize.begin(),
                ))
        })
    }
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:`use super::*` 会把 gpui 的巨型泛型元素类型一并导入,
    // 撑爆 #[test] 宏展开的递归限制(本文件是元素工厂,几乎全是泛型)。
    use super::{Mode, PanelEntry};

    /// 每个入口在**至少一个**模式下可见:某行若两个模式都不出现,它就永远进不了
    /// 界面,而回落规则会把选中态推给它 —— `visible_in` 加分支时这条会先红。
    #[test]
    fn every_entry_is_reachable_in_some_mode() {
        for entry in PanelEntry::ALL {
            assert!(
                entry.visible_in(Mode::Work) || entry.visible_in(Mode::Code),
                "{entry:?} 在两个模式下都不可见,永远进不了界面"
            );
        }
    }

    /// 回落目标本身必须在任意模式下都可见,否则回落等于把选中态扔进虚空。
    #[test]
    fn the_fallback_target_is_always_visible() {
        assert!(PanelEntry::NewTask.visible_in(Mode::Work));
        assert!(PanelEntry::NewTask.visible_in(Mode::Code));
    }

    /// `ALL` 是数组字面量,加变体时编译器**不会**点它;而漏一个的后果不显眼:
    /// 那行直接不出现在界面上。同时钉住 `idx` 是到 `0..COUNT` 的双射——两个变体
    /// 返回同一个下标会静默共用 `row_motion` 槽位,悬停一行另一行跟着动。
    #[test]
    fn idx_is_a_bijection_over_all_entries() {
        assert_eq!(
            PanelEntry::ALL.len(),
            PanelEntry::COUNT,
            "ALL 与 COUNT 不一致:加变体时两处要一起改"
        );
        let mut seen = [false; PanelEntry::COUNT];
        for entry in PanelEntry::ALL {
            let i = entry.idx();
            assert!(
                i < PanelEntry::COUNT,
                "{entry:?} 的 idx={i} 越出 row_motion 数组"
            );
            assert!(!seen[i], "idx={i} 被两个变体共用,会串 row_motion 槽位");
            seen[i] = true;
        }
        assert!(
            seen.iter().all(|&s| s),
            "有下标没人占,说明 ALL 漏了变体:{seen:?}"
        );
    }

    /// 每个模式该排哪几行、什么顺序。
    ///
    /// 这条**在 2026-08-26 之前写不出来**:那时渲染侧另有一份 `match mode` 决定
    /// 实际排布,测 `visible_in` 测不到屏上内容。现在 `entry_rows` 就是
    /// 「遍历 ALL、按 visible_in 过滤」,所以这条钉的是真正渲染的那个集合与顺序。
    #[test]
    fn each_mode_shows_the_expected_rows_in_order() {
        let visible = |mode| {
            PanelEntry::ALL
                .into_iter()
                .filter(|e| e.visible_in(mode))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            visible(Mode::Work),
            vec![
                PanelEntry::NewTask,
                PanelEntry::Archive,
                PanelEntry::Schedule,
                PanelEntry::Extensions,
            ],
            "Work 应是四行,且按 idx 顺序"
        );
        assert_eq!(
            visible(Mode::Code),
            vec![
                PanelEntry::NewTask,
                PanelEntry::Archive,
                PanelEntry::Extensions,
            ],
            "Chat 显示新建聊天、归档与扩展三行"
        );
    }

    /// 每行的元素 id 必须互不相同:同 id 会让 hover 态与图标动画进度串台。
    #[test]
    fn entry_keys_are_distinct() {
        let keys: Vec<_> = PanelEntry::ALL.into_iter().map(|e| e.key()).collect();
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b, "两行共用元素 id {a},hover 与动画进度会串台");
            }
        }
    }
}
