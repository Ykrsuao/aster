//! 图层1 chrome 的公共规格与构件:栏宽、13px 图标包装、悬停提示、卡片阴影。
//!
//! 收在一处是因为这几样横跨三条栏与输入卡,原先各处都是副本:
//! - `rail_icon` / `bar_icon` / `hover_icon` 三份逐字相同的实现分居三个文件,
//!   只有 tooltip 方位与 id 来源不同;改一次 hover 手感要动三处。
//! - `refined_tooltip` 借住在 `sidebar.rs`(该文件按约定「只装图层1 的纯函数」),
//!   却被 `status_bar.rs` 与 `ai_input.rs` 反向引用。
//! - 两层软阴影在 tooltip 与输入卡各抄了一遍,逐字段相同。
//! - 栏宽 31 在五个文件里有十份字面量副本。

use gpui::*;
use gpui_component::{tooltip::ManagedTooltipExt as _, Icon, Placement};

use crate::assets::icons;
use crate::row_icon::{play_once, row_icon, RowIcon, RowMotion};
use crate::theme;

/// 栏体尺寸:三条边一律 31px。
///
/// 奇数是刻意的——31 栏里居中的 13 图标盒偏移 (31-13)/2=9 才落整像素,
/// 偶数栏会让整枚图标坐在半像素上发虚(见 CLAUDE.md 视觉准则)。
/// 图层1 三条栏、图层2 三块垫片、边缘手势的触发区宽度全部同源于此,
/// 不是「某几处高度恰好都是 31」。
pub const BAR_SIZE: f32 = 31.;

/// 窗控钮与面板全屏钮共用列宽,让上下两枚图标的中心落在同一条竖线上。
pub const WINDOW_CONTROL_WIDTH: f32 = 34.;

/// 左侧会话面板启动即按最小宽度展开,与拖拽下限同源;右侧尺寸策略独立。
pub const DEFAULT_PANEL_WIDTH: f32 = crate::resize_drag::MIN_W;

#[derive(Clone, Copy)]
pub enum SurfaceLevel {
    MiddlePaper,
    InputCard,
}

impl SurfaceLevel {
    fn shadows(self) -> Vec<BoxShadow> {
        let (near_color, far_color) = match self {
            Self::MiddlePaper => (theme::SURFACE_SHADOW_NEAR, theme::SURFACE_SHADOW_FAR),
            Self::InputCard => (theme::INPUT_SHADOW_NEAR, theme::INPUT_SHADOW_FAR),
        };
        vec![
            BoxShadow {
                color: rgba(near_color).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(3.),
                spread_radius: px(0.),
                inset: false,
            },
            BoxShadow {
                color: rgba(far_color).into(),
                offset: point(px(0.), px(2.)),
                blur_radius: px(8.),
                spread_radius: px(0.),
                inset: false,
            },
        ]
    }
}

pub fn elevated_surface<E: Styled>(element: E, level: SurfaceLevel) -> E {
    element.shadow(level.shadows())
}

/// 主内容里 deferred 浮层的绘制档。输入卡与右面板同档,同档按注册顺序画,右面板因此
/// 盖在输入卡上;左面板骑线的调宽柄再高一档(见 `drag_session::STRADDLE_PRIORITY`)。
/// gpui-component 的弹层(100)与提示(200)远在其上。
pub const CONTENT_FLOAT_PRIORITY: usize = 1;

/// 图标的源规格与资源准备同处,这里保留布局侧的公共名字。
pub use crate::icon_asset::ICON_SIZE;

/// 图标在栏里居中的内缩:`(BAR_SIZE - ICON_SIZE) / 2`。
///
/// 两个尺寸都是奇数,差是偶数,所以这个值落在整像素上(9)。**从两个源头算出来,
/// 不写字面量**——`BAR_SIZE` 的道理在本文件论证过一遍,而这个派生值曾经在
/// `app.rs` / `status_bar.rs` / `title_bar.rs` 各抄一份 `px(9.)`,改栏宽或图标盒
/// 时三处副本都不会跟着动。整像素这条由本模块测试守。
pub const ICON_INSET: f32 = (BAR_SIZE - ICON_SIZE) / 2.;

/// 选中底块四周各留 4px,21px 的奇数尺寸让 13px 图标继续落在整像素上。
pub const NAV_ITEM_INSET: f32 = 4.;
const NAV_ITEM_SIZE: f32 = ICON_SIZE + NAV_ITEM_INSET * 2.;

/// 底栏相邻图标各自的衬距。
pub const ICON_GAP_HALF: f32 = 8.;
/// 底栏分隔线(与无线处等宽的透明线槽)的宽度。
pub const DIVIDER_W: f32 = 1.;
/// 左柱相邻图标的间距,目视对齐底栏那一组:两侧衬距夹一条线槽。
///
/// 同一个 17px 曾经有两种编码——左柱写 `gap(px(17.))`,底栏写 `gap8 + 槽1 + gap8`,
/// 只靠一句注释相连。现在左柱用这个派生值,改衬距时两边一起动。
pub const ICON_GAP: f32 = ICON_GAP_HALF * 2. + DIVIDER_W;

/// 与 13px 图标并排的界面文字字号(入口行、分组、托盘、快捷入口、标签栏标题),悬停提示
/// 也跟这一档。取 12 而不是 13:13px 盒里 Lucide 的图形只有约 11–12px,13px 中文撑满整格,
/// 并排时文字压过图标;也不把图标放大到 15 去配 13px 字。输入卡正文(14)、模式切换器(13)
/// 与快捷键胶囊(10)各是自己的一档,不跟这里。
pub const TEXT_SIZE: f32 = 12.;
/// 与图标同行居中的文字行高。取奇数:这些行都是奇数高(入口行 27、托盘 31、快捷入口
/// 与标签栏 39),行盒居中才落整像素;偶数行盒坐在半像素上,文字发虚、与图标错半格。
pub const TEXT_LINE_H: f32 = 17.;

/// 悬停提示保留宽幅软阴影;输入卡改用 [`SurfaceLevel::InputCard`] 的贴边纸面阴影。
fn card_shadow() -> Vec<BoxShadow> {
    vec![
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
    ]
}

/// tooltip 悬停延迟。上游 500ms 在图标密集的 chrome 上偏迟钝(2026-08-16 用户反馈);
/// 200ms 仍能滤掉划过图标的光标,与常见系统悬停延迟一致。
/// 曾是 vendor 补丁直接改常量,上游有了 `TooltipDefaults` 后改为启动时配置。
pub const TOOLTIP_SHOW_DELAY: std::time::Duration = std::time::Duration::from_millis(200);

/// 装载全应用的 tooltip 时序;必须在 `gpui_component::init` 之后、开窗之前调用。
pub fn install_tooltip_defaults(cx: &mut App) {
    gpui_component::tooltip::TooltipDefaults::new()
        .with_show_delay(TOOLTIP_SHOW_DELAY)
        .install(cx);
}

/// 精致 tooltip:白底浮层、12px 蓝灰字、圆角 6px、发丝边框、两层软阴影
/// 比默认 tooltip 更轻、更贴合 Rivus 的视觉体系。
pub fn refined_tooltip(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| {
        gpui_component::tooltip::Tooltip::new(text)
            .bg(rgb(theme::TOOLTIP_BG))
            .text_color(rgb(theme::TOOLTIP_TEXT))
            .text_size(px(TEXT_SIZE))
            .m(px(4.))
            .py_1()
            .px_2()
            .rounded(px(6.))
            .border_1()
            .border_color(rgba(theme::CARD_BORDER))
            .shadow(card_shadow())
            .build(window, cx)
    }
}

/// 图标的强调档:决定静置与悬停两个前景色。
///
/// **是枚举而不是给 [`icon_shell`] 再叠一个 bool**:两个 bool(active / current)
/// 类型相同、调换编译照过,而它们取的是两档不同的深色;同 [`IconSurface`] 那个坑的形状。
/// 三个变体的取色也只在这里编码一次。
#[derive(Clone, Copy)]
enum IconEmphasis {
    /// 普通可点图标:静置取表面那一档,悬停加深。
    Idle,
    /// 开关处于打开态([`chrome_toggle`])。
    Active,
    /// 左柱导航的当前所在页([`chrome_nav`])。
    Current,
}

impl IconEmphasis {
    /// 静置(未悬停)时的前景色。
    fn base(self, surface: IconSurface) -> u32 {
        match self {
            Self::Idle => surface.idle(),
            Self::Active => theme::ICON_STRONG,
            Self::Current => theme::ICON_CURRENT,
        }
    }

    /// 悬停时的前景色。**只加深、不回浅**——`ICON_CURRENT` 比加深终点还深,
    /// 一律 hover 到 `ICON_STRONG` 的话,悬停当前页那枚会变浅,读成「离开了这一页」。
    /// 「不回浅」这条由 `theme.rs` 的令牌关系与本模块的测试一起守。
    fn hovered(self) -> u32 {
        match self {
            Self::Idle | Self::Active => theme::ICON_STRONG,
            Self::Current => theme::ICON_CURRENT,
        }
    }
}

/// 图标所在的表面,决定静置色那一档——**只决定静置色**;悬停与 active 的加深终点
/// 凡走 [`IconEmphasis`] 的着色点共用一个,不随表面变(见 [`icon_shell`])。
///
/// **是枚举而不是直接传 `u32`**:静置色只有两个合法值,裸 u32 让调用方能传进
/// `theme::BORDER_STRONG` 之类,编译照过、测试照绿,只有肉眼能发现——同
/// `docs/architecture/layers.md` 里 `EdgeSpacer::new(axis, key)` 那个坑的形状(两个同类型
/// 参数调换编译照过)。
///
/// 也是**「卡上用哪一档」这个决定的唯一编码处**:输入卡底那一行有三个着色点
/// (附件图标走 [`card_icon`]、模型选择器与卡底托盘自己设色),各写一份
/// `theme::TEXT_MUTED` 的话,改这一档要记得改三处而没有任何东西会提醒。
#[derive(Clone, Copy)]
pub enum IconSurface {
    /// 图层1 三条栏(`theme::CHROME_BG` 中性灰底)。
    Bar,
    /// 图层2 输入卡(纯白 `CONTENT_BG`)与卡底托盘(`PANEL_SIDE_BG`)。静置色浅一档,理由见 [`card_icon`]。
    Card,
}

impl IconSurface {
    /// 该表面上的静置前景色。
    pub fn idle(self) -> u32 {
        match self {
            Self::Bar => theme::ICON,
            Self::Card => theme::TEXT_MUTED,
        }
    }
}

/// 图层1 chrome 上的可点图标:静置灰、悬停加深 + 手型 + 同族浮层提示。
/// 底栏搜索使用此入口。**图层2 输入卡上那一枚走 [`card_icon`]**
/// (静置色浅一档,理由见那里)。
///
/// 用图标路径当元素 id:路径本身在同一层里天然唯一,省掉一个只为起名而存在的参数。
/// **前提是路径稳定**——会随状态翻转的图标要走 [`chrome_toggle`],别用这个。
///
/// 只开放动效配置,不开放样式修改。曾经返回 `Stateful<Div>`,好让底栏的开关图标在其上再挂
/// `on_click` 与 active 基色;代价是 12 个调用点全都能 `.bg()` / `.border_1()`,
/// 把「chrome 上禁止带底色描边的浮起小控件」这条硬规矩破掉而毫无编译期阻力,
/// 而真正用到那份加宽的只有 1 个调用点。那个调用点现在有自己的入口。
pub fn chrome_icon(path: &'static str, tooltip: &'static str, placement: Placement) -> ChromeIcon {
    ChromeIcon {
        path,
        tooltip,
        placement,
        motion: None,
    }
}

/// 可选悬停动效的栏图标:播放状态留在元素内部,底栏不必为此持有新状态。
#[derive(IntoElement)]
pub struct ChromeIcon {
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    motion: Option<RowIcon>,
}

impl ChromeIcon {
    pub fn with_motion(mut self, motion: RowIcon) -> Self {
        self.motion = Some(motion);
        self
    }
}

impl RenderOnce for ChromeIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(icon) = self.motion else {
            return icon_shell(
                self.path,
                self.path,
                self.tooltip,
                self.placement,
                IconSurface::Bar,
                IconEmphasis::Idle,
            );
        };
        let state = window.use_keyed_state(self.path, cx, |_, _| RowMotion::default());
        let snapshot = *state.read(cx);
        // 托管 tooltip 已占用外壳的 on_hover;动画用独立、同尺寸的内层命中盒,
        // 避免覆盖 tooltip 回调或触发 GPUI「重复注册 on_hover」的断言。
        let animated = div()
            .id("motion-trigger")
            .w(px(icons::box_px(self.path)))
            .h(px(icons::box_px(self.path)))
            .child(row_icon(self.path, icon, snapshot))
            .on_hover(move |hovered, _, cx| {
                if !*hovered {
                    return;
                }
                state.update(cx, |state, cx| {
                    play_once(state, icon, |state| state, cx);
                });
            });
        icon_shell_with_content(
            self.path,
            animated,
            self.tooltip,
            self.placement,
            IconSurface::Bar,
            IconEmphasis::Idle,
        )
    }
}

/// 左柱导航图标:当前页保留深色前景,并显示圆角矩形底块。
///
/// 2026-10-07 用户明确使用无描边的圆角底色,是 chrome 裸图标规则的例外。
/// 所有页面保留相同尺寸,切页只改变底色,不移动图标。
///
/// 路径当 id 与 [`chrome_icon`] 同理:导航图标的路径不随状态翻转,
/// 所以不必像 [`chrome_toggle`] 那样把 id 与 path 分开传。
///
/// **与 [`chrome_toggle`] 刻意保持两个入口**,虽然形状已经一样(都是 id + 一个
/// 常亮判据 + 一个回调):那两个 bool 的语义不同——开关的 `active` 是「这个面板
/// 开着」,导航的 `current` 是「人在这一页」,取的深色也是两档。合成一个入口就得
/// 靠调用方传对 [`IconEmphasis`],而两个变体调换编译照过(同本模块 `IconSurface`
/// 那条注释里的坑)。
pub fn chrome_nav(
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    current: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let emphasis = if current {
        IconEmphasis::Current
    } else {
        IconEmphasis::Idle
    };
    icon_shell(path, path, tooltip, placement, IconSurface::Bar, emphasis)
        .w(px(NAV_ITEM_SIZE))
        .h(px(NAV_ITEM_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(if current {
            rgb(theme::NAV_CURRENT_BG).into()
        } else {
            transparent_black()
        })
        .on_click(move |_, window, cx| on_click(window, cx))
}

/// 输入卡上的可点图标:除静置色外与 [`chrome_icon`] 逐项相同。
///
/// **静置色取会话面板未选中行那一档([`IconSurface::Card`] → `theme::TEXT_MUTED`),
/// 比栏上那档浅。** 同一个 `theme::ICON` #666666 与底的 G 通道差在栏底 `CHROME_BG`(#ECECEC)
/// 上是 134、在纯白卡上是 153,卡上的静置图标因此读起来像常亮/选中态
/// (2026-08-30 用户反馈「看起来就好像我选中他了」;反馈时栏底还是暖灰 #F2F1ED、当时记的差是 137,
/// 后来换成中性灰,按令牌复算结论不变)。
///
/// **刻意复用面板那个令牌而不是另起一个等值常量**:「卡上静置图标 = 面板未选中行图标」
/// 这条关系要由编译期保证,两个常量会各自漂移(同 `theme.rs` 里 TEXT_PLACEHOLDER
/// 「语义一致就该同色」那条纪律)。悬停仍加深到 `ICON_STRONG`——卡上没有底色反馈,
/// 图标加深是这一行唯一的可点提示。
pub fn card_icon(
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
) -> impl IntoElement {
    icon_shell(
        path,
        path,
        tooltip,
        placement,
        IconSurface::Card,
        IconEmphasis::Idle,
    )
}

/// 可切换的 chrome 图标:比 [`chrome_icon`] 多一个 active 常亮态与一个点击回调。
///
/// **`id` 与 `path` 分开传。** 开关图标的渲染路径随状态翻转
/// (`panel-left` ↔ `panel-left-filled`),拿路径当元素 id 会让 gpui 按 id 存的
/// 交互态——悬停跟踪、[`refined_tooltip`] 那个托管浮层——在每次开合时被整个丢弃
/// 重来。id 取一个与状态无关的稳定串。
///
/// active 与静置的三档前景色由 [`icon_shell`] 一处给出。原先这个开关住在
/// `status_bar.rs`,靠「后设的 `text_color` 覆盖先设的」这条 GPUI 层叠假设成立,
/// 还把 `theme::ICON` 又抄了一遍——改 chrome 的静置灰,开关会静默留在旧色。
pub fn chrome_toggle(
    id: &'static str,
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let emphasis = if active {
        IconEmphasis::Active
    } else {
        IconEmphasis::Idle
    };
    icon_shell(id, path, tooltip, placement, IconSurface::Bar, emphasis)
        .on_click(move |_, window, cx| on_click(window, cx))
}

/// 面板工具按钮:图标仍为 13px,透明点击范围与顶栏窗控钮共用 34px 列宽。
pub fn panel_toggle(
    id: &'static str,
    path: &'static str,
    tooltip: &'static str,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let emphasis = if active {
        IconEmphasis::Active
    } else {
        IconEmphasis::Idle
    };
    icon_shell(
        id,
        path,
        tooltip,
        Placement::Bottom,
        IconSurface::Bar,
        emphasis,
    )
    .w(px(WINDOW_CONTROL_WIDTH))
    .h(px(BAR_SIZE))
    .flex_none()
    .flex()
    .items_center()
    .justify_center()
    .on_click(move |_, window, cx| on_click(window, cx))
}

/// 图标悬停的**加深终点**,给**不走 [`icon_shell`] 的着色点**用。
///
/// 与 [`icon_shell`] 里 Idle 档的 hovered 是同一个值。骨架外自己设悬停色的着色点有两组:
/// 图层2 卡底那一行(模型选择器与卡底托盘;附件图标走 [`card_icon`]),以及图层1 顶栏的
/// 窗控钮(命中交给系统窗口控制区、悬停还带底色,塞不进骨架)。各写一份 `theme::ICON_STRONG`
/// 就是同一个决定多处编码:改悬停终点时会漏掉几处,而 `hovering_never_lightens_an_icon`
/// 只走枚举、看不见那些拷贝。悬停**终点不随表面变**,所以这里只出一个值、不给选择;
/// 静置色仍由调用方按表面从 [`IconSurface::idle`] 取。
///
/// **静置与悬停分两个具名入口拿,不打包成元组**:曾有 `bar_icon_ink() -> (u32, u32)` 给窗控钮
/// 一次取两色,同型元组两个元素调换编译照过、测试照绿(窗控钮没有任何测试盯颜色),而它
/// 自称被 `hovering_never_lightens_an_icon` 覆盖——那条测试根本不调用它(2026-09-21 撤,
/// 同 [`IconSurface`] 那条注释里的坑)。终点比两档静置色都深由
/// `the_hover_ink_deepens_past_both_idle_greys` 守,`IconSurface::Bar` 那一轮就是窗控钮。
pub(crate) fn hover_ink() -> u32 {
    IconEmphasis::Idle.hovered()
}

/// 图标入口共用的骨架。只在模块内部开放点击接线与命中尺寸调整,
/// 对外保持不透明元素。
///
/// 静置色由调用方按表面选([`IconSurface`]);**悬停与 active 那两档不给**——
/// 那两档是「同一个加深终点」,所有入口一致才谈得上统一手感,交出去就会有人各调一份。
///
/// 颜色设在包装层而非 Icon 上——Icon 不设色时继承 window 文字色,hover 才能生效。
/// 尺寸从登记表取([`icons::box_px`]):装载时按同一个数吸附,两边不能各写一份。
fn icon_shell(
    id: &'static str,
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    surface: IconSurface,
    emphasis: IconEmphasis,
) -> Stateful<Div> {
    icon_shell_with_content(
        id,
        Icon::empty().path(path).size(px(icons::box_px(path))),
        tooltip,
        placement,
        surface,
        emphasis,
    )
}

/// 动画只替换图形,命中盒与提示的身份始终稳定,移动图形不会反复触发悬停。
fn icon_shell_with_content(
    id: &'static str,
    content: impl IntoElement,
    tooltip: &'static str,
    placement: Placement,
    surface: IconSurface,
    emphasis: IconEmphasis,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .cursor_pointer()
        .text_color(rgb(emphasis.base(surface)))
        .hover(|s| s.text_color(rgb(emphasis.hovered())))
        .managed_tooltip_at(placement, refined_tooltip(tooltip))
        .child(content)
}

#[cfg(test)]
mod tests {
    // 只导常量:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui 的巨型
    // 泛型元素类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制(同 `sidebar_panel/entry.rs`)。
    use super::{
        elevated_surface, hover_ink, IconEmphasis, IconSurface, SurfaceLevel, BAR_SIZE, DIVIDER_W,
        ICON_GAP, ICON_GAP_HALF, ICON_INSET, ICON_SIZE, TEXT_LINE_H,
    };
    use crate::icon_asset::ICON_STROKE_PX;

    /// 悬停延迟曾由 vendor 补丁守着;改成配置后由这里守:装载后全局读到的是 200ms,
    /// 而不是上游默认的 500ms。
    #[gpui::test]
    fn tooltip_defaults_use_the_short_show_delay(cx: &mut gpui::TestAppContext) {
        use gpui_component::tooltip::TooltipDefaults;
        cx.update(|cx| {
            assert_ne!(
                TooltipDefaults::global(cx).show_delay(),
                super::TOOLTIP_SHOW_DELAY
            );
            super::install_tooltip_defaults(cx);
            let defaults = TooltipDefaults::global(cx);
            assert_eq!(defaults.show_delay(), std::time::Duration::from_millis(200));
            assert_eq!(
                defaults.grace_period(),
                TooltipDefaults::new().grace_period()
            );
        });
    }

    #[test]
    fn paper_shadow_stays_close_to_the_edge() {
        for shadow in SurfaceLevel::MiddlePaper.shadows() {
            assert!(shadow.blur_radius <= gpui::px(8.));
            assert!(shadow.offset.y <= gpui::px(2.));
            assert_eq!(shadow.spread_radius, gpui::px(0.));
            assert!(!shadow.inset);
        }
    }

    #[test]
    fn input_card_shadow_is_lighter_with_the_same_geometry() {
        let card = SurfaceLevel::InputCard.shadows();
        let paper = SurfaceLevel::MiddlePaper.shadows();
        assert_eq!(card.len(), paper.len());
        for (card, paper) in card.iter().zip(&paper) {
            assert_eq!(card.offset, paper.offset);
            assert_eq!(card.blur_radius, paper.blur_radius);
            assert_eq!(card.spread_radius, paper.spread_radius);
            assert_eq!(card.inset, paper.inset);
            assert_eq!(card.color.h, paper.color.h);
            assert_eq!(card.color.s, paper.color.s);
            assert_eq!(card.color.l, paper.color.l);
            assert!(card.color.a > 0. && card.color.a < paper.color.a);
        }
    }

    #[test]
    fn elevation_does_not_add_gaps_or_rounded_corners() {
        for level in [SurfaceLevel::MiddlePaper, SurfaceLevel::InputCard] {
            let style = elevated_surface(gpui::StyleRefinement::default(), level);
            assert!(style.corner_radii.top_left.is_none());
            assert!(style.corner_radii.top_right.is_none());
            assert!(style.corner_radii.bottom_left.is_none());
            assert!(style.corner_radii.bottom_right.is_none());
            assert!(style.padding.top.is_none());
            assert!(style.padding.right.is_none());
            assert!(style.padding.bottom.is_none());
            assert!(style.padding.left.is_none());
            assert!(style.margin.top.is_none());
            assert!(style.margin.right.is_none());
            assert!(style.margin.bottom.is_none());
            assert!(style.margin.left.is_none());
        }
    }

    /// 悬停只许加深,不许回浅。`ICON_CURRENT` 比加深终点 `ICON_STRONG` 还深,
    /// 若 hover 档一律给 `ICON_STRONG`,悬停「当前所在页」那枚会变浅,读成
    /// 「离开了这一页」。这条守的是 [`IconEmphasis`] 两个取色档之间的方向;
    /// 令牌本身谁深谁浅由 `theme.rs` 末尾那几条守。
    #[test]
    fn hovering_never_lightens_an_icon() {
        let g = |hex: u32| ((hex >> 8) & 0xFF) as i32;
        for surface in [IconSurface::Bar, IconSurface::Card] {
            for emphasis in [
                IconEmphasis::Idle,
                IconEmphasis::Active,
                IconEmphasis::Current,
            ] {
                assert!(
                    g(emphasis.hovered()) <= g(emphasis.base(surface)),
                    "悬停变浅了:静置 G={} → 悬停 G={}",
                    g(emphasis.base(surface)),
                    g(emphasis.hovered()),
                );
            }
        }
    }

    /// **骨架外的悬停终点必须比两档静置色都深。**
    ///
    /// 卡底那一行(模型选择器、卡底托盘)与顶栏窗控钮走 [`hover_ink`] 自己设悬停色,
    /// `hovering_never_lightens_an_icon` 走枚举、看不见它们——这条盯的就是那个值本身:
    /// 它一浅,那些地方的悬停就变成「悬停变浅」。`IconSurface::Bar` 那一轮对应窗控钮
    /// (静置取 `IconSurface::Bar.idle()`),`Card` 那一轮对应卡底。
    #[test]
    fn the_hover_ink_deepens_past_both_idle_greys() {
        let g = |hex: u32| ((hex >> 8) & 0xFF) as i32;
        for surface in [IconSurface::Bar, IconSurface::Card] {
            assert!(
                g(hover_ink()) < g(surface.idle()),
                "悬停终点没有比静置更深:静置 G={} → 悬停 G={}",
                g(surface.idle()),
                g(hover_ink()),
            );
        }
    }

    /// 栏里居中的图标盒必须落在整像素上,否则整枚图标坐在半像素、边缘发虚
    /// (CLAUDE.md 视觉准则:31 是奇数,里面居中的盒子边长也取奇数)。
    /// 改 `BAR_SIZE` 或 `ICON_SIZE` 时这条会先红。
    #[test]
    fn a_centred_icon_lands_on_whole_pixels() {
        assert_eq!(
            ICON_INSET.fract(),
            0.,
            "栏宽 {BAR_SIZE} 与图标盒 {ICON_SIZE} 的差是奇数,居中内缩 {ICON_INSET} 落在半像素上,整枚图标会发虚"
        );
        const { assert!(ICON_INSET > 0., "图标盒比栏还宽,装不进去") };
    }

    /// 与图标同行的文字行高必须是奇数:装它的行(入口行 27、托盘 31、快捷入口与标签栏 39)
    /// 全是奇数高,偶数行盒居中会落在半像素上。托盘直接是栏高,所以第二条用 `BAR_SIZE`
    /// 把这层关系写实。改行高时这条会先红。
    #[test]
    fn a_text_line_centred_beside_icons_lands_on_whole_pixels() {
        assert_eq!(
            TEXT_LINE_H % 2.,
            1.,
            "行高 {TEXT_LINE_H} 不是奇数,在奇数高的行里居中会落半像素"
        );
        assert_eq!(((BAR_SIZE - TEXT_LINE_H) / 2.).fract(), 0.);
    }

    /// 左柱与底栏的相邻图标目视距同源。写死 17 的话,改底栏衬距时左柱不会跟着动,
    /// 两条栏的节奏就悄悄错开了。
    ///
    /// 两条断言各守一件事:第一条是**派生关系**(改了衬距或线槽这里也跟着变,永远绿);
    /// 第二条是**当前取值**——它刻意是字面量:17 是视觉准则里「11px 字钉 17px 行高」同一个
    /// 数量级的节奏,改衬距先红的是这条,提醒你两条栏的节奏与那条行高要一起看。
    #[test]
    fn the_rail_gap_is_derived_from_the_status_bar_rhythm() {
        assert_eq!(ICON_GAP, ICON_GAP_HALF * 2. + DIVIDER_W);
        assert_eq!(ICON_GAP, 17., "目视距变了:两条栏的图标节奏要一起看");
    }

    /// 线宽必须在 (0, 1] 像素:吸附把线轴放在像素中心,不超过 1px 才整条落在同一列里;
    /// 超过就又洇到隔壁列,回到两列灰。0 则什么都画不出来。编译期就拦。
    #[test]
    fn the_icon_stroke_fits_in_one_pixel_column() {
        const {
            assert!(
                ICON_STROKE_PX > 0. && ICON_STROKE_PX <= 1.,
                "ICON_STROKE_PX 落不进一列像素"
            )
        };
    }
}
