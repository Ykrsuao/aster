use gpui::*;
use gpui_component::input::{InputEvent, TextareaState};
use gpui_component::{h_flex, v_flex};

use crate::chrome::{BAR_SIZE, ICON_INSET};
use crate::edge_gesture::{Edge, EdgeGesture, EdgeSet};
use crate::edge_spacer::{EdgeSpacer, SpacerAxis};
use crate::project::Project;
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
    /// AI 输入卡的编辑状态(gpui-component TextareaState,经 content → ai_input 下传;
    /// 2026-08-16 升级后 InputState 拆成单行/多行/代码三模式,auto_grow 只在多行档)。
    input: Entity<TextareaState>,
    /// 当前工作文件夹(点输入卡下的项目托盘直接选,路径回显在托盘上)。
    project: Entity<Project>,
    /// 三条边的自动展开手势(纯决策,规则与测试见 edge_gesture.rs)。
    gesture: EdgeGesture,
}

impl RivusApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        // 三条边的透明让位块:动画 key 各不相同,否则 gpui 按 id 存的动画进度会串台。
        //
        // **数组顺序必须与 `Edge::index()` 一致**(见 edge_gesture.rs):下标即是边的身份,
        // handle_mouse_move 拿手势的决策直接按下标取垫片。下面第 2、3 行类型完全相同
        // (都是 `EdgeSpacer::new(SpacerAxis::Height, _)`),**调换编译照过**,结果是顶边
        // 手势去驱动底边垫片。这条约束住在另一个文件里,而本构造器要 `Window`、测不了,
        // 所以只能靠这段注释——改这里时对着 `Edge` 的变体顺序数一遍。
        let spacers = [
            cx.new(|_| EdgeSpacer::new(SpacerAxis::Width, "sidebar-spacer")),
            cx.new(|_| EdgeSpacer::new(SpacerAxis::Height, "titlebar-spacer")),
            cx.new(|_| EdgeSpacer::new(SpacerAxis::Height, "statusbar-spacer")),
        ];
        let sidebar_panel = cx.new(|cx| SidebarPanel::new(cx));
        let project = cx.new(|_| Project::new());
        // 输入卡编辑状态:多行自动增高 1→8 行(超出内部滚动);点击输入区才聚焦,不默认聚焦;
        // Enter 提交、Shift+Enter 换行(submit_on_enter)
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(1, 8)
                .submit_on_enter(true)
                .placeholder("请输入您的问题...")
        });
        // 内容变化时重绘输入卡(发送钮空/有内容两态)
        cx.observe(&input, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&input, window, |_, input, ev: &InputEvent, window, cx| {
            match ev {
                // Enter 发送:现阶段无后端,发送 = 清空回占位符;空内容不动作
                InputEvent::PressEnter { shift: false, .. } => {
                    input.update(cx, |state, cx| {
                        if !state.value().trim().is_empty() {
                            state.set_value("", window, cx);
                        }
                    });
                }
                // 聚焦/失焦重绘(卡片描边聚焦态)
                InputEvent::Focus | InputEvent::Blur => cx.notify(),
                _ => {}
            }
        })
        .detach();
        Self {
            spacers,
            sidebar_panel,
            input,
            project,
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
        let spacer_open = |edge: Edge| self.spacers[edge.index()].read(cx).is_expanded();
        let open = EdgeSet {
            left: spacer_open(Edge::Left),
            top: spacer_open(Edge::Top),
            bottom: spacer_open(Edge::Bottom),
        };
        let decision = self
            .gesture
            .on_move(ev.position, window.viewport_size().height, open);
        for edge in Edge::ALL {
            let spacer = &self.spacers[edge.index()];
            if decision.expand.get(edge) {
                spacer.update(cx, |spacer, cx| spacer.expand(cx));
            }
            if decision.collapse.get(edge) {
                spacer.update(cx, |spacer, cx| spacer.collapse(cx));
            }
        }
    }
}

impl Render for RivusApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 输入卡的两个视觉态输入:聚焦(描边加深)、有内容(发送钮点亮)
        let focused = self.input.focus_handle(cx).is_focused(window);
        let has_text = !self.input.read(cx).value().trim().is_empty();
        // 会话列表面板是否展开(供底栏 panel-left 图标点亮 active)
        let panel_open = self.sidebar_panel.read(cx).is_open();
        // 已选工作文件夹路径:回显在输入卡下的项目托盘(未选则托盘显示默认引导语)
        let project_label = self.project.read(cx).label();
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
                            .child(status_bar(&self.sidebar_panel, panel_open)),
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
                            .child(crate::content::content(
                                &self.input,
                                focused,
                                has_text,
                                &self.project,
                                project_label,
                            )),
                    )
                    .child(self.spacers[Edge::Bottom.index()].clone()),
            )
    }
}
