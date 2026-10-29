//! 面板入口行。哪几行、什么顺序、各自长什么样都由 [`PanelEntry`] 自己回答,渲染侧
//! [`entry_rows`] 只遍历 [`PanelEntry::ALL`]。

use gpui::*;
use gpui_component::{h_flex, v_flex};

use super::mode_switch::Mode;
use super::{
    PanelView, SidebarPanel, PANEL_GUTTER, PANEL_ROW_H, PANEL_ROW_PADDING, WORKSPACE_FOLDER_GAP,
};
use crate::assets::icons;
use crate::chrome::{TEXT_LINE_H, TEXT_SIZE};
use crate::row_icon::{row_icon, Motion, RowIcon};
use crate::theme;

/// 面板入口行标识:同组单选,同一时间至多一行选中。
#[derive(PartialEq, Clone, Copy, Debug)]
pub(super) enum PanelEntry {
    NewChat,
    Archive,
    Schedule,
    Extensions,
}

impl PanelEntry {
    /// 行数 = 动效状态数组长度;加行时这里跟着加,下面几个 match 漏改编译器会点出来。
    pub(super) const COUNT: usize = 4;

    /// 全部入口,**按屏上排列顺序**(即 [`Self::idx`] 顺序)。渲染直接遍历它并用
    /// [`Self::visible_in`] 过滤——「哪几行在哪个模式出现」因此只有一处编码。
    ///
    /// 加变体时这个数组**不会**被编译器点出来(数组字面量不做穷尽检查),
    /// 由 [`tests::idx_is_a_bijection_over_all_entries`] 兜底。
    const ALL: [Self; Self::COUNT] = [
        Self::NewChat,
        Self::Archive,
        Self::Schedule,
        Self::Extensions,
    ];

    /// 行序,用作 [`SidebarPanel::row_motion`] 的下标。
    pub(super) fn idx(self) -> usize {
        match self {
            Self::NewChat => 0,
            Self::Archive => 1,
            Self::Schedule => 2,
            Self::Extensions => 3,
        }
    }

    /// 元素 id 与动画 id 的稳定标识。不拿中文 label 当 id——改文案等于换掉元素
    /// 身份,hover 态与动画进度会被连带重置。
    fn key(self) -> &'static str {
        match self {
            Self::NewChat => "panel-entry-new-chat",
            Self::Archive => "panel-entry-archive",
            Self::Schedule => "panel-entry-schedule",
            Self::Extensions => "panel-entry-extensions",
        }
    }

    /// 本入口在给定模式下是否出现:归档两种模式共用,定时任务仅 Work 可见。
    /// 兼作切模式时选中态是否需要回落的判据(回落规则在 `ModeSwitch::set_mode`)。
    ///
    /// **这是「哪几行出现」的唯一判据**——渲染侧 [`entry_rows`] 直接拿它过滤。
    /// 曾经渲染那边另写了一遍 `match mode`,于是有测试守着的谓词并不是决定屏上
    /// 内容的那个谓词(2026-08-26 收口)。
    pub(super) fn visible_in(self, mode: Mode) -> bool {
        match self {
            Self::Schedule => mode == Mode::Work,
            Self::NewChat | Self::Archive | Self::Extensions => true,
        }
    }

    /// 本行的图标规格(编译期常量;每帧在变的播放状态是另一回事,见 `RowMotion`)。
    /// 13px 下的取舍记在 [`RowIcon`] 各变体的注释里,动之前先读。
    pub(super) fn icon(self) -> RowIcon {
        match self {
            // hover 时笔沿 45° 落笔再抬回(方框静止,只动笔身)
            Self::NewChat => RowIcon::Layered {
                still: icons::SQUARE_PEN_BOX,
                moving: icons::SQUARE_PEN_NIB,
                motion: Motion::Dip,
            },
            // 盒体静止,盒盖轻抬并停顿后合回;原版路径拆层,不改图形比例。
            Self::Archive => RowIcon::Lid {
                still: icons::ARCHIVE_BOX,
                lid: icons::ARCHIVE_LID,
            },
            // hover 时指针顺时针转一圈(表盘静止、只转指针,保住圆环清晰度)
            Self::Schedule => RowIcon::Layered {
                still: icons::CLOCK_DIAL,
                moving: icons::CLOCK_HANDS,
                motion: Motion::Spin,
            },
            // hover 时上方三角形轻抬再落回,方块与圆环静止以免直边发虚
            Self::Extensions => RowIcon::Layered {
                still: icons::SHAPES,
                moving: icons::SHAPES_TRI,
                motion: Motion::Lift,
            },
        }
    }

    /// 两种模式共用入口文案,新建入口统一叫「新建聊天」。
    fn label(self) -> &'static str {
        match self {
            Self::NewChat => "新建聊天",
            Self::Archive => "归档",
            Self::Schedule => "定时任务",
            Self::Extensions => "扩展",
        }
    }
}

/// 入口行的整行反馈:选中行悬停时保留选中色,普通行悬停加深、按下时再加深。
fn panel_row_style(row: Stateful<Div>, selected: bool) -> Stateful<Div> {
    let row = row
        .min_w_0()
        .h(px(PANEL_ROW_H))
        .flex_none()
        .items_center()
        .rounded_md()
        .text_size(px(TEXT_SIZE))
        .line_height(px(TEXT_LINE_H))
        .font_weight(if selected {
            FontWeight::MEDIUM
        } else {
            FontWeight::NORMAL
        })
        .cursor_pointer();
    if selected {
        row.bg(rgb(theme::ROW_BG_SELECTED))
            .text_color(rgb(theme::ICON_STRONG))
    } else {
        row.text_color(rgb(theme::TEXT_MUTED))
            .hover(|style| {
                style
                    .bg(rgb(theme::ROW_BG_HOVER))
                    .text_color(rgb(theme::ICON_STRONG))
            })
            .active(|style| style.bg(rgb(theme::ROW_BG_ACTIVE)))
    }
}

/// 面板入口行:同组单选——点击选中并常亮(槽底色+深字),
/// 再点别行换灯,同一时间至多一行选中。与切换器共用侧边距。
///
/// 图标形态见 [`RowIcon`]。各行的反馈规格统一为「图标动效 = 可点提示,底色 = 当前
/// 所在页」:动效一律只在 hover 时发生,选中态不改图标——两种信号各司其职、不重叠。
fn panel_entry_row(
    v: &PanelView,
    mt: f32,
    entry: PanelEntry,
    entity: &Entity<SidebarPanel>,
) -> impl IntoElement {
    let selected = v.mode.selected == Some(entry);
    let icon = entry.icon();
    let e = entity.clone();
    let e2 = entity.clone();
    let row = panel_row_style(
        h_flex()
            .id(entry.key())
            .debug_selector(move || entry.key().into())
            .w(px(v.width - 2. * PANEL_GUTTER))
            // 外侧与切换器对齐,图标仍保持离面板左缘 20px。
            .mx(px(PANEL_GUTTER))
            .mt(px(mt))
            .px(px(PANEL_ROW_PADDING))
            .gap(px(WORKSPACE_FOLDER_GAP)),
        selected,
    );
    // 统一用 on_hover 点火(CSS group_hover 既重放不了 Rust Animation,也没法
    // 自己熄灯);只管进入,熄灯由 play_row_motion 里的定时器负责——见该方法注释。
    let row = row.on_hover(move |hovering, _, cx| {
        if *hovering {
            e2.update(cx, |p, cx| p.play_row_motion(entry, cx));
        }
    });
    row.on_click(move |_, _, cx| e.update(cx, |p, cx| p.select_entry(entry, cx)))
        // 13px 图标盒与 17px 文字行盒直接居中。12px 中文下实测四行图标墨迹
        // 原先都比文字低 1px,因此不再给图标额外下移;动画只作用于图标内部图层。
        .child(row_icon(entry.key(), icon, v.row_motion[entry.idx()]))
        // 字号与行高在 [`panel_row_style`] 里按整行设成正文档,取值理由记在
        // `chrome::TEXT_SIZE` 与 `chrome::TEXT_LINE_H` 上。
        .child(div().child(entry.label()))
}

/// 入口行组:遍历 [`PanelEntry::ALL`],用 [`PanelEntry::visible_in`] 过滤本模式该排哪几行。
///
/// Work 四行(新建聊天 / 归档 / 定时任务 / 扩展);Code 三行(新建聊天 / 归档 / 扩展)。
/// 图标规格与文案都向 entry 自己要(`icon()` / `label()`),这里不再
/// 复述一遍——**曾经这里另写了一份 `match v.mode`,与有测试守着的 `visible_in` 各说
/// 一套,而决定屏上内容的是这里那份**(2026-08-26 收口)。
/// 切模式时选中态的回落见 [`SidebarPanel::set_mode`]。
pub(super) fn entry_rows(v: &PanelView, entity: &Entity<SidebarPanel>) -> impl IntoElement {
    let mut rows = v_flex().w_full().flex_none();
    let mut first = true;
    for entry in PanelEntry::ALL {
        if !entry.visible_in(v.mode.current) {
            continue;
        }
        // 首行 mt12,与切换器拉开一档;
        // 其余行距 3 让图标中心距 =30,与左柱的 17px gap 同节奏,各行顺次往下排。
        // 取「首个可见行」而非「首个变体」——Code 模式跳过定时任务,
        // 隐藏行不占位,间距不该跟着漏。
        let mt = if first { 12. } else { 3. };
        first = false;
        rows = rows.child(panel_entry_row(v, mt, entry, entity));
    }
    rows
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:`use super::*` 会把 gpui 的巨型泛型元素类型一并导入,
    // 撑爆 #[test] 宏展开的递归限制(本文件是元素工厂,几乎全是泛型)。
    use super::{Mode, PanelEntry, PANEL_ROW_H, TEXT_LINE_H};

    /// 每个入口在**至少一个**模式下可见:某行若两个模式都不出现,它就永远进不了
    /// 界面,而回落规则会把选中态推给它 —— `visible_in` 加分支时这条会先红。
    #[test]
    fn every_entry_is_reachable_in_some_mode() {
        for entry in PanelEntry::ALL {
            assert!(
                entry.visible_in(Mode::Work) || entry.visible_in(Mode::Code),
                "{entry:?} 在两个模式下都不可见,永远进不了界面"
            );
        }
    }

    /// 回落目标本身必须在任意模式下都可见,否则回落等于把选中态扔进虚空。
    #[test]
    fn the_fallback_target_is_always_visible() {
        assert!(PanelEntry::NewChat.visible_in(Mode::Work));
        assert!(PanelEntry::NewChat.visible_in(Mode::Code));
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
            visible(Mode::Work),
            vec![
                PanelEntry::NewChat,
                PanelEntry::Archive,
                PanelEntry::Schedule,
                PanelEntry::Extensions,
            ],
            "Work 应是四行,且按 idx 顺序"
        );
        assert_eq!(
            visible(Mode::Code),
            vec![
                PanelEntry::NewChat,
                PanelEntry::Archive,
                PanelEntry::Extensions,
            ],
            "Code 显示新建聊天、归档与扩展三行"
        );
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

    /// 行高与文字行盒同为奇数,文字在行里居中才落整像素(理由见 `chrome::TEXT_LINE_H`)。
    /// 只改其中一个就会错半格,这条会先红。
    #[test]
    fn row_text_is_centred_on_whole_pixels() {
        assert_eq!(((PANEL_ROW_H - TEXT_LINE_H) / 2.).fract(), 0.);
    }
}
