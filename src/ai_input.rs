use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, Icon, Placement};

use crate::assets::icons;
use crate::chrome::{
    card_icon, elevated_surface, hover_ink, refined_tooltip, IconSurface, SurfaceLevel, BAR_SIZE,
    CONTENT_FLOAT_PRIORITY, DEFAULT_PANEL_WIDTH, ICON_SIZE, TEXT_LINE_H, TEXT_SIZE,
};
use crate::project::Project;
use crate::theme;

/// 卡的上限宽度。
///
/// 原取 760,是早期 Pencil 稿的设计几何(1600 窗下逐像素对齐);界面不对照设计稿之后
/// 这个数就没有外部依据了,只剩用户当场看着定。
///
/// **2026-09-19 一轮调整把区间夹出来了**:760 起手(用户「减小一点」)→ 700(「再小一点」)
/// → 600(「现在太小了」)→ 650(我按二分给的区间中点)→ **680**(用户直接点这个数)。
/// 注意最后一步**不是二分的结果**:650 与 700 的中点是 675,680 是用户自己报的值,
/// 没有推导依据,别去给它补一个——它比 650 大而没回到被否掉的 700,这是唯一的判断依据。
///
/// 2026-10-10 用户要求再加宽,上限由 680 调到 740;消息行共用这档宽度,继续与输入卡对齐。
/// 2026-10-28 用户要「宽度小一些」,收到 **700**:比 740 窄 40px 能一眼分辨,
/// 又没回到 680 那档(它之后用户嫌窄才加到 740)。同日用户「再小一些」,按同样 40px
/// 步幅收到 **660**——比 10-10 前被嫌窄的 680 还窄,以这次的明确要求为准。
///
/// 之前那次「感觉没啥变化」的教训仍然在——**别用 1–2px 的微调**试探,那种幅度用户读不出来,
/// 会合理怀疑没生效;要动就动到能一眼分辨的幅度,或者先夹出区间再走。
///
/// 它只是**上限**,纸更窄时卡照旧自适应收窄(见 `CARD_MARGIN`)。所以它和 `CARD_MARGIN`
/// 是两道闸:谁更紧谁生效。660 这档在常规窗口中仍由上限控制(见
/// `app/tests/input_card.rs::the_input_card_stops_at_its_width_cap`;那条测试量到 left≠常量 就说明
/// 边距那道闸已经接管,该往下收边距而不是继续调这里)。
///
/// 偶数宽会不会落半像素:**不会**,只要主内容也是偶数宽。默认窗 1520、会话面板默认 210
/// 时主内容 1310,`(1310 − 660) / 2 = 325`,卡 `origin.x = 210 + 325 = 535`,真机截图
/// 实测一致(2026-10-28)。早先 1600 窗时的同一笔账是 `1320 − 680 = 640`、`origin.x=420`。
/// 主内容宽是奇数(用户把面板拖到奇数宽)时卡会落半像素,那是拖拽的结果,不归这里管。
/// 所以这里不必为了「整数像素」那条准则强行取奇数——那条讲的是 31px 栏里的居中盒子,
/// 卡这种「容器与卡都偶数」的居中不适用。
pub(crate) const CARD_MAX_W: f32 = 660.;
/// 卡与纸边的恒定边距。纸更窄时卡收窄而不是被裁,小窗也不显霸屏;
/// 窗口尺寸下限保证「面板默认展开时卡仍至少有 400px 宽」(见 [`MIN_WINDOW_W`])。
const CARD_MARGIN: f32 = 48.;
const WORDMARK_CARD_GAP: f32 = 68.;
// 上下边距等量补偿，只抬高字标，保持输入卡和整体居中占位不变。
const WORDMARK_RAISE: f32 = 16.;
// 卡片单独下移，上下边距相抵，字标的位置不随整体居中重新计算。
const CARD_LOWER: f32 = 16.;
/// 工具栏实测最小宽度约 227px,留到 240px 才不必裁掉模型选择和发送钮。
pub(crate) const CARD_MIN_W: f32 = 240.;
/// 主内容分栏时给输入区留下的最小占位,含卡片两侧边距。
pub(crate) const INPUT_MIN_WIDTH: f32 = CARD_MIN_W + CARD_MARGIN * 2.;
/// 面板默认开着时卡至少还该有多宽——窗口宽度下限的**依据**。
/// 面板拖宽后若连最小输入区也放不下,由根布局自动收起左面板,不抬高窗口下限。
const CARD_COMFORT_W: f32 = 400.;
/// 窗口宽度下限。值是个决定(800),**关系由下面那条编译期断言守**:面板默认开
/// (`DEFAULT_PANEL_WIDTH`)时,主内容扣掉两侧边距后卡仍不窄于 [`CARD_COMFORT_W`]。
///
/// 以前 `main.rs` 直接写 800、注释说它由这几个数推出来;改 `CARD_MARGIN` 或面板默认宽时
/// 那边不响。(2026-08-16 前钉 1080,是「卡固定 760 不自适应」时代的旧决策,与后来的
/// 自适应意图脱节,导致缩窗时卡几乎不收窄、只涨边距。)
pub(crate) const MIN_WINDOW_W: f32 = 800.;
const _: () = assert!(
    MIN_WINDOW_W - DEFAULT_PANEL_WIDTH - CARD_MARGIN * 2. >= CARD_COMFORT_W,
    "窗口下限装不下「默认面板 + 两侧边距 + 舒适宽度的卡」,缩到最小时卡会被挤扁"
);
/// 卡面与项目托盘共用横向内衬。
const CARD_HORIZONTAL_PAD: f32 = 14.;
const CARD_BORDER_W: f32 = 1.;

/// 卡内容区的竖向节奏(自上而下,px)。总高 = 上下 1px 描边 + 这几段 + 托盘。
///
/// **2026-09-19 才提成常量**:在那之前这一串只写在 `input_card` 的注释里、没有任何东西守。
/// 用户要求「高度矮一点点」时,改之前得先对着注释反推总高是哪几段加起来的,而且改完
/// 没有测试会告诉他总高变了多少。横向的上限(见 `CARD_MAX_W`)早就是常量 + 测试,
/// 竖向却一直裸着——同一个几何两个待遇,这次补齐。
///
/// 总高由 `app/tests/input_card.rs::the_input_card_height_follows_its_rhythm` 按同一套加法量。
pub(crate) const CARD_TOP_PAD: f32 = 14.;
/// 文本行高。引擎默认 1.25rem=20,会让卡矮 3px,所以显式钉 23。
pub(crate) const CARD_LINE_H: f32 = 23.;
/// **文本行下方的留白——卡片唯一的弹性段。**
///
/// 「矮一点 / 高一点」只动这里,理由:顶留白与图标行都贴着视觉重心、动哪个都会让文字
/// 在卡里偏上或偏下;托盘高度是共用的 `BAR_SIZE`,改它会连累左柱/底栏的图标网格。
/// 段下方是空的,只有它是纯余量。
///
/// 阶梯:34(初值,当时是为了给 auto_grow 的多行留呼吸)→ 26(2026-09-19
/// 用户「输入卡的高度矮一点点」,总高 140 → 132)→ **29**(同日用户直接报「135」,
/// 总高 132 → 135)。
///
/// 注意 26 → 29 这次是**用户指定总高反推出来的**,不是又一次拍脑袋:总高由
/// `14 + 23 + x + 26 + 10 + 2 + 31` 组成,令它等于 135 解得 x = 29。以后用户再报一个
/// 总高,照这个式子解 x 就行,别去动别的段(理由见上)。上次取 −8 的大步、这次取 3 的
/// 小步并不矛盾:大步是因为当时用户只说「矮一点点」没有任何量、小步读不出来;
/// 这次他给了确切的 135。
///
/// 2026-10-28 用户「高一些」,没给数,照「矮一点点」那次的步幅反向走 8:29 → **37**,
/// 总高 135 → 143。同日「再高一些」,同步幅 37 → **45**,总高 143 → 151。
pub(crate) const CARD_TEXT_SLACK: f32 = 45.;
/// 底部图标行到卡底之间的留白。
pub(crate) const CARD_BOTTOM_PAD: f32 = 10.;

/// 空白聊天时用户点名的**总高**(px,含描边与项目托盘)。
/// 发送后隐藏托盘,只减少其 `BAR_SIZE` 占位,卡内竖向节奏保持不变。
///
/// 2026-09-19 用户直接报了这个数(「135」),所以它不是从哪段推出来的、也不能被
/// 哪一段的单独调整悄悄改掉——这条是需求本身。上一档是 132(来自「矮一点点」),
/// 再上一档 140(初值)。改这个数的唯一正当理由是用户又报了新数,或明确要求变高变矮
/// (2026-10-28「高一些」→ 143、「再高一些」→ 151,步幅见 `CARD_TEXT_SLACK`)。
///
/// 与旁边那组「竖向节奏」常量的关系:**它们是成分,这个是和**。这个和是需求本身
/// (用户报的数),所以它硬写着,不由成分算出来——由成分算的话它就永远等于成分之和,
/// 「用户要的高度有没有被悄悄改掉」这件事就没人守了。
///
/// 成分之和是否等于它,由下面那条**编译期**自检守;渲染有没有真的按成分走,由
/// `the_input_card_height_follows_its_rhythm` 守;渲染出来是不是这个数,由
/// `app/tests/input_card.rs::the_input_card_stays_the_height_the_user_asked_for` 守。
/// 三层缺一不可:少了编译期那条,把行高从 23 改成 30 会让成分与总高一起漂而测试全绿。
pub(crate) const CARD_TOTAL_H: f32 = 151.;
/// 底部图标行的高度 = 发送圆钮的直径,整行由它撑起来。
///
/// 与发送钮共用同一个常量(而不是两处各写 26):它是本行最高的元素,悄悄改钮的大小
/// 就会改卡的总高,那种改动不该无声无息。
pub(crate) const CARD_ICON_ROW_H: f32 = 26.;

/// 编译期自检:竖向节奏的成分之和必须等于用户点名的总高。
///
/// 用 `const _` 而不是测试,是因为「改了某一段却忘了改总高」这种漂移**不该等到跑测试
/// 才发现**——它在编译时就该硬失败。这也是 `CARD_TOTAL_H` 唯一的读者:它是需求记录,
/// 生产代码不拿它设尺寸(卡高是 auto_grow 撑出来的,写死会杀掉 1→8 行的自适应),
/// 但正因为不设尺寸,少了这条自检它就成了一个没人读、随时会烂掉的数。
const _: () = assert!(
    CARD_TOP_PAD
        + CARD_LINE_H
        + CARD_TEXT_SLACK
        + CARD_ICON_ROW_H
        + CARD_BOTTOM_PAD
        + 2.
        + BAR_SIZE
        == CARD_TOTAL_H,
    "竖向节奏的成分之和与 CARD_TOTAL_H 对不上:改了某一段就要同步改总高(或反之)"
);

/// AI 输入卡:**自带状态的组件**,不是纯函数。
///
/// 它是第五个 `Entity`(前四个见 `app.rs`),刻意打破「除那几个 Entity 外一律纯函数、
/// 状态由根视图持有并下传」那条约定,因为文本编辑的状态与接线本来整摊在根视图上:
/// - `TextareaState` 的创建、auto_grow / submit_on_enter / placeholder 三项配置、
///   内容变化重绘的 `observe`、Enter 与 Focus/Blur 的 `subscribe_in`——约 20 行,
///   全在 `RivusApp::new` 里。根视图因此得知道「什么是文本编辑」。
/// - 三个渲染输入(聚焦态、有无内容、项目路径)在 `RivusApp::render` 里算好再下传,
///   而且要穿过 `content.rs`——那一层收 5 个参数、把其中 4 个原样转发,自己只涂了
///   一层纸底。它已随本次改动删掉:纸底搬进 `app.rs` 的图层2 布局(那里本来就在
///   排图层2),卡自己的响应式几何搬进 [`Self::render`]。
///
/// **聚焦契约的两半现在同在本模块**:卡外按下失焦([`Self::render`] 的
/// `on_mouse_down_out`)与卡内按下不失焦([`input_card`] 里的 `stop_propagation`)
/// 是同一条规则的两面——少了后者,点进卡里会先触发前者,光标闪一下就断。
/// 这两半以前分居 `content.rs` 与本文件,没有任何东西把它们绑在一起。
pub struct AiInput {
    /// 编辑状态。2026-08-16 起 gpui-component 的输入 API 按模式拆分,auto_grow
    /// 只在多行档,所以是 `TextareaState` 而不是 `InputState`。
    state: Entity<TextareaState>,
    /// 当前工作文件夹(纯状态 Entity,不渲染;规则见 `project.rs`)。
    ///
    /// 根视图创建后与会话面板共享,两个选择入口始终操作同一个当前文件夹。
    project: Entity<Project>,
    /// 用户选定的 OpenDesign 字标,独立重绘波浪而不改变输入卡尺寸。
    wordmark: Entity<crate::wordmark::Wordmark>,
}

impl AiInput {
    pub fn new(project: Entity<Project>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 多行自动增高 1→8 行(超出内部滚动);点击输入区才聚焦,不默认聚焦;
        // Enter 提交、Shift+Enter 换行(submit_on_enter)
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("想做点什么？")
        });
        // 内容变化时重绘(发送钮空/有内容两态)。以前挂在 `RivusApp` 上,
        // 每敲一个字整棵树重绘一遍;现在只重绘本卡。
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&state, window, |_, state, ev: &InputEvent, window, cx| {
            // Enter 发送:与发送钮同一条规则、同一个实现(见 submit_draft)。
            if let InputEvent::PressEnter { shift: false, .. } = ev {
                submit_draft(state, window, cx);
            }
        })
        .detach();
        Self {
            state,
            project,
            wordmark: cx.new(crate::wordmark::Wordmark::new),
        }
    }
}

impl Render for AiInput {
    /// 字标与卡片整体对纸居中、随纸伸缩;卡片自身尺寸仍独立。
    ///
    /// 「有内容」在本模块计算,不再由根视图算好下传,与发送动作用
    /// 同一条判据(见 [`is_sendable`])——钮的亮法和按下去的效果不能各算一套。
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_text = is_sendable(&self.state.read(cx).value());
        let project_label = self.project.read(cx).label();
        let card = v_flex()
            .id("input-card")
            // 与 `id` 同值:测试要量「卡片有没有被挤出主内容区」(见
            // `app/tests/right_panel_layout.rs::fullscreen_never_moves_the_input_card`),
            // 而 `debug_bounds` 只认 `debug_selector`。
            .debug_selector(|| "input-card".into())
            // 宽度由外层共享给字标与卡片;卡高与输入行为仍在独立盒子内。
            .w_full()
            .mt(px(CARD_LOWER))
            .mb(px(-CARD_LOWER))
            // 点卡外任意处失焦(光标消失,卡片外观不变)。用 on_mouse_down_out:
            // 只响应「没点到卡」的按下,不拦卡本身的鼠标事件。
            //
            // **已知行为,本次刻意不动**:「卡外」对图层1 那些栏图标同样成立——点一下
            // 底栏搜索图标,输入卡也会失焦。按「点纸面才失焦」的语义那些不算纸面,但改它
            // 是行为变更而不是搬家,不在本次范围内。
            .on_mouse_down_out(|_, window, cx| window.blur(cx))
            // 托盘放在卡片下方,排在卡后绘制,盖住落向托盘的下方投影;卡顶与两侧
            // 保留投影(托盘在上方时为它裁掉的卡顶投影随之恢复)。
            // 整体在主内容浮层档,提示在 gpui-component 的 200 层,仍在最上。
            .child(
                deferred(
                    v_flex()
                        .child(input_card(&self.state, has_text))
                        .child(project_tray(&self.project, project_label)),
                )
                .with_priority(CONTENT_FLOAT_PRIORITY),
            );

        v_flex()
            .flex_1()
            .min_w_0()
            .max_w(px(CARD_MAX_W))
            .mx(px(CARD_MARGIN))
            .child(
                div()
                    .w_full()
                    .mt(px(-WORDMARK_RAISE))
                    .mb(px(WORDMARK_CARD_GAP + WORDMARK_RAISE))
                    .child(self.wordmark.clone()),
            )
            .child(card)
    }
}

/// 模型选择器目前只是陈列入口,尚未接入任何模型配置。
///
/// 静置色与同排的附件图标同源:都走 `IconSurface::Card`——输入卡三个着色点
/// (附件图标、本控件、项目托盘)要同一档静置灰,各写一份 `theme::TEXT_MUTED`
/// 就是同一个决定三处编码。加深终点仍与 chrome 一族同为 `ICON_STRONG`。
fn model_selector() -> impl IntoElement {
    h_flex()
        .id("model-selector")
        .debug_selector(|| "model-selector".into())
        .min_w_0()
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .text_color(rgb(IconSurface::Card.idle()))
        .hover(|s| s.text_color(rgb(hover_ink())))
        .child(
            // 常规字重:SEMIBOLD 在 12px 灰字上显重(2026-07-08 真机对比用户选定)
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .text_size(px(TEXT_SIZE))
                .child("Selecta Model"),
        )
        .child(
            // 当前工具行已按中心对齐;旧的下移 2px 补偿会使下拉符号低于文字视觉中心。
            div().child(
                Icon::empty()
                    .path(icons::CHEVRON_DOWN)
                    .size(px(icons::box_px(icons::CHEVRON_DOWN))),
            ),
        )
}

/// 草稿能否发送:去掉首尾空白后非空。
///
/// **发送钮的点亮态与 Enter 的动作判据必须是同一条。** 曾经两处各写一遍:`app.rs`
/// 的 Enter 分支内联 `.trim().is_empty()`,而发送钮吃的是 `app.rs` 上游算好的
/// `has_text` 布尔。同一条规则、两个实现,漂了的后果是钮亮着按下去没反应,或者
/// 反过来——钮灰着 Enter 却能发。现在两个入口连同这条判据同在本模块,
/// 所以它不必再 `pub`:外面没有第二种算法的入口。
///
/// `trim` 按 Unicode 空白算,所以全角空格(U+3000)也不算内容——中文输入法下
/// 很容易误打出来。
fn is_sendable(draft: &str) -> bool {
    !draft.trim().is_empty()
}

/// 尚未接入后端:发送 = 清空草稿。Enter 与发送钮共用这条路径。
fn submit_draft(input: &Entity<TextareaState>, window: &mut Window, cx: &mut App) -> bool {
    input.update(cx, |state, cx| {
        if !is_sendable(&state.value()) {
            return false;
        }
        state.set_value("", window, cx);
        true
    })
}

/// 发送钮:空草稿灰底不可点,有内容深底可点。
fn send_button(input: &Entity<TextareaState>, has_text: bool) -> impl IntoElement {
    let input = input.clone();
    div()
        .id("send-button")
        .debug_selector(|| "send-button".into())
        // 直径即底部图标行的高度(见 `CARD_ICON_ROW_H`),不再各写一份 26。
        .size(px(CARD_ICON_ROW_H))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(if has_text {
            theme::SEND_BG
        } else {
            theme::BORDER_STRONG
        }))
        .managed_tooltip_at(
            Placement::Top,
            refined_tooltip(if has_text {
                "发送消息"
            } else {
                "输入消息后发送"
            }),
        )
        .child(
            // 尺寸在 assets::icons 登记表上;资源入口保留箭头几何,避免箭杆被吸偏半像素。
            Icon::empty()
                .path(icons::ARROW_UP)
                .size(px(icons::box_px(icons::ARROW_UP)))
                .text_color(rgb(theme::SEND_FG)),
        )
        .when(has_text, |btn| {
            btn.cursor_pointer()
                .hover(|s| s.bg(rgb(theme::SEND_BG_HOVER)))
                .active(|s| s.bg(rgb(theme::SEND_BG)))
                .on_click(move |_, window, cx| {
                    submit_draft(&input, window, cx);
                })
        })
}

/// 卡底项目托盘:保留浅灰底和底部圆角,让容器本身清楚可见。
/// 顶边贴住输入卡,不加描边或阴影,也不承接卡片投影。
/// 条本身不可点;可点区只有里面的「图标+文字」组(悬停加深 + 手型,点击直接
/// 弹系统文件夹选择框)。图标与文字着色路径不同,悬停联动用 group + 子元素带 id。
fn project_tray(
    project: &Entity<Project>,
    project_label: Option<SharedString>,
) -> impl IntoElement {
    let project = project.clone();
    // 已选文件夹 → 只显示文件夹名称,悬停图标变 × 可清掉;
    // 未选 → 默认引导语,悬停图标开盖;点击(除 ×)都弹文件夹选择框
    let has_project = project_label.is_some();
    let label = project_label.unwrap_or_else(|| "选择工作文件夹".into());
    h_flex()
        // 左右各收 8px,宽度随输入卡伸缩。
        .mx(px(8.))
        // 与底栏同规格的横条(13px 图标的横条,且 (31-13)/2=9 落整像素);
        // 原 40 偏松,2026-08-16 随输入卡一起收紧。
        .h(px(BAR_SIZE))
        .flex_none()
        .items_center()
        .px(px(CARD_HORIZONTAL_PAD))
        .bg(rgb(theme::PANEL_SIDE_BG))
        .rounded_b(px(10.))
        .child(
            h_flex()
                .id("project-tray-hit")
                .debug_selector(|| "project-tray-hit".into())
                .group("project-tray-hit")
                .h_full()
                // 允许整组收窄到托盘内容宽:flex 子项默认 min-width=内容宽,
                // 不放开的话长路径会把组撑出托盘右缘,后面的截断无从生效
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .cursor_pointer()
                .on_click({
                    let project = project.clone();
                    move |_, window, cx| {
                        project.update(cx, |p, cx| p.pick(window, cx));
                    }
                })
                .child({
                    // 动态图标:悬停托盘时 folder 换脸——未选开盖(folder-open);
                    // 已选变 ×,点 × 清掉当前文件夹(mouse_down 截停,不触发行点击弹选择框)
                    let hover_path = if has_project {
                        icons::X
                    } else {
                        icons::FOLDER_OPEN
                    };
                    let clear = project.clone();
                    div()
                        .id("project-tray-icon")
                        .debug_selector(|| "project-tray-icon".into())
                        .flex()
                        .items_center()
                        .relative()
                        .top(px(1.))
                        // 静置色走 `IconSurface::Card`,与卡底那一行同档;
                        // 托盘底色沿用 `PANEL_SIDE_BG`。
                        // 2026-08-30 之前它留在 `theme::ICON` 中性灰,而隔 8px 的托盘文字
                        // 已是 `TEXT_MUTED` 蓝灰,同一条托盘里两个色族。
                        .text_color(rgb(IconSurface::Card.idle()))
                        .group_hover("project-tray-hit", |s| s.text_color(rgb(hover_ink())))
                        .when(has_project, |icon| {
                            icon.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    clear.update(cx, |p, cx| p.clear(cx));
                                })
                        })
                        .child(
                            div()
                                .relative()
                                .w(px(ICON_SIZE))
                                .h(px(ICON_SIZE))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .group_hover("project-tray-hit", |s| s.invisible())
                                        .child(
                                            Icon::empty()
                                                .path(icons::FOLDER)
                                                .size(px(icons::box_px(icons::FOLDER))),
                                        ),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .invisible()
                                        .group_hover("project-tray-hit", |s| s.visible())
                                        .child(
                                            Icon::empty()
                                                .path(hover_path)
                                                .size(px(icons::box_px(hover_path))),
                                        ),
                                ),
                        )
                })
                .child(
                    div()
                        .id("project-tray-text")
                        .debug_selector(|| "project-tray-text".into())
                        // 长文件夹名不换行、超宽在中段打点(…),保留名称两头,
                        // 不画出托盘右缘;短文本不受影响。
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        // 12px 而不是 13:13px 盒里 Lucide 的图形只有约 11px,13px 中文撑满整格,
                        // 并排看文字压过图标(2026-09-22 用户反馈,与会话面板入口行、右面板
                        // 快捷入口同一轮改);行高钉 17,不取 18:31px 托盘里偶数行盒居中落
                        // 半像素((31-18)/2 = 6.5),文字发虚、与图标错半格,奇数才落整。
                        .text_size(px(TEXT_SIZE))
                        .line_height(px(TEXT_LINE_H))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .group_hover("project-tray-hit", |s| s.text_color(rgb(hover_ink())))
                        .child(label),
                ),
        )
}

/// 输入卡本体(卡面、描边、阴影、文本区与底部图标行)。宽度由外层约束。
fn input_card(input: &Entity<TextareaState>, has_text: bool) -> impl IntoElement {
    elevated_surface(v_flex(), SurfaceLevel::InputCard)
        .w_full()
        .rounded(px(12.))
        .bg(rgb(theme::INPUT_BG))
        .border(px(CARD_BORDER_W))
        // 聚焦只显示光标,不加深卡片边框。
        .border_color(rgba(theme::CARD_BORDER))
        .px(px(CARD_HORIZONTAL_PAD))
        .pb(px(CARD_BOTTOM_PAD))
        // 文本输入区:appearance(false) 走生输入框(vendor 补丁保证引擎内边距为零,
        // 见 CLAUDE.md 依赖铁律),留白全由卡片统一控制;行高补回 23px(引擎默认
        // 1.25rem=20px,会让卡矮 3px)。
        // 包裹层是点击热区:图标行以上的整片(顶留白+文本行+下方空白,约卡面上 2/3)按下即聚焦出光标,
        // 不只文字基线;点在文字上时输入组件自会精确定位,这里的 focus 幂等不冲突。
        // 竖向节奏改成常量了(见 `CARD_TOP_PAD` 那一段,那里记着总高怎么算、
        // 以及「矮一点」该动哪一段)。引擎曾各塞 8px 内边距(卡高 141)已靠 vendor 补丁②
        // 归零,勿再调 pb 补偿引擎。
        .child(
            v_flex()
                .cursor_text()
                .pt(px(CARD_TOP_PAD))
                .pb(px(CARD_TEXT_SLACK))
                .child(
                    // Textarea 是 UI 层样式壳(Styled/appearance 可用);.small() 不再
                    // 存在——appearance(false) 下尺寸本就被下面显式样式全覆盖,删之无视觉差
                    Textarea::new(input)
                        .appearance(false)
                        .p_0()
                        .text_size(px(14.))
                        .line_height(px(CARD_LINE_H)),
                )
                .on_mouse_down(MouseButton::Left, {
                    let input = input.clone();
                    move |_, window, cx| {
                        input.update(cx, |state, cx| state.focus(window, cx));
                        // 拦截冒泡:卡内点击不到纸的 on_mouse_down_out,不触发 blur 闪断
                        cx.stop_propagation();
                    }
                }),
        )
        // 底部一行按中心对齐,让不同高度的附件、模型选择器与发送钮水平齐平。
        .child(
            h_flex()
                .w_full()
                .items_center()
                .gap(px(16.))
                // 附件图标走 card_icon(卡上静置色浅一档,见 chrome::IconSurface)。
                //
                // **已知未解决**:这枚 Lucide paperclip 是四条平行斜线,24 网格上间距 4
                // 单位、描边 2,缩到 13px 后描边 1.08px、间距 2.17px,抗锯齿把四条线糊成
                // 一团实墨——实测墨量 59.6px²(13×13 盒的 35%)、29 个近实心像素,是同排
                // chevron 的 5.7 倍、同族 folder 图标的 1.6 倍。2026-08-30 换浅静置色**只
                // 降了墨色、没动团块**(改前 59.0 → 改后 59.6,纹丝未动)。下一步是把
                // `stroke-width` 从 2 降到 1.5(浏览器快筛过:那一档四条线之间能看出缝),
                // 用户当时没点这一项,所以没动 svg。
                .child(card_icon(icons::PAPERCLIP, "添加附件", Placement::Top))
                .child(div().flex_1())
                .child(model_selector())
                .child(send_button(input, has_text)),
        )
}

#[cfg(test)]
mod tests {
    // 只导要测的纯函数:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui
    // 的巨型泛型元素类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制。
    use super::{is_sendable, AiInput};
    use crate::project::Project;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use gpui_component::input::InputEvent;

    fn input_card(cx: &mut TestAppContext) -> (Entity<AiInput>, VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let mut visual = cx.add_empty_window().clone();
        let input = visual.update(|window, cx| {
            let project = cx.new(|_| Project::new());
            cx.new(|cx| AiInput::new(project, window, cx))
        });
        (input, visual)
    }

    fn press_enter_with(draft: &str, input: &Entity<AiInput>, visual: &mut VisualTestContext) {
        visual.update(|window, cx| {
            let state = input.read(cx).state.clone();
            state.update(cx, |state, cx| {
                state.set_value(draft, window, cx);
                cx.emit(InputEvent::PressEnter {
                    secondary: false,
                    shift: false,
                });
            });
        });
        visual.run_until_parked();
    }

    /// 尚未接入后端:Enter 走发送路径,有内容的草稿被清空,空白草稿原样保留。
    #[gpui::test]
    fn enter_clears_only_a_sendable_draft(cx: &mut TestAppContext) {
        let (input, mut visual) = input_card(cx);
        press_enter_with("  \u{3000} ", &input, &mut visual);
        visual.read(|cx| assert_eq!(input.read(cx).state.read(cx).value(), "  \u{3000} "));
        press_enter_with("你好\n第二行", &input, &mut visual);
        visual.read(|cx| assert_eq!(input.read(cx).state.read(cx).value(), ""));
    }

    /// 空白草稿不可发送。这条同时决定发送钮的灰态与 Enter 的不动作——
    /// 两者共用本判据,不会出现「钮灰着 Enter 却能发」。
    #[test]
    fn a_blank_draft_is_not_sendable() {
        for blank in ["", " ", "\t", "\n", "  \n\t  "] {
            assert!(!is_sendable(blank), "{blank:?} 应当不可发送");
        }
    }

    /// 全角空格(U+3000)也不算内容——中文输入法下很容易误打出来,
    /// 按下去发一条「看不见的空消息」很怪。`trim` 按 Unicode 空白算,天然覆盖。
    #[test]
    fn a_full_width_space_is_still_blank() {
        assert!(!is_sendable("\u{3000}"));
        assert!(!is_sendable("\u{3000}\u{3000} "));
    }

    /// 有内容就可发送,首尾空白不影响判定(发送的内容本身不在这里裁剪——
    /// 这条只管「能不能发」)。
    #[test]
    fn a_draft_with_content_is_sendable() {
        for draft in ["a", "你好", "  你好  ", "\n内容\n", "\u{3000}内容"] {
            assert!(is_sendable(draft), "{draft:?} 应当可发送");
        }
    }
}
