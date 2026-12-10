//! 图层1 chrome 的公共规格与构件:栏宽、13px 图标包装、悬停提示及其阴影。
//!
//! 收在一处是因为这几样横跨三条栏与输入卡,原先各处都是副本:
//! - `rail_icon` / `bar_icon` / `hover_icon` 三份逐字相同的实现分居三个文件,
//!   只有 tooltip 方位与 id 来源不同;改一次 hover 手感要动三处。
//! - `refined_tooltip` 借住在 `sidebar.rs`(该文件按约定「只装图层1 的纯函数」),
//!   却被 `status_bar.rs` 与 `ai_input.rs` 反向引用。
//! - 两层软阴影在 tooltip 与输入卡各抄了一遍,逐字段相同。
//! - 栏宽 31 在五个文件里有十份字面量副本。

use gpui::{prelude::FluentBuilder as _, *};
use gpui_component::{tooltip::ManagedTooltipExt as _, Icon, Placement};

use crate::assets::{icons, NEW_CHAT_PLUS_SPEC, NEW_CHAT_PLUS_SVG};
use crate::row_icon::{play_once, row_icon, RowIcon, RowMotion};
use crate::theme;

/// 栏体尺寸:三条边一律 31px。
///
/// 奇数是刻意的——31 栏里居中的 13 图标盒偏移 (31-13)/2=9 才落整像素,
/// 偶数栏会让整枚图标坐在半像素上发虚(见 CLAUDE.md 视觉准则)。
/// 图层1 三条栏、图层2 三块垫片、边缘手势的触发区宽度全部同源于此,
/// 不是「某几处高度恰好都是 31」。
pub const BAR_SIZE: f32 = 31.;

/// 顶栏窗控钮的列宽。
pub const WINDOW_CONTROL_WIDTH: f32 = 34.;

/// 左侧会话面板的启动宽度，独立于拖拽下限。
pub const DEFAULT_PANEL_WIDTH: f32 = 240.;

/// 会话面板的外边距；Code 页标题共用顶部留白，与模式切换文字同行居中。
pub const PANEL_GUTTER: f32 = 12.;

#[derive(Clone, Copy)]
pub enum SurfaceLevel {
    MiddlePaper,
}

impl SurfaceLevel {
    fn shadows(self, colors: &theme::Palette) -> Vec<BoxShadow> {
        let (near_color, far_color) = match self {
            Self::MiddlePaper => (colors.surface_shadow_near, colors.surface_shadow_far),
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

pub fn elevated_surface<E: Styled>(element: E, level: SurfaceLevel, colors: &theme::Palette) -> E {
    element.shadow(level.shadows(colors))
}

/// 主内容里 deferred 浮层(输入卡的卡面与托盘)的绘制档;左面板骑线的调宽柄再高一档
/// (见 `drag_session::STRADDLE_PRIORITY`)。gpui-component 的弹层(100)与提示(200)
/// 远在其上。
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

/// 图标底框四周各留 4px,21px 的奇数尺寸让 13px 图标继续落在整像素上。
pub const NAV_ITEM_INSET: f32 = 4.;
/// 左柱导航、底栏开关与工作区标题操作共用的命中边长,留白也参与悬停反馈。
pub const NAV_ITEM_SIZE: f32 = ICON_SIZE + NAV_ITEM_INSET * 2.;

/// 底栏相邻图标各自的衬距。
pub const ICON_GAP_HALF: f32 = 8.;
/// 底栏分隔线(与无线处等宽的透明线槽)的宽度。
pub const DIVIDER_W: f32 = 1.;
/// 左柱相邻图标的间距,目视对齐底栏那一组:两侧衬距夹一条线槽。
///
/// 同一个 17px 曾经有两种编码——左柱写 `gap(px(17.))`,底栏写 `gap8 + 槽1 + gap8`,
/// 只靠一句注释相连。现在左柱用这个派生值,改衬距时两边一起动。
pub const ICON_GAP: f32 = ICON_GAP_HALF * 2. + DIVIDER_W;

/// 与 13px 图标并排的界面文字字号(入口行、分组、托盘)。
/// 取 12 而不是 13:13px 盒里 Lucide 的图形只有约 11–12px,13px 中文撑满整格,
/// 并排时文字压过图标;也不把图标放大到 15 去配 13px 字。输入卡正文(14)与模式切换器(13)
/// 各是自己的一档,不跟这里。
pub const TEXT_SIZE: f32 = 12.;
/// 与图标同行居中的文字行高。取奇数:这些行都是奇数高(入口行 27、托盘目录区 39),
/// 行盒居中才落整像素;偶数行盒坐在半像素上,文字发虚、与图标错半格。
pub const TEXT_LINE_H: f32 = 17.;

/// 悬停提示保留宽幅软阴影;输入卡的轻影由卡面独立设置。
fn card_shadow(colors: &theme::Palette) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: rgba(colors.card_shadow_near).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
            inset: false,
        },
        BoxShadow {
            color: rgba(colors.card_shadow_far).into(),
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

/// 悬停提示的字号。独立成档,不跟 [`TEXT_SIZE`]:两者现在数值相同,但提示是浮层文字,
/// 改界面字号时不该顺带改它。
pub const TOOLTIP_TEXT_SIZE: f32 = 12.;

/// 悬停提示统一使用黑底、白字、6px 圆角和两层软阴影。
///
/// 不加描边(组件库默认带一圈主题边框,这里显式清掉):黑底上任何深色发丝边都与底色
/// 无差别,只白占 1px;浮层与纸面的分界由黑底本身的反差和阴影给出。
pub fn refined_tooltip(text: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyView {
    move |window, cx| {
        let colors = theme::colors(cx);
        gpui_component::tooltip::Tooltip::new(text)
            .bg(rgb(colors.tooltip_bg))
            .text_color(rgb(colors.tooltip_text))
            .text_size(px(TOOLTIP_TEXT_SIZE))
            .m(px(4.))
            .py(px(2.))
            .px_2()
            .rounded(px(6.))
            .border_0()
            .shadow(card_shadow(colors))
            .build(window, cx)
    }
}

/// 图标的强调档:决定静置与悬停两个前景色。
///
/// **是枚举而不是给 [`icon_shell`] 再叠一个 bool**:两个 bool(active / current)
/// 类型相同、调换编译照过,而它们取的是两档不同的深色;同 [`IconSurface`] 那个坑的形状。
/// 各档的取色也只在这里编码一次。
#[derive(Clone, Copy)]
enum IconEmphasis {
    /// 普通可点图标:静置取表面那一档,悬停加强前景对比度。
    Idle,
    /// 开关处于打开态([`chrome_toggle`])。
    Active,
    /// 左柱选中的页面([`chrome_nav`])。
    Current,
    /// 更多入口的小圆点在悬停与选中时使用独立的高对比色。
    More { current: bool },
}

impl IconEmphasis {
    /// 静置(未悬停)时的前景色。
    fn base(self, surface: IconSurface, colors: &theme::Palette) -> u32 {
        match self {
            Self::Idle | Self::More { current: false } => surface.idle(colors),
            Self::Active => colors.icon_strong,
            Self::Current => colors.icon_current,
            Self::More { current: true } => colors.more_icon_emphasis,
        }
    }

    /// 当前页与已打开的开关保持强调档;普通项浅色下加深、深色下提亮。
    /// 若当前页回到普通悬停档,会削弱选中信号,读成「离开了这一页」。
    fn hovered(self, surface: IconSurface, colors: &theme::Palette) -> u32 {
        match self {
            Self::Idle => surface.hovered(colors),
            Self::Active => colors.icon_strong,
            Self::Current => colors.icon_current,
            Self::More { .. } => colors.more_icon_emphasis,
        }
    }
}

/// 图标所在的表面,统一决定静置与悬停色。
///
/// **是枚举而不是直接传 `u32`**:前景色只开放登记的档位,裸 u32 让调用方能传进
/// `theme::LIGHT.panel_side_bg` 之类,编译照过、测试照绿,只有肉眼能发现——同
/// `docs/architecture/layers.md` 里 `EdgeSpacer::new(axis, key)` 那个坑的形状(两个同类型
/// 参数调换编译照过)。
///
/// 卡面与托盘共用实墨色,栏图标与窗控钮各自使用独立前景档位。
#[derive(Clone, Copy)]
pub enum IconSurface {
    /// 图层1 左柱与底栏的中性背景。
    Bar,
    /// 顶栏窗控钮,非关闭按钮悬停加强前景对比度。
    WindowControl,
    /// 图层2 输入卡与卡底托盘,静置与悬停分别使用卡面令牌。
    Card,
    /// 工作区标题旁的图标与标题同色,悬停时也保持一致。
    PanelLabel,
}

impl IconSurface {
    /// 该表面上的静置前景色。
    pub fn idle(self, colors: &theme::Palette) -> u32 {
        match self {
            Self::Bar => colors.icon,
            Self::WindowControl => colors.window_ctrl_ink,
            Self::Card => colors.card_ink,
            Self::PanelLabel => colors.panel_label,
        }
    }

    /// 该表面上的悬停前景色;工作区标题保持同色,其余表面提高对比度。
    pub fn hovered(self, colors: &theme::Palette) -> u32 {
        match self {
            Self::Bar => colors.icon_strong,
            Self::WindowControl => colors.window_ctrl_ink_hover,
            Self::Card => colors.card_ink_hover,
            Self::PanelLabel => colors.panel_label,
        }
    }
}

/// 图层1 chrome 上的可点图标:静置灰、悬停加深 + 手型 + 同族浮层提示。
/// 需要选中底框的左柱入口走 [`chrome_nav`]。**图层2 输入卡上那一枚走 [`attachment_icon`]**
/// (独立使用卡面前景色)。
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
        surface: IconSurface::Bar,
    }
}

/// 工作区标题旁的图标与标题同色,共用栏图标的提示和悬停动效。
pub fn panel_label_icon(
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
) -> ChromeIcon {
    ChromeIcon {
        surface: IconSurface::PanelLabel,
        ..chrome_icon(path, tooltip, placement)
    }
}

/// 可选悬停动效的图标:播放状态留在元素内部,宿主不必为此持有新状态。
#[derive(IntoElement)]
pub struct ChromeIcon {
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    motion: Option<RowIcon>,
    surface: IconSurface,
}

impl ChromeIcon {
    pub fn with_motion(mut self, motion: RowIcon) -> Self {
        self.motion = Some(motion);
        self
    }
}

impl RenderOnce for ChromeIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let Some(icon) = self.motion else {
            return icon_shell(
                self.path,
                self.path,
                self.tooltip,
                self.placement,
                self.surface,
                IconEmphasis::Idle,
                colors,
            );
        };
        icon_shell_with_content(
            self.path,
            motion_content(self.path, icon, icons::box_px(self.path), window, cx),
            self.tooltip,
            self.placement,
            self.surface,
            IconEmphasis::Idle,
            colors,
        )
    }
}

/// 栏图标的悬停动效内容:播放状态留在元素内部(按路径取 keyed state),宿主不必为此持有新状态。
///
/// `hit` 是触发盒边长,必须等于外壳的命中尺寸:外壳的变色、提示与点击按外壳算,触发盒
/// 比它小的话,指针落在外圈时图标加深了却不起播。图形在触发盒里居中。
fn motion_content(
    path: &'static str,
    icon: RowIcon,
    hit: f32,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let state = window.use_keyed_state(path, cx, |_, _| RowMotion::default());
    let snapshot = *state.read(cx);
    // 托管 tooltip 已占用外壳的 on_hover;动画用独立、同尺寸的内层命中盒,
    // 避免覆盖 tooltip 回调或触发 GPUI「重复注册 on_hover」的断言。
    div()
        .id("motion-trigger")
        // 测试要量它与外壳是否同大(见 `app/tests/edge_bars.rs`)。
        .debug_selector(move || format!("{path}-motion"))
        .size(px(hit))
        .flex()
        .items_center()
        .justify_center()
        .child(row_icon(path, icon, snapshot))
        .on_hover(move |hovered, _, cx| {
            if !*hovered {
                return;
            }
            play_once(&state, icon, cx);
        })
}

/// 左柱导航图标:未选中项悬停显示底框,选中项保留强调前景与常驻底框。
/// 所有页面保留相同尺寸,切页只改变底色,不移动图标。
///
/// 路径当 id 与 [`chrome_icon`] 同理:导航图标的路径不随状态翻转,
/// 所以不必像 [`chrome_toggle`] 那样把 id 与 path 分开传。
///
/// **与 [`chrome_toggle`] 刻意保持两个入口**,虽然形状已经一样(都是 id + 一个
/// 常亮判据 + 一个回调):那两个 bool 的语义不同——开关的 `active` 是「这个面板
/// 开着」,导航的 `current` 是「这个入口被选中」,取的深色也是两档。合成一个入口就得
/// 靠调用方传对 [`IconEmphasis`],而两个变体调换编译照过(同本模块 `IconSurface`
/// 那条注释里的坑)。
///
/// 悬停动效可选,走与 [`ChromeIcon::with_motion`] 相同的内容构件;没挂动效就是整枚静止图标。
pub fn chrome_nav(
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    current: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> ChromeNav {
    ChromeNav {
        path,
        tooltip,
        placement,
        current,
        on_click: Box::new(on_click),
        motion: None,
    }
}

/// 导航项的点击回调(换页或选择更多入口)。
type NavClick = Box<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct ChromeNav {
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    current: bool,
    on_click: NavClick,
    motion: Option<RowIcon>,
}

impl ChromeNav {
    pub fn with_motion(mut self, motion: RowIcon) -> Self {
        self.motion = Some(motion);
        self
    }
}

impl RenderOnce for ChromeNav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme::colors(cx);
        let emphasis = match (self.path, self.current) {
            (icons::ELLIPSIS_RAIL, current) => IconEmphasis::More { current },
            (_, true) => IconEmphasis::Current,
            (_, false) => IconEmphasis::Idle,
        };
        let content = match self.motion {
            Some(icon) => {
                motion_content(self.path, icon, NAV_ITEM_SIZE, window, cx).into_any_element()
            }
            None => Icon::empty()
                .path(self.path)
                .size(px(icons::box_px(self.path)))
                .into_any_element(),
        };
        let on_click = self.on_click;
        icon_shell_with_content(
            self.path,
            content,
            self.tooltip,
            self.placement,
            IconSurface::Bar,
            emphasis,
            colors,
        )
        .w(px(NAV_ITEM_SIZE))
        .h(px(NAV_ITEM_SIZE))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(if self.current {
            rgb(colors.nav_current_bg).into()
        } else {
            transparent_black()
        })
        .on_click(move |_, window, cx| on_click(window, cx))
    }
}

/// 输入卡附件:与新建对话共用加号,带按卡面取色的圆角悬停底框。
/// 附件与项目托盘共用实墨色与悬停加深色,防止同一行的前景各自漂移。
pub fn attachment_icon(colors: &'static theme::Palette) -> impl IntoElement {
    let side = NEW_CHAT_PLUS_SPEC.box_px;
    icon_shell_with_content(
        icons::PLUS_ATTACHMENT,
        div()
            .debug_selector(|| "attachment-icon".into())
            .size(px(side))
            // 保留 18px 布局槽与 26px 命中盒,只缩小图形,不移动目录中轴。
            .m(px((icons::box_px(icons::PLUS_ATTACHMENT) - side) / 2.))
            .flex_none()
            .child(
                Icon::empty()
                    .data(NEW_CHAT_PLUS_SVG.as_bytes())
                    .size(px(side)),
            ),
        "添加附件",
        Placement::Top,
        IconSurface::Card,
        IconEmphasis::Idle,
        colors,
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
/// 还把 `theme::LIGHT.icon` 又抄了一遍——改 chrome 的静置灰,开关会静默留在旧色。
pub fn chrome_toggle(
    id: &'static str,
    path: &'static str,
    tooltip: &'static str,
    placement: Placement,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    colors: &'static theme::Palette,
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
        placement,
        IconSurface::Bar,
        emphasis,
        colors,
    )
    .size(px(NAV_ITEM_SIZE))
    .flex_none()
    .flex()
    .items_center()
    .justify_center()
    .rounded(px(5.))
    .on_click(move |_, window, cx| on_click(window, cx))
}

/// 图标入口共用的骨架。只在模块内部开放点击接线与命中尺寸调整,
/// 对外保持不透明元素。
///
/// 静置与悬停由表面统一取色,active 与 current 由强调档取色。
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
    colors: &'static theme::Palette,
) -> Stateful<Div> {
    icon_shell_with_content(
        id,
        Icon::empty().path(path).size(px(icons::box_px(path))),
        tooltip,
        placement,
        surface,
        emphasis,
        colors,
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
    colors: &'static theme::Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .cursor_pointer()
        .text_color(rgb(emphasis.base(surface, colors)))
        .hover(move |s| {
            let s = s.text_color(rgb(emphasis.hovered(surface, colors)));
            // 按所在表面取悬停底色，当前导航始终保留选中底色。
            match surface {
                IconSurface::Bar
                    if !matches!(
                        emphasis,
                        IconEmphasis::Current | IconEmphasis::More { current: true }
                    ) =>
                {
                    s.bg(rgb(colors.bar_bg_hover))
                }
                IconSurface::Card => s.bg(rgb(colors.card_bg_hover)),
                _ => s,
            }
        })
        .when(matches!(surface, IconSurface::Card), |shell| {
            // 扩大底框与命中范围,等量抵消横向占位以保留图标原有位置。
            shell
                .p(px(NAV_ITEM_INSET))
                .mx(px(-NAV_ITEM_INSET))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
        })
        .managed_tooltip_at(placement, refined_tooltip(tooltip))
        .child(content)
}

#[cfg(test)]
mod tests {
    // 只导常量:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui 的巨型
    // 泛型元素类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制(同 `sidebar_panel/entry.rs`)。
    use super::{
        elevated_surface, IconEmphasis, IconSurface, SurfaceLevel, BAR_SIZE, DIVIDER_W, ICON_GAP,
        ICON_GAP_HALF, ICON_INSET, ICON_SIZE, TEXT_LINE_H,
    };
    use crate::icon_asset::ICON_STROKE_PX;
    use crate::theme::{DARK, LIGHT};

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
        for shadow in [&LIGHT, &DARK]
            .into_iter()
            .flat_map(|colors| SurfaceLevel::MiddlePaper.shadows(colors))
        {
            assert!(shadow.blur_radius <= gpui::px(8.));
            assert!(shadow.offset.y <= gpui::px(2.));
            assert_eq!(shadow.spread_radius, gpui::px(0.));
            assert!(!shadow.inset);
        }
    }

    #[test]
    fn elevation_does_not_add_gaps_or_rounded_corners() {
        let style = elevated_surface(
            gpui::StyleRefinement::default(),
            SurfaceLevel::MiddlePaper,
            &LIGHT,
        );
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

    /// 悬停加强前景对比度,当前页的强调档始终高于普通悬停。
    #[test]
    fn hovering_never_weakens_an_icon() {
        let g = |hex: u32| ((hex >> 8) & 0xFF) as i32;
        for (colors, direction) in [(&LIGHT, -1), (&DARK, 1)] {
            for surface in [
                IconSurface::Bar,
                IconSurface::WindowControl,
                IconSurface::Card,
                IconSurface::PanelLabel,
            ] {
                for emphasis in [
                    IconEmphasis::Idle,
                    IconEmphasis::Active,
                    IconEmphasis::Current,
                    IconEmphasis::More { current: false },
                    IconEmphasis::More { current: true },
                ] {
                    assert!(
                        direction
                            * (g(emphasis.hovered(surface, colors))
                                - g(emphasis.base(surface, colors)))
                            >= 0,
                        "悬停不能削弱当前强调档",
                    );
                }
            }
        }
    }

    /// 普通可点图标在浅色下加深、深色下提亮,避免悬停看不出变化。
    #[test]
    fn the_hover_ink_strengthens_in_both_themes() {
        let g = |hex: u32| ((hex >> 8) & 0xFF) as i32;
        for (colors, direction) in [(&LIGHT, -1), (&DARK, 1)] {
            for surface in [
                IconSurface::Bar,
                IconSurface::WindowControl,
                IconSurface::Card,
            ] {
                assert!(
                    direction * (g(surface.hovered(colors)) - g(surface.idle(colors))) > 0,
                    "悬停应当加强静置前景的对比度",
                );
            }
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

    /// 与图标同行的文字行高必须是奇数,且在装它的奇数高行里居中落整像素。逐行量:
    /// 入口行(`PANEL_ROW_H`)与托盘目录区(`TRAY_BOTTOM_H`)。改行高或任一行高时这条先红。
    #[test]
    fn a_text_line_centred_beside_icons_lands_on_whole_pixels() {
        assert_eq!(
            TEXT_LINE_H % 2.,
            1.,
            "行高 {TEXT_LINE_H} 不是奇数,在奇数高的行里居中会落半像素"
        );
        for (row, height) in [
            ("入口行", crate::sidebar_panel::PANEL_ROW_H),
            ("托盘目录区", crate::ai_input::TRAY_BOTTOM_H),
        ] {
            assert_eq!(
                ((height - TEXT_LINE_H) / 2.).fract(),
                0.,
                "{row}高 {height} 里居中 {TEXT_LINE_H} 的行盒落在半像素上"
            );
        }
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
