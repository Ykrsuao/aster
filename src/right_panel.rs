mod layout;

use std::time::Instant;

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{h_flex, v_flex, Icon};
use layout::PanelLayout;

use crate::assets::icons;
use crate::chrome::{panel_toggle, BAR_SIZE, ICON_SIZE, WINDOW_CONTROL_WIDTH};
use crate::resize_drag::ResizeAction;
use crate::reveal::{
    self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};
use crate::theme;

const HANDLE_W: f32 = 8.;
const DIVIDER_W: f32 = 1.;
const CONTROL_GESTURE_MARGIN: f32 = 4.;
/// 快捷入口列与面板左右缘之间的**最小**留白。
///
/// 这一档**刻意不再跟着左侧面板的「图标列离缘 20px」**:右侧面板的入口列是整块居中的
/// 陈列,行又只有图标 + 文案 + 胶囊三段,20px 在真机上看太贴边(2026-09-18 用户要求
/// 「稍微大一点」)。面板被压得比列还窄时,它也仍旧是兜底的最小留白。
const ENTRY_INSET: f32 = 24.;
/// **普通模式**下入口列的宽度上限 = 面板能拖到的最宽内宽。
///
/// 取这个值是为了让上限在普通模式里**永不生效**:列跟着面板一起变宽(用户拉宽面板
/// 就是在要更宽的行,2026-09-18)。早先按「默认宽的内宽」算成 320,拉宽时列被钉死,
/// 真机上就是「宽度不够」。
const NORMAL_ENTRY_COLUMN_W: f32 = layout::MAX_WIDTH - ENTRY_INSET * 2.;
/// **全屏**下入口列的宽度上限。
///
/// 全屏时面板占满整个主内容(上千像素),入口列在那里不是「一栏列表」而是「一块居中
/// 陈列」,按面板宽度去铺会糊成一大片(2026-09-18 用户反馈「全屏时宽度太宽」)。
/// 因此它是一档**独立于面板宽度**的舒适宽度,不参与 `NORMAL_ENTRY_COLUMN_W` 的派生。
const FULLSCREEN_ENTRY_COLUMN_W: f32 = 480.;

/// 入口列的宽度上限:**两种模式各一档**,不合成一个数。
///
/// 普通模式跟着面板走(上限永不生效),全屏是固定的一块。合成一个上限必然牺牲一头:
/// 按普通模式那档 => 全屏铺满一大片;按全屏那档 => 普通模式拉宽时列不肯变宽。
/// 取哪个由调用方按模式传,判据只有 `is_fullscreen()` 一处。
fn entry_column_cap(fullscreen: bool) -> f32 {
    if fullscreen {
        FULLSCREEN_ENTRY_COLUMN_W
    } else {
        NORMAL_ENTRY_COLUMN_W
    }
}
// 与输入卡同为 1,在主内容内后注册、后绘制;低于 tooltip 的 2。
// 嵌套 deferred 晚注册,若也用 2 就会反过来盖住 Root 的提示。
pub const DRAW_PRIORITY: usize = 1;

// 独立载荷避免 GPUI 的全局 drag-move 广播同时改变左右面板。
struct RightPanelResizeDrag;

impl Render for RightPanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// 主内容区内的独立纸面;尺寸偏好跨页保留,全屏也不越出主内容区。
pub struct RightPanel {
    reveal: RevealController,
    layout: PanelLayout,
    focus_handle: FocusHandle,
    /// 实际绘制的按钮范围,只供边缘手势协调,不参与布局计算。
    fullscreen_button_bounds: Option<Bounds<Pixels>>,
}

impl RightPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            reveal: RevealController::new(TargetState::Closed, cx),
            layout: PanelLayout::new(),
            focus_handle: cx.focus_handle(),
            fullscreen_button_bounds: None,
        }
    }

    pub fn is_target_open(&self) -> bool {
        reveal::target(self) == TargetState::Open
    }

    /// 主内容那一行要给面板**让位**的宽度:面板此刻真的占着行的那部分。
    ///
    /// 取**现在画面多宽**(`reveal::current_size`,与渲染同一帧的采样),不是目标宽度——
    /// 规则与理由在 [`PanelLayout::reserved_width`]。
    pub(crate) fn reserved_width(&self, now: Instant) -> f32 {
        self.layout.reserved_width(reveal::current_size(self, now))
    }

    pub fn holds_top_edge_at(&self, position: Point<Pixels>) -> bool {
        self.is_target_open()
            && self.fullscreen_button_bounds.is_some_and(|bounds| {
                bounds
                    .dilate(px(CONTROL_GESTURE_MARGIN))
                    .contains(&position)
            })
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fullscreen_button_bounds = None;
        let target = match reveal::target(self) {
            TargetState::Open => {
                self.layout.close();
                if self.focus_handle.contains_focused(window, cx) {
                    window.blur();
                }
                TargetState::Closed
            }
            TargetState::Closed => {
                self.layout.reopen();
                if self.layout.is_fullscreen() {
                    self.focus_handle.focus(window, cx);
                }
                TargetState::Open
            }
        };
        reveal::set_target(self, target, cx);
    }

    pub fn set_content_width(&mut self, width: f32, cx: &mut Context<Self>) {
        if self.layout.set_content_width(width) {
            cx.notify();
        }
    }

    /// 由持久宿主承接事件,面板完全收起后同一次拖拽仍可反向拉开。
    pub fn track_resize(entity: &Entity<Self>, surface: Div) -> Div {
        let resize = entity.clone();
        let release = entity.clone();
        let release_out = entity.clone();
        surface
            .on_drag_move::<RightPanelResizeDrag>(move |event, _, cx| {
                resize.update(cx, |panel, cx| {
                    if event.event.pressed_button != Some(MouseButton::Left) {
                        panel.layout.end_resize();
                        return;
                    }
                    // 拖拽只改宽度不切全屏,这里没有需要抢焦点的时刻。
                    match panel.layout.drag_to(f32::from(event.event.position.x)) {
                        ResizeAction::None => {}
                        ResizeAction::Expand => {
                            reveal::set_target(panel, TargetState::Open, cx);
                            cx.notify();
                        }
                        ResizeAction::Resize => cx.notify(),
                        ResizeAction::Collapse => {
                            reveal::set_target(panel, TargetState::Closed, cx);
                        }
                    }
                });
            })
            .capture_any_mouse_up(move |event, _, cx| {
                if event.button == MouseButton::Left {
                    release.update(cx, |panel, _| panel.layout.end_resize());
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                release_out.update(cx, |panel, _| panel.layout.end_resize());
            })
    }

    fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_target_open() {
            return;
        }
        if self.layout.is_fullscreen() {
            self.exit_fullscreen(cx);
        } else if self.layout.enter_fullscreen() {
            self.focus_handle.focus(window, cx);
            // 进与出**都要动画**,理由与 `exit_fullscreen` 里那处相同。
            reveal::retarget_extent(self, cx);
            cx.notify();
        }
    }

    /// 退出全屏。**按钮与 Escape 两条入口共用这里**,所以「某条入口没有动画」这种缺口
    /// 不会各自出现一次。
    ///
    /// 换的是宽度端点而不是显隐目标:少了 `retarget_extent`,动画的 delta 早已是 1,
    /// 面板会在一帧内跳回普通宽度(2026-09-18 用户要求进出都有动画;当时只接了按钮那条
    /// 入口,Escape 退出仍是硬跳——由 `exiting_fullscreen_never_pushes_the_input_card_out_of_the_content`
    /// 里那句「退出要从满屏宽度开始收」抓出来)。拖拽调宽刻意不走这里:跟手不能有缓动。
    fn exit_fullscreen(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_target_open() && self.layout.exit_fullscreen() {
            reveal::retarget_extent(self, cx);
            cx.notify();
            return true;
        }
        false
    }
}

impl RevealHost for RightPanel {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_spec(&self) -> RevealSpec {
        // 面板是几百像素级的位移(开合 0→360、全屏 360↔满屏),走慢那一档。
        RevealSpec::new(
            "right-panel-reveal",
            self.layout.width(),
            RevealDimension::Width,
            Timing::Panel,
        )
    }
}

fn panel_surface(fullscreen: bool) -> Div {
    // 同一主内容内用细线分区,不再用独立纸面的模糊阴影冒充分隔线。
    //
    // **永远绝对定位**:面板是贴在主内容右缘的覆盖层,不参与那一行的宽度分配;行内的
    // 空间由 `app.rs` 里的让位块按 [`RightPanel::reserved_width`] 预留。让它回到 flex
    // 流里曾经出过这个 bug:退出全屏的第一帧它的宽度还是满屏的,输入卡那一列被挤成
    // 0 宽,卡片按 min-content 撑破容器、戳到主内容区外面(2026-09-18 用户报的)。
    div()
        .debug_selector(|| "right-panel".into())
        .absolute()
        .top_0()
        .right_0()
        .when(!fullscreen, |surface| {
            surface
                .border_l(px(DIVIDER_W))
                .border_color(rgb(theme::PANEL_DIVIDER))
        })
        .h_full()
        .max_w_full()
        .bg(rgb(theme::CONTENT_BG))
        .occlude()
}

impl Render for RightPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let now = cx.background_executor().now();
        reveal::render(self, now, |panel| {
            let begin = entity.clone();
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
                        .child(panel_controls(&entity, fullscreen))
                        .child(
                            // 控制条以下的剩余空间里**十字居中**:纵向 `justify_center`,
                            // 横向 `items_center`。列宽由子元素的 `max_w` 决定,那一档按模式取
                            // (见 `entry_column_cap`):普通模式跟着面板一起变宽,全屏收成固定的一块。
                            // `px(ENTRY_INSET)` 是**最小留白**:主内容被窗口压到比列还窄时,
                            // 兜住两侧不至于贴边。
                            v_flex()
                                .flex_1()
                                .min_h_0()
                                .justify_center()
                                .items_center()
                                .px(px(ENTRY_INSET))
                                .child(quick_entries(entry_column_cap(fullscreen))),
                        ),
                )
                .when(!fullscreen, |surface| {
                    surface.child(
                        div()
                            .id("right-panel-resize-handle")
                            .debug_selector(|| "right-panel-resize-handle".into())
                            .absolute()
                            // 绝对定位从内边缘起算,向左补回描边,让细线本身也可拖。
                            .left(px(-DIVIDER_W))
                            .top_0()
                            .h_full()
                            .w(px(HANDLE_W))
                            .cursor_col_resize()
                            .occlude()
                            .on_drag(RightPanelResizeDrag, move |_, _, _, cx| {
                                begin.update(cx, |panel, _| panel.layout.begin_resize());
                                cx.new(|_| RightPanelResizeDrag)
                            }),
                    )
                })
        })
    }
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
                        move |bounds, _, _, cx| {
                            // 仅在绘制时替换范围;准备或复用元素不能清掉屏上的保护区。
                            measure.update(cx, |panel, _| {
                                panel.fullscreen_button_bounds = Some(bounds);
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

/// 全屏按钮的图枚:普通态给「进全屏」,全屏态给「还原面板」。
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

/// 全屏按钮的提示,跟着**这一下点下去会发生什么**翻转(同底栏两个面板开关的规矩):
/// 普通态点下去进全屏,全屏态点下去退出全屏。
fn fullscreen_button_tooltip(fullscreen: bool) -> &'static str {
    if fullscreen {
        "退出全屏"
    } else {
        "全屏"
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
        // 共用的 `FOLDER`:这一行试过 `file` 与 `folders` 两枚专属图标,都不如它
        // (2026-09-18 用户最终拍板回到这一枚),于是不留专属资源。
        icon: icons::FOLDER,
        label: "文件",
        shortcut: "Ctrl+P",
    },
    QuickEntry {
        icon: icons::GLOBE,
        label: "浏览器",
        shortcut: "Ctrl+T",
    },
    QuickEntry {
        icon: icons::SQUARE_TERMINAL,
        label: "终端",
        shortcut: "Ctrl+`",
    },
];

/// 居中的快捷入口列表:遍历 [`QUICK_ENTRIES`],三行之间留 16px。
/// `w_full` 让列跟着面板变宽,`max_w` 收在上限里(上限按模式给,见 [`entry_column_cap`])。
fn quick_entries(cap: f32) -> impl IntoElement {
    let mut list = v_flex().w_full().max_w(px(cap));
    for entry in &QUICK_ENTRIES {
        list = list.child(quick_entry_row(entry));
    }
    list.gap(px(16.))
}

fn quick_entry_row(entry: &QuickEntry) -> impl IntoElement {
    h_flex()
        .w_full()
        .flex_none()
        // 27 高:图标上下衬 (27-13)/2=7 为整数,行顶/图标都落整像素,与左侧入口行同节奏。
        .h(px(27.))
        .items_center()
        .gap_2()
        // 图标下压 1px:中文行盒几何居中后字形偏上,与左侧入口行/项目托盘同款光学补正。
        .child(
            div().relative().top(px(1.)).flex_none().child(
                Icon::empty()
                    .path(entry.icon)
                    .size(px(ICON_SIZE))
                    .text_color(rgb(theme::TEXT_MUTED)),
            ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(rgb(theme::PANEL_ACTION_TEXT))
                .child(entry.label),
        )
        .child(shortcut_pill(entry.shortcut))
}

/// 快捷键胶囊:发丝描边的圆签,11px 字钉 17px 行高(视觉准则)。
/// 总高 19 = 17 行盒 + 上下各 1px 描边,在 27px 行里上下各衬 4,居中落整像素。
/// 白底上不另铺底色,一根控件描边定形,与模式切换器滑块「只用描边」同规矩。
fn shortcut_pill(shortcut: &'static str) -> impl IntoElement {
    h_flex()
        .flex_none()
        .h(px(19.))
        .items_center()
        .px(px(7.))
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .rounded_full()
        .text_size(px(11.))
        .line_height(px(17.))
        .text_color(rgb(theme::TEXT_MUTED))
        .child(shortcut)
}

#[cfg(test)]
mod tests {
    use super::{
        entry_column_cap, fullscreen_button_icon, fullscreen_button_tooltip, layout, panel_surface,
        ENTRY_INSET, NORMAL_ENTRY_COLUMN_W, QUICK_ENTRIES,
    };
    use gpui::{px, Styled};

    /// 普通模式那一档上限必须**正好**是面板最大内宽。
    ///
    /// 这条等式钉的是「上限在普通模式里永不生效」这个决定:比它小(比如按默认宽算的
    /// 320)会让面板拉宽时列不肯跟着变宽。手抄任何一个别的数都不会编译失败,只有等式能拦。
    #[test]
    fn the_normal_entry_column_cap_is_the_widest_panel_inside_its_insets() {
        assert_eq!(
            NORMAL_ENTRY_COLUMN_W + ENTRY_INSET * 2.,
            layout::MAX_WIDTH,
            "普通模式入口列上限({NORMAL_ENTRY_COLUMN_W})加两侧留白({ENTRY_INSET})必须等于\
             面板的最大宽({}),否则拉宽面板时列不肯跟着变宽",
            layout::MAX_WIDTH
        );
    }

    /// 全屏那一档必须真的比普通模式那档窄。
    ///
    /// 两档取反、或有人把全屏的 480 直接改成普通模式那档,都编译得过——全屏就会退回
    /// 「铺满一大片」的观感(2026-09-18 用户反馈)。这里**经函数取**,不是拿两个常量
    /// 比较:常量之间的比较是编译期恒真,clippy 会当成无意义断言直接报错。
    #[test]
    fn the_fullscreen_entry_column_is_narrower_than_the_normal_one() {
        assert!(
            entry_column_cap(true) < entry_column_cap(false),
            "全屏入口列({})必须比普通模式那档({})窄",
            entry_column_cap(true),
            entry_column_cap(false)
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
