use gpui::*;
use gpui_component::{h_flex, v_flex, WindowExt as _};

use crate::chat_projects::ChatProjects;
use crate::chrome::{elevated_surface, SurfaceLevel, BAR_SIZE};
use crate::drag_session;
use crate::edge_gesture::{Edge, EdgeAction, EdgeGesture, EdgeLifecycle, EdgeSet, PointerRegion};
use crate::edge_spacer::EdgeSpacer;
use crate::page::{Page, Router};
use crate::project::Project;
// `as _`:只为把 `RevealHost` 的默认方法(目标态/占用态读口与开合动词)带进作用域。
use crate::reveal::RevealHost as _;
use crate::sidebar::sidebar_rail;
use crate::sidebar_panel::{ModeSwitch, SidebarPanel};
use crate::space_budget;
use crate::status_bar::status_bar;
use crate::theme;
use crate::title_bar::{logo_img, title_bar};

mod main_content;

use main_content::MainContent;

#[cfg(test)]
mod tests;

pub struct AsterApp {
    /// 三条边的透明让位块,下标 = [`Edge::index`]。
    ///
    /// 名字带 `spacer` 后缀是必要的:图层1 那三条栏的纯函数叫 `title_bar` /
    /// `sidebar_rail` / `status_bar`,而这里装的是图层2 的垫片——两层平面模型里
    /// 最容易读串的一对概念,曾经字段与函数同名。
    spacers: [Entity<EdgeSpacer>; Edge::COUNT],
    /// 会话列表面板(点击底栏 panel-left 开合,主区内推开的真实面板)。
    ///
    /// **各页共用同一个实例**,切页不重建:宽度、用户拖出的值与开合动画状态因此
    /// 跨页保持。面板里的内容随页变,由它自己 read [`Self::router`](见该字段)。
    sidebar_panel: Entity<SidebarPanel>,
    /// 主区统一持有输入卡与聊天项目，挂载内容和有效交互范围由同一选择决定。
    main_content: MainContent,
    /// 当前在哪一页(左柱四枚导航图标切换)。**纯状态 Entity,不渲染**。
    ///
    /// 左柱的常亮判据与点击回调、主区内容、空间预算、以及会话面板
    /// 自己 read 它决定面板内容。**不在根视图另存一份再下传给面板**——面板是独立
    /// `Entity`,`Render` 里拿不到外部参数,只能自己 read;两处各存一份靠 set 同步
    /// 就是漂移的形状(理由同 `page.rs` 里 [`Router`] 的头注释)。
    router: Entity<Router>,
    /// 三条边的自动展开手势(纯决策,规则与测试见 edge_gesture.rs)。
    gesture: EdgeGesture,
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
        // 三条边的透明让位块。数组位置**按构造即是** `Edge::index()`——由
        // `Edge::ALL` 生成,顺序不再是人工对齐的约定(见 edge_gesture 的
        // `all_is_ordered_by_index`)。轴与动画 key 也由 `Edge` 派生,构造点没有
        // 写错的机会;原先这里是三行手写的 `EdgeSpacer::new(axis, key)`,其中两行
        // 类型完全相同、调换编译照过,结果是顶边手势去驱动底边垫片。
        let spacers = Edge::ALL.map(|edge| cx.new(|cx| EdgeSpacer::new(edge, cx)));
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
            spacers,
            sidebar_panel,
            main_content,
            router,
            gesture: EdgeGesture::new(),
        }
    }

    /// 全窗 mouse-move:把位置与三条边的开合态交给纯决策模块,再把它给出的
    /// 展开/收回落到对应垫片上。规则本身(累计阈值、收回线迟滞、领地屏蔽、
    /// 瞬移过滤)连同测试都在 `edge_gesture.rs`。
    fn handle_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // 两组生命周期事实都由 `Edge::ALL` 派生(`EdgeSet::gather`):以前是三段手写的
        // `left/top/bottom:` 字面量,对调两行编译照过。
        let target_open =
            EdgeSet::gather(|edge| self.spacers[edge.index()].read(cx).is_target_open());
        // Closing 的 160ms 内仍占布局；其它边的排他必须读占用态。
        // 时钟从 executor 取(与 reveal 内部同源),占用到期即算释放——不押在定时器
        // task 上,那条路丢过一次就把三条边永久锁死(见 reveal::release_due)。
        let now = cx.background_executor().now();
        let occupied = EdgeSet::gather(|edge| self.spacers[edge.index()].read(cx).is_occupied(now));
        // 各组件提供实际交互范围，根视图只做接线；手势规则集中在纯决策模块。
        // 读取弹层自身持有的注册事实,避免另外保存一份开合状态后漏掉关闭或卸载。
        let region = if gpui_component::GlobalState::is_in_deferred_context(cx)
            || window.has_active_dialog(cx)
        {
            PointerRegion::Popup
        } else {
            let region = self.sidebar_panel.read(cx).pointer_region(ev.position, cx);
            if region == PointerRegion::Normal {
                self.main_content.pointer_region(ev.position, cx)
            } else {
                region
            }
        };
        let decision = self.gesture.on_move(
            ev.position,
            window.viewport_size().height,
            EdgeLifecycle::new(target_open, occupied),
            region,
        );
        for edge in Edge::ALL {
            let spacer = &self.spacers[edge.index()];
            // 穷尽 match:一条边一次只可能做一件事,互斥由 EdgeAction 的类型保证。
            // 原先是两个独立的 if(expand / collapse 各一个 EdgeSet),同一条边同时
            // 进两个集合类型上合法,真发生就是一帧里连着两次开合。
            match decision.get(edge) {
                EdgeAction::Expand => spacer.update(cx, |spacer, cx| spacer.open(cx)),
                EdgeAction::Collapse => spacer.update(cx, |spacer, cx| spacer.close(cx)),
                EdgeAction::Leave => {}
            }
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

    /// 图层1:一整张 chrome 浅灰底铺满全窗,永远渲染——所有栏图标钉死在这张底上:
    /// 左上角唯一一枚 Logo、顶条(拖拽区+窗控钮)、左柱导航、底条左组。纸(图层2)
    /// 盖在上面,三缘垫片推开纸时,露出的就是这张底的对应边缘;图标全程不动、不卸载、不交接。
    fn chrome_layer(&self, window: &Window, cx: &App) -> impl IntoElement {
        let colors = theme::colors(cx);
        div()
            .absolute()
            .inset_0()
            .bg(rgb(colors.chrome_bg))
            // 左上角:唯一一枚 Logo(31×31 格,两向居中,与左柱图标同一条中轴)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(BAR_SIZE))
                    .h(px(BAR_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(logo_img(colors)),
            )
            // 顶条:上缘 31px(拖拽区 + 窗控钮)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(BAR_SIZE))
                    .child(title_bar(window, cx)),
            )
            // 左柱:左缘 31px(导航图标,点击换页、当前页常亮)
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .bottom_0()
                    .w(px(BAR_SIZE))
                    .child(sidebar_rail(&self.router, cx)),
            )
            // 底条:下缘 31px(左组图标)
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(BAR_SIZE))
                    .child(status_bar(&self.sidebar_panel, cx)),
            )
    }

    /// 图层2:三缘垫片围着中间纸;左侧面板与主内容共用这张纸,输入卡排在主内容内部。
    fn paper_layer(
        &self,
        page: Page,
        colors: &'static theme::Palette,
        cx: &App,
    ) -> impl IntoElement {
        let main_content = deferred(self.content_surface(page, colors, cx));
        v_flex()
            .size_full()
            .child(self.spacers[Edge::Top.index()].clone())
            .child(
                h_flex()
                    .flex_1()
                    // 中段按窗口余高收缩，长会话列表的滚动不能撑大整张纸。
                    .min_h_0()
                    .child(self.spacers[Edge::Left.index()].clone())
                    .child(
                        h_flex()
                            .id("workspace")
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .child(
                                elevated_surface(
                                    h_flex().id("middle-paper"),
                                    SurfaceLevel::MiddlePaper,
                                    colors,
                                )
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .bg(rgb(colors.panel_side_bg))
                                // 纸面覆盖栏图标时也遮挡下层点击；边缘手势仍由全窗捕获阶段接收。
                                .occlude()
                                .child(self.sidebar_panel.clone())
                                .child(main_content),
                            ),
                    ),
            )
            .child(self.spacers[Edge::Bottom.index()].clone())
    }

    /// 主内容白纸:量宽度的 canvas,以及这一页纸上的内容。
    fn content_surface(&self, page: Page, colors: &theme::Palette, cx: &App) -> Stateful<Div> {
        // 主内容白纸不投影:与左面板的分界只靠色差
        // (2026-10-28 用户「分界线阴影不要了」)。
        // 上下右三边仍有中间纸的投影。
        div()
            .id("content")
            .debug_selector(|| "content".into())
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(rgb(colors.content_bg))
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
        let page = self.router.read(cx).current();
        let colors = theme::colors(cx);
        crate::window_shadow::set_border(window, colors.window_border);
        let surface = div()
            .size_full()
            .relative()
            .bg(rgb(colors.app_bg))
            .child(self.edge_mouse_events(cx))
            .child(self.chrome_layer(window, cx))
            .child(self.paper_layer(page, colors, cx));
        // 面板卸载后仍保留本轮拖拽:监听挂在窗口根表面上,接线与载荷类型归
        // `drag_session`(见该模块头注释)。
        drag_session::track_resize(&self.sidebar_panel, surface)
    }
}
