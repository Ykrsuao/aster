use gpui::*;
use gpui_component::input::{InputEvent, InputState};
use gpui_component::{h_flex, v_flex};

use crate::project::Project;
use crate::sidebar::{sidebar_rail, Sidebar};
use crate::sidebar_panel::SidebarPanel;
use crate::status_bar::{status_bar, StatusBarReveal};
use crate::theme;
use crate::title_bar::{logo_img, title_bar, TitleBarReveal};

/// 边缘触发区宽度(与栏体同宽)。
const TRIGGER: f32 = 31.;
/// 收回线:鼠标距对应边缘超过该距离才收回;触发区与收回线之间是保持带。
const RELEASE: f32 = 40.;
/// 展开所需的净位移:在触发区内朝该边累计移动超过该距离才展开。
/// 过滤纵向路过左缘柱、沿栏拐角转弯时的斜向分量与手抖。
const EXPAND_TRAVEL: f32 = 8.;
/// 单事件瞬移阈值:窗内真实移动(含快甩)经帧合并后单事件不会超过它;
/// 鼠标离窗再入、或被弹窗遮罩挡住一段时间后,首个事件的增量是
/// "出口点→入口点"的虚构大位移,超阈值按瞬移处理,不参与展开累计。
const TELEPORT: f32 = 300.;

pub struct AetherApp {
    title_bar: Entity<TitleBarReveal>,
    sidebar: Entity<Sidebar>,
    status_bar: Entity<StatusBarReveal>,
    /// 会话列表面板(点击底栏 panel-left 开合,主区内推开的真实面板)。
    sidebar_panel: Entity<SidebarPanel>,
    /// AI 输入卡的编辑状态(gpui-component InputState,经 content → ai_input 下传)。
    input: Entity<InputState>,
    /// 当前工作文件夹(点输入卡下的项目托盘直接选,路径回显在托盘上)。
    project: Entity<Project>,
    /// 上一次鼠标位置,用于计算移动增量。
    last_mouse: Option<Point<Pixels>>,
    /// 侧栏触发区内的净横向位移(≤0,负=朝左缘);离区或反向即清零。
    side_travel: Pixels,
    /// 顶栏触发区内的净纵向位移(≤0,负=朝上缘)。
    title_travel: Pixels,
    /// 底栏触发区内的净纵向位移(≥0,正=朝下缘)。
    status_travel: Pixels,
}

impl AetherApp {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title_bar = cx.new(|cx| TitleBarReveal::new(cx));
        let sidebar = cx.new(|cx| Sidebar::new(cx));
        let status_bar = cx.new(|cx| StatusBarReveal::new(cx));
        let sidebar_panel = cx.new(|cx| SidebarPanel::new(cx));
        let project = cx.new(|_| Project::new());
        // 输入卡编辑状态:多行自动增高 1→8 行(超出内部滚动);点击输入区才聚焦,不默认聚焦;
        // Enter 提交、Shift+Enter 换行(submit_on_enter)
        let input = cx.new(|cx| {
            InputState::new(window, cx)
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
            title_bar,
            sidebar,
            status_bar,
            sidebar_panel,
            input,
            project,
            last_mouse: None,
            side_travel: px(0.),
            title_travel: px(0.),
            status_travel: px(0.),
        }
    }

    /// 统一的边缘展开/收回策略(全窗口 mouse-move 驱动):
    /// - 展开:鼠标在某边触发区内、朝该边累计净移动 ≥ EXPAND_TRAVEL 才展开。
    ///   纵向沿左缘柱路过、沿栏走到端头再拐弯,净分量都够不到阈值,不会误唤;
    ///   已展开栏的领地(栏体+保持带)内屏蔽其它栏的累计,同屏最多一条栏。
    /// - 收回:鼠标越过该边的收回线(距边 RELEASE)才收,轻微移出不抖。
    fn handle_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pos = ev.position;
        let Some(last) = self.last_mouse.replace(pos) else {
            return;
        };
        let dx = pos.x - last.x;
        let dy = pos.y - last.y;
        let vh = window.viewport_size().height;
        // 瞬移判定:虚构大位移(多显示器绕行再入窗、遮罩冻结后首个事件)
        // 一次就能凑满 8px 展开阈值,导致"路过就弹栏";瞬移事件跳过累计
        // (下方三个 if 走 else 清零),仅保留按位置判定的收回检查。
        let teleport = dx.abs() > px(TELEPORT) || dy.abs() > px(TELEPORT);

        let side_open = self.sidebar.read(cx).is_expanded();
        let title_open = self.title_bar.read(cx).is_expanded();
        let status_open = self.status_bar.read(cx).is_expanded();

        // 已展开栏的领地 = 栏体 + 保持带(直到收回线)。领地内不为其它栏累计:
        // 只盖栏体的话,从栏上斜向离开(沿底栏到左端、向上进保持带再向左)
        // 仍会在保持带里凑够侧栏的累计而双开。扩到收回线后,想唤别的栏必须
        // 先越过收回线(原栏随之收回)——同屏最多一条栏。
        let in_title = title_open && pos.y < px(RELEASE);
        let in_status = status_open && pos.y > vh - px(RELEASE);
        let in_side = side_open && pos.x < px(RELEASE);

        // 侧栏:左缘触发区内累计净左移
        if !teleport && !side_open && pos.x < px(TRIGGER) && !in_title && !in_status {
            let t = self.side_travel + dx;
            self.side_travel = if t < px(0.) { t } else { px(0.) };
            if self.side_travel < px(-EXPAND_TRAVEL) {
                self.side_travel = px(0.);
                self.sidebar.update(cx, |bar, cx| bar.expand(cx));
            }
        } else {
            self.side_travel = px(0.);
        }
        // 顶栏:上缘触发区内累计净上移(侧栏柱内不累计,避免沿栏上行时顶栏弹出使图标移位)
        if !teleport && !title_open && pos.y < px(TRIGGER) && !in_side {
            let t = self.title_travel + dy;
            self.title_travel = if t < px(0.) { t } else { px(0.) };
            if self.title_travel < px(-EXPAND_TRAVEL) {
                self.title_travel = px(0.);
                self.title_bar.update(cx, |bar, cx| bar.expand(cx));
            }
        } else {
            self.title_travel = px(0.);
        }
        // 底栏:下缘触发区内累计净下移(同上,侧栏柱内不累计)
        if !teleport && !status_open && pos.y > vh - px(TRIGGER) && !in_side {
            let t = self.status_travel + dy;
            self.status_travel = if t > px(0.) { t } else { px(0.) };
            if self.status_travel > px(EXPAND_TRAVEL) {
                self.status_travel = px(0.);
                self.status_bar.update(cx, |bar, cx| bar.expand(cx));
            }
        } else {
            self.status_travel = px(0.);
        }

        // 越过收回线才收
        if side_open && pos.x > px(RELEASE) {
            self.sidebar.update(cx, |bar, cx| bar.collapse(cx));
        }
        if title_open && pos.y > px(RELEASE) {
            self.title_bar.update(cx, |bar, cx| bar.collapse(cx));
        }
        if status_open && pos.y < vh - px(RELEASE) {
            self.status_bar.update(cx, |bar, cx| bar.collapse(cx));
        }
    }
}

impl Render for AetherApp {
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
                            .w(px(31.))
                            .h(px(31.))
                            .flex()
                            .items_center()
                            .pl(px(9.))
                            .child(logo_img()),
                    )
                    // 顶条:上缘 31px(拖拽区 + 头像 + 窗控钮)
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .right_0()
                            .h(px(31.))
                            .child(title_bar(window)),
                    )
                    // 左柱:左缘 31px(导航图标)
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .top_0()
                            .bottom_0()
                            .w(px(31.))
                            .child(sidebar_rail()),
                    )
                    // 底条:下缘 31px(左右两组图标)
                    .child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(31.))
                            .child(status_bar(&self.sidebar_panel, panel_open)),
                    ),
            )
            // 图层2:纸(白色主区,输入卡在其中对纸居中、随纸走)与三块透明
            // 垫片——垫片做宽/高动画把纸的三缘推开/放回,露出图层1的对应边缘;
            // 栏与纸无空间重叠,动画的只有纸的边。
            .child(
                v_flex()
                    .size_full()
                    .child(self.title_bar.clone())
                    .child(
                        h_flex()
                            .flex_1()
                            .child(self.sidebar.clone())
                            .child(self.sidebar_panel.clone())
                            .child(crate::content::content(
                                &self.input,
                                focused,
                                has_text,
                                &self.project,
                                project_label,
                            )),
                    )
                    .child(self.status_bar.clone()),
            )
    }
}
