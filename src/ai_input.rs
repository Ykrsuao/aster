use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Enter, InputEvent, Textarea, TextareaState};
use gpui_component::tooltip::ManagedTooltipExt as _;
use gpui_component::{h_flex, v_flex, Icon, Placement};

use crate::assets::icons;
use crate::chrome::{
    attachment_icon, refined_tooltip, IconSurface, CONTENT_FLOAT_PRIORITY, DEFAULT_PANEL_WIDTH,
    NAV_ITEM_INSET, TEXT_LINE_H, TEXT_SIZE,
};
use crate::edge_gesture::PointerRegion;
use crate::preferences::{Preferences, SendShortcut};
use crate::project::Project;
use crate::sidebar_panel::{Mode, ModeSwitch};
use crate::theme;

mod code_page;
mod environments;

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
/// 是两道闸:谁更紧谁生效。当前宽度在常规窗口中仍由上限控制(见
/// `app/tests/input_card.rs::the_input_card_stops_at_its_width_cap`;那条测试量到 left≠常量 就说明
/// 边距那道闸已经接管,该往下收边距而不是继续调这里)。
///
/// 居中留白为 `(主内容宽度 − CARD_MAX_W) / 2`，两者同为偶数时落在整数像素。
/// 窗口或面板改变主内容宽度的奇偶性时，居中留白可能含半像素；
/// 卡片上限独立配置，始终按主内容的可用空间居中。
pub(crate) const CARD_MAX_W: f32 = 800.;
/// 卡与纸边的恒定边距。纸更窄时卡收窄而不是被裁,小窗也不显霸屏;
/// 窗口尺寸下限保证「面板默认展开时卡仍至少有 400px 宽」(见 [`MIN_WINDOW_W`])。
const CARD_MARGIN: f32 = 48.;
/// 输入卡与卡外工具栏共用 8px 底部留白,避开底栏最底部的 6px 触发带。
pub(crate) const CODE_CARD_BOTTOM_GAP: f32 = NAV_ITEM_INSET * 2.;
/// Work 输入卡与托盘整体距纸面底边保留 16px 留白，配合输入列 6px 窄底缘保护。
pub(crate) const WORK_CARD_BOTTOM_GAP: f32 = NAV_ITEM_INSET * 4.;
// Work 字标在上方弹性区内略微下沉，保持原有中上部视觉重心。
const WORK_WORDMARK_LOWER: f32 = 2.;
/// Work 工具栏实测最小宽度约 227px,留到 240px 才不必裁掉模型选择和发送钮。
pub(crate) const CARD_MIN_W: f32 = 240.;
/// 主内容至少要给输入区留下的宽度,含卡片两侧边距;放不下时左面板让位(`space_budget.rs`)。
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
/// 卡面内容的横向内衬。
pub(crate) const CARD_HORIZONTAL_PAD: f32 = 14.;
/// 同行控件之间保留间距,文本区占用按钮之间的剩余宽度。
const CARD_CONTROL_GAP: f32 = 16.;
/// 命中区内衬独立于托盘外侧留白,图标对齐时仍保留宽松的悬停框。
pub(crate) const TRAY_HIT_HORIZONTAL_PAD: f32 = 12.;
/// 胶囊比原有 25px 命中区略高，保留更圆润的悬停轮廓。
const TRAY_HIT_H: f32 = TEXT_LINE_H + NAV_ITEM_INSET * 2. + 2.;
/// 高度的一半作为圆角半径，绘制完整半圆端头。
const TRAY_HIT_RADIUS: f32 = TRAY_HIT_H / 2.;
/// 托盘电脑与文件夹统一使用紧凑的图文间距。
const TRAY_LABEL_GAP: f32 = 6.;
const CARD_BORDER_W: f32 = 1.;
// GPUI 将描边吸附到整设备像素，降低透明度可减轻轮廓而不改变布局占位。
const INPUT_BORDER_OPACITY: f32 = 0.75;
const CARD_RADIUS: f32 = 8.;
/// 输入卡本体圆角；复用 `card_surface` 的小卡与表单维持 `CARD_RADIUS`。
const INPUT_CARD_RADIUS: f32 = 19.;
/// 白卡在浅灰托盘左右与底部的内缩，外框圆角按同心规则顺加。
pub(crate) const TRAY_INSET: f32 = 4.;
const TRAY_RADIUS: f32 = INPUT_CARD_RADIUS + TRAY_INSET;
/// 托盘顶部目录区独立于栏高;奇数高度配合奇数行盒,居中仍落整像素，
/// 同时让 27px 悬停胶囊上下各有 8px 留白。
pub(crate) const TRAY_BOTTOM_H: f32 = 43.;

/// 卡内容区的竖向节奏(自上而下,px)。托盘总高 = 上下 1px 描边 + 这几段 + 底部空间。
///
/// **2026-09-19 才提成常量**:在那之前这一串只写在 `input_card` 的注释里、没有任何东西守。
/// 用户要求「高度矮一点点」时,改之前得先对着注释反推总高是哪几段加起来的,而且改完
/// 没有测试会告诉他总高变了多少。横向的上限(见 `CARD_MAX_W`)早就是常量 + 测试,
/// 竖向却一直裸着——同一个几何两个待遇,这次补齐。
///
/// 总高由 `app/tests/input_card.rs::the_input_card_height_follows_its_rhythm` 按同一套加法量。
pub(crate) const CARD_TOP_PAD: f32 = 10.;
/// 文本行高。引擎默认 1.25rem=20,会让卡矮 3px,所以显式钉 23。
pub(crate) const CARD_LINE_H: f32 = 23.;
/// **Work 模式文本行下方的留白——卡片唯一的弹性段。**
///
/// 「矮一点 / 高一点」只动这里,理由:顶留白与图标行都贴着视觉重心、动哪个都会让文字
/// 在卡里偏上或偏下;托盘底部空间由 `TRAY_BOTTOM_H` 独立决定。
/// 段下方是空的,只有它是纯余量。
///
/// 阶梯:34(初值,当时是为了给 auto_grow 的多行留呼吸)→ 26(2026-09-19
/// 用户「输入卡的高度矮一点点」,总高 140 → 132)→ **29**(同日用户直接报「135」,
/// 总高 132 → 135)。
///
/// 注意 26 → 29 这次是**用户指定总高反推出来的**,不是又一次拍脑袋:总高由
/// `14 + 23 + x + 26 + 10 + 2 + 31` 组成,令它等于 135 解得 x = 29。以后用户再报一个
/// 总高,照编译期自检那条加法解 x 就行(托盘底部那一项现在是 `TRAY_BOTTOM_H`,不再是 31),
/// 别去动别的段(理由见上)。上次取 −8 的大步、这次取 3 的
/// 小步并不矛盾:大步是因为当时用户只说「矮一点点」没有任何量、小步读不出来;
/// 这次他给了确切的 135。
///
/// 2026-10-28 用户「高一些」,没给数,照「矮一点点」那次的步幅反向走 8:29 → **37**,
/// 总高 135 → 143。同日「再高一些」,同步幅 37 → **45**,总高 143 → 151。
pub(crate) const CARD_TEXT_SLACK: f32 = 14.;
/// 底部图标行到卡底之间的留白。
pub(crate) const CARD_BOTTOM_PAD: f32 = 7.;

/// Work 空白聊天时用户点名的**托盘总高**(px,含输入卡描边与底部空间)。
/// 输入卡在托盘内,底部为工作文件夹入口留出空间。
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
pub(crate) const CARD_TOTAL_H: f32 = 131.;
/// 底部图标行的高度 = 圆角正方形发送按钮的边长,整行由它撑起来。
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
        + CARD_BORDER_W * 2.
        + TRAY_BOTTOM_H
        + TRAY_INSET
        + CARD_BORDER_W * 2.
        == CARD_TOTAL_H,
    "竖向节奏的成分之和与 CARD_TOTAL_H 对不上:改了某一段就要同步改总高(或反之)"
);

/// AI 输入卡:**自带状态的组件**,不是纯函数。
///
/// 它是第五个 `Entity`(前四个见 `app.rs`),刻意打破「除那几个 Entity 外一律纯函数、
/// 状态由根视图持有并下传」那条约定,因为文本编辑的状态与接线本来整摊在根视图上:
/// - `TextareaState` 的创建、auto_grow / submit_on_enter / placeholder 三项配置、
///   内容变化重绘的 `observe`、Enter 与 Focus/Blur 的 `subscribe_in`——约 20 行,
///   全在 `AsterApp::new` 里。根视图因此得知道「什么是文本编辑」。
/// - 三个渲染输入(聚焦态、有无内容、项目路径)在 `AsterApp::render` 里算好再下传,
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
    /// 与面板共用模式来源,切换布局不重建编辑状态。
    mode_switch: Entity<ModeSwitch>,
    /// 环境配置与选中项由中央入口和卡外工具栏共用。
    environments: Entity<environments::Environments>,
    /// 本帧输入列的可见范围,包括卡片底部留白,由正常布局测量。
    input_column_bounds: Option<Bounds<Pixels>>,
}

impl AiInput {
    pub fn new(
        project: Entity<Project>,
        mode_switch: Entity<ModeSwitch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // 多行自动增高 1→8 行(超出内部滚动);点击输入区才聚焦,不默认聚焦;
        // Shift+Enter 由编辑器换行；普通 Enter 的含义从当前输入偏好派生。
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder(input_placeholder(mode_switch.read(cx).current()))
        });
        // 内容变化时重绘(发送钮空/有内容两态)。以前挂在 `AsterApp` 上,
        // 每敲一个字整棵树重绘一遍;现在只重绘本卡。
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        let environments = cx.new(|_| environments::Environments::new(project.clone()));
        cx.observe(&environments, |_, _, cx| cx.notify()).detach();
        // 模式只更新提示语，不重建编辑器；滑块动画的通知不重复改写相同文案。
        cx.observe_in(&mode_switch, window, |input, mode_switch, window, cx| {
            let placeholder = input_placeholder(mode_switch.read(cx).current());
            input.state.update(cx, |state, cx| {
                if state.presentation().placeholder().as_ref() != placeholder {
                    state.set_placeholder(placeholder, window, cx);
                }
            });
        })
        .detach();
        cx.subscribe_in(&state, window, |_, state, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter {
                secondary,
                shift: false,
            } = ev
            {
                // 保持 submit_on_enter 开启，避免发送组合键在空草稿中先插入换行。
                // replace 同时处理光标与选区，让普通 Enter 保留正常编辑语义。
                if Preferences::send_shortcut(cx) == SendShortcut::ModifiedEnter && !secondary {
                    state.update(cx, |state, cx| state.replace("\n", window, cx));
                } else {
                    submit_draft(state, window, cx);
                }
            }
        })
        .detach();
        Self {
            state,
            project,
            mode_switch,
            environments,
            input_column_bounds: None,
        }
    }

    /// 输入列与底部留白共用窄底缘入口,避免操作底部按钮或模型栏时把输入区顶走。
    /// 主区内容只在挂载输入卡时查询这里；卡内只判断实际可见范围。
    pub(crate) fn pointer_region(&self, position: Point<Pixels>) -> PointerRegion {
        if self
            .input_column_bounds
            .is_some_and(|bounds| bounds.contains(&position))
        {
            PointerRegion::InputColumn
        } else {
            PointerRegion::Normal
        }
    }
}

impl Render for AiInput {
    /// Work 将字标与托盘整体居中，Code 在环境与目录入口下方停靠输入卡。
    /// 两种布局使用同一份编辑状态,卡片增高与模式切换都保留草稿。
    ///
    /// 「有内容」在本模块计算,不再由根视图算好下传,与发送动作用
    /// 同一条判据(见 [`is_sendable`])——钮的亮法和按下去的效果不能各算一套。
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = theme::colors(cx);
        let mode = self.mode_switch.read(cx).current();
        let has_text = is_sendable(&self.state.read(cx).value());
        let surface = match mode {
            Mode::Work => project_tray(
                &self.state,
                has_text,
                &self.project,
                self.project.read(cx).label(),
                colors,
            )
            .into_any_element(),
            Mode::Code => v_flex()
                .w_full()
                // 独立卡面自行画完整边框,模型入口在卡面外另占一行。
                .child(input_card(&self.state, has_text, Mode::Code, colors))
                .child(code_page::context_bar(
                    &self.project,
                    &self.environments,
                    colors,
                    cx,
                ))
                .into_any_element(),
        };
        let draft_focus = self.state.focus_handle(cx);
        let card = v_flex()
            .id("input-card")
            // 与 `id` 同值:测试要量卡片的位置与尺寸(见 `app/tests/input_card.rs`),
            // 而 `debug_bounds` 只认 `debug_selector`。
            .debug_selector(|| "input-card".into())
            // 只截住草稿已处理的 Enter；卡外菜单的搜索框仍需向菜单传播确认。
            .on_action(move |_: &Enter, window, cx| {
                if draft_focus.is_focused(window) {
                    cx.stop_propagation();
                } else {
                    cx.propagate();
                }
            })
            // 宽度由外层共享给字标与卡片;卡高与输入行为仍在独立盒子内。
            .w_full()
            .flex_none()
            // 点卡外任意处失焦(光标消失,卡片外观不变)。用 on_mouse_down_out:
            // 只响应「没点到卡」的按下,不拦卡本身的鼠标事件。
            //
            // **已知行为,本次刻意不动**:「卡外」对图层1 那些栏图标同样成立——点一下
            // 底栏面板开关,输入卡也会失焦。按「点纸面才失焦」的语义那些不算纸面,但改它
            // 是行为变更而不是搬家,不在本次范围内。
            .on_mouse_down_out(|_, window, cx| window.blur(cx))
            // 整体在主内容浮层档,提示在 gpui-component 的 200 层,仍在最上。
            .child(deferred(surface).with_priority(CONTENT_FLOAT_PRIORITY));

        let measure = cx.entity();
        let column = v_flex()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .min_h_0()
            .max_w(px(CARD_MAX_W))
            .mx(px(CARD_MARGIN))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let visible = bounds.intersect(&window.content_mask().bounds);
                        // 只记本帧范围,不发 notify,避免测量触发额外布局。
                        measure.update(cx, |input, _| input.input_column_bounds = Some(visible));
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        match mode {
            Mode::Work => h_flex()
                .size_full()
                .min_w_0()
                .min_h_0()
                .justify_center()
                .child(
                    column
                        .pb(px(WORK_CARD_BOTTOM_GAP))
                        .child(
                            v_flex()
                                .w_full()
                                .flex_1()
                                .min_h_0()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .w_full()
                                        .mt(px(WORK_WORDMARK_LOWER))
                                        .mb(px(-WORK_WORDMARK_LOWER))
                                        .child(crate::wordmark::wordmark(colors, window)),
                                ),
                        )
                        .child(card),
                )
                .into_any_element(),
            Mode::Code => {
                let column = column
                    .pb(px(CODE_CARD_BOTTOM_GAP))
                    .child(code_page::setup(
                        &self.project,
                        &self.environments,
                        colors,
                        cx,
                    ))
                    .child(card);
                v_flex()
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .child(code_page::header(colors))
                    .child(
                        h_flex()
                            .w_full()
                            .flex_1()
                            .min_h_0()
                            .justify_center()
                            .child(column),
                    )
                    .into_any_element()
            }
        }
    }
}

fn input_placeholder(mode: Mode) -> &'static str {
    match mode {
        Mode::Work => "此刻在想什么？",
        Mode::Code => "描述任务或提出问题",
    }
}

/// 模型仍是占位，与输入空态共用前景色。
fn model_label(colors: &'static theme::Palette) -> impl IntoElement {
    div()
        .id("model-selector")
        .debug_selector(|| "model-selector".into())
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_middle()
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .font_weight(FontWeight::NORMAL)
        .text_color(rgb(colors.text_placeholder))
        .child("默认模型")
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

/// 尚未接入后端，Enter 与发送钮共用清空有效草稿的路径。
fn submit_draft(input: &Entity<TextareaState>, window: &mut Window, cx: &mut App) -> bool {
    input.update(cx, |state, cx| {
        if !is_sendable(&state.value()) {
            return false;
        }
        state.set_value("", window, cx);
        true
    })
}

/// 空草稿使用弱化前景且不可点,有内容时按主题显示高对比度前景。
fn send_button(
    input: &Entity<TextareaState>,
    has_text: bool,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let input = input.clone();
    div()
        .id("send-button")
        .debug_selector(|| "send-button".into())
        // 边长即底部图标行的高度(见 `CARD_ICON_ROW_H`),不再各写一份 26。
        .size(px(CARD_ICON_ROW_H))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(if has_text {
            colors.send_bg
        } else {
            colors.send_disabled_bg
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
                .text_color(rgb(if has_text {
                    colors.send_fg
                } else {
                    colors.send_disabled_fg
                })),
        )
        .when(has_text, |btn| {
            btn.cursor_pointer()
                .hover(|s| s.bg(rgb(colors.send_bg_hover)))
                .active(|s| s.bg(rgb(colors.send_bg_active)))
                .on_click(move |_, window, cx| {
                    submit_draft(&input, window, cx);
                })
        })
}

/// 托盘四周包住内缩后的输入卡,顶部留出电脑标识与目录选择的空间。
/// 白卡与托盘不再共边，双方各自绘制完整轮廓与同心圆角。
fn project_tray(
    input: &Entity<TextareaState>,
    has_text: bool,
    project: &Entity<Project>,
    project_label: Option<SharedString>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    v_flex()
        .debug_selector(|| "project-tray".into())
        .w_full()
        .items_start()
        .bg(rgb(colors.tray_bg))
        .rounded(px(TRAY_RADIUS))
        .border(px(CARD_BORDER_W))
        .border_color(rgba(colors.card_border).opacity(INPUT_BORDER_OPACITY))
        .px(px(TRAY_INSET))
        .pb(px(TRAY_INSET))
        .child(project_picker(project, project_label, colors))
        .child(input_card(input, has_text, Mode::Work, colors))
}

/// 电脑标识与工作文件夹入口在托盘顶行垂直居中，共用胶囊悬停反馈，只有目录组可点。
/// 图标与文字着色路径不同,悬停联动用 group + 子元素带 id。
fn project_picker(
    project: &Entity<Project>,
    project_label: Option<SharedString>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let project = project.clone();
    // 已选文件夹 → 只显示文件夹名称,悬停图标变 × 可清掉;
    // 未选 → 静态文件夹与默认引导语;点击(除 ×)都弹文件夹选择框。
    let has_project = project_label.is_some();
    let label = project_label.unwrap_or_else(|| "选择文件夹".into());
    // 电脑图标与 Code 共用半宽补偿，整列与下方附件中心对齐。
    let horizontal_pad = CARD_BORDER_W + CARD_HORIZONTAL_PAD - TRAY_HIT_HORIZONTAL_PAD;
    let computer = environments::ExecutionTarget::Computer;
    let ink = IconSurface::Tray;
    // 电脑标识保持固定宽度，目录名称在右侧剩余空间内截断。
    h_flex()
        .debug_selector(|| "project-picker".into())
        .w_full()
        .h(px(TRAY_BOTTOM_H))
        .flex_none()
        .pl(px(horizontal_pad))
        .pr(px(CARD_BORDER_W + CARD_HORIZONTAL_PAD))
        .items_center()
        .child(
            h_flex()
                .id("project-tray-computer")
                .debug_selector(|| "project-tray-computer".into())
                .group("project-tray-computer")
                .flex_none()
                .h(px(TRAY_HIT_H))
                .px(px(TRAY_HIT_HORIZONTAL_PAD))
                .gap(px(TRAY_LABEL_GAP))
                .rounded(px(TRAY_HIT_RADIUS))
                .hover(|style| style.bg(rgb(colors.row_bg_hover)))
                .relative()
                .text_size(px(TEXT_SIZE))
                .line_height(px(TEXT_LINE_H))
                .text_color(rgb(ink.idle(colors)))
                .child(
                    environment_icon("project-tray-computer-icon", computer.icon())
                        .id("project-tray-computer-icon")
                        .text_color(rgb(ink.idle(colors)))
                        .group_hover("project-tray-computer", move |style| {
                            style.text_color(rgb(ink.hovered(colors)))
                        }),
                )
                .child(
                    div()
                        .id("project-tray-computer-text")
                        .debug_selector(|| "project-tray-computer-text".into())
                        .whitespace_nowrap()
                        .group_hover("project-tray-computer", move |style| {
                            style.text_color(rgb(ink.hovered(colors)))
                        })
                        .child(computer.label()),
                )
                .child(
                    tray_chevron("project-tray-computer-chevron")
                        .id("project-tray-computer-chevron")
                        .text_color(rgb(ink.idle(colors)))
                        .group_hover("project-tray-computer", move |style| {
                            style.text_color(rgb(ink.hovered(colors)))
                        }),
                ),
        )
        .child(project_picker_hit(project, has_project, label, colors))
}

/// 两种模式共用电脑图标的尺寸与附件中轴补偿，垂直位置由所在行决定。
fn environment_icon(selector: &'static str, path: &'static str) -> Div {
    h_flex()
        .debug_selector(move || selector.into())
        .flex_none()
        .w(px(icons::box_px(icons::MONITOR)))
        .justify_center()
        .ml(px((icons::box_px(icons::PLUS_ATTACHMENT)
            - icons::box_px(icons::MONITOR))
            / 2.))
        .child(
            Icon::empty()
                .path(path)
                .size(px(icons::box_px(path)))
                .flex_none(),
        )
}

/// 托盘名称后的轻量下拉提示，与托盘文字同色并保留固定宽度。
fn tray_chevron(selector: &'static str) -> Div {
    h_flex()
        .debug_selector(move || selector.into())
        .size(px(icons::box_px(icons::CHEVRON_DOWN)))
        // 箭头盒内自带留白，外侧间距收至 4px，使可见轮廓贴近名称。
        .ml(px(NAV_ITEM_INSET - TRAY_LABEL_GAP))
        .flex_none()
        .items_center()
        .justify_center()
        .child(
            Icon::empty()
                .path(icons::CHEVRON_DOWN)
                .size(px(icons::box_px(icons::CHEVRON_DOWN))),
        )
}

/// 目录选择入口的点击组:图标与名称共用胶囊悬停底框,长名称收窄并在中段打点。
fn project_picker_hit(
    project: Entity<Project>,
    has_project: bool,
    label: SharedString,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let ink = IconSurface::Tray;
    h_flex()
        .id("project-tray-hit")
        .debug_selector(|| "project-tray-hit".into())
        .group("project-tray-hit")
        .h(px(TRAY_HIT_H))
        .px(px(TRAY_HIT_HORIZONTAL_PAD))
        // 允许整组收窄到托盘内容宽:flex 子项默认 min-width=内容宽,
        // 不放开的话长路径会把组撑出托盘右缘,后面的截断无从生效
        .min_w_0()
        .items_center()
        .gap(px(TRAY_LABEL_GAP))
        .rounded(px(TRAY_HIT_RADIUS))
        .hover(|style| style.bg(rgb(colors.row_bg_hover)))
        .relative()
        .cursor_pointer()
        .on_click({
            let project = project.clone();
            move |_, window, cx| {
                project.update(cx, |p, cx| p.pick(window, cx));
            }
        })
        .child({
            // 文件夹保持静态;已选时的 × 是清除入口,不触发文件夹开合。
            let folder_size = icons::box_px(icons::FOLDER_TRAY);
            let clear = project.clone();
            div()
                .id("project-tray-icon")
                .debug_selector(|| "project-tray-icon".into())
                .flex()
                .items_center()
                // 14px 文件夹在 27px 奇数胶囊内居中会偏高半像素，且 SVG 上下留白不均（上 1px、下 2px）；
                // 顶部补 1px 让图标盒落在整像素，可见轮廓与显示器和文字齐平。
                .mt(px(1.))
                // 图标与文字共用托盘前景，悬停时与下拉箭头同步加强。
                .text_color(rgb(ink.idle(colors)))
                .group_hover("project-tray-hit", move |s| {
                    s.text_color(rgb(ink.hovered(colors)))
                })
                .when(has_project, |icon| {
                    icon.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(move |_, _, cx| {
                            clear.update(cx, |p, cx| p.clear(cx));
                        })
                })
                .child(
                    div()
                        .relative()
                        .size(px(folder_size))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .when(has_project, |icon| {
                                    icon.group_hover("project-tray-hit", |s| s.invisible())
                                })
                                .child(
                                    Icon::empty().path(icons::FOLDER_TRAY).size(px(folder_size)),
                                ),
                        )
                        .when(has_project, |icon| {
                            icon.child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .invisible()
                                    .group_hover("project-tray-hit", |s| s.visible())
                                    .child(
                                        Icon::empty()
                                            .path(icons::X)
                                            .size(px(icons::box_px(icons::X))),
                                    ),
                            )
                        }),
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
                // 快捷入口同一轮改);行高钉 17,与奇数高的目录区配合居中落整像素。
                .text_size(px(TEXT_SIZE))
                .line_height(px(TEXT_LINE_H))
                .text_color(rgb(colors.tray_ink))
                .group_hover("project-tray-hit", move |s| {
                    s.text_color(rgb(colors.tray_ink_hover))
                })
                .child(label),
        )
        .child(
            tray_chevron("project-tray-folder-chevron")
                .id("project-tray-folder-chevron")
                .text_color(rgb(ink.idle(colors)))
                .group_hover("project-tray-hit", move |s| {
                    s.text_color(rgb(ink.hovered(colors)))
                }),
        )
}

/// 输入卡的基础卡面；会话设置入口复用圆角、底色与描边，阴影单独使用更轻的贴边层。
fn card_surface(colors: &'static theme::Palette) -> Div {
    v_flex()
        .w_full()
        .rounded(px(CARD_RADIUS))
        .bg(rgb(colors.input_bg))
        // 贴边与远影分开衰减,保留高度感,避免下缘形成一整条灰带。
        .shadow(vec![
            BoxShadow {
                color: rgba(colors.input_card_shadow).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(colors.input_card_shadow).into(),
                offset: point(px(0.), px(4.)),
                blur_radius: px(12.),
                spread_radius: px(0.),
                inset: false,
            },
        ])
        .border(px(CARD_BORDER_W))
        .border_color(rgba(colors.input_card_border))
}

/// 输入卡共用卡面、描边、轻影与编辑状态,宽度由外层约束。
/// 卡面与托盘各自绘制完整轮廓，共用描边透明度。
/// Work 的文字与工具栏分行,Code 将文字放在附件与发送按钮之间。
fn input_card(
    input: &Entity<TextareaState>,
    has_text: bool,
    mode: Mode,
    colors: &'static theme::Palette,
) -> Div {
    // appearance(false) 保证引擎内边距为零,字号、行高与聚焦热区在两种布局间共用。
    let editor = v_flex()
        .debug_selector(|| "input-card-editor".into())
        .min_w_0()
        .cursor_text()
        .child(
            Textarea::new(input)
                .appearance(false)
                .p_0()
                .text_size(px(14.))
                .text_color(rgb(colors.card_ink))
                .line_height(px(CARD_LINE_H)),
        )
        .on_mouse_down(MouseButton::Left, {
            let input = input.clone();
            move |_, window, cx| {
                input.update(cx, |state, cx| state.focus(window, cx));
                // 包含留白的编辑热区阻止卡外失焦处理,避免光标闪断。
                cx.stop_propagation();
            }
        });
    let card = card_surface(colors)
        .debug_selector(|| "input-card-surface".into())
        .rounded(px(INPUT_CARD_RADIUS))
        .border_color(rgba(colors.input_card_border).opacity(INPUT_BORDER_OPACITY))
        .px(px(CARD_HORIZONTAL_PAD));
    // 附件布局槽与发送钮同为偶数尺寸,同行居中时不产生半像素取整偏差。
    let attachment = attachment_icon(colors);
    match mode {
        Mode::Work => card
            // 内嵌在浅灰托盘内只保留贴边轻影，避免远影溢出托盘外框。
            .shadow(vec![BoxShadow {
                color: rgba(colors.input_card_shadow).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            }])
            .pb(px(CARD_BOTTOM_PAD))
            .child(editor.pt(px(CARD_TOP_PAD)).pb(px(CARD_TEXT_SLACK)))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(CARD_CONTROL_GAP))
                    .child(attachment)
                    .child(div().flex_1())
                    .child(model_label(colors))
                    .child(send_button(input, has_text, colors)),
            ),
        Mode::Code => {
            // Code 单行卡上下各留 12px（连同 26px 图标行与 2px 描边共 52px），独立于 Work 底部图标行下沉。
            let vertical_pad = 12.;
            let editor_pad = (CARD_ICON_ROW_H - CARD_LINE_H) / 2.;
            card.py(px(vertical_pad)).child(
                h_flex()
                    .w_full()
                    .items_end()
                    .gap(px(CARD_CONTROL_GAP))
                    .child(
                        v_flex()
                            .flex_none()
                            .h(px(CARD_ICON_ROW_H))
                            .justify_center()
                            .child(attachment),
                    )
                    // 中文空态墨迹略低于行盒中心;内衬反向补偿 1px,不改变编辑热区。
                    // 多行仍按行高向上扩展,按钮留在底部。
                    .child(
                        editor
                            .flex_1()
                            .pt(px(editor_pad - 1.))
                            .pb(px(editor_pad + 1.)),
                    )
                    .child(send_button(input, has_text, colors)),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    // 只导要测的纯函数:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui
    // 的巨型泛型元素类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制。
    use super::{is_sendable, AiInput};
    use crate::preferences::{Preferences, SendShortcut};
    use crate::project::Project;
    use crate::sidebar_panel::ModeSwitch;
    use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
    use gpui_component::input::InputEvent;
    use gpui_component::Root;

    fn input_card(cx: &mut TestAppContext) -> (Entity<AiInput>, VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            cx.set_reduce_motion(true);
        });
        let mut visual = cx.add_empty_window().clone();
        let input = visual.update(|window, cx| {
            let project = cx.new(|_| Project::new());
            let mode_switch = cx.new(|_| ModeSwitch::new());
            cx.new(|cx| AiInput::new(project, mode_switch, window, cx))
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

    /// Work 的 Enter 清空有效草稿，空白草稿原样保留。
    #[gpui::test]
    fn enter_clears_only_a_sendable_draft(cx: &mut TestAppContext) {
        let (input, mut visual) = input_card(cx);
        press_enter_with("  \u{3000} ", &input, &mut visual);
        visual.read(|cx| assert_eq!(input.read(cx).state.read(cx).value(), "  \u{3000} "));
        press_enter_with("你好\n第二行", &input, &mut visual);
        visual.read(|cx| assert_eq!(input.read(cx).state.read(cx).value(), ""));
    }

    #[gpui::test]
    fn changing_theme_preserves_the_existing_draft(cx: &mut TestAppContext) {
        let (input, mut visual) = input_card(cx);
        let state = visual.update(|window, cx| {
            let state = input.read(cx).state.clone();
            state.update(cx, |state, cx| {
                state.set_value("Aster\n保留这段草稿", window, cx)
            });
            state
        });
        for mode in [
            gpui_component::ThemeMode::Dark,
            gpui_component::ThemeMode::Light,
            gpui_component::ThemeMode::Dark,
        ] {
            visual.update(|_, cx| crate::theme::apply(mode, cx));
            visual.run_until_parked();
            visual.read(|cx| {
                assert_eq!(input.read(cx).state, state);
                assert_eq!(state.read(cx).value(), "Aster\n保留这段草稿");
            });
        }
    }

    #[gpui::test]
    fn send_shortcuts_keep_shift_enter_and_replace_the_selection(cx: &mut TestAppContext) {
        use crate::preferences::editor_key;
        let (input, mut visual) = input_card(cx);
        let state = visual.update(|window, cx| {
            window.replace_root(cx, |window, cx| Root::new(input.clone(), window, cx));
            let state = input.read(cx).state.clone();
            state.update(cx, |state, cx| state.focus(window, cx));
            window.draw(cx).clear(cx);
            state
        });

        let send = editor_key("ctrl-enter", "cmd-enter");
        for shortcut in [SendShortcut::Enter, SendShortcut::ModifiedEnter] {
            visual.update(|window, cx| {
                Preferences::set_send_shortcut(shortcut, cx);
                state.update(cx, |state, cx| state.set_value("第一行", window, cx));
            });
            visual.simulate_keystrokes("end shift-enter");
            visual.read(|cx| assert_eq!(state.read(cx).value(), "第一行\n"));
            visual.simulate_keystrokes(send);
            visual.read(|cx| assert_eq!(state.read(cx).value(), ""));
        }

        visual.simulate_input("替换所选文字");
        visual.simulate_keystrokes(editor_key("ctrl-a enter", "cmd-a enter"));
        visual.read(|cx| assert_eq!(state.read(cx).value(), "\n"));
        visual.simulate_keystrokes(send);
        visual.read(|cx| assert_eq!(state.read(cx).value(), "\n"));
        visual.update(|_, cx| Preferences::set_send_shortcut(SendShortcut::Enter, cx));
        visual.simulate_input("继续输入");
        visual.simulate_keystrokes("enter");
        visual.read(|cx| assert_eq!(state.read(cx).value(), ""));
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
