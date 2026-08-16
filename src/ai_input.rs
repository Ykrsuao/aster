use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Textarea, TextareaState};
use gpui_component::{
    h_flex,
    tooltip::ManagedTooltipExt as _, Placement, v_flex, Icon,
};

use crate::project::Project;
use crate::sidebar::refined_tooltip;
use crate::theme;

/// 可 hover 的操作图标:静置灰、悬停加深 + 手型 + 悬停文字提示(同族浮层)。
/// 颜色设在包装层,Icon 不设色时继承 window 文字色,hover 才能生效。
fn hover_icon(id: &'static str, path: &'static str, tooltip: &'static str) -> impl IntoElement {
    div()
        .id(id)
        .cursor_pointer()
        .text_color(rgb(theme::ICON))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .managed_tooltip_at(Placement::Top, refined_tooltip(tooltip))
        .child(Icon::empty().path(path).size(px(13.)))
}

/// 模型选择(文字 + 下拉箭头):整体 hover 加深 + 手型;下拉菜单是后续工作。
fn model_selector() -> impl IntoElement {
    h_flex()
        .id("model-selector")
        .items_center()
        .gap(px(4.))
        .cursor_pointer()
        .text_color(rgb(theme::ICON))
        .hover(|s| s.text_color(rgb(theme::ICON_STRONG)))
        .child(
            // 常规字重:SEMIBOLD 在 12px 灰字上显重(2026-07-08 真机对比用户选定)
            div().text_size(px(12.)).child("Selecta Model"),
        )
        .child(Icon::empty().path("icons/chevron-down.svg").size(px(12.)))
}

/// 发送圆钮:空内容呈浅灰禁用感、不可点;有内容黑色实钮,hover 变亮,点击清空输入
/// (现阶段无后端,发送 = 清空回占位符;将来会话管道接在这里)。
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
                .path("icons/arrow-up.svg")
                .size(px(14.))
                .text_color(rgb(0xFFFFFF)),
        )
        .when(has_text, |btn| {
            btn.cursor_pointer()
                .hover(|s| s.bg(rgb(theme::SEND_BG_HOVER)))
                .on_click(move |_, window, cx| {
                    input.update(cx, |state, cx| state.set_value("", window, cx));
                })
        })
}

/// 卡底托盘条:视觉上从输入卡底下探出的第二层纸——左右比卡各收 8px、
/// 顶边平(被卡压住)、只留底部圆角,浅灰底 + 发丝边与卡分层。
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
        // 31 与底栏同规格(13px 图标的横条),且 (31-13)/2=9 落整像素;
        // 原 40 偏松,2026-08-16 随输入卡一起收紧。
        .h(px(31.))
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
                    move |_, _, cx| {
                        project.update(cx, |p, cx| p.pick(cx));
                    }
                })
                .child({
                    // 动态图标:悬停托盘时 folder 换脸——未选开盖(folder-open);
                    // 已选变 ×,点 × 清掉当前文件夹(mouse_down 截停,不触发行点击弹选择框)
                    let hover_path = if has_project {
                        "icons/x.svg"
                    } else {
                        "icons/folder-open.svg"
                    };
                    let clear = project.clone();
                    div()
                        .id("project-tray-icon")
                        .flex()
                        .items_center()
                        .relative()
                        .top(px(1.))
                        .text_color(rgb(theme::ICON))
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
                                .w(px(13.))
                                .h(px(13.))
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .group_hover("project-tray-hit", |s| s.invisible())
                                        .child(
                                            Icon::empty().path("icons/folder.svg").size(px(13.)),
                                        ),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .inset_0()
                                        .invisible()
                                        .group_hover("project-tray-hit", |s| s.visible())
                                        .child(Icon::empty().path(hover_path).size(px(13.))),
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

/// 居中 AI 输入卡(上限 760px,窄纸时随 content 的包装层收窄):真实文本输入 +
/// 底部一行(附件 · 模型选择 · 发送),卡下挂项目托盘条(卡+托盘整体随纸居中)。
pub fn ai_input(
    input: &Entity<TextareaState>,
    focused: bool,
    has_text: bool,
    project: &Entity<Project>,
    project_label: Option<SharedString>,
) -> impl IntoElement {
    v_flex()
        .w_full()
        .child(input_card(input, focused, has_text))
        .child(project_tray(project, project_label))
}

/// 输入卡本体(卡面、描边、阴影、文本区与底部图标行)。宽度由外层约束。
fn input_card(input: &Entity<TextareaState>, focused: bool, has_text: bool) -> impl IntoElement {
    v_flex()
        .w_full()
        .rounded(px(12.))
        .bg(rgb(theme::INPUT_BG))
        .border_1()
        // 聚焦:同族墨线深一档"点亮";默认:发丝线定形,浮起感交给阴影
        .border_color(if focused {
            rgba(theme::CARD_BORDER_FOCUS)
        } else {
            rgba(theme::CARD_BORDER)
        })
        // 两层软阴影把卡从纸面"浮"起:近层贴触 + 远层环境,均为低透明度
        .shadow(vec![
            BoxShadow {
                color: rgba(theme::CARD_SHADOW_NEAR).into(),
                offset: point(px(0.), px(2.)),
                blur_radius: px(6.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(theme::CARD_SHADOW_FAR).into(),
                offset: point(px(0.), px(12.)),
                blur_radius: px(28.),
                spread_radius: px(0.),
                inset: false,
            },
        ])
        .px(px(14.))
        .pb(px(10.))
        // 文本输入区:appearance(false) 走生输入框(vendor 补丁保证引擎内边距为零,
        // 见 CLAUDE.md 依赖铁律),留白全由卡片统一控制;行高补回 23px(引擎默认
        // 1.25rem=20px,会让卡矮 3px)。
        // 包裹层是点击热区:图标行以上的整片(顶留白+文本行+下方空白,约卡面上 2/3)按下即聚焦出光标,
        // 不只文字基线;点在文字上时输入组件自会精确定位,这里的 focus 幂等不冲突。
        // 竖向节奏:pt14 + 行23 + pb42 + 图标行26 + 卡底pb10 = 卡高115。
        // pb 的三档史:52(旧)→32(嫌高收回)→42(32 嫌矮,取两档正中,2026-08-16);
        // 引擎曾各塞 8px 内边距(卡高 141)已靠 vendor 补丁③归零,勿再调 pb 补偿引擎。
        .child(
            v_flex()
                .cursor_text()
                .pt(px(14.))
                .pb(px(42.))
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
                .child(hover_icon("attach", "icons/paperclip.svg", "添加附件"))
                .child(div().flex_1())
                .child(model_selector())
                .child(send_button(input, has_text)),
        )
}
