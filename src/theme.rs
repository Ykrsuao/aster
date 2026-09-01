//! 设计稿配色令牌(hex,0xRRGGBB)。用 `gpui::rgb(theme::X)` 使用。
//!
//! 没有 `allow(dead_code)`:令牌一旦没人引用就该删,靠编译器提醒。

/// 窗口底 / chrome 底:四级明度阶梯最暗档(暖调族)。
/// 阶梯(2026-07-23 定 v2 整体提亮,07-26 中间两档各再提一次):
/// 输入卡 FFFFFF > 主区纸 FDFDFC > 会话面板 F9F8F5 > 栏 F2F1ED。
/// 按绿通道记:255 > 253 > 248 > 241,台阶 2 / 5 / 7(越往暗档拉得越开)。
/// 全族 R≥B——纯白顶档取等号,其余三档 R>B,加新表面别引入冷调白。
/// 序、台阶、暖调三条都由本模块末尾的测试守着,改档位不同步就会红。
pub const APP_BG: u32 = 0xF2F1ED;
pub const CHROME_BG: u32 = 0xF2F1ED;
/// 主区"纸面":阶梯第三档(暖白,非纯白),让纯白输入卡浮起一层(纸/卡分层)。
/// 2026-07-26 FCFCFA → FDFDFC 提白半档(用户要求),仍留一丝与纯白卡的落差。
pub const CONTENT_BG: u32 = 0xFDFDFC;
/// 会话列表面板底:阶梯第二档,比主区纸面再暗一档(同暖调族),做出"面板压在纸上"的层次。
/// 2026-07-26 F8F7F4 → F9F8F5 提白 1/4 档(FAF9F6 试过嫌白),仍低于纸面保分界。
pub const PANEL_SIDE_BG: u32 = 0xF9F8F5;
/// 分隔线/栏边线:2026-07-15 灰阶收敛并入冷灰族 gray-300(原中性 #DDDDDD)。
/// 与 BORDER_STRONG 同值不同角色:这条是结构分隔线,后者是控件描边,允许日后分开调。
pub const BORDER: u32 = 0xD0D5DD;
pub const BORDER_STRONG: u32 = 0xD0D5DD;
/// 输入卡聚焦态描边:与默认发丝线同族的墨线,深一档(7% → 19%)。
/// 旧实线 gray-400 是配实线灰框体系定的,在发丝线体系下聚焦一跳过重
/// (2026-07-11 用户反馈"描边有点太突出")。
pub const CARD_BORDER_FOCUS: u32 = 0x10182830;
/// 输入卡默认描边:发丝线(#101828 @ 7%,0xRRGGBBAA,用 gpui::rgba)。
/// 实线灰边是"工具感"来源,浮起感交给阴影,边只留一根极淡的定形线。
pub const CARD_BORDER: u32 = 0x10182812;
/// 卡片阴影(#101828 低透明度,0xRRGGBBAA,用 gpui::rgba):
/// 近层贴触(小偏移小模糊)+ 远层环境(大偏移大模糊),两层才有"浮"的体积感。
pub const CARD_SHADOW_NEAR: u32 = 0x1018280D;
pub const CARD_SHADOW_FAR: u32 = 0x1018280F;
/// 发送按钮底色与悬停底色(gray-900 / gray-800)。
pub const SEND_BG: u32 = 0x111827;
pub const SEND_BG_HOVER: u32 = 0x1F2937;
/// 发送钮上的箭头:墨底上的反白前景。
pub const SEND_FG: u32 = 0xFFFFFF;
/// 图层1 三条栏的图标静置灰(顶条自设色,左柱与底栏经 `chrome::chrome_icon`)。
/// 中性灰,不属下面那族蓝灰;图层2 卡上那一档走 `TEXT_MUTED`,分工见 `chrome::IconSurface`。
pub const ICON: u32 = 0x666666;
/// 悬停 / active 的加深终点。chrome 图标、卡上图标、面板选中行共用一个终点。
pub const ICON_STRONG: u32 = 0x344054;
/// 左柱「当前所在页」那一档(gray-900,与 ICON_STRONG 同族再深两级)。
///
/// **比加深终点 `ICON_STRONG` 还深**,所以它压在悬停之上:悬停当前页不会把它拉浅
/// (那会被读成「离开了这一页」),这条由 `chrome::IconEmphasis` 的 hover 档与
/// 本文件末尾的测试一起守。
///
/// **刻意不与底栏开关的 active 共用 `ICON_STRONG`**,虽然两者都是「这一枚现在生效中」:
/// 开关还有第二条通道(panel-left ↔ panel-left-filled 换枚),颜色只是帮腔;左柱导航
/// 图标没有填实变体,颜色是唯一的通道,得自己走满一档(2026-08-31 用户反馈「能不能再
/// 明显一点」)。给开关也换上这一档的话,那边就成了两条通道各喊一遍。
pub const ICON_CURRENT: u32 = 0x101828;
/// 次级前景那一档蓝灰(gray-500,与 ICON_STRONG 同族)。四处共用**同一个令牌**:
/// 会话面板未选中行的图标与文字、面板分组标题、输入卡卡底那一行(附件图标 +
/// 模型选择器)与卡底托盘的静置色。
///
/// 卡上不用 `ICON` 的理由:#666666 与底的**亮度差**在栏的 #F2F1ED 上是 137、在纯白卡上
/// 是 153(不是 WCAG 对比度比值,那两个值约 2.6:1 与 5.7:1),静置态因此会被读成
/// 常亮/选中态(2026-08-30 用户反馈)。要「卡上 = 面板未选中行」这条关系由编译期保证,
/// 所以是共用令牌而不是两个等值常量——同下面 TEXT_PLACEHOLDER「语义一致就该同色」
/// 那条纪律。哪个表面取哪一档收在 `chrome::IconSurface` 一处,详见 `chrome::card_icon`。
pub const TEXT_MUTED: u32 = 0x667085;
/// 「此处暂无内容」的提示字:输入卡占位符与列表空态共用一档
/// (gray-400 #98A2B3 与 gray-300 #D0D5DD 之间)。语义一致就该同色——
/// 调深浅只改这里,`main.rs` 的 `muted_foreground` 覆盖也引用本常量。
pub const TEXT_PLACEHOLDER: u32 = 0xB4BCC8;
/// 输入卡面:纯白,浮于暖灰纸面之上(与 CONTENT_BG 构成纸/卡两层)。
pub const INPUT_BG: u32 = 0xFFFFFF;
/// 输入光标 gray-600:#344054 看着近黑、品牌蓝太跳,取中间档。
/// 由 `main.rs` 覆盖进 gpui-component 全局主题(与 TEXT_PLACEHOLDER 同为三槽之一,
/// 那两槽已引用本模块,这一槽不该再是裸字面量)。
pub const CARET: u32 = 0x475467;

// ── 会话面板行三档反馈底色 ─────────────────────────────────────────────
// 以面板底 PANEL_SIDE_BG 的**绿通道**(0xF9F8F5 → G=248)为基准记亮度差:
// 悬停 Δ6(G=242)/ 选中 Δ11(G=237)/ 按下 Δ17(G=231),三档递进。
// 2026-07-29 悬停 Δ4.3→6、选中 Δ7.9→11 各提约 1.4 倍——原值太淡,选中行与面板底
// 几乎分不开;先试过 1.8 倍(Δ8/Δ14)嫌过。加深时色度要同比加浓(悬停 R-B 6→7,
// 选中 B-R 4→7),否则会褪成灰、丢掉冷暖分工。
// 改 PANEL_SIDE_BG 时这三档要一起重算——Δ 关系与冷暖分工由本模块末尾的测试守着,
// 改了不同步就会红(原先只有这段注释,漏改无人报警)。
/// 悬停:暖调平铺底色(取面板暖色族),扁平不浮起,与面板同温。
pub const ROW_BG_HOVER: u32 = 0xF4F2ED;
/// 选中:常亮冷灰底,标示当前所在页,常驻不随光标走。
pub const ROW_BG_SELECTED: u32 = 0xEBEDF2;
/// 按压:瞬间再深一档,点击有落点感,松手即转选中态。
pub const ROW_BG_ACTIVE: u32 = 0xE4E7EC;

// ── 模式切换器(Cowork / Code)─────────────────────────────────────────
/// 槽底:比面板底深半档(G=240,Δ8),显形但不抢眼。
pub const SWITCH_TRACK_BG: u32 = 0xEFF0F3;
/// 滑块:纯白,从槽底浮起一层(同输入卡的纸/卡分层手法)。
pub const SWITCH_SLIDER_BG: u32 = 0xFFFFFF;

// ── 自绘窗控钮 ─────────────────────────────────────────────────────────
/// 最小化/最大化悬停底:中性浅灰,只作命中反馈,不进暖调阶梯。
pub const WINDOW_CTRL_HOVER_BG: u32 = 0xE9E9E9;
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

    /// 四级明度阶梯,由亮到暗。加新表面要插进这个数组里,别另起一族。
    const LADDER: [(&str, u32); 4] = [
        ("输入卡 INPUT_BG", INPUT_BG),
        ("主区纸 CONTENT_BG", CONTENT_BG),
        ("会话面板 PANEL_SIDE_BG", PANEL_SIDE_BG),
        ("栏 APP_BG", APP_BG),
    ];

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
        // 2 / 5 / 7:越往暗档拉得越开。这三个数就是模块开头注释里写的那三个,
        // 调档位时改这里 = 逼你同步改注释。
        let steps: Vec<i32> = LADDER.windows(2).map(|p| g(p[0].1) - g(p[1].1)).collect();
        assert_eq!(
            steps,
            vec![2, 5, 7],
            "阶梯台阶变了。改档位是可以的,但模块开头的阶梯注释要一起改",
        );
    }

    #[test]
    fn ladder_never_goes_cool() {
        // 「别引入冷调白」= 红通道永不低于蓝通道。纯白顶档取等号。
        for (name, hex) in LADDER {
            assert!(
                r(hex) >= b(hex),
                "{name} 偏冷了(R={} < B={}),暖调族里不该出现冷白",
                r(hex),
                b(hex),
            );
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

    #[test]
    fn panel_row_feedback_keeps_the_warm_cool_split() {
        // 三档不是同一族:悬停走面板暖色,选中/按下是常亮冷灰,靠色温区分
        // 「光标在这」与「当前所在页」。加深时色度要同比加浓,否则会褪成灰、
        // 丢掉这层分工——所以这里连色度幅值一起钉。
        assert!(
            r(ROW_BG_HOVER) - b(ROW_BG_HOVER) >= 6,
            "悬停底色褪成灰了:R-B={},暖调不足",
            r(ROW_BG_HOVER) - b(ROW_BG_HOVER),
        );
        for (name, hex) in [
            ("选中 ROW_BG_SELECTED", ROW_BG_SELECTED),
            ("按下 ROW_BG_ACTIVE", ROW_BG_ACTIVE),
        ] {
            assert!(
                b(hex) - r(hex) >= 6,
                "{name} 褪成灰了:B-R={},冷调不足,会与悬停态混淆",
                b(hex) - r(hex),
            );
        }
    }

    #[test]
    fn the_card_idle_grey_is_lighter_than_the_bar_idle_grey() {
        // 「卡上静置图标比栏上浅一档」是 chrome::IconSurface 两个变体存在的前提
        // (2026-08-30:同一个 ICON 在纯白卡上与底的亮度差 153、在栏上只有 137,
        // 卡上因此显重、被读成选中态)。谁传哪一档由类型守,但**哪一档更浅**得靠这条——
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
        // 在某个表面上会变成「悬停变浅」。三个入口共用 ICON_STRONG 这一点由
        // chrome::icon_shell 不把该档交给调用方来保证,这里守的是方向。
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
        // 滑块与输入卡共用「从底面浮起一层」的手法,都取纯白顶档。
        assert_eq!(SWITCH_SLIDER_BG, INPUT_BG, "滑块应与输入卡同取纯白顶档");
    }
}
