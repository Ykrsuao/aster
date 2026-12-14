//! 使用真实输入卡和菜单验证搜索、环境选择及弹层释放；环境发现使用固定列表。

use super::{EnvironmentProfile, EnvironmentSelection, Environments, ExecutionTarget};
use crate::ai_input::AiInput;
use crate::page::Router;
use crate::project::Project;
use crate::sidebar_panel::{ModeSwitch, SidebarPanel};
use gpui::{
    div, point, prelude::FluentBuilder as _, px, size, AppContext as _, Bounds, Context, Entity,
    Focusable as _, InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, Pixels,
    Render, Styled as _, TestAppContext, VisualTestContext, Window,
};
use gpui_component::{
    h_flex,
    input::{InputState, TextareaState},
    GlobalState, Root, Theme, ThemeMode, WindowExt as _,
};
use std::time::Duration;

struct TestPage {
    sidebar: Entity<SidebarPanel>,
    input: Entity<AiInput>,
    show_input: bool,
}

impl Render for TestPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .debug_selector(|| "environment-test-page".into())
            .size_full()
            .child(self.sidebar.clone())
            .child(
                div()
                    .debug_selector(|| "environment-test-content".into())
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    // 与主窗口的 primary-body 一样，以 flex 容纳输入视图。
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.show_input, |content| content.child(self.input.clone())),
            )
    }
}

struct Fixture {
    page: Entity<TestPage>,
    input: Entity<AiInput>,
    environments: Entity<Environments>,
    visual: VisualTestContext,
}

fn open_code(cx: &mut TestAppContext) -> Fixture {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::theme::apply(ThemeMode::Light, cx);
        cx.set_reduce_motion(true);
    });
    let mut page = None;
    let window = cx.open_window(size(px(1600.), px(900.)), |window, cx| {
        let project = cx.new(|_| Project::new());
        let router = cx.new(|_| Router::new());
        let mode_switch = cx.new(|_| ModeSwitch::new());
        let sidebar =
            cx.new(|cx| SidebarPanel::new(router, project.clone(), mode_switch.clone(), cx));
        let input = cx.new(|cx| AiInput::new(project, mode_switch, window, cx));
        input.read(cx).environments.clone().update(cx, |state, _| {
            state.distributions = vec!["Ubuntu".into(), "Debian".into()];
            state.discovery_finished = true;
        });
        let view = cx.new(|_| TestPage {
            sidebar,
            input,
            show_input: true,
        });
        page = Some(view.clone());
        Root::new(view, window, cx)
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.run_until_parked();
    let page = page.unwrap();
    let (input, environments) = visual.read(|cx| {
        let input = page.read(cx).input.clone();
        let environments = input.read(cx).environments.clone();
        (input, environments)
    });
    click(&mut visual, "panel-mode-code");
    Fixture {
        page,
        input,
        environments,
        visual,
    }
}

fn advance(visual: &mut VisualTestContext) {
    visual
        .dispatcher
        .scheduler()
        .clock()
        .advance(Duration::from_millis(32));
    visual.update(|window, cx| window.simulate_next_frame(cx));
    visual.run_until_parked();
}

fn bounds(visual: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("缺少已绘制的环境控件: {selector}"))
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    visual.update(|window, _| window.activate_window());
    let position = bounds(visual, selector).center();
    visual.simulate_mouse_move(position, None, Modifiers::none());
    visual.simulate_click(position, Modifiers::none());
    advance(visual);
}

fn keys(visual: &mut VisualTestContext, keystrokes: &str) {
    for keystroke in keystrokes.split_whitespace() {
        visual.simulate_keystrokes(keystroke);
        // 子菜单取得焦点后先绘制其派发路径，再接受下一次方向键。
        advance(visual);
    }
}

fn focused_search(visual: &mut VisualTestContext) -> Entity<InputState> {
    visual.update(|window, cx| {
        window
            .focused_input(cx)
            .and_then(|input| input.as_input().cloned())
            .expect("打开环境菜单后应聚焦独立的单行搜索框")
    })
}

fn focused_variables(visual: &mut VisualTestContext) -> Entity<TextareaState> {
    visual.update(|window, cx| {
        window
            .focused_input(cx)
            .and_then(|input| input.as_textarea().cloned())
            .expect("环境变量页应聚焦多行编辑器")
    })
}

#[track_caller]
fn assert_closed(visual: &mut VisualTestContext) {
    let search = visual.debug_bounds("code-environment-search");
    let focus = visual.update(|window, cx| window.focused(cx));
    assert!(
        search.is_none(),
        "菜单关闭后搜索行应移除: search={search:?}, focus={focus:?}"
    );
    visual.read(|cx| {
        assert!(
            !GlobalState::is_in_deferred_context(cx),
            "菜单退出后必须释放弹层占用"
        );
    });
}

/// 通过包含真实内容的最小菜单表面取边界，避免主区的同色背景误充当菜单。
#[track_caller]
fn menu_surface(
    visual: &mut VisualTestContext,
    content: Bounds<Pixels>,
    context: &str,
) -> Bounds<Pixels> {
    let (panel, candidates, viewport) = visual.update(|window, cx| {
        let background = Theme::global(cx).popover.into();
        let scale = window.scale_factor();
        let candidates: Vec<_> = window
            .painted_quads()
            .into_iter()
            .filter(|quad| quad.background == background)
            .map(|quad| {
                let raw = quad.bounds.map(|value| px(value.0 / scale));
                let mask = quad.content_mask.bounds.map(|value| px(value.0 / scale));
                let visible = quad
                    .bounds
                    .intersect(&quad.content_mask.bounds)
                    .map(|value| px(value.0 / scale));
                (raw, mask, visible)
            })
            .collect();
        let panel = candidates
            .iter()
            // `quad.bounds` stores the surface layout. GPUI 0.3.16's content mask
            // insets rounded popovers, so its rectangular intersection is not
            // the menu's width or anchor bounds.
            .map(|(raw, _, _)| *raw)
            .filter(|panel| {
                // contains 按命中点排除右下边界；矩形恰好贴边仍属于完整可见。
                panel.left() <= content.left()
                    && panel.top() <= content.top()
                    && panel.right() >= content.right()
                    && panel.bottom() >= content.bottom()
            })
            .min_by(|left, right| {
                let area = |panel: &Bounds<Pixels>| {
                    f32::from(panel.size.width) * f32::from(panel.size.height)
                };
                area(left).total_cmp(&area(right))
            });
        (panel, candidates, window.viewport_size())
    });
    let Some(panel) = panel else {
        panic!(
            "菜单内容必须有实际绘制的弹层表面: {context}, content={content:?}, \
             viewport={viewport:?}, candidates(raw, mask, visible)={candidates:?}"
        );
    };
    panel
}

#[track_caller]
fn root_menu_surface(visual: &mut VisualTestContext, context: &str) -> Bounds<Pixels> {
    let search = bounds(visual, "code-environment-search");
    let create = bounds(visual, "code-environment-new");
    menu_surface(
        visual,
        Bounds::from_corners(search.origin, create.bottom_right()),
        context,
    )
}

#[gpui::test]
fn searching_environments_preserves_the_draft_and_reopening_resets_the_query(
    cx: &mut TestAppContext,
) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "input-card-editor");
    visual.simulate_input("Keep this draft unchanged");
    keys(
        visual,
        "home shift-right shift-right shift-right shift-right",
    );
    let (draft, selection) = visual.read(|cx| {
        let draft = fixture.input.read(cx).state.clone();
        let selection = draft.read(cx).selected_range();
        assert!(!selection.is_empty());
        (draft, selection)
    });

    click(visual, "code-setup-environment");
    let search = focused_search(visual);
    visual.simulate_input("computer");
    advance(visual);
    assert!(visual.debug_bounds("code-environment-local").is_some());
    assert!(visual.debug_bounds("code-environment-empty").is_none());
    assert_eq!(focused_search(visual), search);

    keys(visual, "ctrl-a");
    visual.simulate_input("没有这个环境");
    advance(visual);
    assert!(visual.debug_bounds("code-environment-local").is_none());
    assert!(visual.debug_bounds("code-environment-empty").is_some());
    assert!(visual.debug_bounds("code-environment-new").is_some());
    keys(visual, "enter");
    assert!(visual.debug_bounds("code-environment-search").is_some());
    assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
    keys(visual, "escape");
    assert_closed(visual);

    click(visual, "code-environment-picker");
    let search = focused_search(visual);
    visual.read(|cx| assert_eq!(search.read(cx).value(), ""));
    assert!(visual.debug_bounds("code-environment-local").is_some());
    assert!(visual.debug_bounds("code-environment-empty").is_none());
    // 第一项搜索行不可确认，第一次向下应落到真实的本地环境。
    keys(visual, "down enter");
    assert_closed(visual);
    visual.read(|cx| {
        assert_eq!(fixture.input.read(cx).state, draft);
        assert_eq!(draft.read(cx).value(), "Keep this draft unchanged");
        assert_eq!(draft.read(cx).selected_range(), selection);
        assert_eq!(fixture.environments.read(cx).label(), "此计算机");
    });
}

#[gpui::test]
fn horizontal_navigation_keeps_the_search_caret_and_selection(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "code-setup-environment");
    let search = focused_search(visual);
    let search_focus = visual.read(|cx| search.focus_handle(cx));
    visual.simulate_input("Ubuntu");
    advance(visual);
    // 选中 WSL 会显示子菜单预览，但键盘焦点仍属于搜索。
    keys(visual, "down");
    assert!(visual.debug_bounds("code-wsl-Ubuntu").is_some());
    assert!(visual.debug_bounds("code-wsl-Debian").is_none());
    visual.update(|window, cx| {
        assert_eq!(window.focused(cx), Some(search_focus.clone()));
    });
    for (keystrokes, selection) in [
        ("left left left", 3..3),
        ("right", 4..4),
        ("shift-left shift-left", 2..4),
        ("shift-right", 3..4),
        ("right", 4..4),
        ("shift-right", 4..5),
        ("left", 4..4),
        ("home shift-left", 0..0),
        ("end shift-right", 6..6),
    ] {
        keys(visual, keystrokes);
        visual.update(|window, cx| {
            assert!(
                search_focus.is_focused(window),
                "编辑查询时必须保留搜索的实际焦点: {keystrokes}, actual={:?}",
                window.focused(cx)
            );
            assert_eq!(search.read(cx).value(), "Ubuntu");
            assert_eq!(search.read(cx).selected_range(), selection, "{keystrokes}");
        });
    }
    // 无选区且位于文本末尾时，普通 Right 才交给菜单导航。
    keys(visual, "right");
    visual.update(|window, cx| {
        let submenu_focus = window.focused(cx).expect("Right 应将焦点交给 WSL 子菜单");
        assert_ne!(submenu_focus, search_focus);
    });
    // 只有子菜单取得焦点后，Enter 才会确认筛选出的发行版。
    keys(visual, "enter");
    assert_closed(visual);
    visual.read(|cx| {
        assert_eq!(
            fixture.environments.read(cx).selected,
            EnvironmentSelection::Wsl("Ubuntu".into())
        );
    });
}

#[gpui::test]
fn both_entries_share_wsl_selection_and_submenu_keyboard_navigation(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "code-setup-environment");
    let local = bounds(visual, "code-environment-local");
    let checked = bounds(visual, "code-environment-selected-check");
    assert!(checked.center().x > local.center().x, "选中勾应在行的右侧");

    keys(visual, "down down right");
    assert!(visual.debug_bounds("code-wsl-Ubuntu").is_some());
    assert!(visual.debug_bounds("code-wsl-Debian").is_some());
    let submenu_focus = visual.update(|window, cx| window.focused(cx));
    keys(visual, "left");
    assert_ne!(
        visual.update(|window, cx| window.focused(cx)),
        submenu_focus,
        "Left 应将键盘焦点从 WSL 子菜单交回主菜单"
    );
    visual.read(|cx| assert_eq!(fixture.environments.read(cx).label(), "此计算机"));
    keys(visual, "right enter");
    assert_closed(visual);
    visual.read(|cx| {
        assert_eq!(
            fixture.environments.read(cx).selected,
            EnvironmentSelection::Wsl("Ubuntu".into())
        );
    });

    click(visual, "code-environment-picker");
    keys(visual, "down down right");
    let ubuntu = bounds(visual, "code-wsl-Ubuntu");
    let checked = bounds(visual, "code-environment-selected-check");
    assert!(ubuntu.contains(&checked.center()));
    assert!(checked.center().x > ubuntu.center().x);
    keys(visual, "down enter");
    assert_closed(visual);
    visual.read(|cx| assert_eq!(fixture.environments.read(cx).label(), "Debian"));

    click(visual, "panel-mode-work");
    click(visual, "panel-mode-code");
    click(visual, "code-setup-environment");
    keys(visual, "down down right");
    let debian = bounds(visual, "code-wsl-Debian");
    let checked = bounds(visual, "code-environment-selected-check");
    assert!(debian.contains(&checked.center()));
    keys(visual, "escape");
    assert_closed(visual);
    click(visual, "code-setup-environment");
    click(visual, "code-environment-local");
    assert_closed(visual);
    visual.read(|cx| assert_eq!(fixture.environments.read(cx).label(), "此计算机"));
}

#[gpui::test]
fn central_environment_menu_covers_the_folder_card_borders(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        visual.update(|_, cx| crate::theme::apply(theme, cx));
        for (width, height) in [(1600., 900.), (800., 600.)] {
            visual.simulate_resize(size(px(width), px(height)));
            advance(visual);
            let setup = bounds(visual, "code-setup");
            let folder_control = bounds(visual, "code-setup-folder");
            let context = format!(
                "theme={theme:?}, size={width}x{height}, \
                 control={folder_control:?}, setup={setup:?}"
            );
            // 按钮位于卡片描边内；以实际绘制的卡面取外边界，不能用按钮代替。
            let folder_card = visual.update(|window, cx| {
                let border = gpui::rgba(crate::theme::colors(cx).input_card_border).into();
                let scale = window.scale_factor();
                let mut candidates: Vec<_> = window
                    .painted_quads()
                    .into_iter()
                    .filter(|quad| quad.border_color == border)
                    .map(|quad| quad.bounds.map(|value| px(value.0 / scale)))
                    .filter(|card| {
                        card.left() <= folder_control.left()
                            && card.top() <= folder_control.top()
                            && card.right() >= folder_control.right()
                            && card.bottom() >= folder_control.bottom()
                    })
                    .collect();
                // 同一卡面可能分成多个绘制片段，重复外框只计一次。
                candidates.dedup();
                assert_eq!(
                    candidates.len(),
                    1,
                    "必须找到包围下方按钮的真实描边卡面: {context}, candidates={candidates:?}"
                );
                candidates[0]
            });

            click(visual, "code-setup-environment");
            visual.read(|cx| assert_eq!(Theme::global(cx).popover.a, 1.));
            let context = format!("{context}, folder_card={folder_card:?}");
            let menu = root_menu_surface(visual, &context);
            assert!(
                menu.top() <= folder_card.top() && menu.bottom() >= folder_card.bottom(),
                "夹具中的菜单须覆盖下方卡片的高度: {context}, menu={menu:?}"
            );
            // 一像素的漏边也能在真机上看见，覆盖判定不能带一像素容差。
            assert!(
                menu.left() <= folder_card.left() && menu.right() >= folder_card.right(),
                "菜单不透明背景必须盖住下方卡片两侧描边: {context}, menu={menu:?}, \
                 exposed_left={:?}, exposed_right={:?}",
                (menu.left() - folder_card.left()).max(px(0.)),
                (folder_card.right() - menu.right()).max(px(0.))
            );
            keys(visual, "escape");
            assert_closed(visual);
        }
    }
}

#[gpui::test]
fn clicking_the_selected_folder_summary_keeps_the_environment_menu_closed(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    let project = visual.read(|cx| fixture.input.read(cx).project.clone());
    let folder = std::env::temp_dir();
    project.update(visual, |project, cx| project.restore(folder.clone(), cx));
    advance(visual);

    click(visual, "code-selected-folder");
    assert_closed(visual);
    visual.read(|cx| assert_eq!(project.read(cx).folder(), Some(folder.as_path())));
    click(visual, "code-setup-environment");
    assert!(visual.debug_bounds("code-environment-search").is_some());
    assert!(visual.debug_bounds("code-environment-local").is_some());
    keys(visual, "escape");
    assert_closed(visual);
}

#[gpui::test]
fn menus_fit_both_anchors_and_release_occupancy_when_hidden(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    for theme in [ThemeMode::Light, ThemeMode::Dark] {
        visual.update(|_, cx| crate::theme::apply(theme, cx));
        for (width, height) in [(1600., 900.), (800., 600.)] {
            visual.simulate_resize(size(px(width), px(height)));
            advance(visual);
            let sidebar = bounds(visual, "sidepanel");
            let content = bounds(visual, "environment-test-content");
            assert_eq!(
                sidebar.size.width,
                px(crate::chrome::DEFAULT_PANEL_WIDTH),
                "夹具的侧栏必须保持应用默认宽度: theme={theme:?}, size={width}x{height}, \
                 sidebar={sidebar:?}, content={content:?}"
            );
            assert_eq!(
                content.left(),
                sidebar.right(),
                "夹具主内容应紧接侧栏: theme={theme:?}, size={width}x{height}, \
                 sidebar={sidebar:?}, content={content:?}"
            );
            for trigger in ["code-setup-environment", "code-environment-picker"] {
                let setup = bounds(visual, "code-setup");
                click(visual, trigger);
                let control = bounds(visual, trigger);
                let context = format!(
                    "trigger={trigger}, theme={theme:?}, size={width}x{height}, \
                     control={control:?}, setup={setup:?}, \
                     sidebar={sidebar:?}, content={content:?}"
                );
                let menu = root_menu_surface(visual, &context);
                let context = format!("{context}, menu={menu:?}");
                assert!(
                    (menu.size.width - setup.size.width).abs() <= px(1.),
                    "菜单与中央选择框应等宽: {context}"
                );
                let anchor_left = if trigger == "code-setup-environment" {
                    setup.left()
                } else {
                    control.left()
                };
                assert!(
                    (menu.left() - anchor_left).abs() <= px(1.),
                    "菜单与中央卡片或底部控件应左对齐: {context}, anchor_left={anchor_left:?}"
                );
                if trigger == "code-setup-environment" {
                    assert!(
                        menu.top() >= control.bottom(),
                        "菜单应在中央框下方: {context}"
                    );
                } else {
                    assert!(
                        menu.bottom() <= control.top(),
                        "菜单应在工具栏上方: {context}"
                    );
                }
                assert!(
                    menu.left() >= px(0.) && menu.right() <= px(width),
                    "菜单不能水平越出窗口: {context}"
                );
                assert!(
                    menu.top() >= px(0.) && menu.bottom() <= px(height),
                    "菜单不能竖直越出窗口: {context}"
                );
                keys(visual, "down down right");
                let ubuntu = bounds(visual, "code-wsl-Ubuntu");
                let submenu = menu_surface(visual, ubuntu, &context);
                assert!(
                    submenu.left() >= px(0.) && submenu.right() <= px(width),
                    "WSL 子菜单不能水平越出窗口: {context}, submenu={submenu:?}"
                );
                assert!(
                    submenu.top() >= px(0.) && submenu.bottom() <= px(height),
                    "WSL 子菜单不能竖直越出窗口: {context}, submenu={submenu:?}"
                );
                keys(visual, "escape");
                assert_closed(visual);

                click(visual, trigger);
                click(visual, trigger);
                assert_closed(visual);
            }
        }
    }

    click(visual, "code-setup-environment");
    let page = bounds(visual, "environment-test-page");
    let outside = point(page.left() + px(10.), page.bottom() - px(10.));
    visual.simulate_mouse_move(outside, None, Modifiers::none());
    visual.simulate_click(outside, Modifiers::none());
    advance(visual);
    assert_closed(visual);

    click(visual, "code-setup-environment");
    fixture.page.update(visual, |page, cx| {
        page.show_input = false;
        cx.notify();
    });
    advance(visual);
    assert_closed(visual);
    fixture.page.update(visual, |page, cx| {
        page.show_input = true;
        cx.notify();
    });
    advance(visual);
    click(visual, "code-environment-picker");
    focused_search(visual);
    keys(visual, "escape");
    assert_closed(visual);
}

#[gpui::test]
fn cancelling_a_new_environment_keeps_the_current_environment_and_draft(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "input-card-editor");
    visual.simulate_input("先保留这段任务");
    advance(visual);
    for trigger in ["code-setup-environment", "code-environment-picker"] {
        click(visual, trigger);
        click(visual, "code-environment-new");
        assert!(visual.debug_bounds("code-environment-search").is_none());
        assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
        keys(visual, "escape");
        assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
        assert_closed(visual);
        visual.read(|cx| {
            assert_eq!(fixture.environments.read(cx).label(), "此计算机");
            assert_eq!(
                fixture.input.read(cx).state.read(cx).value(),
                "先保留这段任务"
            );
        });
    }
}

#[gpui::test]
fn submitting_a_new_environment_selects_a_reusable_profile_and_preserves_the_draft(
    cx: &mut TestAppContext,
) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "input-card-editor");
    visual.simulate_input("创建环境后继续处理这段任务");
    advance(visual);
    click(visual, "code-setup-environment");
    click(visual, "code-environment-new");
    assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
    click(visual, "code-environment-name");
    visual.simulate_input("构建环境");
    advance(visual);
    click(visual, "code-environment-variables");
    assert!(visual
        .debug_bounds("code-environment-variable-editor")
        .is_some());
    assert!(visual.debug_bounds("code-environment-name").is_none());
    assert!(visual.debug_bounds("code-environment-create").is_none());
    visual.simulate_input("RUST_LOG=debug");
    // 变量区的 Enter 只换行，不能提前提交表单或发送主聊天草稿。
    keys(visual, "enter");
    assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
    visual.simulate_input("APP_MODE=test");
    advance(visual);
    click(visual, "code-environment-variables-done");
    assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
    assert!(visual
        .debug_bounds("code-environment-variable-editor")
        .is_none());
    assert!(visual.debug_bounds("code-environment-create").is_some());
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert!(state.profiles.is_empty(), "完成变量编辑还不能创建环境");
        assert_eq!(state.selected, EnvironmentSelection::Computer);
    });
    click(visual, "code-environment-create");
    assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
    assert!(visual.debug_bounds("code-environment-form").is_none());
    assert_closed(visual);
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert_eq!(state.selected, EnvironmentSelection::Profile(0));
        assert_eq!(state.label(), "构建环境");
        assert_eq!(state.profiles.len(), 1);
        let variables: Vec<_> = state.profiles[0]
            .variables
            .iter()
            .map(|(name, value)| (name.as_ref(), value.as_ref()))
            .collect();
        assert_eq!(variables, [("RUST_LOG", "debug"), ("APP_MODE", "test")]);
        assert_eq!(
            fixture.input.read(cx).state.read(cx).value(),
            "创建环境后继续处理这段任务"
        );
    });

    click(visual, "code-environment-picker");
    click(visual, "code-environment-local");
    assert_closed(visual);
    visual.read(|cx| assert_eq!(fixture.environments.read(cx).label(), "此计算机"));
    click(visual, "code-setup-environment");
    click(visual, "code-environment-profile-0");
    assert_closed(visual);
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert_eq!(state.selected, EnvironmentSelection::Profile(0));
        assert_eq!(state.label(), "构建环境");
        assert_eq!(
            fixture.input.read(cx).state.read(cx).value(),
            "创建环境后继续处理这段任务"
        );
    });
}

/// 返回不校验草稿，完成只接受变量；两页往返不能丢失名称或提前创建环境。
#[gpui::test]
fn environment_variable_drafts_survive_back_and_done_without_creating_a_profile(
    cx: &mut TestAppContext,
) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "code-setup-environment");
    click(visual, "code-environment-new");
    click(visual, "code-environment-name");
    visual.simulate_input("往返编辑的环境");
    advance(visual);
    click(visual, "code-environment-variables");
    visual.simulate_input("APP-MODE=debug");
    advance(visual);
    click(visual, "code-environment-variables-back");
    assert!(visual
        .debug_bounds("code-environment-variable-editor")
        .is_none());
    assert!(visual.debug_bounds("code-environment-create").is_some());
    assert!(visual.debug_bounds("code-environment-error").is_none());
    click(visual, "code-environment-name");
    visual.update(|window, cx| {
        let name = window
            .focused_input(cx)
            .and_then(|input| input.as_input().cloned())
            .expect("返回主表单后名称仍应可编辑");
        assert_eq!(name.read(cx).value(), "往返编辑的环境");
    });
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert!(state.profiles.is_empty());
        assert_eq!(state.selected, EnvironmentSelection::Computer);
    });

    click(visual, "code-environment-variables");
    let variables = focused_variables(visual);
    visual.read(|cx| assert_eq!(variables.read(cx).value(), "APP-MODE=debug"));
    keys(visual, "ctrl-a");
    visual.simulate_input("APP_MODE=debug\nEMPTY=");
    advance(visual);
    click(visual, "code-environment-variables-done");
    assert!(visual.debug_bounds("code-environment-create").is_some());
    visual.read(|cx| assert!(fixture.environments.read(cx).profiles.is_empty()));
    click(visual, "code-environment-variables");
    let variables = focused_variables(visual);
    visual.read(|cx| assert_eq!(variables.read(cx).value(), "APP_MODE=debug\nEMPTY="));
    click(visual, "code-environment-variables-done");
    click(visual, "code-environment-create");
    assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
    assert_closed(visual);
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert_eq!(state.profiles.len(), 1, "两次完成只能由最后一次创建提交");
        assert_eq!(state.selected, EnvironmentSelection::Profile(0));
        assert_eq!(state.label(), "往返编辑的环境");
        let variables: Vec<_> = state.profiles[0]
            .variables
            .iter()
            .map(|(name, value)| (name.as_ref(), value.as_ref()))
            .collect();
        assert_eq!(variables, [("APP_MODE", "debug"), ("EMPTY", "")]);
    });
}

/// 完成和主表单创建都必须引导修正无效变量，任何失败都不能留下配置。
#[gpui::test]
fn invalid_environment_variables_block_done_and_creation_until_corrected(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "code-setup-environment");
    click(visual, "code-environment-new");
    click(visual, "code-environment-name");
    visual.simulate_input("校验后创建的环境");
    advance(visual);
    click(visual, "code-environment-variables");
    visual.simulate_input("缺少等号的变量");
    advance(visual);
    click(visual, "code-environment-variables-done");
    assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
    assert!(visual
        .debug_bounds("code-environment-variable-editor")
        .is_some());
    assert!(visual.debug_bounds("code-environment-error").is_some());
    assert!(visual.debug_bounds("code-environment-create").is_none());
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert!(state.profiles.is_empty());
        assert_eq!(state.selected, EnvironmentSelection::Computer);
    });

    click(visual, "code-environment-variables-back");
    assert!(visual.debug_bounds("code-environment-create").is_some());
    click(visual, "code-environment-create");
    assert!(visual.update(|window, cx| window.has_active_dialog(cx)));
    assert!(visual
        .debug_bounds("code-environment-variable-editor")
        .is_some());
    assert!(visual.debug_bounds("code-environment-error").is_some());
    assert!(visual.debug_bounds("code-environment-create").is_none());
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert!(state.profiles.is_empty(), "失败的创建不能留下半成品");
        assert_eq!(state.selected, EnvironmentSelection::Computer);
    });

    click(visual, "code-environment-variable-editor");
    keys(visual, "ctrl-a");
    visual.simulate_input("MODE=release\nKEEP=value=with spaces  ");
    advance(visual);
    click(visual, "code-environment-variables-done");
    assert!(visual.debug_bounds("code-environment-create").is_some());
    assert!(visual.debug_bounds("code-environment-error").is_none());
    visual.read(|cx| assert!(fixture.environments.read(cx).profiles.is_empty()));
    click(visual, "code-environment-create");
    assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
    assert_closed(visual);
    visual.read(|cx| {
        let state = fixture.environments.read(cx);
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.selected, EnvironmentSelection::Profile(0));
        assert_eq!(state.label(), "校验后创建的环境");
        let variables: Vec<_> = state.profiles[0]
            .variables
            .iter()
            .map(|(name, value)| (name.as_ref(), value.as_ref()))
            .collect();
        assert_eq!(
            variables,
            [("MODE", "release"), ("KEEP", "value=with spaces  ")]
        );
    });
}

/// 从变量页关闭的是整份表单，再次打开不能继承已取消的名称或变量。
#[gpui::test]
fn dismissing_environment_variables_preserves_the_selected_profile_and_chat_draft(
    cx: &mut TestAppContext,
) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    create(
        &fixture.environments,
        EnvironmentProfile {
            name: "已有环境".into(),
            target: ExecutionTarget::Wsl("Ubuntu".into()),
            folder: None,
            variables: vec![("EXISTING".into(), "keep".into())],
        },
        cx,
    )
    .unwrap();
    advance(visual);
    click(visual, "input-card-editor");
    visual.simulate_input("取消环境后继续处理这段任务");
    advance(visual);

    for escape in [true, false] {
        click(visual, "code-environment-picker");
        click(visual, "code-environment-new");
        click(visual, "code-environment-name");
        visual.simulate_input("不应保存的环境");
        advance(visual);
        click(visual, "code-environment-variables");
        visual.simulate_input("UNSAVED=value");
        advance(visual);
        if escape {
            keys(visual, "escape");
        } else {
            click(visual, "code-environment-close");
        }
        assert!(!visual.update(|window, cx| window.has_active_dialog(cx)));
        assert!(visual.debug_bounds("code-environment-form").is_none());
        assert_closed(visual);
        visual.read(|cx| {
            let state = fixture.environments.read(cx);
            assert_eq!(state.profiles.len(), 1);
            assert_eq!(state.selected, EnvironmentSelection::Profile(0));
            assert_eq!(state.label(), "已有环境");
            assert_eq!(state.target(), ExecutionTarget::Wsl("Ubuntu".into()));
            let variables: Vec<_> = state.profiles[0]
                .variables
                .iter()
                .map(|(name, value)| (name.as_ref(), value.as_ref()))
                .collect();
            assert_eq!(variables, [("EXISTING", "keep")]);
            assert_eq!(
                fixture.input.read(cx).state.read(cx).value(),
                "取消环境后继续处理这段任务"
            );
        });

        click(visual, "code-environment-picker");
        click(visual, "code-environment-new");
        click(visual, "code-environment-name");
        visual.update(|window, cx| {
            let name = window
                .focused_input(cx)
                .and_then(|input| input.as_input().cloned())
                .expect("新一轮表单的名称应可编辑");
            assert!(name.read(cx).value().is_empty());
        });
        click(visual, "code-environment-variables");
        let variables = focused_variables(visual);
        visual.read(|cx| assert!(variables.read(cx).value().is_empty()));
        keys(visual, "escape");
    }
}

#[gpui::test]
fn closing_or_unmounting_the_menu_releases_its_search_state(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    for unmount in [false, true] {
        click(visual, "code-setup-environment");
        let search = focused_search(visual).downgrade();
        let search_focus = visual.update(|window, cx| window.focused(cx));
        // 搜索行仍挂载时先把焦点交给子菜单，让组件库正常注销它的焦点登记。
        // 此后仅保留弱句柄，关闭后的残留只能来自弹层及其订阅。
        keys(visual, "down down right");
        assert_ne!(
            visual.update(|window, cx| window.focused(cx)),
            search_focus,
            "释放测试必须从已取得焦点的 WSL 子菜单开始"
        );
        if unmount {
            fixture.page.update(visual, |page, cx| {
                page.show_input = false;
                cx.notify();
            });
            advance(visual);
        } else {
            keys(visual, "escape");
        }
        assert_closed(visual);
        assert!(
            search.upgrade().is_none(),
            "弹层退出应释放搜索实体及其订阅: unmount={unmount}"
        );
        if unmount {
            fixture.page.update(visual, |page, cx| {
                page.show_input = true;
                cx.notify();
            });
            advance(visual);
        }
    }
}

#[gpui::test]
fn updating_distributions_returns_submenu_focus_to_the_existing_search(cx: &mut TestAppContext) {
    let mut fixture = open_code(cx);
    let visual = &mut fixture.visual;
    click(visual, "code-setup-environment");
    let search = focused_search(visual);
    visual.simulate_input("wsl");
    advance(visual);
    let search_focus = visual.update(|window, cx| window.focused(cx));
    keys(visual, "down right");
    assert!(visual.debug_bounds("code-wsl-Ubuntu").is_some());
    assert_ne!(
        visual.update(|window, cx| window.focused(cx)),
        search_focus,
        "更新列表前应真正进入 WSL 子菜单的焦点路径"
    );

    fixture.environments.update(visual, |state, cx| {
        state.distributions = vec!["Ubuntu".into(), "Fedora".into()];
        cx.notify();
    });
    advance(visual);
    assert_eq!(
        focused_search(visual),
        search,
        "环境列表重建后，应回到当前菜单的搜索实体"
    );
    visual.read(|cx| assert_eq!(search.read(cx).value(), "wsl"));
    assert!(visual.debug_bounds("code-wsl-Ubuntu").is_none());
    keys(visual, "escape");
    assert_closed(visual);
}

fn create(
    environments: &Entity<Environments>,
    profile: EnvironmentProfile,
    cx: &mut TestAppContext,
) -> Result<(), gpui::SharedString> {
    let project = environments.read_with(cx, |state, _| state.project.clone());
    let check = project.update(cx, |project, cx| {
        project.check_folder(profile.folder.clone(), cx)
    });
    let check = cx.foreground_executor().block_test(check);
    environments.update(cx, |state, cx| state.create_profile(profile, check, cx))
}

fn select(
    environments: &Entity<Environments>,
    selection: EnvironmentSelection,
    cx: &mut TestAppContext,
) -> Result<(), gpui::SharedString> {
    let task = environments.update(cx, |state, cx| state.select(selection, cx));
    cx.foreground_executor().block_test(task)
}

#[gpui::test]
fn discovery_retries_after_an_error_and_stops_after_success(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let environments = cx.new(|_| Environments::new(project));
    environments.update(cx, |state, cx| {
        state.discover(|| Err("暂不可用".into()), cx);
        state.discover(|| panic!("不能并发读取"), cx);
    });
    cx.run_until_parked();
    environments.update(cx, |state, cx| {
        assert_eq!(state.discovery_error.as_deref(), Some("暂不可用"));
        state.discover(|| Ok(vec!["Ubuntu".to_owned()]), cx);
        assert!(state.discovering && state.discovery_error.is_none());
    });
    cx.run_until_parked();
    environments.update(cx, |state, cx| {
        assert_eq!(state.distributions, ["Ubuntu"]);
        state.discover(|| panic!("已成功读取"), cx);
        assert!(!state.discovering);
    });
}

#[gpui::test]
fn named_profiles_keep_their_target_variables_and_workspace(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let environments = cx.new(|_| Environments::new(project.clone()));
    let folder = std::env::temp_dir();
    environments.update(cx, |state, _| {
        state.distributions = vec!["Ubuntu".into()];
        state.discovery_finished = true;
    });
    create(
        &environments,
        EnvironmentProfile {
            name: "本地构建".into(),
            target: ExecutionTarget::Wsl("Ubuntu".into()),
            folder: Some(folder.clone()),
            variables: vec![("RUST_LOG".into(), "debug".into())],
        },
        cx,
    )
    .unwrap();
    select(&environments, EnvironmentSelection::Computer, cx).unwrap();
    select(&environments, EnvironmentSelection::Profile(0), cx).unwrap();
    select(&environments, EnvironmentSelection::Computer, cx).unwrap();
    let other_folder = std::env::current_dir().unwrap();
    assert_ne!(other_folder, folder, "夹具应提供两个不同的可用目录");
    project.update(cx, |project, cx| project.restore(other_folder.clone(), cx));
    cx.read(|cx| assert_eq!(project.read(cx).folder(), Some(other_folder.as_path())));
    select(&environments, EnvironmentSelection::Profile(0), cx).unwrap();
    cx.read(|cx| {
        let state = environments.read(cx);
        assert_eq!(state.label(), "本地构建");
        assert_eq!(state.target(), ExecutionTarget::Wsl("Ubuntu".into()));
        assert_eq!(state.profiles[0].folder.as_ref(), Some(&folder));
        assert_eq!(state.profiles[0].variables[0].0, "RUST_LOG");
        assert_eq!(state.profiles[0].variables[0].1, "debug");
        assert_eq!(project.read(cx).folder(), Some(folder.as_path()));
    });
    select(&environments, EnvironmentSelection::Computer, cx).unwrap();
    environments.update(cx, |state, _| state.distributions.clear());
    assert!(select(&environments, EnvironmentSelection::Profile(0), cx).is_err());
    cx.read(|cx| {
        assert_eq!(
            environments.read(cx).selected,
            EnvironmentSelection::Computer
        )
    });
}

#[gpui::test]
fn missing_folders_reject_profile_switches_and_creation_together(cx: &mut TestAppContext) {
    let project = cx.new(|_| Project::new());
    let environments = cx.new(|_| Environments::new(project.clone()));
    let current = std::env::current_dir().unwrap();
    let folder = std::env::temp_dir().join(format!("aster-profile-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let profile = EnvironmentProfile {
        name: "构建".into(),
        target: ExecutionTarget::Computer,
        folder: Some(folder.clone()),
        variables: Vec::new(),
    };
    create(&environments, profile.clone(), cx).unwrap();
    select(&environments, EnvironmentSelection::Computer, cx).unwrap();
    project.update(cx, |project, cx| project.restore(current.clone(), cx));
    std::fs::remove_dir(&folder).unwrap();
    assert!(select(&environments, EnvironmentSelection::Profile(0), cx).is_err());
    let invalid = EnvironmentProfile {
        name: "打包".into(),
        ..profile
    };
    assert!(create(&environments, invalid, cx).is_err());
    cx.read(|cx| {
        let state = environments.read(cx);
        assert_eq!(state.profiles.len(), 1);
        assert_eq!(state.selected, EnvironmentSelection::Computer);
        assert_eq!(project.read(cx).folder(), Some(current.as_path()));
    });
}

#[gpui::test]
fn invalid_profiles_and_unavailable_selections_leave_the_current_environment_unchanged(
    cx: &mut TestAppContext,
) {
    let project = cx.new(|_| Project::new());
    let environments = cx.new(|_| Environments::new(project));
    environments.update(cx, |state, _| {
        state.distributions = vec!["Ubuntu".into()];
        state.discovery_finished = true;
    });
    let profile = EnvironmentProfile {
        name: "Build".into(),
        target: ExecutionTarget::Computer,
        folder: None,
        variables: Vec::new(),
    };
    create(&environments, profile.clone(), cx).unwrap();
    for (name, target) in [
        (" \u{3000} ", ExecutionTarget::Computer),
        (" build ", ExecutionTarget::Computer),
        ("Remote", ExecutionTarget::Wsl("Missing".into())),
    ] {
        let invalid = EnvironmentProfile {
            name: name.into(),
            target,
            ..profile.clone()
        };
        assert!(create(&environments, invalid, cx).is_err());
    }
    for selection in [
        EnvironmentSelection::Wsl("Missing".into()),
        EnvironmentSelection::Profile(10),
    ] {
        assert!(select(&environments, selection, cx).is_err());
    }
    cx.read(|cx| {
        let state = environments.read(cx);
        assert_eq!(state.profiles.len(), 1, "无效配置不得留下半成品");
        assert_eq!(state.selected, EnvironmentSelection::Profile(0));
        assert_eq!(state.label(), "Build");
    });
}
