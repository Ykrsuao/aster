use gpui::*;
use gpui_component::{h_flex, v_flex};

use crate::ai_input::AiInput;
use crate::chrome::{elevated_surface, SurfaceLevel, BAR_SIZE, ICON_INSET};
use crate::edge_gesture::{Edge, EdgeAction, EdgeGesture, EdgeLifecycle, EdgeSet};
use crate::edge_spacer::EdgeSpacer;
use crate::page::{Page, Router};
use crate::right_panel::RightPanel;
use crate::sidebar::sidebar_rail;
use crate::sidebar_panel::SidebarPanel;
use crate::status_bar::status_bar;
use crate::theme;
use crate::title_bar::{logo_img, title_bar};

pub struct RivusApp {
    /// 三条边的透明让位块,下标 = [`Edge::index`]。
    ///
    /// 名字带 `spacer` 后缀是必要的:图层1 那三条栏的纯函数叫 `title_bar` /
    /// `sidebar_rail` / `status_bar`,而这里装的是图层2 的垫片——两层平面模型里
    /// 最容易读串的一对概念,曾经字段与函数同名。
    spacers: [Entity<EdgeSpacer>; Edge::COUNT],
    /// 会话列表面板(点击底栏 panel-left 开合,主区内推开的真实面板)。
    ///
    /// **三页共用同一个实例**,切页不重建:宽度、用户拖出的值与开合动画状态因此
    /// 跨页保持。面板里的内容随页变,由它自己 read [`Self::router`](见该字段)。
    sidebar_panel: Entity<SidebarPanel>,
    /// 右侧独立面板,默认收起;与左侧一样跨页保留开合状态。
    right_panel: Entity<RightPanel>,
    /// AI 输入卡。**自己管着编辑状态、聚焦契约与项目托盘**——根视图既不创建
    /// `TextareaState`、也不接 Enter/Focus 事件、也不替它算「有没有内容」。
    /// 打破「除 Entity 外一律纯函数」那条约定的理由记在 [`AiInput`] 的头注释里。
    ///
    /// **启动时构造一次,只在会话页渲染。** 于是切去别页再回来,草稿、已选工作
    /// 文件夹都还在——状态活在 `Entity` 里,不随元素卸载消失。这是当前的行为,
    /// 不是「暂时这样」:离开一页不该丢掉正在写的东西。
    ai_input: Entity<AiInput>,
    /// 当前在哪一页(左柱三枚导航图标切换)。**纯状态 Entity,不渲染**。
    ///
    /// 三个读者:左柱的常亮判据与点击回调、下面图层2 白纸的内容、以及会话面板
    /// 自己 read 它决定面板内容。**不在根视图另存一份再下传给面板**——面板是独立
    /// `Entity`,`Render` 里拿不到外部参数,只能自己 read;两处各存一份靠 set 同步
    /// 就是漂移的形状(理由同 `page.rs` 里 [`Router`] 的头注释)。
    router: Entity<Router>,
    /// 三条边的自动展开手势(纯决策,规则与测试见 edge_gesture.rs)。
    gesture: EdgeGesture,
}

impl RivusApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 三条边的透明让位块。数组位置**按构造即是** `Edge::index()`——由
        // `Edge::ALL` 生成,顺序不再是人工对齐的约定(见 edge_gesture 的
        // `all_is_ordered_by_index`)。轴与动画 key 也由 `Edge` 派生,构造点没有
        // 写错的机会;原先这里是三行手写的 `EdgeSpacer::new(axis, key)`,其中两行
        // 类型完全相同、调换编译照过,结果是顶边手势去驱动底边垫片。
        let spacers = Edge::ALL.map(|edge| cx.new(|cx| EdgeSpacer::new(edge, cx)));
        let router = cx.new(|_| Router::new());
        let sidebar_panel = cx.new(|cx| SidebarPanel::new(router.clone(), cx));
        Self {
            spacers,
            sidebar_panel,
            right_panel: cx.new(RightPanel::new),
            ai_input: cx.new(|cx| AiInput::new(window, cx)),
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
        let spacer_target_open = |edge: Edge| self.spacers[edge.index()].read(cx).is_target_open();
        let target_open = EdgeSet {
            left: spacer_target_open(Edge::Left),
            top: spacer_target_open(Edge::Top),
            bottom: spacer_target_open(Edge::Bottom),
        };
        // Closing 的 160ms 内仍占布局；其它边的排他必须读占用态。
        // 时钟从 executor 取(与 reveal 内部同源),占用到期即算释放——不押在定时器
        // task 上,那条路丢过一次就把三条边永久锁死(见 reveal::release_due)。
        let now = cx.background_executor().now();
        let spacer_occupied = |edge: Edge| self.spacers[edge.index()].read(cx).is_occupied(now);
        let occupied = EdgeSet {
            left: spacer_occupied(Edge::Left),
            top: spacer_occupied(Edge::Top),
            bottom: spacer_occupied(Edge::Bottom),
        };
        let decision = self.gesture.on_move(
            ev.position,
            window.viewport_size().height,
            EdgeLifecycle::new(target_open, occupied),
        );
        for edge in Edge::ALL {
            let spacer = &self.spacers[edge.index()];
            // 穷尽 match:一条边一次只可能做一件事,互斥由 EdgeAction 的类型保证。
            // 原先是两个独立的 if(expand / collapse 各一个 EdgeSet),同一条边同时
            // 进两个集合类型上合法,真发生就是一帧里连着两次开合。
            match decision.get(edge) {
                EdgeAction::Expand => spacer.update(cx, |spacer, cx| spacer.expand(cx)),
                EdgeAction::Collapse => spacer.update(cx, |spacer, cx| spacer.collapse(cx)),
                EdgeAction::Leave => {}
            }
        }
    }
}

impl Render for RivusApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.router.read(cx).current();
        // 纸上放什么:会话页是输入卡;工作台与知识库当前是纯空白纸——那两页的内容
        // 还没设计,先不放占位文案,免得留下一块之后要拆的脚手架。
        //
        // **穷尽 match 而不是 `if page == Chat`**:加页时编译器会在这里点一次
        // 「这一页纸上放什么」,而 `if` 的 else 分支会静默把新页给成空白。
        let paper = match page {
            Page::Chat => Some(self.ai_input.clone()),
            Page::Workbench | Page::Library => None,
        };
        div()
            .size_full()
            .relative()
            .bg(rgb(theme::APP_BG))
            // 全窗口统一的边缘展开/收回策略
            .on_mouse_move(cx.listener(Self::handle_mouse_move))
            // 图层1:一整张 chrome 浅灰底铺满全窗,永远渲染——所有栏图标
            // 钉死在这张底上:左上角唯一一枚 Logo、顶条(拖拽区+头像+窗控钮)、
            // 左柱导航、底条左右两组。纸(图层2)盖在上面,三缘垫片推开纸时,
            // 露出的就是这张底的对应边缘;图标全程不动、不卸载、不交接。
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(rgb(theme::CHROME_BG))
                    // 左上角:唯一一枚 Logo(31×31 格,左 9、垂直居中)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .w(px(BAR_SIZE))
                            .h(px(BAR_SIZE))
                            .flex()
                            .items_center()
                            .pl(px(ICON_INSET))
                            .child(logo_img()),
                    )
                    // 顶条:上缘 31px(拖拽区 + 头像 + 窗控钮)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(BAR_SIZE))
                            .child(title_bar(window)),
                    )
                    // 左柱:左缘 31px(导航图标,点击换页、当前页常亮)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(BAR_SIZE))
                            .child(sidebar_rail(&self.router, page)),
                    )
                    // 底条:下缘 31px(左右两组图标)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(BAR_SIZE))
                            .child(status_bar(&self.sidebar_panel, &self.right_panel, cx)),
                    ),
            )
            // 中间纸是一张连续的底,主内容白纸在其上。边缘让位后才露出层间阴影。
            .child(
                v_flex()
                    .size_full()
                    .child(self.spacers[Edge::Top.index()].clone())
                    .child(
                        h_flex()
                            .flex_1()
                            .child(self.spacers[Edge::Left.index()].clone())
                            .child(
                                elevated_surface(
                                    h_flex().id("middle-paper"),
                                    SurfaceLevel::MiddlePaper,
                                )
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .bg(rgb(theme::PANEL_SIDE_BG))
                                .child(self.sidebar_panel.clone())
                                // 两侧只让出中间纸的可见区域,不各画一张浮层。
                                .child(deferred(
                                    elevated_surface(
                                        div().id("content"),
                                        SurfaceLevel::ContentPaper,
                                    )
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .bg(rgb(theme::CONTENT_BG))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .children(paper),
                                ))
                                .child(self.right_panel.clone()),
                            ),
                    )
                    .child(self.spacers[Edge::Bottom.index()].clone()),
            )
    }
}
