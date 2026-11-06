//! 设计稿配色令牌(hex,0xRRGGBB)。用 `gpui::rgb(theme::X)` 使用。
//!
//! 没有 `allow(dead_code)`:令牌一旦没人引用就该删,靠编译器提醒。

/// 三层使用中性灰:主内容 FFFFFF > 中间纸 F6F6F6 > Chrome ECECEC。
/// RGB 明度为 255 > 246 > 236,台阶 9 / 10;输入卡与主内容同为纯白。
/// 顶层纯白、三层顺序和中性色由本模块末尾的测试守住。
pub const APP_BG: u32 = 0xECECEC;
pub const CHROME_BG: u32 = APP_BG;
/// 最上层主内容白纸必须为纯白,不再使用偏暖的近白色。
pub const CONTENT_BG: u32 = 0xFFFFFF;
/// 连续中间纸的浅灰底色;左侧展开区域露出这张纸。
pub const PANEL_SIDE_BG: u32 = 0xF6F6F6;
/// 控件描边使用冷灰族 gray-300。
pub const BORDER_STRONG: u32 = 0xD0D5DD;
/// 左面板滚动分界在浅灰纸上加深一档，保持 1px 细线。
pub const SIDEBAR_SCROLL_DIVIDER: u32 = 0xE2E2E2;
/// 左面板与消息区共用浅色滚动条，悬停与拖动时加深。
pub const SCROLLBAR_THUMB: u32 = 0xE0E0E0;
pub const SCROLLBAR_THUMB_HOVER: u32 = 0xC4C4C4;
/// 左面板拖拽柄中段的把手条:悬停浅、拖动深。与滚动条同族中性灰,但取自己的值——
/// 两者都是贴右缘的竖条,同值会让它们在屏上与测试里(按色找滑块)都分不清。
pub const RESIZE_GRIP: u32 = 0xDADADA;
pub const RESIZE_GRIP_ACTIVE: u32 = 0xADADAD;
/// 浅色控件与托盘的发丝描边(#101828 @ 7%,0xRRGGBBAA,用 gpui::rgba)。
/// 输入卡单独使用更清楚的 INPUT_CARD_BORDER。
pub const CARD_BORDER: u32 = 0x10182812;
/// 输入卡的 1px 常态描边(#101828 @ 14%,0xRRGGBBAA),聚焦时也不加深。
pub const INPUT_CARD_BORDER: u32 = 0x10182824;
/// 输入卡的两层柔影共用此色(#101828 @ 8%,0xRRGGBBAA):
/// 贴边层下移 1px/模糊 3px,远影层下移 4px/模糊 12px,扩展均为 0。
/// 托盘自身不投影,输入卡的阴影几何由 ai_input.rs 独立设置。
pub const INPUT_CARD_SHADOW: u32 = 0x10182814;
/// 悬停提示阴影(#101828 低透明度,0xRRGGBBAA,用 gpui::rgba):
/// 近层贴触(小偏移小模糊)+ 远层环境(大偏移大模糊),两层才有"浮"的体积感。
pub const CARD_SHADOW_NEAR: u32 = 0x1018280D;
pub const CARD_SHADOW_FAR: u32 = 0x1018280F;
/// 大面积浮起表面的贴触与环境阴影,与悬停提示共用墨色族。
pub const SURFACE_SHADOW_NEAR: u32 = 0x10182818;
pub const SURFACE_SHADOW_FAR: u32 = 0x10182810;
/// 发送按钮底色与悬停底色(gray-900 / gray-800)。
pub const SEND_BG: u32 = 0x111827;
pub const SEND_BG_HOVER: u32 = 0x1F2937;
/// 发送钮上的箭头:墨底上的反白前景。
pub const SEND_FG: u32 = 0xFFFFFF;
/// 左柱与底栏的图标静置灰,只由 `chrome::IconSurface::Bar` 引用。
/// 窗控钮、卡面与托盘分别使用独立前景令牌,由 `chrome::IconSurface` 统一取色。
pub const ICON: u32 = 0x666666;
/// 栏图标悬停与 active 的加深终点,卡面与面板各自使用独立令牌。
pub const ICON_STRONG: u32 = 0x344054;
/// 左上角 Logo 的墨色:用户定的黑色版,纯黑。只由 `title_bar::logo_img` 引用。
pub const LOGO_INK: u32 = 0x000000;
/// 输入卡上方品牌组合(羚羊 + 标语)的墨色。与左上角 Logo 同一个:两只羚羊同屏,
/// 颜色不同就像两个标志。只由 `wordmark::wordmark` 引用。
pub const WORDMARK_INK: u32 = LOGO_INK;
/// 左柱「当前所在页」那一档(gray-900,与 ICON_STRONG 同族再深两级)。
///
/// **比加深终点 `ICON_STRONG` 还深**,所以它压在悬停之上:悬停当前页不会把它拉浅
/// (那会被读成「离开了这一页」),这条由 `chrome::IconEmphasis` 的 hover 档与
/// 本文件末尾的测试一起守。
///
/// 沿用用户确认的当前页深色前景;圆角底块增加后仍保持这档强调。
pub const ICON_CURRENT: u32 = 0x101828;
/// 左柱当前页的中性浅灰底块,无描边和阴影。
pub const NAV_CURRENT_BG: u32 = 0xDCDCDC;
/// 输入卡与托盘的文字和静置图标共用实墨色,避免同一行的前景各自漂移。
pub const CARD_INK: u32 = 0x303030;
/// 卡面与托盘悬停加深,不通过描边或背景改变图标分量。
pub const CARD_INK_HOVER: u32 = 0x101010;
/// 白色输入卡的占位提示,使用浅灰以区别于正文和控件文字。
/// 面板文字独立使用 PANEL_TEXT,不沿用这档弱提示。
/// `main.rs` 的 `muted_foreground` 覆盖也引用本常量。
pub const TEXT_PLACEHOLDER: u32 = 0xB4BCC8;
/// 输入卡与主内容同为纯白,通过独立的清晰边框、轻影和托盘底色区分。
pub const INPUT_BG: u32 = 0xFFFFFF;
/// 输入光标 gray-600:#344054 看着近黑、品牌蓝太跳,取中间档。
/// 由 `main.rs` 覆盖进 gpui-component 全局主题(与 TEXT_PLACEHOLDER 同为三槽之一,
/// 那两槽已引用本模块,这一槽不该再是裸字面量)。
pub const CARET: u32 = 0x475467;

// ── 会话面板内容与反馈 ─────────────────────────────────────────────────
/// 选中入口、目录名称与当前模式的文字使用实墨色,不继承图标强调档。
pub const PANEL_TEXT: u32 = 0x202020;
/// 未选中入口的文字与图标共用浅灰,悬停也保持此档以突出当前选择。
pub const ENTRY_INACTIVE_INK: u32 = 0x666666;
/// 工作区标题与右侧搜索共用浅灰,悬停不加深,以区别于入口和目录名称。
pub const PANEL_LABEL: u32 = 0x707070;
/// 选中项目入口、当前模式、目录与行尾操作共用静置图标色,均保持清晰。
pub const PANEL_ICON: u32 = 0x303030;
/// 常规面板图标的悬停加深色。
pub const PANEL_ICON_HOVER: u32 = 0x101010;
/// 选中的新聊天图标保持近黑色,与未选中入口的浅灰形成层次。
pub const NEW_CHAT_ICON: u32 = 0x101010;
/// 选中的新聊天悬停继续加深,保持清楚的可点反馈。
pub const NEW_CHAT_ICON_HOVER: u32 = 0x000000;

// 以中间纸 PANEL_SIDE_BG 的**绿通道**(0xF6F6F6 → G=246)为基准记亮度差:
// 悬停 Δ12(G=234),选中 Δ17(G=229),常驻底框比悬停反馈更深一档。
// 悬停与选中都和纸面保持中性灰,只用深浅区分两种反馈。
// 色差、中性与文字对比度由本模块末尾的测试一起守住。
/// 悬停:中性平铺底色,不额外浮起。
pub const ROW_BG_HOVER: u32 = 0xEAEAEA;
/// 选中:常驻浅灰圆角底框,不改变字号或文字字重。
pub const ROW_BG_SELECTED: u32 = 0xE5E5E5;

// ── 模式切换器(Work / Code)─────────────────────────────────────────
/// 槽底:中性灰,比中间纸深一档(G=232,Δ14),清楚衬出白色滑块。
pub const SWITCH_TRACK_BG: u32 = 0xE8E8E8;
/// 未选模式的图标与文字使用同一浅色,只在切换为当前模式后加深。
pub const SWITCH_INACTIVE_INK: u32 = 0x666666;
/// 滑块:纯白,只用发丝描边定形,不再叠一层阴影。
pub const SWITCH_SLIDER_BG: u32 = 0xFFFFFF;

// ── 自绘窗控钮 ─────────────────────────────────────────────────────────
/// 窗控图标的常态实墨色,在浅灰顶栏上保持清楚。
pub const WINDOW_CTRL_INK: u32 = 0x303030;
/// 最小化与最大化图标悬停时继续加深;关闭图标使用独立的反白前景。
pub const WINDOW_CTRL_INK_HOVER: u32 = 0x101010;
/// 最小化/最大化悬停底:中性灰,只作命中反馈,不进暖调阶梯。以栏底 CHROME_BG 的
/// 绿通道记差,取 Δ20(G=216)。
///
/// 起初的 #E9E9E9 是照暖灰栏底 #F2F1ED 定的(Δ8);2026-09-13 栏底换成中性灰 #ECECEC 时
/// 它没跟着重算,只剩 Δ3,悬停在屏上等于消失——2026-09-23 用户以为窗控钮根本没有悬停。
/// 重定时先提 Δ10,用户回「明显一点」,
/// 于是直接翻倍:小步调在屏上看不出来。
/// Δ 由 `window_control_hover_tracks_the_chrome_bg` 守,改栏底而忘了它时那条先红。
pub const WINDOW_CTRL_HOVER_BG: u32 = 0xD8D8D8;
/// 关闭钮悬停:沿用 Windows 惯例的红底白叉。
pub const WINDOW_CLOSE_HOVER_BG: u32 = 0xC42B1C;
pub const WINDOW_CLOSE_HOVER_FG: u32 = 0xFFFFFF;

/// 悬停提示统一使用黑底白字,与浅色界面形成清楚的对比。
pub const TOOLTIP_BG: u32 = 0x000000;
pub const TOOLTIP_TEXT: u32 = 0xFFFFFF;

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

    /// 三层纸面由亮到暗;输入卡属于主内容,不再单列为第四档。
    const LADDER: [(&str, u32); 3] = [
        ("主内容白纸 CONTENT_BG", CONTENT_BG),
        ("中间纸 PANEL_SIDE_BG", PANEL_SIDE_BG),
        ("底层 CHROME_BG", CHROME_BG),
    ];

    #[test]
    fn surface_shadows_remain_light_and_share_the_card_ink() {
        for color in [SURFACE_SHADOW_NEAR, SURFACE_SHADOW_FAR] {
            assert_eq!(color >> 8, CARD_SHADOW_NEAR >> 8);
            let alpha = color & 0xFF;
            assert!(alpha > 0 && alpha <= 0x20);
        }
    }

    #[test]
    fn top_content_paper_is_pure_white() {
        assert_eq!(CONTENT_BG, 0xFFFFFF);
    }

    #[test]
    fn ladder_descends_strictly_by_green_channel() {
        for pair in LADDER.windows(2) {
            let (up_name, up) = pair[0];
            let (down_name, down) = pair[1];
            assert!(
                g(up) > g(down),
                "阶梯必须严格由亮到暗:{up_name}(G={}) 应亮于 {down_name}(G={})",
                g(up),
                g(down),
            );
        }
    }

    #[test]
    fn ladder_steps_match_the_recorded_sizes() {
        // 三层的两个明度台阶,与模块开头的配色约定一致。
        let steps: Vec<i32> = LADDER.windows(2).map(|p| g(p[0].1) - g(p[1].1)).collect();
        assert_eq!(
            steps,
            vec![9, 10],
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
    fn panel_row_feedback_deltas_track_panel_side_bg() {
        // 悬停与选中底色以 PANEL_SIDE_BG 的绿通道为基准记差。
        for (color, delta) in [(ROW_BG_HOVER, 12), (ROW_BG_SELECTED, 17)] {
            assert_eq!(g(PANEL_SIDE_BG) - g(color), delta);
        }
    }

    /// 窗控钮悬停底按栏底记差,钉死 Δ20、保持中性灰。补的是 2026-09-13 那个洞:
    /// 栏底从暖灰换成中性灰时这一档没跟着重算,Δ 从 8 缩到 3、悬停在屏上消失,
    /// 而当时没有任何东西会响。
    /// 变异验证:改回 0xE9E9E9 第一条红;换成带冷调的 0xD8D8DC 第二条红。
    #[test]
    fn window_control_hover_tracks_the_chrome_bg() {
        let delta = g(CHROME_BG) - g(WINDOW_CTRL_HOVER_BG);
        assert_eq!(
            delta, 20,
            "窗控钮悬停底相对栏底的 Δ 应为 20,实为 {delta}。改栏底时这一档要跟着重算",
        );
        assert!(
            r(WINDOW_CTRL_HOVER_BG) == g(WINDOW_CTRL_HOVER_BG)
                && g(WINDOW_CTRL_HOVER_BG) == b(WINDOW_CTRL_HOVER_BG),
            "窗控钮悬停底应为中性灰,不带冷暖色偏",
        );
    }

    #[test]
    fn panel_controls_match_the_neutral_paper() {
        for color in [ROW_BG_HOVER, ROW_BG_SELECTED, SWITCH_TRACK_BG] {
            assert_eq!(r(color), g(color), "行反馈底色与切换槽应保持中性灰");
            assert_eq!(g(color), b(color), "行反馈底色与切换槽不应偏黄或偏蓝");
        }
    }

    #[test]
    fn panel_text_is_readable_on_each_surface() {
        for (name, foreground, background) in [
            ("选中入口", PANEL_TEXT, PANEL_SIDE_BG),
            ("未选中入口", ENTRY_INACTIVE_INK, PANEL_SIDE_BG),
            ("未选中入口悬停", ENTRY_INACTIVE_INK, ROW_BG_HOVER),
            ("分组标题", PANEL_LABEL, PANEL_SIDE_BG),
            ("未选中模式", SWITCH_INACTIVE_INK, SWITCH_TRACK_BG),
            ("选中模式", PANEL_TEXT, SWITCH_SLIDER_BG),
            ("悬停入口", PANEL_TEXT, ROW_BG_HOVER),
            ("选中入口", PANEL_TEXT, ROW_BG_SELECTED),
            ("输入文字与图标", CARD_INK, INPUT_BG),
            ("托盘文字与图标", CARD_INK, PANEL_SIDE_BG),
        ] {
            let ratio = contrast(foreground, background);
            assert!(ratio >= 4.5, "{name} 文字对比度 {ratio:.2}:1 低于 4.5:1");
        }
    }

    #[test]
    fn both_idle_greys_darken_toward_the_same_endpoint() {
        // 各表面的静置色独立,悬停都必须向更深的前景变化。
        for (name, idle, hovered) in [
            ("栏图标", ICON, ICON_STRONG),
            ("窗控图标", WINDOW_CTRL_INK, WINDOW_CTRL_INK_HOVER),
            ("卡面与托盘", CARD_INK, CARD_INK_HOVER),
            ("面板图标", PANEL_ICON, PANEL_ICON_HOVER),
            ("新聊天图标", NEW_CHAT_ICON, NEW_CHAT_ICON_HOVER),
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
            g(ICON_CURRENT) < g(ICON_STRONG),
            "当前页那档(ICON_CURRENT G={})必须比加深终点(ICON_STRONG G={})深",
            g(ICON_CURRENT),
            g(ICON_STRONG),
        );
        // 与 ICON_STRONG 同属蓝灰族,保持当前页与栏悬停的色温一致。
        // 换成中性灰或带别的色温就不再是「同一件事的不同强度」了。
        assert!(
            b(ICON_CURRENT) - r(ICON_CURRENT) >= 6,
            "ICON_CURRENT 褪成中性灰了:B-R={},与 ICON_STRONG 的蓝灰族对不上",
            b(ICON_CURRENT) - r(ICON_CURRENT),
        );
    }

    #[test]
    fn switch_track_sits_one_step_below_the_panel() {
        // 模式切换器槽底以面板底记差,保持 14 级中性灰层次。
        assert_eq!(
            g(PANEL_SIDE_BG) - g(SWITCH_TRACK_BG),
            14,
            "槽底相对面板底的 Δ 应为 14,实为 {}",
            g(PANEL_SIDE_BG) - g(SWITCH_TRACK_BG),
        );
    }

    #[test]
    fn slider_and_card_sit_at_the_top_of_the_ladder() {
        // 主内容、输入卡与滑块都取纯白;卡面用独立轻影与描边,滑块只用边框定形。
        assert_eq!(INPUT_BG, CONTENT_BG, "输入卡与主内容同为纯白");
        assert_eq!(SWITCH_SLIDER_BG, INPUT_BG, "滑块应与输入卡同取纯白顶档");
    }

    #[test]
    fn the_resize_grip_stays_apart_from_the_scrollbar_and_darkens_when_held() {
        // 把手条与滚动条滑块都是贴面板右缘的竖条:同值时屏上分不清是哪根,
        // 按颜色认滑块(`app/tests/session_lists.rs`)与把手条(`app/tests/left_panel.rs`)
        // 的断言也会认错对象。
        for grip in [RESIZE_GRIP, RESIZE_GRIP_ACTIVE] {
            for thumb in [SCROLLBAR_THUMB, SCROLLBAR_THUMB_HOVER] {
                assert_ne!(
                    grip, thumb,
                    "把手条 #{grip:06X} 与滚动条滑块同值,两根竖条分不清"
                );
            }
        }
        // 「悬停浅、按住深」(2026-10-28 用户要求)。把手条测试按两个令牌分辨状态,
        // 两值对调它照样绿,深浅方向只有这里守。
        assert!(
            g(RESIZE_GRIP_ACTIVE) < g(RESIZE_GRIP),
            "按住档(G={})必须比悬停档(G={})深",
            g(RESIZE_GRIP_ACTIVE),
            g(RESIZE_GRIP),
        );
    }
}
