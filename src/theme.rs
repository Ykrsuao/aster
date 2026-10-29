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
/// 右面板比主区深一小档,用中性浅灰区分内部区域,不增加纸面层级。
pub const RIGHT_PANEL_BG: u32 = 0xFAFAFA;
/// 连续中间纸的浅灰底色;左侧展开区域露出这张纸。
pub const PANEL_SIDE_BG: u32 = 0xF6F6F6;
/// 控件描边使用冷灰族 gray-300。
pub const BORDER_STRONG: u32 = 0xD0D5DD;
/// 主内容内部的 1px 分隔线用浅中性灰,减轻视觉粗重感,不使用浮层阴影。
pub const PANEL_DIVIDER: u32 = 0xEEEEEE;
/// 左面板滚动分界在浅灰纸上加深一档，保持 1px 细线。
pub const SIDEBAR_SCROLL_DIVIDER: u32 = 0xE2E2E2;
/// 左面板与消息区共用浅色滚动条，悬停与拖动时加深。
pub const SCROLLBAR_THUMB: u32 = 0xE0E0E0;
pub const SCROLLBAR_THUMB_HOVER: u32 = 0xC4C4C4;
/// 左面板拖拽柄中段的把手条:悬停浅、拖动深。与滚动条同族中性灰,但取自己的值——
/// 两者都是贴右缘的竖条,同值会让它们在屏上与测试里(按色找滑块)都分不清。
pub const RESIZE_GRIP: u32 = 0xDADADA;
pub const RESIZE_GRIP_ACTIVE: u32 = 0xADADAD;
/// 卡片发丝描边(#101828 @ 7%,0xRRGGBBAA,用 gpui::rgba),输入卡聚焦时也不加深。
/// 实线灰边是"工具感"来源,浮起感交给阴影,边只留一根极淡的定形线。
pub const CARD_BORDER: u32 = 0x10182812;
/// 卡片阴影(#101828 低透明度,0xRRGGBBAA,用 gpui::rgba):
/// 近层贴触(小偏移小模糊)+ 远层环境(大偏移大模糊),两层才有"浮"的体积感。
pub const CARD_SHADOW_NEAR: u32 = 0x1018280D;
pub const CARD_SHADOW_FAR: u32 = 0x1018280F;
/// 大面积浮起表面的贴触与环境阴影,与输入卡共用墨色族。
pub const SURFACE_SHADOW_NEAR: u32 = 0x10182818;
pub const SURFACE_SHADOW_FAR: u32 = 0x10182810;
/// 输入卡保留同族阴影,透明度减半;不连带改变纸面与提示框。
pub const INPUT_SHADOW_NEAR: u32 = 0x1018280C;
pub const INPUT_SHADOW_FAR: u32 = 0x10182808;
/// 发送按钮底色与悬停底色(gray-900 / gray-800)。
pub const SEND_BG: u32 = 0x111827;
pub const SEND_BG_HOVER: u32 = 0x1F2937;
/// 发送钮上的箭头:墨底上的反白前景。
pub const SEND_FG: u32 = 0xFFFFFF;
/// 图层1 三条栏的图标静置灰。**只由 `chrome::IconSurface::Bar` 引用**:栏上任何着色点——左柱与
/// 底栏经 `chrome::icon_shell` 一族、顶栏窗控钮经 `IconSurface::Bar.idle()`——都从 chrome 取,
/// 不直接引这个令牌(2026-09-20 收口,此前顶条自己引)。
/// 中性灰,不属下面那族蓝灰;图层2 卡上那一档走 `TEXT_MUTED`,分工见 `chrome::IconSurface`。
pub const ICON: u32 = 0x666666;
/// 悬停 / active 的加深终点。chrome 图标、卡上图标、面板选中行共用一个终点。
pub const ICON_STRONG: u32 = 0x344054;
/// OpenDesign 字标的墨色:OKLCH(0.34, 0.025, 250°) 转为 sRGB。
pub const WORDMARK_INK: u32 = 0x2E3945;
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
/// 次级前景那一档蓝灰(gray-500,与 ICON_STRONG 同族)。共用**同一个令牌**:
/// 会话面板未选中行的图标与文字、输入卡卡底那一行(附件图标 +
/// 模型选择器)与项目托盘的静置色。
///
/// 卡上与栏上的静置图标继续分档;纯白背景上的附件图标取较浅一档,避免常亮感。
/// 要「卡上 = 面板未选中行」这条关系由编译期保证,
/// 所以是共用令牌而不是两个等值常量——同下面 TEXT_PLACEHOLDER「语义一致就该同色」
/// 那条纪律。哪个表面取哪一档收在 `chrome::IconSurface` 一处,详见 `chrome::card_icon`。
pub const TEXT_MUTED: u32 = 0x667085;
/// 白色输入卡的占位提示(gray-400 与 gray-300 之间)。
/// 面板空态是需要读出的状态,在灰底上另用 PANEL_EMPTY_TEXT,不沿用这档弱提示。
/// `main.rs` 的 `muted_foreground` 覆盖也引用本常量。
pub const TEXT_PLACEHOLDER: u32 = 0xB4BCC8;
/// 输入卡与主内容同为纯白,通过发丝边框和统一的纸面阴影区分。
pub const INPUT_BG: u32 = 0xFFFFFF;
/// 输入光标 gray-600:#344054 看着近黑、品牌蓝太跳,取中间档。
/// 由 `main.rs` 覆盖进 gpui-component 全局主题(与 TEXT_PLACEHOLDER 同为三槽之一,
/// 那两槽已引用本模块,这一槽不该再是裸字面量)。
pub const CARET: u32 = 0x475467;

// ── 会话面板内容与反馈 ─────────────────────────────────────────────────
/// 分组标题与未选中模式的文字:低色度深灰,不改变输入卡与栏上的前景档位。
pub const PANEL_LABEL: u32 = 0x535862;
/// 灰纸上的空态:比标题安静。2026-09-19 用户要求「没有项目 / 无任务」浅一些,
/// 连调五轮(对比度 4.63 → 4.18 → 3.49 → 2.56 → 2.12 → 1.85)。**教训是小步调不出来**:
/// 前几轮每次只抬 7 级明度,用户连回「还是太明显」「没啥变化」——屏幕上看不出,
/// 反倒让人怀疑改动没生效(实测是生效的:空态最深像素精确等于本值的绿通道)。
/// 五轮都**只沿明度抬、色相偏移不动**(R=G−7、B=R+17 六段一致),所以它始终是同一族
/// 蓝灰在变淡,不是一路换成另一种灰。
///
/// 与 PANEL_SIDE_BG 的对比度 1.85:1 **远低于 AA 的 4.5:1**,这一档由用户连看真机定:
/// 空态是「这里暂时没东西」的弱提示,读得出即可,不该与标题争视线。
/// 这条豁免**只给空态**——同文件 tests 那张表里的其余面板文字继续守 4.5:1。
///
/// **这一档已顶到天花板**:再浅一档(G≥188)就比输入卡占位符 `TEXT_PLACEHOLDER` 还浅,
/// 越过 `panel_empty_text_stays_quieter_than_its_heading` 守的那条语义序(空态比占位符
/// 安静,因为占位符在纯白卡上、空态在灰纸上)。要再浅就得先决定那条序怎么改。
pub const PANEL_EMPTY_TEXT: u32 = 0xB1B8C2;

// ── 右面板快捷入口 ─────────────────────────────────────────────────────
/// 每条快捷入口常驻白底,由右面板的浅灰底和行间留白分隔。
pub const ACTION_ROW_BG: u32 = CONTENT_BG;
/// 入口行的主文字(gray-900)。与 ICON_CURRENT 同值不同角色:那边是左柱
/// 「当前所在页」的图标档,这边是右面板上的行主文字,允许日后分开调
/// 图标与快捷键胶囊取次级的 TEXT_MUTED,
/// 「主文字必须比次级灰深」由本文件末尾的测试守。
pub const PANEL_ACTION_TEXT: u32 = 0x101828;
/// 入口行的悬停底(2026-09-23 用户要求「给图标文字快捷键做一个悬停效果」)。
/// 起初在纯白底上减 6,用户两次嫌不够明显后加深到 Δ10。
/// 2026-10-05 右面板底改为 FAFAFA,悬停底同步加深到 F0F0F0,保留 Δ10 的辨识度。
/// 与左侧悬停色现为同值不同角色,右侧仍按 RIGHT_PANEL_BG 独立校验亮度差。
/// 悬停时图标与胶囊的灰从 TEXT_MUTED 加深到 ICON_STRONG,主文字已是最深档、不再动。
pub const ACTION_ROW_BG_HOVER: u32 = 0xF0F0F0;

// 以中间纸 PANEL_SIDE_BG 的**绿通道**(0xF6F6F6 → G=246)为基准记亮度差:
// 悬停 Δ6(G=240)/ 选中 Δ11(G=235)/ 按下 Δ17(G=229),三档递进。
// 悬停与纸面同为中性灰,选中/按下仅留轻微冷调;不再沿用旧暖纸面的米色反馈。
// 色差、低色度与文字对比度由本模块末尾的测试一起守住。
/// 悬停:中性平铺底色,不额外浮起。
pub const ROW_BG_HOVER: u32 = 0xF0F0F0;
/// 选中:轻冷灰底,配合入口文字字重标示当前项,常驻不随光标走。
pub const ROW_BG_SELECTED: u32 = 0xE9EBED;
/// 按压:瞬间再深一档,点击有落点感,松手即转选中态。
pub const ROW_BG_ACTIVE: u32 = 0xE3E5E7;

// ── 模式切换器(Work / Chat)─────────────────────────────────────────
/// 槽底:中性灰,比中间纸深半档(G=238,Δ8),显形但不抢眼。
pub const SWITCH_TRACK_BG: u32 = 0xEEEEEE;
/// 滑块:纯白,只用发丝描边定形,不再叠一层阴影。
pub const SWITCH_SLIDER_BG: u32 = 0xFFFFFF;

// ── 自绘窗控钮 ─────────────────────────────────────────────────────────
/// 最小化/最大化悬停底:中性灰,只作命中反馈,不进暖调阶梯。以栏底 CHROME_BG 的
/// 绿通道记差,取 Δ20(G=216)。
///
/// 起初的 #E9E9E9 是照暖灰栏底 #F2F1ED 定的(Δ8);2026-09-13 栏底换成中性灰 #ECECEC 时
/// 它没跟着重算,只剩 Δ3,悬停在屏上等于消失——2026-09-23 用户以为窗控钮根本没有悬停。
/// 重定时先提 Δ10(与右面板入口行 ACTION_ROW_BG_HOVER 同档),用户回「明显一点」,
/// 于是直接翻倍:小步调在屏上看不出来(PANEL_EMPTY_TEXT 那五轮的教训)。
/// Δ 由 `window_control_hover_tracks_the_chrome_bg` 守,改栏底而忘了它时那条先红。
pub const WINDOW_CTRL_HOVER_BG: u32 = 0xD8D8D8;
/// 关闭钮悬停:沿用 Windows 惯例的红底白叉。
pub const WINDOW_CLOSE_HOVER_BG: u32 = 0xC42B1C;
pub const WINDOW_CLOSE_HOVER_FG: u32 = 0xFFFFFF;

/// Tooltip 配色:白底浮层,文字用 ICON_STRONG 蓝灰(比纯黑柔,比 ICON 灰实)。
pub const TOOLTIP_BG: u32 = 0xFFFFFF;
pub const TOOLTIP_TEXT: u32 = 0x344054;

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
    fn internal_panel_divider_is_lighter_than_outer_borders() {
        assert!(luminance(PANEL_DIVIDER) > luminance(BORDER_STRONG));
        assert!(luminance(PANEL_DIVIDER) < luminance(CONTENT_BG));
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
        // 三档反馈底色以 PANEL_SIDE_BG 的绿通道为基准记差,递进 6 / 11 / 17。
        // 改 PANEL_SIDE_BG 而忘了重算三档,这里会红。
        let base = g(PANEL_SIDE_BG);
        for (name, hex, delta) in [
            ("悬停 ROW_BG_HOVER", ROW_BG_HOVER, 6),
            ("选中 ROW_BG_SELECTED", ROW_BG_SELECTED, 11),
            ("按下 ROW_BG_ACTIVE", ROW_BG_ACTIVE, 17),
        ] {
            assert_eq!(
                base - g(hex),
                delta,
                "{name} 相对面板底的 Δ 应为 {delta},实为 {}",
                base - g(hex),
            );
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
        for color in [ROW_BG_HOVER, ACTION_ROW_BG_HOVER, SWITCH_TRACK_BG] {
            assert_eq!(r(color), g(color), "悬停与切换槽应保持中性灰");
            assert_eq!(g(color), b(color), "悬停与切换槽不应偏黄或偏蓝");
        }
        for (name, hex) in [
            ("选中 ROW_BG_SELECTED", ROW_BG_SELECTED),
            ("按下 ROW_BG_ACTIVE", ROW_BG_ACTIVE),
        ] {
            assert!(
                r(hex) <= g(hex) && g(hex) <= b(hex) && (2..=6).contains(&(b(hex) - r(hex))),
                "{name} 只保留轻微冷调:B-R={},不应退回高色度底色",
                b(hex) - r(hex),
            );
        }
    }

    /// 右面板底色变化时保留用户选定的悬停 Δ10,继续强于左侧的 Δ6。
    #[test]
    fn action_row_hover_tracks_right_panel_bg() {
        let right = g(RIGHT_PANEL_BG) - g(ACTION_ROW_BG_HOVER);
        let left = g(PANEL_SIDE_BG) - g(ROW_BG_HOVER);
        assert!(
            right > left,
            "右面板悬停底相对面板底的 Δ({right})应大于会话面板那档的 Δ({left})"
        );
        assert_eq!(right, 10, "右面板底色变化时,悬停底应同步保留 Δ10");
    }

    #[test]
    fn panel_text_is_readable_on_each_surface() {
        for (name, foreground, background) in [
            ("入口", TEXT_MUTED, PANEL_SIDE_BG),
            ("分组标题", PANEL_LABEL, PANEL_SIDE_BG),
            ("未选中模式", PANEL_LABEL, SWITCH_TRACK_BG),
            ("选中模式", ICON_STRONG, SWITCH_SLIDER_BG),
            ("悬停入口", ICON_STRONG, ROW_BG_HOVER),
            ("选中入口", ICON_STRONG, ROW_BG_SELECTED),
            ("按下入口", ICON_STRONG, ROW_BG_ACTIVE),
            ("右面板入口主文字", PANEL_ACTION_TEXT, RIGHT_PANEL_BG),
            ("右面板入口图标", TEXT_MUTED, RIGHT_PANEL_BG),
            (
                "右面板悬停入口主文字",
                PANEL_ACTION_TEXT,
                ACTION_ROW_BG_HOVER,
            ),
            ("右面板悬停入口图标", ICON_STRONG, ACTION_ROW_BG_HOVER),
        ] {
            let ratio = contrast(foreground, background);
            assert!(ratio >= 4.5, "{name} 文字对比度 {ratio:.2}:1 低于 4.5:1");
        }
    }

    #[test]
    fn panel_empty_text_stays_quieter_than_its_heading() {
        assert!(luminance(PANEL_EMPTY_TEXT) > luminance(PANEL_LABEL));
        assert!(luminance(PANEL_EMPTY_TEXT) < luminance(TEXT_PLACEHOLDER));
    }

    /// 空态**不在** `panel_text_is_readable_on_each_surface` 那张表里:2026-09-19
    /// 用户要求「没有项目 / 无任务」浅一些,连调五轮后它成了唯一被允许低于 AA 的面板
    /// 文字(取值、五轮数字与色相理由见 PANEL_EMPTY_TEXT 注释)。这条守两件事:
    /// ① 浅是有地板的——跌到 1.8:1 以下就成「屏上几乎看不见」,那不是「浅一些」;
    /// ② 它确实低于 4.5:1——有人把它调回 AA 那一档时,这条会红,提醒他连注释一起改。
    #[test]
    fn panel_empty_text_is_lightly_lit_but_has_a_floor() {
        let ratio = contrast(PANEL_EMPTY_TEXT, PANEL_SIDE_BG);
        assert!(
            ratio >= 1.8,
            "空态对比度 {ratio:.2}:1 跌破 1.8:1,已经读不出来了——「浅一些」不该走到这一步",
        );
        assert!(
            ratio < 4.5,
            "空态对比度 {ratio:.2}:1 又回到 AA 了。若这是有意收回 2026-09-19 那次变浅,\
             把这条测试与 PANEL_EMPTY_TEXT 的注释一起改,别只动颜色",
        );
    }

    #[test]
    fn quick_entry_label_outranks_its_secondary_greys() {
        // 快捷入口行的分工:主文字最深,图标与快捷键胶囊共用次级的 TEXT_MUTED。
        // 主文字褪到次级那档的话,行里就没有视觉重心了。
        assert!(
            g(PANEL_ACTION_TEXT) < g(TEXT_MUTED),
            "入口主文字(PANEL_ACTION_TEXT G={})必须比次级灰(TEXT_MUTED G={})深",
            g(PANEL_ACTION_TEXT),
            g(TEXT_MUTED),
        );
        // 与 ICON_CURRENT 同值不同角色,因此同属蓝灰族;有人把它改成纯黑或
        // 中性灰,与面板文字那族的色温分工就断了。
        assert!(
            b(PANEL_ACTION_TEXT) - r(PANEL_ACTION_TEXT) >= 6,
            "PANEL_ACTION_TEXT 褪出蓝灰族了:B-R={}",
            b(PANEL_ACTION_TEXT) - r(PANEL_ACTION_TEXT),
        );
    }

    #[test]
    fn the_card_idle_grey_is_lighter_than_the_bar_idle_grey() {
        // 「卡上静置图标比栏上浅一档」是 chrome::IconSurface 两个变体存在的前提
        // (2026-08-30:同一个 ICON 在纯白卡上与底的亮度差 153、在当时的暖灰栏底上只有 137,
        // 现栏底 CHROME_BG 下是 134;卡上因此显重、被读成选中态)。谁传哪一档由类型守,但**哪一档更浅**得靠这条——
        // 把 TEXT_MUTED 调得比 ICON 深,两个变体就白分了,而编译器不会响。
        assert!(
            g(TEXT_MUTED) > g(ICON),
            "卡上那档(TEXT_MUTED G={})必须比栏上那档(ICON G={})浅,否则 IconSurface 的两个变体失去意义",
            g(TEXT_MUTED),
            g(ICON),
        );
    }

    #[test]
    fn both_idle_greys_darken_toward_the_same_endpoint() {
        // 悬停 / active 的加深终点只有一个,两档静置色都必须比它浅——否则「悬停加深」
        // 在某个表面上会变成「悬停变浅」。凡走 chrome::IconEmphasis 的着色点共用 ICON_STRONG
        // 这一点由 chrome::icon_shell 不把该档交给调用方来保证(骨架外的走 chrome::hover_ink),
        // 这里守的是方向。
        for (name, idle) in [("栏上 ICON", ICON), ("卡上 TEXT_MUTED", TEXT_MUTED)] {
            assert!(
                g(idle) > g(ICON_STRONG),
                "{name}(G={})必须比加深终点 ICON_STRONG(G={})浅,否则悬停会变浅",
                g(idle),
                g(ICON_STRONG),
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
        // 与 ICON_STRONG / TEXT_MUTED 同属蓝灰族:三档是同一条阶梯上的三级,
        // 换成中性灰或带别的色温就不再是「同一件事的不同强度」了。
        assert!(
            b(ICON_CURRENT) - r(ICON_CURRENT) >= 6,
            "ICON_CURRENT 褪成中性灰了:B-R={},与 ICON_STRONG 的蓝灰族对不上",
            b(ICON_CURRENT) - r(ICON_CURRENT),
        );
    }

    #[test]
    fn the_card_idle_grey_shares_the_panel_row_hue_family() {
        // 「卡上静置图标 = 面板未选中行图标」这条关系由**共用同一个令牌**保证,
        // 所以没什么可断言的;这里守的是它确实属于蓝灰族(B>R),不是中性灰——
        // 有人把它调回 #666666 那样的中性灰,与面板那族的色温分工就没了,
        // 而「共用令牌」这条性质还在,不会有别的东西响。
        assert!(
            b(TEXT_MUTED) - r(TEXT_MUTED) >= 6,
            "TEXT_MUTED 褪成中性灰了:B-R={},与 ICON_STRONG 的蓝灰族对不上",
            b(TEXT_MUTED) - r(TEXT_MUTED),
        );
        assert_eq!(
            r(ICON),
            b(ICON),
            "ICON 是刻意的中性灰(R=B),改成带色温的话它与 TEXT_MUTED 的分工要重新想",
        );
    }

    #[test]
    fn switch_track_sits_one_step_below_the_panel() {
        // 模式切换器槽底:比面板底深半档(Δ8),显形但不抢眼。
        assert_eq!(
            g(PANEL_SIDE_BG) - g(SWITCH_TRACK_BG),
            8,
            "槽底相对面板底的 Δ 应为 8,实为 {}",
            g(PANEL_SIDE_BG) - g(SWITCH_TRACK_BG),
        );
    }

    #[test]
    fn slider_and_card_sit_at_the_top_of_the_ladder() {
        // 主内容、输入卡与滑块都取纯白,层次由阴影和边框体现。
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
