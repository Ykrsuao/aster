use std::time::{Duration, Instant};

use gpui::*;
use gpui_component::{h_flex, v_flex, Icon};

use crate::theme;

/// 露出/盖回动画时长(秒):渲染动画与 size_now 推算共用,保证反向续走的
/// 起点对准屏上实际尺寸(与三栏 reveal 同式)。
const ANIM_SECS: f32 = 0.15;
/// 面板展开宽度(初始值;2026-07-23 240→280)。用户拖右缘可改,范围 [MIN_W, MAX_W]。
const PANEL_W: f32 = 280.;
/// 拖拽宽度上下限。
const MIN_W: f32 = 200.;
const MAX_W: f32 = 480.;
/// 右缘拖拽柄热区宽度(透明,只改光标、不画线——面板与纸靠色差分界)。
const HANDLE_W: f32 = 8.;
/// 「落笔」动效的位移峰值(像素):13px 图标上约 9%,看得见又不越出图标盒。
const DIP_PX: f32 = 1.2;
/// 换枚式动效(folder 开盖)的保持时长(毫秒)。硬切没有中间帧,要比 Dip 停久一点
/// 才读得出「掀了一下盖」;取 Spin 同值,三行的节奏落在同一档。
const SWAP_MS: u64 = 700;

/// 右缘拖拽的拖拽值标记:渲染为 Empty(无拖影),只在 drag session 里做类型匹配。
struct PanelResizeDrag;

impl Render for PanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// 展开状态:隐藏 / 展开 / 收回动画中(盖回动画播完后转 Hidden 卸载)。
#[derive(PartialEq)]
enum Reveal {
    Hidden,
    Open,
    Closing,
}

/// 模式选择:Cowork(协作) / Code(编码)。
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Cowork,
    Code,
}

/// 面板入口行标识:同组单选,同一时间至多一行选中。
#[derive(PartialEq, Clone, Copy)]
pub enum PanelEntry {
    NewTask,
    Project,
    Schedule,
    Skills,
}

impl PanelEntry {
    /// 行数 = 动效状态数组长度;加行时这里跟着加,下面两个 match 漏改编译器会点出来。
    const COUNT: usize = 4;

    /// 行序,用作 [`SidebarPanel::row_motion`] 的下标。
    fn idx(self) -> usize {
        match self {
            Self::NewTask => 0,
            Self::Project => 1,
            Self::Schedule => 2,
            Self::Skills => 3,
        }
    }

    /// 元素 id 与动画 id 的稳定标识。不拿中文 label 当 id——改文案等于换掉元素
    /// 身份,hover 态与动画进度会被连带重置。
    fn key(self) -> &'static str {
        match self {
            Self::NewTask => "panel-entry-new-task",
            Self::Project => "panel-entry-project",
            Self::Schedule => "panel-entry-schedule",
            Self::Skills => "panel-entry-skills",
        }
    }

    /// 本入口在给定模式下是否出现:Code 模式不带项目管理与调度入口。
    /// 兼作切模式时选中态是否需要回落的判据(见 [`SidebarPanel::set_mode`])。
    fn visible_in(self, mode: Mode) -> bool {
        match self {
            Self::Project | Self::Schedule => mode == Mode::Cowork,
            Self::NewTask | Self::Skills => true,
        }
    }
}

/// 分层图标里动层的运动方式。
#[derive(Clone, Copy)]
enum Motion {
    /// 顺时针整圈:时钟指针,停在 360° 即回到原位。
    Spin,
    /// 沿笔轴 45° 落下再抬回:square-pen 的笔,半波正弦,终点回原位。
    Dip,
}

impl Motion {
    /// 一次动效的时长(毫秒):渲染动画与熄灯定时器共用同一个值。
    fn ms(self) -> u64 {
        match self {
            Self::Spin => 700,
            Self::Dip => 380,
        }
    }

    /// 进度 delta(0→1)处的变换。两种动效都以原位收尾,播完不留位移——
    /// 这是「让它自然播完」能无跳变的前提(见 play_row_motion)。
    fn at(self, delta: f32) -> Transformation {
        match self {
            Self::Spin => Transformation::rotate(percentage(delta)),
            Self::Dip => {
                let t = (delta * std::f32::consts::PI).sin() * DIP_PX;
                Transformation::translate(point(px(-t), px(t)))
            }
        }
    }
}

/// 入口行图标的三种形态。带动效的两种一律只在 hover 时发生(见 panel_entry_row)。
#[derive(Clone, Copy)]
enum RowIcon {
    /// 单枚直出,无动效。图形拆不出合适的动层、或本行就不想要动效时用。
    /// 这一行因此没有「可点提示」,只靠行的悬停底色示意可点(见 panel_entry_row)。
    Static { path: &'static str },
    /// 悬停时换另一枚(folder → folder-open 的开盖),保持 [`SWAP_MS`] 后自动换回。
    /// 闭合的 folder 拆不出动层——唯一的非轴对齐段是折角那一小截斜线,动它会把轮廓
    /// 撕开,所以这一行做不成 Layered 的位移动效,改走换枚。两枚同为 Lucide 24 网格、
    /// 描边 1.5(与 clock 一族同规格);换枚全程不带 transform,直边不会在动效中途
    /// 被劈进两列。节奏与 Layered 一致:同样是 hover 点火、定时器熄灯、回落原样。
    Swap {
        idle: &'static str,
        hover: &'static str,
        /// 本行动效状态,由 [`SidebarPanel::row_motion`] 下传;true 时显示 hover 那枚。
        playing: bool,
    },
    /// 两层叠放:still 层静止,moving 层悬停时做一次 motion 动效。
    /// 拆层是为了保住静止层直边的像素实度——13px 下运动中的直边会落半像素发虚,
    /// 时钟的圆环、方框的四边都靠这个保住;动的只有斜线(指针 / 笔身),本就靠
    /// 抗锯齿成形,动起来不会更糊。
    /// playing/epoch 是本行的动效状态,由 [`SidebarPanel::row_motion`] 下传。
    Layered {
        still: &'static str,
        moving: &'static str,
        motion: Motion,
        playing: bool,
        epoch: usize,
    },
}

/// 会话列表面板(图层2"纸"上的真实面板,非三栏那种透明垫片):
/// 由底栏 panel-left 点击开合,展开时宽 0→280 把主区 content 往右挤,
/// 自带底色 + 发丝右边框(结构面板,非 chrome 上的浮起小控件)。
/// 内容:顶部模式切换器(Cowork/Code)+ 空列表区(暂无后端,不放假数据)。
pub struct SidebarPanel {
    state: Reveal,
    /// 每次状态切换自增:动画按新段参数重放 + 收回定时器防串台。
    epoch: usize,
    /// 本段动画的起点宽度:中途反向时从当前宽度续走,不从端点重放闪跳。
    anim_from: f32,
    /// 本段动画的开始时刻,配合缓动式推算当前宽度。
    anim_started: Instant,
    /// 展开宽度:右缘拖拽实时改写,收回后再展开保持用户拖出的值。
    width: f32,
    /// 拖拽起点(鼠标 x + 起始宽度):on_drag 开始时记录,drag move 据此算新宽。
    drag_origin: Option<(Pixels, f32)>,
    /// 当前选中模式。
    mode: Mode,
    /// 入口行单选态:点击选中并常亮,再点别行则换灯。
    /// 默认选中「新建任务」——当前主区(输入卡页)即新建任务页,选中态反映所在页。
    selected_entry: Option<PanelEntry>,
    /// 模式切换计数器:每次切换模式时自增,驱动滑块动画重放。
    mode_epoch: usize,
    /// 滑块动画起点(0=Cowork 位,1=Code 位):切换时记下旧位置,从旧位滑到新位。
    slider_from: f32,
    /// 各入口行的图标动效状态:(播放中, epoch),下标 = [`PanelEntry::idx`]。
    /// epoch 进动画 id 驱动重放,兼作熄灯定时器的防串台票据。
    /// 悬停点起、定时器熄灭,不在鼠标离开时熄——见 [`SidebarPanel::play_row_motion`]。
    row_motion: [(bool, usize); PanelEntry::COUNT],
}

impl SidebarPanel {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Self {
            state: Reveal::Open,
            epoch: 0,
            anim_from: 0.,
            anim_started: Instant::now(),
            width: PANEL_W,
            drag_origin: None,
            mode: Mode::Cowork,
            selected_entry: Some(PanelEntry::NewTask),
            mode_epoch: 0,
            slider_from: 0.,
            row_motion: [(false, 0); PanelEntry::COUNT],
        }
    }

    /// 是否处于展开态(供底栏图标点亮 active 用)。
    pub fn is_open(&self) -> bool {
        self.state == Reveal::Open
    }

    /// 当前屏上宽度:按本段动画的起点、目标与已播时长推算(与渲染动画同式)。
    fn size_now(&self) -> f32 {
        let target = if self.state == Reveal::Open {
            self.width
        } else {
            0.
        };
        let t = (self.anim_started.elapsed().as_secs_f32() / ANIM_SECS).min(1.);
        let eased = 1. - (1. - t).powi(5); // 与 ease_out_quint 同式
        self.anim_from + (target - self.anim_from) * eased
    }

    /// 点击开关:开则收、收则开(从当前屏上尺寸续走,不闪跳)。
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        match self.state {
            Reveal::Open => self.collapse(cx),
            _ => self.expand(cx),
        }
    }

    fn expand(&mut self, cx: &mut Context<Self>) {
        if self.state != Reveal::Open {
            self.anim_from = self.size_now();
            self.anim_started = Instant::now();
            self.state = Reveal::Open;
            self.epoch += 1;
            // 外层 reveal 的 epoch 变了,滑块动画状态随祖先 id 重置、会重放一遍:
            // 把起点对齐到当前模式的位置,from==to 动画自然静止,重开面板不闪滑
            self.slider_from = if self.mode == Mode::Cowork { 0. } else { 1. };
            cx.notify();
        }
    }

    fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.state != Reveal::Open {
            return;
        }
        self.anim_from = self.size_now();
        self.anim_started = Instant::now();
        self.state = Reveal::Closing;
        self.epoch += 1;
        cx.notify();
        // 盖回动画播完后转 Hidden;epoch 不匹配说明期间又展开过,本定时器作废
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(160))
                .await;
            this.update(cx, |panel, cx| {
                if panel.epoch == epoch && panel.state == Reveal::Closing {
                    panel.state = Reveal::Hidden;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 切换模式:滑块从旧位续走,并把在新模式里不存在的选中态收回「新建」行。
    /// 不收的话,在 Cowork 选中「项目」再切去 Code,那一行随之卸载,整个面板
    /// 一处高亮都没有,读不出当前所在页。
    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode == mode {
            return;
        }
        // 滑块起点取**旧**模式的位置,从旧位滑到新位,不从端点重放
        self.slider_from = if self.mode == Mode::Cowork { 0. } else { 1. };
        self.mode = mode;
        self.mode_epoch += 1;
        if !self.selected_entry.is_none_or(|e| e.visible_in(mode)) {
            self.selected_entry = Some(PanelEntry::NewTask);
        }
        cx.notify();
    }

    /// 入口行图标的一次性动效:悬停进入时点起,`hold_ms` 后由定时器熄灭。
    /// 位移动效(Layered)传动画时长,换枚(Swap)传开盖的保持时长,两者同一条熄灯路径。
    ///
    /// 熄灯交给定时器而不是 hover 的 false 边沿,解决两件事:
    /// - 半程撤走鼠标,原先立刻切回静止分支,动层从当前位置瞬跳回原位;
    ///   改成让它自然播完(Motion::at 两种动效都以原位收尾),收尾无跳变。
    /// - 面板收回时整行卸载,hover 的 false 边沿再也发不出来,状态会永久卡在 true,
    ///   重开面板后首次悬停不动(得先移出行一次才恢复);定时器不依赖 hover 事件。
    ///
    /// 播放中再次进入直接返回:不重放,避免半程跳回起点的抽搐。
    fn play_row_motion(&mut self, entry: PanelEntry, hold_ms: u64, cx: &mut Context<Self>) {
        let i = entry.idx();
        if self.row_motion[i].0 {
            return;
        }
        let epoch = self.row_motion[i].1 + 1;
        self.row_motion[i] = (true, epoch);
        cx.notify();
        // 比动画多 20ms:确保熄灯落在最后一帧之后,不切掉收尾
        let wait = hold_ms + 20;
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(wait))
                .await;
            this.update(cx, |panel, cx| {
                // epoch 不匹配说明期间又起了新一轮,本定时器作废(与 collapse 同式)
                if panel.row_motion[i].1 == epoch {
                    panel.row_motion[i].0 = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}

/// 模式切换器:顶部长矩形容器,左侧 users+Cowork,右侧 code+Code,滑块跟随选中项。
/// 宽度跟随面板宽度,左右各留 8px 边距。
fn mode_switcher(
    panel_w: f32,
    current: Mode,
    mode_epoch: usize,
    slider_from: f32,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let switcher_w = panel_w - 16.; // 减去左右各 8px 边距
    let switcher_h = 36.;
    let item_w = (switcher_w - 8.) / 2.; // 4px 内衬后的半区宽,滑块正好盖满一个半区

    h_flex()
        .w(px(switcher_w))
        .h(px(switcher_h))
        .flex_none()
        .mx(px(8.))
        .mt(px(16.))
        .bg(rgb(0xEFF0F3)) // 槽底:比面板底深半档,显形但不抢眼
        .rounded_lg()
        .p(px(4.))
        .relative()
        .child({
            // 滑块:绝对定位,从旧位(slider_from)滑到选中项位置,不从端点重放。
            // mode_epoch 必须放在**动画 id** 里:gpui 按动画元素自身的 id 存进度,
            // oneshot 播完即停;id 不变就永不重放(挂在内层 div id 上无效)。
            let to = if current == Mode::Cowork { 0. } else { 1. };
            let from = slider_from;
            div()
                .absolute()
                .left(px(4. + to * item_w))
                .top(px(4.))
                .w(px(item_w))
                .h(px(switcher_h - 8.))
                .bg(rgb(0xFFFFFF))
                .rounded_md()
                .shadow_sm()
                .with_animation(
                    ("mode-switcher-slide", mode_epoch),
                    Animation::new(Duration::from_millis(200)).with_easing(ease_out_quint()),
                    move |s, delta| s.left(px(4. + (from + (to - from) * delta) * item_w)),
                )
        })
        .child({
            // Cowork 项
            let e = entity.clone();
            h_flex()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .gap_2()
                .relative()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    e.update(cx, |panel, cx| panel.set_mode(Mode::Cowork, cx))
                })
                .child(
                    Icon::empty()
                        .path("icons/list-todo.svg")
                        .size_3()
                        .text_color(if current == Mode::Cowork {
                            rgb(theme::ICON_STRONG)
                        } else {
                            rgb(theme::TEXT_MUTED)
                        }),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if current == Mode::Cowork {
                            rgb(theme::ICON_STRONG)
                        } else {
                            rgb(theme::TEXT_MUTED)
                        })
                        .child("Cowork"),
                )
        })
        .child({
            // Code 项
            let e = entity.clone();
            h_flex()
                .flex_1()
                .h_full()
                .items_center()
                .justify_center()
                .gap_2()
                .relative()
                .cursor_pointer()
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    e.update(cx, |panel, cx| panel.set_mode(Mode::Code, cx))
                })
                .child(
                    Icon::empty()
                        .path("icons/code-xml.svg")
                        .size_3()
                        .text_color(if current == Mode::Code {
                            rgb(theme::ICON_STRONG)
                        } else {
                            rgb(theme::TEXT_MUTED)
                        }),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(if current == Mode::Code {
                            rgb(theme::ICON_STRONG)
                        } else {
                            rgb(theme::TEXT_MUTED)
                        })
                        .child("Code"),
                )
        })
}

/// 面板入口行(三行共用,暂无后端):同组单选——点击选中并常亮(槽底色+深字),
/// 再点别行换灯,同一时间至多一行选中。与切换器同 8px 侧边距。
///
/// 图标形态见 [`RowIcon`]。三行的反馈规格统一为「图标动效 = 可点提示,底色 = 当前
/// 所在页」:动效一律只在 hover 时发生,选中态不改图标——两种信号各司其职、不重叠。
fn panel_entry_row(
    panel_w: f32,
    mt: f32,
    icon: RowIcon,
    label: &'static str,
    entry: PanelEntry,
    selected: bool,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let icon_el: AnyElement = match icon {
        RowIcon::Static { path } => div()
            .w(px(13.))
            .h(px(13.))
            .flex_none()
            .child(Icon::empty().path(path).size(px(13.)))
            .into_any_element(),
        RowIcon::Swap {
            idle,
            hover,
            playing,
        } => div()
            .w(px(13.))
            .h(px(13.))
            .flex_none()
            // 单枚直出、按动效状态选路径:两枚同尺寸同轮廓坐标,换枚不横跳,
            // 不必叠两层再切可见性(那是 group_hover 时代的写法,熄不了灯)
            .child(
                Icon::empty()
                    .path(if playing { hover } else { idle })
                    .size(px(13.)),
            )
            .into_any_element(),
        RowIcon::Layered {
            still,
            moving,
            motion,
            playing,
            epoch,
        } => {
            // 静止层:永不参与动效,直边的像素实度不受影响
            let still_el = div()
                .absolute()
                .inset_0()
                .child(Icon::empty().path(still).size(px(13.)));
            // 动层:悬停时播一次 motion。epoch 必须进**动画 id**——gpui 按动画元素
            // 自身 id 存进度,oneshot 播完即停,id 不变就永不重放(挂内层 div id 上无效)
            let moving_icon = Icon::empty().path(moving).size(px(13.));
            let moving_el = if playing {
                div()
                    .absolute()
                    .inset_0()
                    .child(moving_icon.with_animation(
                        (entry.key(), epoch),
                        Animation::new(Duration::from_millis(motion.ms())).with_easing(ease_in_out),
                        move |icon, delta| icon.transform(motion.at(delta)),
                    ))
                    .into_any_element()
            } else {
                div()
                    .absolute()
                    .inset_0()
                    .child(moving_icon)
                    .into_any_element()
            };
            div()
                .relative()
                .w(px(13.))
                .h(px(13.))
                .flex_none()
                .child(still_el)
                .child(moving_el)
                .into_any_element()
        }
    };
    let e = entity.clone();
    let e2 = entity.clone();
    let row = h_flex()
        .id(entry.key())
        .w(px(panel_w - 16.))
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
    // 底色深浅以面板底 PANEL_SIDE_BG(亮度 248)为基准记亮度差:
    // 悬停 Δ6 / 选中 Δ11 / 按下 Δ17,三档递进。2026-07-29 悬停 Δ4.3→6、选中 Δ7.9→11
    // 各提约 1.4 倍——原值太淡,选中行与面板底几乎分不开;先试过 1.8 倍(Δ8/Δ14)嫌过。
    // 加深时色度同比加浓(悬停 R-B 6→7,选中 B-R 4→7),否则会褪成灰、丢掉冷暖分工。
    let row = if selected {
        row.bg(rgb(0xEBEDF2)).text_color(rgb(theme::ICON_STRONG))
    } else {
        row.text_color(rgb(theme::TEXT_MUTED))
            // 悬停:暖调平铺底色(取面板暖色族),扁平不浮起,无竖条——
            // 底色属于「纸」而非泛蓝,与暖调面板同温;深字辅助分辨
            .hover(|s| s.bg(rgb(0xF4F2ED)).text_color(rgb(theme::ICON_STRONG)))
            // 按压瞬间再深一档:点击有落点感,松手即转选中态
            .active(|s| s.bg(rgb(0xE4E7EC)))
    };
    // 带动效的行统一用 on_hover 点火(CSS group_hover 既重放不了 Rust Animation,也没法
    // 自己熄灯);只管进入,熄灯由 play_row_motion 里的定时器负责——见该方法注释。
    // Static 无动效,不挂 on_hover,也就不占 row_motion 的槽。
    let hold_ms = match icon {
        RowIcon::Static { .. } => None,
        RowIcon::Swap { .. } => Some(SWAP_MS),
        RowIcon::Layered { motion, .. } => Some(motion.ms()),
    };
    let row = match hold_ms {
        Some(ms) => row.on_hover(move |hovering, _, cx| {
            if *hovering {
                e2.update(cx, |p, cx| p.play_row_motion(entry, ms, cx));
            }
        }),
        None => row,
    };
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
    .child(div().relative().top(px(1.)).flex_none().child(icon_el))
    .child(div().text_size(px(13.)).child(label))
}

/// 列表区的一个分组:深色实字标题 + 浅灰空态文案。
///
/// 文字左缘 20px,与入口行**图标**同列——项目/会话条目是与入口行并列的另一组,
/// 不是它们的子项,不缩进到入口行文字那一列(280 宽的窄柱也省不起那 21px)。
/// 标题不可点、不需要底色矩形,所以直接 px(20),不走入口行 mx8+px12 的分离。
///
/// 标题取 ICON_STRONG(面板里最实的一档字,与入口行选中态同色),空态文案取
/// TEXT_PLACEHOLDER(与输入卡占位符同值)——两者都是「此处暂无内容」,同语义同色。
/// 分组之间靠字重/字色落差与留白分层,不画分隔线(与「面板和纸靠色差分界」同规矩)。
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
                .text_color(rgb(theme::ICON_STRONG))
                .child(title),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(theme::TEXT_PLACEHOLDER))
                .child(empty),
        )
}

/// 入口行组:按模式决定排哪几行。
///
/// Cowork 四行(新建任务 / 项目 / 定时任务 / 技能);Code 两行——编码模式不带项目管理
/// 与调度入口,「新建任务」也改叫「新建会话」。改 label 而不新增 `PanelEntry`:两种
/// 模式下它是同一个入口(同图标、同落笔动效、选中态跨模式保持),只有叫法随模式变。
/// 切模式时选中态的回落见 [`SidebarPanel::set_mode`]。
fn entry_rows(
    w: f32,
    mode: Mode,
    selected: Option<PanelEntry>,
    row_motion: [(bool, usize); PanelEntry::COUNT],
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let motion_of = |e: PanelEntry| row_motion[e.idx()];
    // 首行 mt12:行顶 y=64、图标 y 72..85(含 +1 光学补正,见 panel_entry_row);
    // 行距 3 让图标中心距 =30,与左柱的 17px gap 同节奏,各行顺次往下排
    // 新建行:hover 时笔沿 45° 落笔再抬回(方框静止,只动笔身)
    let rows = v_flex().w_full().flex_none().child(panel_entry_row(
        w,
        12.,
        RowIcon::Layered {
            still: "icons/square-pen-box.svg",
            moving: "icons/square-pen-nib.svg",
            motion: Motion::Dip,
            playing: motion_of(PanelEntry::NewTask).0,
            epoch: motion_of(PanelEntry::NewTask).1,
        },
        match mode {
            Mode::Cowork => "新建任务",
            Mode::Code => "新建会话",
        },
        PanelEntry::NewTask,
        selected == Some(PanelEntry::NewTask),
        entity,
    ));
    // 项目 / 定时任务两行只在 Cowork 出现(判据见 PanelEntry::visible_in)
    let rows = match mode {
        Mode::Cowork => rows
            // 项目行:hover 时 folder 掀盖成 folder-open,保持 SWAP_MS 后自动合回
            .child(panel_entry_row(
                w,
                3.,
                RowIcon::Swap {
                    idle: "icons/folder.svg",
                    hover: "icons/folder-open.svg",
                    playing: motion_of(PanelEntry::Project).0,
                },
                "项目",
                PanelEntry::Project,
                selected == Some(PanelEntry::Project),
                entity,
            ))
            // 定时任务行:hover 时指针顺时针转一圈(表盘静止、只转指针,保住圆环清晰度)
            .child(panel_entry_row(
                w,
                3.,
                RowIcon::Layered {
                    still: "icons/clock-dial.svg",
                    moving: "icons/clock-hands.svg",
                    motion: Motion::Spin,
                    playing: motion_of(PanelEntry::Schedule).0,
                    epoch: motion_of(PanelEntry::Schedule).1,
                },
                "定时任务",
                PanelEntry::Schedule,
                selected == Some(PanelEntry::Schedule),
                entity,
            )),
        Mode::Code => rows,
    };
    // 技能行:不做悬停动效,单枚静态图标(可点提示只靠行的悬停底色)
    rows.child(panel_entry_row(
        w,
        3.,
        RowIcon::Static {
            path: "icons/shapes.svg",
        },
        "技能",
        PanelEntry::Skills,
        selected == Some(PanelEntry::Skills),
        entity,
    ))
}

/// 面板内容(固定 width 宽):顶部模式切换器 + 列表区。
/// 面板与右侧 content 靠色差分界,不画竖线。
/// 动画期间由外层裁切逐渐露出,内容不随宽度缩放。
fn panel_body(
    w: f32,
    mode: Mode,
    mode_epoch: usize,
    slider_from: f32,
    selected: Option<PanelEntry>,
    row_motion: [(bool, usize); PanelEntry::COUNT],
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    v_flex()
        .w(px(w))
        .h_full()
        .flex_none()
        .bg(rgb(theme::PANEL_SIDE_BG))
        .child(mode_switcher(w, mode, mode_epoch, slider_from, entity))
        .child(entry_rows(w, mode, selected, row_motion, entity))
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
                    match mode {
                        Mode::Cowork => "无任务",
                        Mode::Code => "无会话",
                    },
                    22.,
                )),
        )
}

impl Render for SidebarPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.state == Reveal::Hidden {
            // 隐藏态:完全不渲染
            return div().into_any_element();
        }
        // 右缘拖拽柄:on_drag 记起点(渲染 Empty 无拖影),on_drag_move 全局跟手
        // (GPUI drag session 内 mouse move 走 capture 广播,鼠标拖出柄外不丢)。
        let entity = cx.entity();
        let make_handle = move || {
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
                    // 新一轮拖拽:清空锚点。on_drag 的 offset 是相对拖拽柄原点的坐标,
                    // 与 on_drag_move 的窗口绝对坐标不同源,不能直接相减做位移——
                    // 改由首个 drag_move 用绝对坐标记锚,后续算纯增量。
                    p1.update(cx, |p, _| p.drag_origin = None);
                    cx.new(|_| PanelResizeDrag)
                })
                .on_drag_move::<PanelResizeDrag>(move |e, _window, cx| {
                    p2.update(cx, |p, cx| {
                        let x = e.event.position.x;
                        match p.drag_origin {
                            // 本轮首个 move:记锚(鼠标绝对 x + 当前宽度)
                            None => p.drag_origin = Some((x, p.width)),
                            // 后续:宽度 = 起始宽度 + 鼠标横向净位移
                            Some((ox, ow)) => {
                                p.width = (ow + f32::from(x - ox)).clamp(MIN_W, MAX_W);
                                cx.notify();
                            }
                        }
                    })
                })
        };
        // 外层裁切包装:做宽度动画把面板露出/盖回;内容固定 self.width 宽不缩放。
        // 起点取 anim_from:中途反向时从当前宽度续走,不闪跳。
        let from = self.anim_from;
        let open_w = self.width;
        let mode = self.mode;
        let mode_epoch = self.mode_epoch;
        let slider_from = self.slider_from;
        let selected_entry = self.selected_entry;
        let row_motion = self.row_motion;
        let entity = cx.entity();
        // child 需在 with_animation 之前挂上(AnimationElement 不再暴露 .child)。
        let wrap = || {
            div()
                .h_full()
                .flex_none()
                .overflow_hidden()
                .child(panel_body(
                    open_w,
                    mode,
                    mode_epoch,
                    slider_from,
                    selected_entry,
                    row_motion,
                    &entity,
                ))
                .child(make_handle())
        };
        match self.state {
            Reveal::Open => wrap()
                .with_animation(
                    ("sidepanel-uncover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |w, delta| w.w(px(from + (open_w - from) * delta)),
                )
                .into_any_element(),
            Reveal::Closing => wrap()
                .with_animation(
                    ("sidepanel-cover", self.epoch),
                    Animation::new(Duration::from_secs_f32(ANIM_SECS))
                        .with_easing(ease_out_quint()),
                    move |w, delta| w.w(px(from * (1. - delta))),
                )
                .into_any_element(),
            Reveal::Hidden => unreachable!(),
        }
    }
}
