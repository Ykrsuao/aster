//! 左侧会话面板:实体状态、开合与调宽、按页取内容。各块的渲染分在子模块里——入口行
//! (`entry`)、模式切换器(`mode_switch`)、工作区与最近列表(`session_lists`)。

mod entry;
mod mode_switch;
mod session_lists;

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use entry::{entry_rows, PanelEntry};
use gpui::{prelude::FluentBuilder, *};
use gpui_component::v_flex;
use mode_switch::{mode_switcher, Mode, ModeSwitch, ModeView};
use session_lists::{session_lists, HistoryView, ListSection};

use crate::chrome::DEFAULT_PANEL_WIDTH;
use crate::drag_session::{self, ResizeHost};
use crate::edge_gesture::PointerRegion;
use crate::page::{Page, Router};
use crate::project::Project;
use crate::resize_drag::{ResizeAction, ResizeDrag, ResizeEdge};
use crate::reveal::{
    self, RevealController, RevealDimension, RevealHost, RevealSpec, TargetState, Timing,
};
use crate::row_icon::{play_once, RowMotion};

const REVEAL_KEY: &str = "sidepanel-reveal";
const PANEL_GUTTER: f32 = 12.;
const PANEL_CONTENT_INSET: f32 = 20.;
/// 行内图标到文字的间距。入口行与文件夹行共用,两种行的文字因此落在同一列。
const WORKSPACE_FOLDER_GAP: f32 = 8.;
const PANEL_ROW_PADDING: f32 = PANEL_CONTENT_INSET - PANEL_GUTTER;
/// 入口行与文件夹行的行高。与 `chrome::TEXT_LINE_H` 同为奇数,文字行盒居中才落整像素。
const PANEL_ROW_H: f32 = 27.;

/// 会话列表面板(图层2"纸"上的真实面板,非三栏那种透明垫片):
/// 由底栏 panel-left 点击开合(默认以最小宽度展开),展开时把主区 content 往右挤,
/// 自带底色 + 发丝右边框(结构面板,非 chrome 上的浮起小控件)。
///
/// **壳三页共用、内容随页变**(2026-09-01):宽度、用户拖出的值、开合动画状态都在
/// 本实例上,切页不重建,所以拖宽与开合跨页保持。里面放什么由 [`panel_body`] 按页
/// 取——当前只有 Agent 页有内容(模式切换器 + 入口行 + 列表区),工作台与知识库是纯
/// 空色板,那两页的面板还没设计。
///
/// **已知后果,刻意接受**:在那两页按底栏 panel-left 会开合出一条纯色空面板。壳共用
/// 的代价;备选是那两页把开关变灰不可点,但「面板开着」是壳的状态而非页的状态,
/// 按页禁用会让开关的语义随页漂移。
pub struct SidebarPanel {
    reveal: RevealController,
    /// 展开宽度 + 右缘拖拽的锚点。收回后再展开保持用户拖出的值。
    /// 规则(首个事件只记锚、clamp 不棘轮)在 [`ResizeDrag`] 里,连带测试。
    resize: ResizeDrag,
    /// 当前在哪一页。**自己 read,不由根视图下传**:`Render` 里拿不到外部参数,
    /// 而根视图另存一份再 set 同步就是漂移的形状(理由见 `page.rs` 的 [`Router`])。
    router: Entity<Router>,
    /// 与输入卡托盘共用,工作区加号沿用同一选择流程和重入保护。
    project: Entity<Project>,
    mode_switch: ModeSwitch,
    /// 各入口行的图标动效状态,下标 = [`PanelEntry::idx`]。
    /// 悬停点起、定时器熄灭,不在鼠标离开时熄——见 [`SidebarPanel::play_row_motion`]。
    row_motion: [RowMotion; PanelEntry::COUNT],
    /// 默认展开;切换 Work/Chat 或开合面板不重置列表分组。
    sections_expanded: [bool; 2],
    /// 按完整目录分别记折叠状态；新增文件夹默认展开，不复位已有目录。
    collapsed_workspace_folders: HashSet<PathBuf>,
    /// 滚轮与滚动条共用位置，重绘和面板开合不复位。
    session_scroll: ScrollHandle,
    /// 本帧实际露出的列表视口；内部布局固定宽，不能把开合动画裁掉的主区也护住。
    session_viewport: Option<Bounds<Pixels>>,
}

impl RevealHost for SidebarPanel {
    fn reveal_controller(&self) -> &RevealController {
        &self.reveal
    }

    fn reveal_controller_mut(&mut self) -> &mut RevealController {
        &mut self.reveal
    }

    fn reveal_extent(&self) -> f32 {
        self.resize.width()
    }
}

/// 拖拽会话的三段接线(柄、监听、松手兜底)都在 [`crate::drag_session`];这里只回答
/// 「动作怎么落到本面板的状态上」。
impl ResizeHost for SidebarPanel {
    /// 会话面板拖的是右缘。
    type Drag = drag_session::PanelResizeDrag;

    fn drag_to(&mut self, x: f32) -> ResizeAction {
        self.resize.move_to(x)
    }

    fn stop_drag(&mut self) {
        self.resize.stop();
    }

    /// 把手条按它换深浅,见 `drag_session::Grip`。
    fn is_dragging(&self) -> bool {
        self.resize.is_dragging()
    }
}

impl SidebarPanel {
    pub fn new(router: Entity<Router>, project: Entity<Project>, cx: &mut Context<Self>) -> Self {
        // 本面板初始即展开,首帧直接使用完整宽度,不播放启动展开动画。
        // 手动开合仍走 400ms 缓入缓出(与右侧面板同一档),档位在构造时就定下。
        let spec = RevealSpec::new(REVEAL_KEY, RevealDimension::Width, Timing::Panel);
        cx.observe(&project, |panel, project, cx| {
            panel
                .collapsed_workspace_folders
                .retain(|folder| project.read(cx).folders().contains(folder));
            cx.notify();
        })
        .detach();
        Self {
            reveal: RevealController::new(spec, TargetState::Open, cx),
            resize: ResizeDrag::new(DEFAULT_PANEL_WIDTH, ResizeEdge::Right),
            router,
            project,
            mode_switch: ModeSwitch::new(),
            row_motion: [RowMotion::default(); PanelEntry::COUNT],
            sections_expanded: [true; 2],
            collapsed_workspace_folders: HashSet::new(),
            session_scroll: ScrollHandle::default(),
            session_viewport: None,
        }
    }

    /// 点击开关:开则收、收则开(从当前屏上尺寸续走,不闪跳)。
    pub fn toggle(&mut self, cx: &mut Context<Self>) {
        self.resize.stop();
        match self.target() {
            TargetState::Open => self.close(cx),
            TargetState::Closed => self.open(cx),
        }
    }

    /// 复用本帧裁切后的滚动视口，留白与滚动条也属于列表操作区。
    /// 只报告位置；窄底缘触发与收回交给统一手势规则。
    pub fn pointer_region(&self, position: Point<Pixels>, cx: &App) -> PointerRegion {
        if self.is_target_open()
            && self.router.read(cx).current() == Page::Agent
            && self
                .session_viewport
                .is_some_and(|bounds| bounds.contains(&position))
        {
            PointerRegion::SessionList
        } else {
            PointerRegion::Normal
        }
    }

    /// 空间不足时立即释放占位:继续播收回动画会在这 400ms 内遮挡输入区。
    /// 只重置显隐与拖拽,保留用户宽度、模式和选中项;手动开关仍走原动画。
    pub(crate) fn close_for_space(&mut self, cx: &mut Context<Self>) {
        if !self.is_occupied(cx.background_executor().now()) {
            return;
        }
        self.resize.stop();
        self.reveal
            .close_immediately(cx.background_executor().now());
        cx.notify();
    }

    fn set_mode(&mut self, mode: Mode, cx: &mut Context<Self>) {
        if self.mode_switch.set_mode(mode, cx) {
            cx.notify();
        }
    }

    fn toggle_section(&mut self, section: ListSection, cx: &mut Context<Self>) {
        let expanded = &mut self.sections_expanded[section.idx()];
        *expanded = !*expanded;
        cx.notify();
    }

    fn toggle_workspace_folder(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        if !self.collapsed_workspace_folders.remove(&folder) {
            self.collapsed_workspace_folders.insert(folder);
        }
        cx.notify();
    }

    /// 选中一项入口。与 [`Self::set_mode`] 同一个形状:转移在 `ModeSwitch` 里,「要不要
    /// 重绘」的判据在这里。原先渲染侧的点击回调直接改 `p.mode_switch` + 自己 notify,
    /// 于是同一条规矩(改了才重绘)在界面一侧又写了一遍——`ModeSwitch` 的字段不该从
    /// 界面一侧拆开写。
    fn select_entry(&mut self, entry: PanelEntry, cx: &mut Context<Self>) {
        if self.mode_switch.select_entry(Some(entry)) {
            cx.notify();
        }
    }

    /// 文件夹行的新建:把该目录选为工作文件夹(托盘随之更新),并亮起新建入口。
    /// 选择器进行中或目录已离线时什么都不做。
    fn new_workspace_chat(&mut self, workspace: &Path, cx: &mut Context<Self>) {
        let selected = self
            .project
            .update(cx, |project, cx| project.select_folder(workspace, cx));
        if selected {
            self.select_entry(PanelEntry::NewChat, cx);
        }
    }

    /// 入口行图标的一次性动效:悬停进入时点起,定时器到点熄灭。
    ///
    /// 播放与定时收尾归 [`play_once`]；面板只选择本行固定的状态槽位。
    fn play_row_motion(&mut self, entry: PanelEntry, cx: &mut Context<Self>) {
        let i = entry.idx();
        play_once(
            self,
            entry.icon(),
            move |panel| &mut panel.row_motion[i],
            cx,
        );
    }

    /// 取一帧渲染用的状态快照,见 [`PanelView`]。
    ///
    /// 当前页由 `Render` 先 read 出来，目录与历史另取共享状态快照。
    fn view(&self, page: Page, mode: ModeView) -> PanelView {
        PanelView {
            width: self.resize.width(),
            page,
            mode,
            row_motion: self.row_motion,
            sections_expanded: self.sections_expanded,
            session_scroll: self.session_scroll.clone(),
        }
    }
}

/// 渲染一帧面板所需的全部状态快照。
///
/// `Render` 里没法把 `&self` 往下传——元素闭包要 move 进 `Entity` 句柄,与 `&self`
/// 的借用冲突。于是字段原先被逐个拆出来沿三层元素工厂透传,`panel_body` 一度有
/// 7 个参数,其中 6 个只是原样转发。打成一个值快照后,加状态字段不必再改三层签名。
struct PanelView {
    /// 面板展开宽度:内容按此固定宽渲染,不随开合动画缩放(外层裁切逐渐露出)。
    width: f32,
    /// 当前页,决定面板里放什么(见 [`panel_body`])。
    page: Page,
    mode: ModeView,
    row_motion: [RowMotion; PanelEntry::COUNT],
    sections_expanded: [bool; 2],
    session_scroll: ScrollHandle,
}

/// 面板内容(固定 width 宽):壳三页共用,里面放什么按页取。
/// 面板与右侧 content 靠色差分界,不画竖线。
/// 动画期间由外层裁切逐渐露出,内容不随宽度缩放。
///
/// **穷尽 match 而不是 `if page == Agent`**:加页时编译器会在这里点一次「这一页
/// 面板里放什么」,`if` 的 else 会静默把新页给成空板。工作台与知识库当前就是空板
/// (2026-09-01 用户定的起点)——那两页的面板还没设计,先不摆占位内容。
///
/// 这与图层2 白纸那边的 match(`app.rs`)是**两个决定**,当前答案相同只是巧合:
/// 一页的纸与它的面板会各自演化,不该合成一个「这一页有没有内容」的谓词。
fn panel_body(
    v: PanelView,
    entity: &Entity<SidebarPanel>,
    history: &HistoryView,
) -> impl IntoElement {
    let body = v_flex().w(px(v.width)).h_full().flex_none();
    match v.page {
        Page::Agent => body
            .child(mode_switcher(&v, entity))
            .child(entry_rows(&v, entity))
            // 列表区:两组在 Work/Chat 模式下共用标题、空态文案与组内间距。
            // 两组共用滚动区,历史条目多时不挤掉上方模式与新建入口。
            .child(session_lists(&v, entity, history)),
        Page::Workbench | Page::Library => body,
    }
}

impl Render for SidebarPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        // 先把当前页读出来:下面的闭包只拿得到 `&Self`,读 router 要 `&App`。
        // 这次 `read` 也是重绘的接线——窗口渲染时读过的 entity 会被登记,
        // `Router::go_to` 的 notify 据此让整窗失效(机制同 `project::Project`)。
        let page = self.router.read(cx).current();
        let shown = page == Page::Agent && self.is_target_open();
        let mode = self.mode_switch.present(shown, window, cx);
        let history = HistoryView::new(
            self.project.read(cx).folders(),
            &self.collapsed_workspace_folders,
        );
        reveal::compose(self, window, cx, |panel, shown| {
            // 骑线的柄不受面板裁切(见 `drag_session::Grip`):收起动画末段可见宽度不足
            // 一个柄宽时,柄的左半会越出面板落到左柱上,那几帧干脆不画柄。
            let handle_fits = shown.size() >= drag_session::HANDLE_W;
            shown.surface(|| {
                // 透明裁切容器,底色来自整张中间纸；实时宽度与动画由 RevealSpec 接管。
                div()
                    .debug_selector(|| "sidepanel".into())
                    .h_full()
                    .flex_none()
                    .overflow_hidden()
                    // 拖拽柄只负责开始一轮;余下的移动与松手交给挂在持久宿主上的
                    // `drag_session::track_resize`(柄会随面板收起卸载,挂自己身上就收不到松手)。
                    // 柄骑线后以 deferred 画在面板内容之上;滚动条向内让开一格
                    // (`scrollbar::EDGE_GAP`),两者命中区不再重叠。
                    .when(handle_fits, |panel_el| {
                        panel_el.child(drag_session::resize_handle(
                            "sidepanel-resize-handle",
                            ResizeEdge::Right,
                            if panel.resize.is_dragging() {
                                drag_session::Grip::Dragging
                            } else {
                                drag_session::Grip::Idle
                            },
                            &entity,
                            |panel, _| panel.resize.begin(),
                        ))
                    })
                    .child(panel_body(panel.view(page, mode), &entity, &history))
            })
        })
    }
}
