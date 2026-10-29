//! 一轮拖拽的会话:把「拖拽调宽」的规则接到 gpui 事件上的那层接线。
//!
//! 规则本身在 [`crate::resize_drag`]——纯决策,不碰 `Context` / `Entity` / `Window`。
//! 本模块只做三段接线,并让**「一轮拖拽该怎么改状态」只有一处编码**:
//!
//! - **开始**:[`resize_handle`] —— 贴在面板被拖那条边上的透明热区,柄上按下左键即开一轮;
//! - **进行**:`on_drag_move` —— 鼠标位置交给规则,动作落到显隐生命周期;
//! - **结束**:两条 mouse-up 监听 + `on_drag_move` 里一条「左键已松」兜底。
//!
//! 两侧面板原先各写一份这三段(逐字相同,只在载荷类型与动作映射上不同),而
//! 「松手没接住」正是真出过 bug 的地方:丢了松手事件就会让面板停在半开、或松手后
//! 单纯移动又把面板拉回去。收在一处之后,那两条规矩只有一个实现。
//!
//! ## 为什么是三条守卫,而不是一条(事实记录,不是设计口味)
//!
//! 三条各接**互斥的一格**,少一格就有一种松手方式漏掉。以钉住的 gpui-pre 0.3.6
//! (zed@bcf6582)的 `src/elements/div.rs`、`src/window.rs` 为准(2026-09-21 随升级重核过,
//! 机制与行号如下;此前引的是 zed rev `cc053a4`,机制未变):
//!
//! | 情形 | 谁接得住 |
//! |---|---|
//! | 松手落在本元素上 | `capture_any_mouse_up`(关卡 `hitbox.is_hovered`,div.rs:230-236) |
//! | 松手落在别处或**窗口外** | `on_mouse_up_out`(关卡 `!hitbox.is_hovered`,div.rs:283-292) |
//! | mouse-up 根本没送到 | `on_drag_move` 里的 `pressed_button` 守卫 |
//!
//! 两条 mouse-up 的关卡是**互补**的(`is_hovered` vs `!is_hovered`),所以它们不是
//! 「重复的两条」:`capture_any_mouse_up` 在窗口外不响(那时没有任何 hitbox 被悬停),
//! 而「拖到窗口外松手」是常态操作。它们也**不是**按键无关的——gpui 那条 `capture_any_mouse_up`
//! 按任何键都响,所以处理器自己要看是不是左键。
//!
//! **但「关卡互补」不等于「都承重」**:下面那次删减实验表明这两条在今天的 gpui 上
//! 是可以删的(它们写下的状态没人读),留着的理由在实验那一节里。
//!
//! 第三格的理由在 gpui 的绘制模型里:鼠标监听只属于**最后一帧**的
//! `rendered_frame.mouse_listeners`(window.rs:5766-5790)——元素当帧没被绘制(比如面板
//! 收回动画已播完、整棵子树卸载),那两条 mouse-up 都无从触发,只有后续移动事件里的
//! `pressed_button: None` 还回得来。少了这一格,拖拽后立刻收起面板就会把整轮拖拽
//! 永久挂在「未结束」上。
//!
//! **按下未动(拖拽还没开始)时只有前两格**:那时没有 `active_drag`,`on_drag_move` 不响,
//! 第三格够不着。这段若丢了松手,本轮停在 `Arming`(把手条保持深色),直到窗口里下一次
//! 左键松开被前两格接住——与 gpui 自己的 `active` 按下态同一个代价,不另加监听。
//!
//! ## 2026-09-18 的删减实验:三条能不能少一条
//!
//! 合并时逐条删过一次(每次只删一条、其余不动,跑全量用例),数据:
//!
//! - 删第三格(`pressed_button` 守卫)→ **红**:`releasing_either_collapsed_panel_commits_the_close`
//!   的 `sends_mouse_up: false` 档抓住它。**它是唯一被测试网看见的一条。**
//! - 删 `capture_any_mouse_up` → 全绿。
//! - 删 `on_mouse_up_out` → 全绿。
//!
//! 后两条不红是机制决定的,不是测试网的洞:gpui 在**任何送到的 mouse-up 之后**都会清掉
//! `cx.active_drag`(window.rs:5796-5801,在监听跑完之后),而 `on_drag_move` 正是靠
//! `active_drag` 的类型身份才响(div.rs:360-370)。于是这两条 `stop_drag()` 写下的
//! `Anchor::Stopped` 状态**没有读者**——它的唯一读口 `move_to` 只由 `on_drag_move` 调用,
//! 而 up 一到 `active_drag` 就没了。**只要 up 送到了,gpui 自己就结束了这一轮**;
//! 而 up 没送到时这两条 mouse-up 监听同样收不到,救场的还是第三格。
//!
//! **仍然三条都留(2026-09-18 决定)。** 六行代码,而删掉之后本模块的正确性就押在
//! 「gpui 会在 mouse-up 后清 active_drag」这个**实现细节**上:它不在 gpui 的公开 API
//! 面上,而 gpui-pre 的版本是会动的(升级要手动同步多处,见 CLAUDE.md「依赖铁律」)。到了那一版,
//! 症状是「松手后本轮拖拽没结束」这类只能靠手感发现的问题,而且**没有任何测试会红**。
//! 仓库在 reveal 那边已经为同一类 bug(释放路径没跑 → 状态永久挂住,2026-09-07 真机
//! 三条边全锁死)付过一天的代价。
//!
//! **所以:别因为测试不红就顺手删掉这两条。**
//!
//! ## 载荷类型为什么要两个
//!
//! `on_drag_move::<T>` 的关卡是 `cx.active_drag` 里那个值的 `TypeId` 比对
//! (div.rs:360-370)——**载荷的类型身份是 gpui 唯一的判别依据**。而两侧面板的监听
//! 挂在**同一个**根 surface 上(`app.rs` 把两条 `track_resize` 串在同一个 `Div` 上),
//! 所以合成一个类型会让一次拖拽同时驱动两侧面板。[`ResizeHost::Drag`] 是关联类型、
//! 不是调用方传的参数:配错只可能「不响」,不可能响到对面去,而且这个配对由
//! `the_two_hosts_use_distinct_drag_payloads` 守着。

use gpui::*;

use crate::resize_drag::{ResizeAction, ResizeEdge};
use crate::reveal::RevealHost;
use crate::theme;

/// 拖拽柄热区宽度。柄本身透明、只改光标,面板与纸靠色差分界;左面板的柄额外带一根
/// 悬停/拖动才出现的把手条(见 [`Grip`])。
pub(crate) const HANDLE_W: f32 = 8.;
/// 柄中段把手条的尺寸。同日先后:4×32 → 4×48(「高度再高一点」)→ 2×56(「我要
/// 细长的」)→ **3×48**(「太长了稍微小一些,太细了稍微粗一些」)。
///
/// 宽 3 是奇数,在 8px 柄里居中要落 2.5,边缘发虚;所以按 [`GRIP_INSET`] 取整,
/// 左 2 右 1 骑线(面板侧多 1px),离几何居中差半像素,肉眼读不出来,换的是整像素边。
const GRIP_W: f32 = 3.;
const GRIP_H: f32 = 48.;
/// 把手条距柄左缘的整像素内缩:`(柄宽 - 条宽) / 2` 向下取整。
const GRIP_INSET: f32 = ((HANDLE_W - GRIP_W) / 2.) as i32 as f32;
/// 骑线柄的 deferred 优先级:比右面板高一档。右面板全屏时左缘正好压在分界线上,
/// 柄得同时**画在**它上面、**命中**也在它上面;gpui-component 的弹层(100)与
/// 提示(200)仍画在柄之上(命中顺序另说,见 [`Grip`] 的代价一条)。
///
/// 光提高优先级只管得住绘制。gpui 的命中按 prepaint 顺序叠放,而 deferred 是逐轮
/// prepaint 的:嵌套在别的 deferred 里的要等下一轮,同一轮之内才按优先级排。右面板
/// 嵌在主内容的 deferred 里,在第二轮;柄若只包一层就在第一轮,画在右面板之上,
/// 命中却仍在它之下——全屏时悬停柄伸进主内容的那半边,条不出现、光标不变
/// (2026-10-28 审查时实测)。所以柄外面再包一层默认优先级的 deferred,推到第二轮,
/// 再靠这档优先级排在右面板之后。
const STRADDLE_PRIORITY: usize = crate::chrome::CONTENT_FLOAT_PRIORITY + 1;

/// 柄中段的把手条:悬停时浅色出现,按住时加深(2026-10-28 用户要求,只给左面板)。
///
/// 「按住」= 本轮拖拽进行中,由调用方从 [`crate::resize_drag::ResizeDrag::is_dragging`]
/// 读出来传入。不靠悬停:拖到上下限后光标会离开柄,单靠悬停条就会在拖动途中熄掉;
/// 也不等拖拽真正开始:同日用户补充「按住左键就该是深色」,而 gpui 要移动超过 2px
/// 才开始拖拽,所以一轮从按下算起(见 [`resize_handle`])。
///
/// 带把手条的柄**骑在分界线上**(用户要求把手「在线上并居中」):柄整体右移半个柄宽,
/// 中线与面板右缘重合,把手条随之一半落在面板、一半落在主内容上。面板容器会裁掉
/// 越界部分、主内容白纸又后画盖在面板上,所以柄改走 `deferred`(层级见
/// [`STRADDLE_PRIORITY`]):既不受裁切,也画在白纸之上,命中区也就同样骑线。
///
/// `deferred` 不带裁切,代价有两条:
/// - 面板可见宽度不足一个柄宽时,柄的左半会越出面板、落到左柱上——所以调用方在
///   那时不渲染柄(见 `SidebarPanel::render`);
/// - 它的命中排在所有非 deferred 元素与第一轮 deferred 之上。将来启用 gpui-component
///   的弹窗/抽屉时,遮罩画得比柄高、命中却在柄之下,柄会隔着遮罩被按到,届时要在
///   遮罩期间不渲染柄。
///
/// 只支持右缘:左缘柄(右面板)没有骑线方案,传 `Grip::None` 以外的值会 panic。
/// 真要给右面板加把手条,左缘柄要补回 [`PANEL_DIVIDER_W`] 描边、并补上骑线测试。
#[derive(Clone, Copy)]
pub(crate) enum Grip {
    /// 不画把手条,柄贴边留在面板内(右面板)。
    None,
    Idle,
    Dragging,
}

/// 面板内侧那条 1px 分隔线的宽度。**拖拽柄向左补回同一个量**,盖住那条线本身,
/// 让细线也可拖;右侧面板的 `border_l` 也引这里——两个值必须相等才盖得住。
///
/// 名字带 `PANEL_` 是为了与 `chrome::DIVIDER_W`(底栏图标间那条线槽)分开:两者都是 1,
/// 但是两个决定——底栏那条参与 17px 图标节奏的派生,这条只管柄与描边对齐。曾经同名同值
/// 各住一处,`right_panel.rs` 引这份、`status_bar.rs` 引那份,读者得自己确认它们是不是一回事。
pub(crate) const PANEL_DIVIDER_W: f32 = 1.;

/// 一次拖拽会话的宿主:规则给出动作,会话把它落到显隐生命周期上。
///
/// 只有两件事与拖拽有关——**开合的动词 (`open` / `close`) 不在这里**:它们是
/// [`RevealHost`] 那五个操作的一部分,两侧面板共用同一套默认实现,所以本 trait
/// 不再各写一份。
///
/// `Sized` 从 [`RevealHost`] 继承而来。
pub(crate) trait ResizeHost: RevealHost {
    /// 本宿主的拖拽载荷类型,见模块头注释「载荷类型为什么要两个」。
    type Drag: Render + Default + 'static;

    /// 鼠标移到窗口绝对 x 处,返回该做什么。规则在 [`crate::resize_drag`];实现方可以
    /// 在此之前记自己的账(右侧面板就借此登记「拖拽收起后按钮重开为最小宽度」)。
    fn drag_to(&mut self, x: f32) -> ResizeAction;

    /// 结束本轮拖拽:保留最后宽度,余下的移动一概忽略(下一轮开始才重新记锚)。
    fn stop_drag(&mut self);

    /// 本轮拖拽是否进行中(柄上按下左键起,到松手为止)。渲染要据此换色的宿主(左面板的
    /// 把手条)覆写它;它翻转时 [`resize_handle`](按下)与 [`track_resize`](结束)各自
    /// 主动请求重绘。
    fn is_dragging(&self) -> bool {
        false
    }
}

/// 会话面板(拖右缘)的拖拽载荷。**零大小、只在类型层面存在**——它的全部作用就是给
/// gpui 一个可比的 `TypeId`。刻意不带字段:行上没有任何要传的数据,带上字段只会
/// 让人以为它有。
///
/// `pub(crate)` 只为让两个宿主能在 [`ResizeHost::Drag`] 里点它的名。
#[derive(Default)]
pub(crate) struct PanelResizeDrag;

impl Render for PanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        // 拖拽值标记渲染为 Empty(无拖影),只在 drag session 里做类型匹配。
        Empty
    }
}

/// 右侧面板(拖左缘)的拖拽载荷。与 [`PanelResizeDrag`] 必须是**两个类型**,理由见
/// 模块头注释。
#[derive(Default)]
pub(crate) struct RightPanelResizeDrag;

impl Render for RightPanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

/// 把一轮拖拽的三条监听挂到持久宿主上。
///
/// 挂在**窗口根表面**而不是拖拽柄上:拖拽柄会随面板收起一起卸载,卸载之后还要继续
/// 收到本轮余下的移动与松手(反向拉开就发生在这个窗口里)。
///
/// 拖动态([`ResizeHost::is_dragging`])只在按下([`resize_handle`])与结束(这里的三格
/// 守卫)两处翻转,两处都自己 `notify`:两者都不改宽度。gpui 眼下在按下与松手后会顺手
/// 刷新整窗,但那是实现细节(理由同下面「仍然三条都留」),不拿它当重绘依据。中间的移动
/// 只推进锚点阶段、不改拖动态(由 `resize_drag` 的测试守)。
pub(crate) fn track_resize<H>(entity: &Entity<H>, surface: Div) -> Div
where
    H: ResizeHost,
{
    let resize = entity.clone();
    let release_in = entity.clone();
    let release_out = entity.clone();
    surface
        .on_drag_move::<H::Drag>(move |event, _, cx| {
            // 第三格:mouse-up 没送到时,只有这里还看得出左键已经松了。
            if event.event.pressed_button != Some(MouseButton::Left) {
                resize.update(cx, stop);
                return;
            }
            resize.update(cx, |host, cx| {
                // 穷尽 match:一条动作一次只做一件事(`ResizeAction` 的类型保证互斥)。
                match host.drag_to(f32::from(event.event.position.x)) {
                    ResizeAction::None => {}
                    // 宽度只影响布局,显隐生命周期没动过,得自己要求重绘。
                    ResizeAction::Resize => cx.notify(),
                    // 下面两条改的是目标态,`set_target` 内部按需 notify,这里不重复。
                    ResizeAction::Collapse => host.close(cx),
                    ResizeAction::Expand => host.open(cx),
                }
            });
        })
        .capture_any_mouse_up(move |event, _, cx| {
            // 第一格:松手落在本元素上。gpui 这条**按任何键都响**,所以自己判左键。
            if event.button == MouseButton::Left {
                release_in.update(cx, stop);
            }
        })
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
            // 第二格:松手落在别处或窗口外——只有这条接得住。
            release_out.update(cx, stop);
        })
}

/// 三格守卫共用的结束动作:结束本轮,拖动态若因此翻转就重绘。
fn stop<H: ResizeHost>(host: &mut H, cx: &mut Context<H>) {
    let was_dragging = host.is_dragging();
    host.stop_drag();
    if was_dragging {
        cx.notify();
    }
}

/// 拖拽柄:贴在面板被拖那条边上的透明热区;左面板的柄骑线并带把手条(见 [`Grip`])。
///
/// 它的形状是接口的一部分,不是各面板的样式选择,所以整条收在这里:必须 `absolute`
/// 贴边(CLAUDE.md「布局一律 flex」那条登记的例外)、必须 `occlude`(否则下层的手势
/// 会穿过去)、必须 `cursor_col_resize`,而且
/// 柄上按下左键时**必须重开一轮的锚点**——少调那一下,本轮会沿用上一轮的锚点、宽度当场
/// 跳一下(见 [`crate::resize_drag::ResizeDrag::begin`]),也不能只依赖松手事件清锚。
///
/// 重开放在按下、不放在 `on_drag`(2026-10-28 前在那里):gpui 要移动超过
/// `DRAG_THRESHOLD`(2px)才调 `on_drag`,按住不动的那段就不在本轮里,把手条没法一按下
/// 就加深。按下到拖拽开始之间不会有 `drag_move`(它要等 `active_drag`),锚点仍由拖拽
/// 开始后的首个移动来记,与原先等价;`on_drag` 只剩把载荷交给 gpui。
///
/// 返回**不透明元素**:柄的形状既然已经是接口的一部分,就不给调用方再叠样式的机会
/// (同 `chrome::chrome_icon` 那条)。
pub(crate) fn resize_handle<H>(
    id: &'static str,
    edge: ResizeEdge,
    grip: Grip,
    entity: &Entity<H>,
    begin: impl Fn(&mut H, &mut Context<H>) + 'static,
) -> impl IntoElement
where
    H: ResizeHost,
{
    let host = entity.clone();
    let handle = div()
        .id(id)
        .debug_selector(move || id.into())
        .group(id)
        .absolute()
        .top_0()
        .h_full()
        .w(px(HANDLE_W))
        .flex()
        .items_center()
        // 横向用整像素内缩而不是 justify_center,理由见 `GRIP_W`。
        .pl(px(GRIP_INSET))
        .cursor_col_resize()
        .occlude();
    let straddle = !matches!(grip, Grip::None);
    let bar = || div().w(px(GRIP_W)).h(px(GRIP_H)).rounded_full();
    let handle = match grip {
        Grip::None => handle,
        Grip::Idle => handle.child(
            bar()
                .bg(rgb(theme::RESIZE_GRIP))
                .invisible()
                .group_hover(id, |s| s.visible()),
        ),
        Grip::Dragging => handle.child(bar().bg(rgb(theme::RESIZE_GRIP_ACTIVE))),
    };
    // 穷尽 match 而不是 `when`:加第三条可拖的边时编译器会点这里。
    let handle = match (edge, straddle) {
        // 带把手条:柄中线落在面板右缘上(见 [`Grip`])。
        (ResizeEdge::Right, true) => handle.right(px(-HANDLE_W / 2.)),
        // 拖右缘:贴面板右缘。
        (ResizeEdge::Right, false) => handle.right_0(),
        // 拖左缘:贴左缘并向左补回描边宽度,让 1px 细线本身也在热区里。
        (ResizeEdge::Left, false) => handle.left(px(-PANEL_DIVIDER_W)),
        (ResizeEdge::Left, true) => {
            unreachable!("左缘柄没有骑线方案,见 Grip 的文档注释")
        }
    };
    let handle = handle
        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
            host.update(cx, |host, cx| {
                let was_dragging = host.is_dragging();
                begin(host, cx);
                if host.is_dragging() != was_dragging {
                    cx.notify();
                }
            });
        })
        .on_drag(<H::Drag as Default>::default(), |_, _, _, cx| {
            cx.new(|_| <H::Drag as Default>::default())
        });
    if straddle {
        // 外层 deferred 只负责把柄推到第二轮,理由见 `STRADDLE_PRIORITY`。
        deferred(deferred(handle).with_priority(STRADDLE_PRIORITY)).into_any_element()
    } else {
        handle.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::ResizeHost;
    use crate::right_panel::RightPanel;
    use crate::sidebar_panel::SidebarPanel;
    use std::any::TypeId;

    /// **两侧面板必须挂两个不同的拖拽载荷类型。**
    ///
    /// gpui 的 `on_drag_move::<T>` 只比对 `cx.active_drag` 里那个值的 `TypeId`
    /// (div.rs:342-345),而两条监听挂在同一个根 surface 上——合成一个类型,一次拖拽
    /// 就会同时驱动两侧面板(而且不会编译失败,只是面板莫名跟着动)。
    ///
    /// 钉的是「两个宿主实际用的类型」,不是「两个类型存在」:后者在前者坏掉时仍是绿的。
    #[test]
    fn the_two_hosts_use_distinct_drag_payloads() {
        assert_ne!(
            TypeId::of::<<SidebarPanel as ResizeHost>::Drag>(),
            TypeId::of::<<RightPanel as ResizeHost>::Drag>(),
            "两侧面板共用同一个拖拽载荷类型:一次拖拽会同时驱动两侧"
        );
    }
}
