//! 设计稿配色令牌(hex,0xRRGGBB)。用 `gpui::rgb(theme::X)` 使用。
#![allow(dead_code)]

/// 窗口底 / chrome 底:四级明度阶梯最暗档(暖调族)。
/// 阶梯(2026-07-23 定,v2 整体提亮):输入卡 FFFFFF > 主区纸 FCFCFA > 会话面板
/// F8F7F4 > 栏 F2F1ED,每档落差 3-6,全族统一暖调。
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
/// 墨色主按钮按压底色(gray-950):悬停向上提亮、按压向下压暗,方向分明,读作"按进去"。
pub const SEND_BG_ACTIVE: u32 = 0x030712;
pub const ICON: u32 = 0x666666;
pub const ICON_STRONG: u32 = 0x344054;
/// 菜单栏未选中项文字(与 ICON_STRONG 同族 gray-500)。
pub const TEXT_MUTED: u32 = 0x667085;
/// 「此处暂无内容」的提示字:输入卡占位符与列表空态共用一档
/// (gray-400 #98A2B3 与 gray-300 #D0D5DD 之间)。语义一致就该同色——
/// 调深浅只改这里,`main.rs` 的 `muted_foreground` 覆盖也引用本常量。
pub const TEXT_PLACEHOLDER: u32 = 0xB4BCC8;
/// 输入卡面:纯白,浮于暖灰纸面之上(与 CONTENT_BG 构成纸/卡两层)。
pub const INPUT_BG: u32 = 0xFFFFFF;
pub const PANEL_BG: u32 = 0xF6F6F6;
pub const BADGE_BG: u32 = 0xF2F4F7;

/// Tooltip 配色:白底浮层,文字用 ICON_STRONG 蓝灰(比纯黑柔,比 ICON 灰实)。
pub const TOOLTIP_BG: u32 = 0xFFFFFF;
pub const TOOLTIP_TEXT: u32 = 0x344054;
