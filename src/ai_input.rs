use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{h_flex, v_flex, Icon, Placement};

use crate::assets::icons;
use crate::chrome::{card_icon, elevated_surface, IconSurface, SurfaceLevel, BAR_SIZE, ICON_SIZE};
use crate::project::Project;
use crate::theme;

/// 卡的上限宽度(设计几何:1600 窗下逐像素不变)。
const CARD_MAX_W: f32 = 760.;
/// 卡与纸边的恒定边距。纸更窄时卡收窄而不是被裁,小窗也不显霸屏;
/// 窗口尺寸下限就是按「面板默认开 280 时卡仍有 ~400 宽」定的(见 main.rs)。
const CARD_MARGIN: f32 = 48.;
/// 裁切盒只给上方与两侧阴影留空间,负边距抵消留白,不改变卡片占位。
const CARD_SHADOW_ROOM: f32 = 16.;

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
    /// 由本卡持有而不是根视图:当前唯一的读者与写者都是卡底那条项目托盘。
    /// 后端接上来若要读工作文件夹,那时再往上提——让编译器逼着做一次明确的搬迁,
    /// 好过现在先放在根视图上当一个没人读的字段。
    project: Entity<Project>,
}

impl AiInput {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 多行自动增高 1→8 行(超出内部滚动);点击输入区才聚焦,不默认聚焦;
        // Enter 提交、Shift+Enter 换行(submit_on_enter)
        let state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("请输入您的问题...")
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
            project: cx.new(|_| Project::new()),
        }
    }
}

impl Render for AiInput {
    /// 卡 + 卡底托盘整体对纸居中、随纸伸缩。
    ///
    /// 「有内容」在本模块计算,不再由根视图算好下传,与发送动作用
    /// 同一条判据(见 [`is_sendable`])——钮的亮法和按下去的效果不能各算一套。
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_text = is_sendable(&self.state.read(cx).value());
        let project_label = self.project.read(cx).label();
        v_flex()
            .id("input-card")
            // 与 `id` 同值:测试要量「卡片有没有被挤出主内容区」(见
            // `app/tests.rs::exiting_fullscreen_never_pushes_the_input_card_out_of_the_content`),
            // 而 `debug_bounds` 只认 `debug_selector`。
            .debug_selector(|| "input-card".into())
            // 响应式宽度:上限 760,纸更窄时收窄、与纸边恒保 48 边距——小窗不显霸屏,
            // 面板拖宽挤压时卡收窄而非被裁。以前这三行在 content.rs 的包装 div 上,
            // 本体另有一层 `v_flex().w_full()`;两层只因分居两个文件而存在,现已并成一层。
            .flex_1()
            .max_w(px(CARD_MAX_W))
            .mx(px(CARD_MARGIN))
            // 点卡外任意处失焦(光标消失,卡片外观不变)。用 on_mouse_down_out:
            // 只响应「没点到卡」的按下,不拦卡本身的鼠标事件。
            //
            // **已知行为,本次刻意不动**:「卡外」对图层1 那些栏图标同样成立——点一下
            // 底栏搜索钮,输入卡也会失焦。按「点纸面才失焦」的语义那些不算纸面,但改它
            // 是行为变更而不是搬家,不在本次范围内。
            .on_mouse_down_out(|_, window, _| window.blur())
            // 裁切盒的底边与卡底重合,不让阴影落到托盘;上方与两侧留足绘制空间。
            // 整体仍在独立层(1),提示保持在最上层(2),不会被这层裁切。
            .child(
                deferred(
                    div()
                        .mt(px(-CARD_SHADOW_ROOM))
                        .mx(px(-CARD_SHADOW_ROOM))
                        .pt(px(CARD_SHADOW_ROOM))
                        .px(px(CARD_SHADOW_ROOM))
                        .overflow_hidden()
                        .child(input_card(&self.state, has_text)),
                )
                .with_priority(1),
            )
            .child(project_tray(&self.project, project_label))
    }
}

/// 模型选择(文字 + 下拉箭头):整体 hover 加深 + 手型;下拉菜单是后续工作。
///
/// 静置色与同排的附件图标同源:都走 `IconSurface::Card`——卡底这一行三个着色点
/// (附件图标、本控件、卡底托盘)要同一档静置灰,各写一份 `theme::TEXT_MUTED`
/// 就是同一个决定三处编码。加深终点仍与 chrome 一族同为 `ICON_STRONG`。
fn model_selector() -> impl IntoElement {
    h_flex()
        .id("model-selector")
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .text_color(rgb(IconSurface::Card.idle()))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .child(
            // 常规字重:SEMIBOLD 在 12px 灰字上显重(2026-07-08 真机对比用户选定)
            div().text_size(px(12.)).child("Selecta Model"),
        )
        .child(
            // 箭头与文字**视觉**居中,不是盒子居中——`items_center` 对齐两个盒子的中心,
            // 而文字行盒底部要给降部(g/y/p)留空间,「Selecta Model」没有降部字母、墨迹底
            // 就是基线,行盒中心因此高于文字实际的视觉重心。
            //
            // **对齐目标是 x-height 中心,不是 cap 中心**:11 个字母里只有 S/M 两个大写,
            // 视觉重心由小写那条带主导。真机实测(2026-08-30):基线 y=477.5、x-height 顶
            // y=471 → x-height 中心 474.25,墨量加权重心 474.19(两者吻合,可互验),而
            // cap 中心只有 473.0。先按 cap 中心补过 1px,屏上仍偏高、用户报「没变化」;
            // 补到 2px 才落在重心上(箭头中心 471.75 → 473.75,距 x-height 中心剩 0.5px)。
            //
            // **取整像素而不是 1.5**:半像素会让 1px 描边的箭头整枚发虚(见 CLAUDE.md
            // 视觉准则)。也**不能靠调 `line_height` 解决**——行盒中心永远落在
            // (ascent+descent)/2,与 x-height 中心无论怎么设行高都不重合。
            //
            // 同类补偿在 `title_bar.rs` 的窗控钮上已有先例(11px 图标盒 mt 1px 压到栏真
            // 中心)。CLAUDE.md 视觉准则里「拉丁字母行盒本就居中,不加补偿」说的是**文字
            // 相对图标盒**那个方向,与这里(图标相对文字重心)不是同一件事。
            div()
                .relative()
                .top(px(2.))
                .child(Icon::empty().path(icons::CHEVRON_DOWN).size(px(12.))),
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

/// 发送当前草稿。现阶段无后端,发送 = 清空回占位符;空草稿不动作。
/// 返回是否真的发了出去。
///
/// 发送钮与 Enter 两个入口走同一条路径——**一条规则一个实现**。
/// 将来会话管道接在这里,两个入口自然一起接上。
fn submit_draft(input: &Entity<TextareaState>, window: &mut Window, cx: &mut App) -> bool {
    input.update(cx, |state, cx| {
        if !is_sendable(&state.value()) {
            return false;
        }
        state.set_value("", window, cx);
        true
    })
}

/// 发送圆钮:空内容呈浅灰禁用感、不可点;有内容黑色实钮,hover 变亮,点击发送
/// (现阶段无后端,发送 = 清空回占位符;规则见 [`submit_draft`])。
fn send_button(input: &Entity<TextareaState>, has_text: bool) -> impl IntoElement {
    let input = input.clone();
    div()
        .id("send-button")
        .size(px(26.))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(if has_text {
            theme::SEND_BG
        } else {
            theme::BORDER_STRONG
        }))
        .child(
            Icon::empty()
                .path(icons::ARROW_UP)
                .size(px(14.))
                .text_color(rgb(theme::SEND_FG)),
        )
        .when(has_text, |btn| {
            btn.cursor_pointer()
                .hover(|s| s.bg(rgb(theme::SEND_BG_HOVER)))
                .on_click(move |_, window, cx| {
                    submit_draft(&input, window, cx);
                })
        })
}

/// 卡底托盘条:视觉上从输入卡底下探出的第二层纸——左右比卡各收 8px、
/// 顶边平(被卡压住)、只留底部圆角,浅灰底 + 发丝边与卡分层,托盘本身不加阴影。
/// 条本身不可点;可点区只有里面的「图标+文字」组(悬停加深 + 手型,点击直接
/// 弹系统文件夹选择框)。图标与文字着色路径不同,悬停联动用 group + 子元素带 id。
fn project_tray(
    project: &Entity<Project>,
    project_label: Option<SharedString>,
) -> impl IntoElement {
    let project = project.clone();
    // 已选文件夹 → 显示完整路径,悬停图标变 × 可清掉;
    // 未选 → 默认引导语,悬停图标开盖;点击(除 ×)都弹文件夹选择框
    let has_project = project_label.is_some();
    let label = project_label.unwrap_or_else(|| "在项目或文件夹中工作".into());
    h_flex()
        // 不定死宽:随卡收窄;mx(8) 让托盘两侧各比卡收 8px(第二层纸的探出感)
        .mx(px(8.))
        // 与底栏同规格的横条(13px 图标的横条,且 (31-13)/2=9 落整像素);
        // 原 40 偏松,2026-08-16 随输入卡一起收紧。
        .h(px(BAR_SIZE))
        .flex_none()
        .items_center()
        .px(px(14.))
        .bg(rgb(theme::PANEL_SIDE_BG))
        .border_1()
        .border_t_0()
        .border_color(rgba(theme::CARD_BORDER))
        .rounded_b(px(10.))
        .child(
            h_flex()
                .id("project-tray-hit")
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
                        .flex()
                        .items_center()
                        .relative()
                        .top(px(1.))
                        // 静置色走 `IconSurface::Card`,与卡底那一行同档。托盘底是
                        // `PANEL_SIDE_BG`——就是会话面板那个底色,所以「卡上静置图标 =
                        // 面板未选中行图标」这条对它比对附件图标更直接成立。
                        // 2026-08-30 之前它留在 `theme::ICON` 中性灰,而隔 8px 的托盘文字
                        // 已是 `TEXT_MUTED` 蓝灰,同一条托盘里两个色族。
                        .text_color(rgb(IconSurface::Card.idle()))
                        .group_hover("project-tray-hit", |s| {
                            s.text_color(rgb(theme::ICON_STRONG))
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
                                .w(px(ICON_SIZE))
                                .h(px(ICON_SIZE))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .group_hover("project-tray-hit", |s| s.invisible())
                                        .child(
                                            Icon::empty().path(icons::FOLDER).size(px(ICON_SIZE)),
                                        ),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .invisible()
                                        .group_hover("project-tray-hit", |s| s.visible())
                                        .child(Icon::empty().path(hover_path).size(px(ICON_SIZE))),
                                ),
                        )
                })
                .child(
                    div()
                        .id("project-tray-text")
                        // 长路径不换行、超宽在中段打点(…):保住盘符与末级
                        // 文件夹名两头,不画出托盘右缘;短文本不受影响
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_middle()
                        .text_size(px(13.))
                        .text_color(rgb(theme::TEXT_MUTED))
                        .group_hover("project-tray-hit", |s| {
                            s.text_color(rgb(theme::ICON_STRONG))
                        })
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
        .border_1()
        // 聚焦只显示光标,不加深卡片边框。
        .border_color(rgba(theme::CARD_BORDER))
        .px(px(14.))
        .pb(px(10.))
        // 文本输入区:appearance(false) 走生输入框(vendor 补丁保证引擎内边距为零,
        // 见 CLAUDE.md 依赖铁律),留白全由卡片统一控制;行高补回 23px(引擎默认
        // 1.25rem=20px,会让卡矮 3px)。
        // 包裹层是点击热区:图标行以上的整片(顶留白+文本行+下方空白,约卡面上 2/3)按下即聚焦出光标,
        // 不只文字基线;点在文字上时输入组件自会精确定位,这里的 focus 幂等不冲突。
        // 竖向节奏:pt14 + 行23 + pb34 + 图标行26 + 卡底pb10 = 卡内高107。
        // 仅收紧文本区下方留白,项目托盘保持独立的 BAR_SIZE 高度。
        // 引擎曾各塞 8px 内边距(卡高 141)已靠 vendor 补丁③归零,勿再调 pb 补偿引擎。
        .child(
            v_flex()
                .cursor_text()
                .pt(px(14.))
                .pb(px(34.))
                .child(
                    // Textarea 是 UI 层样式壳(Styled/appearance 可用);.small() 不再
                    // 存在——appearance(false) 下尺寸本就被下面显式样式全覆盖,删之无视觉差
                    Textarea::new(input)
                        .appearance(false)
                        .p_0()
                        .text_size(px(14.))
                        .line_height(px(23.)),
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
        // 底部一行:左附件 · 弹性留白 · 右(模型选择 + 发送)
        .child(
            h_flex()
                .w_full()
                .items_end()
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
    use super::is_sendable;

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
