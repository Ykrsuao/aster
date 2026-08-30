use gpui::*;
use gpui_component::{h_flex, v_flex};

use crate::ai_input::AiInput;
use crate::chrome::{BAR_SIZE, ICON_INSET};
use crate::edge_gesture::{Edge, EdgeAction, EdgeGesture, EdgeLifecycle, EdgeSet};
use crate::edge_spacer::EdgeSpacer;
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
    sidebar_panel: Entity<SidebarPanel>,
    /// AI 输入卡。**自己管着编辑状态、聚焦契约与项目托盘**——根视图既不创建
    /// `TextareaState`、也不接 Enter/Focus 事件、也不替它算「有没有内容」。
    /// 打破「除 Entity 外一律纯函数」那条约定的理由记在 [`AiInput`] 的头注释里。
    ai_input: Entity<AiInput>,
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
        Self {
            spacers,
            sidebar_panel: cx.new(|cx| SidebarPanel::new(cx)),
            ai_input: cx.new(|cx| AiInput::new(window, cx)),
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
        let spacer_occupied = |edge: Edge| self.spacers[edge.index()].read(cx).is_occupied();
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
        // 按钮反映目标态：点击收回后立即熄灭，不等待 160ms 占用释放。
        let panel_target_open = self.sidebar_panel.read(cx).is_target_open();
        div()
            .size_full()
            .relative()
            .bg(rgb(theme::APP_BG))
            // 全窗口统一的边缘展开/收回策略
            .on_mouse_move(cx.listener(Self::handle_mouse_move))
            // 图层1:一整张浅色底(#F3F3F3)铺满全窗,永远渲染——所有栏图标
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
                    // 左柱:左缘 31px(导航图标)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(BAR_SIZE))
                            .child(sidebar_rail()),
                    )
                    // 底条:下缘 31px(左右两组图标)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(BAR_SIZE))
                            .child(status_bar(&self.sidebar_panel, panel_target_open)),
                    ),
            )
            // 图层2:纸(白色主区,输入卡在其中对纸居中、随纸走)与三块透明
            // 垫片——垫片做宽/高动画把纸的三缘推开/放回,露出图层1的对应边缘;
            // 栏与纸无空间重叠,动画的只有纸的边。
            .child(
                v_flex()
                    .size_full()
                    .child(self.spacers[Edge::Top.index()].clone())
                    .child(
                        h_flex()
                            .flex_1()
                            .child(self.spacers[Edge::Left.index()].clone())
                            .child(self.sidebar_panel.clone())
                            // 白纸(图层2 主体):盖在图层1 那张灰底上,三栏展开时随布局
                            // 伸缩;输入卡是纸上的内容、对纸居中,栏露出纸伸缩时卡跟着走。
                            // 这几行以前是 `content.rs`——一个收 5 个参数、把其中 4 个
                            // 原样转发给输入卡的包装函数,自己只有纸底与居中这点内容。
                            // 排图层2 本来就是本处的活,那层中间人删掉了。
                            .child(
                                div()
                                    .id("content")
                                    .flex_1()
                                    .h_full()
                                    .bg(rgb(theme::CONTENT_BG))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(self.ai_input.clone()),
                            ),
                    )
                    .child(self.spacers[Edge::Bottom.index()].clone()),
            )
    }
}
