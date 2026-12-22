//! 浅色与深色共用语义配色,组件库 Theme 是当前模式的唯一来源。
//!
//! 渲染时取得不可变调色板,同一帧的前景、反馈与延迟绘制共用该快照。
//! 普通字段为 0xRRGGBB;边框和阴影字段为 0xRRGGBBAA。

use std::borrow::Cow;

use gpui::{rgb, rgba, App, FontFallbacks, Global, Styled, Window, WindowAppearance};
use gpui_component::{Theme, ThemeMode};

/// 界面默认西文字体与中文回退字体，随应用打包 Regular / Medium 字重。
pub const UI_FONT_FAMILY: &str = "Inter";
pub const UI_FONT_FALLBACK_CJK: &str = "HarmonyOS Sans SC";

const BUNDLED_FONTS: [&[u8]; 4] = [
    include_bytes!("../resources/fonts/Inter-Regular.ttf"),
    include_bytes!("../resources/fonts/Inter-Medium.ttf"),
    include_bytes!("../resources/fonts/HarmonyOS_SansSC_Regular.ttf"),
    include_bytes!("../resources/fonts/HarmonyOS_SansSC_Medium.ttf"),
];

fn bundled_fonts() -> Vec<Cow<'static, [u8]>> {
    BUNDLED_FONTS.into_iter().map(Cow::Borrowed).collect()
}

/// 启动时向文本系统注册内嵌字体，使界面不依赖系统预装。
pub fn register_fonts(cx: &App) -> anyhow::Result<()> {
    cx.text_system().add_fonts(bundled_fonts())
}

/// 界面字体的中文回退链，放在窗口根视图和独立浮层上以覆盖整棵树。
pub fn ui_font_fallbacks() -> FontFallbacks {
    FontFallbacks::from_fonts(vec![UI_FONT_FALLBACK_CJK.to_string()])
}

/// 为窗口根视图或独立浮层挂载界面中文回退字体。
pub fn apply_ui_font_fallbacks<T: Styled>(mut element: T) -> T {
    element.text_style().font_fallbacks = Some(ui_font_fallbacks());
    element
}

/// 左栏头像在浅色和深色主题中共用暖陶底与米白字。
pub const RAIL_AVATAR_BG: u32 = 0x9B4D37;
pub const RAIL_AVATAR_TEXT: u32 = 0xFFF7EB;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    Light,
    Dark,
    System,
}

// 只记录是否跟随系统，实际浅深模式仍由组件库 Theme 唯一保存。
struct FollowSystem(bool);

impl Global for FollowSystem {}

#[derive(Debug)]
pub struct Palette {
    /// 窗口外轮廓只占一个物理像素，随主题取色，不叠加原生投影。
    pub window_border: u32,
    /// 设置页的分隔线与小控件单独取色；表面和导航反馈复用主界面配色。
    pub settings_border: u32,
    /// 主题预览的选中边框独立于正文，深色下避免亮框压过缩略图。
    pub settings_theme_border_selected: u32,
    pub settings_control_bg: u32,
    /// 禁用时组件将底槽减半透明，圆点保持实色，仍需清楚区分两者。
    pub settings_switch_bg: u32,
    pub settings_switch_thumb: u32,
    /// 项目次级操作保持可见的实色底，弹层遮罩将表单与页面区分开。
    pub project_control_bg: u32,
    pub dialog_overlay: u32,
    // 三层表面及控件的可见边界,布局不参与主题切换。
    pub app_bg: u32,
    pub chrome_bg: u32,
    pub content_bg: u32,
    pub panel_side_bg: u32,
    pub sidebar_scroll_divider: u32,
    pub scrollbar_thumb: u32,
    pub scrollbar_thumb_hover: u32,
    pub resize_grip: u32,
    pub resize_grip_active: u32,
    pub card_border: u32,
    /// 卡面与托盘各自绘制完整外框，卡面使用更清楚的边框透明度。
    pub input_card_border: u32,
    pub input_card_shadow: u32,
    // 阴影几何属于各绘制模块,这里仅决定墨色与透明度。
    pub card_shadow_near: u32,
    pub card_shadow_far: u32,
    pub send_bg: u32,
    pub send_bg_hover: u32,
    pub send_bg_active: u32,
    pub send_fg: u32,
    /// 空草稿的圆钮独立取中性灰，避免图标的对比度调整影响表单禁用文字。
    pub send_empty_bg: u32,
    pub send_empty_fg: u32,
    pub send_disabled_bg: u32,
    pub send_disabled_fg: u32,
    pub icon: u32,
    pub icon_strong: u32,
    /// 设置页展示的强调色。
    pub settings_accent: u32,
    pub wordmark_ink: u32,
    /// Work 模式主内容区点阵星波标志的基础墨色，由点阵按垂直梯度叠加透明度。
    pub wordmark_dot_ink: u32,
    /// 启动开场矢量标志本体与哑光斜波微光的浅深主题配色与最大覆盖率。
    pub splash_logo_base: u32,
    pub splash_sheen_outer: u32,
    pub splash_sheen_core: u32,
    pub splash_sheen_max_alpha: f32,
    pub icon_current: u32,
    /// 更多的小圆点通过黑白强调色提高对比度,保留原有尺寸。
    pub more_icon_emphasis: u32,
    /// 栏与普通窗控共用悬停底色，浅色按 chrome 背景补偿以保留可见反差。
    pub bar_bg_hover: u32,
    /// 选中底框比悬停略明显；浅色下轻压暗、深色下轻提亮，入口行遵守同一方向。
    pub nav_current_bg: u32,
    pub card_ink: u32,
    pub card_ink_hover: u32,
    /// 托盘图文共用前景，常态比输入卡控件柔和，悬停时同步加强。
    pub tray_ink: u32,
    pub tray_ink_hover: u32,
    /// 环境菜单以蓝色标示当前选择，深色下提高亮度。
    pub environment_check: u32,
    /// 卡面附件按钮的悬停底色。
    pub card_bg_hover: u32,
    /// 输入卡托盘底色：浅色为 #F9F9F9、深色为 #141414，均比各自左面板远离主纸 1 级。
    pub tray_bg: u32,
    /// 次级操作按钮的悬停底色。
    pub tray_bg_hover: u32,
    pub text_placeholder: u32,
    pub input_bg: u32,
    pub caret: u32,
    pub panel_text: u32,
    pub entry_inactive_ink: u32,
    pub panel_label: u32,
    pub panel_icon: u32,
    pub panel_icon_hover: u32,
    pub new_chat_icon: u32,
    pub new_chat_icon_hover: u32,
    pub row_bg_hover: u32,
    pub row_bg_selected: u32,
    /// 左面板入口选中卡片底色：浅色为 #F3F3F3、深色为 #1A1A1A，均与各自左面板相差 7 级灰阶。
    pub entry_selected_bg: u32,
    pub switch_track_bg: u32,
    pub switch_inactive_ink: u32,
    pub switch_slider_bg: u32,
    pub window_ctrl_ink: u32,
    pub window_ctrl_ink_hover: u32,
    pub window_close_hover_bg: u32,
    pub window_close_hover_fg: u32,
    pub tooltip_bg: u32,
    pub tooltip_text: u32,
    pub selection: u32,
}

// 浅色与深色悬停均按各自底色对称补偿灰阶：左栏 14 级、面板行 6 级。
const LIGHT_CHROME_BG: u32 = 0xF2F2F2;
const LIGHT_PANEL_BG: u32 = 0xFAFAFA;
const LIGHT_HOVER_DELTA: u32 = 0x0E0E0E;
const DARK_CONTENT_BG: u32 = 0x0E0E0E;
const DARK_PANEL_BG: u32 = 0x131313;
const DARK_CHROME_BG: u32 = 0x1B1B1B;
const DARK_HOVER_DELTA: u32 = 0x0E0E0E;

/// 浅色主内容、左面板与三条栏依次为 #FFFFFF、#FAFAFA、#F2F2F2,明度台阶为 5 / 8。
pub const LIGHT: Palette = Palette {
    window_border: 0x00000026,
    settings_border: 0x10182824,
    settings_theme_border_selected: 0x202020FF,
    settings_control_bg: 0xF3F3F3,
    settings_switch_bg: 0xB8B8B8,
    settings_switch_thumb: 0xFFFFFF,
    project_control_bg: 0xF3F3F3,
    dialog_overlay: 0x00000066,
    app_bg: LIGHT_CHROME_BG,
    chrome_bg: LIGHT_CHROME_BG,
    content_bg: 0xFFFFFF,
    panel_side_bg: LIGHT_PANEL_BG,
    sidebar_scroll_divider: 0xE2E2E2,
    scrollbar_thumb: 0xE0E0E0,
    scrollbar_thumb_hover: 0xC4C4C4,
    resize_grip: 0xDADADA,
    resize_grip_active: 0xADADAD,
    card_border: 0x10182812,
    input_card_border: 0x10182824,
    input_card_shadow: 0x10182814,
    card_shadow_near: 0x1018280D,
    card_shadow_far: 0x1018280F,
    send_bg: 0x181818,
    send_bg_hover: 0x0A0A0A,
    send_bg_active: 0x000000,
    send_fg: 0xFFFFFF,
    send_empty_bg: 0x949494,
    send_empty_fg: 0xFFFFFF,
    send_disabled_bg: 0xECEDEB,
    send_disabled_fg: 0x969993,
    icon: 0x666666,
    icon_strong: 0x344054,
    settings_accent: 0x82916F,
    wordmark_ink: 0x202020,
    wordmark_dot_ink: 0x767484,
    splash_logo_base: 0x17171A,
    splash_sheen_outer: 0x6A707F,
    splash_sheen_core: 0x9CA3B5,
    splash_sheen_max_alpha: 0.72,
    icon_current: 0x101828,
    more_icon_emphasis: 0x000000,
    bar_bg_hover: LIGHT_CHROME_BG - LIGHT_HOVER_DELTA,
    nav_current_bg: 0xD8D8D8,
    card_ink: 0x303030,
    card_ink_hover: 0x101010,
    tray_ink: 0x727272,
    tray_ink_hover: 0x555555,
    environment_check: 0x367CB3,
    card_bg_hover: 0xF1F1F1,
    tray_bg: 0xF9F9F9,
    tray_bg_hover: 0xECECEC,
    text_placeholder: 0xB4BCC8,
    input_bg: 0xFFFFFF,
    caret: 0x475467,
    panel_text: 0x202020,
    // 未选中入口在轻量悬停底色上保持清晰的正文对比度。
    entry_inactive_ink: 0x5F5F5F,
    panel_label: 0x707070,
    panel_icon: 0x303030,
    panel_icon_hover: 0x101010,
    new_chat_icon: 0x101010,
    new_chat_icon_hover: 0x000000,
    row_bg_hover: 0xF4F4F4,
    row_bg_selected: 0xEDEDED,
    entry_selected_bg: 0xF3F3F3,
    switch_track_bg: 0xF3F3F3,
    switch_inactive_ink: 0x6E6E6E,
    switch_slider_bg: 0xFFFFFF,
    window_ctrl_ink: 0x303030,
    window_ctrl_ink_hover: 0x101010,
    window_close_hover_bg: 0xC42B1C,
    window_close_hover_fg: 0xFFFFFF,
    tooltip_bg: 0x000000,
    tooltip_text: 0xFFFFFF,
    selection: 0xD7E0D0,
};

/// 深色严格镜像浅色的三层背景阶梯：主内容最黑 #0E0E0E，向外逐层略浅（左面板 #131313、左栏 #1B1B1B，台阶 5 / 8）；
/// 输入卡在深色下独立浮起为柔和哑光深灰 #1E1E1E（高于 #141414 托盘与 #0E0E0E 主纸），避免塌成纯黑洞。
pub const DARK: Palette = Palette {
    window_border: 0xFFFFFF24,
    settings_border: 0xFFFFFF1C,
    settings_theme_border_selected: 0xE6E6E6FF,
    settings_control_bg: 0x1A1A1A,
    settings_switch_bg: 0x555555,
    settings_switch_thumb: 0xE6E6E6,
    project_control_bg: 0x1A1A1A,
    dialog_overlay: 0x00000073,
    app_bg: DARK_CHROME_BG,
    chrome_bg: DARK_CHROME_BG,
    content_bg: DARK_CONTENT_BG,
    panel_side_bg: DARK_PANEL_BG,
    sidebar_scroll_divider: 0x2B2B2B,
    scrollbar_thumb: 0x2D2D2D,
    scrollbar_thumb_hover: 0x494949,
    resize_grip: 0x333333,
    resize_grip_active: 0x606060,
    card_border: 0xFFFFFF12,
    input_card_border: 0xFFFFFF1E,
    input_card_shadow: 0x00000040,
    card_shadow_near: 0x00000038,
    card_shadow_far: 0x0000004D,
    send_bg: 0xEAEAEA,
    send_bg_hover: 0xFFFFFF,
    send_bg_active: 0xCFCFCF,
    send_fg: DARK_CONTENT_BG,
    send_empty_bg: 0x6E6E6E,
    send_empty_fg: DARK_CONTENT_BG,
    send_disabled_bg: 0x212220,
    send_disabled_fg: 0x70736D,
    icon: 0x9C9C9C,
    icon_strong: 0xD2DAE6,
    settings_accent: 0xA9B99B,
    wordmark_ink: 0xE6E6E6,
    wordmark_dot_ink: 0x9290A2,
    splash_logo_base: 0x9B9FA9,
    splash_sheen_outer: 0xDDE1EC,
    splash_sheen_core: 0xFFFFFF,
    splash_sheen_max_alpha: 0.80,
    icon_current: 0xF4F6FA,
    more_icon_emphasis: 0xFFFFFF,
    bar_bg_hover: DARK_CHROME_BG + DARK_HOVER_DELTA,
    nav_current_bg: 0x353535,
    card_ink: 0xD8D8D8,
    card_ink_hover: 0xF2F2F2,
    tray_ink: 0x929292,
    tray_ink_hover: 0xBDBDBD,
    environment_check: 0x70B9EC,
    card_bg_hover: 0x2C2C2C,
    tray_bg: 0x141414,
    tray_bg_hover: 0x212121,
    text_placeholder: 0x868E9A,
    input_bg: 0x1E1E1E,
    caret: 0xC8D0DC,
    panel_text: 0xE6E6E6,
    entry_inactive_ink: 0xA6A6A6,
    panel_label: 0x949494,
    panel_icon: 0xD4D4D4,
    panel_icon_hover: 0xF2F2F2,
    new_chat_icon: 0xECECEC,
    new_chat_icon_hover: 0xFFFFFF,
    row_bg_hover: 0x191919,
    row_bg_selected: 0x202020,
    entry_selected_bg: 0x1A1A1A,
    switch_track_bg: 0x1A1A1A,
    switch_inactive_ink: 0x969696,
    switch_slider_bg: DARK_CONTENT_BG,
    window_ctrl_ink: 0xD4D4D4,
    window_ctrl_ink_hover: 0xF4F4F4,
    window_close_hover_bg: 0xC42B1C,
    window_close_hover_fg: 0xFFFFFF,
    tooltip_bg: 0xF2F2F2,
    tooltip_text: DARK_CONTENT_BG,
    selection: 0x364232,
};

pub fn colors(cx: &App) -> &'static Palette {
    if Theme::global(cx).is_dark() {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn choice(cx: &App) -> ThemeChoice {
    if cx
        .try_global::<FollowSystem>()
        .is_some_and(|follow| follow.0)
    {
        ThemeChoice::System
    } else {
        match Theme::global(cx).mode {
            ThemeMode::Light => ThemeChoice::Light,
            ThemeMode::Dark => ThemeChoice::Dark,
        }
    }
}

pub fn select(selected: ThemeChoice, window: &Window, cx: &mut App) {
    if choice(cx) == selected {
        return;
    }
    match selected {
        ThemeChoice::Light => apply(ThemeMode::Light, cx),
        ThemeChoice::Dark => apply(ThemeMode::Dark, cx),
        ThemeChoice::System => {
            cx.set_global(FollowSystem(true));
            apply_resolved(window.appearance().into(), cx);
        }
    }
}

/// 监听随各窗口存活，设置关闭后主窗口仍能同步系统外观。
pub fn observe_system_appearance(window: &Window) {
    window
        .observe_window_appearance(|window, cx| {
            apply_system_appearance(window.appearance(), cx);
        })
        .detach();
}

/// 各窗口的系统外观通知共用此入口，手动选择的配色不受通知影响。
pub(crate) fn apply_system_appearance(appearance: WindowAppearance, cx: &mut App) {
    let mode = ThemeMode::from(appearance);
    if choice(cx) == ThemeChoice::System && Theme::global(cx).mode != mode {
        apply_resolved(mode, cx);
    }
}

/// 手动选择即退出系统跟随，即使当前实际配色与所选模式相同。
pub fn apply(mode: ThemeMode, cx: &mut App) {
    cx.set_global(FollowSystem(false));
    apply_resolved(mode, cx);
}

/// 模式变化先装载组件库配色，再覆盖应用的输入与设置控件颜色并同步底层组件。
fn apply_resolved(mode: ThemeMode, cx: &mut App) {
    Theme::change(mode, None, cx);
    let colors = colors(cx);
    Theme::update(cx, |theme| {
        theme.font_family = UI_FONT_FAMILY.into();
        theme.background = rgb(colors.content_bg).into();
        theme.foreground = rgb(colors.card_ink).into();
        theme.overlay = rgba(colors.dialog_overlay).into();
        // 菜单的鼠标悬停与键盘高亮共用面板行配色，随主题同步更新。
        theme.accent = rgb(colors.row_bg_hover).into();
        theme.accent_foreground = rgb(colors.panel_text).into();
        theme.muted_foreground = rgb(colors.text_placeholder).into();
        theme.caret = rgb(colors.caret).into();
        theme.selection = rgb(colors.selection).into();
        theme.input = rgba(colors.input_card_border).into();
        theme.switch = rgb(colors.settings_switch_bg).into();
        theme.switch_thumb = rgb(colors.settings_switch_thumb).into();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    // 本模块的令牌关系原先全靠注释守:四级阶梯的序与台阶、面板行三档 Δ、
    // 冷暖分工。2026-08-26 走查发现开头那段阶梯摘要已落后两次修订(还写着
    // FCFCFA / F8F7F4),而代码早改成 FDFDFC / F9F8F5——注释守不住,是因为
    // 漏改没有任何东西会响。这几个测试是纯 u32 算术,不碰 gpui,把「注释强制」
    // 换成「机器强制」。同文件里靠编译器守活性的那条(无 allow(dead_code))
    // 从没失效过,对照很说明问题。

    fn r(hex: u32) -> i32 {
        ((hex >> 16) & 0xFF) as i32
    }
    fn g(hex: u32) -> i32 {
        ((hex >> 8) & 0xFF) as i32
    }
    fn b(hex: u32) -> i32 {
        (hex & 0xFF) as i32
    }

    fn luminance(hex: u32) -> f64 {
        let linear = |channel: i32| {
            let value = channel as f64 / 255.;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r(hex)) + 0.7152 * linear(g(hex)) + 0.0722 * linear(b(hex))
    }

    fn contrast(foreground: u32, background: u32) -> f64 {
        let foreground = luminance(foreground);
        let background = luminance(background);
        (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
    }

    /// 主内容、左面板与三条栏由亮到暗;输入卡不再单列为第四档。
    const LADDER: [(&str, u32); 3] = [
        ("主内容白纸 LIGHT.content_bg", LIGHT.content_bg),
        ("左面板 LIGHT.panel_side_bg", LIGHT.panel_side_bg),
        ("三条栏 LIGHT.chrome_bg", LIGHT.chrome_bg),
    ];

    #[test]
    fn top_content_paper_is_pure_white() {
        assert_eq!(LIGHT.content_bg, 0xFFFFFF);
    }

    #[test]
    fn content_panel_and_bars_have_distinct_descending_backgrounds() {
        assert!(g(LIGHT.content_bg) > g(LIGHT.panel_side_bg));
        assert!(g(LIGHT.panel_side_bg) > g(LIGHT.chrome_bg));
        assert_eq!(LIGHT.app_bg, LIGHT.chrome_bg);
    }

    #[test]
    fn ladder_steps_match_the_recorded_sizes() {
        // 三层的两个明度台阶,与模块开头的配色约定一致。
        let steps: Vec<i32> = LADDER.windows(2).map(|p| g(p[0].1) - g(p[1].1)).collect();
        assert_eq!(
            steps,
            vec![5, 8],
            "阶梯台阶变了。改档位是可以的,但模块开头的阶梯注释要一起改",
        );
    }

    #[test]
    fn ladder_stays_neutral() {
        for (name, hex) in LADDER {
            assert_eq!(r(hex), g(hex), "{name} 不应带色偏");
            assert_eq!(g(hex), b(hex), "{name} 不应带色偏");
        }
    }

    #[test]
    fn hover_contrast_tracks_each_surface_and_selection_is_stronger() {
        // 浅色向暗走、深色向亮走，两套主题各表面的悬停与选中灰阶差严格对称。
        for (colors, sign) in [(&LIGHT, 1), (&DARK, -1)] {
            for (name, background, hovered, expected_delta) in [
                ("左栏", colors.chrome_bg, colors.bar_bg_hover, 14),
                ("入口行", colors.panel_side_bg, colors.row_bg_hover, 6),
                ("托盘", colors.tray_bg, colors.tray_bg_hover, 13),
            ] {
                assert_eq!(
                    sign * (g(background) - g(hovered)),
                    expected_delta,
                    "{name}: 悬停应保留约定的镜像灰阶差"
                );
            }
            for (name, background, hovered, selected, selected_delta) in [
                (
                    "左栏",
                    colors.chrome_bg,
                    colors.bar_bg_hover,
                    colors.nav_current_bg,
                    26,
                ),
                (
                    "入口行",
                    colors.panel_side_bg,
                    colors.row_bg_hover,
                    colors.row_bg_selected,
                    13,
                ),
            ] {
                assert_eq!(
                    sign * (g(background) - g(selected)),
                    selected_delta,
                    "{name}: 选中反差应严格镜像"
                );
                assert!(
                    contrast(selected, background) > contrast(hovered, background),
                    "{name}: 选中信号必须比悬停更明确"
                );
            }
            assert_eq!(
                sign * (g(colors.input_bg) - g(colors.card_bg_hover)),
                14,
                "附件: 卡面悬停反差应在深浅两套主题间保持对称"
            );
        }
    }

    /// 栏与面板各自的悬停底框保持中性灰，分别用于设置标题栏与主窗口中间纸顶带窗控。
    #[test]
    fn window_control_surfaces_use_neutral_hover_backgrounds() {
        for colors in [&LIGHT, &DARK] {
            for hover in [colors.bar_bg_hover, colors.row_bg_hover] {
                assert_eq!(r(hover), g(hover));
                assert_eq!(g(hover), b(hover));
            }
        }
    }

    #[test]
    fn panel_controls_match_the_neutral_paper() {
        for colors in [&LIGHT, &DARK] {
            for color in [
                colors.row_bg_hover,
                colors.row_bg_selected,
                colors.entry_selected_bg,
                colors.switch_track_bg,
                colors.tray_bg,
                colors.tray_bg_hover,
            ] {
                assert_eq!(r(color), g(color), "行反馈底色与切换槽应保持中性灰");
                assert_eq!(g(color), b(color), "行反馈底色与切换槽不应偏黄或偏蓝");
            }
        }
    }

    #[test]
    fn panel_text_is_readable_on_each_surface() {
        for colors in [&LIGHT, &DARK] {
            for (name, foreground, background) in [
                ("选中入口", colors.panel_text, colors.panel_side_bg),
                (
                    "未选中入口",
                    colors.entry_inactive_ink,
                    colors.panel_side_bg,
                ),
                (
                    "未选中入口悬停",
                    colors.entry_inactive_ink,
                    colors.row_bg_hover,
                ),
                ("分组标题", colors.panel_label, colors.panel_side_bg),
                (
                    "未选中模式",
                    colors.switch_inactive_ink,
                    colors.switch_track_bg,
                ),
                ("选中模式", colors.panel_text, colors.switch_slider_bg),
                ("悬停入口", colors.panel_text, colors.row_bg_hover),
                ("选中入口", colors.panel_text, colors.row_bg_selected),
                ("选中入口卡片", colors.panel_text, colors.entry_selected_bg),
                ("输入文字与图标", colors.card_ink, colors.input_bg),
                ("托盘图文", colors.tray_ink, colors.tray_bg),
                ("托盘悬停", colors.tray_ink_hover, colors.row_bg_hover),
                ("标语", colors.wordmark_ink, colors.content_bg),
                ("提示", colors.tooltip_text, colors.tooltip_bg),
                ("设置正文", colors.panel_text, colors.content_bg),
                ("设置控件", colors.panel_text, colors.settings_control_bg),
                ("项目次级操作", colors.card_ink, colors.project_control_bg),
                ("发送", colors.send_fg, colors.send_bg),
                ("发送悬停", colors.send_fg, colors.send_bg_hover),
                ("发送按下", colors.send_fg, colors.send_bg_active),
            ] {
                let ratio = contrast(foreground, background);
                assert!(ratio >= 4.5, "{name} 文字对比度 {ratio:.2}:1 低于 4.5:1");
            }
            assert!(
                contrast(colors.tray_ink, colors.tray_bg)
                    < contrast(colors.card_ink, colors.tray_bg),
                "托盘辅助图文应比输入卡控件柔和"
            );
        }
    }

    #[test]
    fn empty_send_arrow_remains_visible_in_both_themes() {
        for colors in [&LIGHT, &DARK] {
            assert!(
                contrast(colors.send_empty_fg, colors.send_empty_bg) >= 3.,
                "空草稿发送箭头应与圆钮底色保留图形对比度"
            );
        }
    }

    #[test]
    fn dark_surfaces_and_feedback_keep_their_depth_and_contrast() {
        // 深色三层阶梯严格镜像浅色：主内容最暗，左面板与左栏逐层略浅（台阶同样为 5 / 8）。
        let dark_ladder = [DARK.content_bg, DARK.panel_side_bg, DARK.chrome_bg];
        for color in dark_ladder {
            assert_eq!(r(color), g(color));
            assert_eq!(g(color), b(color));
        }
        let dark_steps: Vec<i32> = dark_ladder.windows(2).map(|p| g(p[1]) - g(p[0])).collect();
        assert_eq!(dark_steps, vec![5, 8], "深色三层阶梯应严格镜像浅色 5 / 8");
        assert_eq!(DARK.app_bg, DARK.chrome_bg);
        assert!(
            g(DARK.input_bg) > g(DARK.tray_bg) && g(DARK.tray_bg) > g(DARK.content_bg),
            "深色输入卡应浮起于托盘与最黑主内容之上"
        );
        assert_eq!(DARK.switch_slider_bg, DARK.content_bg);
        assert_eq!(
            g(DARK.tray_bg) - g(DARK.content_bg),
            g(LIGHT.content_bg) - g(LIGHT.tray_bg),
            "深浅托盘相对主内容的灰阶差应严格镜像"
        );
        assert_eq!(
            g(DARK.entry_selected_bg) - g(DARK.panel_side_bg),
            g(LIGHT.panel_side_bg) - g(LIGHT.entry_selected_bg),
            "深浅选中卡片相对左面板的灰阶差应严格镜像"
        );
        assert!(g(DARK.row_bg_hover) > g(DARK.panel_side_bg));
        assert!(g(DARK.nav_current_bg) > g(DARK.bar_bg_hover));
        assert!(g(DARK.row_bg_selected) > g(DARK.row_bg_hover));
        assert!(g(DARK.entry_selected_bg) > g(DARK.row_bg_hover));
        assert!(g(DARK.icon_current) > g(DARK.icon_strong));
        assert!(g(DARK.resize_grip_active) > g(DARK.resize_grip));
        assert!(g(DARK.scrollbar_thumb_hover) > g(DARK.scrollbar_thumb));
        assert_ne!(DARK.resize_grip, DARK.scrollbar_thumb);
        assert_ne!(DARK.resize_grip_active, DARK.scrollbar_thumb_hover);
        assert!(contrast(DARK.text_placeholder, DARK.input_bg) >= 4.5);
        assert!(contrast(DARK.caret, DARK.input_bg) >= 4.5);
        assert!(contrast(DARK.card_ink, DARK.selection) >= 4.5);
    }

    #[test]
    fn both_idle_greys_darken_toward_the_same_endpoint() {
        // 各表面的静置色独立,悬停都必须向更深的前景变化。
        for (name, idle, hovered) in [
            ("栏图标", LIGHT.icon, LIGHT.icon_strong),
            (
                "窗控图标",
                LIGHT.window_ctrl_ink,
                LIGHT.window_ctrl_ink_hover,
            ),
            ("卡面", LIGHT.card_ink, LIGHT.card_ink_hover),
            ("托盘", LIGHT.tray_ink, LIGHT.tray_ink_hover),
            ("面板图标", LIGHT.panel_icon, LIGHT.panel_icon_hover),
            ("新聊天图标", LIGHT.new_chat_icon, LIGHT.new_chat_icon_hover),
        ] {
            assert!(
                g(idle) > g(hovered),
                "{name}(G={})必须比悬停终点(G={})浅,否则悬停会变浅",
                g(idle),
                g(hovered),
            );
        }
    }

    #[test]
    fn the_current_page_tint_outranks_the_hover_endpoint() {
        // 「当前所在页」必须比悬停加深终点还深。反过来的话,悬停任意一枚导航图标
        // 都会比当前页那枚更重,当前页的信号被光标随手盖掉;而 chrome::IconEmphasis
        // 的 hover 档也会把当前页拉浅,读成「离开了这一页」。
        assert!(
            g(LIGHT.icon_current) < g(LIGHT.icon_strong),
            "当前页那档(LIGHT.icon_current G={})必须比加深终点(LIGHT.icon_strong G={})深",
            g(LIGHT.icon_current),
            g(LIGHT.icon_strong),
        );
        // 与 LIGHT.icon_strong 同属蓝灰族,保持当前页与栏悬停的色温一致。
        // 换成中性灰或带别的色温就不再是「同一件事的不同强度」了。
        assert!(
            b(LIGHT.icon_current) - r(LIGHT.icon_current) >= 6,
            "LIGHT.icon_current 褪成中性灰了:B-R={},与 LIGHT.icon_strong 的蓝灰族对不上",
            b(LIGHT.icon_current) - r(LIGHT.icon_current),
        );
    }

    #[test]
    fn switch_track_sits_softly_below_the_content_paper() {
        // 主纸顶部的切换器底槽相对主纸均错开 12 级灰阶，滑块与主纸同档并用细描边定形。
        assert_eq!(
            g(LIGHT.content_bg) - g(LIGHT.switch_track_bg),
            12,
            "浅色槽底相对主白纸的 Δ 应为 12,实为 {}",
            g(LIGHT.content_bg) - g(LIGHT.switch_track_bg),
        );
        assert_eq!(
            g(DARK.switch_track_bg) - g(DARK.content_bg),
            12,
            "深色槽底相对最深主纸的 Δ 应镜像为 12,实为 {}",
            g(DARK.switch_track_bg) - g(DARK.content_bg),
        );
        assert_eq!(
            DARK.switch_slider_bg, DARK.content_bg,
            "深色胶囊滑块应镜像浅色，与主内容同档最深"
        );
    }

    #[test]
    fn slider_and_card_sit_at_the_top_of_the_ladder() {
        // 浅色主内容、输入卡与滑块同取纯白;深色滑块随最黑主内容,输入卡独立浮起为哑光深灰。
        assert_eq!(
            LIGHT.input_bg, LIGHT.content_bg,
            "浅色输入卡应与主内容同为纯白"
        );
        assert_eq!(
            LIGHT.switch_slider_bg, LIGHT.input_bg,
            "浅色滑块应与输入卡同取纯白顶档"
        );
        assert!(
            g(DARK.input_bg) > g(DARK.content_bg),
            "深色输入卡应比最黑主内容浮起一层"
        );
    }

    #[test]
    fn the_resize_grip_stays_apart_from_the_scrollbar_and_darkens_when_held() {
        // 把手条与滚动条滑块都是贴面板右缘的竖条:同值时屏上分不清是哪根,
        // 按颜色认滑块(`app/tests/session_lists.rs`)与把手条(`app/tests/left_panel.rs`)
        // 的断言也会认错对象。
        for grip in [LIGHT.resize_grip, LIGHT.resize_grip_active] {
            for thumb in [LIGHT.scrollbar_thumb, LIGHT.scrollbar_thumb_hover] {
                assert_ne!(
                    grip, thumb,
                    "把手条 #{grip:06X} 与滚动条滑块同值,两根竖条分不清"
                );
            }
        }
        // 「悬停浅、按住深」(2026-10-28 用户要求)。把手条测试按两个令牌分辨状态,
        // 两值对调它照样绿,深浅方向只有这里守。
        assert!(
            g(LIGHT.resize_grip_active) < g(LIGHT.resize_grip),
            "按住档(G={})必须比悬停档(G={})深",
            g(LIGHT.resize_grip_active),
            g(LIGHT.resize_grip),
        );
    }

    #[gpui::test]
    fn applying_themes_keeps_the_bundled_ui_font_family(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            for mode in [ThemeMode::Light, ThemeMode::Dark, ThemeMode::Light] {
                apply(mode, cx);
                assert_eq!(Theme::global(cx).font_family.as_ref(), UI_FONT_FAMILY);
            }
        });
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn bundled_inter_and_harmonyos_sans_shape_mixed_weights_in_directwrite() {
        use gpui::{point, px, Font, FontRun, FontWeight, RenderGlyphParams};

        let text_system = gpui_platform::current_platform(false).text_system();
        text_system
            .add_fonts(bundled_fonts())
            .expect("内嵌字体应能注册到 DirectWrite");

        let fallbacks = Some(ui_font_fallbacks());
        // 冷缓存先直接排版，复现应用真实启动路径（未预先手动查询中文字体）。
        let text = "Work 欢迎回来";
        let cjk_offset = text.find('欢').unwrap();
        let mut shaped_inter_ids = Vec::new();
        let mut shaped_cjk_ids = Vec::new();
        for weight in [FontWeight::NORMAL, FontWeight::MEDIUM] {
            let inter = text_system
                .font_id(&Font {
                    family: UI_FONT_FAMILY.into(),
                    weight,
                    fallbacks: fallbacks.clone(),
                    ..Default::default()
                })
                .expect("Inter 应可解析");
            let layout = text_system.layout_line(
                text,
                px(14.),
                &[FontRun {
                    len: text.len(),
                    font_id: inter,
                }],
            );
            let latin_run = layout
                .runs
                .iter()
                .find(|run| run.glyphs.iter().any(|glyph| glyph.index == 0))
                .expect("英文片段应产生字形 run");
            let cjk_run = layout
                .runs
                .iter()
                .find(|run| run.glyphs.iter().any(|glyph| glyph.index == cjk_offset))
                .expect("中文片段应产生字形 run");
            assert_eq!(latin_run.font_id, inter, "西文应由 Inter 渲染");
            assert_ne!(cjk_run.font_id, inter, "中文应走回退字体");
            assert_eq!(cjk_run.glyphs.len(), 4, "四个汉字应全部完成排版");

            let harmony = text_system
                .font_id(&Font {
                    family: UI_FONT_FALLBACK_CJK.into(),
                    weight,
                    ..Default::default()
                })
                .expect("HarmonyOS Sans SC 应可解析");
            let cjk_metrics = text_system.font_metrics(cjk_run.font_id);
            let harmony_metrics = text_system.font_metrics(harmony);
            assert_eq!(
                (
                    cjk_metrics.units_per_em,
                    cjk_metrics.ascent,
                    cjk_metrics.descent,
                    cjk_metrics.cap_height,
                ),
                (
                    harmony_metrics.units_per_em,
                    harmony_metrics.ascent,
                    harmony_metrics.descent,
                    harmony_metrics.cap_height,
                ),
                "中文回退字体的度量应匹配内嵌 HarmonyOS Sans SC"
            );
            assert_eq!(
                text_system.glyph_for_char(cjk_run.font_id, '欢'),
                text_system.glyph_for_char(harmony, '欢'),
                "中文回退字形应来自内嵌 HarmonyOS Sans SC，而非微软雅黑"
            );
            if let Ok(yahei) = text_system.font_id(&Font {
                family: "Microsoft YaHei".into(),
                weight,
                ..Default::default()
            }) {
                assert_ne!(
                    text_system.glyph_for_char(cjk_run.font_id, '欢'),
                    text_system.glyph_for_char(yahei, '欢'),
                    "中文不应退回微软雅黑"
                );
            }

            for (font_id, ch) in [(inter, 'W'), (cjk_run.font_id, '欢')] {
                let params = RenderGlyphParams {
                    font_id,
                    glyph_id: text_system.glyph_for_char(font_id, ch).unwrap(),
                    font_size: px(22.),
                    subpixel_variant: point(0, 0),
                    scale_factor: 1.,
                    is_emoji: false,
                    subpixel_rendering: false,
                    dilation: 0,
                };
                let bounds = text_system
                    .glyph_raster_bounds(&params)
                    .expect("灰度对称模式应能计算字形栅格边界");
                let (size, bitmap) = text_system
                    .rasterize_glyph(&params, bounds)
                    .expect("灰度对称模式应能栅格化字形");
                assert_eq!(bitmap.len(), (size.width.0 * size.height.0) as usize);
                assert!(bitmap.iter().any(|&alpha| alpha > 0 && alpha < 255));
            }

            shaped_inter_ids.push(inter);
            shaped_cjk_ids.push(cjk_run.font_id);
        }
        assert_ne!(
            shaped_inter_ids[0], shaped_inter_ids[1],
            "Inter Regular 与 Medium 应解析为不同字形"
        );
        assert_ne!(
            shaped_cjk_ids[0], shaped_cjk_ids[1],
            "HarmonyOS Sans SC Regular 与 Medium 应解析为不同字形"
        );
    }
}
