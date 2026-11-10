//! 一轮拖拽的会话:把「拖拽调宽」的规则接到 gpui 事件上的那层接线。
//!
//! 规则本身在 [`crate::resize_drag`]——纯决策,不碰 `Context` / `Entity` / `Window`。
//! 本模块集中三段接线与弹层准入,让**「一轮拖拽该怎么改状态」只有一处编码**:
//!
//! - **开始**:[`resize_handle`] —— 贴在面板被拖那条边上的透明热区,柄上按下左键即开一轮;
//! - **进行**:`on_drag_move` —— 鼠标位置交给规则,动作落到显隐生命周期;
//! - **结束**:两条 mouse-up 监听 + `on_drag_move` 里一条「左键已松」兜底；弹层占用交互时立即结束旧轮。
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
//! - 删第三格(`pressed_button` 守卫)→ **红**:`releasing_the_collapsed_panel_commits_the_close`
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
//! ## 每个宿主一个载荷类型
//!
//! `on_drag_move::<T>` 的关卡是 `cx.active_drag` 里那个值的 `TypeId` 比对
//! (div.rs:360-370)——**载荷的类型身份是 gpui 唯一的判别依据**。监听挂在窗口根
//! surface 上(`app.rs`),再有可拖的宿主时它的监听也串在同一个 `Div` 上,合用一个类型
//! 就会让一次拖拽同时驱动两个宿主。[`ResizeHost::Drag`] 是关联类型、不是调用方传的参数:
//! 配错只可能「不响」,不可能响到别的宿主去。

use gpui::*;
use gpui_component::{ElementExt as _, GlobalState, WindowExt as _};

use crate::resize_drag::ResizeAction;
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
/// 骑线柄的 deferred 优先级:比主内容浮层([`crate::chrome::CONTENT_FLOAT_PRIORITY`])
/// 高一档。柄的右半落在主内容上,得**画在**主内容一侧的东西上面、**命中**也在它们上面;
/// gpui-component 的弹层(100)与提示(200)仍画在柄之上(命中顺序另说,见 [`Grip`] 的
/// 代价一条)。
///
/// 光提高优先级只管得住绘制。gpui 的命中按 prepaint 顺序叠放,而 deferred 是逐轮
/// prepaint 的:嵌套在别的 deferred 里的要等下一轮,同一轮之内才按优先级排。主内容的
/// 浮层(输入卡)嵌在主内容的 deferred 里,在第二轮;柄若只包一层就在第一轮,画在它们
/// 之上,命中却仍在它们之下。所以柄外面再包一层默认优先级的 deferred,推到第二轮,
/// 再靠这档优先级排在主内容浮层之后。
const STRADDLE_PRIORITY: usize = crate::chrome::CONTENT_FLOAT_PRIORITY + 1;

/// 柄中段的把手条:悬停时浅色出现,按住时加深(2026-10-28 用户要求,只给左面板)。
///
/// 「按住」= 本轮拖拽进行中,由 [`resize_handle`] 从宿主的拖动态派生。
/// 不靠悬停:拖到上下限后光标会离开柄,单靠悬停条就会在拖动途中熄掉;
/// 也不等拖拽真正开始:同日用户补充「按住左键就该是深色」,而 gpui 要移动超过 2px
/// 才开始拖拽,所以一轮从按下算起(见 [`resize_handle`])。
///
/// 带把手条的柄**骑在分界线上**(用户要求把手「在线上并居中」):柄整体右移半个柄宽,
/// 中线与面板右缘重合,把手条随之一半落在面板、一半落在主内容上。面板容器会裁掉
/// 越界部分、主内容白纸又后画盖在面板上,所以柄改走 `deferred`(层级见
/// [`STRADDLE_PRIORITY`]):既不受裁切,也画在白纸之上,命中区也就同样骑线。
///
/// `deferred` 不带裁切,显示资格由本模块统一处理:
/// - 面板可见宽度不足一个柄宽时,柄的左半会越出面板、落到左柱上,所以不渲染柄;
/// - 它的命中排在所有非 deferred 元素与第一轮 deferred 之上。弹层遮罩画得比柄高,
///   命中却可能在柄之下,所以弹层占用期间不渲染柄,并在持久宿主上结束旧拖拽。
#[derive(Clone, Copy)]
enum Grip {
    Idle,
    Dragging,
}

/// 一次拖拽会话的宿主:规则给出动作,会话把它落到显隐生命周期上。
///
/// 只有两件事与拖拽有关——**开合的动词 (`open` / `close`) 不在这里**:它们是
/// [`RevealHost`] 的默认方法,各宿主共用同一套实现,所以本 trait 不再各写一份。
///
/// `Sized` 从 [`RevealHost`] 继承而来。
pub(crate) trait ResizeHost: RevealHost {
    /// 本宿主的拖拽载荷类型,见模块头注释「每个宿主一个载荷类型」。
    type Drag: Render + Default + 'static;

    /// 鼠标移到窗口绝对 x 处,返回该做什么。规则在 [`crate::resize_drag`];实现方可以
    /// 在此之前记自己的账。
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
/// `pub(crate)` 只为让宿主能在 [`ResizeHost::Drag`] 里点它的名。
#[derive(Default)]
pub(crate) struct PanelResizeDrag;

impl Render for PanelResizeDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        // 拖拽值标记渲染为 Empty(无拖影),只在 drag session 里做类型匹配。
        Empty
    }
}

/// 把一轮拖拽的三条监听挂到持久宿主上。
///
/// 挂在**窗口根表面**而不是拖拽柄上:拖拽柄会随面板收起一起卸载,卸载之后还要继续
/// 收到本轮余下的移动与松手(反向拉开就发生在这个窗口里)。
///
/// 拖动态([`ResizeHost::is_dragging`])只在按下([`resize_handle`])与结束(这里的三格
/// 守卫或弹层中断)两处翻转,两处都自己 `notify`:两者都不改宽度。gpui 眼下在按下与松手后会顺手
/// 刷新整窗,但那是实现细节(理由同下面「仍然三条都留」),不拿它当重绘依据。中间的移动
/// 只推进锚点阶段、不改拖动态(由 `resize_drag` 的测试守)。
pub(crate) fn track_resize<H>(entity: &Entity<H>, surface: Div) -> Div
where
    H: ResizeHost,
{
    let admission = entity.clone();
    let resize = entity.clone();
    let release_in = entity.clone();
    let release_out = entity.clone();
    surface
        .on_prepaint(move |_, window, cx| {
            // 柄可能已随面板卸载；弹层出现时仍须在根表面结束旧轮,不能等下一次移动。
            if interaction_blocked(window, cx) {
                admission.update(cx, stop);
            }
        })
        .on_drag_move::<H::Drag>(move |event, window, cx| {
            // 第三格:mouse-up 没送到时,只有这里还看得出左键已经松了。
            // 同时核对实时弹层事实,补上弹层打开后新一帧尚未兑现的事件间隙。
            if event.event.pressed_button != Some(MouseButton::Left)
                || interaction_blocked(window, cx)
            {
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

/// 三格守卫与弹层中断共用的结束动作:结束本轮,拖动态若因此翻转就重绘。
fn stop<H: ResizeHost>(host: &mut H, cx: &mut Context<H>) {
    let was_dragging = host.is_dragging();
    host.stop_drag();
    if was_dragging {
        cx.notify();
    }
}

/// 读取弹层本身持有的注册事实,不另存会漏掉关闭或卸载的开合标记。
fn interaction_blocked(window: &mut Window, cx: &mut App) -> bool {
    GlobalState::is_in_deferred_context(cx) || window.has_active_dialog(cx)
}

/// 拖拽柄:骑在面板右缘上的透明热区,中段带把手条(见 [`Grip`])。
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
/// 可见宽度来自宿主本帧的显隐样本;是否放得下柄、弹层是否占用交互和把手条深浅都在本模块决定。
pub(crate) fn resize_handle<H>(
    id: &'static str,
    visible_width: f32,
    entity: &Entity<H>,
    begin: impl Fn(&mut H, &mut Context<H>) + 'static,
    colors: &'static theme::Palette,
) -> impl IntoElement
where
    H: ResizeHost,
{
    ResizeHandle {
        id,
        visible_width,
        entity: entity.clone(),
        begin,
        colors,
    }
}

#[derive(IntoElement)]
struct ResizeHandle<H: ResizeHost, F: Fn(&mut H, &mut Context<H>) + 'static> {
    id: &'static str,
    visible_width: f32,
    entity: Entity<H>,
    begin: F,
    colors: &'static theme::Palette,
}

impl<H, F> RenderOnce for ResizeHandle<H, F>
where
    H: ResizeHost,
    F: Fn(&mut H, &mut Context<H>) + 'static,
{
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.visible_width < HANDLE_W || interaction_blocked(window, cx) {
            return Empty.into_any_element();
        }
        let Self {
            id,
            entity,
            begin,
            colors,
            ..
        } = self;
        let grip = if entity.read(cx).is_dragging() {
            Grip::Dragging
        } else {
            Grip::Idle
        };
        let drag_host = entity.clone();
        let bar = div().w(px(GRIP_W)).h(px(GRIP_H)).rounded_full();
        let bar = match grip {
            Grip::Idle => bar
                .bg(rgb(colors.resize_grip))
                .invisible()
                .group_hover(id, |s| s.visible()),
            Grip::Dragging => bar.bg(rgb(colors.resize_grip_active)),
        };
        let handle = div()
            .id(id)
            .debug_selector(move || id.into())
            .group(id)
            .absolute()
            .top_0()
            // 柄中线落在面板右缘上(见 [`Grip`])。
            .right(px(-HANDLE_W / 2.))
            .h_full()
            .w(px(HANDLE_W))
            .flex()
            .items_center()
            // 横向用整像素内缩而不是 justify_center,理由见 `GRIP_W`。
            .pl(px(GRIP_INSET))
            .cursor_col_resize()
            .occlude()
            .child(bar)
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if interaction_blocked(window, cx) {
                    entity.update(cx, stop);
                    return;
                }
                entity.update(cx, |host, cx| {
                    let was_dragging = host.is_dragging();
                    begin(host, cx);
                    if host.is_dragging() != was_dragging {
                        cx.notify();
                    }
                });
            })
            .on_drag(<H::Drag as Default>::default(), move |_, _, window, cx| {
                if interaction_blocked(window, cx) {
                    drag_host.update(cx, stop);
                }
                cx.new(|_| <H::Drag as Default>::default())
            });
        // 外层 deferred 只负责把柄推到第二轮,理由见 `STRADDLE_PRIORITY`。
        deferred(deferred(handle).with_priority(STRADDLE_PRIORITY)).into_any_element()
    }
}
