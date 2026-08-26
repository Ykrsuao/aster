use std::time::Duration;

use gpui::*;
use gpui_component::{h_flex, v_flex, Icon};

use crate::resize_drag::ResizeDrag;
use crate::reveal::{collapse_and_unmount, HasReveal, RevealState};
use crate::row_icon::{row_icon, Motion, RowIcon, RowMotion};
use crate::theme;

/// 面板展开宽度(初始值;2026-07-23 240→280)。用户拖右缘可改,范围见
/// `resize_drag::{MIN_W, MAX_W}`。
const PANEL_W: f32 = 280.;
/// 右缘拖拽柄热区宽度(透明,只改光标、不画线——面板与纸靠色差分界)。
const HANDLE_W: f32 = 8.;

/// 右缘拖拽的拖拽值标记:渲染为 Empty(无拖影),只在 drag session 里做类型匹配。
struct PanelResizeDrag;

impl Render for PanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// 模式选择:Cowork(协作) / Code(编码)。
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Cowork,
    Code,
}

impl Mode {
    /// 切换器里本模式对应的滑块位置(0=左半区,1=右半区)。
    /// 用 match 而非 `== Cowork` 的二元判断:加第三个模式时编译器会点出这里,
    /// 不会静默把新模式映射到右半区。
    fn slider_pos(self) -> f32 {
        match self {
            Self::Cowork => 0.,
            Self::Code => 1.,
        }
    }
}

/// 面板入口行标识:同组单选,同一时间至多一行选中。
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum PanelEntry {
    NewTask,
    Project,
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
        Self::Project,
        Self::Schedule,
        Self::Extensions,
    ];

    /// 行序,用作 [`SidebarPanel::row_motion`] 的下标。
    fn idx(self) -> usize {
        match self {
            Self::NewTask => 0,
            Self::Project => 1,
            Self::Schedule => 2,
            Self::Extensions => 3,
        }
    }

    /// 元素 id 与动画 id 的稳定标识。不拿中文 label 当 id——改文案等于换掉元素
    /// 身份,hover 态与动画进度会被连带重置。
    fn key(self) -> &'static str {
        match self {
            Self::NewTask => "panel-entry-new-task",
            Self::Project => "panel-entry-project",
            Self::Schedule => "panel-entry-schedule",
            Self::Extensions => "panel-entry-extensions",
        }
    }

    /// 本入口在给定模式下是否出现:Code 模式不带项目管理与调度入口。
    /// 兼作切模式时选中态是否需要回落的判据(见 [`entry_after_mode_change`])。
    ///
    /// **这是「哪几行出现」的唯一判据**——渲染侧 [`entry_rows`] 直接拿它过滤。
    /// 曾经渲染那边另写了一遍 `match mode`,于是有测试守着的谓词并不是决定屏上
    /// 内容的那个谓词(2026-08-26 收口)。
    fn visible_in(self, mode: Mode) -> bool {
        match self {
            Self::Project | Self::Schedule => mode == Mode::Cowork,
            Self::NewTask | Self::Extensions => true,
        }
    }

    /// 本行的图标规格(编译期常量;每帧在变的播放状态是另一回事,见 [`RowMotion`])。
    /// 13px 下的取舍记在 [`RowIcon`] 各变体的注释里,动之前先读。
    fn icon(self) -> RowIcon {
        match self {
            // hover 时笔沿 45° 落笔再抬回(方框静止,只动笔身)
            Self::NewTask => RowIcon::Layered {
                still: "icons/square-pen-box.svg",
                moving: "icons/square-pen-nib.svg",
                motion: Motion::Dip,
            },
            // hover 时 folder 掀盖成 folder-open,保持一段后自动合回
            Self::Project => RowIcon::Swap {
                idle: "icons/folder.svg",
                hover: "icons/folder-open.svg",
            },
            // hover 时指针顺时针转一圈(表盘静止、只转指针,保住圆环清晰度)
            Self::Schedule => RowIcon::Layered {
                still: "icons/clock-dial.svg",
                moving: "icons/clock-hands.svg",
                motion: Motion::Spin,
            },
            // hover 时上方三角形轻抬再落回,方块与圆环静止以免直边发虚
            Self::Extensions => RowIcon::Layered {
                still: "icons/shapes.svg",
                moving: "icons/shapes-tri.svg",
                motion: Motion::Lift,
            },
        }
    }

    /// 本行在给定模式下的文案。
    ///
    /// 「新建任务」在 Code 模式叫「新建会话」:**改 label 而不新增变体**——两种模式下
    /// 它是同一个入口(同图标、同落笔动效、选中态跨模式保持),只有叫法随模式变。
    fn label(self, mode: Mode) -> &'static str {
        match self {
            Self::NewTask => match mode {
                Mode::Cowork => "新建任务",
                Mode::Code => "新建会话",
            },
            Self::Project => "项目",
            Self::Schedule => "定时任务",
            Self::Extensions => "扩展",
        }
    }
}

/// 切模式后的选中行:原行在新模式仍可见就留着,不可见则回落到「新建」行。
///
/// 不回落的话,在 Cowork 选中「项目」再切去 Code,那一行随之卸载,整个面板
/// 一处高亮都没有,读不出当前所在页。
///
/// 抽成纯函数是为了能单测——规则本身跟 gpui 无关,而 [`SidebarPanel::set_mode`]
/// 要 `Context`,连着写就一行测试也落不了地(同 `edge_gesture.rs` 的抽法)。
fn entry_after_mode_change(selected: Option<PanelEntry>, mode: Mode) -> Option<PanelEntry> {
    match selected {
        Some(entry) if !entry.visible_in(mode) => Some(PanelEntry::NewTask),
        unchanged => unchanged,
    }
}

/// 会话列表面板(图层2"纸"上的真实面板,非三栏那种透明垫片):
/// 由底栏 panel-left 点击开合,展开时宽 0→280 把主区 content 往右挤,
/// 自带底色 + 发丝右边框(结构面板,非 chrome 上的浮起小控件)。
/// 内容:顶部模式切换器(Cowork/Code)+ 空列表区(暂无后端,不放假数据)。
pub struct SidebarPanel {
    reveal: RevealState,
    /// 展开宽度 + 右缘拖拽的锚点。收回后再展开保持用户拖出的值。
    /// 规则(首个事件只记锚、clamp 不棘轮)在 [`ResizeDrag`] 里,连带测试。
    resize: ResizeDrag,
    /// 当前选中模式。
    mode: Mode,
    /// 入口行单选态:点击选中并常亮,再点别行则换灯。
    /// 默认选中「新建任务」——当前主区(输入卡页)即新建任务页,选中态反映所在页。
    selected_entry: Option<PanelEntry>,
    /// 模式切换计数器:每次切换模式时自增,驱动滑块动画重放。
    mode_epoch: usize,
    /// 滑块动画起点(0=Cowork 位,1=Code 位):切换时记下旧位置,从旧位滑到新位。
    slider_from: f32,
    /// 各入口行的图标动效状态,下标 = [`PanelEntry::idx`]。
    /// 悬停点起、定时器熄灭,不在鼠标离开时熄——见 [`SidebarPanel::play_row_motion`]。
    row_motion: [RowMotion; PanelEntry::COUNT],
}

impl HasReveal for SidebarPanel {
    fn reveal(&mut self) -> &mut RevealState {
        &mut self.reveal
    }
}

impl SidebarPanel {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealState::open(),
            resize: ResizeDrag::new(PANEL_W),
            mode: Mode::Cowork,
            selected_entry: Some(PanelEntry::NewTask),
            mode_epoch: 0,
            slider_from: 0.,
            row_motion: [RowMotion::default(); PanelEntry::COUNT],
        }
    }

    /// 是否处于展开态(供底栏图标点亮 active 用)。
    pub fn is_open(&self) -> bool {
        self.reveal.is_open()
    }

    /// 点击开关:开则收、收则开(从当前屏上尺寸续走,不闪跳)。
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        if self.reveal.is_open() {
            self.collapse(cx);
        } else {
            self.expand(cx);
        }
    }

    fn expand(&mut self, cx: &mut Context<Self>) {
        if self.reveal.expand(self.resize.width()) {
            // 外层 reveal 的 epoch 变了,滑块动画状态随祖先 id 重置、会重放一遍:
            // 把起点对齐到当前模式的位置,from==to 动画自然静止,重开面板不闪滑
            self.slider_from = self.mode.slider_pos();
            cx.notify();
        }
    }

    fn collapse(&mut self, cx: &mut Context<Self>) {
        // 收回 + 延迟卸载与三条边垫片同一条路径(见 reveal::collapse_and_unmount)
        let open_w = self.resize.width();
        collapse_and_unmount(self, open_w, cx);
    }

    /// 切换模式:滑块从旧位续走,并把在新模式里不存在的选中态收回「新建」行
    /// (回落规则与理由见 [`entry_after_mode_change`])。
    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        // 滑块起点取**旧**模式的位置,从旧位滑到新位,不从端点重放
        self.slider_from = self.mode.slider_pos();
        self.mode = mode;
        self.mode_epoch += 1;
        self.selected_entry = entry_after_mode_change(self.selected_entry, mode);
        cx.notify();
    }

    /// 入口行图标的一次性动效:悬停进入时点起,`hold_ms` 后由定时器熄灭。
    /// 时长由图标形态自己给(见 [`RowIcon::hold_ms`]),位移动效与换枚同一条熄灯路径。
    ///
    /// 熄灯交给定时器而不是 hover 的 false 边沿,解决两件事:
    /// - 半程撤走鼠标,原先立刻切回静止分支,动层从当前位置瞬跳回原位;
    ///   改成让它自然播完(三种 Motion 都以原位收尾),收尾无跳变。
    /// - 面板收回时整行卸载,hover 的 false 边沿再也发不出来,状态会永久卡在 true,
    ///   重开面板后首次悬停不动(得先移出行一次才恢复);定时器不依赖 hover 事件。
    ///
    /// 播放中再次进入直接返回:不重放,避免半程跳回起点的抽搐。
    fn play_row_motion(&mut self, entry: PanelEntry, hold_ms: u64, cx: &mut Context<Self>) {
        let i = entry.idx();
        if self.row_motion[i].playing {
            return;
        }
        let epoch = self.row_motion[i].epoch + 1;
        self.row_motion[i] = RowMotion {
            playing: true,
            epoch,
        };
        cx.notify();
        // 比动画多 20ms:确保熄灯落在最后一帧之后,不切掉收尾
        let wait = hold_ms + 20;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(wait))
                .await;
            this.update(cx, |panel, cx| {
                // epoch 不匹配说明期间又起了新一轮,本定时器作废(与 collapse 同式)
                if panel.row_motion[i].epoch == epoch {
                    panel.row_motion[i].playing = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 取一帧渲染用的状态快照,见 [`PanelView`]。
    fn view(&self) -> PanelView {
        PanelView {
            width: self.resize.width(),
            mode: self.mode,
            mode_epoch: self.mode_epoch,
            slider_from: self.slider_from,
            selected: self.selected_entry,
            row_motion: self.row_motion,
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
    mode: Mode,
    mode_epoch: usize,
    slider_from: f32,
    selected: Option<PanelEntry>,
    row_motion: [RowMotion; PanelEntry::COUNT],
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
        theme::TEXT_MUTED
    });
    h_flex()
        .flex_1()
        .h_full()
        .items_center()
        .justify_center()
        .gap_2()
        .relative()
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            e.update(cx, |panel, cx| panel.set_mode(mode, cx))
        })
        .child(Icon::empty().path(icon).size_3().text_color(fg))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(fg)
                .child(label),
        )
}

/// 模式切换器:顶部长矩形容器,左侧 users+Cowork,右侧 code+Code,滑块跟随选中项。
/// 宽度跟随面板宽度,左右各留 8px 边距。
fn mode_switcher(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let current = v.mode;
    let switcher_w = v.width - 16.; // 减去左右各 8px 边距
    let switcher_h = 36.;
    let item_w = (switcher_w - 8.) / 2.; // 4px 内衬后的半区宽,滑块正好盖满一个半区

    h_flex()
        .w(px(switcher_w))
        .h(px(switcher_h))
        .flex_none()
        .mx(px(8.))
        .mt(px(16.))
        .bg(rgb(theme::SWITCH_TRACK_BG))
        .rounded_lg()
        .p(px(4.))
        .relative()
        .child({
            // 滑块:绝对定位,从旧位(slider_from)滑到选中项位置,不从端点重放。
            // mode_epoch 必须放在**动画 id** 里:gpui 按动画元素自身的 id 存进度,
            // oneshot 播完即停;id 不变就永不重放(挂在内层 div id 上无效)。
            let to = current.slider_pos();
            let from = v.slider_from;
            div()
                .absolute()
                .left(px(4. + to * item_w))
                .top(px(4.))
                .w(px(item_w))
                .h(px(switcher_h - 8.))
                .bg(rgb(theme::SWITCH_SLIDER_BG))
                .rounded_md()
                .shadow_sm()
                .with_animation(
                    ("mode-switcher-slide", v.mode_epoch),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    move |s, delta| s.left(px(4. + (from + (to - from) * delta) * item_w)),
                )
        })
        .child(mode_item(
            Mode::Cowork,
            current,
            "icons/list-todo.svg",
            "Cowork",
            entity,
        ))
        .child(mode_item(
            Mode::Code,
            current,
            "icons/code-xml.svg",
            "Code",
            entity,
        ))
}

/// 面板入口行(三行共用,暂无后端):同组单选——点击选中并常亮(槽底色+深字),
/// 再点别行换灯,同一时间至多一行选中。与切换器同 8px 侧边距。
///
/// 图标形态见 [`RowIcon`]。三行的反馈规格统一为「图标动效 = 可点提示,底色 = 当前
/// 所在页」:动效一律只在 hover 时发生,选中态不改图标——两种信号各司其职、不重叠。
fn panel_entry_row(
    v: PanelView,
    mt: f32,
    entry: PanelEntry,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let selected = v.selected == Some(entry);
    let icon = entry.icon();
    let e = entity.clone();
    let e2 = entity.clone();
    let row = h_flex()
        .id(entry.key())
        .w(px(v.width - 16.))
        // 27 高:图标上下衬 (27-13)/2=7 为整数,行顶/图标都落整像素;
        // 行高收薄让两行的可见内容靠拢,行距 3 时图标中心距=30,与左柱同节奏
        .h(px(27.))
        .flex_none()
        // 与顶部切换器同 8px 侧边距,行内再衬 12:图标离面板左缘 20px
        .mx(px(8.))
        .mt(px(mt))
        .px(px(12.))
        .gap_2()
        .items_center()
        .rounded_md()
        .cursor_pointer();
    // 选中:常亮冷灰底 + 深字,标示当前所在页,常驻不随光标走;
    // 未选中:灰字,靠下面统一的悬停暖底示意可点。
    // 三档底色的取值与 Δ 关系见 theme.rs 的「会话面板行三档反馈底色」。
    let row = if selected {
        row.bg(rgb(theme::ROW_BG_SELECTED))
            .text_color(rgb(theme::ICON_STRONG))
    } else {
        row.text_color(rgb(theme::TEXT_MUTED))
            // 悬停底色属于「纸」而非泛蓝,与暖调面板同温;深字辅助分辨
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
            e2.update(cx, |p, cx| p.play_row_motion(entry, icon.hold_ms(), cx));
        }
    });
    row.on_click(move |_, _, cx| {
        e.update(cx, |p, cx| {
            if p.selected_entry != Some(entry) {
                p.selected_entry = Some(entry);
                cx.notify();
            }
        })
    })
    // 图标 13px 与左柱同规格;下移 1px 光学补正——与输入卡项目托盘同款:
    // 图标盒/文字行盒各自几何居中后中文字形偏上,压 1px 才与文字视觉同线
    .child(
        div()
            .relative()
            .top(px(1.))
            .flex_none()
            .child(row_icon(entry.key(), icon, v.row_motion[entry.idx()])),
    )
    .child(div().text_size(px(13.)).child(entry.label(v.mode)))
}

/// 列表区的一个分组:深色实字标题 + 浅灰空态文案。
///
/// 文字左缘 20px,与入口行**图标**同列——项目/会话条目是与入口行并列的另一组,
/// 不是它们的子项,不缩进到入口行文字那一列(280 宽的窄柱也省不起那 21px)。
/// 标题不可点、不需要底色矩形,所以直接 px(20),不走入口行 mx8+px12 的分离。
///
/// 标题色 2026-08-16 由 ICON_STRONG 改 TEXT_MUTED(用户要求:面板文字色统一,
/// 标题与入口行同色,分层只靠 MEDIUM 字重与留白);空态文案取 TEXT_PLACEHOLDER
/// (与输入卡占位符同值)——「此处暂无内容」语义,刻意比正文浅一档。
/// 分组之间不画分隔线(与「面板和纸靠色差分界」同规矩)。
fn list_section(title: &'static str, empty: &'static str, mt: f32) -> impl IntoElement {
    v_flex()
        .w_full()
        .flex_none()
        .mt(px(mt))
        .px(px(20.))
        .gap(px(10.))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(theme::TEXT_MUTED))
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(theme::TEXT_PLACEHOLDER))
                .child(empty),
        )
}

/// 入口行组:遍历 [`PanelEntry::ALL`],用 [`PanelEntry::visible_in`] 过滤本模式该排哪几行。
///
/// Cowork 四行(新建任务 / 项目 / 定时任务 / 扩展);Code 两行——编码模式不带项目管理
/// 与调度入口。图标规格与文案都向 entry 自己要(`icon()` / `label(mode)`),这里不再
/// 复述一遍——**曾经这里另写了一份 `match v.mode`,与有测试守着的 `visible_in` 各说
/// 一套,而决定屏上内容的是这里那份**(2026-08-26 收口)。
/// 切模式时选中态的回落见 [`SidebarPanel::set_mode`]。
fn entry_rows(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let mut rows = v_flex().w_full().flex_none();
    let mut first = true;
    for entry in PanelEntry::ALL {
        if !entry.visible_in(v.mode) {
            continue;
        }
        // 首行 mt12:行顶 y=64、图标 y 72..85(含 +1 光学补正,见 panel_entry_row);
        // 其余行距 3 让图标中心距 =30,与左柱的 17px gap 同节奏,各行顺次往下排。
        // 取「首个可见行」而非「首个变体」——Code 模式下 NewTask 之后直接接扩展行,
        // 中间那两行不占位,间距不该跟着漏。
        let mt = if first { 12. } else { 3. };
        first = false;
        rows = rows.child(panel_entry_row(v, mt, entry, entity));
    }
    rows
}

/// 面板内容(固定 width 宽):顶部模式切换器 + 列表区。
/// 面板与右侧 content 靠色差分界,不画竖线。
/// 动画期间由外层裁切逐渐露出,内容不随宽度缩放。
fn panel_body(v: PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    v_flex()
        .w(px(v.width))
        .h_full()
        .flex_none()
        .bg(rgb(theme::PANEL_SIDE_BG))
        .child(mode_switcher(v, entity))
        .child(entry_rows(v, entity))
        // 列表区:两组两个模式都有,只有「最近」的空态文案随模式变——
        // Code 模式里躺的是会话而非任务(「新建任务」在那边叫「新建会话」)。
        // 暂无后端,只出空态文案;有数据时的条目排布等接上数据再定。
        .child(
            v_flex()
                .flex_1()
                .w_full()
                .child(list_section("项目", "没有项目", 24.))
                .child(list_section(
                    "最近",
                    match v.mode {
                        Mode::Cowork => "无任务",
                        Mode::Code => "无会话",
                    },
                    22.,
                )),
        )
}

impl Render for SidebarPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(animation) = self.reveal.animation() else {
            // 隐藏态:完全不渲染
            return div().into_any_element();
        };
        // 右缘拖拽柄:on_drag 记起点(渲染 Empty 无拖影),on_drag_move 全局跟手
        // (GPUI drag session 内 mouse move 走 capture 广播,鼠标拖出柄外不丢)。
        let entity = cx.entity();
        let make_handle = || {
            let p1 = entity.clone();
            let p2 = entity.clone();
            div()
                .id("sidepanel-resize-handle")
                .absolute()
                .right_0()
                .top_0()
                .h_full()
                .w(px(HANDLE_W))
                .cursor_col_resize()
                .occlude()
                .on_drag(PanelResizeDrag, move |_v, _offset, _window, cx| {
                    // 新一轮拖拽:清锚。为什么锚点只能由首个 drag_move 自己记、
                    // 以及为什么不在拖拽结束时清,见 ResizeDrag::begin / move_to。
                    p1.update(cx, |p, _| p.resize.begin());
                    cx.new(|_| PanelResizeDrag)
                })
                .on_drag_move::<PanelResizeDrag>(move |e, _window, cx| {
                    p2.update(cx, |p, cx| {
                        if p.resize.move_to(f32::from(e.event.position.x)) {
                            cx.notify();
                        }
                    })
                })
        };
        // 外层裁切包装:做宽度动画把面板露出/盖回;内容固定 self.width 宽不缩放。
        let open_w = self.resize.width();
        let view = self.view();
        // child 需在 animate 之前挂上(AnimationElement 不再暴露 .child)。
        // 开合共用一条插值(见 RevealAnimation::size_at):中途反向时从当前宽度
        // 续走,不从端点重放闪跳。id 拼装、时长与缓动都在 animate 里。
        animation
            .animate(
                div()
                    .h_full()
                    .flex_none()
                    .overflow_hidden()
                    .child(panel_body(view, &entity))
                    .child(make_handle()),
                "sidepanel-reveal",
                open_w,
                |wrap, width| wrap.w(width),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:`use super::*` 会把 gpui 的巨型泛型元素类型一并导入,
    // 撑爆 #[test] 宏展开的递归限制(本文件是元素工厂,几乎全是泛型)。
    use super::{entry_after_mode_change, Mode, PanelEntry};

    /// 切到 Code 时,只在 Cowork 出现的行要把选中态交还给「新建」行——否则那行
    /// 随之卸载,整个面板一处高亮都没有,读不出当前所在页。
    #[test]
    fn selection_falls_back_when_the_row_leaves_the_new_mode() {
        for gone in [PanelEntry::Project, PanelEntry::Schedule] {
            assert_eq!(
                entry_after_mode_change(Some(gone), Mode::Code),
                Some(PanelEntry::NewTask)
            );
        }
    }

    /// 两个模式都有的行不该被回落——切模式时选中态跨模式保持。
    #[test]
    fn selection_survives_when_the_row_exists_in_both_modes() {
        for kept in [PanelEntry::NewTask, PanelEntry::Extensions] {
            for mode in [Mode::Cowork, Mode::Code] {
                assert_eq!(entry_after_mode_change(Some(kept), mode), Some(kept));
            }
        }
    }

    /// 切回 Cowork 时那两行重新出现,但选中态已经在上一步交给「新建」了,
    /// 不该凭空还原——回落是单向的。
    #[test]
    fn falling_back_is_not_undone_by_switching_back() {
        let after_code = entry_after_mode_change(Some(PanelEntry::Project), Mode::Code);
        assert_eq!(
            entry_after_mode_change(after_code, Mode::Cowork),
            Some(PanelEntry::NewTask)
        );
    }

    /// 没有选中行时不该凭空点亮一行。
    #[test]
    fn no_selection_stays_empty() {
        assert_eq!(entry_after_mode_change(None, Mode::Code), None);
        assert_eq!(entry_after_mode_change(None, Mode::Cowork), None);
    }

    /// 每个入口在**至少一个**模式下可见:某行若两个模式都不出现,它就永远进不了
    /// 界面,而回落规则会把选中态推给它 —— `visible_in` 加分支时这条会先红。
    #[test]
    fn every_entry_is_reachable_in_some_mode() {
        for entry in PanelEntry::ALL {
            assert!(
                entry.visible_in(Mode::Cowork) || entry.visible_in(Mode::Code),
                "{entry:?} 在两个模式下都不可见,永远进不了界面"
            );
        }
    }

    /// 回落目标本身必须在任意模式下都可见,否则回落等于把选中态扔进虚空。
    #[test]
    fn the_fallback_target_is_always_visible() {
        assert!(PanelEntry::NewTask.visible_in(Mode::Cowork));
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
            visible(Mode::Cowork),
            vec![
                PanelEntry::NewTask,
                PanelEntry::Project,
                PanelEntry::Schedule,
                PanelEntry::Extensions,
            ],
            "Cowork 应是四行,且按 idx 顺序"
        );
        assert_eq!(
            visible(Mode::Code),
            vec![PanelEntry::NewTask, PanelEntry::Extensions],
            "Code 只留新建与扩展两行"
        );
    }

    /// 「新建」行的文案随模式变(Cowork 任务 / Code 会话),其余行不变——
    /// 这是「改 label 而不新增变体」那条决定的落点。
    #[test]
    fn only_the_new_entry_is_relabelled_per_mode() {
        assert_eq!(PanelEntry::NewTask.label(Mode::Cowork), "新建任务");
        assert_eq!(PanelEntry::NewTask.label(Mode::Code), "新建会话");
        for entry in PanelEntry::ALL {
            if entry == PanelEntry::NewTask {
                continue;
            }
            assert_eq!(
                entry.label(Mode::Cowork),
                entry.label(Mode::Code),
                "{entry:?} 的文案不该随模式变"
            );
        }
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
