use gpui::*;
use gpui_component::{h_flex, v_flex, WindowExt as _};

use crate::chat_projects::ChatProjects;
use crate::chrome::{BAR_SIZE, CONTENT_PAPER_GAP, CONTENT_PAPER_RADIUS};
use crate::drag_session;
use crate::edge_gesture::{EdgeAction, EdgeGesture};
use crate::edge_spacer::EdgeSpacer;
use crate::page::{Page, Router};
use crate::project::Project;
// `as _`:只为把 `RevealHost` 的默认方法(目标态读口与开合动词)带进作用域。
use crate::reveal::RevealHost as _;
use crate::sidebar::sidebar_rail;
use crate::sidebar_panel::{ModeSwitch, SidebarPanel};
use crate::space_budget;
use crate::splash::Splash;
use crate::theme;
use crate::title_bar::title_bar;

mod main_content;

use main_content::MainContent;

#[cfg(test)]
mod tests;

pub struct AsterApp {
    /// 左缘透明让位块(左栏动态显隐):宽度 0→31 的动画把整张中间纸向右推开,
    /// 露出钉在图层1 左缘的导航栏。
    left_spacer: Entity<EdgeSpacer>,
    /// 会话列表面板(点击左栏顶部 panel-left 开合,中间纸内推开的真实面板)。
    ///
    /// **各页共用同一个实例**,切页不重建:宽度、用户拖出的值与开合动画状态因此
    /// 跨页保持。面板里的内容随页变,由它自己 read [`Self::router`](见该字段)。
    sidebar_panel: Entity<SidebarPanel>,
    /// 主区统一持有输入卡与聊天项目，挂载内容由同一选择决定。
    main_content: MainContent,
    /// 当前在哪一页(左柱四枚导航图标切换)。**纯状态 Entity,不渲染**。
    ///
    /// 左柱的常亮判据与点击回调、主区内容、空间预算、以及会话面板
    /// 自己 read 它决定面板内容。**不在根视图另存一份再下传给面板**——面板是独立
    /// `Entity`,`Render` 里拿不到外部参数,只能自己 read;两处各存一份靠 set 同步
    /// 就是漂移的形状(理由同 `page.rs` 里 [`Router`] 的头注释)。
    router: Entity<Router>,
    /// 左缘自动展开手势(纯决策,规则与测试见 edge_gesture.rs)。
    gesture: EdgeGesture,
    /// 启动开场 Logo 加载动画；播完或开启减少动态效果后自动卸载。
    splash: Splash,
}

impl AsterApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = cx.new(|_| Project::new());
        let chat_projects = cx.new(|_| ChatProjects::new());
        Self::with_projects(window, project, chat_projects, cx)
    }

    fn with_projects(
        window: &mut Window,
        project: Entity<Project>,
        chat_projects: Entity<ChatProjects>,
        cx: &mut Context<Self>,
    ) -> Self {
        theme::observe_system_appearance(window);
        let left_spacer = cx.new(EdgeSpacer::new);
        let router = cx.new(|_| Router::new());
        let mode_switch = cx.new(|_| ModeSwitch::new());
        // 两个入口共用工作文件夹与选择中的状态,不能各自创建 Project。
        let sidebar_panel = cx
            .new(|cx| SidebarPanel::new(router.clone(), project.clone(), mode_switch.clone(), cx));
        let main_content = MainContent::new(
            router.clone(),
            mode_switch,
            project,
            chat_projects,
            window,
            cx,
        );
        Self {
            left_spacer,
            sidebar_panel,
            main_content,
            router,
            gesture: EdgeGesture::new(),
            splash: Splash::new(cx),
        }
    }

    /// 全窗 mouse-move:把位置与左栏目标态交给纯决策模块,再把展开/收回动作落到左垫片上。
    /// 规则本身(累计阈值、收回线迟滞、弹层保持、瞬移过滤)连同测试都在 `edge_gesture.rs`。
    fn handle_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.splash.is_active(cx) {
            return;
        }
        let target_open = self.left_spacer.read(cx).is_target_open();
        // 读取弹层与对话框自身持有的注册事实,避免另存开合标记漏掉关闭或卸载。
        let popup_active =
            gpui_component::GlobalState::is_in_deferred_context(cx) || window.has_active_dialog(cx);
        match self.gesture.on_move(ev.position, target_open, popup_active) {
            EdgeAction::Expand => self.left_spacer.update(cx, |spacer, cx| spacer.open(cx)),
            EdgeAction::Collapse => self.left_spacer.update(cx, |spacer, cx| spacer.close(cx)),
            EdgeAction::Leave => {}
        }
    }

    /// 全窗手势的接收层。不依赖根 div 的 hitbox,否则会被 occlude 的元素(调宽柄等)挡住;
    /// 捕获阶段只接收窗口内的移动,不改变它们对下层点击的遮挡。
    fn edge_mouse_events(&self, cx: &Context<Self>) -> impl IntoElement {
        let on_edge_mouse_move = cx.listener(Self::handle_mouse_move);
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture && bounds.contains(&event.position) {
                        on_edge_mouse_move(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// 图层1:一整张 chrome 浅灰底铺满全窗,永远渲染——左柱(顶部标志 + 导航图标 + 底部头像)
    /// 钉死在这张底的左缘。中间纸(图层2)盖在上面,左垫片右推中间纸时露出左柱;
    /// 图标全程不动、不卸载、不交接。
    fn chrome_layer(&self, window: &Window, cx: &App) -> impl IntoElement {
        let colors = theme::colors(cx);
        div()
            .absolute()
            .inset_0()
            .bg(rgb(colors.chrome_bg))
            // 左柱:左缘 31px(顶部标志 + 导航图标 + 底部头像)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(BAR_SIZE))
                    .child(sidebar_rail(&self.router, window, cx)),
            )
    }

    /// 图层2:左缘垫片推开一整张上下顶满窗口的中间纸;
    /// 中间纸上方是融为一体的顶带(菜单 + 面板开关 + 拖拽区 + 窗控),下方并排会话面板与主内容白纸。
    fn paper_layer(
        &self,
        page: Page,
        colors: &'static theme::Palette,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement {
        let main_content = deferred(self.content_surface(page, colors, cx));
        h_flex().size_full().child(self.left_spacer.clone()).child(
            h_flex()
                .id("workspace")
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(
                    v_flex()
                        .id("middle-paper")
                        .debug_selector(|| "middle-paper".into())
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .bg(rgb(colors.panel_side_bg))
                        // 纸面覆盖左柱时遮挡下层点击;边缘手势仍由全窗捕获阶段接收。
                        .occlude()
                        .child(title_bar(&self.sidebar_panel, window, cx))
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                // 下段按顶带之外的窗口余高收缩,长会话列表不能撑大整张纸。
                                .min_h_0()
                                .w_full()
                                .items_stretch()
                                // 面板收起后保留与下/右同宽的中间纸左缘,开合末段平滑止于 8px 不跳变。
                                .child(
                                    div()
                                        .h_full()
                                        .min_w(px(CONTENT_PAPER_GAP))
                                        .flex_none()
                                        .flex()
                                        .child(self.sidebar_panel.clone()),
                                )
                                .child(main_content),
                        ),
                ),
        )
    }

    /// 主内容白纸:量宽度的 canvas,以及这一页纸上的内容。
    fn content_surface(&self, page: Page, colors: &theme::Palette, cx: &App) -> Stateful<Div> {
        // 顶带已经承担上缘留白,主内容白纸仅在下、右侧留出中间纸边缘,并用轻描边定形。
        div()
            .id("content")
            .debug_selector(|| "content".into())
            .relative()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .mb(px(CONTENT_PAPER_GAP))
            .mr(px(CONTENT_PAPER_GAP))
            .rounded(px(CONTENT_PAPER_RADIUS))
            .bg(rgb(colors.content_bg))
            .border_1()
            .border_color(rgba(colors.card_border))
            .flex()
            .child(self.content_bounds(page))
            .child(
                div()
                    .debug_selector(|| "primary-body".into())
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .children(self.main_content.element(cx)),
            )
    }

    /// 量主内容宽度,放不下本页内容时让左面板让位;判据在 `space_budget::release_sidebar`。
    fn content_bounds(&self, page: Page) -> impl IntoElement {
        let sidebar_panel = self.sidebar_panel.clone();
        canvas(
            move |bounds, _, cx| {
                // 以实际布局为准,扣过左面板和边栏,不重复推导窗口几何。
                // 关掉左面板后不自动重开,否则临界宽度附近会来回开合。
                if space_budget::release_sidebar(f32::from(bounds.size.width), page) {
                    sidebar_panel.update(cx, |panel, cx| panel.close_for_space(cx));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }
}

impl Render for AsterApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.main_content.sync_mode_visibility(window, cx);
        let page = self.router.read(cx).current();
        let colors = theme::colors(cx);
        crate::window_shadow::set_border(window, colors.window_border);
        let splash = self.splash.render(colors, window, cx);
        let surface = div()
            .size_full()
            .relative()
            .bg(rgb(colors.app_bg))
            .child(self.edge_mouse_events(cx))
            .child(self.chrome_layer(window, cx))
            .child(self.paper_layer(page, colors, window, cx))
            .children(splash);
        // 面板卸载后仍保留本轮拖拽:监听挂在窗口根表面上,接线与载荷类型归
        // `drag_session`(见该模块头注释)。
        drag_session::track_resize(&self.sidebar_panel, surface)
    }
}
