//! 面板入口行。哪几行、什么顺序、各自长什么样都由 [`PanelEntry`] 自己回答,渲染侧
//! [`entry_rows`] 只遍历 [`PanelEntry::ALL`]。Work 与 Code 两种模式排同样的几行。

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{h_flex, v_flex};

use super::{
    PanelView, SidebarPanel, PANEL_GUTTER, PANEL_ROW_H, PANEL_ROW_PADDING, WORKSPACE_FOLDER_GAP,
};
use crate::assets::{icons, NEW_CHAT_PLUS_SPEC, NEW_CHAT_PLUS_SVG};
use crate::chrome::{ICON_SIZE, TEXT_LINE_H, TEXT_SIZE};
use crate::theme;

/// 面板入口行标识:选中项保留底框和深色前景,未选中项保持浅色。
///
/// 定时任务不在这里,它是左柱知识库下方的一枚图标(见 `sidebar.rs::sidebar_rail`)。
#[derive(PartialEq, Clone, Copy, Debug)]
pub(crate) enum PanelEntry {
    NewChat,
    Projects,
}

impl PanelEntry {
    /// 入口登记表的长度;各项的外观由穷尽 match 保持完整。
    const COUNT: usize = 2;

    /// 全部入口,**按屏上排列顺序**(即 [`Self::idx`] 顺序)。渲染直接遍历它,
    /// 两种模式不做过滤。
    ///
    /// 加变体时这个数组**不会**被编译器点出来(数组字面量不做穷尽检查),
    /// 由 [`tests::idx_is_a_bijection_over_all_entries`] 兜底。
    const ALL: [Self; Self::COUNT] = [Self::NewChat, Self::Projects];

    /// 行序决定首行的上边距,与登记表顺序保持一致。
    fn idx(self) -> usize {
        match self {
            Self::NewChat => 0,
            Self::Projects => 1,
        }
    }

    /// 元素的稳定标识。不拿中文 label 当 id,避免文案调整连带重置悬停身份。
    fn key(self) -> &'static str {
        match self {
            Self::NewChat => "panel-entry-new-chat",
            Self::Projects => "panel-entry-projects",
        }
    }

    /// 两个入口使用静态 Lucide 原版,新建对话沿用附件加号。
    fn icon(self) -> &'static str {
        match self {
            Self::NewChat => icons::PLUS_ATTACHMENT,
            Self::Projects => icons::COMPUTER,
        }
    }

    /// 两种模式共用入口文案,新建入口统一叫「新建对话」。
    fn label(self) -> &'static str {
        match self {
            Self::NewChat => "新建对话",
            Self::Projects => "项目",
        }
    }
}

/// 选中行保留圆角底框;普通行悬停才显示反馈底色。
fn panel_row_style(
    row: Stateful<Div>,
    selected: bool,
    colors: &'static theme::Palette,
) -> Stateful<Div> {
    row.min_w_0()
        .h(px(PANEL_ROW_H))
        .flex_none()
        .items_center()
        .rounded_md()
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .font_weight(FontWeight::NORMAL)
        .cursor_pointer()
        .when(selected, |row| row.bg(rgb(colors.row_bg_selected)))
        .hover(|style| {
            if selected {
                style
            } else {
                style.bg(rgb(colors.row_bg_hover))
            }
        })
}

/// 面板入口行:同组单选,选中底框跟随点击目标,与切换器共用侧边距。
///
/// 图标保持静止,文字和图标的深浅跟随选中项,字重保持常规。
/// 未选中项悬停仍用浅色前景,由整行底色提供反馈。
fn panel_entry_row(
    v: &PanelView,
    mt: f32,
    entry: PanelEntry,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let selected = v.mode.selected == Some(entry);
    let path = entry.icon();
    // 与附件共用原图路径、圆头和缩小后的描边规格。
    let icon_size = if entry == PanelEntry::NewChat {
        NEW_CHAT_PLUS_SPEC.box_px
    } else {
        icons::box_px(path)
    };
    let (ink, hover_ink) = if !selected {
        (colors.entry_inactive_ink, colors.entry_inactive_ink)
    } else if entry == PanelEntry::NewChat {
        (colors.new_chat_icon, colors.new_chat_icon_hover)
    } else {
        (colors.panel_icon, colors.panel_icon_hover)
    };
    // 直接给 SVG 着色,悬停首帧就使用深色,不提前捕获整行的常态前景。
    let icon_view = svg()
        .path(path)
        .when(entry == PanelEntry::NewChat, |icon| {
            icon.data(NEW_CHAT_PLUS_SVG.as_bytes())
        })
        .debug_selector(move || format!("{}-icon", entry.key()))
        .size(px(icon_size))
        // 两侧均分绘制尺寸与图标槽的宽度差，让中心和文字列都对齐。
        .mx(px((ICON_SIZE - icon_size) / 2.))
        .flex_none()
        .text_color(rgb(ink))
        .group_hover(entry.key(), |s| s.text_color(rgb(hover_ink)));
    let e = entity.clone();
    let row = panel_row_style(
        h_flex()
            .id(entry.key())
            .group(entry.key())
            .debug_selector(move || entry.key().into())
            .w(px(v.width - 2. * PANEL_GUTTER))
            // 外侧与切换器对齐，图标槽离面板左缘 20px。
            .mx(px(PANEL_GUTTER))
            .mt(px(mt))
            .px(px(PANEL_ROW_PADDING))
            .gap(px(WORKSPACE_FOLDER_GAP)),
        selected,
        colors,
    );
    row.on_click(move |_, _, cx| e.update(cx, |p, cx| p.select_entry(entry, cx)))
        // 图标盒与文字行盒直接居中,不另加会让墨迹错开的竖向补偿。
        .child(icon_view)
        // 字号与行高在 [`panel_row_style`] 里按整行设成正文档,取值理由记在
        // `chrome::TEXT_SIZE` 与 `chrome::TEXT_LINE_H` 上。
        .child(
            div()
                .text_color(rgb(if selected {
                    colors.panel_text
                } else {
                    colors.entry_inactive_ink
                }))
                .child(entry.label()),
        )
}

/// 入口行组:遍历 [`PanelEntry::ALL`],Work 与 Code 都是两行(新建对话 / 项目)。
/// 图标规格与文案都向 entry 自己要(`icon()` / `label()`),这里不再复述一遍。
pub(super) fn entry_rows(
    v: &PanelView,
    entity: &Entity<SidebarPanel>,
    colors: &'static theme::Palette,
) -> impl IntoElement {
    let mut rows = v_flex().w_full().flex_none();
    for entry in PanelEntry::ALL {
        // 首行 mt12,与切换器拉开一档;
        // 其余行距 3 让图标中心距 =30,与左柱的 17px gap 同节奏,各行顺次往下排。
        let mt = if entry.idx() == 0 { 12. } else { 3. };
        rows = rows.child(panel_entry_row(v, mt, entry, entity, colors));
    }
    rows
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:`use super::*` 会把 gpui 的巨型泛型元素类型一并导入,
    // 撑爆 #[test] 宏展开的递归限制(本文件是元素工厂,几乎全是泛型)。
    use super::{PanelEntry, PANEL_ROW_H, TEXT_LINE_H};

    #[test]
    fn new_chat_keeps_the_original_attachment_plus() {
        assert_eq!(
            PanelEntry::NewChat.icon(),
            crate::assets::icons::PLUS_ATTACHMENT
        );
    }

    /// `ALL` 是数组字面量,加变体时编译器**不会**点它;而漏一个的后果不显眼:
    /// 那行直接不出现在界面上。同时钉住 `idx` 是到 `0..COUNT` 的双射,避免首行间距错位。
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
            assert!(i < PanelEntry::COUNT, "{entry:?} 的 idx={i} 越出入口登记表");
            assert!(!seen[i], "idx={i} 被两个入口共用,会使首行间距错位");
            seen[i] = true;
        }
        assert!(
            seen.iter().all(|&s| s),
            "有下标没人占,说明 ALL 漏了变体:{seen:?}"
        );
    }

    /// 屏上排哪几行、什么顺序;`entry_rows` 照 `ALL` 原样渲染,首行按 `idx() == 0` 取上边距。
    #[test]
    fn the_panel_shows_the_expected_rows_in_order() {
        assert_eq!(
            PanelEntry::ALL,
            [PanelEntry::NewChat, PanelEntry::Projects],
            "面板只排新建对话与项目两行,定时任务在左柱"
        );
        for (i, entry) in PanelEntry::ALL.into_iter().enumerate() {
            assert_eq!(entry.idx(), i, "{entry:?} 的 idx 与屏上位置不一致");
        }
    }

    /// 每行的元素 id 必须互不相同,避免悬停反馈串台。
    #[test]
    fn entry_keys_are_distinct() {
        let keys: Vec<_> = PanelEntry::ALL.into_iter().map(|e| e.key()).collect();
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b, "两行共用元素 id {a},悬停反馈会串台");
            }
        }
    }

    /// 行高与文字行盒同为奇数,文字在行里居中才落整像素(理由见 `chrome::TEXT_LINE_H`)。
    /// 只改其中一个就会错半格,这条会先红。
    #[test]
    fn row_text_is_centred_on_whole_pixels() {
        assert_eq!(((PANEL_ROW_H - TEXT_LINE_H) / 2.).fract(), 0.);
    }
}
