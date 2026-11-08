use gpui::*;

use crate::assets::icons;
use crate::row_icon::{Motion, RowIcon};

/// 左柱导航的四页。
///
/// **一个变体自带它在左柱上的全部外观**(图标、悬停文案、排列位置),渲染侧只遍历
/// [`Self::ALL`]——同 `sidebar_panel::entry::PanelEntry` 的抽法,「哪几页出现、什么顺序、
/// 各自长什么样」因此只有一处编码,不会出现「测试守的谓词不是决定屏上内容的那个」
/// (那个坑记在 `docs/architecture/panels.md` 的入口行一条)。
///
/// **每一页的内容不在这里编码**,而是各渲染点自己 `match`(图层2 白纸在 `app.rs`、
/// 面板内容在 `sidebar_panel.rs`)。不抽成 `has_content()` 之类的谓词:那样加页时
/// 谓词给出的 `false` 是个静默默认,而 `match` 会让编译器逼你回答「这一页放什么」。
/// 两处当前答案相同(只有 Agent 有内容)是巧合,不是共用的一个决定——工作台、知识库
/// 与定时任务各自的纸与面板都还没设计。
#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Page {
    /// 输入卡那一页。
    Agent,
    Workbench,
    Library,
    Schedule,
}

impl Page {
    /// 页数。加变体时这里跟着加,下面两个 match 漏改编译器会点出来。
    const COUNT: usize = 4;

    /// 全部页,**按左柱上从上到下的排列顺序**。
    ///
    /// 加变体时这个数组**不会**被编译器点出来(数组字面量不做穷尽检查),
    /// 由 [`tests::all_lists_every_page_once`] 与 `dead_code` 一起兜底——本数组是
    /// 唯一的构造点,漏登记的变体没人构造,`cargo check` 会报 never constructed。
    pub const ALL: [Self; Self::COUNT] =
        [Self::Agent, Self::Workbench, Self::Library, Self::Schedule];

    /// 启动落在哪一页。**必须是有内容的那一页**,否则开机第一眼是一张白纸。
    pub const DEFAULT: Self = Self::Agent;

    /// 左柱上那一枚图标,**兼作元素 id**(路径是编译期常量、不随选中态翻转,
    /// 所以不必像 `chrome_toggle` 那样把 id 与 path 分开传)。拆层图标取静止层。
    pub fn icon(self) -> &'static str {
        match self {
            Self::Agent => icons::SPARKLE,
            Self::Workbench => icons::LAYOUT_DASHBOARD,
            Self::Library => icons::LIBRARY,
            Self::Schedule => icons::CLOCK_DIAL,
        }
    }

    /// 左柱图标的悬停动效。定时任务是表盘 + 指针两层:表盘静止保住外圈像素实度,
    /// 悬停时指针顺时针转一圈;其余页的图标静止。
    pub fn motion(self) -> Option<RowIcon> {
        match self {
            Self::Agent | Self::Workbench | Self::Library => None,
            Self::Schedule => Some(RowIcon::Layered {
                still: icons::CLOCK_DIAL,
                moving: icons::CLOCK_HANDS,
                motion: Motion::Spin,
            }),
        }
    }

    /// 悬停提示的文案。左柱只有图标,这是页名唯一的露出处。
    pub fn label(self) -> &'static str {
        match self {
            Self::Agent => "Agent",
            Self::Workbench => "工作台",
            Self::Library => "知识库",
            Self::Schedule => "定时任务",
        }
    }
}

/// 「现在在哪一页」的唯一持有者(纯状态 Entity,不渲染——同 `project::Project`)。
///
/// **不由根视图存一份再同步给会话面板**:当前页有三个读者(左柱的常亮判据、图层2
/// 白纸的内容、会话面板的内容),而面板是独立 `Entity`、`Render` 里拿不到外部参数,
/// 只能自己 read。两处各存一份、靠 set 同步就是漂移的形状。
///
/// 没有任何 `cx.observe`,重绘靠 gpui 的按窗口失效:窗口渲染时 `read` 过的 entity
/// 会被登记,[`Self::go_to`] 的 `notify` 据此让整个窗口失效(同 `Project`)。
/// 更多入口的选中态也在这里持有，页面导航会清掉它；选择更多不改变 current。
pub struct Router {
    current: Page,
    /// 更多只选择入口，页面内容继续保留；点击任一页面后把选中框交回页面。
    more_selected: bool,
}

impl Router {
    pub fn new() -> Self {
        Self {
            current: Page::DEFAULT,
            more_selected: false,
        }
    }

    pub fn current(&self) -> Page {
        self.current
    }

    pub fn more_selected(&self) -> bool {
        self.more_selected
    }

    pub fn select_more(&mut self, cx: &mut Context<Self>) {
        if !self.more_selected {
            self.more_selected = true;
            cx.notify();
        }
    }

    /// 切到某一页并选中该入口。内容与选中项都没变时不重绘。
    pub fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.switch_to(page) {
            cx.notify();
        }
    }

    /// 落状态,返回**是否需要重绘**。抽出来是为了能测——`go_to` 要 `Context`,
    /// 连着写这条规则就一行测试也落不了地(同 `Project::apply_outcome` 的抽法)。
    fn switch_to(&mut self, page: Page) -> bool {
        if self.current == page && !self.more_selected {
            return false;
        }
        self.current = page;
        self.more_selected = false;
        true
    }
}

#[cfg(test)]
mod tests {
    // 只导纯逻辑项:本文件顶部是 `use gpui::*`,测试里 `use super::*` 会把 gpui 的
    // 巨型泛型类型一并拉进来,撑爆 `#[test]` 宏展开的递归限制(同 project.rs)。
    use super::{Page, Router};

    /// `ALL` 是数组字面量,加变体时编译器**不会**点它;漏一页的后果是它永远不出现
    /// 在左柱上、也永远到不了。同时钉住四页互不相同——重复一页会在左柱上排出两枚
    /// 同 id 的图标,悬停态与托管 tooltip 串台。
    #[test]
    fn all_lists_every_page_once() {
        assert_eq!(
            Page::ALL.len(),
            Page::COUNT,
            "ALL 与 COUNT 不一致:加变体时两处要一起改"
        );
        for (i, a) in Page::ALL.iter().enumerate() {
            for b in &Page::ALL[i + 1..] {
                assert_ne!(a, b, "{a:?} 在 ALL 里出现了两次");
            }
        }
    }

    /// 图标路径兼作元素 id(见 [`Page::icon`]),两页同图标就是两枚同 id 的元素:
    /// 悬停跟踪与托管 tooltip 会串台,而且屏上读不出这是两页。
    #[test]
    fn every_page_has_its_own_icon() {
        let paths: Vec<_> = Page::ALL.into_iter().map(|p| p.icon()).collect();
        for (i, a) in paths.iter().enumerate() {
            for b in &paths[i + 1..] {
                assert_ne!(a, b, "两页共用图标 {a},元素 id 会撞");
            }
        }
    }

    /// 左柱只有图标,tooltip 是页名唯一的露出处——两页同文案就分不出点哪个去哪。
    #[test]
    fn every_page_has_its_own_label() {
        let labels: Vec<_> = Page::ALL.into_iter().map(|p| p.label()).collect();
        for (i, a) in labels.iter().enumerate() {
            for b in &labels[i + 1..] {
                assert_ne!(a, b, "两页共用文案「{a}」");
            }
        }
    }

    /// 启动页必须是有内容的那一页(当前只有 Agent 有),否则开机第一眼是一张白纸;
    /// 它也必须在 `ALL` 里,否则左柱上一枚常亮都没有,读不出人在哪。
    #[test]
    fn the_default_page_is_the_one_with_content() {
        assert_eq!(Page::DEFAULT, Page::Agent);
        assert!(Page::ALL.contains(&Page::DEFAULT));
        assert_eq!(Router::new().current(), Page::DEFAULT);
    }

    /// 换页要落状态并要求重绘;已在该页则一动不动、**不重绘**(重绘是白费)。
    #[test]
    fn switching_pages_lands_the_state_and_only_then_asks_for_a_redraw() {
        let mut router = Router::new();

        assert!(!router.switch_to(Page::DEFAULT), "重复页不该要求重绘");
        assert_eq!(router.current(), Page::DEFAULT);

        for page in Page::ALL {
            if page == router.current() {
                continue;
            }
            assert!(router.switch_to(page), "换页应要求重绘");
            assert_eq!(router.current(), page);
            assert!(!router.switch_to(page), "同一页再来一次不该要求重绘");
        }
    }
}
